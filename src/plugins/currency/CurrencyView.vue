<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref } from "vue";
import Icon from "@/components/Icon.vue";
import { copyWithToast } from "@/core/actions";
import { api, errText } from "@/core/api";
import type { CurrencyRates } from "@/core/types";
import { toast } from "@/core/toast";
import { formatTime } from "@/core/utils";
import {
  CURRENCIES,
  POPULAR_CODES,
  QUICK_AMOUNTS,
  currencyGlyph,
  currencyInfo,
  currencyTone,
  formatAmount,
  formatRate,
  plainAmount,
  type CurrencyInfo,
} from "./currencies";

type PickerSide = "from" | "to";

interface HistoryItem {
  from: string;
  to: string;
  amount: string;
  result: string;
  ts: number;
}

const RATES_KEY = "qt-currency-rates-v1";
const HISTORY_KEY = "qt-currency-history";
const CACHE_TTL_MS = 10 * 60_000;
const MAX_HISTORY = 8;

// 首次打开默认展示：人民币 → 美元
const from = ref("CNY");
const to = ref("USD");
const amount = ref("1");
const rates = ref<CurrencyRates | null>(null);
const rateCache = ref<Record<string, CurrencyRates>>({});
const loading = ref(true);
const refreshing = ref(false);
const error = ref("");
const nowTick = ref(Date.now());
const pickerOpen = ref<PickerSide | null>(null);
const pickerQuery = ref("");
const pickerInput = ref<HTMLInputElement | null>(null);
const amountInput = ref<HTMLInputElement | null>(null);
const history = ref<HistoryItem[]>([]);

let requestSeq = 0;
let tickTimer: number | undefined;

function isCurrencyRates(value: unknown): value is CurrencyRates {
  if (!value || typeof value !== "object") return false;
  const r = value as Partial<CurrencyRates>;
  return (
    typeof r.base === "string" &&
    r.base.length === 3 &&
    typeof r.fetchedAt === "number" &&
    typeof r.provider === "string" &&
    !!r.rates &&
    typeof r.rates === "object"
  );
}

function loadCache(): Record<string, CurrencyRates> {
  try {
    const raw = localStorage.getItem(RATES_KEY);
    if (!raw) return {};
    const parsed = JSON.parse(raw) as unknown;
    if (!parsed || typeof parsed !== "object") return {};
    const out: Record<string, CurrencyRates> = {};
    for (const [code, entry] of Object.entries(parsed as Record<string, unknown>)) {
      if (code.length === 3 && isCurrencyRates(entry) && entry.base === code) {
        out[code] = { ...entry, cached: true, stale: false };
      }
    }
    return out;
  } catch {
    return {};
  }
}

function saveCache() {
  try {
    const entries = Object.entries(rateCache.value)
      .sort((a, b) => b[1].fetchedAt - a[1].fetchedAt)
      .slice(0, 8)
      .map(([code, entry]) => [code, { ...entry, cached: false, stale: false }]);
    localStorage.setItem(RATES_KEY, JSON.stringify(Object.fromEntries(entries)));
  } catch {
    /* 忽略存储失败 */
  }
}

function loadHistory() {
  try {
    const raw = localStorage.getItem(HISTORY_KEY);
    if (!raw) return;
    const arr = JSON.parse(raw) as unknown;
    if (!Array.isArray(arr)) return;
    history.value = arr
      .filter((it): it is HistoryItem => {
        if (!it || typeof it !== "object") return false;
        const h = it as Partial<HistoryItem>;
        return (
          typeof h.from === "string" &&
          typeof h.to === "string" &&
          typeof h.amount === "string" &&
          typeof h.result === "string" &&
          typeof h.ts === "number"
        );
      })
      .slice(0, MAX_HISTORY);
  } catch {
    history.value = [];
  }
}

function saveHistory() {
  try {
    localStorage.setItem(HISTORY_KEY, JSON.stringify(history.value.slice(0, MAX_HISTORY)));
  } catch {
    /* 忽略存储失败 */
  }
}

const fromInfo = computed(() => currencyInfo(from.value));
const toInfo = computed(() => currencyInfo(to.value));
const ratesReady = computed(() => rates.value?.base === from.value);

const currentRate = computed<number | null>(() => {
  if (!ratesReady.value) return null;
  if (to.value === from.value) return 1;
  const value = rates.value?.rates[to.value];
  return typeof value === "number" && Number.isFinite(value) && value > 0 ? value : null;
});

const amountNum = computed<number | null>(() => {
  const raw = amount.value.trim();
  if (!raw) return null;
  const n = Number(raw);
  return Number.isFinite(n) && n >= 0 ? n : null;
});

const result = computed<number | null>(() => {
  if (amountNum.value === null || currentRate.value === null) return null;
  return amountNum.value * currentRate.value;
});

const resultText = computed(() => (result.value === null ? "—" : formatAmount(result.value)));
const rateText = computed(() => (currentRate.value === null ? "—" : formatRate(currentRate.value)));
const inverseRate = computed<number | null>(() =>
  currentRate.value && currentRate.value > 0 ? 1 / currentRate.value : null,
);
const inverseText = computed(() => (inverseRate.value === null ? "—" : formatRate(inverseRate.value)));

