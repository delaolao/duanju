// SPDX-License-Identifier: GPL-3.0-only
// Pure Rust CENC AES-128-CTR MP4 decryptor (zero FFmpeg) for WKWebView / WebView2 hardware decode.

use aes::cipher::KeyInit;
use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use ctr::cipher::{InnerIvInit, StreamCipher};
use std::collections::HashMap;

type Aes128Ctr = ctr::Ctr128BE<aes::Aes128>;

const MAX_BOX_DEPTH: u8 = 16;
const MAX_SAMPLE_COUNT: usize = 2_000_000;
const MAX_TABLE_ENTRIES: usize = 1_000_000;

fn checked_u32(data: &[u8], off: usize) -> Option<u32> {
    let bytes = data.get(off..off.checked_add(4)?)?;
    Some(u32::from_be_bytes(bytes.try_into().ok()?))
}

fn is_container_box(typ: &[u8; 4]) -> bool {
    matches!(
        typ,
        b"moov" | b"trak" | b"mdia" | b"minf" | b"stbl" | b"edts" | b"dinf" | b"udta" | b"meta"
    )
}

pub fn derive_content_key(spade_a: &str) -> Result<[u8; 16], String> {
    let cleaned = spade_a.trim().replace('-', "+").replace('_', "/");
    let padded = match cleaned.len() % 4 {
        2 => format!("{cleaned}=="),
        3 => format!("{cleaned}="),
        _ => cleaned,
    };
    let raw = BASE64
        .decode(padded.as_bytes())
        .map_err(|e| format!("spade_a base64 解码失败: {e}"))?;
    if raw.len() < 3 {
        return Err("spade_a 长度不足".to_string());
    }
    let key0 = (raw[0] ^ raw[1] ^ raw[2]) as isize;
    let v8_signed = (raw.len() as isize) - key0 + 47;
    if v8_signed < 33 {
        return Err("spade_a 密钥长度无效".to_string());
    }
    let v8 = (v8_signed as usize).min(raw.len() - 1);
    if v8 < 33 {
        return Err("spade_a 密钥长度无效".to_string());
    }

    let mut work = raw[1..1 + v8].to_vec();
    let mut a: u8 = 85;
    let mut b: u8 = 246;
    for (i, slot) in work.iter_mut().enumerate() {
        let old = *slot;
        let prev = if (i & 1) != 0 { a } else { b };
        if (i & 1) != 0 {
            a = old;
        } else {
            b = old;
        }
        let pop = i.count_ones() as i32;
        let val = (-21 - pop + ((prev ^ old) as i32)) & 255;
        *slot = val as u8;
    }

    let hex_str = std::str::from_utf8(&work[1..33]).map_err(|_| "密钥编码无效".to_string())?;
    let bytes = hex::decode(hex_str).map_err(|_| "App 视频密钥格式无效".to_string())?;
    bytes
        .try_into()
        .map_err(|_| "App 视频密钥长度不是 16 字节".to_string())
}

#[derive(Clone)]
struct Mp4Box {
    typ: [u8; 4],
    off: usize,
    size: usize,
    hdr: usize,
    children: Option<Vec<Mp4Box>>,
}

fn read_u32_be(data: &[u8], off: usize) -> u32 {
    u32::from_be_bytes(data[off..off + 4].try_into().unwrap())
}

fn read_u64_be(data: &[u8], off: usize) -> u64 {
    u64::from_be_bytes(data[off..off + 8].try_into().unwrap())
}

fn read_u16_be(data: &[u8], off: usize) -> u16 {
    u16::from_be_bytes(data[off..off + 2].try_into().unwrap())
}

fn parse_boxes(data: &[u8], start: usize, end: usize) -> Vec<Mp4Box> {
    parse_boxes_at_depth(data, start, end, 0)
}

fn parse_boxes_at_depth(data: &[u8], start: usize, end: usize, depth: u8) -> Vec<Mp4Box> {
    if depth > MAX_BOX_DEPTH || start > end || end > data.len() {
        return Vec::new();
    }
    let mut boxes = Vec::new();
    let mut off = start;
    while off.checked_add(8).is_some_and(|v| v <= end) {
        let raw_size = read_u32_be(data, off) as usize;
        let mut typ = [0u8; 4];
        typ.copy_from_slice(&data[off + 4..off + 8]);
        let (size, hdr) = if raw_size == 1 {
            if !off.checked_add(16).is_some_and(|v| v <= end) {
                break;
            }
            let Ok(size) = usize::try_from(read_u64_be(data, off + 8)) else {
                break;
            };
            (size, 16)
        } else if raw_size == 0 {
            (end - off, 8)
        } else {
            (raw_size, 8)
        };
        let Some(box_end) = off.checked_add(size) else {
            break;
        };
        if size < hdr || box_end > end {
            break;
        }
        let children = if is_container_box(&typ) {
            let child_start = if &typ == b"meta" {
                let Some(v) = off.checked_add(hdr).and_then(|v| v.checked_add(4)) else {
                    break;
                };
                v
            } else {
                let Some(v) = off.checked_add(hdr) else {
                    break;
                };
                v
            };
            if child_start <= box_end {
                Some(parse_boxes_at_depth(data, child_start, box_end, depth + 1))
            } else {
                None
            }
        } else {
            None
        };
        boxes.push(Mp4Box {
            typ,
            off,
            size,
            hdr,
            children,
        });
        off = box_end;
    }
    boxes
}

fn find_box<'a>(boxes: &'a [Mp4Box], typ: &[u8; 4]) -> Option<&'a Mp4Box> {
    boxes.iter().find(|b| &b.typ == typ)
}

fn collect_boxes<'a>(boxes: &'a [Mp4Box], typ: &[u8; 4], out: &mut Vec<&'a Mp4Box>) {
    for b in boxes {
        if let Some(children) = &b.children {
            collect_boxes(children, typ, out);
        }
        if &b.typ == typ {
            out.push(b);
        }
    }
}

