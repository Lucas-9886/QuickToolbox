<script setup lang="ts">
import { computed, nextTick, onMounted, ref } from "vue";
import Icon from "@/components/Icon.vue";
import { api, errText } from "@/core/api";
import { toast } from "@/core/toast";
import { formatTime } from "@/core/utils";
import { evaluateExpression, formatNumber } from "./eval";

interface HistoryItem {
  expr: string;
  result: string;
  ts: number;
}

const STORE_KEY = "qt-calc-history";
const MAX_HISTORY = 12;

interface KeyDef {
  label: string;
  insert?: string;
  action?: "clear" | "back" | "eq";
  kind?: "op" | "fn" | "danger" | "primary";
}

const KEYS: KeyDef[] = [
  { label: "C", action: "clear", kind: "danger" },
  { label: "⌫", action: "back", kind: "op" },
  { label: "(", insert: "(", kind: "op" },
  { label: ")", insert: ")", kind: "op" },
  { label: "7", insert: "7" },
  { label: "8", insert: "8" },
  { label: "9", insert: "9" },
  { label: "÷", insert: "÷", kind: "op" },
  { label: "4", insert: "4" },
  { label: "5", insert: "5" },
  { label: "6", insert: "6" },
  { label: "×", insert: "×", kind: "op" },
  { label: "1", insert: "1" },
  { label: "2", insert: "2" },
  { label: "3", insert: "3" },
  { label: "−", insert: "−", kind: "op" },
  { label: "0", insert: "0" },
  { label: ".", insert: "." },
  { label: "^", insert: "^", kind: "op" },
  { label: "+", insert: "+", kind: "op" },
  { label: "π", insert: "pi", kind: "fn" },
  { label: "e", insert: "e", kind: "fn" },
  { label: "√", insert: "sqrt(", kind: "fn" },
  { label: "=", action: "eq", kind: "primary" },
];

const QUICK_FUNCS = ["sqrt(", "sin(", "cos(", "tan(", "ln(", "log(", "abs(", "round("];

const expr = ref("");
const inputEl = ref<HTMLInputElement | null>(null);
const history = ref<HistoryItem[]>([]);

const isEmpty = computed(() => !expr.value.trim());
const calc = computed(() => evaluateExpression(expr.value));
const resultText = computed(() => (calc.value.ok ? formatNumber(calc.value.value) : ""));

function loadHistory() {
  try {
    const raw = localStorage.getItem(STORE_KEY);
    if (raw) {
      const arr = JSON.parse(raw) as HistoryItem[];
      if (Array.isArray(arr)) history.value = arr.slice(0, MAX_HISTORY);
    }
  } catch {
    history.value = [];
  }
}

function saveHistory() {
  try {
    localStorage.setItem(STORE_KEY, JSON.stringify(history.value.slice(0, MAX_HISTORY)));
  } catch {
    /* 忽略存储失败 */
  }
}

function focusInput() {
  void nextTick(() => {
    inputEl.value?.focus();
  });
}

function insert(tok: string) {
  const el = inputEl.value;
  const v = expr.value;
  if (!el) {
    expr.value = v + tok;
    return;
  }
  const start = el.selectionStart ?? v.length;
  const end = el.selectionEnd ?? start;
  expr.value = v.slice(0, start) + tok + v.slice(end);
  void nextTick(() => {
    el.focus();
    const p = start + tok.length;
    el.setSelectionRange(p, p);
  });
}

function backspace() {
  const el = inputEl.value;
  const v = expr.value;
  if (!v) return;
  const start = el?.selectionStart ?? v.length;
  const end = el?.selectionEnd ?? start;
  if (start !== end) {
    expr.value = v.slice(0, start) + v.slice(end);
    void nextTick(() => el?.setSelectionRange(start, start));
  } else if (start > 0) {
    expr.value = v.slice(0, start - 1) + v.slice(start);
    void nextTick(() => el?.setSelectionRange(start - 1, start - 1));
  }
  focusInput();
}

