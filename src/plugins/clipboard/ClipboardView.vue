<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, reactive, ref, watch } from "vue";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import Icon from "@/components/Icon.vue";
import { api, errText } from "@/core/api";
import { useImageViewer, type NaturalSize } from "@/core/imageViewer";
import { toast } from "@/core/toast";
import type { ClipItem, ClipboardKindFilter } from "@/core/types";
import { debounce, formatTime } from "@/core/utils";

const props = defineProps<{ initialQuery?: string }>();

const query = ref(props.initialQuery ?? "");
const kind = ref<ClipboardKindFilter>("all");
const items = ref<ClipItem[]>([]);
const loading = ref(false);
const imgCache = reactive<Record<string, string>>({});
const imgMeta = reactive<Record<string, NaturalSize>>({});
const confirmClear = ref(false);
const searchInput = ref<HTMLInputElement | null>(null);
const listEl = ref<HTMLElement | null>(null);
const selected = ref(-1);
const counts = reactive({ all: 0, text: 0, image: 0, pinned: 0 });
let confirmTimer: ReturnType<typeof setTimeout> | undefined;
let unlisten: UnlistenFn | undefined;

// ---- 文本全文预览 ----
const textPeek = ref<ClipItem | null>(null);

// ---- 图片灯箱（放大预览） ----
const lightbox = ref<ClipItem | null>(null);
const lbStage = ref<HTMLElement | null>(null);
const lbSize = ref<NaturalSize | null>(null);
const viewer = useImageViewer(lbStage, lbSize);
const stageDown = { x: 0, y: 0, moved: false };

const TABS: { id: ClipboardKindFilter; label: string }[] = [
  { id: "all", label: "全部" },
  { id: "text", label: "文本" },
  { id: "image", label: "图片" },
  { id: "pinned", label: "收藏" },
];

const imgItems = computed(() => items.value.filter((it) => it.kind === "image" && imgCache[it.id]));
const lbIndex = computed(() => (lightbox.value ? imgItems.value.findIndex((it) => it.id === lightbox.value!.id) : -1));

const lbImgStyle = computed(() => {
  const s = lbSize.value;
  if (!s) return {};
  return {
    width: `${s.w}px`,
    height: `${s.h}px`,
    transform: `translate3d(${viewer.view.x}px, ${viewer.view.y}px, 0) scale(${viewer.view.zoom})`,
  };
});

function decodeMeta(url: string, id: string): Promise<NaturalSize | null> {
  return new Promise((resolve) => {
    const img = new Image();
    img.onload = () => {
      const m = { w: img.naturalWidth || img.width, h: img.naturalHeight || img.height };
      if (m.w > 0 && m.h > 0) {
        imgMeta[id] = m;
        resolve(m);
      } else {
        resolve(null);
      }
    };
    img.onerror = () => resolve(null);
    img.src = url;
  });
}

async function loadImages(list: ClipItem[]) {
  const missing = list.filter((it) => it.kind === "image" && !imgCache[it.id] && it.imagePath);
  await Promise.all(
    missing.map(async (it) => {
      try {
        const url = await api.imageDataUrl(it.id);
        imgCache[it.id] = url;
        if (!imgMeta[it.id]) void decodeMeta(url, it.id);
      } catch {
        /* 图片缺失时保留占位图标 */
      }
    }),
  );
  // 已缓存但尚未解码尺寸的也补一次
  for (const it of list) {
    if (it.kind === "image" && imgCache[it.id] && !imgMeta[it.id]) void decodeMeta(imgCache[it.id], it.id);
  }
}

function updateCounts(all: ClipItem[]) {
  counts.all = all.length;
  counts.text = all.filter((it) => it.kind === "text").length;
  counts.image = all.filter((it) => it.kind === "image").length;
  counts.pinned = all.filter((it) => it.pinned).length;
}

