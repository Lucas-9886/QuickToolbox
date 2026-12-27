# QuickToolbox 架构设计

> 目标：做一个**本地优先、AI 原生可扩展的桌面小工具框架**——主框架负责启动器外壳，工具以插件形式接入。
> 内置 4 个核心插件：剪贴板（置顶到桌面、图片灯箱）、备忘录、翻译（国内免费源优先）、高级截屏（框选标注 / 智能选窗 / 放大镜取色 / 钉桌面）；
> 以及 6 个实用小工具（汇率转换默认人民币 → 美元、计算器、时间戳、编解码、JSON、密码生成）和 1 个互联插件「快传（QuickShare）」（通过插件市场按需加入主菜单）。除翻译、汇率查询与可选的远程中转外全部无需互联网；汇率查询带内存与本地缓存，断网时继续显示最近一次汇率。

## 1. 总览

```
┌────────────────────────────── 主进程 (Rust / Tauri 2) ──────────────────────────────┐
│                                                                                     │
│  lib.rs                                                                              │
│   ├─ 呼出方式                                                                         │
│   │    · 双击修饰键（默认 DoubleCtrl）：GetAsyncKeyState 15ms 轮询（无键盘钩子/热键占用）│
│   │    · 组合键：tauri-plugin-global-shortcut 全局热键 → toggle_main()                │
│   │    · 截屏热键（默认 Ctrl+Alt+A）→ screenshot::start_capture（CAPTURING 状态机）  │
│   ├─ 开机自启（tauri-plugin-autostart）→ 注册表 HKCU\...\Run 的 QuickToolbox 值（带 `--autostart`）│
│   ├─ 启动行为：手动启动 → setup 末尾 show_main() 弹出主面板；带 `--autostart` 启动 → 仅驻留托盘不建窗口│
│   ├─ 按需窗口：首次 toggle → 后台线程创建主窗口；隐藏 3.2s 后销毁释放 WebView2        │
│   │    · RunEvent::ExitRequested（code=None）→ prevent_exit，保证销窗不退出进程      │
│   ├─ 系统托盘（TrayIconBuilder + Menu）  左键切换显示；菜单直达插件 / 插件市场 / 退出 │
│   ├─ 单实例（tauri-plugin-single-instance）  再次启动 → 唤起已有窗口                  │
│   ├─ 窗口事件（on_window_event）                                                     │
│   │    · main 失焦 → hide（设置可关，显示后 600ms 宽限，dev 模式不触发）              │
│   │    · pin-* Moved/Resized → 持久化窗口位置尺寸                                     │
│   │    · pin-* Destroyed → 清理置顶记录                                               │
│   ├─ clipboard.rs   轮询线程 350ms  →  record_text / record_image  →  广播事件         │
│   │                 命令：list / copy / copy_text / delete / clear / set_pinned …      │
│   │                 置顶窗：create_pin_window / restore_pins / pin_* 命令            │
│   ├─ notes.rs       命令：notes_list / note_create / note_update / note_delete …      │
│   ├─ currency.rs    命令：currency_rates · 三源回退（open.er-api / Frankfurter / jsDelivr）· 10 分钟内存缓存 · 旧缓存兜底│
│   ├─ translate.rs   命令：translate / translate_history_list / translate_history_clear│
│   ├─ screenshot.rs  协议 qtshot:// · GDI 抓屏 · EnumWindows 窗口枚举 · 覆盖层/倒计时 · 动作│
│   ├─ quickshare/    内嵌 axum 0.8 LAN HTTP（/api/v1）· mDNS 固定域名 quicktoolbox.local · 持久配对凭证（可重置）· 设备令牌哈希 · 流式上传 · 远程中转（relay.rs）· 协议 qtfile:// · 23 个命令│
│   └─ store.rs       Mutex<Store>，data.json 原子写，images/<id>.png，QuickShare/files/<id>.<ext>│
│                                                                                     │
└──────────────────────────── IPC：invoke(command) / emit(event) ───────────────────────┘
                                         ▲
┌────────────────────────────────────────┴──────────────────────────────────────────────┐
│                         渲染进程（WebView2 · Vue 3 + TS + Vite）                       │
│                                                                                       │
│  App.vue                                                                              │
│   ├─ 通过窗口 label 识别独立窗口：pin-* → PinView；shot-overlay-<i> → ScreenshotOverlay；shot-countdown-<n> → ScreenshotCountdown；其余为主面板外壳│
│   ├─ 读取 settings.favoritePlugins → 左侧栏仅显示收藏的插件 + 分隔线 + 插件市场按钮   │
│   ├─ 动态插件宿主：<component :is="activePlugin.view"> 由 registry.ts 的 view 字段驱动   │
│   ├─ 仅 HomeView / MarketView 为框架视图；新增工具无需修改 App.vue                      │
│   ├─ 全局键盘：Esc 关闭弹窗 → 返回首页 → 收起窗口                                      │
│   └─ 监听事件 "navigate"（托盘菜单触发跳转，支持 "market"）                             │
│                                                                                       │
│  core/api.ts   所有 invoke 命令的唯一封装（类型安全）                                  │
│  core/types.ts 与 Rust serde camelCase 结构一一对应（PluginId 从 PLUGINS 自动推导）     │
│  core/actions.ts copyWithToast 等共享交互动作（统一错误处理与 toast）                   │
│  core/utils.ts  时间格式化 / 防抖 / 文本处理纯函数                                     │
│  core/imageViewer.ts 可复用图片缩放/平移引擎（指针锚点缩放、边界约束+惯性、双指捏合）    │
│  components/PinView.vue 置顶便签窗：图片滚轮缩放/平移/适应态拖整窗/8 向缩放把手          │
│  plugins/clipboard/ClipboardView.vue 剪贴板：键盘优先列表 · 文本全文预览 · 图片灯箱      │
│  plugins/registry.ts 唯一插件清单：PluginMeta{id,name,tagline,description,icon,accent,   │
│                     group,view,stat?} + GROUP_ORDER/GROUP_META/DEFAULT_FAVORITES       │
│  components/ScreenshotOverlay.vue   静态 base canvas + DOM 蒙版/选框/手柄 + 选区局部标注画布（框选 / 窗口识别 / 标注 / 放大镜 / 导出）│
│  components/ScreenshotCountdown.vue 延时倒计时小窗（SVG 环 + 取消）                     │
│  views/MarketView.vue  插件市场（爱心收藏、恢复默认、打开）                             │
│  components/SettingsModal.vue  快捷键录制器 / 预设 chips / 启动与性能 / 翻译引擎配置     │
│  plugins/calculator/eval.ts  算式求值器（递归下降，首页统一搜索共用）                   │
│  plugins/currency/CurrencyView.vue + currencies.ts  汇率转换（默认 CNY→USD · 可搜索选择器 · 离线缓存）│
│  plugins/{timestamp,codec,json,password}  纯前端离线工具（无需后端命令）               │
│  plugins/quickshare/QuickShareView.vue 快传工作台（配对/设备/发件箱/收件箱/图片灯箱）    │
│  styles/global.css → base.css → theme-aurora.css → screenshot.css → clipboard-viewer.css│
└───────────────────────────────────────────────────────────────────────────────────────┘
```

## 2. 窗口模型

