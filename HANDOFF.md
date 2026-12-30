# M18Deck 交接说明（给后续 Agent）

M18Deck = 只支持 macOS（Apple Silicon）、只支持 Mirabox M18 的 OpenDeck 精简 fork。Tauri v2（Rust）+ SvelteKit/Tailwind，构建用 Deno。
仓库：https://github.com/aoyamashou/m18deck（公开，GPL-3.0）。当前发布 v0.1.0。先读 `AGENTS.md`（上游架构，部分已过时）、`docs/PRD-m18-slim.md`（需求与进度）、`docs/PLUGIN-AUTHORING.md`（插件包创作规范）。

## 1. 本地环境（新机器要先搭）

- 需要：Rust stable（rustup）、Deno、Xcode 命令行工具。**磁盘占用大**：`src-tauri/target` 会涨到 1GB+，用完可 `cargo clean`。
- 命令前先 `export PATH="$(ls -d ~/.rustup/toolchains/stable*/bin | head -1):$PATH"`（否则 tauri 找不到 cargo）。
- 开发版：`deno task tauri dev`（日志我习惯重定向到 `/tmp/m18dev.log`）。改 Rust 会自动重编；**改了 `src-tauri/m18-driver/` 或 `plugins/` 下的内置资源后先 `touch src-tauri/build.rs`**，否则内置插件不会重新打包。
- 类型检查：`deno task check`（svelte-check）、`cd src-tauri && cargo check`。构建时 vite 会刷一堆 `"untrack" is not exported by svelte` 之类警告，是上游 svelte 版本不匹配，可忽略。
- 同时只能跑一个实例（端口 57116/57118、HID 设备独占）：切换开发版/正式版前先 `pkill -x M18Deck; pkill -f "target/debug/opendeck"; pkill -f "tauri dev"`。

## 2. 命名与路径（容易混）

| 项 | 值 |
|---|---|
| 产品名 / Bundle ID | M18Deck / `im.ryou.m18deck` |
| Cargo 包与 debug 二进制 | `opendeck`（`target/debug/opendeck`）；打包后的可执行文件名由 `tauri.conf.json` 的 `mainBinaryName` 改为 `M18Deck` |
| 配置目录 | `~/Library/Application Support/im.ryou.m18deck`（首次启动会从旧 `opendeck` 目录复制一次，旧目录不动） |
| 日志 | `~/Library/Logs/im.ryou.m18deck/M18Deck.log`，插件日志在 `plugins/<id>.log`（时间是 UTC） |
| 用户插件目录 | `<配置目录>/plugins/` |
| 开机自启 | `~/Library/LaunchAgents/M18Deck.plist`（autostart 插件写，开关在设置里） |
| 版本号 | `tauri.conf.json` 与 `src-tauri/Cargo.toml` 的 `version` 必须一致（现为 0.1.0） |

内部仍叫 opendeck 的地方（日志模块名、`opendeck://` 深链、内置插件二进制 `opendeck-starterpack`、驱动 `opendeck-m18-mac`）是有意保留的，改了容易连带出问题。

## 3. 关键设计

- **插件包 = 一个 `.sdPlugin` 目录**。插件是独立进程，通过 WebSocket 与主程序通信（Stream Deck SDK 协议）。属性面板是 iframe。
- **内置快捷键执行器**（`src-tauri/src/plugins/shortcut.rs`）：清单顶层 `"Executor":"shortcut"`，可选 `"TargetApps"`，每个动作 `"Shortcut":"cmd+shift+k"`。纯快捷键包不启动进程（`PluginInstance::Internal`）。只在目标应用在前台时才发键（`CGEvent`）。**需要「辅助功能」授权**，设置页有检测（`events/frontend/settings.rs::accessibility`，macOS 27.3+ 对应「系统与 App 保护覆盖」）。
- **M18 驱动内置**：`src-tauri/m18-driver/com.github.ibanks42.opendeck-m18.sdPlugin/`（上游 ibanks42/opendeck-m18 的 arm64 二进制，GPL-3.0），随应用打包、不在用户插件目录。路径一律用 `plugins::plugin_dir(id)` 查找（先找应用包再找配置目录），**别直接拼 `config_dir/plugins`**——这个坑踩过 3 次（清单读取失败、灯光实例被清空、PI 打不开）。驱动源码不在本仓库，没有重新编译过。
- **LED 灯光**：协议无硬件特效，一次 HID 写 72 字节（24 颗灯）。驱动只在「Set LED Colors」动作 `key_down` 时下发调色板，所以主程序在 `events/outbound/keypad.rs::apply_led_palette` 里**代按**那个隐藏在 19 号槽位的动作（设备连接/切方案/PI 保存设置后触发）。灯光页是 `set_led_colors.html`（取色器、预设、自适应缩放都在这一个文件里）。LED 1–22 绕机壳一圈，23/24 是按钮两侧灯条。**已决定不做 RGB 动画**。
- **MacOS 包** = 前端把 Starter Pack 的动作合并进 macOS 包并命名「MacOS」（`src/lib/packs.ts`）；隐藏的动作存 `hidden_actions.json`。
- **属性面板汉化**：`plugins/pi_zh.js` + `pi_zh.json` 运行时 DOM 翻译，由 `webserver.rs` 注入；动作名汉化走插件目录的 `zh_CN.json`。
- **关于页 + 自动更新**：`AboutView.svelte` + `tauri-plugin-updater`（不是 Sparkle）。更新源 `https://github.com/aoyamashou/m18deck/releases/latest/download/latest.json`，公钥在 `tauri.conf.json`。
- **去掉了上游「配置版本高于程序则拒绝启动」检查**（`main.rs`）。别加回来：旧配置是 2.x，会让 0.x 无法启动。