async function load() {
  loading.value = true;
  try {
    const q = query.value.trim() || null;
    const [list, all] = await Promise.all([
      api.clipboardList(q, kind.value),
      kind.value === "all" && !q ? Promise.resolve(null) : api.clipboardList(null, "all"),
    ]);
    const prevId = items.value[selected.value]?.id;
    // 收藏永远排在前面，其余按时间倒序（与 Ditto / EcoPaste 的「固定条目置顶」一致）
    const sorted =
      kind.value === "pinned"
        ? list
        : [...list].sort((a, b) => Number(b.pinned) - Number(a.pinned) || b.createdAt - a.createdAt);
    items.value = sorted;
    if (all) updateCounts(all);
    else if (kind.value === "all" && !q) updateCounts(list);

    if (lightbox.value) {
      const fresh = sorted.find((it) => it.id === lightbox.value?.id);
      if (!fresh) {
        closePreview();
      } else {
        lightbox.value = fresh;
      }
    }
    if (textPeek.value) {
      const fresh = sorted.find((it) => it.id === textPeek.value?.id);
      textPeek.value = fresh ?? null;
    }

    if (sorted.length === 0) {
      selected.value = -1;
    } else if (prevId) {
      const idx = sorted.findIndex((it) => it.id === prevId);
      selected.value = idx >= 0 ? idx : Math.min(Math.max(selected.value, 0), sorted.length - 1);
    } else {
      selected.value = Math.min(Math.max(selected.value, 0), sorted.length - 1);
    }
    void loadImages(sorted);
  } catch (e) {
    toast(errText(e), "error");
  } finally {
    loading.value = false;
  }
}

const debouncedLoad = debounce(() => {
  selected.value = 0;
  void load();
}, 120);

watch([query, kind], () => debouncedLoad());

async function copy(it: ClipItem) {
  try {
    await api.clipboardCopy(it.id);
    toast("已复制到剪贴板", "success");
  } catch (e) {
    toast(errText(e), "error");
  }
}

function selectAndCopy(it: ClipItem, idx: number) {
  selected.value = idx;
  void copy(it);
}

async function pinToDesktop(it: ClipItem) {
  try {
    await api.pinToDesktop(it.id);
    toast("已置顶到桌面", "success");
  } catch (e) {
    toast(errText(e), "error");
  }
}

async function toggleStar(it: ClipItem) {
  try {
    await api.clipboardSetPinned(it.id, !it.pinned);
    toast(it.pinned ? "已取消收藏" : "已收藏（不会被自动清理）", "success");
    await load();
  } catch (e) {
    toast(errText(e), "error");
  }
}

async function removeItem(it: ClipItem) {
  try {
    await api.clipboardDelete(it.id);
    if (lightbox.value?.id === it.id) closePreview();
    if (textPeek.value?.id === it.id) closeTextPeek();
    toast("已删除");
    await load();
  } catch (e) {
    toast(errText(e), "error");
  }
}

async function onClearClick() {
  if (!confirmClear.value) {
    confirmClear.value = true;
    confirmTimer = setTimeout(() => (confirmClear.value = false), 2600);
    return;
  }
  if (confirmTimer) clearTimeout(confirmTimer);
  confirmClear.value = false;
  try {
    const removed = await api.clipboardClear(true);
    if (lightbox.value && !items.value.some((it) => it.id === lightbox.value?.id && it.pinned)) closePreview();
    toast(removed > 0 ? `已清空 ${removed} 条（收藏保留）` : "没有可清空的条目");
    await load();
  } catch (e) {
    toast(errText(e), "error");
  }
}

// ---------------------------- 键盘导航 / 选中 ----------------------------

function scrollSelectedIntoView() {
  void nextTick(() => {
    const idx = selected.value;
    if (idx < 0) return;
    const el = listEl.value?.querySelector<HTMLElement>(`[data-idx="${idx}"]`);
    el?.scrollIntoView({ block: "nearest" });
  });
}

/** 鼠标点过侧栏 / 标签页后焦点会留在按钮上；用键盘移动选中项时把焦点还给列表，保证空格 / 回车可用 */
function blurActiveUnlessSearch() {
  const ae = document.activeElement as HTMLElement | null;
  if (!ae || ae === document.body || ae === searchInput.value) return;
  if (ae.closest(".clipboard-view") || ae.closest(".rail")) ae.blur();
}

function moveSelection(delta: number) {
  const len = items.value.length;
  if (!len) return;
  blurActiveUnlessSearch();
  if (selected.value < 0) selected.value = delta > 0 ? 0 : len - 1;
  else selected.value = (selected.value + delta + len) % len;
  scrollSelectedIntoView();
}

function selectEdge(first: boolean) {
  const len = items.value.length;
  if (!len) return;
  blurActiveUnlessSearch();
  selected.value = first ? 0 : len - 1;
  scrollSelectedIntoView();
}

function openSelectedPreview(it: ClipItem) {
  if (it.kind === "image") {
    void openPreview(it);
  } else {
    closePreview();
    textPeek.value = it;
  }
}

function closeTextPeek() {
  textPeek.value = null;
}

