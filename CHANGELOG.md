# Changelog

本文件记录 QuickToolbox 每个版本的变更。版本号遵循 [SemVer](https://semver.org/lang/zh-CN/)：`主版本.次版本.修订号`。

## [0.9.0] - 2026-12-27

「快传常连」版本：解决电脑重启或过一段时间后手机快传断连、需要反复扫码配对的问题，让长期放在家里的手机保持稳定连接。

### 修复 · 手机断连的三个根因

- **局域网 IP 变化导致会话失效**：电脑 Wi-Fi 走 DHCP（例如当前 `192.168.2.38`），路由器重启 / 租约变化后 IP 可能改变；手机收藏的旧 IP 地址打不开，且手机浏览器 `localStorage` 按 origin 隔离，新 IP 等于重新配对。
- **二维码 / 配对码 120 秒轮换**：旧二维码、旧配对链接与 6 位配对码很快作废，无法收藏长期入口。
- **手机页缺少真正的断线重连**：网络错误时只跳回配对页或静默吞错，`fetch` 无超时，电脑关机时页面可能长时间假装「已连接」。

### 新增 · 固定域名 + 固定配对凭证

- **mDNS 固定域名 `quicktoolbox.local`**：新增 `mdns-sd 0.23.1` 依赖，局域网快传启动后广播 `_quicktoolbox._tcp.local.` 与 `quicktoolbox.local` A 记录（`enable_addr_auto`，随网卡地址变化自动更新），手机使用固定地址 `http://quicktoolbox.local:<端口>`。电脑重启 / DHCP 换 IP 后域名自动指向新 IP，手机 origin 与会话保持不变；iOS 与 Android（2021-11 后 DNS Resolver 更新）原生支持 `.local`，局域网 IP 仍作为「IP 备用」与回退地址保留。
- **固定二维码与固定配对链接**：`QuickshareData` 新增 `pairSecret`（64 位 hex）与 `pairCode`（固定 6 位），首次生成后持久化到 `data.json`；二维码与 `pairUrl = http://quicktoolbox.local:<端口>/#pair=<pairSecret>` 长期有效、可重复使用，不再 120 秒过期（`pairExpiresAt = 0`）。`mode:"qr"` 改为常量时间校验持久密钥，`mode:"code"` 仍要求电脑端点击「允许」。
- **手动「重置」**：新增命令 `quickshare_reset_pair` 与界面配对码行右侧「重置」按钮（带确认提示），即时轮换 `pairSecret` 与 `pairCode` 并清空待确认请求；旧二维码 / 链接 / 配对码立即 401，但已配对设备的独立令牌保持不变、不会掉线。
- **状态与界面**：`ShareStatus` 新增 `stableUrl`；`primaryUrl` 优先使用固定域名（mDNS 不可用时自动回退首个 IP），`urls` 保留 IP 列表。PC 端配对卡改为「固定二维码 · 长期有效 · 重启或换 IP 免重扫」、地址栏显示 `quicktoolbox.local:17890`、IP 备用芯片可点击复制、提示路由器绑定固定 IP；顶栏与复制按钮均使用固定地址。移除 120 秒倒计时进度条与到点刷新逻辑。

### 新增 · 手机页自动重连

- `mobile.html` 会话令牌（`localStorage['qt_share_session_v1']`）在固定域名 origin 下长期保留；仅收到 401 才清除会话回到配对页。
- `api()` 增加 3.5 秒 `AbortController` 超时；网络错误 / 超时只把顶部状态切为琥珀色「重连中…」并显示「电脑暂时离线，正在自动重连…」，保持主界面、输入内容与发送页，不退回配对页。
- 轮询（2.5 秒，避免重叠请求）与 `visibilitychange` / `online` / `pageshow` 事件自动重试，任意成功请求立即恢复「已连接」；后端重启后无需刷新或重新配对。
- 打开固定配对链接时若已有有效会话，先 `ping` 复用现有设备令牌，不重复新增设备记录；会话失效时才用固定密钥重新配对。全流程手机会话与电脑端操作无缝衔接。

### 测试与验证

- `.\scripts\check.ps1` 通过：`vue-tsc --noEmit` 0 错误、Vite 构建通过、`cargo test --lib` **27/27**（`quickshare` 测试新增 `stable_url_for` 断言）。
- 真机 + 无头 Chrome 端到端测试 **36/36** 通过：mDNS 查询 `quicktoolbox.local` 从 WLAN 接口返回电脑局域网 IP；固定二维码 / 链接重复配对成功、错误密钥 401、固定配对码经电脑允许后发放令牌；无头 Chrome 390×844 直接打开 `http://quicktoolbox.local:17890/#pair=…` 自动配对并写入会话；重开同一固定链接复用会话且不新增设备；**真实结束电脑端应用进程**后手机页保持主界面并进入「重连中…」，**重新启动应用**后快传恢复在相同端口与固定地址、配对链接与配对码不变，手机自动回到「已连接」且令牌不变、成功继续发送文字；重置配对凭证后旧链接 401、已配对手机仍可用、新链接可配对；主界面与手机页零 JS 异常。
- 文档：README / README.zh-CN、ARCHITECTURE、DEV_GUIDE、ROADMAP 同步更新。

## [0.8.2] - 2026-12-25

「启动弹出窗口」修复版本：修复手动双击启动应用时主窗口不弹出、直接隐藏到系统托盘小图标的问题。

### 修复

- **根因**：应用为实现低内存启动，在 `setup` 中从不创建窗口，只有单实例回调（第二次启动）或快捷键 / 托盘才调用 `show_main`；而手动双击可执行文件属于「第一次启动」，`tauri-plugin-single-instance` 的回调不会在首实例触发，因此窗口永远不会弹出，只留下托盘图标。
- **修复**：
  - 开机自启注册参数改为 `--autostart`（`tauri_plugin_autostart::init(..., Some(vec!["--autostart"]))`），在 `setup` 末尾通过 `launched_by_autostart(std::env::args())` 区分启动来源：**手动双击启动直接 `show_main()` 弹出主窗口**；**开机自启（带 `--autostart`）仍静默驻留托盘，不创建 WebView，保持零窗口低内存启动**。
  - 兼容旧版注册表：当 `settings.autoStart = true` 时启动后自动重写 `HKCU\...\Run\QuickToolbox` 为带 `--autostart` 的新命令行，避免升级后开机登录时误弹窗口。
  - 保留既有行为：窗口隐藏约 3.2 秒后释放 WebView 内存；应用已在托盘时再次双击仍通过单实例回调弹出主面板。
- **测试**：新增 `launched_by_autostart` 参数判定单测 2 个（共 27 个 Rust 单测）；真机验证「无参数启动 → 主窗口可见且 WebView 正常」「`--autostart` 启动 → 仅托盘、无 WebView 进程」「托盘静默状态下再次双击 → 弹出主窗口」「注册表值已迁移为带 `--autostart`」。

## [0.8.1] - 2026-12-25

「主菜单收藏」修复版本：修复 **汇率转换** 等新插件无法加入主菜单的问题。

### 修复

- **根因**：`update_settings` 在保存设置时用硬编码的 `KNOWN_PLUGINS` 白名单过滤 `favoritePlugins`，该列表漏掉了 v0.8.0 新增的 `currency`。插件市场点亮「汇率转换」爱心后虽先乐观显示为已收藏，但后端返回的 `favoritePlugins` 已把它静默丢弃，界面随即弹回「未加入主菜单」，左侧栏与首页也不会出现该工具。
- **修复**：移除后端硬编码插件白名单，新增 `store::sanitize_favorite_plugins` 只做去首尾空白、丢弃空 id、去重并保持顺序；插件合法性与展示统一由前端 `src/plugins/registry.ts` 的 `PLUGINS` 注册表单一决定。今后新增插件只需改前端注册表，不再需要同步维护 Rust 白名单。
- **防回归测试**：Rust 新增 `favorite_plugins_preserve_any_registered_plugin_id` 单测，验证 `currency` / `clipboard` / 未来插件 id 均会保留、空白与重复项会被清洗；端到端测试补齐「点亮爱心 → 后端设置持久化 → 左侧栏与首页出现 → 页面重载后仍保留 → 再次点击可移出」完整链路。
- 文档同步：`ARCHITECTURE`、`DEV_GUIDE` 更新收藏校验说明与踩坑记录。

## [0.8.0] - 2026-12-25

「汇率转换」版本：新增实用小工具插件 **汇率转换（Currency）**，默认展示 **人民币 → 美元**，支持 32 种常用货币、实时多源汇率、一键互换、常用金额、热门货币表与最近换算历史。

### 新增 · 汇率转换插件

- **后端多源汇率模块（`src-tauri/src/currency.rs`）**
  - 新命令 `currency_rates(base, force?)`：校验 3 位货币代码（去空白、转大写，仅 ASCII 字母），返回 `CurrencyRates { base, rates, updatedAt, fetchedAt, provider, cached, stale }`。
  - **三个免 API Key 免费源自动回退**：`open.er-api.com` → `api.frankfurter.app`（欧洲央行日更）→ `currency-api`（jsDelivr CDN）。32 种内置货币均被 `open.er-api.com` 与 `currency-api` 覆盖；Frankfurter 覆盖 25/32，缺失货币在前端目标选择器中自动禁用。
  - 结果按基准货币在内存缓存 **10 分钟**（`force=true` 强制刷新）；所有源失败但内存存在旧缓存时返回旧缓存并标记 `stale=true`，不会因断网直接报错。
  - 清洗响应：过滤非 3 位字母代码、非正数 / 非有限值汇率，并保证基准货币自身汇率为 `1`；网络请求 5s 连接超时 / 10s 总超时。
  - 新增 5 个纯函数单元测试：货币代码校验、三个源的成功 / 失败 / 基准不一致 / 非法值解析、空汇率拒绝。
- **PC 端插件界面（`src/plugins/currency/CurrencyView.vue` + `currencies.ts`）**
  - 默认状态：`CNY → USD`、金额 `1`，打开即自动聚焦金额输入框并请求实时汇率；大号等宽数字展示结果与货币单位。
  - 32 种货币元数据（中文名、英文名、符号、稳定配色徽章）；自绘可搜索选择器：支持代码 / 中英文名 / 符号过滤，目标选择器实时预览 `1 基准货币 = ?` 汇率并禁用同币种与回退源缺失货币，`Esc` 或点击遮罩关闭。
  - 一键互换（带 180° 悬停反馈）、常用金额快捷条（1 / 100 / 1,000 / 10,000 / 100,000）、12 个热门货币双列列表（点击设为兑换目标，高亮当前目标）。
  - 汇率状态条：直接汇率 + 反向汇率 + 来源徽章（ExchangeRate-API / Frankfurter · ECB / Currency-API）+ 更新时间 + 绿色 / 脉冲 / 琥珀（离线缓存）/ 红色状态点；支持复制当前汇率与手动刷新；数据源不支持当前目标货币时显示明确提示。
  - `Enter` 或「复制结果」复制纯数字结果并计入「最近换算」（最多 8 条，本地 `localStorage` 持久化，点击记录恢复货币对与金额，可一键清空）；金额输入自动清洗千分位 / 非法字符、最多 4 位小数。
  - 离线兜底：前端 `localStorage` 缓存最近 8 个基准货币汇率表（10 分钟内直接复用，过期先展示随后后台刷新）；刷新失败时保留旧汇率并显示「离线缓存」提示与告警；金额输入永远本地计算，不发送到任何服务器。
  - 响应式 Aurora Glass 样式：极光玻璃主卡、玻璃拟态选择器浮层、结果薄荷绿高亮；920×620 窗口内无滚动溢出，窄屏自动纵向堆叠。
- **框架与体验**
  - 插件注册表新增 `currency` 项（图标新增 `currency` 圆环 ¥ 符号）；`GROUP_META.tool.title` 从「离线小工具」更名为「实用小工具」，描述注明部分工具（汇率换算）需要联网。
  - `api.ts` 新增 `currencyRates(base, force?)`；`types.ts` 新增 `CurrencyRates`；`lib.rs` 注册 `currency` 模块与 `currency_rates` 命令。
  - 新增脱敏演示截图 `docs/screenshots/currency.png`。

### 测试与验证

- `.\scripts\check.ps1` 通过（`vue-tsc --noEmit`、Vite 构建、`cargo test --lib` **24/24**，新增 5 个汇率单元测试）。
- WebView2 端到端验证 **19/19** 通过：从插件市场点亮「汇率转换」爱心并打开；默认 `CNY → USD`、金额 `1`，结果与后端 `currency_rates` 一致；汇率条包含正反向汇率、来源与更新时间；12 个热门货币渲染且无布局溢出；输入 `100` 与快捷金额 `1,000` 换算正确；互换至 `USD → CNY` 再换回；目标选择器搜索「日元」→ `JPY`、基准选择器搜索「欧元」→ `EUR` 并实际拉取 EUR 基准汇率；点击热门货币行切换目标；复制结果写入最近换算并格式化千分位，点击历史恢复货币对与金额；手动刷新成功；localStorage 缓存与历史持久化；全程零 JS 异常。
- 覆盖度核对：32 种货币在 `open.er-api.com` 与 `currency-api` 均无缺失（缺失 0），`Frankfurter` 缺失 `CNY / TWD / RUB / AED / MOP / VND / SAR` 时由目标选择器禁用。
- 文档：README / README.zh-CN、ARCHITECTURE、DEV_GUIDE、ROADMAP 同步更新。

## [0.7.0] - 2026-12-20

「丝滑截屏 + 远程快传」版本：定位并根治了截屏框选卡顿（拖动选区 31→144 fps，与空闲一致）；同时为快传新增 **远程中转模式**，手机在移动网络 / 外网也能通过自建中转站（Cloudflare Worker + R2 单文件模板，或本地 Node 调试服务器）把链接、文字、图片与文件发到电脑。

### 性能 · 截屏框选卡顿定位与重构

- **根因定位**：v0.6.1 虽已把输入合并到 rAF，但覆盖层仍只有一块覆盖整屏的透明交互 canvas——每次 `pointermove` 拖动选区都要 `clearRect(3840×2160)`、绘制四块暗化 `fillRect`、选区边框、8 个手柄、悬停窗口高亮，并重新合成整块 4K 透明图层。CDP 真机实测空闲 rAF 140.7 fps，拖动时仅 30.9–36.6 fps（p50 27.8–34.7 ms），而 JS 回调耗时 p95 仅 0.1 ms——瓶颈在整屏透明 canvas 的每帧重绘与 GPU 合成，不在命中测试或放大镜算法。
- **分层重构（`ScreenshotOverlay.vue` + `screenshot.css`）**：
  - 全屏静态 base canvas 只负责冻结截屏图；不再参与交互重绘。
  - 悬停窗口高亮改为 DOM `.shot-hover-win`；选区外暗化改为四块独立 DOM 蒙版 `.shot-mask`；选区边框与 8 向缩放手柄改为 DOM `.shot-selection-box` + `.shot-handle`。
  - 新增全屏透明事件层 `.shot-event-layer`，统一承载指针事件、指针捕获与光标样式（手柄仍按几何命中，DOM 手柄只是视觉层）。
  - 标注画布改为**只覆盖当前选区**的 `.shot-anno-canvas`：物理像素尺寸 = 选区物理尺寸，CSS 尺寸 = 选区 CSS 尺寸；按需分配，空选区 / 无标注时缩为 1×1 并 `display:none`；绘制时 `ctx.translate(-s.x, -s.y)`，画布边界天然完成裁剪；只有画笔 / 矩形 / 文字等标注才 rAF 重绘局部画布。
  - 放大镜、尺寸标签、悬停标签改用 `translate3d` + `will-change: transform`，避免每帧触发布局。
- **实测对比（3840×2160 @ 200%）**：拖动框选从 30.9–36.6 fps 提升到 **144 fps**（p50 6.9 ms、p95 7.0 ms、max 7.1 ms、0 帧 >20 ms，与空闲 139.6 fps 一致）；绘制矩形标注同样 144 fps（p95 7.1 ms）；覆盖层 DOM 蒙版 / 选区框 / 8 手柄 / 尺寸标签尺寸均正确。
- **端到端回归（27/27 通过）**：base canvas 与覆盖层视口×DPR 一致；空标注时局部画布隐藏；拖拽框选 500×300 CSS（1000×600 px）、4 蒙版 + 8 手柄 + 工具栏 + 放大镜 HEX/坐标；矩形标注局部画布 1000×600、撤销后隐藏并恢复手柄；选择工具移动选区 +50/+50、右下角手柄拉伸到 550×350；文字输入提交；置顶导出 1100×700 PNG 且标注落点正确（像素采样 `#ff5d6c`）；Ctrl+C 复制新增 640×440 图片进剪贴板历史；全程零 JS 异常。

### 新增 · 快传远程中转（QuickShare Relay）

- **传输层可扩展**：保留默认的「局域网直连」模式，新增「远程中转」第二传输模式（同一左栏卡片顶部分段切换），用于手机使用移动网络 / 不在同一 Wi-Fi 的场景；局域网模式继续完全离线、不经过任何服务器。
- **中转站（`relay/`）**
  - `relay/cloudflare-worker.mjs`：单文件 Cloudflare Worker（ES Module，可直接粘贴到 Dashboard，无需 Wrangler），绑定 R2 变量 `BUCKET`，可选 Secret `RELAY_KEY`；内嵌响应式手机上传页（`GET /r/{roomId}`，Aurora Glass 风格、零外部资源，自动识别链接、支持多文件 / 图片 XHR 进度条与本次发送记录）；`scheduled` 回调清理过期房间。
  - `relay/dev-server.mjs`：Node 24 本地 / 自托管调试服务器（`MemoryBucket` + `createRelayServer` + CLI），与 Worker 同一套 API，便于无 Cloudflare 账号时本地端到端验证。
  - `relay/README.md`：Cloudflare Dashboard 部署步骤（R2、绑定 `BUCKET`、`RELAY_KEY`、Cron、自定义域名）、本地调试、协议与安全模型说明。
  - 协议：`POST /api/v1/rooms` 创建房间（返回 `roomId / uploadToken / adminToken / expiresAt`，默认 TTL 24h、最大 48h）；手机上传 `POST .../items`（≤256 KB 链接/文字）与 `POST .../files?name=&kind=`（流式写入 R2，≤50 MB）；电脑轮询 `GET .../items`、`GET .../items/{id}/blob`、`DELETE` 条目与房间；中转站只保存 token 的 SHA-256 哈希，上传凭证与管理凭证分离，每房间最多 60 条，错误统一 `{error:{code,message}}`（过期 `410`、不存在 `404`、凭证错误 `401`）。
- **QuickToolbox 客户端（`src-tauri/src/quickshare/relay.rs` + `mod.rs` + `store.rs`）**
  - `quickshare_set_relay`（校验并规范化 http/https 地址，可保存 / 清除访问密钥；密钥只落本机 `data.json`，不回传前端）、`quickshare_create_relay_room`（创建房间、拼装 `shareUrl = {url}/r/{roomId}#{uploadToken}`、生成二维码 SVG、替换旧房间并异步删除旧房间）、`quickshare_drop_relay_room`（立即停用并删除远端房间）。
  - 快传服务启动时为当前 `generation` 派生常驻轮询任务（约 1.2 s/轮，空闲 1.5 s）；文本/链接复用 `build_text_item` + 60 秒去重写入收件箱；文件/图片以 `.part` 流式下载、校验大小后重命名落盘再入收件箱；每条收件成功后立即删除远端条目与 blob；`410 / 404 / 401` 自动移除本地房间并写入可读错误，临时网络错误下轮重试；停止服务 / 刷新房间 / 关闭快传都会清理远端房间。
  - `ShareStatus` 新增 `relayUrl / relayKeySet / relayRoom / relayError`；`QuickshareData` 新增带默认值的 `relayUrl / relayKey`，兼容旧 `data.json`。
- **PC 端界面（`QuickShareView.vue`）**：模式切换页签、远程二维码与剩余有效期、中转站域名行、复制远程链接、刷新二维码 / 停用、可折叠的中转站配置（地址 + 密码框 + 清除密钥）、错误提示与首次配置引导；新增 `types.ts / api.ts` 类型与命令封装。
- **端到端验证**：
  - PC 端 + 本地 Node 中转站 + 内存 R2（31/31 通过）：配置校验与规范化、房间创建与 24h TTL、手机页 200、链接/文字/图片上传、错误上传凭证 401、电脑端轮询收件（链接 / 文字 / 2.3 MB 中文名 PNG）、下载文件与上传字节逐字节一致且带 PNG 签名、远端条目与 blob 全部删除仅留 `room.json`、额外轮询周期无重复收件、PC 端远程页签 UI 与二维码匹配、UI 刷新二维码换房后旧房间删除且轮询任务继续服务新房间（新房间上传可正常收件并清理）、UI 停用按钮删除远端房间、错误访问密钥展示可读错误、清除密钥。
  - 无头 Chrome 手机端（390×844，8/8 通过）：真实加载中转手机页、状态显示「有效 · 剩 23 小时」、无横向溢出；输入链接点击发送出现在本次已发送；通过 `DOM.setFileInputFiles` 上传 `calculator.png` 显示进度并「已送达」；服务端确认收到 link + image 条目与 blob；无 JS 异常 / 控制台错误。新增脱敏演示图 `docs/screenshots/quickshare-relay-mobile.png`。

### 测试与验证

- `.\scripts\check.ps1` 通过（`vue-tsc --noEmit`、Vite 构建、`cargo test --lib` 19/19，新增 `quickshare::relay::tests::relay_url_normalization`）。
- 文档：README / README.zh-CN、ARCHITECTURE、DEV_GUIDE、ROADMAP、`relay/README.md` 同步更新。

## [0.6.1] - 2026-12-20

「截屏与置顶体验」修复版本：置顶图片窗改为 **1:1 纯图模式**（截了多大就多大，只显示图片本身）；同时定位并优化了截屏打开与交互卡顿，覆盖层出现速度提升约 45%。

### 修复 · 置顶图片窗 1:1 纯图

- **窗口按截屏原显示尺寸创建**：不再先缩进 420×340 便签窗。`clipboard::fit_image_pin_size` 按主屏缩放比把图片物理像素换算成逻辑尺寸（如 200% 缩放下 1000×600 px 截屏 → 500×300 逻辑窗，屏幕上与原选区逐像素同大）；超过主屏时等比缩进屏内。
- **只放一张图片**：图片置顶窗取消 34px 标题栏、边框、圆角裁切与深色画布背景，窗口内 1:1 铺满图片本身；不再有「窗口 420×340、图片 28% 适应」的留白。文字便签置顶保持原带标题栏样式。
- **控制条悬停浮出**：总在最前 / 复制 / 关闭收进右上角胶囊，底部缩放条与 8 向缩放把手也只在悬停时显示；悬停时有 1.5px 金色细描边提示。滚轮定点缩放、放大后拖动平移、未放大时拖动整窗、双击适应 ↔ 1:1、`+/-/0/1`、位置尺寸记忆均保留。
- **PinView 逻辑坐标**：置顶图片以 `naturalWidth / devicePixelRatio` 作为显示尺寸参与 `imageViewer`，因此初始即 100%（= 截屏原显示大小），`1:1` 按钮语义与用户直觉一致。
- **兼容旧数据**：`restore_pins` 会把旧版本遗留的小尺寸图片置顶窗（≤420×340）自动迁移为 1:1 尺寸；手动放大过的尺寸保持不变。`clipboard_pin_to_desktop` 对图片条目同样按原图尺寸创建窗口；最小窗口下限仅文字便签保留 220×140。

### 性能 · 截屏卡顿定位与优化

- **后端缓存从默认 PNG 落盘改为内存快速 PNG**：`screenshot.rs` 不再写 `%TEMP%\quicktoolbox-shot\<token>\mon*.png`；冻结帧改用 `PngEncoder(Fast + Up 滤波)`（fdeflate）编码后常驻内存，由 `qtshot` 协议直接回传，会话结束随 `SESSION` 释放。实测合成 4K 图默认 PNG 编码约 273 ms，改用「Fast + 固定 Up 滤波」约 62 ms，介于默认 PNG 与未压缩 BMP（约 49 ms 但 32 MB 传输/解码更慢）之间，是编码耗时与传输体积的最佳折中。
- **单屏免拷贝**：`capture_desktop` 单屏且与虚拟桌面完全重合时直接复用整张位图，省掉一次约 33 MB 的 `crop_imm` 拷贝；覆盖层窗口创建时直接使用目标逻辑尺寸，避免先建 800×600 再物理改尺寸。
- **按动作按需解码**：`screenshot_action` 不再对所有动作先整图解码 PNG——`save` 直接写原始字节；`pin` 仅从 PNG IHDR 读取宽高（`png_dimensions`）并调用新的 `insert_png_history(..., dedupe_hash=None)`，既不整图解码，也不干扰剪贴板监听线程的去重哈希；`copy` 才完整解码 RGBA 并写入系统剪贴板与历史。
- **隐藏主面板等待缩短**：抓屏前隐藏主面板的等待由 190 ms 缩短到 90 ms（仍留约 5 帧给 DWM 合成，避免残影入镜）。
- **前端覆盖层按帧合并输入**：`ScreenshotOverlay.vue` 的 `pointermove` 与画布重绘改用 rAF 合并（每帧最多一次命中测试 / 放大镜 / 重绘），`pointerup` 前补处理最后一帧；缓存画布 `getBoundingClientRect()`，不再在每条标注里重复读取布局。
- **放大镜与渲染优化**：放大镜由「`getImageData(15×15)` + 225 次 `fillRect` 逐像素绘制」改为「一次 `drawImage` 最近邻放大 15×15 采样区 + 读取中心 1 像素取色」；去掉形状标注 / 选区边框 / 手柄的 `shadowBlur`（文字保留轻阴影），`redraw` 仅填充选区外有效区域并预计算 `unit()` 传给 `drawAnn` / `drawHandles`；加载图片时先 `img.decode()` 再绘制。
- **实测对比（本机 3840×2160 @ 200%，热键到覆盖层可见）**：冷启 653 ms → **362 ms**（-44.6%），热启 447 ms → **249 ms**（-44.3%）；其中后端创建覆盖层骨架耗时热态 325 ms → 90 ms，覆盖层页内加载快速 PNG 约 140 ms。置顶/复制动作不再有整图 PNG 解码等待。

### 测试与验证

- `.\scripts\check.ps1` 通过（`vue-tsc --noEmit`、Vite 构建、`cargo test --lib`）。
- 端到端自动化（WebView2 远程调试，3840×2160 @ 200%）：截屏框选 500×300 CSS（1000×600 px）→ 放大镜取色与坐标更新、矩形标注 + Ctrl+Z 撤销、Ctrl+P 置顶；置顶窗 `innerWidth/Height=500×300`、`devicePixelRatio=2`、图片 1000×600 与舞台 500×300 四边贴齐（偏移 0,0）、无 `.pin-head`、`zoom=100%`、控制条与缩放条初始透明度 0、悬停变为 1、点击关闭成功；剪贴板图片置顶同样 1:1 纯图；Ctrl+C 复制新增 600×400 图片历史；全程无 JS 异常。
- 已更新脱敏演示图 `docs/screenshots/pin.png`，展示新的 1:1 纯图置顶窗（悬停控制条）。

## [0.6.0] - 2026-12-20

「局域网快传」版本：新增 **快传（QuickShare）** 插件，让手机（iPhone / Android）与电脑在同一 Wi-Fi 下免安装、不经过云端地互传链接、文字、图片与文件；同时保持 QuickToolbox 轻量与框架化，新增 `network` 插件分组。

### 新增 · 快传（QuickShare）

- **内嵌局域网 HTTP 服务（`src-tauri/src/quickshare/`）**
  - 进程内嵌 `axum 0.8` HTTP 服务，默认端口 `17890`，被占用时自动顺延最多 10 个端口；仅在用户开启时监听 `0.0.0.0`
  - 使用 `if-addrs` 枚举网卡，仅展示私有 IPv4；按 Wi-Fi / 以太网等名称加分、对 VMware / VirtualBox / Hyper-V / Tailscale / ZeroTier / Clash / WireGuard 等虚拟网卡降权，存在物理网卡时隐藏虚拟地址（避免误导）
  - 设置 `enabled=true` 后，下次启动自动恢复服务；停止服务即关闭监听并持久化状态
- **两种配对方式 + 每设备独立令牌**
  - **二维码一次性配对**：QR 内容为 `http://<主IP>:<端口>/#pair=<64位随机令牌>`，120 秒有效且用后即失效；手机扫到后调用 `/api/v1/pair` 直接完成配对，并把地址栏中的令牌移除
  - **6 位配对码**：120 秒轮换；手机提交后在电脑端出现「新设备请求配对」横幅，点击「允许 / 拒绝」后手机轮询 `/api/v1/pair/status` 获取令牌
  - 新增「复制配对链接」入口：把带一次性令牌的链接通过任意聊天工具发给手机，打开即可自动配对
  - 每台设备获得独立随机 64 位十六进制令牌；电脑只保存 `SHA-256` 哈希；可在设备列表移除，旧令牌立即失效
  - 配对失败限流：每分钟最多 8 次失败，第 9 次返回 `429 TOO_MANY_ATTEMPTS`
- **手机端单文件网页（`mobile.html`，编译进二进制，无外部资源）**
  - Aurora Glass 风格响应式页面，支持 iPhone 安全区、添加到主屏幕（manifest + `mobile-web-app-capable`）
  - 发送链接 / 文字（自动识别 URL、可选标题），`Ctrl+Enter` 快速发送；60 秒内重复内容自动去重
  - 选择多张图片或任意文件：`XMLHttpRequest` 原始二进制流式上传、逐文件进度条、顺序队列、单文件 50 MB 上限（客户端与服务端双重校验）
  - 「电脑发来」标签约 2.5 秒轮询：链接一键打开、文字复制、图片内联预览（`inline=1`）、文件一键下载
  - 配对会话保存在同源 `localStorage`，刷新/重新打开自动恢复；401 时自动回到配对页
- **电脑端快传工作台（`src/plugins/quickshare/QuickShareView.vue`）**
  - 未开启时展示引导空状态（三步说明、安全说明、Windows 防火墙提示）；运行中顶部显示状态与可复制的访问地址
  - 左侧：二维码与 120 秒倒计时进度条、6 位配对码（点击复制）、访问地址、配对链接、其他网卡、已配对设备列表、文件保存目录；右侧上方：发送到手机（文字/链接、选择文件、发件箱列表与清空）；右侧下方：收件箱
  - 收件箱：实时刷新（监听 `quickshare-changed` / `quickshare-incoming`）、全部/链接/文字/图片/文件 筛选与计数、未读标记、全部已读、清空已读（保留置顶）、置顶、删除
  - 条目操作：点击链接/文字复制（同时写入剪贴板历史）、点击链接可在浏览器打开、点击图片进入内置灯箱（滚轮缩放、放大后拖动平移、双击 100% / 200%、`+`/`-`/`0`、`Esc`）、文件打开、另存为、保存到备忘录
  - 新增自定义协议 `qtfile`（`http://qtfile.localhost/<itemId>`）只向界面暴露图片条目，不暴露任意路径
  - 主窗口隐藏时收到手机内容会自动呼出快传页；正在其他页面时显示「手机快传」全局 Toast
- **存储与数据模型（`store.rs`）**
  - 新增 `ShareDevice`、`ShareItem`、`QuickshareData`，`DataFile.quickshare` 带 `#[serde(default)]` 兼容旧 `data.json`
  - 文件默认保存到 `D:\QuickToolbox\QuickShare\files`（存在 `D:\QuickToolbox` 时，避开 C 盘），否则回退应用数据目录；支持环境变量 `QUICKTOOLBOX_QUICKSHARE_DIR`
  - 限制：单文件 50 MB、文本 256 KB、收件箱 200 条、发件箱 50 条；文本/链接 60 秒去重；置顶条目不自动清理
- **HTTP API（`/api/v1`）**
  - `POST /pair`、`GET /pair/status`、`GET /ping`、`POST /items`、`POST /files?name=&kind=`（原始二进制流式上传，超过 50 MB 立即中止并清理 `.part`）、`GET /outbox`、`GET /file/{id}`（支持 Bearer 或 `?token=`，`inline=1` 内联图片）
  - 安全：除配对接口外全部需设备令牌；文件名清洗防路径穿越；`/outbox` 与上传响应使用脱敏 DTO，不返回本地路径；下载默认 `Content-Disposition: attachment` 与 `application/octet-stream`，`X-Content-Type-Options: nosniff`、`Cache-Control: no-store`、`X-Frame-Options: DENY`
- **框架扩展**
  - 插件注册表新增 `PluginGroup = "core" | "tool" | "network"`，`GROUP_ORDER` / `GROUP_META` 新增「局域网互联」分组；新增 `send` / `folder` / `file` 图标
  - 首页收藏卡片支持 6 个及以上：新增 `.cards.count-6` 三列两行布局，避免第 6 张卡片落单

### 测试与验证

- `.\scripts\check.ps1` 通过：`vue-tsc --noEmit` 0 错误、Vite 构建成功、`cargo test --lib` 17/17 通过（新增快传文件名清洗、MIME/图片识别、链接与文字分类、列表裁剪保留置顶、令牌随机性与常量时间比较 5 个单测）
- **PC + HTTP 端到端自动化**：通过 WebView2 远程调试驱动真实界面并直连 HTTP 服务，覆盖插件市场收藏快传、开启服务、二维码 SVG、未鉴权 401、错误配对码/无效二维码、配对码待确认 + 允许、设备令牌仅存哈希、链接/文字接收与 60 秒去重、256 KB 文本限制、非法链接字段、1.5 MB 与空文件流式上传、非法文件名清洗、50 MB 拒绝（413）、发件箱与文件下载（Bearer / `?token=` / `inline=1` / 附件默认头 / 路径穿越 404）、收件箱实时刷新、`qtfile` 缩略图、图片灯箱滚轮缩放与 Esc、复制进剪贴板历史、置顶、存备忘录、筛选、全部已读、清空已读保留置顶并删除磁盘文件、电脑发送到手机与发件箱置顶插入
- **手机网页端到端自动化（无头 Chromium 模拟 390×844 手机）**：配对页、配对码 + 电脑确认、localStorage 保存与刷新恢复、发送链接/带标题链接、`DOM.setFileInputFiles` 选择图片与文件并上传（电脑端缩略图加载）、手机端「电脑发来」查看、图片内联预览、下载链接携带 token、全程无 JS 报错
- **最终阶段自动化**：一次性配对链接自动配对、令牌用后重放 401 与过期提示、停止/重新开启服务（旧令牌与设备保留）、移除设备旧令牌立即 401、清空发件箱删文件且不误删收件箱文件、第 9 次配对失败触发 429；另外验证开启状态在应用重启后自动恢复 HTTP 服务
- **说明**：自动化使用无头 Chromium 模拟手机浏览器；真实 iPhone / Android 真机扫码与系统「添加到主屏幕」仍建议用户按 `README.md` 步骤在本地 Wi-Fi 下体验验收

### 文档与发布

- `README.md`（英文默认）与 `README.zh-CN.md` 新增快传能力表、截图、使用步骤、HTTP API 与安全/存储说明；插件数量由 9 更新为 10，版本徽章升级 `0.6.0`
- 更新脱敏截图：新增 `docs/screenshots/quickshare.png`（演示 IP `192.168.1.24`）、`quickshare-mobile.png`、`quickshare-lightbox.png`；重拍 `market.png`、`home.png` 以包含「快传」插件与 6 个收藏的新布局
- 发布资产：`QuickToolbox_0.6.0_x64-setup.exe`（NSIS 安装包）与 `QuickToolbox_0.6.0_portable.exe`（便携版）

## [0.5.0] - 2026-12-20

「剪贴板体验跃升」版本：参考 Ditto / CopyQ / EcoPaste 等开源剪贴板管理器的优点（键盘优先、空格预览、固定条目置顶、本地图片查看），重做图片移动缩放交互，让剪贴板从「能用」变成「顺手」。

### 新增

- **可复用图片缩放 / 平移引擎（`src/core/imageViewer.ts`）**
  - 统一 zoom 语义：100% = 图片 1 像素对应 1 CSS 像素；「适应」= `min(舞台/图片, 1)`，小图不被强行放大
  - **以指针为锚点缩放**：滚轮 / 按钮 / 双指捏合都保持指针（或双指中点）下的像素不动
  - **边界约束平移**：图片小于舞台的轴自动居中，大于舞台的轴最多拖到边缘，不会把图拖丢；松手带轻惯性
  - rAF 指数平滑（跟手且不抖动）、双指捏合、`ResizeObserver` 跟随窗口尺寸自动重算适应比例、遵循 `prefers-reduced-motion`
- **剪贴板图片灯箱重做（`ClipboardView.vue`）**
  - 顶栏缩放胶囊（− / 百分比 / ＋）+「适应 / 1:1」分段按钮（带激活态）+ 尺寸徽标 + 时间；底栏键盘/手势提示与状态（尺寸、第几张 / 共几张）
  - 多图左右切换（两侧玻璃圆形箭头、`←/→`、`[`/`]`、PageUp/PageDown 循环）；点击图片外遮罩关闭，拖动后不会误触关闭
  - 双击图片在「适应 ↔ 1:1」间切换（小图则切到 200%）；`+/-` 缩放、`0` 适应、`1` 实际像素、`Esc`/空格关闭、`Ctrl+C` 复制图片、`Ctrl+P` 置顶
  - 新布局：圆角玻璃顶栏、深空径向背景、底栏状态胶囊；加载失败/缺失有可读提示
- **置顶图片窗重做（`PinView.vue` + `PinView` 自定义缩放把手）**
  - 滚轮以指针为中心缩放；放大后拖动平移；**适应状态按住图片拖动即可移动整个窗口**（不再只能拖 34px 标题栏）
  - 双击图片 适应 ↔ 1:1；`+/-/0/1` 键盘缩放；底部悬浮缩放条（− / 百分比 / ＋ / 适应 / 1:1）
  - **自绘 8 向窗口缩放把手**（四边 + 四角，`getCurrentWindow().startResizeDragging`，新增 `core:window:allow-start-resize-dragging` 权限）；无边框窗口终于可以顺手拉伸，右下角有可见握把提示
  - 窗口尺寸 / 位置照旧持久化，重启后恢复；标题栏显示图片像素尺寸
- **剪贴板列表：键盘优先 + 信息增强**
  - 键盘导航：`↑/↓` 移动选中并自动滚动、`Home/End` 首尾、`Enter` 复制、`空格` 预览（图片开灯箱，文本开全文预览）、`Delete/Backspace` 删除、`Ctrl+D` 收藏、`Ctrl+1~9` 快复制前 9 条、`Ctrl+F` 或 `/` 聚焦搜索
  - 搜索框内：`↑/↓` 直接移动列表，`Enter` 复制当前项，`Esc` 先清空关键词再失焦
  - 选中行高亮（左侧发光条 + 玻璃背景）并常显操作按钮；鼠标移动也会同步选中行；行内显示 `Ctrl+1~9` 快复制提示
  - 标签页显示计数（全部 / 文本 / 图片 / 收藏）；图片行显示真实像素尺寸（如 `2440 × 1500 px`）
  - **收藏条目自动置顶**，其余按时间倒序；文本条目新增**全文预览弹窗**（可滚动、复制、置顶、Esc/空格关闭）

### 修复 / 改进

- 修复点击左侧栏进入剪贴板后焦点留在侧栏按钮上，按空格 / 回车无反应的问题：列表键盘处理只对 `.clipboard-view` 内控件让路，方向键移动选中时主动把焦点还给列表
- 置顶窗头部的按钮区阻止指针事件冒泡，避免点按钮误触发窗口拖动
- 灯箱图片禁止原生拖拽与选中，拖动稳定不出现浏览器 ghost image

### 工程与开源发布

- **单注册表插件框架重构**：`plugins/registry.ts` 同时登记元数据、`view` 视图组件与 `stat` 徽标回调，`ToolPluginId` / `RegisteredPlugin` 自动推导；`App.vue` 改为 `<component :is="activePlugin.view">` 动态渲染，移除 9 个视图 import 与 10 个 `v-else-if` 分支；`HomeView` 删除 `statText()` switch；`MarketView` 使用 `GROUP_ORDER` 与预分组 computed；新增纯前端工具只需「一个 Vue 视图 + 一条 registry 清单」
- **公共能力下沉**：新增 `core/actions.ts` 的 `copyWithToast()` 统一 7 处复制/错误处理样板；`core/utils.ts` 增加 `formatDateTime` / `formatUtcDateTime` / `weekdayName` / `toLocalInputValue`，供首页与时间戳插件共用；删除未使用的 `guessLang`、`pluginById`
- **样式模块化**：`global.css` 拆为入口 + `base.css` / `theme-aurora.css` / `screenshot.css` / `clipboard-viewer.css`（保持层叠顺序，零视觉变更）
- **开源文档与仓库整理**：`README.md` 默认英文、`README.zh-CN.md` 中文版（突出「小工具框架」定位与 AI 接入流程）；新增英文 `docs/ADD_PLUGIN.md`、`CONTRIBUTING.md`、`LICENSE`（MIT）；截屏默认目录支持 `QUICKTOOLBOX_SCREENSHOT_DIR`，其余环境回退系统图片目录；重拍脱敏截图（home / pin / screenshot-overlay / screenshot-countdown）；移除文档与本机相关的路径/备份信息
- 仓库地址：<https://github.com/Lucas-9886/QuickToolbox>

### 验证

- `.\scripts\check.ps1` 通过：`vue-tsc --noEmit` 0 错误、Vite 构建成功、`cargo test --lib` 12/12 通过
- 真机验收（3840×2160 @ 200%）：点击侧栏 → `↓` + `空格` 打开灯箱；滚轮 3 档 89%→168% 以指针为锚点放大；放大后拖动平移（边界外自动居中/限位）；点 1:1 切到 100%；点下一张切到 2440×1500（33%）；`Esc` 关闭；文本行空格打开全文预览；置顶图片窗：适应 41% → 滚轮 77% → 拖动平移（窗口位置不变）→ 点适应 → 按住图片拖动整窗移动（窗口位移与鼠标一致）→ 右下角把手从 746×535 缩到 626×445 并自动重新适应到 32% → 重启后位置/尺寸恢复；双击适应 ↔ 1:1；`Ctrl+P` 置顶与关闭按钮正常
- 文档截图更新（脱敏演示数据）：`clipboard.png`、`clipboard-lightbox.png`、`pin.png`

## [0.4.0] - 2026-12-20

「高级截屏」版本：新增一套吸收 Snipaste / PixPin / 微信 / QQ / Windows 截图优点的本地截屏插件，全程本地处理、不打扰主面板快捷键。

### 新增

- **高级截屏插件（`src-tauri/src/screenshot.rs` + `ScreenshotOverlay.vue` / `ScreenshotCountdown.vue` / `ScreenshotView.vue`）**
  - **冻结画面框选**：GDI 抓取整个虚拟桌面并按显示器裁切（物理像素，HiDPI / 多屏安全）；每个显示器一个 always-on-top 全屏覆盖层，`qtshot://` 自定义协议以 `http://qtshot.localhost/{token}/mon{idx}.png` 提供 PNG，加载完成并探测画布像素后才显示，避免白闪
  - **智能窗口识别**：`EnumWindows` + `DWM` 扩展边框枚举真实可见窗口（过滤工具窗 / 本进程 / cloaked / 无标题 / 过小窗口）；未框选时悬停高亮窗口边界并显示标题与物理尺寸，单击即选中整个窗口
  - **选区调整**：8 个手柄缩放、拖动内部整体移动、拖动选区外重新框选；带实时尺寸标签
  - **放大镜 + 取色**：15×15 像素放大到 90px CSS，十字准星、十六进制色值（HEX）与像素坐标，框选/调整选区时实时跟随
  - **全套标注**：选择 (V)、矩形 (R)、椭圆 (E)、箭头 (A)、画笔 (P)、荧光笔 (H)、马赛克 (M)、文字 (T，支持中文输入与 Enter 提交 / Esc 取消)、序号 (N)；8 个预设色 + 自定义取色器、三档粗细、Ctrl+Z / Ctrl+Shift+Z / Ctrl+Y 撤销重做
  - **三个出口**：`Enter` / 双击选区内复制；`Ctrl+S` 另存 PNG（原生另存为对话框，挂到覆盖层 owner 上并自动居中）；`Ctrl+P` 钉在桌面（复用置顶便签窗，按比例缩放进 420×340 逻辑像素，持久化）；复制与钉桌面都会同步记入剪贴板历史（图片落盘到 `images/`）
  - **延时截屏**：3 秒 / 5 秒倒计时小窗（SVG 环线性耗尽、Esc 或取消按钮取消）；倒计时结束先隐藏主面板再抓屏，避免截到自己
  - **入口**：核心插件注册表新增「截屏」（图标 / 主题色 / 默认收藏）；工作台含区域截屏、整屏截取、延时 3 秒 / 5 秒四个入口、好用特性、快捷键表与保存位置卡片（可打开目录）；托盘新增「截屏」菜单项；全局截屏热键默认 `Ctrl+Alt+A`（回退 `Alt+A → Ctrl+Shift+A → F1`，可在设置中录制 / 预设 / 关闭，且不能与主面板热键相同）
  - **防重入状态机**：`CAPTURING` 标记覆盖抓屏、倒计时与覆盖层整个生命周期；覆盖层已显示时再次按截屏热键直接关闭取消；倒计时中再次触发取消倒计时
  - **默认保存目录**：系统「图片」目录下的 `QuickToolbox\Screenshots`（若存在 `D:\QuickToolbox` 便携目录则优先保存到其 `Screenshots` 子目录；也可用 `QUICKTOOLBOX_SCREENSHOT_DIR` 指定），文件名 `QuickShot_YYYYMMDD_HHMMSS.png`

### 改进

- **首页五列布局**：收藏 5 个插件时使用一行五列的紧凑卡片（`.cards.count-5`），首屏无需滚动；截屏卡片状态胶囊显示「区域 · 整屏 · 延时」
- **设置弹窗**：快捷键录制器泛化为「主面板 / 截屏」两个目标；新增「截屏」分组（当前键帽、录制、关闭、4 个预设 chips、当前实际生效键提示）
- 插件市场核心插件计数更新为 4/4，全局 9 个插件

### 修复（开发期真机验收发现并已修复）

- 文字工具：改为 `pointerup` 后再创建输入框并聚焦，避免 `pointerdown` 打开输入框后被同一次点击的焦点切换 `blur` 提交；修复输入框丢失焦点导致 Enter 误触发复制的问题
- 放大镜：容器改为 `v-show` 常驻 DOM，修复首次移动指针时 `ref` 尚未挂载导致放大镜永远不显示
- 截屏新会话开始时误调用 `cleanup_session` 把 `CAPTURING` 提前复位，导致第二次按热键并发重入、重复隐藏主面板并报窗口 label 冲突；改为只清理旧临时目录（`clear_session_dir`）
- 另存为对话框被 always-on-top 全屏覆盖层挡住：将对话框挂到当前覆盖层为 owner，并在出现后居中到鼠标所在显示器

### 验证

- `.\scripts\check.ps1` 通过：`vue-tsc --noEmit` 0 错误、Vite 构建成功、`cargo test --lib` 12/12 通过
- 真机验收（3840×2160 @ 200%）：`Ctrl+Alt+A` 打开覆盖层 → 悬停高亮窗口与标题 → 单击选窗 → 拖动框选 / 8 手柄缩放 / 整体移动 → 放大镜像素与 HEX 取色 → 矩形 / 椭圆 / 箭头 / 画笔 / 荧光笔 / 马赛克 / 文字 / 序号 / 调色盘 / 粗细 / 撤销重做 → Enter 复制（关闭覆盖层、剪贴板历史新增 1200×730 图片）→ Ctrl+P 置顶（`QuickToolbox · 置顶` 窗口出现、pins=1）→ Ctrl+S 另存为（对话框居中、`QuickShot_20261220_013756.png` 落盘默认目录、900×580 尺寸正确）→ 延时 3 秒倒计时小窗与自动进入覆盖层 → Esc 取消 → 再次按热键取消覆盖层；设置切换热键至 F1 生效后恢复 `Ctrl+Alt+A`
- 文档截图更新：`home.png`、`market.png`、`settings.png`、新增 `screenshot.png`、`screenshot-overlay.png`、`screenshot-countdown.png`

## [0.3.1] - 2026-12-20

「Aurora Glass」视觉焕新：把皮肤从普通暗色面板升级为更有设计感的极光玻璃质感。

### 改进

- **全新设计系统（Aurora Glass）**
  - 深空靛蓝底色 + 多层极光径向渐变（靛蓝 / 紫罗兰 / 青色 / 薄荷）+ 细颗粒噪点叠加，窗口圆角 18px、双层内高光描边
  - 统一玻璃面板令牌：渐变表面、1px 发丝描边、顶部高光、柔和投影；滚动条改为细胶囊渐变
  - 标题栏加入状态光点与玻璃返回按钮；侧栏改为磨砂玻璃质感，Logo 增加高光与光晕，激活项带发光指示条
- **首页重构**
  - 品牌区升级：54px 渐变 Logo（外环光晕）、`LOCAL WORKSPACE · PRIVATE BY DESIGN` 眉题、渐变标题、运行状态绿点与启用插件数
  - 搜索框：玻璃高光层、聚焦外环与内高光、精致键帽徽标
  - 插件卡片：44px 主题色渐变图标、右上角悬浮箭头、主题色辉光、悬停上浮、底部状态胶囊；描述严格两行截断；支持 1 / 2 / 4 列自适应布局（4 个收藏时四列一屏展示，不再 3+1 换行）
  - 首页提示改为胶囊标签，隐私提示带锁图标
- **插件市场**
  - 玻璃横幅头图、启用进度条、分组计数徽标与渐变分隔线
  - 卡片按插件主题色透光，爱心按钮圆形化，点亮带弹跳动画与粉色光晕，底部状态胶囊化
- **设置弹窗**
  - 大圆角玻璃弹窗、标题渐变图标、分组卡片式布局与标题竖条
  - 复选框升级为胶囊拨动开关（设置页与密码生成共用）
  - 输入框 / 下拉框 / 快捷键录制框 / 芯片统一为 34px 高度与聚焦光环
- **全插件视图统一质感**
  - 剪贴板、备忘录、翻译、计算器、时间戳、编解码、JSON、密码生成、灯箱、置顶便签窗全部换用新玻璃面板与控件样式
  - 侧栏按钮在收藏较多时不再被 flex 压缩，改为可滚动（修复 8 个插件时图标间距变小的问题）
  - 双击修饰键轮询间隔 25ms → 15ms，快速轻点触发更稳定
  - 全部 `docs/screenshots/` 界面截图更新为 Aurora Glass 新版

### 验证

- `.\scripts\check.ps1` 通过：`vue-tsc --noEmit` 0 错误、Vite 构建成功、`cargo test --lib` 12/12 通过
- 真机验收：首页（4 卡片四列布局）、插件市场、设置（开关与分组）、剪贴板与图片灯箱、备忘录、翻译、计算器、时间戳、编解码、JSON、密码生成逐页截图检查
- 双击 Ctrl 呼出 → 隐藏 → 3.2s 释放 → 再次呼出重建；开机会自启注册表与用户设置保持不变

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
  - 全局快捷键呼出 / 收起（默认 `Alt+Q`，避开 uTools 常占用的 `Alt+Space`；启动时按 `Alt+Q` → `Ctrl+Alt+Space` → `Alt+Space` → `Ctrl+Shift+Space` 依次探测，首页与设置页显示实际生效的快捷键）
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