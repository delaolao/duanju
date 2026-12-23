# 发布前审计报告：Bug 检测与文档完善度

- 审计日期：2026-12-23
- 对象：当前工作区已完成的界面精简版（基于 `4fb692a`，含未提交改造）
- 发布目标：作为新的 **GPL-3.0-only** 开源项目发布
- 总体结论：**当前适合内部继续使用，不建议直接打公开版本标签。** 主要阻断项不是界面功能，而是根许可证文件缺失、发布元数据/品牌素材、说明文档缺失，以及播放内核中仍未修的 CENC/解析健壮性问题。

> 本报告是工程与开源合规检查，不替代律师的正式法律意见。

> **0.2.0 整改状态（发布前更新）**：本文件保留为整改前基线。根 `LICENSE`、GPL-3.0-only 元数据/SPDX、duanju 重命名与原创图标、开源发布文档/CI 已补齐；B-01～B-06、B-08 已修复并构建验证，B-07 主窗口远程权限已收紧，B-09 已扩充单测并增加 CI。B-07 的 CSP/`withGlobalTauri` 残留与 macOS/正式安装包实机验证仍属发布后持续改进项；具体以 `CHANGELOG.md` 和最终验收汇报为准。

## 一、已验证通过的项目

- Windows Debug 构建成功；Rust 单元测试 **4 通过、0 失败、1 个需访问真实上游的测试被忽略**。
- `inject.js`、`mini.html` 内联脚本、JSON 配置语法检查通过；`git diff --check` 无空白错误。
- 实际运行验证：官网推荐流与榜单页净化、路由切换逐帧无排除项闪现、窄窗口搜索框恢复、内置 `U` 播放器实际播放 1080×1920（HEVC）视频、画质/倍速/选集/连播控件可用、小窗可接管播放。
- 之前的隐私敏感项已移除：云进度/cookie 提取代码、自研弹幕模块及对应 IPC/权限已删除。
- 外部链接打开逻辑已统一校验只为 `http/https`；本地流服务只监听 `127.0.0.1`，token 随机生成并使用常量时间比较。

但自动化保障仍偏低：**仅 4 个可执行 Rust 测试，无前端自动化测试，无 clippy/eslint/typecheck 门禁，也未在本机验证 macOS 构建与正式安装包。**

## 二、Bug 检测结果

### B-01　CENC `tenc` 的 IV 长度字段偏移错误（高，播放兼容性）

