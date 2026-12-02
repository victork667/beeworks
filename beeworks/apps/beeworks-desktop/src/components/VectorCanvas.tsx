import { useCallback, useEffect, useRef, useState } from "react";
import type {
  BBox2,
  CamPlan,
  GuideLine,
  Point2,
  RenderEntityDto,
  SnapSettings,
  ToolKind,
} from "../types/beeworks";

interface Viewport {
  scale: number;
  offsetX: number;
  offsetY: number;
}

type HandleId =
  | "nw"
  | "n"
  | "ne"
  | "e"
  | "se"
  | "s"
  | "sw"
  | "w";

interface SnapTarget {
  point: Point2;
  kind: string;
  alignX?: number;
  alignY?: number;
}

interface ContextMenuState {
  clientX: number;
  clientY: number;
  guideId?: string;
}

interface Props {
  bedWidthMm: number;
  bedHeightMm: number;
  entities: RenderEntityDto[];
  selectedIds: number[];
  activeTool: ToolKind;
  camPlan: CamPlan | null;
  simPlaying: boolean;
  simProgress: number;
  showRulers: boolean;
  showGrid: boolean;
  showGuides: boolean;
  gridStepMm: number;
  guides: GuideLine[];
  snap: SnapSettings;
  keepAspect: boolean;
  zoomPct: number;
  fitTrigger: number;
  zoomPresetTrigger: { scalePct: number; seq: number } | null;
  zoomSelectionTrigger: number;
  onSelectIds: (ids: number[]) => void;
  onCommitMove: (dx: number, dy: number) => void;
  onCommitScale: (
    bounds: { x_mm: number; y_mm: number; width_mm: number; height_mm: number }
  ) => void;
  onCommitRotate: (deg: number, pivot: Point2) => void;
  onCommitSkew: (skewXDeg: number, skewYDeg: number, pivot: Point2) => void;
  onCreateRect: (x: number, y: number, w: number, h: number) => void;
  onCreateEllipse: (cx: number, cy: number, rx: number, ry: number) => void;
  onCreatePolygon: (cx: number, cy: number, radius: number) => void;
  onCreateLine: (x1: number, y1: number, x2: number, y2: number) => void;
  onAddGuide: (axis: "x" | "y", posMm: number) => void;
  onRemoveGuide: (id: string) => void;
  onCursorMoveMm: (pt: Point2) => void;
  onZoomPctChange: (zoomPct: number) => void;
  onToggleSimPlay: () => void;
  onChangeSimProgress: (pct: number) => void;
  onContextAction: (
    action: "copy" | "paste" | "duplicate" | "center" | "group" | "ungroup" | "mirror_h" | "delete"
  ) => void;
}

const RULER_SIZE = 24;

function pointToSegmentDist(p: Point2, a: Point2, b: Point2): number {
  const vx = b.x - a.x;
  const vy = b.y - a.y;
  const wx = p.x - a.x;
  const wy = p.y - a.y;
  const lenSq = vx * vx + vy * vy;
  if (lenSq <= 1e-9) return Math.hypot(wx, wy);
  const t = Math.max(0, Math.min(1, (wx * vx + wy * vy) / lenSq));
  return Math.hypot(p.x - (a.x + t * vx), p.y - (a.y + t * vy));
}

function hitTestEntities(
  ptMm: Point2,
  entities: RenderEntityDto[],
  toleranceMm: number
): RenderEntityDto | null {
  for (let i = entities.length - 1; i >= 0; i--) {
    const ent = entities[i];
    if (!ent.visible || !ent.bbox) continue;
    if (
      ptMm.x < ent.bbox.min_x - toleranceMm ||
      ptMm.x > ent.bbox.max_x + toleranceMm ||
      ptMm.y < ent.bbox.min_y - toleranceMm ||
      ptMm.y > ent.bbox.max_y + toleranceMm
    ) {
      continue;
    }
    for (const sp of ent.subpaths) {
      const n = sp.points.length;
      if (n < 2) continue;
      const segs = sp.closed ? n : n - 1;
      for (let s = 0; s < segs; s++) {
        if (pointToSegmentDist(ptMm, sp.points[s], sp.points[(s + 1) % n]) <= toleranceMm) {
          return ent;
        }
      }
      if (
        sp.closed &&
        ptMm.x >= ent.bbox.min_x &&
        ptMm.x <= ent.bbox.max_x &&
        ptMm.y >= ent.bbox.min_y &&
        ptMm.y <= ent.bbox.max_y
      ) {
        return ent;
      }
    }
  }
  return null;
}

function combinedBBox(entities: RenderEntityDto[], selectedIds: number[]): BBox2 | null {
  const set = new Set(selectedIds);
  let out: BBox2 | null = null;
  for (const e of entities) {
    if (!set.has(e.id) || !e.bbox) continue;
    if (!out) out = { ...e.bbox };
    else {
      out.min_x = Math.min(out.min_x, e.bbox.min_x);
      out.min_y = Math.min(out.min_y, e.bbox.min_y);
      out.max_x = Math.max(out.max_x, e.bbox.max_x);
      out.max_y = Math.max(out.max_y, e.bbox.max_y);
    }
  }
  return out;
}

