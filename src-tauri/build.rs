// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 delaolao

fn main() {
    tauri_build::try_build(
        tauri_build::Attributes::new().app_manifest(
            tauri_build::AppManifest::new().commands(&[
                "get_desktop_state",
                "set_window_theme",
                "toggle_always_on_top",
                "toggle_mini_mode",
                "open_mini_player",
                "close_mini_player",
                "restore_from_mini",
                "get_mini_session",
                "toggle_mini_pin",
                "sync_mini_progress",
                "set_mini_orientation",
                "toggle_mini_autohide",
                "mini_hover_leave",
                "boss_hide",
                "navigate_home",
                "open_external_url",
                "get_bridge_status",
                "fetch_full_episodes",
                "prefetch_series",
                "resolve_episode_stream",
            ]),
        ),
    )
    .expect("failed to run tauri-build");
}
