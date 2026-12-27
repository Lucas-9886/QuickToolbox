# QuickToolbox

**A local-first, AI-extensible desktop toolbox framework for small everyday tools.**

English | [简体中文](README.zh-CN.md)

[![Version](https://img.shields.io/badge/version-0.9.0-6c8cff)](CHANGELOG.md)
[![Platform](https://img.shields.io/badge/platform-Windows%2010%2F11-0078D6)](#)
[![Tauri](https://img.shields.io/badge/Tauri-2.x-24C8DB)](https://tauri.app)
[![Vue](https://img.shields.io/badge/Vue-3.x-42b883)](https://vuejs.org)
[![TypeScript](https://img.shields.io/badge/TypeScript-5.x-3178C6)](https://www.typescriptlang.org)
[![License](https://img.shields.io/badge/license-MIT-green)](LICENSE)

<img src="docs/screenshots/home.png" alt="QuickToolbox home screen" width="880" />

QuickToolbox is **a framework first, a toolbox second**. The host shell handles everything a desktop launcher needs—a summon hotkey, tray, low-memory lifecycle, unified search, settings, plugin market, and the Aurora Glass design system—while each tool is an isolated plugin behind a single registry manifest.

Eleven built-in tools ship out of the box as a starter kit and reference implementations. Adding your own tool takes **one Vue view + one registry entry**; you can hand the requirement to an AI coding agent and have it wired into the project directly.

## Why QuickToolbox

- **Framework-first plugin architecture** — a single `PLUGINS` registry drives sidebar entries, home cards, the plugin market, live stat badges and dynamic view rendering. Pure frontend tools need **zero Rust**; backend tools add a Rust module and a typed `api.ts` wrapper.
- **AI-ready extension workflow** — a clear plugin contract plus a copy-paste prompt template in [docs/ADD_PLUGIN.md](docs/ADD_PLUGIN.md) let Claude Code, Codex, Cursor, Copilot or any local AI agent add a tool safely.
- **Local-first and private** — clipboard history, notes, translation history and settings live in a local `data.json`. No account, no telemetry; built-in tools work offline, with only three opt-in network features: translation, currency rates (cached for offline reuse), and the optional QuickShare relay. QuickShare works directly on your LAN by default, and adds an optional self-hosted relay (single-file Cloudflare Worker + R2 template in `relay/`) only when you configure it for mobile-network transfers.
- **Small and fast** — Tauri 2 + system WebView2, ~2.4 MB installer (~6.2 MB portable exe). The main window is created on demand and released about 3 seconds after hiding, keeping idle memory around 15–30 MB.
- **Keyboard-first and non-intrusive** — double-tap `Ctrl` to summon by default (no global hotkey conflict with uTools or other launchers); every list supports arrow keys, Enter and shortcuts; a full keyboard workflow is available for clipboard, image viewer and screenshot editing.
- **Aurora Glass design system** — layered glass cards, aurora gradients, subtle noise texture and consistent design tokens shared by the shell and every plugin.

## Built-in Tools

| Plugin | Group | Capabilities |
| --- | --- | --- |
| **Screenshot** | Core | Native local capture: freeze-frame region selection; hover to highlight real windows with title & size, click to capture the whole window; 8-handle resize/move; magnifier with HEX color + pixel coordinates; rect / ellipse / arrow / pen / highlighter / mosaic / text / step counter, 8 colors + custom, 3 stroke widths, undo/redo; `Enter` copy (also added to clipboard history), `Ctrl+S` save PNG, `Ctrl+P` pin to desktop at the exact captured screen size (1:1 pure image, no canvas); full screen, 3/5 s delay, global hotkey and tray entry; frozen frames stay in memory as fast PNGs (no temp files); flicker-free DOM masks/selection/handles + a selection-sized annotation canvas + rAF-coalesced input (144 fps selection drag) |
| **Clipboard** | Core | Records text/image history; keyboard-first: `↑/↓` select, `Enter` copy, `Space` preview, `Ctrl+1…9` quick copy, `Ctrl+D` favorite, `Del` delete, `Ctrl+F` search; tab counts, favorites pinned first, real image dimensions; image lightbox with pointer-anchored zoom, bounded pan + inertia, fit ↔ 1:1, multi-image navigation; pin as a frameless desktop note; pinned **images** open as a 1:1 pure-image window at their original on-screen size (no title bar, border or empty canvas — controls float in only on hover) with zoom/pan/drag-window/resize handles and restored position & size |
| **Notes** | Core | Create / edit / delete / pin; 450 ms debounced autosave; local search; persisted locally |
| **Translator** | Core | Auto zh ⇄ en direction; China-friendly free sources first: Caiyun → Google → MyMemory fallback; optional Baidu Translate (free quota), DeepL, OpenAI-compatible LLM (built-in presets for Zhipu GLM-4-Flash / SiliconFlow Qwen / DeepSeek / Ollama); history and one-click copy |
| **QuickShare** | Network | LAN transfer between phone and PC with **no app install on the phone**: embedded HTTP server + responsive web page; **fixed long-lived QR/link** on the mDNS host `http://quicktoolbox.local:<port>` (works across PC reboots and LAN IP changes) plus a **fixed 6-digit code** confirmed on the PC (both stay valid until you press **重置**); phone page keeps its session and **auto-reconnects** through PC reboots/sleep with a live “重连中…” → “已连接” status; send links/text/images/files from phone → PC, and text/links/files from PC → phone; streamed raw uploads up to 50 MB with progress; desktop inbox with filters, image lightbox, copy to clipboard history, save to Notes, save-as, pin and cleanup; per-device tokens stored as SHA-256 hashes, 8 failed pairings/min rate limit, filename sanitization; optional **Remote Relay** mode for mobile data / other networks: self-hosted Cloudflare Worker + R2 template in `relay/`, 24 h QR room, streamed uploads, background PC polling, immediate relay-side deletion after receipt |
| **Currency** | Tool | Defaults to **CNY → USD**; 32 common currencies with searchable pickers; live mid-market rates with three free no-key providers (open.er-api.com → Frankfurter/ECB → currency-api/jsDelivr fallback); swap, quick amounts (1 – 100,000), 12-currency popular table, direct & inverse rate, `Enter` / button copy result, copy rate, last-8 conversion history; 10-minute memory cache + localStorage offline fallback with stale badge and manual refresh |
| **Calculator** | Tool | `+ − × ÷ ^ ( ) %`, `pi`/`e`, `sqrt sin cos tan ln log abs round`, implicit multiplication; instant results; works directly in the home search box |
| **Timestamp** | Tool | Unix seconds / milliseconds ↔ local time, with UTC, ISO 8601, weekday and one-click copy |
| **Codec** | Tool | Base64 (UTF-8 safe, URL-safe and missing padding supported) and URL encode/decode, with reverse-swap |
| **JSON** | Tool | Format (2/4 spaces/Tab), minify, syntax validation with line/column error hints, entirely local |
| **Password** | Tool | Length 8–64, upper/lower/digits/symbols, exclude ambiguous characters; `crypto.getRandomValues` + rejection sampling, live strength & entropy meter |

**Shell capabilities:** double-tap `Ctrl` / custom hotkey summon, tray menu, hide on blur, launch at login, low-memory mode, unified search (clipboard / notes, live math, timestamp preview, translate, new note), and the plugin market (click the heart to add/remove tools from the main menu; home cards and sidebar stay in sync).

## Screenshots

| QuickShare workbench (LAN) | Phone web app (LAN) | Phone web app (relay) |
| --- | --- | --- |
| ![](docs/screenshots/quickshare.png) | ![](docs/screenshots/quickshare-mobile.png) | ![](docs/screenshots/quickshare-relay-mobile.png) |

| Clipboard (keyboard-first) | Image lightbox | Pinned image window (1:1) |
| --- | --- | --- |
| ![](docs/screenshots/clipboard.png) | ![](docs/screenshots/clipboard-lightbox.png) | ![](docs/screenshots/pin.png) |

| Screenshot workbench | Annotate while capturing | Delayed capture countdown |
| --- | --- | --- |
| ![](docs/screenshots/screenshot.png) | ![](docs/screenshots/screenshot-overlay.png) | ![](docs/screenshots/screenshot-countdown.png) |

| Plugin market | Settings | Translator |
| --- | --- | --- |
| ![](docs/screenshots/market.png) | ![](docs/screenshots/settings.png) | ![](docs/screenshots/translate.png) |

| Notes | Calculator | Timestamp |
| --- | --- | --- |
| ![](docs/screenshots/notes.png) | ![](docs/screenshots/calculator.png) | ![](docs/screenshots/timestamp.png) |

| Codec | JSON | Password generator |
| --- | --- | --- |
| ![](docs/screenshots/codec.png) | ![](docs/screenshots/json.png) | ![](docs/screenshots/password.png) |

| Currency converter (default CNY → USD) |
| --- |
| ![](docs/screenshots/currency.png) |

## Plugin Framework: Add a Tool by Asking AI

QuickToolbox is not a set of hard-coded pages. It is a **host shell + plugin manifest**:

```text
┌──────────────────────── Host shell (built once) ─────────────────────────┐
│  App.vue · plugins/registry.ts · HomeView · MarketView · SettingsModal    │
│  sidebar / home cards / market hearts / unified search / low-memory mode  │
│  tray & hotkey / Aurora Glass design system                               │
└───────────────────────────────────┬───────────────────────────────────────┘
                                    │  PLUGINS: PluginMeta[]  (with `view`)
        ┌───────────────────────────┼────────────────────────────┐
        ▼                           ▼                            ▼
  plugins/clipboard            plugins/screenshot           plugins/<your-tool>/
  Vue view + Rust commands     overlay + native capture     XxxView.vue (+ optional xxx.rs)
```

A pure frontend tool needs only **two things**:

1. `src/plugins/<id>/<Name>View.vue` — the UI and behavior (copy `src/plugins/codec/CodecView.vue` as a starting point).
2. One entry in `src/plugins/registry.ts` — import the view and add `id`, `name`, `tagline`, `description`, `icon`, `accent`, `group`, `view` and optional `stat`.

Everything else is derived automatically: the `ToolPluginId` union comes from `PLUGINS`, `App.vue` renders the active plugin via `<component :is="activePlugin.view">`, the sidebar and home cards iterate `PLUGINS` filtered by favorites, the market groups them via `GROUP_ORDER` / `GROUP_META`, and card stat badges come from the optional `stat` field. `HomeView` and `MarketView` do not need to be touched. If you need a new icon, add it to `src/components/icons.ts`; otherwise reuse an existing icon.

For tools that need filesystem, system APIs, network calls or native windows, add `src-tauri/src/<id>.rs`, register commands in `lib.rs::generate_handler!`, and wrap them in `src/core/api.ts` with typed functions. Shared interaction helpers such as `copyWithToast()` (`src/core/actions.ts`) and date/text helpers (`src/core/utils.ts`) keep plugin code short and consistent.

### Let AI write the next tool in three steps

1. Clone this repository and open the folder in an AI coding agent that can edit files and run a terminal (Claude Code, Codex CLI, Cursor, GitHub Copilot, Cline, Trae, etc.).
2. Paste the prompt below and replace the requirements section.
3. Let it run `npm run typecheck` and `.\scripts\check.ps1`; when green, open the Plugin Market and click the heart on the new tool.

```text
You are working in the QuickToolbox repository: a local-first desktop toolbox framework built with
Tauri 2 (Rust) + Vue 3 + TypeScript + Vite. The shell owns sidebar/home/plugin market/settings/
tray/global hotkey/low-memory behavior. Tools are plugins in src/plugins/<id>/ and are registered
in src/plugins/registry.ts with a `view` component; the shell renders them dynamically.

[Task]
Add a new plugin "<Tool Name>" (id: <kebab-case-id>) to the "tool" (practical utilities) group.

[Requirements]
- <1–5 bullets: input, output, core interactions, edge cases>
- <Does it need local persistence, filesystem, system APIs, or network? >

[Read these first]
- docs/ADD_PLUGIN.md and docs/ARCHITECTURE.md
- src/plugins/registry.ts, src/App.vue, src/core/actions.ts, src/core/utils.ts, src/core/api.ts
- src/plugins/codec/CodecView.vue (pure frontend reference)

[Constraints]
1. Add `src/plugins/<id>/<Name>View.vue` and register it in src/plugins/registry.ts (with `view`,
   optional `stat`). Do not modify App.vue / HomeView.vue / MarketView.vue / types.ts for routing
   or stats unless absolutely required. Reuse an existing icon from src/components/icons.ts, or add
   one new icon there if needed.
2. Keep pure frontend logic in the Vue view (0 lines of Rust). If a backend is required, add
   src-tauri/src/<id>.rs, register commands in lib.rs::generate_handler!, wrap them in
   src/core/api.ts, and add #[serde(default)] persisted fields with tests.
3. Local-first: no telemetry, no uploading user input, no external CDN/fonts/images; avoid new
   dependencies unless clearly justified.
4. Match Aurora Glass: use shared classes (.view.tool-view, .tool-bar, .tabs/.tab, .btn-primary,
   .btn-ghost, .tool-input, .tool-pane …) and design tokens; component styles go in <style scoped>.
   Reuse copyWithToast / core/utils helpers instead of duplicating try/catch or formatting code.
5. Keyboard accessible; empty/invalid inputs show clear inline or toast errors.
6. Do not touch unrelated files or change existing plugin behavior.

[Verification]
Run and make sure these pass:
- npm run typecheck
- .\scripts\check.ps1
(On non-Windows without PowerShell: npm run typecheck && npm run build, then cargo test --lib in src-tauri)
Finish with: changed files, behavior summary, manual test steps, and any unverified risks.
```

The full walkthrough, backend integration steps, sample requirements and review checklist are in **[docs/ADD_PLUGIN.md](docs/ADD_PLUGIN.md)**.

> The built-in **Plugin Market is a local catalog** compiled into the app—offline, zero load overhead, and the heart controls whether a tool is shown in the main menu. It is not an online third-party store. See `docs/ROADMAP.md` for the long-term dynamic plugin plan.

## Quick Start

**Prerequisites:** Windows 10/11 (WebView2), Node.js ≥ 20, Rust stable (`x86_64-pc-windows-msvc`), and Visual Studio Build Tools with the C++ workload.

```powershell
git clone https://github.com/Lucas-9886/QuickToolbox.git
cd QuickToolbox

npm install            # install frontend dependencies
npm run tauri:dev      # dev mode (hot reload, compiles debug Rust)
npm run typecheck      # vue-tsc type check
.\scripts\check.ps1    # quality gate: typecheck + frontend build + Rust tests

npm run tauri:build    # release build: portable exe + NSIS installer
```

Build outputs:

- Portable executable: `src-tauri\target\release\quick-toolbox.exe`
- Installer: `src-tauri\target\release\bundle\nsis\QuickToolbox_<version>_x64-setup.exe`

`.\scripts\check.ps1` is a PowerShell script. In other terminals run `npm run typecheck`, `npm run build`, and `cd src-tauri && cargo test --lib` separately.

## Usage & Shortcuts

| Scenario | Action |
| --- | --- |
| Summon / hide the panel | Double-tap `Ctrl` by default (Settings → Summon & Window to record any combo or switch to Double Alt / Shift); `Esc` goes back one level and hides at home |
| Plugin market / main menu | Heart icon in the sidebar or tray context menu; click the heart on a card to add/remove it from the main menu; "Reset default" returns to Clipboard / Notes / Translator / Screenshot |
| Launch at login / low memory | Settings → Startup & Performance; "release UI memory after hiding" is on by default (WebView is released ~3.2 s after hiding and rebuilt on next summon) |
| Unified home search | Type to match clipboard / notes, evaluate math inline, preview Unix timestamps, translate a sentence, or create a note; `↑/↓` select, `Enter` run, `Esc` clear / back |
| Clipboard keyboard | `↑/↓` (`Home/End`) select, `Enter` copy, `Space` preview (image lightbox / full text preview), `Ctrl+1…9` copy the first nine, `Ctrl+D` favorite, `Delete` remove, `Ctrl+F` or `/` search; inside the search box `↑/↓` moves, `Enter` copies, `Esc` clears / blurs |
| Image lightbox | Click a thumbnail or press `Space`; mouse wheel / pinch zooms around the pointer; drag to pan when zoomed; `Fit` ↔ `1:1` (double-click, `0`/`1`/`+`/`-`); `←/→` or side buttons switch images; `Ctrl+C` copy, `Ctrl+P` pin, `Esc`/`Space`/click outside closes |
| Pinned image window | Opens at its exact on-screen size (1:1) as a pure image window — no title bar, border or extra canvas; text pins keep the framed note. Hover to reveal floating controls (always-on-top, copy, close, zoom bar and resize handles); wheel zoom around pointer; drag to pan when zoomed, drag the image itself to move the window when not zoomed; double-click toggles Fit ↔ 1:1; `+/-/0/1` zoom; position and size are remembered (oversized images are clamped to the monitor). |
| Screenshot | Global `Ctrl+Alt+A` (recordable or disable in Settings) or tray / workbench entry. Hover a window to highlight it, click to capture whole window; drag for region; move pointer for magnifier HEX & coordinates; annotation tools `V R E A P H M T N`; `Ctrl+Z` / `Ctrl+Shift+Z` undo/redo; `Enter` copy, `Ctrl+S` save PNG, `Ctrl+P` pin to desktop; `Esc` / right-click cancels; workbench also offers full screen and 3/5 s delay |
| QuickShare | Plugin Market → heart on **快传** → open it → **开启局域网快传**. Phone on the same Wi-Fi scans the QR (or opens the shown URL / copied fixed invite link). The QR/link uses the stable `http://quicktoolbox.local:<port>` mDNS host and stays valid until **重置**; after pairing once, bookmark the link / add it to the phone home screen — the session survives PC reboots and IP changes and reconnects automatically. For a new device with the 6-digit code, confirm **允许** on the PC. For mobile data / other networks, switch to **远程中转** and configure a relay URL from `relay/README.md` |
| Currency | Plugin Market → heart on **汇率转换** → opens with **CNY → USD** and amount `1`; type an amount, swap currencies, search & pick any of 32 currencies, click a popular row to set the target, `Enter` copies the result |
| Data location | Shown at the bottom of Settings (Windows: `%APPDATA%\com.quicktoolbox.desktop\` with `data.json` and `images/`). QuickShare files default to `D:\QuickToolbox\QuickShare\files` when `D:\QuickToolbox` exists, otherwise `%APPDATA%\com.quicktoolbox.desktop\quickshare\files`; override with `QUICKTOOLBOX_QUICKSHARE_DIR` |

Screenshots are saved by default to `Pictures\QuickToolbox\Screenshots` as `QuickShot_YYYYMMDD_HHMMSS.png`. On Windows, if the portable directory `D:\QuickToolbox` exists, its `Screenshots` subfolder is preferred; you can also override the location with `QUICKTOOLBOX_SCREENSHOT_DIR` environment variable or pick another folder in the save dialog.

### QuickShare (LAN + optional remote relay, phone ↔ PC)

QuickShare is built for the “I found a great link or photo on my phone and want it on my PC right now” workflow—without installing an app on the phone. In the default LAN mode it never sends data through any cloud service; when the phone is on mobile data or another network, the optional **Remote Relay** mode stores items temporarily on a relay you deploy yourself and deletes them as soon as the PC receives them.

1. **Turn it on** — add **快传** to the main menu from the Plugin Market, open it and click **开启局域网快传**. The backend binds `0.0.0.0` on the first free port starting at `17890` and prefers physical Wi-Fi/Ethernet private IPv4 addresses. On the first run, allow QuickToolbox on **Private networks** in the Windows Firewall prompt.
2. **Pair once, stay connected** — scan the fixed QR code with the phone camera, or open the fixed link (the **复制固定配对链接** button copies it for any chat app). The QR/link points to the stable mDNS host `http://quicktoolbox.local:<port>` with a persistent pairing secret: it does **not** expire every 2 minutes and survives PC reboots / LAN IP changes. You can also open the URL in the phone browser and type the fixed 6-digit pairing code, then confirm **允许** on the PC. Every paired device gets its own random 64-hex token; the PC stores only its SHA-256 hash. Remove a device at any time to revoke its token immediately. Press **重置** to rotate the QR secret and 6-digit code (existing paired devices stay connected). If the network blocks mDNS, QuickShare automatically falls back to the LAN IP URL and keeps working.
**Keep the home phone always connected** — after pairing, bookmark the fixed link or add it to the phone home screen. The phone page keeps its session when the PC reboots, sleeps or changes IP: it shows **重连中…** while the PC is unreachable and automatically returns to **已连接** when the PC is back (API calls have a 3.5 s timeout so stale requests do not hide an outage). Reopening the same fixed link with a valid session reuses the existing device token and never creates duplicate device entries. For maximum stability, bind the PC's Wi-Fi MAC to a fixed IP (DHCP reservation) on your router, and allow QuickToolbox on Private networks in the Windows firewall (TCP + UDP, including mDNS UDP 5353).
3. **Phone → PC** — the embedded mobile page is a single self-contained responsive web page: paste a link or text (title optional), or pick multiple photos/files (uploaded sequentially with progress, 50 MB per file). Links are detected automatically, the 60-second duplicate is collapsed, and incoming content appears instantly on the PC with a toast / auto-open.
4. **Use it on the PC** — the inbox supports filters (all / link / text / image / file), unread state, mark-all-read, pin and “clear read” (pinned items are kept). Click a link/text row to copy it (it also enters clipboard history); click an image to open the built-in lightbox (wheel zoom around the pointer, drag to pan when zoomed, double-click 100% / 200%, `+`/`-`/`0`, `Esc` to close); files can be opened, saved as, or saved to Notes.
5. **PC → phone** — type text or paste a link in **发送到手机**, or use **选择文件**. The phone sees it in the **电脑发来** tab (refreshes about every 2.5 s): links open in the phone browser, text can be copied, images preview inline, files download with one tap. Clearing the outbox also removes its files from disk.
6. **Good to know (LAN mode)** — pairing is remembered in the phone browser’s `localStorage` for that origin, so you can add the page to your Home Screen and keep using it; if the device is removed or you press **重置** (or the port changes because 17890 is occupied), pair again. Limits: 50 MB per file, 256 KB text, inbox 200 items, outbox 50 items. In LAN mode phone and PC must be on the same network and nothing is uploaded to the internet. For automation, the device token issued to the phone can call the JSON API (`POST /api/v1/items`, `POST /api/v1/files?name=…`, `GET /api/v1/outbox`, `GET /api/v1/file/{id}`) with `Authorization: Bearer <token>`.
7. **Remote Relay (phone on mobile data / another network)** — deploy the single-file Cloudflare Worker + R2 relay from [`relay/cloudflare-worker.mjs`](relay/cloudflare-worker.mjs) by following [`relay/README.md`](relay/README.md) (paste into Cloudflare Dashboard, bind the R2 bucket as `BUCKET`, optionally add the `RELAY_KEY` secret). In QuickShare’s left card switch to **远程中转**, enter the relay URL (and access key if configured), and save: QuickToolbox creates a 24-hour room and shows a QR code valid for phones on any network. The embedded phone page uploads links/text/images/files; the PC polls about every 1.2 s, writes received items into the same inbox, and deletes each relay item + blob right after receipt. Refreshing creates a new room and deletes the old one; **停用** or stopping QuickShare deletes the remote room immediately. Limits: 50 MB per file, 256 KB text, 60 items per room, room TTL 24 h. Relay is store-and-forward (not end-to-end encrypted): operate it on your own Cloudflare account or self-host it behind HTTPS, and prefer LAN mode for sensitive content. For local testing run `node relay/dev-server.mjs --port 17999 --key my-secret` and use `http://127.0.0.1:17999` + `my-secret`.

### Currency Converter (default CNY → USD)

Light up the heart on **汇率转换** in the Plugin Market to put it in your main menu. The view opens with **1 CNY → USD** and converts as you type. Exchange rates come from three free, no-API-key providers tried in order (open.er-api.com → Frankfurter / ECB → currency-api on jsDelivr); all 32 listed currencies are covered by the first and third sources, and currencies missing from a fallback source are disabled in the target picker. Results can be copied with the button or `Enter` (which also records the conversion in the recent-history list); history rows restore the pair and amount on click. Rates are cached in memory for 10 minutes and in `localStorage` for offline reuse — if the network is unavailable the last cached rates are shown with an amber "离线缓存" badge and can be refreshed at any time. Rates are indicative only; refer to your bank or payment provider for the final settlement rate.

## Architecture & Project Layout

```text
QuickToolbox
├─ index.html / package.json / vite.config.ts / tsconfig*.json
├─ CHANGELOG.md · CONTRIBUTING.md · LICENSE · README.md · README.zh-CN.md
├─ docs/
│  ├─ ARCHITECTURE.md        architecture, window model, command/event contracts, design decisions
│  ├─ ADD_PLUGIN.md          plugin development guide + AI prompt template
│  ├─ DEV_GUIDE.md           maintainer handbook, smoke checklist, known pitfalls
│  ├─ ROADMAP.md             version roadmap
│  └─ screenshots/           documentation screenshots (sanitized demo data)
├─ scripts/
│  ├─ check.ps1              quality gate (typecheck + frontend build + cargo test)
│  ├─ dev-env.ps1            optional toolchain path loader
│  └─ gen-icon.mjs           dependency-free app icon generator
├─ relay/
│  ├─ cloudflare-worker.mjs  single-file Cloudflare Worker + R2 relay with embedded mobile upload page
│  ├─ dev-server.mjs         local / self-hosted Node relay (in-memory R2 mock)
│  └─ README.md              relay deployment, protocol & security notes
├─ src/                      frontend (Vue 3 + TypeScript)
│  ├─ App.vue                shell: sidebar, dynamic plugin host, global keys, settings, toast
│  ├─ core/                  types.ts · api.ts · actions.ts · imageViewer.ts · utils.ts · toast.ts
│  ├─ components/            Icon/icons · SettingsModal · PinView · ScreenshotOverlay · ScreenshotCountdown
│  ├─ plugins/
│  │  ├─ registry.ts         single plugin manifest (metadata + view + stat); derives ToolPluginId
│  │  ├─ clipboard/          clipboard history, full-text preview, image lightbox
│  │  ├─ screenshot/         screenshot workbench
│  │  ├─ quickshare/         QuickShareView.vue (LAN transfer workbench)
│  │  ├─ notes/ · translator/
│  │  ├─ currency/          CurrencyView.vue + currencies.ts (default CNY→USD converter)
│  │  ├─ calculator/         eval.ts expression evaluator (shared with home search)
│  │  └─ timestamp/ · codec/ · json/ · password/
│  ├─ views/                 HomeView (unified search + cards) · MarketView (plugin catalog)
│  └─ styles/
│     ├─ global.css          entry importing layers in cascade order
│     ├─ base.css            base tokens & components
│     ├─ theme-aurora.css    Aurora Glass visual theme
│     ├─ screenshot.css      screenshot overlay/workbench styles
│     └─ clipboard-viewer.css lightbox & pinned image window styles
└─ src-tauri/                backend (Tauri 2 / Rust)
   ├─ Cargo.toml · tauri.conf.json · capabilities/default.json
   └─ src/
      ├─ main.rs · lib.rs    entry, on-demand window, tray, hotkeys, autostart, low-memory, command registry
      ├─ store.rs            data models, atomic JSON persistence, unit tests
      ├─ clipboard.rs        clipboard watcher, history commands, pinned windows
      ├─ screenshot.rs       native capture, window enumeration, qtshot protocol, overlay, save/pin
      ├─ quickshare/
      │  ├─ mod.rs           pairing service, Tauri commands, storage helpers, qtfile protocol
      │  ├─ relay.rs         remote relay client, background poller, download/cleanup
      │  ├─ server.rs        embedded axum 0.8 LAN HTTP API + streaming uploads + downloads
      │  └─ mobile.html      self-contained responsive mobile web app (embedded in the binary)
      ├─ notes.rs            notes CRUD
      ├─ currency.rs        exchange-rate lookup: 3 free providers, memory cache, stale fallback, unit tests
      └─ translate.rs        multi-provider translation, language detection, history, unit tests
```

See **[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)** for the full design (window model, command/event contracts, design decisions) and **[docs/DEV_GUIDE.md](docs/DEV_GUIDE.md)** for the maintainer handbook.

## Privacy & Local-first

- **Works offline:** clipboard, notes, screenshot, calculator, timestamp, codec, JSON, password and QuickShare LAN mode work without internet access. Currency conversion keeps working offline with the last cached rates; new rates are fetched only on open/refresh. Remote Relay only contacts the relay URL you explicitly configure; QuickShare LAN mode only listens on the local network while you turn it on.
- **Two built-in external internet requests, both explicit:** clicking Translate sends the input text to the provider you selected (Caiyun / Google / MyMemory / Baidu / DeepL / custom OpenAI-compatible endpoint); opening or refreshing the Currency tool requests public exchange-rate tables from open.er-api.com / Frankfurter / jsDelivr (no amount or personal data is sent; only the 3-letter base currency code is part of the URL). API keys stay in local `data.json`.
- **No account, no telemetry, no update beacons:** the project collects no usage data.
- **QuickShare LAN stays on your LAN:** the embedded HTTP server binds `0.0.0.0` on a private port so phones on the same Wi-Fi can reach it; nothing is uploaded to the internet and no third-party server is involved. All API routes except pairing require a per-device token (`Authorization: Bearer …`); the fixed pairing QR/link and 6-digit code are long-lived until you press **重置** in the UI (the link acts like a key—keep it within your home network and reset if needed; new devices still require PC approval in code mode, pairing attempts are rate-limited to 8/min, filenames are sanitized, and local file paths are never returned over HTTP).
- **Remote Relay is self-hosted and short-lived:** when enabled, the phone uploads to the relay URL you configure; the relay stores only SHA-256 hashes of upload/admin tokens, the PC deletes each remote item + blob right after receipt, and stopping QuickShare deletes the remote room. The relay access key is stored only in local `data.json` and never returned to the UI. Relay is store-and-forward, not end-to-end encrypted—prefer LAN mode for sensitive content.
- **Portable data:** everything lives in `%APPDATA%\com.quicktoolbox.desktop\` (`data.json` + `images/`). QuickShare files live under `D:\QuickToolbox\QuickShare\files` when that workspace folder exists, otherwise under the app data directory. Back up or delete those folders to migrate or reset.

## Quality

- `.\scripts\check.ps1`: `vue-tsc --noEmit` → `vite build` → `cargo test --lib`; fails immediately if any step fails.
- TypeScript `strict`, `noUnusedLocals` and `noUnusedParameters` enabled.
- 27 Rust unit tests: atomic store round-trip, clipboard dedupe & trimming, pinned image 1:1 sizing (HiDPI + monitor clamp), default favorites, favorite plugin sanitization preserving any registered plugin id, launch-source detection (`--autostart` vs manual), translation history, Caiyun/Baidu parsing & signing, language detection, corrupted-file fallback, QuickShare filename sanitization / MIME detection / link classification / list trimming / token hashing / relay URL normalization, currency code validation & parsing for all 3 rate providers, and more.
- QuickShare v0.6.0 was verified end-to-end with a Windows PC build plus headless Chromium acting as the phone: QR-token auto pairing, manual code pairing with PC approval, link/text send & dedupe, multi-megabyte streamed uploads, outbox inline images & downloads, image lightbox zoom, clipboard-history integration, Notes export, device revocation, outbox cleanup, pairing rate limiting, 50 MB limit, path traversal rejection, and LAN-server auto-restart on app relaunch.
- v0.6.1 was verified on a 3840×2160 @ 200% Windows PC: screenshot region overlay opened ~45% faster (cold 653→362 ms, warm 447→249 ms); pinned screenshot and pinned clipboard image both opened as 500×300 logical windows showing 1000×600 px images edge-to-edge at 100% with no header, controls hidden until hover; annotation undo/redo, magnifier and clipboard copy history all passed with zero console errors.
- v0.7.0 was verified on the same 3840×2160 @ 200% Windows PC: screenshot overlay selection drag went from 30.9–36.6 fps to **144 fps** (p95 7.0 ms, 0 frames >20 ms) and annotation drawing also stayed at 144 fps; a 27-check overlay regression passed (DOM masks, 8 handles, move/resize, local annotation canvas, undo, text, pin export pixel check, copy history) with zero JS exceptions. Remote Relay passed 31/31 checks against the Node relay + in-memory R2 mock (link/text/2.3 MB image upload → inbox, byte-identical download, remote item/blob deletion, no duplicate polls, UI QR/config/refresh-room/drop, poller survives room replacement, wrong-key error, key clearing) and 8/8 checks in headless Chrome at 390×844 for the embedded phone upload page (link send + file upload progress + delivered state, no overflow, no JS errors).
- v0.9.0 QuickShare always-on connection verified end-to-end — **36/36 checks**:
  - fixed mDNS host `http://quicktoolbox.local:<port>` advertised (raw mDNS query from the WLAN interface resolves to the PC's LAN IP) and used as the primary URL & QR link; LAN IP kept as fallback chip;
  - pairing secret is a persistent 64-hex value saved in `data.json`; the same fixed QR link pairs repeatedly, invalid secrets get 401, fixed 6-digit code creates a pending request and PC approval returns a device token; `pairExpiresAt = 0`;
  - headless Chrome at 390×844 opened `http://quicktoolbox.local:17890/#pair=…` directly, auto-paired, reopened the same link (reused session token, no duplicate device);
  - real PC app process was killed (phone showed **重连中…** while staying on the main view), restarted — QuickShare came back on the same port/URL with the same pair link & code; the phone automatically returned to **已连接** with the same session token and no re-pair, then successfully sent a text item;
  - **重置** rotated the pair secret/code/URL: old link → 401, existing paired phone still passes `/ping`, new link pairs successfully; zero main/mobile JS exceptions.
- v0.8.2 fixed opening the app manually from the desktop shortcut / exe: the main window now pops up on first launch (previously it silently started in the tray because only the second-instance callback ever called `show_main`). Autostart launches register `QuickToolbox` with `--autostart` and still stay tray-only with zero WebView memory; existing registry entries without the flag are migrated on startup when `autoStart` is enabled.
- v0.8.1 fixed a Plugin Market bug where new plugins (specifically Currency) could not be added to the main menu: `update_settings` had a hard-coded `KNOWN_PLUGINS` whitelist that omitted `currency` and silently stripped it from `favoritePlugins`. The backend whitelist was removed and replaced with whitespace/empty/dedupe normalization; plugin validity is now determined solely by the frontend `PLUGINS` registry. Verified end-to-end: heart → persisted in `get_settings().favoritePlugins` → appears in sidebar and home cards → survives reload → toggles off correctly.
- v0.8.0 Currency Converter verified end-to-end through WebView2 remote debugging (19/19 checks): opens from Plugin Market with default **CNY → USD**, amount 1; live rate matches the backend command and displays direct + inverse rate, provider, update age, and 12 popular currencies with no layout overflow; amount `100` and quick amount `1,000` recalculate correctly; swap → USD → CNY → swap back; target picker search (日元 → JPY), base picker search (欧元 → EUR, live EUR base fetch); popular-row target selection; copy records history and clicking a history row restores pair & amount; manual refresh succeeds; localStorage cache/history persisted; zero JS exceptions. All 32 currencies are present in open.er-api and currency-api (Frankfurter fallback covers 25/32 and disables missing ones).
- Data writes use temp-file + atomic rename; a corrupted `data.json` falls back to defaults instead of crashing.
- Verified on a real Windows machine at 3840×2160 with 200% scaling across the full regression checklist in `CHANGELOG.md`.

## Roadmap & Changelog

- **v0.9.0 (current):** QuickShare always-on connection — fixed mDNS domain `quicktoolbox.local`, permanent QR/link and 6-digit pairing code (reset on demand), session-preserving phone page with 3.5 s request timeout, live reconnecting state and automatic recovery across PC reboots/IP changes, duplicate-device-free fixed-link reopen.
- **v0.8.2:** manual double-click launch now pops up the main window on first start; autostart (`--autostart`) stays tray-only; legacy autostart registry entries are migrated automatically.
- **v0.8.1:** fixed adding newly registered plugins (Currency) to the main menu — removed the backend whitelist that silently dropped `currency`, plugin ids are now validated only by the frontend registry.
- **v0.8.0:** Currency converter plugin — defaults to CNY → USD, 32 currencies with searchable pickers, live rates from three free no-key providers with memory + localStorage cache and offline fallback, swap, quick amounts, popular table, copy & history; "Tool" group renamed to practical tools.
- **v0.7.0:** silky-smooth screenshot selection — replaced the full-screen redraw/interactive canvas with DOM masks, selection box & handles plus a selection-sized annotation canvas (selection drag 31→144 fps); QuickShare Remote Relay — optional self-hosted Cloudflare Worker + R2 relay and mobile upload page for phones on mobile data, with background polling, byte-verified streaming downloads and immediate remote cleanup.
- **v0.6.1:** 1:1 pure-image pinned windows (screenshot / clipboard images) with hover-only controls, plus screenshot latency optimization (in-memory fast PNG cache, skipped redundant decoding, rAF-coalesced overlay interactions).
- **v0.6.0:** QuickShare — LAN phone ↔ PC transfer with an embedded HTTP server, phone-free-install web app, one-time QR invites, 6-digit code pairing, streamed 50 MB uploads, desktop inbox with image lightbox and Notes/clipboard integration, and PC → phone outbox.
- Next: dynamic plugin ecosystem, data backup/migration, more built-in utilities—see [docs/ROADMAP.md](docs/ROADMAP.md).
- Historical changes: [CHANGELOG.md](CHANGELOG.md).

## Contributing

Issues and PRs are welcome. Read [CONTRIBUTING.md](CONTRIBUTING.md) first; new tools should follow [docs/ADD_PLUGIN.md](docs/ADD_PLUGIN.md)—you can let an AI coding agent implement them for you.

## Acknowledgements

Inspired by uTools, Ditto, CopyQ and EcoPaste; QuickShare's LAN-sharing flow was informed by LocalSend and Snapdrop/PairDrop, and its store-and-forward relay model by croc and Cloudflare Workers + R2 examples. This project is not affiliated with them. Built with [Tauri](https://tauri.app), [Vue](https://vuejs.org) and [Vite](https://vite.dev).

## License

[MIT](LICENSE) © 2026 QuickToolbox Contributors