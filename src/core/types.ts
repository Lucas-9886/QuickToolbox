// 与 Rust 端 `#[serde(rename_all = "camelCase")]` 结构一一对应的类型定义

export type PluginId =
  | "home"
  | "clipboard"
  | "notes"
  | "translator"
  | "calculator"
  | "timestamp"
  | "codec"
  | "json"
  | "password";

export interface ClipItem {
  id: string;
  kind: "text" | "image";
  text: string;
  imagePath: string | null;
  preview: string;
  createdAt: number;
  pinned: boolean;
  chars: number;
}

export interface Note {
  id: string;
  title: string;
  content: string;
  pinned: boolean;
  createdAt: number;
  updatedAt: number;
}

export interface PinEntry {
  id: string;
  itemId: string;
  x: number | null;
  y: number | null;
  width: number;
  height: number;
  alwaysOnTop: boolean;
}

export interface PinData {
  entry: PinEntry;
  item: ClipItem | null;
}

export interface Settings {
  hotkey: string;
  clipboardMaxItems: number;
  translateProvider: string;
  caiyunToken: string;
  baiduAppId: string;
  baiduApiKey: string;
  deeplApiKey: string;
  deeplFree: boolean;
  llmBaseUrl: string;
  llmApiKey: string;
  llmModel: string;
  hideOnBlur: boolean;
}

export interface TranslateResult {
  text: string;
  translated: string;
  provider: string;
  fromLang: string;
  toLang: string;
}

export interface TranslateHistoryItem {
  id: string;
  source: string;
  result: string;
  fromLang: string;
  toLang: string;
  provider: string;
  createdAt: number;
}

export type ClipboardKindFilter = "all" | "text" | "image" | "pinned";
export type TargetLang = "auto" | "zh-CN" | "en";