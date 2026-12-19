<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from "vue";
import { api } from "@/core/api";

const props = defineProps<{ seconds: number }>();
const remain = ref(Math.max(1, props.seconds));
let timer: ReturnType<typeof setInterval> | undefined;

function cancel() {
  void api.screenshotCancelCountdown().catch(() => {});
}

function onKey(e: KeyboardEvent) {
  if (e.key === "Escape") {
    e.preventDefault();
    cancel();
  }
}

onMounted(() => {
  window.addEventListener("keydown", onKey);
  timer = setInterval(() => {
    if (remain.value > 1) remain.value -= 1;
  }, 1000);
});

onBeforeUnmount(() => {
  window.removeEventListener("keydown", onKey);
  if (timer) clearInterval(timer);
});
</script>

<template>
  <div class="shot-countdown" :style="{ '--sec': `${seconds}s` }">
    <div class="shot-cd-ring">
      <svg viewBox="0 0 56 56" width="56" height="56">
        <circle class="shot-cd-track" cx="28" cy="28" r="24" />
        <circle class="shot-cd-progress" cx="28" cy="28" r="24" />
      </svg>
      <span class="shot-cd-num">{{ remain }}</span>
    </div>
    <div class="shot-cd-text">
      <div class="shot-cd-title">{{ remain }} 秒后截屏</div>
      <div class="shot-cd-sub">
        整理好画面，准备框选
        <button class="shot-cd-cancel" @click="cancel">Esc 取消</button>
      </div>
    </div>
  </div>
</template>