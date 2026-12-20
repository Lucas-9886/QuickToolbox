# 开发新工具：插件接入指南

> QuickToolbox 的定位是 **「一个轻量主框架 + 一组可插拔工具」**。  
> 新工具不需要改主框架结构：在插件注册表登记一个 `PluginMeta`、写一个 Vue 视图，就可以自动获得首页卡片、左侧栏入口、插件市场爱心开关、插件统计、统一主题与全局搜索挂载能力。需要本地后端时，再按约定加 Rust 命令即可。
>
> 本文既写给人类开发者，也写给 AI 编码助手。把第 6 节的提示词直接粘贴给 AI，就能让它在本项目里完成一个新工具。

---

## 1. 插件由什么组成

```
新工具「xxx」
├─ src/plugins/xxx/XxxView.vue       必须：工具的全部界面与交互（纯前端工具零 Rust 即可跑）
├─ src/plugins/registry.ts           必须：在 PLUGINS 里登记元数据
├─ src/core/types.ts                 必须：PluginId 联合类型加入 "xxx"
├─ src/components/icons.ts           必须：在 IconName / ICON_PATHS 增加图标
├─ src/App.vue                       必须：import 视图 + 一个 v-else-if 分支
├─ src/views/HomeView.vue            必须：statText 增加一句统计文案（可选：首页搜索直达）
└─ 可选后端
   ├─ src-tauri/src/xxx.rs           Rust 命令模块（仅当需要文件/系统/网络/原生能力）
   ├─ src-tauri/src/lib.rs           mod xxx; + generate_handler![xxx::...]
   ├─ src-tauri/src/store.rs         Data / Settings 增加持久化字段（#[serde(default)]）
   └─ src/core/api.ts                所有前端命令调用的唯一封装
```

主框架如何工作：

| 模块 | 作用 |
| --- | --- |
| `src/plugins/registry.ts` | **唯一插件清单**。`PLUGINS: PluginMeta[]` 记录 `id / name / tagline / description / icon / accent / group`；`group: "core" \| "tool"` 决定插件市场分组 |
| `src/App.vue` | 读取 `settings.favoritePlugins` 过滤 `PLUGINS` 生成侧栏；按 `active` 渲染对应视图；`isPluginId` 自动以 `PLUGINS` 为准 |
| `src/views/HomeView.vue` | 首页卡片、统一搜索（匹配剪贴板 / 备忘录、算式、时间戳、翻译、新建备忘录）与每插件统计徽标 `statText()` |
| `src/views/MarketView.vue` | 读取 `PLUGINS` 渲染插件市场；点爱心修改 `settings.favoritePlugins` 并立刻刷新首页与侧栏 |
| `src/core/api.ts` | 前端调用 Rust 的唯一入口，所有命令都在这里声明参数/返回类型 |
| `src-tauri/src/store.rs` | 本地 `data.json`（原子写）与设置模型；新增字段必须带默认值以兼容旧数据 |

> 说明：当前的「插件市场」是 **本地内置插件市场**（编译进主程序、不联网、零加载开销），爱心开关即启用 / 停用主菜单显示。它不是在线应用商店；本项目的设计取舍是「离线、轻量、可靠」。

---

## 2. 三种插件形态

| 形态 | 参考实现 | 需要的文件 | 典型场景 |
| --- | --- | --- | --- |
| A. 纯前端离线小工具 | `timestamp` / `codec` / `json` / `password` / `calculator` | 上图「必须」部分；**0 行 Rust** | 文本转换、计算、格式化、生成器、离线查看器 |
| B. 带本地后端的工具 | `notes` / `translate` | 上图全部 + `xxx.rs` + `api.ts` + `lib.rs` 命令注册 | 需要读写本地文件/系统能力/网络请求/大量原生处理 |
| C. 系统级插件 | `screenshot`（覆盖层/热键/托盘）、`clipboard`（置顶窗） | B + `capabilities/default.json` 权限 + 窗口/热键/托盘扩展 | 全局热键、沉浸式覆盖层、桌面悬浮窗 |

**选型建议**：能纯前端解决的不要写 Rust；必须联网的功能要显式提示用户，保持「本地优先、数据不出本机」的产品原则。

---

