// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 delaolao

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};

pub const DEFAULT_WIDTH: f64 = 1280.0;
pub const DEFAULT_HEIGHT: f64 = 720.0;
pub const MIN_MAIN_WIDTH: f64 = 380.0;
pub const MIN_MAIN_HEIGHT: f64 = 600.0;
pub const MINI_WIDTH: f64 = 270.0;
pub const MINI_HEIGHT: f64 = 480.0;
pub const MINI_LAND_WIDTH: f64 = 480.0;
pub const MINI_LAND_HEIGHT: f64 = 270.0;
const BOUNDS_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedBounds {
    pub width: f64,
    pub height: f64,
    pub x: Option<i32>,
    pub y: Option<i32>,
    #[serde(default)]
    pub bounds_version: u32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Preferences {
    #[serde(default)]
    mini_autohide: bool,
    #[serde(default)]
    window_theme: Option<String>,
}

impl Default for SavedBounds {
    fn default() -> Self {
        Self {
            width: DEFAULT_WIDTH,
            height: DEFAULT_HEIGHT,
            x: None,
            y: None,
            bounds_version: BOUNDS_VERSION,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MiniEpisodeItem {
    pub vid: String,
    pub vid_index: u32,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub duration: u64,
    #[serde(default)]
    pub locked: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MiniSession {
    pub series_id: String,
    #[serde(default)]
    pub series_title: String,
    #[serde(default)]
    pub episodes: Vec<MiniEpisodeItem>,
    #[serde(default)]
    pub current_index: usize,
    #[serde(default)]
    pub current_time: f64,
    #[serde(default = "default_quality")]
    pub preferred_quality: String,
    #[serde(default = "default_rate")]
    pub playback_rate: f64,
    #[serde(default = "default_true")]
    pub auto_next: bool,
    #[serde(default = "default_true")]
    pub muted: bool,
    #[serde(default = "default_volume")]
    pub volume: f64,
    #[serde(default)]
    pub session_id: u64,
}

fn default_quality() -> String {
    "auto".to_string()
}

fn default_rate() -> f64 {
    1.0
}

fn default_true() -> bool {
    true
}

fn default_volume() -> f64 {
    1.0
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MiniProgressUpdate {
    pub series_id: String,
    pub vid: String,
    pub vid_index: u32,
    pub current_time: f64,
    #[serde(default)]
    pub preferred_quality: Option<String>,
    #[serde(default)]
    pub playback_rate: Option<f64>,
    #[serde(default)]
    pub auto_next: Option<bool>,
    #[serde(default)]
    pub muted: Option<bool>,
    #[serde(default)]
    pub volume: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DesktopStateSnapshot {
    pub always_on_top: bool,
    pub mini_mode: bool,
    pub mini_pin: bool,
    pub mini_landscape: bool,
    pub mini_autohide: bool,
    pub platform: String,
    pub version: String,
}

#[derive(Debug, Clone)]
pub struct InnerState {
    pub always_on_top: bool,
    pub mini_mode: bool,
    pub mini_pin: bool,
    pub mini_landscape: bool,
    pub mini_autohide: bool,
    pub mini_hidden_by_hover: bool,
    pub mini_rect: Option<(i32, i32, i32, i32)>,
    pub mini_grace_until: Option<Instant>,
    pub mini_session: Option<MiniSession>,
    pub mini_session_seq: u64,
    pub last_mini_progress: Option<MiniProgressUpdate>,
    pub normal_bounds: SavedBounds,
    pub last_bounds_save: Option<Instant>,
    pub window_theme: Option<String>,
}

pub struct AppState {
    pub inner: Mutex<InnerState>,
    pub is_quitting: AtomicBool,
}

impl AppState {
    pub fn load(app: &AppHandle) -> Self {
        let normal_bounds = state_file_path(app)
            .and_then(|p| fs::read_to_string(p).ok())
            .and_then(|raw| serde_json::from_str::<SavedBounds>(&raw).ok())
            .map(sanitize_bounds)
            .unwrap_or_default();
        let preferences = preferences_file_path(app)
            .and_then(|p| fs::read_to_string(p).ok())
            .and_then(|raw| serde_json::from_str::<Preferences>(&raw).ok())
            .unwrap_or_default();

        Self {
            inner: Mutex::new(InnerState {
                always_on_top: false,
                mini_mode: false,
                mini_pin: true,
                mini_landscape: false,
                mini_autohide: preferences.mini_autohide,
                mini_hidden_by_hover: false,
                mini_rect: None,
                mini_grace_until: None,
                mini_session: None,
                mini_session_seq: 0,
                last_mini_progress: None,
                normal_bounds,
                last_bounds_save: None,
                window_theme: preferences.window_theme.clone(),
            }),
            is_quitting: AtomicBool::new(false),
        }
    }

    pub fn snapshot(&self) -> DesktopStateSnapshot {
        let guard = self.inner.lock().unwrap();
        DesktopStateSnapshot {
            always_on_top: guard.always_on_top,
            mini_mode: guard.mini_mode,
            mini_pin: guard.mini_pin,
            mini_landscape: guard.mini_landscape,
            mini_autohide: guard.mini_autohide,
            platform: std::env::consts::OS.to_string(),
            version: env!("CARGO_PKG_VERSION").to_string(),
        }
    }

    pub fn save_bounds(&self, app: &AppHandle) {
        let bounds = {
            let guard = self.inner.lock().unwrap();
            guard.normal_bounds.clone()
        };
        if let Some(path) = state_file_path(app) {
            if let Some(parent) = path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            if let Ok(json) = serde_json::to_string_pretty(&bounds) {
                let _ = fs::write(path, json);
            }
        }
    }

    /// Saves window bounds at most once per `min_interval`.
    /// The final position is still persisted on close/exit by the callers of `save_bounds`.
    pub fn save_bounds_throttled(&self, app: &AppHandle, min_interval: Duration) {
        let due = {
            let mut guard = self.inner.lock().unwrap();
            match guard.last_bounds_save {
                Some(previous) if previous.elapsed() < min_interval => false,
                _ => {
                    guard.last_bounds_save = Some(Instant::now());
                    true
                }
            }
        };
        if due {
            self.save_bounds(app);
        }
    }

    pub fn save_preferences(&self, app: &AppHandle) {
        let preferences = {
            let guard = self.inner.lock().unwrap();
            Preferences {
                mini_autohide: guard.mini_autohide,
                window_theme: guard.window_theme.clone(),
            }
        };
        let Some(path) = preferences_file_path(app) else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(&preferences) {
            let _ = fs::write(path, json);
        }
    }

    pub fn window_theme(&self) -> Option<String> {
        self.inner.lock().unwrap().window_theme.clone()
    }

    pub fn set_window_theme(&self, theme: &str) {
        self.inner.lock().unwrap().window_theme = Some(theme.to_string());
    }
}

fn state_file_path(app: &AppHandle) -> Option<PathBuf> {
    app.path()
        .app_config_dir()
        .ok()
        .map(|dir| dir.join("window-state.json"))
}

fn preferences_file_path(app: &AppHandle) -> Option<PathBuf> {
    app.path()
        .app_config_dir()
        .ok()
        .map(|dir| dir.join("preferences.json"))
}

fn sanitize_bounds(mut b: SavedBounds) -> SavedBounds {
    if b.bounds_version < BOUNDS_VERSION {
        // One-time migration: prefer the new 16:9 default size for existing
        // installs while keeping the last known window position.
        b.width = DEFAULT_WIDTH;
        b.height = DEFAULT_HEIGHT;
        b.bounds_version = BOUNDS_VERSION;
    }
    if !b.width.is_finite() || b.width < MIN_MAIN_WIDTH || b.width > 3840.0 {
        b.width = DEFAULT_WIDTH;
    }
    if !b.height.is_finite() || b.height < MIN_MAIN_HEIGHT || b.height > 2160.0 {
        b.height = DEFAULT_HEIGHT;
    }
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_bounds_accepts_supported_sizes_and_resets_invalid_ones() {
        let min = sanitize_bounds(SavedBounds {
            width: MIN_MAIN_WIDTH,
            height: MIN_MAIN_HEIGHT,
            x: Some(-120),
            y: Some(48),
            bounds_version: BOUNDS_VERSION,
        });
        assert_eq!(min.width, MIN_MAIN_WIDTH);
        assert_eq!(min.height, MIN_MAIN_HEIGHT);
        assert_eq!(min.x, Some(-120));
        assert_eq!(min.y, Some(48));

        for invalid in [
            (f64::NAN, DEFAULT_HEIGHT),
            (f64::INFINITY, DEFAULT_HEIGHT),
            (MIN_MAIN_WIDTH - 1.0, MIN_MAIN_HEIGHT - 1.0),
            (3841.0, 2161.0),
        ] {
            let b = sanitize_bounds(SavedBounds {
                width: invalid.0,
                height: invalid.1,
                x: None,
                y: None,
                bounds_version: BOUNDS_VERSION,
            });
            assert_eq!(b.width, DEFAULT_WIDTH);
            assert_eq!(b.height, DEFAULT_HEIGHT);
        }
    }

    #[test]
    fn legacy_bounds_migrate_once_to_16_9_default_size() {
        let migrated = sanitize_bounds(SavedBounds {
            width: 1514.0,
            height: 825.0,
            x: Some(10),
            y: Some(20),
            bounds_version: 0,
        });
        assert_eq!(migrated.width, DEFAULT_WIDTH);
        assert_eq!(migrated.height, DEFAULT_HEIGHT);
        assert_eq!(migrated.width / migrated.height, 16.0 / 9.0);
        assert_eq!(migrated.x, Some(10));
        assert_eq!(migrated.y, Some(20));
        assert_eq!(migrated.bounds_version, BOUNDS_VERSION);

        let kept = sanitize_bounds(SavedBounds {
            width: 1000.0,
            height: 640.0,
            x: None,
            y: None,
            bounds_version: BOUNDS_VERSION,
        });
        assert_eq!(kept.width, 1000.0);
        assert_eq!(kept.height, 640.0);
    }

    #[test]
    fn preferences_round_trip_and_default_window_theme() {
        let empty: Preferences = serde_json::from_str("{}").unwrap();
        assert!(!empty.mini_autohide);
        assert!(empty.window_theme.is_none());

        let parsed: Preferences =
            serde_json::from_str(r#"{"mini_autohide":true,"window_theme":"light"}"#).unwrap();
        assert!(parsed.mini_autohide);
        assert_eq!(parsed.window_theme.as_deref(), Some("light"));
    }
}
