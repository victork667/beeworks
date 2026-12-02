import { useCallback, useEffect, useRef, useState } from "react";
import type {
  BBox2,
  CamPlan,
  Point2,
  RenderEntityDto,
  ToolKind,
} from "../types/beeworks";

interface Viewport {
  scale: number; // px per mm
  offsetX: number;
  offsetY: number;
}

interface Props {
  bedWidthMm: number;
  bedHeightMm: number;
  entities: RenderEntityDto[];
  selectedIds: number[];
  activeTool: ToolKind;
  camPlan: CamPlan | null;
  simProgress: number;
  fitTrigger: number;
  onSelectIds: (ids: number[]) => void;
  onMoveSelection: (dx: number, dy: number) => void;
  onCreateRect: (x: number, y: number, w: number, h: number) => void;
  onCreateEllipse: (cx: number, cy: number, rx: number, ry: number) => void;
  onCreatePolygon: (cx: number, cy: number, radius: number) => void;
  onCreateLine: (x1: number, y1: number, x2: number, y2: number) => void;
  onCursorMoveMm: (pt: Point2) => void;
  onZoomPctChange: (zoomPct: number) => void;
}

const RULER_SIZE = 22;

function pointToSegmentDist(p: Point2, a: Point2, b: Point2): number {
  const vx = b.x - a.x;
  const vy = b.y - a.y;
  const wx = p.x - a.x;
  const wy = p.y - a.y;
  const lenSq = vx * vx + vy * vy;
  if (lenSq <= 1e-9) return Math.hypot(wx, wy);
  const t = Math.max(0, Math.min(1, (wx * vx + wy * vy) / lenSq));
  const px = a.x + t * vx;
  const py = a.y + t * vy;
  return Math.hypot(p.x - px, p.y - py);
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
        const a = sp.points[s];
        const b = sp.points[(s + 1) % n];
        if (pointToSegmentDist(ptMm, a, b) <= toleranceMm) {
          return ent;
        }
      }
      // Interior pick fallback for shapes smaller/medium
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
    if (!out) {
      out = { ...e.bbox };
    } else {
      out.min_x = Math.min(out.min_x, e.bbox.min_x);
      out.min_y = Math.min(out.min_y, e.bbox.min_y);
      out.max_x = Math.max(out.max_x, e.bbox.max_x);
      out.max_y = Math.max(out.max_y, e.bbox.max_y);
    }
  }
  return out;
}

