<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, reactive, ref, watch } from "vue";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import Icon from "@/components/Icon.vue";
import type { IconName } from "@/components/icons";
import { api, errText } from "@/core/api";
import { toast } from "@/core/toast";
import type { ClipItem, Note, PluginId } from "@/core/types";
import { debounce, formatTime, hotkeyKeys, oneLine } from "@/core/utils";
import type { PluginMeta } from "@/plugins/registry";
import { tryCalc } from "@/plugins/calculator/eval";

defineProps<{ plugins: PluginMeta[] }>();

const emit = defineEmits<{
  (e: "open", payload: { id: PluginId; query?: string; noteId?: string }): void;
  (e: "translate", text: string): void;
  (e: "new-note", text: string): void;
}>();

interface Row {
  key: string;
  icon: IconName;
  color: string;
  title: string;
  sub: string;
  tag: string;
  run: () => void | Promise<void>;
}

const query = ref("");
const inputEl = ref<HTMLInputElement | null>(null);
const rowsEl = ref<HTMLElement | null>(null);
const selected = ref(0);
const clipResults = ref<ClipItem[]>([]);
const notesAll = ref<Note[]>([]);
const counts = reactive({ clip: 0, notes: 0, history: 0 });
const hotkeyBadges = ref<string[]>(["双击", "Ctrl"]);

const trimmed = computed(() => query.value.trim());

// 算式即时计算（首页统一搜索直接出结果）
const calcText = computed<string | null>(() => {
  const q = trimmed.value;
  if (!q || q.length > 80) return null;
  return tryCalc(q);
});

