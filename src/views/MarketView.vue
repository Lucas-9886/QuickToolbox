<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import Icon from "@/components/Icon.vue";
import { api, errText } from "@/core/api";
import { toast } from "@/core/toast";
import type { Settings, ToolPluginId } from "@/core/types";
import {
  DEFAULT_FAVORITES,
  GROUP_META,
  GROUP_ORDER,
  PLUGINS,
  type PluginMeta,
} from "@/plugins/registry";

const props = defineProps<{ favorites: string[] }>();
const emit = defineEmits<{
  (e: "changed", ids: string[]): void;
  (e: "open", id: ToolPluginId): void;
}>();

const settings = ref<Settings | null>(null);
const savingId = ref<string | null>(null);
const groupedPlugins = computed(() =>
  GROUP_ORDER.map((group) => ({
    group,
    meta: GROUP_META[group],
    plugins: PLUGINS.filter((p) => p.group === group),
  })),
);
const isFav = (id: string) => props.favorites.includes(id);
const enabledCount = computed(() => PLUGINS.filter((p) => props.favorites.includes(p.id)).length);

onMounted(async () => {
  try {
    settings.value = await api.getSettings();
  } catch {
    /* 稍后在切换时重新读取 */
  }
});

async function persist(next: string[], msg: string, prev: string[]) {
  emit("changed", next);
  if (!settings.value) {
    try {
      settings.value = await api.getSettings();
    } catch (e) {
      emit("changed", prev);
      toast(errText(e), "error");
      return;
    }
  }
  try {
    const updated = await api.updateSettings({ ...settings.value, favoritePlugins: next });
    settings.value = updated;
    emit("changed", [...updated.favoritePlugins]);
    toast(msg, "success");
  } catch (e) {
    emit("changed", prev);
    toast(errText(e), "error");
  }
}

async function toggle(p: PluginMeta) {
  if (savingId.value) return;
  savingId.value = p.id;
  const prev = [...props.favorites];
  const has = isFav(p.id);
  const next = has ? prev.filter((x) => x !== p.id) : [...prev, p.id];
  try {
    await persist(next, has ? `已从主菜单移除「${p.name}」` : `已添加「${p.name}」到主菜单`, prev);
  } finally {
    savingId.value = null;
  }
}

async function resetDefault() {
  if (savingId.value) return;
  savingId.value = "reset";
  const prev = [...props.favorites];
  try {
    await persist([...DEFAULT_FAVORITES], "已恢复默认主菜单", prev);
  } finally {
    savingId.value = null;
  }
}
</script>

<template>
  <div class="view market-view">
    <div class="market-head">
      <div class="market-head-main">
        <div class="market-title">
          <span class="market-title-icon"><Icon name="market" :size="17" /></span>
          插件市场
        </div>
        <div class="market-sub">
          点亮爱心，就把工具放进左侧栏和首页主菜单；取消爱心只是收起来，以后随时可以再加回来。
        </div>
      </div>
      <div class="market-head-right">
        <div class="market-stat">
          <span class="market-count">已启用 <b>{{ enabledCount }}</b> / {{ PLUGINS.length }}</span>
          <span class="market-progress" aria-hidden="true">
            <i :style="{ width: `${(enabledCount / PLUGINS.length) * 100}%` }" />
          </span>
        </div>
        <button class="btn-ghost sm" :disabled="!!savingId" @click="resetDefault">
          <Icon name="refresh" :size="13" />
          恢复默认
        </button>
      </div>
    </div>

    <div class="market-scroll">
      <section v-for="g in groupedPlugins" :key="g.group" class="market-group">
        <div class="market-group-head">
          <span class="market-group-title">{{ g.meta.title }}</span>
          <span class="market-group-count">
            {{ g.plugins.filter((p) => isFav(p.id)).length }}/{{ g.plugins.length }}
          </span>
          <span class="market-group-desc">{{ g.meta.desc }}</span>
          <span class="market-group-line" aria-hidden="true" />
        </div>
        <div class="market-grid">
          <div
            v-for="p in g.plugins"
            :key="p.id"
            class="market-card"
            :class="{ on: isFav(p.id) }"
            :style="{ '--accent': p.accent }"
          >
            <div class="mc-top">
              <div class="pc-icon" :style="{ '--accent': p.accent }">
                <Icon :name="p.icon" :size="19" />
              </div>
              <div class="mc-name-wrap">
                <div class="mc-name">{{ p.name }}</div>
                <div class="mc-tag">{{ p.tagline }}</div>
              </div>
              <button
                class="mc-heart"
                :class="{ on: isFav(p.id) }"
                :title="isFav(p.id) ? '从主菜单移除' : '添加到主菜单'"
                :disabled="!!savingId"
                @click="toggle(p)"
              >
                <Icon :name="isFav(p.id) ? 'heart-filled' : 'heart'" :size="17" />
              </button>
            </div>
            <div class="mc-desc">{{ p.description }}</div>
            <div class="mc-foot">
              <span class="mc-state" :class="{ on: isFav(p.id) }">
                <Icon :name="isFav(p.id) ? 'check' : 'plus'" :size="12" />
                {{ isFav(p.id) ? "已在主菜单" : "未加入主菜单" }}
              </span>
              <button v-if="isFav(p.id)" class="link-btn" @click="emit('open', p.id)">打开 →</button>
            </div>
          </div>
        </div>
      </section>
    </div>
  </div>
</template>