fn read_default_iv_size(data: &[u8], stbl: &Mp4Box) -> usize {
    let Some(children) = &stbl.children else {
        return 8;
    };
    let Some(stsd) = find_box(children, b"stsd") else {
        return 8;
    };
    if stsd.size < 16 {
        return 8;
    }
    let count = read_u32_be(data, stsd.off + 12) as usize;
    let mut p = stsd.off + 16;
    let end = stsd.off + stsd.size;
    for _ in 0..count {
        if p + 8 > end {
            break;
        }
        let esize = read_u32_be(data, p) as usize;
        if esize < 8 || p + esize > end {
            break;
        }
        let etyp = &data[p + 4..p + 8];
        if etyp == b"encv" || etyp == b"enca" {
            let hdr_size = if etyp == b"encv" { 78 } else { 28 };
            if p + 8 + hdr_size <= p + esize {
                let sub = parse_boxes(data, p + 8 + hdr_size, p + esize);
                if let Some(sinf) = find_box(&sub, b"sinf") {
                    let sinf_sub = parse_boxes(data, sinf.off + sinf.hdr, sinf.off + sinf.size);
                    if let Some(schi) = find_box(&sinf_sub, b"schi") {
                        let schi_sub = parse_boxes(data, schi.off + schi.hdr, schi.off + schi.size);
                        if let Some(tenc) = find_box(&schi_sub, b"tenc") {
                            if tenc.size >= tenc.hdr + 7 {
                                // FullBox header (version/flags) is followed by
                                // reserved/crypt-skip, isProtected, IV size, then KID.
                                let iv_size = data
                                    .get(tenc.off + tenc.hdr + 6)
                                    .copied()
                                    .unwrap_or(0) as usize;
                                if iv_size == 8 || iv_size == 16 {
                                    return iv_size;
                                }
                            }
                        }
                    }
                }
            }
        }
        p += esize;
    }
    8
}

struct AuxEntry {
    iv: Vec<u8>,
    subsamples: Option<Vec<(usize, usize)>>,
}

fn parse_aux_entries(
    data: &[u8],
    start: usize,
    end: usize,
    count: usize,
    iv_size: usize,
    has_subsamples: bool,
) -> Result<Vec<Option<AuxEntry>>, String> {
    if count > MAX_SAMPLE_COUNT {
        return Err("CENC 辅助信息条目数量异常".to_string());
    }
    let mut entries = Vec::with_capacity(count);
    let mut p = start;
    for _ in 0..count {
        let iv_end = p
            .checked_add(iv_size)
            .filter(|&v| v <= end)
            .ok_or_else(|| "CENC IV 数据被截断".to_string())?;
        let iv = data[p..iv_end].to_vec();
        p = iv_end;
        let subsamples = if has_subsamples {
            let count_end = p
                .checked_add(2)
                .filter(|&v| v <= end)
                .ok_or_else(|| "CENC 子样本计数被截断".to_string())?;
            let sub_count = read_u16_be(data, p) as usize;
            p += 2;
            debug_assert_eq!(count_end, p);
            let table_bytes = sub_count
                .checked_mul(6)
                .ok_or_else(|| "CENC 子样本表长度溢出".to_string())?;
            let table_end = p
                .checked_add(table_bytes)
                .filter(|&v| v <= end)
                .ok_or_else(|| "CENC 子样本表被截断".to_string())?;
            let mut subs = Vec::with_capacity(sub_count);
            while p < table_end {
                let clear = read_u16_be(data, p) as usize;
                let enc = read_u32_be(data, p + 2) as usize;
                subs.push((clear, enc));
                p += 6;
            }
            Some(subs)
        } else {
            None
        };
        entries.push(Some(AuxEntry { iv, subsamples }));
    }
    Ok(entries)
}

fn parse_track_encryption(
    data: &[u8],
    stbl: &Mp4Box,
    sample_count: usize,
) -> Result<Vec<Option<AuxEntry>>, String> {
    let iv_size = read_default_iv_size(data, stbl);
    let Some(children) = &stbl.children else {
        return Ok(Vec::new());
    };
    if let Some(senc) = find_box(children, b"senc") {
        if senc.size >= senc.hdr + 8 {
            let flags = read_u32_be(data, senc.off + 8) & 0x00ff_ffff;
            let count = read_u32_be(data, senc.off + 12) as usize;
            if count > sample_count || count > MAX_SAMPLE_COUNT {
                return Err("senc 样本数量与 stsz 不一致".to_string());
            }
            let end = senc
                .off
                .checked_add(senc.size)
                .filter(|&v| v <= data.len())
                .ok_or_else(|| "senc 范围越过文件边界".to_string())?;
            return parse_aux_entries(
                data,
                senc.off + 16,
                end,
                count,
                iv_size,
                (flags & 2) != 0,
            );
        } else {
            return Err("senc box 长度不足".to_string());
        }
    }

    let (Some(saiz), Some(saio)) = (find_box(children, b"saiz"), find_box(children, b"saio")) else {
        return Ok(Vec::new());
    };
    if saiz.size < saiz.hdr + 8 || saio.size < saio.hdr + 8 {
        return Err("saiz/saio box 长度不足".to_string());
    }
    let saiz_end = saiz
        .off
        .checked_add(saiz.size)
        .filter(|&v| v <= data.len())
        .ok_or_else(|| "saiz 范围越过文件边界".to_string())?;
    let saiz_flags = read_u32_be(data, saiz.off + 8) & 0x00ff_ffff;
    let mut sp = saiz.off + 12;
    if (saiz_flags & 1) != 0 {
        sp = sp.checked_add(8).ok_or_else(|| "saiz 偏移溢出".to_string())?;
    }
    if !sp.checked_add(5).is_some_and(|v| v <= saiz_end) {
        return Err("saiz 字段被截断".to_string());
    }
    let default_size = data[sp] as usize;
    sp += 1;
    let count = read_u32_be(data, sp) as usize;
    if count > sample_count || count > MAX_SAMPLE_COUNT {
        return Err("saiz 样本数量异常".to_string());
    }
    sp += 4;
    let mut info_sizes = Vec::with_capacity(count);
    if default_size == 0 {
        if !sp.checked_add(count).is_some_and(|v| v <= saiz_end) {
            return Err("saiz 表被截断".to_string());
        }
        for _ in 0..count {
            info_sizes.push(data[sp] as usize);
            sp += 1;
        }
    } else {
        info_sizes.resize(count, default_size);
    }

    let saio_end = saio
        .off
        .checked_add(saio.size)
        .filter(|&v| v <= data.len())
        .ok_or_else(|| "saio 范围越过文件边界".to_string())?;
    let saio_ver = data[saio.off + 8];
    let saio_flags = read_u32_be(data, saio.off + 8) & 0x00ff_ffff;
    let mut op = saio.off + 12;
    if (saio_flags & 1) != 0 {
        op = op.checked_add(8).ok_or_else(|| "saio 偏移溢出".to_string())?;
    }
    if !op.checked_add(4).is_some_and(|v| v <= saio_end) {
        return Err("saio 字段被截断".to_string());
    }
    let entry_count = read_u32_be(data, op) as usize;
    op += 4;
    if entry_count < 1 {
        return Ok(Vec::new());
    }
    let base_offset = if saio_ver == 0 {
        if !op.checked_add(4).is_some_and(|v| v <= saio_end) {
            return Err("saio 偏移表被截断".to_string());
        }
        read_u32_be(data, op) as usize
    } else {
        if !op.checked_add(8).is_some_and(|v| v <= saio_end) {
            return Err("saio 64 位偏移表被截断".to_string());
        }
        usize::try_from(read_u64_be(data, op)).map_err(|_| "saio 偏移超出平台范围".to_string())?
    };
    if base_offset >= data.len() {
        return Err("saio 偏移超出可用数据".to_string());
    }

    let total_count = count.min(sample_count).min(info_sizes.len());
    let mut entries = Vec::with_capacity(total_count);
    let mut cursor = base_offset;
    for &info_size in info_sizes.iter().take(total_count) {
        if info_size < iv_size {
            return Err("saiz 条目的信息长度小于 IV".to_string());
        }
        let info_end = cursor
            .checked_add(info_size)
            .filter(|&v| v <= data.len())
            .ok_or_else(|| "saio 指向的辅助信息越界".to_string())?;
        let iv = data[cursor..cursor + iv_size].to_vec();
        let subsamples = if info_size >= iv_size + 2 {
            let sub_count = read_u16_be(data, cursor + iv_size) as usize;
            let mut sub_pos = cursor + iv_size + 2;
            let table_end = sub_pos
                .checked_add(sub_count.saturating_mul(6))
                .filter(|&v| v <= info_end)
                .ok_or_else(|| "saio 子样本表被截断".to_string())?;
            let mut subs = Vec::with_capacity(sub_count);
            while sub_pos < table_end {
                subs.push((
                    read_u16_be(data, sub_pos) as usize,
                    read_u32_be(data, sub_pos + 2) as usize,
                ));
                sub_pos += 6;
            }
            Some(subs)
        } else if info_size == iv_size {
            None
        } else {
            return Err("saiz 条目长度无法容纳 IV 与子样本计数".to_string());
        };
        entries.push(Some(AuxEntry { iv, subsamples }));
        cursor = info_end;
    }
    Ok(entries)
}