| label | 尺寸 | 属性 | 用途 |
| --- | --- | --- | --- |
| `main` | 920×620（不可缩放） | 无边框、透明、置顶、跳过任务栏、居中；**按需创建**，不在 `tauri.conf.json` 静态声明 | 主面板（启动器 + 插件视图）；隐藏 ~3.2s 后被销毁以释放内存 |
| `pin-<pinId>` | 图片：按原图显示尺寸 1:1（如 500×300）；文字：默认 360×260；最小：图片 16×16 / 文字 220×140 | 无边框、透明、跳过任务栏、可切换总在最前 | 剪贴板 / 截屏置顶窗：图片为纯图无标题栏（控制条悬停浮出），文字为带标题栏便签 |
| `shot-overlay-<idx>` | 每块显示器物理尺寸（如 3840×2160） | 无边框、不可缩放、skip_taskbar、always_on_top、隐藏创建；前端加载截图完成并报 `screenshot_overlay_ready` 后才 `show()` | 截屏冻结画面与标注编辑器（每个显示器一个） |
| `shot-countdown-<n>` | 260×86（逻辑） | 无边框、透明、跳过任务栏、always_on_top | 延时截屏倒计时卡片，位于鼠标所在屏顶部居中 |

- **主窗口生命周期**：手动双击启动（命令行无 `--autostart`）时，`setup` 完成托盘 / 热键 / 监听初始化后立即调用 `show_main()` 弹出主面板；开机自启（注册表 Run 项带 `--autostart`）时不创建任何窗口，静默驻留托盘。首次呼出时 `show_main()` 用 `main_creating` 互斥标记防重入，在独立线程里 `WebviewWindowBuilder::build()`（get_webview_window 找不到时返回 None）。显示时记录 `LAST_SHOW_MS`，600ms 宽限内忽略失焦隐藏。隐藏后调用 `schedule_release_main()`：延迟 3.2s 若仍不可见且 `releaseOnHide=true`，调用 `w.close()` 销毁窗口（触发 `Destroyed` 后从 Tauri 窗口表移除），下次呼出重新创建。
- `RunEvent::ExitRequested` 且 `code` 为 `None`（所有窗口关闭造成的退出）时 `api.prevent_exit()`，所以销毁主窗口不会结束托盘进程；托盘「退出」和 `quit` 命令走 `app.exit(0)` 可正常退出。
- 所有窗口加载同一份前端；`pin-*` 不靠 URL 传参，前端通过窗口 label（`pin-<pinId>`，`getCurrentWindow().label`）识别并进入 `PinView`。
- 主面板与便签窗均使用 `transparent + decorations(false)` 的自绘圆角外壳。
- 权限在 `src-tauri/capabilities/default.json` 中声明，作用窗口为 `main`、`pin-*` 与 `shot-*`；创建/销毁/定位窗口全部在 Rust 端完成，前端不直接操作窗口句柄。置顶窗因无边框窗口原生边缘不可拖，前端通过 `core:window:allow-start-resize-dragging` + `getCurrentWindow().startResizeDragging(dir)` 在 8 个自绘把手上触发系统缩放；`allow-start-dragging` 用于适应态按住置顶图片窗本体移动窗口。
- 所有窗口加载同一份前端；`pin-*`、`shot-overlay-*`、`shot-countdown-*` 都通过 `getCurrentWindow().label` 路由到对应组件（`App.vue`），不使用 URL 查询参数。
- 置顶窗位置以**物理像素**、尺寸以**逻辑像素**保存在 `PinEntry`，`Moved`/`Resized` 事件触发时落盘，应用重启后（延迟到事件循环启动，在独立线程中）`restore_pins()` 自动恢复。

## 3. 数据模型（`%APPDATA%\com.quicktoolbox.desktop\data.json`）

```jsonc
{
  "settings": {
    "hotkey": "DoubleCtrl",               // DoubleCtrl/DoubleAlt/DoubleShift 或 "Ctrl+Alt+K" 等组合键
    "screenshotHotkey": "Ctrl+Alt+A",     // 截屏全局热键；空串表示禁用（仍可用面板 / 托盘触发）
    "autoStart": false,                   // 开机自启（与注册表 Run 项同步）
    "releaseOnHide": true,                // 隐藏后释放主窗口内存（低内存模式）
    "favoritePlugins": ["clipboard", "notes", "translator", "screenshot"], // 显示在主菜单的插件
    "clipboardMaxItems": 500,
    "translateProvider": "auto",          // auto | caiyun | google | mymemory | baidu | deepl | llm
    "caiyunToken": "",                    // 留空使用官方免 Key 测试 Token
    "baiduAppId": "", "baiduApiKey": "",  // 百度翻译开放平台（有免费额度）
    "deeplApiKey": "", "deeplFree": true,
    "llmBaseUrl": "https://api.openai.com/v1", "llmApiKey": "", "llmModel": "gpt-4o-mini",
    "hideOnBlur": true
  },
  "clipboard": [                          // 按 created_at 倒序；置顶/收藏条目永不自动清理
    { "id": "a1b2c3d4e5f6", "kind": "text", "text": "…", "imagePath": null,
      "preview": "单行摘要…", "createdAt": 1766000000000, "pinned": false, "chars": 42 }
  ],
  "notes": [
    { "id": "…", "title": "标题", "content": "正文", "pinned": false,
      "createdAt": 0, "updatedAt": 0 }
  ],
  "pins": [
    { "id": "…", "itemId": "…", "x": 100, "y": 100, "width": 360, "height": 260, "alwaysOnTop": true }
  ],
  "translateHistory": [
    { "id": "…", "source": "hello", "result": "你好", "fromLang": "en", "toLang": "zh-CN",
      "provider": "google", "createdAt": 0 }
  ],
  "quickshare": {
    "enabled": false,                     // 开启后下次启动自动恢复 LAN 服务
    "port": 17890,
    "devices": [                          // 每设备独立令牌，只保存 SHA-256 哈希
      { "id": "…", "name": "iPhone", "platform": "ios", "tokenHash": "…", "pairedAt": 0, "lastSeenAt": 0 }
    ],
    "inbox": [                            // 手机→电脑，最多 200 条（置顶永不自动清理）
      { "id": "…", "direction": "in", "kind": "image", "title": "照片.png", "text": "", "url": "",
        "fileName": "照片.png", "filePath": "D:\\QuickToolbox\\QuickShare\\files\\<id>.png",
        "mime": "image/png", "size": 12345, "sourceDeviceId": "…", "sourceName": "iPhone",
        "createdAt": 0, "read": false, "pinned": false }
    ],
    "outbox": [                           // 电脑→手机，最多 50 条
      { "id": "…", "direction": "out", "kind": "link", "title": "…", "text": "…", "url": "https://…",
        "fileName": "", "filePath": null, "mime": "", "size": 0, "sourceDeviceId": "", "sourceName": "PC",
        "createdAt": 0, "read": true, "pinned": false }
    ],
    "relayUrl": "",                        // 远程中转站地址（空串表示未配置，如 https://qt-relay.example.com）
    "relayKey": ""                         // 远程中转站访问密钥（可选，只在本机保存，不返回前端）
  }
}
```

- 所有字段带 `#[serde(default)]`，新增字段向后兼容；文件损坏时回退为空数据。
- 写入：`data.json.tmp` → `fs::rename` 原子替换。
- 图片：剪贴板图片以 PNG 存于 `images/<itemId>.png`；条目被清理/删除时同步删除文件。
- 前端展示图片通过命令 `get_image_data_url(item_id)` 读取为 `data:image/png;base64,…`，无需开启 asset 协议。
- 快传文件：默认 `D:\QuickToolbox\QuickShare\files`（存在 `D:\QuickToolbox` 时，避开 C 盘），否则 `%APPDATA%\com.quicktoolbox.desktop\quickshare\files`；可用 `QUICKTOOLBOX_QUICKSHARE_DIR` 覆盖。文件名落盘为 `<itemId>.<ext>`；删除条目、清空已读、清空发件箱与裁剪时同步删除对应文件。
- 快传图片缩略图/灯箱走自定义协议 `qtfile`（Windows 下 URL 为 `http://qtfile.localhost/<itemId>`）：全局清单只收录 `kind == "image"` 的条目，避免暴露任意本地文件。

