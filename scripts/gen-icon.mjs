// 生成 QuickToolbox 的应用图标源文件（1024×1024 PNG，无第三方依赖）
// 用法: node scripts/gen-icon.mjs
import zlib from "node:zlib";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const S = 1024;
const OUT = path.join(__dirname, "app-icon.png");

// ---- PNG 编码 ----
const crcTable = (() => {
  const t = new Uint32Array(256);
  for (let n = 0; n < 256; n++) {
    let c = n;
    for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    t[n] = c >>> 0;
  }
  return t;
})();
function crc32(buf) {
  let c = 0xffffffff;
  for (let i = 0; i < buf.length; i++) c = crcTable[(c ^ buf[i]) & 0xff] ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
}
function chunk(type, data) {
  const len = Buffer.alloc(4);
  len.writeUInt32BE(data.length);
  const td = Buffer.concat([Buffer.from(type, "ascii"), data]);
  const crc = Buffer.alloc(4);
  crc.writeUInt32BE(crc32(td));
  return Buffer.concat([len, td, crc]);
}
function encodePNG(width, height, rgba) {
  const stride = width * 4;
  const raw = Buffer.alloc((stride + 1) * height);
  for (let y = 0; y < height; y++) {
    raw[y * (stride + 1)] = 0;
    rgba.copy(raw, y * (stride + 1) + 1, y * stride, (y + 1) * stride);
  }
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(width, 0);
  ihdr.writeUInt32BE(height, 4);
  ihdr[8] = 8; // bit depth
  ihdr[9] = 6; // RGBA
  return Buffer.concat([
    Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]),
    chunk("IHDR", ihdr),
    chunk("IDAT", zlib.deflateSync(raw, { level: 9 })),
    chunk("IEND", Buffer.alloc(0)),
  ]);
}

// ---- 图形定义 ----
const INSET = 56;
const R = 230;
function sdRoundRect(x, y) {
  const hx = S / 2 - INSET;
  const hy = S / 2 - INSET;
  const qx = Math.abs(x - S / 2) - (hx - R);
  const qy = Math.abs(y - S / 2) - (hy - R);
  return Math.hypot(Math.max(qx, 0), Math.max(qy, 0)) + Math.min(Math.max(qx, qy), 0) - R;
}

// 闪电（24 网格多边形缩放到 1024 画布并居中）
const BOLT_GRID = [
  [13, 2],
  [3, 14],
  [10.5, 14],
  [10, 22],
  [21, 10],
  [13.5, 10],
];
const K = 37;
const OX = 512 - 12 * K;
const OY = 512 - 12 * K;
const BOLT = BOLT_GRID.map(([gx, gy]) => [gx * K + OX, gy * K + OY]);
function inPoly(px, py, poly) {
  let inside = false;
  for (let i = 0, j = poly.length - 1; i < poly.length; j = i++) {
    const xi = poly[i][0], yi = poly[i][1];
    const xj = poly[j][0], yj = poly[j][1];
    const hit = yi > py !== yj > py && px < ((xj - xi) * (py - yi)) / (yj - yi) + xi;
    if (hit) inside = !inside;
  }
  return inside;
}

// 返回 [r,g,b,a]
function sample(x, y) {
  const d = sdRoundRect(x, y);
  if (d > 0) return [0, 0, 0, 0];
  // 对角渐变 #5c7cff -> #9a6dff
  const t = Math.min(1, Math.max(0, (x + y) / (2 * S)));
  let r = 92 + (154 - 92) * t;
  let g = 124 + (109 - 124) * t;
  let b = 255 + (255 - 255) * t;
  // 左上柔光
  const hl = Math.max(0, 1 - Math.hypot(x - 300, y - 250) / 640);
  r += hl * 28;
  g += hl * 26;
  b += hl * 14;
  // 白色闪电
  if (inPoly(x, y, BOLT)) {
    r = r * 0.03 + 255 * 0.97;
    g = g * 0.03 + 255 * 0.97;
    b = b * 0.03 + 255 * 0.97;
  }
  // 边缘抗锯齿
  let a = 255;
  if (d > -1.6) a = Math.round(255 * Math.min(1, Math.max(0, -d / 1.6)));
  return [Math.min(255, r), Math.min(255, g), Math.min(255, b), a];
}

function supersample(x, y) {
  // 3x3 超采样
  let r = 0, g = 0, b = 0, a = 0;
  for (let dy = 0; dy < 3; dy++) {
    for (let dx = 0; dx < 3; dx++) {
      const [sr, sg, sb, sa] = sample(x + (dx + 0.5) / 3, y + (dy + 0.5) / 3);
      const w = sa / 255;
      r += sr * w;
      g += sg * w;
      b += sb * w;
      a += sa;
    }
  }
  const n = 9;
  const aAvg = a / n;
  if (aAvg <= 0) return [0, 0, 0, 0];
  const wSum = a / 255;
  return [Math.round(r / wSum), Math.round(g / wSum), Math.round(b / wSum), Math.round(aAvg)];
}

const buf = Buffer.alloc(S * S * 4);
for (let y = 0; y < S; y++) {
  for (let x = 0; x < S; x++) {
    const [r, g, b, a] = supersample(x, y);
    const i = (y * S + x) * 4;
    buf[i] = r;
    buf[i + 1] = g;
    buf[i + 2] = b;
    buf[i + 3] = a;
  }
}
fs.writeFileSync(OUT, encodePNG(S, S, buf));
console.log(`icon written: ${OUT} (${(fs.statSync(OUT).size / 1024).toFixed(1)} KB)`);