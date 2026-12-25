# Adding a New Tool (Plugin Development Guide)

> QuickToolbox is **a lightweight host framework + a set of pluggable tools**.
> A new tool does not touch the shell: create one Vue view and register it in the plugin registry. The home cards, sidebar entry, plugin market toggle, live stats, theme, and dynamic view host are all derived from that single registry entry.
>
> This guide is written for both human developers and AI coding agents. The prompt in section 6 can be pasted directly into an AI coding assistant to add a tool to this repository.

---

## 1. What a plugin consists of

```
New tool "uuid"
├─ src/plugins/uuid/UuidView.vue      REQUIRED — UI and behavior (a pure frontend tool needs 0 lines of Rust)
├─ src/plugins/registry.ts            REQUIRED — import the view + add one entry to PLUGINS
└─ src/components/icons.ts            OPTIONAL — only if you need a new icon (or reuse an existing IconName)
```

That's it for a pure frontend tool. There is **no need to edit** `App.vue`, `types.ts`, `HomeView.vue`, or `MarketView.vue`:

| What | How it is wired automatically |
| --- | --- |
| `ToolPluginId` union | Derived from `PLUGINS[number]["id"]` (`src/plugins/registry.ts`) |
| Dynamic view rendering | `App.vue` renders `<component :is="activePlugin.view">` from the registry entry |
| Home card + sidebar entry | Both iterate `PLUGINS` filtered by `settings.favoritePlugins` |
| Plugin market | Groups `PLUGINS` by `group` (`GROUP_ORDER` / `GROUP_META`) and toggles favorites with the heart button |
| Home card stat badge | Optional `stat` field on the registry entry: a fixed string or `(stats) => string` |
| Icons / theme | `Icon` component + Aurora Glass design tokens |

Optional backend files (only when the tool needs native/system/network capability):

```
├─ src-tauri/src/xxx.rs               Rust command module
├─ src-tauri/src/lib.rs               mod xxx; + generate_handler![xxx::...]
├─ src-tauri/src/store.rs             persisted fields (add #[serde(default)] for backwards compatibility)
└─ src/core/api.ts                    typed wrapper for every invoke call (the only frontend→Rust entry point)
```

Host modules at a glance:

| Module | Responsibility |
| --- | --- |
| `src/plugins/registry.ts` | **The single plugin manifest.** `PluginMeta` fields: `id / name / tagline / description / icon / accent / group / view / stat?`. Also exports derived `ToolPluginId`, `RegisteredPlugin`, `GROUP_ORDER`, `GROUP_META`, `DEFAULT_FAVORITES`, `pluginStat()`. |
| `src/App.vue` | Shell: sidebar, plugin market button, title bar, global hotkey navigation, settings modal, dynamic plugin host, toast. |
| `src/views/HomeView.vue` | Unified search (clipboard / notes, live calculator, timestamp preview, translate, new note) + plugin cards. |
| `src/views/MarketView.vue` | Local plugin catalog; the heart button persists `settings.favoritePlugins` and refreshes the shell immediately. |
| `src/core/actions.ts` | Shared interaction helpers such as `copyWithToast(text, message)` (consistent copy + toast + error handling). |
| `src/core/utils.ts` | Pure helpers: `formatDateTime`, `formatUtcDateTime`, `weekdayName`, `toLocalInputValue`, `formatTime`, `debounce`, `oneLine`, hotkey formatting, etc. |
| `src/core/api.ts` | The only typed Tauri `invoke` gateway. Components never call `invoke` directly. |
| `src/styles/global.css` | Entry that imports `base.css → theme-aurora.css → screenshot.css → clipboard-viewer.css` in cascade order. Shared tokens and utility classes live in `base.css` / `theme-aurora.css`. |
| `src-tauri/src/store.rs` | Local `data.json` (atomic writes) + settings/data models. New fields must have defaults. |

> Note: the built-in "Plugin Market" is a **local built-in catalog** (bundled into the app, offline, zero load overhead). The heart button controls whether a tool appears in the main menu. It is not an online third-party store; see `docs/ROADMAP.md` for the long-term dynamic plugin idea.

---

## 2. Three kinds of plugins

| Kind | Reference implementations | Files needed | Typical use cases |
| --- | --- | --- | --- |
| A. Pure frontend offline tool | `timestamp`, `codec`, `json`, `password`, `calculator` | `XxxView.vue` + one registry entry (+ optional icon) | Text transforms, calculators, formatters, generators, offline viewers |
| B. Tool with local backend | `notes`, `translator`, `quickshare` | Kind A + `xxx.rs` / `xxx/` module + `core/api.ts` + command registration in `lib.rs` | Local files, system APIs, network requests, long-lived background services (e.g. QuickShare embeds an axum HTTP server and a self-contained mobile page) |
| C. System-level plugin | `screenshot` (overlay / hotkey / tray), `clipboard` (pinned desktop windows) | Kind B + `capabilities/default.json` permissions + window/hotkey/tray hooks | Global hotkeys, immersive overlays, floating desktop windows |

