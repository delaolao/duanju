// SPDX-License-Identifier: GPL-3.0-only
// Official timeline danmaku signing & fetching client ported from
// hongguo-drama/src/native/danmaku-sign.js and danmaku.js.

use super::sm3::sm3;
use aes::cipher::{block_padding::NoPadding, BlockEncryptMut, KeyIvInit};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use md5::{Digest as _, Md5};
use rand::RngCore;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet, VecDeque};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::sync::{broadcast, Mutex};

type Aes128CbcEnc = cbc::Encryptor<aes::Aes128>;

static BEST_DANMAKU_HOST_IDX: AtomicUsize = AtomicUsize::new(0);

const DANMAKU_EDGE_HOSTS: &[&str] = &[
    "api5-normal-sinfonlineb.fqnovel.com",
    "api5-normal-sinfonlinea.fqnovel.com",
    "api5-normal-sinfonlinec.fqnovel.com",
    "api5-normal-hl.fqnovel.com",
    "api5-normal-lf.fqnovel.com",
];
const USER_AGENT: &str = "com.phoenix.read/73532 (Linux; U; Android 16; zh_CN; 25053RT47C; Build/BP2A.250605.031.A3; Cronet/TTNetVersion:04657795 2026-01-23 QuicVersion:c67e9834 2025-09-08)";
const ARGUS_KEY: [u8; 32] = [
    0xac, 0x1a, 0xda, 0xae, 0x95, 0xa7, 0xaf, 0x94, 0xa5, 0x11, 0x4a, 0xb3, 0xb3, 0xa9, 0x7d, 0xd8,
    0x00, 0x50, 0xaa, 0x0a, 0x39, 0x31, 0x4c, 0x40, 0x52, 0x8c, 0xae, 0xc9, 0x52, 0x56, 0xc2, 0x8c,
];