function computeSnapPoint(
  cursorMm: Point2,
  entities: RenderEntityDto[],
  excludeIds: number[],
  guides: GuideLine[],
  bedW: number,
  bedH: number,
  gridStepMm: number,
  scale: number,
  snap: SnapSettings
): SnapTarget | null {
  if (!snap.enabled) return null;
  const tolMm = Math.max(2.0, 10.0 / scale);
  const exclude = new Set(excludeIds);
  let bestDist = tolMm;
  let best: SnapTarget | null = null;

  const tryPt = (pt: Point2, kind: string, alignX?: number, alignY?: number) => {
    const d = Math.hypot(pt.x - cursorMm.x, pt.y - cursorMm.y);
    if (d <= bestDist) {
      bestDist = d;
      best = { point: pt, kind, alignX, alignY };
    }
  };

  if (snap.origin) {
    tryPt({ x: 0, y: 0 }, "Origem", 0, 0);
    tryPt({ x: bedW * 0.5, y: bedH * 0.5 }, "Centro Mesa", bedW * 0.5, bedH * 0.5);
  }

  for (const ent of entities) {
    if (!ent.visible || exclude.has(ent.id)) continue;
    if (snap.centers && ent.bbox) {
      const cx = (ent.bbox.min_x + ent.bbox.max_x) * 0.5;
      const cy = (ent.bbox.min_y + ent.bbox.max_y) * 0.5;
      tryPt({ x: cx, y: cy }, "Centro", cx, cy);
    }
    if (snap.edges && ent.bbox) {
      const bb = ent.bbox;
      if (Math.abs(cursorMm.x - bb.min_x) <= tolMm) {
        tryPt({ x: bb.min_x, y: cursorMm.y }, "Borda", bb.min_x, undefined);
      }
      if (Math.abs(cursorMm.x - bb.max_x) <= tolMm) {
        tryPt({ x: bb.max_x, y: cursorMm.y }, "Borda", bb.max_x, undefined);
      }
      if (Math.abs(cursorMm.y - bb.min_y) <= tolMm) {
        tryPt({ x: cursorMm.x, y: bb.min_y }, "Borda", undefined, bb.min_y);
      }
      if (Math.abs(cursorMm.y - bb.max_y) <= tolMm) {
        tryPt({ x: cursorMm.x, y: bb.max_y }, "Borda", undefined, bb.max_y);
      }
    }
    if (snap.nodes || snap.midpoints) {
      for (const sp of ent.subpaths) {
        const pts = sp.points;
        const limit = Math.min(pts.length, 64);
        for (let i = 0; i < limit; i++) {
          if (snap.nodes) tryPt(pts[i], "Nó");
          if (snap.midpoints && (sp.closed || i + 1 < pts.length)) {
            const nxt = pts[(i + 1) % pts.length];
            tryPt({ x: (pts[i].x + nxt.x) * 0.5, y: (pts[i].y + nxt.y) * 0.5 }, "Médio");
          }
        }
      }
    }
  }

  if (snap.guides) {
    for (const g of guides) {
      if (g.axis === "x" && Math.abs(cursorMm.x - g.posMm) <= tolMm) {
        tryPt({ x: g.posMm, y: cursorMm.y }, "Guia", g.posMm, undefined);
      } else if (g.axis === "y" && Math.abs(cursorMm.y - g.posMm) <= tolMm) {
        tryPt({ x: cursorMm.x, y: g.posMm }, "Guia", undefined, g.posMm);
      }
    }
  }

  if (!best && snap.grid && gridStepMm >= 1) {
    const gx = Math.round(cursorMm.x / gridStepMm) * gridStepMm;
    const gy = Math.round(cursorMm.y / gridStepMm) * gridStepMm;
    tryPt({ x: gx, y: gy }, "Grade");
  }

  return best;
}