function providerLabel(raw: string): string {
  if (raw.startsWith("open.er-api")) return "ExchangeRate-API";
  if (raw.startsWith("Frankfurter")) return "Frankfurter · ECB";
  if (raw.startsWith("currency-api")) return "Currency-API";
  return raw;
}

const providerName = computed(() => (rates.value ? providerLabel(rates.value.provider) : "—"));
const isStale = computed(
  () => !!rates.value && (rates.value.stale || nowTick.value - rates.value.fetchedAt > 12 * 3600_000),
);
const updatedLabel = computed(() => {
  if (!rates.value) return "尚未更新";
  const diff = Math.max(0, nowTick.value - rates.value.fetchedAt);
  if (diff < 45_000) return "刚刚更新";
  if (diff < 3600_000) return `${Math.max(1, Math.round(diff / 60_000))} 分钟前更新`;
  if (diff < 24 * 3600_000) return `${Math.floor(diff / 3600_000)} 小时前更新`;
  return `${formatTime(rates.value.fetchedAt)} 更新`;
});

function rateFor(code: string): number | null {
  if (!ratesReady.value) return null;
  if (code === from.value) return 1;
  const value = rates.value?.rates[code];
  return typeof value === "number" && Number.isFinite(value) && value > 0 ? value : null;
}

const popularRows = computed(() => {
  if (!ratesReady.value) return [];
  return POPULAR_CODES.filter((code) => code !== from.value)
    .map((code) => ({ info: currencyInfo(code), rate: rateFor(code) }))
    .filter((row): row is { info: CurrencyInfo; rate: number } => row.rate !== null)
    .slice(0, 12);
});

const pickerList = computed(() => {
  const q = pickerQuery.value.trim().toLowerCase();
  if (!q) return CURRENCIES;
  return CURRENCIES.filter((c) => `${c.code} ${c.name} ${c.en} ${c.symbol}`.toLowerCase().includes(q));
});

function pickerDisabled(code: string, side: PickerSide): boolean {
  if (side !== "to") return false;
  if (code === from.value) return true;
  return ratesReady.value && rateFor(code) === null;
}

function pickerRateHint(code: string): string {
  const r = rateFor(code);
  return r === null ? "—" : formatRate(r);
}

function openPicker(side: PickerSide) {
  if (pickerOpen.value === side) {
    closePicker();
    return;
  }
  pickerOpen.value = side;
  pickerQuery.value = "";
  void nextTick(() => pickerInput.value?.focus());
}

function closePicker() {
  pickerOpen.value = null;
  pickerQuery.value = "";
}

async function loadRates(base: string, force = false) {
  const seq = ++requestSeq;
  const local = rateCache.value[base];
  const localFresh = !!local && Date.now() - local.fetchedAt < CACHE_TTL_MS;

  if (!force && local) {
    rates.value = { ...local, cached: true, stale: false };
    error.value = "";
    if (localFresh) {
      loading.value = false;
      refreshing.value = false;
      return;
    }
  } else if (!local) {
    rates.value = null;
  }

  if (!force && localFresh) return;

  loading.value = !rates.value || rates.value.base !== base;
  refreshing.value = true;

  try {
    const res = await api.currencyRates(base, force);
    if (seq !== requestSeq) return;
    rates.value = res;
    if (res.stale) {
      error.value = "网络不可用，已显示上次缓存的汇率";
    } else {
      error.value = "";
      rateCache.value = { ...rateCache.value, [base]: res };
      saveCache();
    }
  } catch (e) {
    if (seq !== requestSeq) return;
    if (rates.value && rates.value.base === base) {
      rates.value = { ...rates.value, cached: true, stale: true };
      error.value = "网络不可用，正在显示上次缓存的汇率";
    } else {
      rates.value = null;
      error.value = errText(e);
    }
  } finally {
    if (seq === requestSeq) {
      loading.value = false;
      refreshing.value = false;
    }
  }
}

async function refreshRates() {
  if (refreshing.value) return;
  await loadRates(from.value, true);
  if (error.value) toast(error.value, "error");
  else toast("汇率已更新", "success");
}

function pickCurrency(code: string) {
  if (!pickerOpen.value || pickerDisabled(code, pickerOpen.value)) return;
  if (pickerOpen.value === "from") {
    if (code === from.value) {
      closePicker();
      return;
    }
    from.value = code;
    if (to.value === code) to.value = code === "USD" ? "CNY" : "USD";
    closePicker();
    void loadRates(code, false);
  } else {
    to.value = code;
    closePicker();
  }
}

function chooseTarget(code: string) {
  to.value = code;
  closePicker();
}

function swapCurrencies() {
  const prev = from.value;
  from.value = to.value;
  to.value = prev;
  closePicker();
  void loadRates(from.value, false);
  void nextTick(() => amountInput.value?.focus());
}

