# QuickToolbox

本地优先的轻量效率工具箱 —— 全局快捷键呼出，内置 **剪贴板历史（可置顶到桌面）**、**备忘录**、**翻译** 三个核心插件。

- 技术栈：**Tauri 2（Rust）+ Vue 3 + TypeScript + Vite**
- 运行时：Windows 自带 WebView2（无需内嵌 Chromium），安装包小、内存占用低
- 数据：全部保存在本机 `%APPDATA%\com.quicktoolbox.desktop\`（`data.json` + `images/`），不联网（翻译除外）

## 功能一览

| 插件 | 能力 |
| --- | --- |
| 剪贴板 | 自动记录复制的文字 / 图片（350ms 轮询去重）；关键词搜索、按类型筛选；一键复制回剪贴板；收藏（不被自动清理）；**置顶到桌面**（无边框便签窗，可拖动、可调大小、可切换总在最前，重启后自动恢复位置） |
| 备忘录 | 新建 / 编辑 / 删除 / 置顶；输入自动保存（450ms 防抖）；列表搜索；本地持久化 |
| 翻译 | 中 ⇄ 英自动识别方向；多引擎：Google（免 Key，默认首选）→ MyMemory（免 Key 兜底）→ DeepL API / OpenAI 兼容大模型 API（在设置中配置）；翻译历史；一键复制译文 |
| 主框架 | `Alt + Q` 全局呼出 / 收起（默认避开 uTools 常用的 `Alt+Space`；若被占用会自动回退到 `Ctrl+Alt+Space` 等备用键）；系统托盘（左键切换显示，右键菜单直达各插件）；失焦自动隐藏；统一搜索框（搜剪贴板 / 备忘录，输入一句话直接翻译、直接新建备忘录） |

## 界面预览

| 首页（统一搜索） | 剪贴板历史 | 置顶到桌面便签 |
| --- | --- | --- |
| ![](docs/screenshots/home.png) | ![](docs/screenshots/clipboard.png) | ![](docs/screenshots/pin.png) |

| 备忘录 | 翻译 | 设置 |
| --- | --- | --- |
| ![](docs/screenshots/notes.png) | ![](docs/screenshots/translate.png) | ![](docs/screenshots/settings.png) |

## 快速开始

前置要求：Node.js ≥ 20、Rust（stable，`x86_64-pc-windows-msvc`）、Visual Studio 生成工具（C++ 工作负载）。

```powershell
cd D:\QuickToolbox
npm install          # 安装前端依赖
npm run typecheck    # vue-tsc 类型检查
npm run tauri:dev    # 开发模式（热更新）
npm run tauri:build  # 发布构建（生成 exe 与 NSIS 安装包）
```

> 本机环境提示：Rust 工具链与 VS 生成工具都装在 D 盘（`D:\rust`、`D:\VSBuildTools`），
> 已通过用户环境变量 `RUSTUP_HOME` / `CARGO_HOME` 与 PATH 配置好；若在其它终端里找不到 `cargo`，重开一个终端即可。

构建产物：

- 可执行文件：`src-tauri\target\release\quick-toolbox.exe`
- 安装包：`src-tauri\target\release\bundle\nsis\QuickToolbox_0.1.0_x64-setup.exe`

## 使用说明

- **呼出 / 收起**：`Alt + Q`（可在 设置 → 呼出与窗口 中更换）。窗口失焦会自动隐藏（可在设置关闭）。
- **首页搜索**：输入关键词会实时匹配「剪贴板历史 / 备忘录」，并提供三个直接动作：翻译这段文字、在剪贴板中搜索、新建备忘录。`↑` `↓` 选择，`Enter` 确认，`Esc` 清空 / 返回 / 收起。
- **剪贴板置顶到桌面**：剪贴板页面每条记录悬停后点 📌 图钉按钮，即可在桌面生成一个便签悬浮窗；便签窗标题栏可拖动，右下角可拉伸，图钉按钮切换「总在最前」，复制按钮把内容写回剪贴板。
- **数据位置**：设置弹窗底部会显示当前数据目录（Windows: `C:\Users\<你>\AppData\Roaming\com.quicktoolbox.desktop`）。

## 目录结构

```
D:\QuickToolbox
├─ index.html                 入口 HTML
├─ package.json / vite.config.ts / tsconfig*.json
├─ CHANGELOG.md               版本变更记录
├─ scripts/gen-icon.mjs       应用图标生成脚本（无第三方依赖）
├─ scripts/dev-env.ps1        在当前终端加载 D 盘工具链环境
├─ scripts/check.ps1          一键质量检查（类型检查 + 前端构建 + Rust 测试）
├─ docs/ARCHITECTURE.md       架构与插件协议文档
├─ docs/DEV_GUIDE.md          迭代开发手册（环境 / 命令 / 发版 / 验收清单）
├─ docs/ROADMAP.md            版本路线图与待办
├─ src/                       前端（Vue 3 + TS）
│  ├─ App.vue                 主面板外壳 / 路由 / 全局键盘 / Toast
│  ├─ core/                   types.ts · api.ts（命令契约）· utils.ts · toast.ts
│  ├─ components/             Icon.vue · icons.ts · SettingsModal.vue · PinView.vue
│  ├─ plugins/
│  │  ├─ registry.ts          插件注册表
│  │  ├─ clipboard/ClipboardView.vue
│  │  ├─ notes/NotesView.vue
│  │  └─ translator/TranslateView.vue
│  ├─ views/HomeView.vue      首页（统一搜索 + 插件卡片）
│  └─ styles/global.css       设计系统（暗色玻璃质感）
└─ src-tauri/                 Rust 后端
   ├─ Cargo.toml / build.rs / tauri.conf.json
   ├─ capabilities/default.json  权限（main + pin-* 窗口）
   ├─ icons/                  全套图标（tauri icon 生成）
   └─ src/
      ├─ main.rs              进程入口
      ├─ lib.rs               窗口 / 托盘 / 全局快捷键 / 窗口事件 / 通用命令 / 命令注册
      ├─ store.rs             数据模型 + 原子写 JSON + 纯函数（裁剪/去重/摘要）+ 单元测试
      ├─ clipboard.rs         剪贴板监听线程 + 历史命令 + 置顶便签窗管理
      ├─ notes.rs             备忘录 CRUD
      └─ translate.rs         多引擎翻译 + 语种检测 + 历史 + 单元测试
```

## 质量保障

- 一键检查：`.\scripts\check.ps1`（类型检查 → 前端构建 → Rust 单元测试，全部通过才返回 0）
- TypeScript `strict` 全量开启，`npm run typecheck` 通过
- Rust 侧纯函数单元测试：`cd src-tauri && cargo test`（数据裁剪、去重、摘要、语种检测、存储往返等）
- 存储写入使用「临时文件 + 原子重命名」，损坏的 `data.json` 自动回退为空数据而不是崩溃
- 翻译引擎失败自动降级（Google → MyMemory），错误信息原样反馈到界面

## 迭代与路线图

- 版本计划：`docs/ROADMAP.md`（v0.2 日常顺手 → v0.3 插件化）
- 迭代开发手册：`docs/DEV_GUIDE.md`（环境、命令、发版步骤、真机验收清单、已知坑）
- 变更记录：`CHANGELOG.md`；源码使用 Git 管理（`main` 分支，`v0.1.0` 标签）