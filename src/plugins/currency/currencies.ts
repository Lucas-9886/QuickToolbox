// 常用货币元数据与界面辅助（汇率本身来自后端多源接口）
export interface CurrencyInfo {
  code: string;
  name: string;
  en: string;
  symbol: string;
}

export const CURRENCIES: CurrencyInfo[] = [
  { code: "CNY", name: "人民币", en: "Chinese Yuan", symbol: "¥" },
  { code: "USD", name: "美元", en: "US Dollar", symbol: "$" },
  { code: "EUR", name: "欧元", en: "Euro", symbol: "€" },
  { code: "HKD", name: "港币", en: "Hong Kong Dollar", symbol: "HK$" },
  { code: "JPY", name: "日元", en: "Japanese Yen", symbol: "¥" },
  { code: "GBP", name: "英镑", en: "British Pound", symbol: "£" },
  { code: "KRW", name: "韩元", en: "South Korean Won", symbol: "₩" },
  { code: "TWD", name: "新台币", en: "New Taiwan Dollar", symbol: "NT$" },
  { code: "AUD", name: "澳元", en: "Australian Dollar", symbol: "A$" },
  { code: "CAD", name: "加元", en: "Canadian Dollar", symbol: "C$" },
  { code: "SGD", name: "新加坡元", en: "Singapore Dollar", symbol: "S$" },
  { code: "CHF", name: "瑞士法郎", en: "Swiss Franc", symbol: "Fr" },
  { code: "THB", name: "泰铢", en: "Thai Baht", symbol: "฿" },
  { code: "MYR", name: "林吉特", en: "Malaysian Ringgit", symbol: "RM" },
  { code: "RUB", name: "俄罗斯卢布", en: "Russian Ruble", symbol: "₽" },
  { code: "INR", name: "印度卢比", en: "Indian Rupee", symbol: "₹" },
  { code: "AED", name: "阿联酋迪拉姆", en: "UAE Dirham", symbol: "د.إ" },
  { code: "NZD", name: "新西兰元", en: "New Zealand Dollar", symbol: "NZ$" },
  { code: "MOP", name: "澳门元", en: "Macanese Pataca", symbol: "MOP$" },
  { code: "PHP", name: "菲律宾比索", en: "Philippine Peso", symbol: "₱" },
  { code: "VND", name: "越南盾", en: "Vietnamese Dong", symbol: "₫" },
  { code: "IDR", name: "印尼盾", en: "Indonesian Rupiah", symbol: "Rp" },
  { code: "TRY", name: "土耳其里拉", en: "Turkish Lira", symbol: "₺" },
  { code: "BRL", name: "巴西雷亚尔", en: "Brazilian Real", symbol: "R$" },
  { code: "ZAR", name: "南非兰特", en: "South African Rand", symbol: "R" },
  { code: "SEK", name: "瑞典克朗", en: "Swedish Krona", symbol: "kr" },
  { code: "NOK", name: "挪威克朗", en: "Norwegian Krone", symbol: "kr" },
  { code: "DKK", name: "丹麦克朗", en: "Danish Krone", symbol: "kr" },
  { code: "PLN", name: "波兰兹罗提", en: "Polish Zloty", symbol: "zł" },
  { code: "MXN", name: "墨西哥比索", en: "Mexican Peso", symbol: "MX$" },
  { code: "SAR", name: "沙特里亚尔", en: "Saudi Riyal", symbol: "﷼" },
  { code: "CZK", name: "捷克克朗", en: "Czech Koruna", symbol: "Kč" },
];

const BY_CODE = new Map(CURRENCIES.map((c) => [c.code, c]));

export function currencyInfo(code: string): CurrencyInfo {
  return (
    BY_CODE.get(code) ?? {
      code,
      name: code,
      en: code,
      symbol: code,
    }
  );
}

/** 徽章用的短符号：HK$ / NT$ / MOP$ 统一显示为 $，避免小圆角徽章溢出 */
export function currencyGlyph(code: string): string {
  const symbol = currencyInfo(code).symbol;
  const glyph = [...symbol].find((ch) => !/[A-Za-z]/.test(ch));
  return (glyph ?? symbol.slice(0, 1)) || code.slice(0, 1);
}

export const POPULAR_CODES = [
  "USD",
  "CNY",
  "EUR",
  "HKD",
  "JPY",
  "GBP",
  "KRW",
  "AUD",
  "CAD",
  "SGD",
  "TWD",
  "CHF",
  "THB",
  "MYR",
];

export const QUICK_AMOUNTS = [1, 100, 1000, 10000, 100000];

const FIXED_TONES: Record<string, [string, string]> = {
  CNY: ["rgba(255, 107, 107, 0.18)", "#ff9c9c"],
  USD: ["rgba(61, 220, 151, 0.16)", "#7aefbc"],
  EUR: ["rgba(80, 150, 255, 0.18)", "#9cc7ff"],
  HKD: ["rgba(166, 124, 255, 0.18)", "#c4a8ff"],
  JPY: ["rgba(255, 145, 170, 0.18)", "#ffadc0"],
  GBP: ["rgba(124, 140, 255, 0.2)", "#b7c2ff"],
};

const TONES: [string, string][] = [
  ["rgba(108, 140, 255, 0.18)", "#b4c0ff"],
  ["rgba(56, 189, 248, 0.16)", "#9cdcff"],
  ["rgba(246, 189, 92, 0.16)", "#f7d493"],
  ["rgba(61, 220, 151, 0.16)", "#8cecc3"],
  ["rgba(180, 124, 255, 0.18)", "#ceb0ff"],
  ["rgba(255, 138, 112, 0.16)", "#ffb9a6"],
];

/** 每种货币一个稳定的柔和色徽章，避免依赖系统 Emoji 旗帜在 Windows 上退化成字母 */
export function currencyTone(code: string): { background: string; color: string } {
  const pair = FIXED_TONES[code] ?? TONES[[...code].reduce((n, ch) => n * 31 + ch.charCodeAt(0), 7) % TONES.length];
  return { background: pair[0], color: pair[1] };
}

export function formatRate(value: number): string {
  if (!Number.isFinite(value)) return "—";
  const abs = Math.abs(value);
  const digits = abs > 0 && abs < 0.01 ? 6 : abs >= 1000 ? 2 : 4;
  return new Intl.NumberFormat("zh-CN", {
    minimumFractionDigits: 2,
    maximumFractionDigits: digits,
  }).format(value);
}

export function formatAmount(value: number): string {
  if (!Number.isFinite(value)) return "—";
  const abs = Math.abs(value);
  const digits = abs > 0 && abs < 0.01 ? 6 : abs >= 1000 ? 2 : 4;
  return new Intl.NumberFormat("zh-CN", {
    minimumFractionDigits: 2,
    maximumFractionDigits: digits,
  }).format(value);
}

/** 复制到剪贴板时用的纯数字文本（无千分位，保留合理精度） */
export function plainAmount(value: number): string {
  if (!Number.isFinite(value)) return "";
  const abs = Math.abs(value);
  const digits = abs > 0 && abs < 0.01 ? 6 : abs >= 1000 ? 2 : 4;
  return String(Number(value.toFixed(digits)));
}