function sanitizeAmount(raw: string): string {
  let s = raw.replace(/[^\d.,]/g, "").replace(/,/g, "");
  const dot = s.indexOf(".");
  if (dot >= 0) s = `${s.slice(0, dot + 1)}${s.slice(dot + 1).replace(/\./g, "")}`;
  s = s.slice(0, 16);
  const [intPart = "", decPart] = s.split(".");
  const trimmedInt = intPart.replace(/^0+(?=\d)/, "");
  if (decPart !== undefined) return `${trimmedInt || "0"}.${decPart.slice(0, 4)}`;
  return trimmedInt;
}

function onAmountInput(e: Event) {
  const el = e.target as HTMLInputElement;
  const cleaned = sanitizeAmount(el.value);
  amount.value = cleaned;
  if (el.value !== cleaned) el.value = cleaned;
}

function onAmountFocus() {
  amountInput.value?.select();
}

function setQuickAmount(n: number) {
  amount.value = String(n);
  void nextTick(() => amountInput.value?.focus());
}

function rememberConversion() {
  if (result.value === null || amountNum.value === null) return;
  const amt = plainAmount(amountNum.value);
  if (!amt) return;
  const res = plainAmount(result.value);
  const item: HistoryItem = { from: from.value, to: to.value, amount: amt, result: res, ts: Date.now() };
  history.value = [
    item,
    ...history.value.filter((h) => !(h.from === item.from && h.to === item.to && h.amount === item.amount)),
  ].slice(0, MAX_HISTORY);
  saveHistory();
}

async function copyResult() {
  if (result.value === null) {
    toast(error.value || "请输入有效金额", "error");
    return;
  }
  const text = plainAmount(result.value);
  if (await copyWithToast(text, `已复制 ${text} ${to.value}`)) rememberConversion();
}

async function copyRate() {
  if (currentRate.value === null) return;
  const text = `1 ${from.value} = ${plainAmount(currentRate.value)} ${to.value}`;
  void copyWithToast(text, "汇率已复制");
}

function useHistory(h: HistoryItem) {
  const baseChanged = h.from !== from.value;
  from.value = h.from;
  to.value = h.to;
  amount.value = h.amount;
  closePicker();
  if (baseChanged || !ratesReady.value) void loadRates(h.from, false);
  void nextTick(() => amountInput.value?.focus());
}

function formatHistoryAmount(raw: string): string {
  const n = Number(raw);
  if (!Number.isFinite(n)) return raw;
  return new Intl.NumberFormat("zh-CN", { maximumFractionDigits: 4 }).format(n);
}

function clearHistory() {
  history.value = [];
  saveHistory();
  toast("已清空换算记录", "info");
}

function onGlobalKey(e: KeyboardEvent) {
  if (e.key === "Escape" && pickerOpen.value) {
    e.preventDefault();
    e.stopPropagation();
    e.stopImmediatePropagation();
    closePicker();
    amountInput.value?.focus();
  }
}

onMounted(() => {
  rateCache.value = loadCache();
  loadHistory();
  window.addEventListener("keydown", onGlobalKey, true);
  tickTimer = window.setInterval(() => {
    nowTick.value = Date.now();
  }, 30_000);
  void loadRates(from.value, false);
  void nextTick(() => amountInput.value?.focus());
});

onBeforeUnmount(() => {
  requestSeq++;
  window.removeEventListener("keydown", onGlobalKey, true);
  if (tickTimer) clearInterval(tickTimer);
});
</script>

