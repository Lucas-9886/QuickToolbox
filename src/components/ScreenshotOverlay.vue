<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref } from "vue";
import Icon from "@/components/Icon.vue";
import type { IconName } from "@/components/icons";
import { api, errText } from "@/core/api";
import type { ShotOverlayInfo } from "@/core/types";

const props = defineProps<{ index: number }>();

type Tool = "select" | "rect" | "ellipse" | "arrow" | "pen" | "highlight" | "mosaic" | "text" | "step";

interface Rect {
  x: number;
  y: number;
  w: number;
  h: number;
}
interface LocalWin {
  x: number;
  y: number;
  width: number;
  height: number;
  title: string;
}
interface BaseAnn {
  color: string;
}
interface ShapeAnn extends BaseAnn {
  type: "rect" | "ellipse" | "mosaic";
  x: number;
  y: number;
  w: number;
  h: number;
  stroke: number;
  block: number;
}
interface ArrowAnn extends BaseAnn {
  type: "arrow";
  x1: number;
  y1: number;
  x2: number;
  y2: number;
  stroke: number;
}
interface PathAnn extends BaseAnn {
  type: "pen" | "highlight";
  points: { x: number; y: number }[];
  stroke: number;
}
interface TextAnn extends BaseAnn {
  type: "text";
  x: number;
  y: number;
  text: string;
  font: number;
}
interface StepAnn extends BaseAnn {
  type: "step";
  x: number;
  y: number;
  n: number;
  r: number;
}
type Ann = ShapeAnn | ArrowAnn | PathAnn | TextAnn | StepAnn;

interface ToolMeta {
  id: Tool;
  icon: IconName;
  label: string;
  key: string;
}

const TOOLS: ToolMeta[] = [
  { id: "select", icon: "select", label: "选择 / 调整选区", key: "V" },
  { id: "rect", icon: "rect", label: "矩形", key: "R" },
  { id: "ellipse", icon: "ellipse", label: "椭圆", key: "E" },
  { id: "arrow", icon: "arrow", label: "箭头", key: "A" },
  { id: "pen", icon: "pen", label: "画笔", key: "P" },
  { id: "highlight", icon: "highlight", label: "荧光笔", key: "H" },
  { id: "mosaic", icon: "mosaic", label: "马赛克", key: "M" },
  { id: "text", icon: "text", label: "文字", key: "T" },
  { id: "step", icon: "number", label: "序号", key: "N" },
];
const PRESET_COLORS = ["#ff5d6c", "#ff9f43", "#ffd166", "#3ddc97", "#3fb8ff", "#7c8cff", "#b68cff", "#ffffff"];

const info = ref<ShotOverlayInfo | null>(null);
const localWindows = ref<LocalWin[]>([]);
const baseCanvas = ref<HTMLCanvasElement | null>(null);
const overlayCanvas = ref<HTMLCanvasElement | null>(null);
const eventLayer = ref<HTMLElement | null>(null);
const magCanvas = ref<HTMLCanvasElement | null>(null);
const textInputEl = ref<HTMLInputElement | null>(null);
const toolbarEl = ref<HTMLElement | null>(null);

const sel = ref<Rect | null>(null);
const hoverWin = ref<LocalWin | null>(null);
const annotations = ref<Ann[]>([]);
const redoStack = ref<Ann[]>([]);
const activeTool = ref<Tool>("select");
const color = ref(PRESET_COLORS[0]);
const widthLevel = ref(1);
const paletteOpen = ref(false);
const interacting = ref(false);
const busy = ref(false);
const ready = ref(false);
const toastMsg = ref("");
const cursorCss = ref("crosshair");
const toolbarPos = ref({ left: 0, top: 0 });
const magInfo = ref<{ left: number; top: number; hex: string; x: number; y: number } | null>(null);
const hoverTagStyle = ref({ left: 0, top: 0 });
const sizeTagStyle = ref({ left: 0, top: 0 });
const textEditor = ref<{ x: number; y: number; value: string; font: number; color: string; left: number; top: number; width: number } | null>(null);

let baseCtx: CanvasRenderingContext2D | null = null;
let ovCtx: CanvasRenderingContext2D | null = null;
let draft: Ann | null = null;
let gesture: "new" | "move" | "resize" | "draw" | null = null;
let startPt = { x: 0, y: 0 };
let sel0: Rect | null = null;
let handleIdx = -1;
let mosaicCanvas: HTMLCanvasElement | null = null;
let magCtx: CanvasRenderingContext2D | null = null;
let pendingText: CanvasPoint | null = null;
let toastTimer: ReturnType<typeof setTimeout> | undefined;
let resizeObs: ResizeObserver | null = null;
let redrawRaf = 0;
let moveRaf = 0;
let pendingMove: PointerEvent | null = null;
let viewRect: { left: number; top: number; width: number; height: number } | null = null;
const drafting = ref(false);

const canvasW = computed(() => info.value?.width ?? 1);
const canvasH = computed(() => info.value?.height ?? 1);
// 选区 / 悬停窗 / 标注画布的 CSS 坐标（物理像素 ÷ 显示器缩放比）
const cssK = computed(() => 1 / Math.max(0.01, info.value?.scale || 1));
const showAnno = computed(() => !!sel.value && (annotations.value.length > 0 || drafting.value));
const showHandles = computed(
  () => !!sel.value && ready.value && annotations.value.length === 0 && activeTool.value === "select" && !interacting.value,
);
const selCss = computed(() => {
  const s = sel.value;
  if (!s) return null;
  const k = cssK.value;
  const x = s.x * k;
  const y = s.y * k;
  const w = Math.max(1, s.w) * k;
  const h = Math.max(1, s.h) * k;
  return {
    box: { left: `${x}px`, top: `${y}px`, width: `${w}px`, height: `${h}px` },
    top: { left: "0px", top: "0px", width: "100%", height: `${Math.max(0, y)}px` },
    bottom: { left: "0px", top: `${y + h}px`, right: "0px", bottom: "0px" },
    left: { left: "0px", top: `${y}px`, width: `${Math.max(0, x)}px`, height: `${h}px` },
    right: { left: `${x + w}px`, right: "0px", top: `${y}px`, height: `${h}px` },
  };
});
const hoverWinStyle = computed(() => {
  const w = hoverWin.value;
  if (!w) return null;
  const k = cssK.value;
  return {
    left: `${w.x * k}px`,
    top: `${w.y * k}px`,
    width: `${Math.max(1, w.width) * k}px`,
    height: `${Math.max(1, w.height) * k}px`,
  };
});
const annoStyle = computed(() => {
  const s = sel.value;
  if (!s) return { display: "none" };
  const k = cssK.value;
  return {
    left: `${s.x * k}px`,
    top: `${s.y * k}px`,
    width: `${Math.max(1, s.w) * k}px`,
    height: `${Math.max(1, s.h) * k}px`,
  };
});
const HANDLE_POSITIONS = [
  { left: "0%", top: "0%" },
  { left: "50%", top: "0%" },
  { left: "100%", top: "0%" },
  { left: "100%", top: "50%" },
  { left: "100%", top: "100%" },
  { left: "50%", top: "100%" },
  { left: "0%", top: "100%" },
  { left: "0%", top: "50%" },
];

