// SPDX-License-Identifier: GPL-3.0-only
// Anonymous playback device registration (ttEncrypt) ported from hongguo-drama/src/native/playback-device.js.

use aes::cipher::{block_padding::Pkcs7, BlockEncryptMut, KeyIvInit};
use flate2::{write::GzEncoder, Compression};
use md5::{Digest as _, Md5};
use rand::RngCore;
use reqwest::Client;
use serde::Serialize;
use serde_json::Value;
use sha2::{Digest as _, Sha512};
use std::io::Write;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::sync::Mutex;
use uuid::Uuid;

type Aes128CbcEnc = cbc::Encryptor<aes::Aes128>;

static BEST_REGISTER_HOST_IDX: AtomicUsize = AtomicUsize::new(0);

const REGISTER_HOSTS: &[&str] = &[
    "log5-applog-lf.fqnovel.com",
    "log5-applog-hl.fqnovel.com",
    "log3-applog-hl.fqnovel.com",
    "log3-applog-lf.fqnovel.com",
];
const REGISTER_PATH_QUERY: &str = "/service/2/device_register/?tt_data=a&cronet_version=8d40f833_2026-03-03&ttnet_version=4.2.243.31-douyin&use_store_region_cookie=1";
const KDF_SALT_HEX: &str = "4dd4c2e6b83162090e52b3c7a6733ba41cb2462b829ab58a196b39db57177524f49baf7f08e8d68d26a72e37c1a95a2f1f05a51892aef2949732b62a38aadd58";

#[derive(Debug, Clone, Copy)]
pub struct DeviceProfile {
    pub device_model: &'static str,
    pub device_brand: &'static str,
    pub device_manufacturer: &'static str,
    pub os_version: &'static str,
    pub os_api: u32,
    pub density_dpi: u32,
    pub resolution: &'static str,
    pub rom: &'static str,
    pub rom_version: &'static str,
    pub build_id: &'static str,
}

pub const DEVICE_PROFILES: &[DeviceProfile] = &[
    DeviceProfile {
        device_model: "25053RT47C",
        device_brand: "Redmi",
        device_manufacturer: "Redmi",
        os_version: "16",
        os_api: 36,
        density_dpi: 520,
        resolution: "1280x2772",
        rom: "eng.root.20231116.160340",
        rom_version: "W528JS release-keys",
        build_id: "BP2A.250605.031.A3",
    },
    DeviceProfile {
        device_model: "24117RK2CC",
        device_brand: "Xiaomi",
        device_manufacturer: "Xiaomi",
        os_version: "15",
        os_api: 35,
        density_dpi: 480,
        resolution: "1440x3200",
        rom: "V816.0.12.0.VOKCNXM",
        rom_version: "AQ3A.240829.003 release-keys",
        build_id: "AQ3A.240829.003",
    },
    DeviceProfile {
        device_model: "PKB110",
        device_brand: "OPPO",
        device_manufacturer: "OPPO",
        os_version: "15",
        os_api: 35,
        density_dpi: 480,
        resolution: "1264x2780",
        rom: "PKB110_15.0.0.401",
        rom_version: "AP3A.240617.008 release-keys",
        build_id: "AP3A.240617.008",
    },
    DeviceProfile {
        device_model: "V2405A",
        device_brand: "vivo",
        device_manufacturer: "vivo",
        os_version: "15",
        os_api: 35,
        density_dpi: 480,
        resolution: "1260x2800",
        rom: "PD2405_A_15.0.9.5",
        rom_version: "AP3A.240905.015 release-keys",
        build_id: "AP3A.240905.015",
    },
    DeviceProfile {
        device_model: "PTP-AN10",
        device_brand: "HONOR",
        device_manufacturer: "HONOR",
        os_version: "15",
        os_api: 35,
        density_dpi: 480,
        resolution: "1280x2800",
        rom: "MagicOS 9.0.0.145",
        rom_version: "HONORPTP-AN10 release-keys",
        build_id: "HONORPTP-AN10",
    },
    DeviceProfile {
        device_model: "PJZ110",
        device_brand: "OnePlus",
        device_manufacturer: "OnePlus",
        os_version: "15",
        os_api: 35,
        density_dpi: 560,
        resolution: "1440x3168",
        rom: "PJZ110_15.0.0.305",
        rom_version: "AP3A.240617.008 release-keys",
        build_id: "AP3A.240617.008",
    },
    DeviceProfile {
        device_model: "24122RMC7C",
        device_brand: "Redmi",
        device_manufacturer: "Xiaomi",
        os_version: "15",
        os_api: 35,
        density_dpi: 520,
        resolution: "1440x3200",
        rom: "OS2.0.10.0.VOMCNXM",
        rom_version: "AQ3A.240829.003 release-keys",
        build_id: "AQ3A.240829.003",
    },
    DeviceProfile {
        device_model: "BVL-AN16",
        device_brand: "HONOR",
        device_manufacturer: "HONOR",
        os_version: "15",
        os_api: 35,
        density_dpi: 480,
        resolution: "1280x2800",
        rom: "MagicOS 9.0.0.152",
        rom_version: "HONORBVL-AN16 release-keys",
        build_id: "HONORBVL-AN16",
    },
];

