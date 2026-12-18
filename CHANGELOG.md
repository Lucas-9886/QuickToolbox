# Changelog

本文件记录 QuickToolbox 每个版本的变更。版本号遵循 [SemVer](https://semver.org/lang/zh-CN/)：`主版本.次版本.修订号`。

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