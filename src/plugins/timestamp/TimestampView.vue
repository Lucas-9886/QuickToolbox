<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import Icon from "@/components/Icon.vue";
import { api, errText } from "@/core/api";
import { toast } from "@/core/toast";

function pad(n: number, len = 2): string {
  return String(n).padStart(len, "0");
}

function fmtLocal(ms: number, withMs = false): string {
  const d = new Date(ms);
  const base = `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())} ${pad(d.getHours())}:${pad(
    d.getMinutes(),
  )}:${pad(d.getSeconds())}`;
  return withMs ? `${base}.${pad(d.getMilliseconds(), 3)}` : base;
}

function fmtUtc(ms: number): string {
  const d = new Date(ms);
  return `${d.getUTCFullYear()}-${pad(d.getUTCMonth() + 1)}-${pad(d.getUTCDate())} ${pad(d.getUTCHours())}:${pad(
    d.getUTCMinutes(),
  )}:${pad(d.getUTCSeconds())} UTC`;
}

function weekday(ms: number): string {
  return "周" + "日一二三四五六"[new Date(ms).getDay()];
}

const tzLabel = (() => {
  const off = -new Date().getTimezoneOffset() / 60;
  const sign = off >= 0 ? "+" : "-";
  const abs = Math.abs(off);
  return `UTC${sign}${Number.isInteger(abs) ? abs : abs.toFixed(1)}`;
})();

const now = ref(Date.now());
let timer: number | undefined;

onMounted(() => {
  timer = window.setInterval(() => {
    now.value = Date.now();
  }, 200);
});
onBeforeUnmount(() => {
  if (timer) clearInterval(timer);
});

const nowSec = computed(() => Math.floor(now.value / 1000));
const nowDate = computed(() => `${fmtLocal(now.value)} ${weekday(now.value)} · ${tzLabel}`);

// ---- 时间戳 → 日期 ----
const tsInput = ref(String(Math.floor(Date.now() / 1000)));

const tsResult = computed<{ ms: number | null; error: string }>(() => {
  const s = tsInput.value.trim().replace(/[_\s,]/g, "");
  if (!s) return { ms: null, error: "请输入时间戳" };
  if (!/^\d+$/.test(s)) return { ms: null, error: "时间戳应为纯数字（10 位秒或 13 位毫秒）" };
  const n = Number(s);
  if (!Number.isFinite(n)) return { ms: null, error: "数值过大" };
  // 10~11 位视为秒，12 位及以上视为毫秒
  const ms = s.length <= 11 ? n * 1000 : n;
  const d = new Date(ms);
  if (Number.isNaN(d.getTime())) return { ms: null, error: "超出可表示的时间范围" };
  return { ms, error: "" };
});

const tsRows = computed(() => {
  const ms = tsResult.value.ms;
  if (ms === null) return [];
  return [
    { label: "本地时间", value: fmtLocal(ms, true) },
    { label: "UTC 时间", value: fmtUtc(ms) },
    { label: "ISO 8601", value: new Date(ms).toISOString() },
    { label: "星期", value: weekday(ms) },
  ];
});

function useNowTimestamp() {
  tsInput.value = String(Math.floor(Date.now() / 1000));
}