/// Parses sample tables for one track and returns encrypted sample byte ranges.
/// `data` only needs to contain the metadata region; sample offsets are checked
/// against `total_len` so this also works for a fast-start `moov` prefix.
fn plan_track_samples(
    data: &[u8],
    stbl: &Mp4Box,
    total_len: usize,
    min_sample_offset: usize,
) -> Result<Vec<(usize, usize, AuxEntry)>, String> {
    let Some(children) = &stbl.children else {
        return Ok(Vec::new());
    };
    let Some(stsz) = find_box(children, b"stsz") else {
        return Ok(Vec::new());
    };
    let stco = find_box(children, b"stco");
    let co64 = find_box(children, b"co64");
    let Some(stsc) = find_box(children, b"stsc") else {
        return Ok(Vec::new());
    };
    if stco.is_none() && co64.is_none() {
        return Ok(Vec::new());
    }

    let stsz_end = stsz
        .off
        .checked_add(stsz.size)
        .filter(|&v| v <= data.len())
        .ok_or_else(|| "stsz 范围越过文件边界".to_string())?;
    if stsz.size < stsz.hdr + 12 {
        return Err("stsz box 长度不足".to_string());
    }
    let sample_size = checked_u32(data, stsz.off + stsz.hdr + 4)
        .ok_or_else(|| "stsz 固定大小被截断".to_string())? as usize;
    let sample_count = checked_u32(data, stsz.off + stsz.hdr + 8)
        .ok_or_else(|| "stsz 样本数量被截断".to_string())? as usize;
    if sample_count > MAX_SAMPLE_COUNT {
        return Err("stsz 样本数量超过安全上限".to_string());
    }

    let mut sizes = Vec::with_capacity(sample_count);
    if sample_size == 0 {
        let table_start = stsz.off + stsz.hdr + 12;
        let table_bytes = sample_count
            .checked_mul(4)
            .ok_or_else(|| "stsz 样本表长度溢出".to_string())?;
        let table_end = table_start
            .checked_add(table_bytes)
            .filter(|&v| v <= stsz_end)
            .ok_or_else(|| "stsz 样本表被截断".to_string())?;
        let mut p = table_start;
        while p < table_end {
            sizes.push(read_u32_be(data, p) as usize);
            p += 4;
        }
    } else {
        let media_bytes = sample_size
            .checked_mul(sample_count)
            .filter(|&v| v <= total_len)
            .ok_or_else(|| "stsz 固定样本总大小超出媒体范围".to_string())?;
        let _ = media_bytes;
        sizes.resize(sample_count, sample_size);
    }

    let (nc, chunk_offs) = if let Some(stco) = stco {
        if stco.size < stco.hdr + 8 {
            return Err("stco box 长度不足".to_string());
        }
        let off = stco.off + stco.hdr + 4;
        let nc = checked_u32(data, off).ok_or_else(|| "stco 计数被截断".to_string())? as usize;
        if nc > MAX_TABLE_ENTRIES {
            return Err("stco chunk 数量超过安全上限".to_string());
        }
        let table_start = off + 4;
        let table_bytes = nc.checked_mul(4).ok_or_else(|| "stco 表长度溢出".to_string())?;
        let table_end = table_start
            .checked_add(table_bytes)
            .filter(|&v| v <= stco.off + stco.size && v <= data.len())
            .ok_or_else(|| "stco 表被截断".to_string())?;
        let mut p = table_start;
        let mut offs = Vec::with_capacity(nc);
        while p < table_end {
            offs.push(read_u32_be(data, p) as usize);
            p += 4;
        }
        (nc, offs)
    } else {
        let co64 = co64.expect("checked above");
        if co64.size < co64.hdr + 8 {
            return Err("co64 box 长度不足".to_string());
        }
        let off = co64.off + co64.hdr + 4;
        let nc = checked_u32(data, off).ok_or_else(|| "co64 计数被截断".to_string())? as usize;
        if nc > MAX_TABLE_ENTRIES {
            return Err("co64 chunk 数量超过安全上限".to_string());
        }
        let table_start = off + 4;
        let table_bytes = nc.checked_mul(8).ok_or_else(|| "co64 表长度溢出".to_string())?;
        let table_end = table_start
            .checked_add(table_bytes)
            .filter(|&v| v <= co64.off + co64.size && v <= data.len())
            .ok_or_else(|| "co64 表被截断".to_string())?;
        let mut p = table_start;
        let mut offs = Vec::with_capacity(nc);
        while p < table_end {
            let value = read_u64_be(data, p);
            offs.push(usize::try_from(value).map_err(|_| "co64 偏移超出平台范围".to_string())?);
            p += 8;
        }
        (nc, offs)
    };

    if stsc.size < stsc.hdr + 8 {
        return Err("stsc box 长度不足".to_string());
    }
    let stsc_count_off = stsc.off + stsc.hdr + 4;
    let ns = checked_u32(data, stsc_count_off)
        .ok_or_else(|| "stsc 计数被截断".to_string())? as usize;
    if ns > MAX_TABLE_ENTRIES {
        return Err("stsc 条目超过安全上限".to_string());
    }
    let stsc_start = stsc_count_off + 4;
    let stsc_bytes = ns.checked_mul(12).ok_or_else(|| "stsc 表长度溢出".to_string())?;
    let stsc_end = stsc_start
        .checked_add(stsc_bytes)
        .filter(|&v| v <= stsc.off + stsc.size && v <= data.len())
        .ok_or_else(|| "stsc 表被截断".to_string())?;
    let mut stsc_tab = Vec::with_capacity(ns);
    let mut p = stsc_start;
    while p < stsc_end {
        stsc_tab.push((read_u32_be(data, p) as usize, read_u32_be(data, p + 4) as usize));
        p += 12;
    }

    let mut chunk_spc = vec![1usize; nc];
    for (i, &(fc, spc)) in stsc_tab.iter().enumerate() {
        let nxt = if i + 1 < stsc_tab.len() {
            stsc_tab[i + 1].0
        } else {
            nc.saturating_add(1)
        };
        if fc >= 1 {
            for ci in (fc - 1)..nc.min(nxt.saturating_sub(1)) {
                chunk_spc[ci] = spc;
            }
        }
    }

    let mut aux_entries = parse_track_encryption(data, stbl, sample_count)?;
    if aux_entries.is_empty() {
        return Ok(Vec::new());
    }

    let mut entries = Vec::with_capacity(sample_count.min(aux_entries.len()));
    let mut si = 0usize;
    for ci in 0..nc {
        if si >= sample_count {
            break;
        }
        let mut off = chunk_offs[ci];
        let spc = chunk_spc[ci];
        for _ in 0..spc {
            if si >= sample_count {
                break;
            }
            let sz = sizes[si];
            if off < min_sample_offset {
                return Err("采样偏移位于 moov 之前".to_string());
            }
            let end = off
                .checked_add(sz)
                .filter(|&v| v <= total_len)
                .ok_or_else(|| "加密样本超出媒体范围".to_string())?;
            if si >= aux_entries.len() {
                return Err("CENC 辅助信息数量少于样本数量".to_string());
            }
            if let Some(entry) = aux_entries[si].take() {
                entries.push((off, sz, entry));
            }
            off = end;
            si += 1;
        }
    }
    Ok(entries)
}

