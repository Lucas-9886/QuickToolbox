<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import Icon from "@/components/Icon.vue";
import PinView from "@/components/PinView.vue";
import ScreenshotOverlay from "@/components/ScreenshotOverlay.vue";
import ScreenshotCountdown from "@/components/ScreenshotCountdown.vue";
import SettingsModal from "@/components/SettingsModal.vue";
import { api, errText } from "@/core/api";
import { toast, toastKind, toastMessage } from "@/core/toast";
import type { PluginId, Settings } from "@/core/types";
import { DEFAULT_FAVORITES, PLUGINS } from "@/plugins/registry";
import ClipboardView from "@/plugins/clipboard/ClipboardView.vue";
import NotesView from "@/plugins/notes/NotesView.vue";
import TranslateView from "@/plugins/translator/TranslateView.vue";
import ScreenshotView from "@/plugins/screenshot/ScreenshotView.vue";
import CalculatorView from "@/plugins/calculator/CalculatorView.vue";
import TimestampView from "@/plugins/timestamp/TimestampView.vue";
import CodecView from "@/plugins/codec/CodecView.vue";
import JsonView from "@/plugins/json/JsonView.vue";
import PasswordView from "@/plugins/password/PasswordView.vue";
import HomeView from "@/views/HomeView.vue";
import MarketView from "@/views/MarketView.vue";

// 同一份前端代码同时服务「主面板」与「桌面置顶便签窗」：
// 便签窗的窗口 label 形如 "pin-<pinId>"，据此识别自己是哪个置顶便签
import { getCurrentWindow } from "@tauri-apps/api/window";

function safeWindowLabel(): string {
  try {
    return getCurrentWindow().label;
  } catch {
    return "";
  }
}
const winLabel = safeWindowLabel();
const pinId = winLabel.startsWith("pin-") ? winLabel.slice(4) : "";
const shotOverlayIndex = winLabel.startsWith("shot-overlay-")
  ? Number(winLabel.slice("shot-overlay-".length))
  : -1;
const countdownSecs = winLabel.startsWith("shot-countdown-")
  ? Math.max(1, Number(winLabel.slice("shot-countdown-".length)) || 3)
  : 0;
/** 独立全屏 / 小窗（置顶便签、截屏覆盖层、截屏倒计时）不启动主面板逻辑 */
const standaloneWindow = Boolean(pinId) || shotOverlayIndex >= 0 || countdownSecs > 0;

const active = ref<PluginId>("home");
const settingsOpen = ref(false);
const settings = ref<Settings | null>(null);
/** 已收藏到主菜单的插件 id（来自设置 favoritePlugins） */
const favorites = ref<string[]>([...DEFAULT_FAVORITES]);
const clipboardQuery = ref<string | undefined>(undefined);
const notesTarget = ref<string | null>(null);
const translatePrefill = ref<string | undefined>(undefined);
const translateSeq = ref(0);
let unlisten: UnlistenFn | undefined;

const visiblePlugins = computed(() => PLUGINS.filter((p) => favorites.value.includes(p.id)));

const currentTitle = computed(() => {
  if (active.value === "home") return "QuickToolbox";
  if (active.value === "market") return "插件市场";
  return PLUGINS.find((p) => p.id === active.value)?.name ?? "";
});

const isPluginId = (v: unknown): v is PluginId =>
  v === "home" || v === "market" || PLUGINS.some((p) => p.id === v);

function openPlugin(id: PluginId) {
  if (id === "clipboard") clipboardQuery.value = undefined;
  if (id === "notes") notesTarget.value = null;
  active.value = id;
}

function onHomeOpen(payload: { id: PluginId; query?: string; noteId?: string }) {
  if (payload.id === "clipboard") clipboardQuery.value = payload.query;
  if (payload.id === "notes") notesTarget.value = payload.noteId ?? null;
  active.value = payload.id;
}

function onTranslate(text: string) {
  translatePrefill.value = text;
  translateSeq.value += 1;
  active.value = "translator";
}

async function onNewNote(text: string) {
  try {
    const created = await api.noteCreate();
    await api.noteUpdate({ ...created, title: text.slice(0, 24), content: text });
    notesTarget.value = created.id;
    active.value = "notes";
    toast("已新建备忘录", "success");
  } catch (e) {
    toast(errText(e), "error");
  }
}

async function openSettings() {
  if (!settings.value) {
    try {
      settings.value = await api.getSettings();
    } catch (e) {
      toast(errText(e), "error");
      return;
    }
  }
  settingsOpen.value = true;
}

function onSettingsSaved(s: Settings) {
  settings.value = s;
  favorites.value = [...s.favoritePlugins];
}

