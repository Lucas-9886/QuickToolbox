<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import { getCurrentWindow } from "@tauri-apps/api/window";
import Icon from "@/components/Icon.vue";
import { api, errText } from "@/core/api";
import { useImageViewer, type NaturalSize } from "@/core/imageViewer";
import type { PinData } from "@/core/types";
import { formatTime } from "@/core/utils";

const props = defineProps<{ pinId: string }>();

const data = ref<PinData | null>(null);
const imgUrl = ref("");
const imgError = ref(false);
const imgSize = ref<NaturalSize | null>(null);
const stageEl = ref<HTMLElement | null>(null);
const error = ref("");
const top = ref(true);
const copied = ref(false);
let copiedTimer: ReturnType<typeof setTimeout> | undefined;

const viewer = useImageViewer(stageEl, imgSize, { smoothing: 40 });
let winDrag: { x: number; y: number; id: number } | null = null;

type ResizeDir = "East" | "North" | "NorthEast" | "NorthWest" | "South" | "SouthEast" | "SouthWest" | "West";

const RESIZE_HANDLES: { dir: ResizeDir; cls: string }[] = [
  { dir: "North", cls: "n" },
  { dir: "South", cls: "s" },
  { dir: "East", cls: "e" },
  { dir: "West", cls: "w" },
  { dir: "NorthWest", cls: "nw" },
  { dir: "NorthEast", cls: "ne" },
  { dir: "SouthWest", cls: "sw" },
  { dir: "SouthEast", cls: "se" },
];

const item = computed(() => data.value?.item ?? null);
const isImage = computed(() => item.value?.kind === "image");
const timeStr = computed(() => (item.value ? formatTime(item.value.createdAt) : ""));
// 记录图片加载时的显示器缩放比；图片像素 ÷ dpr 得到逻辑尺寸，
// 这样查看器里的 100% 就是「截屏原显示大小」，也与后端创建的 1:1 窗口完全吻合。
const pixelDpr = ref(1);
const pinTitle = computed(() => {
  if (item.value?.kind === "image") {
    return imgSize.value
      ? `图片 · ${Math.round(imgSize.value.w * pixelDpr.value)} × ${Math.round(imgSize.value.h * pixelDpr.value)}`
      : "图片";
  }
  return `剪贴板置顶 · ${timeStr.value}`;
});

const imgStyle = computed(() => {
  const s = imgSize.value;
  if (!s) return {};
  return {
    width: `${s.w}px`,
    height: `${s.h}px`,
    transform: `translate3d(${viewer.view.x}px, ${viewer.view.y}px, 0) scale(${viewer.view.zoom})`,
  };
});

function onImgLoad(e: Event) {
  const img = e.target as HTMLImageElement;
  const nw = img.naturalWidth || img.width;
  const nh = img.naturalHeight || img.height;
  if (nw > 0 && nh > 0) {
    pixelDpr.value = window.devicePixelRatio || 1;
    imgSize.value = { w: nw / pixelDpr.value, h: nh / pixelDpr.value };
  }
}

function onImgError() {
  imgError.value = true;
}

onMounted(async () => {
  try {
    const d = await api.pinGet(props.pinId);
    data.value = d;
    top.value = d.entry.alwaysOnTop;
    if (d.item?.kind === "image") {
      imgUrl.value = await api.imageDataUrl(d.item.id);
    }
  } catch (e) {
    error.value = errText(e);
  }
  window.addEventListener("keydown", onKeydown);
});

onBeforeUnmount(() => {
  window.removeEventListener("keydown", onKeydown);
  if (copiedTimer) clearTimeout(copiedTimer);
});

async function copy() {
  if (!item.value) return;
  try {
    if (item.value.kind === "text") {
      await api.copyText(item.value.text);
    } else {
      await api.clipboardCopy(item.value.id);
    }
    copied.value = true;
    if (copiedTimer) clearTimeout(copiedTimer);
    copiedTimer = setTimeout(() => (copied.value = false), 1200);
  } catch (e) {
    error.value = errText(e);
  }
}

async function toggleTop() {
  top.value = !top.value;
  try {
    await api.pinSetAlwaysOnTop(props.pinId, top.value);
  } catch (e) {
    error.value = errText(e);
  }
}

async function close() {
  try {
    await api.pinClose(props.pinId);
  } catch (e) {
    error.value = errText(e);
  }
}

async function startResize(dir: ResizeDir) {
  try {
    await getCurrentWindow().startResizeDragging(dir);
  } catch {
    /* 窗口正在关闭等情况忽略 */
  }
}

function onStagePointerDown(e: PointerEvent) {
  if (!imgSize.value) return;
  if (e.pointerType === "mouse" && e.button !== 0) return;
  if (viewer.canPan.value) {
    viewer.onPointerDown(e);
    return;
  }
  // 适应窗口（图片完整可见）时：按住图片拖动整个置顶窗；放大后再拖动就是平移画面
  winDrag = { x: e.clientX, y: e.clientY, id: e.pointerId };
  e.preventDefault();
}

function onStagePointerMove(e: PointerEvent) {
  if (winDrag) {
    if (e.pointerId !== winDrag.id) return;
    if (Math.hypot(e.clientX - winDrag.x, e.clientY - winDrag.y) >= 4) {
      winDrag = null;
      void getCurrentWindow()
        .startDragging()
        .catch(() => {});
    }
    return;
  }
  viewer.onPointerMove(e);
}