## 4. 发版流程（`scripts/release.sh`）

1. 改版本号（两处一致）、提交、推送。
2. `scripts/release.sh build`：编译 release，产出 `.app` / `.dmg`（带 minisign 更新签名，需要私钥，见下）。
3. **公证只在用户明确说「发版 / %%% / 分发 / 打 tag」时做**：`~/.apple-signing/notarize-mac.sh src-tauri/target/release/bundle/macos/M18Deck.app --dmg`。它会由内到外签名（含 Resources 里的 m18-driver 与内置插件二进制）、公证、装订、生成 dmg。**禁止手写 codesign/notarytool，禁止 `--deep`**。规范见 `~/.agents/apple-signing.md`。
4. 把公证后的 dmg 复制成 `src-tauri/target/release/bundle/dmg/M18Deck_<版本>_aarch64.dmg`，再 `scripts/release.sh package`：用**公证后的 .app** 重新打更新包并签名，生成 `dist/latest.json`（更新包必须来自公证后的 .app，否则用户端更新后会被 Gatekeeper 拦）。
5. `gh release create v<版本> dist/* --repo aoyamashou/m18deck --title "M18Deck <版本>"`。`gh release create` 会自动在远端创建 tag；本地 `git push origin v<版本>` 可能报错，核对 `git ls-remote --tags origin` 即可。
6. 验证：dmg 装进 /Applications，`spctl --assess` 为 `accepted / Notarized Developer ID`，关于页「检查更新」能读到发布。

**更新签名密钥**（minisign，和 Apple 证书无关）：私钥在 `~/.m18deck-updater/m18deck.key`（无口令，不入库）。**丢了就无法再发更新**——换机器时务必备份；换密钥则要同时更新 `tauri.conf.json` 里的公钥，且旧版本用户无法自动升级。
Apple 证书、公证 API 密钥在 `~/.apple-signing/`，**严禁读取/复制/入库**。

瘦身已做：release profile（`opt-level="s"`、fat LTO、strip）、关 devtools（`open_devtools` 仅 debug）、裁掉 Fira Sans/Comic Neue 多余字重。发布包：主程序 15MB，`.app` 23MB，`.dmg` 12MB；空闲 CPU <0.3%，内存约 270MB（主进程 ~105MB + WebView ~165MB，WebView 是大头）。

## 5. 实操踩坑

- **自动化测 UI（cua-driver）**：每次调用要带 `session`；`click` 用窗口截图像素坐标；应用刚启动/热更新后 10–20 秒内点击会落空，等一会儿重试；PID 和 window_id 每次重启都变，要 `list_windows` 重新取；拖拽不可用；锁屏时 WebView 白屏。
- **改灯光页等内置资源后开发版会自动重启**，截图前要等它起来。
- 前台应用判断（`TargetApps`）、物理按键触发、危险系统动作（重启/关机/清空废纸篓）没有端到端实测过。
- 清除通知动作没做（靠辅助功能树，各系统版本差异大）。
- 启动期偶发 `$profileManager?.setProfile is not a function`（切方案事件早于组件挂载），影响很小，未处理。
- 设置页底部的版本信息里 git 提交号是编译时记录的，增量编译可能是旧的。
- 想进一步压内存：在「后台运行」关窗时销毁 WebView（预计省 ~165MB）。注意代码多处 `get_webview_window("main").unwrap()`，直接销毁会 panic，要先改成可空处理。

## 6. 协作约定（来自用户）

- 用户用中文交流；回复简明。`%` = 提交，`%%` = 提交 + 推送，`%%%` = 提交 + 推送 + 打 tag 发版（仅单独发送时触发）。
- 每次改完代码都要启动开发版给用户看（见 §1）。
- 删除/发送/发布/改账号设置等高危动作先确认；不可逆操作先核实状态。