// ---- 日期 → 时间戳 ----
function toLocalInput(ms: number): string {
  const d = new Date(ms);
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}T${pad(d.getHours())}:${pad(
    d.getMinutes(),
  )}:${pad(d.getSeconds())}`;
}

const dateInput = ref(toLocalInput(Date.now()));
const dateMs = computed<number | null>(() => {
  if (!dateInput.value) return null;
  const ms = new Date(dateInput.value).getTime();
  return Number.isNaN(ms) ? null : ms;
});

function useNowDate() {
  dateInput.value = toLocalInput(Date.now());
}

async function copy(text: string, label = "已复制") {
  try {
    await api.copyText(text);
    toast(label, "success");
  } catch (e) {
    toast(errText(e), "error");
  }
}
</script>

<template>
  <div class="view tool-view ts-view">
    <div class="ts-now tool-pane">
      <div class="ts-now-block">
        <div class="tool-label">当前时间</div>
        <div class="ts-now-date">{{ nowDate }}</div>
      </div>
      <div class="ts-now-block">
        <div class="tool-label">Unix 秒</div>
        <div class="ts-now-num tool-mono">{{ nowSec }}</div>
      </div>
      <div class="ts-now-block">
        <div class="tool-label">Unix 毫秒</div>
        <div class="ts-now-num tool-mono">{{ now }}</div>
      </div>
      <div class="ts-now-actions">
        <button class="btn-ghost sm" @click="copy(String(nowSec), '秒级时间戳已复制')">
          <Icon name="copy" :size="13" /> 秒
        </button>
        <button class="btn-ghost sm" @click="copy(String(now), '毫秒时间戳已复制')">
          <Icon name="copy" :size="13" /> 毫秒
        </button>
      </div>
    </div>

    <div class="tool-grid">
      <div class="tool-pane ts-pane">
        <div class="tool-label">时间戳 → 日期时间</div>
        <div class="ts-input-row">
          <input
            v-model="tsInput"
            class="tool-input tool-mono"
            placeholder="输入 10 位秒或 13 位毫秒时间戳"
            spellcheck="false"
            inputmode="numeric"
          />
          <button class="btn-ghost sm" @click="useNowTimestamp">现在</button>
        </div>
        <div v-if="tsResult.error" class="tool-error">
          <Icon name="alert" :size="14" /> {{ tsResult.error }}
        </div>
        <div v-else class="kv-list">
          <div v-for="r in tsRows" :key="r.label" class="kv-row">
            <span class="kv-label">{{ r.label }}</span>
            <span class="kv-value tool-mono">{{ r.value }}</span>
            <button class="icon-btn" :title="`复制${r.label}`" @click="copy(r.value, `${r.label}已复制`)">
              <Icon name="copy" :size="14" />
            </button>
          </div>
        </div>
      </div>

      <div class="tool-pane ts-pane">
        <div class="tool-label">日期时间 → 时间戳</div>
        <div class="ts-input-row">
          <input v-model="dateInput" type="datetime-local" step="1" class="tool-input ts-date-input" />
          <button class="btn-ghost sm" @click="useNowDate">现在</button>
        </div>
        <div v-if="dateMs === null" class="tool-error">
          <Icon name="alert" :size="14" /> 请选择有效的日期时间
        </div>
        <div v-else class="kv-list">
          <div class="kv-row">
            <span class="kv-label">Unix 秒</span>
            <span class="kv-value tool-mono">{{ Math.floor(dateMs / 1000) }}</span>
            <button class="icon-btn" title="复制秒级时间戳" @click="copy(String(Math.floor(dateMs / 1000)), '秒级时间戳已复制')">
              <Icon name="copy" :size="14" />
            </button>
          </div>
          <div class="kv-row">
            <span class="kv-label">Unix 毫秒</span>
            <span class="kv-value tool-mono">{{ dateMs }}</span>
            <button class="icon-btn" title="复制毫秒时间戳" @click="copy(String(dateMs), '毫秒时间戳已复制')">
              <Icon name="copy" :size="14" />
            </button>
          </div>
          <div class="kv-row">
            <span class="kv-label">ISO 8601</span>
            <span class="kv-value tool-mono">{{ new Date(dateMs).toISOString() }}</span>
            <button class="icon-btn" title="复制 ISO 8601" @click="copy(new Date(dateMs).toISOString(), 'ISO 8601 已复制')">
              <Icon name="copy" :size="14" />
            </button>
          </div>
          <div class="kv-row">
            <span class="kv-label">星期</span>
            <span class="kv-value">{{ weekday(dateMs) }} · {{ tzLabel }}</span>
            <button class="icon-btn" title="复制日期" @click="copy(fmtLocal(dateMs), '本地时间已复制')">
              <Icon name="copy" :size="14" />
            </button>
          </div>
        </div>
      </div>
    </div>
  </div>
</template>