function refreshViewRect() {
  const el = eventLayer.value;
  const r = el?.getBoundingClientRect();
  viewRect = r ? { left: r.left, top: r.top, width: r.width, height: r.height } : null;
  return viewRect;
}
function currentRect() {
  return viewRect ?? refreshViewRect();
}
function unit(): number {
  const inf = info.value;
  const r = currentRect();
  if (!inf || !r || r.width <= 0) return 1;
  return inf.width / r.width;
}
function cssScaleX(): number {
  const inf = info.value;
  const r = currentRect();
  if (!inf || !r || inf.width <= 0) return 1;
  return r.width / inf.width;
}
function cssScaleY(): number {
  const inf = info.value;
  const r = currentRect();
  if (!inf || !r || inf.height <= 0) return 1;
  return r.height / inf.height;
}
const clamp = (v: number, lo: number, hi: number) => Math.min(Math.max(v, lo), Math.max(lo, hi));

function showToast(msg: string, ms = 2600) {
  toastMsg.value = msg;
  if (toastTimer) clearTimeout(toastTimer);
  toastTimer = setTimeout(() => (toastMsg.value = ""), ms);
}

function strokeBase(): number {
  return ([2, 4, 6][widthLevel.value] ?? 4) * unit();
}
function textFont(): number {
  return ([16, 20, 26][widthLevel.value] ?? 20) * unit();
}
function stepRadius(): number {
  return ([12, 15, 18][widthLevel.value] ?? 15) * unit();
}
function mosaicBlock(): number {
  return ([7, 11, 15][widthLevel.value] ?? 11) * unit();
}

// ---------------------------------------------------------------------------
// 绘制
// ---------------------------------------------------------------------------

function drawMosaic(ctx: CanvasRenderingContext2D, x: number, y: number, w: number, h: number, block: number) {
  const base = baseCanvas.value;
  if (!base || w <= 0 || h <= 0) return;
  const rx = Math.round(x);
  const ry = Math.round(y);
  const rw = Math.max(1, Math.round(w));
  const rh = Math.max(1, Math.round(h));
  const bx = Math.max(2, Math.round(block));
  const tw = Math.max(1, Math.ceil(rw / bx));
  const th = Math.max(1, Math.ceil(rh / bx));
  const tmp = mosaicCanvas ?? (mosaicCanvas = document.createElement("canvas"));
  tmp.width = tw;
  tmp.height = th;
  const tctx = tmp.getContext("2d");
  if (!tctx) return;
  tctx.imageSmoothingEnabled = true;
  tctx.drawImage(base, rx, ry, rw, rh, 0, 0, tw, th);
  const prev = ctx.imageSmoothingEnabled;
  ctx.save();
  ctx.imageSmoothingEnabled = false;
  ctx.drawImage(tmp, rx, ry, rw, rh);
  ctx.restore();
  ctx.imageSmoothingEnabled = prev;
}

function drawPath(ctx: CanvasRenderingContext2D, pts: { x: number; y: number }[]) {
  if (!pts.length) return;
  if (pts.length === 1) {
    const p = pts[0];
    ctx.beginPath();
    ctx.arc(p.x, p.y, ctx.lineWidth / 2, 0, Math.PI * 2);
    ctx.fillStyle = ctx.strokeStyle as string;
    ctx.fill();
    return;
  }
  ctx.beginPath();
  ctx.moveTo(pts[0].x, pts[0].y);
  for (let i = 1; i < pts.length - 1; i++) {
    const midX = (pts[i].x + pts[i + 1].x) / 2;
    const midY = (pts[i].y + pts[i + 1].y) / 2;
    ctx.quadraticCurveTo(pts[i].x, pts[i].y, midX, midY);
  }
  const last = pts[pts.length - 1];
  ctx.lineTo(last.x, last.y);
  ctx.stroke();
}

function drawAnn(ctx: CanvasRenderingContext2D, a: Ann, u: number) {
  ctx.save();
  ctx.strokeStyle = a.color;
  ctx.fillStyle = a.color;
  ctx.lineJoin = "round";
  ctx.lineCap = "round";
  switch (a.type) {
    case "rect":
      ctx.lineWidth = a.stroke;
      ctx.strokeRect(a.x, a.y, a.w, a.h);
      break;
    case "ellipse":
      ctx.lineWidth = a.stroke;
      ctx.beginPath();
      ctx.ellipse(a.x + a.w / 2, a.y + a.h / 2, Math.abs(a.w / 2), Math.abs(a.h / 2), 0, 0, Math.PI * 2);
      ctx.stroke();
      break;
    case "mosaic":
      drawMosaic(ctx, a.x, a.y, a.w, a.h, a.block);
      break;
    case "arrow": {
      const dx = a.x2 - a.x1;
      const dy = a.y2 - a.y1;
      const len = Math.hypot(dx, dy);
      if (len < 1) break;
      const ang = Math.atan2(dy, dx);
      const head = Math.max(a.stroke * 4.4, 13 * u);
      const hx = a.x2 - Math.cos(ang) * head * 0.82;
      const hy = a.y2 - Math.sin(ang) * head * 0.82;
      ctx.lineWidth = a.stroke;
      ctx.beginPath();
      ctx.moveTo(a.x1, a.y1);
      ctx.lineTo(hx, hy);
      ctx.stroke();
      ctx.beginPath();
      ctx.moveTo(a.x2, a.y2);
      ctx.lineTo(a.x2 - Math.cos(ang - 0.46) * head, a.y2 - Math.sin(ang - 0.46) * head);
      ctx.lineTo(a.x2 - Math.cos(ang + 0.46) * head, a.y2 - Math.sin(ang + 0.46) * head);
      ctx.closePath();
      ctx.fill();
      break;
    }
    case "pen":
      ctx.lineWidth = a.stroke;
      drawPath(ctx, a.points);
      break;
    case "highlight":
      ctx.globalAlpha = 0.38;
      ctx.lineWidth = a.stroke * 4.2;
      ctx.lineCap = "round";
      ctx.shadowBlur = 0;
      drawPath(ctx, a.points);
      break;
    case "text": {
      ctx.font = `600 ${a.font}px "Segoe UI Variable Text", "Microsoft YaHei UI", "PingFang SC", sans-serif`;
      ctx.textAlign = "left";
      ctx.textBaseline = "top";
      ctx.shadowColor = "rgba(0,0,0,.55)";
      ctx.shadowBlur = 4 * u;
      const lines = a.text.split("\n");
      lines.forEach((line, i) => ctx.fillText(line, a.x, a.y + i * a.font * 1.25));
      break;
    }
    case "step": {
      ctx.lineWidth = Math.max(1.5 * u, a.r * 0.11);
      ctx.beginPath();
      ctx.arc(a.x, a.y, a.r, 0, Math.PI * 2);
      ctx.fill();
      ctx.shadowBlur = 0;
      ctx.strokeStyle = "rgba(255,255,255,.92)";
      ctx.stroke();
      ctx.fillStyle = "#ffffff";
      ctx.font = `700 ${Math.round(a.r * 1.05)}px "Segoe UI", "Microsoft YaHei UI", sans-serif`;
      ctx.textAlign = "center";
      ctx.textBaseline = "middle";
      ctx.fillText(String(a.n), a.x, a.y + a.r * 0.04);
      break;
    }
  }
  ctx.restore();
}