function onListKeydown(e: KeyboardEvent) {
  if (lightbox.value || textPeek.value) return;
  const target = e.target as HTMLElement | null;
  const inSearch = !!target && (target === searchInput.value || !!target.closest("input, textarea, [contenteditable='true']"));
  const onControl = !!target?.closest(".clipboard-view button, .clipboard-view a, .clipboard-view select");

  if (e.ctrlKey || e.metaKey) {
    const k = e.key.toLowerCase();
    if (k === "f") {
      e.preventDefault();
      searchInput.value?.focus();
      searchInput.value?.select();
    } else if (k === "d") {
      const it = items.value[selected.value];
      if (it) {
        e.preventDefault();
        void toggleStar(it);
      }
    } else if (/^[1-9]$/.test(e.key)) {
      const it = items.value[Number(e.key) - 1];
      if (it) {
        e.preventDefault();
        selected.value = Number(e.key) - 1;
        void copy(it);
      }
    }
    return;
  }
  if (e.altKey) return;
  if (inSearch) return; // 搜索框内的方向键 / Enter / Esc 由 onSearchKeydown 处理

  if (onControl && (e.key === "Enter" || e.key === " ")) return; // 保留按钮 / 标签页的默认激活
  switch (e.key) {
    case "ArrowDown":
      e.preventDefault();
      moveSelection(1);
      break;
    case "ArrowUp":
      e.preventDefault();
      moveSelection(-1);
      break;
    case "Home":
      e.preventDefault();
      selectEdge(true);
      break;
    case "End":
      e.preventDefault();
      selectEdge(false);
      break;
    case "Enter": {
      const it = items.value[selected.value];
      if (it) {
        e.preventDefault();
        void copy(it);
      }
      break;
    }
    case " ": {
      const it = items.value[selected.value];
      if (it) {
        e.preventDefault();
        openSelectedPreview(it);
      }
      break;
    }
    case "Delete":
    case "Backspace": {
      const it = items.value[selected.value];
      if (it) {
        e.preventDefault();
        void removeItem(it);
      }
      break;
    }
    case "/":
      e.preventDefault();
      searchInput.value?.focus();
      searchInput.value?.select();
      break;
    default:
      break;
  }
}

function onSearchKeydown(e: KeyboardEvent) {
  if (e.key === "Escape") {
    e.preventDefault();
    e.stopPropagation();
    if (query.value) {
      query.value = "";
    } else {
      searchInput.value?.blur();
    }
  } else if (e.key === "ArrowDown") {
    e.preventDefault();
    searchInput.value?.blur();
    moveSelection(1);
  } else if (e.key === "ArrowUp") {
    e.preventDefault();
    searchInput.value?.blur();
    moveSelection(-1);
  } else if (e.key === "Enter") {
    e.preventDefault();
    const it = items.value[selected.value] ?? items.value[0];
    if (it) void copy(it);
  }
}

// ---------------------------- 图片灯箱交互 ----------------------------

async function openPreview(it: ClipItem) {
  if (it.kind !== "image") return;
  closeTextPeek();
  if (!imgCache[it.id]) {
    try {
      imgCache[it.id] = await api.imageDataUrl(it.id);
    } catch {
      toast("图片文件缺失或无法读取", "error");
      return;
    }
  }
  const meta = imgMeta[it.id] ?? (await decodeMeta(imgCache[it.id], it.id));
  lbSize.value = meta;
  lightbox.value = it;
  await nextTick();
  if (meta) {
    lbSize.value = { ...meta };
    viewer.fitToStage(false);
  }
}

function closePreview() {
  lightbox.value = null;
  lbSize.value = null;
}

function onLbImgLoad(e: Event) {
  const img = e.target as HTMLImageElement;
  const m = { w: img.naturalWidth || img.width, h: img.naturalHeight || img.height };
  if (m.w <= 0 || m.h <= 0) return;
  if (lightbox.value) {
    const changed = !imgMeta[lightbox.value.id] || imgMeta[lightbox.value.id].w !== m.w || imgMeta[lightbox.value.id].h !== m.h;
    imgMeta[lightbox.value.id] = m;
    if (changed || !lbSize.value) lbSize.value = { ...m };
  }
}

function stepImage(dir: number) {
  const list = imgItems.value;
  if (list.length < 2) return;
  const idx = lbIndex.value;
  const next = list[(idx + dir + list.length) % list.length];
  if (next) void openPreview(next);
}

