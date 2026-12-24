# 内置播放器取流协议与排障说明

本文记录 duanju v0.2.3（2026-12-24）修复“无法获取真实视频地址 / `EMPTY_RESPONSE`”的依据、实现边界与回归方法。协议由第三方服务控制，可能随时变化；这里只记录公开客户端兼容所需的工程事实，不包含账号 cookie、签名 URL 或运行期设备身份。

## 故障现象

内置播放器点击任意分集后立即显示：

```text
第 1 集加载失败：EMPTY_RESPONSE
```

`EMPTY_RESPONSE` 来自 `src-tauri/src/hg/api.rs::execute_json`：HTTP 状态码为 200，但响应正文长度为 0。它发生在“解析播放模型”阶段，不是 MP4 解密或 `<video>` 解码失败。

## 定位过程

2026-12-24 在本机运行 v0.2.2 并用多个推荐流分集复现：

| 请求 | HTTP | 正文 |
| --- | --- | --- |
| `POST /novel/player/video_detail/v1/` | 200 | 约 0.8–1.0 MB 的有效 JSON，目录、标题、`vid` 正常 |
| 旧版 `GET /reading/bookapi/video_tab/multi_video_model/v1/` | 200 | `Content-Length: 0` |
| 旧版 `POST /novel/player/multi_video_model/preload/v1` | 200 | 空正文 |
| 旧版 `POST /novel/player/multi_video_model/player/v1` | 200 | 空正文 |

因此：

- 网络、DNS、TLS、设备注册及分集目录并未整体失效；
- 服务端仍然接受 v3 player 签名的详情接口，但拒绝了旧播放模型的签名/请求档案；
- 继续换边缘节点、重试或放宽下载白名单都不能把空正文变成播放地址。

同时核对了 `xiaoyou-mete/hongguo-desktop` 最新 `upstream/main`（`19ae653`，v0.2.1）：其 `hg/api.rs`、`device.rs`、`signature.rs`、`v5.rs` 相对旧基线 `4fb692a` 未作变更；新增内容主要是模块化注入脚本、在线更新、账号与预加载功能。因此上游原仓库没有可直接搬运的此次协议修复。

## 当前可用协议

本次协议更新参考 GPL-3.0-only 的 [N3urda/hongguoTV](https://github.com/N3urda/hongguoTV) `0.16.37` 中 `Signer.kt`、`V5Constants.kt`、`MobilePlayback.kt` 及 `SIGNING_V5.md`，并适配到 duanju 的 Rust 实现。

### 请求档案

- App：`novelread` / `aid=8662`
- 版本：`version_code=74732`、`version_name=7.4.7.32`
- 渠道：`update_64`
- 设备档案：`25053RT47C` / Redmi / Android 16 / API 36 / `arm64-v8a`
- 播放模型签名：V5 Medusa，`field21=369`
- 详细目录仍使用原有注册设备档案；所有身份均为进程内匿名设备，不读取或携带官网账号 cookie。

### V5 设备信封

`src-tauri/src/hg/v5.rs` 的 `medusa` 已对齐当前 App 线格式：

- F5 / F16 使用 25 位设备 token：`A` 前缀加 24 位 base64url 进程 nonce；
- 设备信息填充到字段 38，包括注册默认常量、六个固定零值 float、进程启动时间与当前时间、品牌/型号回显；
- env 包含 launch、版本内码、PID、渠道、设备子消息、时间戳子消息与版本名称；
- counter block 使用 `305 / 4 / 694367 / 1621072674`；
- message 与外层使用零值 flags，`field21=369`；
- 继续使用现有 SM3 F13、Helios license `646637794` 与 V5 carrier 变换。

### 实际取流顺序

1. **主路径：V5 `video_tab` GET**
   - `https://<PLAY_EDGE_HOST>/reading/bookapi/video_tab/multi_video_model/v1/`
   - 查询参数使用当前 App 档案、`video_id`、`video_id_type=0`、`device_level=1`、`need_all_video_definition=1`、`use_os_player=0/1` 等；
   - 使用与请求 query 绑定的 V5 Medusa 签名。
2. **现代模型 POST 回退**
   - `https://reading.snssdk.com/novel/player/video_model/v1/`
   - 或备用边缘主机的同类单集模型端点；
   - gzip JSON 为扁平单集请求：`video_id`、`video_id_type=0`、`device_level=4`、`video_platform=1024`、`source=4` 等；
   - 请求摘要绑定最终压缩字节，使用相同 V5 档案与 `field21=369`。
3. **模型内备用地址**
   - 若模型返回 `fallback_api`，继续在原有可信域名白名单内请求；
   - 同时保留 H.264 / HEVC 过滤及 Windows `自动` 档位优先 H.264 的策略。

当前模型响应仍由 `extract_video_model` / `parse_play_model` 解析；`Read → 校验媒体 URL → 下载/解密 → 本地 loopback Range 服务` 的后续链路不变。

## 媒体域名与安全边界

媒体客户端请求只允许 HTTPS、443、无 userinfo，且主机匹配媒体白名单。重定向最多 5 跳，每一跳都重新校验；不在白名单时停止跟随，不把签名 header 转发给未知主机。

当前媒体白名单：

```text
qznovelvod.com
fqnovelvod.com
douyinvod.com
bdcgslb.com
smtcdns.com
vegslb.com
```

其中 `bdcgslb.com`、`smtcdns.com`、`vegslb.com` 来自真实 CDN 重定向观测。新增域名时必须同时补充 `api.rs` 单元测试，不应改为允许任意重定向。

其他边界：

- 上游 JSON 响应最多 4 MB；媒体整片最多 160 MB；分片按预期长度严格限制；
- 本地流服务只监听 `127.0.0.1`，端口随机、访问 token 每进程随机；
- 日志不输出完整签名 URL、cookie 或设备 token；
- 不绕过账号付费/DRM；仍只处理原客户端正常匿名播放路径可获得的媒体。

## 回归记录

2026-12-24 修复后本机实测：

- V5 `video_tab` 返回约 **21.9–23.0 KB** 有效模型 JSON；
- 《七零流年：烟火深处绽芳华》第 1 集：`readyState=4`、`1080×1920`、HEVC，播放时间从 1.86 秒推进到 24 秒以上；
- 《大壮重生藕塘挖呀挖》：第 1 集从起播到时间推进，随后点击下一集；第 2 集 `readyState=3`、`paused=false`，时间推进到 2.3 秒以上；
- 修复后的干净运行没有媒体重定向被白名单拦截的记录；
- Rust 单测：21 通过、0 失败、1 个真实上游端到端测试默认 ignored。

## 下次取流再次失效时

1. 先确认同一时刻官网网页版是否仍能播放，区分网络故障与 App 接口变化。
2. 用临时本地诊断确认：详情接口是否仍返回有效 JSON；播放模型端点的 HTTP 状态、`Content-Length`/实际读取字节数。不要打印完整 query、签名或媒体 URL。
3. 若详情正常、模型返回 `HTTP 200 + 0 字节`，优先检查当前 App 版本档案、`field21`、设备信封字段和端点路径，而不是重试下载。
4. 对照 GPL 参考实现的最新提交或公开线格式说明；只更新有依据的协议字段，保持 HTTPS/主机/大小边界。
5. 完成后再跑 `cargo test`，并实际打开两集不同短剧确认模型、本地流、解码与切集均可用。

第三方接口没有稳定性承诺；若上游要求真实账号登录或改变授权边界，duanju 不应绕过该限制。