## 4. 命令契约（`invoke`）

> JS 端参数使用 camelCase，Tauri 自动映射到 Rust 的 snake_case 参数；以下列出 Rust 侧命令名。

### 通用
| 命令 | 参数 | 返回 | 说明 |
| --- | --- | --- | --- |
| `get_settings` | – | `Settings` | 读取设置 |
| `update_settings` | `settings: Settings` | `Settings` | 保存设置；开机自启变化时先同步系统 Run 项（失败回滚并报错）；主快捷键 / 截屏快捷键变化时先注册新方式再注销旧方式，失败则回滚自启与已改项并保持旧方式可用；截屏快捷键不能与主快捷键相同；`favoritePlugins` 经 `store::sanitize_favorite_plugins` 去空白、去空 id、去重并保持顺序（后端不维护插件白名单，由前端注册表决定合法性）；随后裁剪剪贴板 |
| `get_active_hotkey` | – | `string` | 当前实际生效的呼出方式（含启动回退结果） |
| `get_active_screenshot_hotkey` | – | `string` | 当前实际生效的截屏热键（空串表示未启用） |
| `get_autostart_status` | – | `boolean` | 读取系统真实开机自启状态 |
| `get_data_dir` | – | `string` | 数据目录绝对路径 |
| `hide_main` / `show_main_cmd` | – | – | 收起 / 显示主面板 |
| `copy_text` | `text: string` | – | 写入系统剪贴板（不抑制记录，会被记入剪贴板历史） |

### 剪贴板
| 命令 | 参数 | 返回 | 说明 |
| --- | --- | --- | --- |
| `clipboard_list` | `query?: string, kind?: "all"\|"text"\|"image"\|"pinned"` | `ClipItem[]` | 过滤 + 倒序 |
| `clipboard_copy` | `id` | – | 写回系统剪贴板（同时更新去重哈希，避免重复记录） |
| `clipboard_delete` | `id` | – | 删除条目、图片文件，并关闭关联置顶窗 |
| `clipboard_clear` | `keepPinned: boolean` | `number` | 清空并返回删除数量 |
| `clipboard_set_pinned` | `id, pinned` | – | 收藏 / 取消收藏 |
| `get_image_data_url` | `itemId` | `string` | PNG → data URL |
| `clipboard_pin_to_desktop` | `id` | `PinEntry` | 创建（或聚焦已有）置顶便签窗 |
| `pin_get` | `pinId` | `PinData { entry, item }` | 便签窗初始化数据 |
| `pin_close` | `pinId` | – | 取消置顶并关闭窗口 |
| `pin_set_always_on_top` | `pinId, value` | – | 切换总在最前 |

### 备忘录
| 命令 | 参数 | 返回 |
| --- | --- | --- |
| `notes_list` | – | `Note[]`（置顶优先，其次更新时间倒序） |
| `note_create` | – | `Note` |
| `note_update` | `note: Note` | `Note`（服务端刷新 `updatedAt`） |
| `note_delete` | `id` | – |
| `note_set_pinned` | `id, pinned` | – |

### 汇率（`currency.rs`）
| 命令 | 参数 | 返回 | 说明 |
| --- | --- | --- | --- |
| `currency_rates` | `base: string, force?: boolean` | `CurrencyRates` | 校验基准货币为 3 位 ASCII 字母并转大写；非 `force` 时先命中 10 分钟内存缓存；否则依次请求 `open.er-api.com/v6/latest/{base}`、`api.frankfurter.app/latest?from={base}`、`cdn.jsdelivr.net/.../currencies/{base}.json`，任一成功即清洗汇率（只保留 3 位字母代码、正数有限值，并补入基准=1）并缓存；全部失败但内存有旧缓存时返回旧缓存并标记 `stale=true`。`CurrencyRates { base, rates, updatedAt, fetchedAt, provider, cached, stale }` 由前端 `api.currencyRates()` 封装；前端另有 `localStorage` 缓存最近 8 个基准货币与最近 8 条换算记录（`qt-currency-rates-v1` / `qt-currency-history`），并展示离线缓存状态。 |

### 翻译
| 命令 | 参数 | 返回 | 说明 |
| --- | --- | --- | --- |
| `translate` | `text, from?, to?` | `TranslateResult` | `from/to` 为空或 `auto` 时自动检测语言并决定译入语（中→英、英→中） |
| `translate_history_list` | – | `TranslateHistoryItem[]` | 最多 30 条 |
| `translate_history_clear` | – | – | 清空历史 |

### 快传（`quickshare/`）

| 命令 | 参数 | 返回 | 说明 |
| --- | --- | --- | --- |
| `quickshare_status` | – | `ShareStatus` | 运行状态、端口、局域网 IP 列表 `urls`、mDNS 固定域名 `stableUrl`、优先地址 `primaryUrl`（有固定域名时用固定域名，否则回退首个 IP）、长期有效的配对链接 `pairUrl`、固定配对码 `pairCode`（`pairExpiresAt = 0` 表示永久）、二维码 SVG、未读数、待确认配对、保存目录，以及远程中转配置 `relayUrl / relayKeySet`、当前房间 `relayRoom`（`roomId / shareUrl / qrSvg / expiresAt / createdAt`）和 `relayError` |
| `quickshare_set_enabled` | `enabled: boolean` | `ShareStatus` | 开启（绑定端口并启动 axum 服务与远程中转轮询任务，持久化 `enabled=true`）/ 停止（关闭监听、删除远端中转房间并持久化 `false`） |
| `quickshare_set_relay` | `url, key?, clearKey?` | `ShareStatus` | 校验并规范化中转站地址（只接受 http/https，去末尾斜杠与查询/片段）；`key` 为空或 `clearKey=true` 时清除密钥；更换地址会清空当前房间并异步删除远端旧房间；密钥只落 `data.json`，不回传前端 |
| `quickshare_create_relay_room` | – | `ShareStatus` | 调用中转站 `POST /api/v1/rooms` 创建 24h 房间，拼装 `shareUrl = {url}/r/{roomId}#{uploadToken}`，生成二维码 SVG，替换当前房间并异步删除旧房间 |
| `quickshare_drop_relay_room` | – | `ShareStatus` | 停用远程收件：清空本地房间并异步 `DELETE /api/v1/rooms/{roomId}` |
| `quickshare_reset_pair` | – | `ShareStatus` | 重置固定配对凭证：重新生成 `pairSecret` 与 6 位 `pairCode` 并落盘、清空待确认请求；旧二维码 / 链接 / 配对码立即失效，已配对设备的令牌保持不变 |
| `quickshare_pair_decision` | `requestId, approve` | `ShareStatus` | 允许（生成设备令牌并只存哈希）/ 拒绝待确认请求 |
| `quickshare_inbox` / `quickshare_outbox` / `quickshare_devices` | – | 列表 | 收件箱、发件箱、已配对设备 |
| `quickshare_mark_read` | `id?: string \| null` | – | 单条或全部已读 |
| `quickshare_toggle_pin` | `id` | `boolean` | 置顶 / 取消置顶 |
| `quickshare_delete_item` / `quickshare_clear_inbox` / `quickshare_clear_outbox` | `id` / – / – | – / `number` / `number` | 删除条目、清空已读（保留置顶）、清空发件箱，并删除磁盘文件 |
| `quickshare_remove_device` | `deviceId` | – | 移除设备（其令牌立即失效） |
| `quickshare_copy_item` / `quickshare_open_item` / `quickshare_save_as` | `id` | – / – / `string \| null` | 复制（链接/文字走系统剪贴板并进入历史；图片写剪贴板并写入剪贴板历史）/ 打开链接或文件 / 另存文件对话框 |
| `quickshare_save_to_note` | `id` | `string` | 将条目内容存入备忘录，返回新笔记 id |
| `quickshare_send_text` / `quickshare_send_files_dialog` | `text, title?` / – | `ShareItem` / `number` | 电脑 → 手机：文本/链接入发件箱；选择文件复制到快传目录并入发件箱 |
| `quickshare_open_dir` | – | – | 打开快传文件保存目录 |