const MAX_TEXT_LEN: usize = 200;
const MAX_TIME_SECONDS: f64 = 604_800.0;
const PAGE_COUNT: usize = 90;
const MAX_PAGES: usize = 40;
const MAX_ITEMS: usize = 3000;
const REQUEST_TIMEOUT: Duration = Duration::from_secs(12);
const EFFECTIVE_DURATION_MS: u64 = 3_600_000;
const MAX_DURATION_MS: u64 = 24 * 60 * 60 * 1000;
const MAX_EMPTY_PAGES: usize = 2;
const PAGE_GAP_MS: u64 = 120;
const MAX_RESPONSE_BYTES: usize = 8 * 1024 * 1024;
const CACHE_TTL_OK: Duration = Duration::from_secs(5 * 60);
const CACHE_TTL_FAIL: Duration = Duration::from_secs(15);
const CACHE_MAX: usize = 64;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DanmakuItem {
    pub time: f64,
    pub text: String,
    pub color: String,
    pub mode: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DanmakuResponse {
    pub success: bool,
    pub source: String,
    pub series_id: String,
    pub episode_id: String,
    pub items: Vec<DanmakuItem>,
    pub total: usize,
    pub truncated: bool,
    pub partial: bool,
    pub error: String,
    pub notice: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct DanmakuIdentity {
    #[serde(rename = "deviceId")]
    device_id: String,
    #[serde(rename = "installId")]
    install_id: String,
}

struct CachedDanmaku {
    expires_at: Instant,
    response: DanmakuResponse,
}

pub struct DanmakuManager {
    client: Client,
    identity_file: Option<PathBuf>,
    identity: Mutex<Option<DanmakuIdentity>>,
    cache: Mutex<HashMap<String, CachedDanmaku>>,
    cache_order: Mutex<VecDeque<String>>,
    in_flight: Mutex<HashMap<String, broadcast::Sender<DanmakuResponse>>>,
}

impl DanmakuManager {
    pub fn new(config_dir: Option<PathBuf>) -> Self {
        let client = Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(8))
            .timeout(REQUEST_TIMEOUT)
            .build()
            .expect("failed to build danmaku reqwest client");
        let identity_file = config_dir.map(|dir| dir.join("danmaku-identity.json"));
        Self {
            client,
            identity_file,
            identity: Mutex::new(None),
            cache: Mutex::new(HashMap::new()),
            cache_order: Mutex::new(VecDeque::new()),
            in_flight: Mutex::new(HashMap::new()),
        }
    }

    async fn get_identity(&self) -> DanmakuIdentity {
        let mut guard = self.identity.lock().await;
        if let Some(ref existing) = *guard {
            return existing.clone();
        }
        let loaded = self.load_or_create_identity();
        *guard = Some(loaded.clone());
        loaded
    }

    fn load_or_create_identity(&self) -> DanmakuIdentity {
        if let Some(ref path) = self.identity_file {
            if let Ok(raw) = fs::read_to_string(path) {
                if let Ok(parsed) = serde_json::from_str::<DanmakuIdentity>(&raw) {
                    if is_19_digits(&parsed.device_id) && is_19_digits(&parsed.install_id) {
                        return parsed;
                    }
                }
            }
            let fresh = DanmakuIdentity {
                device_id: new_device_id(),
                install_id: new_device_id(),
            };
            if let Some(parent) = path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            if let Ok(json) = serde_json::to_string(&fresh) {
                let _ = fs::write(path, json);
            }
            return fresh;
        }
        DanmakuIdentity {
            device_id: new_device_id(),
            install_id: new_device_id(),
        }
    }

    pub async fn fetch(&self, series_id: &str, vid: &str, fresh: bool) -> DanmakuResponse {
        let sid = series_id.trim();
        let eid = vid.trim();
        if !is_valid_danmaku_id(sid) || !is_valid_danmaku_id(eid) {
            return finalize(sid, eid, Vec::new(), false, "仅红果来源的剧集支持弹幕");
        }

        let cache_key = format!("{sid}:{eid}");
        if !fresh {
            let guard = self.cache.lock().await;
            if let Some(hit) = guard.get(&cache_key) {
                if hit.expires_at > Instant::now() {
                    return hit.response.clone();
                }
            }
        }

        // Deduplicate concurrent requests for the same episode unless `fresh` is explicitly requested.
        let mut maybe_tx: Option<broadcast::Sender<DanmakuResponse>> = None;
        if !fresh {
            let mut inflight = self.in_flight.lock().await;
            if let Some(tx) = inflight.get(&cache_key) {
                let mut rx = tx.subscribe();
                drop(inflight);
                if let Ok(res) = rx.recv().await {
                    return res;
                }
            } else {
                let (tx, _) = broadcast::channel(4);
                inflight.insert(cache_key.clone(), tx.clone());
                maybe_tx = Some(tx);
            }
        }

        let identity = self.get_identity().await;
        let result = self.fetch_uncached(sid, eid, &identity).await;
        eprintln!(
            "[Danmaku] series={sid} vid={eid} -> success={} total={} truncated={} error={:?}",
            result.success, result.total, result.truncated, result.error
        );

        {
            let ttl = if result.success {
                CACHE_TTL_OK
            } else {
                CACHE_TTL_FAIL
            };
            let mut cache = self.cache.lock().await;
            let mut order = self.cache_order.lock().await;
            if !cache.contains_key(&cache_key) {
                order.push_back(cache_key.clone());
            }
            cache.insert(
                cache_key.clone(),
                CachedDanmaku {
                    expires_at: Instant::now() + ttl,
                    response: result.clone(),
                },
            );
            while cache.len() > CACHE_MAX {
                if let Some(oldest) = order.pop_front() {
                    cache.remove(&oldest);
                } else {
                    break;
                }
            }
        }

        if let Some(tx) = maybe_tx {
            let mut inflight = self.in_flight.lock().await;
            inflight.remove(&cache_key);
            drop(inflight);
            let _ = tx.send(result.clone());
        }

        result
    }

    async fn fetch_uncached(
        &self,
        series_id: &str,
        vid: &str,
        identity: &DanmakuIdentity,
    ) -> DanmakuResponse {
        let mut collected: Vec<DanmakuItem> = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();
        let mut start: u64 = 0;
        let mut duration: u64 = EFFECTIVE_DURATION_MS;
        let mut empty_pages: usize = 0;
        let mut truncated = false;
        let mut failure = String::new();

        for page in 0..MAX_PAGES {
            if page > 0 {
                tokio::time::sleep(Duration::from_millis(PAGE_GAP_MS)).await;
            }

            let payload = match self
                .request_window(vid, series_id, start, duration, identity)
                .await
            {
                Ok(val) => val,
                Err(err) => {
                    failure = if !collected.is_empty() {
                        "后续弹幕加载中断，已保留已获取的部分".to_string()
                    } else {
                        err
                    };
                    break;
                }
            };

            let parsed = parse_page(&payload, vid);
            if !parsed.items.is_empty() {
                empty_pages = 0;
            } else {
                empty_pages += 1;
            }

            for raw in parsed.items {
                let Some(seconds) = raw.time_seconds else {
                    continue;
                };
                let text = clean_control(&raw.text);
                if text.is_empty() || text.chars().count() > MAX_TEXT_LEN {
                    continue;
                }
                let key = format!("{:.3}|{}", seconds, text);
                if !seen.insert(key) {
                    continue;
                }
                collected.push(DanmakuItem {
                    time: seconds,
                    text,
                    color: raw.color,
                    mode: raw.mode,
                });
                if collected.len() >= MAX_ITEMS {
                    break;
                }
            }

            if collected.len() >= MAX_ITEMS {
                truncated = true;
                break;
            }

            let Some(next_ms) = parsed.next_ms else {
                if parsed.has_more == Some(true) {
                    truncated = true;
                    if collected.is_empty() {
                        failure = "弹幕接口未返回有效分页，请稍后重试".to_string();
                    }
                }
                break;
            };

            if next_ms <= start
                || (next_ms as f64) > MAX_TIME_SECONDS * 1000.0
                || empty_pages >= MAX_EMPTY_PAGES
                || page == MAX_PAGES - 1
            {
                truncated = true;
                if collected.is_empty() {
                    failure = "弹幕接口未返回有效分页，请稍后重试".to_string();
                }
                break;
            }

            start = next_ms;
            duration = duration
                .max(start.saturating_add(EFFECTIVE_DURATION_MS))
                .min(MAX_DURATION_MS);
        }

        collected.sort_by(|a, b| a.time.total_cmp(&b.time));
        finalize(series_id, vid, collected, truncated, &failure)
    }

    async fn request_window(
        &self,
        vid: &str,
        book_id: &str,
        start: u64,
        duration: u64,
        identity: &DanmakuIdentity,
    ) -> Result<Value, String> {
        let start_idx = BEST_DANMAKU_HOST_IDX.load(Ordering::Relaxed) % DANMAKU_EDGE_HOSTS.len();
        let max_attempts = DANMAKU_EDGE_HOSTS.len().min(3);
        let mut last_err = "弹幕接口暂不可用，请稍后重试".to_string();

        for attempt in 0..max_attempts {
            let host_idx = (start_idx + attempt) % DANMAKU_EDGE_HOSTS.len();
            let host = DANMAKU_EDGE_HOSTS[host_idx];
            match self
                .request_window_on_host(host, vid, book_id, start, duration, identity)
                .await
            {
                Ok(payload) => {
                    BEST_DANMAKU_HOST_IDX.store(host_idx, Ordering::Relaxed);
                    return Ok(payload);
                }
                Err(err) => {
                    last_err = err;
                }
            }
        }
        Err(last_err)
    }

    async fn request_window_on_host(
        &self,
        host: &str,
        vid: &str,
        book_id: &str,
        start: u64,
        duration: u64,
        identity: &DanmakuIdentity,
    ) -> Result<Value, String> {
        let stamp_ms = now_ms();
        let stamp = stamp_ms / 1000;
        let mut nonce = [0u8; 11];
        rand::thread_rng().fill_bytes(&mut nonce);

        let raw_query = build_query(stamp_ms, &identity.device_id, &identity.install_id);
        let url = format!("https://{host}/novel/commentapi/comment/list/{vid}/v1/?{raw_query}");
        let sig = sign_comment_headers(&raw_query, stamp, &nonce, "8662");

        let body = json!({
            "comment_source": 601,
            "server_channel": 1000,
            "group_id": vid,
            "group_type": 30,
            "comment_type": 20,
            "sort": 1,
            "count": PAGE_COUNT,
            "cursor": "",
            "aid": 8662,
            "compliance_status": 0,
            "business_param": {
                "book_id": book_id,
                "start_offset_time": start,
                "playlet_item_duration": duration,
                "need_danmaku_guide_type": [1, 3, 4, 2],
            }
        });

        let resp = self
            .client
            .post(&url)
            .header("User-Agent", USER_AGENT)
            .header("Accept", "application/json")
            .header("X-XS-From-Web", "0")
            .header("Sdk-Version", "2")
            .header("Content-Type", "application/json; charset=utf-8")
            .header("Comment-Source", "601")
            .header("Server-Channel", "1000")
            .header("X-Gorgon", &sig.x_gorgon)
            .header("X-Khronos", &sig.x_khronos)
            .header("X-SS-Req-Ticket", &sig.x_ss_req_ticket)
            .header("X-SS-STUB", &sig.x_ss_stub)
            .header("X-Argus", &sig.x_argus)
            .header("X-Ladon", &sig.x_ladon)
            .body(body.to_string())
            .send()
            .await
            .map_err(|e| {
                eprintln!("[Danmaku] request error host={host} vid={vid}: {e:?}");
                if e.is_timeout() {
                    "弹幕接口响应超时，可稍后再试".to_string()
                } else {
                    "弹幕接口暂不可用，请稍后重试".to_string()
                }
            })?;

        let status = resp.status();
        if !status.is_success() {
            eprintln!("[Danmaku] HTTP {} host={host} vid={vid}", status.as_u16());
            return Err(format!(
                "弹幕接口不可用（HTTP {}），请稍后重试",
                status.as_u16()
            ));
        }

        let bytes = resp
            .bytes()
            .await
            .map_err(|e| {
                eprintln!("[Danmaku] read body error host={host} vid={vid}: {e}");
                "弹幕响应读取失败，请稍后重试".to_string()
            })?;
        if bytes.len() > MAX_RESPONSE_BYTES {
            return Err("弹幕响应过大".to_string());
        }

        let payload: Value = serde_json::from_slice(&bytes).map_err(|e| {
            eprintln!("[Danmaku] JSON parse error host={host} vid={vid}: {e}");
            "弹幕接口返回了非 JSON 内容".to_string()
        })?;
        let code_ok = match payload.get("code") {
            Some(Value::Number(n)) => n.as_i64() == Some(0),
            Some(Value::String(s)) => s.trim() == "0",
            _ => false,
        };
        let list_ok = payload
            .get("data")
            .and_then(|d| d.get("data_list"))
            .and_then(|v| v.as_array())
            .is_some();
        if !code_ok || !list_ok {
            eprintln!(
                "[Danmaku] invalid payload host={host} vid={vid}: code={:?}, has_list={list_ok}",
                payload.get("code")
            );
            return Err("弹幕接口响应无效，请稍后重试".to_string());
        }
        Ok(payload)
    }
}

fn finalize(
    series_id: &str,
    vid: &str,
    items: Vec<DanmakuItem>,
    truncated: bool,
    error: &str,
) -> DanmakuResponse {
    let notice = if !error.is_empty() {
        error.to_string()
    } else if truncated {
        format!("弹幕较多，本次仅载入前 {} 条", items.len())
    } else if items.is_empty() {
        "本集暂无弹幕".to_string()
    } else {
        String::new()
    };
    let total = items.len();
    DanmakuResponse {
        success: error.is_empty(),
        source: "official".to_string(),
        series_id: series_id.to_string(),
        episode_id: vid.to_string(),
        items,
        total,
        truncated,
        partial: !error.is_empty() && total > 0,
        error: error.to_string(),
        notice,
    }
}

fn is_valid_danmaku_id(s: &str) -> bool {
    (6..=30).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit())
}

