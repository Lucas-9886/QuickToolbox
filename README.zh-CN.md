# QuickToolbox

**本地优先、AI 原生可扩展的桌面小工具框架。**

[English](README.md) | 简体中文

[![Version](https://img.shields.io/badge/version-0.9.0-6c8cff)](CHANGELOG.md)
[![Platform](https://img.shields.io/badge/platform-Windows%2010%2F11-0078D6)](#)
[![Tauri](https://img.shields.io/badge/Tauri-2.x-24C8DB)](https://tauri.app)
[![Vue](https://img.shields.io/badge/Vue-3.x-42b883)](https://vuejs.org)
[![TypeScript](https://img.shields.io/badge/TypeScript-5.x-3178C6)](https://www.typescriptlang.org)
[![License](https://img.shields.io/badge/license-MIT-green)](LICENSE)

<img src="docs/screenshots/home.png" alt="QuickToolbox 首页" width="880" />

QuickToolbox **首先是一个小工具框架，其次才是一个工具箱**。主框架统一提供桌面启动器所需的能力——呼出热键、托盘、低内存生命周期、统一搜索、设置、插件市场与 Aurora Glass 设计系统；每个工具都是一个独立插件，只需要在插件注册表登记一条清单。

内置的 11 个工具既是开箱即用的常用工具，也是插件开发的参考实现。新增一个工具只需要 **一个 Vue 视图 + 一条注册表配置**，可以直接把需求交给 AI 编码助手完成接入。

## 为什么是 QuickToolbox

- **框架式插件架构**：唯一的 `PLUGINS` 注册表驱动侧栏入口、首页卡片、插件市场、实时统计徽标与动态视图渲染。纯前端小工具 **0 行 Rust**；需要后端时加一个 Rust 模块与 `api.ts` 类型封装即可。
- **为 AI 接入而设计**：清晰的插件契约 + [docs/ADD_PLUGIN.md](docs/ADD_PLUGIN.md) 里的提示词模板，Claude Code、Codex、Cursor、Copilot 等本地 AI 编码工具都能安全地新增工具。
- **本地优先、隐私友好**：剪贴板、备忘录、翻译历史、设置全部保存在本机 `data.json`，无账号、无遥测；内置工具可离线使用，只有三项显式联网能力：翻译、汇率查询（自动缓存离线可复用）与可选的快传远程中转。快传默认为纯局域网直连；仅在你主动配置远程中转（`relay/` 中的单文件 Cloudflare Worker + R2 模板）时，才会用于手机移动网络场景。
- **足够轻、足够快**：Tauri 2 + 系统 WebView2，安装包约 2.4 MB（便携版约 6.2 MB）；主窗口按需创建、隐藏约 3 秒后释放界面，常驻内存约 15–30 MB。
- **键盘优先、不抢快捷键**：默认「双击 Ctrl」呼出，不占用系统全局热键，不与 uTools 等工具冲突；剪贴板、图片查看器与截屏都提供完整的键盘流程。
- **Aurora Glass 皮肤**：极光渐变、细颗粒噪点、双层高光玻璃卡片与统一设计令牌，主框架与所有插件共享一致质感。

## 内置工具

| 插件 | 分组 | 能力 |
| --- | --- | --- |
| **截屏** | 核心 | 原生本地截屏：冻结画面框选；悬停高亮真实窗口并显示标题/尺寸，单击选整窗；8 手柄缩放与移动；放大镜取色（HEX + 像素坐标）；矩形 / 椭圆 / 箭头 / 画笔 / 荧光笔 / 马赛克 / 文字 / 序号，8 色 + 自定义、三档粗细、撤销重做；`Enter` 复制（写入剪贴板历史）、`Ctrl+S` 另存 PNG、`Ctrl+P` 钉桌面（按截屏原显示尺寸 1:1 纯图放置，无画布）；整屏、3/5 秒延时、全局热键与托盘入口；冻结帧以快速 PNG 驻留内存（不落盘）；DOM 蒙版 / 选框 / 手柄 + 选区大小局部标注画布 + 按帧合并输入（拖动框选 144 fps） |
| **剪贴板** | 核心 | 自动记录文字 / 图片历史；键盘优先：`↑/↓` 选择、`Enter` 复制、`空格` 预览、`Ctrl+1~9` 快复制、`Ctrl+D` 收藏、`Del` 删除、`Ctrl+F` 搜索；标签计数、收藏置顶、图片真实尺寸；图片灯箱支持指针锚点缩放、边界约束平移 + 惯性、适应 ↔ 1:1、多图切换；可置顶为无边框桌面便签，**图片**置顶窗按原始显示尺寸 1:1 打开（无标题栏、无边框、无多余画布，控制条悬停才浮出），支持缩放/平移/整窗拖动/8 向拉伸并记住位置尺寸 |
| **备忘录** | 核心 | 新建 / 编辑 / 删除 / 置顶；450ms 防抖自动保存；本地搜索；数据持久化 |
| **翻译** | 核心 | 中 ⇄ 英自动识别；国内免费源优先：彩云小译 → Google → MyMemory 自动降级；可选百度翻译（免费额度）、DeepL、OpenAI 兼容大模型（内置智谱 GLM-4-Flash / 硅基流动 Qwen / DeepSeek / Ollama 预设）；翻译历史与一键复制 |
| **快传** | 局域网互联 | 手机与电脑同一 Wi-Fi 下**手机免安装**互传：内嵌 HTTP 服务 + 响应式手机网页；基于 mDNS 固定域名 `http://quicktoolbox.local:<端口>` 的**长期有效二维码 / 配对链接**（电脑重启、局域网 IP 变化都不变）与**固定 6 位配对码**（新设备需电脑确认），点击 **重置** 才会换新；配对一次后手机页自动保存会话，电脑重启 / 休眠时显示「重连中…」并**自动重连**恢复「已连接」；手机 → 电脑发链接/文字/图片/文件，电脑 → 手机发文字/链接/文件；原始二进制流式上传、单文件 50 MB、带进度；电脑端收件箱支持分类筛选、图片灯箱、复制进剪贴板历史、存备忘录、另存、置顶与清理；设备令牌仅存 SHA-256 哈希，配对失败每分钟限 8 次，文件名清洗防路径穿越；可选**远程中转**模式（手机移动网络 / 外网）：`relay/` 提供单文件 Cloudflare Worker + R2 中转站，24 小时二维码房间、流式上传、电脑端后台轮询、收件后立即删除中转站副本 |
| **汇率转换** | 工具 | 默认展示 **人民币 → 美元**；支持 32 种常用货币，可搜索切换基准与目标货币；三个免 Key 免费源自动回退（open.er-api.com → Frankfurter / 欧洲央行 → currency-api / jsDelivr）；一键互换、常用金额（1 – 100,000）、12 个热门货币表、正反向汇率与来源/更新时间；`Enter` 或按钮复制结果、复制汇率；最近 8 条换算记录；10 分钟内存缓存 + localStorage 离线兜底与手动刷新 |
| **计算器** | 工具 | 支持 `+ − × ÷ ^ ( ) %`、`pi`/`e`、`sqrt sin cos tan ln log abs round` 与隐式乘法；输入即出结果，首页搜索框直接算算式 |
| **时间戳** | 工具 | Unix 秒 / 毫秒 ↔ 本地时间双向换算，附 UTC、ISO 8601、星期与一键复制 |
| **编解码** | 工具 | Base64（UTF-8 安全，兼容 URL-safe 与缺省填充）与 URL 编解码，支持反向互换 |
| **JSON** | 工具 | 格式化（2/4 空格/Tab）、压缩、语法校验与错误行列定位，全部本地完成 |
| **密码生成** | 工具 | 长度 8–64，大小写/数字/符号可选、可排除易混淆字符；`crypto.getRandomValues` + 拒绝采样，实时强度与熵值 |

**主框架能力**：双击 Ctrl / 自定义热键呼出、系统托盘、失焦自动隐藏、开机自启、低内存模式、统一搜索框（剪贴板 / 备忘录匹配、算式即时计算、时间戳换算预览、一句话翻译 / 新建备忘录）、**插件市场**（点亮爱心把工具加入主菜单，首页卡片与左侧栏同步）。

## 界面预览

| 快传工作台（局域网） | 手机网页（局域网免安装） | 手机网页（远程中转） |
| --- | --- | --- |
| ![](docs/screenshots/quickshare.png) | ![](docs/screenshots/quickshare-mobile.png) | ![](docs/screenshots/quickshare-relay-mobile.png) |

| 剪贴板（键盘优先） | 图片灯箱 | 置顶图片窗（1:1 纯图） |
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

| 汇率转换（默认人民币 → 美元） |
| --- |
| ![](docs/screenshots/currency.png) |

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
新增一个插件「<工具名称>」（id: <kebab-case-id>），加入「实用小工具」分组。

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
| 置顶图片窗 | 按图片原屏幕显示尺寸 1:1 打开，只显示图片本身（无标题栏 / 边框 / 多余画布；文字便签仍保留标题栏）；悬停才浮出总在最前、复制、关闭、缩放条与 8 向缩放把手；滚轮定点缩放；放大后拖动平移，未放大时按住图片拖动整个窗口；双击适应 ↔ 1:1；`+/-/0/1` 键盘缩放；位置与尺寸自动记忆（超过主屏的图片等比缩到屏内） |
| 高级截屏 | 全局 `Ctrl+Alt+A`（可在设置录制或关闭），或托盘 / 工作台入口。悬停高亮窗口单击选整窗；拖动自由框选；移动看放大镜色值与坐标；标注工具 `V R E A P H M T N`；`Ctrl+Z` / `Ctrl+Shift+Z` 撤销重做；`Enter` 复制、`Ctrl+S` 另存 PNG、`Ctrl+P` 钉桌面；`Esc` / 右键取消；工作台提供整屏与 3 / 5 秒延时 |
| 快传 | 插件市场点亮 **快传** 的爱心 → 打开快传 → **开启局域网快传**。手机与电脑连同一 Wi-Fi：扫二维码直接配对；或打开显示的地址 / 已复制的配对链接，输入 6 位配对码后在电脑端点 **允许**。手机用移动网络 / 不在同一网络时，切到 **远程中转** 并按 `relay/README.md` 配置中转站地址 |
| 汇率转换 | 插件市场点亮 **汇率转换** 爱心 → 打开即默认 **人民币 → 美元**、金额 `1`；输入金额、互换货币、搜索切换 32 种货币、点击热门货币行设为目标，`Enter` 复制结果 |
| 数据位置 | 设置弹窗底部显示当前数据目录（Windows：`%APPDATA%\com.quicktoolbox.desktop\`，包含 `data.json` 与 `images/`）。快传文件默认保存在 `D:\QuickToolbox\QuickShare\files`（存在 `D:\QuickToolbox` 时，避免占用 C 盘），否则回退到 `%APPDATA%\com.quicktoolbox.desktop\quickshare\files`；可用环境变量 `QUICKTOOLBOX_QUICKSHARE_DIR` 覆盖 |

截屏默认保存到系统「图片」目录下的 `QuickToolbox\Screenshots`（文件名 `QuickShot_YYYYMMDD_HHMMSS.png`）；如果存在便携目录 `D:\QuickToolbox` 则优先保存到其 `Screenshots` 子目录，也可用环境变量 `QUICKTOOLBOX_SCREENSHOT_DIR` 指定目录，或在保存对话框中选择其它位置。

### 快传（局域网 + 可选远程中转，手机 ↔ 电脑互传）

快传为「手机上刷到好图 / 好文章，想马上发到电脑」这类场景设计：手机端不需要安装 App。默认的**局域网直连**模式不经过任何云端服务；当手机使用移动网络或不在同一网络时，可切换到可选的**远程中转**模式——内容临时存放在你自己部署的中转站，电脑收到后立即删除远端副本。

1. **开启**：在插件市场点亮「快传」爱心后打开，点击 **开启局域网快传**。后端会从 `17890` 起自动寻找可用端口并绑定 `0.0.0.0`，优先展示物理 Wi-Fi / 以太网的私有 IPv4 地址（自动隐藏 VMware 等虚拟网卡）。首次开启若弹出 Windows 防火墙提示，请勾选 **专用网络** 并允许。
2. **配对一次，长期保持**：手机相机扫**固定二维码**即可自动配对，或点 **复制固定配对链接** 把长期有效的链接发到手机；二维码 / 链接使用固定域名 `http://quicktoolbox.local:<端口>` 与持久配对密钥，**不再 2 分钟过期**，电脑重启或局域网 IP 变化都仍然有效。也可以打开该地址输入**固定 6 位配对码**，再在电脑端点击 **允许**。每台设备配对后获得独立的随机 64 位十六进制令牌，电脑端只保存 SHA-256 哈希；在设备列表点删除可立刻撤销该设备。点击 **重置** 可轮换二维码密钥与配对码（已配对设备保持连接）；若当前网络拦截 mDNS，会自动回退到局域网 IP 地址，功能不受影响。
   **家里那台手机想一直连着**：配对后把固定链接加入书签或「添加到主屏幕」。电脑重启、休眠或换 IP 时手机页不会退回配对页，而是保留会话并显示「重连中…」，电脑恢复后自动回到「已连接」（请求带 3.5 秒超时，避免假在线）；再次打开固定链接若会话仍有效会直接复用，不会重复新增设备记录。想最稳可在路由器为电脑 Wi-Fi MAC 绑定固定 IP（DHCP 静态分配），并在 Windows 防火墙允许 QuickToolbox 的专用网络访问（TCP + UDP，含 mDNS UDP 5353）。
3. **手机 → 电脑**：手机网页是内嵌在程序里的单文件响应式页面，无外部依赖。粘贴网页链接或文字（可选标题）、选择多张相册图片或任意文件（逐个上传并显示进度，单文件上限 50 MB）；链接自动识别，60 秒内重复内容自动去重；收到后电脑端会立刻刷新并弹出提示（主窗口隐藏时自动呼出快传页）。
4. **电脑端处理**：收件箱支持 全部 / 链接 / 文字 / 图片 / 文件 筛选、未读标记、全部已读、置顶与「清空已读」（置顶条目会保留）。点击链接 / 文字行即复制（同时进入剪贴板历史）；点击图片打开灯箱（滚轮指针缩放、放大后拖动平移、双击 100% / 200%、`+`/`-`/`0`、`Esc` 关闭）；文件可打开、另存或存入备忘录。
5. **电脑 → 手机**：在 **发送到手机** 输入文字或链接，或点击 **选择文件**。手机端「电脑发来」标签约 2.5 秒刷新一次：链接可在手机浏览器打开、文字可复制、图片内联预览、文件一键下载；清空发件箱会同时删除磁盘上的对应文件。
6. **注意事项（局域网模式）**：手机浏览器按固定域名来源（`http://quicktoolbox.local:端口`）把会话保存在 `localStorage`，可把固定地址「添加到主屏幕」持续使用；如果设备被移除或点击「重置」（或 17890 被占用导致端口变化），需要重新配对。限制：单文件 50 MB、文本 256 KB、收件箱 200 条、发件箱 50 条；局域网模式下手机与电脑必须在同一网络，数据不出内网。自动化场景下，配对后发给手机的设备令牌可用于 JSON API：`POST /api/v1/items`、`POST /api/v1/files?name=…`、`GET /api/v1/outbox`、`GET /api/v1/file/{id}`，请求头 `Authorization: Bearer <token>`。
7. **远程中转（手机移动网络 / 外网）**：按 [`relay/README.md`](relay/README.md) 部署 [`relay/cloudflare-worker.mjs`](relay/cloudflare-worker.mjs)（粘贴到 Cloudflare Dashboard，绑定 R2 变量 `BUCKET`，可选配置 Secret `RELAY_KEY`）。在快传左栏切到 **远程中转**，填中转站地址（及访问密钥）保存，电脑端会创建 24 小时有效的房间并生成二维码；手机任意网络扫码即可上传链接 / 文字 / 图片 / 文件。电脑端约每 1.2 秒轮询一次，收到后写入同一收件箱，并立即删除中转站的条目与 blob；点 **刷新二维码** 会创建新房间并删除旧房间，点 **停用** 或停止快传会立即删除远端房间。限制：单文件 50 MB、文本 256 KB、每房间 60 条、房间 24 小时过期。中转站是「存储转发」模型而非端到端加密：请部署在自己的 Cloudflare 账号或置于 HTTPS 反向代理之后，敏感内容优先用局域网直连。本地调试可运行 `node relay/dev-server.mjs --port 17999 --key my-secret`，然后在界面填 `http://127.0.0.1:17999` 与 `my-secret`。

### 汇率转换（默认人民币 → 美元）

在插件市场点亮 **汇率转换** 的爱心即可加入主菜单。打开后默认展示 **1 人民币 → 美元**，输入金额即时换算。汇率依次尝试三个免 API Key 的免费源（open.er-api.com → Frankfurter / 欧洲央行 → currency-api / jsDelivr）；32 种内置货币均被第一个和第三个源覆盖，回退源缺失的货币会在目标选择器中禁用。结果可通过按钮或 `Enter` 复制（同时记入「最近换算」），点击历史记录会恢复货币对与金额。汇率在后端内存缓存 10 分钟，并在浏览器 `localStorage` 保留最近一次结果用于离线兜底——断网时继续使用旧汇率并显示琥珀色「离线缓存」提示，可随时手动刷新。汇率仅供参考，实际以银行或支付机构成交价为准。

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
├─ relay/
│  ├─ cloudflare-worker.mjs  单文件 Cloudflare Worker + R2 中转站（内嵌手机上传页）
│  ├─ dev-server.mjs         本地 / 自托管 Node 调试服务器（内存 R2 模拟）
│  └─ README.md              中转站部署、协议与安全说明
├─ src/                      前端（Vue 3 + TypeScript）
│  ├─ App.vue                主面板外壳：侧栏、动态插件宿主、全局键盘、设置、Toast
│  ├─ core/                  types.ts · api.ts · actions.ts · imageViewer.ts · utils.ts · toast.ts
│  ├─ components/            Icon / icons · SettingsModal · PinView · ScreenshotOverlay · ScreenshotCountdown
│  ├─ plugins/
│  │  ├─ registry.ts         唯一插件清单（元数据 + view + stat），自动推导 ToolPluginId
│  │  ├─ clipboard/          剪贴板（列表、文本全文预览、图片灯箱）
│  │  ├─ screenshot/         截屏工作台
│  │  ├─ quickshare/         快传工作台（QuickShareView.vue）
│  │  ├─ notes/ · translator/
│  │  ├─ currency/          汇率转换（CurrencyView.vue + currencies.ts，默认 CNY→USD）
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
      ├─ quickshare/
      │  ├─ mod.rs           配对服务、Tauri 命令、存储辅助、qtfile 协议
      │  ├─ relay.rs         远程中转客户端、后台轮询、下载与清理
      │  ├─ server.rs        内嵌 axum 0.8 局域网 HTTP API、流式上传与文件下载
      │  └─ mobile.html      单文件响应式手机网页（编译进二进制）
      ├─ notes.rs            备忘录 CRUD
      ├─ currency.rs         汇率查询：三源回退、内存缓存、旧缓存兜底与单测
      └─ translate.rs        多引擎翻译、语种检测、历史与单测
```

详细设计见 **[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)**，维护者手册见 **[docs/DEV_GUIDE.md](docs/DEV_GUIDE.md)**。

## 隐私与本地优先

- **不联网也能用**：剪贴板、备忘录、截屏、计算器、时间戳、编解码、JSON、密码生成、快传局域网直连全部无需互联网。汇率转换在离线时仍可用最近缓存的汇率，仅在打开 / 刷新时请求最新汇率。远程中转只会访问你主动配置的中转站地址；局域网直连只在你开启时监听局域网。
- **两项内置外部联网请求，均由用户显式触发**：点击翻译时才把输入文本发送给设置中选择的翻译服务（彩云小译 / Google / MyMemory / 百度 / DeepL / 自定义大模型端点）；打开或刷新汇率时才向 open.er-api.com / Frankfurter / jsDelivr 请求公开汇率表（不发送金额或个人信息，URL 里只含 3 位基准货币代码）。API Key 只保存在本机 `data.json`。
- **无账号、无遥测、无自动更新回传**：项目不收集任何使用数据。
- **快传局域网数据不出内网**：内嵌 HTTP 服务监听私有端口，供同一 Wi-Fi 下的手机访问，不上传互联网、不经过第三方服务器。除配对接口外，所有 API 都要求设备令牌（`Authorization: Bearer …`）；固定配对二维码 / 链接与 6 位配对码长期有效，直到你在界面点击 **重置**（配对链接相当于钥匙，请只在家庭网络内使用，泄露时及时重置；配对码模式新设备仍需电脑确认，配对失败每分钟限 8 次）；文件名统一清洗，HTTP 响应不返回本机路径。
- **远程中转可自托管且短生命周期**：启用后手机只会访问你配置的中转站；中转站只保存上传 / 管理 token 的 SHA-256 哈希，电脑收到每条内容后立即删除远端条目与 blob，停止快传会删除远端房间；访问密钥只保存在本机 `data.json`，不回传给前端。中转站是存储转发模型，不是端到端加密——敏感内容请优先使用局域网直连。
- **数据可带走**：用户数据在 `%APPDATA%\com.quicktoolbox.desktop\` 下的 `data.json` 与 `images/`；快传文件在工作区存在的默认位于 `D:\QuickToolbox\QuickShare\files`，否则在应用数据目录下。备份或删除对应目录即可迁移 / 重置。

## 质量保障

- `.\scripts\check.ps1`：`vue-tsc --noEmit` → `vite build` → `cargo test --lib`，全部通过才返回 0。
- TypeScript `strict` / `noUnusedLocals` / `noUnusedParameters` 全量开启。
- Rust 单元测试 27 个用例：存储往返、剪贴板去重与裁剪、置顶图片 1:1 尺寸换算（HiDPI 与超屏约束）、默认收藏、主菜单收藏清洗（保留任意已注册新插件 id）、启动来源识别（`--autostart` 与手动启动）、翻译历史、彩云 / 百度解析与签名、语种检测、损坏文件回退，快传的文件名清洗 / MIME 识别 / 链接分类 / 列表裁剪 / 令牌哈希 / 中转站地址规范化，以及汇率代码校验与三个汇率源的响应解析等。
- v0.9.0 快传常连能力已完成端到端验证（**36/36 项**）：mDNS 广播 `http://quicktoolbox.local:<端口>` 且从 WLAN 接口发 mDNS 查询可解析到电脑局域网 IP；状态中固定域名作为主地址、局域网 IP 作为备用；持久 64 位 hex 配对密钥写入 `data.json`，固定链接可重复配对、错误密钥 401、固定配对码可发起请求并由电脑允许后拿到设备令牌；`pairExpiresAt=0`；无头 Chrome 390×844 直接打开 `http://quicktoolbox.local:17890/#pair=…` 自动配对，重新打开同一固定链接复用会话且不重复新增设备；真实结束电脑端应用进程后手机页保持主界面并显示「重连中…」，重新启动应用后快传在同一端口 / 固定地址自动恢复、固定配对链接与配对码不变，手机自动回到「已连接」且会话令牌不变、未重复配对，并能继续发送文字到电脑；点击「重置」后旧链接 401、已配对手机仍可用、新链接可正常配对；主界面与手机页均无 JS 异常。
- v0.8.2 修复了手动双击启动应用时窗口不弹出、只留在托盘的问题：手动启动（无参数）现在会在 `setup` 末尾直接弹出主面板；开机自启通过 `--autostart` 参数仍保持零窗口静默驻留托盘，已开启自启的旧版注册表 Run 值会在启动时自动迁移为带参数的新格式。
- v0.8.1 修复了插件市场「新插件（汇率转换）无法加入主菜单」的 Bug：`update_settings` 里硬编码的 `KNOWN_PLUGINS` 白名单漏掉了 `currency`，导致爱心收藏被后端静默丢弃。现已移除后端白名单，仅做去空白 / 去空 / 去重 / 保序，插件合法性完全由前端 `PLUGINS` 注册表决定；端到端验证「点亮爱心 → 后端 `get_settings().favoritePlugins` 持久化 → 左侧栏与首页出现 → 页面重载后仍保留 → 可再次移出」。
- v0.8.0 汇率转换插件已通过 WebView2 远程调试完成端到端验证（19/19 项）：从插件市场点亮爱心并打开，默认 **人民币 → 美元**、金额 `1`；实时汇率与后端命令一致，显示正反向汇率、来源、更新时间与 12 个热门货币且无布局溢出；输入 `100` 与快捷金额 `1,000` 换算正确；互换 USD → CNY 再换回；目标选择器搜索「日元」→ JPY、基准选择器搜索「欧元」→ EUR 并实际拉取 EUR 基准汇率；点击热门货币行切换目标；复制结果写入最近换算、点击历史恢复货币对与金额；手动刷新成功；localStorage 缓存与历史持久化；零 JS 异常。32 种货币均被 open.er-api 与 currency-api 覆盖（Frankfurter 回退覆盖 25/32 并禁用缺失货币）。
- v0.7.0 已在 3840×2160 @ 200% 的 Windows 真机上验证：截屏拖动框选由 30.9–36.6 fps 提升到 **144 fps**（p95 7.0 ms、0 帧 >20 ms），标注绘制同样 144 fps；27 项覆盖层回归全部通过（DOM 蒙版、8 手柄、移动 / 缩放、局部标注画布、撤销、文字、置顶导出像素采样、复制入历史、零 JS 异常）。远程中转在本地 Node 中转站 + 内存 R2 模拟上 31/31 项通过（链接 / 文字 / 2.3 MB 图片上传到电脑收件箱、下载逐字节一致、远端条目与 blob 删除、额外轮询无重复、界面二维码 / 配置 / 刷新换房 / 停用、换房后轮询继续服务新房间、错误密钥提示与清除密钥）；无头 Chrome 390×844 验证手机上传页 8/8 项通过（状态有效、无横向溢出、链接发送、文件上传进度与「已送达」、无 JS 异常）。
- v0.6.1 已在 3840×2160 @ 200% 的 Windows 真机上验证：截屏覆盖层打开耗时下降约 45%（冷启 653→362 ms，热启 447→249 ms）；截屏置顶与剪贴板图片置顶均以 500×300 逻辑窗（1000×600 物理像素）1:1 铺满显示、无标题栏、控件悬停才出现；标注撤销重做、放大镜与复制入历史均通过且无控制台报错。
- v0.6.0 快传已完成 PC 端 + 无头 Chromium 模拟手机的全链路验证：二维码一次性配对与自动配对、配对码 + 电脑确认、链接 / 文字发送与去重、1.5 MB 流式上传、发件箱内联图片与下载、图片灯箱缩放、复制进剪贴板历史、存入备忘录、设备撤销、清空发件箱删文件、配对失败限流、50 MB 限制、路径穿越拒绝、应用重启后自动恢复服务等。
- 数据写入「临时文件 + 原子重命名」；损坏的 `data.json` 自动回退默认值而不是崩溃。
- 已在 3840×2160 @ 200% 的真实 Windows 环境完成全链路回归与截图验收（详见 `CHANGELOG.md`）。

## 路线图与变更

- **v0.9.0（当前）**：快传常连——mDNS 固定域名 `quicktoolbox.local`、长期有效的固定二维码 / 配对链接与固定 6 位配对码（可手动重置）、手机页 3.5 秒请求超时 + 「重连中…」状态 + 电脑重启 / 换 IP 后自动恢复连接、固定链接复用会话不重复新增设备。
- **v0.8.2**：手动双击启动应用直接弹出主窗口；开机自启（`--autostart`）仍静默驻留托盘，旧版自启注册表自动迁移。
- **v0.8.1**：修复新注册插件（汇率转换）无法加入主菜单——移除后端静默丢弃 `currency` 的白名单，插件合法性统一由前端注册表决定。
- **v0.8.0**：汇率转换插件——默认人民币 → 美元，32 种常用货币可搜索切换，三个免 Key 免费源自动回退，10 分钟内存缓存 + localStorage 离线兜底，支持互换、快捷金额、热门货币表、复制结果与换算历史；工具分组更名为「实用小工具」。
- **v0.7.0**：丝滑截屏——用 DOM 蒙版 / 选框 / 手柄 + 选区大小的局部标注画布取代整屏交互 canvas（拖动框选 31→144 fps）；快传远程中转——可自托管的单文件 Cloudflare Worker + R2 中转站与手机上传页，支持移动网络发送、电脑后台轮询、流式下载逐字节校验与收件后立即删除远端副本。
- **v0.6.1**：置顶图片窗 1:1 纯图模式（截屏 / 剪贴板图片，悬停浮出控制条），以及截屏性能优化（内存快速 PNG 缓存、跳过冗余解码、覆盖层输入按帧合并）。
- **v0.6.0**：快传——局域网手机 ↔ 电脑轻量互传：内嵌 HTTP 服务、手机免安装网页、一次性二维码配对、6 位配对码电脑确认、50 MB 流式上传、带灯箱与备忘录/剪贴板联动的电脑收件箱、电脑到手机发件箱。
- 后续：动态插件生态、数据备份与迁移、更多基础工具（详见 [docs/ROADMAP.md](docs/ROADMAP.md)）。
- 历史版本见 [CHANGELOG.md](CHANGELOG.md)。

## 参与贡献

欢迎提交 Issue 和 PR！请先阅读 [CONTRIBUTING.md](CONTRIBUTING.md)；新增工具请按 [docs/ADD_PLUGIN.md](docs/ADD_PLUGIN.md) 操作，可以直接让 AI 编码助手完成接入。

## 致谢

灵感来自 uTools、Ditto、CopyQ、EcoPaste 等优秀的效率工具，快传的局域网分享流程参考了 LocalSend 与 Snapdrop / PairDrop，远程中转的「存储转发」模型参考了 croc 以及 Cloudflare Workers + R2 示例；本项目与它们没有隶属关系。使用 [Tauri](https://tauri.app)、[Vue](https://vuejs.org)、[Vite](https://vite.dev) 构建。

## 许可证

[MIT](LICENSE) © 2026 QuickToolbox Contributors