function handlePoints(s: Rect): [number, number][] {
  return [
    [s.x, s.y],
    [s.x + s.w / 2, s.y],
    [s.x + s.w, s.y],
    [s.x + s.w, s.y + s.h / 2],
    [s.x + s.w, s.y + s.h],
    [s.x + s.w / 2, s.y + s.h],
    [s.x, s.y + s.h],
    [s.x, s.y + s.h / 2],
  ];
}

function scheduleRedraw() {
  if (redrawRaf) return;
  redrawRaf = requestAnimationFrame(() => {
    redrawRaf = 0;
    redraw();
  });
}

/** 标注画布只覆盖当前选区，避免每次画笔/矩形都让整块 4K 透明图层重新合成 */
function syncAnnoCanvas() {
  const cv = overlayCanvas.value;
  const s = sel.value;
  if (!cv) return;
  const need = !!s && (annotations.value.length > 0 || drafting.value);
  const w = need && s ? Math.max(1, Math.round(s.w)) : 1;
  const h = need && s ? Math.max(1, Math.round(s.h)) : 1;
  if (cv.width !== w || cv.height !== h) {
    cv.width = w;
    cv.height = h;
  }
}

function redraw() {
  if (redrawRaf) {
    cancelAnimationFrame(redrawRaf);
    redrawRaf = 0;
  }
  const cv = overlayCanvas.value;
  if (!cv || !ovCtx) return;
  syncAnnoCanvas();
  const s = sel.value;
  if (!s) return;
  const W = cv.width;
  const H = cv.height;
  const ctx = ovCtx;
  ctx.setTransform(1, 0, 0, 1, 0, 0);
  ctx.clearRect(0, 0, W, H);
  if (!annotations.value.length && !draft) return;
  refreshViewRect();
  const u = unit();
  // 画布坐标原点 = 选区左上角；标注仍使用整屏物理像素坐标，画布边界天然完成裁剪
  ctx.save();
  ctx.translate(-s.x, -s.y);
  for (const a of annotations.value) drawAnn(ctx, a, u);
  if (draft) drawAnn(ctx, draft, u);
  ctx.restore();
}

// ---------------------------------------------------------------------------
// 坐标 / 命中测试
// ---------------------------------------------------------------------------

interface CanvasPoint {
  x: number;
  y: number;
  localX: number;
  localY: number;
}
function canvasPoint(e: PointerEvent): CanvasPoint {
  const r = currentRect();
  const localX = e.clientX - (r?.left ?? 0);
  const localY = e.clientY - (r?.top ?? 0);
  return {
    x: (localX * canvasW.value) / Math.max(1, r?.width ?? 1),
    y: (localY * canvasH.value) / Math.max(1, r?.height ?? 1),
    localX,
    localY,
  };
}

function insideRect(p: { x: number; y: number }, s: Rect): boolean {
  return p.x >= s.x && p.x <= s.x + s.w && p.y >= s.y && p.y <= s.y + s.h;
}

function findWindowAt(x: number, y: number): LocalWin | null {
  for (const w of localWindows.value) {
    if (x >= w.x && x < w.x + w.width && y >= w.y && y < w.y + w.height) {
      return w;
    }
  }
  return null;
}

function hitHandle(p: { x: number; y: number }, s: Rect): number {
  const u = unit();
  const tol = 9 * u;
  const pts = handlePoints(s);
  for (let i = 0; i < pts.length; i++) {
    const dx = Math.abs(p.x - pts[i][0]);
    const dy = Math.abs(p.y - pts[i][1]);
    if (dx <= tol && dy <= tol) return i;
  }
  return -1;
}
function handleCursor(i: number): string {
  if (i === 0 || i === 4) return "nwse-resize";
  if (i === 2 || i === 6) return "nesw-resize";
  if (i === 1 || i === 5) return "ns-resize";
  return "ew-resize";
}

function clampToSel(p: { x: number; y: number }): { x: number; y: number } {
  const s = sel.value;
  if (!s) return p;
  return { x: clamp(p.x, s.x, s.x + s.w), y: clamp(p.y, s.y, s.y + s.h) };
}

// ---------------------------------------------------------------------------
// 放大镜 / 取色
// ---------------------------------------------------------------------------