fn is_19_digits(s: &str) -> bool {
    s.len() == 19 && s.bytes().all(|b| b.is_ascii_digit())
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(1_760_000_000_000)
}

// ── Parsing & Normalization ────────────────────────────────────────────────

struct RawParsedItem {
    text: String,
    time_seconds: Option<f64>,
    color: String,
    mode: String,
}

struct ParsedPage {
    items: Vec<RawParsedItem>,
    next_ms: Option<u64>,
    has_more: Option<bool>,
}

fn val_as_text(val: Option<&Value>) -> String {
    match val {
        None | Some(Value::Null) => String::new(),
        Some(Value::Bool(b)) => if *b { "1" } else { "0" }.to_string(),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        Some(other) => other.to_string(),
    }
}

fn parse_int_val(val: Option<&Value>) -> Option<i64> {
    match val {
        Some(Value::Number(n)) => n.as_i64().or_else(|| n.as_u64().map(|u| u as i64)),
        Some(Value::String(s)) => s.trim().parse::<i64>().ok(),
        _ => None,
    }
}

fn to_seconds(val: Option<&Value>) -> Option<f64> {
    let num = match val {
        Some(Value::Number(n)) => n.as_f64()?,
        Some(Value::String(s)) => {
            if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
                return None;
            }
            if s.bytes().filter(|&b| b == b'.').count() > 1 {
                return None;
            }
            s.parse::<f64>().ok()?
        }
        _ => return None,
    };
    if !num.is_finite() {
        return None;
    }
    let seconds = num / 1000.0;
    if !(0.0..=MAX_TIME_SECONDS).contains(&seconds) {
        return None;
    }
    Some(seconds)
}

