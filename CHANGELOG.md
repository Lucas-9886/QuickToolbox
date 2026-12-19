# Changelog

本文件记录 QuickToolbox 每个版本的变更。版本号遵循 [SemVer](https://semver.org/lang/zh-CN/)：`主版本.次版本.修订号`。

## [0.3.0] - 2026-12-19

「轻量 + 不打架」版本：插件市场与主菜单收藏、双击 Ctrl 呼出与快捷键录制、开机自启、低内存模式。

### 新增

- **插件市场与主菜单定制**
  - 新增 `plugins/registry.ts` 分组元数据（核心插件 / 离线小工具）与默认收藏 `["clipboard","notes","translator"]`
  - 新增 `src/views/MarketView.vue`：点 **爱心** 切换插件是否加入主菜单（首页卡片与左侧栏即时同步），支持「恢复默认」与「打开 →」；未收藏的插件仍在市场中随时可加回
  - `Settings` 新增 `favoritePlugins`（持久化，白名单去重）；托盘菜单新增「插件市场」
- **呼出方式：双击修饰键 + 快捷键录制**
  - 默认呼出方式改为 **双击 Ctrl**：基于 `GetAsyncKeyState` 25ms 轮询（不安装低级键盘钩子、不向系统注册全局热键），不占用任何组合键，不会与 uTools 等应用抢注；支持 `DoubleCtrl / DoubleAlt / DoubleShift` 预设
  - 设置页新增快捷键录制器：按下修饰键 + 主键即可录制（字母 / 数字 / F1–F12 / 空格），并显示「当前实际生效」的呼出方式；保存后立即生效
  - 组合键注册失败（被占用 / 非法）返回可读中文错误并保持旧方式继续可用；启动回退链：`Ctrl+Alt+Q → Alt+Q → Ctrl+Alt+Space → Ctrl+Shift+Space → DoubleCtrl`
- **开机自启**
  - 接入 `tauri-plugin-autostart`（v2.7.0）；设置 → 启动与性能 勾选「开机自动启动」；`update_settings` 同步写入 / 删除 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` 的 `QuickToolbox` 值，失败会回滚并报错；新增 `get_autostart_status` 读取系统真实状态
- **低内存模式**
  - 主窗口改为**按需创建**：`tauri.conf.json` 的 `windows` 置空，首次呼出时在后台线程创建 920×620 主窗；启动常驻单进程、无 WebView2 进程
  - 新增 `releaseOnHide`（默认开启）：主面板隐藏约 3.2 秒后仍不可见则销毁窗口释放 WebView 内存，下次呼出自动重建；`RunEvent::ExitRequested` 时拦截「销窗即退出」，保证托盘常驻
  - 显示后 600ms 内忽略失焦隐藏，修复首次呼出瞬间被 `Focused(false)` 立刻藏起的问题；设置页新增「启动与性能」区块

### 验证

- `vue-tsc --noEmit` 0 错误；`cargo test --lib` 12/12 通过（新增默认收藏插件用例）
- 常驻（主窗口未创建）单进程：WS ≈ 14.9 MB / Private ≈ 3.4 MB，无 WebView2 进程
- 面板隐藏释放后：窗口已销毁、WebView2 进程退出，单进程 WS ≈ 27.8 MB / Private ≈ 7.4 MB；面板打开期间 5 个 WebView2 相关进程总 WS ≈ 350 MB（系统 WebView2 固有开销，隐藏即释放）
- 真机验收：双击 Ctrl 呼出 → 再双击隐藏 → 释放内存 → 再次双击重建呼出；连按 Ctrl+A 不误触；组合键录制 `Ctrl+Alt+K` 生效并可切换回预设；开机自启注册表项勾选创建 / 取消删除；插件市场爱心收藏与恢复默认
- 发布产物：`quick-toolbox.exe` + `QuickToolbox_0.3.0_x64-setup.exe`

### 已知限制

- 双击修饰键为 25ms 轮询采样：极短于 25ms 的轻点可能漏检（正常人手按键 60–150ms，无感知）
- 插件市场为本地内置市场，暂不支持联网下载第三方插件；爱心收藏即「启用到主菜单」
- 开机自启记录的是当前 exe 路径；移动便携版位置后需在设置里重新保存一次开机自启
- 打开面板时 WebView2 内存仍由系统运行时决定（约数百 MB），低内存依赖隐藏后的及时释放

## [0.2.0] - 2026-12-19

「更顺手」版本：图片可放大看、翻译有了国内免费源、工具箱多了 5 个离线小工具。

### 新增

- **剪贴板图片灯箱**
  - 点击图片缩略图或悬停后的放大镜按钮打开灯箱：滚轮缩放（25%–600%）、按住拖动平移、双击切换 100% / 200%、`+` `-` `0` 快捷键
  - 灯箱内可直接复制图片、置顶到桌面；`Esc` 关闭（不会误触发主面板返回/隐藏）
  - 置顶便签窗中的图片点击可在「适应窗口 / 原始大小」间切换
- **翻译源扩展（国内免费源优先）**
  - 新增 **彩云小译**：国内直连，中英互译；留空使用官方免 Key 测试 Token，可在设置中填自己的 Token
  - 新增 **百度翻译开放平台**：设置中填 AppID + 密钥即可使用（注册后每月有免费字符额度）
  - 「自动」模式改为 **彩云小译 → Google → MyMemory** 依次尝试；仍保留 DeepL 与 OpenAI 兼容大模型接口
  - 设置页内置大模型预设：智谱 GLM-4-Flash（免费）、硅基流动 Qwen（免费模型）、DeepSeek、Ollama 本地（免 Key）
  - 翻译视图引擎徽标显示中文名（如 `via 彩云小译`）
- **5 个离线小工具**（左侧栏 / 首页卡片进入，全部本地运行）
  - **计算器**：自研递归下降求值器，支持 `+ − × ÷ ^ ( )`、百分号、`pi` / `e`、`sqrt sin cos tan asin acos atan ln log log2 exp abs round floor ceil sign`、隐式乘法；输入即出结果，Enter / `=` 复制并记录最近计算（最多 12 条）
  - **时间戳**：实时 Unix 秒 / 毫秒 / 本地时间；10 位秒与 13 位毫秒自动识别，与日期时间双向换算，附 UTC、ISO 8601、星期
  - **编解码**：Base64（UTF-8 安全，兼容 URL-safe 与缺省填充）与 URL 编解码，支持一键互换
  - **JSON**：格式化（2 / 4 空格 / Tab）、压缩、语法校验与中文错误提示（含行列定位）
  - **密码生成**：长度 8–64、四类字符可选、可排除易混淆字符（`0 O 1 l I |`）；`crypto.getRandomValues` + 拒绝采样 + Fisher–Yates 洗牌，实时显示强度与熵值
- **首页统一搜索增强**
  - 输入算式直接给出计算结果行，Enter 复制结果
  - 输入 10 / 13 位数字显示时间戳换算预览，Enter 复制转换后的本地时间
  - 首页卡片区与侧栏导航支持滚动，适配 8 个插件

### 改进

- 统一 `.gitattributes` / `.editorconfig` 已生效后的代码风格；`md5` 依赖仅用于百度翻译签名
- 小工具共享一套 `.tool-*` 布局样式；新增线性图标（calculator / code / braces / key / zoom-in / zoom-out / fit）
- 设置页翻译引擎说明与配置项按引擎动态显示（彩云 Token / 百度 AppID+密钥 / DeepL / 大模型预设）

### 验证

- `vue-tsc --noEmit` 0 错误；Vite 构建 JS 163.91 KB（gzip 59.08 KB）/ CSS 29.39 KB（gzip 6.00 KB）
- `cargo test --lib` 11/11 通过（新增彩云方向与响应解析、百度签名与响应解析 4 个用例）
- 真机验收：图片灯箱预览与缩放、默认彩云小译翻译、首页算式即时计算、小工具视图与布局

### 已知限制

- 彩云小译内置测试 Token 由官方文档提供，不保证长期可用或无限额度；长期使用请注册并填写自己的 Token
- 百度翻译 / DeepL / 大模型（除 Ollama 本地）需要各自平台的 API Key；Google / MyMemory / 彩云在无网络或额度受限时会自动降级到下一个引擎
- 计算器为实数运算，不支持复数和多参数函数（如 `min/max`）

## [0.1.0] - 2026-12-18

首个可用版本：Tauri 2 + Vue 3 + TypeScript + Vite。

### 新增

- **主框架**
  - 全局快捷键呼出 / 收起（默认 `Alt+Q`，避开本机 uTools 占用的 `Alt+Space`；启动时按 `Alt+Q` → `Ctrl+Alt+Space` → `Alt+Space` → `Ctrl+Shift+Space` 依次探测，首页与设置页显示实际生效的快捷键）
  - 系统托盘：左键切换面板，右键菜单直达剪贴板 / 备忘录 / 翻译
  - 失焦自动隐藏（可在设置关闭）、单实例运行
  - 统一搜索框：实时匹配剪贴板历史与备忘录，并提供「翻译这段文字 / 在剪贴板中搜索 / 新建备忘录」三个直接动作，支持 `↑` `↓` `Enter` `Esc`
  - 设置弹窗：快捷键、失焦隐藏、剪贴板保留条数、翻译引擎与 API 配置
- **剪贴板插件**
  - 350ms 轮询监听文字 / 图片剪贴板并去重，启动时以当前剪贴板为基线
  - 关键词搜索、按全部 / 文本 / 图片 / 收藏筛选、一键复制回剪贴板、删除、清空
  - 收藏（置顶）条目不参与自动裁剪
  - **置顶到桌面**：把任意条目生成无边框便签悬浮窗（`pin-<id>`），支持拖动、缩放、切换总在最前、复制、关闭；位置 / 尺寸 / 置顶状态持久化，重启后恢复
- **备忘录插件**
  - 新建 / 编辑 / 删除 / 置顶、列表搜索
  - 输入 450ms 防抖自动保存，底部实时显示保存时间与字数
- **翻译插件**
  - 自动识别中 ⇄ 英翻译方向
  - 多引擎：Google（免 Key，默认首选）→ MyMemory（免 Key 兜底）→ DeepL API（Free / Pro）→ OpenAI 兼容大模型接口（Base URL / Model / API Key 可配）
  - 翻译历史（最多 30 条，去重）与一键复制译文
- **数据与工程**
  - 全部数据本地存储：`%APPDATA%\com.quicktoolbox.desktop\data.json` + `images\<id>.png`
  - 临时文件 + 原子重命名写入；`data.json` 损坏时自动回退默认数据
  - 图标全流程脚本化（`scripts/gen-icon.mjs` → `tauri icon`）
  - 完善文档：`README.md`、`docs/ARCHITECTURE.md`、`docs/DEV_GUIDE.md`、`docs/ROADMAP.md`、本文件

### 修复（开发期冒烟发现）

- 修复在同步 Tauri 命令内创建置顶便签窗导致主线程事件循环死锁（便签窗白屏）的问题：窗口相关命令改为 `async fn`，重启恢复改到独立线程延迟执行
- 便签窗改为通过窗口 label（`pin-<pinId>`）识别，不再依赖 URL 查询串
- 统一 `PinEntry` 的 `width` / `height` 为逻辑像素（`x` / `y` 仍为物理像素），`Resized` 事件按 `scale_factor` 换算后持久化
- 修复主面板以隐藏状态启动时首页统计不刷新：改为窗口聚焦与 `clipboard-changed` 事件触发刷新
- 默认快捷键从被 uTools 占用的 `Alt+Space` 改为 `Alt+Q` 并增加回退探测

### 验证

- `vue-tsc --noEmit` 0 错误；Vite 构建 JS 127.73 KB / CSS 19.13 KB
- `cargo check` 0 警告；`cargo test --lib` 7/7 通过
- 真机端到端验收通过：剪贴板记录（1.4s 内）、`Alt+Q` 呼出、统一搜索与翻译、便签窗全部操作、备忘录自动保存、设置保存、失焦隐藏
- 发布产物：`quick-toolbox.exe` 4.90 MB，NSIS 安装包 1.94 MB

### 已知限制

- 剪贴板采用 350ms 轮询而非 Win32 剪贴板 Hook；同一内容重复复制不会产生新条目
- 存储为单 JSON 文件（原子写），条目上限默认 500，可配置 20–5000
- 插件为静态注册，暂不支持动态插件市场
- 翻译依赖网络；Google / MyMemory 的可用性受网络与代理环境影响