<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref } from "vue";
import Icon from "@/components/Icon.vue";
import { api, errText } from "@/core/api";
import { toast } from "@/core/toast";
import type { Note } from "@/core/types";
import { debounce, formatClock, formatTime, oneLine } from "@/core/utils";

const props = defineProps<{ initialNoteId?: string | null }>();

const notes = ref<Note[]>([]);
const query = ref("");
const draft = ref<Note | null>(null);
const saveState = ref<"saved" | "saving" | "dirty">("saved");
const confirmDelete = ref(false);
const titleEl = ref<HTMLInputElement | null>(null);
let confirmTimer: ReturnType<typeof setTimeout> | undefined;
let saving = false;

function sortNotes(list: Note[]): Note[] {
  return [...list].sort(
    (a, b) => Number(b.pinned) - Number(a.pinned) || b.updatedAt - a.updatedAt,
  );
}

const filtered = computed(() => {
  const q = query.value.trim().toLowerCase();
  if (!q) return notes.value;
  return notes.value.filter(
    (n) => n.title.toLowerCase().includes(q) || n.content.toLowerCase().includes(q),
  );
});

const saveLabel = computed(() => {
  if (saveState.value === "saving") return "保存中…";
  if (saveState.value === "dirty") return "未保存";
  return draft.value ? `已保存 ${formatClock(draft.value.updatedAt)}` : "";
});

async function load() {
  try {
    notes.value = sortNotes(await api.notesList());
  } catch (e) {
    toast(errText(e), "error");
    return;
  }
  const target = props.initialNoteId
    ? notes.value.find((n) => n.id === props.initialNoteId)
    : notes.value[0];
  if (target) select(target);
}

function select(note: Note) {
  void flushSave();
  draft.value = { ...note };
  saveState.value = "saved";
  confirmDelete.value = false;
}

async function saveNow() {
  const d = draft.value;
  if (!d || saving) return;
  saving = true;
  saveState.value = "saving";
  try {
    const updated = await api.noteUpdate({ ...d });
    if (draft.value && draft.value.id === updated.id) {
      draft.value.updatedAt = updated.updatedAt;
      draft.value.pinned = updated.pinned;
    }
    const idx = notes.value.findIndex((n) => n.id === updated.id);
    if (idx >= 0) {
      notes.value[idx] = { ...notes.value[idx], ...updated };
      notes.value = sortNotes(notes.value);
    }
    saveState.value = "saved";
  } catch (e) {
    saveState.value = "dirty";
    toast(errText(e), "error");
  } finally {
    saving = false;
  }
}

function flushSave() {
  debouncedSave.cancel();
  if (draft.value && saveState.value !== "saved") {
    return saveNow();
  }
  return Promise.resolve();
}

const debouncedSave = debounce(() => void saveNow(), 450);

function onEdited() {
  saveState.value = "dirty";
  debouncedSave();
}

async function newNote() {
  await flushSave();
  try {
    const n = await api.noteCreate();
    notes.value = sortNotes([n, ...notes.value]);
    query.value = "";
    select(n);
    await nextTick();
    titleEl.value?.focus();
  } catch (e) {
    toast(errText(e), "error");
  }
}

async function togglePin() {
  const d = draft.value;
  if (!d) return;
  try {
    d.pinned = !d.pinned;
    await flushSave();
    await saveNow();
    // 以服务端结果为准刷新列表顺序
    notes.value = sortNotes(await api.notesList());
    toast(d.pinned ? "已置顶" : "已取消置顶", "success");
  } catch (e) {
    toast(errText(e), "error");
  }
}

async function onDeleteClick() {
  const d = draft.value;
  if (!d) return;
  if (!confirmDelete.value) {
    confirmDelete.value = true;
    confirmTimer = setTimeout(() => (confirmDelete.value = false), 2600);
    return;
  }
  if (confirmTimer) clearTimeout(confirmTimer);
  confirmDelete.value = false;
  debouncedSave.cancel();
  try {
    await api.noteDelete(d.id);
    notes.value = notes.value.filter((n) => n.id !== d.id);
    draft.value = notes.value.length ? { ...notes.value[0] } : null;
    saveState.value = "saved";
    toast("已删除备忘录");
  } catch (e) {
    toast(errText(e), "error");
  }
}

onMounted(() => void load());
onBeforeUnmount(() => {
  debouncedSave.cancel();
  void flushSave();
});
</script>

<template>
  <div class="view notes-view">
    <div class="notes-pane">
      <div class="notes-pane-head">
        <div class="search-mini grow">
          <Icon name="search" :size="14" />
          <input v-model="query" placeholder="搜索备忘录…" spellcheck="false" />
        </div>
        <button class="btn-primary sm" title="新建备忘录" @click="newNote">
          <Icon name="plus" :size="14" />
          新建
        </button>
      </div>

      <div v-if="filtered.length" class="notes-list">
        <button
          v-for="n in filtered"
          :key="n.id"
          class="note-item"
          :class="{ active: draft?.id === n.id }"
          @click="select(n)"
        >
          <div class="note-item-top">
            <span class="note-item-title">{{ n.title || "无标题" }}</span>
            <Icon v-if="n.pinned" name="star-filled" :size="12" class="note-star" />
          </div>
          <div class="note-item-snippet">{{ oneLine(n.content, 46) || "（空）" }}</div>
          <div class="note-item-time">{{ formatTime(n.updatedAt) }}</div>
        </button>
      </div>
      <div v-else class="empty small">
        <Icon name="note" :size="28" />
        <div class="empty-title">{{ query ? "没有匹配的备忘录" : "还没有备忘录" }}</div>
        <div class="empty-sub">{{ query ? "换个关键词试试" : "点击右上角「新建」开始记录" }}</div>
      </div>
    </div>

    <div class="editor-pane">
      <template v-if="draft">
        <div class="editor-head">
          <input
            ref="titleEl"
            v-model="draft.title"
            class="editor-title"
            placeholder="标题"
            spellcheck="false"
            @input="onEdited"
          />
          <div class="editor-actions">
            <button
              class="icon-btn"
              :class="{ on: draft.pinned }"
              :title="draft.pinned ? '取消置顶' : '置顶'"
              @click="togglePin"
            >
              <Icon :name="draft.pinned ? 'star-filled' : 'star'" :size="15" />
            </button>
            <button class="icon-btn danger" title="删除" @click="onDeleteClick">
              <Icon name="trash" :size="15" />
            </button>
          </div>
        </div>
        <textarea
          v-model="draft.content"
          class="editor-body"
          placeholder="开始输入… 内容会自动保存"
          spellcheck="false"
          @input="onEdited"
        />
        <div class="editor-foot">
          <span class="save-state" :class="saveState">{{ saveLabel }}</span>
          <span class="editor-count">{{ draft.content.length }} 字</span>
        </div>
      </template>

      <div v-else class="empty">
        <Icon name="note" :size="34" />
        <div class="empty-title">选择或新建一篇备忘录</div>
        <div class="empty-sub">所有内容只保存在本机</div>
      </div>
    </div>
  </div>
</template>