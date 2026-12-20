// 可复用的图片缩放 / 平移引擎（剪贴板灯箱 + 置顶图片窗共用）
//
// 设计要点：
// - zoom 语义等同于浏览器图片查看器的百分比：1 = 图片 1 像素对应 1 CSS 像素，适应窗口时 fit = min(舞台/图片, 1)
// - 平移范围始终被约束在舞台内：图片小于舞台的轴自动居中，大于舞台的轴最多拖到边缘，不会把图拖丢
// - 滚轮 / 按钮 / 双指捏合都以同一焦点（指针或双指中点）为锚点缩放，指针下的像素保持不动
// - 缩放走 rAF 指数平滑（跟手但不生硬）；拖动平移 1:1 直出，松手有轻惯性
// - 尺寸变化（窗口缩放、切换图片）自动重算 fit；处于「适应」状态时跟随窗口重新适应

import { computed, nextTick, onBeforeUnmount, reactive, watch, type Ref } from "vue";

export interface NaturalSize {
  w: number;
  h: number;
}

export interface ImageViewerOptions {
  minZoom?: number;
  maxZoom?: number;
  /** 平滑时间常数（ms），越小越跟手 */
  smoothing?: number;
}

const prefersReduced = () =>
  typeof window !== "undefined" &&
  typeof window.matchMedia === "function" &&
  window.matchMedia("(prefers-reduced-motion: reduce)").matches;