**Rule of thumb:** if it can be done in the frontend, keep it there. Network features must be explicit and must respect the local-first, no-telemetry principle.

---

## 3. Walkthrough: add a pure frontend tool (about 5 minutes)

Example: add a **UUID generator** with id `uuid`.

### 3.1 Create `src/plugins/uuid/UuidView.vue`

Use `src/plugins/codec/CodecView.vue` or `src/plugins/timestamp/TimestampView.vue` as a style template. Conventions:

- Root element: `<div class="view tool-view uuid-view">` (`tool-view`, `tool-bar`, `tabs/.tab`, `btn-primary`, `btn-ghost` are provided by the shared stylesheet).
- Copy text via `copyWithToast(text, "已复制")` from `@/core/actions` (it calls `api.copyText` and handles errors/toast consistently).
- Errors shown with inline text or `toast(errText(e), "error")` — never `alert`.
- Icons via `<Icon name="uuid" :size="14" />`.
- Reuse design tokens from `base.css` (`--panel`, `--border`, `--text`, `--radius`, `--font`, `--accent`, …) instead of hard-coded colors; put component-private CSS in `<style scoped>`.
- Keep it keyboard-usable (Tab focus, Enter triggers the primary action).

```vue
<script setup lang="ts">
import { ref } from "vue";
import Icon from "@/components/Icon.vue";
import { copyWithToast } from "@/core/actions";

const count = ref(1);
const result = ref("");

function generate() {
  const n = Math.min(20, Math.max(1, Math.round(Number(count.value) || 1)));
  result.value = Array.from({ length: n }, () => crypto.randomUUID()).join("\n");
}

async function copy() {
  if (result.value) await copyWithToast(result.value, "结果已复制");
}
</script>

<template>
  <div class="view tool-view uuid-view">
    <div class="tool-bar">
      <div class="tabs"><button class="tab active">UUID v4</button></div>
      <div class="spacer" />
      <input v-model.number="count" class="tool-input uuid-count" type="number" min="1" max="20" />
      <button class="btn-primary sm" @click="generate"><Icon name="uuid" :size="14" /> 生成</button>
      <button class="btn-ghost sm" :disabled="!result" @click="copy"><Icon name="copy" :size="14" /> 复制</button>
    </div>
    <div class="uuid-panel">
      <pre>{{ result || "点击「生成」创建 UUID" }}</pre>
    </div>
  </div>
</template>

<style scoped>
.uuid-count { width: 64px; }
.uuid-panel {
  margin-top: 14px;
  padding: 16px 18px;
  min-height: 180px;
  border: 1px solid var(--border);
  border-radius: var(--radius);
  background: var(--panel);
  color: var(--text);
}
.uuid-panel pre {
  margin: 0;
  white-space: pre-wrap;
  font-family: ui-monospace, "Cascadia Code", Consolas, monospace;
  font-size: 13px;
  line-height: 1.7;
}
</style>
```

> `spacer`, `tool-input`, `tool-bar`, `tabs`, `tab`, `btn-primary`, `btn-ghost` all exist in the shared global styles. If you need something else, keep it in `<style scoped>` rather than editing existing plugin selectors.

### 3.2 Add an icon (only if you need a new one)

In `src/components/icons.ts` add `"uuid"` to the `IconName` union and a 24×24 stroke path to `ICON_PATHS`:

```ts
uuid: '<rect x="4" y="5" width="16" height="14" rx="2.2"/><circle cx="9" cy="12" r="1"/><circle cx="15" cy="12" r="1"/>',
```

You can also reuse an existing icon (e.g. `code`, `key`, `sparkles`) and skip this file.

### 3.3 Register the plugin in `src/plugins/registry.ts`

```ts
// top of file
import UuidView from "@/plugins/uuid/UuidView.vue";

// inside PLUGINS array
{
  id: "uuid",
  name: "UUID",
  tagline: "批量生成 · 一键复制",
  description: "基于 Web Crypto 生成标准 UUID v4，支持批量生成与一键复制，完全离线。",
  icon: "uuid",
  accent: "#60a5fa",
  group: "tool",           // "core" (default in main menu), "tool" (practical utilities), or "network" (LAN tools)
  view: UuidView,
  stat: "Web Crypto · offline",  // optional: fixed string or (stats) => string
},
```

`ToolPluginId` now automatically includes `"uuid"`. The home card, sidebar, plugin market card, dynamic route, and modeless open flow are all wired automatically.

If the tool should be in the default main menu, also add its id to `DEFAULT_FAVORITES` here and keep `src-tauri/src/store.rs::default_favorite_plugins()` in sync.

### 3.4 Optional: expose it in the unified home search

Only needed if typing a query on the home page should offer a direct action. Add a row in the `rows` computed property of `src/views/HomeView.vue` (see the calculator and timestamp actions) and emit `open` / a custom event.

