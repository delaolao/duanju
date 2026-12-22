// SPDX-License-Identifier: GPL-3.0-only
// Playback-only 551 Argus/Ladon signing ported from hongguo-drama/src/native/playback-signature.js.

use super::sm3::sm3;
use aes::cipher::{block_padding::NoPadding, BlockEncryptMut, KeyIvInit};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use md5::{Digest as _, Md5};
use rand::RngCore;
use std::collections::HashMap;

type Aes128CbcEnc = cbc::Encryptor<aes::Aes128>;

const LICENSE_ID: u64 = 1_611_921_764;
const SIGN_KEY: [u8; 32] = [
    0xfc, 0x78, 0xe0, 0xa9, 0x65, 0x7a, 0x0c, 0x74, 0x8c, 0xe5, 0x15, 0x59, 0x90, 0x3c, 0xcf, 0x03,
    0x51, 0x0e, 0x51, 0xd3, 0xcf, 0xf2, 0x32, 0xd7, 0x13, 0x43, 0xe8, 0x8a, 0x32, 0x1c, 0x53, 0x04,
];
const AES_KEY: [u8; 16] = [
    0xd3, 0x1e, 0x37, 0x18, 0x28, 0x8a, 0x10, 0x27, 0xba, 0xab, 0x59, 0xf1, 0x46, 0xa0, 0x9a, 0x9c,
];
const AES_IV: [u8; 16] = [
    0xea, 0x18, 0x0a, 0x03, 0x36, 0xed, 0x35, 0x2f, 0xcd, 0x24, 0xe4, 0xd5, 0x00, 0x18, 0xae, 0x54,
];
const MAGIC8: [u8; 8] = [0xf2, 0xf7, 0xfc, 0xff, 0xf2, 0xf7, 0xfc, 0xff];
const TAIL9: [u8; 9] = [0xea, 0xfb, 0x2c, 0xfe, 0x85, 0x68, 0x51, 0x91, 0x54];

fn write_varint32(out: &mut Vec<u8>, value: u32) {
    let mut n = value;
    while n >= 128 {
        out.push(((n & 127) as u8) | 128);
        n >>= 7;
    }
    out.push(n as u8);
}

struct ProtoBuf {
    buf: Vec<u8>,
}

impl ProtoBuf {
    fn new() -> Self {
        Self { buf: Vec::new() }
    }

    fn put_varint(mut self, tag: u32, value: u32) -> Self {
        write_varint32(&mut self.buf, tag << 3);
        write_varint32(&mut self.buf, value);
        self
    }

    fn put_bytes(mut self, tag: u32, bytes: &[u8]) -> Self {
        write_varint32(&mut self.buf, (tag << 3) | 2);
        write_varint32(&mut self.buf, bytes.len() as u32);
        self.buf.extend_from_slice(bytes);
        self
    }

    fn put_utf8(self, tag: u32, value: &str) -> Self {
        self.put_bytes(tag, value.as_bytes())
    }

    fn put_protobuf(self, tag: u32, child: ProtoBuf) -> Self {
        self.put_bytes(tag, &child.buf)
    }

    fn into_bytes(self) -> Vec<u8> {
        self.buf
    }
}

fn simon_key_expansion(key: [u64; 4]) -> [u64; 72] {
    let mut expanded = [0u64; 72];
    expanded[..4].copy_from_slice(&key);
    for i in 4..72 {
        let mut tmp = expanded[i - 1].rotate_right(3) ^ expanded[i - 3];
        tmp ^= tmp.rotate_right(1);
        let bit = (0x3dc9_4c3a_046d_678bu64 >> ((i - 4) % 62)) & 1;
        expanded[i] = !expanded[i - 4] ^ tmp ^ bit ^ 3;
    }
    expanded
}

fn simon_encrypt(left: u64, right: u64, round_keys: &[u64; 72]) -> (u64, u64) {
    let mut x = left;
    let mut y = right;
    for &rk in round_keys {
        let prev = y;
        y = x ^ (y.rotate_left(1) & y.rotate_left(8)) ^ y.rotate_left(2) ^ rk;
        x = prev;
    }
    (x, y)
}

fn pad16(data: &[u8]) -> Vec<u8> {
    let pad = 16 - (data.len() % 16);
    let mut out = Vec::with_capacity(data.len() + pad);
    out.extend_from_slice(data);
    out.resize(data.len() + pad, pad as u8);
    out
}

fn decode_query_component(raw: &str) -> String {
    let replaced = raw.replace('+', " ");
    let bytes = replaced.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(h), Some(l)) = (
                (bytes[i + 1] as char).to_digit(16),
                (bytes[i + 2] as char).to_digit(16),
            ) {
                out.push(((h << 4) | l) as u8);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8(out).unwrap_or(replaced)
}

