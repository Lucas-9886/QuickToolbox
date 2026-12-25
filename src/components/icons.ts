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
  | "alert"
  | "calculator"
  | "currency"
  | "code"
  | "braces"
  | "key"
  | "zoom-in"
  | "zoom-out"
  | "fit"
  | "heart"
  | "heart-filled"
  | "market"
  | "sparkles"
  | "arrow-up-right"
  | "lock"
  | "screenshot"
  | "select"
  | "rect"
  | "ellipse"
  | "arrow"
  | "pen"
  | "highlight"
  | "mosaic"
  | "number"
  | "undo"
  | "redo"
  | "save"
  | "send"
  | "folder"
  | "file";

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
  calculator:
    '<rect x="5" y="3.5" width="14" height="17" rx="2.4"/><rect x="8" y="6.5" width="8" height="3" rx="0.8"/><path d="M8.5 13h.01M12 13h.01M15.5 13h.01M8.5 16.5h.01M12 16.5h.01M15.5 16.5h.01"/>',
  currency:
    '<circle cx="12" cy="12" r="8.5"/><path d="M8.4 8.3L12 12.3l3.6-4M12 12.3v4.8M8.8 12.6h6.4M8.8 15h6.4"/>',
  code: '<path d="M8.5 8L4 12l4.5 4M15.5 8L20 12l-4.5 4M13.6 5l-3.2 14"/>',
  braces:
    '<path d="M8.5 4C6.8 4 6.2 5 6.2 6.8v2.1c0 1.2-.7 1.9-2 2.2v1.8c1.3.3 2 1 2 2.2v2.1c0 1.8.6 2.8 2.3 2.8"/><path d="M15.5 4c1.7 0 2.3 1 2.3 2.8v2.1c0 1.2.7 1.9 2 2.2v1.8c-1.3.3-2 1-2 2.2v2.1c0 1.8-.6 2.8-2.3 2.8"/>',
  key: '<circle cx="8" cy="15.5" r="3.8"/><path d="M10.8 12.7L19 4.5M15.5 8l2.6 2.6M12.9 10.6l1.8 1.8"/>',
  "zoom-in":
    '<circle cx="11" cy="11" r="6.5"/><path d="M15.8 15.8L20.5 20.5M8.5 11h5M11 8.5v5"/>',
  "zoom-out": '<circle cx="11" cy="11" r="6.5"/><path d="M15.8 15.8L20.5 20.5M8.5 11h5"/>',
  fit: '<path d="M9 4H4v5M15 4h5v5M9 20H4v-5M15 20h5v-5"/>',
  heart:
    '<path d="M12 20.3s-7.2-4.3-9.1-8.4C1.5 8.7 3.5 5.2 7 5.2c2 0 3.7 1.1 5 2.9 1.3-1.8 3-2.9 5-2.9 3.5 0 5.5 3.5 4.1 6.7-1.9 4.1-9.1 8.4-9.1 8.4z"/>',
  "heart-filled":
    '<path fill="currentColor" d="M12 20.3s-7.2-4.3-9.1-8.4C1.5 8.7 3.5 5.2 7 5.2c2 0 3.7 1.1 5 2.9 1.3-1.8 3-2.9 5-2.9 3.5 0 5.5 3.5 4.1 6.7-1.9 4.1-9.1 8.4-9.1 8.4z"/>',
  market:
    '<path d="M4 9.5l1.6-5h12.8L20 9.5"/><path d="M4 9.5a2.7 2.7 0 0 0 5.3 0 2.7 2.7 0 0 0 5.4 0 2.7 2.7 0 0 0 5.3 0"/><path d="M5.6 12.6v6.9h12.8v-6.9"/><path d="M9.6 19.5v-4.3h4.8v4.3"/>',
  sparkles:
    '<path d="M11 3.5l1.8 4.9 4.9 1.8-4.9 1.8L11 16.9 9.2 12 4.3 10.2l4.9-1.8z"/><path d="M18.2 14.4l.9 2.4 2.4.9-2.4.9-.9 2.4-.9-2.4-2.4-.9 2.4-.9z"/><path d="M5.2 16.2l.5 1.4 1.4.5-1.4.5-.5 1.4-.5-1.4-1.4-.5 1.4-.5z"/>',
  "arrow-up-right": '<path d="M7 17L17 7"/><path d="M9.5 7H17v7.5"/>',
  lock:
    '<rect x="5" y="10.5" width="14" height="9.5" rx="2.4"/><path d="M8.2 10.5V8.2a3.8 3.8 0 0 1 7.6 0v2.3"/><circle cx="12" cy="15.2" r="1.1"/>',
  screenshot:
    '<path d="M4 8.2V5.8A1.8 1.8 0 0 1 5.8 4h2.4"/><path d="M15.8 4h2.4A1.8 1.8 0 0 1 20 5.8v2.4"/><path d="M20 15.8v2.4a1.8 1.8 0 0 1-1.8 1.8h-2.4"/><path d="M8.2 20H5.8A1.8 1.8 0 0 1 4 18.2v-2.4"/><circle cx="12" cy="12" r="3.1"/>',
  select: '<path d="M6 3.5l12 7.2-5.2 1.4-2.1 5.1z"/><path d="M13.2 13.1l4.6 4.6"/>',
  rect: '<rect x="4" y="5.5" width="16" height="13" rx="1.6"/>',
  ellipse: '<ellipse cx="12" cy="12" rx="8.3" ry="6.8"/>',
  arrow: '<path d="M5 19L19 5"/><path d="M11 5h8v8"/>',
  pen: '<path d="M4 20c2.6-.3 4.6-1.2 6.1-2.6L19 8.6l-3.6-3.6L6.6 13.9C5.2 15.4 4.4 17.4 4 20z"/><path d="M13.8 6.6l3.6 3.6"/>',
  highlight:
    '<path d="M9.4 15.8l-3 3.4-2.4-.7 3.1-4.4z"/><path d="M8.6 13.7l5.9-7.7a1.6 1.6 0 0 1 2.3-.2l2.7 2.1a1.6 1.6 0 0 1 .2 2.3l-6.5 7.6z"/><path d="M3.5 21h17"/>',
  mosaic:
    '<rect x="4" y="4" width="6" height="6" rx="1.1"/><rect x="14" y="4" width="6" height="6" rx="1.1"/><rect x="9" y="9" width="6" height="6" rx="1.1"/><rect x="4" y="14" width="6" height="6" rx="1.1"/><rect x="14" y="14" width="6" height="6" rx="1.1"/>',
  number:
    '<circle cx="12" cy="12" r="8.5"/><path d="M10.7 9.4l1.8-1.1v7.4M10.1 15.7h4.5"/>',
  undo: '<path d="M9 6.5L4 11.5l5 5"/><path d="M4 11.5h10.2a4.8 4.8 0 0 1 0 9.5H12"/>',
  redo: '<path d="M15 6.5l5 5-5 5"/><path d="M20 11.5H9.8a4.8 4.8 0 0 0 0 9.5H12"/>',
  save: '<path d="M12 3.5v11"/><path d="M7.5 10L12 14.5 16.5 10"/><path d="M4.5 17.5v1.8A1.7 1.7 0 0 0 6.2 21h11.6a1.7 1.7 0 0 0 1.7-1.7v-1.8"/>',
  send: '<path d="M20.5 3.5L3.5 10.2l6.6 2.7 2.7 6.6z"/><path d="M10.1 12.9l4.4-4.4"/>',
  folder:
    '<path d="M3.5 7.5a1.8 1.8 0 0 1 1.8-1.8h4.1l2 2.1h7.3a1.8 1.8 0 0 1 1.8 1.8v7.6a1.8 1.8 0 0 1-1.8 1.8H5.3a1.8 1.8 0 0 1-1.8-1.8z"/>',
  file: '<path d="M7 3.5h6.5L18 8v12.5H7z"/><path d="M13.5 3.5V8H18"/>',
};