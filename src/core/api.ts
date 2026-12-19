// 与 Rust 后端通信的唯一入口：所有命令都在这里集中声明类型，页面只调用 api.*
import { invoke } from "@tauri-apps/api/core";
import type {
  ClipItem,
  ClipboardKindFilter,
  Note,
  PinData,
  PinEntry,
  Settings,
  TranslateHistoryItem,
  TranslateResult,
} from "./types";

export const isTauri = (): boolean =>
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (!isTauri()) {
    throw new Error("请在 QuickToolbox 桌面应用中运行");
  }
  return invoke<T>(cmd, args);
}

export const api = {
  // ---- 设置 / 通用 ----
  getSettings: () => call<Settings>("get_settings"),
  updateSettings: (settings: Settings) => call<Settings>("update_settings", { settings }),
  getActiveHotkey: () => call<string>("get_active_hotkey"),
  getAutostartStatus: () => call<boolean>("get_autostart_status"),
  getDataDir: () => call<string>("get_data_dir"),
  hideMain: () => call<void>("hide_main"),
  showMain: () => call<void>("show_main_cmd"),
  copyText: (text: string) => call<void>("copy_text", { text }),

  // ---- 剪贴板 ----
  clipboardList: (query?: string | null, kind?: ClipboardKindFilter | null) =>
    call<ClipItem[]>("clipboard_list", { query: query ?? null, kind: kind ?? null }),
  clipboardCopy: (id: string) => call<void>("clipboard_copy", { id }),
  clipboardDelete: (id: string) => call<void>("clipboard_delete", { id }),
  clipboardClear: (keepPinned: boolean) => call<number>("clipboard_clear", { keepPinned }),
  clipboardSetPinned: (id: string, pinned: boolean) =>
    call<void>("clipboard_set_pinned", { id, pinned }),
  imageDataUrl: (itemId: string) => call<string>("get_image_data_url", { itemId }),
  pinToDesktop: (id: string) => call<PinEntry>("clipboard_pin_to_desktop", { id }),
  pinGet: (pinId: string) => call<PinData>("pin_get", { pinId }),
  pinClose: (pinId: string) => call<void>("pin_close", { pinId }),
  pinSetAlwaysOnTop: (pinId: string, value: boolean) =>
    call<void>("pin_set_always_on_top", { pinId, value }),

  // ---- 备忘录 ----
  notesList: () => call<Note[]>("notes_list"),
  noteCreate: () => call<Note>("note_create"),
  noteUpdate: (note: Note) => call<Note>("note_update", { note }),
  noteDelete: (id: string) => call<void>("note_delete", { id }),
  noteSetPinned: (id: string, pinned: boolean) => call<void>("note_set_pinned", { id, pinned }),

  // ---- 翻译 ----
  translate: (text: string, from?: string | null, to?: string | null) =>
    call<TranslateResult>("translate", { text, from: from ?? null, to: to ?? null }),
  translateHistory: () => call<TranslateHistoryItem[]>("translate_history_list"),
  translateHistoryClear: () => call<void>("translate_history_clear"),
};

/** 把后端返回的错误统一成可读字符串 */
export function errText(e: unknown): string {
  if (typeof e === "string") return e;
  if (e && typeof e === "object" && "message" in e) return String((e as { message: unknown }).message);
  return String(e);
}