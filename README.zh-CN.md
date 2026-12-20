# QuickToolbox

**本地优先、AI 原生可扩展的桌面小工具框架。**

[English](README.md) | 简体中文

[![Version](https://img.shields.io/badge/version-0.5.0-6c8cff)](CHANGELOG.md)
[![Platform](https://img.shields.io/badge/platform-Windows%2010%2F11-0078D6)](#)
[![Tauri](https://img.shields.io/badge/Tauri-2.x-24C8DB)](https://tauri.app)
[![Vue](https://img.shields.io/badge/Vue-3.x-42b883)](https://vuejs.org)
[![TypeScript](https://img.shields.io/badge/TypeScript-5.x-3178C6)](https://www.typescriptlang.org)
[![License](https://img.shields.io/badge/license-MIT-green)](LICENSE)

<img src="docs/screenshots/home.png" alt="QuickToolbox 首页" width="880" />

QuickToolbox **首先是一个小工具框架，其次才是一个工具箱**。主框架统一提供桌面启动器所需的能力——呼出热键、托盘、低内存生命周期、统一搜索、设置、插件市场与 Aurora Glass 设计系统；每个工具都是一个独立插件，只需要在插件注册表登记一条清单。

内置的 9 个工具既是开箱即用的常用工具，也是插件开发的参考实现。新增一个工具只需要 **一个 Vue 视图 + 一条注册表配置**，可以直接把需求交给 AI 编码助手完成接入。

## 为什么是 QuickToolbox

- **框架式插件架构**：唯一的 `PLUGINS` 注册表驱动侧栏入口、首页卡片、插件市场、实时统计徽标与动态视图渲染。纯前端小工具 **0 行 Rust**；需要后端时加一个 Rust 模块与 `api.ts` 类型封装即可。
- **为 AI 接入而设计**：清晰的插件契约 + [docs/ADD_PLUGIN.md](docs/ADD_PLUGIN.md) 里的提示词模板，Claude Code、Codex、Cursor、Copilot 等本地 AI 编码工具都能安全地新增工具。
- **本地优先、隐私友好**：剪贴板、备忘录、翻译历史、设置全部保存在本机 `data.json`，无账号、无遥测；除翻译外全部离线运行。
- **足够轻、足够快**：Tauri 2 + 系统 WebView2，安装包约 2 MB；主窗口按需创建、隐藏约 3 秒后释放界面，常驻内存约 15–30 MB。
- **键盘优先、不抢快捷键**：默认「双击 Ctrl」呼出，不占用系统全局热键，不与 uTools 等工具冲突；剪贴板、图片查看器与截屏都提供完整的键盘流程。
- **Aurora Glass 皮肤**：极光渐变、细颗粒噪点、双层高光玻璃卡片与统一设计令牌，主框架与所有插件共享一致质感。

## 内置工具

| 插件 | 分组 | 能力 |
| --- | --- | --- |
| **截屏** | 核心 | 原生本地截屏：冻结画面框选；悬停高亮真实窗口并显示标题/尺寸，单击选整窗；8 手柄缩放与移动；放大镜取色（HEX + 像素坐标）；矩形 / 椭圆 / 箭头 / 画笔 / 荧光笔 / 马赛克 / 文字 / 序号，8 色 + 自定义、三档粗细、撤销重做；`Enter` 复制（写入剪贴板历史）、`Ctrl+S` 另存 PNG、`Ctrl+P` 钉桌面；整屏、3/5 秒延时、全局热键与托盘入口 |
| **剪贴板** | 核心 | 自动记录文字 / 图片历史；键盘优先：`↑/↓` 选择、`Enter` 复制、`空格` 预览、`Ctrl+1~9` 快复制、`Ctrl+D` 收藏、`Del` 删除、`Ctrl+F` 搜索；标签计数、收藏置顶、图片真实尺寸；图片灯箱支持指针锚点缩放、边界约束平移 + 惯性、适应 ↔ 1:1、多图切换；可置顶为无边框桌面便签，图片置顶窗支持缩放/平移/整窗拖动/8 向拉伸并记住位置尺寸 |
| **备忘录** | 核心 | 新建 / 编辑 / 删除 / 置顶；450ms 防抖自动保存；本地搜索；数据持久化 |
| **翻译** | 核心 | 中 ⇄ 英自动识别；国内免费源优先：彩云小译 → Google → MyMemory 自动降级；可选百度翻译（免费额度）、DeepL、OpenAI 兼容大模型（内置智谱 GLM-4-Flash / 硅基流动 Qwen / DeepSeek / Ollama 预设）；翻译历史与一键复制 |
| **计算器** | 工具 | 支持 `+ − × ÷ ^ ( ) %`、`pi`/`e`、`sqrt sin cos tan ln log abs round` 与隐式乘法；输入即出结果，首页搜索框直接算算式 |
| **时间戳** | 工具 | Unix 秒 / 毫秒 ↔ 本地时间双向换算，附 UTC、ISO 8601、星期与一键复制 |
| **编解码** | 工具 | Base64（UTF-8 安全，兼容 URL-safe 与缺省填充）与 URL 编解码，支持反向互换 |
| **JSON** | 工具 | 格式化（2/4 空格/Tab）、压缩、语法校验与错误行列定位，全部本地完成 |
| **密码生成** | 工具 | 长度 8–64，大小写/数字/符号可选、可排除易混淆字符；`crypto.getRandomValues` + 拒绝采样，实时强度与熵值 |

**主框架能力**：双击 Ctrl / 自定义热键呼出、系统托盘、失焦自动隐藏、开机自启、低内存模式、统一搜索框（剪贴板 / 备忘录匹配、算式即时计算、时间戳换算预览、一句话翻译 / 新建备忘录）、**插件市场**（点亮爱心把工具加入主菜单，首页卡片与左侧栏同步）。

## 界面预览

| 剪贴板（键盘优先） | 图片灯箱 | 置顶图片窗 |
| --- | --- | --- |
| ![](docs/screenshots/clipboard.png) | ![](docs/screenshots/clipboard-lightbox.png) | ![](docs/screenshots/pin.png) |

| 高级截屏工作台 | 框选与标注 | 延时倒计时 |
| --- | --- | --- |
| ![](docs/screenshots/screenshot.png) | ![](docs/screenshots/screenshot-overlay.png) | ![](docs/screenshots/screenshot-countdown.png) |

| 插件市场 | 设置 | 翻译 |
| --- | --- | --- |
| ![](docs/screenshots/market.png) | ![](docs/screenshots/settings.png) | ![](docs/screenshots/translate.png) |

| 备忘录 | 计算器 | 时间戳 |
| --- | --- | --- |
| ![](docs/screenshots/notes.png) | ![](docs/screenshots/calculator.png) | ![](docs/screenshots/timestamp.png) |

| 编解码 | JSON | 密码生成 |
| --- | --- | --- |
| ![](docs/screenshots/codec.png) | ![](docs/screenshots/json.png) | ![](docs/screenshots/password.png) |

## 插件框架：把需求交给 AI 就能加一个新工具

QuickToolbox 不是一堆写死的页面，而是 **「主框架 + 插件清单」**：

```text
┌──────────────────────── 主框架（只实现一次） ────────────────────────────┐
│  App.vue · plugins/registry.ts · HomeView · MarketView · SettingsModal    │
│  侧栏 / 首页卡片 / 插件市场爱心 / 统一搜索 / 低内存模式 / 托盘与热键       │
│  Aurora Glass 设计系统                                                    │
└───────────────────────────────────┬───────────────────────────────────────┘
                                    │  PLUGINS: PluginMeta[]（含 view 组件）
        ┌───────────────────────────┼────────────────────────────┐
        ▼                           ▼                            ▼
  plugins/clipboard            plugins/screenshot           plugins/<你的工具>/
  Vue 视图 + Rust 命令         覆盖层 + 原生截屏             XxxView.vue（+ 可选 xxx.rs）
```

纯前端小工具只需要 **两步**：

1. 新建 `src/plugins/<id>/<Name>View.vue` —— 工具的全部界面与交互（可复制 `src/plugins/codec/CodecView.vue` 作为模板）。
2. 在 `src/plugins/registry.ts` 登记一条清单 —— import 视图，并填写 `id / name / tagline / description / icon / accent / group / view`，可选 `stat` 首页徽标。

其余全部自动生效：`ToolPluginId` 联合类型从 `PLUGINS` 自动推导；`App.vue` 通过 `<component :is="activePlugin.view">` 动态渲染；侧栏与首页卡片按收藏过滤 `PLUGINS`；插件市场按 `GROUP_ORDER` / `GROUP_META` 分组；首页徽标来自可选的 `stat` 字段。**无需修改 `App.vue`、`HomeView.vue`、`MarketView.vue`、`types.ts`**。需要新图标时在 `src/components/icons.ts` 加一个即可，否则复用已有图标。

需要文件 / 系统 API / 网络 / 原生窗口时，再新增 `src-tauri/src/<id>.rs`、在 `lib.rs::generate_handler!` 注册命令，并在 `src/core/api.ts` 封装类型化调用。公共交互（如 `copyWithToast()`，`src/core/actions.ts`）与日期 / 文本工具（`src/core/utils.ts`）保持插件代码简短一致。

### 三步让 AI 写一个新工具

1. 克隆本仓库，用能读写本地文件并运行终端的 AI 编码工具打开项目目录（Claude Code / Codex CLI / Cursor / GitHub Copilot / Cline / Trae 等）。
2. 粘贴下面的提示词，替换「功能需求」。
3. 让 AI 运行 `npm run typecheck` 与 `.\scripts\check.ps1`，通过后在插件市场点亮新工具的爱心即可使用。

```text
你在 QuickToolbox 仓库中工作。这是一个 Tauri 2（Rust）+ Vue 3 + TypeScript + Vite 的
「本地优先桌面小工具框架」：主框架负责侧栏 / 首页 / 插件市场 / 设置 / 托盘 / 全局呼出 /
低内存，插件位于 src/plugins/<id>/，在 src/plugins/registry.ts 登记（带 view 组件），
由主框架动态渲染。

[任务]
新增一个插件「<工具名称>」（id: <kebab-case-id>），加入「离线小工具」分组。

[功能需求]
- <1~5 条：输入、输出、核心交互、边界情况>
- <是否需要本地持久化 / 文件 / 系统 / 网络能力？>

[先读这些文件]
- docs/ADD_PLUGIN.md 与 docs/ARCHITECTURE.md
- src/plugins/registry.ts、src/App.vue、src/core/actions.ts、src/core/utils.ts、src/core/api.ts
- 参考：src/plugins/codec/CodecView.vue（纯前端小工具）

[约束]
1. 新增 src/plugins/<id>/<Name>View.vue，并在 src/plugins/registry.ts 登记（含 view，可选 stat）。
   不要为了路由或统计去改 App.vue / HomeView.vue / MarketView.vue / types.ts。优先复用
   src/components/icons.ts 已有图标，确需新图标再添加。
2. 纯前端能完成就不写 Rust；需要后端时按约定加 xxx.rs、注册 generate_handler!、封装 api.ts，
   持久化字段必须带 #[serde(default)] 兼容旧 data.json。
3. 本地优先：不加遥测、不上传输入、不引外部 CDN/字体/图片；非必要不新增依赖。
4. 沿用 Aurora Glass：复用公共类（.view.tool-view、.tool-bar、.tabs/.tab、.btn-primary、
   .btn-ghost、.tool-input、.tool-pane 等）与设计令牌，私有样式放 <style scoped>；
   复用 copyWithToast / core/utils，避免重复 try/catch 与时间格式化代码。
5. 键盘可操作，空输入/错误输入有清楚提示；TypeScript strict 通过。
6. 不修改无关文件与现有插件行为。

[验收]
运行并确保通过：npm run typecheck、.\scripts\check.ps1
（macOS/Linux 无 PowerShell 时：npm run typecheck && npm run build，并在 src-tauri 运行 cargo test --lib）
最后输出改动文件、功能说明、手测步骤与遗留风险。
```

完整步骤、含 Rust 后端的接法、示例需求与验收清单见 **[docs/ADD_PLUGIN.md](docs/ADD_PLUGIN.md)**（英文）。

> 说明：当前「插件市场」是本地内置插件市场（编译进主程序、不联网、零加载开销），爱心只控制主菜单显示；不是在线第三方应用商店。演进为动态插件生态的设想见 `docs/ROADMAP.md`。

## 快速开始

**前置要求**：Windows 10/11（WebView2）、Node.js ≥ 20、Rust stable（`x86_64-pc-windows-msvc`）、Visual Studio 生成工具（C++ 工作负载）。

```powershell
git clone https://github.com/Lucas-9886/QuickToolbox.git
cd QuickToolbox

npm install            # 安装前端依赖
npm run tauri:dev      # 开发模式（热更新，编译调试版 Rust）
npm run typecheck      # vue-tsc 类型检查
.\scripts\check.ps1    # 一键质量闸门：类型检查 + 前端构建 + Rust 单测

npm run tauri:build    # 发布构建：生成便携版 exe 与 NSIS 安装包
```

构建产物：

- 便携版：`src-tauri\target\release\quick-toolbox.exe`
- 安装包：`src-tauri\target\release\bundle\nsis\QuickToolbox_<version>_x64-setup.exe`

`.\scripts\check.ps1` 是 PowerShell 脚本；其它终端可分别运行 `npm run typecheck`、`npm run build` 与 `cd src-tauri && cargo test --lib`。

## 使用说明与快捷键

| 场景 | 操作 |
| --- | --- |
| 呼出 / 收起主面板 | 默认 **双击 `Ctrl`**（设置 → 呼出与窗口 可录制任意组合键或切换双击 Alt / Shift）；`Esc` 逐级返回并收起 |
| 插件市场 / 主菜单 | 左侧栏心形图标或托盘右键；点卡片上的爱心把插件加入 / 移出主菜单；「恢复默认」回到 剪贴板 / 备忘录 / 翻译 / 截屏 四个核心插件 |
| 开机自启 / 低内存 | 设置 → 启动与性能：勾选开机自启；「隐藏后释放界面内存」默认开启，隐藏约 3.2 秒后释放 WebView，再呼出自动重建 |
| 首页统一搜索 | 输入关键词匹配剪贴板 / 备忘录；算式即时出结果；10 / 13 位数字显示时间戳换算；一句话可直接翻译或新建备忘录；`↑/↓` 选择，`Enter` 确认，`Esc` 清空 / 返回 |
| 剪贴板键盘 | `↑/↓`（`Home/End`）选择，`Enter` 复制，`空格` 预览（图片开灯箱 / 文本全文预览），`Ctrl+1~9` 复制前 9 条，`Ctrl+D` 收藏，`Delete` 删除，`Ctrl+F` 或 `/` 搜索；搜索框内 `↑/↓` 移动、`Enter` 复制、`Esc` 清空 / 失焦 |
| 图片灯箱 | 点击缩略图或选中后按 `空格`；滚轮 / 双指捏合以指针为中心缩放；放大后拖动平移；`适应` ↔ `1:1`（双击、`0`/`1`/`+`/`-`）；`←/→` 或两侧按钮切换多图；`Ctrl+C` 复制、`Ctrl+P` 置顶、`Esc`/`空格`/点遮罩关闭 |
| 置顶图片窗 | 滚轮定点缩放；放大后拖动平移；适应状态按住图片拖动整个窗口；四边 / 四角 8 个把手调窗口尺寸（右下角握把）；双击适应 ↔ 1:1；`+/-/0/1` 键盘缩放；图钉切换总在最前，复制回剪贴板，位置与尺寸自动记忆 |
| 高级截屏 | 全局 `Ctrl+Alt+A`（可在设置录制或关闭），或托盘 / 工作台入口。悬停高亮窗口单击选整窗；拖动自由框选；移动看放大镜色值与坐标；标注工具 `V R E A P H M T N`；`Ctrl+Z` / `Ctrl+Shift+Z` 撤销重做；`Enter` 复制、`Ctrl+S` 另存 PNG、`Ctrl+P` 钉桌面；`Esc` / 右键取消；工作台提供整屏与 3 / 5 秒延时 |
| 数据位置 | 设置弹窗底部显示当前数据目录（Windows：`%APPDATA%\com.quicktoolbox.desktop\`，包含 `data.json` 与 `images/`） |

截屏默认保存到系统「图片」目录下的 `QuickToolbox\Screenshots`（文件名 `QuickShot_YYYYMMDD_HHMMSS.png`）；如果存在便携目录 `D:\QuickToolbox` 则优先保存到其 `Screenshots` 子目录，也可用环境变量 `QUICKTOOLBOX_SCREENSHOT_DIR` 指定目录，或在保存对话框中选择其它位置。

## 架构与目录

```text
QuickToolbox
├─ index.html / package.json / vite.config.ts / tsconfig*.json
├─ CHANGELOG.md · CONTRIBUTING.md · LICENSE · README.md · README.zh-CN.md
├─ docs/
│  ├─ ARCHITECTURE.md        架构、窗口模型、命令/事件契约、设计决策
│  ├─ ADD_PLUGIN.md          插件接入指南 & AI 提示词模板（英文）
│  ├─ DEV_GUIDE.md           开发手册、验收清单、已知坑
│  ├─ ROADMAP.md             版本路线图
│  └─ screenshots/           文档截图（脱敏演示数据）
├─ scripts/
│  ├─ check.ps1              一键质量闸门（typecheck + build + cargo test）
│  ├─ dev-env.ps1            可选：工具链路径加载模板
│  └─ gen-icon.mjs           无依赖应用图标生成脚本
├─ src/                      前端（Vue 3 + TypeScript）
│  ├─ App.vue                主面板外壳：侧栏、动态插件宿主、全局键盘、设置、Toast
│  ├─ core/                  types.ts · api.ts · actions.ts · imageViewer.ts · utils.ts · toast.ts
│  ├─ components/            Icon / icons · SettingsModal · PinView · ScreenshotOverlay · ScreenshotCountdown
│  ├─ plugins/
│  │  ├─ registry.ts         唯一插件清单（元数据 + view + stat），自动推导 ToolPluginId
│  │  ├─ clipboard/          剪贴板（列表、文本全文预览、图片灯箱）
│  │  ├─ screenshot/         截屏工作台
│  │  ├─ notes/ · translator/
│  │  ├─ calculator/         计算器（eval.ts 求值器，首页共用）
│  │  └─ timestamp/ · codec/ · json/ · password/
│  ├─ views/                 HomeView（统一搜索 + 卡片）· MarketView（插件市场）
│  └─ styles/
│     ├─ global.css          样式入口，按层叠顺序导入以下模块
│     ├─ base.css            基础令牌与公共组件
│     ├─ theme-aurora.css    Aurora Glass 视觉主题
│     ├─ screenshot.css      截屏覆盖层 / 工作台样式
│     └─ clipboard-viewer.css 图片灯箱 / 置顶图片窗样式
└─ src-tauri/                Rust 后端（Tauri 2）
   ├─ Cargo.toml · tauri.conf.json · capabilities/default.json
   └─ src/
      ├─ main.rs · lib.rs    进程入口、按需窗口、托盘、热键、自启、低内存、命令注册
      ├─ store.rs            数据模型、原子 JSON 读写、单测
      ├─ clipboard.rs        剪贴板监听、历史命令、置顶窗
      ├─ screenshot.rs       原生抓屏、窗口枚举、qtshot 协议、覆盖层、另存/钉桌面
      ├─ notes.rs            备忘录 CRUD
      └─ translate.rs        多引擎翻译、语种检测、历史与单测
```

详细设计见 **[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)**，维护者手册见 **[docs/DEV_GUIDE.md](docs/DEV_GUIDE.md)**。

## 隐私与本地优先

- **不联网也能用**：剪贴板、备忘录、截屏、计算器、时间戳、编解码、JSON、密码生成全部离线运行。
- **翻译是唯一的外部请求**：只有点击翻译时，待翻译文本才会发送给你在设置中选择的翻译服务（彩云小译 / Google / MyMemory / 百度 / DeepL / 自定义大模型端点）；API Key 只保存在本机 `data.json`。
- **无账号、无遥测、无自动更新回传**：项目不收集任何使用数据。
- **数据可带走**：所有用户数据在 `%APPDATA%\com.quicktoolbox.desktop\` 下的 `data.json` 与 `images/`，备份或删除该目录即可迁移 / 重置。

## 质量保障

- `.\scripts\check.ps1`：`vue-tsc --noEmit` → `vite build` → `cargo test --lib`，全部通过才返回 0。
- TypeScript `strict` / `noUnusedLocals` / `noUnusedParameters` 全量开启。
- Rust 单元测试 12 个用例：存储往返、剪贴板去重与裁剪、默认收藏、翻译历史、彩云 / 百度解析与签名、语种检测、损坏文件回退等。
- 数据写入「临时文件 + 原子重命名」；损坏的 `data.json` 自动回退默认值而不是崩溃。
- 已在 3840×2160 @ 200% 的真实 Windows 环境完成全链路回归与截图验收（详见 `CHANGELOG.md`）。

## 路线图与变更

- **v0.5.0（当前）**：剪贴板体验跃升——指针锚点图片缩放引擎、灯箱与置顶图片窗重做、键盘优先列表、文本全文预览。
- **v0.6.0**：动态插件生态、数据备份与迁移、更多基础工具（详见 [docs/ROADMAP.md](docs/ROADMAP.md)）。
- 历史版本见 [CHANGELOG.md](CHANGELOG.md)。

## 参与贡献

欢迎提交 Issue 和 PR！请先阅读 [CONTRIBUTING.md](CONTRIBUTING.md)；新增工具请按 [docs/ADD_PLUGIN.md](docs/ADD_PLUGIN.md) 操作，可以直接让 AI 编码助手完成接入。

## 致谢

灵感来自 uTools、Ditto、CopyQ、EcoPaste 等优秀的效率工具；本项目与它们没有隶属关系。使用 [Tauri](https://tauri.app)、[Vue](https://vuejs.org)、[Vite](https://vite.dev) 构建。

## 许可证

[MIT](LICENSE) © 2026 QuickToolbox Contributors