function updateMagnifier(p: CanvasPoint) {
  if (activeTool.value !== "select" || textEditor.value || busy.value) {
    magInfo.value = null;
    return;
  }
  const mc = magCanvas.value;
  const base = baseCanvas.value;
  if (!mc || !base || !baseCtx) return;
  const mctx = magCtx ?? (magCtx = mc.getContext("2d"));
  if (!mctx) return;
  const size = mc.width;
  const sample = 15;
  const cell = size / sample;
  const px = Math.floor(p.x);
  const py = Math.floor(p.y);
  if (px < 0 || py < 0 || px >= canvasW.value || py >= canvasH.value) {
    magInfo.value = null;
    return;
  }
  const half = 7;
  // 一次 drawImage 用最近邻放大 15×15 采样区，替代原先 225 次 fillRect 逐像素绘制
  mctx.imageSmoothingEnabled = false;
  mctx.fillStyle = "#0b0f1c";
  mctx.fillRect(0, 0, size, size);
  mctx.drawImage(base, px - half, py - half, sample, sample, 0, 0, size, size);
  let hex = "#------";
  try {
    const c = baseCtx.getImageData(px, py, 1, 1).data;
    hex =
      "#" +
      [c[0], c[1], c[2]]
        .map((v) => v.toString(16).padStart(2, "0"))
        .join("")
        .toUpperCase();
  } catch {
    /* 画布被跨域污染等异常保留占位色值 */
  }
  // 十字准星 + 中心像素描边
  mctx.save();
  mctx.strokeStyle = "rgba(255,255,255,.55)";
  mctx.lineWidth = 1;
  mctx.beginPath();
  mctx.moveTo(half * cell + cell / 2, 0);
  mctx.lineTo(half * cell + cell / 2, size);
  mctx.moveTo(0, half * cell + cell / 2);
  mctx.lineTo(size, half * cell + cell / 2);
  mctx.stroke();
  mctx.strokeStyle = "rgba(0,0,0,.85)";
  mctx.lineWidth = 2;
  mctx.strokeRect(half * cell + 1, half * cell + 1, cell - 2, cell - 2);
  mctx.strokeStyle = "rgba(255,255,255,.95)";
  mctx.lineWidth = 1;
  mctx.strokeRect(half * cell, half * cell, cell, cell);
  mctx.restore();
  const vw = window.innerWidth;
  const vh = window.innerHeight;
  const boxW = 112;
  const boxH = 138;
  let left = p.localX + 20;
  let top = p.localY + 20;
  if (left + boxW > vw - 8) left = p.localX - boxW - 16;
  if (top + boxH > vh - 8) top = p.localY - boxH - 16;
  magInfo.value = {
    left: clamp(left, 8, vw - boxW - 8),
    top: clamp(top, 8, vh - boxH - 8),
    hex,
    x: px,
    y: py,
  };
}

// ---------------------------------------------------------------------------
// 标注创建 / 文字输入
// ---------------------------------------------------------------------------

function nextStepNo(): number {
  let max = 0;
  for (const a of annotations.value) if (a.type === "step" && a.n > max) max = a.n;
  return max + 1;
}

function createDraft(tool: Tool, p: { x: number; y: number }): Ann | null {
  const st = strokeBase();
  const c = color.value;
  switch (tool) {
    case "rect":
    case "ellipse":
    case "mosaic":
      return { type: tool, x: p.x, y: p.y, w: 0, h: 0, color: c, stroke: st, block: mosaicBlock() };
    case "arrow":
      return { type: "arrow", x1: p.x, y1: p.y, x2: p.x, y2: p.y, color: c, stroke: st };
    case "pen":
    case "highlight":
      return { type: tool, points: [{ x: p.x, y: p.y }], color: c, stroke: st };
    default:
      return null;
  }
}

function openTextEditor(p: { x: number; y: number }) {
  const s = sel.value;
  if (!s) return;
  const font = textFont();
  const u = unit();
  const x = clamp(p.x, s.x + 2 * u, s.x + s.w - 40 * u);
  const y = clamp(p.y, s.y + 2 * u, s.y + s.h - font * 1.3);
  const sx = cssScaleX();
  const sy = cssScaleY();
  textEditor.value = {
    x,
    y,
    value: "",
    font,
    color: color.value,
    left: x * sx,
    top: y * sy,
    width: clamp(s.x + s.w - x, 120 * u, 520 * u) * sx,
  };
  nextTick(() => {
    textInputEl.value?.focus();
    // 点击事件收尾后浏览器可能把焦点拉回画布，延迟再兜底一次
    window.setTimeout(() => {
      if (textEditor.value) textInputEl.value?.focus();
    }, 80);
  });
}

function commitText() {
  const ed = textEditor.value;
  if (!ed) return;
  const text = ed.value.trim();
  textEditor.value = null;
  if (text) {
    annotations.value.push({ type: "text", x: ed.x, y: ed.y, text, font: ed.font, color: ed.color });
    redoStack.value = [];
    redraw();
  }
}
function cancelText() {
  textEditor.value = null;
  redraw();
}

function onTextKey(e: KeyboardEvent) {
  e.stopPropagation();
  if (e.key === "Enter" && !e.shiftKey) {
    e.preventDefault();
    commitText();
  } else if (e.key === "Escape") {
    e.preventDefault();
    cancelText();
  }
}

// ---------------------------------------------------------------------------
// 指针事件
// ---------------------------------------------------------------------------

function updateHoverFromPointer(p: { x: number; y: number }) {
  if (sel.value || gesture) return;
  const win = findWindowAt(p.x, p.y);
  const changed =
    (win && !hoverWin.value) ||
    (!win && hoverWin.value) ||
    (win && hoverWin.value && (win.x !== hoverWin.value.x || win.y !== hoverWin.value.y || win.width !== hoverWin.value.width || win.title !== hoverWin.value.title));
  if (changed) {
    hoverWin.value = win;
    if (win) {
      const sx = cssScaleX();
      const sy = cssScaleY();
      const vw = window.innerWidth;
      const wpx = win.width * sx;
      const left = clamp(win.x * sx, 8, Math.max(8, vw - Math.min(wpx, 320) - 8));
      let top = win.y * sy - 34;
      if (top < 8) top = win.y * sy + 8;
      hoverTagStyle.value = { left, top };
    }
  }
}