function onStagePointerDown(e: PointerEvent) {
  stageDown.x = e.clientX;
  stageDown.y = e.clientY;
  stageDown.moved = false;
  viewer.onPointerDown(e);
}

function onStagePointerMove(e: PointerEvent) {
  if (Math.hypot(e.clientX - stageDown.x, e.clientY - stageDown.y) > 4) stageDown.moved = true;
  viewer.onPointerMove(e);
}

function insideDisplayedImage(clientX: number, clientY: number): boolean {
  const el = lbStage.value;
  const s = lbSize.value;
  if (!el || !s) return false;
  const r = el.getBoundingClientRect();
  const cx = r.left + r.width / 2 + viewer.view.x;
  const cy = r.top + r.height / 2 + viewer.view.y;
  const hw = (s.w * viewer.view.zoom) / 2;
  const hh = (s.h * viewer.view.zoom) / 2;
  return clientX >= cx - hw && clientX <= cx + hw && clientY >= cy - hh && clientY <= cy + hh;
}

function onStageClick(e: MouseEvent) {
  if (stageDown.moved) return;
  if (insideDisplayedImage(e.clientX, e.clientY)) return;
  closePreview();
}

function onWindowKeydownCapture(e: KeyboardEvent) {
  if (lightbox.value) {
    if (e.key === "Escape" || e.key === " ") {
      e.preventDefault();
      e.stopPropagation();
      closePreview();
    } else if (e.key === "+" || e.key === "=") {
      e.preventDefault();
      e.stopPropagation();
      viewer.zoomBy(1.25);
    } else if (e.key === "-" || e.key === "_") {
      e.preventDefault();
      e.stopPropagation();
      viewer.zoomBy(1 / 1.25);
    } else if (e.key === "0") {
      e.preventDefault();
      e.stopPropagation();
      viewer.fitToStage();
    } else if (e.key === "1") {
      e.preventDefault();
      e.stopPropagation();
      viewer.actualSize();
    } else if (e.key === "ArrowLeft" || e.key === "[" || e.key === "PageUp") {
      e.preventDefault();
      e.stopPropagation();
      stepImage(-1);
    } else if (e.key === "ArrowRight" || e.key === "]" || e.key === "PageDown") {
      e.preventDefault();
      e.stopPropagation();
      stepImage(1);
    } else if (e.ctrlKey || e.metaKey || e.altKey) {
      const k = e.key.toLowerCase();
      if (k === "c" || k === "p") {
        e.preventDefault();
        e.stopPropagation();
        if (lightbox.value) {
          if (k === "c") void copy(lightbox.value);
          else void pinToDesktop(lightbox.value);
        }
      }
    }
    return;
  }
  if (textPeek.value) {
    if (e.key === "Escape" || e.key === " ") {
      e.preventDefault();
      e.stopPropagation();
      closeTextPeek();
    }
  }
}

const onClipboardChanged = debounce(() => void load(), 250);

onMounted(async () => {
  await load();
  if (items.value.length && selected.value < 0) selected.value = 0;
  unlisten = await listen("clipboard-changed", () => onClipboardChanged());
  window.addEventListener("keydown", onWindowKeydownCapture, true);
  window.addEventListener("keydown", onListKeydown);
});

onBeforeUnmount(() => {
  unlisten?.();
  window.removeEventListener("keydown", onWindowKeydownCapture, true);
  window.removeEventListener("keydown", onListKeydown);
  debouncedLoad.cancel();
  onClipboardChanged.cancel();
  if (confirmTimer) clearTimeout(confirmTimer);
});
</script>