<template>
  <div class="view tool-view cur-view">
    <section class="cur-hero">
      <div class="cur-convert">
        <!-- 转出 -->
        <div class="cur-side cur-from">
          <div class="cur-side-top">
            <span class="cur-side-label">从</span>
            <div class="cur-picker">
              <button
                class="cur-pick-btn"
                :class="{ open: pickerOpen === 'from' }"
                type="button"
                aria-haspopup="listbox"
                :aria-expanded="pickerOpen === 'from'"
                @click="openPicker('from')"
              >
                <span class="cur-badge" :style="currencyTone(from)">{{ currencyGlyph(from) }}</span>
                <span class="cur-pick-text"><b>{{ from }}</b><em>{{ fromInfo.name }}</em></span>
                <Icon name="chevron-right" :size="12" class="cur-chev" />
              </button>
              <div v-if="pickerOpen === 'from'" class="cur-picker-pop" role="listbox">
                <div class="cur-search">
                  <Icon name="search" :size="13" />
                  <input
                    ref="pickerInput"
                    v-model="pickerQuery"
                    placeholder="搜索货币代码或名称…"
                    spellcheck="false"
                    autocomplete="off"
                  />
                </div>
                <div class="cur-pick-list">
                  <button
                    v-for="c in pickerList"
                    :key="c.code"
                    class="cur-pick-item"
                    :class="{ active: c.code === from }"
                    type="button"
                    role="option"
                    :aria-selected="c.code === from"
                    @click="pickCurrency(c.code)"
                  >
                    <span class="cur-badge sm" :style="currencyTone(c.code)">{{ currencyGlyph(c.code) }}</span>
                    <span class="cur-pi-code">{{ c.code }}</span>
                    <span class="cur-pi-name">{{ c.name }}</span>
                    <span v-if="c.code === from" class="cur-pi-check"><Icon name="check" :size="13" /></span>
                  </button>
                  <div v-if="!pickerList.length" class="cur-pick-empty">没有匹配的货币</div>
                </div>
              </div>
            </div>
          </div>
          <div class="cur-amount-row">
            <span class="cur-symbol">{{ fromInfo.symbol }}</span>
            <input
              ref="amountInput"
              :value="amount"
              class="cur-amount-input"
              placeholder="0.00"
              inputmode="decimal"
              spellcheck="false"
              autocomplete="off"
              aria-label="兑换金额"
              @input="onAmountInput"
              @focus="onAmountFocus"
              @keydown.enter.prevent="copyResult"
            />
          </div>
          <div class="cur-side-foot">
            <span>{{ fromInfo.en }}</span>
            <b>{{ from }}</b>
          </div>
        </div>

        <!-- 互换 -->
        <div class="cur-swap-wrap">
          <button class="cur-swap-btn" type="button" title="互换货币" aria-label="互换货币" @click="swapCurrencies">
            <Icon name="swap" :size="17" />
          </button>
        </div>

        <!-- 兑入 -->
        <div class="cur-side cur-to">
          <div class="cur-side-top">
            <span class="cur-side-label">兑换为</span>
            <div class="cur-picker">
              <button
                class="cur-pick-btn"
                :class="{ open: pickerOpen === 'to' }"
                type="button"
                aria-haspopup="listbox"
                :aria-expanded="pickerOpen === 'to'"
                @click="openPicker('to')"
              >
                <span class="cur-badge" :style="currencyTone(to)">{{ currencyGlyph(to) }}</span>
                <span class="cur-pick-text"><b>{{ to }}</b><em>{{ toInfo.name }}</em></span>
                <Icon name="chevron-right" :size="12" class="cur-chev" />
              </button>
              <div v-if="pickerOpen === 'to'" class="cur-picker-pop" role="listbox">
                <div class="cur-search">
                  <Icon name="search" :size="13" />
                  <input
                    ref="pickerInput"
                    v-model="pickerQuery"
                    placeholder="搜索货币代码或名称…"
                    spellcheck="false"
                    autocomplete="off"
                  />
                </div>
                <div class="cur-pick-list">
                  <button
                    v-for="c in pickerList"
                    :key="c.code"
                    class="cur-pick-item"
                    :class="{ active: c.code === to }"
                    :disabled="pickerDisabled(c.code, 'to')"
                    type="button"
                    role="option"
                    :aria-selected="c.code === to"
                    @click="pickCurrency(c.code)"
                  >
                    <span class="cur-badge sm" :style="currencyTone(c.code)">{{ currencyGlyph(c.code) }}</span>
                    <span class="cur-pi-code">{{ c.code }}</span>
                    <span class="cur-pi-name">{{ c.name }}</span>
                    <span v-if="c.code === to" class="cur-pi-check"><Icon name="check" :size="13" /></span>
                    <span v-else-if="ratesReady" class="cur-pi-rate">{{ pickerRateHint(c.code) }}</span>
                  </button>
                  <div v-if="!pickerList.length" class="cur-pick-empty">没有匹配的货币</div>
                </div>
              </div>
            </div>
          </div>
          <div class="cur-result-row">
            <span class="cur-result" :class="{ muted: result === null }">
              {{ loading && !ratesReady ? "…" : resultText }}
            </span>
            <span class="cur-result-unit">{{ toInfo.symbol }} {{ to }}</span>
          </div>
          <div class="cur-side-foot">
            <span>{{ toInfo.en }}</span>
            <button class="cur-copy-btn" type="button" :disabled="result === null" title="复制结果（Enter）" @click="copyResult">
              <Icon name="copy" :size="12" /> 复制结果
            </button>
          </div>
        </div>
      </div>

      <!-- 汇率状态条 -->
      <div class="cur-ratebar">
        <div class="cur-rate-main">
          <span
            class="cur-status-dot"
            :class="{
              stale: isStale && !refreshing,
              loading: (loading || refreshing) && !error,
              error: !!error && !ratesReady && !loading && !refreshing,
            }"
          />
          <template v-if="ratesReady">
            <span class="cur-rate-eq">1 {{ from }} = <b>{{ rateText }}</b> {{ to }}</span>
            <span class="cur-rate-sep">·</span>
            <span class="cur-rate-inv">1 {{ to }} = {{ inverseText }} {{ from }}</span>
            <span class="cur-rate-src">{{ providerName }}</span>
            <span class="cur-rate-time">{{ isStale ? "离线缓存" : updatedLabel }}</span>
          </template>
          <template v-else-if="loading">
            <span class="cur-rate-eq">正在获取 {{ from }} 实时汇率…</span>
          </template>
          <template v-else>
            <span class="cur-rate-eq err">{{ error || "暂时无法获取汇率" }}</span>
            <button class="cur-inline-link" type="button" @click="refreshRates">重试</button>
          </template>
        </div>
        <div class="cur-rate-actions">
          <button class="cur-mini-btn" type="button" :disabled="currentRate === null" title="复制当前汇率" @click="copyRate">
            <Icon name="copy" :size="12" /> 复制汇率
          </button>
          <button
            class="cur-mini-btn"
            :class="{ spinning: refreshing }"
            type="button"
            :disabled="refreshing"
            title="刷新汇率"
            @click="refreshRates"
          >
            <Icon name="refresh" :size="12" /> {{ refreshing ? "刷新中" : "刷新" }}
          </button>
        </div>
      </div>

      <p v-if="ratesReady && currentRate === null" class="cur-warn">
        <Icon name="alert" :size="12" /> 当前数据源暂未提供 {{ to }} 汇率，请切换货币或刷新重试
      </p>
      <p v-else-if="error && ratesReady" class="cur-warn">
        <Icon name="alert" :size="12" /> {{ error }}
      </p>

      <div class="cur-quick">
        <span class="cur-quick-label">常用金额</span>
        <button
          v-for="n in QUICK_AMOUNTS"
          :key="n"
          class="cur-quick-chip"
          :class="{ active: amount === String(n) }"
          type="button"
          @click="setQuickAmount(n)"
        >
          {{ n.toLocaleString("zh-CN") }}
        </button>
        <span class="cur-quick-hint">汇率仅供参考，实际以银行成交价为准</span>
      </div>
    </section>

    <div v-if="pickerOpen" class="cur-backdrop" @pointerdown="closePicker" />

    <div class="cur-lower">
      <section class="tool-pane cur-popular">
        <div class="cur-pane-head">
          <div class="tool-label">热门货币</div>
          <span class="cur-pane-sub">1 {{ from }} 可兑换</span>
        </div>
        <div v-if="popularRows.length" class="cur-pop-list">
          <button
            v-for="row in popularRows"
            :key="row.info.code"
            class="cur-pop-row"
            :class="{ active: row.info.code === to }"
            type="button"
            :title="`${row.info.name} · 点击设为兑换目标`"
            @click="chooseTarget(row.info.code)"
          >
            <span class="cur-badge sm" :style="currencyTone(row.info.code)">{{ currencyGlyph(row.info.code) }}</span>
            <span class="cur-pop-code">{{ row.info.code }}</span>
            <span class="cur-pop-name">{{ row.info.name }}</span>
            <span class="cur-pop-val">{{ formatRate(row.rate) }}</span>
          </button>
        </div>
        <div v-else class="cur-empty">
          <template v-if="loading || refreshing"><span class="cur-spinner" /> 正在加载汇率数据…</template>
          <template v-else>{{ error || "暂无可用汇率" }}</template>
        </div>
      </section>

      <section class="tool-pane cur-history">
        <div class="cur-pane-head">
          <div class="tool-label">最近换算</div>
          <button v-if="history.length" class="cur-inline-link" type="button" @click="clearHistory">清空</button>
        </div>
        <div v-if="history.length" class="cur-hist-list">
          <button
            v-for="h in history"
            :key="`${h.ts}-${h.from}-${h.to}-${h.amount}`"
            class="cur-hist-row"
            type="button"
            :title="`点击复用：${formatHistoryAmount(h.amount)} ${h.from} → ${h.to}`"
            @click="useHistory(h)"
          >
            <span class="cur-hist-main">
              <b>{{ formatHistoryAmount(h.amount) }}</b> {{ h.from }} <span class="cur-arrow">→</span> <b>{{ h.result }}</b> {{ h.to }}
            </span>
            <span class="cur-hist-time">{{ formatTime(h.ts) }}</span>
          </button>
        </div>
        <div v-else class="cur-empty hist-empty">
          <Icon name="clock" :size="20" />
          <span>复制换算结果后会记录在这里</span>
        </div>
      </section>
    </div>
  </div>