function onPointerDown(e: PointerEvent) {
  if (e.button !== 0 || busy.value || !ready.value) return;
  refreshViewRect();
  if (pendingMove) cancelPendingMove();
  if (textEditor.value) commitText();
  if (paletteOpen.value) paletteOpen.value = false;
  const p = canvasPoint(e);
  const captureEl = eventLayer.value;
  try {
    captureEl?.setPointerCapture(e.pointerId);
  } catch {
    /* ignore */
  }
  const s = sel.value;
  pendingText = null;
  if (s && activeTool.value === "select" && annotations.value.length === 0) {
    const hi = hitHandle(p, s);
    if (hi >= 0) {
      gesture = "resize";
      handleIdx = hi;
      sel0 = { ...s };
      startPt = { x: p.x, y: p.y };
      interacting.value = true;
      magInfo.value = null;
      cursorCss.value = handleCursor(hi);
      return;
    }
    if (insideRect(p, s)) {
      gesture = "move";
      sel0 = { ...s };
      startPt = { x: p.x, y: p.y };
      interacting.value = true;
      magInfo.value = null;
      cursorCss.value = "grabbing";
      return;
    }
  }
  if (s && activeTool.value !== "select") {
    if (!insideRect(p, s)) return;
    if (activeTool.value === "text") {
      // 不在 pointerdown 里打开输入框：等本次点击的焦点切换彻底结束后，在 pointerup 里再创建并聚焦
      e.preventDefault();
      pendingText = p;
      return;
    }
    if (activeTool.value === "step") {
      annotations.value.push({
        type: "step",
        x: p.x,
        y: p.y,
        n: nextStepNo(),
        r: stepRadius(),
        color: color.value,
      });
      redoStack.value = [];
      redraw();
      updateToolbarPos();
      return;
    }
    const cp = clampToSel(p);
    const d = createDraft(activeTool.value, cp);
    if (!d) return;
    draft = d;
    drafting.value = true;
    gesture = "draw";
    startPt = cp;
    interacting.value = true;
    magInfo.value = null;
    redraw();
    return;
  }
  // 开始新框选
  gesture = "new";
  startPt = { x: clamp(p.x, 0, canvasW.value), y: clamp(p.y, 0, canvasH.value) };
  sel.value = null;
  sel0 = null;
  annotations.value = [];
  redoStack.value = [];
  draft = null;
  drafting.value = false;
  activeTool.value = "select";
  hoverWin.value = null;
  interacting.value = true;
  magInfo.value = null;
  syncAnnoCanvas();
}

function cancelPendingMove() {
  if (moveRaf) {
    cancelAnimationFrame(moveRaf);
    moveRaf = 0;
  }
  pendingMove = null;
}

// 高频指针事件按帧合并：每帧最多处理一次命中测试 / 放大镜 / 画布重绘
function onPointerMove(e: PointerEvent) {
  if (!ready.value) return;
  pendingMove = e;
  if (moveRaf) return;
  moveRaf = requestAnimationFrame(() => {
    moveRaf = 0;
    const ev = pendingMove;
    pendingMove = null;
    if (ev) processPointerMove(ev);
  });
}

function processPointerMove(e: PointerEvent) {
  if (!ready.value) return;
  const p = canvasPoint(e);
  if (!gesture) {
    updateMagnifier(p);
    updateHoverFromPointer(p);
    if (sel.value && activeTool.value === "select") {
      const s = sel.value;
      const hi = hitHandle(p, s);
      if (hi >= 0 && annotations.value.length === 0) cursorCss.value = handleCursor(hi);
      else if (insideRect(p, s)) cursorCss.value = annotations.value.length === 0 ? "move" : "default";
      else cursorCss.value = "crosshair";
    } else if (activeTool.value !== "select") {
      cursorCss.value = sel.value && insideRect(p, sel.value) ? "crosshair" : "crosshair";
    } else {
      cursorCss.value = "crosshair";
    }
    return;
  }
  const s = sel.value;
  if (gesture === "new") {
    const x2 = clamp(p.x, 0, canvasW.value);
    const y2 = clamp(p.y, 0, canvasH.value);
    const r: Rect = {
      x: Math.min(startPt.x, x2),
      y: Math.min(startPt.y, y2),
      w: Math.abs(x2 - startPt.x),
      h: Math.abs(y2 - startPt.y),
    };
    sel.value = r;
    cursorCss.value = "crosshair";
    updateSizeTag();
    updateMagnifier(p);
    return;
  }
  if (gesture === "move" && s && sel0) {
    const dx = p.x - startPt.x;
    const dy = p.y - startPt.y;
    sel.value = {
      x: clamp(sel0.x + dx, 0, canvasW.value - sel0.w),
      y: clamp(sel0.y + dy, 0, canvasH.value - sel0.h),
      w: sel0.w,
      h: sel0.h,
    };
    updateSizeTag();
    return;
  }
  if (gesture === "resize" && sel0) {
    const min = 12 * unit();
    let l = sel0.x;
    let t = sel0.y;
    let r = sel0.x + sel0.w;
    let b = sel0.y + sel0.h;
    if ([0, 6, 7].includes(handleIdx)) l = clamp(p.x, 0, r - min);
    if ([2, 3, 4].includes(handleIdx)) r = clamp(p.x, l + min, canvasW.value);
    if ([0, 1, 2].includes(handleIdx)) t = clamp(p.y, 0, b - min);
    if ([4, 5, 6].includes(handleIdx)) b = clamp(p.y, t + min, canvasH.value);
    sel.value = { x: l, y: t, w: r - l, h: b - t };
    updateSizeTag();
    return;
  }
  if (gesture === "draw" && draft && s) {
    const cp = clampToSel(p);
    if (draft.type === "rect" || draft.type === "ellipse" || draft.type === "mosaic") {
      draft.x = Math.min(startPt.x, cp.x);
      draft.y = Math.min(startPt.y, cp.y);
      draft.w = Math.abs(cp.x - startPt.x);
      draft.h = Math.abs(cp.y - startPt.y);
    } else if (draft.type === "arrow") {
      draft.x2 = cp.x;
      draft.y2 = cp.y;
    } else if (draft.type === "pen" || draft.type === "highlight") {
      const last = draft.points[draft.points.length - 1];
      if (!last || Math.hypot(cp.x - last.x, cp.y - last.y) >= 1.4 * unit()) {
        draft.points.push({ x: cp.x, y: cp.y });
      }
    }
    scheduleRedraw();
  }
}

function finalizeSelection() {
  let s = sel.value;
  if (!s) return null;
  const min = 6 * unit();
  if (s.w < min || s.h < min) return null;
  s = {
    x: Math.round(s.x),
    y: Math.round(s.y),
    w: Math.max(1, Math.round(s.w)),
    h: Math.max(1, Math.round(s.h)),
  };
  if (s.x + s.w > canvasW.value) s.w = canvasW.value - s.x;
  if (s.y + s.h > canvasH.value) s.h = canvasH.value - s.y;
  return s;
}

