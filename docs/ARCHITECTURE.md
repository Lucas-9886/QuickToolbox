# QuickToolbox 架构设计

> 目标：做一个「本地可用、足够轻量、照着 uTools 形态来」的效率工具箱。
> 核心是三个插件：剪贴板（含置顶到桌面、图片放大预览）、备忘录、翻译（国内免费源优先）；
> 另有计算器、时间戳、编解码、JSON、密码生成 5 个离线小工具。除翻译外全部离线运行。

## 1. 总览

```
┌────────────────────────────── 主进程 (Rust / Tauri 2) ──────────────────────────────┐
│                                                                                     │
│  lib.rs                                                                              │
│   ├─ 全局快捷键（tauri-plugin-global-shortcut）  Alt+Q → toggle_main()             │
│   ├─ 系统托盘（TrayIconBuilder + Menu）  左键切换显示；菜单直达插件 / 退出            │
│   ├─ 单实例（tauri-plugin-single-instance）  再次启动 → 唤起已有窗口                  │
│   ├─ 窗口事件（on_window_event）                                                     │
│   │    · main 失焦 → hide（设置可关，dev 模式不触发）                                  │
│   │    · pin-* Moved/Resized → 持久化窗口位置尺寸                                     │
│   │    · pin-* Destroyed → 清理置顶记录                                               │
│   ├─ clipboard.rs   轮询线程 350ms  →  record_text / record_image  →  广播事件         │
│   │                 命令：list / copy / copy_text / delete / clear / set_pinned …      │
│   │                 置顶窗：create_pin_window / restore_pins / pin_* 命令            │
│   ├─ notes.rs       命令：notes_list / note_create / note_update / note_delete …      │
│   ├─ translate.rs   命令：translate / translate_history_list / translate_history_clear│
│   └─ store.rs       Mutex<Store>，data.json 原子写，images/<id>.png                   │
│                                                                                     │
└──────────────────────────── IPC：invoke(command) / emit(event) ───────────────────────┘
                                         ▲
┌────────────────────────────────────────┴──────────────────────────────────────────────┐
│                         渲染进程（WebView2 · Vue 3 + TS + Vite）                       │
│                                                                                       │
│  App.vue                                                                              │
│   ├─ 通过窗口 label（pin-*）识别桌面便签窗 → PinView；否则主面板外壳                  │
│   ├─ 左侧栏（首页 / 剪贴板 / 备忘录 / 翻译 / 计算器 / 时间戳 / 编解码 / JSON / 密码 / 设置）│
│   ├─ 视图路由：HomeView / ClipboardView / NotesView / TranslateView / 5 个离线小工具   │
│   ├─ 全局键盘：Esc 关闭弹窗 → 返回首页 → 收起窗口                                      │
│   └─ 监听事件 "navigate"（托盘菜单触发跳转）                                           │
│                                                                                       │
│  core/api.ts   所有 invoke 命令的唯一封装（类型安全）                                  │
│  core/types.ts 与 Rust serde camelCase 结构一一对应                                    │
│  plugins/registry.ts  插件元数据注册表（8 个插件）                                     │
│  plugins/calculator/eval.ts  算式求值器（递归下降，首页统一搜索共用）                   │
│  plugins/{timestamp,codec,json,password}  纯前端离线工具（无需后端命令）               │
└───────────────────────────────────────────────────────────────────────────────────────┘
```

## 2. 窗口模型

| label | 尺寸 | 属性 | 用途 |
| --- | --- | --- | --- |
| `main` | 920×620（不可缩放） | 无边框、透明、置顶、跳过任务栏、启动隐藏、居中 | 主面板（启动器 + 插件视图） |
| `pin-<pinId>` | 默认 360×260（可缩放、最小 200×120） | 无边框、透明、跳过任务栏、可切换总在最前 | 剪贴板条目置顶便签窗 |

