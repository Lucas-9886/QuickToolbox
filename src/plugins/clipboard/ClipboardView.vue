<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, reactive, ref, watch } from "vue";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import Icon from "@/components/Icon.vue";
import { api, errText } from "@/core/api";
import { toast } from "@/core/toast";
import type { ClipItem, ClipboardKindFilter } from "@/core/types";
import { debounce, formatTime } from "@/core/utils";

const props = defineProps<{ initialQuery?: string }>();

const query = ref(props.initialQuery ?? "");
const kind = ref<ClipboardKindFilter>("all");
const items = ref<ClipItem[]>([]);
const loading = ref(false);
const imgCache = reactive<Record<string, string>>({});
const confirmClear = ref(false);
let confirmTimer: ReturnType<typeof setTimeout> | undefined;
let unlisten: UnlistenFn | undefined;

// ---- 图片灯箱（放大预览） ----
const lightbox = ref<ClipItem | null>(null);
const zoom = ref(1);
const offset = reactive({ x: 0, y: 0 });
const dragging = ref(false);
let dragStart = { x: 0, y: 0, ox: 0, oy: 0 };
const zoomPct = computed(() => `${Math.round(zoom.value * 100)}%`);

const TABS: { id: ClipboardKindFilter; label: string }[] = [
  { id: "all", label: "全部" },
  { id: "text", label: "文本" },
  { id: "image", label: "图片" },
  { id: "pinned", label: "收藏" },
];

async function loadImages(list: ClipItem[]) {
  const missing = list.filter((it) => it.kind === "image" && !imgCache[it.id] && it.imagePath);
  await Promise.all(
    missing.map(async (it) => {
      try {
        imgCache[it.id] = await api.imageDataUrl(it.id);
      } catch {
        /* 图片缺失时保留占位图标 */
      }
    }),
  );
}

async function load() {
  loading.value = true;
  try {
    const list = await api.clipboardList(query.value.trim() || null, kind.value);
    items.value = list;
    void loadImages(list);
  } catch (e) {
    toast(errText(e), "error");
  } finally {
    loading.value = false;
  }
}

const debouncedLoad = debounce(() => void load(), 120);
watch([query, kind], () => debouncedLoad());