function onPointerUp(e: PointerEvent) {
  if (pendingMove) {
    cancelPendingMove();
    processPointerMove(e);
  }
  if (!gesture) {
    if (pendingText) {
      const pt = pendingText;
      pendingText = null;
      openTextEditor(pt);
    }
    return;
  }
  const captureEl = eventLayer.value;
  if (captureEl) {
    try {
      captureEl.releasePointerCapture(e.pointerId);
    } catch {
      /* ignore */
    }
  }
  const p = canvasPoint(e);
  const g = gesture;
  gesture = null;
  interacting.value = false;
  if (g === "new") {
    const s = finalizeSelection();
    if (s) {
      sel.value = s;
      activeTool.value = "select";
      annotations.value = [];
      redoStack.value = [];
      hoverWin.value = null;
    } else {
      // 单击：尝试选中指针下的窗口
      const win = findWindowAt(clamp(p.x, 0, canvasW.value - 1), clamp(p.y, 0, canvasH.value - 1));
      if (win) {
        sel.value = { x: Math.round(win.x), y: Math.round(win.y), w: Math.round(win.width), h: Math.round(win.height) };
        annotations.value = [];
        redoStack.value = [];
        hoverWin.value = null;
      } else {
        sel.value = null;
      }
    }
  } else if (g === "move" || g === "resize") {
    const s = finalizeSelection();
    if (s) sel.value = s;
  } else if (g === "draw" && draft) {
    const d = draft;
    draft = null;
    const min = 6 * unit();
    let ok = false;
    if (d.type === "rect" || d.type === "ellipse" || d.type === "mosaic") {
      ok = d.w >= min && d.h >= min;
    } else if (d.type === "arrow") {
      ok = Math.hypot(d.x2 - d.x1, d.y2 - d.y1) >= 10 * unit();
    } else if (d.type === "pen" || d.type === "highlight") {
      ok = d.points.length >= 2;
    }
    if (ok) {
      annotations.value.push(d);
      redoStack.value = [];
    }
  }
  draft = null;
  drafting.value = false;
  if (sel.value) updateSizeTag();
  cursorCss.value = "crosshair";
  redraw();
  updateToolbarPos();
  updateMagnifier(p);
}

function onDoubleClick(e: MouseEvent) {
  if (busy.value) return;
  const s = sel.value;
  if (!s || activeTool.value !== "select" || textEditor.value) return;
  const r = currentRect();
  if (!r) return;
  const x = ((e.clientX - r.left) * canvasW.value) / Math.max(1, r.width);
  const y = ((e.clientY - r.top) * canvasH.value) / Math.max(1, r.height);
  if (insideRect({ x, y }, s)) void runAction("copy");
}

function onPointerLeave() {
  cancelPendingMove();
  if (!gesture) {
    magInfo.value = null;
    if (!sel.value && hoverWin.value) {
      hoverWin.value = null;
    }
  }
}

function onContextMenu(e: MouseEvent) {
  e.preventDefault();
  if (paletteOpen.value) {
    paletteOpen.value = false;
    return;
  }
  void doCancel();
}

// ---------------------------------------------------------------------------
// 工具 / 样式 / 撤销重做
// ---------------------------------------------------------------------------

function setTool(t: Tool) {
  if (textEditor.value) commitText();
  activeTool.value = t;
  paletteOpen.value = false;
  magInfo.value = null;
  if (t !== "select") hoverWin.value = null;
  redraw();
}

function onCustomColor(e: Event) {
  const v = (e.target as HTMLInputElement).value;
  if (v) color.value = v;
}

function undoAction() {
  if (!annotations.value.length) return;
  redoStack.value.push(annotations.value.pop()!);
  redraw();
  updateToolbarPos();
}
function redoAction() {
  const a = redoStack.value.pop();
  if (!a) return;
  annotations.value.push(a);
  redraw();
  updateToolbarPos();
}

// ---------------------------------------------------------------------------
// 导出 / 动作
// ---------------------------------------------------------------------------

async function exportPngBase64(): Promise<string> {
  const s = sel.value;
  const base = baseCanvas.value;
  if (!s || !base) throw new Error("请先框选截取区域");
  const x = Math.max(0, Math.round(s.x));
  const y = Math.max(0, Math.round(s.y));
  const w = Math.max(1, Math.min(base.width - x, Math.round(s.w)));
  const h = Math.max(1, Math.min(base.height - y, Math.round(s.h)));
  const c = document.createElement("canvas");
  c.width = w;
  c.height = h;
  const ctx = c.getContext("2d");
  if (!ctx) throw new Error("无法创建导出画布");
  ctx.drawImage(base, x, y, w, h, 0, 0, w, h);
  ctx.save();
  ctx.translate(-x, -y);
  const u = unit();
  for (const a of annotations.value) drawAnn(ctx, a, u);
  ctx.restore();
  const blob = await new Promise<Blob>((resolve, reject) => {
    c.toBlob((b) => (b ? resolve(b) : reject(new Error("导出截图失败"))), "image/png");
  });
  const dataUrl = await new Promise<string>((resolve, reject) => {
    const fr = new FileReader();
    fr.onload = () => resolve(String(fr.result ?? ""));
    fr.onerror = () => reject(new Error("导出截图失败"));
    fr.readAsDataURL(blob);
  });
  const idx = dataUrl.indexOf(",");
  return idx >= 0 ? dataUrl.slice(idx + 1) : dataUrl;
}

async function runAction(kind: "copy" | "pin" | "save") {
  if (busy.value) return;
  if (textEditor.value) commitText();
  if (!sel.value) {
    showToast("请先拖动框选要截取的区域");
    return;
  }
  busy.value = true;
  paletteOpen.value = false;
  try {
    const b64 = await exportPngBase64();
    const res = await api.screenshotAction(kind, b64);
    if (kind === "save" && res.canceled) {
      busy.value = false;
      return;
    }
    await api.screenshotCloseAll().catch(() => {});
  } catch (e) {
    busy.value = false;
    showToast(errText(e), 3200);
  }
}

async function doCancel() {
  if (busy.value) return;
  try {
    await api.screenshotCloseAll();
  } catch {
    /* window 可能已被关闭 */
  }
}

function onKeydown(e: KeyboardEvent) {
  if (textEditor.value) return;
  const key = e.key.toLowerCase();
  if (e.key === "Escape") {
    e.preventDefault();
    void doCancel();
    return;
  }
  if (e.ctrlKey || e.metaKey) {
    if (key === "c") {
      e.preventDefault();
      void runAction("copy");
    } else if (key === "s") {
      e.preventDefault();
      void runAction("save");
    } else if (key === "p") {
      e.preventDefault();
      void runAction("pin");
    } else if (key === "z") {
      e.preventDefault();
      if (e.shiftKey) redoAction();
      else undoAction();
    } else if (key === "y") {
      e.preventDefault();
      redoAction();
    }
    return;
  }
  if (e.altKey) return;
  if (e.key === "Enter") {
    if (sel.value) {
      e.preventDefault();
      void runAction("copy");
    }
    return;
  }
  const map: Record<string, Tool> = {
    v: "select",
    r: "rect",
    e: "ellipse",
    a: "arrow",
    p: "pen",
    h: "highlight",
    m: "mosaic",
    t: "text",
    n: "step",
  };
  const t = map[key];
  if (t) {
    e.preventDefault();
    setTool(t);
  }
}