fn normalize_color(val: Option<&Value>) -> String {
    match val {
        Some(Value::Number(n)) => {
            if let Some(v) = n.as_i64() {
                if v >= 0 {
                    return format!("#{:06X}", (v as u64) & 0xFFFFFF);
                }
            } else if let Some(v) = n.as_f64() {
                if v.is_finite() && v >= 0.0 {
                    return format!("#{:06X}", (v as u64) & 0xFFFFFF);
                }
            }
            "#FFFFFF".to_string()
        }
        Some(Value::String(raw)) => {
            let text = raw.trim();
            if text.is_empty() {
                return "#FFFFFF".to_string();
            }
            if text.len() == 7
                && text.starts_with('#')
                && text[1..].bytes().all(|b| b.is_ascii_hexdigit())
            {
                return text.to_ascii_uppercase();
            }
            if text.len() == 4
                && text.starts_with('#')
                && text[1..].bytes().all(|b| b.is_ascii_hexdigit())
            {
                let mut out = String::with_capacity(7);
                out.push('#');
                for ch in text[1..].chars() {
                    let up = ch.to_ascii_uppercase();
                    out.push(up);
                    out.push(up);
                }
                return out;
            }
            if let Some(hex_part) = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
                if !hex_part.is_empty() && hex_part.bytes().all(|b| b.is_ascii_hexdigit()) {
                    if let Ok(v) = u64::from_str_radix(hex_part, 16) {
                        return format!("#{:06X}", v & 0xFFFFFF);
                    }
                }
                return "#FFFFFF".to_string();
            }
            if text.bytes().all(|b| b.is_ascii_digit()) {
                if let Ok(v) = text.parse::<u64>() {
                    return format!("#{:06X}", v & 0xFFFFFF);
                }
            }
            "#FFFFFF".to_string()
        }
        _ => "#FFFFFF".to_string(),
    }
}

fn normalize_mode(holders: &[Option<&Value>]) -> String {
    for holder in holders.iter().flatten() {
        let Some(obj) = holder.as_object() else {
            continue;
        };
        for key in ["mode", "danmaku_type", "position", "fix_type", "danmaku_position"] {
            if let Some(val) = obj.get(key) {
                if val.is_null() {
                    continue;
                }
                let token = val_as_text(Some(val)).trim().to_ascii_lowercase();
                if matches!(token.as_str(), "top" | "2" | "fix_top" | "顶部") {
                    return "top".to_string();
                }
                if matches!(token.as_str(), "bottom" | "3" | "fix_bottom" | "底部") {
                    return "bottom".to_string();
                }
            }
        }
    }
    "scroll".to_string()
}

fn clean_control(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        let code = ch as u32;
        if code < 0x20 || code == 0x7F || ch == '\u{2028}' || ch == '\u{2029}' {
            out.push(' ');
        } else {
            out.push(ch);
        }
    }
    out.trim().to_string()
}

fn parse_page(payload: &Value, vid: &str) -> ParsedPage {
    let empty = ParsedPage {
        items: Vec::new(),
        next_ms: None,
        has_more: None,
    };
    let Some(data) = payload.get("data").and_then(|v| v.as_object()) else {
        return empty;
    };
    let rows = data
        .get("data_list")
        .and_then(|v| v.as_array())
        .map(|v| v.as_slice())
        .unwrap_or(&[]);

    let mut next_ms: Option<i64> = None;
    let mut has_more: Option<bool> = None;

    if let Some(extra) = data.get("extra").and_then(|v| v.as_object()) {
        if let Some(parsed) = parse_int_val(extra.get("next_query_danmaku_list_time")) {
            next_ms = Some(parsed);
        }
    }

    if let Some(info) = data.get("common_list_info").and_then(|v| v.as_object()) {
        if let Some(flag) = info.get("has_more") {
            match flag {
                Value::Bool(b) => has_more = Some(*b),
                Value::String(s) => {
                    let low = s.trim().to_ascii_lowercase();
                    has_more = Some(matches!(low.as_str(), "1" | "true" | "yes"));
                }
                _ => {
                    let s = val_as_text(Some(flag));
                    if !s.is_empty() {
                        let low = s.trim().to_ascii_lowercase();
                        has_more = Some(!matches!(low.as_str(), "0" | "false" | "no"));
                    }
                }
            }
        }

        let cursor_owned: Option<Value> = match info.get("cursor") {
            Some(Value::String(s)) if s.trim().starts_with('{') => serde_json::from_str(s).ok(),
            Some(v @ Value::Object(_)) => Some(v.clone()),
            _ => None,
        };
        if let Some(cursor_obj) = cursor_owned.as_ref().and_then(|v| v.as_object()) {
            for key in ["end_offset_time", "next_offset_time", "offset"] {
                if let Some(candidate) = parse_int_val(cursor_obj.get(key)) {
                    if next_ms.map_or(true, |cur| candidate > cur) {
                        next_ms = Some(candidate);
                    }
                    break;
                }
            }
        }
    }

    if has_more == Some(false) {
        next_ms = None;
    }

    let mut items = Vec::with_capacity(rows.len());
    for raw in rows {
        let Some(comment) = raw.get("comment") else {
            continue;
        };
        if !comment.is_object() {
            continue;
        }
        let common = comment.get("common");
        let group_id = val_as_text(common.and_then(|c| c.get("group_id")));
        if !group_id.is_empty() && group_id != vid {
            continue;
        }
        if val_as_text(common.and_then(|c| c.get("status"))) != "1" {
            continue;
        }

        let content = common.and_then(|c| c.get("content"));
        let text = val_as_text(content.and_then(|c| c.get("text")));

        let expand = comment.get("expand");
        let time_val = expand
            .and_then(|e| e.get("offset_time"))
            .filter(|v| !v.is_null())
            .or_else(|| comment.get("offset_time").filter(|v| !v.is_null()));

        let mut color_val: Option<&Value> = None;
        for holder in [content, common, expand, Some(comment)] {
            let Some(obj) = holder.and_then(|h| h.as_object()) else {
                continue;
            };
            for key in ["color", "font_color", "text_color", "col"] {
                if let Some(v) = obj.get(key) {
                    if !v.is_null() {
                        color_val = Some(v);
                        break;
                    }
                }
            }
            if color_val.is_some() {
                break;
            }
        }

        items.push(RawParsedItem {
            text,
            time_seconds: to_seconds(time_val),
            color: normalize_color(color_val),
            mode: normalize_mode(&[Some(raw), Some(comment)]),
        });
    }

    let final_next = next_ms.and_then(|v| if v > 0 { Some(v as u64) } else { None });
    ParsedPage {
        items,
        next_ms: final_next,
        has_more,
    }
}