**内嵌 HTTP API（`/api/v1`，axum 0.8，`server.rs`）**

| 路由 | 鉴权 | 说明 |
| --- | --- | --- |
| `GET /`、`/app`、`/manifest.webmanifest` | 否 | 内嵌单文件手机网页与 PWA manifest |
| `POST /pair` | 否（限流） | `mode:"qr"` + 持久配对密钥（来自固定配对链接，校验常量时间比较，不消耗不轮换）直接配对 → 200 `{token, deviceId, deviceName, serverName, protocol:2}`；`mode:"code"` + 固定 6 位码 → 202 `{requestId}` 等待电脑确认 |
| `GET /pair/status?requestId=` | 否 | 手机轮询：`pending` / `approved`（含 token）/ `denied` / `expired` |
| `GET /ping` | Bearer | 校验设备令牌与读取服务器名 |
| `POST /items` | Bearer | JSON 发送链接/文字；256 KB 上限、60 秒去重、链接仅允许 http/https |
| `POST /files?name=&kind=` | Bearer | 原始二进制流式上传（逐帧写 `<id>.part` 后重命名），超过 50 MB 立即 413 并清理临时文件；文件名清洗；自动识别图片 |
| `GET /outbox` | Bearer | 发件箱脱敏列表（不含 `filePath`） |
| `GET /file/{id}` | Bearer 或 `?token=` | 下载发件箱文件；`inline=1` 且条目为图片时 `inline` + 实际 MIME，否则一律 `attachment` + `application/octet-stream` |

- 配对凭证（v0.9.0 起）：`pairSecret`（64 位 hex 随机密钥）与 6 位 `pairCode` 持久化在 `data.json` 的 `quickshare` 中，首次需要时经 `ensure_stored_pair_credentials` 生成并落盘；服务停止 / 重启、电脑重启后保持不变，直到用户点击「重置」（`quickshare_reset_pair`）。二维码 / 配对链接形如 `http://quicktoolbox.local:<port>/#pair=<pairSecret>`，可重复使用；`mode:"code"` 仍需电脑端确认，待确认请求最多 5 个并发 / 180s 过期，失败尝试 60s 窗口限 8 次。已配对设备令牌独立于配对凭证，重置配对码不会踢掉已配对手机。
- 固定域名：`start_server` 成功绑定端口后通过 `mdns-sd` 注册 `_quicktoolbox._tcp.local.` 服务与 `quicktoolbox.local` 主机 A 记录（`enable_addr_auto` + `set_requires_probe(false)`），关闭 / 退出时 unregister + shutdown；mDNS 不可用时 `stableUrl` 为空，`primaryUrl` 自动回退到首个局域网 IP，二维码 / 链接也使用回退地址。
- 手机网页（`mobile.html`）常连策略：会话令牌保存在 `localStorage`（键 `qt_share_session_v1`，按固定域名 origin 存储，IP 变化不丢）；`api()` 带 3.5 秒 `AbortController` 超时，网络错误 / 超时只把顶部状态改为「重连中…」并保留主界面与会话，不跳回配对页；每 2.5 秒轮询发件箱并在 `visibilitychange` / `online` / `pageshow` 时立即重试，任意成功请求都会恢复「已连接」；仅 401 才清除会话并回到配对页。打开固定配对链接时若已有有效会话会先 `ping` 复用，不重复新增设备记录。
- 令牌：`rand` 生成 64 位十六进制随机串，仅配对成功时返回给手机；电脑端只存 `sha256_hex(token)`，鉴权用常量时间比较；文件下载时的 `?token=` 仅为兼容手机 `<img>` / 下载链接（不开放 CORS）。
- 事件：`quickshare-changed`（配对/设备/收发件箱/服务/远程中转状态变化）与 `quickshare-incoming`（新收件，载荷为 `ShareItem`）；主窗口不可见时 `notify_incoming` 调用 `crate::navigate(app, "quickshare")` 自动呼出。

**远程中转（`relay/` Worker / dev-server + `quickshare/relay.rs`）**

| 方向 | 端点 | 鉴权 | 说明 |
| --- | --- | --- | --- |
| PC → 中转站 | `POST /api/v1/rooms` | `Authorization: Bearer <RELAY_KEY>`（若配置） | 建房，body `{ttlHours≤48}`，返回 `roomId / uploadToken / adminToken / expiresAt` |
| 手机 | `GET /r/{roomId}` | 无（上传凭证在 URL `#` 片段） | 内嵌单文件手机上传页 |
| 手机 → 中转站 | `POST /api/v1/rooms/{roomId}/items` | `X-Upload-Token` | JSON 链接/文字（≤256 KB），60 秒内重复由客户端收件箱去重 |
| 手机 → 中转站 | `POST /api/v1/rooms/{roomId}/files?name=&kind=` | `X-Upload-Token` | 流式写 R2（≤50 MB），返回条目元数据（`hasBlob / size / fileName / mime`） |
| PC 轮询 | `GET /api/v1/rooms/{roomId}/items` | `X-Admin-Token` | 列出未收件条目；过期/不存在返回 `410/404`，凭证错 `401` |
| PC 下载 | `GET /api/v1/rooms/{roomId}/items/{itemId}/blob` | `X-Admin-Token` | 流式 `.part` 下载，校验 `size` 后重命名入收件箱，随后 `DELETE` 条目与 blob |
| PC 清理 | `DELETE /api/v1/rooms/{roomId}/items/{id}`、`DELETE /api/v1/rooms/{roomId}` | `X-Admin-Token` | 删除单条或整个房间（刷新 / 停用 / 停止快传） |

- 中转站只保存 token 的 SHA-256 哈希并用常量时间比较；上传凭证与管理凭证独立；`relayKey` 只用于建房。
- 轮询任务在 `start_server` 时按 `Service.generation` 派生（约 1.2 s/轮，空闲 1.5 s），`stop_server` / 服务退出 / `generation` 变更后自动退出；同一时间只保留一个活跃房间。
- 收件复用局域网模式路径：文本/链接走 `build_text_item + content_hash + store_incoming_item`；文件/图片下载到 `files_dir/<id>.<ext>` 后写 `ShareItem` 并触发 `quickshare-changed / quickshare-incoming`；远端删除失败不会写坏本地文件；网络类临时错误记录到 `relayError` 并在下一轮重试。
- 详细部署与安全模型见 [`relay/README.md`](../relay/README.md)。

