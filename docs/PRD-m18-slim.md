# PRD：OpenDeck 瘦身为 M18 专用版

- 来源：2026-12-30 与 corndog 的会话（先评估用 MyGo 重写，结论改为保留 Rust + Tauri 原地瘦身）
- 状态：**待确认**，未实现

## 为什么改

1. 支持大量用不到的设备（Stream Deck 全系），代码和 UI 里到处是多设备分支。
2. 配置按钮体验差：网格不是 M18 真实布局；动作列表太长，找动作很慢；多余概念（多状态、Multi Action）干扰。
3. 不换语言：以上问题都在「范围」和「前端」，与 Rust 无关；后端已验证的 WS 协议、存储、插件管理保留。

## 改什么

### A. 后端瘦身（Rust）

- 删除 Stream Deck 原生支持：`elgato.rs`、`encoder_layouts.rs`、`elgato-streamdeck`、`streamdeck-strip-render` 依赖，及 `main.rs` 中 `initialise_devices` / `reset_devices` 调用。
- 设备只来自 M18 插件的 `register_device`（插件已负责 HID，不动）。
- 去掉遥测（`tauri-plugin-aptabase`）。
- 去掉内置 `Multi Action` / `Toggle Action`（`shared.rs` 里的内置动作定义）。
- 不再为 Linux/Windows/Flatpak/Wine 付出维护成本：保留代码但不测试，不主动删（避免大改动）。

### B. 前端重写（Svelte，复用现有 Tauri 命令）

1. **M18 真实布局**：上 3×5 LCD 键 + 下一排 3 个实体键（对应 OpenDeck 位置 15–17，不显示多余 2 格）。
2. **动作选择**：左侧动作列表改为
   - 顶部常驻搜索框，打开即聚焦，输入即过滤；
   - 默认折叠分类，只展开有匹配的；
   - 「最近使用」置顶；
   - 保留拖拽到按键，另支持点选按键后双击动作直接放置。
3. **配置面板**：选中按键后右侧只显示图标、标题、插件 Property Inspector；隐藏多状态、Multi Action 相关控件。
4. **Profile**：固定三个 Profile，顶部分段切换（可改名），去掉新建/删除/导入 Profile 的复杂管理界面。
5. 保留：插件管理（从文件安装、启停）、设置页、托盘。

### C. 数据与协议（不变）

- WS/插件协议、`ActionState` 等结构不动（插件依赖，多状态仅隐藏 UI）。
- 现有 profile JSON 格式不变，现有配置可直接沿用。

## 不改什么

- 不换语言/框架，不动 M18 插件，不动其他 8 个已装插件。
- 不做 MyGo / Go 重写。
- 不改 Property Inspector 的 iframe 机制。

## 已确认决策（2026-12-30）

1. 三个 Profile 保留「按前台应用自动切换」。
2. 不用社区插件：仅 AI 自写自用插件（风格同现有）；插件管理只留「从文件安装」，去掉联网浏览/更新。
3. **资源优先、界面可以丑**：只追求实用、省内存省 CPU；不引入重依赖/动画；release 开启体积优化，关 devtools。
4. 应用名 **M18Deck**，Bundle ID `im.ryou.m18deck`。
5. 现有插件包继续可用（协议、manifest 不变）。
6. 配置目录：默认用新目录并一次性迁移旧 OpenDeck 配置（未被反对，实现前再确认一次）。

## 完成标准

- 启动后只识别 M18，插入/拔出/休眠唤醒后按键与 LED 正常。
- 现有三个 Profile 内容原样可见可编辑。
- 在 20 个以上动作中，搜索 + 放置一个动作 ≤ 3 步。
- `deno task tauri build` 通过，界面里不再出现 Stream Deck 型号、Multi Action、多状态。

## 分步

1. 后端瘦身（删 Stream Deck + 遥测 + 内置多动作），验证 M18 仍工作。
2. 前端：M18 布局 + Profile 分段。
3. 前端：动作搜索列表 + 配置面板精简。
4. 实机验证 + 收尾文档。

## 进度