export function VectorCanvas({
  bedWidthMm,
  bedHeightMm,
  entities,
  selectedIds,
  activeTool,
  camPlan,
  simProgress,
  fitTrigger,
  onSelectIds,
  onMoveSelection,
  onCreateRect,
  onCreateEllipse,
  onCreatePolygon,
  onCreateLine,
  onCursorMoveMm,
  onZoomPctChange,
}: Props) {
  const containerRef = useRef<HTMLDivElement | null>(null);
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const [viewport, setViewport] = useState<Viewport>({ scale: 0.65, offsetX: 80, offsetY: 60 });
  const [dragState, setDragState] = useState<{
    mode: "pan" | "move" | "draw" | "marquee";
    startPx: Point2;
    currPx: Point2;
    startMm: Point2;
    currMm: Point2;
    origSelected: number[];
  } | null>(null);

  const fitToBed = useCallback(() => {
    const el = containerRef.current;
    if (!el) return;
    const w = Math.max(200, el.clientWidth - RULER_SIZE - 40);
    const h = Math.max(200, el.clientHeight - RULER_SIZE - 40);
    const scale = Math.min(w / bedWidthMm, h / bedHeightMm);
    const offsetX = RULER_SIZE + (el.clientWidth - RULER_SIZE - bedWidthMm * scale) * 0.5;
    const offsetY = RULER_SIZE + (el.clientHeight - RULER_SIZE - bedHeightMm * scale) * 0.5;
    setViewport({ scale, offsetX, offsetY });
    onZoomPctChange(scale * 100);
  }, [bedHeightMm, bedWidthMm, onZoomPctChange]);

  useEffect(() => {
    fitToBed();
  }, [fitToBed, fitTrigger]);

  const pxToMm = useCallback(
    (px: Point2): Point2 => ({
      x: (px.x - viewport.offsetX) / viewport.scale,
      y: (px.y - viewport.offsetY) / viewport.scale,
    }),
    [viewport]
  );

  // Canvas draw loop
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

    // Bed surface & adaptive grid
    const bx = toX(0);
    const by = toY(0);
    const bw = bedWidthMm * viewport.scale;
    const bh = bedHeightMm * viewport.scale;

    ctx.fillStyle = "#15171B";
    ctx.fillRect(bx, by, bw, bh);

    const gridStep =
      viewport.scale > 2.2 ? 10 : viewport.scale > 0.7 ? 50 : 100;

    ctx.lineWidth = 1;
    ctx.strokeStyle = "#1E2127";
    ctx.beginPath();
    for (let x = 0; x <= bedWidthMm; x += gridStep) {
      const sx = toX(x);
      ctx.moveTo(sx, by);
      ctx.lineTo(sx, by + bh);
    }
    for (let y = 0; y <= bedHeightMm; y += gridStep) {
      const sy = toY(y);
      ctx.moveTo(bx, sy);
      ctx.lineTo(bx + bw, sy);
    }
    ctx.stroke();

    // Bed border
    ctx.strokeStyle = "#2A2E37";
    ctx.lineWidth = 1.5;
    ctx.strokeRect(bx, by, bw, bh);

    // Bed origin crosshair (gold)
    ctx.strokeStyle = "#F5B800";
    ctx.lineWidth = 1.5;
    ctx.beginPath();
    ctx.moveTo(bx - 6, by);
    ctx.lineTo(bx + 10, by);
    ctx.moveTo(bx, by - 6);
    ctx.lineTo(bx, by + 10);
    ctx.stroke();

    // Entities
    const selSet = new Set(selectedIds);
    const dragOffsetMm =
      dragState?.mode === "move"
        ? {
            x: dragState.currMm.x - dragState.startMm.x,
            y: dragState.currMm.y - dragState.startMm.y,
          }
        : { x: 0, y: 0 };

    for (const ent of entities) {
      if (!ent.visible) continue;
      const isSelected = selSet.has(ent.id);
      const dx = isSelected ? dragOffsetMm.x : 0;
      const dy = isSelected ? dragOffsetMm.y : 0;

      ctx.strokeStyle = isSelected ? "#FFD038" : ent.color_hex;
      ctx.lineWidth = isSelected ? 2.2 : 1.5;

      for (const sp of ent.subpaths) {
        if (sp.points.length < 2) continue;
        ctx.beginPath();
        ctx.moveTo(toX(sp.points[0].x + dx), toY(sp.points[0].y + dy));
        for (let i = 1; i < sp.points.length; i++) {
          ctx.lineTo(toX(sp.points[i].x + dx), toY(sp.points[i].y + dy));
        }
        if (sp.closed) ctx.closePath();
        ctx.stroke();
      }
    }

    // Selection bounding box & Corel-style handles
    const selBb = combinedBBox(entities, selectedIds);
    if (selBb) {
      const sx0 = toX(selBb.min_x + dragOffsetMm.x);
      const sy0 = toY(selBb.min_y + dragOffsetMm.y);
      const sx1 = toX(selBb.max_x + dragOffsetMm.x);
      const sy1 = toY(selBb.max_y + dragOffsetMm.y);

      ctx.save();
      ctx.strokeStyle = "#FFD038";
      ctx.lineWidth = 1;
      ctx.setLineDash([4, 3]);
      ctx.strokeRect(sx0, sy0, sx1 - sx0, sy1 - sy0);
      ctx.restore();

      const handles = [
        [sx0, sy0],
        [(sx0 + sx1) * 0.5, sy0],
        [sx1, sy0],
        [sx1, (sy0 + sy1) * 0.5],
        [sx1, sy1],
        [(sx0 + sx1) * 0.5, sy1],
        [sx0, sy1],
        [sx0, (sy0 + sy1) * 0.5],
      ];
      ctx.fillStyle = "#F5B800";
      ctx.strokeStyle = "#0D0E10";
      ctx.lineWidth = 1;
      for (const [hx, hy] of handles) {
        ctx.fillRect(hx - 3.5, hy - 3.5, 7, 7);
        ctx.strokeRect(hx - 3.5, hy - 3.5, 7, 7);
      }
    }

    // CAM Simulation Overlay when active tool is simulate or when plan exists and simProgress < 100 or active
    if (camPlan && (activeTool === "simulate" || simProgress < 100)) {
      const segs = camPlan.toolpath.segments;
      const maxIdx = Math.ceil((segs.length * simProgress) / 100);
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

    // Live drawing / marquee preview
    if (dragState && (dragState.mode === "draw" || dragState.mode === "marquee")) {
      const x0 = Math.min(dragState.startPx.x, dragState.currPx.x);
      const y0 = Math.min(dragState.startPx.y, dragState.currPx.y);
      const w = Math.abs(dragState.currPx.x - dragState.startPx.x);
      const h = Math.abs(dragState.currPx.y - dragState.startPx.y);

      ctx.save();
      if (dragState.mode === "marquee") {
        ctx.strokeStyle = "#38BDF8";
        ctx.fillStyle = "rgba(56, 189, 248, 0.08)";
        ctx.setLineDash([4, 3]);
        ctx.fillRect(x0, y0, w, h);
        ctx.strokeRect(x0, y0, w, h);
      } else if (activeTool === "line") {
        ctx.strokeStyle = "#F5B800";
        ctx.lineWidth = 1.6;
        ctx.beginPath();
        ctx.moveTo(dragState.startPx.x, dragState.startPx.y);
        ctx.lineTo(dragState.currPx.x, dragState.currPx.y);
        ctx.stroke();
      } else if (activeTool === "ellipse") {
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

    // Top & Left mm rulers
    ctx.fillStyle = "#15171B";
    ctx.fillRect(0, 0, width, RULER_SIZE);
    ctx.fillRect(0, 0, RULER_SIZE, height);
    ctx.strokeStyle = "#2A2E37";
    ctx.lineWidth = 1;
    ctx.beginPath();
    ctx.moveTo(0, RULER_SIZE);
    ctx.lineTo(width, RULER_SIZE);
    ctx.moveTo(RULER_SIZE, 0);
    ctx.lineTo(RULER_SIZE, height);
    ctx.stroke();

    ctx.fillStyle = "#A3A8B3";
    ctx.font = "10px 'JetBrains Mono', monospace";
    const rulerStep = viewport.scale > 1.8 ? 20 : viewport.scale > 0.6 ? 100 : 200;
    for (let x = 0; x <= bedWidthMm; x += rulerStep) {
      const sx = toX(x);
      if (sx >= RULER_SIZE && sx <= width) {
        ctx.fillText(String(x), sx + 2, 14);
      }
    }
    for (let y = 0; y <= bedHeightMm; y += rulerStep) {
      const sy = toY(y);
      if (sy >= RULER_SIZE && sy <= height) {
        ctx.fillText(String(y), 2, sy + 10);
      }
    }
  }, [activeTool, bedHeightMm, bedWidthMm, camPlan, dragState, entities, selectedIds, simProgress, viewport]);

  const localPoint = (clientX: number, clientY: number): Point2 => {
    const rect = canvasRef.current?.getBoundingClientRect();
    return {
      x: clientX - (rect?.left ?? 0),
      y: clientY - (rect?.top ?? 0),
    };
  };

  const handleMouseDown = (e: React.MouseEvent<HTMLCanvasElement>) => {
    const px = localPoint(e.clientX, e.clientY);
    const mm = pxToMm(px);

    if (e.button === 1 || (e.button === 0 && e.altKey)) {
      setDragState({
        mode: "pan",
        startPx: px,
        currPx: px,
        startMm: mm,
        currMm: mm,
        origSelected: selectedIds,
      });
      return;
    }

    if (e.button !== 0) return;

    if (activeTool === "rect" || activeTool === "ellipse" || activeTool === "polygon" || activeTool === "line") {
      setDragState({
        mode: "draw",
        startPx: px,
        currPx: px,
        startMm: mm,
        currMm: mm,
        origSelected: selectedIds,
      });
      return;
    }

    const tolMm = Math.max(3.0, 8.0 / viewport.scale);
    const hit = hitTestEntities(mm, entities, tolMm);
    if (hit) {
      const already = selectedIds.includes(hit.id);
      let nextSel = selectedIds;
      if (e.shiftKey) {
        nextSel = already ? selectedIds.filter((id) => id !== hit.id) : [...selectedIds, hit.id];
        onSelectIds(nextSel);
      } else {
        if (!already) {
          nextSel = [hit.id];
          onSelectIds(nextSel);
        }
      }
      setDragState({
        mode: "move",
        startPx: px,
        currPx: px,
        startMm: mm,
        currMm: mm,
        origSelected: nextSel,
      });
    } else {
      if (!e.shiftKey) onSelectIds([]);
      setDragState({
        mode: "marquee",
        startPx: px,
        currPx: px,
        startMm: mm,
        currMm: mm,
        origSelected: selectedIds,
      });
    }
  };

  const handleMouseMove = (e: React.MouseEvent<HTMLCanvasElement>) => {
    const px = localPoint(e.clientX, e.clientY);
    const mm = pxToMm(px);
    onCursorMoveMm(mm);

    if (!dragState) return;
    if (dragState.mode === "pan") {
      const dx = px.x - dragState.currPx.x;
      const dy = px.y - dragState.currPx.y;
      setViewport((v) => ({ ...v, offsetX: v.offsetX + dx, offsetY: v.offsetY + dy }));
    }
    setDragState((prev) => (prev ? { ...prev, currPx: px, currMm: mm } : null));
  };

  const handleMouseUp = () => {
    if (!dragState) return;
    const dxMm = dragState.currMm.x - dragState.startMm.x;
    const dyMm = dragState.currMm.y - dragState.startMm.y;

    if (dragState.mode === "move") {
      if (Math.hypot(dxMm, dyMm) > 0.2) {
        onMoveSelection(dxMm, dyMm);
      }
    } else if (dragState.mode === "marquee") {
      const minX = Math.min(dragState.startMm.x, dragState.currMm.x);
      const maxX = Math.max(dragState.startMm.x, dragState.currMm.x);
      const minY = Math.min(dragState.startMm.y, dragState.currMm.y);
      const maxY = Math.max(dragState.startMm.y, dragState.currMm.y);
      if (maxX - minX > 1 && maxY - minY > 1) {
        const inside = entities
          .filter(
            (e) =>
              e.visible &&
              e.bbox &&
              e.bbox.max_x >= minX &&
              e.bbox.min_x <= maxX &&
              e.bbox.max_y >= minY &&
              e.bbox.min_y <= maxY
          )
          .map((e) => e.id);
        onSelectIds(inside);
      }
    } else if (dragState.mode === "draw") {
      const x0 = Math.min(dragState.startMm.x, dragState.currMm.x);
      const y0 = Math.min(dragState.startMm.y, dragState.currMm.y);
      const w = Math.abs(dxMm);
      const h = Math.abs(dyMm);
      if (activeTool === "line" && Math.hypot(dxMm, dyMm) >= 1) {
        onCreateLine(dragState.startMm.x, dragState.startMm.y, dragState.currMm.x, dragState.currMm.y);
      } else if (activeTool === "rect" && w >= 1 && h >= 1) {
        onCreateRect(x0, y0, w, h);
      } else if (activeTool === "ellipse" && w >= 2 && h >= 2) {
        onCreateEllipse(x0 + w * 0.5, y0 + h * 0.5, w * 0.5, h * 0.5);
      } else if (activeTool === "polygon" && Math.max(w, h) >= 2) {
        onCreatePolygon(x0 + w * 0.5, y0 + h * 0.5, Math.max(w, h) * 0.5);
      }
    }
    setDragState(null);
  };

  const handleWheel = (e: React.WheelEvent<HTMLCanvasElement>) => {
    e.preventDefault();
    const px = localPoint(e.clientX, e.clientY);
    const factor = e.deltaY < 0 ? 1.12 : 1 / 1.12;
    setViewport((prev) => {
      const nextScale = Math.max(0.15, Math.min(12.0, prev.scale * factor));
      const worldX = (px.x - prev.offsetX) / prev.scale;
      const worldY = (px.y - prev.offsetY) / prev.scale;
      const nextOffsetX = px.x - worldX * nextScale;
      const nextOffsetY = px.y - worldY * nextScale;
      onZoomPctChange(nextScale * 100);
      return { scale: nextScale, offsetX: nextOffsetX, offsetY: nextOffsetY };
    });
  };

  return (
    <div ref={containerRef} className="canvas-stage">
      <canvas
        ref={canvasRef}
        className="canvas-element"
        style={{
          cursor:
            dragState?.mode === "pan"
              ? "grabbing"
              : activeTool === "select"
                ? "default"
                : "crosshair",
        }}
        onMouseDown={handleMouseDown}
        onMouseMove={handleMouseMove}
        onMouseUp={handleMouseUp}
        onWheel={handleWheel}
      />

      <div className="canvas-overlay-top">
        <div className="hud-badge">
          Ferramenta: <strong>{activeTool.toUpperCase()}</strong>
        </div>
        <div className="hud-badge">
          Scroll: Zoom · Alt+Arrastar/Meio: Pan · P/L/C/R/T/B/E: Alinhar Corel
        </div>
      </div>
    </div>
  );
}