- 所有窗口加载同一份前端；`pin-*` 不靠 URL 传参，前端通过窗口 label（`pin-<pinId>`，`getCurrentWindow().label`）识别并进入 `PinView`。
- 主面板与便签窗均使用 `transparent + decorations(false)` 的自绘圆角外壳。
- 权限在 `src-tauri/capabilities/default.json` 中声明，作用窗口为 `main` 与 `pin-*`；创建/销毁/定位窗口全部在 Rust 端完成，前端不直接操作窗口句柄。
- 置顶窗位置以**物理像素**、尺寸以**逻辑像素**保存在 `PinEntry`，`Moved`/`Resized` 事件触发时落盘，应用重启后（延迟到事件循环启动，在独立线程中）`restore_pins()` 自动恢复。

## 3. 数据模型（`%APPDATA%\com.quicktoolbox.desktop\data.json`）

```jsonc
{
  "settings": {
    "hotkey": "Alt+Q",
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
  ]
}
```

- 所有字段带 `#[serde(default)]`，新增字段向后兼容；文件损坏时回退为空数据。
- 写入：`data.json.tmp` → `fs::rename` 原子替换。
- 图片：剪贴板图片以 PNG 存于 `images/<itemId>.png`；条目被清理/删除时同步删除文件。
- 前端展示图片通过命令 `get_image_data_url(item_id)` 读取为 `data:image/png;base64,…`，无需开启 asset 协议。

## 4. 命令契约（`invoke`）

> JS 端参数使用 camelCase，Tauri 自动映射到 Rust 的 snake_case 参数；以下列出 Rust 侧命令名。

### 通用
| 命令 | 参数 | 返回 | 说明 |
| --- | --- | --- | --- |
| `get_settings` | – | `Settings` | 读取设置 |
| `update_settings` | `settings: Settings` | `Settings` | 保存设置；若快捷键变化会先注册新键再注销旧键，失败时旧键保持可用 |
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

### 翻译
| 命令 | 参数 | 返回 | 说明 |
| --- | --- | --- | --- |
| `translate` | `text, from?, to?` | `TranslateResult` | `from/to` 为空或 `auto` 时自动检测语言并决定译入语（中→英、英→中） |
| `translate_history_list` | – | `TranslateHistoryItem[]` | 最多 30 条 |
| `translate_history_clear` | – | – | 清空历史 |

## 5. 事件契约（Rust → 前端）

| 事件 | 载荷 | 监听方 | 含义 |
| --- | --- | --- | --- |
| `clipboard-changed` | – | `ClipboardView` | 剪贴板历史有新增/删除/清空，重新拉取列表（250ms 防抖） |
| `navigate` | `"clipboard" \| "notes" \| "translator"` | `App.vue` | 托盘菜单要求跳转到指定插件 |

## 6. 关键设计决策

1. **为什么剪贴板用 350ms 轮询而不是 Hook？**
   Windows 剪贴板监听链（`SetClipboardViewer`/`AddClipboardFormatListener`）需要窗口消息循环，在 Tauri 里要额外写 Win32 消息钩子；轮询实现简单、稳定、跨平台，350ms 延迟对“复制后马上呼出面板”无感。`arboard` 读取 + `DefaultHasher` 哈希去重，CPU 开销可忽略。