function onStagePointerUp(e: PointerEvent) {
  if (winDrag) {
    if (e.pointerId === winDrag.id) winDrag = null;
    return;
  }
  viewer.onPointerUp(e);
}

function onStagePointerCancel(e: PointerEvent) {
  if (winDrag) {
    winDrag = null;
    return;
  }
  viewer.onPointerCancel(e);
}

function onKeydown(e: KeyboardEvent) {
  if (item.value?.kind !== "image" || !imgSize.value) return;
  if (e.ctrlKey || e.metaKey || e.altKey) return;
  if (e.key === "+" || e.key === "=") {
    e.preventDefault();
    viewer.zoomBy(1.25);
  } else if (e.key === "-" || e.key === "_") {
    e.preventDefault();
    viewer.zoomBy(1 / 1.25);
  } else if (e.key === "0") {
    e.preventDefault();
    viewer.fitToStage();
  } else if (e.key === "1") {
    e.preventDefault();
    viewer.actualSize();
  }
}
</script>

<template>
  <div class="pin-shell" :class="{ floating: top, 'image-only': isImage && !imgError, 'pin-loading': !item && !error }">
    <header v-if="item && item.kind === 'text'" class="pin-head" data-tauri-drag-region>
      <span class="pin-dot" :class="{ on: top }" />
      <span class="pin-title" data-tauri-drag-region>{{ pinTitle }}</span>
      <div class="pin-actions" @pointerdown.stop>
        <button class="icon-btn" :class="{ on: top }" title="总在最前" @click="toggleTop">
          <Icon name="top" :size="13" />
        </button>
        <button class="icon-btn" title="复制内容" @click="copy">
          <Icon :name="copied ? 'check' : 'copy'" :size="13" />
        </button>
        <button class="icon-btn" title="取消置顶" @click="close">
          <Icon name="close" :size="13" />
        </button>
      </div>
    </header>

    <!-- 图片置顶：默认只显示图片本身；悬停才浮出轻量控制，不占画布空间 -->
    <div v-if="isImage && !imgError" class="pin-image-actions" @pointerdown.stop>
      <button class="icon-btn" :class="{ on: top }" title="总在最前" @click="toggleTop">
        <Icon name="top" :size="13" />
      </button>
      <button class="icon-btn" title="复制图片" @click="copy">
        <Icon :name="copied ? 'check' : 'copy'" :size="13" />
      </button>
      <button class="icon-btn" title="取消置顶" @click="close">
        <Icon name="close" :size="13" />
      </button>
    </div>

    <div v-if="item && item.kind === 'text'" class="pin-body">
      <pre class="pin-text">{{ item.text }}</pre>
    </div>

    <div
      v-else-if="item && imgUrl"
      ref="stageEl"
      class="pin-body pin-stage"
      :class="{ canpan: viewer.canPan.value, panning: viewer.view.dragging }"
      @wheel.prevent="viewer.onWheel"
      @pointerdown="onStagePointerDown"
      @pointermove="onStagePointerMove"
      @pointerup="onStagePointerUp"
      @pointercancel="onStagePointerCancel"
      @dblclick="viewer.toggleFitActual"
    >
      <img
        v-show="!!imgSize"
        class="pin-img"
        :style="imgStyle"
        :src="imgUrl"
        alt=""
        draggable="false"
        @load="onImgLoad"
        @error="onImgError"
      />
      <div v-if="!imgSize" class="pin-empty">{{ imgError ? "图片加载失败" : "图片加载中…" }}</div>

      <div
        v-show="!!imgSize"
        class="pin-zoom-bar"
        title="滚轮定点缩放 · 放大后拖动平移 · 适应状态拖动图片可移动窗口"
        @pointerdown.stop
        @pointermove.stop
        @pointerup.stop
        @dblclick.stop
        @wheel.prevent
      >
        <button class="pin-zoom-btn" title="缩小（-）" @click="viewer.zoomBy(1 / 1.25)">
          <Icon name="zoom-out" :size="13" />
        </button>
        <button class="pin-zoom-btn pin-zoom-pct" title="适应窗口（0）" @click="viewer.fitToStage()">
          {{ viewer.zoomPct.value }}%
        </button>
        <button class="pin-zoom-btn" title="放大（+）" @click="viewer.zoomBy(1.25)">
          <Icon name="zoom-in" :size="13" />
        </button>
        <span class="pin-zoom-sep" />
        <button
          class="pin-zoom-btn"
          :class="{ active: viewer.isFit.value }"
          title="适应窗口（0 / 双击图片）"
          @click="viewer.fitToStage()"
        >
          适应
        </button>
        <button
          class="pin-zoom-btn"
          :class="{ active: viewer.isActual.value }"
          title="实际像素 1:1（1）"
          @click="viewer.actualSize()"
        >
          1:1
        </button>
      </div>
    </div>

    <div v-else-if="error || imgError || (item && item.kind !== 'image')" class="pin-body">
      <div class="pin-empty">{{ error || (imgError ? "图片加载失败" : "原条目已删除") }}</div>
    </div>

    <!-- 自绘 8 向窗口缩放把手（无边框窗口原生边缘不可拖） -->
    <div
      v-for="h in RESIZE_HANDLES"
      :key="h.dir"
      class="pin-resize"
      :class="h.cls"
      @pointerdown.stop.prevent="startResize(h.dir)"
    />
  </div>
</template>