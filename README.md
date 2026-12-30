# M18Deck

专为 **Mirabox M18** 打造的轻量 macOS 控制软件，基于 [OpenDeck](https://github.com/nekename/OpenDeck) 精简而来。

- 仅支持 macOS、仅支持 Mirabox M18（由 [opendeck-m18](https://github.com/aoyamashou/opendeck-m18) 插件驱动）
- 兼容 OpenDeck / Stream Deck SDK 插件协议，自写插件直接放进插件目录即可
- 界面语言：简体中文 / English
- 开发与构建：`deno install`，`deno task tauri dev` / `deno task tauri build`（需要 Rust 和 Deno）
- 设计与进度见 [docs/PRD-m18-slim.md](docs/PRD-m18-slim.md)

许可证沿用上游（GPL-3.0）。