fn decrypt_sample_in_place(aes_cipher: &aes::Aes128, entry: &AuxEntry, sample: &mut [u8]) {
    if sample.is_empty() {
        return;
    }
    let mut iv16 = [0u8; 16];
    let n = entry.iv.len().min(16);
    iv16[..n].copy_from_slice(&entry.iv[..n]);
    let core = ctr::CtrCore::<aes::Aes128, ctr::flavors::Ctr128BE>::inner_iv_init(
        aes_cipher.clone(),
        &iv16.into(),
    );
    let mut cipher = Aes128Ctr::from_core(core);

    match &entry.subsamples {
        None => cipher.apply_keystream(sample),
        Some(subs) if subs.is_empty() => cipher.apply_keystream(sample),
        Some(subs) => {
            let mut offset = 0usize;
            for &(clear_bytes, enc_bytes) in subs {
                offset = offset.saturating_add(clear_bytes);
                if offset >= sample.len() {
                    break;
                }
                if enc_bytes > 0 {
                    let end = sample.len().min(offset.saturating_add(enc_bytes));
                    cipher.apply_keystream(&mut sample[offset..end]);
                    offset = end;
                }
            }
        }
    }
}

fn prune_box(mut b: Mp4Box) -> Mp4Box {
    if let Some(children) = b.children {
        b.children = Some(
            children
                .into_iter()
                .filter(|c| !matches!(&c.typ, b"senc" | b"saio" | b"saiz" | b"sgpd" | b"sbgp"))
                .map(prune_box)
                .collect(),
        );
    }
    b
}

fn serialize_box(b: &Mp4Box, data: &[u8], patches: &HashMap<usize, Vec<u8>>) -> Vec<u8> {
    if let Some(children) = &b.children {
        let mut body = Vec::new();
        if &b.typ == b"meta" && b.off + b.hdr + 4 <= data.len() {
            body.extend_from_slice(&data[b.off + b.hdr..b.off + b.hdr + 4]);
        }
        for c in children {
            body.extend_from_slice(&serialize_box(c, data, patches));
        }
        let mut out = Vec::with_capacity(b.hdr + body.len());
        if b.hdr == 8 {
            out.extend_from_slice(&((8 + body.len()) as u32).to_be_bytes());
            out.extend_from_slice(&b.typ);
        } else {
            out.extend_from_slice(&1u32.to_be_bytes());
            out.extend_from_slice(&b.typ);
            out.extend_from_slice(&((16 + body.len()) as u64).to_be_bytes());
        }
        out.extend_from_slice(&body);
        out
    } else if let Some(patched) = patches.get(&b.off) {
        patched.clone()
    } else {
        data[b.off..b.off + b.size].to_vec()
    }
}