</template>

<style scoped>
.cur-view {
  gap: 12px;
}
.cur-hero {
  flex: none;
  position: relative;
  padding: 12px 14px 10px;
  border-radius: 18px;
  background:
    radial-gradient(120% 150% at 0% 0%, rgba(108, 140, 255, 0.14), transparent 55%),
    radial-gradient(100% 140% at 100% 0%, rgba(61, 220, 151, 0.1), transparent 55%),
    linear-gradient(155deg, rgba(255, 255, 255, 0.06), rgba(255, 255, 255, 0.022));
  border: 1px solid rgba(255, 255, 255, 0.085);
  box-shadow: 0 18px 42px rgba(0, 0, 0, 0.22), inset 0 1px 0 rgba(255, 255, 255, 0.08);
}
.cur-convert {
  display: grid;
  grid-template-columns: minmax(0, 1fr) 46px minmax(0, 1.06fr);
  align-items: stretch;
  gap: 2px;
}
.cur-side {
  position: relative;
  min-width: 0;
  display: flex;
  flex-direction: column;
  padding: 10px 12px 7px;
  border-radius: 14px;
  background: rgba(7, 10, 20, 0.42);
  border: 1px solid rgba(255, 255, 255, 0.075);
}
.cur-to {
  background: linear-gradient(150deg, rgba(108, 140, 255, 0.17), rgba(61, 220, 151, 0.055));
  border-color: rgba(124, 140, 255, 0.22);
}
.cur-side-top {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}
.cur-side-label {
  font-size: 11px;
  font-weight: 600;
  letter-spacing: 0.5px;
  color: #7e88a6;
  flex: none;
}
.cur-picker {
  position: relative;
  min-width: 0;
}
.cur-pick-btn {
  height: 32px;
  max-width: 190px;
  padding: 0 7px 0 5px;
  border-radius: 10px;
  display: flex;
  align-items: center;
  gap: 7px;
  background: rgba(255, 255, 255, 0.055);
  border: 1px solid rgba(255, 255, 255, 0.09);
  transition: background 0.12s ease, border-color 0.12s ease;
}
.cur-pick-btn:hover,
.cur-pick-btn.open {
  background: rgba(255, 255, 255, 0.09);
  border-color: rgba(140, 156, 255, 0.4);
}
.cur-pick-text {
  display: flex;
  align-items: baseline;
  gap: 5px;
  min-width: 0;
}
.cur-pick-text b {
  font-size: 14px;
  font-weight: 700;
  letter-spacing: 0.3px;
  color: #fff;
}
.cur-pick-text em {
  font-style: normal;
  font-size: 11px;
  color: var(--muted);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.cur-chev {
  flex: none;
  color: var(--muted);
  transform: rotate(90deg);
  transition: transform 0.16s ease;
}
.cur-pick-btn.open .cur-chev {
  transform: rotate(-90deg);
}
.cur-badge {
  width: 26px;
  height: 26px;
  border-radius: 9px;
  display: inline-grid;
  place-items: center;
  font-size: 12px;
  font-weight: 700;
  flex: none;
  line-height: 1;
  white-space: nowrap;
}
.cur-badge.sm {
  width: 22px;
  height: 22px;
  border-radius: 7px;
  font-size: 10.5px;
}
.cur-amount-row {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-top: 9px;
  min-height: 46px;
}
.cur-symbol {
  flex: none;
  font-size: 19px;
  font-weight: 600;
  color: var(--text-dim);
}
.cur-amount-input {
  flex: 1;
  min-width: 0;
  width: 100%;
  padding: 0;
  border: none;
  outline: none;
  background: transparent;
  color: #fff;
  font-family: "Cascadia Mono", "Consolas", monospace;
  font-size: 29px;
  font-weight: 600;
  letter-spacing: -0.5px;
}
.cur-amount-input::placeholder {
  color: rgba(255, 255, 255, 0.2);
}
.cur-result-row {
  display: flex;
  align-items: baseline;
  gap: 8px;
  margin-top: 9px;
  min-height: 46px;
  overflow: hidden;
}
.cur-result {
  min-width: 0;
  font-family: "Cascadia Mono", "Consolas", monospace;
  font-size: 29px;
  font-weight: 600;
  letter-spacing: -0.5px;
  color: #a9ffd7;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.cur-result.muted {
  color: var(--muted);
}
.cur-result-unit {
  flex: none;
  font-size: 11.5px;
  font-weight: 600;
  color: var(--muted);
  white-space: nowrap;
}
.cur-side-foot {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  margin-top: 3px;
  min-height: 20px;
  font-size: 10.5px;
  color: #6f7895;
}
.cur-side-foot > span {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.cur-side-foot b {
  flex: none;
  font-weight: 600;
  color: #8c96b5;
  letter-spacing: 0.4px;
}
.cur-copy-btn {
  flex: none;
  display: inline-flex;
  align-items: center;
  gap: 4px;
  height: 22px;
  padding: 0 7px;
  border-radius: 7px;
  font-size: 10.5px;
  color: #cfe4ff;
  background: rgba(108, 140, 255, 0.16);
  border: 1px solid rgba(140, 160, 255, 0.24);
  transition: background 0.12s ease, color 0.12s ease, opacity 0.12s ease;
}
.cur-copy-btn:hover:not(:disabled) {
  background: rgba(108, 140, 255, 0.28);
  color: #fff;
}
.cur-copy-btn:disabled {
  opacity: 0.4;
  cursor: default;
}
.cur-swap-wrap {
  display: flex;
  align-items: center;
  justify-content: center;
}
.cur-swap-btn {
  width: 36px;
  height: 36px;
  border-radius: 50%;
  display: grid;
  place-items: center;
  color: #e4eaff;
  background: linear-gradient(135deg, rgba(108, 140, 255, 0.38), rgba(61, 220, 151, 0.24));
  border: 1px solid rgba(160, 180, 255, 0.38);
  box-shadow: 0 8px 20px rgba(0, 0, 0, 0.28), inset 0 1px 0 rgba(255, 255, 255, 0.22);
  transition: transform 0.2s ease, filter 0.12s ease;
}
.cur-swap-btn:hover {
  filter: brightness(1.12);
  transform: rotate(180deg);
}
.cur-ratebar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  margin-top: 9px;
  padding-top: 8px;
  border-top: 1px solid rgba(255, 255, 255, 0.075);
}
.cur-rate-main {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 6px;
  min-width: 0;
  font-size: 11.5px;
  color: var(--text-dim);
}
.cur-status-dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  flex: none;
  background: #3ddc97;
  box-shadow: 0 0 8px rgba(61, 220, 151, 0.7);
}
.cur-status-dot.stale {
  background: #f6bd5c;
  box-shadow: 0 0 8px rgba(246, 189, 92, 0.55);
}
.cur-status-dot.loading {
  background: #7c8cff;
  animation: cur-pulse 1s ease-in-out infinite;
}
.cur-status-dot.error {
  background: #ff7b7b;
  box-shadow: none;
}
.cur-rate-eq b {
  font-family: "Cascadia Mono", "Consolas", monospace;
  font-weight: 650;
  color: #ebeeff;
}
.cur-rate-eq.err {
  color: #ff9f9f;
}
.cur-rate-sep {
  color: #505a78;
}
.cur-rate-src {
  font-size: 10.5px;
  padding: 2px 7px;
  border-radius: 999px;
  color: #9caddf;
  background: rgba(108, 140, 255, 0.13);
  border: 1px solid rgba(124, 140, 255, 0.2);
  white-space: nowrap;
}
.cur-rate-time {
  font-size: 10.5px;
  color: var(--muted);
  white-space: nowrap;
}
.cur-rate-actions {
  flex: none;
  display: flex;
  align-items: center;
  gap: 6px;
}
.cur-mini-btn {
  height: 26px;
  padding: 0 8px;
  border-radius: 8px;
  display: inline-flex;
  align-items: center;
  gap: 4px;
  font-size: 10.5px;
  color: var(--text-dim);
  background: rgba(255, 255, 255, 0.05);
  border: 1px solid rgba(255, 255, 255, 0.075);
  transition: background 0.12s ease, color 0.12s ease, border-color 0.12s ease;
}
.cur-mini-btn:hover:not(:disabled) {
  color: #fff;
  background: rgba(108, 140, 255, 0.18);
  border-color: rgba(140, 160, 255, 0.36);
}
.cur-mini-btn:disabled {
  opacity: 0.45;
  cursor: default;
}
.cur-mini-btn.spinning svg {
  animation: cur-spin 0.8s linear infinite;
}
.cur-warn {
  display: flex;
  align-items: center;
  gap: 5px;
  margin: 6px 0 0;
  font-size: 10.5px;
  color: #f6c67a;
}
.cur-quick {
  display: flex;
  align-items: center;
  gap: 6px;
  margin-top: 9px;
}
.cur-quick-label {
  flex: none;
  font-size: 11px;
  color: #7e88a6;
  margin-right: 2px;
}
.cur-quick-chip {
  flex: none;
  height: 25px;
  padding: 0 9px;
  border-radius: 8px;
  font-family: "Cascadia Mono", "Consolas", monospace;
  font-size: 11px;
  color: var(--text-dim);
  background: rgba(255, 255, 255, 0.045);
  border: 1px solid rgba(255, 255, 255, 0.07);
  transition: background 0.12s ease, color 0.12s ease, border-color 0.12s ease;
}
.cur-quick-chip:hover,
.cur-quick-chip.active {
  color: #fff;
  background: rgba(108, 140, 255, 0.2);
  border-color: rgba(140, 160, 255, 0.4);
}
.cur-quick-hint {
  margin-left: auto;
  font-size: 10.5px;
  color: #68718d;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.cur-lower {
  flex: 1;
  min-height: 0;
  display: grid;
  grid-template-columns: 1.28fr 1fr;
  gap: 14px;
}
.cur-popular,
.cur-history {
  padding: 11px 13px 10px;
  overflow: hidden;
}
.cur-history {
  display: flex;
  flex-direction: column;
}
.cur-pane-head {
  flex: none;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  margin-bottom: 7px;
}
.cur-pane-head .tool-label {
  margin-bottom: 0;
}
.cur-pane-sub {
  font-size: 10.5px;
  color: var(--muted);
}
.cur-pop-list {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 4px 8px;
}
.cur-pop-row {
  display: flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
  height: 31px;
  padding: 0 6px;
  border-radius: 9px;
  text-align: left;
  color: var(--text-dim);
  border: 1px solid transparent;
  transition: background 0.12s ease, color 0.12s ease, border-color 0.12s ease;
}
.cur-pop-row:hover {
  background: rgba(255, 255, 255, 0.055);
  color: var(--text);
}
.cur-pop-row.active {
  color: #fff;
  background: rgba(108, 140, 255, 0.14);
  border-color: rgba(124, 140, 255, 0.28);
}
.cur-pop-code {
  flex: none;
  font-size: 11.5px;
  font-weight: 700;
  letter-spacing: 0.3px;
}
.cur-pop-name {
  flex: 1;
  min-width: 0;
  font-size: 10.5px;
  color: var(--muted);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.cur-pop-val {
  flex: none;
  font-family: "Cascadia Mono", "Consolas", monospace;
  font-size: 11px;
  color: #cbd4f0;
}
.cur-inline-link {
  font-size: 11px;
  color: #9fb6ff;
  padding: 1px 4px;
  border-radius: 5px;
  transition: background 0.12s ease, color 0.12s ease;
}
.cur-inline-link:hover {
  color: #d5e1ff;
  background: rgba(108, 140, 255, 0.14);
}
.cur-hist-list {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
  gap: 3px;
  overflow: auto;
  margin-right: -4px;
  padding-right: 4px;
}
.cur-hist-row {
  flex: none;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  min-height: 30px;
  padding: 4px 7px;
  border-radius: 9px;
  text-align: left;
  color: var(--text-dim);
  background: rgba(255, 255, 255, 0.028);
  border: 1px solid transparent;
  transition: background 0.12s ease, color 0.12s ease, border-color 0.12s ease;
}
.cur-hist-row:hover {
  color: var(--text);
  background: rgba(255, 255, 255, 0.06);
  border-color: rgba(124, 140, 255, 0.22);
}
.cur-hist-main {
  min-width: 0;
  font-size: 11.5px;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.cur-hist-main b {
  font-family: "Cascadia Mono", "Consolas", monospace;
  font-weight: 600;
  color: #e7ecff;
}
.cur-arrow {
  color: #7c8cff;
  margin: 0 1px;
}
.cur-hist-time {
  flex: none;
  font-size: 10px;
  color: #68718d;
}
.cur-empty {
  flex: 1;
  min-height: 92px;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 7px;
  padding: 6px;
  text-align: center;
  font-size: 11.5px;
  color: var(--muted);
}
.cur-empty.hist-empty svg {
  opacity: 0.55;
}
.cur-spinner {
  display: inline-block;
  width: 14px;
  height: 14px;
  border-radius: 50%;
  border: 2px solid rgba(255, 255, 255, 0.16);
  border-top-color: #8fa0ff;
  animation: cur-spin 0.8s linear infinite;
}
.cur-backdrop {
  position: fixed;
  inset: 0;
  z-index: 40;
}
.cur-picker-pop {
  position: absolute;
  top: calc(100% + 6px);
  right: 0;
  z-index: 45;
  width: 286px;
  padding: 8px;
  border-radius: 14px;
  background: rgba(16, 20, 36, 0.97);
  border: 1px solid rgba(140, 160, 255, 0.22);
  box-shadow: 0 18px 46px rgba(0, 0, 0, 0.52), inset 0 1px 0 rgba(255, 255, 255, 0.08);
  backdrop-filter: blur(18px);
}
.cur-search {
  display: flex;
  align-items: center;
  gap: 6px;
  height: 32px;
  padding: 0 9px;
  border-radius: 9px;
  color: var(--muted);
  background: rgba(0, 0, 0, 0.28);
  border: 1px solid rgba(255, 255, 255, 0.08);
}
.cur-search:focus-within {
  border-color: rgba(136, 152, 255, 0.55);
}
.cur-search input {
  flex: 1;
  min-width: 0;
  border: none;
  outline: none;
  background: transparent;
  color: var(--text);
  font-size: 12px;
}
.cur-pick-list {
  max-height: 238px;
  margin-top: 6px;
  padding-right: 2px;
  display: flex;
  flex-direction: column;
  gap: 2px;
  overflow: auto;
}
.cur-pick-item {
  flex: none;
  display: flex;
  align-items: center;
  gap: 7px;
  min-height: 32px;
  padding: 3px 6px;
  border-radius: 8px;
  text-align: left;
  color: var(--text-dim);
  transition: background 0.1s ease, color 0.1s ease;
}
.cur-pick-item:hover:not(:disabled) {
  color: #fff;
  background: rgba(255, 255, 255, 0.065);
}
.cur-pick-item.active {
  color: #fff;
  background: rgba(108, 140, 255, 0.16);
}
.cur-pick-item:disabled {
  opacity: 0.36;
  cursor: not-allowed;
}
.cur-pi-code {
  flex: none;
  width: 34px;
  font-size: 11.5px;
  font-weight: 700;
}
.cur-pi-name {
  flex: 1;
  min-width: 0;
  font-size: 11px;
  color: var(--muted);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.cur-pi-rate {
  flex: none;
  font-family: "Cascadia Mono", "Consolas", monospace;
  font-size: 10.5px;
  color: #9fb0da;
}
.cur-pi-check {
  flex: none;
  color: #8fa0ff;
}
.cur-pick-empty {
  padding: 14px 8px;
  text-align: center;
  font-size: 11.5px;
  color: var(--muted);
}
@keyframes cur-spin {
  to {
    transform: rotate(360deg);
  }
}
@keyframes cur-pulse {
  0%,
  100% {
    opacity: 0.35;
  }
  50% {
    opacity: 1;
  }
}
@media (max-width: 720px) {
  .cur-convert {
    grid-template-columns: 1fr;
  }
  .cur-swap-wrap {
    padding: 4px 0;
  }
  .cur-swap-btn:hover {
    transform: none;
  }
  .cur-lower {
    grid-template-columns: 1fr;
  }
  .cur-quick-hint {
    display: none;
  }
  .cur-ratebar {
    align-items: flex-start;
    flex-direction: column;
  }
}
</style>