### 截屏（`screenshot.rs`）
| 命令 | 参数 | 返回 | 说明 |
| --- | --- | --- | --- |
| `screenshot_start` | `mode?: "region"\|"full", delayMs?: number` | – | 开始截屏（立即返回，抓屏/倒计时在后台线程）；支持前端工作台、托盘与热键复用 |
| `screenshot_cancel_countdown` | – | – | 取消倒计时（倒计时小窗 Esc / 取消按钮） |
| `screenshot_overlay_info` | `index: number` | `ShotOverlayInfo { index,x,y,width,height,scale,isCursor,imageUrl,windows[],mode }` | 覆盖层初始化：显示器物理区域、当前会话 `qtshot` 图片 URL、可见窗口物理矩形列表 |
| `screenshot_overlay_ready` | `index: number` | – | 前端截图已绘制完成 → 显示该覆盖层；鼠标所在屏同时 `set_focus()` |
| `screenshot_action` | `action: "copy"\|"save"\|"pin", pngBase64: string` | `ShotActionResult { canceled,path }` | 导出选区合成图：`copy` 写系统剪贴板并记入剪贴板历史（需解码 RGBA）；`pin` 仅解析 PNG 头部宽高、不整图解码，写入历史后按 `fit_image_pin_size` 以原显示尺寸 1:1 创建纯图置顶窗（超屏等比缩小，不再缩进 420×340）；`save` 跳过解码直接写 PNG 字节，弹出原生另存为（挂到覆盖层 owner 并居中），取消时 `canceled=true` 不关闭覆盖层 |
| `screenshot_close_all` | – | – | 关闭全部覆盖层/倒计时窗口、清理会话临时目录与 `CAPTURING` |
| `screenshot_save_dir` | – | `string` | 默认保存目录（环境变量 `QUICKTOOLBOX_SCREENSHOT_DIR` 优先；Windows 存在 `D:\QuickToolbox` 便携目录时用其 `Screenshots`，否则系统图片目录下 `QuickToolbox\Screenshots`） |
| `screenshot_open_save_dir` | – | – | 创建并以资源管理器打开保存目录 |

- 自定义协议 `qtshot://`（Windows 下实际 URL 为 `http://qtshot.localhost/{token}/mon{idx}.png`）：`register_uri_scheme_protocol("qtshot", …)`，仅当 `token` 与当前会话一致且文件名匹配 `mon<idx>.png` 时，从 `SESSION.frames[idx]` 返回内存中的快速 PNG 字节（`image/png` + `Access-Control-Allow-Origin: *` + `no-store`），使 `<img crossOrigin="anonymous">` 可绘制并 `getImageData` 取色而不污染画布；v0.6.1 起不再落盘临时文件。
- 截屏热键启动回退链：`Ctrl+Alt+A → Alt+A → Ctrl+Shift+A → F1`；空串表示禁用全局截屏热键。`CAPTURING` 覆盖抓屏、倒计时与覆盖层整个周期：倒计时中再次触发 = 取消倒计时；覆盖层已显示时再次触发 = `cleanup_session(close_windows=true)` 关闭取消。`Destroyed` 事件里若已无 `shot-overlay-*` 窗口，延迟 120ms 兜底清理会话。

## 5. 事件契约（Rust → 前端）

| 事件 | 载荷 | 监听方 | 含义 |
| --- | --- | --- | --- |
| `clipboard-changed` | – | `ClipboardView` | 剪贴板历史有新增/删除/清空，重新拉取列表（250ms 防抖） |
| `quickshare-changed` | – | `QuickShareView` | 快传配对、设备、收件箱、发件箱或服务状态变化，刷新状态与列表 |
| `quickshare-incoming` | `ShareItem` | `App.vue` | 收到手机快传内容；用户在其他页面时弹出全局 Toast |
| `navigate` | `"clipboard" \| "notes" \| "translator" \| "market" \| "quickshare"` 等插件 id | `App.vue` | 托盘菜单 / 快传自动呼出要求跳转到指定插件 / 插件市场 |

## 6. 关键设计决策

1. **为什么剪贴板用 350ms 轮询而不是 Hook？**
   Windows 剪贴板监听链（`SetClipboardViewer`/`AddClipboardFormatListener`）需要窗口消息循环，在 Tauri 里要额外写 Win32 消息钩子；轮询实现简单、稳定、跨平台，350ms 延迟对“复制后马上呼出面板”无感。`arboard` 读取 + `DefaultHasher` 哈希去重，CPU 开销可忽略。