async function copy(it: ClipItem) {
  try {
    await api.clipboardCopy(it.id);
    toast("已复制到剪贴板", "success");
  } catch (e) {
    toast(errText(e), "error");
  }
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

// ---------------------------- 灯箱交互 ----------------------------

const clamp = (v: number, min: number, max: number) => Math.min(max, Math.max(min, v));

async function openPreview(it: ClipItem) {
  if (it.kind !== "image") return;
  if (!imgCache[it.id]) {
    try {
      imgCache[it.id] = await api.imageDataUrl(it.id);
    } catch {
      /* 加载失败时灯箱显示加载中，不阻断操作 */
    }
  }
  zoom.value = 1;
  offset.x = 0;
  offset.y = 0;
  dragging.value = false;
  lightbox.value = it;
}

function closePreview() {
  lightbox.value = null;
  dragging.value = false;
}

function zoomBy(factor: number) {
  zoom.value = clamp(zoom.value * factor, 0.25, 6);
  if (zoom.value <= 1) {
    offset.x = 0;
    offset.y = 0;
  }
}

function zoomTo(v: number) {
  zoom.value = clamp(v, 0.25, 6);
  offset.x = 0;
  offset.y = 0;
}

function toggleActual() {
  if (zoom.value === 1) {
    zoom.value = 2;
    offset.x = 0;
    offset.y = 0;
  } else {
    zoomTo(1);
  }
}

function onWheel(e: WheelEvent) {
  zoomBy(e.deltaY < 0 ? 1.12 : 1 / 1.12);
}

function onPointerDown(e: PointerEvent) {
  if (e.button !== 0) return;
  e.preventDefault();
  dragging.value = true;
  dragStart = { x: e.clientX, y: e.clientY, ox: offset.x, oy: offset.y };
  (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
}

function onPointerMove(e: PointerEvent) {
  if (!dragging.value) return;
  offset.x = dragStart.ox + (e.clientX - dragStart.x);
  offset.y = dragStart.oy + (e.clientY - dragStart.y);
}

function onPointerUp(e: PointerEvent) {
  if (!dragging.value) return;
  dragging.value = false;
  try {
    (e.currentTarget as HTMLElement).releasePointerCapture(e.pointerId);
  } catch {
    /* 忽略 */
  }
}

function onWindowKeydown(e: KeyboardEvent) {
  if (!lightbox.value) return;
  if (e.key === "Escape") {
    e.preventDefault();
    e.stopPropagation();
    closePreview();
  } else if (e.key === "+" || e.key === "=") {
    e.preventDefault();
    e.stopPropagation();
    zoomBy(1.2);
  } else if (e.key === "-" || e.key === "_") {
    e.preventDefault();
    e.stopPropagation();
    zoomBy(1 / 1.2);
  } else if (e.key === "0") {
    e.preventDefault();
    e.stopPropagation();
    zoomTo(1);
  }
}

const onClipboardChanged = debounce(() => void load(), 250);

onMounted(async () => {
  await load();
  unlisten = await listen("clipboard-changed", () => onClipboardChanged());
  window.addEventListener("keydown", onWindowKeydown, true);
});

onBeforeUnmount(() => {
  unlisten?.();
  window.removeEventListener("keydown", onWindowKeydown, true);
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
        </button>
      </div>
      <div class="search-mini">
        <Icon name="search" :size="14" />
        <input v-model="query" placeholder="搜索剪贴板内容…" spellcheck="false" />
        <button v-if="query" class="clear-x" title="清空搜索" @click="query = ''">
          <Icon name="close" :size="12" />
        </button>
      </div>
      <button class="btn-ghost danger" :disabled="!items.length" @click="onClearClick">
        {{ confirmClear ? "确认清空？" : "清空" }}
      </button>
    </div>

    <div v-if="items.length" class="list clip-list">
      <div
        v-for="it in items"
        :key="it.id"
        class="clip-row"
        :class="{ pinned: it.pinned }"
        @click="copy(it)"
      >
        <button
          v-if="it.kind === 'image'"
          class="clip-thumb img clickable"
          title="点击查看大图"
          @click.stop="openPreview(it)"
        >
          <img v-if="imgCache[it.id]" :src="imgCache[it.id]" alt="" />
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
            <span>{{ it.kind === "text" ? `${it.chars} 字符` : "图片" }}</span>
            <span v-if="it.pinned" class="meta-star">· 已收藏</span>
          </div>
        </div>
        <div class="clip-actions" @click.stop>
          <button v-if="it.kind === 'image'" class="icon-btn" title="查看大图" @click="openPreview(it)">
            <Icon name="zoom-in" :size="15" />
          </button>
          <button
            class="icon-btn"
            :class="{ on: it.pinned }"
            :title="it.pinned ? '取消收藏' : '收藏（不会被自动清理）'"
            @click="toggleStar(it)"
          >
            <Icon :name="it.pinned ? 'star-filled' : 'star'" :size="15" />
          </button>
          <button class="icon-btn" title="置顶到桌面" @click="pinToDesktop(it)">
            <Icon name="pin" :size="15" />
          </button>
          <button class="icon-btn" title="复制到剪贴板" @click="copy(it)">
            <Icon name="copy" :size="15" />
          </button>
          <button class="icon-btn danger" title="删除" @click="removeItem(it)">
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

    <div class="view-foot">
      <span>共 {{ items.length }} 条</span>
      <span>·</span>
      <span>点击条目复制回剪贴板</span>
      <span>·</span>
      <span>点击图片缩略图可放大查看</span>
      <span v-if="loading" class="foot-loading">· 加载中…</span>
    </div>

    <!-- 图片放大预览灯箱 -->
    <div v-if="lightbox" class="lightbox" @wheel.prevent="onWheel" @click.self="closePreview">
      <div class="lb-top">
        <div class="lb-info">
          <Icon name="image" :size="15" />
          <span class="lb-title">{{ lightbox.preview }}</span>
          <span class="lb-time">{{ formatTime(lightbox.createdAt) }}</span>
        </div>
        <div class="lb-actions">
          <button class="icon-btn" title="缩小 (-)" @click="zoomBy(1 / 1.2)">
            <Icon name="zoom-out" :size="16" />
          </button>
          <button class="lb-pct" title="重置为 100% (0)" @click="zoomTo(1)">{{ zoomPct }}</button>
          <button class="icon-btn" title="放大 (+)" @click="zoomBy(1.2)">
            <Icon name="zoom-in" :size="16" />
          </button>
          <button class="btn-ghost sm" title="切换 适应窗口 / 200%" @click="toggleActual">
            <Icon name="fit" :size="13" />
            适应 / 1:1
          </button>
          <span class="lb-sep" />
          <button class="icon-btn" title="复制图片" @click="copy(lightbox)">
            <Icon name="copy" :size="15" />
          </button>
          <button class="icon-btn" title="置顶到桌面" @click="pinToDesktop(lightbox)">
            <Icon name="pin" :size="15" />
          </button>
          <button class="icon-btn" title="关闭 (Esc)" @click="closePreview">
            <Icon name="close" :size="16" />
          </button>
        </div>
      </div>
      <div class="lb-stage" @click.self="closePreview" @dblclick.self="closePreview">
        <img
          v-if="imgCache[lightbox.id]"
          :src="imgCache[lightbox.id]"
          class="lb-img"
          :class="{ dragging }"
          :style="{ transform: `translate(${offset.x}px, ${offset.y}px) scale(${zoom})` }"
          alt=""
          draggable="false"
          @pointerdown="onPointerDown"
          @pointermove="onPointerMove"
          @pointerup="onPointerUp"
          @pointercancel="onPointerUp"
          @dblclick.stop="toggleActual"
        />
        <div v-else class="lb-loading">图片加载中…</div>
      </div>
      <div class="lb-foot">滚轮缩放 · 按住拖动 · 双击 100% / 200% · Esc 关闭</div>
    </div>
  </div>
</template>