## 3. 手把手：接入一个纯前端小工具（约 5 分钟）

以新增「UUID 生成器」为例（id 为 `uuid`）：

### 3.1 在 `src/core/types.ts` 登记 id

```ts
export type PluginId =
  | "home"
  | "market"
  // ...已有插件
  | "uuid";
```

`ToolPluginId = Exclude<PluginId, "home" | "market">`，自动包含新 id。

### 3.2 在 `src/components/icons.ts` 加图标

```ts
// 1) IconName 联合类型加入 "uuid"
// 2) ICON_PATHS 加入 24×24 线性图标路径（stroke 风格，currentColor）
uuid: '<rect x="4" y="5" width="16" height="14" rx="2.2"/><circle cx="9" cy="12" r="1"/><circle cx="15" cy="12" r="1"/>',
```

### 3.3 写视图 `src/plugins/uuid/UuidView.vue`

可以直接复制 `src/plugins/codec/CodecView.vue` 或 `src/plugins/timestamp/TimestampView.vue` 作为模板：

- 根节点：`<div class="view tool-view uuid-view">`（`global.css` 已提供 `.view` 滚动区、`.tool-view` 内边距、`.tool-bar`、`.tabs/.tab`、`.btn-primary`、`.btn-ghost` 等公共样式）；
- 复制文本统一走 `api.copyText(text)`（同时会同步系统剪贴板），配 `toast("已复制", "success")`；
- 出错用 `toast(errText(e), "error")`，不要 `alert`；
- 图标用 `<Icon name="uuid" :size="18" />`；
- 不要写死颜色字体，沿用 `global.css` 的设计令牌（Aurora Glass 极光玻璃风格）；
- 交互尽量键盘可用（Enter 生成 / 复制，Esc 返回由主框架处理）。

```vue
<script setup lang="ts">
import { ref } from "vue";
import Icon from "@/components/Icon.vue";
import { api, errText } from "@/core/api";
import { toast } from "@/core/toast";

const count = ref(1);
const result = ref("");

function generate() {
  const n = Math.min(20, Math.max(1, Math.round(Number(count.value) || 1)));
  result.value = Array.from(
    { length: n },
    () => crypto.randomUUID(),
  ).join("\n");
}

async function copy() {
  if (!result.value) return;
  try {
    await api.copyText(result.value);
    toast("结果已复制", "success");
  } catch (e) {
    toast(errText(e), "error");
  }
}
</script>

<template>
  <div class="view tool-view uuid-view">
    <div class="tool-bar">
      <div class="tabs"><button class="tab active">UUID v4</button></div>
      <div style="flex: 1"></div>
      <button class="btn-primary sm" @click="generate"><Icon name="uuid" :size="14" /> 生成</button>
      <button class="btn-ghost sm" :disabled="!result" @click="copy"><Icon name="copy" :size="14" /> 复制</button>
    </div>
    <div class="uuid-panel">
      <pre>{{ result || "点击「生成」创建 UUID" }}</pre>
    </div>
  </div>
</template>

<style scoped>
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

> 样式类若公共样式不够，在组件底部加 `<style scoped>`，不要改坏 `global.css` 中现有插件的规则。

### 3.4 在 `src/plugins/registry.ts` 登记

```ts
{
  id: "uuid",
  name: "UUID",
  tagline: "批量生成 · 一键复制",
  description: "基于 Web Crypto 生成标准 UUID v4，支持批量生成与一键复制，完全离线。",
  icon: "uuid",
  accent: "#60a5fa",
  group: "tool",
},
```

如果希望它默认进入主菜单，把 id 加入 `DEFAULT_FAVORITES`，并同步 `src-tauri/src/store.rs` 的 `default_favorite_plugins()`（两处保持一致）。

### 3.5 在 `src/App.vue` 挂载

```ts
import UuidView from "@/plugins/uuid/UuidView.vue";
```

```vue
<UuidView v-else-if="active === 'uuid'" />
```

`isPluginId`、侧栏 `visiblePlugins`、插件市场卡片都会自动识别新插件，无需改动。

### 3.6 在 `src/views/HomeView.vue` 增加统计文案

在 `statText(id)` 的 `switch` 增加：

```ts
case "uuid":
  return "Web Crypto 随机 · 离线";