// ---------------------------------------------------------------------------
// 浮动 UI 定位
// ---------------------------------------------------------------------------

function updateSizeTag() {
  const s = sel.value;
  if (!s) return;
  const sx = cssScaleX();
  const sy = cssScaleY();
  const top = s.y * sy - 30;
  sizeTagStyle.value = {
    left: clamp(s.x * sx, 8, Math.max(8, window.innerWidth - 140)),
    top: top < 8 ? s.y * sy + 8 : top,
  };
}

function updateToolbarPos() {
  const s = sel.value;
  if (!s) return;
  nextTick(() => {
    const el = toolbarEl.value;
    if (!el || !sel.value) return;
    const cur = sel.value;
    const sx = cssScaleX();
    const sy = cssScaleY();
    const leftPx = cur.x * sx;
    const topPx = cur.y * sy;
    const wPx = cur.w * sx;
    const hPx = cur.h * sy;
    const tw = el.offsetWidth || 620;
    const th = el.offsetHeight || 46;
    const gap = 12;
    let left = leftPx + wPx / 2 - tw / 2;
    left = clamp(left, 8, window.innerWidth - tw - 8);
    let top = topPx + hPx + gap;
    if (top + th > window.innerHeight - 8) {
      const above = topPx - gap - th;
      if (above >= 8) top = above;
      else top = clamp(topPx + hPx - th - 10, 8, window.innerHeight - th - 8);
    }
    toolbarPos.value = { left, top };
  });
}

function onWindowResize() {
  refreshViewRect();
  updateSizeTag();
  updateToolbarPos();
  scheduleRedraw();
}

// ---------------------------------------------------------------------------
// 生命周期
// ---------------------------------------------------------------------------

onMounted(async () => {
  try {
    const inf = await api.screenshotOverlayInfo(props.index);
    info.value = inf;
    const W = inf.width;
    const H = inf.height;
    localWindows.value = inf.windows
      .map((w) => ({
        x: w.x - inf.x,
        y: w.y - inf.y,
        width: w.width,
        height: w.height,
        title: w.title,
      }))
      .map((w) => {
        const x1 = Math.max(0, w.x);
        const y1 = Math.max(0, w.y);
        const x2 = Math.min(W, w.x + w.width);
        const y2 = Math.min(H, w.y + w.height);
        return { x: x1, y: y1, width: Math.max(0, x2 - x1), height: Math.max(0, y2 - y1), title: w.title };
      })
      .filter((w) => w.width >= 24 && w.height >= 24);

    await nextTick();
    const base = baseCanvas.value!;
    const ov = overlayCanvas.value!;
    base.width = W;
    base.height = H;
    ov.width = 1;
    ov.height = 1;
    baseCtx = base.getContext("2d", { willReadFrequently: true });
    ovCtx = ov.getContext("2d");
    if (!baseCtx || !ovCtx) throw new Error("无法初始化画布");
    refreshViewRect();

    const img = new Image();
    img.crossOrigin = "anonymous";
    await new Promise<void>((resolve, reject) => {
      img.onload = () => resolve();
      img.onerror = () => reject(new Error("加载截屏画面失败"));
      img.src = inf.imageUrl;
    });
    if (typeof img.decode === "function") {
      try {
        await img.decode();
      } catch {
        /* 解码失败会在下面的 drawImage / getImageData 中暴露 */
      }
    }
    baseCtx.drawImage(img, 0, 0, W, H);
    // 触发一次像素读取，尽早暴露跨域 / 画布污染问题
    baseCtx.getImageData(0, 0, 1, 1);

    ready.value = true;
    window.addEventListener("keydown", onKeydown);
    window.addEventListener("resize", onWindowResize);
    resizeObs = new ResizeObserver(() => onWindowResize());
    resizeObs.observe(eventLayer.value ?? ov);

    await api.screenshotOverlayReady(props.index);

    if (inf.mode === "full" && inf.isCursor) {
      sel.value = { x: 0, y: 0, w: W, h: H };
      updateSizeTag();
      updateToolbarPos();
    }
    redraw();
  } catch (e) {
    showToast(errText(e), 6000);
    // 即使失败也要把窗口显示出来，让用户看到错误并可关闭
    await api.screenshotOverlayReady(props.index).catch(() => {});
  }
});

onBeforeUnmount(() => {
  window.removeEventListener("keydown", onKeydown);
  window.removeEventListener("resize", onWindowResize);
  resizeObs?.disconnect();
  cancelPendingMove();
  if (redrawRaf) {
    cancelAnimationFrame(redrawRaf);
    redrawRaf = 0;
  }
  if (toastTimer) clearTimeout(toastTimer);
});
</script>