fn query_param(query: &str, name: &str) -> Option<String> {
    for part in query.split('&') {
        let (k, v) = match part.find('=') {
            Some(at) => (&part[..at], &part[at + 1..]),
            None => (part, ""),
        };
        if decode_query_component(k) == name {
            return Some(decode_query_component(v));
        }
    }
    None
}

fn argus_body_hash(stub_hex: &str) -> [u8; 6] {
    let digest = if stub_hex.is_empty() {
        sm3(&[0u8; 16])
    } else if let Ok(bytes) = hex::decode(stub_hex) {
        sm3(&bytes)
    } else {
        sm3(&[])
    };
    let mut out = [0u8; 6];
    out.copy_from_slice(&digest[..6]);
    out
}

fn argus_query_hash(query: &str) -> [u8; 6] {
    let digest = if query.is_empty() {
        sm3(&[0u8; 16])
    } else {
        sm3(query.as_bytes())
    };
    let mut out = [0u8; 6];
    out.copy_from_slice(&digest[..6]);
    out
}

pub fn argus_sign(
    query: &str,
    stub_hex: &str,
    ts: u64,
    aid: u64,
    license_id: u64,
    device_id: &str,
    install_id: &str,
    rand_field: i32,
) -> String {
    let aid_str = (if aid == 0 { 1967 } else { aid }).to_string();
    let lic_str = (if license_id == 0 { LICENSE_ID } else { license_id }).to_string();
    let ver_name = query_param(query, "version_name").unwrap_or_default();

    let bean = ProtoBuf::new()
        .put_varint(1, 1_077_940_818)
        .put_varint(2, 2)
        .put_varint(3, rand_field as u32)
        .put_utf8(4, &aid_str)
        .put_utf8(5, device_id)
        .put_utf8(6, &lic_str)
        .put_utf8(7, &ver_name)
        .put_utf8(8, "v04.04.05-ov-android")
        .put_varint(9, 134_744_640)
        .put_bytes(10, &[0u8; 8])
        .put_varint(11, 0)
        .put_varint(12, (ts << 1) as u32)
        .put_bytes(13, &argus_body_hash(stub_hex))
        .put_bytes(14, &argus_query_hash(query))
        .put_protobuf(
            15,
            ProtoBuf::new()
                .put_varint(1, 1)
                .put_varint(2, 1)
                .put_varint(3, 1)
                .put_varint(7, 0xc792_eccc),
        )
        .put_utf8(16, install_id)
        .put_utf8(20, "none")
        .put_varint(21, 738)
        .put_protobuf(
            23,
            ProtoBuf::new()
                .put_utf8(1, "NX551J")
                .put_varint(2, 8196)
                .put_varint(4, 0x80e0_d800),
        )
        .put_varint(25, 2);

    let protobuf = pad16(&bean.into_bytes());
    let key = [
        u64::from_le_bytes(SIGN_KEY[0..8].try_into().unwrap()),
        u64::from_le_bytes(SIGN_KEY[8..16].try_into().unwrap()),
        u64::from_le_bytes(SIGN_KEY[16..24].try_into().unwrap()),
        u64::from_le_bytes(SIGN_KEY[24..32].try_into().unwrap()),
    ];
    let round_keys = simon_key_expansion(key);

    let mut framed = Vec::with_capacity(8 + protobuf.len() + 9);
    framed.extend_from_slice(&MAGIC8);
    for chunk in protobuf.chunks_exact(16) {
        let left = u64::from_le_bytes(chunk[0..8].try_into().unwrap());
        let right = u64::from_le_bytes(chunk[8..16].try_into().unwrap());
        let (e0, e1) = simon_encrypt(left, right, &round_keys);
        framed.extend_from_slice(&e0.to_le_bytes());
        framed.extend_from_slice(&e1.to_le_bytes());
    }
    framed.extend_from_slice(&TAIL9);

    for i in 8..framed.len() {
        framed[i] ^= MAGIC8[i % 8];
    }
    framed.reverse();
    framed.extend_from_slice(b"ao");

    let mut padded = pad16(&framed);
    let len = padded.len();
    Aes128CbcEnc::new(&AES_KEY.into(), &AES_IV.into())
        .encrypt_padded_mut::<NoPadding>(&mut padded, len)
        .expect("padded to 16");

    let mut out = Vec::with_capacity(2 + padded.len());
    out.extend_from_slice(&[0xf2, 0x81]);
    out.extend_from_slice(&padded);
    BASE64.encode(&out)
}