<template>
  <div class="view clipboard-view">
    <div class="view-head">
      <div class="tabs" role="tablist">
        <button
          v-for="t in TABS"
          :key="t.id"
          class="tab"
          :class="{ active: kind === t.id }"
          role="tab"
          @click="kind = t.id"
        >
          {{ t.label }}
          <span class="tab-count">{{ counts[t.id] }}</span>
        </button>
      </div>
      <div class="search-mini">
        <Icon name="search" :size="14" />
        <input
          ref="searchInput"
          v-model="query"
          placeholder="搜索剪贴板内容…（Ctrl+F）"
          spellcheck="false"
          @keydown="onSearchKeydown"
        />
        <button v-if="query" class="clear-x" title="清空搜索" @click="query = ''">
          <Icon name="close" :size="12" />
        </button>
      </div>
      <button class="btn-ghost danger" :disabled="!items.length" @click="onClearClick">
        {{ confirmClear ? "确认清空？" : "清空" }}
      </button>
    </div>

    <div v-if="items.length" ref="listEl" class="list clip-list">
      <div
        v-for="(it, idx) in items"
        :key="it.id"
        :data-idx="idx"
        class="clip-row"
        :class="{ pinned: it.pinned, selected: idx === selected }"
        @mouseenter="selected = idx"
        @click="selectAndCopy(it, idx)"
      >
        <button
          v-if="it.kind === 'image'"
          class="clip-thumb img clickable"
          title="点击查看大图（空格预览）"
          @click.stop="openPreview(it)"
        >
          <img v-if="imgCache[it.id]" :src="imgCache[it.id]" alt="" draggable="false" />
          <Icon v-else name="image" :size="17" />
          <span class="thumb-zoom"><Icon name="zoom-in" :size="14" /></span>
        </button>
        <div v-else class="clip-thumb">
          <Icon name="text" :size="17" />
        </div>
        <div class="clip-body">
          <div class="clip-text" :class="{ mono: it.kind === 'text' }">
            {{ it.preview }}
          </div>
          <div class="clip-meta">
            <span>{{ formatTime(it.createdAt) }}</span>
            <span>·</span>
            <span v-if="it.kind === 'text'">{{ it.chars }} 字符</span>
            <span v-else-if="imgMeta[it.id]" class="meta-dims">{{ imgMeta[it.id].w }} × {{ imgMeta[it.id].h }} px</span>
            <span v-else>图片</span>
            <span v-if="it.pinned" class="meta-star">· 已收藏</span>
            <span v-if="idx < 9" class="meta-key">Ctrl+{{ idx + 1 }}</span>
          </div>
        </div>
        <div class="clip-actions" @click.stop>
          <button v-if="it.kind === 'image'" class="icon-btn" title="查看大图（空格）" @click="openPreview(it)">
            <Icon name="zoom-in" :size="15" />
          </button>
          <button
            class="icon-btn"
            :class="{ on: it.pinned }"
            :title="it.pinned ? '取消收藏（Ctrl+D）' : '收藏（不会被自动清理）'"
            @click="toggleStar(it)"
          >
            <Icon :name="it.pinned ? 'star-filled' : 'star'" :size="15" />
          </button>
          <button class="icon-btn" title="置顶到桌面" @click="pinToDesktop(it)">
            <Icon name="pin" :size="15" />
          </button>
          <button class="icon-btn" title="复制到剪贴板（Enter）" @click="copy(it)">
            <Icon name="copy" :size="15" />
          </button>
          <button class="icon-btn danger" title="删除（Delete）" @click="removeItem(it)">
            <Icon name="trash" :size="15" />
          </button>
        </div>
      </div>
    </div>

    <div v-else class="empty">
      <Icon name="clipboard" :size="34" />
      <div class="empty-title">{{ query ? "没有匹配的剪贴板记录" : "还没有剪贴板记录" }}</div>
      <div class="empty-sub">
        {{ query ? "换个关键词试试" : "复制任意文字或图片后，会自动出现在这里" }}
      </div>
    </div>

    <div class="view-foot clip-foot">
      <span><kbd class="kbd sm">↑</kbd><kbd class="kbd sm">↓</kbd> 选择</span>
      <span>·</span>
      <span><kbd class="kbd sm">Enter</kbd> 复制</span>
      <span>·</span>
      <span><kbd class="kbd sm">空格</kbd> 预览</span>
      <span>·</span>
      <span><kbd class="kbd sm">Ctrl</kbd><kbd class="kbd sm">D</kbd> 收藏</span>
      <span>·</span>
      <span><kbd class="kbd sm">Del</kbd> 删除</span>
      <span>·</span>
      <span><kbd class="kbd sm">Ctrl</kbd><kbd class="kbd sm">1-9</kbd> 快复制</span>
      <span class="foot-spacer" />
      <span>共 {{ items.length }} 条</span>
      <span v-if="loading" class="foot-loading">· 加载中…</span>
    </div>

    <!-- 文本全文预览 -->
    <div v-if="textPeek" class="tp-mask" @click.self="closeTextPeek">
      <div class="tp-card">
        <header class="tp-head">
          <div class="tp-title">
            <Icon name="text" :size="15" />
            <span>文本预览</span>
            <span class="tp-meta">{{ formatTime(textPeek.createdAt) }} · {{ textPeek.chars }} 字符</span>
          </div>
          <div class="tp-actions">
            <button class="btn-ghost sm" @click="copy(textPeek)">
              <Icon name="copy" :size="13" />
              复制
            </button>
            <button class="btn-ghost sm" @click="pinToDesktop(textPeek)">
              <Icon name="pin" :size="13" />
              置顶
            </button>
            <button class="icon-btn" title="关闭（Esc / 空格）" @click="closeTextPeek">
              <Icon name="close" :size="15" />
            </button>
          </div>
        </header>
        <pre class="tp-body">{{ textPeek.text }}</pre>
        <footer class="tp-foot">
          <kbd class="kbd sm">Esc</kbd> / <kbd class="kbd sm">空格</kbd> 关闭
        </footer>
      </div>
    </div>

    <!-- 图片放大预览灯箱 -->
    <div v-if="lightbox" class="lightbox" @wheel.prevent="viewer.onWheel">
      <div class="lb-top">
        <div class="lb-info">
          <Icon name="image" :size="15" />
          <span class="lb-title">{{ lightbox.preview || "图片" }}</span>
          <span v-if="lbSize" class="lb-dim">{{ lbSize.w }} × {{ lbSize.h }} px</span>
          <span class="lb-time">{{ formatTime(lightbox.createdAt) }}</span>
        </div>
        <div class="lb-actions">
          <div class="lb-zoom-group">
            <button class="lb-tool" title="缩小（-）" @click="viewer.zoomBy(1 / 1.25)">
              <Icon name="zoom-out" :size="16" />
            </button>
            <button class="lb-pct" title="适应窗口（0）" @click="viewer.fitToStage()">{{ viewer.zoomPct.value }}%</button>
            <button class="lb-tool" title="放大（+）" @click="viewer.zoomBy(1.25)">
              <Icon name="zoom-in" :size="16" />
            </button>
          </div>
          <div class="lb-seg">
            <button
              class="lb-seg-btn"
              :class="{ active: viewer.isFit.value }"
              title="适应窗口（0 / 双击图片）"
              @click="viewer.fitToStage()"
            >
              <Icon name="fit" :size="13" />
              适应
            </button>
            <button
              class="lb-seg-btn"
              :class="{ active: viewer.isActual.value }"
              title="实际像素 1:1（1）"
              @click="viewer.actualSize()"
            >
              1:1
            </button>
          </div>
          <span class="lb-sep" />
          <button class="icon-btn" title="复制图片" @click="copy(lightbox)">
            <Icon name="copy" :size="15" />
          </button>
          <button class="icon-btn" title="置顶到桌面" @click="pinToDesktop(lightbox)">
            <Icon name="pin" :size="15" />
          </button>
          <button class="icon-btn" title="关闭（Esc）" @click="closePreview">
            <Icon name="close" :size="16" />
          </button>
        </div>
      </div>

      <div
        ref="lbStage"
        class="lb-stage"
        :class="{ canpan: viewer.canPan.value, dragging: viewer.view.dragging }"
        @pointerdown="onStagePointerDown"
        @pointermove="onStagePointerMove"
        @pointerup="viewer.onPointerUp"
        @pointercancel="viewer.onPointerCancel"
        @click="onStageClick"
        @dblclick="viewer.toggleFitActual"
      >
        <img
          v-if="imgCache[lightbox.id]"
          :src="imgCache[lightbox.id]"
          class="lb-img"
          :style="lbImgStyle"
          alt=""
          draggable="false"
          @load="onLbImgLoad"
        />
        <div v-else class="lb-loading">图片加载中…</div>

        <template v-if="imgItems.length > 1">
          <button class="lb-nav prev" title="上一张（← / [）" @pointerdown.stop @dblclick.stop @click.stop="stepImage(-1)">
            <Icon name="chevron-right" :size="18" />
          </button>
          <button class="lb-nav next" title="下一张（→ / ]）" @pointerdown.stop @dblclick.stop @click.stop="stepImage(1)">
            <Icon name="chevron-right" :size="18" />
          </button>
        </template>
      </div>

      <div class="lb-foot">
        <span class="lb-hint">
          滚轮 / 双指以指针为中心缩放 · 拖动平移 · 双击 适应↔1:1 · ←/→ 切换图片 · Esc 关闭
        </span>
        <span class="lb-status">
          <span v-if="lbSize">{{ lbSize.w }} × {{ lbSize.h }} px</span>
          <span v-if="imgItems.length > 1" class="lb-count">{{ lbIndex + 1 }} / {{ imgItems.length }}</span>
        </span>
      </div>
    </div>
  </div>
</template>