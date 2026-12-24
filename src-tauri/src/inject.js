// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 delaolao

(() => {
  if (window.__HONGGUO_DESKTOP_INJECTED__) return;
  window.__HONGGUO_DESKTOP_INJECTED__ = true;

  const IS_MAC = /Mac|iPhone|iPad/i.test(navigator.platform || navigator.userAgent);
  const PREFERRED_DEF_KEY = "hg_desktop_preferred_def_v1";
  const HG_SESSION_DEF_KEY = "hg_pc_playback_definition_v1";
  const VALID_DEFS = new Set(["360p", "480p", "720p", "1080p"]);
  const SPEEDS = [0.75, 1, 1.25, 1.5, 2, 3];
  const IS_HONGGUO_HOST =
    location.hostname === "hongguoduanju.com" ||
    location.hostname.endsWith(".hongguoduanju.com");

  const THEME_PREF_KEY = "hg_desktop_theme_v1";
  const THEME_CHOICES = ["light", "dark", "system"];
  const systemThemeQuery =
    typeof window.matchMedia === "function"
      ? window.matchMedia("(prefers-color-scheme: dark)")
      : null;
  const REPO_URL = "https://github.com/delaolao/duanju";
  const APP_VERSION_FALLBACK = "0.2.2";

  function readThemePref() {
    try {
      const saved = localStorage.getItem(THEME_PREF_KEY);
      return THEME_CHOICES.includes(saved) ? saved : "system";
    } catch (_) {
      return "system";
    }
  }

  let themePref = readThemePref();
  let themeClickBound = false;
  let lastSentWindowTheme = "";

  // 红果网页端仅用 sessionStorage 记忆画质且默认 720p；
  // 在页面脚本运行前将持久化偏好（默认 1080p，未登录时网页端会自动回退到 720p）写入 sessionStorage
  try {
    const savedDef = (localStorage.getItem(PREFERRED_DEF_KEY) || "1080p").toLowerCase();
    if (!sessionStorage.getItem(HG_SESSION_DEF_KEY) && VALID_DEFS.has(savedDef)) {
      sessionStorage.setItem(HG_SESSION_DEF_KEY, savedDef);
    }
    const origSetItem = Storage.prototype.setItem;
    Storage.prototype.setItem = function (key, value) {
      if (this === window.sessionStorage && key === HG_SESSION_DEF_KEY) {
        const normalized = String(value || "").trim().toLowerCase();
        if (VALID_DEFS.has(normalized)) {
          try {
            origSetItem.call(window.localStorage, PREFERRED_DEF_KEY, normalized);
          } catch (_) {}
        }
      }
      return origSetItem.call(this, key, value);
    };
  } catch (_) {}

  function safeGetStorage(key, fallback = null) {
    try {
      const v = localStorage.getItem(key);
      return v === null ? fallback : v;
    } catch (_) {
      return fallback;
    }
  }

  const desktopState = {
    always_on_top: false,
    mini_mode: false,
    mini_landscape: false,
    mini_autohide: true,
    version: "",
  };

  function invoke(cmd, args) {
    const tauriInvoke =
      window.__TAURI__?.core?.invoke || window.__TAURI_INTERNALS__?.invoke;
    if (typeof tauriInvoke !== "function") {
      return Promise.reject(new Error("Tauri IPC unavailable"));
    }
    return tauriInvoke(cmd, args);
  }

  function injectStyles() {
    if (document.getElementById("hg-desktop-style")) return;
    const style = document.createElement("style");
    style.id = "hg-desktop-style";
    style.textContent = `
      /* ===== 主题变量：橄榄绿 / 墨绿（视频播放区始终保留纯黑） ===== */
      :root {
        --hg-bg: #0b120d;
        --hg-panel: rgba(15, 24, 17, 0.9);
        --hg-panel-solid: #121c15;
        --hg-menu: #101a12;
        --hg-control: #17261b;
        --hg-control-hover: #213324;
        --hg-chip: #1b2c20;
        --hg-row: #142117;
        --hg-accent-tint: #22311b;
        --hg-ink: #e8f0de;
        --hg-ink-2: #c6d4b6;
        --hg-muted: #93a686;
        --hg-accent: #93ad4c;
        --hg-accent-strong: #b3ca6e;
        --hg-accent-soft: rgba(147, 173, 76, 0.18);
        --hg-on-accent: #11180b;
        --hg-border: rgba(196, 218, 164, 0.13);
        --hg-border-strong: rgba(196, 218, 164, 0.26);
        --hg-hover: rgba(196, 218, 164, 0.09);
        --hg-hover-strong: rgba(196, 218, 164, 0.16);
        --hg-glass: rgba(13, 21, 15, 0.82);
        --hg-grid: rgba(160, 190, 116, 0.09);
        --hg-grid-minor: rgba(160, 190, 116, 0.04);
        --hg-glow: rgba(131, 160, 70, 0.16);
        --hg-shadow: rgba(0, 0, 0, 0.5);
        --hg-track: rgba(208, 226, 180, 0.18);
        --hg-track-buf: rgba(208, 226, 180, 0.32);
        --hg-thumb: #e2ecd3;
        --hg-video-bg: #000;
        --hg-video-ink: #eef3e6;
        --hg-video-ink-muted: #b9c4ae;
        --hg-video-glass: rgba(8, 12, 8, 0.62);
        --hg-video-border: rgba(255, 255, 255, 0.16);
        --hg-video-accent: #aac162;
      }
      html[data-hg-theme="light"] {
        --hg-bg: #eef0e0;
        --hg-panel: rgba(248, 249, 240, 0.9);
        --hg-panel-solid: #f6f7ee;
        --hg-menu: #fafbf3;
        --hg-control: #fbfcf6;
        --hg-control-hover: #edf1e3;
        --hg-chip: #f0f3e4;
        --hg-row: #f1f3e8;
        --hg-accent-tint: #e7eed6;
        --hg-ink: #1c2616;
        --hg-ink-2: #36452a;
        --hg-muted: #63735a;
        --hg-accent: #58752a;
        --hg-accent-strong: #3f581b;
        --hg-accent-soft: rgba(88, 117, 42, 0.14);
        --hg-on-accent: #f7faef;
        --hg-border: rgba(45, 63, 30, 0.15);
        --hg-border-strong: rgba(45, 63, 30, 0.28);
        --hg-hover: rgba(45, 63, 30, 0.07);
        --hg-hover-strong: rgba(45, 63, 30, 0.12);
        --hg-glass: rgba(247, 249, 238, 0.86);
        --hg-grid: rgba(60, 84, 38, 0.11);
        --hg-grid-minor: rgba(60, 84, 38, 0.045);
        --hg-glow: rgba(120, 150, 66, 0.16);
        --hg-shadow: rgba(34, 46, 22, 0.22);
        --hg-track: rgba(45, 63, 30, 0.16);
        --hg-track-buf: rgba(45, 63, 30, 0.28);
        --hg-thumb: #465c2c;
      }

      /* macOS 沉浸式标题栏：给红绿灯留出空间 */
      html.hg-macos header[class*="pc-container-"] {
        padding-left: 78px !important;
      }

      /* 界面净化：仅保留观看相关入口，隐藏下载引导、登录注册、评论、收藏、点赞和官网 Logo */
      html.hg-purify header a[class*="pc-brand-link-"],
      html.hg-purify header a[href="/download"],
      html.hg-purify header a[href^="/download?"],
      html.hg-purify header a[href="/?tab=home"],
      html.hg-purify header a[href="/live"],
      html.hg-purify header a[href^="/live/"],
      html.hg-purify header a[href^="/live?"],
      html.hg-purify header a[href="/"],
      html.hg-purify header button[class*="pc-entry-"],
      html.hg-purify [class*="pc-download"],
      html.hg-purify footer,
      html.hg-purify [class*="pc-tools-"] > button:not([class*="pc-"]),
      html.hg-purify button[class*="pc-collection-"],
      html.hg-purify [class*="pc-container-show-"],
      html.hg-purify [class*="pc-guide-box-"],
      html.hg-purify [class*="pc-guideContent-"],
      html.hg-purify [class*="pc-guideIllustration-"],
      html.hg-purify [class*="pc-guideStage-"],
      html.hg-purify [class*="pc-popover-"],
      html.hg-purify [class*="pc-qr-"],
      html.hg-purify [class*="pc-scan-"],
      html.hg-purify [class*="pc-hero-download"],
      html.hg-purify [class*="pc-hero-btn-download"],
      html.hg-purify #desktop-download-popover,
      html.hg-purify [aria-label="扫码下载红果短剧App"],
      html.hg-purify [aria-label="下载红果短剧App"],
      html.hg-purify [aria-label="关闭下载弹窗"],
      html.hg-purify [class*="pc-login-dialog"],
      html.hg-purify [class*="pc-modal-"] [class*="pc-dialog-decoration"],
      html.hg-purify nav[aria-label="视频互动"] button[aria-label="评论"],
      html.hg-purify nav[aria-label="视频互动"] button[aria-label="收藏"],
      html.hg-purify nav[aria-label="视频互动"] button[aria-label="点赞"],
      html.hg-purify [class*="pc-commentScroll-"],
      html.hg-purify [class*="pc-comment-vcGc5q"],
      html.hg-purify [role="tablist"][aria-label="视频信息"] > [role="tab"]:not(:first-child),
      html.hg-purify [class*="pc-feed-danmaku-"],
      html.hg-purify [class*="pc-pip-danmaku"],
      html.hg-purify [class*="pc-danmakuItemText"],
      html.hg-purify xg-danmu,
      html.hg-purify [class*="xgplayer-danmu"],
      html.hg-purify h3[class*="pc-episodeHeading-"],
      html.hg-purify [class*="pc-groupNavigation-"],
      html.hg-purify [class*="pc-episodes-"],
      html.hg-purify .hg-clean-hidden,
      html.hg-rank-page section[class*="pc-hero"],
      html.hg-rank-page nav[class*="pc-breadcrumb"] {
        display: none !important;
      }
      html.hg-rank-page main[class*="pc-main-"] {
        margin-top: 64px !important;
      }
      /* 官网在 1239px 以下会收起桌面搜索框；保留完整搜索输入框并右对齐。 */
      @media (min-width: 760px) and (max-width: 1239px) {
        html.hg-purify header[class*="pc-container-"] {
          display: flex !important;
          align-items: center !important;
        }
        html.hg-purify header [class*="pc-actions-"] {
          display: flex !important;
          margin-left: auto !important;
        }
        html.hg-purify header a[class*="m-search-entry"] {
          display: none !important;
        }
      }

      /* 9:16 迷你小窗模式优化 */
      html.hg-mini-mode nav[data-desktop-quick-actions="true"] {
        display: none !important;
      }
      html.hg-mini-mode footer[class*="pc-container-"] {
        display: none !important;
      }

      /* 精致深色滚动条 */
      ::-webkit-scrollbar {
        width: 7px;
        height: 7px;
      }
      ::-webkit-scrollbar-track {
        background: transparent;
      }
      ::-webkit-scrollbar-thumb {
        background: rgba(255, 255, 255, 0.22);
        border-radius: 999px;
      }
      ::-webkit-scrollbar-thumb:hover {
        background: rgba(255, 255, 255, 0.38);
      }

      /* 轻量全集硬解播放浮层 */
      #hg-full-player-overlay {
        position: fixed;
        inset: 0;
        z-index: 2147483630;
        display: none;
        flex-direction: column;
        background-color: var(--hg-bg);
        background-image:
          radial-gradient(120% 70% at 85% -10%, var(--hg-glow), transparent 62%),
          linear-gradient(var(--hg-grid) 1px, transparent 1px),
          linear-gradient(90deg, var(--hg-grid) 1px, transparent 1px),
          linear-gradient(var(--hg-grid-minor) 1px, transparent 1px),
          linear-gradient(90deg, var(--hg-grid-minor) 1px, transparent 1px);
        background-size: auto, 32px 32px, 32px 32px, 8px 8px, 8px 8px;
        color: var(--hg-ink);
        font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", "PingFang SC", "Microsoft YaHei", sans-serif;
      }
      #hg-full-player-overlay.open {
        display: flex;
      }
      .hg-fp-header {
        height: 44px;
        flex: 0 0 44px;
        display: flex;
        align-items: center;
        justify-content: space-between;
        gap: 10px;
        padding: 0 14px;
        background-color: var(--hg-panel);
        background-image:
          linear-gradient(var(--hg-grid) 1px, transparent 1px),
          linear-gradient(90deg, var(--hg-grid) 1px, transparent 1px);
        background-size: 24px 24px;
        border-bottom: 1px solid var(--hg-border-strong);
        backdrop-filter: blur(10px);
        -webkit-backdrop-filter: blur(10px);
        user-select: none;
      }
      html.hg-macos .hg-fp-header {
        padding-left: 84px;
      }
      .hg-fp-header-right {
        display: flex;
        align-items: center;
        gap: 8px;
        flex: 0 0 auto;
      }
      .hg-fp-version {
        font-size: 11px;
        line-height: 1;
        letter-spacing: 0.02em;
        color: var(--hg-ink-2);
        font-variant-numeric: tabular-nums;
        white-space: nowrap;
        user-select: none;
      }
      .hg-github-btn {
        height: 24px;
        padding: 0 9px;
        font-size: 11px;
      }
      #hg-shortcut-modal .hg-modal-link {
        appearance: none;
        border: none;
        background: transparent;
        padding: 0;
        font-size: 12px;
        line-height: 1.4;
        color: var(--hg-accent-strong);
        cursor: pointer;
        text-decoration: underline;
        text-underline-offset: 2px;
      }
      #hg-shortcut-modal .hg-modal-link:hover {
        color: var(--hg-accent);
      }
      .hg-theme-switch {
        display: inline-flex;
        align-items: center;
        gap: 2px;
        padding: 2px;
        border-radius: 999px;
        background: var(--hg-control);
        border: 1px solid var(--hg-border);
      }
      .hg-theme-opt {
        appearance: none;
        border: none;
        background: transparent;
        color: var(--hg-muted);
        height: 24px;
        padding: 0 9px;
        border-radius: 999px;
        font-size: 11px;
        font-weight: 500;
        line-height: 1;
        display: inline-flex;
        align-items: center;
        gap: 4px;
        cursor: pointer;
        transition: background 0.15s ease, color 0.15s ease;
      }
      .hg-theme-opt:hover {
        background: var(--hg-control-hover);
        color: var(--hg-ink);
      }
      .hg-theme-opt.active {
        background: var(--hg-accent);
        color: var(--hg-on-accent);
        font-weight: 600;
      }
      .hg-theme-opt svg {
        width: 12px;
        height: 12px;
        display: block;
        flex: 0 0 auto;
      }
      .hg-theme-opt span {
        font-size: inherit;
        line-height: 1;
      }
      @media (max-width: 760px) {
        .hg-theme-opt span {
          display: none;
        }
        .hg-theme-opt {
          padding: 0 7px;
        }
        .hg-fp-header {
          gap: 6px;
          padding-right: 10px;
        }
        .hg-fp-header .hg-fp-codec-tag {
          display: none;
        }
      }
      @media (max-width: 520px) {
        .hg-fp-header .hg-fp-ep-tag {
          display: none;
        }
      }
      .hg-fp-footer {
        flex: 0 0 auto;
        display: flex;
        flex-direction: column;
        gap: 6px;
        padding: 6px 14px 10px;
        background-color: var(--hg-panel);
        background-image:
          linear-gradient(var(--hg-grid) 1px, transparent 1px),
          linear-gradient(90deg, var(--hg-grid) 1px, transparent 1px);
        background-size: 24px 24px;
        border-top: 1px solid var(--hg-border-strong);
        backdrop-filter: blur(10px);
        -webkit-backdrop-filter: blur(10px);
        user-select: none;
      }
      .hg-fp-seek-row {
        display: flex;
        align-items: center;
        gap: 10px;
      }
      .hg-fp-time {
        font-size: 11px;
        color: var(--hg-ink-2);
        font-variant-numeric: tabular-nums;
        min-width: 38px;
        text-align: center;
        flex: 0 0 auto;
      }
      .hg-fp-seek-track {
        position: relative;
        flex: 1;
        height: 16px;
        display: flex;
        align-items: center;
        cursor: pointer;
        touch-action: none;
      }
      .hg-fp-seek-bg {
        position: relative;
        width: 100%;
        height: 4px;
        border-radius: 999px;
        background: var(--hg-track);
        transition: height 0.14s ease;
      }
      .hg-fp-seek-track:hover .hg-fp-seek-bg,
      .hg-fp-seek-track.dragging .hg-fp-seek-bg {
        height: 6px;
      }
      .hg-fp-seek-buf {
        position: absolute;
        left: 0;
        top: 0;
        bottom: 0;
        width: 0%;
        border-radius: 999px;
        background: var(--hg-track-buf);
      }
      .hg-fp-seek-fill {
        position: absolute;
        left: 0;
        top: 0;
        bottom: 0;
        width: 0%;
        border-radius: 999px;
        background: var(--hg-accent);
      }
      .hg-fp-seek-thumb {
        position: absolute;
        top: 50%;
        left: 0%;
        width: 12px;
        height: 12px;
        margin-left: -6px;
        border-radius: 50%;
        background: var(--hg-thumb);
        box-shadow: 0 1px 4px var(--hg-shadow);
        transform: translateY(-50%) scale(0);
        transition: transform 0.14s ease;
        pointer-events: none;
      }
      .hg-fp-seek-track:hover .hg-fp-seek-thumb,
      .hg-fp-seek-track.dragging .hg-fp-seek-thumb {
        transform: translateY(-50%) scale(1);
      }
      .hg-fp-seek-tip {
        position: absolute;
        bottom: calc(100% + 6px);
        left: 0;
        transform: translateX(-50%);
        padding: 3px 7px;
        border-radius: 6px;
        background: var(--hg-menu);
        border: 1px solid var(--hg-border-strong);
        color: var(--hg-ink);
        font-size: 11px;
        font-variant-numeric: tabular-nums;
        line-height: 1.2;
        white-space: nowrap;
        pointer-events: none;
        opacity: 0;
        transition: opacity 0.12s ease;
        z-index: 30;
        box-shadow: 0 4px 12px var(--hg-shadow);
      }
      .hg-fp-seek-track:hover .hg-fp-seek-tip.ready,
      .hg-fp-seek-track.dragging .hg-fp-seek-tip.ready {
        opacity: 1;
      }
      .hg-fp-ctrl-row {
        display: flex;
        align-items: center;
        justify-content: space-between;
        gap: 10px;
      }
      .hg-fp-footer-left,
      .hg-fp-footer-right {
        display: flex;
        align-items: center;
        gap: 6px;
        min-width: 0;
      }
      .hg-fp-btn.hg-fp-icon-btn {
        width: 32px;
        height: 30px;
        padding: 0;
        justify-content: center;
      }
      .hg-fp-btn.hg-fp-icon-btn svg {
        width: 16px;
        height: 16px;
        display: block;
        flex: 0 0 auto;
      }
      .hg-fp-vol-wrap {
        position: relative;
        display: inline-flex;
        align-items: center;
      }
      .hg-fp-vol-popover {
        position: absolute;
        bottom: 100%;
        left: 50%;
        transform: translateX(-50%);
        padding-bottom: 8px;
        display: none;
        z-index: 45;
      }
      .hg-fp-vol-wrap:hover .hg-fp-vol-popover,
      .hg-fp-vol-wrap.dragging .hg-fp-vol-popover {
        display: block;
      }
      .hg-fp-vol-card {
        width: 36px;
        padding: 8px 0 9px;
        border-radius: 10px;
        background: var(--hg-menu);
        backdrop-filter: blur(16px);
        -webkit-backdrop-filter: blur(16px);
        border: 1px solid var(--hg-border-strong);
        box-shadow: 0 10px 24px var(--hg-shadow);
        display: flex;
        flex-direction: column;
        align-items: center;
        gap: 7px;
      }
      .hg-fp-vol-pct {
        font-size: 10px;
        color: var(--hg-ink-2);
        font-variant-numeric: tabular-nums;
        line-height: 1;
      }
      .hg-fp-vol-track {
        position: relative;
        width: 18px;
        height: 80px;
        display: flex;
        justify-content: center;
        cursor: pointer;
        touch-action: none;
      }
      .hg-fp-vol-rail {
        position: relative;
        width: 4px;
        height: 100%;
        border-radius: 999px;
        background: var(--hg-track);
      }
      .hg-fp-vol-fill {
        position: absolute;
        left: 0;
        right: 0;
        bottom: 0;
        height: 0%;
        border-radius: 999px;
        background: var(--hg-accent);
      }
      .hg-fp-vol-thumb {
        position: absolute;
        left: 50%;
        bottom: 0%;
        width: 10px;
        height: 10px;
        border-radius: 50%;
        background: var(--hg-thumb);
        box-shadow: 0 1px 4px var(--hg-shadow);
        transform: translate(-50%, 50%);
        pointer-events: none;
      }
      .hg-fp-meta {
        display: flex;
        align-items: center;
        gap: 8px;
        min-width: 0;
        flex: 1;
      }
      .hg-fp-title {
        font-size: 14px;
        font-weight: 600;
        white-space: nowrap;
        overflow: hidden;
        text-overflow: ellipsis;
      }
      .hg-fp-ep-tag,
      .hg-fp-codec-tag {
        flex: 0 0 auto;
        font-size: 11px;
        padding: 2px 8px;
        border-radius: 999px;
        background: var(--hg-chip);
        color: var(--hg-ink-2);
      }
      .hg-fp-codec-tag {
        background: var(--hg-accent-tint);
        color: var(--hg-accent-strong);
      }
      .hg-fp-actions {
        display: flex;
        align-items: center;
        gap: 6px;
        flex: 0 0 auto;
      }
      .hg-fp-btn {
        appearance: none;
        border: 1px solid var(--hg-border-strong);
        background: var(--hg-control);
        color: var(--hg-ink);
        height: 28px;
        padding: 0 10px;
        border-radius: 999px;
        font-size: 12px;
        cursor: pointer;
        display: inline-flex;
        align-items: center;
        gap: 4px;
        transition: background 0.15s ease, border-color 0.15s ease;
      }
      .hg-fp-btn:hover {
        background: var(--hg-control-hover);
        color: var(--hg-ink);
      }
      .hg-fp-btn.is-on {
        background: var(--hg-accent);
        border-color: var(--hg-accent-strong);
        color: var(--hg-on-accent);
      }
      .hg-fp-quality-wrap {
        position: relative;
        display: inline-flex;
      }
      .hg-fp-quality-menu {
        position: absolute;
        bottom: calc(100% + 8px);
        top: auto;
        right: 0;
        min-width: 152px;
        padding: 5px;
        border-radius: 12px;
        background: var(--hg-menu);
        border: 1px solid var(--hg-border-strong);
        box-shadow: 0 -10px 32px var(--hg-shadow);
        backdrop-filter: blur(14px);
        -webkit-backdrop-filter: blur(14px);
        display: none;
        flex-direction: column;
        gap: 2px;
        z-index: 20;
      }
      .hg-fp-quality-menu.open {
        display: flex;
      }
      .hg-fp-quality-item {
        appearance: none;
        border: none;
        background: transparent;
        color: var(--hg-ink);
        padding: 7px 10px;
        border-radius: 8px;
        font-size: 12px;
        text-align: left;
        cursor: pointer;
        display: flex;
        align-items: center;
        justify-content: space-between;
        gap: 10px;
        white-space: nowrap;
      }
      .hg-fp-quality-item:hover {
        background: var(--hg-control-hover);
        color: var(--hg-ink);
      }
      .hg-fp-quality-item.active {
        background: var(--hg-accent-tint);
        color: var(--hg-accent-strong);
        font-weight: 600;
      }
      .hg-fp-quality-sub {
        font-size: 11px;
        opacity: 0.72;
      }
      .hg-fp-body {
        position: relative;
        flex: 1 1 auto;
        min-height: 0;
        display: flex;
        overflow: hidden;
      }
      .hg-fp-stage {
        position: relative;
        flex: 1 1 auto;
        min-width: 0;
        background: var(--hg-video-bg);
        display: flex;
        align-items: center;
        justify-content: center;
      }
      #hg-native-video {
        width: 100%;
        height: 100%;
        object-fit: contain;
        background: var(--hg-video-bg);
        outline: none;
      }
      .hg-fp-status {
        position: absolute;
        inset: 0;
        display: none;
        flex-direction: column;
        align-items: center;
        justify-content: center;
        gap: 10px;
        padding: 20px;
        background: rgba(0, 0, 0, 0.78);
        text-align: center;
        font-size: 13px;
        color: var(--hg-video-ink);
      }
      .hg-fp-status.show {
        display: flex;
      }
      .hg-fp-spinner {
        width: 26px;
        height: 26px;
        border-radius: 50%;
        border: 2.5px solid rgba(255, 255, 255, 0.18);
        border-top-color: var(--hg-video-accent);
        animation: hgSpin 0.8s linear infinite;
      }
      @keyframes hgSpin {
        to { transform: rotate(360deg); }
      }
      .hg-fp-drawer {
        width: 296px;
        flex: 0 0 296px;
        background-color: var(--hg-panel-solid);
        background-image:
          linear-gradient(var(--hg-grid) 1px, transparent 1px),
          linear-gradient(90deg, var(--hg-grid) 1px, transparent 1px);
        background-size: 24px 24px;
        border-left: 1px solid var(--hg-border-strong);
        display: flex;
        flex-direction: column;
        min-height: 0;
      }
      .hg-fp-drawer.collapsed {
        display: none;
      }
      .hg-fp-drawer-head {
        padding: 12px 14px;
        font-size: 13px;
        font-weight: 600;
        display: flex;
        align-items: center;
        justify-content: space-between;
        border-bottom: 1px solid var(--hg-border);
      }
      .hg-fp-grid {
        flex: 1 1 auto;
        overflow-y: auto;
        padding: 12px;
        display: grid;
        grid-template-columns: repeat(4, minmax(0, 1fr));
        gap: 8px;
        align-content: start;
      }
      .hg-ep-item {
        appearance: none;
        border: 1px solid var(--hg-border);
        background: var(--hg-control);
        color: var(--hg-ink);
        height: 36px;
        border-radius: 8px;
        font-size: 13px;
        font-weight: 500;
        cursor: pointer;
        transition: background 0.15s ease, border-color 0.15s ease;
      }
      .hg-ep-item:hover {
        background: var(--hg-control-hover);
        color: var(--hg-ink);
      }
      .hg-ep-item.active {
        background: var(--hg-accent);
        border-color: var(--hg-accent-strong);
        color: var(--hg-on-accent);
        font-weight: 600;
      }
      .hg-fp-btn {
        flex: 0 0 auto;
        white-space: nowrap;
      }
      #hg-fp-close {
        position: absolute;
        top: 12px;
        left: 12px;
        z-index: 12;
        width: 34px;
        height: 34px;
        padding: 0;
        justify-content: center;
        background: var(--hg-video-glass);
        color: var(--hg-video-ink);
        backdrop-filter: blur(10px);
        -webkit-backdrop-filter: blur(10px);
        border: 1px solid var(--hg-video-border);
      }
      #hg-fp-close:hover {
        background: rgba(255, 255, 255, 0.18);
        color: var(--hg-video-ink);
      }
      #hg-fp-close svg {
        width: 18px;
        height: 18px;
        display: block;
      }
      #hg-fp-mini-placeholder {
        position: absolute;
        inset: 0;
        z-index: 5;
        background: var(--hg-video-bg);
        display: none;
        flex-direction: column;
        align-items: center;
        justify-content: center;
        gap: 14px;
        color: var(--hg-video-ink);
        font-size: 14px;
        text-align: center;
      }
      html.hg-mini-mode #hg-fp-mini-placeholder {
        display: flex;
      }
      html.hg-mini-mode #hg-native-video {
        visibility: hidden;
      }
      #hg-fp-mini-placeholder .hg-mini-ph-icon {
        font-size: 32px;
        opacity: 0.85;
      }
      #hg-fp-mini-placeholder .hg-mini-ph-sub {
        font-size: 12px;
        color: var(--hg-video-ink-muted);
      }

      /* 推荐页左上角常驻轻提示（位于左侧黑色留白区，不遮挡画面） */
      #hg-recommend-hint {
        position: fixed;
        top: 68px;
        left: 16px;
        z-index: 2147483635;
        display: none;
        align-items: center;
        gap: 8px;
        padding: 6px 12px;
        border-radius: 999px;
        background: var(--hg-glass);
        border: 1px solid var(--hg-border-strong);
        box-shadow: 0 6px 20px var(--hg-shadow);
        backdrop-filter: blur(12px);
        -webkit-backdrop-filter: blur(12px);
        color: var(--hg-ink-2);
        font-size: 12px;
        line-height: 1;
        opacity: 0.78;
        user-select: none;
        transition: opacity 0.18s ease, background 0.18s ease, border-color 0.18s ease;
        font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", "PingFang SC", "Microsoft YaHei", sans-serif;
      }
      #hg-recommend-hint.show {
        display: inline-flex;
      }
      #hg-recommend-hint:hover {
        opacity: 1;
        background: var(--hg-panel-solid);
        border-color: var(--hg-border-strong);
      }
      html.hg-fullplay-open #hg-recommend-hint,
      html.hg-mini-mode #hg-recommend-hint {
        display: none !important;
      }
      #hg-recommend-hint .hg-hint-action {
        appearance: none;
        border: none;
        background: transparent;
        color: inherit;
        padding: 0;
        margin: 0;
        display: inline-flex;
        align-items: center;
        gap: 5px;
        font-size: 12px;
        line-height: 1;
        cursor: pointer;
      }
      #hg-recommend-hint .hg-hint-action:hover {
        color: var(--hg-ink);
      }
      #hg-recommend-hint .hg-hint-sep {
        width: 1px;
        height: 11px;
        background: var(--hg-border-strong);
      }
      #hg-recommend-hint kbd {
        display: inline-flex;
        align-items: center;
        justify-content: center;
        min-width: 18px;
        height: 18px;
        padding: 0 5px;
        border-radius: 5px;
        background: var(--hg-chip);
        border: 1px solid var(--hg-border-strong);
        color: var(--hg-ink);
        font-size: 11px;
        font-weight: 600;
        font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
      }

      /* 轻量 Toast 提示 */
      #hg-desktop-toast {
        position: fixed;
        top: 52px;
        left: 50%;
        transform: translateX(-50%) translateY(-8px);
        z-index: 2147483645;
        padding: 8px 16px;
        border-radius: 999px;
        background: var(--hg-menu);
        color: var(--hg-ink);
        font-size: 13px;
        font-weight: 500;
        border: 1px solid var(--hg-border-strong);
        box-shadow: 0 10px 28px var(--hg-shadow);
        backdrop-filter: blur(12px);
        -webkit-backdrop-filter: blur(12px);
        opacity: 0;
        pointer-events: none;
        transition: opacity 0.18s ease, transform 0.18s ease;
        font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", "PingFang SC", "Microsoft YaHei", sans-serif;
      }
      #hg-desktop-toast.show {
        opacity: 1;
        transform: translateX(-50%) translateY(0);
      }

      /* 快捷键帮助浮层 */
      #hg-shortcut-modal {
        position: fixed;
        inset: 0;
        z-index: 2147483646;
        display: none;
        align-items: center;
        justify-content: center;
        background: rgba(0, 0, 0, 0.56);
        backdrop-filter: blur(6px);
        -webkit-backdrop-filter: blur(6px);
        font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", "PingFang SC", "Microsoft YaHei", sans-serif !important;
        font-size: 12px !important;
        line-height: 1.4 !important;
      }
      #hg-shortcut-modal.open {
        display: flex;
      }
      #hg-shortcut-modal .hg-modal-card {
        width: min(440px, calc(100vw - 32px));
        max-height: calc(100vh - 48px);
        overflow-y: auto;
        box-sizing: border-box;
        background-color: var(--hg-panel-solid);
        background-image:
          linear-gradient(var(--hg-grid) 1px, transparent 1px),
          linear-gradient(90deg, var(--hg-grid) 1px, transparent 1px);
        background-size: 24px 24px;
        color: var(--hg-ink);
        border-radius: 14px;
        border: 1px solid var(--hg-border-strong);
        box-shadow: 0 24px 60px var(--hg-shadow);
        padding: 16px 18px;
        font-size: 12px !important;
        line-height: 1.4 !important;
      }
      #hg-shortcut-modal .hg-modal-head {
        display: flex;
        align-items: center;
        justify-content: space-between;
        margin-bottom: 12px;
      }
      #hg-shortcut-modal .hg-modal-title {
        font-size: 14px !important;
        line-height: 1.4 !important;
        font-weight: 600;
        color: var(--hg-ink);
      }
      #hg-shortcut-modal .hg-modal-close {
        border: none;
        background: var(--hg-control);
        color: var(--hg-ink-2);
        width: 24px;
        height: 24px;
        border-radius: 999px;
        cursor: pointer;
        display: inline-flex;
        align-items: center;
        justify-content: center;
        font-size: 12px !important;
        line-height: 1 !important;
        padding: 0;
      }
      #hg-shortcut-modal .hg-modal-close:hover {
        background: var(--hg-control-hover);
        color: var(--hg-ink);
      }
      #hg-shortcut-modal .hg-grid {
        display: grid;
        gap: 6px;
        font-size: 12px !important;
        line-height: 1.4 !important;
      }
      #hg-shortcut-modal .hg-row {
        display: flex;
        align-items: center;
        justify-content: space-between;
        gap: 12px;
        padding: 6px 10px;
        border-radius: 8px;
        background: var(--hg-row);
        font-size: 12px !important;
        line-height: 1.4 !important;
      }
      #hg-shortcut-modal .hg-row span {
        font-size: 12px !important;
        line-height: 1.4 !important;
        color: var(--hg-ink-2);
      }
      #hg-shortcut-modal kbd {
        display: inline-block;
        padding: 2px 6px;
        border-radius: 5px;
        background: var(--hg-chip);
        border: 1px solid var(--hg-border-strong);
        font-size: 11px !important;
        line-height: 1.3 !important;
        font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace !important;
        color: var(--hg-ink);
        white-space: nowrap;
      }
      .hg-fp-grid::-webkit-scrollbar-thumb,
      #hg-shortcut-modal .hg-modal-card::-webkit-scrollbar-thumb {
        background: var(--hg-border-strong);
      }
      /* 抵消官网全局 * { font-size: .35897rem } 对嵌套文本的覆盖 */
      .hg-theme-opt span,
      .hg-fp-drawer-head span,
      #hg-fp-status-text,
      #hg-recommend-hint .hg-hint-action span {
        font-size: inherit;
      }
      #hg-fp-mini-placeholder > div {
        font-size: inherit;
      }
    `;
    const mountTarget = document.head || document.documentElement;
    if (!mountTarget) return;
    mountTarget.appendChild(style);
  }

  function applyRootClasses() {
    const root = document.documentElement;
    if (!root) return;
    root.classList.toggle("hg-macos", IS_MAC);
    root.classList.toggle("hg-purify", IS_HONGGUO_HOST);
    root.classList.toggle("hg-mini-mode", desktopState.mini_mode);
    root.classList.toggle("hg-rank-page", IS_HONGGUO_HOST && isRankPath());
    applyTheme();
    syncVersionLabels();
  }

  function syncVersionLabels() {
    const label = `V ${desktopState.version || APP_VERSION_FALLBACK}`;
    document.querySelectorAll("[data-hg-version]").forEach((el) => {
      if (el.textContent !== label) el.textContent = label;
    });
  }

  function resolveTheme(pref = themePref) {
    if (pref === "light" || pref === "dark") return pref;
    return systemThemeQuery && systemThemeQuery.matches ? "dark" : "light";
  }

  function syncThemeControls() {
    document.querySelectorAll(".hg-theme-switch [data-theme-choice]").forEach((btn) => {
      const active = btn.dataset.themeChoice === themePref;
      btn.classList.toggle("active", active);
      btn.setAttribute("aria-pressed", active ? "true" : "false");
    });
  }

  function applyTheme() {
    const root = document.documentElement;
    if (!root) return;
    const resolved = resolveTheme();
    if (root.getAttribute("data-hg-theme") !== resolved) {
      root.setAttribute("data-hg-theme", resolved);
    }
    if (root.getAttribute("data-hg-theme-pref") !== themePref) {
      root.setAttribute("data-hg-theme-pref", themePref);
    }
    syncThemeControls();
    syncNativeWindowTheme(resolved);
  }

  function syncNativeWindowTheme(resolved) {
    // The initialization script also runs in sub-frames; only the top-level
    // document owns the native window title bar.
    if (window.top !== window.self) return;
    if (!resolved || lastSentWindowTheme === resolved) return;
    lastSentWindowTheme = resolved;
    invoke("set_window_theme", { theme: resolved }).catch(() => {
      // IPC may not be ready yet during early bootstrap; retry on the next applyTheme().
      lastSentWindowTheme = "";
    });
  }

  function setThemePref(pref) {
    if (!THEME_CHOICES.includes(pref)) return;
    themePref = pref;
    try {
      localStorage.setItem(THEME_PREF_KEY, pref);
    } catch (_) {}
    applyTheme();
  }

  function isRankPath(pathname = window.location.pathname) {
    return pathname === "/rank" || pathname.startsWith("/rank/");
  }

  const CLEAN_UI_HIDDEN_CLASS = "hg-clean-hidden";
  const CLEAN_HIDE_HEADER_TEXTS = new Set(["首页", "直播", "登录", "注册"]);
  const CLEAN_SOCIAL_LABELS = new Set(["评论", "收藏", "点赞"]);
  const CLEAN_INSTALL_PHRASES = [
    "扫码安装",
    "扫码下载安装「红果短剧App」",
    "扫码下载安装，免费看全集短剧",
    "下载 App 继续观看",
    "下载红果短剧App",
    "打开红果短剧 App，继续观看完整内容",
  ];
  let lastOfficialDanmakuClickAt = 0;
  let lastCommentTabClickAt = 0;

  function cleanOfficialUi() {
    if (!IS_HONGGUO_HOST || !document.documentElement) return;
    const now = Date.now();

    const onRankPage = isRankPath();
    document.documentElement.classList.toggle("hg-rank-page", IS_HONGGUO_HOST && onRankPage);

    // 头部兜底：即使官网改了哈希类名，也按入口文本/链接隐藏首页、直播、登录、注册。
    document.querySelectorAll("header a, header button").forEach((el) => {
      const text = (el.textContent || "").replace(/\s+/g, " ").trim();
      const href = el.getAttribute("href") || "";
      if (
        CLEAN_HIDE_HEADER_TEXTS.has(text) ||
        href === "/live" ||
        href.startsWith("/live/") ||
        href.startsWith("/live?")
      ) {
        el.classList.add(CLEAN_UI_HIDDEN_CLASS);
      }
    });

    // 榜单页：隐藏顶部整个榜单 banner（背景、标题、更新说明）及同区域的面包屑。
    if (onRankPage) {
      document
        .querySelectorAll('section[class*="pc-hero"], nav[class*="pc-breadcrumb"]')
        .forEach((el) => el.classList.add(CLEAN_UI_HIDDEN_CLASS));
    }

    // 官网右侧“选集”默认含 App 解锁限制，整块移除；观看全集改用内置播放器的 U 快捷键。
    document.querySelectorAll("h3").forEach((heading) => {
      if ((heading.textContent || "").trim() !== "选集") return;
      heading.classList.add(CLEAN_UI_HIDDEN_CLASS);
      for (
        let sibling = heading.nextElementSibling;
        sibling && sibling.tagName !== "H3";
        sibling = sibling.nextElementSibling
      ) {
        sibling.classList.add(CLEAN_UI_HIDDEN_CLASS);
      }
    });

    // 页面底部公司信息块：样式层立即隐藏 footer，同时收起仅用于包裹页脚的空白容器。
    document.querySelectorAll("footer").forEach((footer) => {
      footer.classList.add(CLEAN_UI_HIDDEN_CLASS);
      const wrapper = footer.parentElement;
      if (
        wrapper &&
        wrapper !== document.body &&
        wrapper !== document.documentElement &&
        wrapper.children.length === 1
      ) {
        wrapper.classList.add(CLEAN_UI_HIDDEN_CLASS);
      }
    });

    // 官网播放器只保留基础观看；画质与倍速统一在 U 键内置全集播放器内调整。
    document.querySelectorAll('[class*="pc-tools-"] > button').forEach((button) => {
      if ((button.getAttribute("class") || "").trim()) return;
      const text = (button.textContent || "").trim();
      if (/^(?:\d{3,4}[pP]|倍速|原速|超清|高清|标清|原画|\d+(?:\.\d+)?[xX×])$/.test(text)) {
        button.classList.add(CLEAN_UI_HIDDEN_CLASS);
      }
    });

    // 官网左下“查看更多/选集 · 全N集”入口只打开带解锁限制的官网选集，整块移除。
    document.querySelectorAll("button").forEach((button) => {
      const text = (button.textContent || "").replace(/\s+/g, " ").trim();
      if (/^(?:查看更多|选集)\s*[·•]\s*全?\d+集$/.test(text)) {
        button.classList.add(CLEAN_UI_HIDDEN_CLASS);
      }
    });

    // 视频互动栏：隐藏整个评论、收藏、点赞项（图标、数字和点击区域）。
    document.querySelectorAll("button[aria-label]").forEach((button) => {
      const label = button.getAttribute("aria-label") || "";
      if (
        CLEAN_SOCIAL_LABELS.has(label) &&
        (button.closest('nav[aria-label="视频互动"]') || button.closest("[data-feed-social]"))
      ) {
        button.classList.add(CLEAN_UI_HIDDEN_CLASS);
      }
    });

    // 评论页签：若正停留在评论页，先切回“视频”，再隐藏评论页签与评论内容。
    document.querySelectorAll('[role="tablist"][aria-label="视频信息"]').forEach((infoTabs) => {
      const tabs = Array.from(infoTabs.querySelectorAll('[role="tab"]'));
      const commentTab = tabs.find((tab) => (tab.textContent || "").trim() === "评论");
      const videoTab = tabs.find((tab) => (tab.textContent || "").trim() === "视频");
      if (commentTab) {
        if (
          commentTab.getAttribute("aria-selected") === "true" &&
          videoTab &&
          now - lastCommentTabClickAt > 800
        ) {
          lastCommentTabClickAt = now;
          videoTab.click();
        }
        commentTab.classList.add(CLEAN_UI_HIDDEN_CLASS);
      }
    });

    // 官网推荐流弹幕：先切换到关闭状态，样式层同时隐藏开关、根容器与图层。
    if (now - lastOfficialDanmakuClickAt > 1200) {
      const activeSwitch = Array.from(
        document.querySelectorAll('[class*="pc-feed-danmaku-switch-"]')
      ).find((el) => el.getAttribute("aria-label") === "关闭弹幕");
      if (activeSwitch) {
        lastOfficialDanmakuClickAt = now;
        activeSwitch.click();
      }
    }

    // 扫码安装/下载 App 引导兜底：即使弹层换了类名或通过 Portal 挂载，也按短语隐藏整个浮层。
    const promptCandidates = document.querySelectorAll(
      '[role="dialog"], [aria-modal="true"], [aria-label="关闭下载弹窗"], [class*="pc-container-show-"], [class*="pc-desc-"], body > div:not(#root):not([id^="hg-"])'
    );
    promptCandidates.forEach((node) => {
      if (node.id && node.id.startsWith("hg-")) return;
      let target =
        node.closest(
          '[role="dialog"], [aria-modal="true"], [class*="pc-popover"], [class*="pc-guide"], [class*="pc-download"], [class*="pc-modal"]'
        ) || null;
      // 通用弹层可能没有 dialog 语义，外层只是全屏 fixed 容器；从文案或关闭按钮向上找。
      if (!target) {
        let p = node.parentElement;
        while (p && p !== document.body && p.id !== "root") {
          const s = getComputedStyle(p);
          const z = Number.parseInt(s.zIndex, 10) || 0;
          const r = p.getBoundingClientRect();
          if (
            s.position === "fixed" &&
            z >= 100 &&
            r.width >= innerWidth * 0.8 &&
            r.height >= innerHeight * 0.8
          ) {
            target = p;
          }
          p = p.parentElement;
        }
      }
      target = target || node;
      const text = (target.innerText || target.textContent || "").replace(/\s+/g, " ").trim();
      if (!text || !CLEAN_INSTALL_PHRASES.some((phrase) => text.includes(phrase))) return;
      if (!target.id || !target.id.startsWith("hg-")) {
        target.classList.add(CLEAN_UI_HIDDEN_CLASS);
      }
    });
  }

  let toastTimer = null;
  function showToast(msg, duration = 1700) {
    if (!document.body) return;
    let el = document.getElementById("hg-desktop-toast");
    if (!el) {
      el = document.createElement("div");
      el.id = "hg-desktop-toast";
      document.body.appendChild(el);
    }
    el.textContent = msg;
    el.classList.add("show");
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => {
      el.classList.remove("show");
    }, duration);
  }

  function getActiveVideo() {
    const videos = Array.from(document.querySelectorAll("video"));
    if (videos.length === 0) return null;
    const playing = videos.find((v) => !v.paused && !v.ended && v.readyState > 1);
    return playing || videos[0];
  }

  function pauseVideo() {
    document.querySelectorAll("video").forEach((v) => {
      try {
        if (!v.paused) v.pause();
      } catch (_) {}
    });
  }

  function bossPause() {
    document.querySelectorAll("video").forEach((v) => {
      try {
        v.pause();
        v.muted = true;
      } catch (_) {}
    });
  }

  function toggleMute() {
    const muteBtn = document.querySelector("xg-icon.xgplayer-volume");
    if (muteBtn) {
      muteBtn.click();
      const isMuted = muteBtn.getAttribute("data-state") === "mute";
      showToast(isMuted ? "🔇 已静音" : "🔊 已取消静音");
      return;
    }
    const video = getActiveVideo();
    if (video) {
      video.muted = !video.muted;
      showToast(video.muted ? "🔇 已静音" : "🔊 已取消静音");
    }
  }

  function isElementVisible(el) {
    if (!el || !el.getBoundingClientRect) return false;
    if (el.closest && el.closest("[hidden]")) return false;
    const r = el.getBoundingClientRect();
    if (r.width <= 0 || r.height <= 0) return false;
    try {
      const style = window.getComputedStyle ? window.getComputedStyle(el) : null;
      if (style && (style.display === "none" || style.visibility === "hidden" || style.opacity === "0")) {
        return false;
      }
    } catch (_) {}
    return true;
  }

  function isElementInViewport(el) {
    if (!isElementVisible(el)) return false;
    const r = el.getBoundingClientRect();
    return r.bottom > 0 && r.top < window.innerHeight && r.right > 0 && r.left < window.innerWidth;
  }

  function getCurrentEpisodeNumber() {
    const btns = Array.from(document.querySelectorAll('button[class*="pc-episode-active-"]'));
    const activeBtn = btns.find((b) => isElementInViewport(b)) || btns.find((b) => isElementVisible(b));
    if (activeBtn) {
      const label = activeBtn.getAttribute("aria-label") || activeBtn.textContent || "";
      const m = label.match(/(\d+)/);
      if (m) return parseInt(m[1], 10);
    }
    return null;
  }

  function switchEpisode(delta) {
    if (delta > 0) {
      const nextBtn = document.querySelector("xg-icon.xgplayer-pc-next");
      if (nextBtn) {
        nextBtn.click();
        showToast("⏭ 下一集");
        return;
      }
    }

    const cur = getCurrentEpisodeNumber();
    if (cur !== null) {
      const target = cur + delta;
      if (target >= 1) {
        const targetBtn = document.querySelector(
          `button[aria-label="第${target}集"]`
        );
        if (targetBtn) {
          targetBtn.click();
          showToast(delta > 0 ? `⏭ 第 ${target} 集` : `⏮ 第 ${target} 集`);
          return;
        }
      }
    }

    // Fallback: trigger vertical swiper wheel navigation on player page
    const swiper = document.querySelector(".swiper-vertical");
    if (swiper) {
      swiper.dispatchEvent(
        new WheelEvent("wheel", {
          deltaY: delta > 0 ? 180 : -180,
          bubbles: true,
          cancelable: true,
        })
      );
      showToast(delta > 0 ? "⏭ 下一集" : "⏮ 上一集");
    }
  }

  function stepPlaybackRate(delta) {
    const video = getActiveVideo();
    if (!video) return;
    const cur = video.playbackRate || 1;
    let idx = SPEEDS.reduce((best, rate, i) => {
      return Math.abs(rate - cur) < Math.abs(SPEEDS[best] - cur) ? i : best;
    }, 1);
    idx = Math.max(0, Math.min(SPEEDS.length - 1, idx + delta));
    const nextRate = SPEEDS[idx];
    video.playbackRate = nextRate;

    // Sync xgplayer speed menu radio if available in DOM
    const radio = document.querySelector(
      `button[role="menuitemradio"][data-value="${nextRate}x"]`
    );
    if (radio) {
      try {
        radio.click();
      } catch (_) {}
    }
    showToast(`⚡ 倍速 ${nextRate}x`);
  }

  function toggleEpisodePanel() {
    const closeBtn = document.querySelector('button[aria-label="关闭侧栏"]');
    if (closeBtn && closeBtn.offsetParent !== null) {
      closeBtn.click();
      return;
    }
    const openBtn = document.querySelector('button[class*="pc-collection-"]');
    if (openBtn) {
      openBtn.click();
    }
  }

  const PROGRESS_KEY = "hg_desktop_progress_v1";
  const AUTO_NEXT_KEY = "hg_desktop_autonext_v1";
  const FULLPLAY_QUALITY_KEY = "hg_desktop_fullplay_quality_v1";
  const AUDIO_MUTED_KEY = "hg_desktop_muted_v1";
  const AUDIO_VOLUME_KEY = "hg_desktop_volume_v1";
  const VALID_FULLPLAY_QUALITIES = new Set(["auto", "1080p", "720p", "540p", "480p", "360p"]);
  const savedFpQuality = (safeGetStorage(FULLPLAY_QUALITY_KEY, "auto") || "auto").toLowerCase();
  function readSavedMuted() {
    const raw = safeGetStorage(AUDIO_MUTED_KEY, null);
    return raw === null ? true : raw !== "0";
  }
  function readSavedVolume() {
    const v = Number(safeGetStorage(AUDIO_VOLUME_KEY, "1"));
    return Number.isFinite(v) && v > 0 && v <= 1 ? v : 1;
  }
  function saveAudioPrefs(muted, volume) {
    try {
      localStorage.setItem(AUDIO_MUTED_KEY, muted ? "1" : "0");
      if (Number.isFinite(volume) && volume > 0) {
        localStorage.setItem(AUDIO_VOLUME_KEY, String(Math.min(1, volume)));
      }
    } catch (_) {}
  }
  const fullPlayer = {
    open: false,
    seriesId: null,
    seriesTitle: "",
    episodes: [],
    currentIndex: 0,
    drawerOpen: true,
    autoNext: safeGetStorage(AUTO_NEXT_KEY) !== "0",
    playbackRate: 1,
    preferredQuality: VALID_FULLPLAY_QUALITIES.has(savedFpQuality) ? savedFpQuality : "auto",
    activeQuality: "",
    availableQualities: [],
    qualityMenuOpen: false,
    dismissedSeriesId: null,
    requestSeq: 0,
    lastProgressSavedAt: 0,
    lastCloudSyncAt: 0,
    lastCloudSyncKey: "",
  };

  // ---- 独立小窗播放器联动 ----
  function syncLocalProgress(update) {
    if (!update || !update.series_id || !update.vid) return;
    saveSeriesProgress(
      String(update.series_id),
      String(update.vid),
      Number(update.vid_index) || 1,
      Number(update.current_time) || 0
    );
    if (update.preferred_quality && VALID_FULLPLAY_QUALITIES.has(String(update.preferred_quality).toLowerCase())) {
      fullPlayer.preferredQuality = String(update.preferred_quality).toLowerCase();
      localStorage.setItem(FULLPLAY_QUALITY_KEY, fullPlayer.preferredQuality);
    }
    if (typeof update.playback_rate === "number" && Number.isFinite(update.playback_rate)) {
      fullPlayer.playbackRate = update.playback_rate;
    }
    if (typeof update.auto_next === "boolean") {
      fullPlayer.autoNext = update.auto_next;
      localStorage.setItem(AUTO_NEXT_KEY, fullPlayer.autoNext ? "1" : "0");
    }
    if (typeof update.muted === "boolean") {
      const vol = typeof update.volume === "number" && Number.isFinite(update.volume) ? update.volume : readSavedVolume();
      saveAudioPrefs(update.muted, vol);
      const mainVideo = document.getElementById("hg-native-video");
      if (mainVideo) {
        mainVideo.muted = update.muted;
        if (vol > 0 && vol <= 1) mainVideo.volume = vol;
      }
    }
    // Keep main player's episode indicator in sync while mini window is playing
    if (fullPlayer.open && fullPlayer.seriesId === String(update.series_id) && fullPlayer.episodes.length) {
      const idx = fullPlayer.episodes.findIndex(
        (e) => String(e.vid) === String(update.vid) || Number(e.vid_index) === Number(update.vid_index)
      );
      if (idx >= 0) {
        const ep = fullPlayer.episodes[idx];
        const epTag = document.getElementById("hg-fp-ep-tag");
        if (epTag) epTag.textContent = `第 ${ep.vid_index} / ${fullPlayer.episodes.length} 集`;
        const phSub = document.getElementById("hg-fp-mini-ph-sub");
        if (phSub) {
          const sec = Math.max(0, Math.floor(Number(update.current_time) || 0));
          const mm = Math.floor(sec / 60);
          const ss = String(sec % 60).padStart(2, "0");
          phSub.textContent = `第 ${ep.vid_index} 集 · ${mm}:${ss}`;
        }
      }
    }
    syncFullPlayerHeaderButtons();
  }

  function pauseForMini() {
    document.querySelectorAll("video").forEach((v) => {
      try {
        v.pause();
      } catch (_) {}
    });
  }

  function requestOpenMini() {
    const video = document.getElementById("hg-native-video");
    let session = null;

    if (fullPlayer.open && fullPlayer.seriesId && fullPlayer.episodes.length) {
      const ep = fullPlayer.episodes[fullPlayer.currentIndex];
      const curTime = video && Number.isFinite(video.currentTime) ? video.currentTime : 0;
      if (ep) {
        saveSeriesProgress(fullPlayer.seriesId, ep.vid, ep.vid_index, curTime);
      }
      session = {
        series_id: String(fullPlayer.seriesId),
          series_title: fullPlayer.seriesTitle || "短剧",
        episodes: fullPlayer.episodes,
        current_index: fullPlayer.currentIndex,
        current_time: curTime,
        preferred_quality: fullPlayer.preferredQuality || "auto",
        playback_rate: fullPlayer.playbackRate || 1,
        auto_next: !!fullPlayer.autoNext,
        muted: video ? !!video.muted : readSavedMuted(),
        volume: video && Number.isFinite(video.volume) ? video.volume : readSavedVolume(),
      };
      pauseForMini();
    } else {
      const sid = detectCurrentSeriesId();
      if (!sid) {
        showToast("请先点进一部短剧或打开播放器再开小窗");
        return;
      }
      const saved = readProgressMap()[sid];
      session = {
        series_id: String(sid),
        series_title: "",
        episodes: [],
        current_index: saved ? Math.max(0, (Number(saved.vid_index) || 1) - 1) : 0,
        current_time: saved ? Number(saved.time) || 0 : 0,
        preferred_quality: fullPlayer.preferredQuality || "auto",
        playback_rate: fullPlayer.playbackRate || 1,
        auto_next: !!fullPlayer.autoNext,
        muted: readSavedMuted(),
        volume: readSavedVolume(),
      };
    }

    invoke("open_mini_player", { session })
      .then((snap) => window.__HONGGUO_DESKTOP__.syncState(snap))
      .catch((err) => {
        showToast(`打开小窗失败：${err?.message || err}`);
      });
  }

  async function resumeFromMini(update, openIfClosed = false) {
    if (!update || !update.series_id) return;
    const prevQuality = fullPlayer.preferredQuality;
    syncLocalProgress(update);
    const sid = String(update.series_id);
    const targetVid = String(update.vid || "");
    const targetIdx = Math.max(0, (Number(update.vid_index) || 1) - 1);
    const resumeTime = Number(update.current_time) || 0;

    if (!fullPlayer.open) {
      if (openIfClosed) {
        await openFullPlayer(sid);
      }
      return;
    }

    if (fullPlayer.seriesId !== sid || !fullPlayer.episodes.length) {
      await openFullPlayer(sid);
      return;
    }

    const found = targetVid
      ? fullPlayer.episodes.findIndex(
          (e) => String(e.vid) === targetVid || Number(e.vid_index) === Number(update.vid_index)
        )
      : -1;
    const nextIdx = found >= 0 ? found : targetIdx;
    const video = document.getElementById("hg-native-video");
    const qualityChanged = prevQuality !== fullPlayer.preferredQuality;

    // Fast path: same episode & quality already loaded in main video -> instant seek + play
    if (
      nextIdx === fullPlayer.currentIndex &&
      !qualityChanged &&
      video &&
      video.getAttribute("src") &&
      video.readyState >= 1
    ) {
      video.playbackRate = fullPlayer.playbackRate;
      if (Number.isFinite(video.duration) && resumeTime > 0 && resumeTime < video.duration - 0.5) {
        video.currentTime = resumeTime;
      }
      setFullPlayerStatus(false);
      video.play().catch(() => {});
      return;
    }

    await playFullEpisodeByIndex(nextIdx, {
      resumeTime,
      autoPlay: true,
    });
  }

  function readProgressMap() {
    try {
      const raw = JSON.parse(localStorage.getItem(PROGRESS_KEY) || "{}");
      return raw && typeof raw === "object" ? raw : {};
    } catch (_) {
      return {};
    }
  }

  function saveSeriesProgress(seriesId, vid, vidIndex, time) {
    if (!seriesId || !vid) return;
    try {
      const map = readProgressMap();
      map[seriesId] = {
        vid: String(vid),
        vid_index: Number(vidIndex) || 1,
        time: Math.max(0, Math.floor(Number(time) || 0)),
        updatedAt: Date.now(),
      };
      const keys = Object.keys(map);
      if (keys.length > 50) {
        keys
          .sort((a, b) => (map[a]?.updatedAt || 0) - (map[b]?.updatedAt || 0))
          .slice(0, keys.length - 50)
          .forEach((k) => delete map[k]);
      }
      localStorage.setItem(PROGRESS_KEY, JSON.stringify(map));
    } catch (_) {}
  }

  function extractSeriesIdFromUrlString(raw) {
    if (!raw || typeof raw !== "string") return null;
    const m1 = raw.match(/\/(?:player|video|drama)\/(\d{6,30})(?:\/|$|\?)/);
    if (m1) return m1[1];
    const m2 = raw.match(/[?&](?:video_series_id|series_id)=(\d{6,30})(?:&|$)/);
    if (m2) return m2[1];
    return null;
  }

  function extractSeriesIdFromObject(obj, depth = 0, seen = null) {
    if (!obj || typeof obj !== "object" || depth > 5) return null;
    if (obj instanceof Node || obj === window || obj === document) return null;
    const visited = seen || new Set();
    if (visited.has(obj)) return null;
    visited.add(obj);

    const idKeys = ["series_id", "seriesId", "video_series_id", "book_id", "bookId"];
    for (const key of idKeys) {
      const val = obj[key];
      if (val != null && /^\d{10,30}$/.test(String(val))) {
        return String(val);
      }
    }

    // Generic bounded traversal of nested plain objects (skipping DOM/React internals & large arrays)
    const keys = Object.keys(obj);
    const limit = Math.min(keys.length, 40);
    for (let i = 0; i < limit; i += 1) {
      const k = keys[i];
      if (
        k.startsWith("_") ||
        k === "children" ||
        k === "return" ||
        k === "child" ||
        k === "sibling" ||
        k === "stateNode" ||
        k === "alternate" ||
        k === "ref" ||
        k === "style"
      ) {
        continue;
      }
      const v = obj[k];
      if (!v || typeof v !== "object" || Array.isArray(v)) continue;
      const nested = extractSeriesIdFromObject(v, depth + 1, visited);
      if (nested) return nested;
    }
    return null;
  }

  function extractSeriesIdFromFeedItem(item) {
    if (!item || typeof item !== "object") return null;
    const direct = [
      item.series_id,
      item.seriesId,
      item.video_series_id,
      item.book_id,
      item.bookId,
      item.detail && item.detail.series_id,
      item.detail && item.detail.seriesId,
      item.detail && item.detail.video_series_id,
      item.detail && item.detail.book_id,
      item.detail && item.detail.bookId,
    ];
    for (const val of direct) {
      if (val != null && /^\d{10,30}$/.test(String(val))) {
        return String(val);
      }
    }
    return extractSeriesIdFromObject(item);
  }

  function getFeedItemTitle(item) {
    if (!item || typeof item !== "object") return "";
    const raw =
      (item.detail && (item.detail.series_name || item.detail.seriesName || item.detail.series_title || item.detail.title)) ||
      item.series_name ||
      item.seriesName ||
      item.series_title ||
      item.title ||
      "";
    return typeof raw === "string" ? raw.trim() : "";
  }

  function getVisibleActiveFeedSlide() {
    const slides = Array.from(document.querySelectorAll(".swiper-slide-active"));
    return slides.find((el) => isElementInViewport(el)) || slides.find((el) => isElementVisible(el)) || null;
  }

  function getVisibleFeedContainer() {
    const feeds = Array.from(document.querySelectorAll("[data-home-feed]"));
    return feeds.find((el) => isElementVisible(el)) || null;
  }

  function detectActiveFeedSeriesId() {
    const activeSlide = getVisibleActiveFeedSlide();
    const feedContainer =
      (activeSlide && activeSlide.closest && activeSlide.closest("[data-home-feed]")) ||
      getVisibleFeedContainer();
    const startEl = activeSlide || feedContainer;
    if (!startEl) return null;

    // 1. Collect active slide identity signals (index, data-feed-item, visible panel title)
    const activeFeedAttr =
      (activeSlide &&
        activeSlide.querySelector &&
        activeSlide.querySelector("[data-feed-item]")?.getAttribute("data-feed-item")) ||
      (activeSlide && activeSlide.getAttribute && activeSlide.getAttribute("data-feed-item")) ||
      null;

    let swiperIndex = null;
    if (activeSlide) {
      const attrIdx = activeSlide.getAttribute && activeSlide.getAttribute("data-swiper-slide-index");
      if (attrIdx != null && /^\d+$/.test(attrIdx.trim())) {
        swiperIndex = parseInt(attrIdx.trim(), 10);
      }
      if (swiperIndex == null) {
        try {
          const fk = Object.keys(activeSlide).find((k) => k.startsWith("__reactFiber$"));
          let f = fk ? activeSlide[fk] : null;
          for (let step = 0; step < 5 && f; step += 1) {
            const idx = f.memoizedProps?.swiperSlideIndex;
            if (typeof idx === "number" && Number.isInteger(idx) && idx >= 0) {
              swiperIndex = idx;
              break;
            }
            f = f.return;
          }
        } catch (_) {}
      }
      if (swiperIndex == null) {
        const swiperEl = activeSlide.closest ? activeSlide.closest(".swiper") : null;
        const sw = swiperEl && swiperEl.swiper;
        if (sw) {
          if (typeof sw.realIndex === "number" && sw.realIndex >= 0) {
            swiperIndex = sw.realIndex;
          } else if (typeof sw.activeIndex === "number" && sw.activeIndex >= 0) {
            swiperIndex = sw.activeIndex;
          }
        }
      }
      if (swiperIndex == null && activeSlide.parentElement) {
        const domIdx = Array.from(activeSlide.parentElement.children).indexOf(activeSlide);
        if (domIdx >= 0) swiperIndex = domIdx;
      }
    }

    const scopeRoot = feedContainer || (activeSlide && activeSlide.closest && activeSlide.closest("main")) || document;
    const titleCandidates = Array.from(
      scopeRoot.querySelectorAll('h2[class*="panelTitle"], h2, [class*="panelTitle"]')
    );
    const visibleTitleEl = titleCandidates.find((el) => {
      if (!isElementInViewport(el)) return false;
      const t = (el.textContent || "").trim();
      return t.length > 0 && !/^(红果短剧|简介|选集|推荐短剧|热播)/.test(t);
    });
    const visibleTitle = visibleTitleEl ? (visibleTitleEl.textContent || "").trim() : "";

    // 2. Walk React fiber from activeSlide / feedContainer to find feed items array or direct slide item
    try {
      const fiberKey = Object.keys(startEl).find(
        (k) => k.startsWith("__reactFiber$") || k.startsWith("__reactInternalInstance$")
      );
      if (!fiberKey) return null;

      let fiber = startEl[fiberKey];
      let feedItems = null;
      let selectedEntryId = null;

      for (let step = 0; step < 26 && fiber; step += 1) {
        const props = fiber.memoizedProps || fiber.pendingProps;
        if (props && typeof props === "object") {
          // If an intermediate slide component receives the current item directly, use it
          if (step <= 6 && !Array.isArray(props.items) && !props.view) {
            const directId =
              extractSeriesIdFromFeedItem(props.item) ||
              extractSeriesIdFromFeedItem(props.detail) ||
              extractSeriesIdFromObject(props);
            if (directId) return directId;
          }

          if (props.view && Array.isArray(props.view.items) && props.view.items.length > 0) {
            feedItems = props.view.items;
            selectedEntryId = props.view.selectedEntryId || null;
            break;
          }
          if (Array.isArray(props.items) && props.items.length > 0 && extractSeriesIdFromFeedItem(props.items[0])) {
            feedItems = props.items;
            selectedEntryId = props.selectedEntryId || null;
            break;
          }
        }

        // Backup: check hook ref records (e.g. hook0.current.records)
        let hook = fiber.memoizedState;
        let hi = 0;
        while (hook && typeof hook === "object" && hi < 12) {
          const rec = hook.memoizedState?.current?.records;
          if (Array.isArray(rec) && rec.length > 0 && extractSeriesIdFromFeedItem(rec[0])) {
            feedItems = rec;
            break;
          }
          hook = hook.next;
          hi += 1;
        }
        if (feedItems) break;

        fiber = fiber.return;
      }

      if (!feedItems || !feedItems.length) return null;

      const byIdx =
        swiperIndex != null && swiperIndex >= 0 && swiperIndex < feedItems.length
          ? feedItems[swiperIndex]
          : null;
      const byAttr = activeFeedAttr
        ? feedItems.find(
            (it) =>
              it &&
              (it.recommend_group_id === activeFeedAttr ||
                it.entry_id === activeFeedAttr ||
                it.item_id === activeFeedAttr ||
                it.detail?.recommend_group_id === activeFeedAttr ||
                it.detail?.vid === activeFeedAttr ||
                it.detail?.item_id === activeFeedAttr)
          ) || null
        : null;
      const byTitle = visibleTitle
        ? feedItems.find((it) => getFeedItemTitle(it) === visibleTitle) || null
        : null;

      let chosen = null;
      if (byIdx && (!visibleTitle || byIdx === byTitle || byIdx === byAttr)) {
        chosen = byIdx;
      } else if (byAttr) {
        chosen = byAttr;
      } else if (byTitle) {
        chosen = byTitle;
      } else if (byIdx) {
        chosen = byIdx;
      } else if (selectedEntryId) {
        chosen = feedItems.find((it) => it && it.entry_id === selectedEntryId) || null;
      }

      if (chosen) {
        return extractSeriesIdFromFeedItem(chosen);
      }
    } catch (_) {}

    return null;
  }

  function extractSeriesIdFromElement(el, { allowDescendantLinks = false } = {}) {
    if (!el) return null;
    if (el.getAttribute) {
      const href = el.getAttribute("href");
      const fromHref = extractSeriesIdFromUrlString(href);
      if (fromHref) return fromHref;
      for (const attr of ["data-series-id", "data-seriesid", "data-book-id", "data-id"]) {
        const v = el.getAttribute(attr);
        if (v && /^\d{10,30}$/.test(v)) return v;
      }
    }
    if (allowDescendantLinks && el.querySelectorAll) {
      const links = el.querySelectorAll('a[href*="/player/"], a[href*="series_id="], a[href*="video_series_id="]');
      for (const a of links) {
        if (!isElementVisible(a)) continue;
        const id = extractSeriesIdFromUrlString(a.getAttribute("href"));
        if (id) return id;
      }
    }
    try {
      const keys = Object.keys(el);
      for (const k of keys) {
        if (k.startsWith("__reactProps$")) {
          const id = extractSeriesIdFromObject(el[k]);
          if (id) return id;
        }
      }
      for (const k of keys) {
        if (k.startsWith("__reactFiber$")) {
          let fiber = el[k];
          for (let step = 0; step < 18 && fiber; step += 1) {
            const id =
              extractSeriesIdFromObject(fiber.memoizedProps) ||
              extractSeriesIdFromObject(fiber.pendingProps);
            if (id) return id;
            fiber = fiber.return;
          }
        }
      }
    } catch (_) {}
    return null;
  }

  function detectCurrentSeriesId() {
    const path = window.location.pathname || "";
    const playerMatch = path.match(/^\/(?:player|video|drama)\/(\d{6,30})(?:\/|$)/);
    if (playerMatch) return playerMatch[1];

    const params = new URLSearchParams(window.location.search || "");
    const qid = params.get("series_id") || params.get("video_series_id");
    if (qid && /^\d{6,30}$/.test(qid)) return qid;

    // 1. Active recommendation feed (?tab=feed / visible swiper feed)
    const activeSlide = getVisibleActiveFeedSlide();
    const visibleFeed = getVisibleFeedContainer();
    if (activeSlide || visibleFeed) {
      const feedId = detectActiveFeedSeriesId();
      if (feedId) return feedId;
      // On a live recommendation feed, only check the visible active slide's own props —
      // never fall through to document-wide links (which belong to the hidden 首页 tab).
      if (activeSlide) {
        const directSlideId = extractSeriesIdFromElement(activeSlide, { allowDescendantLinks: false });
        if (directSlideId) return directSlideId;
      }
      return null;
    }

    // 2. Active visible episode button in right-hand panel
    const epBtns = Array.from(
      document.querySelectorAll('button[class*="pc-episode-active-"], button[aria-label="第1集"]')
    );
    const activeEpBtn = epBtns.find((b) => isElementInViewport(b)) || epBtns.find((b) => isElementVisible(b));
    if (activeEpBtn) {
      const id = extractSeriesIdFromElement(activeEpBtn, { allowDescendantLinks: false });
      if (id) return id;
    }

    // 3. Currently playing (or visible) web <video> element and its local ancestors
    const webVideos = Array.from(document.querySelectorAll("video")).filter(
      (v) => v.id !== "hg-native-video" && isElementVisible(v)
    );
    const activeVideo =
      webVideos.find((v) => !v.paused && !v.ended && v.readyState > 1) ||
      webVideos[0];
    if (activeVideo) {
      let node = activeVideo;
      for (let i = 0; i < 10 && node && node !== document.body && node !== document.documentElement; i += 1) {
        // Stop before climbing into the whole page shell that may contain hidden tabs/nav
        if (node.querySelector && node.querySelector("header")) break;
        const id = extractSeriesIdFromElement(node, { allowDescendantLinks: false });
        if (id) return id;
        node = node.parentElement;
      }
    }

    // 4. Visible "查看更多 · 全XX集" button on the current view
    const moreBtn = Array.from(document.querySelectorAll("button, a")).find(
      (el) => isElementInViewport(el) && /查看更多/.test(el.textContent || "")
    );
    if (moreBtn) {
      const id = extractSeriesIdFromElement(moreBtn, { allowDescendantLinks: false });
      if (id) return id;
    }

    return null;
  }

  function ensureFullPlayerOverlay() {
    let overlay = document.getElementById("hg-full-player-overlay");
    if (overlay || !document.body) return overlay;

    overlay = document.createElement("div");
    overlay.id = "hg-full-player-overlay";
    overlay.innerHTML = `
      <div class="hg-fp-header" ${IS_MAC ? "data-tauri-drag-region" : ""}>
        <div class="hg-fp-meta" ${IS_MAC ? "data-tauri-drag-region" : ""}>
          <span class="hg-fp-title" id="hg-fp-title">加载中...</span>
          <span class="hg-fp-ep-tag" id="hg-fp-ep-tag">-</span>
          <span class="hg-fp-codec-tag" id="hg-fp-codec-tag">原生硬解</span>
        </div>
        <div class="hg-fp-header-right">
          <span class="hg-fp-version" data-hg-version>V ${APP_VERSION_FALLBACK}</span>
          <button class="hg-fp-btn hg-github-btn" id="hg-fp-github" type="button" title="打开 GitHub 仓库" data-hg-external-url="${REPO_URL}">GitHub</button>
          <div class="hg-theme-switch" role="group" aria-label="界面主题">
            <button type="button" class="hg-theme-opt" data-theme-choice="light" title="浅色主题" aria-label="浅色主题" aria-pressed="false">
              <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="4"/><path d="M12 2v2M12 20v2M4.93 4.93l1.41 1.41M17.66 17.66l1.41 1.41M2 12h2M20 12h2M4.93 19.07l1.41-1.41M17.66 6.34l1.41-1.41"/></svg>
              <span>浅色</span>
            </button>
            <button type="button" class="hg-theme-opt" data-theme-choice="dark" title="深色主题" aria-label="深色主题" aria-pressed="false">
              <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M21 12.8A9 9 0 1 1 11.2 3a7 7 0 0 0 9.8 9.8z"/></svg>
              <span>深色</span>
            </button>
            <button type="button" class="hg-theme-opt" data-theme-choice="system" title="跟随系统" aria-label="跟随系统" aria-pressed="false">
              <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="2" y="4" width="20" height="13" rx="2"/><path d="M8 21h8M12 17v4"/></svg>
              <span>系统</span>
            </button>
          </div>
        </div>
      </div>
      <div class="hg-fp-body">
        <div class="hg-fp-stage">
          <button class="hg-fp-btn" id="hg-fp-close" type="button" title="返回官网 (Esc)">
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><polyline points="15 18 9 12 15 6"/></svg>
          </button>
          <video id="hg-native-video" playsinline autoplay muted disablepictureinpicture></video>
          <div id="hg-fp-mini-placeholder">
            <div class="hg-mini-ph-icon">
              <svg width="36" height="36" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><rect x="2" y="4" width="20" height="16" rx="2"/><rect x="12" y="11" width="7" height="6" rx="1" fill="currentColor" fill-opacity="0.2"/></svg>
            </div>
            <div>正在独立小窗中播放</div>
            <div class="hg-mini-ph-sub" id="hg-fp-mini-ph-sub">播放进度已实时同步</div>
            <button class="hg-fp-btn is-on" id="hg-fp-mini-return" type="button">回到此处继续播放</button>
          </div>
          <div class="hg-fp-status" id="hg-fp-status">
            <div class="hg-fp-spinner" id="hg-fp-spinner"></div>
            <div id="hg-fp-status-text">正在获取全集片源...</div>
            <button class="hg-fp-btn" id="hg-fp-retry" type="button" style="display:none">重试本集</button>
          </div>
        </div>
        <aside class="hg-fp-drawer" id="hg-fp-drawer">
          <div class="hg-fp-drawer-head">
            <span id="hg-fp-drawer-count">选集</span>
          </div>
          <div class="hg-fp-grid" id="hg-fp-grid"></div>
        </aside>
      </div>
      <div class="hg-fp-footer">
        <div class="hg-fp-seek-row">
          <span class="hg-fp-time" id="hg-fp-time-cur">00:00</span>
          <div class="hg-fp-seek-track" id="hg-fp-seek-track">
            <div class="hg-fp-seek-tip" id="hg-fp-seek-tip">00:00</div>
            <div class="hg-fp-seek-bg">
              <div class="hg-fp-seek-buf" id="hg-fp-seek-buf"></div>
              <div class="hg-fp-seek-fill" id="hg-fp-seek-fill"></div>
              <div class="hg-fp-seek-thumb" id="hg-fp-seek-thumb"></div>
            </div>
          </div>
          <span class="hg-fp-time" id="hg-fp-time-dur">00:00</span>
        </div>
        <div class="hg-fp-ctrl-row">
          <div class="hg-fp-footer-left">
            <button class="hg-fp-btn hg-fp-icon-btn" id="hg-fp-prev" type="button" title="上一集 (↑ / K)">
              <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polygon points="19 20 9 12 19 4 19 20" fill="currentColor"/><line x1="5" y1="19" x2="5" y2="5"/></svg>
            </button>
            <button class="hg-fp-btn hg-fp-icon-btn" id="hg-fp-play" type="button" title="播放 / 暂停 (Space)"></button>
            <button class="hg-fp-btn hg-fp-icon-btn" id="hg-fp-next" type="button" title="下一集 (↓ / J)">
              <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polygon points="5 4 15 12 5 20 5 4" fill="currentColor"/><line x1="19" y1="5" x2="19" y2="19"/></svg>
            </button>
            <div class="hg-fp-vol-wrap" id="hg-fp-vol-wrap">
              <button class="hg-fp-btn hg-fp-icon-btn" id="hg-fp-mute" type="button" title="静音 / 取消静音 (M)，悬浮滚轮调音量"></button>
              <div class="hg-fp-vol-popover">
                <div class="hg-fp-vol-card">
                  <span class="hg-fp-vol-pct" id="hg-fp-vol-pct">0%</span>
                  <div class="hg-fp-vol-track" id="hg-fp-vol-track">
                    <div class="hg-fp-vol-rail">
                      <div class="hg-fp-vol-fill" id="hg-fp-vol-fill"></div>
                      <div class="hg-fp-vol-thumb" id="hg-fp-vol-thumb"></div>
                    </div>
                  </div>
                </div>
              </div>
            </div>
            <button class="hg-fp-btn" id="hg-fp-autonext" type="button" title="播完自动切下一集">连播</button>
          </div>
          <div class="hg-fp-footer-right">
            <div class="hg-fp-quality-wrap">
              <button class="hg-fp-btn" id="hg-fp-quality-btn" type="button" title="切换清晰度">自动 ▾</button>
              <div class="hg-fp-quality-menu" id="hg-fp-quality-menu" role="menu"></div>
            </div>
            <button class="hg-fp-btn" id="hg-fp-speed" type="button" title="切换倍速 ([ / ])">1x</button>
            <button class="hg-fp-btn" id="hg-fp-mini" type="button" title="打开独立小窗播放 (⌘⇧M)">小窗</button>
            <button class="hg-fp-btn hg-fp-icon-btn" id="hg-fp-pin" type="button" title="窗口置顶 (${IS_MAC ? "⌘" : "Ctrl"}+Shift+T)">
              <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 17v5"/><path d="M9 10.76a2 2 0 0 1-1.11 1.79l-1.78.9A2 2 0 0 0 5 15.24V16a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1v-.76a2 2 0 0 0-1.11-1.79l-1.78-.9A2 2 0 0 1 15 10.76V7a1 1 0 0 1 1-1 2 2 0 0 0 0-4H8a2 2 0 0 0 0 4 1 1 0 0 1 1 1z"/></svg>
            </button>
            <button class="hg-fp-btn" id="hg-fp-drawer-btn" type="button" title="选集列表 (E)">选集</button>
            <button class="hg-fp-btn hg-fp-icon-btn" id="hg-fp-fullscreen" type="button" title="全屏 / 退出全屏">
              <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polyline points="15 3 21 3 21 9"/><polyline points="9 21 3 21 3 15"/><line x1="21" y1="3" x2="14" y2="10"/><line x1="3" y1="21" x2="10" y2="14"/></svg>
            </button>
            <button class="hg-fp-btn hg-fp-icon-btn" id="hg-fp-help" type="button" title="快捷键说明 (?)">
              <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="2" y="6" width="20" height="12" rx="2"/><path d="M6 10h.01M10 10h.01M14 10h.01M18 10h.01M8 14h8"/></svg>
            </button>
          </div>
        </div>
      </div>
    `;

    const video = overlay.querySelector("#hg-native-video");
    const FP_SVG = {
      play: '<svg viewBox="0 0 24 24" fill="currentColor"><polygon points="6 4 20 12 6 20 6 4"/></svg>',
      pause: '<svg viewBox="0 0 24 24" fill="currentColor"><rect x="6" y="4" width="4" height="16" rx="1"/><rect x="14" y="4" width="4" height="16" rx="1"/></svg>',
      volHigh: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5"/><path d="M15.54 8.46a5 5 0 0 1 0 7.07"/><path d="M19.07 4.93a10 10 0 0 1 0 14.14"/></svg>',
      volLow: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5"/><path d="M15.54 8.46a5 5 0 0 1 0 7.07"/></svg>',
      volMute: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5"/><line x1="22" y1="9" x2="16" y2="15"/><line x1="16" y1="9" x2="22" y2="15"/></svg>',
    };
    const fpFmtTime = (sec) => {
      if (!Number.isFinite(sec) || sec < 0) return "00:00";
      const s = Math.floor(sec);
      return `${String(Math.floor(s / 60)).padStart(2, "0")}:${String(s % 60).padStart(2, "0")}`;
    };
    const fpPlayBtn = overlay.querySelector("#hg-fp-play");
    const fpMuteBtn = overlay.querySelector("#hg-fp-mute");
    const fpVolWrap = overlay.querySelector("#hg-fp-vol-wrap");
    const fpVolTrack = overlay.querySelector("#hg-fp-vol-track");
    const fpVolFill = overlay.querySelector("#hg-fp-vol-fill");
    const fpVolThumb = overlay.querySelector("#hg-fp-vol-thumb");
    const fpVolPct = overlay.querySelector("#hg-fp-vol-pct");
    const fpTimeCur = overlay.querySelector("#hg-fp-time-cur");
    const fpTimeDur = overlay.querySelector("#hg-fp-time-dur");
    const fpSeekTrack = overlay.querySelector("#hg-fp-seek-track");
    const fpSeekTip = overlay.querySelector("#hg-fp-seek-tip");
    const fpSeekBuf = overlay.querySelector("#hg-fp-seek-buf");
    const fpSeekFill = overlay.querySelector("#hg-fp-seek-fill");
    const fpSeekThumb = overlay.querySelector("#hg-fp-seek-thumb");

    const syncFpPlaybackUi = () => {
      if (fpPlayBtn) fpPlayBtn.innerHTML = video.paused ? FP_SVG.play : FP_SVG.pause;
      const eff = video.muted ? 0 : Math.max(0, Math.min(1, video.volume || 0));
      const pct = Math.round(eff * 100);
      if (fpMuteBtn) {
        fpMuteBtn.innerHTML = eff === 0 ? FP_SVG.volMute : eff < 0.5 ? FP_SVG.volLow : FP_SVG.volHigh;
      }
      if (fpVolPct) fpVolPct.textContent = `${pct}%`;
      if (fpVolFill) fpVolFill.style.height = `${pct}%`;
      if (fpVolThumb) fpVolThumb.style.bottom = `${pct}%`;
    };

    video.muted = readSavedMuted();
    video.volume = readSavedVolume();
    syncFpPlaybackUi();

    video.addEventListener("click", () => {
      if (video.paused) video.play().catch(() => {});
      else video.pause();
    });
    video.addEventListener("dblclick", () => {
      if (document.fullscreenElement) document.exitFullscreen().catch(() => {});
      else overlay.requestFullscreen?.().catch(() => {});
    });
    video.addEventListener("play", () => {
      syncFpPlaybackUi();
    });
    video.addEventListener("volumechange", () => {
      saveAudioPrefs(video.muted, video.volume);
      syncFpPlaybackUi();
    });
    video.addEventListener("ended", () => {
      if (fullPlayer.open && fullPlayer.autoNext) {
        playFullEpisodeByIndex(fullPlayer.currentIndex + 1);
      }
    });
    let fpSeeking = false;
    video.addEventListener("loadedmetadata", () => {
      if (fpTimeDur) fpTimeDur.textContent = fpFmtTime(video.duration);
    });
    video.addEventListener("timeupdate", () => {
      if (!fullPlayer.open || !fullPlayer.seriesId) return;
      const cur = video.currentTime || 0;
      const dur = video.duration || 0;
      if (fpTimeCur) fpTimeCur.textContent = fpFmtTime(cur);
      if (fpTimeDur) fpTimeDur.textContent = fpFmtTime(dur);
      if (!fpSeeking && dur > 0) {
        const pct = Math.max(0, Math.min(100, (cur / dur) * 100));
        if (fpSeekFill) fpSeekFill.style.width = `${pct}%`;
        if (fpSeekThumb) fpSeekThumb.style.left = `${pct}%`;
      }
      if (video.buffered && video.buffered.length > 0 && dur > 0 && fpSeekBuf) {
        const end = video.buffered.end(video.buffered.length - 1);
        fpSeekBuf.style.width = `${Math.max(0, Math.min(100, (end / dur) * 100))}%`;
      }
      const now = Date.now();
      if (now - fullPlayer.lastProgressSavedAt >= 3000) {
        fullPlayer.lastProgressSavedAt = now;
        const ep = fullPlayer.episodes[fullPlayer.currentIndex];
        if (ep && Number.isFinite(video.currentTime) && video.currentTime > 1) {
          saveSeriesProgress(fullPlayer.seriesId, ep.vid, ep.vid_index, video.currentTime);
        }
      }
    });
    video.addEventListener("pause", () => {
      syncFpPlaybackUi();
    });
    video.addEventListener("playing", () => {
      setFullPlayerStatus(false);
    });
    video.addEventListener("canplay", () => {
      if (fullPlayer.open && video.getAttribute("src")) {
        setFullPlayerStatus(false);
      }
    });
    video.addEventListener("seeked", () => {
      if (fullPlayer.open && video.getAttribute("src")) {
        setFullPlayerStatus(false);
      }
    });
    video.addEventListener("error", () => {
      if (!fullPlayer.open || !video.getAttribute("src")) return;
      setFullPlayerStatus(true, "视频播放失败，请点击重试或切换集数", true);
    });

    overlay.querySelector("#hg-fp-prev").addEventListener("click", () => {
      playFullEpisodeByIndex(fullPlayer.currentIndex - 1);
    });
    fpPlayBtn.addEventListener("click", () => {
      if (video.paused) video.play().catch(() => {});
      else video.pause();
    });
    overlay.querySelector("#hg-fp-next").addEventListener("click", () => {
      playFullEpisodeByIndex(fullPlayer.currentIndex + 1);
    });

    // Seek bar hover timestamp + drag & click
    const updateFpSeekTip = (clientX) => {
      if (!fpSeekTip || !Number.isFinite(video.duration) || video.duration <= 0) {
        if (fpSeekTip) fpSeekTip.classList.remove("ready");
        return;
      }
      const rect = fpSeekTrack.getBoundingClientRect();
      const ratio = Math.max(0, Math.min(1, (clientX - rect.left) / Math.max(1, rect.width)));
      const clampedPx = Math.max(22, Math.min(rect.width - 22, ratio * rect.width));
      fpSeekTip.style.left = `${clampedPx}px`;
      fpSeekTip.textContent = fpFmtTime(ratio * video.duration);
      fpSeekTip.classList.add("ready");
    };
    const seekFpFromX = (clientX) => {
      const rect = fpSeekTrack.getBoundingClientRect();
      const ratio = Math.max(0, Math.min(1, (clientX - rect.left) / Math.max(1, rect.width)));
      const pct = ratio * 100;
      fpSeekFill.style.width = `${pct}%`;
      fpSeekThumb.style.left = `${pct}%`;
      updateFpSeekTip(clientX);
      if (Number.isFinite(video.duration) && video.duration > 0) {
        video.currentTime = ratio * video.duration;
      }
    };
    fpSeekTrack.addEventListener("pointerdown", (e) => {
      e.stopPropagation();
      fpSeeking = true;
      fpSeekTrack.classList.add("dragging");
      fpSeekTrack.setPointerCapture(e.pointerId);
      seekFpFromX(e.clientX);
    });
    fpSeekTrack.addEventListener("pointermove", (e) => {
      updateFpSeekTip(e.clientX);
      if (!fpSeeking) return;
      seekFpFromX(e.clientX);
    });
    fpSeekTrack.addEventListener("pointerup", (e) => {
      if (!fpSeeking) return;
      fpSeeking = false;
      fpSeekTrack.classList.remove("dragging");
      try { fpSeekTrack.releasePointerCapture(e.pointerId); } catch (_) {}
    });

    // Vertical volume popover + wheel adjust
    const setFpVolume = (v, toast = false) => {
      const clamped = Math.max(0, Math.min(1, Math.round(v * 100) / 100));
      video.volume = clamped;
      video.muted = clamped === 0;
      saveAudioPrefs(video.muted, video.volume);
      syncFpPlaybackUi();
      if (toast) showToast(`音量 ${Math.round(clamped * 100)}%`);
    };
    fpMuteBtn.addEventListener("click", () => {
      video.muted = !video.muted;
      if (!video.muted && video.volume === 0) video.volume = readSavedVolume();
      saveAudioPrefs(video.muted, video.volume);
      syncFpPlaybackUi();
    });
    let fpVolDragging = false;
    const updateFpVolFromY = (clientY) => {
      const rect = fpVolTrack.getBoundingClientRect();
      setFpVolume(1 - (clientY - rect.top) / Math.max(1, rect.height));
    };
    fpVolTrack.addEventListener("pointerdown", (e) => {
      e.stopPropagation();
      fpVolDragging = true;
      fpVolWrap.classList.add("dragging");
      fpVolTrack.setPointerCapture(e.pointerId);
      updateFpVolFromY(e.clientY);
    });
    fpVolTrack.addEventListener("pointermove", (e) => {
      if (!fpVolDragging) return;
      updateFpVolFromY(e.clientY);
    });
    fpVolTrack.addEventListener("pointerup", (e) => {
      if (!fpVolDragging) return;
      fpVolDragging = false;
      fpVolWrap.classList.remove("dragging");
      try { fpVolTrack.releasePointerCapture(e.pointerId); } catch (_) {}
    });
    fpVolWrap.addEventListener("wheel", (e) => {
      if (Math.abs(e.deltaY) < 2) return;
      e.preventDefault();
      e.stopPropagation();
      const cur = video.muted ? 0 : video.volume || 0;
      setFpVolume(cur + (e.deltaY < 0 ? 0.05 : -0.05), true);
    }, { passive: false });

    overlay.querySelector("#hg-fp-pin").addEventListener("click", () => {
      invoke("toggle_always_on_top")
        .then((snap) => window.__HONGGUO_DESKTOP__.syncState(snap))
        .catch(() => {});
    });
    overlay.querySelector("#hg-fp-fullscreen").addEventListener("click", () => {
      if (document.fullscreenElement) document.exitFullscreen().catch(() => {});
      else overlay.requestFullscreen?.().catch(() => {});
    });
    overlay.querySelector("#hg-fp-help").addEventListener("click", () => {
      toggleHelpModal();
    });
    overlay.querySelector("#hg-fp-quality-btn").addEventListener("click", (e) => {
      e.stopPropagation();
      toggleQualityMenu();
    });
    overlay.addEventListener("click", (e) => {
      if (fullPlayer.qualityMenuOpen && !e.target.closest(".hg-fp-quality-wrap")) {
        toggleQualityMenu(false);
      }
    });
    overlay.querySelector("#hg-fp-mini-return").addEventListener("click", () => {
      invoke("close_mini_player")
        .then((snap) => window.__HONGGUO_DESKTOP__.syncState(snap))
        .catch(() => {});
    });
    overlay.querySelector("#hg-fp-mini").addEventListener("click", () => {
      if (desktopState.mini_mode) {
        invoke("close_mini_player")
          .then((snap) => window.__HONGGUO_DESKTOP__.syncState(snap))
          .catch(() => {});
      } else {
        requestOpenMini();
      }
    });
    overlay.querySelector("#hg-fp-speed").addEventListener("click", () => {
      const idx = SPEEDS.indexOf(fullPlayer.playbackRate);
      const next = SPEEDS[(idx + 1) % SPEEDS.length];
      setFullPlayerSpeed(next);
    });
    overlay.querySelector("#hg-fp-autonext").addEventListener("click", () => {
      fullPlayer.autoNext = !fullPlayer.autoNext;
      localStorage.setItem(AUTO_NEXT_KEY, fullPlayer.autoNext ? "1" : "0");
      syncFullPlayerHeaderButtons();
      showToast(fullPlayer.autoNext ? "🔁 已开启自动连播" : "已关闭自动连播");
    });
    overlay.querySelector("#hg-fp-drawer-btn").addEventListener("click", () => {
      toggleFullPlayerDrawer();
    });
    overlay.querySelector("#hg-fp-close").addEventListener("click", () => {
      closeFullPlayer();
    });
    overlay.querySelector("#hg-fp-retry").addEventListener("click", () => {
      playFullEpisodeByIndex(fullPlayer.currentIndex, { forceReload: true });
    });

    // Mouse wheel / trackpad vertical scroll on video stage switches previous/next episode
    let lastWheelSwitchAt = 0;
    const stageEl = overlay.querySelector(".hg-fp-stage");
    stageEl.addEventListener(
      "wheel",
      (e) => {
        if (!fullPlayer.open || fullPlayer.qualityMenuOpen) return;
        if (Math.abs(e.deltaY) < 18 || Math.abs(e.deltaX) > Math.abs(e.deltaY)) return;
        e.preventDefault();
        const now = Date.now();
        if (now - lastWheelSwitchAt < 450) return;
        lastWheelSwitchAt = now;
        if (e.deltaY > 0) {
          playFullEpisodeByIndex(fullPlayer.currentIndex + 1);
        } else {
          playFullEpisodeByIndex(fullPlayer.currentIndex - 1);
        }
      },
      { passive: false }
    );

    document.body.appendChild(overlay);
    syncFullPlayerHeaderButtons();
    applyTheme();
    syncVersionLabels();
    return overlay;
  }

  function setFullPlayerStatus(visible, message = "", isError = false) {
    const box = document.getElementById("hg-fp-status");
    const spinner = document.getElementById("hg-fp-spinner");
    const text = document.getElementById("hg-fp-status-text");
    const retry = document.getElementById("hg-fp-retry");
    if (!box) return;
    box.classList.toggle("show", !!visible);
    if (text && message) text.textContent = message;
    if (spinner) spinner.style.display = isError ? "none" : "block";
    if (retry) retry.style.display = isError ? "inline-flex" : "none";
  }

  function setFullPlayerSpeed(rate) {
    fullPlayer.playbackRate = rate;
    const video = document.getElementById("hg-native-video");
    if (video) video.playbackRate = rate;
    syncFullPlayerHeaderButtons();
    showToast(`⚡ 倍速 ${rate}x`);
  }

  function toggleFullPlayerDrawer(force) {
    const drawer = document.getElementById("hg-fp-drawer");
    if (!drawer) return;
    fullPlayer.drawerOpen = typeof force === "boolean" ? force : !fullPlayer.drawerOpen;
    drawer.classList.toggle("collapsed", !fullPlayer.drawerOpen);
    syncFullPlayerHeaderButtons();
  }

  function toggleQualityMenu(force) {
    const menu = document.getElementById("hg-fp-quality-menu");
    if (!menu) return;
    fullPlayer.qualityMenuOpen = typeof force === "boolean" ? force : !fullPlayer.qualityMenuOpen;
    if (fullPlayer.qualityMenuOpen) renderQualityMenu();
    menu.classList.toggle("open", fullPlayer.qualityMenuOpen);
  }

  function formatQualityLabel(id) {
    if (!id || id === "auto") return "自动";
    return String(id).toUpperCase();
  }

  function renderQualityMenu() {
    const menu = document.getElementById("hg-fp-quality-menu");
    if (!menu) return;
    menu.innerHTML = "";

    const options = [
      { id: "auto", label: "自动（最高画质）", sub: fullPlayer.activeQuality ? formatQualityLabel(fullPlayer.activeQuality) : "" },
    ];
    const tiers = Array.isArray(fullPlayer.availableQualities) && fullPlayer.availableQualities.length
      ? fullPlayer.availableQualities
      : [
          { id: "1080p", label: "1080P", codec: "" },
          { id: "720p", label: "720P", codec: "" },
          { id: "540p", label: "540P", codec: "" },
          { id: "360p", label: "360P", codec: "" },
        ];
    tiers.forEach((tier) => {
      options.push({
        id: String(tier.id || "").toLowerCase(),
        label: tier.label || formatQualityLabel(tier.id),
        sub: tier.codec ? String(tier.codec).toUpperCase() : "",
      });
    });

    options.forEach((opt) => {
      const btn = document.createElement("button");
      btn.type = "button";
      const isSelected = fullPlayer.preferredQuality === opt.id;
      btn.className = "hg-fp-quality-item" + (isSelected ? " active" : "");
      btn.innerHTML = `<span>${opt.label}</span><span class="hg-fp-quality-sub">${isSelected ? "✓ " : ""}${opt.sub || ""}</span>`;
      btn.addEventListener("click", (e) => {
        e.stopPropagation();
        selectFullPlayerQuality(opt.id);
      });
      menu.appendChild(btn);
    });
  }

  function selectFullPlayerQuality(qualityId) {
    const normalized = VALID_FULLPLAY_QUALITIES.has(qualityId) ? qualityId : "auto";
    toggleQualityMenu(false);
    if (fullPlayer.preferredQuality === normalized) return;
    fullPlayer.preferredQuality = normalized;
    try {
      localStorage.setItem(FULLPLAY_QUALITY_KEY, normalized);
    } catch (_) {}
    syncFullPlayerHeaderButtons();

    const video = document.getElementById("hg-native-video");
    const curTime = video && Number.isFinite(video.currentTime) ? video.currentTime : 0;
    const wasPaused = video ? video.paused : false;
    showToast(`🎞 正在切换清晰度：${normalized === "auto" ? "自动最高" : formatQualityLabel(normalized)}`);
    playFullEpisodeByIndex(fullPlayer.currentIndex, {
      resumeTime: curTime,
      autoPlay: !wasPaused,
    });
  }

  function syncFullPlayerHeaderButtons() {
    const speedBtn = document.getElementById("hg-fp-speed");
    const qualityBtn = document.getElementById("hg-fp-quality-btn");
    const autoBtn = document.getElementById("hg-fp-autonext");
    const drawerBtn = document.getElementById("hg-fp-drawer-btn");
    if (speedBtn) speedBtn.textContent = `${fullPlayer.playbackRate}x`;
    if (qualityBtn) {
      const shown = fullPlayer.preferredQuality === "auto"
        ? (fullPlayer.activeQuality ? `自动·${formatQualityLabel(fullPlayer.activeQuality)}` : "自动")
        : formatQualityLabel(fullPlayer.activeQuality || fullPlayer.preferredQuality);
      qualityBtn.textContent = `${shown} ▾`;
    }
    const pinFpBtn = document.getElementById("hg-fp-pin");
    if (pinFpBtn) {
      pinFpBtn.classList.toggle("is-on", !!desktopState.always_on_top);
    }
    const miniFpBtn = document.getElementById("hg-fp-mini");
    if (miniFpBtn) {
      miniFpBtn.classList.toggle("is-on", !!desktopState.mini_mode);
      miniFpBtn.textContent = desktopState.mini_mode ? "关小窗" : "小窗";
    }
    if (autoBtn) autoBtn.classList.toggle("is-on", fullPlayer.autoNext);
    if (drawerBtn) drawerBtn.classList.toggle("is-on", fullPlayer.drawerOpen);
  }

  function renderFullEpisodeGrid() {
    const grid = document.getElementById("hg-fp-grid");
    const count = document.getElementById("hg-fp-drawer-count");
    if (!grid) return;
    if (count) count.textContent = `全集选集（共 ${fullPlayer.episodes.length} 集）`;
    grid.innerHTML = "";
    const frag = document.createDocumentFragment();
    fullPlayer.episodes.forEach((ep, idx) => {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = "hg-ep-item" + (idx === fullPlayer.currentIndex ? " active" : "");
      btn.textContent = String(ep.vid_index || idx + 1);
      btn.title = ep.title || `第 ${ep.vid_index || idx + 1} 集`;
      btn.dataset.epIdx = String(idx);
      btn.addEventListener("click", () => {
        playFullEpisodeByIndex(idx);
        if (desktopState.mini_mode) toggleFullPlayerDrawer(false);
      });
      frag.appendChild(btn);
    });
    grid.appendChild(frag);
    const activeEl = grid.querySelector(".hg-ep-item.active");
    if (activeEl) activeEl.scrollIntoView({ block: "nearest" });
  }

  function highlightActiveEpisodeButton() {
    const grid = document.getElementById("hg-fp-grid");
    if (!grid) return;
    grid.querySelectorAll(".hg-ep-item").forEach((el) => {
      const active = Number(el.dataset.epIdx) === fullPlayer.currentIndex;
      el.classList.toggle("active", active);
      if (active) el.scrollIntoView({ block: "nearest" });
    });
  }

  async function playFullEpisodeByIndex(index, { resumeTime = 0, autoPlay = true } = {}) {
    if (!fullPlayer.open || !fullPlayer.episodes.length) return;
    if (index < 0) {
      showToast("已经是第 1 集了");
      return;
    }
    if (index >= fullPlayer.episodes.length) {
      showToast("🎉 已看完最后一集");
      return;
    }

    const seq = ++fullPlayer.requestSeq;
    fullPlayer.currentIndex = index;
    const ep = fullPlayer.episodes[index];
    const nextEp = fullPlayer.episodes[index + 1] || null;
    const nextEp2 = fullPlayer.episodes[index + 2] || null;

    const epTag = document.getElementById("hg-fp-ep-tag");
    const codecTag = document.getElementById("hg-fp-codec-tag");
    if (epTag) epTag.textContent = `第 ${ep.vid_index} / ${fullPlayer.episodes.length} 集`;
    if (codecTag) codecTag.textContent = "解析中...";
    highlightActiveEpisodeButton();
    setFullPlayerStatus(true, `正在准备第 ${ep.vid_index} 集（原生硬解）...`, false);

    const video = document.getElementById("hg-native-video");
    if (video) {
      video.pause();
      video.removeAttribute("src");
      video.load();
    }

    try {
      const res = await invoke("resolve_episode_stream", {
        seriesId: fullPlayer.seriesId,
        vid: ep.vid,
        quality: fullPlayer.preferredQuality,
        nextVid: nextEp ? nextEp.vid : null,
        nextVid2: nextEp2 ? nextEp2.vid : null,
      });
      if (seq !== fullPlayer.requestSeq || !fullPlayer.open) return;

      fullPlayer.activeQuality = String(res?.quality || "").toLowerCase();
      fullPlayer.availableQualities = Array.isArray(res?.available_qualities) ? res.available_qualities : [];
      syncFullPlayerHeaderButtons();

      const codecLabel = String(res?.codec || "mp4").toUpperCase();
      const qualityLabel = String(res?.quality || (res?.height ? `${Math.min(res.width || 0, res.height)}p` : "HD")).toUpperCase();
      if (codecTag) codecTag.textContent = `${qualityLabel} · ${codecLabel} 硬解`;

      if (!res?.stream_url || !video) {
        throw new Error("未返回有效播放流地址");
      }

      saveSeriesProgress(fullPlayer.seriesId, ep.vid, ep.vid_index, resumeTime);
      const bustUrl = `${res.stream_url}&_s=${seq}`;
      video.playbackRate = fullPlayer.playbackRate;

      const onMeta = () => {
        if (seq !== fullPlayer.requestSeq || !fullPlayer.open) return;
        video.playbackRate = fullPlayer.playbackRate;
        const shouldSeek = resumeTime > 1 && Number.isFinite(video.duration) && resumeTime < video.duration - 1;
        if (shouldSeek) {
          const onSeeked = () => {
            if (seq !== fullPlayer.requestSeq || !fullPlayer.open) return;
            setFullPlayerStatus(false);
            if (autoPlay) video.play().catch(() => {});
            else video.pause();
          };
          video.addEventListener("seeked", onSeeked, { once: true });
          video.currentTime = resumeTime;
        } else {
          setFullPlayerStatus(false);
          if (autoPlay) video.play().catch(() => {});
          else video.pause();
        }
      };
      video.addEventListener("loadedmetadata", onMeta, { once: true });
      video.src = bustUrl;
      video.load();
    } catch (err) {
      if (seq !== fullPlayer.requestSeq || !fullPlayer.open) return;
      const msg = typeof err === "string" ? err : err?.message || "解析片源失败";
      if (codecTag) codecTag.textContent = "加载失败";
      setFullPlayerStatus(true, `第 ${ep.vid_index} 集加载失败：${msg}`, true);
    }
  }

  async function openFullPlayer(explicitSeriesId) {
    const seriesId = explicitSeriesId || detectCurrentSeriesId();
    if (!seriesId) {
      showToast("请先点进一部短剧的详情页或播放页");
      return;
    }

    const overlay = ensureFullPlayerOverlay();
    if (!overlay) return;

    // Pause underlying official web video so audio never doubles
    document.querySelectorAll("video").forEach((v) => {
      if (v.id !== "hg-native-video") {
        try { v.pause(); } catch (_) {}
      }
    });

    fullPlayer.open = true;
    fullPlayer.seriesId = seriesId;
    document.documentElement.classList.add("hg-fullplay-open");
    overlay.classList.add("open");
    toggleFullPlayerDrawer(!desktopState.mini_mode);
    syncFullPlayerHeaderButtons();

    const titleEl = document.getElementById("hg-fp-title");
    if (titleEl) titleEl.textContent = "正在加载全集目录...";
    setFullPlayerStatus(true, "正在拉取 App 全集目录...", false);

    const seq = ++fullPlayer.requestSeq;
    try {
      const data = await invoke("fetch_full_episodes", { seriesId });
      if (seq !== fullPlayer.requestSeq || !fullPlayer.open) return;

      const episodes = Array.isArray(data?.episodes) ? data.episodes : [];
      if (!episodes.length) throw new Error("未获取到该剧集的分集列表");

      fullPlayer.seriesTitle = data.series_title || "短剧";
      fullPlayer.episodes = episodes;
      if (titleEl) titleEl.textContent = fullPlayer.seriesTitle;

      // Determine starting episode: web current episode > local saved progress > episode 1
      const webEpNum = getCurrentEpisodeNumber();
      const bestSaved = readProgressMap()[seriesId];

      let startIdx = 0;
      let resumeTime = 0;
      if (webEpNum && webEpNum > 1) {
        const found = episodes.findIndex((e) => Number(e.vid_index) === webEpNum);
        if (found >= 0) startIdx = found;
      } else if (bestSaved) {
        const found = episodes.findIndex(
          (e) =>
            String(e.vid) === String(bestSaved.vid) ||
            Number(e.vid_index) === Number(bestSaved.vid_index)
        );
        if (found >= 0) {
          startIdx = found;
          resumeTime = Number(bestSaved.time) || 0;
        }
      }

      fullPlayer.currentIndex = startIdx;
      renderFullEpisodeGrid();
      await playFullEpisodeByIndex(startIdx, { resumeTime });
    } catch (err) {
      if (seq !== fullPlayer.requestSeq || !fullPlayer.open) return;
      const msg = typeof err === "string" ? err : err?.message || "拉取全集失败";
      if (titleEl) titleEl.textContent = "加载失败";
      setFullPlayerStatus(true, `拉取全集目录失败：${msg}`, true);
    }
  }

  function closeFullPlayer() {
    if (!fullPlayer.open) return;
    toggleQualityMenu(false);
    fullPlayer.dismissedSeriesId = fullPlayer.seriesId;
    fullPlayer.open = false;
    fullPlayer.requestSeq += 1;
    document.documentElement.classList.remove("hg-fullplay-open");
    const overlay = document.getElementById("hg-full-player-overlay");
    if (overlay) overlay.classList.remove("open");
    const video = document.getElementById("hg-native-video");
    if (video) {
      try {
        const ep = fullPlayer.episodes[fullPlayer.currentIndex];
        if (fullPlayer.seriesId && ep && Number.isFinite(video.currentTime) && video.currentTime > 1) {
          saveSeriesProgress(fullPlayer.seriesId, ep.vid, ep.vid_index, video.currentTime);
        }
        video.pause();
        video.removeAttribute("src");
        video.load();
      } catch (_) {}
    }
    syncFullPlayerHeaderButtons();
  }

  function toggleHelpModal(forceState) {
    let modal = document.getElementById("hg-shortcut-modal");
    if (!modal && document.body) {
      const mod = IS_MAC ? "⌘" : "Ctrl";
      modal = document.createElement("div");
      modal.id = "hg-shortcut-modal";
      modal.innerHTML = `
        <div class="hg-modal-card" role="dialog" aria-label="桌面端快捷键说明">
          <div class="hg-modal-head">
            <div class="hg-modal-title">快捷键</div>
            <button class="hg-modal-close" type="button" aria-label="关闭">✕</button>
          </div>
          <div class="hg-grid">
            <div class="hg-row">
              <span>界面主题</span>
              <span class="hg-theme-switch" role="group" aria-label="界面主题">
                <button type="button" class="hg-theme-opt" data-theme-choice="light" title="浅色主题" aria-label="浅色主题" aria-pressed="false">浅色</button>
                <button type="button" class="hg-theme-opt" data-theme-choice="dark" title="深色主题" aria-label="深色主题" aria-pressed="false">深色</button>
                <button type="button" class="hg-theme-opt" data-theme-choice="system" title="跟随系统" aria-label="跟随系统" aria-pressed="false">系统</button>
              </span>
            </div>
            <div class="hg-row"><span>老板键（全局隐藏并暂停静音）</span><kbd>${mod} + Shift + H</kbd></div>
            <div class="hg-row"><span>独立小窗播放（全局开关）</span><kbd>${mod} + Shift + M</kbd></div>
            <div class="hg-row"><span>窗口置顶（全局切换）</span><kbd>${mod} + Shift + T</kbd></div>
            <div class="hg-row"><span>进入 / 退出内置全集播放器</span><kbd>U</kbd></div>
            <div class="hg-row"><span>下一集 / 上一集</span><span><kbd>↓</kbd> / <kbd>↑</kbd> · <kbd>J</kbd> / <kbd>K</kbd> · 滚轮</span></div>
            <div class="hg-row"><span>小窗内横/竖方向（自动/竖/横）</span><kbd>R</kbd></div>
            <div class="hg-row"><span>播放 / 暂停</span><kbd>Space</kbd></div>
            <div class="hg-row"><span>快进 / 快退</span><span><kbd>→</kbd> / <kbd>←</kbd></span></div>
            <div class="hg-row"><span>调节倍速（0.75x ~ 3x）</span><span><kbd>[</kbd> / <kbd>]</kbd></span></div>
            <div class="hg-row"><span>静音切换 / 清屏 / 全屏 / 选集</span><span><kbd>M</kbd> <kbd>C</kbd> <kbd>F</kbd> <kbd>E</kbd></span></div>
            <div class="hg-row"><span>打开 / 关闭此帮助面板</span><kbd>?</kbd></div>
            <div class="hg-row"><span>版本</span><span data-hg-version>V ${APP_VERSION_FALLBACK}</span></div>
            <div class="hg-row"><span>GitHub 仓库</span><button type="button" class="hg-modal-link" data-hg-external-url="${REPO_URL}">github.com/delaolao/duanju</button></div>
          </div>
        </div>
      `;
      modal.addEventListener("click", (e) => {
        if (e.target === modal || e.target.closest(".hg-modal-close")) {
          modal.classList.remove("open");
        }
      });
      document.body.appendChild(modal);
      applyTheme();
      syncVersionLabels();
    }
    if (!modal) return;
    if (typeof forceState === "boolean") {
      modal.classList.toggle("open", forceState);
    } else {
      modal.classList.toggle("open");
    }
  }

  function makeHeaderDraggable() {
    if (!IS_MAC) return;
    const header = document.querySelector('header[class*="pc-container-"]');
    if (header && !header.hasAttribute("data-tauri-drag-region")) {
      header.setAttribute("data-tauri-drag-region", "");
    }
  }

  function bindKeyboardShortcuts() {
    window.addEventListener(
      "keydown",
      (e) => {
        const target = e.target;
        const isTyping =
          target &&
          (target.tagName === "INPUT" ||
            target.tagName === "TEXTAREA" ||
            target.isContentEditable);

        if (e.key === "Escape") {
          const helpModal = document.getElementById("hg-shortcut-modal");
          if (helpModal && helpModal.classList.contains("open")) {
            helpModal.classList.remove("open");
            e.preventDefault();
            return;
          }
          if (fullPlayer.open) {
            e.preventDefault();
            if (fullPlayer.qualityMenuOpen) {
              toggleQualityMenu(false);
            } else if (desktopState.mini_mode && fullPlayer.drawerOpen) {
              toggleFullPlayerDrawer(false);
            } else {
              closeFullPlayer();
            }
            return;
          }
          return;
        }

        if (isTyping || e.metaKey || e.ctrlKey || e.altKey) return;

        if (e.key === "?" || (e.shiftKey && e.code === "Slash")) {
          e.preventDefault();
          toggleHelpModal();
          return;
        }

        if (e.code === "KeyU") {
          e.preventDefault();
          if (fullPlayer.open) closeFullPlayer();
          else openFullPlayer();
          return;
        }

        if (fullPlayer.open) {
          const video = document.getElementById("hg-native-video");
          switch (e.code) {
            case "Space":
              if (video) {
                e.preventDefault();
                e.stopPropagation();
                if (video.paused) video.play().catch(() => {});
                else video.pause();
              }
              return;
            case "ArrowLeft":
              if (video) {
                e.preventDefault();
                video.currentTime = Math.max(0, (video.currentTime || 0) - 5);
              }
              return;
            case "ArrowRight":
              if (video) {
                e.preventDefault();
                video.currentTime = Math.min(video.duration || Infinity, (video.currentTime || 0) + 5);
              }
              return;
            case "ArrowDown":
            case "KeyJ":
              e.preventDefault();
              playFullEpisodeByIndex(fullPlayer.currentIndex + 1);
              return;
            case "ArrowUp":
            case "KeyK":
              e.preventDefault();
              playFullEpisodeByIndex(fullPlayer.currentIndex - 1);
              return;
            case "BracketLeft": {
              e.preventDefault();
              const idx = Math.max(0, SPEEDS.indexOf(fullPlayer.playbackRate) - 1);
              setFullPlayerSpeed(SPEEDS[idx]);
              return;
            }
            case "BracketRight": {
              e.preventDefault();
              const idx = Math.min(SPEEDS.length - 1, SPEEDS.indexOf(fullPlayer.playbackRate) + 1);
              setFullPlayerSpeed(SPEEDS[idx]);
              return;
            }
            case "KeyM":
              if (video) {
                e.preventDefault();
                video.muted = !video.muted;
                showToast(video.muted ? "🔇 已静音" : "🔊 已取消静音");
              }
              return;
            case "KeyE":
              e.preventDefault();
              toggleFullPlayerDrawer();
              return;
            case "KeyF":
              if (video) {
                e.preventDefault();
                const fpOverlay = document.getElementById("hg-full-player-overlay");
                if (document.fullscreenElement) {
                  document.exitFullscreen().catch(() => {});
                } else if (fpOverlay && fpOverlay.requestFullscreen) {
                  fpOverlay.requestFullscreen().catch(() => {});
                } else if (video.requestFullscreen) {
                  video.requestFullscreen().catch(() => {});
                } else if (video.webkitEnterFullscreen) {
                  try { video.webkitEnterFullscreen(); } catch (_) {}
                }
              }
              return;
            default:
              return;
          }
        }

        const isPlayerPage = window.location.pathname.startsWith("/player");
        if (!isPlayerPage) return;

        switch (e.code) {
          case "ArrowDown":
          case "KeyJ":
            e.preventDefault();
            switchEpisode(1);
            break;
          case "ArrowUp":
          case "KeyK":
            e.preventDefault();
            switchEpisode(-1);
            break;
          case "KeyM":
            e.preventDefault();
            toggleMute();
            break;
          case "BracketLeft":
            e.preventDefault();
            stepPlaybackRate(-1);
            break;
          case "BracketRight":
            e.preventDefault();
            stepPlaybackRate(1);
            break;
          case "KeyF": {
            const fsBtn = document.querySelector("xg-icon.xgplayer-fullscreen");
            if (fsBtn) {
              e.preventDefault();
              fsBtn.click();
            }
            break;
          }
          case "KeyC": {
            const cleanBtn = document.querySelector(
              'button[data-testid="player-clean-screen-switch"]'
            );
            if (cleanBtn) {
              e.preventDefault();
              cleanBtn.click();
            }
            break;
          }
          case "KeyE":
            e.preventDefault();
            toggleEpisodePanel();
            break;
          default:
            break;
        }
      },
      true
    );
  }

  window.__HONGGUO_DESKTOP__ = {
    pauseVideo,
    bossPause,
    toggleMute,
    showToast,
    toggleHelp: toggleHelpModal,
    openFullPlayer,
    closeFullPlayer,
    requestOpenMini,
    pauseForMini,
    resumeFromMini,
    syncLocalProgress,
    syncState(snapshot) {
      if (!snapshot) return;
      desktopState.always_on_top = !!snapshot.always_on_top;
      desktopState.mini_mode = !!snapshot.mini_mode;
      desktopState.mini_landscape = !!snapshot.mini_landscape;
      if (typeof snapshot.mini_autohide === "boolean") {
        desktopState.mini_autohide = snapshot.mini_autohide;
      }
      if (typeof snapshot.version === "string" && snapshot.version.trim()) {
        desktopState.version = snapshot.version.trim();
      }
      applyRootClasses();
      syncFullPlayerHeaderButtons();
    },
  };

  function isDramaRoute() {
    const p = window.location.pathname || "";
    return p.startsWith("/player") || p.startsWith("/detail") || p.startsWith("/video/");
  }

  function isRecommendFeedPage() {
    if (fullPlayer.open || desktopState.mini_mode || isDramaRoute()) return false;
    if (getVisibleActiveFeedSlide() || getVisibleFeedContainer()) return true;
    const videos = document.querySelectorAll("video");
    for (const v of videos) {
      if (v.id !== "hg-native-video" && isElementVisible(v)) {
        return true;
      }
    }
    return false;
  }

  function ensureRecommendHint() {
    if (!document.body) return null;
    let el = document.getElementById("hg-recommend-hint");
    if (!el) {
      el = document.createElement("div");
      el.id = "hg-recommend-hint";
      el.innerHTML = `
        <button class="hg-hint-action" id="hg-hint-open-player" type="button" title="按 U 键或点击进入全集播放器">
          <span>按</span><kbd>U</kbd><span>进入播放器</span>
        </button>
        <span class="hg-hint-sep"></span>
        <button class="hg-hint-action" id="hg-hint-open-help" type="button" title="按 ? 查看全部快捷键">
          <kbd>?</kbd><span>快捷键</span>
        </button>
      `;
      el.querySelector("#hg-hint-open-player").addEventListener("click", () => {
        openFullPlayer();
      });
      el.querySelector("#hg-hint-open-help").addEventListener("click", () => {
        toggleHelpModal();
      });
      document.body.appendChild(el);
    }
    return el;
  }

  function syncRecommendHint() {
    const el = ensureRecommendHint();
    if (!el) return;
    el.classList.toggle("show", isRecommendFeedPage());
  }

  function silenceUnderlyingWebVideos() {
    if (!fullPlayer.open) return;
    document.querySelectorAll("video").forEach((v) => {
      if (v.id !== "hg-native-video" && !v.paused) {
        try {
          v.pause();
          v.muted = true;
        } catch (_) {}
      }
    });
  }

  function maybeAutoOpenFullPlayer() {
    if (!isDramaRoute()) {
      fullPlayer.dismissedSeriesId = null;
      return;
    }
    const sid = detectCurrentSeriesId();
    if (!sid) return;
    if (fullPlayer.dismissedSeriesId && fullPlayer.dismissedSeriesId !== sid) {
      fullPlayer.dismissedSeriesId = null;
    }
    if (fullPlayer.open) {
      if (fullPlayer.seriesId !== sid) {
        openFullPlayer(sid);
      }
      return;
    }
    if (fullPlayer.dismissedSeriesId !== sid) {
      openFullPlayer(sid);
    }
  }

  function hookHistoryNavigation() {
    const wrap = (method) => {
      const orig = history[method];
      if (typeof orig !== "function") return;
      history[method] = function (...args) {
        const ret = orig.apply(this, args);
        // 路由地址已同步更新，立即切换净化状态，避免新页面首帧闪现待隐藏内容。
        applyRootClasses();
        setTimeout(() => {
          syncFullPlayerHeaderButtons();
          maybeAutoOpenFullPlayer();
          syncRecommendHint();
          scheduleUiSync();
        }, 0);
        return ret;
      };
    };
    wrap("pushState");
    wrap("replaceState");
    window.addEventListener("popstate", () => {
      applyRootClasses();
      setTimeout(() => {
        syncFullPlayerHeaderButtons();
        maybeAutoOpenFullPlayer();
        syncRecommendHint();
        scheduleUiSync();
      }, 0);
    });
  }

  let observerStarted = false;
  let lastHref = "";
  let uiSyncFrame = 0;
  function syncPageUi() {
    cleanOfficialUi();
    makeHeaderDraggable();
    if (window.location.href !== lastHref) {
      lastHref = window.location.href;
      syncFullPlayerHeaderButtons();
      maybeAutoOpenFullPlayer();
    }
    syncRecommendHint();
    silenceUnderlyingWebVideos();
  }
  function scheduleUiSync() {
    if (uiSyncFrame) return;
    const schedule = window.requestAnimationFrame || ((cb) => setTimeout(cb, 16));
    uiSyncFrame = schedule(() => {
      uiSyncFrame = 0;
      syncPageUi();
    });
  }
  const observer = new MutationObserver(scheduleUiSync);

  function startObserver() {
    if (observerStarted || !document.documentElement) return;
    observerStarted = true;
    lastHref = window.location.href;
    observer.observe(document.documentElement, {
      childList: true,
      subtree: true,
    });
  }

  function boot() {
    if (!themeClickBound) {
      themeClickBound = true;
      document.addEventListener(
        "click",
        (e) => {
          const target = e.target;
          if (!target || !target.closest) return;
          const themeBtn = target.closest(".hg-theme-switch [data-theme-choice]");
          if (themeBtn) {
            e.preventDefault();
            e.stopPropagation();
            setThemePref(themeBtn.dataset.themeChoice);
            return;
          }
          const externalLink = target.closest("[data-hg-external-url]");
          if (externalLink) {
            e.preventDefault();
            e.stopPropagation();
            const url = externalLink.getAttribute("data-hg-external-url");
            if (!url) return;
            invoke("open_external_url", { url }).catch(() => {
              try {
                window.open(url, "_blank", "noopener,noreferrer");
              } catch (_) {}
            });
          }
        },
        true
      );
    }
    applyTheme();
    injectStyles();
    applyRootClasses();
    cleanOfficialUi();
    makeHeaderDraggable();
    hookHistoryNavigation();
    startObserver();
    maybeAutoOpenFullPlayer();
    syncRecommendHint();

    invoke("get_desktop_state")
      .then((snap) => window.__HONGGUO_DESKTOP__.syncState(snap))
      .catch(() => {});
  }

  function bootstrapEarlyUi() {
    injectStyles();
    applyRootClasses();
    if (document.documentElement && document.getElementById("hg-desktop-style")) return;
    const earlyObserver = new MutationObserver(() => {
      injectStyles();
      applyRootClasses();
      if (document.documentElement && document.getElementById("hg-desktop-style")) {
        earlyObserver.disconnect();
      }
    });
    earlyObserver.observe(document, { childList: true, subtree: true });
  }

  if (systemThemeQuery) {
    const onSystemThemeChange = () => {
      if (themePref === "system") applyTheme();
    };
    if (typeof systemThemeQuery.addEventListener === "function") {
      systemThemeQuery.addEventListener("change", onSystemThemeChange);
    } else if (typeof systemThemeQuery.addListener === "function") {
      systemThemeQuery.addListener(onSystemThemeChange);
    }
  }

  bootstrapEarlyUi();
  bindKeyboardShortcuts();

  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", boot, { once: true });
    window.addEventListener("load", boot, { once: true });
  } else {
    boot();
  }
})();