2. **去重哈希的双向维护**：`clipboard_copy` 写回剪贴板时同步更新 `last_*_hash`，轮询线程看到同样内容直接跳过；`copy_text`（翻译结果 / 便签复制）故意不更新哈希，让内容正常进入历史。
3. **文本优先读取**：剪贴板有文本时不再读取位图，避免每次轮询复制大图；图片仅在无文本时读取，并用原始 RGBA 哈希去重。
4. **存储用单 JSON 而非 SQLite**：数据体量小（上限 500 条文本 + 图片文件外置），单文件原子写便于备份/迁移、零 native 编译依赖；数据模型层（`store.rs`）接口独立，未来需要可无缝换 SQLite。
5. **翻译引擎可插拔（国内优先）**：`translate_provider` 选择引擎；`auto` 依次尝试 彩云小译（国内直连，免 Key 测试 Token，可配置正式 Token）→ Google（公共接口，免 Key）→ MyMemory（免 Key 兜底），失败自动降级并把各引擎错误合并反馈；另有 百度翻译开放平台（国内，AppID + 密钥，免费额度）、DeepL、OpenAI 兼容大模型（设置页内置 智谱 GLM-4-Flash / 硅基流动 Qwen / DeepSeek / Ollama 本地 预设）。彩云小译仅支持中英互译方向（`auto2zh` / `zh2en`）。
6. **置顶窗与条目解耦**：`PinEntry` 引用 `itemId`，一条剪贴板可以置顶为一个独立便签窗；条目被删除时联动关闭对应窗口，应用重启时按持久化的位置尺寸恢复。
7. **窗口命令必须 async**：`WebviewWindowBuilder::build()`、`primary_monitor()`、`set_size/set_position` 等会同步等待事件循环处理，如果在主线程同步命令里调用会**死锁**（窗口只剩白色空壳）。因此 `clipboard_pin_to_desktop`、`pin_close`、`pin_set_always_on_top`、`hide_main` 等都声明为 `async fn`（Tauri 在异步线程池执行）；`restore_pins()` 则在独立线程中延迟 500ms 执行。
8. **快捷键热切换与回退**：默认 `Alt+Q`（避开 uTools 等占用的 `Alt+Space`）。`register_hotkey` 先 `register(new)` 成功后才 `unregister(old)`，失败（被占用/非法）时保持旧键继续可用，设置不落盘并回报错误；启动时若保存的快捷键不可用，按 `Alt+Q → Ctrl+Alt+Space → Alt+Space → Ctrl+Shift+Space` 依次回退，全部被占用时仍可用托盘图标左键打开面板。

## 7. 插件机制：如何新增一个插件

当前插件为**静态注册**（编译进同一个小体积前端包，本地即用、零加载开销）。纯前端工具（计算器 / 时间戳 / 编解码 / JSON / 密码）不需要任何 Rust 命令；需要后端能力的插件再补第 1、2 步：

1. （可选）在 `src-tauri/src/` 新建模块实现命令，并在 `lib.rs` 的 `generate_handler!` 中登记；
2. （可选）在 `src/core/api.ts` 增加类型化封装，`src/core/types.ts` 增加类型；
3. 在 `src/plugins/<name>/` 编写视图组件（`.view` 布局，参考现有插件；共享样式见 `global.css` 的「小工具公共样式」）；
4. 在 `src/plugins/registry.ts` 的 `PLUGINS` 中登记元数据（id / 名称 / 图标 / 主色）；
5. 在 `App.vue` 的侧栏与视图路由中挂载（`rail` 自动遍历 `PLUGINS`，只需补一个 `v-else-if`）；
6. 如需托盘入口，在 `lib.rs::build_tray` 中加一个菜单项并 `navigate(app, "<id>")`；
7. 如希望首页统一搜索直达该工具，在 `HomeView.vue` 的 `rows` 计算属性中增加对应动作行（参考计算器与时间戳）。

> 这样保证插件与宿主共享同一个 WebView、同一套设计系统与同一份数据文件，安装包只有几 MB。
> 后续若需要「第三方插件市场」，可在 `core/` 之上抽象 `PluginManifest` 与动态加载层，现有内置插件可作为内置插件保持不动。

## 8. 质量保障

- `npm run typecheck`：`vue-tsc --noEmit`，`strict` + `noUnusedLocals` + `noUnusedParameters`
- `cargo test`（`src-tauri`）：11 个用例 —— `store.rs` 6 个（摘要折叠截断、文本去重置顶、收藏保留 + 图片孤儿回收、翻译历史去重截断、存储往返、损坏回退），`translate.rs` 5 个（语种检测、彩云方向与响应解析、百度签名与响应解析）
- 真机验收覆盖：剪贴板图片记录与灯箱预览、彩云小译默认翻译、首页算式即时计算、新工具视图
- 前端无任何第三方 UI / 图标 / 状态库依赖（运行时仅 `vue` + `@tauri-apps/api`）
- Rust 侧 release 构建开启 `lto`、`codegen-units=1`、`opt-level="s"`、`strip`，减小产物体积