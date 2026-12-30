# M18Deck 插件包创作说明

> 来源：与用户讨论（2026-12）。目的：让 AI 按本规范，为任意 macOS 软件生成一个「纯快捷键插件包」，放进目录后即可在 M18Deck 使用。
> 边界：只覆盖「快捷键型」插件包（无需写代码）。需要运行逻辑的动作不在本文范围。

## 1. 怎么用

1. 把你要的软件名、官方快捷键文档链接，连同本文件一起交给 AI（见第 8 节提示词）。
2. AI 生成一个文件夹 `com.corndog.<软件>.sdPlugin`，放到 `~/Library/Application Support/im.ryou.m18deck/plugins/`。
3. 在 M18Deck 插件包栏点「重载插件包」，新包就会出现；把动作拖到按键上即可。
4. 目标软件在前台时按键才触发；切到别的软件按键无反应。

## 2. 目录结构

```
com.corndog.<软件>.sdPlugin/
├── manifest.json
└── assets/
    ├── icon.svg            # 插件包图标
    └── <动作名>.svg        # 每个动作一个图标，144×144
```

文件夹名必须以 `.sdPlugin` 结尾，纯快捷键包**不要**写任何程序（不要 `CodePath*` 字段）。

## 3. manifest.json

顶层字段：

| 字段 | 写法 |
|---|---|
| `Name` | 包名，如 `"Lark"` |
| `Description` / `Author` / `Version` | 随意，`SDKVersion` 固定 `2` |
| `Icon`、`CategoryIcon` | `"assets/icon"`（不带 `.svg`） |
| `Category` | 同包名 |
| `OS` | 固定 `[{"Platform":"mac","MinimumVersion":"11.0"}]` |
| `Executor` | 固定 `"shortcut"`，表示由 M18Deck 内置执行器发送快捷键 |
| `TargetApps` | 软件名列表，匹配前台进程名 / 本地化名 / `.app` 文件夹名，不分大小写。不写则全局生效 |

每个动作（`Actions` 数组里的一项）：

```json
{
  "Name": "消息 (Cmd+1)",
  "UUID": "com.corndog.lark.messages",
  "Icon": "assets/messages",
  "Controllers": ["Keypad"],
  "States": [
    { "Image": "assets/messages", "Title": "消息", "FontSize": "11", "TitleAlignment": "top" }
  ],
  "Shortcut": "cmd+1"
}
```

- `Name`：**中文名 + 括号里的快捷键**，如 `新建任务 (Cmd+Shift+T)`。
- `UUID`：`com.corndog.<软件>.<动作>`，全小写英文，整个包内不重复。
- `Icon` / `Image`：对应 `assets/` 下的 svg，不带扩展名。
- `Controllers`：固定 `["Keypad"]`。
- `Title`：按键上显示的短标题（中文，尽量 ≤4 字）；`FontSize` 固定 `"11"`，`TitleAlignment` 固定 `"top"`（图标在下、文字在上）。
- `Shortcut`：见下节。

## 4. Shortcut 写法

- 格式：`修饰键+按键`，用 `+` 连接，小写。例：`cmd+shift+k`、`ctrl+tab`、`cmd+1`。
- 修饰键：`cmd`、`shift`、`opt`（也可写 `alt`）、`ctrl`、`fn`。
- 按键：字母 `a`–`z`，数字 `0`–`9`，`f1`–`f20`，`up` `down` `left` `right`，`return`（或 `enter`）、`esc`、`tab`、`space`，以及标点 `- = [ ] ; ' , . / \ \``。
- 按键本身是 `+` 时写 `cmd++`（或 `plus`）。
- **连续多步**用空格分隔，如 `cmd+k cmd+b`（先按 ⌘K，再按 ⌘B）。
- 只写软件**官方文档**里真实存在的快捷键，不要猜；没有默认快捷键的功能不要生成动作。

## 5. 图标规范

- 144×144 的 SVG（`viewBox="0 0 144 144"`），底板用圆角矩形：`<rect width="144" height="144" rx="28" fill="#141923"/>`（深色底，和其它包统一）。
- **风格与该软件官方图标对齐**：主色取自软件官方配色，图形尽量用该软件界面里同一功能的图标语言（如 Lark 的消息气泡、日历页）。
- 允许从软件官网下载应用图标，再加工后作为 `assets/icon.svg`（缩放进圆角底板或提取主色）；不要直接塞入位图以外的大文件，单个图标建议 < 20KB。
- 只用 `<path>` `<rect>` `<circle>` `<linearGradient>` 等基础元素，不引用外部资源、不嵌字体。
- 图标内**不要写文字**（文字由 `Title` 负责）。

## 6. 动作选取

- 以官方「快捷键列表」为准，**列出全部有默认快捷键的功能**，按重要程度排序，同类放在一起。
- 动作数量没有上限，但 M18 屏幕每页只有 15 个键，用户会自行挑选；不用的可以在界面里右键「隐藏」。
- 同一软件的不同系统版本若快捷键不同，以 macOS 版为准。

## 7. 完成后自检

1. `manifest.json` 是合法 JSON；每个 `Icon`/`Image` 路径对应的 svg 都存在。
2. 所有 `UUID` 唯一；所有 `Shortcut` 符合第 4 节写法。
3. 放入插件目录，点「重载插件包」，确认包与动作都出现、图标正常。
4. 把动作放到按键上，切到目标软件，按物理键，确认触发。
5. 首次使用需在 M18Deck「设置」里授权「辅助功能」，否则快捷键发不出去。

## 8. 给 AI 的提示词模板

```
请阅读 M18Deck 创作说明（PLUGIN-AUTHORING.md），为软件「<软件名>」生成一个纯快捷键插件包。
官方快捷键文档：<URL>
要求：
1. 按文档列出该软件在 macOS 上的全部默认快捷键，每个生成一个动作；
2. 文件夹名 com.corndog.<软件英文小写>.sdPlugin，UUID 用 com.corndog.<软件>.<动作>；
3. 动作名「中文名 (快捷键)」，Title 为不超过 4 字的中文短标题；
4. 为每个动作画 144×144 SVG 图标，风格与该软件官方图标对齐，包图标 assets/icon.svg 可参考官网图标；
5. 写入 ~/Library/Application Support/im.ryou.m18deck/plugins/，并按「完成后自检」逐项检查，最后告诉我生成了多少个动作。
```

## 9. 参考样例

- 仓库里的现成样例：用户插件目录下的 `com.corndog.lark.sdPlugin`（13 个动作，`TargetApps` 为 Lark / 飞书 / Feishu）。
- 想让某个动作在任何软件里都生效：删掉 `TargetApps`。