#[derive(Debug, Clone)]
pub struct DeviceIdentity {
    pub device_id: String,
    pub iid: String,
    pub cdid: String,
    pub profile: DeviceProfile,
}

impl DeviceIdentity {
    pub fn user_agent(&self, version_code: &str) -> String {
        format!(
            "com.phoenix.read/{} (Linux; U; Android {}; zh_CN; {}; Build/{}; Cronet/TTNetVersion:04657795 2026-01-23 QuicVersion:c67e9834 2025-09-08)",
            version_code, self.profile.os_version, self.profile.device_model, self.profile.build_id
        )
    }
}

pub struct DeviceManager {
    cursor: AtomicUsize,
    current: Mutex<Option<DeviceIdentity>>,
    retry_after: Mutex<Option<Instant>>,
}

impl DeviceManager {
    pub fn new() -> Self {
        Self {
            cursor: AtomicUsize::new(0),
            current: Mutex::new(None),
            retry_after: Mutex::new(None),
        }
    }

    fn pick_profile(&self, rotate: bool) -> DeviceProfile {
        let idx = if rotate {
            self.cursor.fetch_add(1, Ordering::Relaxed) + 1
        } else {
            self.cursor.load(Ordering::Relaxed)
        };
        DEVICE_PROFILES[idx % DEVICE_PROFILES.len()]
    }

    pub async fn get_or_register(&self, client: &Client) -> Result<DeviceIdentity, String> {
        {
            let guard = self.current.lock().await;
            if let Some(id) = guard.as_ref() {
                return Ok(id.clone());
            }
        }
        self.register(client, false).await
    }

    pub async fn rotate(&self, client: &Client) -> Result<DeviceIdentity, String> {
        {
            let mut guard = self.current.lock().await;
            *guard = None;
        }
        self.register(client, true).await
    }

    pub async fn register(
        &self,
        client: &Client,
        rotate: bool,
    ) -> Result<DeviceIdentity, String> {
        let mut current_guard = self.current.lock().await;
        if !rotate {
            if let Some(id) = current_guard.as_ref() {
                return Ok(id.clone());
            }
        }

        {
            let retry_guard = self.retry_after.lock().await;
            if let Some(until) = *retry_guard {
                if Instant::now() < until {
                    return Err("匿名播放设备注册冷却中，请稍后重试".to_string());
                }
            }
        }

        let profile = self.pick_profile(rotate);
        match register_once(client, profile).await {
            Ok(identity) => {
                *self.retry_after.lock().await = None;
                *current_guard = Some(identity.clone());
                Ok(identity)
            }
            Err(err) => {
                *self.retry_after.lock().await = Some(Instant::now() + Duration::from_secs(1));
                Err(err)
            }
        }
    }
}

fn response_id(resp: &Value, name: &str) -> Option<String> {
    let str_key = format!("{name}_str");
    let candidate = resp
        .get(&str_key)
        .filter(|v| !v.is_null() && v.as_str() != Some(""))
        .or_else(|| resp.get(name))?;

    let s = if let Some(v) = candidate.as_str() {
        v.to_string()
    } else if let Some(n) = candidate.as_u64() {
        if n == 0 {
            return None;
        }
        n.to_string()
    } else {
        return None;
    };

    if !s.is_empty()
        && s.len() <= 30
        && s.bytes().all(|b| b.is_ascii_digit())
        && s.bytes().any(|b| b != b'0')
    {
        Some(s)
    } else {
        None
    }
}