/** 插件市场里点亮 / 取消爱心后立即刷新主菜单（左侧栏 + 首页卡片） */
function onFavoritesChanged(ids: string[]) {
  favorites.value = [...ids];
  if (settings.value) settings.value = { ...settings.value, favoritePlugins: [...ids] };
}

function onGlobalKeydown(e: KeyboardEvent) {
  if (e.key !== "Escape") return;
  if (settingsOpen.value) {
    settingsOpen.value = false;
    return;
  }
  if (active.value !== "home") {
    active.value = "home";
    return;
  }
  api.hideMain().catch(() => {});
}

onMounted(async () => {
  if (standaloneWindow) return; // 置顶便签窗 / 截屏覆盖层不挂主面板的事件

  try {
    settings.value = await api.getSettings();
    if (Array.isArray(settings.value.favoritePlugins)) {
      favorites.value = [...settings.value.favoritePlugins];
    }
  } catch {
    /* 设置稍后在设置弹窗里再加载 */
  }

  unlisten = await listen<string>("navigate", (event) => {
    if (isPluginId(event.payload)) openPlugin(event.payload);
  });
  window.addEventListener("keydown", onGlobalKeydown);
});

onBeforeUnmount(() => {
  unlisten?.();
  window.removeEventListener("keydown", onGlobalKeydown);
});
</script>

<template>
  <ScreenshotCountdown v-if="countdownSecs > 0" :seconds="countdownSecs" />
  <ScreenshotOverlay v-else-if="shotOverlayIndex >= 0" :index="shotOverlayIndex" />
  <PinView v-else-if="pinId" :pin-id="pinId" />

  <div v-else class="shell">
    <aside class="rail">
      <div class="logo" title="QuickToolbox">
        <Icon name="zap" :size="17" />
      </div>
      <nav class="rail-nav">
        <button
          class="rail-btn"
          :class="{ active: active === 'home' }"
          title="首页"
          aria-label="首页"
          @click="openPlugin('home')"
        >
          <Icon name="home" :size="19" />
        </button>
        <button
          v-for="p in visiblePlugins"
          :key="p.id"
          class="rail-btn"
          :class="{ active: active === p.id }"
          :title="p.name"
          :aria-label="p.name"
          @click="openPlugin(p.id)"
        >
          <Icon :name="p.icon" :size="19" />
        </button>
        <div class="rail-divider" aria-hidden="true" />
        <button
          class="rail-btn"
          :class="{ active: active === 'market' }"
          title="插件市场"
          aria-label="插件市场"
          @click="openPlugin('market')"
        >
          <Icon name="market" :size="19" />
        </button>
      </nav>
      <div class="rail-bottom">
        <button class="rail-btn" title="设置" aria-label="设置" @click="openSettings">
          <Icon name="settings" :size="19" />
        </button>
      </div>
    </aside>

    <div class="main">
      <header class="titlebar" data-tauri-drag-region>
        <div class="titlebar-title" data-tauri-drag-region>
          <button
            v-if="active !== 'home'"
            class="crumb-back"
            title="返回首页"
            @click="openPlugin('home')"
          >
            <Icon name="chevron-right" :size="12" class="flip" />
          </button>
          <span class="title-dot" :class="{ live: active === 'home' }" aria-hidden="true" />
          <span>{{ currentTitle }}</span>
        </div>
        <button class="icon-btn" title="收起 (Esc)" @click="api.hideMain()">
          <Icon name="close" :size="14" />
        </button>
      </header>

      <section class="content">
        <HomeView
          v-if="active === 'home'"
          :plugins="visiblePlugins"
          @open="onHomeOpen"
          @translate="onTranslate"
          @new-note="onNewNote"
        />
        <MarketView
          v-else-if="active === 'market'"
          :favorites="favorites"
          @changed="onFavoritesChanged"
          @open="openPlugin"
        />
        <ClipboardView v-else-if="active === 'clipboard'" :initial-query="clipboardQuery" />
        <NotesView v-else-if="active === 'notes'" :initial-note-id="notesTarget" />
        <TranslateView
          v-else-if="active === 'translator'"
          :key="translateSeq"
          :initial-text="translatePrefill"
        />
        <ScreenshotView v-else-if="active === 'screenshot'" />
        <CalculatorView v-else-if="active === 'calculator'" />
        <TimestampView v-else-if="active === 'timestamp'" />
        <CodecView v-else-if="active === 'codec'" />
        <JsonView v-else-if="active === 'json'" />
        <PasswordView v-else-if="active === 'password'" />
      </section>
    </div>

    <SettingsModal
      v-if="settingsOpen && settings"
      :settings="settings"
      @close="settingsOpen = false"
      @saved="onSettingsSaved"
    />

    <Transition name="toast">
      <div v-if="toastMessage" class="toast" :class="toastKind">{{ toastMessage }}</div>
    </Transition>
  </div>
</template>