fn rebuild_moov(data: &mut [u8], moov: &Mp4Box) -> Result<Vec<u8>, String> {
    let tree = prune_box(moov.clone());
    let mut patches: HashMap<usize, Vec<u8>> = HashMap::new();

    let mut stsd_boxes = Vec::new();
    if let Some(children) = &tree.children {
        collect_boxes(children, b"stsd", &mut stsd_boxes);
    }
    for b in stsd_boxes {
        let content = b
            .off
            .checked_add(b.hdr)
            .filter(|&v| v <= data.len())
            .ok_or_else(|| "stsd 范围越过文件边界".to_string())?;
        let box_end = b
            .off
            .checked_add(b.size)
            .filter(|&v| v <= data.len())
            .ok_or_else(|| "stsd 范围越过文件边界".to_string())?;
        if b.size < b.hdr + 8 {
            return Err("stsd box 长度不足".to_string());
        }
        let count = checked_u32(data, content + 4)
            .ok_or_else(|| "stsd 条目数量被截断".to_string())? as usize;
        if count > MAX_TABLE_ENTRIES {
            return Err("stsd 条目数量超过安全上限".to_string());
        }
        let mut p = content + 8;
        let mut entries = Vec::with_capacity(count);
        for _ in 0..count {
            if !p.checked_add(8).is_some_and(|v| v <= box_end) {
                return Err("stsd 样本条目被截断".to_string());
            }
            let esize = read_u32_be(data, p) as usize;
            let entry_end = p
                .checked_add(esize)
                .filter(|&v| v <= box_end)
                .ok_or_else(|| "stsd 样本条目长度越界".to_string())?;
            if esize < 8 {
                return Err("stsd 样本条目长度不足".to_string());
            }
            let etyp = &data[p + 4..p + 8];
            if etyp == b"encv" || etyp == b"enca" {
                let hdr_size = if etyp == b"encv" { 78 } else { 28 };
                let children_start = p
                    .checked_add(8 + hdr_size)
                    .filter(|&v| v <= entry_end)
                    .ok_or_else(|| "加密样本条目头长度不足".to_string())?;
                let children = parse_boxes(data, children_start, entry_end);
                let new_type: [u8; 4] = if etyp == b"encv" {
                    let original = find_box(&children, b"sinf").and_then(|sinf| {
                        let s_sub = parse_boxes(data, sinf.off + sinf.hdr, sinf.off + sinf.size);
                        find_box(&s_sub, b"frma").and_then(|frma| {
                            if frma.size == frma.hdr + 4 {
                                let mut t = [0u8; 4];
                                t.copy_from_slice(&data[frma.off + frma.hdr..frma.off + frma.hdr + 4]);
                                Some(t)
                            } else {
                                None
                            }
                        })
                    });
                    let has_avc = children.iter().any(|c| &c.typ == b"avcC");
                    let has_hevc = children.iter().any(|c| &c.typ == b"hvcC");
                    let mut chosen = original.or_else(|| {
                        if has_avc && !has_hevc {
                            Some(*b"avc1")
                        } else if has_hevc && !has_avc {
                            Some(*b"hvc1")
                        } else {
                            None
                        }
                    }).ok_or_else(|| "无法识别加密视频编码类型".to_string())?;
                    // Apple WKWebView / AVFoundation requires hvc1 (not hev1) for HEVC hardware decode.
                    if &chosen == b"hev1" && has_hevc {
                        chosen = *b"hvc1";
                    }
                    if !matches!(&chosen, b"avc1" | b"avc3" | b"hvc1" | b"hev1") {
                        return Err("不支持的加密视频编码类型".to_string());
                    }
                    chosen
                } else {
                    *b"mp4a"
                };

                let mut full_entry = Vec::with_capacity(esize);
                full_entry.extend_from_slice(&[0u8; 4]);
                full_entry.extend_from_slice(&new_type);
                full_entry.extend_from_slice(&data[p + 8..children_start]);
                for child in &children {
                    if &child.typ != b"sinf" {
                        full_entry.extend_from_slice(&data[child.off..child.off + child.size]);
                    }
                }
                let entry_len = full_entry.len() as u32;
                full_entry[0..4].copy_from_slice(&entry_len.to_be_bytes());
                entries.push(full_entry);
            } else {
                entries.push(data[p..entry_end].to_vec());
            }
            p = entry_end;
        }

        let mut full_stsd = Vec::new();
        let header_end = content + 8;
        full_stsd.extend_from_slice(&data[b.off..header_end]);
        full_stsd[12..16].copy_from_slice(&(entries.len() as u32).to_be_bytes());
        for entry in entries {
            full_stsd.extend_from_slice(&entry);
        }
        let stsd_len = u32::try_from(full_stsd.len()).map_err(|_| "stsd 长度溢出".to_string())?;
        full_stsd[0..4].copy_from_slice(&stsd_len.to_be_bytes());
        patches.insert(b.off, full_stsd);
    }

    let first = serialize_box(&tree, data, &patches);
    let delta = moov
        .size
        .checked_sub(first.len())
        .ok_or_else(|| "重建 moov 后长度异常增大".to_string())?;
    let moov_end = moov
        .off
        .checked_add(moov.size)
        .filter(|&v| v <= data.len())
        .ok_or_else(|| "moov 范围越过文件边界".to_string())?;

    let mut stco_offs = Vec::new();
    let mut co64_offs = Vec::new();
    if let Some(children) = &tree.children {
        let mut stcos = Vec::new();
        collect_boxes(children, b"stco", &mut stcos);
        for b in stcos {
            stco_offs.push(b.off);
        }
        let mut co64s = Vec::new();
        collect_boxes(children, b"co64", &mut co64s);
        for b in co64s {
            co64_offs.push(b.off);
        }
    }

    for off in stco_offs {
        let Some(nc) = checked_u32(data, off + 12).map(|v| v as usize) else {
            return Err("stco 计数被截断".to_string());
        };
        if nc > MAX_TABLE_ENTRIES
            || !off
                .checked_add(16)
                .and_then(|v| nc.checked_mul(4).and_then(|n| v.checked_add(n)))
                .is_some_and(|v| v <= data.len())
        {
            return Err("stco 表越界".to_string());
        }
        for i in 0..nc {
            let pos = off + 16 + i * 4;
            let v = read_u32_be(data, pos) as usize;
            if v >= moov_end {
                let updated = v
                    .checked_sub(delta)
                    .and_then(|v| u32::try_from(v).ok())
                    .ok_or_else(|| "stco 偏移重建溢出".to_string())?;
                data[pos..pos + 4].copy_from_slice(&updated.to_be_bytes());
            }
        }
    }

    for off in co64_offs {
        let Some(nc) = checked_u32(data, off + 12).map(|v| v as usize) else {
            return Err("co64 计数被截断".to_string());
        };
        if nc > MAX_TABLE_ENTRIES
            || !off
                .checked_add(16)
                .and_then(|v| nc.checked_mul(8).and_then(|n| v.checked_add(n)))
                .is_some_and(|v| v <= data.len())
        {
            return Err("co64 表越界".to_string());
        }
        for i in 0..nc {
            let pos = off + 16 + i * 8;
            let v = read_u64_be(data, pos);
            let moov_end_u64 = moov_end as u64;
            if v >= moov_end_u64 {
                let updated = v
                    .checked_sub(delta as u64)
                    .ok_or_else(|| "co64 偏移重建溢出".to_string())?;
                data[pos..pos + 8].copy_from_slice(&updated.to_be_bytes());
            }
        }
    }

    Ok(serialize_box(&tree, data, &patches))
}