<template>
  <div class="shot-overlay" @contextmenu="onContextMenu">
    <canvas ref="baseCanvas" class="shot-canvas shot-base-canvas" />

    <!-- 悬停窗口高亮：DOM 图层，不再触发整屏画布重绘 -->
    <div v-if="!sel && hoverWin && ready" class="shot-hover-win" :style="hoverWinStyle" />

    <!-- 选区外暗化：四块独立 DOM 蒙版 -->
    <template v-if="selCss">
      <div class="shot-mask" :style="selCss.top" />
      <div class="shot-mask" :style="selCss.bottom" />
      <div class="shot-mask" :style="selCss.left" />
      <div class="shot-mask" :style="selCss.right" />
    </template>

    <!-- 标注画布仅覆盖选区本身（选区大小，而非整屏 4K） -->
    <canvas v-show="showAnno" ref="overlayCanvas" class="shot-anno-canvas" :style="annoStyle" />

    <!-- 选区边框与 8 向缩放把手：DOM 图层 -->
    <div v-if="selCss" class="shot-selection-box" :style="selCss.box">
      <template v-if="showHandles">
        <span v-for="(p, idx) in HANDLE_POSITIONS" :key="idx" class="shot-handle" :style="p" />
      </template>
    </div>

    <!-- 全屏透明事件层：承载指针交互与光标样式 -->
    <div
      ref="eventLayer"
      class="shot-event-layer"
      :style="{ cursor: cursorCss }"
      @pointerdown="onPointerDown"
      @pointermove="onPointerMove"
      @pointerup="onPointerUp"
      @pointercancel="onPointerUp"
      @pointerleave="onPointerLeave"
      @dblclick="onDoubleClick"
    />

    <!-- 初始提示 -->
    <div v-if="info && !sel && !interacting && ready" class="shot-hint">
      <span class="shot-hint-dot" />
      拖动框选区域
      <i>·</i>
      指向窗口单击可选中整个窗口
      <i>·</i>
      <kbd class="kbd sm">Esc</kbd> / 右键取消
    </div>

    <!-- 悬停窗口标题标签 -->
    <div
      v-if="!sel && hoverWin && ready"
      class="shot-float-tag shot-win-tag"
      :style="{ transform: `translate3d(${hoverTagStyle.left}px, ${hoverTagStyle.top}px, 0)` }"
    >
      <span class="shot-tag-title">{{ hoverWin.title }}</span>
      <span class="shot-tag-dim">{{ hoverWin.width }} × {{ hoverWin.height }}</span>
    </div>

    <!-- 选区尺寸标签 -->
    <div
      v-if="sel && ready"
      class="shot-float-tag shot-size-tag"
      :style="{ transform: `translate3d(${sizeTagStyle.left}px, ${sizeTagStyle.top}px, 0)` }"
    >
      {{ Math.round(sel.w) }} × {{ Math.round(sel.h) }}
    </div>

    <!-- 放大镜 + 取色（画布常驻 DOM，避免首次绘制时 ref 尚未挂载） -->
    <div
      v-show="magInfo"
      class="shot-magnifier"
      :style="magInfo ? { transform: `translate3d(${magInfo.left}px, ${magInfo.top}px, 0)` } : {}"
    >
      <canvas ref="magCanvas" width="180" height="180" class="shot-mag-canvas" />
      <div class="shot-mag-foot">
        <span class="shot-mag-swatch" :style="{ background: magInfo?.hex ?? 'transparent' }" />
        <span class="shot-mag-hex">{{ magInfo?.hex ?? "" }}</span>
        <span class="shot-mag-xy">{{ magInfo ? magInfo.x + "," + magInfo.y : "" }}</span>
      </div>
    </div>

    <!-- 文字输入框 -->
    <input
      v-if="textEditor"
      ref="textInputEl"
      v-model="textEditor.value"
      class="shot-text-input"
      :style="{
        left: textEditor.left + 'px',
        top: textEditor.top + 'px',
        width: textEditor.width + 'px',
        color: textEditor.color,
        fontSize: textEditor.font * cssScaleY() + 'px',
      }"
      spellcheck="false"
      autocomplete="off"
      placeholder="输入文字…"
      @keydown="onTextKey"
      @keyup.stop
      @blur="commitText"
      @pointerdown.stop
    />

    <!-- 标注工具栏 -->
    <div
      v-if="sel && ready && !interacting && !textEditor"
      ref="toolbarEl"
      class="shot-toolbar"
      :style="{ left: toolbarPos.left + 'px', top: toolbarPos.top + 'px' }"
      @pointerdown.stop
      @dblclick.stop
      @contextmenu.prevent.stop
    >
      <div class="shot-tools">
        <button
          v-for="t in TOOLS"
          :key="t.id"
          class="shot-tool-btn"
          :class="{ active: activeTool === t.id }"
          :title="`${t.label}（${t.key}）`"
          @mousedown.prevent
          @click="setTool(t.id)"
        >
          <Icon :name="t.icon" :size="16" />
        </button>
      </div>
      <span class="shot-sep" />
      <div class="shot-color-wrap">
        <button
          class="shot-color-btn"
          title="标注颜色"
          @mousedown.prevent
          @click="paletteOpen = !paletteOpen"
        >
          <span class="shot-color-dot" :style="{ background: color }" />
        </button>
        <div v-if="paletteOpen" class="shot-palette" @pointerdown.stop>
          <button
            v-for="c in PRESET_COLORS"
            :key="c"
            class="shot-swatch"
            :class="{ on: color.toLowerCase() === c.toLowerCase() }"
            :style="{ background: c }"
            :title="c"
            @mousedown.prevent
            @click="color = c"
          />
          <label class="shot-swatch custom" title="自定义颜色">
            <input type="color" :value="color" @input="onCustomColor" />
            <span :style="{ background: color }" />
          </label>
        </div>
      </div>
      <div class="shot-widths" title="线条 / 字号粗细">
        <button
          v-for="lv in [0, 1, 2]"
          :key="lv"
          class="shot-width-btn"
          :class="{ active: widthLevel === lv }"
          :title="`粗细 ${lv + 1}`"
          @mousedown.prevent
          @click="widthLevel = lv"
        >
          <i :class="`w${lv}`" />
        </button>
      </div>
      <span class="shot-sep" />
      <button
        class="shot-tool-btn"
        :disabled="!annotations.length"
        title="撤销（Ctrl+Z）"
        @mousedown.prevent
        @click="undoAction"
      >
        <Icon name="undo" :size="16" />
      </button>
      <button
        class="shot-tool-btn"
        :disabled="!redoStack.length"
        title="重做（Ctrl+Y）"
        @mousedown.prevent
        @click="redoAction"
      >
        <Icon name="redo" :size="16" />
      </button>
      <span class="shot-sep" />
      <button class="shot-action-btn ghost" title="取消（Esc / 右键）" @mousedown.prevent @click="doCancel">
        <Icon name="close" :size="15" />
      </button>
      <button class="shot-action-btn ghost" title="钉在桌面（Ctrl+P）" @mousedown.prevent @click="runAction('pin')">
        <Icon name="pin" :size="15" />
      </button>
      <button class="shot-action-btn ghost" title="保存为 PNG（Ctrl+S）" @mousedown.prevent @click="runAction('save')">
        <Icon name="save" :size="15" />
      </button>
      <button class="shot-action-btn primary" title="复制到剪贴板（Enter / Ctrl+C）" @mousedown.prevent @click="runAction('copy')">
        <Icon name="copy" :size="14" />
        <span>{{ busy ? "处理中…" : "复制" }}</span>
      </button>
    </div>

    <Transition name="toast">
      <div v-if="toastMsg" class="toast shot-toast">{{ toastMsg }}</div>
    </Transition>
  </div>
</template>