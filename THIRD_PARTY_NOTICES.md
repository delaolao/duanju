# 第三方组件说明

duanju 的主要直接依赖如下。完整版本锁定见 `src-tauri/Cargo.lock` 与 `package-lock.json`；二进制发布前应依据锁定文件生成完整的传递依赖清单与许可文本。

| 组件 | 用途 | 许可证 |
| --- | --- | --- |
| Tauri 2 / tauri-build / wry / tao | 桌面窗口、WebView、打包 | MIT OR Apache-2.0（部分组件按其上游许可证） |
| tauri-plugin-global-shortcut / global-hotkey | 全局快捷键 | MIT OR Apache-2.0 |
| tauri-plugin-opener / open | 打开外部 URL | MIT OR Apache-2.0 |
| Tokio、hyper、reqwest、rustls 等 | 异步运行时、HTTP 客户端与 TLS | MIT / Apache-2.0 等宽松许可证 |
| serde / serde_json | 序列化 | MIT OR Apache-2.0 |
| aes、cbc、ctr、sha2、md-5、hex、base64、flate2、rand、uuid | 协议签名、解密与数据处理 | MIT OR Apache-2.0（以各 crate 元数据为准） |
| @tauri-apps/cli | 开发/打包命令行 | Apache-2.0 OR MIT |
| hongguo-drama（上游参考实现） | `hg/` 核心协议与解密实现来源 | GPL-3.0-only（按本项目文件头声明） |

## 许可文本

- 本项目及上述 GPL 上游：见根目录 [LICENSE](LICENSE)。
- Rust 与 npm 依赖各自保留其许可证；发布者应从 Cargo/npm 缓存或官方仓库收集对应 `LICENSE`/`NOTICE` 文件随二进制分发。
- 本项目同 GPLv3 的其他条款和免责声明见 [NOTICE](NOTICE)。

如果您是权利人并认为某素材或声明需要调整，请通过仓库 Issue 提供具体文件与权属依据。