pub fn decrypt_mp4_buffer(mut data: Vec<u8>, key: &[u8; 16]) -> Result<Vec<u8>, String> {
    let total = data.len();
    let top = parse_boxes(&data, 0, total);
    if top
        .last()
        .and_then(|b| b.off.checked_add(b.size))
        != Some(total)
    {
        return Err("MP4 顶层 box 结构损坏或被截断".to_string());
    }
    let moov = find_box(&top, b"moov")
        .ok_or_else(|| "MP4 缺少 moov 结构".to_string())?
        .clone();

    let mut plans = Vec::new();
    let mut stbls = Vec::new();
    collect_boxes(&top, b"stbl", &mut stbls);

    for stbl in stbls {
        plans.extend(plan_track_samples(&data, stbl, total, 0)?);
    }
    plans.sort_by_key(|(off, _, _)| *off);
    for pair in plans.windows(2) {
        let prev_end = pair[0]
            .0
            .checked_add(pair[0].1)
            .ok_or_else(|| "样本范围溢出".to_string())?;
        if prev_end > pair[1].0 {
            return Err("加密样本范围重叠".to_string());
        }
    }

    let aes_cipher = aes::Aes128::new(key.into());
    for (off, sz, entry) in plans {
        let end = off
            .checked_add(sz)
            .filter(|&v| v <= data.len())
            .ok_or_else(|| "解密样本范围越界".to_string())?;
        decrypt_sample_in_place(&aes_cipher, &entry, &mut data[off..end]);
    }

    let new_moov = rebuild_moov(&mut data, &moov)?;

    let mut out = Vec::with_capacity(total);
    let mut off = 0usize;
    while off.checked_add(8).is_some_and(|v| v <= total) {
        let raw_size = read_u32_be(&data, off) as usize;
        let typ = &data[off + 4..off + 8];
        let (size, hdr) = if raw_size == 1 {
            if off + 16 > total {
                break;
            }
            let Ok(size) = usize::try_from(read_u64_be(&data, off + 8)) else {
                break;
            };
            (size, 16)
        } else if raw_size == 0 {
            (total - off, 8)
        } else {
            (raw_size, 8)
        };
        let Some(box_end) = off.checked_add(size) else {
            break;
        };
        if size < hdr || box_end > total {
            break;
        }
        if typ == b"moov" {
            out.extend_from_slice(&new_moov);
        } else {
            out.extend_from_slice(&data[off..off + size]);
        }
        off = box_end;
    }

    Ok(out)
}

const MAX_STREAMING_MOOV_END: usize = 2 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoovPrefixStatus {
    Ready { moov_end: usize },
    NeedMore { moov_end: usize },
    Fallback,
}

/// Inspects a downloaded prefix of an MP4 file to determine whether `moov` appears
/// before `mdat` (fast-start layout suitable for progressive streaming decryption).
pub fn inspect_moov_prefix(prefix: &[u8], orig_total: usize) -> MoovPrefixStatus {
    let mut off = 0usize;
    while off + 8 <= prefix.len() {
        let raw_size = read_u32_be(prefix, off) as usize;
        let typ = &prefix[off + 4..off + 8];
        let (size, hdr) = if raw_size == 1 {
            if off + 16 > prefix.len() {
                return MoovPrefixStatus::Fallback;
            }
            (read_u64_be(prefix, off + 8) as usize, 16)
        } else if raw_size == 0 {
            (orig_total.saturating_sub(off), 8)
        } else {
            (raw_size, 8)
        };
        if size < hdr || off.saturating_add(size) > orig_total {
            return MoovPrefixStatus::Fallback;
        }
        if typ == b"moov" {
            let moov_end = off + size;
            if moov_end <= prefix.len() {
                return MoovPrefixStatus::Ready { moov_end };
            } else if moov_end <= MAX_STREAMING_MOOV_END {
                return MoovPrefixStatus::NeedMore { moov_end };
            } else {
                return MoovPrefixStatus::Fallback;
            }
        }
        if typ == b"mdat" {
            return MoovPrefixStatus::Fallback;
        }
        off += size;
    }
    MoovPrefixStatus::Fallback
}

struct StreamSample {
    out_off: usize,
    size: usize,
    entry: AuxEntry,
}

pub struct StreamingDecryptPlan {
    pub header_prefix: Vec<u8>,
    pub orig_moov_end: usize,
    pub delta: usize,
    pub out_total: usize,
    aes_cipher: aes::Aes128,
    samples: Vec<StreamSample>,
}

