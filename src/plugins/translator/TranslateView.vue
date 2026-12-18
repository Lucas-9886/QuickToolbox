<script setup lang="ts">
import { onMounted, ref } from "vue";
import Icon from "@/components/Icon.vue";
import { api, errText } from "@/core/api";
import { toast } from "@/core/toast";
import type { TargetLang, TranslateHistoryItem, TranslateResult } from "@/core/types";
import { langName, oneLine, providerName } from "@/core/utils";

const props = defineProps<{ initialText?: string }>();

const input = ref("");
const output = ref("");
const error = ref("");
const loading = ref(false);
const target = ref<TargetLang>("auto");
const result = ref<TranslateResult | null>(null);
const history = ref<TranslateHistoryItem[]>([]);

async function loadHistory() {
  try {
    history.value = await api.translateHistory();
  } catch {
    /* 忽略历史加载失败 */
  }
}

async function runTranslate() {
  const text = input.value.trim();
  if (!text || loading.value) return;
  loading.value = true;
  error.value = "";
  try {
    const r = await api.translate(text, "auto", target.value === "auto" ? null : target.value);
    result.value = r;
    output.value = r.translated;
    await loadHistory();
  } catch (e) {
    result.value = null;
    output.value = "";
    error.value = errText(e);
  } finally {
    loading.value = false;
  }
}

async function copyOutput() {
  if (!output.value) return;
  try {
    await api.copyText(output.value);
    toast("译文已复制", "success");
  } catch (e) {
    toast(errText(e), "error");
  }
}

function clearAll() {
  input.value = "";
  output.value = "";
  error.value = "";
  result.value = null;
}

async function swap() {
  const r = result.value;
  if (!r) return;
  input.value = r.translated;
  target.value = r.fromLang.startsWith("zh") ? "zh-CN" : "en";
  await runTranslate();
}

function useHistory(h: TranslateHistoryItem) {
  input.value = h.source;
  output.value = h.result;
  error.value = "";
  result.value = {
    text: h.source,
    translated: h.result,
    provider: h.provider,
    fromLang: h.fromLang,
    toLang: h.toLang,
  };
}

async function clearHistory() {
  try {
    await api.translateHistoryClear();
    history.value = [];
    toast("翻译记录已清空");
  } catch (e) {
    toast(errText(e), "error");
  }
}

function onInputKeydown(e: KeyboardEvent) {
  if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) {
    e.preventDefault();
    void runTranslate();
  }
}

onMounted(async () => {
  await loadHistory();
  if (props.initialText) {
    input.value = props.initialText;
    await runTranslate();
  }
});
</script>

<template>
  <div class="view translate-view">
    <div class="tr-bar">
      <span class="lang-pill">自动检测</span>
      <span v-if="result" class="lang-pill detected">{{ langName(result.fromLang) }}</span>
      <button class="icon-btn" title="交换：把译文作为新的原文" :disabled="!result" @click="swap">
        <Icon name="swap" :size="15" />
      </button>
      <span class="lang-pill detected">{{ langName(result ? result.toLang : target === "auto" ? "en" : target) }}</span>
      <div class="tr-target">
        <label>译为</label>
        <select v-model="target">
          <option value="auto">自动（中 ⇄ 英）</option>
          <option value="zh-CN">简体中文</option>
          <option value="en">English</option>
        </select>
      </div>
      <div class="spacer" />
      <span v-if="result" class="provider-badge">via {{ providerName(result.provider) }}</span>
    </div>

    <div class="tr-panes">
      <div class="tr-pane">
        <textarea
          v-model="input"
          class="tr-input"
          placeholder="输入或粘贴要翻译的文字…（Ctrl + Enter 翻译）"
          spellcheck="false"
          @keydown="onInputKeydown"
        />
        <div class="tr-pane-foot">
          <span class="muted">{{ input.length }} 字</span>
          <div class="tr-btns">
            <button class="btn-ghost sm" :disabled="!input" @click="clearAll">清空</button>
            <button class="btn-primary sm" :disabled="loading || !input.trim()" @click="runTranslate">
              {{ loading ? "翻译中…" : "翻译" }}
            </button>
          </div>
        </div>
      </div>

      <div class="tr-pane output" :class="{ 'has-error': !!error }">
        <div v-if="loading" class="tr-loading">
          <Icon name="refresh" :size="16" class="spin" />
          正在翻译…
        </div>
        <div v-else-if="error" class="tr-error">
          <Icon name="alert" :size="15" />
          <span>{{ error }}</span>
        </div>
        <div v-else-if="output" class="tr-output">{{ output }}</div>
        <div v-else class="tr-placeholder">译文会显示在这里</div>
        <div class="tr-pane-foot">
          <span class="muted">{{ output.length }} 字</span>
          <button class="btn-ghost sm" :disabled="!output" @click="copyOutput">
            <Icon name="copy" :size="13" />
            复制译文
          </button>
        </div>
      </div>
    </div>

    <div class="tr-history">
      <div class="tr-history-head">
        <span>最近翻译</span>
        <button v-if="history.length" class="link-btn" @click="clearHistory">清空记录</button>
      </div>
      <div v-if="history.length" class="tr-history-list">
        <button
          v-for="h in history.slice(0, 8)"
          :key="h.id"
          class="tr-history-item"
          @click="useHistory(h)"
        >
          <span class="src">{{ oneLine(h.source, 34) }}</span>
          <Icon name="chevron-right" :size="11" />
          <span class="dst">{{ oneLine(h.result, 34) }}</span>
        </button>
      </div>
      <div v-else class="muted">暂无翻译记录</div>
    </div>
  </div>
</template>