// 10 / 13 位纯数字 → 时间戳换算预览
const unixText = computed<string | null>(() => {
  const q = trimmed.value;
  if (!/^\d{10}$/.test(q) && !/^\d{13}$/.test(q)) return null;
  const d = new Date(q.length === 10 ? Number(q) * 1000 : Number(q));
  if (Number.isNaN(d.getTime())) return null;
  const p = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())} ${p(d.getHours())}:${p(d.getMinutes())}:${p(d.getSeconds())}`;
});

const noteResults = computed<Note[]>(() => {
  const q = trimmed.value.toLowerCase();
  if (!q) return [];
  return notesAll.value
    .filter((n) => n.title.toLowerCase().includes(q) || n.content.toLowerCase().includes(q))
    .slice(0, 5);
});

const rows = computed<Row[]>(() => {
  const q = trimmed.value;
  if (!q) return [];
  const list: Row[] = [];
  const calc = calcText.value;
  if (calc !== null && calc !== q) {
    const val = calc;
    list.push({
      key: "action-calc",
      icon: "calculator",
      color: "#ff8a5c",
      title: `= ${val}`,
      sub: `计算「${oneLine(q, 34)}」 · Enter 复制结果`,
      tag: "计算",
      run: async () => {
        try {
          await api.copyText(val);
          toast(`已复制结果 ${val}`, "success");
        } catch (e) {
          toast(errText(e), "error");
        }
      },
    });
  }
  const unix = unixText.value;
  if (unix) {
    const formatted = unix;
    list.push({
      key: "action-unix",
      icon: "clock",
      color: "#5cc8ff",
      title: `时间戳 → ${formatted}`,
      sub: `Unix ${q} · Enter 复制转换后的本地时间`,
      tag: "时间戳",
      run: async () => {
        try {
          await api.copyText(formatted);
          toast("时间已复制", "success");
        } catch (e) {
          toast(errText(e), "error");
        }
      },
    });
  }
  list.push(
    {
      key: "action-translate",
      icon: "translate",
      color: "#3ddc97",
      title: `翻译「${oneLine(q, 30)}」`,
      sub: "打开翻译插件并立即翻译这段文字",
      tag: "翻译",
      run: () => emit("translate", q),
    },
    {
      key: "action-clipboard-search",
      icon: "clipboard",
      color: "#6c8cff",
      title: `在剪贴板中搜索「${oneLine(q, 26)}」`,
      sub: "按关键词筛选剪贴板历史",
      tag: "剪贴板",
      run: () => emit("open", { id: "clipboard", query: q }),
    },
    {
      key: "action-new-note",
      icon: "plus",
      color: "#f5b545",
      title: `新建备忘录「${oneLine(q, 26)}」`,
      sub: "以这段文字为内容新建一条备忘录",
      tag: "备忘录",
      run: () => emit("new-note", q),
    },
  );
  for (const c of clipResults.value.slice(0, 5)) {
    list.push({
      key: `clip-${c.id}`,
      icon: c.kind === "image" ? "image" : "text",
      color: "#6c8cff",
      title: c.preview,
      sub: `剪贴板 · ${formatTime(c.createdAt)}${c.pinned ? " · 已收藏" : ""}`,
      tag: "复制",
      run: async () => {
        try {
          await api.clipboardCopy(c.id);
          toast("已复制到剪贴板", "success");
        } catch (e) {
          toast(errText(e), "error");
        }
      },
    });
  }
  for (const n of noteResults.value) {
    list.push({
      key: `note-${n.id}`,
      icon: "note",
      color: "#f5b545",
      title: n.title || oneLine(n.content, 30) || "无标题备忘录",
      sub: `备忘录 · ${formatTime(n.updatedAt)} · ${oneLine(n.content, 40)}`,
      tag: "打开",
      run: () => emit("open", { id: "notes", noteId: n.id }),
    });
  }
  return list;
});

watch(rows, () => {
  selected.value = 0;
});

watch(selected, async () => {
  await nextTick();
  rowsEl.value?.querySelector(".row.sel")?.scrollIntoView({ block: "nearest" });
});

const searchClips = debounce(async (q: string) => {
  if (!q) {
    clipResults.value = [];
    return;
  }
  try {
    const list = await api.clipboardList(q, "all");
    if (q === trimmed.value) clipResults.value = list.slice(0, 5);
  } catch {
    clipResults.value = [];
  }
}, 150);

watch(query, (v) => {
  const q = v.trim();
  if (!q) clipResults.value = [];
  searchClips(q);
});

function onSearchKeydown(e: KeyboardEvent) {
  if (e.key === "ArrowDown") {
    e.preventDefault();
    if (rows.value.length) selected.value = (selected.value + 1) % rows.value.length;
  } else if (e.key === "ArrowUp") {
    e.preventDefault();
    if (rows.value.length) selected.value = (selected.value - 1 + rows.value.length) % rows.value.length;
  } else if (e.key === "Enter") {
    e.preventDefault();
    void rows.value[selected.value]?.run();
  } else if (e.key === "Escape") {
    if (query.value) {
      query.value = "";
      e.stopPropagation();
    } else {
      void api.hideMain().catch(() => {});
      e.stopPropagation();
    }
  }
}

function statText(id: PluginId): string {
  switch (id) {
    case "clipboard":
      return `${counts.clip} 条记录`;
    case "notes":
      return `${counts.notes} 篇笔记`;
    case "translator":
      return `${counts.history} 条记录`;
    case "calculator":
      return "支持函数与百分号";
    case "screenshot":
      return "区域 · 整屏 · 延时";
    case "timestamp":
      return "秒 / 毫秒双向换算";
    case "codec":
      return "UTF-8 安全 · 本地处理";
    case "json":
      return "错误行列定位";
    case "password":
      return "crypto 随机 · 强度评估";
    default:
      return "";
  }
}

async function refreshStats() {
  try {
    const [clips, notes, history, activeHotkey] = await Promise.all([
      api.clipboardList(null, "all"),
      api.notesList(),
      api.translateHistory(),
      api.getActiveHotkey(),
    ]);
    counts.clip = clips.length;
    notesAll.value = notes;
    counts.notes = notes.length;
    counts.history = history.length;
    // 显示「实际生效」的呼出方式（可能与设置里保存的不同：被占用时已自动回退）
    if (activeHotkey) hotkeyBadges.value = hotkeyKeys(activeHotkey);
  } catch {
    /* 首页统计失败不阻塞使用 */
  }
}

const debouncedRefresh = debounce(() => void refreshStats(), 250);
let unlistenFocus: UnlistenFn | undefined;
let unlistenClip: UnlistenFn | undefined;

onMounted(async () => {
  inputEl.value?.focus();
  void refreshStats();
  // 窗口每次重新显示（重新获得焦点）或剪贴板变化时刷新统计，避免显示启动时缓存的旧数据
  try {
    unlistenFocus = await getCurrentWindow().onFocusChanged(({ payload: focused }) => {
      if (focused) debouncedRefresh();
    });
  } catch {
    /* 忽略 */
  }
  try {
    unlistenClip = await listen("clipboard-changed", () => debouncedRefresh());
  } catch {
    /* 忽略 */
  }
});

onBeforeUnmount(() => {
  unlistenFocus?.();
  unlistenClip?.();
  debouncedRefresh.cancel();
});
</script>

<template>
  <div class="view home" :class="{ searching: !!trimmed }">
    <div class="home-hero">
      <div class="brand-row">
        <div class="brand-logo">
          <Icon name="zap" :size="25" />
        </div>
        <div class="brand-text">
          <div class="brand-kicker">LOCAL WORKSPACE · PRIVATE BY DESIGN</div>
          <h1>QuickToolbox</h1>
          <p class="brand-sub">
            <span class="live-dot" aria-hidden="true" />
            本地效率工具箱 · 已启用 <b>{{ plugins.length }}</b> 个插件
          </p>
        </div>
      </div>

      <div class="hero-search">
        <Icon name="search" :size="18" class="hero-search-icon" />
        <input
          ref="inputEl"
          v-model="query"
          class="hero-input"
          placeholder="搜索剪贴板 / 备忘录，输入算式直接计算，或输入一句话翻译…"
          spellcheck="false"
          @keydown="onSearchKeydown"
        />
        <button v-if="query" class="clear-x" title="清空" @click="query = ''">
          <Icon name="close" :size="13" />
        </button>
        <span v-else class="kbd-group">
          <kbd v-for="k in hotkeyBadges" :key="k" class="kbd">{{ k }}</kbd>
        </span>
      </div>
    </div>

    <template v-if="!trimmed">
      <div class="home-scroll">
        <div v-if="plugins.length" class="cards" :class="`count-${Math.min(plugins.length, 5)}`">
          <button
            v-for="(p, i) in plugins"
            :key="p.id"
            class="plugin-card"
            :style="{ '--accent': p.accent, '--i': i }"
            @click="emit('open', { id: p.id })"
          >
            <div class="pc-top">
              <div class="pc-icon" :style="{ '--accent': p.accent }">
                <Icon :name="p.icon" :size="21" />
              </div>
              <div class="pc-name">{{ p.name }}</div>
              <span class="pc-arrow" aria-hidden="true">
                <Icon name="arrow-up-right" :size="14" />
              </span>
            </div>
            <div class="pc-tag">{{ p.tagline }}</div>
            <div class="pc-desc">{{ p.description }}</div>
            <div class="pc-stat">{{ statText(p.id) }}</div>
          </button>
        </div>
        <div v-else class="home-empty">
          <div class="home-empty-icon"><Icon name="heart" :size="26" /></div>
          <div class="home-empty-title">主菜单还没有插件</div>
          <div class="home-empty-sub">去插件市场点亮爱心，把需要的工具加进主菜单；以后想用随时再加回来。</div>
          <button class="btn-primary" @click="emit('open', { id: 'market' })">
            <Icon name="market" :size="15" />
            去插件市场逛逛
          </button>
        </div>
        <div class="home-tips">
          <span><kbd class="kbd sm">↑</kbd><kbd class="kbd sm">↓</kbd> 选择</span>
          <span><kbd class="kbd sm">Enter</kbd> 确认</span>
          <span><kbd class="kbd sm">Esc</kbd> 收起</span>
          <span class="privacy"><Icon name="lock" :size="11" /> 所有数据仅保存在本机</span>
        </div>
      </div>
    </template>

    <template v-else>
      <div ref="rowsEl" class="rows">
        <div
          v-for="(r, i) in rows"
          :key="r.key"
          class="row"
          :class="{ sel: i === selected }"
          @mouseenter="selected = i"
          @click="r.run()"
        >
          <div class="row-icon" :style="{ color: r.color, background: `${r.color}1c` }">
            <Icon :name="r.icon" :size="16" />
          </div>
          <div class="row-main">
            <div class="row-title">{{ r.title }}</div>
            <div class="row-sub">{{ r.sub }}</div>
          </div>
          <span class="row-tag">{{ r.tag }}</span>
          <Icon name="chevron-right" :size="14" class="row-enter" />
        </div>
      </div>
    </template>
  </div>
</template>