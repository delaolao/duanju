# 贡献指南

感谢你愿意改进 duanju。

## 许可证

项目采用 **GPL-3.0-only**。提交贡献即表示你同意以相同许可证授权你的贡献，并确认你有权提交相关代码或素材。建议每个提交使用 `Signed-off-by`（Developer Certificate of Origin）：

```sh
git commit -s -m "fix: ..."
```

不要提交从非 GPL 兼容项目复制来的代码、官方商标图片或受版权保护的视频/图片素材。

## 开发环境

- Node.js 22（`npm ci`）
- Rust stable
- Windows：WebView2 + MSVC Build Tools；macOS：Xcode CLT

## 提交前检查

```sh
node --check src-tauri/src/inject.js
cargo test --manifest-path src-tauri/Cargo.toml --locked
cargo check --manifest-path src-tauri/Cargo.toml --locked
```

如果改动涉及官网 DOM：

- 使用你自己有权访问的普通内容测试推荐流、官网播放页、搜索、榜单、分类和内置 `U` 播放器；
- 验证原有已移除入口没有重新出现，路由切换无首帧闪现；
- 尽量优先使用语义/稳定属性规则，避免依赖易变的哈希全类名或 `nth-child` 大面积误伤；
- 在 PR 描述中说明实测日期、窗口宽度与上游页面变化。

如果改动涉及播放/解密/网络：

- 为畸形输入、取消、超时、域名白名单补充单测；
- 不要在日志中输出 cookie、token、完整签名或用户数据；
- 不要放宽 URL 白名单而绕过校验。

本项目明确不提供登录、评论、弹幕、收藏、点赞、直播、云同步；提交前请先开 Issue 讨论新增功能范围。