// ── Signing (exact port of danmaku-sign.js) ───────────────────────────────

pub struct CommentSignHeaders {
    pub x_gorgon: String,
    pub x_khronos: String,
    pub x_ss_req_ticket: String,
    pub x_ss_stub: String,
    pub x_argus: String,
    pub x_ladon: String,
}

fn md5_bytes(data: &[u8]) -> [u8; 16] {
    let mut hasher = Md5::new();
    hasher.update(data);
    hasher.finalize().into()
}

fn pad16(data: &[u8]) -> Vec<u8> {
    let padding = 16 - (data.len() % 16);
    let mut out = Vec::with_capacity(data.len() + padding);
    out.extend_from_slice(data);
    out.resize(data.len() + padding, padding as u8);
    out
}

fn push_uvarint(out: &mut Vec<u8>, mut v: u64) {
    loop {
        let byte = (v & 0x7F) as u8;
        v >>= 7;
        if v != 0 {
            out.push(byte | 0x80);
        } else {
            out.push(byte);
            return;
        }
    }
}

fn reverse8(mut v: u8) -> u8 {
    v = ((v & 0xF0) >> 4) | ((v & 0x0F) << 4);
    v = ((v & 0xCC) >> 2) | ((v & 0x33) << 2);
    v = ((v & 0xAA) >> 1) | ((v & 0x55) << 1);
    v
}

pub fn new_device_id() -> String {
    let mut raw_bytes = [0u8; 8];
    rand::thread_rng().fill_bytes(&mut raw_bytes);
    let raw = u64::from_be_bytes(raw_bytes);
    (1_000_000_000_000_000_000u64 + (raw % 8_000_000_000_000_000_000u64)).to_string()
}

fn quote_plus(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 8);
    for &b in input.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-' | b'~') {
            out.push(b as char);
        } else if b == b' ' {
            out.push('+');
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}

pub fn build_query(stamp_ms: u64, device_id: &str, install_id: &str) -> String {
    let ticket = stamp_ms.to_string();
    let mut pairs: Vec<(&str, &str)> = vec![
        ("_rticket", &ticket),
        ("ac", "wifi"),
        ("aid", "8662"),
        ("app_name", "novelread"),
        ("channel", "update_64"),
        ("device_brand", "Redmi"),
        ("device_id", device_id),
        ("device_platform", "android"),
        ("device_type", "25053RT47C"),
        ("dpi", "520"),
        ("iid", install_id),
        ("language", "zh"),
        ("manifest_version_code", "73532"),
        ("os", "android"),
        ("os_api", "36"),
        ("os_version", "16"),
        ("resolution", "1280*2772"),
        ("ssmix", "a"),
        ("update_version_code", "73532"),
        ("version_code", "73532"),
        ("version_name", "7.3.5.32"),
    ];
    pairs.sort_by(|a, b| a.0.cmp(b.0));
    pairs
        .into_iter()
        .map(|(k, v)| format!("{}={}", quote_plus(k), quote_plus(v)))
        .collect::<Vec<_>>()
        .join("&")
}

/// X-Gorgon variant for comment/danmaku API.
/// Note: `box_arr[i] = box_arr[j]` is intentionally assignment (not swap) to match upstream.
pub fn comment_x_gorgon(raw_query: &str, stamp: u64, nonce: &[u8; 11]) -> String {
    let head2 = ((nonce[0] % 7) + 1) << 5;
    let head3 = 0xE0 | (nonce[1] & 0x0F);

    let mut seed = [0u8; 20];
    let digest = md5_bytes(raw_query.as_bytes());
    seed[0..4].copy_from_slice(&digest[0..4]);
    seed[12..16].copy_from_slice(&[0, 1, 7, 4]);
    seed[16..20].copy_from_slice(&(stamp as u32).to_be_bytes());

    let key = [0x4Au8, 0x00, 0x16, head3, 0x47, 0x6C, 0x00, head2];

    let mut box_arr = [0u8; 256];
    for (i, slot) in box_arr.iter_mut().enumerate() {
        *slot = i as u8;
    }
    let mut j: u8 = 0;
    for i in 0..256 {
        j = j.wrapping_add(box_arr[i]).wrapping_add(key[i & 7]);
        box_arr[i] = box_arr[j as usize];
    }

    j = 0;
    for offset in 0..20 {
        let i = (offset + 1) & 0xFF;
        j = j.wrapping_add(box_arr[i]);
        box_arr[i] = box_arr[j as usize];
        let idx = box_arr[i].wrapping_add(box_arr[j as usize]) as usize;
        seed[offset] ^= box_arr[idx];
    }

    for i in 0..20 {
        let next = seed[(i + 1) % 20];
        seed[i] = reverse8(seed[i].rotate_left(4) ^ next) ^ 0xEB;
    }

    let mut out = [0u8; 26];
    out[0..6].copy_from_slice(&[0x84, 0x04, head2, head3, 0x00, 0x00]);
    out[6..26].copy_from_slice(&seed);
    hex::encode(out)
}