async fn register_once(client: &Client, profile: DeviceProfile) -> Result<DeviceIdentity, String> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(1_700_000_000_000);
    let cdid = Uuid::new_v4().to_string();
    let mut openudid_bytes = [0u8; 8];
    rand::thread_rng().fill_bytes(&mut openudid_bytes);
    let openudid = hex::encode(openudid_bytes);

    #[derive(Serialize)]
    struct CustomHeader {
        account_region_src: &'static str,
        account_region: &'static str,
        host_bit: u32,
        dragon_device_type: &'static str,
    }

    #[derive(Serialize)]
    struct RegisterHeader<'a> {
        display_name: &'static str,
        update_version_code: u32,
        manifest_version_code: u32,
        app_version_minor: &'static str,
        aid: u32,
        channel: &'static str,
        package: &'static str,
        app_version: &'static str,
        version_code: u32,
        sdk_version: &'static str,
        sdk_target_version: u32,
        git_hash: &'static str,
        os: &'static str,
        os_version: &'static str,
        os_api: u32,
        device_model: &'static str,
        device_brand: &'static str,
        device_manufacturer: &'static str,
        cpu_abi: &'static str,
        release_build: &'static str,
        density_dpi: u32,
        display_density: &'static str,
        resolution: &'static str,
        language: &'static str,
        timezone: i32,
        access: &'static str,
        not_request_sender: u32,
        carrier: &'static str,
        mcc_mnc: &'static str,
        rom: &'static str,
        rom_version: &'static str,
        cdid: &'a str,
        sig_hash: &'static str,
        openudid: &'a str,
        clientudid: String,
        ipv6_list: Vec<String>,
        region: &'static str,
        tz_name: &'static str,
        tz_offset: i32,
        sim_region: &'static str,
        sim_serial_number: Vec<String>,
        oaid_may_support: bool,
        req_id: String,
        device_platform: &'static str,
        custom: CustomHeader,
        pre_installed_channel: &'static str,
        apk_first_install_time: u64,
        is_system_app: u32,
        sdk_flavor: &'static str,
        guest_mode: u32,
    }

    #[derive(Serialize)]
    struct RegisterPayload<'a> {
        magic_tag: &'static str,
        header: RegisterHeader<'a>,
        _gen_time: u64,
    }

    let payload = RegisterPayload {
        magic_tag: "ss_app_log",
        header: RegisterHeader {
            display_name: "红果免费短剧",
            update_version_code: 73932,
            manifest_version_code: 73932,
            app_version_minor: "7.3.9.32",
            aid: 8662,
            channel: "update_64",
            package: "com.phoenix.read",
            app_version: "7.3.9.32",
            version_code: 73932,
            sdk_version: "3.7.0-rc.34-fanqie-xiaoshuo",
            sdk_target_version: 29,
            git_hash: "3a88f4e",
            os: "Android",
            os_version: profile.os_version,
            os_api: profile.os_api,
            device_model: profile.device_model,
            device_brand: profile.device_brand,
            device_manufacturer: profile.device_manufacturer,
            cpu_abi: "arm64-v8a",
            release_build: "b5e187f",
            density_dpi: profile.density_dpi,
            display_density: "mdpi",
            resolution: profile.resolution,
            language: "zh",
            timezone: 8,
            access: "wifi",
            not_request_sender: 0,
            carrier: "CHINA MOBILE",
            mcc_mnc: "46000",
            rom: profile.rom,
            rom_version: profile.rom_version,
            cdid: &cdid,
            sig_hash: "56a962410c494bbaf0b58dba20cae56f",
            openudid: &openudid,
            clientudid: Uuid::new_v4().to_string(),
            ipv6_list: Vec::new(),
            region: "CN",
            tz_name: "Asia/Shanghai",
            tz_offset: 28800,
            sim_region: "cn",
            sim_serial_number: Vec::new(),
            oaid_may_support: false,
            req_id: Uuid::new_v4().to_string(),
            device_platform: "android",
            custom: CustomHeader {
                account_region_src: "fallback",
                account_region: "cn",
                host_bit: 64,
                dragon_device_type: "phone",
            },
            pre_installed_channel: "",
            apk_first_install_time: now,
            is_system_app: 0,
            sdk_flavor: "china",
            guest_mode: 0,
        },
        _gen_time: now,
    };

    let raw_json = serde_json::to_vec(&payload).map_err(|e| e.to_string())?;
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(&raw_json).map_err(|e| e.to_string())?;
    let compressed = encoder.finish().map_err(|e| e.to_string())?;

    let mut random_key = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut random_key);
    let salt = hex::decode(KDF_SALT_HEX).expect("valid salt");

    let h1 = Sha512::digest(random_key);
    let mut kdf_in = Vec::with_capacity(h1.len() + salt.len());
    kdf_in.extend_from_slice(&h1);
    kdf_in.extend_from_slice(&salt);
    let derived = Sha512::digest(&kdf_in);

    let comp_hash = Sha512::digest(&compressed);
    let mut plaintext = Vec::with_capacity(comp_hash.len() + compressed.len() + 16);
    plaintext.extend_from_slice(&comp_hash);
    plaintext.extend_from_slice(&compressed);
    let pt_len = plaintext.len();
    plaintext.resize(pt_len + 16, 0);

    let key: [u8; 16] = derived[0..16].try_into().unwrap();
    let iv: [u8; 16] = derived[16..32].try_into().unwrap();
    let encrypted = Aes128CbcEnc::new(&key.into(), &iv.into())
        .encrypt_padded_mut::<Pkcs7>(&mut plaintext, pt_len)
        .map_err(|e| format!("ttEncrypt 加密失败: {e}"))?;

    let mut body = Vec::with_capacity(6 + 32 + encrypted.len());
    body.extend_from_slice(&[0x74, 0x63, 0x05, 0x10, 0x00, 0x00]);
    body.extend_from_slice(&random_key);
    body.extend_from_slice(encrypted);

    let stub = hex::encode_upper(Md5::digest(&body));
    let ua = format!(
        "com.phoenix.read/72232 (Linux; U; Android {}; zh_CN; {}; Build/{})",
        profile.os_version, profile.device_model, profile.build_id
    );

    let start_idx = BEST_REGISTER_HOST_IDX.load(Ordering::Relaxed) % REGISTER_HOSTS.len();
    let mut last_err = "匿名设备注册失败".to_string();

    for attempt in 0..REGISTER_HOSTS.len() {
        let host_idx = (start_idx + attempt) % REGISTER_HOSTS.len();
        let host = REGISTER_HOSTS[host_idx];
        let url = format!("https://{host}{REGISTER_PATH_QUERY}");

        let resp = match client
            .post(&url)
            .timeout(Duration::from_secs(6))
            .header("User-Agent", &ua)
            .header("Accept", "application/json")
            .header("Content-Type", "application/octet-stream;tt-data=a")
            .header("log-encode-type", "gzip")
            .header("x-ss-dp", "8662")
            .header("x-ss-req-ticket", now.to_string())
            .header("x-vc-bdturing-sdk-version", "4.0.3.cn")
            .header("lc", "101")
            .header("sdk-version", "2")
            .header("passport-sdk-version", "5051452")
            .header("x-neptune", "-8|50:51:59:30:40:47:49:39")
            .header("x-ss-stub", &stub)
            .body(body.clone())
            .send()
            .await
        {
            Ok(r) => r,
            Err(e) => {
                eprintln!("[DeviceRegister] network error on {host}: {e}");
                last_err = format!("匿名设备注册网络失败 ({host}): {e}");
                continue;
            }
        };

        if !resp.status().is_success() {
            last_err = format!("匿名设备注册 HTTP {} ({host})", resp.status());
            continue;
        }

        let text = match super::read_response_limited(resp, 2 * 1024 * 1024, "设备注册响应").await {
            Ok(bytes) => match String::from_utf8(bytes) {
                Ok(text) => text,
                Err(_) => {
                    last_err = format!("设备注册响应不是有效 UTF-8 ({host})");
                    continue;
                }
            },
            Err(e) => {
                last_err = format!("读取设备注册响应失败 ({host}): {e}");
                continue;
            }
        };
        let json: Value = match serde_json::from_str(&text) {
            Ok(v) => v,
            Err(e) => {
                last_err = format!("解析设备注册响应失败 ({host}): {e}");
                continue;
            }
        };

        let code = json
            .get("code")
            .or_else(|| json.get("Code"))
            .and_then(|v| v.as_i64())
            .unwrap_or(0);
        if code != 0 {
            last_err = format!("匿名设备注册被拒绝 (code={code})");
            continue;
        }

        let Some(device_id) = response_id(&json, "device_id") else {
            last_err = "设备注册响应缺少 device_id".to_string();
            continue;
        };
        let Some(iid) = response_id(&json, "install_id") else {
            last_err = "设备注册响应缺少 install_id".to_string();
            continue;
        };

        BEST_REGISTER_HOST_IDX.store(host_idx, Ordering::Relaxed);
        return Ok(DeviceIdentity {
            device_id,
            iid,
            cdid,
            profile,
        });
    }

    Err(last_err)
}
