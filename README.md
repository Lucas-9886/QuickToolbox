# QuickToolbox

**A local-first, AI-extensible desktop toolbox framework for small everyday tools.**

English | [简体中文](README.zh-CN.md)

[![Version](https://img.shields.io/badge/version-0.5.0-6c8cff)](CHANGELOG.md)
[![Platform](https://img.shields.io/badge/platform-Windows%2010%2F11-0078D6)](#)
[![Tauri](https://img.shields.io/badge/Tauri-2.x-24C8DB)](https://tauri.app)
[![Vue](https://img.shields.io/badge/Vue-3.x-42b883)](https://vuejs.org)
[![TypeScript](https://img.shields.io/badge/TypeScript-5.x-3178C6)](https://www.typescriptlang.org)
[![License](https://img.shields.io/badge/license-MIT-green)](LICENSE)

<img src="docs/screenshots/home.png" alt="QuickToolbox home screen" width="880" />

QuickToolbox is **a framework first, a toolbox second**. The host shell handles everything a desktop launcher needs—a summon hotkey, tray, low-memory lifecycle, unified search, settings, plugin market, and the Aurora Glass design system—while each tool is an isolated plugin behind a single registry manifest.

Nine built-in tools ship out of the box as a starter kit and reference implementations. Adding your own tool takes **one Vue view + one registry entry**; you can hand the requirement to an AI coding agent and have it wired into the project directly.

## Why QuickToolbox

- **Framework-first plugin architecture** — a single `PLUGINS` registry drives sidebar entries, home cards, the plugin market, live stat badges and dynamic view rendering. Pure frontend tools need **zero Rust**; backend tools add a Rust module and a typed `api.ts` wrapper.
- **AI-ready extension workflow** — a clear plugin contract plus a copy-paste prompt template in [docs/ADD_PLUGIN.md](docs/ADD_PLUGIN.md) let Claude Code, Codex, Cursor, Copilot or any local AI agent add a tool safely.
- **Local-first and private** — clipboard history, notes, translation history and settings live in a local `data.json`. No account, no telemetry; every built-in tool except translation works fully offline.
- **Small and fast** — Tauri 2 + system WebView2, ~2 MB installer. The main window is created on demand and released about 3 seconds after hiding, keeping idle memory around 15–30 MB.
- **Keyboard-first and non-intrusive** — double-tap `Ctrl` to summon by default (no global hotkey conflict with uTools or other launchers); every list supports arrow keys, Enter and shortcuts; a full keyboard workflow is available for clipboard, image viewer and screenshot editing.
- **Aurora Glass design system** — layered glass cards, aurora gradients, subtle noise texture and consistent design tokens shared by the shell and every plugin.

## Built-in Tools

| Plugin | Group | Capabilities |
| --- | --- | --- |
| **Screenshot** | Core | Native local capture: freeze-frame region selection; hover to highlight real windows with title & size, click to capture the whole window; 8-handle resize/move; magnifier with HEX color + pixel coordinates; rect / ellipse / arrow / pen / highlighter / mosaic / text / step counter, 8 colors + custom, 3 stroke widths, undo/redo; `Enter` copy (also added to clipboard history), `Ctrl+S` save PNG, `Ctrl+P` pin to desktop; full screen, 3/5 s delay, global hotkey and tray entry |
| **Clipboard** | Core | Records text/image history; keyboard-first: `↑/↓` select, `Enter` copy, `Space` preview, `Ctrl+1…9` quick copy, `Ctrl+D` favorite, `Del` delete, `Ctrl+F` search; tab counts, favorites pinned first, real image dimensions; image lightbox with pointer-anchored zoom, bounded pan + inertia, fit ↔ 1:1, multi-image navigation; pin as a frameless desktop note; pinned image window supports zoom/pan/drag-window/resize handles and restores position & size |
| **Notes** | Core | Create / edit / delete / pin; 450 ms debounced autosave; local search; persisted locally |
| **Translator** | Core | Auto zh ⇄ en direction; China-friendly free sources first: Caiyun → Google → MyMemory fallback; optional Baidu Translate (free quota), DeepL, OpenAI-compatible LLM (built-in presets for Zhipu GLM-4-Flash / SiliconFlow Qwen / DeepSeek / Ollama); history and one-click copy |
| **Calculator** | Tool | `+ − × ÷ ^ ( ) %`, `pi`/`e`, `sqrt sin cos tan ln log abs round`, implicit multiplication; instant results; works directly in the home search box |
| **Timestamp** | Tool | Unix seconds / milliseconds ↔ local time, with UTC, ISO 8601, weekday and one-click copy |
| **Codec** | Tool | Base64 (UTF-8 safe, URL-safe and missing padding supported) and URL encode/decode, with reverse-swap |
| **JSON** | Tool | Format (2/4 spaces/Tab), minify, syntax validation with line/column error hints, entirely local |
| **Password** | Tool | Length 8–64, upper/lower/digits/symbols, exclude ambiguous characters; `crypto.getRandomValues` + rejection sampling, live strength & entropy meter |

**Shell capabilities:** double-tap `Ctrl` / custom hotkey summon, tray menu, hide on blur, launch at login, low-memory mode, unified search (clipboard / notes, live math, timestamp preview, translate, new note), and the plugin market (click the heart to add/remove tools from the main menu; home cards and sidebar stay in sync).

## Screenshots

| Clipboard (keyboard-first) | Image lightbox | Pinned image window |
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
Add a new plugin "<Tool Name>" (id: <kebab-case-id>) to the "tool" (offline utilities) group.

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
| Pinned image window | Wheel zoom around pointer; drag to pan when zoomed; at Fit, drag the image to move the whole window; 8 edge/corner handles resize the window (bottom-right grip); double-click toggles Fit ↔ 1:1; `+/-/0/1` zoom; drag title bar to move; pin toggles always-on-top; copy; position and size are remembered |
| Screenshot | Global `Ctrl+Alt+A` (recordable or disable in Settings) or tray / workbench entry. Hover a window to highlight it, click to capture whole window; drag for region; move pointer for magnifier HEX & coordinates; annotation tools `V R E A P H M T N`; `Ctrl+Z` / `Ctrl+Shift+Z` undo/redo; `Enter` copy, `Ctrl+S` save PNG, `Ctrl+P` pin to desktop; `Esc` / right-click cancels; workbench also offers full screen and 3/5 s delay |
| Data location | Shown at the bottom of Settings (Windows: `%APPDATA%\com.quicktoolbox.desktop\` with `data.json` and `images/`) |

Screenshots are saved by default to `Pictures\QuickToolbox\Screenshots` as `QuickShot_YYYYMMDD_HHMMSS.png`. On Windows, if the portable directory `D:\QuickToolbox` exists, its `Screenshots` subfolder is preferred; you can also override the location with the `QUICKTOOLBOX_SCREENSHOT_DIR` environment variable or pick another folder in the save dialog.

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
├─ src/                      frontend (Vue 3 + TypeScript)
│  ├─ App.vue                shell: sidebar, dynamic plugin host, global keys, settings, toast
│  ├─ core/                  types.ts · api.ts · actions.ts · imageViewer.ts · utils.ts · toast.ts
│  ├─ components/            Icon/icons · SettingsModal · PinView · ScreenshotOverlay · ScreenshotCountdown
│  ├─ plugins/
│  │  ├─ registry.ts         single plugin manifest (metadata + view + stat); derives ToolPluginId
│  │  ├─ clipboard/          clipboard history, full-text preview, image lightbox
│  │  ├─ screenshot/         screenshot workbench
│  │  ├─ notes/ · translator/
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
      ├─ notes.rs            notes CRUD
      └─ translate.rs        multi-provider translation, language detection, history, unit tests
```

See **[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)** for the full design (window model, command/event contracts, design decisions) and **[docs/DEV_GUIDE.md](docs/DEV_GUIDE.md)** for the maintainer handbook.

## Privacy & Local-first

- **Works offline:** clipboard, notes, screenshot, calculator, timestamp, codec, JSON and password tools are fully offline.
- **Translation is the only external request:** only when you click Translate is the input text sent to the provider you selected (Caiyun / Google / MyMemory / Baidu / DeepL / custom OpenAI-compatible endpoint). API keys stay in local `data.json`.
- **No account, no telemetry, no update beacons:** the project collects no usage data.
- **Portable data:** everything lives in `%APPDATA%\com.quicktoolbox.desktop\` (`data.json` + `images/`). Back up or delete that folder to migrate or reset.

## Quality

- `.\scripts\check.ps1`: `vue-tsc --noEmit` → `vite build` → `cargo test --lib`; fails immediately if any step fails.
- TypeScript `strict`, `noUnusedLocals` and `noUnusedParameters` enabled.
- 12 Rust unit tests: atomic store round-trip, clipboard dedupe & trimming, default favorites, translation history, Caiyun/Baidu parsing & signing, language detection, corrupted-file fallback, and more.
- Data writes use temp-file + atomic rename; a corrupted `data.json` falls back to defaults instead of crashing.
- Verified on a real Windows machine at 3840×2160 with 200% scaling across the full regression checklist in `CHANGELOG.md`.

## Roadmap & Changelog

- **v0.5.0 (current):** clipboard experience leap—pointer-anchored image zoom engine, reworked lightbox and pinned image window, keyboard-first list, full-text preview.
- **v0.6.0:** dynamic plugin ecosystem, data backup/migration, more built-in utilities—see [docs/ROADMAP.md](docs/ROADMAP.md).
- Historical changes: [CHANGELOG.md](CHANGELOG.md).

## Contributing

Issues and PRs are welcome. Read [CONTRIBUTING.md](CONTRIBUTING.md) first; new tools should follow [docs/ADD_PLUGIN.md](docs/ADD_PLUGIN.md)—you can let an AI coding agent implement them for you.

## Acknowledgements

Inspired by uTools, Ditto, CopyQ and EcoPaste. This project is not affiliated with them. Built with [Tauri](https://tauri.app), [Vue](https://vuejs.org) and [Vite](https://vite.dev).

## License

[MIT](LICENSE) © 2026 QuickToolbox Contributors