```

如果希望首页统一搜索框输入关键词时直达该工具，在 `HomeView.vue` 的 `rows` 计算属性里追加动作行（参考计算器与时间戳）。

### 3.7 检查

```powershell
npm run typecheck
.\scripts\check.ps1
npm run tauri:dev
```

启动后在「插件市场」点亮新工具爱心，首页卡片与左侧栏会立刻出现；手动点一遍核心交互，再提交 PR。

---

## 4. 接入本地后端（Rust 命令）

当工具需要访问文件系统、系统 API、网络或原生能力时：

1. **新建模块** `src-tauri/src/xxx.rs`：

   ```rust
   use tauri::State;
   use crate::AppState;

   #[tauri::command]
   pub fn uuid_generate(count: usize) -> Result<Vec<String>, String> {
       let n = count.clamp(1, 20);
       Ok((0..n).map(|_| uuid::Uuid::new_v4().to_string()).collect())
   }
   ```

   访问共享数据用 `state: State<'_, AppState>`，持久化走 `state.store.lock().unwrap()`（先读后改，及时 `store.save()?`）；命令名、参数名遵循 snake_case，前端参数用 camelCase 映射。

2. **注册模块与命令** `src-tauri/src/lib.rs`：

   ```rust
   pub mod xxx;
   // ...
   .invoke_handler(tauri::generate_handler![
       // ...已有命令
       xxx::uuid_generate,
   ])
   ```

3. **前端类型与调用封装**：`src/core/types.ts` 加类型，`src/core/api.ts` 加一行：

   ```ts
   uuidGenerate: (count: number) => call<string[]>("uuid_generate", { count }),
   ```

4. **持久化**（如需保存用户数据）：在 `store.rs` 的 `Data` 或 `Settings` 中加字段并实现 `Default` / `#[serde(default)]`，旧 `data.json` 自动兼容；纯函数逻辑在模块底部写 `#[cfg(test)]` 单元测试。

5. **权限**：如前端需要新的 Tauri 窗口/插件能力，在 `src-tauri/capabilities/default.json` 按最小权限原则增加，例如 `core:window:allow-start-resize-dragging`。

6. **托盘入口（可选）**：在 `lib.rs::build_tray` 增加菜单项并调用 `navigate(app, "xxx")`；如果希望出现在主面板的 `navigate` 事件里，`isPluginId` 会自动放行 `PLUGINS` 中的 id。

---

## 5. 新插件验收清单

- [ ] `npm run typecheck` 0 错误；`.\scripts\check.ps1` 全部通过（前端构建 + Rust 测试）
- [ ] 插件市场出现卡片，点亮 / 取消爱心后首页与左侧栏即时同步；「恢复默认」不受影响（除非有意更新默认收藏）
- [ ] 首页卡片文案、主题色、图标、统计徽标正常，5 个以上收藏时布局不溢出
- [ ] 键盘可用：`Tab` 可聚焦全部控件，`Enter` 主要动作可用；无鼠标也能完成核心流程
- [ ] 空白输入、超长输入、错误输入都有可读提示（toast / 内联错误），不崩溃、不卡死
- [ ] 深色玻璃皮肤统一：使用设计令牌与 `global.css` 公共类，无突兀白底/默认蓝链接
- [ ] 纯本地：不引入遥测；需要联网的请求在 UI 中有说明，失败给出可读错误与降级
- [ ] 不新增第三方依赖 / 不引入外部字体与图片；确需新增依赖需在 PR 描述说明理由与体积影响
- [ ] 更新 `docs/ROADMAP.md` / `CHANGELOG.md`；若改动了架构，同步 `docs/ARCHITECTURE.md`

---

## 6. 交给 AI：直接可用的提示词

> 用法：把仓库克隆到本地（或用你的 AI 编程工具打开仓库目录），复制下面整段，改掉「工具需求」部分即可。  
> 推荐 AI 工具：Claude Code、Codex CLI、Cursor、GitHub Copilot、Cline、豆包 / Trae 等能读写本地仓库并运行终端的 Agent。