function clearAll() {
  expr.value = "";
  focusInput();
}

function onKey(k: KeyDef) {
  if (k.action === "clear") return clearAll();
  if (k.action === "back") return backspace();
  if (k.action === "eq") return void commit();
  if (k.insert) insert(k.insert);
}

async function commit() {
  if (isEmpty.value) return;
  const c = calc.value;
  if (!c.ok) {
    toast(c.error, "error");
    return;
  }
  const result = formatNumber(c.value);
  try {
    await api.copyText(result);
  } catch (e) {
    toast(errText(e), "error");
    return;
  }
  const e = expr.value.trim();
  history.value = [
    { expr: e, result, ts: Date.now() },
    ...history.value.filter((h) => h.expr !== e),
  ].slice(0, MAX_HISTORY);
  saveHistory();
  toast(`结果 ${result} 已复制`, "success");
}

async function copyResult() {
  if (!resultText.value) return;
  try {
    await api.copyText(resultText.value);
    toast("结果已复制", "success");
  } catch (e) {
    toast(errText(e), "error");
  }
}

function useHistory(h: HistoryItem) {
  expr.value = h.expr;
  focusInput();
}

function clearHistory() {
  history.value = [];
  saveHistory();
}

onMounted(() => {
  loadHistory();
  focusInput();
});
</script>

<template>
  <div class="view tool-view calc-view">
    <div class="calc-display">
      <div class="calc-input-row">
        <input
          ref="inputEl"
          v-model="expr"
          class="calc-input"
          placeholder="输入算式，如 (1 + 2) × 3、sqrt(2)、50%"
          spellcheck="false"
          autocomplete="off"
          @keydown.enter.prevent="commit"
        />
        <button v-if="expr" class="clear-x" title="清空" @click="clearAll">
          <Icon name="close" :size="12" />
        </button>
      </div>
      <div class="calc-result-row">
        <div v-if="isEmpty" class="calc-hint">支持 + − × ÷ ^ ( ) 与 sqrt、sin、cos、ln、log、abs、round 等函数</div>
        <div v-else-if="calc.ok" class="calc-result" @click="copyResult">{{ resultText }}</div>
        <div v-else class="calc-error">
          <Icon name="alert" :size="14" />
          {{ calc.error }}
        </div>
        <div class="calc-actions">
          <button class="btn-ghost sm" :disabled="!calc.ok || isEmpty" @click="copyResult">
            <Icon name="copy" :size="13" />
            复制结果
          </button>
        </div>
      </div>
    </div>

    <div class="calc-body">
      <div class="calc-keys">
        <button
          v-for="k in KEYS"
          :key="k.label"
          class="calc-key"
          :class="k.kind"
          @click="onKey(k)"
        >
          {{ k.label }}
        </button>
      </div>

      <div class="calc-side">
        <div class="tool-pane calc-funcs">
          <div class="tool-label">常用函数（点击插入）</div>
          <div class="chip-wrap">
            <button v-for="f in QUICK_FUNCS" :key="f" class="chip" @click="insert(f)">{{ f }}</button>
          </div>
        </div>

        <div class="tool-pane calc-history">
          <div class="calc-history-head">
            <span class="tool-label">最近计算</span>
            <button v-if="history.length" class="link-btn" @click="clearHistory">清空</button>
          </div>
          <div v-if="history.length" class="calc-history-list">
            <button v-for="h in history" :key="h.expr + h.ts" class="calc-history-item" @click="useHistory(h)">
              <span class="h-expr">{{ h.expr }}</span>
              <span class="h-eq">=</span>
              <span class="h-res">{{ h.result }}</span>
              <span class="h-time">{{ formatTime(h.ts) }}</span>
            </button>
          </div>
          <div v-else class="muted calc-history-empty">按 Enter 或点「=」复制结果并记入历史</div>
        </div>
      </div>
    </div>
  </div>
</template>