- 步骤 1a（分支 `m18deck-slim`）：已删 `elgato.rs`、`elgato-streamdeck`/`hidapi` 依赖、遥测（aptabase）、内置 Multi/Toggle Action 入口；`cargo check` 通过。
- 刻意保留（避免大改）：Multi/Toggle 的内部处理代码（已无入口，成死代码）、`encoder_layouts`（依赖 `streamdeck-strip-render`，插件编码器渲染用）、`disableelgato`/`statistics` 设置字段（待步骤 2/3 随界面一起清理）。
- 步骤 2/3（已实现，见下方 commit）：应用名 M18Deck、Bundle ID `im.ryou.m18deck`；首次启动自动把旧 `opendeck` 配置复制到新目录（旧目录保留不动）；仅 English / 简体中文（默认简体中文）；设置页去掉 Elgato/Wine/统计/更新检查/赞助；移除自动更新检查；插件管理只留本地安装；动作列表：自动聚焦搜索、分类默认折叠、搜索时自动展开、最近使用、双击或搜索框回车放入选中的空按键。
- 实机验证：M18 识别、布局、Profile 切换、中文界面、双击/回车放置均通过。
- 步骤 5（仅 macOS）：已删除 Linux/Windows/Flatpak/Wine 相关代码、依赖（webkit2gtk、libc、windows-sys、cors-fetch）、打包配置（deb/rpm/udev/desktop/ico）、CI 与安装脚本；插件只按 macOS 平台与 `mac` 声明加载；Bundle 目标仅 app + dmg。已实机验证 M18 与原生插件正常。
- 步骤 B+C（精简死代码）：已删 Multi/Toggle Action 逻辑与界面（ParentActionView、set_child_delay）、旋钮/触摸条/信息条（encoder_layouts、outbound/encoder、strip-render 依赖、layout 静态文件）、`image` 依赖、`updatecheck`/`statistics`/`disableelgato` 设置字段。保留：`children`/`sliders`/`infobars` 仅作 profile JSON 兼容字段；deep-link（`--reload-plugin` 等 CLI 与插件回调）；插件多状态图片编辑。
- 冒烟测试：`tauri build` 成功（.app 44.5 MB、.dmg 26.6 MB，ad-hoc 签名未公证）；release 版可启动并注册 M18。界面、Profile 切换、虚拟按键（Calculator 键）实机复测通过。
- Svelte 界面（草图 v8，已实现）：三栏布局；方案管理（改名/复制/删除/绑定应用自动切换）；插件包管理与「重载插件包」；动作右键隐藏（`hidden_actions.json`，隐藏栏常驻、拖入隐藏、全选/多选取消隐藏）；窗口 1040×720，标题带 Build 号。
- 插件架构调整：M18 驱动随应用打包（`src-tauri/m18-driver`，不在用户插件目录，路径统一走 `plugins::plugin_dir`）；Starter Pack 合并 Counter、ESC/回车键与 15 个系统动作（参考 Tinycast），界面把它并入「MacOS」包；属性面板中文化（`pi_zh.js/json` 运行时翻译）。
- 内置快捷键执行器（`plugins/shortcut.rs`）：清单写 `Executor:"shortcut"`、`TargetApps`、每个动作 `Shortcut`，无需程序；目标应用须在前台才触发；Lark、Orca 已转成该形式。设置页含辅助功能授权检查。
- 灯光：驱动只在「设置 LED 颜色」动作 keyDown 时下发颜色，主程序在动作出现（设备连接/切方案）和 PI 保存时代按一次；灯光页内置取色器（WebView 无原生取色框）。
- 待办：创作说明（给 AI 的插件包生成规范，以 Lark 为样例）；步骤 4 release 体积/资源优化与重新打包（现有 release 产物是旧界面）。

## 关于页与自动更新（2026-12-30）

- 设置 → 「关于 M18Deck」：版本、Build、检查更新、GPL-3.0 与致谢。版本号改为自有 0.1.0（`tauri.conf.json`/`Cargo.toml`）；去掉了上游「配置版本高于程序则拒绝启动」的检查（否则旧 2.x 配置会让 0.x 无法启动）。
- 更新方案：`tauri-plugin-updater`（非 Sparkle）。更新包用 minisign 密钥签名，**私钥在 `~/.m18deck-updater/m18deck.key`（不入库、无口令）**，公钥写在 `tauri.conf.json`；应用本身另用 Apple 开发者证书签名并公证。
- 更新源：`https://github.com/aoyamashou/m18deck/releases/latest/download/latest.json`，需仓库公开后才能匿名访问。
- 待办：仓库隐私审查已通过（无密钥/凭据；提交历史含上游贡献者公开邮箱）；公开仓库、首个 release（`.app.tar.gz`+`.sig`+`latest.json`+`.dmg`）与签名公证，留到 release 步骤。
