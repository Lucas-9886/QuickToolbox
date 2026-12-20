// 纯函数工具：时间格式化、防抖、文本处理（无副作用，可在任意插件中复用）

function pad(n: number, len = 2): string {
  return String(n).padStart(len, "0");
}

/** 本地时间：YYYY-MM-DD HH:mm:ss（可选毫秒） */
export function formatDateTime(ms: number, withMs = false): string {
  const d = new Date(ms);
  const base = `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())} ${pad(d.getHours())}:${pad(
    d.getMinutes(),
  )}:${pad(d.getSeconds())}`;
  return withMs ? `${base}.${pad(d.getMilliseconds(), 3)}` : base;
}

/** UTC 时间：YYYY-MM-DD HH:mm:ss UTC */
export function formatUtcDateTime(ms: number): string {
  const d = new Date(ms);
  return `${d.getUTCFullYear()}-${pad(d.getUTCMonth() + 1)}-${pad(d.getUTCDate())} ${pad(d.getUTCHours())}:${pad(
    d.getUTCMinutes(),
  )}:${pad(d.getUTCSeconds())} UTC`;
}

/** 中文星期：周日 … 周六 */
export function weekdayName(ms: number): string {
  return `周${"日一二三四五六"[new Date(ms).getDay()]}`;
}

/** `<input type="datetime-local">` 可用的本地时间值：YYYY-MM-DDTHH:mm:ss */
export function toLocalInputValue(ms: number): string {
  const d = new Date(ms);
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}T${pad(d.getHours())}:${pad(
    d.getMinutes(),
  )}:${pad(d.getSeconds())}`;
}

/** 相对时间：刚刚 / N 分钟前 / N 小时前 / 昨天 HH:mm / MM-DD HH:mm / YYYY-MM-DD */
export function formatTime(ts: number, now: number = Date.now()): string {
  if (!ts) return "";
  const diff = Math.max(0, now - ts);
  const min = 60_000;
  const hour = 60 * min;
  const day = 24 * hour;
  if (diff < min) return "刚刚";
  if (diff < hour) return `${Math.floor(diff / min)} 分钟前`;
  if (diff < day) return `${Math.floor(diff / hour)} 小时前`;
  const d = new Date(ts);
  const nowD = new Date(now);
  const hm = `${pad(d.getHours())}:${pad(d.getMinutes())}`;
  if (diff < 2 * day) return `昨天 ${hm}`;
  if (d.getFullYear() === nowD.getFullYear()) {
    return `${pad(d.getMonth() + 1)}-${pad(d.getDate())} ${hm}`;
  }
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
}

export function formatClock(ts: number): string {
  const d = new Date(ts);
  return `${pad(d.getHours())}:${pad(d.getMinutes())}:${pad(d.getSeconds())}`;
}

/** 单行截断 */
export function oneLine(text: string, max: number): string {
  const s = text.replace(/\s+/g, " ").trim();
  return s.length > max ? `${s.slice(0, max)}…` : s;
}

export function langName(code: string): string {
  if (code.startsWith("zh")) return "中文";
  if (code.startsWith("en")) return "英文";
  return code;
}

/** 呼出方式 → 显示的按键片段（支持双击修饰键） */
export function hotkeyKeys(hotkey: string): string[] {
  if (hotkey === "DoubleCtrl") return ["双击", "Ctrl"];
  if (hotkey === "DoubleAlt") return ["双击", "Alt"];
  if (hotkey === "DoubleShift") return ["双击", "Shift"];
  if (!hotkey) return ["Alt", "Q"];
  return hotkey
    .split("+")
    .map((k) => k.trim())
    .filter(Boolean);
}

export function hotkeyLabel(hotkey: string): string {
  return hotkeyKeys(hotkey).join(" ");
}

/** 翻译引擎 id → 界面显示名 */
export function providerName(id: string): string {
  const map: Record<string, string> = {
    caiyun: "彩云小译",
    google: "Google",
    mymemory: "MyMemory",
    baidu: "百度翻译",
    deepl: "DeepL",
    llm: "大模型",
  };
  return map[id] ?? id;
}

export function debounce<A extends unknown[]>(fn: (...args: A) => void, wait: number) {
  let timer: ReturnType<typeof setTimeout> | undefined;
  const wrapped = (...args: A) => {
    if (timer) clearTimeout(timer);
    timer = setTimeout(() => fn(...args), wait);
  };
  wrapped.cancel = () => {
    if (timer) clearTimeout(timer);
    timer = undefined;
  };
  return wrapped;
}