impl StreamingDecryptPlan {
    /// Builds a progressive decryption plan from a prefix covering `[0..moov_end]`.
    /// Returns `Err` if the file layout requires full-file buffering (caller should fall back).
    pub fn from_prefix(
        prefix: &[u8],
        orig_total: usize,
        key: &[u8; 16],
    ) -> Result<Self, String> {
        let MoovPrefixStatus::Ready { moov_end } = inspect_moov_prefix(prefix, orig_total) else {
            return Err("MP4 非 fast-start 布局".to_string());
        };

        let mut head = prefix[..moov_end].to_vec();
        let top = parse_boxes(&head, 0, moov_end);
        let moov = find_box(&top, b"moov")
            .ok_or_else(|| "MP4 缺少 moov 结构".to_string())?
            .clone();

        let mut raw_samples: Vec<(usize, usize, AuxEntry)> = Vec::new();
        let mut stbls = Vec::new();
        collect_boxes(&top, b"stbl", &mut stbls);

        for stbl in stbls {
            raw_samples.extend(plan_track_samples(&head, stbl, orig_total, moov_end)?);
        }
        if raw_samples.is_empty() {
            return Err("未找到可解密的加密样本".to_string());
        }
        raw_samples.sort_by_key(|(off, _, _)| *off);
        for pair in raw_samples.windows(2) {
            let prev_end = pair[0]
                .0
                .checked_add(pair[0].1)
                .ok_or_else(|| "样本范围溢出".to_string())?;
            if prev_end > pair[1].0 {
                return Err("加密样本范围重叠".to_string());
            }
        }
        let new_moov = rebuild_moov(&mut head, &moov)?;
        let delta = moov
            .size
            .checked_sub(new_moov.len())
            .ok_or_else(|| "重建 moov 后长度异常增大".to_string())?;
        let out_total = orig_total
            .checked_sub(delta)
            .filter(|&v| v > 0)
            .ok_or_else(|| "重建 MP4 长度异常".to_string())?;

        let mut header_prefix = Vec::with_capacity(moov.off.saturating_add(new_moov.len()));
        let mut off = 0usize;
        while off.checked_add(8).is_some_and(|v| v <= moov_end) {
            let raw_size = read_u32_be(&head, off) as usize;
            let typ = &head[off + 4..off + 8];
            let (size, hdr) = if raw_size == 1 {
                if !off.checked_add(16).is_some_and(|v| v <= moov_end) {
                    break;
                }
                let Ok(size) = usize::try_from(read_u64_be(&head, off + 8)) else {
                    break;
                };
                (size, 16)
            } else if raw_size == 0 {
                (moov_end - off, 8)
            } else {
                (raw_size, 8)
            };
            let Some(box_end) = off.checked_add(size) else {
                break;
            };
            if size < hdr || box_end > moov_end {
                break;
            }
            if typ == b"moov" {
                header_prefix.extend_from_slice(&new_moov);
            } else {
                header_prefix.extend_from_slice(&head[off..off + size]);
            }
            off = box_end;
        }

        let expected_header_len = moov_end
            .checked_sub(delta)
            .ok_or_else(|| "重建头部长度异常".to_string())?;
        if header_prefix.len() != expected_header_len {
            return Err("重建头部长度与偏移差不一致".to_string());
        }

        let mut samples: Vec<StreamSample> = Vec::with_capacity(raw_samples.len());
        for (orig_off, size, entry) in raw_samples {
            let out_off = orig_off
                .checked_sub(delta)
                .ok_or_else(|| "样本输出偏移下溢".to_string())?;
            let out_end = out_off
                .checked_add(size)
                .filter(|&v| v <= out_total)
                .ok_or_else(|| "样本输出范围越界".to_string())?;
            let _ = out_end;
            samples.push(StreamSample {
                out_off,
                size,
                entry,
            });
        }
        samples.sort_by_key(|s| s.out_off);

        Ok(Self {
            header_prefix,
            orig_moov_end: moov_end,
            delta,
            out_total,
            aes_cipher: aes::Aes128::new(key.into()),
            samples,
        })
    }

