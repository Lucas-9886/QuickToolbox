<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import Icon from "@/components/Icon.vue";
import { api, errText } from "@/core/api";
import type { PinData } from "@/core/types";
import { formatTime } from "@/core/utils";

const props = defineProps<{ pinId: string }>();

const data = ref<PinData | null>(null);
const imgUrl = ref("");
const error = ref("");
const top = ref(true);
const copied = ref(false);
const zoomed = ref(false);
let copiedTimer: ReturnType<typeof setTimeout> | undefined;

const item = computed(() => data.value?.item ?? null);
const timeStr = computed(() => (item.value ? formatTime(item.value.createdAt) : ""));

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
</script>

<template>
  <div class="pin-shell" :class="{ floating: top }">
    <header class="pin-head" data-tauri-drag-region>
      <span class="pin-dot" :class="{ on: top }" />
      <span class="pin-title" data-tauri-drag-region>剪贴板置顶 · {{ timeStr }}</span>
      <div class="pin-actions">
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
    <div class="pin-body">
      <pre v-if="item && item.kind === 'text'" class="pin-text">{{ item.text }}</pre>
      <img
        v-else-if="imgUrl"
        class="pin-img"
        :class="{ zoomed }"
        :src="imgUrl"
        alt=""
        :title="zoomed ? '点击适应窗口' : '点击查看原始大小'"
        @click="zoomed = !zoomed"
      />
      <div v-else class="pin-empty">{{ error || "原条目已删除" }}</div>
    </div>
  </div>
</template>