- 位置：[mp4_decrypt.rs:168–185](src-tauri/src/hg/mp4_decrypt.rs#L168-L185)，关键行 178。
- 代码读取 `tenc.off + tenc.hdr + 7` 作为 per-sample IV size。按 ISO/IEC 23001-7 的 FullBox 布局，该字段在 FullBox 起始 `+6`；`+7` 是 `default_KID` 的首字节。
- 8 字节 IV 素材通常因默认回退而“碰巧正常”；16 字节 IV 素材会持续使用 8 字节解析，KID 首字节恰为 `0x08/0x10` 时也会误判。现有单测在 `tenc_body[3]` 放置 `8`，实际上把错误布局固化进了测试夹具。
- 建议：改为 `+6`，以标准 `tenc` 构造 8/16 字节 IV、KID 首字节 0/8/16 的回归夹具；对无法支持的加密模式返回明确错误。

### B-02　畸形/损坏 MP4 可触发越界 panic 或超大分配，Release 会直接退出（高，健壮性/输入安全）

- 位置：[mp4_decrypt.rs:581–616](src-tauri/src/hg/mp4_decrypt.rs#L581-L616)、[mp4_decrypt.rs:831–857](src-tauri/src/hg/mp4_decrypt.rs#L831-L857)、重建 `moov`/`stsd` 等大量索引读取。
- `sample_count`、chunk 数量、`stsz/stco/stsc/senc` 大小直接来自媒体文件；`Vec::with_capacity(sample_count)` 与后续数组访问缺少完整边界校验。Release 配置 `panic = "abort"`，单个坏文件可能导致整个客户端退出或被超大分配拖垮。
- 建议：建立只读、带边界检查的 box 解析层，所有长度/偏移用 `checked_add/mul`，限制样本数、表大小和递归深度，解析失败一律返回 `Err` 而不是 panic；加入截断、随机字节、伪造大 count 的负向测试。

### B-03　片源并发去重表在 leader 被取消时可能永久挂起等待者（中）

- 位置：[mod.rs:545–572](src-tauri/src/hg/mod.rs#L545-L572)。
- leader 先把 sender 放入 `in_flight_opens`，再执行网络请求。如果该 future 被取消或异常中止，清理 `map.remove` 不执行，留在表中的 sender 仍存活，后续订阅者的 `recv().await` 永远等不到结果。
- 建议：使用 Drop guard/owned permit，在 drop 中移除 key 并向等待者广播错误；超时也应返回可恢复错误。

### B-04　`fallback_api` 与重定向的 SSRF/域名边界不完整（中，安全加固）

- 位置：[api.rs:946–987](src-tauri/src/hg/api.rs#L946-L987)，共享客户端初始化 [mod.rs:290–294](src-tauri/src/hg/mod.rs#L290-L294)。
- 主片源 URL 虽经 HTTPS/域名白名单校验，但上游 JSON 返回的 `fallback_api` 被直接请求，没有域名/端口限制；客户端使用默认重定向策略，初始合法 CDN 重定向后的目标也未再校验。若上游被劫持或错误响应，Rust 特权网络侧可能被引向任意 http(s) 地址。
- 建议：对 `fallback_api`、最终响应 URL 统一套用主机白名单；禁用重定向或仅跟随并重新校验白名单内 HTTPS 地址；只允许 443 端口、拒绝 userinfo/本地地址。

### B-05　大响应内存上限不是硬限制（中）

- 位置：[mod.rs:619–630](src-tauri/src/hg/mod.rs#L619-L630)、[mod.rs:968–979](src-tauri/src/hg/mod.rs#L968-L979) 等 200 OK 分支。
- 仅在存在 `Content-Length` 且不超限时拒绝，随后 `.bytes()` 全量读入；分块传输/缺少长度时可在检查前吃满内存。分片请求也没有对响应体读取过程设置 160 MB 总量之外的硬上限。
- 建议：流式读取并累计计数，超过 160 MB 或与预期分片长度不符立即中止；对 JSON 接口同时设置较小响应上限。

### B-06　Windows 上缺少 HEVC 解码时不会自动换到低分辨率 H.264（中，兼容性）

- 位置：编码筛选 [api.rs:762–780](src-tauri/src/hg/api.rs#L762-L780)，档位选择/回退 [mod.rs:585–600](src-tauri/src/hg/mod.rs#L585-L600)。
- 解析阶段把 HEVC 视为通用可播；若最高像素档只有 HEVC、低档才有 H.264，`auto` 选中高档后只在该档 variants 内回退，不会跨档尝试 H.264。没有 HEVC Video Extensions/硬解能力的 Windows 环境可能直接失败。
- 建议：按平台做能力探测或提供“HEVC 失败后遍历剩余档位”；将该路径加入测试矩阵。

### B-07　远程页面权限面仍偏大（中，安全加固）

- [tauri.conf.json:11–14](src-tauri/tauri.conf.json#L11-L14)：`withGlobalTauri: true`、`csp: null`。
- [default.json:6–32](src-tauri/capabilities/default.json#L6-L32)：`hongguoduanju.com` 及所有子域获得 `core:default`、`global-shortcut:default`、`opener:default` 和全部业务命令；`mini` 窗口权限单独收窄是优点。
- 风险：官网或其任意子域一旦发生 XSS/第三方脚本投毒，可直接调用窗口/opener/取流/本地进度等 IPC；没有 shell/任意文件命令降低了严重度，但发布前建议收紧到实际最小权限，并评估给本地页面设置 CSP、分离不受信官网内容与特权桥。

### B-08　小窗默认自动隐藏且靠 30ms 轮询驱动（低–中，UX/耗电）

- 默认值 [state.rs:151](src-tauri/src/state.rs#L151) 为开启；打开后只有 1.8s 宽限，鼠标仍停在主窗口按钮时会看起来“自动消失”。
- [lib.rs:517–612](src-tauri/src/lib.rs#L517-L612) 永久线程每 30ms 唤醒一次，即使小窗未打开；会带来无谓唤醒，且该偏好重启不保存。
- 建议：面向普通用户默认改为不自动隐藏并持久化偏好；将轮询改成小窗存活时事件驱动，或至少降到低频并在隐藏后暂停计时。

### B-09　自动化测试与 CI 门禁不足（中，质量）

- 当前仅 4 个有效 Rust 单测，覆盖 SM3、Argus/Ladon 基准、V5 结构、合成 MP4 流式解密；`live_full_episode_and_stream_e2e` 被忽略。
- `api.rs`、`device.rs`、`stream_server.rs`、`lib.rs`、`state.rs` 以及 `inject.js` 净化/路由/键盘/小窗均无自动测试。
- `.github/workflows/release.yml` 只有手动/标签触发的发版构建，没有 PR/push 的 `cargo test`、`clippy`、JS 语法测试或冒烟回归；Actions 使用浮动主版本标签且工作流级 `contents: write`。
- 建议：先补核心单测（尤其 B-01/B-02/B-03）、DOM 规则样例测试；新增 CI；Actions 固定 commit SHA 并最小化 `permissions`。

## 三、GPL 发布阻断项与许可证完善度

### L-01　根目录缺少 `LICENSE`（发布阻断）

- 当前根目录无 `LICENSE`/`COPYING`；项目约 1.2 万行源码中只有 `src-tauri/src/hg/` 的 8 个 Rust 文件带 `SPDX-License-Identifier: GPL-3.0-only`。
- 已核对上游 [`jackotom/hongguo-drama` 的 LICENSE](https://github.com/jackotom/hongguo-drama/blob/main/LICENSE)：GitHub 识别为 GNU GPL v3，仓库内为标准 GPLv3 全文；本项目代码注释明确多处“ported from hongguo-drama”。
- 建议：根目录加入完整、未经修改的 GNU GPL v3.0 许可证正文；SPDX 标识统一选 `GPL-3.0-only`（与现有 hg 文件一致），不要写成 MIT/Apache 或混用未确认的 “or later”。具体版权主体需由项目方确认，不应虚构。

### L-02　项目元数据没有声明许可证（发布阻断）

- [Cargo.toml](src-tauri/Cargo.toml) 缺少 `license`、`repository`、`homepage`、真实作者信息；[package.json](package.json) 缺少 `license`，仍是 `private: true`；README 没有 License 章节。
- 建议：Cargo 加 `license = "GPL-3.0-only"`，npm 元数据加 `"license": "GPL-3.0-only"`，补 repository 等；README 增加 License、版权、源码获取与第三方致谢。

### L-03　自有文件缺少统一版权/许可头（发布阻断）

- 缺少 SPDX 的核心自有文件：`src-tauri/build.rs`、`src-tauri/src/lib.rs`、`main.rs`、`state.rs`、`inject.js`、`src/index.html`、`src/mini.html` 等。
- 建议：全部项目源代码文件加 SPDX 与版权行；保留上游文件原有声明。对已删除模块无需处理。依赖（crates、`@tauri-apps/cli`）仍归各自许可证，建议生成 `THIRD_PARTY_NOTICES.md`/SBOM，发布二进制时随附许可文本；仅给本仓库加 GPL 不会替第三方依赖履行署名义务。

### L-04　品牌、图标和商业推广不适合直接带入“新项目”（发布阻断/需决策）

- [README.md:1–8](README.md#L1-L8) 是与播放器无关的订阅/续费推广及私人联系方式；README 甚至没有一级项目标题。应删除该推广块。
- `package.json` 名称 `hongguo-desktop`、[tauri.conf.json](src-tauri/tauri.conf.json) 的 `HongguoDesktop` / `com.hongguo.desktop`、窗口/README 品牌仍沿用原项目命名；`assets/app-icon.png` 及生成图标疑似使用官方红果/橙绿播放图形。GPL 只覆盖代码，不自动授予商标或美术素材版权。
- 建议：为新项目确定独立名称、反向域名 identifier、作者/维护者、原创应用图标与托盘图标；保留“非官方兼容客户端”的明确免责声明，不暗示官方授权或代言；检查截图中官网内容、封面等第三方素材不随源码包分发。

### L-05　第三方接口/解密相关的独立法律风险（发布前需法务评估）

- 代码仍包含逆向得到的 App 签名常量、模拟匿名 Android 设备注册、片源取流与 CENC 解密；GPL 开源不会消除平台服务条款、著作权、技术保护措施或商标风险。
- 建议：公开发布源码/二进制前确认所在司法辖区及分发策略；不要宣称“官方”或配合商业充值推广。若仅发布源码做技术研究，也应在 README 显著说明非官方、无任何内容授权、用户自行承担合规责任。

### L-06　版本与发布记录仍停留原版 `v0.1.1`

- `package.json`、`Cargo.toml`、`tauri.conf.json` 仍为 `0.1.1`，但本地相对原版已删除约 2000+ 行功能代码、改标题/界面/权限，应作为新版本并写迁移/变更说明（例如 `v0.2.0` 或项目自定 `v1.0.0`）。
- 发布 GitHub Release 时确保同一 tag 可获取完整 Corresponding Source，不发布“只给安装包不给源码”的 GPL 不合规包。

## 四、文档完善度检查

| 文档 | 当前状态 | 评价 / 建议 |
| --- | --- | --- |
| README | 存在但为混合营销/旧品牌文档 | 去掉顶部推广，补 H1、项目定位、截图、支持范围、License、版权、隐私摘要、已知限制；长表格可拆分 |
| LICENSE | **缺失** | 发布阻断；加入标准 GPLv3 全文 |
| NOTICE / THIRD_PARTY_NOTICES | 缺失 | 记录上游 hongguo-drama、GPLv3 来源、第三方依赖与图标素材来源 |
| CHANGELOG.md | 缺失 | 记录本次大改造、移除的功能、行为变化、版本号；内部 `REFACTOR_PLAN.md` 不能替代用户向变更日志 |
| CONTRIBUTING.md | 缺失 | 说明开发环境、分支/PR、测试、提交规范及贡献代码的 GPL 授权 |
| SECURITY.md | 缺失 | 提供漏洞报告渠道、支持版本、响应预期；不要公开私人微信作唯一渠道 |
| PRIVACY.md / 数据处理说明 | **缺失** | 说明完全本地运行、无项目方服务器；保存位置：`%APPDATA%\com.hongguo.desktop\window-state.json` 与 WebView 的本地存储/缓存；访问 hongguoduanju.com、上游 API/媒资域名；日志不主动上传 |
| docs/ARCHITECTURE.md | 缺失，仅 README 概览和内部计划 | 建议补架构图/线程模型/本地流安全边界/缓存与解密流程，便于 GPL 后续维护者接手 |
| 构建与发布说明 | README 已有，较详细 | 保留；补充 release 包签名/公证现状、Linux 不支持范围、Windows WebView2/HEVC 前提、Node 版本策略 |
| 使用说明/快捷键/FAQ | 已有 | 基本完整；补“无登录/无云端/本地进度/搜索恢复/小窗自动隐藏默认值”等当前行为说明 |
| 内部过程文档 | `REFACTOR_PLAN.md`、`REQUIREMENTS-MEMO.md` 为未完成流程记录 | 公开前移至 `docs/internal/` 或删除，不属于用户文档；其中对上游接口/内部改造的描述也需评估是否适合公开 |
| 截图/演示 | 无 | 可选，但新项目 README 建议放不含受版权保护视频画面的界面示意 |

**文档成熟度判断：不通过直接公开发布。** 基础使用/构建说明有雏形，但许可证、版权归属、变更记录、贡献与安全/隐私说明属于公开发布最低配套。

## 五、建议的发布前顺序

1. **先定名称、主体和授权**：新项目名/包名/identifier、版权人、原创图标；删除私人推广；确认 GPL-3.0-only 与上游兼容及第三方接口法律风险。
2. **补齐许可证合规包**：`LICENSE` 全文、全源 SPDX/版权头、Cargo/npm license 字段、README License、THIRD_PARTY_NOTICES。
3. **修代码缺陷**：至少先处理 B-01、B-02、B-03；再处理 B-04/B-05/B-06/B-07；小窗默认隐藏 UX 可一并改默认关闭。
4. **补文档**：CHANGELOG、CONTRIBUTING、SECURITY、PRIVACY、架构说明；整理 README 并把内部计划移出发布目录；三处版本号统一升级。
5. **建立发布门禁**：新增 PR CI（测试、JS 语法、clippy/格式可用时），固定 Actions SHA，构建 release 并验证 Windows 安装包；有 macOS 条件再验证 macOS 构建和签名策略。

## 六、本次审计边界

- 已做：源码静态审查、改动 Diff 检查、语法检查、现有 Rust 测试、前几轮实际 WebView/界面验证结果复核、上游许可证查询、文档/元数据清单。
- 未做：macOS 实机、正式 Release 打包/签名/公证、第三方依赖许可证逐项律师审核、模糊测试、真实账号/支付/下载类操作。B-01/B-02 等属于静态可确认缺陷，不需要实际播放失败才成立。
