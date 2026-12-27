// 与 Rust 端 `#[serde(rename_all = "camelCase")]` 结构一一对应的类型定义
import type { ToolPluginId } from "@/plugins/registry";

export type { ToolPluginId };

/** 主框架视图（home / market）+ 插件注册表中自动推导出的工具 id */
export type PluginId = "home" | "market" | ToolPluginId;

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
  /** 开机自启（登录系统后隐藏到托盘运行） */
  autoStart: boolean;
  /** 低内存模式：隐藏约 3 秒后释放界面内存（销毁 WebView，下次呼出重新加载） */
  releaseOnHide: boolean;
  /** 主菜单（左侧栏 + 首页卡片）显示的插件 id */
  favoritePlugins: string[];
  /** 截屏全局快捷键（空串表示仅通过面板 / 托盘触发） */
  screenshotHotkey: string;
}

export interface ShotWindow {
  x: number;
  y: number;
  width: number;
  height: number;
  title: string;
}

export interface ShotOverlayInfo {
  index: number;
  x: number;
  y: number;
  width: number;
  height: number;
  scale: number;
  isCursor: boolean;
  imageUrl: string;
  windows: ShotWindow[];
  mode: string;
}

export interface ShotActionResult {
  canceled: boolean;
  path: string;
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

export interface CurrencyRates {
  base: string;
  rates: Record<string, number>;
  updatedAt: number;
  fetchedAt: number;
  provider: string;
  cached: boolean;
  stale: boolean;
}

export type ClipboardKindFilter = "all" | "text" | "image" | "pinned";
export type TargetLang = "auto" | "zh-CN" | "en";

// ---- 局域网快传（QuickShare） ----
export interface ShareDevice {
  id: string;
  name: string;
  platform: "ios" | "android" | "web" | string;
  pairedAt: number;
  lastSeenAt: number;
}

export interface ShareItem {
  id: string;
  direction: "in" | "out";
  kind: "link" | "text" | "image" | "file";
  title: string;
  text: string;
  url: string;
  fileName: string;
  filePath: string | null;
  mime: string;
  size: number;
  sourceDeviceId: string;
  sourceName: string;
  createdAt: number;
  read: boolean;
  pinned: boolean;
}

export interface PendingPair {
  id: string;
  name: string;
  platform: string;
  createdAt: number;
}

export interface RelayRoom {
  roomId: string;
  shareUrl: string;
  qrSvg: string;
  expiresAt: number;
  createdAt: number;
}

export interface QuickshareStatus {
  running: boolean;
  enabled: boolean;
  port: number;
  /** 局域网 IP 访问地址（备用） */
  urls: string[];
  /** mDNS 固定域名地址 http://quicktoolbox.local:<port>；mDNS 不可用时为空串 */
  stableUrl: string;
  /** 优先展示地址：有固定域名时是固定域名，否则回退首个 IP 地址 */
  primaryUrl: string;
  /** 长期有效的配对链接（含永久配对密钥），可发给手机自动配对 */
  pairUrl: string;
  /** 长期有效的 6 位配对码（新设备输入后仍需电脑确认） */
  pairCode: string;
  /** 0 表示永久有效（兼容字段） */
  pairExpiresAt: number;
  qrSvg: string;
  unread: number;
  deviceCount: number;
  pendingPairs: PendingPair[];
  computerName: string;
  maxFileMb: number;
  filesDir: string;
  /** 已配置的远程中转站地址（空串表示未配置） */
  relayUrl: string;
  relayKeySet: boolean;
  relayRoom: RelayRoom | null;
  relayError: string;
}