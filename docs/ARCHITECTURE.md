# 架构说明

## 总览

duanju 由 **Tauri 2 + Rust 后端 + 系统 WebView 中的注入脚本** 组成，没有独立前端打包器或 Node 运行时依赖。

```text
WebView（https://hongguoduanju.com）
  ├─ 官网页面 / 原生播放器
  └─ inject.js
       ├─ 界面净化（CSS + 窄范围语义兜底）
       ├─ 内置播放器 / 快捷键 / 弹幕已移除
       └─ Tauri IPC（capabilities 限定）
                 │
Rust 后端（src-tauri/src）
  ├─ lib.rs：窗口、托盘、全局快捷键、导航策略、IPC
  ├─ state.rs：主窗/小窗设置、本地偏好
  └─ hg/
       ├─ device.rs：匿名设备注册
       ├─ api.rs：目录/播放地址解析、签名、URL 白名单
       ├─ signature.rs / sm3.rs / v5.rs：请求签名
       ├─ mp4_decrypt.rs：CENC MP4 完整/流式解密
       └─ stream_server.rs：127.0.0.1 Range HTTP 服务
                 │
             系统 WebView <video>
```

## 播放数据流

1. 注入脚本在推荐流检测剧集 ID，按 `U` 调用 `resolve_episode_stream` 或预热接口。
2. Rust `HgEngine` 注册/复用一个运行期匿名设备，通过多个官方边缘路由获取剧集目录和播放模型；v0.2.3 起使用 App `7.4.7.32` V5 协议（`field21=369`、完整设备信封），主路径是 `video_tab`，再回退到现代单集模型 POST。详情见 [PLAYBACK_PROTOCOL.md](PLAYBACK_PROTOCOL.md)。
3. `api.rs` 校验媒体 URL：HTTPS、443、无 userinfo、域名在媒资白名单（含实际 CDN 重定向域名 `bdcgslb.com`、`smtcdns.com`、`vegslb.com`）；备用 API 另用可信域名白名单。共享 `reqwest` 客户端只跟随允许列表内的重定向，最多 5 跳。
4. 首块 256KB `Range` 探测判断普通 200、206、fast-start 加密 MP4 或需整文件回退；响应采用有界流式读取。
5. 未加密媒体直接渐进缓存；CENC 媒体按 sample 表构建解密计划，AES-128-CTR 解密后移除 `sinf/senc/saiz/saio` 等保护元数据并修正 `stco/co64`。
6. 已解密数据经 `stream_server.rs` 的本地 Range HTTP 服务交给 WebView `<video>`；每进程随机 token 校验请求。
7. 播放完成/切集时更新本地进度；小窗通过 Rust 内存会话与窗口状态回传进度。

## 解析安全模型

- `mp4_decrypt.rs` 对 box 深度、样本数、表条目数设上限；所有表偏移做 checked 运算，错误输入返回 `Err`，不 panic/不按文件声明值无限分配。
- CENC metadata 仅接受标准 `tenc`，样本范围不得重叠，不得指向 `moov` 之前或文件之外。
- 响应体累计长度有硬上限，缺少 `Content-Length` 也不能绕过。
- 网络错误不携带 cookie；内置播放不使用官网 cookie。

## 界面净化

- `inject.js` 在文档创建早期通过 `bootstrapEarlyUi()` 注入 CSS 并设置 `html.hg-purify`；路由切换同步更新 `hg-rank-page`，避免首帧闪现。
- 优先使用稳定类名前缀/属性选择器；只有无法用 CSS 表达的文本型入口才由 `cleanOfficialUi()` 做窄范围匹配并添加 `hg-clean-hidden`。
- 净化在官网域名上生效；主窗口远程页面只保留必要的 IPC 权限，不拥有 shell/文件系统能力。

## 线程与状态

- Tauri 异步运行时承载 HTTP、解密代理与本地流任务。
- CPU 密集解密通过 `spawn_blocking` 或流式分片执行。
- 小窗自动隐藏 watcher 为轻量后台线程：仅开启自动隐藏且小窗存在时 30ms 检查鼠标，其余时间休眠降频。

## 数据与隐私

见 [../PRIVACY.md](../PRIVACY.md)。程序不包含遥测或项目方 API。

## 修改指引

- 官网 DOM：先按现有净化规则实测；不要把视频正文/搜索输入误纳入通用文本过滤。
- 播放内核：修改解析路径时同步扩充负向测试与字节级一致性测试。
- Tauri 命令：新增 IPC 时同步更新 `build.rs` 与 `capabilities/*.json`，保持最小权限。
