// 计算器表达式求值：递归下降解析，零依赖、纯函数（可在首页统一搜索中复用）
// 支持：+ - * / ^ ( )、百分号（50%）、常量 pi / e、函数 sqrt cbrt abs sin cos tan
//       asin acos atan ln log log2 exp round floor ceil sign，以及隐式乘法（2pi、2(3+4)）

export interface CalcOk {
  ok: true;
  value: number;
}
export interface CalcErr {
  ok: false;
  error: string;
}
export type CalcResult = CalcOk | CalcErr;

class CalcError extends Error {}

const FUNCS: Record<string, (x: number) => number> = {
  sqrt: Math.sqrt,
  cbrt: Math.cbrt,
  abs: Math.abs,
  sin: Math.sin,
  cos: Math.cos,
  tan: Math.tan,
  asin: Math.asin,
  acos: Math.acos,
  atan: Math.atan,
  ln: Math.log,
  log: Math.log10,
  log2: Math.log2,
  exp: Math.exp,
  round: Math.round,
  floor: Math.floor,
  ceil: Math.ceil,
  sign: Math.sign,
};

const CONSTS: Record<string, number> = {
  pi: Math.PI,
  e: Math.E,
  tau: Math.PI * 2,
};

function normalize(input: string): string {
  return input
    .replace(/×/g, "*")
    .replace(/÷/g, "/")
    .replace(/[−–—]/g, "-")
    .replace(/π/g, "pi")
    .replace(/√/g, "sqrt")
    .replace(/（/g, "(")
    .replace(/）/g, ")")
    .replace(/，/g, ",");
}

export function evaluateExpression(input: string): CalcResult {
  const src = normalize(input).trim();
  if (!src) return { ok: false, error: "请输入算式" };

  let pos = 0;
  const peek = () => src[pos] ?? "";
  const atEnd = () => pos >= src.length;
  const skipWs = () => {
    while (pos < src.length && /\s/.test(src[pos])) pos++;
  };
  const isDigit = (c: string) => c >= "0" && c <= "9";
  const isAlpha = (c: string) => /[a-zA-Z]/.test(c);

  function parseExpression(): number {
    let v = parseTerm();
    for (;;) {
      skipWs();
      const c = peek();
      if (c === "+") {
        pos++;
        v += parseTerm();
      } else if (c === "-") {
        pos++;
        v -= parseTerm();
      } else {
        return v;
      }
    }
  }

  function startsPrimary(c: string): boolean {
    return isDigit(c) || c === "." || c === "(" || isAlpha(c);
  }

  function parseTerm(): number {
    let v = parseUnary();
    for (;;) {
      skipWs();
      const c = peek();
      if (c === "*") {
        pos++;
        v *= parseUnary();
      } else if (c === "/") {
        pos++;
        const d = parseUnary();
        if (d === 0) throw new CalcError("除数不能为 0");
        v /= d;
      } else if (startsPrimary(c)) {
        // 隐式乘法：2pi、2(3+4)、(1+2)(3+4)
        v *= parseUnary();
      } else {
        return v;
      }
    }
  }

  function parseUnary(): number {
    skipWs();
    const c = peek();
    if (c === "+") {
      pos++;
      return parseUnary();
    }
    if (c === "-") {
      pos++;
      return -parseUnary();
    }
    return parsePower();
  }

  function parsePower(): number {
    const base = parsePostfix();
    skipWs();
    if (peek() === "^") {
      pos++;
      // 右结合：2^3^2 = 2^(3^2)；同时允许 2^-1
      const exp = parseUnary();
      return Math.pow(base, exp);
    }
    return base;
  }

  function parsePostfix(): number {
    let v = parsePrimary();
    for (;;) {
      skipWs();
      if (peek() === "%") {
        pos++;
        v /= 100;
      } else {
        return v;
      }
    }
  }

  function parsePrimary(): number {
    skipWs();
    if (atEnd()) throw new CalcError("表达式不完整");
    const c = peek();

    if (c === "(") {
      pos++;
      const v = parseExpression();
      skipWs();
      if (peek() !== ")") throw new CalcError("缺少右括号 )");
      pos++;
      return v;
    }

    if (isDigit(c) || c === ".") {
      const m = /^(?:\d+(?:\.\d*)?|\.\d+)/.exec(src.slice(pos));
      if (!m) throw new CalcError("数字格式有误");
      pos += m[0].length;
      return Number(m[0]);
    }

    if (isAlpha(c)) {
      const m = /^[a-zA-Z]+/.exec(src.slice(pos));
      const name = (m ? m[0] : "").toLowerCase();
      pos += name.length;
      if (name in CONSTS) return CONSTS[name];
      const fn = FUNCS[name];
      if (fn) {
        skipWs();
        let arg: number;
        if (peek() === "(") {
          pos++;
          arg = parseExpression();
          skipWs();
          if (peek() !== ")") throw new CalcError(`函数 ${name} 缺少右括号 )`);
          pos++;
        } else {
          // 允许 sqrt 9 这种省略括号的写法
          arg = parseUnary();
        }
        return fn(arg);
      }
      throw new CalcError(`未知函数 ${name}`);
    }

    throw new CalcError(`无法识别的字符「${c}」`);
  }

  try {
    const value = parseExpression();
    skipWs();
    if (!atEnd()) throw new CalcError(`无法识别的字符「${peek()}」`);
    if (!Number.isFinite(value)) throw new CalcError("结果不是有效数字（检查开方 / 对数定义域）");
    return { ok: true, value };
  } catch (e) {
    if (e instanceof CalcError) return { ok: false, error: e.message };
    return { ok: false, error: "算式有误" };
  }
}

/** 结果格式化：保留最多 12 位有效数字，去掉浮点尾差（0.1 + 0.2 → 0.3） */
export function formatNumber(n: number): string {
  if (!Number.isFinite(n)) return "无法计算";
  if (Object.is(n, -0)) n = 0;
  const abs = Math.abs(n);
  if (abs !== 0 && (abs >= 1e15 || abs < 1e-9)) {
    return n.toExponential(8).replace(/\.?0+e/, "e");
  }
  return String(Number(n.toPrecision(12)));
}

/** 供首页统一搜索使用：可计算则返回结果字符串，否则返回 null */
export function tryCalc(expr: string): string | null {
  if (!/[0-9a-zA-Zπ√(（]/.test(expr)) return null;
  const r = evaluateExpression(expr);
  return r.ok ? formatNumber(r.value) : null;
}