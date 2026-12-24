# 隐私与数据处理说明

生效日期：2026-12-23（duanju 0.2.0）

duanju 是本地运行的桌面客户端，**没有项目方运营的服务器、账号系统、统计 SDK、遥测或云同步**。本说明列出程序运行时会访问的网络和写入本机的数据。

## 本机保存的数据

以下数据保存在当前用户的应用数据目录（由 Tauri 使用应用标识 `com.delaolao.duanju` 推导，例如 Windows 的 `%APPDATA%` / `%LOCALAPPDATA%` 或 macOS 的 `~/Library/Application Support`）：

| 数据 | 位置/形式 | 用途 |
| --- | --- | --- |
| 主窗口位置与大小 | 应用配置目录 `window-state.json` | 下次启动恢复窗口 |
| 小窗移开自动隐藏偏好 | 应用配置目录 `preferences.json` | 记住用户选择；默认关闭 |
| 内置播放进度 | WebView 对官网域名的 `localStorage` | 续播、小窗/主窗同步 |
| 画质、音量、静音、连播偏好 | WebView `localStorage` / `sessionStorage` | 保持观看偏好 |
| 官网登录 cookie、缓存与站点存储 | 应用独立的 WebView2/WKWebView 数据目录 | 官网正常显示与请求；duanju 不提取或上传这些 cookie |

duanju 不收集真实姓名、手机号、通讯录、定位、设备硬件指纹或广告标识。程序日志仅输出到启动它的终端/标准错误，未实现远程日志上传。

## 联网行为

运行时会直接连接第三方服务，主要包括：

- `https://hongguoduanju.com/` 及其子域、静态资源/CDN：加载官网页面与站内内容。
- 字节系 App API 域名（如 `*.fqnovel.com`、`*.snssdk.com`）：匿名设备注册、剧集目录、播放地址与备用片源请求。
- 允许列表内的媒体 CDN 域名（`qznovelvod.com`、`fqnovelvod.com`、`douyinvod.com`，以及其重定向到的 `bdcgslb.com`、`smtcdns.com`、`vegslb.com` 子域）：下载用于本地解密播放的媒体分片。
- 系统浏览器打开外部链接时，目标地址由用户点击或官网决定，并交由操作系统默认浏览器处理。

内置播放器请求使用运行时生成的匿名设备/安装标识，不携带官网登录 cookie。第三方服务仍会按其自身隐私政策处理 IP 地址、请求头及匿名标识；这些处理不受本项目控制。

本地解密代理仅绑定 `127.0.0.1` 的随机端口，并使用每次启动随机生成的访问 token；不会对局域网或公网开放。

## 删除数据

退出应用后：

1. 删除应用配置目录及 WebView 数据目录（含 `com.delaolao.duanju` 的目录）；
2. 如需清除第三方站点数据，也可在客户端内清除站点数据，或删除整个应用 WebView 数据目录；
3. 卸载应用不会自动代表第三方网站删除其服务器上已有的数据，相关请求需联系对应服务提供者。

## 联系方式

隐私问题请通过项目仓库的 Issue 或 Security 报告渠道联系维护者：[delaolao/duanju](https://github.com/delaolao/duanju)。请勿在公开 Issue 中粘贴个人 cookie、token 或未公开漏洞细节。
