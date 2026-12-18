// 轻量全局 Toast（单条、自动消失）
import { ref } from "vue";

export type ToastKind = "info" | "success" | "error";

export const toastMessage = ref("");
export const toastKind = ref<ToastKind>("info");

let timer: ReturnType<typeof setTimeout> | undefined;

export function toast(msg: string, kind: ToastKind = "info", duration = 2000): void {
  toastMessage.value = msg;
  toastKind.value = kind;
  if (timer) clearTimeout(timer);
  timer = setTimeout(() => {
    toastMessage.value = "";
  }, duration);
}