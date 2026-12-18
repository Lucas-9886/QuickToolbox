<script setup lang="ts">
import { onBeforeUnmount, ref, watch } from "vue";
import Icon from "@/components/Icon.vue";
import { api, errText } from "@/core/api";
import { toast } from "@/core/toast";
import { debounce } from "@/core/utils";

const input = ref("");
const output = ref("");
const error = ref("");
const indent = ref("2");

const INDENTS: Record<string, number | string> = { "2": 2, "4": 4, tab: "\t" };

function explainJsonError(text: string, e: unknown): string {
  const raw = e instanceof Error ? e.message : String(e);
  let line = 0;
  let col = 0;
  const lc = raw.match(/line\s+(\d+)\s+column\s+(\d+)/i);
  const posM = raw.match(/position\s+(\d+)/i);
  if (lc) {
    line = Number(lc[1]);
    col = Number(lc[2]);
  } else if (posM) {
    const pos = Math.min(Number(posM[1]), text.length);
    const before = text.slice(0, pos);
    line = before.split("\n").length;
    col = pos - before.lastIndexOf("\n");
  }
  let hint = raw.replace(/\s*in JSON at position.*$/i, "").replace(/\s*\(line \d+ column \d+\)$/i, "");
  if (/Unexpected end/i.test(hint)) {
    hint = "JSON 不完整（可能缺少右括号、右花括号或引号）";
  } else if (/Expected property name|double-quoted property name/i.test(hint)) {
    hint = "对象属性名必须用双引号包裹，且末尾不能有多余逗号";
  } else if (/Expected ',' or '}'/i.test(hint)) {
    hint = "缺少逗号或右花括号 }";
  } else if (/Expected ',' or ']'/i.test(hint)) {
    hint = "缺少逗号或右方括号 ]";
  } else if (/Bad control character|Unterminated string/i.test(hint)) {
    hint = "字符串未正确闭合，或含有非法控制字符";
  }
  return line > 0 ? `第 ${line} 行第 ${col} 列：${hint}` : hint;
}

function validate() {
  if (!input.value.trim()) {
    error.value = "";
    return;
  }
  try {
    JSON.parse(input.value);
    error.value = "";
  } catch (e) {
    error.value = explainJsonError(input.value, e);
  }
}

const debouncedValidate = debounce(validate, 180);
watch(input, () => {
  output.value = "";
  debouncedValidate();
});

function run(minify: boolean) {
  const src = input.value.trim();
  if (!src) {
    toast("请先粘贴 JSON 文本");
    return;
  }
  try {
    const obj = JSON.parse(src);
    const ind = INDENTS[indent.value] ?? 2;
    output.value = minify ? JSON.stringify(obj) : JSON.stringify(obj, null, ind);
    error.value = "";
    toast(minify ? "已压缩" : "已格式化", "success");
  } catch (e) {
    output.value = "";
    error.value = explainJsonError(src, e);
    toast("JSON 语法有误", "error");
  }
}

async function copyOutput() {
  if (!output.value) return;
  try {
    await api.copyText(output.value);
    toast("结果已复制", "success");
  } catch (e) {
    toast(errText(e), "error");
  }
}

function clearAll() {
  input.value = "";
  output.value = "";
  error.value = "";
}

onBeforeUnmount(() => debouncedValidate.cancel());
</script>

<template>
  <div class="view tool-view json-view">
    <div class="tool-bar">
      <button class="btn-primary sm" :disabled="!input.trim()" @click="run(false)">格式化</button>
      <button class="btn-ghost sm" :disabled="!input.trim()" @click="run(true)">压缩</button>
      <label class="tool-inline-label">缩进</label>
      <select v-model="indent" class="tool-select">
        <option value="2">2 空格</option>
        <option value="4">4 空格</option>
        <option value="tab">Tab</option>
      </select>
      <div class="spacer" />
      <span v-if="input.trim()" class="json-status" :class="error ? 'bad' : 'ok'">
        <Icon :name="error ? 'alert' : 'check'" :size="13" />
        {{ error ? "JSON 有误" : "JSON 有效" }}
      </span>
      <button class="btn-ghost sm" :disabled="!input" @click="clearAll">清空</button>
      <button class="btn-ghost sm" :disabled="!output" @click="copyOutput">
        <Icon name="copy" :size="13" />
        复制结果
      </button>
    </div>

    <div class="tool-grid">
      <div class="tool-pane json-pane">
        <div class="tool-label">输入</div>
        <textarea
          v-model="input"
          class="tool-textarea tool-mono"
          placeholder='粘贴 JSON，例如 {"name":"QuickToolbox","tools":["clipboard","notes"]}'
          spellcheck="false"
        />
        <div v-if="error" class="json-error-line">
          <Icon name="alert" :size="13" />
          <span>{{ error }}</span>
        </div>
        <div v-else class="tool-foot">
          <span>{{ input.length }} 字符</span>
        </div>
      </div>

      <div class="tool-pane json-pane output">
        <div class="tool-label">输出</div>
        <div v-if="!output" class="tool-placeholder">点击「格式化」或「压缩」后结果显示在这里</div>
        <textarea v-else :value="output" class="tool-textarea tool-mono" readonly spellcheck="false" />
        <div class="tool-foot">
          <span>{{ output ? `${output.length} 字符` : "—" }}</span>
        </div>
      </div>
    </div>
  </div>
</template>