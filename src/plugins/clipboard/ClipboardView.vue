<script setup lang="ts">
import { onBeforeUnmount, onMounted, reactive, ref, watch } from "vue";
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
    toast(removed > 0 ? `已清空 ${removed} 条（收藏保留）` : "没有可清空的条目");
    await load();
  } catch (e) {
    toast(errText(e), "error");
  }
}

const onClipboardChanged = debounce(() => void load(), 250);

onMounted(async () => {
  await load();
  unlisten = await listen("clipboard-changed", () => onClipboardChanged());
});

onBeforeUnmount(() => {
  unlisten?.();
  debouncedLoad.cancel();
  onClipboardChanged.cancel();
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
        <div class="clip-thumb" :class="{ img: it.kind === 'image' }">
          <img v-if="it.kind === 'image' && imgCache[it.id]" :src="imgCache[it.id]" alt="" />
          <Icon v-else :name="it.kind === 'image' ? 'image' : 'text'" :size="17" />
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
      <span v-if="loading" class="foot-loading">· 加载中…</span>
    </div>
  </div>
</template>