export function useImageViewer(
  stageRef: Ref<HTMLElement | null>,
  sizeRef: Ref<NaturalSize | null>,
  options: ImageViewerOptions = {},
) {
  const view = reactive({
    zoom: 1,
    x: 0,
    y: 0,
    fit: 1,
    ready: false,
    dragging: false,
  });

  const MIN_ZOOM = options.minZoom ?? 0.05;
  const MAX_ZOOM = options.maxZoom ?? 16;
  const TAU = options.smoothing ?? 42;

  const target = { zoom: 1, x: 0, y: 0 };
  const cur = { zoom: 1, x: 0, y: 0 };

  let raf = 0;
  let lastTs = 0;
  let fitted = true;
  let inertia: { vx: number; vy: number } | null = null;
  let ro: ResizeObserver | null = null;

  const pointers = new Map<number, { x: number; y: number }>();
  let dragBase: { x: number; y: number; tx: number; ty: number } | null = null;
  let pinch: { dist: number; zoom: number; ux: number; uy: number } | null = null;
  let lastPos = { x: 0, y: 0, t: 0 };
  let vel = { vx: 0, vy: 0 };
  let moved = false;

  const canPan = computed(() => {
    const s = sizeRef.value;
    const el = stageRef.value;
    if (!s || !el || !view.ready) return false;
    return s.w * view.zoom > el.clientWidth + 1 || s.h * view.zoom > el.clientHeight + 1;
  });

  const isFit = computed(() => {
    const tol = Math.max(0.004, view.fit * 0.004);
    return Math.abs(view.zoom - view.fit) <= tol && Math.abs(view.x) < 1 && Math.abs(view.y) < 1;
  });

  const isActual = computed(() => Math.abs(view.zoom - 1) < 0.01);
  const zoomPct = computed(() => Math.round(view.zoom * 100));

  function stageBox() {
    const el = stageRef.value;
    if (!el) return { w: 0, h: 0 };
    return { w: el.clientWidth, h: el.clientHeight };
  }

  function stageCenter() {
    const el = stageRef.value;
    if (!el) return { cx: 0, cy: 0 };
    const r = el.getBoundingClientRect();
    return { cx: r.left + r.width / 2, cy: r.top + r.height / 2 };
  }

  function computeFit(): number {
    const s = sizeRef.value;
    const { w, h } = stageBox();
    if (!s || s.w <= 0 || s.h <= 0 || w <= 0 || h <= 0) return 1;
    return Math.min(w / s.w, h / s.h, 1);
  }

  function clampZoom(z: number): number {
    return Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, z));
  }

  function clampTarget(t: { x: number; y: number }, zoom: number) {
    const s = sizeRef.value;
    const el = stageRef.value;
    if (!s || !el) return;
    const w = el.clientWidth;
    const h = el.clientHeight;
    const iw = s.w * zoom;
    const ih = s.h * zoom;
    const mx = Math.max(0, (iw - w) / 2);
    const my = Math.max(0, (ih - h) / 2);
    t.x = iw <= w + 0.5 ? 0 : Math.max(-mx, Math.min(mx, t.x));
    t.y = ih <= h + 0.5 ? 0 : Math.max(-my, Math.min(my, t.y));
  }

  function apply() {
    view.zoom = cur.zoom;
    view.x = cur.x;
    view.y = cur.y;
  }

  function stopRaf() {
    if (raf) {
      cancelAnimationFrame(raf);
      raf = 0;
      lastTs = 0;
    }
  }

  function snapToTarget() {
    cur.zoom = target.zoom;
    cur.x = target.x;
    cur.y = target.y;
    apply();
  }

  function tick(ts: number) {
    if (!lastTs) lastTs = ts;
    const dt = Math.min(48, Math.max(1, ts - lastTs));
    lastTs = ts;

    if (inertia) {
      target.x += inertia.vx * dt;
      target.y += inertia.vy * dt;
      const decay = Math.exp(-dt / 150);
      inertia.vx *= decay;
      inertia.vy *= decay;
      clampTarget(target, target.zoom);
      if (Math.hypot(inertia.vx, inertia.vy) < 0.02) inertia = null;
    }

    if (!view.dragging) {
      const k = 1 - Math.exp(-dt / TAU);
      cur.zoom += (target.zoom - cur.zoom) * k;
      cur.x += (target.x - cur.x) * k;
      cur.y += (target.y - cur.y) * k;
    } else if (inertia) {
      cur.x = target.x;
      cur.y = target.y;
    }

    const epsZ = Math.max(0.0002, target.zoom * 0.0006);
    const settled =
      Math.abs(target.zoom - cur.zoom) <= epsZ &&
      Math.abs(target.x - cur.x) <= 0.05 &&
      Math.abs(target.y - cur.y) <= 0.05;
    if (settled) {
      cur.zoom = target.zoom;
      cur.x = target.x;
      cur.y = target.y;
    }
    apply();
    if (!settled || inertia) {
      raf = requestAnimationFrame(tick);
    } else {
      raf = 0;
      lastTs = 0;
    }
  }

  function kick() {
    if (raf) return;
    lastTs = 0;
    raf = requestAnimationFrame(tick);
  }

  function commitTarget(smooth: boolean) {
    if (!smooth || prefersReduced()) {
      stopRaf();
      snapToTarget();
    } else {
      kick();
    }
  }

  // ------------------------------ 对外动作 ------------------------------

  /** 以某个客户端坐标（指针位置）为锚点缩放到 z，指针下像素保持不动 */
  function zoomAt(z: number, clientX: number, clientY: number) {
    if (!sizeRef.value) return;
    const { cx, cy } = stageCenter();
    const qx = clientX - cx;
    const qy = clientY - cy;
    const s0 = target.zoom;
    const s1 = clampZoom(z);
    if (Math.abs(s1 - s0) < 1e-6) return;
    const ux = (qx - target.x) / s0;
    const uy = (qy - target.y) / s0;
    target.zoom = s1;
    target.x = qx - ux * s1;
    target.y = qy - uy * s1;
    fitted = false;
    inertia = null;
    clampTarget(target, target.zoom);
    if (prefersReduced()) {
      stopRaf();
      snapToTarget();
    } else {
      kick();
    }
  }

  /** 以舞台中心为锚点缩放 */
  function setZoom(z: number) {
    const { cx, cy } = stageCenter();
    zoomAt(z, cx, cy);
  }

  function zoomBy(factor: number) {
    setZoom(target.zoom * factor);
  }

  function fitToStage(smooth = true) {
    if (!sizeRef.value) return;
    const f = computeFit();
    target.zoom = f;
    target.x = 0;
    target.y = 0;
    fitted = true;
    inertia = null;
    view.fit = f;
    commitTarget(smooth);
  }

  function actualSize() {
    if (!sizeRef.value) return;
    if (Math.abs(target.zoom - 1) < 0.001) return;
    setZoom(1);
  }

  /** 双击：在「适应窗口」与「1:1 实际像素」之间切换；小图（fit = 1）则切到 2× 放大 */
  function toggleFitActual() {
    const atFit =
      Math.abs(target.zoom - computeFit()) <= Math.max(0.004, computeFit() * 0.004) &&
      Math.abs(target.x) < 1 &&
      Math.abs(target.y) < 1;
    if (atFit) {
      if (computeFit() < 0.985) setZoom(1);
      else setZoom(2);
    } else {
      fitToStage();
    }
  }

  // ------------------------------ 指针 / 滚轮 ------------------------------

  function onWheel(e: WheelEvent) {
    if (!sizeRef.value || !view.ready) return;
    const unit = e.deltaMode === 1 ? 16 : e.deltaMode === 2 ? 400 : 1;
    const delta = Math.max(-240, Math.min(240, e.deltaY * unit));
    const factor = Math.exp(-delta * 0.0016);
    zoomAt(target.zoom * factor, e.clientX, e.clientY);
  }

  function onPointerDown(e: PointerEvent) {
    if (!sizeRef.value || !view.ready) return;
    if (e.pointerType === "mouse" && e.button !== 0) return;
    const el = stageRef.value;
    if (!el) return;
    e.preventDefault();
    try {
      el.setPointerCapture(e.pointerId);
    } catch {
      /* ignore */
    }
    pointers.set(e.pointerId, { x: e.clientX, y: e.clientY });
    inertia = null;
    stopRaf();
    snapToTarget();
    if (pointers.size === 1) {
      dragBase = { x: e.clientX, y: e.clientY, tx: target.x, ty: target.y };
      pinch = null;
      moved = false;
      vel = { vx: 0, vy: 0 };
      lastPos = { x: e.clientX, y: e.clientY, t: performance.now() };
    } else if (pointers.size === 2) {
      dragBase = null;
      const [a, b] = [...pointers.values()];
      const dx = a.x - b.x;
      const dy = a.y - b.y;
      const midX = (a.x + b.x) / 2;
      const midY = (a.y + b.y) / 2;
      const { cx, cy } = stageCenter();
      const qx = midX - cx;
      const qy = midY - cy;
      pinch = {
        dist: Math.max(1, Math.hypot(dx, dy)),
        zoom: target.zoom,
        ux: (qx - target.x) / target.zoom,
        uy: (qy - target.y) / target.zoom,
      };
    }
    view.dragging = true;
  }

  function onPointerMove(e: PointerEvent) {
    if (!pointers.has(e.pointerId) || !sizeRef.value) return;
    pointers.set(e.pointerId, { x: e.clientX, y: e.clientY });

    if (pointers.size >= 2) {
      const [a, b] = [...pointers.values()];
      if (pinch) {
        const dx = a.x - b.x;
        const dy = a.y - b.y;
        const dist = Math.max(1, Math.hypot(dx, dy));
        const midX = (a.x + b.x) / 2;
        const midY = (a.y + b.y) / 2;
        const { cx, cy } = stageCenter();
        const qx = midX - cx;
        const qy = midY - cy;
        const nz = clampZoom(pinch.zoom * (dist / pinch.dist));
        target.zoom = nz;
        target.x = qx - pinch.ux * nz;
        target.y = qy - pinch.uy * nz;
        fitted = false;
        clampTarget(target, nz);
        cur.zoom = target.zoom;
        cur.x = target.x;
        cur.y = target.y;
        apply();
      }
      return;
    }

    if (!dragBase) return;
    const dx = e.clientX - dragBase.x;
    const dy = e.clientY - dragBase.y;
    if (!moved && Math.hypot(dx, dy) > 2) moved = true;
    target.x = dragBase.tx + dx;
    target.y = dragBase.ty + dy;
    clampTarget(target, target.zoom);
    cur.zoom = target.zoom;
    cur.x = target.x;
    cur.y = target.y;
    apply();

    const now = performance.now();
    const dt = now - lastPos.t;
    if (dt > 0) {
      const vx = (e.clientX - lastPos.x) / dt;
      const vy = (e.clientY - lastPos.y) / dt;
      vel.vx = vel.vx * 0.65 + vx * 0.35;
      vel.vy = vel.vy * 0.65 + vy * 0.35;
      lastPos = { x: e.clientX, y: e.clientY, t: now };
    }
  }

  function releasePointer(e: PointerEvent) {
    try {
      stageRef.value?.releasePointerCapture(e.pointerId);
    } catch {
      /* ignore */
    }
  }

  function onPointerUp(e: PointerEvent) {
    if (!pointers.has(e.pointerId)) return;
    pointers.delete(e.pointerId);
    releasePointer(e);

    if (pointers.size === 1) {
      const p = [...pointers.values()][0];
      dragBase = { x: p.x, y: p.y, tx: target.x, ty: target.y };
      pinch = null;
      moved = false;
      vel = { vx: 0, vy: 0 };
      lastPos = { x: p.x, y: p.y, t: performance.now() };
      return;
    }
    if (pointers.size > 1) return;

    view.dragging = false;
    dragBase = null;
    pinch = null;
    if (moved && canPan.value && (Math.abs(vel.vx) > 0.08 || Math.abs(vel.vy) > 0.08)) {
      inertia = { vx: vel.vx, vy: vel.vy };
      kick();
    } else {
      inertia = null;
    }
  }

  function onPointerCancel(e: PointerEvent) {
    if (!pointers.has(e.pointerId)) return;
    pointers.delete(e.pointerId);
    releasePointer(e);
    if (pointers.size === 0) {
      view.dragging = false;
      dragBase = null;
      pinch = null;
      inertia = null;
    } else if (pointers.size === 1) {
      const p = [...pointers.values()][0];
      dragBase = { x: p.x, y: p.y, tx: target.x, ty: target.y };
      pinch = null;
    }
  }

  // ------------------------------ 尺寸 / 生命周期 ------------------------------

  function handleResize() {
    if (!sizeRef.value || !stageRef.value) return;
    const f = computeFit();
    view.fit = f;
    if (fitted) {
      target.zoom = f;
      target.x = 0;
      target.y = 0;
      stopRaf();
      snapToTarget();
    } else {
      clampTarget(target, target.zoom);
      kick();
    }
    view.ready = stageRef.value.clientWidth > 0 && stageRef.value.clientHeight > 0;
  }

  function resetForNewImage() {
    fitted = true;
    inertia = null;
    pointers.clear();
    dragBase = null;
    pinch = null;
    view.dragging = false;
    stopRaf();
    fitToStage(false);
    view.ready = !!stageRef.value && stageBox().w > 0 && stageBox().h > 0;
  }

  watch(
    sizeRef,
    (s) => {
      if (!s) return;
      nextTick(() => {
        resetForNewImage();
        handleResize();
      });
    },
    { immediate: true },
  );

  watch(
    stageRef,
    (el, prev) => {
      if (prev && ro) ro.unobserve(prev);
      if (el) {
        if (!ro) ro = new ResizeObserver(() => handleResize());
        ro.observe(el);
        handleResize();
      }
    },
    { flush: "post" },
  );

  onBeforeUnmount(() => {
    stopRaf();
    ro?.disconnect();
    ro = null;
    pointers.clear();
  });

  return {
    view,
    canPan,
    isFit,
    isActual,
    zoomPct,
    fitToStage,
    actualSize,
    toggleFitActual,
    zoomBy,
    setZoom,
    zoomAt,
    onWheel,
    onPointerDown,
    onPointerMove,
    onPointerUp,
    onPointerCancel,
    handleResize,
  };
}