// 内置线性图标集（24×24 手写 SVG path，无第三方依赖）
export type IconName =
  | "home"
  | "clipboard"
  | "note"
  | "translate"
  | "settings"
  | "search"
  | "pin"
  | "star"
  | "star-filled"
  | "copy"
  | "trash"
  | "close"
  | "check"
  | "swap"
  | "plus"
  | "chevron-right"
  | "image"
  | "text"
  | "top"
  | "zap"
  | "refresh"
  | "clock"
  | "alert";

export const ICON_PATHS: Record<IconName, string> = {
  home: '<path d="M3 11l9-7 9 7"/><path d="M5 10v9a1 1 0 0 0 1 1h4v-6h4v6h4a1 1 0 0 0 1-1v-9"/>',
  clipboard:
    '<rect x="5.5" y="5" width="13" height="16" rx="2.4"/><path d="M9 4.5h6v3H9z"/><path d="M9 11.5h6M9 15.5h4"/>',
  note: '<rect x="5" y="3.5" width="14" height="17" rx="2.6"/><path d="M9 8.5h6M9 12.5h6M9 16.5h3.5"/>',
  translate:
    '<path d="M4 6h9M8.5 3.5V6M6 6c.6 3.2 2.6 5.8 5 7M11.5 6c-.7 3.4-2.8 6.4-6 8"/><path d="M13 20l4-9 4 9M14.6 16.6h4.8"/>',
  settings:
    '<path d="M4 7h9M17 7h3M4 12h3M11 12h9M4 17h11M19 17h1"/><circle cx="15" cy="7" r="2"/><circle cx="9" cy="12" r="2"/><circle cx="17" cy="17" r="2"/>',
  search: '<circle cx="11" cy="11" r="7"/><path d="M16.5 16.5L21 21"/>',
  pin: '<path d="M12 16.5V21"/><path d="M8.5 3.5h7l-.9 6.2 2.9 3v1.8H6.5v-1.8l2.9-3z"/>',
  star: '<path d="M12 3.5l2.6 5.4 5.9.8-4.3 4.1 1 5.9-5.2-2.8-5.2 2.8 1-5.9L3.5 9.7l5.9-.8z"/>',
  "star-filled":
    '<path fill="currentColor" d="M12 3.5l2.6 5.4 5.9.8-4.3 4.1 1 5.9-5.2-2.8-5.2 2.8 1-5.9L3.5 9.7l5.9-.8z"/>',
  copy: '<rect x="9" y="9" width="11" height="11" rx="2.2"/><path d="M5 15V5.5A2.5 2.5 0 0 1 7.5 3H17"/>',
  trash:
    '<path d="M4 7h16M9.5 7V5.2A1.2 1.2 0 0 1 10.7 4h2.6a1.2 1.2 0 0 1 1.2 1.2V7"/><path d="M6.2 7l.9 11.9A1.9 1.9 0 0 0 9 20.7h6a1.9 1.9 0 0 0 1.9-1.8L17.8 7"/><path d="M10 11v5.5M14 11v5.5"/>',
  close: '<path d="M6 6l12 12M18 6L6 18"/>',
  check: '<path d="M5 12.5l4.5 4.5L19 7.5"/>',
  swap: '<path d="M7 4L3 8l4 4M3 8h14"/><path d="M17 20l4-4-4-4M21 16H7"/>',
  plus: '<path d="M12 5v14M5 12h14"/>',
  "chevron-right": '<path d="M9.5 6l6 6-6 6"/>',
  image:
    '<rect x="3" y="5" width="18" height="14" rx="2.6"/><circle cx="8.5" cy="10" r="1.6"/><path d="M21 16l-4.8-4.8L8 19.4"/>',
  text: '<path d="M5 6h14M5 10.5h14M5 15h9M5 19.5h6"/>',
  top: '<path d="M5 4h14"/><path d="M12 20V8.5"/><path d="M7.5 12.5L12 8l4.5 4.5"/>',
  zap: '<path d="M13 2.5L4.5 14h6.2l-.8 7.5L19 10h-6.4z"/>',
  refresh: '<path d="M20 12a8 8 0 1 1-2.4-5.7"/><path d="M20 4v5h-5"/>',
  clock: '<circle cx="12" cy="12" r="8.5"/><path d="M12 7.5V12l3 2"/>',
  alert: '<path d="M12 3.5l9.5 16.5h-19z"/><path d="M12 10v4.5M12 17.5v.2"/>',
};