pub fn comment_ladon(aid: &str, timestamp: u64, prefix: &[u8; 4]) -> String {
    let mut md5_in = Vec::with_capacity(4 + aid.len());
    md5_in.extend_from_slice(prefix);
    md5_in.extend_from_slice(aid.as_bytes());
    let digest_hex = hex::encode(md5_bytes(&md5_in));
    let d = digest_hex.as_bytes();

    let mut left = u64::from_le_bytes(d[0..8].try_into().unwrap());
    let mut right = u64::from_le_bytes(d[8..16].try_into().unwrap());
    let mut queue = VecDeque::from([
        u64::from_le_bytes(d[16..24].try_into().unwrap()),
        u64::from_le_bytes(d[24..32].try_into().unwrap()),
    ]);

    let mut keys = [0u64; 34];
    for (i, slot) in keys.iter_mut().enumerate() {
        *slot = left;
        let mixed = right.rotate_right(8).wrapping_add(left) ^ (i as u64);
        queue.push_back(mixed);
        left = mixed ^ left.rotate_left(3);
        right = queue.pop_front().unwrap();
    }

    let plain = format!("{timestamp}-1611921764-3019");
    let mut data = pad16(plain.as_bytes());
    for chunk in data.chunks_exact_mut(16) {
        let mut bl = u64::from_le_bytes(chunk[0..8].try_into().unwrap());
        let mut br = u64::from_le_bytes(chunk[8..16].try_into().unwrap());
        for &key in &keys {
            br = key ^ bl.wrapping_add(br.rotate_right(8));
            bl = br ^ bl.rotate_left(3);
        }
        chunk[0..8].copy_from_slice(&bl.to_le_bytes());
        chunk[8..16].copy_from_slice(&br.to_le_bytes());
    }

    let mut out = Vec::with_capacity(4 + data.len());
    out.extend_from_slice(prefix);
    out.extend_from_slice(&data);
    BASE64.encode(out)
}

pub fn comment_argus(raw_query: &str, timestamp: u64, nonce: &[u8; 11]) -> String {
    let mut parts: Vec<u8> = Vec::with_capacity(256);

    let put_varint = |out: &mut Vec<u8>, field: u64, value: u64| {
        push_uvarint(out, field * 8);
        push_uvarint(out, value);
    };
    let put_bytes = |out: &mut Vec<u8>, field: u64, value: &[u8]| {
        push_uvarint(out, field * 8 + 2);
        push_uvarint(out, value.len() as u64);
        out.extend_from_slice(value);
    };

    put_varint(&mut parts, 1, 0x2020_0929u64 * 2);
    put_varint(&mut parts, 2, 2);
    let nonce_u32 = u32::from_le_bytes(nonce[6..10].try_into().unwrap());
    put_varint(&mut parts, 3, nonce_u32 as u64);
    put_bytes(&mut parts, 4, b"3019");
    put_bytes(&mut parts, 6, b"1611921764");
    put_bytes(&mut parts, 7, b"6.8.1.32");
    put_bytes(&mut parts, 8, b"v04.07.01-ml-android");
    put_varint(&mut parts, 9, 135_135_744);
    put_bytes(&mut parts, 10, &[0u8; 8]);
    put_varint(&mut parts, 12, timestamp.wrapping_mul(2));

    let body_hash = sm3(&[0u8; 16]);
    let query_hash = sm3(raw_query.as_bytes());
    put_bytes(&mut parts, 13, &body_hash[..6]);
    put_bytes(&mut parts, 14, &query_hash[..6]);

    let mut nested = vec![0x08u8, 2u8.wrapping_add((nonce[10] % 49).wrapping_mul(2))];
    for field in [2u64, 3, 4] {
        push_uvarint(&mut nested, field * 8);
        push_uvarint(&mut nested, 1_388_734);
    }
    put_bytes(&mut parts, 15, &nested);
    put_bytes(&mut parts, 20, b"none");
    put_varint(&mut parts, 21, 738);

    let mut data = pad16(&parts);

    let mut derive_in = Vec::with_capacity(68);
    derive_in.extend_from_slice(&ARGUS_KEY);
    derive_in.extend_from_slice(&[0x3C, 0xCC, 0x56, 0x7B]);
    derive_in.extend_from_slice(&ARGUS_KEY);
    let derived = sm3(&derive_in);

    let mut rounds = [0u64; 72];
    for i in 0..4 {
        rounds[i] = u64::from_le_bytes(derived[i * 8..i * 8 + 8].try_into().unwrap());
    }
    for i in 4..72 {
        let mut mixed = rounds[i - 1].rotate_right(3) ^ rounds[i - 3];
        mixed ^= mixed.rotate_right(1);
        let bit = (0x3DC9_4C3A_046D_678Bu64 >> ((i - 4) % 62)) & 1;
        rounds[i] = (!rounds[i - 4]) ^ mixed ^ bit ^ 3;
    }

    for chunk in data.chunks_exact_mut(16) {
        let mut left = u64::from_le_bytes(chunk[0..8].try_into().unwrap());
        let mut right = u64::from_le_bytes(chunk[8..16].try_into().unwrap());
        for &round in &rounds {
            let next = left ^ (right.rotate_left(1) & right.rotate_left(8)) ^ right.rotate_left(2) ^ round;
            left = right;
            right = next;
        }
        chunk[0..8].copy_from_slice(&left.to_le_bytes());
        chunk[8..16].copy_from_slice(&right.to_le_bytes());
    }

    let xor = [0xD0u8, 0x4F, 0xFD, 0xFF, 0xD0, 0x4F, 0xFD, 0xFF];
    for (i, b) in data.iter_mut().enumerate() {
        *b ^= xor[i % 8];
    }

    let mut reversed = Vec::with_capacity(8 + data.len());
    reversed.extend_from_slice(&xor);
    reversed.extend_from_slice(&data);
    reversed.reverse();

    let mut container_raw = Vec::with_capacity(9 + reversed.len() + 2);
    container_raw.extend_from_slice(&[0xA6, 0xE7, 0x83, 0xEE, 0x70, 0x01, 0x10, 0x09, 0x18]);
    container_raw.extend_from_slice(&reversed);
    container_raw.extend_from_slice(&[0x56, 0x7B]);
    let mut container = pad16(&container_raw);

    let aes_key = md5_bytes(&ARGUS_KEY[..16]);
    let aes_iv = md5_bytes(&ARGUS_KEY[16..]);
    let enc = Aes128CbcEnc::new((&aes_key).into(), (&aes_iv).into());
    let plain_len = container.len();
    enc.encrypt_padded_mut::<NoPadding>(&mut container, plain_len)
        .expect("container is already padded to 16-byte multiple");

    let mut out = Vec::with_capacity(2 + container.len());
    out.extend_from_slice(&[0x3C, 0xCC]);
    out.extend_from_slice(&container);
    BASE64.encode(out)
}

