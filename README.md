<p align="center"><img src="assets/app-icon.png" width="112" alt="duanju icon"></p>

# duanju

**duanju** 是一个精简、专注播放体验的跨平台短剧桌面客户端，基于 Tauri 2、Rust 与系统 WebView 构建。

当前版本：**v0.2.3** · [更新日志](CHANGELOG.md) · [GitHub Releases](https://github.com/delaolao/duanju/releases) · [取流协议与排障](docs/PLAYBACK_PROTOCOL.md)

> **非官方声明**：duanju 是独立的开源技术项目，与红果短剧及其运营主体不存在隶属、合作、代言或授权关系。“红果短剧”等第三方名称仅用于说明兼容对象。

## 功能特性

- **轻量原生架构**：复用 macOS WKWebView / Windows WebView2，无需捆绑 Chromium，安装包与内存占用较小。
- **内置全集播放器**：自动接管官网短剧页面，或在推荐流按 `U` 进入。支持完整选集、自动连播、后续分集预取、画质切换（`自动` / `360P`–`1080P`）以及 `0.75×`–`3×` 倍速。
- **多路由片源解析**：Rust 侧使用运行期匿名设备身份与当前 App `7.4.7.32` V5 协议取流；主路径为 `video_tab` GET，回退到现代单集模型 POST 与可信 `fallback_api`，优先获取 WebView 可硬解的 H.264 / HEVC。Windows 的 `自动` 画质会优先选择可用的最佳 H.264 档位。协议细节、域名边界和排障步骤见 [docs/PLAYBACK_PROTOCOL.md](docs/PLAYBACK_PROTOCOL.md)。
- **渐进解密与本地流代理**：支持 AES-128-CTR CENC MP4 完整/渐进解密，通过仅监听 `127.0.0.1` 的带随机 token 的 Range 服务提供给播放器。
- **独立小窗播放**：支持默认置顶、竖屏/横屏方向切换（`R`）、进度回传；可选“移开自动隐藏”（默认关闭，偏好会持久化）。
- **全局快捷键**：老板键隐藏并暂停静音、一键小窗、一键置顶。
- **本地记录**：播放进度、静音/音量、清晰度与连播设置保存在本机，不需要账号。
- **播放器主题**：内置全集播放器采用橄榄绿 / 墨绿配色与栅格线质感，视频播放区保持纯黑；支持浅色、深色与跟随系统切换，Windows 主窗口标题栏同步主题配色。
- **仓库与版本**：播放器顶部与快捷键帮助面板提供 GitHub 仓库入口，并显示当前版本号。
- **专注观看的界面**：隐藏直播、登录、注册、评论、收藏、点赞、官网 Logo、弹幕、下载/“扫码安装”引导、官网带解锁限制的选集区及其左下“查看更多/选集 · 全N集”入口、榜单顶部 banner、页脚公司备案信息；官网播放器底部移除画质与倍速入口，仅保留基础播放控制。滚动时官网自动触发的全屏安装引导也会在首帧隐藏。快捷键帮助标题仅显示“快捷键”。
- **较窄窗口搜索适配**：官网在窄于 1240px 时会隐藏文字搜索框；duanju 在 760–1239px 的桌面宽度下保留并右对齐完整搜索输入框。

### 明确不提供

登录、注册、账号云同步、自研弹幕、评论、收藏、点赞、直播入口均不在当前版本范围内。官网右侧选集常常带 App 解锁限制，因此整块隐藏；观看完整分集请使用 `U` 打开内置播放器。

## 快速上手

1. 启动后进入官网推荐流。顶部可用推荐、分类、榜单与搜索；首页入口已隐藏。
2. 直接观看时使用官网基础播放器；需要选集、画质或倍速时按 `U`（或点击左上角“进入播放器”）。
3. 内置播放器中按 `E` 展开/收起选集，`[` / `]` 调倍速，`F` 全屏，`Cmd/Ctrl + Shift + M` 切换独立小窗。
4. 按 `?` 查看快捷键帮助。

### 快捷键

| 功能 | macOS | Windows |
| :--- | :--- | :--- |
| 老板键（隐藏并暂停静音） | `Cmd + Shift + H` | `Ctrl + Shift + H` |
| 独立小窗播放（全局切换） | `Cmd + Shift + M` | `Ctrl + Shift + M` |
| 窗口置顶（全局切换） | `Cmd + Shift + T` | `Ctrl + Shift + T` |
| 进入 / 退出内置全集播放器 | `U` | `U` |
| 下一集 / 上一集 | `↓` / `↑`、`J` / `K`、滚轮 | 同左 |
| 小窗横竖方向（自动/竖/横） | `R` | `R` |
| 播放 / 暂停 | `Space` | `Space` |
| 快进 / 快退 5 秒 | `→` / `←` | `→` / `←` |
| 倍速（内置播放器，0.75×–3×） | `[` / `]` | `[` / `]` |
| 静音 / 清屏 / 全屏 / 选集 | `M` / `C` / `F` / `E` | 同左 |
| 快捷键帮助 | `?` | `?` |

## 项目结构

```text
duanju/
├── src/
│   ├── index.html              # 本地跳转/兜底页
│   └── mini.html               # 独立小窗播放器
├── src-tauri/
│   ├── tauri.conf.json         # Tauri 窗口与打包配置
│   ├── Cargo.toml              # Rust 依赖与构建配置
│   ├── capabilities/           # Tauri 权限声明
│   └── src/
│       ├── main.rs / lib.rs    # 窗口、托盘、全局快捷键、IPC
│       ├── state.rs            # 主窗/小窗状态、偏好与本地持久化
│       ├── inject.js           # 官网注入：界面净化、内置播放器、快捷键、小窗联动
│       └── hg/                 # 匿名设备、API 取流、签名、MP4 解密、本地流服务
├── docs/                       # 架构、隐私、内部过程记录
├── assets/app-icon.png         # 1024px 原创源图标
├── LICENSE                     # GNU GPL v3.0 全文
└── .github/workflows/          # CI 与发布构建
```

更详细的数据流、线程与安全边界见 [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)。

## 开发与构建

### 环境要求

- **Node.js**：22（`.nvmrc` / `package.json` 约束 `>=22 <23`）
- **Rust**：stable（`rustup` / `cargo`）
- **Windows**：Microsoft Edge WebView2、Visual Studio C++ Build Tools
- **macOS**：Xcode Command Line Tools；当前自动化实机验证以 Windows 为主

### 常用命令

```sh
npm ci

# 启动开发模式
npm run dev

# 运行 Rust 单元测试
cargo test --manifest-path src-tauri/Cargo.toml --locked

# 前端脚本语法检查
node --check src-tauri/src/inject.js

# 构建当前平台安装包
npm run build
```

Windows 输出 NSIS `.exe` / WiX `.msi`；macOS 输出 `.dmg` / `.app`。发布工作流见 [.github/workflows/release.yml](.github/workflows/release.yml)，PR/push 检查见 [.github/workflows/ci.yml](.github/workflows/ci.yml)。

## 隐私与数据

duanju 没有项目方服务器，也不内置统计、遥测或云同步。详细数据流与本地保存位置见 [PRIVACY.md](PRIVACY.md)。

## 已知限制

- 项目依赖第三方网页与 App 接口的当前结构；上游改版、风控或接口字段变化可能导致净化规则或播放链路暂时失效。
- v0.2.3 已恢复 2026-12-24 的 App `7.4.7.32` 播放取源；若之后再次出现 `EMPTY_RESPONSE`，请先按 [取流排障说明](docs/PLAYBACK_PROTOCOL.md#下次取流再次失效时) 区分接口变化与本地网络问题。
- 系统 WebView 不支持 ByteVC2；Windows 播放 HEVC 依赖系统/硬件解码能力，因此自动模式优先 H.264。个别分集若上游无兼容片源会返回 `NO_COMPATIBLE_SOURCE`。
- 当前未提供 Linux 安装包；macOS 构建配置保留，但发布签名/公证与双平台实机回归需在对应环境执行。
- 自动化测试集中在 Rust 解析/签名/解密模块；官网 DOM 净化规则和窗口交互仍主要依赖人工与运行级回归。

## 许可证与致谢

本项目以 **GNU General Public License v3.0 only（GPL-3.0-only）** 发布，完整条款见 [LICENSE](LICENSE)。你可以按许可证复制、修改和再分发；分发二进制时须同时提供相应源码并保留许可证与版权声明。

本项目是 **hongguo-desktop** 的精简重构版；`src-tauri/src/hg/` 中多个模块从 [@jackotom/hongguo-drama](https://github.com/jackotom/hongguo-drama)（GPLv3）移植/借鉴，保留其 SPDX 声明；亦感谢 [@xiaoyou-mete/hongguo-desktop](https://github.com/xiaoyou-mete/hongguo-desktop) 的原有桌面端实现。第三方依赖与商标归属见 [NOTICE](NOTICE) 与 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)。

## 免责声明

- 项目仅供个人学习、技术研究与互操作性实践，不保证任何第三方内容的可用性、完整性或合法性。
- 视频、图片、文字等内容的著作权归各自权利人所有；本项目不授予任何第三方内容或商标的使用权。
- 使用本项目访问第三方服务时，应遵守适用法律法规及平台规则；使用者自行承担相关责任。