    /// Decrypts all complete samples whose byte range fits within `buf[..raw_out_end]`,
    /// advancing `*next_sample_idx`. Returns the safe decrypted prefix length (`ready_end`).
    pub fn decrypt_available(
        &self,
        buf: &mut [u8],
        raw_out_end: usize,
        next_sample_idx: &mut usize,
    ) -> usize {
        let limit = raw_out_end.min(buf.len());
        while *next_sample_idx < self.samples.len() {
            let s = &self.samples[*next_sample_idx];
            let s_end = s.out_off.saturating_add(s.size);
            if s_end <= limit {
                decrypt_sample_in_place(&self.aes_cipher, &s.entry, &mut buf[s.out_off..s_end]);
                *next_sample_idx += 1;
            } else {
                break;
            }
        }
        if *next_sample_idx < self.samples.len() {
            limit.min(self.samples[*next_sample_idx].out_off)
        } else {
            limit
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_box(typ: &[u8; 4], body: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(8 + body.len());
        out.extend_from_slice(&((8 + body.len()) as u32).to_be_bytes());
        out.extend_from_slice(typ);
        out.extend_from_slice(body);
        out
    }

    fn mk_full_box(typ: &[u8; 4], version: u8, flags: u32, body: &[u8]) -> Vec<u8> {
        let mut full = Vec::with_capacity(4 + body.len());
        let vf = ((version as u32) << 24) | (flags & 0x00ff_ffff);
        full.extend_from_slice(&vf.to_be_bytes());
        full.extend_from_slice(body);
        mk_box(typ, &full)
    }

    #[test]
    fn streaming_decrypt_matches_full_decrypt_byte_for_byte() {
        let key = [0x11u8; 16];
        let ftyp = mk_box(b"ftyp", b"isom\x00\x00\x02\x00isom");

        // Build minimal encv -> avc1 stsd with standard sinf/frma/schi/tenc.
        let frma = mk_box(b"frma", b"avc1");
        let mut tenc_body = vec![0u8; 19];
        // FullBox header is prepended by mk_full_box; body layout is:
        // reserved/crypt-skip, isProtected, per-sample IV size, default_KID[16].
        tenc_body[1] = 1;
        tenc_body[2] = 8;
        let tenc = mk_full_box(b"tenc", 0, 0, &tenc_body);
        let schi = mk_box(b"schi", &tenc);
        let mut sinf_body = Vec::new();
        sinf_body.extend_from_slice(&frma);
        sinf_body.extend_from_slice(&schi);
        let sinf = mk_box(b"sinf", &sinf_body);
        let avcc = mk_box(b"avcC", &[1, 66, 0, 30]);

        let mut encv_body = vec![0u8; 78];
        encv_body.extend_from_slice(&avcc);
        encv_body.extend_from_slice(&sinf);
        let encv = mk_box(b"encv", &encv_body);

        let mut stsd_body = Vec::new();
        stsd_body.extend_from_slice(&1u32.to_be_bytes());
        stsd_body.extend_from_slice(&encv);
        let stsd = mk_full_box(b"stsd", 0, 0, &stsd_body);

        // 3 samples of sizes 100, 150, 200
        let sample_sizes = [100usize, 150, 200];
        let mut stsz_body = Vec::new();
        stsz_body.extend_from_slice(&0u32.to_be_bytes());
        stsz_body.extend_from_slice(&(sample_sizes.len() as u32).to_be_bytes());
        for &sz in &sample_sizes {
            stsz_body.extend_from_slice(&(sz as u32).to_be_bytes());
        }
        let stsz = mk_full_box(b"stsz", 0, 0, &stsz_body);

        let mut stsc_body = Vec::new();
        stsc_body.extend_from_slice(&1u32.to_be_bytes());
        stsc_body.extend_from_slice(&1u32.to_be_bytes());
        stsc_body.extend_from_slice(&3u32.to_be_bytes());
        stsc_body.extend_from_slice(&1u32.to_be_bytes());
        let stsc = mk_full_box(b"stsc", 0, 0, &stsc_body);

        let mut senc_body = Vec::new();
        senc_body.extend_from_slice(&3u32.to_be_bytes());
        for i in 0..3u8 {
            senc_body.extend_from_slice(&[i + 1; 8]);
        }
        let senc = mk_full_box(b"senc", 0, 0, &senc_body);

        // Placeholder stco (1 chunk), then patch chunk offset to mdat payload start
        let mut stco_body = Vec::new();
        stco_body.extend_from_slice(&1u32.to_be_bytes());
        stco_body.extend_from_slice(&0u32.to_be_bytes());
        let stco = mk_full_box(b"stco", 0, 0, &stco_body);

        let mut stbl_body = Vec::new();
        stbl_body.extend_from_slice(&stsd);
        stbl_body.extend_from_slice(&stsz);
        stbl_body.extend_from_slice(&stsc);
        stbl_body.extend_from_slice(&stco);
        stbl_body.extend_from_slice(&senc);
        let stbl = mk_box(b"stbl", &stbl_body);
        let moov = mk_box(b"moov", &stbl);

        let mdat_payload_off = ftyp.len() + moov.len() + 8;
        let mut mp4 = Vec::new();
        mp4.extend_from_slice(&ftyp);
        mp4.extend_from_slice(&moov);

        // Patch stco chunk offset in mp4
        let stco_pos = mp4.windows(4).position(|w| w == b"stco").unwrap() - 4;
        mp4[stco_pos + 16..stco_pos + 20].copy_from_slice(&(mdat_payload_off as u32).to_be_bytes());

        let mdat_payload: Vec<u8> = (0..450).map(|i| (i % 251) as u8).collect();
        let mdat = mk_box(b"mdat", &mdat_payload);
        mp4.extend_from_slice(&mdat);

        let full_expected = decrypt_mp4_buffer(mp4.clone(), &key).expect("full decrypt");

        // Feed streaming plan with only ftyp+moov prefix, then dribble mdat 37 bytes at a time
        let prefix_len = ftyp.len() + moov.len();
        let plan = StreamingDecryptPlan::from_prefix(&mp4[..prefix_len], mp4.len(), &key)
            .expect("streaming plan");
        assert_eq!(plan.out_total, full_expected.len());

        let mut buf = vec![0u8; plan.out_total];
        buf[..plan.header_prefix.len()].copy_from_slice(&plan.header_prefix);
        let mut raw_pos = plan.orig_moov_end;
        let mut next_sample = 0usize;
        let mut ready_end = plan.header_prefix.len();

        while raw_pos < mp4.len() {
            let chunk_end = (raw_pos + 37).min(mp4.len());
            let out_start = raw_pos - plan.delta;
            let out_end = chunk_end - plan.delta;
            buf[out_start..out_end].copy_from_slice(&mp4[raw_pos..chunk_end]);
            let new_ready = plan.decrypt_available(&mut buf, out_end, &mut next_sample);
            assert!(new_ready >= ready_end);
            ready_end = new_ready;
            raw_pos = chunk_end;
        }
        assert_eq!(ready_end, plan.out_total);
        assert_eq!(buf, full_expected);
    }

    #[test]
    fn tenc_iv_size_reads_standard_field_not_kid_byte() {
        for (iv_size, kid_first_byte) in [(8u8, 0x10u8), (16u8, 0x08u8), (16u8, 0x00u8)] {
            let frma = mk_box(b"frma", b"avc1");
            let mut tenc_body = vec![0u8; 19];
            tenc_body[1] = 1;
            tenc_body[2] = iv_size;
            tenc_body[3] = kid_first_byte;
            let tenc = mk_full_box(b"tenc", 0, 0, &tenc_body);
            let schi = mk_box(b"schi", &tenc);
            let mut sinf_body = frma;
            sinf_body.extend_from_slice(&schi);
            let sinf = mk_box(b"sinf", &sinf_body);
            let mut encv_body = vec![0u8; 78];
            encv_body.extend_from_slice(&sinf);
            let encv = mk_box(b"encv", &encv_body);
            let mut stsd_body = 1u32.to_be_bytes().to_vec();
            stsd_body.extend_from_slice(&encv);
            let stsd = mk_full_box(b"stsd", 0, 0, &stsd_body);
            let stbl_bytes = mk_box(b"stbl", &stsd);
            let parsed = parse_boxes(&stbl_bytes, 0, stbl_bytes.len());
            let stbl = find_box(&parsed, b"stbl").expect("stbl");
            assert_eq!(read_default_iv_size(&stbl_bytes, stbl), iv_size as usize);
        }
    }

    #[test]
    fn malformed_sample_count_is_rejected_without_allocation() {
        let mut stsz_body = Vec::new();
        stsz_body.extend_from_slice(&0u32.to_be_bytes());
        stsz_body.extend_from_slice(&u32::MAX.to_be_bytes());
        let stsz = mk_full_box(b"stsz", 0, 0, &stsz_body);
        let stsc = mk_full_box(b"stsc", 0, 0, &0u32.to_be_bytes());
        let stco = mk_full_box(b"stco", 0, 0, &0u32.to_be_bytes());
        let mut stbl_body = stsz;
        stbl_body.extend_from_slice(&stsc);
        stbl_body.extend_from_slice(&stco);
        let stbl_bytes = mk_box(b"stbl", &stbl_body);
        let parsed = parse_boxes(&stbl_bytes, 0, stbl_bytes.len());
        let stbl = find_box(&parsed, b"stbl").expect("stbl");
        let err = match plan_track_samples(&stbl_bytes, stbl, stbl_bytes.len(), 0) {
            Err(err) => err,
            Ok(_) => panic!("malformed sample count should be rejected"),
        };
        assert!(err.contains("安全上限"), "unexpected error: {err}");
    }

    #[test]
    fn truncated_mp4_returns_error_instead_of_panicking() {
        let key = [0u8; 16];
        for bad in [
            Vec::new(),
            vec![0, 0, 0, 1, b'm', b'o', b'o', b'v'],
            vec![0, 0, 0, 8, b'f', b't', b'y', b'p', 1, 2],
        ] {
            assert!(decrypt_mp4_buffer(bad, &key).is_err());
        }
    }
}
