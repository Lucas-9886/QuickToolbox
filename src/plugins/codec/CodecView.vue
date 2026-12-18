<script setup lang="ts">
import { computed, ref } from "vue";
import Icon from "@/components/Icon.vue";
import { api, errText } from "@/core/api";
import { toast } from "@/core/toast";

type Mode = "base64" | "url";

const mode = ref<Mode>("base64");
const decode = ref(false);
const input = ref("");

function b64Encode(text: string): string {
  const bytes = new TextEncoder().encode(text);
  let bin = "";
  for (const b of bytes) bin += String.fromCharCode(b);
  return btoa(bin);
}

function b64Decode(text: string): string {
  let s = text.replace(/\s+/g, "").replace(/-/g, "+").replace(/_/g, "/");
  while (s.length % 4 !== 0) s += "=";
  let bin: string;
  try {
    bin = atob(s);
  } catch {
    throw new Error("不是有效的 Base64 文本");
  }
  const bytes = Uint8Array.from(bin, (c) => c.charCodeAt(0));
  try {
    return new TextDecoder("utf-8", { fatal: true }).decode(bytes);
  } catch {
    // 非 UTF-8 字节：按可替换字符展示，避免直接报错
    return new TextDecoder("utf-8").decode(bytes);
  }
}

const conv = computed<{ ok: boolean; text: string }>(() => {
  const src = input.value;
  if (!src) return { ok: true, text: "" };
  try {
    if (mode.value === "base64") {
      return { ok: true, text: decode.value ? b64Decode(src) : b64Encode(src) };
    }
    try {
      return { ok: true, text: decode.value ? decodeURIComponent(src) : encodeURIComponent(src) };
    } catch {
      throw new Error("不是有效的 URL 编码文本");
    }
  } catch (e) {
    return { ok: false, text: e instanceof Error ? e.message : "无法转换" };
  }
});

function setMode(m: Mode) {
  mode.value = m;
}

function setDecode(v: boolean) {
  decode.value = v;
}

function swap() {
  if (!conv.value.ok || !conv.value.text) return;
  input.value = conv.value.text;
  decode.value = !decode.value;
}

async function copyOutput() {
  if (!conv.value.ok || !conv.value.text) return;
  try {
    await api.copyText(conv.value.text);
    toast("结果已复制", "success");
  } catch (e) {
    toast(errText(e), "error");
  }
}

function clearAll() {
  input.value = "";
}
</script>

<template>
  <div class="view tool-view codec-view">
    <div class="tool-bar">
      <div class="tabs">
        <button class="tab" :class="{ active: mode === 'base64' }" @click="setMode('base64')">Base64</button>
        <button class="tab" :class="{ active: mode === 'url' }" @click="setMode('url')">URL 编码</button>
      </div>
      <div class="tabs">
        <button class="tab" :class="{ active: !decode }" @click="setDecode(false)">编码</button>
        <button class="tab" :class="{ active: decode }" @click="setDecode(true)">解码</button>
      </div>
      <button class="btn-ghost sm" title="把结果作为新的输入并切换方向" :disabled="!conv.ok || !conv.text" @click="swap">
        <Icon name="swap" :size="13" />
        互换
      </button>
      <div class="spacer" />
      <button class="btn-ghost sm" :disabled="!input" @click="clearAll">清空</button>
      <button class="btn-primary sm" :disabled="!conv.ok || !conv.text" @click="copyOutput">
        <Icon name="copy" :size="13" />
        复制结果
      </button>
    </div>

    <div class="tool-grid">
      <div class="tool-pane codec-pane">
        <div class="tool-label">
          {{ mode === "base64" ? "Base64" : "URL" }} {{ decode ? "解码" : "编码" }} · 输入
        </div>
        <textarea
          v-model="input"
          class="tool-textarea tool-mono"
          :placeholder="mode === 'base64' ? (decode ? '粘贴 Base64 文本…' : '输入要编码的文本…') : (decode ? '输入 URL 编码文本，如 %E4%BD%A0%E5%A5%BD' : '输入要编码的文本或网址…')"
          spellcheck="false"
        />
        <div class="tool-foot">
          <span>{{ input.length }} 字符</span>
        </div>
      </div>

      <div class="tool-pane codec-pane output" :class="{ 'has-error': !!input && !conv.ok }">
        <div class="tool-label">结果</div>
        <div v-if="!input" class="tool-placeholder">结果会显示在这里</div>
        <div v-else-if="!conv.ok" class="tool-error big">
          <Icon name="alert" :size="15" />
          <span>{{ conv.text }}</span>
        </div>
        <textarea v-else :value="conv.text" class="tool-textarea tool-mono" readonly spellcheck="false" />
        <div class="tool-foot">
          <span>{{ conv.ok ? `${conv.text.length} 字符` : "—" }}</span>
        </div>
      </div>
    </div>
  </div>
</template>