2. **去重哈希的双向维护**：`clipboard_copy` 写回剪贴板时同步更新 `last_*_hash`，轮询线程看到同样内容直接跳过；`copy_text`（翻译结果 / 便签复制）故意不更新哈希，让内容正常进入历史。
3. **文本优先读取**：剪贴板有文本时不再读取位图，避免每次轮询复制大图；图片仅在无文本时读取，并用原始 RGBA 哈希去重。
4. **存储用单 JSON 而非 SQLite**：数据体量小（上限 500 条文本 + 图片文件外置），单文件原子写便于备份/迁移、零 native 编译依赖；数据模型层（`store.rs`）接口独立，未来需要可无缝换 SQLite。
5. **翻译引擎可插拔（国内优先）**：`translate_provider` 选择引擎；`auto` 依次尝试 彩云小译（国内直连，免 Key 测试 Token，可配置正式 Token）→ Google（公共接口，免 Key）→ MyMemory（免 Key 兜底），失败自动降级并把各引擎错误合并反馈；另有 百度翻译开放平台（国内，AppID + 密钥，免费额度）、DeepL、OpenAI 兼容大模型（设置页内置 智谱 GLM-4-Flash / 硅基流动 Qwen / DeepSeek / Ollama 本地 预设）。彩云小译仅支持中英互译方向（`auto2zh` / `zh2en`）。
6. **置顶窗与条目解耦**：`PinEntry` 引用 `itemId`，一条剪贴板可以置顶为一个独立便签窗；条目被删除时联动关闭对应窗口，应用重启时按持久化的位置尺寸恢复。
7. **窗口命令必须 async**：`WebviewWindowBuilder::build()`、`primary_monitor()`、`set_size/set_position` 等会同步等待事件循环处理，如果在主线程同步命令里调用会**死锁**（窗口只剩白色空壳）。因此 `clipboard_pin_to_desktop`、`pin_close`、`pin_set_always_on_top`、`hide_main` 等都声明为 `async fn`（Tauri 在异步线程池执行）；`restore_pins()` 则在独立线程中延迟 500ms 执行。
8. **呼出方式与防冲突**：默认 `DoubleCtrl`（双击 Ctrl），通过 15ms 轮询 `GetAsyncKeyState` 检测修饰键的「按下 → 松开 → 再按下」（460ms 内，且中间不按其它键；空闲时跳过整表扫描）。不安装低级键盘钩子（`WH_KEYBOARD_LL` 回调超时会被 Windows 静默卸载，观测到窗口显示后钩子失联），也不注册全局热键，因此不与 uTools 等应用抢 Key。组合键走 `tauri-plugin-global-shortcut`：`register_hotkey` 先 `register(new)` 成功后才 `unregister(old)`，失败时保持旧方式并回报中文错误；启动回退链 `Ctrl+Alt+Q → Alt+Q → Ctrl+Alt+Space → Ctrl+Shift+Space → DoubleCtrl`。
9. **开机自启与启动显示策略**：`tauri-plugin-autostart`（v2.7）写入 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`，值名 `QuickToolbox`，值为 `"当前 exe 路径" --autostart`；设置页读取 `get_autostart_status` 的真实系统状态。`setup` 末尾用 `launched_by_autostart(std::env::args())` 判断启动来源：手动启动（双击可执行文件 / 快捷方式）弹出主窗口；带 `--autostart` 的开机自启保持零窗口驻留托盘。`settings.autoStart=true` 时启动阶段重写一次 Run 项，把旧版不带参数的值迁移为带 `--autostart`。
10. **低内存**：主窗口懒创建 + 隐藏 3.2s 后销毁 WebView2；常驻进程仅托盘与一个 15ms 轮询线程，实测隐藏释放后 WS ≈ 28 MB / Private ≈ 7 MB，首启未开窗 WS ≈ 15 MB / Private ≈ 3.4 MB。
11. **Aurora Glass 视觉系统（v0.3.1）**：全站样式集中在 `src/styles/global.css`，顶部保留基础组件规则，末尾「Aurora Glass 视觉焕新」段以同优先级后置覆盖提供新皮肤。设计令牌：极光径向渐变 + SVG `feTurbulence` 噪点（`mix-blend-mode: overlay`）、玻璃卡片（渐变表面 + 发丝描边 + 顶部高光 + 深投影）、主题色 `--accent` 由模板内联到卡片（`color-mix` 派生图标底色/边框/辉光）；`@keyframes card-rise` 与 `heart-pop` 提供克制的入场/点亮反馈，并遵循 `prefers-reduced-motion`。侧栏 `.rail-btn` 设 `flex: none` 防止收藏较多时被 flex 压缩；首页 5 个收藏时使用 `.cards.count-5` 一行五列紧凑卡片。
12. **截屏抓屏用 GDI 而不是 WebView `getDisplayMedia`**：GDI `GetDC(NULL)+BitBlt(CAPTUREBLT)+GetDIBits` 能稳定一次抓取整个虚拟桌面（含硬件加速窗口与多屏），按 `available_monitors` 裁切后在内存中用快速 PNG（fdeflate `Fast` + 固定 `Up` 滤波）编码为冻结帧（单屏时直接复用整张位图，省掉裁剪拷贝）；冻结画面由**静态 base canvas + DOM 交互层 + 选区局部标注画布**承载（v0.7.0）：base canvas 只画冻结帧；悬停窗口高亮、四块选区外暗化蒙版、选区边框与 8 手柄都是 DOM 元素；全屏透明 `.shot-event-layer` 负责指针捕获与光标；`.shot-anno-canvas` 仅覆盖当前选区（物理尺寸 = 选区物理像素，CSS 尺寸 = 选区 CSS 尺寸，无标注时 1×1 隐藏），只在绘制标注时 rAF 重绘并 `translate(-s.x,-s.y)` 对齐。坐标统一用画布物理像素，按缓存后的 `getBoundingClientRect` 比例换算指针位置；标注字号/线宽/马赛克块乘以 `unit() = canvas.width / rect.width`，导出时把标注 `translate(-x,-y)` 重绘到与选区同尺寸的离屏 canvas。
13. **截屏窗口模型与焦点**：覆盖层先隐藏创建、前端 `Image` 加载 `qtshot` 图片完成并 `drawImage + getImageData(0,0,1,1)` 成功后才调用 `screenshot_overlay_ready` 显示，避免白闪与画布污染静默失败；鼠标所在屏才 `set_focus()`。文字标注在 `pointerup` 后才创建 `<input>` 并聚焦（避免 pointerdown 打开后被同一次点击的焦点切换 blur）；放大镜容器用 `v-show` 常驻 DOM 保证首次指针移动时 canvas ref 可绘制。
14. **另存为对话框与覆盖层的层级**：`rfd::FileDialog` 不设父窗口时是普通层级窗口，会被 always-on-top 全屏覆盖层挡住；因此把当前覆盖层（鼠标所在屏 `shot-overlay-<idx>`）设为对话框 owner，并另起轻量线程在对话框可见后按所在显示器物理区域居中（`SetWindowPos` 仅移动、不抢焦点不改尺寸）。`screenshot_action` 声明为 `async`，避免阻塞主线程事件循环。
15. **截屏默认保存目录**：`screen_dir` 优先读取环境变量 `QUICKTOOLBOX_SCREENSHOT_DIR`；Windows 下若存在便携目录 `D:\QuickToolbox` 则保存到 `D:\QuickToolbox\Screenshots`，否则回退 `picture_dir()/QuickToolbox/Screenshots`，方便用户把截图放到空间充足的磁盘。截屏复制与快传复制走 `clipboard::insert_image_history`（写入 `images/<id>.png`、更新去重哈希）；截屏置顶走 `insert_png_history(..., None)`（只写历史、不改系统剪贴板去重哈希，且无需整图解码）。
16. **`CAPTURING` 状态机与一次性清理**：`start_capture` 入口 `swap(true)` 占用状态；后台线程开始时只能调用 `clear_session_cache()` 释放旧会话内存缓存，**不能**调用 `cleanup_session`（后者会把 `CAPTURING` 复位为 false，导致新会话刚开始就失去重入保护）；只有真正取消/关闭/全部覆盖层销毁后的兜底清理才复位 `CAPTURING`。
17. **图片查看器引擎（v0.5.0）**：`src/core/imageViewer.ts` 被灯箱与置顶图片窗共用。zoom 语义为 CSS 比例（1 = 图片 1px 对应 1 CSS px，`fit = min(舞台/图片, 1)` 小图不放大）；`target / cur` 双状态 + rAF 指数平滑（`TAU=42ms`）；缩放锚点公式 `u=(q-target)/s0 → target'=q-u*s1`（q 为相对舞台中心坐标），因此滚轮/按钮/双指捏合都保持指针下像素不动；平移范围按 `±max(0,(图片*zoom-舞台)/2)` 约束，小轴居中、大轴拖到边缘；拖动 1:1 直出并记录速度做 150ms 衰减惯性；`ResizeObserver` 在适应态跟随窗口重算 fit，非适应态仅 clamp；切换图片/尺寸变化通过 `watch(sizeRef)` 重置到适应。灯箱与置顶窗仅负责 DOM 事件绑定与工具栏；置顶窗在 `!canPan` 时把单指拖动转为 `startDragging()` 移动窗口，在 `canPan` 时交给引擎平移，窗口尺寸变化仍由 `Resized` 事件按逻辑像素持久化。
18. **剪贴板列表键盘优先（v0.5.0）**：`ClipboardView.vue` 在 window 上注册 capture 级弹层键盘处理（灯箱/文本预览，优先于 App.vue 的 Esc 返回首页）与普通级列表快捷键；列表加载时收藏优先排序（`pinned desc, createdAt desc`），标签页计数来自一次额外的全量 `clipboard_list(null, "all")`；图片尺寸由 `imageDataUrl` 解码后缓存到 `imgMeta`；鼠标点击侧栏/标签按钮后，方向键移动选中会主动 blur 非搜索框元素，避免 `button` 吞掉空格/回车。全文预览仅存内存 `textPeek`，不新增后端命令。
19. **单注册表插件框架（开源版整理）**：`plugins/registry.ts` 一处同时持有元数据、`view` 组件与 `stat` 回调，`ToolPluginId` / `RegisteredPlugin` 由 `PLUGINS` 自动推导；`App.vue` 只保留 HomeView / MarketView 两个框架分支，其余插件用 `<component :is="activePlugin.view" :key="viewKey" v-bind="activeProps">` 动态渲染（`activeProps` 仅向 clipboard / notes / translator 传递可选打开上下文，`viewKey` 在翻译预填时递增以重建视图）。首页徽标统一走 `pluginStat()`，复制与日期工具抽到 `core/actions.ts` / `core/utils.ts`，全局样式按层叠顺序拆为 `base → theme-aurora → screenshot → clipboard-viewer`，主框架不再感知任何具体工具的视图或统计逻辑。
20. **局域网快传（v0.6.0）**：采用「内嵌 HTTP 服务 + 手机免安装单页网页」而不是让手机安装 App 或经过云端：后端在 Tauri 的 tokio 运行时内用 `axum::serve(...).with_graceful_shutdown` 启动，和桌面应用共享同一份 `Store`（`AppState.quickshare: Service` 管理运行状态/配对凭据/待确认请求），因此收件即落盘并广播事件，无需额外进程或端口转发。手机端是 `include_str!` 进二进制的单文件 `mobile.html`，零外部资源、纯原生 JS 与同样本源的 `/api/v1` 通信（不开放 CORS）。配对安全模型：v0.6.0 原为二维码一次性（120s）+ 6 位配对码需电脑端确认，v0.9.0 已改为固定长期配对凭证（见第 26 条）；每设备 64 位随机令牌仅在配对成功时返回给手机、电脑只存 SHA-256 哈希并用常量时间比较；失败尝试 60 秒窗口内限 8 次。上传走 axum `Request::into_body()` 逐帧写盘，边收边校验 50 MB 上限，`.part` 完成后重命名，避免内存峰值与大文件阻塞。图片预览走独立 `qtfile` 自定义协议，只暴露图片条目。默认文件目录优先 `D:\QuickToolbox\QuickShare`（与截屏保存目录同一策略，避免占满 C 盘），可用环境变量覆盖。
21. **置顶图片窗 1:1 纯图与截屏热路径优化（v0.6.1）**：`fit_image_pin_size` 用主屏 `scale_factor` 把图片物理像素换算成逻辑窗口尺寸（`ceil(px / scale)`，超屏等比缩进屏内），使 200% 屏上 1000×600 截屏对应 500×300 逻辑窗，屏幕上与截屏原区域逐像素同大。`PinView.vue` 以 `naturalWidth / devicePixelRatio` 作为 `imgSize` 传给 `useImageViewer`，因此初始 fit=1 即显示 100%，窗口内只有图片（无标题栏 / 边框 / 画布），控制条与缩放条用绝对定位 + 悬停显示；文字便签保留原标题栏。`restore_pins` 自动把旧 ≤420×340 的图片置顶迁移到 1:1。截屏覆盖层：后端冻结帧内存快速 PNG + 按动作解码（save 不解码、pin 只读 PNG 头）；前端 `pointermove` 与 `redraw` 用 rAF 合并、缓存布局 rect、放大镜用单次 `drawImage` 最近邻放大替代 225 次 `fillRect`、去除路径阴影，鼠标热路径不再逐事件强制同步布局。
22. **截屏分层渲染与远程中转（v0.7.0）**：v0.6.1 的覆盖层在每次拖动选区时仍重绘整块 4K 透明交互 canvas 并重算边框/手柄/蒙版，实测把合成拖到 ~30 ms/帧；v0.7.0 将其拆为「静态 base canvas（永不参与交互）+ DOM 浮层（悬停窗口 / 四块暗化 / 选区框 / 8 手柄）+ 选区大小的局部标注画布 + 全屏透明事件层」，标签/放大镜改用 `translate3d`，拖动选区与标注绘制实测均 144 fps（空闲 139.6 fps）。远程中转不改变局域网默认路径，而是把「手机 → 中转站 → 电脑轮询下载」封装为可配置的第二传输模式：中转站协议与 QuickToolbox 客户端解耦（任意实现 `relay/README.md` 中 API 的服务都可替换 Cloudflare Worker），客户端轮询任务绑定 `Service.generation` 生命周期，收件复用原有收件箱/存储/通知路径，因此 UI、去重、剪贴板与备忘录联动零重复实现。
23. **汇率转换的多源回退与双层缓存（v0.8.0）**：汇率是易波动、无状态且对时延敏感的数据，因此不在前端直接 `fetch`，而由 Rust 后端统一请求三家免 Key 免费源（避免 WebView CORS 差异并复用连接），逐个失败才回退；解析函数全部纯函数化便于单测，响应统一清洗（非法代码 / 非正数丢弃、基准=1）。后端按基准货币缓存 10 分钟并支持 `force` 强制刷新与旧缓存 `stale` 兜底；前端再用 `localStorage` 缓存最近 8 个基准货币（10 分钟内直接命中，过期先展示旧值后台刷新）与最近 8 条换算记录，实现进程重启后的离线可用。默认 `from=CNY / to=USD / amount=1` 写死在视图初始状态，后续选择只在当前会话内生效，保证每次打开都符合「默认展示人民币转美元」的约定。
24. **插件收藏单一事实来源（v0.8.1）**：插件列表的权威来源只有前端 `PLUGINS` 注册表，后端 `update_settings` 不应维护 `KNOWN_PLUGINS` 之类硬编码白名单——否则每新增一个插件都可能漏改后端，导致用户点亮爱心后被静默丢弃且没有报错。现在后端只负责数据卫生（`store::sanitize_favorite_plugins`：去空白、去空、去重、保序），未知或未来插件的 id 原样保存，前端渲染侧栏 / 首页时按 `PLUGINS` 过滤，既保持扩展性又不会显示不存在的插件。新增插件接入清单中因此只剩前端的 `registry.ts`（以及可选的默认收藏同步）。
25. **手动启动显示主窗，开机自启静默驻留（v0.8.2）**：低内存启动与「双击可执行文件要看到窗口」并不矛盾，关键是区分启动来源。单实例插件的回调只在已有实例时触发，不能依赖第二次启动来打开首实例窗口；因此自启注册时显式附加 `--autostart`，`setup` 末尾按命令行是否包含该参数决定：无参数 → `show_main()`；有参数 → 保持托盘静默（不创建 WebView）。用户已有旧版无参数 Run 值时，启动时按 `settings.autoStart` 重写一次注册表完成迁移。
26. **快传常连：固定域名 + 持久配对凭证 + 手机自动重连（v0.9.0）**：此前导致「电脑重启 / 过一阵手机就断连」的三个根因——① 路由器 DHCP 会改写电脑局域网 IP，手机书签 / 页面旧地址失效且 `localStorage` 会话按 origin 隔离，换 IP 等于重新配对；② 二维码 / 配对码每 120 秒轮换，旧码 / 收藏的链接立即作废；③ 手机页遇到网络失败只跳回配对页或静默吞错，且没有请求超时，电脑关机时页面长时间假装「已连接」。v0.9.0 分别用 mDNS 固定域名 `quicktoolbox.local`（手机固定 origin，IP 变化无感）、持久 `pairSecret`/`pairCode`（显式「重置」才换，保留每设备独立令牌）、手机页会话保持 + 3.5 秒超时 + 轮询自动重连解决；固定链接重开先 `ping` 复用会话，避免重复设备记录。仍保留 IP 回退与主机名不可用时的降级路径；需要外网常连时仍可部署远程中转作为补充方案。