export function VectorCanvas(props: Props) {
  const containerRef = useRef<HTMLDivElement | null>(null);
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const [viewport, setViewport] = useState<Viewport>({ scale: 0.65, offsetX: 80, offsetY: 60 });
  const [rotateMode, setRotateMode] = useState(false);
  const [customPivot, setCustomPivot] = useState<Point2 | null>(null);
  const [spaceDown, setSpaceDown] = useState(false);
  const [liveSnap, setLiveSnap] = useState<SnapTarget | null>(null);
  const [contextMenu, setContextMenu] = useState<ContextMenuState | null>(null);

  type DragState =
    | { mode: "pan"; lastPx: Point2 }
    | { mode: "move"; startMm: Point2; currMm: Point2; didMove: boolean }
    | { mode: "draw" | "marquee" | "zoom_box"; startPx: Point2; currPx: Point2; startMm: Point2; currMm: Point2 }
    | { mode: "resize"; handle: HandleId; origBb: BBox2; currBb: BBox2 }
    | { mode: "rotate"; pivot: Point2; startAngle: number; deltaDeg: number }
    | { mode: "skew"; edge: "n" | "s" | "e" | "w"; pivot: Point2; origBb: BBox2; skewXDeg: number; skewYDeg: number }
    | { mode: "pivot"; pivot: Point2 }
    | { mode: "new_guide"; axis: "x" | "y"; posMm: number };

  const [drag, setDrag] = useState<DragState | null>(null);

  useEffect(() => {
    setRotateMode(false);
    setCustomPivot(null);
  }, [props.selectedIds.join(",")]);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.code === "Space") setSpaceDown(true);
    };
    const onKeyUp = (e: KeyboardEvent) => {
      if (e.code === "Space") setSpaceDown(false);
    };
    window.addEventListener("keydown", onKeyDown);
    window.addEventListener("keyup", onKeyUp);
    return () => {
      window.removeEventListener("keydown", onKeyDown);
      window.removeEventListener("keyup", onKeyUp);
    };
  }, []);

  const fitBox = useCallback(
    (bb: BBox2) => {
      const el = containerRef.current;
      if (!el) return;
      const rOff = props.showRulers ? RULER_SIZE : 0;
      const w = Math.max(160, el.clientWidth - rOff - 48);
      const h = Math.max(160, el.clientHeight - rOff - 48);
      const bw = Math.max(10, bb.max_x - bb.min_x);
      const bh = Math.max(10, bb.max_y - bb.min_y);
      const scale = Math.max(0.15, Math.min(12.0, Math.min(w / bw, h / bh)));
      const offsetX = rOff + (el.clientWidth - rOff - bw * scale) * 0.5 - bb.min_x * scale;
      const offsetY = rOff + (el.clientHeight - rOff - bh * scale) * 0.5 - bb.min_y * scale;
      setViewport({ scale, offsetX, offsetY });
      props.onZoomPctChange(scale * 100);
    },
    [props.onZoomPctChange, props.showRulers]
  );

  useEffect(() => {
    fitBox({ min_x: 0, min_y: 0, max_x: props.bedWidthMm, max_y: props.bedHeightMm });
  }, [fitBox, props.bedHeightMm, props.bedWidthMm, props.fitTrigger]);

  useEffect(() => {
    if (!props.zoomPresetTrigger) return;
    const el = containerRef.current;
    if (!el) return;
    const targetScale = Math.max(0.15, Math.min(12, props.zoomPresetTrigger.scalePct / 100));
    const cx = el.clientWidth * 0.5;
    const cy = el.clientHeight * 0.5;
    setViewport((prev) => {
      const worldX = (cx - prev.offsetX) / prev.scale;
      const worldY = (cy - prev.offsetY) / prev.scale;
      props.onZoomPctChange(targetScale * 100);
      return {
        scale: targetScale,
        offsetX: cx - worldX * targetScale,
        offsetY: cy - worldY * targetScale,
      };
    });
  }, [props.zoomPresetTrigger, props.onZoomPctChange]);

  useEffect(() => {
    if (props.zoomSelectionTrigger === 0) return;
    const bb = combinedBBox(props.entities, props.selectedIds);
    if (bb) fitBox(bb);
  }, [props.zoomSelectionTrigger, props.entities, props.selectedIds, fitBox]);

  const pxToMm = useCallback(
    (px: Point2): Point2 => ({
      x: (px.x - viewport.offsetX) / viewport.scale,
      y: (px.y - viewport.offsetY) / viewport.scale,
    }),
    [viewport]
  );

  // 60 FPS Render Pipeline
  useEffect(() => {
    const canvas = canvasRef.current;
    const container = containerRef.current;
    if (!canvas || !container) return;

    const dpr = window.devicePixelRatio || 1;
    const width = container.clientWidth;
    const height = container.clientHeight;
    if (width <= 0 || height <= 0) return;

    canvas.width = Math.floor(width * dpr);
    canvas.height = Math.floor(height * dpr);
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.fillStyle = "#0D0E10";
    ctx.fillRect(0, 0, width, height);

    const toX = (mm: number) => mm * viewport.scale + viewport.offsetX;
    const toY = (mm: number) => mm * viewport.scale + viewport.offsetY;

    const bx = toX(0);
    const by = toY(0);
    const bw = props.bedWidthMm * viewport.scale;
    const bh = props.bedHeightMm * viewport.scale;

    // Machine bed surface
    ctx.fillStyle = "#15171B";
    ctx.fillRect(bx, by, bw, bh);

    if (props.showGrid) {
      const step = props.gridStepMm;
      ctx.lineWidth = 1;
      ctx.strokeStyle = "#1B1E24";
      ctx.beginPath();
      for (let x = 0; x <= props.bedWidthMm; x += step) {
        const sx = toX(x);
        ctx.moveTo(sx, by);
        ctx.lineTo(sx, by + bh);
      }
      for (let y = 0; y <= props.bedHeightMm; y += step) {
        const sy = toY(y);
        ctx.moveTo(bx, sy);
        ctx.lineTo(bx + bw, sy);
      }
      ctx.stroke();
    }

    ctx.strokeStyle = "#2A2E37";
    ctx.lineWidth = 1.5;
    ctx.strokeRect(bx, by, bw, bh);

    // Bed origin crosshair
    ctx.strokeStyle = "#F5B800";
    ctx.lineWidth = 1.5;
    ctx.beginPath();
    ctx.moveTo(bx - 7, by);
    ctx.lineTo(bx + 11, by);
    ctx.moveTo(bx, by - 7);
    ctx.lineTo(bx, by + 11);
    ctx.stroke();

    // Guide lines
    if (props.showGuides) {
      ctx.save();
      ctx.strokeStyle = "#38BDF8";
      ctx.lineWidth = 1;
      ctx.setLineDash([5, 4]);
      for (const g of props.guides) {
        ctx.beginPath();
        if (g.axis === "x") {
          const sx = toX(g.posMm);
          ctx.moveTo(sx, 0);
          ctx.lineTo(sx, height);
        } else {
          const sy = toY(g.posMm);
          ctx.moveTo(0, sy);
          ctx.lineTo(width, sy);
        }
        ctx.stroke();
      }
      if (drag?.mode === "new_guide") {
        ctx.strokeStyle = "#FFD038";
        ctx.beginPath();
        if (drag.axis === "x") {
          const sx = toX(drag.posMm);
          ctx.moveTo(sx, 0);
          ctx.lineTo(sx, height);
        } else {
          const sy = toY(drag.posMm);
          ctx.moveTo(0, sy);
          ctx.lineTo(width, sy);
        }
        ctx.stroke();
      }
      ctx.restore();
    }

    // Live transform preview helper for selected entities (60 FPS local feedback!)
    const selSet = new Set(props.selectedIds);
    const mapSelectedPoint = (p: Point2): Point2 => {
      if (!drag) return p;
      if (drag.mode === "move") {
        return {
          x: p.x + (drag.currMm.x - drag.startMm.x),
          y: p.y + (drag.currMm.y - drag.startMm.y),
        };
      }
      if (drag.mode === "resize") {
        const ow = Math.max(1e-4, drag.origBb.max_x - drag.origBb.min_x);
        const oh = Math.max(1e-4, drag.origBb.max_y - drag.origBb.min_y);
        const nw = drag.currBb.max_x - drag.currBb.min_x;
        const nh = drag.currBb.max_y - drag.currBb.min_y;
        return {
          x: drag.currBb.min_x + ((p.x - drag.origBb.min_x) / ow) * nw,
          y: drag.currBb.min_y + ((p.y - drag.origBb.min_y) / oh) * nh,
        };
      }
      if (drag.mode === "rotate") {
        const rad = (drag.deltaDeg * Math.PI) / 180;
        const c = Math.cos(rad);
        const s = Math.sin(rad);
        const lx = p.x - drag.pivot.x;
        const ly = p.y - drag.pivot.y;
        return {
          x: drag.pivot.x + lx * c - ly * s,
          y: drag.pivot.y + lx * s + ly * c,
        };
      }
      if (drag.mode === "skew") {
        const tx = Math.tan((drag.skewXDeg * Math.PI) / 180);
        const ty = Math.tan((drag.skewYDeg * Math.PI) / 180);
        const lx = p.x - drag.pivot.x;
        const ly = p.y - drag.pivot.y;
        return {
          x: drag.pivot.x + lx + ly * tx,
          y: drag.pivot.y + ly + lx * ty,
        };
      }
      return p;
    };

    for (const ent of props.entities) {
      if (!ent.visible) continue;
      const isSelected = selSet.has(ent.id);
      ctx.strokeStyle = isSelected ? "#FFD038" : ent.color_hex;
      ctx.lineWidth = isSelected ? 2.1 : 1.4;

      for (const sp of ent.subpaths) {
        if (sp.points.length < 2) continue;
        ctx.beginPath();
        const p0 = isSelected ? mapSelectedPoint(sp.points[0]) : sp.points[0];
        ctx.moveTo(toX(p0.x), toY(p0.y));
        for (let i = 1; i < sp.points.length; i++) {
          const pi = isSelected ? mapSelectedPoint(sp.points[i]) : sp.points[i];
          ctx.lineTo(toX(pi.x), toY(pi.y));
        }
        if (sp.closed) ctx.closePath();
        ctx.stroke();

        // In F10 Shape mode, highlight Bézier/polyline vertices
        if (props.activeTool === "shape" && isSelected) {
          ctx.fillStyle = "#38BDF8";
          ctx.strokeStyle = "#0D0E10";
          ctx.lineWidth = 1;
          for (const nodePt of sp.points) {
            const np = mapSelectedPoint(nodePt);
            ctx.fillRect(toX(np.x) - 3, toY(np.y) - 3, 6, 6);
            ctx.strokeRect(toX(np.x) - 3, toY(np.y) - 3, 6, 6);
          }
          ctx.strokeStyle = "#FFD038";
          ctx.lineWidth = 2.1;
        }
      }
    }

    // Selection Bounding Box & CorelDRAW Handles (Mode 1: Scale, Mode 2: Rotate/Skew + Pivot)
    const rawBb = combinedBBox(props.entities, props.selectedIds);
    if (rawBb && props.activeTool !== "shape") {
      let dispBb = { ...rawBb };
      if (drag?.mode === "move") {
        const dx = drag.currMm.x - drag.startMm.x;
        const dy = drag.currMm.y - drag.startMm.y;
        dispBb = {
          min_x: rawBb.min_x + dx,
          min_y: rawBb.min_y + dy,
          max_x: rawBb.max_x + dx,
          max_y: rawBb.max_y + dy,
        };
      } else if (drag?.mode === "resize") {
        dispBb = drag.currBb;
      }

      const sx0 = toX(dispBb.min_x);
      const sy0 = toY(dispBb.min_y);
      const sx1 = toX(dispBb.max_x);
      const sy1 = toY(dispBb.max_y);
      const smx = (sx0 + sx1) * 0.5;
      const smy = (sy0 + sy1) * 0.5;

      ctx.save();
      ctx.strokeStyle = "#FFD038";
      ctx.lineWidth = 1;
      ctx.setLineDash([4, 3]);
      ctx.strokeRect(sx0, sy0, sx1 - sx0, sy1 - sy0);
      ctx.restore();

      const pivMm =
        drag?.mode === "pivot"
          ? drag.pivot
          : customPivot ?? {
              x: (dispBb.min_x + dispBb.max_x) * 0.5,
              y: (dispBb.min_y + dispBb.max_y) * 0.5,
            };
      const px = toX(pivMm.x);
      const py = toY(pivMm.y);

      if (!rotateMode) {
        const boxHandles: Array<[number, number]> = [
          [sx0, sy0],
          [smx, sy0],
          [sx1, sy0],
          [sx1, smy],
          [sx1, sy1],
          [smx, sy1],
          [sx0, sy1],
          [sx0, smy],
        ];
        ctx.fillStyle = "#F5B800";
        ctx.strokeStyle = "#0D0E10";
        ctx.lineWidth = 1;
        for (const [hx, hy] of boxHandles) {
          ctx.fillRect(hx - 4, hy - 4, 8, 8);
          ctx.strokeRect(hx - 4, hy - 4, 8, 8);
        }
      } else {
        // Corel 2nd-click mode: Corner rotate rings + edge skew arrows + draggable pivot
        ctx.strokeStyle = "#F5B800";
        ctx.fillStyle = "#2E260C";
        ctx.lineWidth = 1.5;
        for (const [hx, hy] of [
          [sx0, sy0],
          [sx1, sy0],
          [sx1, sy1],
          [sx0, sy1],
        ]) {
          ctx.beginPath();
          ctx.arc(hx, hy, 5.5, 0, Math.PI * 2);
          ctx.fill();
          ctx.stroke();
        }
        // Skew diamonds on edges
        for (const [hx, hy] of [
          [smx, sy0],
          [sx1, smy],
          [smx, sy1],
          [sx0, smy],
        ]) {
          ctx.beginPath();
          ctx.moveTo(hx, hy - 5);
          ctx.lineTo(hx + 5, hy);
          ctx.lineTo(hx, hy + 5);
          ctx.lineTo(hx - 5, hy);
          ctx.closePath();
          ctx.fill();
          ctx.stroke();
        }
        // Pivot crosshair
        ctx.strokeStyle = "#38BDF8";
        ctx.beginPath();
        ctx.arc(px, py, 6, 0, Math.PI * 2);
        ctx.moveTo(px - 9, py);
        ctx.lineTo(px + 9, py);
        ctx.moveTo(px, py - 9);
        ctx.lineTo(px, py + 9);
        ctx.stroke();
      }
    }

    // Dynamic Magnetic Snap Guides
    if (liveSnap) {
      ctx.save();
      ctx.strokeStyle = "#38BDF8";
      ctx.lineWidth = 1;
      ctx.setLineDash([3, 3]);
      if (liveSnap.alignX !== undefined) {
        const ax = toX(liveSnap.alignX);
        ctx.beginPath();
        ctx.moveTo(ax, 0);
        ctx.lineTo(ax, height);
        ctx.stroke();
      }
      if (liveSnap.alignY !== undefined) {
        const ay = toY(liveSnap.alignY);
        ctx.beginPath();
        ctx.moveTo(0, ay);
        ctx.lineTo(width, ay);
        ctx.stroke();
      }
      const spx = toX(liveSnap.point.x);
      const spy = toY(liveSnap.point.y);
      ctx.setLineDash([]);
      ctx.strokeStyle = "#F5B800";
      ctx.lineWidth = 1.6;
      ctx.strokeRect(spx - 4.5, spy - 4.5, 9, 9);
      ctx.fillStyle = "#1E2127";
      ctx.fillRect(spx + 8, spy - 16, 46, 15);
      ctx.fillStyle = "#FFD038";
      ctx.font = "10px 'JetBrains Mono', monospace";
      ctx.fillText(liveSnap.kind, spx + 11, spy - 5);
      ctx.restore();
    }

    // CAM Overlay
    if (props.camPlan && (props.activeTool === "simulate" || props.simPlaying || props.simProgress < 100)) {
      const segs = props.camPlan.toolpath.segments;
      const maxIdx = Math.ceil((segs.length * props.simProgress) / 100);
      let headPt: Point2 | null = null;
      for (let i = 0; i < Math.min(maxIdx, segs.length); i++) {
        const s = segs[i];
        ctx.save();
        ctx.beginPath();
        ctx.moveTo(toX(s.start.x), toY(s.start.y));
        ctx.lineTo(toX(s.end.x), toY(s.end.y));
        if (s.kind === "Rapid") {
          ctx.strokeStyle = "#38BDF8";
          ctx.lineWidth = 1;
          ctx.setLineDash([4, 4]);
        } else if (s.kind === "LeadIn" || s.kind === "LeadOut") {
          ctx.strokeStyle = "#2DD4BF";
          ctx.lineWidth = 1.8;
        } else if (s.kind === "Engrave") {
          ctx.strokeStyle = "#60A5FA";
          ctx.lineWidth = 1.4;
        } else {
          ctx.strokeStyle = "#F5B800";
          ctx.lineWidth = 2;
        }
        ctx.stroke();
        ctx.restore();
        headPt = s.end;
      }
      if (headPt) {
        const hx = toX(headPt.x);
        const hy = toY(headPt.y);
        ctx.save();
        ctx.strokeStyle = "#FFD038";
        ctx.fillStyle = "#2E260C";
        ctx.lineWidth = 1.5;
        ctx.beginPath();
        ctx.arc(hx, hy, 7, 0, Math.PI * 2);
        ctx.fill();
        ctx.stroke();
        ctx.beginPath();
        ctx.moveTo(hx - 11, hy);
        ctx.lineTo(hx + 11, hy);
        ctx.moveTo(hx, hy - 11);
        ctx.lineTo(hx, hy + 11);
        ctx.stroke();
        ctx.restore();
      }
    }

    // Live Draw / Marquee / Zoom box preview
    if (drag && (drag.mode === "draw" || drag.mode === "marquee" || drag.mode === "zoom_box")) {
      const x0 = Math.min(drag.startPx.x, drag.currPx.x);
      const y0 = Math.min(drag.startPx.y, drag.currPx.y);
      const w = Math.abs(drag.currPx.x - drag.startPx.x);
      const h = Math.abs(drag.currPx.y - drag.startPx.y);
      ctx.save();
      if (drag.mode === "marquee" || drag.mode === "zoom_box") {
        ctx.strokeStyle = drag.mode === "zoom_box" ? "#F5B800" : "#38BDF8";
        ctx.fillStyle = "rgba(56, 189, 248, 0.08)";
        ctx.setLineDash([4, 3]);
        ctx.fillRect(x0, y0, w, h);
        ctx.strokeRect(x0, y0, w, h);
      } else if (props.activeTool === "line") {
        ctx.strokeStyle = "#F5B800";
        ctx.lineWidth = 1.6;
        ctx.beginPath();
        ctx.moveTo(drag.startPx.x, drag.startPx.y);
        ctx.lineTo(drag.currPx.x, drag.currPx.y);
        ctx.stroke();
      } else if (props.activeTool === "ellipse") {
        ctx.strokeStyle = "#F5B800";
        ctx.lineWidth = 1.6;
        ctx.beginPath();
        ctx.ellipse(x0 + w * 0.5, y0 + h * 0.5, Math.max(1, w * 0.5), Math.max(1, h * 0.5), 0, 0, Math.PI * 2);
        ctx.stroke();
      } else {
        ctx.strokeStyle = "#F5B800";
        ctx.lineWidth = 1.6;
        ctx.strokeRect(x0, y0, w, h);
      }
      ctx.restore();
    }

    // Technical Graduated Rulers
    if (props.showRulers) {
      ctx.fillStyle = "#15171B";
      ctx.fillRect(0, 0, width, RULER_SIZE);
      ctx.fillRect(0, 0, RULER_SIZE, height);
      ctx.fillStyle = "#1E2127";
      ctx.fillRect(0, 0, RULER_SIZE, RULER_SIZE);
      ctx.strokeStyle = "#2A2E37";
      ctx.lineWidth = 1;
      ctx.beginPath();
      ctx.moveTo(0, RULER_SIZE);
      ctx.lineTo(width, RULER_SIZE);
      ctx.moveTo(RULER_SIZE, 0);
      ctx.lineTo(RULER_SIZE, height);
      ctx.stroke();

      const majorStep = viewport.scale > 2.2 ? 10 : viewport.scale > 0.7 ? 50 : 100;
      const minorStep = majorStep / 5;
      ctx.fillStyle = "#A3A8B3";
      ctx.strokeStyle = "#2A2E37";
      ctx.font = "9px 'JetBrains Mono', monospace";

      for (let x = -200; x <= props.bedWidthMm + 200; x += minorStep) {
        const sx = toX(x);
        if (sx < RULER_SIZE || sx > width) continue;
        const isMajor = Math.abs(x % majorStep) < 1e-4;
        ctx.beginPath();
        ctx.moveTo(sx, isMajor ? 4 : 15);
        ctx.lineTo(sx, RULER_SIZE);
        ctx.stroke();
        if (isMajor) ctx.fillText(String(Math.round(x)), sx + 2, 12);
      }
      for (let y = -200; y <= props.bedHeightMm + 200; y += minorStep) {
        const sy = toY(y);
        if (sy < RULER_SIZE || sy > height) continue;
        const isMajor = Math.abs(y % majorStep) < 1e-4;
        ctx.beginPath();
        ctx.moveTo(isMajor ? 4 : 15, sy);
        ctx.lineTo(RULER_SIZE, sy);
        ctx.stroke();
        if (isMajor) ctx.fillText(String(Math.round(y)), 2, sy + 9);
      }
    }
  }, [
    customPivot,
    drag,
    liveSnap,
    props.activeTool,
    props.bedHeightMm,
    props.bedWidthMm,
    props.camPlan,
    props.entities,
    props.gridStepMm,
    props.guides,
    props.selectedIds,
    props.showGrid,
    props.showGuides,
    props.showRulers,
    props.simPlaying,
    props.simProgress,
    rotateMode,
    viewport,
  ]);

  const localPoint = (clientX: number, clientY: number): Point2 => {
    const rect = canvasRef.current?.getBoundingClientRect();
    return {
      x: clientX - (rect?.left ?? 0),
      y: clientY - (rect?.top ?? 0),
    };
  };

  const detectHandleHit = (px: Point2, bb: BBox2): HandleId | null => {
    const x0 = bb.min_x * viewport.scale + viewport.offsetX;
    const y0 = bb.min_y * viewport.scale + viewport.offsetY;
    const x1 = bb.max_x * viewport.scale + viewport.offsetX;
    const y1 = bb.max_y * viewport.scale + viewport.offsetY;
    const mx = (x0 + x1) * 0.5;
    const my = (y0 + y1) * 0.5;
    const map: Array<[HandleId, number, number]> = [
      ["nw", x0, y0],
      ["n", mx, y0],
      ["ne", x1, y0],
      ["e", x1, my],
      ["se", x1, y1],
      ["s", mx, y1],
      ["sw", x0, y1],
      ["w", x0, my],
    ];
    for (const [id, hx, hy] of map) {
      if (Math.abs(px.x - hx) <= 7 && Math.abs(px.y - hy) <= 7) return id;
    }
    return null;
  };

  const handleMouseDown = (e: React.MouseEvent<HTMLCanvasElement>) => {
    setContextMenu(null);
    const px = localPoint(e.clientX, e.clientY);
    const mm = pxToMm(px);

    // Dragging from top/left rulers creates guide lines
    if (props.showRulers && e.button === 0) {
      if (px.y <= RULER_SIZE && px.x > RULER_SIZE) {
        setDrag({ mode: "new_guide", axis: "y", posMm: mm.y });
        return;
      }
      if (px.x <= RULER_SIZE && px.y > RULER_SIZE) {
        setDrag({ mode: "new_guide", axis: "x", posMm: mm.x });
        return;
      }
    }

    if (e.button === 1 || (e.button === 0 && (spaceDown || e.altKey || props.activeTool === "pan"))) {
      setDrag({ mode: "pan", lastPx: px });
      return;
    }

    if (e.button !== 0) return;

    if (props.activeTool === "zoom") {
      setDrag({ mode: "zoom_box", startPx: px, currPx: px, startMm: mm, currMm: mm });
      return;
    }

    if (
      props.activeTool === "rect" ||
      props.activeTool === "ellipse" ||
      props.activeTool === "polygon" ||
      props.activeTool === "line"
    ) {
      const snapped = liveSnap ? liveSnap.point : mm;
      setDrag({ mode: "draw", startPx: px, currPx: px, startMm: snapped, currMm: snapped });
      return;
    }

    // Check active selection handles first
    const selBb = combinedBBox(props.entities, props.selectedIds);
    if (selBb && props.activeTool === "select") {
      const pivMm = customPivot ?? {
        x: (selBb.min_x + selBb.max_x) * 0.5,
        y: (selBb.min_y + selBb.max_y) * 0.5,
      };
      if (rotateMode) {
        const ppx = pivMm.x * viewport.scale + viewport.offsetX;
        const ppy = pivMm.y * viewport.scale + viewport.offsetY;
        if (Math.hypot(px.x - ppx, px.y - ppy) <= 8) {
          setDrag({ mode: "pivot", pivot: pivMm });
          return;
        }
      }

      const handleHit = detectHandleHit(px, selBb);
      if (handleHit) {
        if (!rotateMode) {
          setDrag({ mode: "resize", handle: handleHit, origBb: selBb, currBb: { ...selBb } });
        } else if (handleHit === "nw" || handleHit === "ne" || handleHit === "se" || handleHit === "sw") {
          const startAngle = Math.atan2(mm.y - pivMm.y, mm.x - pivMm.x);
          setDrag({ mode: "rotate", pivot: pivMm, startAngle, deltaDeg: 0 });
        } else {
          setDrag({
            mode: "skew",
            edge: handleHit,
            pivot: pivMm,
            origBb: selBb,
            skewXDeg: 0,
            skewYDeg: 0,
          });
        }
        return;
      }
    }

    const tolMm = Math.max(3.0, 8.0 / viewport.scale);
    const hit = hitTestEntities(mm, props.entities, tolMm);
    if (hit) {
      const already = props.selectedIds.includes(hit.id);
      if (e.shiftKey) {
        props.onSelectIds(
          already ? props.selectedIds.filter((id) => id !== hit.id) : [...props.selectedIds, hit.id]
        );
        setRotateMode(false);
        return;
      }
      if (!already) {
        props.onSelectIds([hit.id]);
        setRotateMode(false);
      }
      setDrag({ mode: "move", startMm: mm, currMm: mm, didMove: false });
    } else {
      if (!e.shiftKey) props.onSelectIds([]);
      setRotateMode(false);
      setDrag({ mode: "marquee", startPx: px, currPx: px, startMm: mm, currMm: mm });
    }
  };

  const handleMouseMove = (e: React.MouseEvent<HTMLCanvasElement>) => {
    const px = localPoint(e.clientX, e.clientY);
    const mm = pxToMm(px);
    props.onCursorMoveMm(mm);

    const exclude = drag?.mode === "move" ? props.selectedIds : [];
    const snapped = computeSnapPoint(
      mm,
      props.entities,
      exclude,
      props.guides,
      props.bedWidthMm,
      props.bedHeightMm,
      props.gridStepMm,
      viewport.scale,
      props.snap
    );
    setLiveSnap(snapped);
    const targetMm = snapped ? snapped.point : mm;

    if (!drag) return;

    if (drag.mode === "pan") {
      const dx = px.x - drag.lastPx.x;
      const dy = px.y - drag.lastPx.y;
      setViewport((v) => ({ ...v, offsetX: v.offsetX + dx, offsetY: v.offsetY + dy }));
      setDrag({ mode: "pan", lastPx: px });
      return;
    }

    if (drag.mode === "new_guide") {
      setDrag({ mode: "new_guide", axis: drag.axis, posMm: drag.axis === "x" ? targetMm.x : targetMm.y });
      return;
    }

    if (drag.mode === "move") {
      const moved = Math.hypot(targetMm.x - drag.startMm.x, targetMm.y - drag.startMm.y) > 0.3;
      setDrag({ ...drag, currMm: targetMm, didMove: drag.didMove || moved });
      return;
    }

    if (drag.mode === "pivot") {
      setDrag({ mode: "pivot", pivot: targetMm });
      return;
    }

    if (drag.mode === "resize") {
      const o = drag.origBb;
      const next = { ...drag.origBb };
      if (drag.handle.includes("w")) next.min_x = Math.min(o.max_x - 1, targetMm.x);
      if (drag.handle.includes("e")) next.max_x = Math.max(o.min_x + 1, targetMm.x);
      if (drag.handle.includes("n")) next.min_y = Math.min(o.max_y - 1, targetMm.y);
      if (drag.handle.includes("s")) next.max_y = Math.max(o.min_y + 1, targetMm.y);

      const isCorner = drag.handle.length === 2;
      if ((props.keepAspect || e.ctrlKey) && isCorner) {
        const aspect = Math.max(1e-4, o.max_x - o.min_x) / Math.max(1e-4, o.max_y - o.min_y);
        const w = next.max_x - next.min_x;
        const h = w / aspect;
        if (drag.handle.includes("n")) next.min_y = next.max_y - h;
        else next.max_y = next.min_y + h;
      }
      setDrag({ ...drag, currBb: next });
      return;
    }

    if (drag.mode === "rotate") {
      const curAngle = Math.atan2(mm.y - drag.pivot.y, mm.x - drag.pivot.x);
      let deg = ((curAngle - drag.startAngle) * 180) / Math.PI;
      if (e.ctrlKey) deg = Math.round(deg / 15) * 15;
      setDrag({ ...drag, deltaDeg: deg });
      return;
    }

    if (drag.mode === "skew") {
      const h = Math.max(5, drag.origBb.max_y - drag.origBb.min_y);
      const w = Math.max(5, drag.origBb.max_x - drag.origBb.min_x);
      if (drag.edge === "n" || drag.edge === "s") {
        const dx = mm.x - drag.pivot.x;
        const sign = drag.edge === "s" ? 1 : -1;
        const deg = Math.max(-45, Math.min(45, (Math.atan((sign * dx) / (h * 0.5)) * 180) / Math.PI));
        setDrag({ ...drag, skewXDeg: deg, skewYDeg: 0 });
      } else {
        const dy = mm.y - drag.pivot.y;
        const sign = drag.edge === "e" ? 1 : -1;
        const deg = Math.max(-45, Math.min(45, (Math.atan((sign * dy) / (w * 0.5)) * 180) / Math.PI));
        setDrag({ ...drag, skewXDeg: 0, skewYDeg: deg });
      }
      return;
    }

    if (drag.mode === "draw" || drag.mode === "marquee" || drag.mode === "zoom_box") {
      setDrag({ ...drag, currPx: px, currMm: targetMm });
    }
  };

  const handleMouseUp = (e: React.MouseEvent<HTMLCanvasElement>) => {
    if (!drag) return;

    if (drag.mode === "new_guide") {
      if ((drag.axis === "y" && drag.posMm >= -50) || (drag.axis === "x" && drag.posMm >= -50)) {
        props.onAddGuide(drag.axis, drag.posMm);
      }
    } else if (drag.mode === "move") {
      if (drag.didMove) {
        props.onCommitMove(drag.currMm.x - drag.startMm.x, drag.currMm.y - drag.startMm.y);
      } else if (props.selectedIds.length >= 1) {
        // Corel signature: 2nd click on already-selected object toggles Rotate/Skew handles!
        setRotateMode((r) => !r);
      }
    } else if (drag.mode === "pivot") {
      setCustomPivot(drag.pivot);
    } else if (drag.mode === "resize") {
      const bb = drag.currBb;
      if (
        Math.abs(bb.min_x - drag.origBb.min_x) > 0.05 ||
        Math.abs(bb.max_x - drag.origBb.max_x) > 0.05 ||
        Math.abs(bb.min_y - drag.origBb.min_y) > 0.05 ||
        Math.abs(bb.max_y - drag.origBb.max_y) > 0.05
      ) {
        props.onCommitScale({
          x_mm: bb.min_x,
          y_mm: bb.min_y,
          width_mm: bb.max_x - bb.min_x,
          height_mm: bb.max_y - bb.min_y,
        });
      }
    } else if (drag.mode === "rotate") {
      if (Math.abs(drag.deltaDeg) > 0.1) {
        props.onCommitRotate(drag.deltaDeg, drag.pivot);
      }
    } else if (drag.mode === "skew") {
      if (Math.abs(drag.skewXDeg) > 0.1 || Math.abs(drag.skewYDeg) > 0.1) {
        props.onCommitSkew(drag.skewXDeg, drag.skewYDeg, drag.pivot);
      }
    } else if (drag.mode === "zoom_box") {
      const dw = Math.abs(drag.currPx.x - drag.startPx.x);
      const dh = Math.abs(drag.currPx.y - drag.startPx.y);
      if (dw > 10 && dh > 10) {
        fitBox({
          min_x: Math.min(drag.startMm.x, drag.currMm.x),
          min_y: Math.min(drag.startMm.y, drag.currMm.y),
          max_x: Math.max(drag.startMm.x, drag.currMm.x),
          max_y: Math.max(drag.startMm.y, drag.currMm.y),
        });
      } else {
        const px = localPoint(e.clientX, e.clientY);
        const factor = e.shiftKey ? 0.8 : 1.35;
        setViewport((prev) => {
          const nextScale = Math.max(0.15, Math.min(12.0, prev.scale * factor));
          const wx = (px.x - prev.offsetX) / prev.scale;
          const wy = (px.y - prev.offsetY) / prev.scale;
          props.onZoomPctChange(nextScale * 100);
          return { scale: nextScale, offsetX: px.x - wx * nextScale, offsetY: px.y - wy * nextScale };
        });
      }
    } else if (drag.mode === "marquee") {
      const minX = Math.min(drag.startMm.x, drag.currMm.x);
      const maxX = Math.max(drag.startMm.x, drag.currMm.x);
      const minY = Math.min(drag.startMm.y, drag.currMm.y);
      const maxY = Math.max(drag.startMm.y, drag.currMm.y);
      if (maxX - minX > 1 && maxY - minY > 1) {
        const inside = props.entities
          .filter(
            (ent) =>
              ent.visible &&
              ent.bbox &&
              ent.bbox.max_x >= minX &&
              ent.bbox.min_x <= maxX &&
              ent.bbox.max_y >= minY &&
              ent.bbox.min_y <= maxY
          )
          .map((ent) => ent.id);
        props.onSelectIds(inside);
      }
    } else if (drag.mode === "draw") {
      let x0 = Math.min(drag.startMm.x, drag.currMm.x);
      let y0 = Math.min(drag.startMm.y, drag.currMm.y);
      let w = Math.abs(drag.currMm.x - drag.startMm.x);
      let h = Math.abs(drag.currMm.y - drag.startMm.y);
      if (e.ctrlKey && props.activeTool !== "line") {
        const side = Math.max(w, h);
        w = side;
        h = side;
        x0 = drag.currMm.x < drag.startMm.x ? drag.startMm.x - side : drag.startMm.x;
        y0 = drag.currMm.y < drag.startMm.y ? drag.startMm.y - side : drag.startMm.y;
      }
      if (props.activeTool === "line" && Math.hypot(w, h) >= 1) {
        props.onCreateLine(drag.startMm.x, drag.startMm.y, drag.currMm.x, drag.currMm.y);
      } else if (props.activeTool === "rect" && w >= 1 && h >= 1) {
        props.onCreateRect(x0, y0, w, h);
      } else if (props.activeTool === "ellipse" && w >= 2 && h >= 2) {
        props.onCreateEllipse(x0 + w * 0.5, y0 + h * 0.5, w * 0.5, h * 0.5);
      } else if (props.activeTool === "polygon" && Math.max(w, h) >= 2) {
        props.onCreatePolygon(x0 + w * 0.5, y0 + h * 0.5, Math.max(w, h) * 0.5);
      }
    }
    setDrag(null);
  };

  const handleContextMenu = (e: React.MouseEvent<HTMLCanvasElement>) => {
    e.preventDefault();
    const px = localPoint(e.clientX, e.clientY);
    const mm = pxToMm(px);
    if (props.activeTool === "zoom") {
      setViewport((prev) => {
        const nextScale = Math.max(0.15, prev.scale * 0.75);
        const wx = (px.x - prev.offsetX) / prev.scale;
        const wy = (px.y - prev.offsetY) / prev.scale;
        props.onZoomPctChange(nextScale * 100);
        return { scale: nextScale, offsetX: px.x - wx * nextScale, offsetY: px.y - wy * nextScale };
      });
      return;
    }
    const tolMm = Math.max(2, 6 / viewport.scale);
    const guideHit = props.guides.find((g) =>
      g.axis === "x" ? Math.abs(mm.x - g.posMm) <= tolMm : Math.abs(mm.y - g.posMm) <= tolMm
    );
    setContextMenu({ clientX: e.clientX, clientY: e.clientY, guideId: guideHit?.id });
  };

  const handleWheel = (e: React.WheelEvent<HTMLCanvasElement>) => {
    e.preventDefault();
    const px = localPoint(e.clientX, e.clientY);
    const factor = e.deltaY < 0 ? 1.12 : 1 / 1.12;
    setViewport((prev) => {
      const nextScale = Math.max(0.15, Math.min(12.0, prev.scale * factor));
      const worldX = (px.x - prev.offsetX) / prev.scale;
      const worldY = (px.y - prev.offsetY) / prev.scale;
      props.onZoomPctChange(nextScale * 100);
      return { scale: nextScale, offsetX: px.x - worldX * nextScale, offsetY: px.y - worldY * nextScale };
    });
  };

  const showSimBar = Boolean(
    props.camPlan && (props.activeTool === "simulate" || props.simPlaying || props.simProgress < 100)
  );

  return (
    <div ref={containerRef} className="canvas-stage">
      <canvas
        ref={canvasRef}
        className="canvas-element"
        style={{
          cursor:
            drag?.mode === "pan" || spaceDown || props.activeTool === "pan"
              ? "grab"
              : props.activeTool === "zoom"
                ? "zoom-in"
                : props.activeTool === "select"
                  ? "default"
                  : "crosshair",
        }}
        onMouseDown={handleMouseDown}
        onMouseMove={handleMouseMove}
        onMouseUp={handleMouseUp}
        onContextMenu={handleContextMenu}
        onWheel={handleWheel}
      />

      {showSimBar && props.camPlan && (
        <div className="sim-float-bar">
          <button type="button" className="btn-primary" style={{ height: 26 }} onClick={props.onToggleSimPlay}>
            {props.simPlaying ? "Pausar" : "Reproduzir"}
          </button>
          <input
            type="range"
            min={0}
            max={100}
            step={1}
            value={props.simProgress}
            onChange={(e) => props.onChangeSimProgress(Number(e.target.value))}
            style={{ width: 180, accentColor: "#F5B800" }}
          />
          <span className="mono" style={{ fontSize: 11, color: "var(--gold-hover)" }}>
            {props.simProgress.toFixed(0)}% · {props.camPlan.stats.estimated_total_time_s.toFixed(1)}s
          </span>
        </div>
      )}

      {contextMenu && (
        <div
          className="context-menu"
          style={{ left: contextMenu.clientX, top: contextMenu.clientY }}
        >
          {contextMenu.guideId && (
            <>
              <button
                type="button"
                className="menu-item"
                onClick={() => {
                  props.onRemoveGuide(contextMenu.guideId!);
                  setContextMenu(null);
                }}
              >
                <span>Remover Linha-Guia</span>
                <span className="menu-kbd" />
              </button>
              <div className="menu-divider" />
            </>
          )}
          <button type="button" className="menu-item" disabled={props.selectedIds.length < 1} onClick={() => { props.onContextAction("copy"); setContextMenu(null); }}>
            <span>Copiar</span><span className="menu-kbd">Ctrl+C</span>
          </button>
          <button type="button" className="menu-item" onClick={() => { props.onContextAction("paste"); setContextMenu(null); }}>
            <span>Colar</span><span className="menu-kbd">Ctrl+V</span>
          </button>
          <button type="button" className="menu-item" disabled={props.selectedIds.length < 1} onClick={() => { props.onContextAction("duplicate"); setContextMenu(null); }}>
            <span>Duplicar</span><span className="menu-kbd">Ctrl+D</span>
          </button>
          <div className="menu-divider" />
          <button type="button" className="menu-item" disabled={props.selectedIds.length < 1} onClick={() => { props.onContextAction("center"); setContextMenu(null); }}>
            <span>Centralizar na Mesa</span><span className="menu-kbd">P</span>
          </button>
          <button type="button" className="menu-item" disabled={props.selectedIds.length < 2} onClick={() => { props.onContextAction("group"); setContextMenu(null); }}>
            <span>Agrupar</span><span className="menu-kbd">Ctrl+G</span>
          </button>
          <button type="button" className="menu-item" disabled={props.selectedIds.length < 1} onClick={() => { props.onContextAction("ungroup"); setContextMenu(null); }}>
            <span>Desagrupar</span><span className="menu-kbd">Ctrl+U</span>
          </button>
          <button type="button" className="menu-item" disabled={props.selectedIds.length < 1} onClick={() => { props.onContextAction("mirror_h"); setContextMenu(null); }}>
            <span>Espelhar Horizontal</span><span className="menu-kbd" />
          </button>
          <div className="menu-divider" />
          <button type="button" className="menu-item" disabled={props.selectedIds.length < 1} onClick={() => { props.onContextAction("delete"); setContextMenu(null); }}>
            <span>Excluir</span><span className="menu-kbd">Del</span>
          </button>
        </div>
      )}
    </div>
  );
}
