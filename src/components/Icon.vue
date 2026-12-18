<script setup lang="ts">
import { computed } from "vue";
import { ICON_PATHS, type IconName } from "./icons";

const props = withDefaults(
  defineProps<{
    name: IconName;
    size?: number | string;
    stroke?: number;
  }>(),
  { size: 18, stroke: 1.8 },
);

const html = computed(() => ICON_PATHS[props.name] ?? "");
const px = computed(() => (typeof props.size === "number" ? `${props.size}px` : props.size));
</script>

<template>
  <svg
    class="qt-icon"
    :width="px"
    :height="px"
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    :stroke-width="stroke"
    stroke-linecap="round"
    stroke-linejoin="round"
    aria-hidden="true"
    v-html="html"
  />
</template>

<style scoped>
.qt-icon {
  display: inline-block;
  flex: none;
  vertical-align: middle;
}
</style>