pub fn sign_comment_headers(
    raw_query: &str,
    stamp: u64,
    nonce: &[u8; 11],
    aid: &str,
) -> CommentSignHeaders {
    let prefix: [u8; 4] = nonce[2..6].try_into().unwrap();
    CommentSignHeaders {
        x_gorgon: comment_x_gorgon(raw_query, stamp, nonce),
        x_khronos: stamp.to_string(),
        x_ss_req_ticket: (stamp.saturating_mul(1000)).to_string(),
        x_ss_stub: String::new(),
        x_argus: comment_argus(raw_query, stamp, nonce),
        x_ladon: comment_ladon(aid, stamp, &prefix),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn golden_sign_vectors_match_reference_byte_for_byte() {
        struct Vector<'a> {
            aid: &'a str,
            device_id: &'a str,
            install_id: &'a str,
            nonce_hex: &'a str,
            raw_query: &'a str,
            stamp: u64,
            stamp_ms: u64,
            x_argus: &'a str,
            x_gorgon: &'a str,
            x_khronos: &'a str,
            x_ladon: &'a str,
            x_ss_req_ticket: &'a str,
            x_ss_stub: &'a str,
        }

        let vectors = [
            Vector {
                aid: "8662",
                device_id: "1000000000000000001",
                install_id: "1000000000000000002",
                nonce_hex: "000102030405060708090a",
                raw_query: "_rticket=1760000000000&ac=wifi&aid=8662&app_name=novelread&channel=update_64&device_brand=Redmi&device_id=1000000000000000001&device_platform=android&device_type=25053RT47C&dpi=520&iid=1000000000000000002&language=zh&manifest_version_code=73532&os=android&os_api=36&os_version=16&resolution=1280%2A2772&ssmix=a&update_version_code=73532&version_code=73532&version_name=7.3.5.32",
                stamp: 1_760_000_000,
                stamp_ms: 1_760_000_000_000,
                x_argus: "PMxPj+JImxTKEfQuAsVmWpqWTSj7R16GjxCNw6yFwXz58GKP+HSxYu5VuI1vP9kqov5qlIXLiIdt0Xi6gzYWYn42PIWMmB1Eq+g5I5HBY1u/qVspZOiCnF3lb3NwSaf/5AVMwBUiPar9edA1dlgxB1+B7rlORSoCB0f92VPI2IehS/Pk1p5xtQ+NF8D5jYCLhlUKpHn0piEVcsuYT+1XAR0l",
                x_gorgon: "840420e10000ee52c7fcfe74163888622f1454edf8e8dae53a05",
                x_khronos: "1760000000",
                x_ladon: "AgMEBS29hQm9XaB7/y1OxfhGK1qUXoV+4yYWolKDMC0DpDXW",
                x_ss_req_ticket: "1760000000000",
                x_ss_stub: "",
            },
            Vector {
                aid: "8662",
                device_id: "1000000000000000001",
                install_id: "1000000000000000002",
                nonce_hex: "ffffffffffffffffffffff",
                raw_query: "_rticket=1760000001000&ac=wifi&aid=8662&app_name=novelread&channel=update_64&device_brand=Redmi&device_id=1000000000000000001&device_platform=android&device_type=25053RT47C&dpi=520&iid=1000000000000000002&language=zh&manifest_version_code=73532&os=android&os_api=36&os_version=16&resolution=1280%2A2772&ssmix=a&update_version_code=73532&version_code=73532&version_name=7.3.5.32",
                stamp: 1_760_000_001,
                stamp_ms: 1_760_000_001_000,
                x_argus: "PMxhgUKIXtho/6stSub0VASKJDoVY13IeJ5USEZ0fLHWQSNV6jZGdLK8DH8WjJFlgvQacqtv8U+BeivejDi50SA0Uu9ykghibgDv4dcAX63bc650wB5axKQzru8DuMpoP+vgjpGuQSfvk99/zSyJWtJPIvBq2d1rQ4bZNLmpiGgOkSIMCZJgAGS8I/KGEdD/CDE1r0HjhZLiAgORHb6easrYz469gXepb3mwKYnlu5Xwkw==",
                x_gorgon: "840480ef000032234e1a1d9a0de59c853b6eb322783462ae234a",
                x_khronos: "1760000001",
                x_ladon: "/////7G1jZs98FBscf/otWzYeEcnbYtXWmaqLP6kwG9zrBOb",
                x_ss_req_ticket: "1760000001000",
                x_ss_stub: "",
            },
            Vector {
                aid: "8662",
                device_id: "1000000000000000001",
                install_id: "1000000000000000002",
                nonce_hex: "deadbeefcafebabe001122",
                raw_query: "_rticket=1234567890123&ac=wifi&aid=8662&app_name=novelread&channel=update_64&device_brand=Redmi&device_id=1000000000000000001&device_platform=android&device_type=25053RT47C&dpi=520&iid=1000000000000000002&language=zh&manifest_version_code=73532&os=android&os_api=36&os_version=16&resolution=1280%2A2772&ssmix=a&update_version_code=73532&version_code=73532&version_name=7.3.5.32",
                stamp: 1_234_567_890,
                stamp_ms: 1_234_567_890_123,
                x_argus: "PMxhgUKIXtho/6stSub0VASKJDoVY13IeJ5USEZ0fLHWQWONMmiFfar3LbXzkvVTXoNAJEkEbNwQDtREHnW9lbGMIAv2bnNbcTHnNUHIAsvTWaR5BJbmcKcRWcAg55xvS13Son3BpTIC65Me/gxaAhZ9LEkXV6kSdh3tgmsDFg98RZ8jSITQFqO1h2wCQi0k8mZ0OCLY1ws0cOy0/CVQXJG6Ku6ZNq4wWfZwEpqJ9+KMRQ==",
                x_gorgon: "8404c0ed00006cb6a15163c4f9cae2c95e37a99fa63b92d530f6",
                x_khronos: "1234567890",
                x_ladon: "vu/K/pCLBNYcyp3ids3I6SkopCRHtQHeOEcUJvZBJJvXOMF3",
                x_ss_req_ticket: "1234567890000",
                x_ss_stub: "",
            },
        ];

        for v in &vectors {
            let query = build_query(v.stamp_ms, v.device_id, v.install_id);
            assert_eq!(query, v.raw_query, "raw_query mismatch for {}", v.stamp_ms);

            let nonce_vec = hex::decode(v.nonce_hex).unwrap();
            let nonce: [u8; 11] = nonce_vec.try_into().unwrap();
            let headers = sign_comment_headers(v.raw_query, v.stamp, &nonce, v.aid);

            assert_eq!(headers.x_gorgon, v.x_gorgon, "x_gorgon mismatch");
            assert_eq!(headers.x_ladon, v.x_ladon, "x_ladon mismatch");
            assert_eq!(headers.x_argus, v.x_argus, "x_argus mismatch");
            assert_eq!(headers.x_khronos, v.x_khronos);
            assert_eq!(headers.x_ss_req_ticket, v.x_ss_req_ticket);
            assert_eq!(headers.x_ss_stub, v.x_ss_stub);
        }
    }

    #[test]
    fn device_id_is_19_digits_and_random() {
        let a = new_device_id();
        let b = new_device_id();
        assert!(is_19_digits(&a));
        assert!(is_19_digits(&b));
        assert_ne!(a, b);
    }

    #[test]
    fn parse_page_filters_status_group_and_reads_cursor() {
        let payload = json!({
            "code": 0,
            "data": {
                "extra": {},
                "common_list_info": {
                    "has_more": true,
                    "cursor": "{\"end_offset_time\": 12500}"
                },
                "data_list": [
                    {
                        "comment": {
                            "common": {
                                "group_id": "999888777",
                                "status": 1,
                                "content": { "text": "好看[笑哭]\n", "color": 16724787 }
                            },
                            "expand": { "offset_time": 4200 }
                        }
                    },
                    {
                        "comment": {
                            "common": {
                                "group_id": "999888777",
                                "status": 2,
                                "content": { "text": "待审核应丢弃" }
                            },
                            "expand": { "offset_time": 5000 }
                        }
                    },
                    {
                        "comment": {
                            "common": {
                                "group_id": "111222333",
                                "status": 1,
                                "content": { "text": "别集弹幕应丢弃" }
                            },
                            "expand": { "offset_time": 6000 }
                        }
                    }
                ]
            }
        });

        let parsed = parse_page(&payload, "999888777");
        assert_eq!(parsed.items.len(), 1);
        assert_eq!(clean_control(&parsed.items[0].text), "好看[笑哭]");
        assert_eq!(parsed.items[0].time_seconds, Some(4.2));
        assert_eq!(parsed.items[0].color, "#FF3333");
        assert_eq!(parsed.items[0].mode, "scroll");
        assert_eq!(parsed.next_ms, Some(12_500));
        assert_eq!(parsed.has_more, Some(true));
    }

    #[test]
    fn normalize_color_handles_hex_int_and_invalid() {
        assert_eq!(normalize_color(Some(&json!("#abc"))), "#AABBCC");
        assert_eq!(normalize_color(Some(&json!("#ff3b5c"))), "#FF3B5C");
        assert_eq!(normalize_color(Some(&json!("0x00ff00"))), "#00FF00");
        assert_eq!(normalize_color(Some(&json!(255))), "#0000FF");
        assert_eq!(normalize_color(Some(&json!("bad"))), "#FFFFFF");
        assert_eq!(normalize_color(None), "#FFFFFF");
    }

    #[tokio::test]
    #[ignore]
    async fn live_fetch_danmaku_e2e() {
        let mgr = DanmakuManager::new(None);
        let res = mgr.fetch("7503745441910017049", "7503780574541122622", true).await;
        println!(
            "[LIVE_DANMAKU] success={} total={} error={:?} notice={:?} sample={:?}",
            res.success,
            res.total,
            res.error,
            res.notice,
            res.items.iter().take(3).collect::<Vec<_>>()
        );
        assert!(res.success, "expected success, got error: {}", res.error);
        assert!(res.total > 0, "expected >0 danmaku items");
    }
}
