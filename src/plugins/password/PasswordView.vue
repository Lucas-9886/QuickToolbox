<script setup lang="ts">
import { computed, ref, watch } from "vue";
import Icon from "@/components/Icon.vue";
import { api, errText } from "@/core/api";
import { toast } from "@/core/toast";

const BASE_SETS = {
  upper: "ABCDEFGHIJKLMNOPQRSTUVWXYZ",
  lower: "abcdefghijklmnopqrstuvwxyz",
  digits: "0123456789",
  symbols: "!@#$%^&*()-_=+[]{};:,.?~",
};
const AMBIGUOUS = "0O1lI|";

const length = ref(20);
const useUpper = ref(true);
const useLower = ref(true);
const useDigits = ref(true);
const useSymbols = ref(true);
const noAmbiguous = ref(false);
const password = ref("");
const reveal = ref(true);

function filterSet(s: string): string {
  return noAmbiguous.value ? [...s].filter((c) => !AMBIGUOUS.includes(c)).join("") : s;
}

function activeSets(): string[] {
  const out: string[] = [];
  if (useUpper.value) out.push(filterSet(BASE_SETS.upper));
  if (useLower.value) out.push(filterSet(BASE_SETS.lower));
  if (useDigits.value) out.push(filterSet(BASE_SETS.digits));
  if (useSymbols.value) out.push(filterSet(BASE_SETS.symbols));
  return out.filter((s) => s.length > 0);
}

function randomInt(max: number): number {
  if (max <= 0) return 0;
  const limit = Math.floor(0x100000000 / max) * max;
  const buf = new Uint32Array(1);
  let v = 0;
  do {
    crypto.getRandomValues(buf);
    v = buf[0];
  } while (v >= limit);
  return v % max;
}

function generate() {
  const sets = activeSets();
  if (!sets.length) {
    password.value = "";
    return;
  }
  const all = sets.join("");
  const len = Math.min(64, Math.max(8, Math.round(Number(length.value) || 20)));
  const chars: string[] = [];
  // 每类至少出现一次
  for (const s of sets) chars.push(s[randomInt(s.length)]);
  while (chars.length < len) chars.push(all[randomInt(all.length)]);
  // Fisher–Yates 洗牌
  for (let i = chars.length - 1; i > 0; i--) {
    const j = randomInt(i + 1);
    [chars[i], chars[j]] = [chars[j], chars[i]];
  }
  password.value = chars.join("");
}

const poolSize = computed(() => activeSets().reduce((n, s) => n + s.length, 0));
const entropy = computed(() => {
  if (!password.value || poolSize.value <= 0) return 0;
  return password.value.length * Math.log2(poolSize.value);
});
const strength = computed<{ level: number; label: string; cls: string }>(() => {
  if (!password.value || poolSize.value <= 0) return { level: 0, label: "—", cls: "weak" };
  const e = entropy.value;
  if (e < 45) return { level: 1, label: "弱", cls: "weak" };
  if (e < 65) return { level: 2, label: "中", cls: "fair" };
  if (e < 90) return { level: 3, label: "强", cls: "good" };
  return { level: 4, label: "极强", cls: "excellent" };
});

watch(
  [length, useUpper, useLower, useDigits, useSymbols, noAmbiguous],
  () => generate(),
  { immediate: true },
);

async function copy() {
  if (!password.value) return;
  try {
    await api.copyText(password.value);
    toast("密码已复制到剪贴板", "success");
  } catch (e) {
    toast(errText(e), "error");
  }
}

function noSet(): boolean {
  return poolSize.value === 0;
}
</script>

<template>
  <div class="view tool-view pw-view">
    <div class="tool-pane pw-show">
      <div class="tool-label">生成结果</div>
      <div class="pw-value tool-mono" :class="{ masked: !reveal }">
        {{ password ? (reveal ? password : "•".repeat(password.length)) : "至少选择一种字符类型" }}
      </div>
      <div class="pw-meter-row">
        <div class="pw-meter">
          <span v-for="n in 4" :key="n" class="pw-bar" :class="[strength.cls, { on: n <= strength.level }]" />
        </div>
        <span class="pw-strength" :class="strength.cls">{{ strength.label }}</span>
        <span class="muted pw-entropy">约 {{ Math.round(entropy) }} bit 熵</span>
        <div class="spacer" />
        <button class="btn-ghost sm" :disabled="!password" @click="reveal = !reveal">
          {{ reveal ? "隐藏" : "显示" }}
        </button>
        <button class="btn-ghost sm" @click="generate">
          <Icon name="refresh" :size="13" />
          重新生成
        </button>
        <button class="btn-primary sm" :disabled="!password" @click="copy">
          <Icon name="copy" :size="13" />
          复制
        </button>
      </div>
    </div>

    <div class="tool-pane pw-options">
      <div class="tool-label">选项</div>
      <div class="pw-row">
        <label class="pw-row-label">长度</label>
        <input v-model.number="length" type="range" min="8" max="64" step="1" class="pw-range" />
        <span class="pw-len tool-mono">{{ length }}</span>
      </div>
      <div class="pw-checks">
        <label class="pw-check"><input type="checkbox" v-model="useUpper" class="checkbox" /> 大写字母 A–Z</label>
        <label class="pw-check"><input type="checkbox" v-model="useLower" class="checkbox" /> 小写字母 a–z</label>
        <label class="pw-check"><input type="checkbox" v-model="useDigits" class="checkbox" /> 数字 0–9</label>
        <label class="pw-check"><input type="checkbox" v-model="useSymbols" class="checkbox" /> 符号 !@#$%…</label>
      </div>
      <div class="pw-checks">
        <label class="pw-check"><input type="checkbox" v-model="noAmbiguous" class="checkbox" /> 排除易混淆字符（0 O 1 l I |）</label>
      </div>
      <div v-if="noSet()" class="tool-error">
        <Icon name="alert" :size="14" /> 请至少勾选一种字符类型
      </div>
      <div class="pw-tip muted">
        使用系统加密随机数（crypto.getRandomValues + 拒绝采样）生成，全部在本地完成，不经过网络。
      </div>
    </div>
  </div>
</template>