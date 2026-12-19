# QuickToolbox

本地优先的轻量效率工具箱 —— 默认 **双击 Ctrl** 呼出，内置 **剪贴板历史（可置顶到桌面、图片可放大预览）**、**备忘录**、**翻译（国内免费源优先）**、**高级截屏（框选标注 / 智能选窗 / 放大镜取色 / 钉桌面）**，以及 **计算器 / 时间戳 / 编解码 / JSON / 密码生成** 5 个离线小工具；通过 **插件市场** 点亮爱心即可把插件加入主菜单。

- 技术栈：**Tauri 2（Rust）+ Vue 3 + TypeScript + Vite**
- 运行时：Windows 自带 WebView2（无需内嵌 Chromium）；主窗口按需创建、隐藏后自动释放界面
- 视觉：**Aurora Glass** 极光玻璃设计 —— 极光渐变背景 + 细颗粒噪点 + 双层高光玻璃卡片
- 数据：全部保存在本机 `%APPDATA%\com.quicktoolbox.desktop\`（`data.json` + `images/`），不联网（翻译除外）；截屏默认保存到 `D:\QuickToolbox\Screenshots`

## 功能一览

| 插件 | 能力 |
| --- | --- |
| 插件市场 | 内置 9 个插件分「核心插件（4）/ 离线小工具（5）」两组展示；点 **爱心** 即可加入 / 移出主菜单（首页卡片与左侧栏同步变化），支持「恢复默认」；未加入的插件仍保留在市场里可随时加回 |
| 截屏 | **高级本地截屏**：冻结画面框选；悬停高亮真实窗口边界并显示标题与尺寸，单击选中整个窗口；8 个手柄缩放 / 拖动移动选区；**放大镜 + 十六进制取色 + 像素坐标**；矩形 / 椭圆 / 箭头 / 画笔 / 荧光笔 / 马赛克 / 文字（支持中文输入）/ 序号，8 色 + 自定义、三档粗细、撤销重做；**Enter 复制**（同时记入剪贴板历史）、**Ctrl+S 另存 PNG**（默认 `D:\QuickToolbox\Screenshots`）、**Ctrl+P 钉在桌面**；支持整屏、延时 3 / 5 秒倒计时、全局热键（默认 `Ctrl+Alt+A`，可在设置录制 / 关闭）、托盘入口与工作台 |
| 剪贴板 | 自动记录复制的文字 / 图片（350ms 轮询去重）；关键词搜索、按类型筛选；一键复制回剪贴板；收藏（不被自动清理）；**置顶到桌面**（无边框便签窗，可拖动、可调大小、可切换总在最前，重启后自动恢复位置；图片可点击切换原始大小）；**图片放大预览**（点击缩略图或放大按钮打开灯箱：滚轮缩放、按住拖动、双击 100% / 200%、一键复制 / 置顶到桌面，Esc 关闭） |
| 备忘录 | 新建 / 编辑 / 删除 / 置顶；输入自动保存（450ms 防抖）；列表搜索；本地持久化 |
| 翻译 | 中 ⇄ 英自动识别方向；**国内免费源优先**：彩云小译（国内直连、免 Key 体验 Token，可填自己的 Token）→ Google → MyMemory 自动降级；可选 百度翻译开放平台（AppID + 密钥，有免费额度）、DeepL、OpenAI 兼容大模型（内置 智谱 GLM-4-Flash / 硅基流动 Qwen / DeepSeek / Ollama 本地 预设）；翻译历史；一键复制译文 |
| 计算器 | 支持 `+ − × ÷ ^ ( )`、百分号、`pi` / `e`、`sqrt sin cos tan ln log abs round` 等函数与隐式乘法（`2pi`、`2(3+4)`）；输入即出结果，Enter / `=` 复制结果并记入最近计算；首页搜索框输入算式也能直接出结果 |
| 时间戳 | 实时显示当前 Unix 秒 / 毫秒与本地时间；10 位秒 / 13 位毫秒与日期时间双向换算，附 UTC、ISO 8601 与星期，一键复制 |
| 编解码 | Base64（UTF-8 安全，兼容 URL-safe 与缺省填充）与 URL 编解码，编码 / 解码即时切换，支持「互换」反向转换 |
| JSON | 格式化（2 / 4 空格 / Tab）、压缩、语法校验与错误行列定位，全部本地处理 |
| 密码生成 | 长度 8–64，大小写 / 数字 / 符号可选、可排除易混淆字符；使用 `crypto.getRandomValues` + 拒绝采样生成，实时显示强度条与熵值，可隐藏 / 复制 |
| 主框架 | **双击 Ctrl** 呼出 / 收起（默认，不占用系统全局热键，避免与 uTools 等重复干扰；也可在设置里按键录制任意组合键，如 `Ctrl+Alt+K`，被占用会给出可读提示）；**开机自启**（设置 → 启动与性能）；**低内存模式**（启动不加载 WebView2，隐藏约 3.2 秒后释放界面，常驻仅约 15–30 MB）；系统托盘（左键切换显示，右键菜单直达各插件 / 插件市场）；失焦自动隐藏；统一搜索框（搜剪贴板 / 备忘录、算式即时计算、时间戳换算预览，输入一句话直接翻译或新建备忘录） |

## 界面预览

| 首页（统一搜索） | 剪贴板历史 | 图片放大预览（灯箱） |
| --- | --- | --- |
| ![](docs/screenshots/home.png) | ![](docs/screenshots/clipboard.png) | ![](docs/screenshots/clipboard-lightbox.png) |

| 高级截屏工作台 | 框选与标注（覆盖层） | 延时倒计时 |
| --- | --- | --- |
| ![](docs/screenshots/screenshot.png) | ![](docs/screenshots/screenshot-overlay.png) | ![](docs/screenshots/screenshot-countdown.png) |

| 插件市场（爱心加入主菜单） | 设置（快捷键录制 / 截屏热键 / 开机自启） | 翻译（彩云小译） |
| --- | --- | --- |
| ![](docs/screenshots/market.png) | ![](docs/screenshots/settings.png) | ![](docs/screenshots/translate.png) |

| 置顶到桌面便签 | 备忘录 | 计算器 |
| --- | --- | --- |
| ![](docs/screenshots/pin.png) | ![](docs/screenshots/notes.png) | ![](docs/screenshots/calculator.png) |

| 时间戳 | 编解码 | JSON |
| --- | --- | --- |
| ![](docs/screenshots/timestamp.png) | ![](docs/screenshots/codec.png) | ![](docs/screenshots/json.png) |

| 密码生成 |
| --- |
| ![](docs/screenshots/password.png) |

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
- 安装包：`src-tauri\target\release\bundle\nsis\QuickToolbox_0.4.0_x64-setup.exe`

## 使用说明

- **呼出 / 收起**：连按两下 `Ctrl`（默认，间隔 460ms 内、中间不按其它键）；也可在 设置 → 呼出方式 中直接按键录制组合键（字母 / 数字 / F1–F12 / 空格 + 修饰键），或一键切回 `双击 Ctrl / 双击 Alt / 双击 Shift`。窗口失焦会自动隐藏（可在设置关闭）。
- **插件市场 / 主菜单**：左侧栏心形图标（或托盘右键「插件市场」）进入；点插件卡片上的爱心加入主菜单，再点一次移出；「恢复默认」回到剪贴板 / 备忘录 / 翻译三个核心插件。
- **开机自启与低内存**：设置 → 启动与性能 勾选「开机自动启动」；「隐藏后释放界面内存」默认开启，面板隐藏约 3.2 秒后销毁 WebView 释放内存，下次呼出自动重建。
- **首页搜索**：输入关键词会实时匹配「剪贴板历史 / 备忘录」，并提供直接动作：输入算式直接显示结果（Enter 复制）、10 / 13 位数字显示时间戳换算、翻译这段文字、在剪贴板中搜索、新建备忘录。`↑` `↓` 选择，`Enter` 确认，`Esc` 清空 / 返回 / 收起。
- **剪贴板置顶到桌面**：剪贴板页面每条记录悬停后点 📌 图钉按钮，即可在桌面生成一个便签悬浮窗；便签窗标题栏可拖动，右下角可拉伸，图钉按钮切换「总在最前」，复制按钮把内容写回剪贴板。
- **查看大图**：剪贴板里图片条目的缩略图（或悬停后的放大镜按钮）可打开灯箱预览；滚轮缩放、按住拖动、双击切换 100% / 200%，灯箱里可直接复制图片或置顶到桌面，Esc 关闭。置顶窗里的图片点击可切换「适应窗口 / 原始大小」。
- **高级截屏**：全局按 `Ctrl+Alt+A`（或托盘右键「截屏」、工作台按钮）进入。悬停窗口会高亮边界并显示标题，单击选中整窗；按住拖动自由框选；移动鼠标打开放大镜看像素色值与坐标。框选后可加矩形 / 椭圆 / 箭头 / 画笔 / 荧光笔 / 马赛克 / 文字 / 序号，`Ctrl+Z` 撤销、`Ctrl+Shift+Z` 重做，工具快捷键 `V R E A P H M T N`。`Enter` 或双击选区内复制，`Ctrl+S` 另存 PNG，`Ctrl+P` 钉在桌面；`Esc` / 右键取消。截屏热键可在 设置 → 截屏 录制、选用预设或关闭；截屏过程中再次按热键可直接取消。
- **小工具**：加入主菜单后可从左侧栏图标或首页卡片进入 计算器 / 时间戳 / 编解码 / JSON / 密码生成，全部离线运行；计算器与时间戳也接入了首页统一搜索。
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
│  ├─ App.vue                 主面板外壳 / 路由 / 收藏插件 / 全局键盘 / Toast
│  ├─ core/                   types.ts · api.ts（命令契约）· utils.ts · toast.ts
│  ├─ components/             Icon.vue · icons.ts · SettingsModal.vue · PinView.vue · ScreenshotOverlay.vue · ScreenshotCountdown.vue
│  ├─ plugins/
│  │  ├─ registry.ts          插件注册表（9 个插件，分组与默认收藏）
│  │  ├─ clipboard/ClipboardView.vue      剪贴板（含图片放大灯箱）
│  │  ├─ notes/NotesView.vue              备忘录
│  │  ├─ translator/TranslateView.vue     翻译
│  │  ├─ screenshot/ScreenshotView.vue    高级截屏工作台
│  │  ├─ calculator/          CalculatorView.vue · eval.ts（算式求值器，首页共用）
│  │  ├─ timestamp/TimestampView.vue      时间戳换算
│  │  ├─ codec/CodecView.vue              Base64 / URL 编解码
│  │  ├─ json/JsonView.vue                JSON 格式化 / 校验 / 压缩
│  │  └─ password/PasswordView.vue        密码生成器
│  ├─ views/HomeView.vue      首页（统一搜索 + 已收藏插件卡片）
│  ├─ views/MarketView.vue    插件市场（爱心收藏 / 恢复默认 / 打开）
│  └─ styles/global.css       设计系统（Aurora Glass 极光玻璃质感）
└─ src-tauri/                 Rust 后端
   ├─ Cargo.toml / build.rs / tauri.conf.json
   ├─ capabilities/default.json  权限（main / pin-* / shot-* 窗口）
   ├─ icons/                  全套图标（tauri icon 生成）
   └─ src/
      ├─ main.rs              进程入口
      ├─ lib.rs               按需窗口 / 托盘 / 呼出方式 / 截屏热键 / 开机自启 / 低内存释放 / 命令注册
      ├─ store.rs             数据模型 + 原子写 JSON + 纯函数 + 单元测试
      ├─ screenshot.rs        高级截屏：GDI 抓屏 / 窗口枚举 / qtshot 协议 / 覆盖层与倒计时 / 复制·保存·置顶
      ├─ clipboard.rs         剪贴板监听线程 + 历史命令 + 置顶便签窗管理
      ├─ notes.rs             备忘录 CRUD
      └─ translate.rs         多引擎翻译 + 语种检测 + 历史 + 单元测试
```

## 质量保障

- 一键检查：`.\scripts\check.ps1`（类型检查 → 前端构建 → Rust 单元测试，全部通过才返回 0）
- TypeScript `strict` 全量开启，`npm run typecheck` 通过
- Rust 侧纯函数单元测试：`cd src-tauri && cargo test`（当前 12 个用例：数据裁剪、去重、摘要、语种检测、彩云 / 百度翻译解析与签名、存储往返、默认收藏插件等）
- 存储写入使用「临时文件 + 原子重命名」，损坏的 `data.json` 自动回退为空数据而不是崩溃
- 翻译引擎失败自动降级（彩云小译 → Google → MyMemory），错误信息原样反馈到界面

## 迭代与路线图

- 版本计划：`docs/ROADMAP.md`（v0.4.0 高级截屏 → v0.5.0 插件化与可扩展）
- 迭代开发手册：`docs/DEV_GUIDE.md`（环境、命令、发版步骤、真机验收清单、已知坑）
- 变更记录：`CHANGELOG.md`；源码使用 Git 管理（`main` 分支，`v0.1.0` / `v0.2.0` / `v0.3.0` / `v0.3.1` / `v0.4.0` 标签）