pub fn ladon_encrypt(ts: u64, license_id: u64, aid: u64, random_bytes: [u8; 4]) -> String {
    let aid_text = aid.to_string();
    let mut hasher = Md5::new();
    hasher.update(random_bytes);
    hasher.update(aid_text.as_bytes());
    let digest_hex = hex::encode(hasher.finalize());
    let ascii = digest_hex.as_bytes();

    let words = [
        u64::from_le_bytes(ascii[0..8].try_into().unwrap()),
        u64::from_le_bytes(ascii[8..16].try_into().unwrap()),
        u64::from_le_bytes(ascii[16..24].try_into().unwrap()),
        u64::from_le_bytes(ascii[24..32].try_into().unwrap()),
    ];
    let mut table = Vec::with_capacity(35);
    table.push(words[0]);
    let mut queue = std::collections::VecDeque::from([words[2], words[3]]);
    let mut b0 = words[0];
    let mut b8 = words[1];
    for i in 0..34u64 {
        let mut x8 = b8.rotate_right(8).wrapping_add(b0) ^ i;
        queue.push_back(x8);
        x8 ^= b0.rotate_left(3);
        table.push(x8);
        b0 = x8;
        b8 = queue.pop_front().unwrap();
    }

    let plain = format!("{ts}-{license_id}-{aid_text}");
    let input = pad16(plain.as_bytes());
    let mut out = Vec::with_capacity(4 + input.len());
    out.extend_from_slice(&random_bytes);
    for chunk in input.chunks_exact(16) {
        let mut a = u64::from_le_bytes(chunk[0..8].try_into().unwrap());
        let mut b = u64::from_le_bytes(chunk[8..16].try_into().unwrap());
        for i in 0..34 {
            b = table[i] ^ a.wrapping_add(b.rotate_right(8));
            a = b ^ a.rotate_left(3);
        }
        out.extend_from_slice(&a.to_le_bytes());
        out.extend_from_slice(&b.to_le_bytes());
    }
    BASE64.encode(&out)
}

pub fn sign_player(query: &str, body: Option<&[u8]>, ts: u64) -> HashMap<String, String> {
    let mut rng = rand::thread_rng();
    let mut r4 = [0u8; 4];
    rng.fill_bytes(&mut r4);
    let rand_field = i32::from_le_bytes(r4);
    let mut ladon_random = [0u8; 4];
    rng.fill_bytes(&mut ladon_random);
    sign_player_deterministic(query, body, ts, rand_field, ladon_random)
}

pub fn sign_player_deterministic(
    query: &str,
    body: Option<&[u8]>,
    ts: u64,
    rand_field: i32,
    ladon_random: [u8; 4],
) -> HashMap<String, String> {
    let aid = query_param(query, "aid")
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(1967);
    let stub = match body {
        Some(b) if !b.is_empty() => hex::encode(Md5::digest(b)),
        _ => String::new(),
    };
    let device_id = query_param(query, "device_id").unwrap_or_default();

    let mut headers = HashMap::new();
    headers.insert("x-ss-req-ticket".to_string(), (ts * 1000).to_string());
    headers.insert("x-khronos".to_string(), ts.to_string());
    headers.insert(
        "x-ladon".to_string(),
        ladon_encrypt(ts, LICENSE_ID, aid, ladon_random),
    );
    headers.insert(
        "x-argus".to_string(),
        argus_sign(query, &stub, ts, aid, LICENSE_ID, &device_id, "", rand_field),
    );
    if !stub.is_empty() {
        headers.insert("x-ss-stub".to_string(), stub);
    }
    headers
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_js_argus_and_ladon_byte_for_byte() {
        let res = sign_player_deterministic(
            "aid=8662&version_name=7.4.3.32&device_id=123456789012345&ts=1750000000&_rticket=1750000000000",
            Some(b"hello"),
            1_750_000_000,
            0x1234_5678,
            [0xaa, 0xbb, 0xcc, 0xdd],
        );
        assert_eq!(res.get("x-ss-req-ticket").map(String::as_str), Some("1750000000000"));
        assert_eq!(res.get("x-khronos").map(String::as_str), Some("1750000000"));
        assert_eq!(
            res.get("x-ladon").map(String::as_str),
            Some("qrvM3QKrEztuEP096+I4BOGXmxSXLtvqoLmav5n8gHroBlWt")
        );
        assert_eq!(
            res.get("x-argus").map(String::as_str),
            Some("8oGwZRLe2V38m+1gfqIeLa2MoV9ZBWosW5Y0NXKHAB2aEX8Sy3XkKahnaeRieievkKL76BnRPkIrH1wfYXpvjKry7fkwS/jQC75jJ2sm34Z5N38/wT/EcgzFZmImDiNUOV1XUA1QxlXjEJXqPd2G7tlDmn8pW51hwLYd/FCZe3h0xB8ZZiZsfjiMMEPh1evMblHJTshwIraCeP41T2MsoDMS9+QIvhNFcrrxnxWLG28mTAmMCkpHm+xZh5mpq3RmYKWDyUQmo0K+d6cdP498277k")
        );
        assert_eq!(
            res.get("x-ss-stub").map(String::as_str),
            Some("5d41402abc4b2a76b9719d911017c592")
        );
    }
}