### 3.5 Verify

```powershell
npm run typecheck
.\scripts\check.ps1
npm run tauri:dev
```

Open the Plugin Market, click the heart on the new tool, and confirm the home card + sidebar entry appear. Run through the core flow with keyboard only before submitting a PR.

---

## 4. Tools with a local Rust backend

When a tool needs filesystem access, system APIs, network calls, or native processing:

1. **Create a module** `src-tauri/src/xxx.rs`:

   ```rust
   #[tauri::command]
   pub fn uuid_generate(count: usize) -> Result<Vec<String>, String> {
       let n = count.clamp(1, 20);
       Ok((0..n).map(|_| uuid::Uuid::new_v4().to_string()).collect())
   }
   ```

   - Shared state is accessed through `state: State<'_, AppState>`; persisted data goes through `state.store.lock().unwrap()` and `store.save()?`.
   - Command/argument names are `snake_case` in Rust and `camelCase` on the frontend (Tauri handles the mapping; see existing commands in `src/core/api.ts`).

2. **Register the module and commands** in `src-tauri/src/lib.rs`:

   ```rust
   pub mod xxx;
   // ...
   .invoke_handler(tauri::generate_handler![
       // ...existing commands
       xxx::uuid_generate,
   ])
   ```

3. **Expose a typed wrapper** in `src/core/api.ts` (add types to `src/core/types.ts` if needed):

   ```ts
   uuidGenerate: (count: number) => call<string[]>("uuid_generate", { count }),
   ```

4. **Persist data** (if needed): add a field to `DataFile` / `Settings` in `store.rs` with `#[serde(default)]` and a default value so existing `data.json` files still load. Pure logic should have `#[cfg(test)]` unit tests at the bottom of the module.

5. **Permissions**: add minimal permissions to `src-tauri/capabilities/default.json` only if the frontend needs new Tauri capabilities (e.g. `core:window:allow-start-resize-dragging`).

6. **Tray entry (optional)**: add a menu item in `lib.rs::build_tray` and call `navigate(app, "xxx")`. The frontend `navigate` listener automatically accepts ids present in `PLUGINS`.

---

## 5. Review checklist for a new plugin

- [ ] `npm run typecheck` produces 0 errors; `.\scripts\check.ps1` passes (frontend build + Rust tests)
- [ ] Plugin market shows the card; toggling the heart updates the home cards and sidebar immediately and the id persists in `get_settings().favoritePlugins` (reload the page to confirm it stays on — the Rust backend must not filter plugin ids), "Reset default" is unaffected (unless you intentionally changed defaults)
- [ ] Home card copy, accent color, icon and stat badge look right; layout does not overflow with 5+ favorites
- [ ] Keyboard accessible: every control is reachable by Tab and the main action works with Enter
- [ ] Empty, very long, and invalid inputs produce readable inline/toast errors without crashing or freezing
- [ ] Visual style matches Aurora Glass through design tokens / shared classes; no stray white cards or default blue links
- [ ] Local-first: no telemetry; any network request is explained in the UI and has readable error/fallback states
- [ ] No unnecessary dependencies, external fonts, CDN scripts or remote images
- [ ] Update `docs/ROADMAP.md` / `CHANGELOG.md` if user-visible; update `docs/ARCHITECTURE.md` for architectural changes

---

## 6. Copy-paste AI prompt

Use any AI coding agent that can read/write the repository and run a terminal (Claude Code, Codex CLI, Cursor, GitHub Copilot, Cline, Trae, etc.).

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

### Example requirement snippets

- **Regex tester**: input a regex and sample text, highlight matches and capture groups in real time, support flags (g i m s u), replacement preview, copy matches; fully offline.
- **Color toolkit**: HEX / RGB / HSL conversion with swatch preview, generated tint/shade scale, copy CSS variables; pure frontend.
- **File hashes**: pick a local file, compute SHA-256 / MD5 in Rust with size and duration, never send content anywhere.
- **Markdown preview**: edit Markdown on the left, live-rendered preview with TOC on the right, export HTML / copy rich text; pure frontend, no external dependencies.
- **Pomodoro**: 25-minute focus / 5-minute break timer with custom durations and local persistence.

---

## 7. Long-term: a dynamic third-party plugin market?

The current static registry is a deliberate trade-off: one tiny installer, offline startup, stable data model. To evolve into an online plugin ecosystem later, a `PluginManifest` + dynamic loader can be layered on top of `registry.ts`:

- keep `PluginMeta` as the common manifest shape for built-in and external plugins;
- replace the static `view` field with a validated dynamic import + manifest schema;
- store external plugins in their own data directory with explicit permission declarations.

That is tracked in `docs/ROADMAP.md` after v0.8.0. Until then, the fastest way to add a tool is to follow this guide and submit a PR—or ask your AI coding agent to do it for you.