## 7. 插件机制：如何新增一个插件

当前插件为**单注册表驱动 + 本地插件市场收藏**（视图组件与元数据一起登记在 `PLUGINS`，编译进同一个小体积前端包，本地即用、零加载开销；市场不联网，爱心收藏写入 `settings.favoritePlugins`，首页与侧栏只展示收藏项，未收藏的留在市场随时可加回）。共 11 个内置插件（core 4：剪贴板 / 备忘录 / 翻译 / 截屏；tool 6：汇率转换 / 计算器 / 时间戳 / 编解码 / JSON / 密码；network 1：快传），`PluginGroup = "core" | "tool" | "network"`，`GROUP_META.tool` 标题为「实用小工具」（含需要联网的汇率转换），`DEFAULT_FAVORITES = ["clipboard","notes","translator","screenshot"]`；`ToolPluginId` 与 `RegisteredPlugin` 均由 `PLUGINS` 自动推导。

**纯前端插件的接入只有两步：**

1. 新建 `src/plugins/<name>/<Name>View.vue`（根节点 `.view.tool-view`，复用 `copyWithToast` / `core/utils` / 公共样式与设计令牌，私有样式写 `<style scoped>`）；
2. 在 `src/plugins/registry.ts` 中 import 视图并追加一条 `PluginMeta`：`id / name / tagline / description / icon / accent / group / view`，可选 `stat`（字符串或 `(stats) => string`，用于首页卡片徽标）。