```text
你在 QuickToolbox 仓库中工作。这是一个 Tauri 2（Rust）+ Vue 3 + TypeScript + Vite 的
「本地优先桌面效率工具箱」框架：主框架负责侧栏 / 首页 / 插件市场 / 设置 / 托盘 /
低内存 / 全局呼出，插件位于 src/plugins/<id>/，在 src/plugins/registry.ts 登记。

[任务]
新增一个插件「<工具名称>」（id: <kebab-case-id>），加入「离线小工具」分组。

[功能需求]
- <用 1~5 条写清输入、输出、核心交互、边界情况>
- <是否需要本地持久化？是否需要访问文件/系统/网络？>

[先读这些文件，理解约定]
- docs/ADD_PLUGIN.md
- docs/ARCHITECTURE.md
- src/plugins/registry.ts、src/core/types.ts、src/components/icons.ts、src/core/api.ts
- src/App.vue、src/views/HomeView.vue、src/views/MarketView.vue
- 参考实现：src/plugins/codec/CodecView.vue（纯前端小工具）或 src/plugins/timestamp/TimestampView.vue

[硬性约束]
1. 按 docs/ADD_PLUGIN.md 的清单完成接入：types.ts 的 PluginId、icons.ts 的图标、
   registry.ts 的 PluginMeta、App.vue 的视图挂载、HomeView.vue 的 statText（以及可选的首页搜索直达）。
2. 纯前端能完成就不要写 Rust；需要后端时按第 4 节新增 xxx.rs、注册到 generate_handler!，
   并在 src/core/api.ts 做类型化封装；持久化字段必须兼容旧 data.json。
3. 数据本地优先：不添加遥测、不上传用户输入、不引入外部 CDN/字体/图片；
   非必要不新增 npm / cargo 依赖。
4. 视觉沿用 Aurora Glass 极光玻璃皮肤：使用 global.css 的设计令牌和公共类
   （.view.tool-view、.tool-bar、.tabs/.tab、.btn-primary、.btn-ghost 等，设计令牌见 :root），
   组件私有样式放 <style scoped>，不要修改现有插件的样式与行为。
5. 键盘可操作：Tab 可聚焦，Enter 触发主要动作，空输入/错误输入有清楚的提示（toast 或内联）。
6. TypeScript strict 全量通过；Rust 纯逻辑补单元测试（如有）。
7. 不要修改与本次任务无关的文件；不要改动现有 9 个插件的行为。

[验收]
依次运行并确保通过：
- npm run typecheck
- .\scripts\check.ps1
（macOS/Linux 无 PowerShell 时：npm run typecheck && npm run build，并在 src-tauri 运行 cargo test --lib）
最后输出：改动文件列表、插件功能说明、手测步骤、你未能验证的遗留风险。
```

### 示例需求（可直接替换 [功能需求]）

- **正则测试器**：输入正则与测试文本，实时高亮全部匹配与分组，支持 flags（g i m s u）、替换预览、复制匹配结果，全部离线。
- **颜色工具**：HEX / RGB / HSL 互转与取色预览，生成明暗色阶，一键复制 CSS 变量，纯前端。
- **文件哈希**：选择一个本地文件，调用 Rust 计算 SHA-256 / MD5 并显示大小与耗时，不读取文件内容到前端、不联网。
- **番茄钟**：25 分钟专注 / 5 分钟休息倒计时，自定义时长与提示音，本地保存设置；需要时在设置里观察是否可复用系统托盘。
- **Markdown 预览**：输入 Markdown，右侧实时渲染与目录，支持导出 HTML 与复制富文本，纯前端、无外部依赖。

---

## 7. 后续：真正的动态插件市场？

当前选择静态注册是为了「单安装包几 MB、离线秒开、数据模型稳定」。如果要演进为可在线分发的第三方插件生态，可在 `src/plugins/registry.ts` 之上抽象 `PluginManifest` 与动态加载层：

- 保留 `PluginMeta` 作为内置与外部插件共用的清单结构；
- 主框架从「静态 `v-else-if` 路由」改为「动态 import 组件 + manifest 校验」；
- 外部插件放进独立数据目录，加载前做权限声明与沙箱审查。

这属于 `docs/ROADMAP.md` 中 v0.6.0 之后的长期方向；在此之前，欢迎直接通过 PR 把新工具合入内置插件。