`App.vue` 通过 `<component :is="activePlugin.view">` 动态渲染，`HomeView` / `MarketView` / `types.ts` 均不需要改动；如需新图标，在 `src/components/icons.ts` 增加 `IconName` 与 `ICON_PATHS` 即可；如需默认进入主菜单，同步更新 `DEFAULT_FAVORITES` 与 `store.rs::default_favorite_plugins()`。完整步骤与 AI 提示词见 `docs/ADD_PLUGIN.md`。

**需要后端能力时再补：**

1. 在 `src-tauri/src/` 新建模块实现命令，并在 `lib.rs` 的 `generate_handler!` 中登记；
2. 在 `src/core/api.ts` 增加类型化封装，`src/core/types.ts` 增加类型；持久化字段加到 `store.rs` 的 `DataFile` / `Settings` 并带 `#[serde(default)]`；
3. 如需托盘入口，在 `lib.rs::build_tray` 中加一个菜单项并 `navigate(app, "<id>")`；如需首页统一搜索直达该工具，在 `HomeView.vue` 的 `rows` 计算属性中增加对应动作行（参考计算器与时间戳）。

> 这样保证插件与宿主共享同一个 WebView、同一套设计系统与同一份数据文件，安装包只有几 MB。
> 后续若需要「第三方插件市场」，可在 `core/` 之上抽象 `PluginManifest` 与动态加载层，现有内置插件可作为内置插件保持不动。

## 8. 质量保障

- `npm run typecheck`：`vue-tsc --noEmit`，`strict` + `noUnusedLocals` + `noUnusedParameters`
- `cargo test`（`src-tauri`）：27 个用例 —— `store.rs` 8 个（摘要折叠截断、文本去重置顶、收藏保留 + 图片孤儿回收、翻译历史去重截断、存储往返与默认设置、默认收藏插件、主菜单收藏清洗并保留任意新插件 id、损坏回退），`lib.rs` 2 个（`--autostart` 参数识别、手动启动无自启参数），`currency.rs` 5 个（货币代码校验、open.er-api / Frankfurter / currency-api 解析与异常分支、空汇率拒绝），`translate.rs` 5 个（语种检测、彩云方向与响应解析、百度签名与响应解析），`quickshare::tests` 5 个（文件名清洗与路径穿越、MIME/图片识别、链接/文字分类与 URL 校验、列表裁剪保留置顶并回收孤儿文件、令牌随机性与常量时间比较），`quickshare::relay::tests` 1 个（中转站地址规范化与非法协议/凭据拒绝），`clipboard::tests` 1 个（图片置顶 1:1 逻辑尺寸与超屏约束）
- 真机验收覆盖：双击 Ctrl 开关 / 内存释放 / 再次重建、快捷键录制与组合键切换、开机自启注册表同步、插件市场爱心收藏与恢复默认、剪贴板图片记录与灯箱预览、彩云小译默认翻译、首页算式即时计算、新工具视图；**v0.4.0 截屏全链路**（热键开/关/再开、窗口悬停识别与单击选窗、框选/手柄缩放/移动、放大镜 HEX、八种标注、调色盘与粗细、撤销重做、Enter 复制入历史、Ctrl+P 置顶、Ctrl+S 居中另存到默认目录、延时倒计时与 Esc 取消）；**v0.5.0 剪贴板体验**（列表 ↑↓/空格/Enter/Ctrl+1~9/Ctrl+D/Delete/Ctrl+F、文本全文预览、灯箱滚轮指针锚点缩放 89%→168%、拖动边界平移、适应↔1:1、多图切换、置顶图片窗滚轮 41%→77%、放大拖动平移、适应态拖动整窗、8 向把手 746×535→626×445 后自动重适应 32%、重启恢复、双击切换）；**v0.6.0 快传全链路**（PC 端 WebView2 远程调试 + HTTP 安全/上传/下载 + 无头 Chromium 模拟手机 + 一次性配对链接 + 重启自动恢复，详见 `CHANGELOG.md` 0.6.0）；**v0.6.1 置顶与截屏性能**（截屏 500×300 CSS 选区 → 置顶窗 500×300 逻辑 / 1000×600 物理像素 1:1 贴齐无标题栏、hover 控制条、剪贴板图片置顶同样 1:1、矩形标注 + Ctrl+Z、放大镜、Ctrl+C 入历史；冷/热截屏打开 653→362 ms / 447→249 ms）；**v0.7.0 截屏分层与远程中转**（框选拖动 31→144 fps；27 项覆盖层回归含 DOM 蒙版/8 手柄/移动缩放/局部标注画布/文字/置顶导出像素采样/Ctrl+C 入历史；远程中转 31 项链路含 2.3 MB 图片逐字节下载、远端条目与 blob 清理、PC 端远程页签 / 刷新换房 / 停用、换房后轮询继续收件、错误密钥提示；无头 Chrome 390×844 手机上传页 8 项含链接发送与文件上传「已送达」）；**v0.8.0 汇率转换**（19 项 E2E：插件市场添加并打开、默认 CNY→USD 金额 1、结果与后端一致、正反向汇率/来源/更新时间、12 个热门货币与无布局溢出、金额 100 与快捷 1,000、互换与换回、目标/基准搜索选择器、EUR 基准实时拉取、热门行切换目标、复制结果入历史与历史复用、手动刷新、localStorage 持久化、零 JS 异常）；**v0.8.1 主菜单收藏修复**（点亮汇率转换爱心后 `get_settings().favoritePlugins` 持久化包含 `currency`、左侧栏与首页卡片出现、重载页面后仍保留、再次点击可正确移出，零 JS 异常）；**v0.8.2 启动弹窗**（无参数手动启动主窗口可见、`--autostart` 启动仅托盘无 WebView、静默驻留状态下再次双击弹出主窗口、旧 Run 注册表值自动迁移为带 `--autostart`）；**v0.9.0 快传常连**（36 项 E2E：mDNS 固定域名解析到 WLAN IP、固定二维码 / 配对链接可复用、固定配对码电脑确认、无头 Chrome 通过 `quicktoolbox.local` 自动配对、重开固定链接复用会话不重复新增设备、真实结束电脑端进程后手机显示「重连中…」、重启应用后同端口 / 同固定地址 / 同配对码恢复且手机自动「已连接」并继续发送、重置配对码后旧链接 401 而已配对设备仍有效，零主界面 / 手机页 JS 异常）
- 截屏相关缓存（v0.6.1 起）：冻结帧不再落盘，由 `ShotSession.frames: Vec<Vec<u8>>` 以快速 PNG（fdeflate `Fast` + 固定 `Up` 滤波）常驻内存，经 `qtshot://<token>/mon<idx>.png` 回传；会话结束随 `SESSION` 释放，无 `%TEMP%` 残留。`ShotSession` 只保存 token / frames / monitors / windows / mode / cursor_monitor。
- 前端无任何第三方 UI / 图标 / 状态库依赖（运行时仅 `vue` + `@tauri-apps/api`）
- Rust 侧 release 构建开启 `lto`、`codegen-units=1`、`opt-level="s"`、`strip`，减小产物体积