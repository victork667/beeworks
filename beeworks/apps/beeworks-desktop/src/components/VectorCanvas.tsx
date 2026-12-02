import { useCallback, useEffect, useRef, useState } from "react";
import { QuickNudgePopover } from "./QuickNudgePopover";
import type {
  BBox2,
  BezierNode,
  CamPlan,
  CanvasDimension,
  CanvasDimKind,
  DimAnchor,
  DimAnchorKind,
  DistanceAxis,
  EllipseMode,
  EntityNodesDto,
  GuideLine,
  Layer,
  ParametricSketch,
  Point2,
  RenderEntityDto,
  RenderRasterDto,
  SelectedNodeRef,
  SketchSolveReport,
  SnapSettings,
  SubPath,
  ToolKind,
  UnitMode,
} from "../types/beeworks";

interface Viewport {
  scale: number;
  offsetX: number;
  offsetY: number;
}

type HandleId = "nw" | "n" | "ne" | "e" | "se" | "s" | "sw" | "w";

interface SnapTarget {
  dx: number;
  dy: number;
  point: Point2;
  kind: string;
  alignX?: number;
  alignY?: number;
}

interface ContextMenuState {
  clientX: number;
  clientY: number;
  guideId?: string;
  nodeMenu?: {
    subpathIdx: number;
    nodeIdx?: number;
    segIdx?: number;
    t?: number;
    hasNode: boolean;
    hasSeg: boolean;
  };
}

interface Props {
  bedWidthMm: number;
  bedHeightMm: number;
  layers: Layer[];
  entities: RenderEntityDto[];
  rasters?: RenderRasterDto[];
  selectedIds: number[];
  activeTool: ToolKind;
  entityNodes: EntityNodesDto | null;
  selectedNodeRef: SelectedNodeRef | null;
  selectedSegment: { entityId: number; subpathIdx: number; segIdx: number } | null;
  camPlan: CamPlan | null;
  showCamOverlay?: boolean;
  headPosMm?: Point2 | null;
  jobOriginMm?: Point2 | null;
  onAutoFix?: () => void;
  simPlaying: boolean;
  simProgress: number;
  showRulers: boolean;
  showGrid: boolean;
  showGuides: boolean;
  gridStepMm: number;
  guides: GuideLine[];
  snap: SnapSettings;
  keepAspect: boolean;
  polyIsStar: boolean;
  polySides: number;
  polyInnerRatio: number;
  ellipseMode: EllipseMode;
  fitTrigger: number;
  zoomPresetTrigger: { scalePct: number; seq: number } | null;
  zoomSelectionTrigger: number;
  focusCanvasTrigger: number;
  unitMode: UnitMode;
  nudgeMm: number;
  quickNudgeOpen: boolean;
  onSelectIds: (ids: number[]) => void;
  onSelectNode: (ref: SelectedNodeRef | null) => void;
  onSelectSegment: (seg: { entityId: number; subpathIdx: number; segIdx: number } | null) => void;
  onCommitMove: (dx: number, dy: number) => void;
  onCommitScale: (bounds: { x_mm: number; y_mm: number; width_mm: number; height_mm: number }) => void;
  onCommitRotate: (deg: number, pivot: Point2) => void;
  onCommitSkew: (skewXDeg: number, skewYDeg: number, pivot: Point2) => void;
  onCommitCornerRadii4: (entityId: number, radii: [number, number, number, number]) => void;
  onBezierDraftActiveChange: (active: boolean) => void;
  onCommitNudge: (nextMm: number) => void;
  onCommitNudgeAndMove: (
    nextMm: number,
    arrowKey: "ArrowLeft" | "ArrowRight" | "ArrowUp" | "ArrowDown",
    shiftKey: boolean,
    ctrlKey: boolean
  ) => void;
  onCloseQuickNudge: () => void;
  onCommitNodeMove: (subpathIdx: number, nodeIdx: number, dx: number, dy: number) => void;
  onCommitHandleMove: (subpathIdx: number, nodeIdx: number, isOut: boolean, pos: Point2) => void;
  onCommitSegmentHandles: (subpathIdx: number, segIdx: number, handleOut: Point2, handleIn: Point2) => void;
  onInsertNodeAtSeg: (subpathIdx: number, segIdx: number, t: number) => void;
  onDeleteNodeAt: (subpathIdx: number, nodeIdx: number) => void;
  onNodeContextAction: (
    action: "add_node" | "to_curve" | "to_line" | "cusp" | "smooth" | "symmetrical" | "del_node" | "break" | "close" | "set_start",
    ref: { subpathIdx: number; nodeIdx?: number; segIdx?: number; t?: number }
  ) => void;
  onCreateRect: (x: number, y: number, w: number, h: number) => void;
  onCreateRect3Points?: (p1: Point2, p2: Point2, p3: Point2) => void;
  onCreateEllipse: (cx: number, cy: number, rx: number, ry: number) => void;
  onCreateEllipse3Points?: (p1: Point2, p2: Point2, p3: Point2) => void;
  onCreatePolygon: (cx: number, cy: number, radius: number, forceStar?: boolean) => void;
  onCreateSpiral?: (cx: number, cy: number, radiusMm: number) => void;
  onCreateCommonShape?: (x: number, y: number, w: number, h: number) => void;
  onCreateGraphPaper?: (x: number, y: number, w: number, h: number) => void;
  onCreateTableGrid?: (x: number, y: number, w: number, h: number) => void;
  onCreateImpact?: (cx: number, cy: number, radiusMm: number) => void;
  onCreateLine: (x1: number, y1: number, x2: number, y2: number) => void;
  onCreateBezier: (subpaths: SubPath[]) => void;
  onCreateFreehand: (points: Point2[]) => void;
  onPlaceTextAt: (pt: Point2) => void;
  onAddGuide: (axis: "x" | "y", posMm: number) => void;
  onMoveGuide: (id: string, posMm: number) => void;
  onRemoveGuide: (id: string) => void;
  onCursorMoveMm: (pt: Point2) => void;
  onZoomPctChange: (zoomPct: number) => void;
  onToggleSimPlay: () => void;
  onChangeSimProgress: (pct: number) => void;
  sketch?: ParametricSketch | null;
  sketchReport?: SketchSolveReport | null;
  simSpeed: number;
  onChangeSimSpeed: (speed: number) => void;
  onCommitMoveNodesBatch: (
    entityId: number,
    nodes: Array<[number, number]>,
    dx: number,
    dy: number
  ) => void;
  onCommitFilletCorners: (
    entityId: number,
    radiusMm: number,
    nodes?: Array<[number, number]>
  ) => void;
  onAddSmartDimension: (req: {
    axis: DistanceAxis;
    p1?: number;
    p2?: number;
    circle_id?: number;
    is_diameter?: boolean;
    target_expr: string;
  }) => void;
  onEditDimension: (dimId: number, expr: string) => void;
  onOpenSketchModal: () => void;
  dimensions: CanvasDimension[];
  showDimensions: boolean;
  onUpsertCanvasDimension: (req: {
    id?: number | null;
    kind: CanvasDimKind;
    a: DimAnchor;
    b?: DimAnchor | null;
    target_expr: string;
    offset_pt: Point2;
    reference_only?: boolean | null;
  }) => void;
  onMoveCanvasDimension: (id: number, offset_pt: Point2) => void;
  onDeleteCanvasDimension: (id: number) => void;
  onDimensionBusyChange?: (busy: boolean) => void;
  onContextAction: (
    action: "copy" | "paste" | "duplicate" | "center" | "group" | "ungroup" | "mirror_h" | "delete"
  ) => void;
}

const RULER_SIZE = 24;
const ROTATE_CURSOR = `url("data:image/svg+xml;utf8,<svg xmlns='http://www.w3.org/2000/svg' width='24' height='24' viewBox='0 0 24 24' fill='none'><path d='M17 7A7 7 0 1 0 19 12' stroke='%23F5B800' stroke-width='2' stroke-linecap='round'/><polygon points='19,4 19,9 14,9' fill='%23F5B800'/></svg>") 12 12, pointer`;

function pointToSegmentDist(p: Point2, a: Point2, b: Point2): { dist: number; t: number } {
  const vx = b.x - a.x;
  const vy = b.y - a.y;
  const wx = p.x - a.x;
  const wy = p.y - a.y;
  const lenSq = vx * vx + vy * vy;
  if (lenSq <= 1e-9) return { dist: Math.hypot(wx, wy), t: 0.5 };
  const t = Math.max(0, Math.min(1, (wx * vx + wy * vy) / lenSq));
  return { dist: Math.hypot(p.x - (a.x + t * vx), p.y - (a.y + t * vy)), t };
}

function lerpPt(a: Point2, b: Point2, t: number): Point2 {
  return { x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t };
}

interface DimHitTarget {
  anchor: DimAnchor;
  secondAnchor?: DimAnchor;
  previewKind: CanvasDimKind;
  entity: RenderEntityDto;
  label: string;
  highlightPts: Point2[];
  isCircle?: boolean;
  circleRadius?: number;
  isPointOnly?: boolean;
  edgeOrient?: "h" | "v" | "diag";
}

function resolveDimAnchorFront(entities: RenderEntityDto[], anchor: DimAnchor): Point2 {
  if (anchor.entity_id == null) return anchor.fallback_pt;
  const ent = entities.find((e) => e.id === anchor.entity_id);
  if (!ent) return anchor.fallback_pt;
  const bb = ent.bbox;
  const center = bb
    ? { x: (bb.min_x + bb.max_x) * 0.5, y: (bb.min_y + bb.max_y) * 0.5 }
    : anchor.fallback_pt;
  if (anchor.kind === "entity_center" || anchor.kind === "entity_circle") {
    return center;
  }
  if (bb) {
    if (anchor.kind === "edge_left") return { x: bb.min_x, y: center.y };
    if (anchor.kind === "edge_right") return { x: bb.max_x, y: center.y };
    if (anchor.kind === "edge_top") return { x: center.x, y: bb.min_y };
    if (anchor.kind === "edge_bottom") return { x: center.x, y: bb.max_y };
    if (anchor.kind === "corner_top_left") return { x: bb.min_x, y: bb.min_y };
    if (anchor.kind === "corner_top_right") return { x: bb.max_x, y: bb.min_y };
    if (anchor.kind === "corner_bottom_right") return { x: bb.max_x, y: bb.max_y };
    if (anchor.kind === "corner_bottom_left") return { x: bb.min_x, y: bb.max_y };
  }
  const bps = ent.bezier_subpaths;
  if (anchor.kind === "entity_vertex" && anchor.subpath_idx != null && anchor.node_idx != null) {
    const node = bps?.[anchor.subpath_idx]?.nodes?.[anchor.node_idx];
    if (node) return node.pos;
  }
  if (anchor.kind === "entity_midpoint" && anchor.subpath_idx != null && anchor.node_idx != null) {
    const sp = bps?.[anchor.subpath_idx];
    if (sp && sp.nodes.length > 0) {
      const a = sp.nodes[anchor.node_idx % sp.nodes.length].pos;
      const nb = sp.closed
        ? (anchor.node_idx + 1) % sp.nodes.length
        : Math.min(sp.nodes.length - 1, anchor.node_idx + 1);
      const b = sp.nodes[nb].pos;
      return { x: (a.x + b.x) * 0.5, y: (a.y + b.y) * 0.5 };
    }
  }
  if (anchor.kind === "bed_point") return anchor.fallback_pt;
  return center;
}

function isCircularEntity(ent: RenderEntityDto): boolean {
  if (!ent.bbox) return false;
  const w = ent.bbox.max_x - ent.bbox.min_x;
  const h = ent.bbox.max_y - ent.bbox.min_y;
  const maxD = Math.max(w, h);
  if (maxD < 0.5 || Math.abs(w - h) / maxD > 0.08) return false;
  const bez0 = ent.bezier_subpaths?.[0];
  if (bez0 && bez0.closed && bez0.nodes.length === 4) {
    return bez0.nodes.some((n) => n.handle_in != null || n.handle_out != null);
  }
  const sp0 = ent.subpaths[0];
  return Boolean(sp0 && sp0.closed && sp0.points.length >= 24 && ent.corner_radii == null);
}

function isAxisAlignedRect(ent: RenderEntityDto): boolean {
  if (!ent.bbox) return false;
  if (isCircularEntity(ent)) return false;
  if (ent.corner_radii != null) return true;
  const bez0 = ent.bezier_subpaths?.[0];
  if (bez0 && bez0.closed && bez0.nodes.length === 4 && ent.bezier_subpaths?.length === 1) {
    if (bez0.nodes.some((n) => n.handle_in != null || n.handle_out != null)) return false;
    return bez0.nodes.every((n, idx) => {
      const next = bez0.nodes[(idx + 1) % 4].pos;
      return Math.abs(n.pos.x - next.x) < 0.05 || Math.abs(n.pos.y - next.y) < 0.05;
    });
  }
  const sp0 = ent.subpaths[0];
  if (sp0 && sp0.closed && ent.subpaths.length === 1 && (sp0.points.length === 4 || sp0.points.length === 5)) {
    const pts = sp0.points.slice(0, 4);
    return pts.every((p, idx) => {
      const next = pts[(idx + 1) % 4];
      return Math.abs(p.x - next.x) < 0.05 || Math.abs(p.y - next.y) < 0.05;
    });
  }
  return false;
}

function hitTestDimTarget(
  mm: Point2,
  entities: RenderEntityDto[],
  scale: number
): DimHitTarget | null {
  const tolEdge = Math.max(3.5, 10 / Math.max(0.15, scale));
  const tolPt = Math.max(3.0, 8.5 / Math.max(0.15, scale));

  // 1. Pontos exatos (centros de círculo, 4 cantos de retângulo, nós de outras formas)
  for (let i = entities.length - 1; i >= 0; i--) {
    const ent = entities[i];
    if (!ent.visible || !ent.bbox) continue;
    if (isCircularEntity(ent)) {
      const c = {
        x: (ent.bbox.min_x + ent.bbox.max_x) * 0.5,
        y: (ent.bbox.min_y + ent.bbox.max_y) * 0.5,
      };
      const r = Math.max(ent.bbox.max_x - ent.bbox.min_x, ent.bbox.max_y - ent.bbox.min_y) * 0.5;
      if (Math.hypot(mm.x - c.x, mm.y - c.y) <= tolPt) {
        return {
          anchor: {
            entity_id: ent.id,
            kind: "entity_circle",
            subpath_idx: null,
            node_idx: null,
            fallback_pt: c,
          },
          previewKind: "diameter",
          entity: ent,
          label: `Centro · Ø ${(r * 2).toFixed(1)} mm`,
          highlightPts: [c],
          isCircle: true,
          circleRadius: r,
        };
      }
    } else if (isAxisAlignedRect(ent)) {
      const bb = ent.bbox;
      const corners: Array<[DimAnchorKind, Point2]> = [
        ["corner_top_left", { x: bb.min_x, y: bb.min_y }],
        ["corner_top_right", { x: bb.max_x, y: bb.min_y }],
        ["corner_bottom_right", { x: bb.max_x, y: bb.max_y }],
        ["corner_bottom_left", { x: bb.min_x, y: bb.max_y }],
      ];
      for (const [ck, pt] of corners) {
        if (Math.hypot(mm.x - pt.x, mm.y - pt.y) <= tolPt) {
          return {
            anchor: {
              entity_id: ent.id,
              kind: ck,
              subpath_idx: null,
              node_idx: null,
              fallback_pt: pt,
            },
            previewKind: "distance_x",
            entity: ent,
            label: "Canto",
            highlightPts: [pt],
            isPointOnly: true,
          };
        }
      }
    } else if (ent.bezier_subpaths) {
      for (let si = 0; si < ent.bezier_subpaths.length; si++) {
        const sp = ent.bezier_subpaths[si];
        for (let ni = 0; ni < sp.nodes.length; ni++) {
          const node = sp.nodes[ni];
          if (Math.hypot(mm.x - node.pos.x, mm.y - node.pos.y) <= tolPt) {
            return {
              anchor: {
                entity_id: ent.id,
                kind: "entity_vertex",
                subpath_idx: si,
                node_idx: ni,
                fallback_pt: node.pos,
              },
              previewKind: "distance_x",
              entity: ent,
              label: "Vértice",
              highlightPts: [node.pos],
              isPointOnly: true,
            };
          }
        }
      }
    }
  }

  // 2. Circunferência de círculos / furos
  for (let i = entities.length - 1; i >= 0; i--) {
    const ent = entities[i];
    if (!ent.visible || !ent.bbox || !isCircularEntity(ent)) continue;
    const c = {
      x: (ent.bbox.min_x + ent.bbox.max_x) * 0.5,
      y: (ent.bbox.min_y + ent.bbox.max_y) * 0.5,
    };
    const r = Math.max(ent.bbox.max_x - ent.bbox.min_x, ent.bbox.max_y - ent.bbox.min_y) * 0.5;
    if (Math.abs(Math.hypot(mm.x - c.x, mm.y - c.y) - r) <= tolEdge) {
      return {
        anchor: {
          entity_id: ent.id,
          kind: "entity_circle",
          subpath_idx: null,
          node_idx: null,
          fallback_pt: c,
        },
        previewKind: "diameter",
        entity: ent,
        label: `Ø ${(r * 2).toFixed(1)} mm`,
        highlightPts: [c],
        isCircle: true,
        circleRadius: r,
      };
    }
  }

  // 3. Bordas de retângulos (incluindo com cantos arredondados)
  for (let i = entities.length - 1; i >= 0; i--) {
    const ent = entities[i];
    if (!ent.visible || !ent.bbox || !isAxisAlignedRect(ent)) continue;
    const bb = ent.bbox;
    const edges: Array<{
      kind: DimAnchorKind;
      p1: Point2;
      p2: Point2;
      orient: "h" | "v";
      preview: CanvasDimKind;
      label: string;
    }> = [
      {
        kind: "edge_top",
        p1: { x: bb.min_x, y: bb.min_y },
        p2: { x: bb.max_x, y: bb.min_y },
        orient: "h",
        preview: "object_width",
        label: `Largura ${(bb.max_x - bb.min_x).toFixed(1)} mm`,
      },
      {
        kind: "edge_bottom",
        p1: { x: bb.min_x, y: bb.max_y },
        p2: { x: bb.max_x, y: bb.max_y },
        orient: "h",
        preview: "object_width",
        label: `Largura ${(bb.max_x - bb.min_x).toFixed(1)} mm`,
      },
      {
        kind: "edge_left",
        p1: { x: bb.min_x, y: bb.min_y },
        p2: { x: bb.min_x, y: bb.max_y },
        orient: "v",
        preview: "object_height",
        label: `Altura ${(bb.max_y - bb.min_y).toFixed(1)} mm`,
      },
      {
        kind: "edge_right",
        p1: { x: bb.max_x, y: bb.min_y },
        p2: { x: bb.max_x, y: bb.max_y },
        orient: "v",
        preview: "object_height",
        label: `Altura ${(bb.max_y - bb.min_y).toFixed(1)} mm`,
      },
    ];
    let bestEdge: (typeof edges)[number] | null = null;
    let bestDist = tolEdge;
    for (const edge of edges) {
      const { dist } = pointToSegmentDist(mm, edge.p1, edge.p2);
      if (dist <= bestDist) {
        bestDist = dist;
        bestEdge = edge;
      }
    }
    if (bestEdge) {
      const mid = {
        x: (bestEdge.p1.x + bestEdge.p2.x) * 0.5,
        y: (bestEdge.p1.y + bestEdge.p2.y) * 0.5,
      };
      return {
        anchor: {
          entity_id: ent.id,
          kind: bestEdge.kind,
          subpath_idx: null,
          node_idx: null,
          fallback_pt: mid,
        },
        previewKind: bestEdge.preview,
        entity: ent,
        label: bestEdge.label,
        highlightPts: [bestEdge.p1, bestEdge.p2],
        edgeOrient: bestEdge.orient,
      };
    }
  }

  // 4. Segmentos de linhas, polígonos, estrelas e caminhos Bezier
  for (let i = entities.length - 1; i >= 0; i--) {
    const ent = entities[i];
    if (!ent.visible) continue;
    if (ent.bezier_subpaths) {
      for (let si = 0; si < ent.bezier_subpaths.length; si++) {
        const sp = ent.bezier_subpaths[si];
        const n = sp.nodes.length;
        const sc = sp.closed ? n : Math.max(0, n - 1);
        for (let ni = 0; ni < sc; ni++) {
          const aPt = sp.nodes[ni].pos;
          const bIdx = (ni + 1) % n;
          const bPt = sp.nodes[bIdx].pos;
          if (pointToSegmentDist(mm, aPt, bPt).dist <= tolEdge) {
            const dx = Math.abs(bPt.x - aPt.x);
            const dy = Math.abs(bPt.y - aPt.y);
            const orient: "h" | "v" | "diag" =
              dy <= dx * 0.12 ? "h" : dx <= dy * 0.12 ? "v" : "diag";
            return {
              anchor: {
                entity_id: ent.id,
                kind: "entity_vertex",
                subpath_idx: si,
                node_idx: ni,
                fallback_pt: aPt,
              },
              secondAnchor: {
                entity_id: ent.id,
                kind: "entity_vertex",
                subpath_idx: si,
                node_idx: bIdx,
                fallback_pt: bPt,
              },
              previewKind: "edge_length",
              entity: ent,
              label: `Aresta ${Math.hypot(dx, dy).toFixed(1)} mm`,
              highlightPts: [aPt, bPt],
              edgeOrient: orient,
            };
          }
        }
      }
    }
    for (let si = 0; si < ent.subpaths.length; si++) {
      const sp = ent.subpaths[si];
      const n = sp.points.length;
      const sc = sp.closed ? n : Math.max(0, n - 1);
      for (let ni = 0; ni < sc; ni++) {
        const aPt = sp.points[ni];
        const bPt = sp.points[(ni + 1) % n];
        if (pointToSegmentDist(mm, aPt, bPt).dist <= tolEdge) {
          const dx = Math.abs(bPt.x - aPt.x);
          const dy = Math.abs(bPt.y - aPt.y);
          const orient: "h" | "v" | "diag" =
            dy <= dx * 0.12 ? "h" : dx <= dy * 0.12 ? "v" : "diag";
          return {
            anchor: {
              entity_id: ent.id,
              kind: "bed_point",
              subpath_idx: null,
              node_idx: null,
              fallback_pt: aPt,
            },
            secondAnchor: {
              entity_id: ent.id,
              kind: "bed_point",
              subpath_idx: null,
              node_idx: null,
              fallback_pt: bPt,
            },
            previewKind: "edge_length",
            entity: ent,
            label: `Aresta ${Math.hypot(dx, dy).toFixed(1)} mm`,
            highlightPts: [aPt, bPt],
            edgeOrient: orient,
          };
        }
      }
    }
  }

  return null;
}

function inferDraftDim(
  entities: RenderEntityDto[],
  targetA: DimHitTarget,
  targetB: DimHitTarget | null,
  cursorMm: Point2,
  shiftKey: boolean
): {
  kind: CanvasDimKind;
  a: DimAnchor;
  b: DimAnchor | null;
  valueMm: number;
  offsetPt: Point2;
} {
  if (!targetB) {
    if (targetA.isCircle && targetA.circleRadius != null) {
      const kind: CanvasDimKind = shiftKey ? "radius" : "diameter";
      const val = kind === "radius" ? targetA.circleRadius : targetA.circleRadius * 2;
      return { kind, a: targetA.anchor, b: null, valueMm: val, offsetPt: cursorMm };
    }
    if (targetA.previewKind === "object_width" || targetA.previewKind === "object_height") {
      const bb = targetA.entity.bbox;
      const w = bb ? bb.max_x - bb.min_x : 10;
      const h = bb ? bb.max_y - bb.min_y : 10;
      return {
        kind: targetA.previewKind,
        a: targetA.anchor,
        b: null,
        valueMm: targetA.previewKind === "object_height" ? h : w,
        offsetPt: cursorMm,
      };
    }
    const pa = resolveDimAnchorFront(entities, targetA.anchor);
    const pb = targetA.secondAnchor
      ? resolveDimAnchorFront(entities, targetA.secondAnchor)
      : pa;
    const len = Math.hypot(pb.x - pa.x, pb.y - pa.y);
    return {
      kind: "edge_length",
      a: { ...targetA.anchor, entity_id: targetA.entity.id },
      b: targetA.secondAnchor ? { ...targetA.secondAnchor, entity_id: targetA.entity.id } : null,
      valueMm: len,
      offsetPt: cursorMm,
    };
  }

  // 2 alvos selecionados
  if (
    targetA.entity.id === targetB.entity.id &&
    ((targetA.anchor.kind === "edge_left" && targetB.anchor.kind === "edge_right") ||
      (targetA.anchor.kind === "edge_right" && targetB.anchor.kind === "edge_left"))
  ) {
    const bb = targetA.entity.bbox;
    return {
      kind: "object_width",
      a: targetA.anchor,
      b: null,
      valueMm: bb ? bb.max_x - bb.min_x : 10,
      offsetPt: cursorMm,
    };
  }
  if (
    targetA.entity.id === targetB.entity.id &&
    ((targetA.anchor.kind === "edge_top" && targetB.anchor.kind === "edge_bottom") ||
      (targetA.anchor.kind === "edge_bottom" && targetB.anchor.kind === "edge_top"))
  ) {
    const bb = targetA.entity.bbox;
    return {
      kind: "object_height",
      a: targetA.anchor,
      b: null,
      valueMm: bb ? bb.max_y - bb.min_y : 10,
      offsetPt: cursorMm,
    };
  }

  const pa = resolveDimAnchorFront(entities, targetA.anchor);
  const pb = resolveDimAnchorFront(entities, targetB.anchor);
  const minX = Math.min(pa.x, pb.x);
  const maxX = Math.max(pa.x, pb.x);
  const minY = Math.min(pa.y, pb.y);
  const maxY = Math.max(pa.y, pb.y);
  const dx = Math.abs(pb.x - pa.x);
  const dy = Math.abs(pb.y - pa.y);

  let kind: CanvasDimKind;
  if (shiftKey) {
    kind = "distance_aligned";
  } else if (
    (targetA.edgeOrient === "v" || targetB.edgeOrient === "v") &&
    targetA.edgeOrient !== "h" &&
    targetB.edgeOrient !== "h" &&
    dx > 0.1
  ) {
    kind = "distance_x";
  } else if (
    (targetA.edgeOrient === "h" || targetB.edgeOrient === "h") &&
    targetA.edgeOrient !== "v" &&
    targetB.edgeOrient !== "v" &&
    dy > 0.1
  ) {
    kind = "distance_y";
  } else if ((cursorMm.y < minY - 2 || cursorMm.y > maxY + 2) && cursorMm.x >= minX - 18 && cursorMm.x <= maxX + 18 && dx > 0.1) {
    kind = "distance_x";
  } else if ((cursorMm.x < minX - 2 || cursorMm.x > maxX + 2) && cursorMm.y >= minY - 18 && cursorMm.y <= maxY + 18 && dy > 0.1) {
    kind = "distance_y";
  } else if (dx >= dy * 1.4 && dx > 0.1) {
    kind = "distance_x";
  } else if (dy >= dx * 1.4 && dy > 0.1) {
    kind = "distance_y";
  } else {
    kind = "distance_aligned";
  }

  const valueMm = kind === "distance_x" ? dx : kind === "distance_y" ? dy : Math.hypot(dx, dy);
  return {
    kind,
    a: targetA.anchor,
    b: targetB.anchor,
    valueMm,
    offsetPt: cursorMm,
  };
}

function drawArrowHead(ctx: CanvasRenderingContext2D, x: number, y: number, angle: number, size = 6.5) {
  ctx.save();
  ctx.translate(x, y);
  ctx.rotate(angle);
  ctx.beginPath();
  ctx.moveTo(0, 0);
  ctx.lineTo(-size, -size * 0.36);
  ctx.lineTo(-size, size * 0.36);
  ctx.closePath();
  ctx.fill();
  ctx.restore();
}

function evalCubic(p0: Point2, p1: Point2, p2: Point2, p3: Point2, t: number): Point2 {
  const mt = 1 - t;
  return {
    x: mt * mt * mt * p0.x + 3 * mt * mt * t * p1.x + 3 * mt * t * t * p2.x + t * t * t * p3.x,
    y: mt * mt * mt * p0.y + 3 * mt * mt * t * p1.y + 3 * mt * t * t * p2.y + t * t * t * p3.y,
  };
}

function pointToBezierSegmentDist(pt: Point2, a: BezierNode, b: BezierNode): { dist: number; t: number } {
  if (!a.handle_out && !b.handle_in) {
    return pointToSegmentDist(pt, a.pos, b.pos);
  }
  const c1 = a.handle_out ?? a.pos;
  const c2 = b.handle_in ?? b.pos;
  const STEPS = 24;
  let prev = a.pos;
  let bestDist = Infinity;
  let bestT = 0.5;
  for (let i = 1; i <= STEPS; i++) {
    const tNext = i / STEPS;
    const curr = evalCubic(a.pos, c1, c2, b.pos, tNext);
    const { dist, t: localT } = pointToSegmentDist(pt, prev, curr);
    if (dist < bestDist) {
      bestDist = dist;
      bestT = (i - 1 + localT) / STEPS;
    }
    prev = curr;
  }
  return { dist: bestDist, t: bestT };
}

function bendCubicThroughPoint(
  a: BezierNode,
  b: BezierNode,
  tRaw: number,
  target: Point2
): { handleOut: Point2; handleIn: Point2 } {
  const t = Math.max(0.15, Math.min(0.85, tRaw));
  const c1 = a.handle_out ?? lerpPt(a.pos, b.pos, 1 / 3);
  const c2 = b.handle_in ?? lerpPt(a.pos, b.pos, 2 / 3);
  const cur = evalCubic(a.pos, c1, c2, b.pos, t);
  const dx = target.x - cur.x;
  const dy = target.y - cur.y;
  const b1 = 3 * (1 - t) * (1 - t) * t;
  const b2 = 3 * (1 - t) * t * t;
  const denom = Math.max(1e-6, b1 * b1 + b2 * b2);
  return {
    handleOut: { x: c1.x + dx * (b1 / denom), y: c1.y + dy * (b1 / denom) },
    handleIn: { x: c2.x + dx * (b2 / denom), y: c2.y + dy * (b2 / denom) },
  };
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
        if (pointToSegmentDist(ptMm, sp.points[s], sp.points[(s + 1) % n]).dist <= toleranceMm) {
          return ent;
        }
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

function computeSinglePointSnap(
  ptMm: Point2,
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
  const tolMm = Math.max(2.0, 11.0 / scale);
  const exclude = new Set(excludeIds);
  let bestDist = tolMm;
  let best: SnapTarget | null = null;

  const tryPt = (target: Point2, kind: string, alignX?: number, alignY?: number) => {
    const d = Math.hypot(target.x - ptMm.x, target.y - ptMm.y);
    if (d <= bestDist) {
      bestDist = d;
      best = { dx: target.x - ptMm.x, dy: target.y - ptMm.y, point: target, kind, alignX, alignY };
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
    if (snap.nodes || snap.midpoints) {
      for (const sp of ent.subpaths) {
        const pts = sp.points;
        const limit = Math.min(pts.length, 64);
        for (let i = 0; i < limit; i++) {
          if (snap.nodes) tryPt(pts[i], "Ponto↔Ponto", pts[i].x, pts[i].y);
          if (snap.midpoints && (sp.closed || i + 1 < pts.length)) {
            const nxt = pts[(i + 1) % pts.length];
            const mid = { x: (pts[i].x + nxt.x) * 0.5, y: (pts[i].y + nxt.y) * 0.5 };
            tryPt(mid, "Ponto Médio");
          }
        }
      }
    }
  }

  if (snap.guides) {
    for (const g of guides) {
      if (g.axis === "x" && Math.abs(ptMm.x - g.posMm) <= tolMm) {
        tryPt({ x: g.posMm, y: ptMm.y }, "Guia", g.posMm, undefined);
      } else if (g.axis === "y" && Math.abs(ptMm.y - g.posMm) <= tolMm) {
        tryPt({ x: ptMm.x, y: g.posMm }, "Guia", undefined, g.posMm);
      }
    }
  }

  if (!best && snap.grid && gridStepMm >= 1) {
    const gx = Math.round(ptMm.x / gridStepMm) * gridStepMm;
    const gy = Math.round(ptMm.y / gridStepMm) * gridStepMm;
    tryPt({ x: gx, y: gy }, "Grade");
  }

  return best;
}

/// Real object-to-object magnetic snapping: aligns dragged corners/nodes/edges to neighbor nodes, edges, centers, or guides.
function computeSelectionMoveSnap(
  entities: RenderEntityDto[],
  selectedIds: number[],
  rawDx: number,
  rawDy: number,
  guides: GuideLine[],
  bedW: number,
  bedH: number,
  gridStepMm: number,
  scale: number,
  snap: SnapSettings
): SnapTarget | null {
  if (!snap.enabled) return null;
  const bb = combinedBBox(entities, selectedIds);
  if (!bb) return null;
  const tolMm = Math.max(2.0, 10.0 / scale);
  const selSet = new Set(selectedIds);

  const movedBb: BBox2 = {
    min_x: bb.min_x + rawDx,
    min_y: bb.min_y + rawDy,
    max_x: bb.max_x + rawDx,
    max_y: bb.max_y + rawDy,
  };

  // Build dragged feature points (corners + center + first vertices if compact)
  const dragPts: Point2[] = [
    { x: movedBb.min_x, y: movedBb.min_y },
    { x: movedBb.max_x, y: movedBb.min_y },
    { x: movedBb.max_x, y: movedBb.max_y },
    { x: movedBb.min_x, y: movedBb.max_y },
    { x: (movedBb.min_x + movedBb.max_x) * 0.5, y: (movedBb.min_y + movedBb.max_y) * 0.5 },
  ];
  for (const ent of entities) {
    if (!selSet.has(ent.id)) continue;
    for (const sp of ent.subpaths) {
      for (const p of sp.points.slice(0, 16)) {
        dragPts.push({ x: p.x + rawDx, y: p.y + rawDy });
      }
    }
  }

  // 1. Try exact point-to-point snap (snaps both X and Y simultaneously!)
  if (snap.nodes || snap.centers) {
    let bestPtDist = tolMm;
    let bestPtSnap: SnapTarget | null = null;
    const targetPts: Array<{ p: Point2; kind: string }> = [];
    if (snap.origin) {
      targetPts.push({ p: { x: 0, y: 0 }, kind: "Origem" });
      targetPts.push({ p: { x: bedW * 0.5, y: bedH * 0.5 }, kind: "Centro Mesa" });
    }
    for (const ent of entities) {
      if (!ent.visible || selSet.has(ent.id)) continue;
      if (snap.centers && ent.bbox) {
        targetPts.push({
          p: { x: (ent.bbox.min_x + ent.bbox.max_x) * 0.5, y: (ent.bbox.min_y + ent.bbox.max_y) * 0.5 },
          kind: "Centro↔Centro",
        });
      }
      if (snap.nodes) {
        for (const sp of ent.subpaths) {
          for (const p of sp.points.slice(0, 48)) {
            targetPts.push({ p, kind: "Ponto↔Ponto" });
          }
        }
      }
    }

    for (const dp of dragPts) {
      for (const tp of targetPts) {
        const d = Math.hypot(tp.p.x - dp.x, tp.p.y - dp.y);
        if (d <= bestPtDist) {
          bestPtDist = d;
          bestPtSnap = {
            dx: tp.p.x - dp.x,
            dy: tp.p.y - dp.y,
            point: tp.p,
            kind: tp.kind,
            alignX: tp.p.x,
            alignY: tp.p.y,
          };
        }
      }
    }
    if (bestPtSnap) return bestPtSnap;
  }

  // 2. Orthogonal Line-to-Line / Edge-to-Edge & Guide snapping (independent X & Y axes!)
  const dragXs = [movedBb.min_x, (movedBb.min_x + movedBb.max_x) * 0.5, movedBb.max_x];
  const dragYs = [movedBb.min_y, (movedBb.min_y + movedBb.max_y) * 0.5, movedBb.max_y];

  const refXs: Array<{ v: number; kind: string }> = [];
  const refYs: Array<{ v: number; kind: string }> = [];

  if (snap.origin) {
    refXs.push({ v: 0, kind: "Origem X" }, { v: bedW * 0.5, kind: "Centro Mesa" }, { v: bedW, kind: "Borda Mesa" });
    refYs.push({ v: 0, kind: "Origem Y" }, { v: bedH * 0.5, kind: "Centro Mesa" }, { v: bedH, kind: "Borda Mesa" });
  }
  if (snap.guides) {
    for (const g of guides) {
      if (g.axis === "x") refXs.push({ v: g.posMm, kind: "Guia" });
      else refYs.push({ v: g.posMm, kind: "Guia" });
    }
  }
  if (snap.edges) {
    for (const ent of entities) {
      if (!ent.visible || selSet.has(ent.id) || !ent.bbox) continue;
      refXs.push(
        { v: ent.bbox.min_x, kind: "Linha↔Linha" },
        { v: (ent.bbox.min_x + ent.bbox.max_x) * 0.5, kind: "Centro X" },
        { v: ent.bbox.max_x, kind: "Linha↔Linha" }
      );
      refYs.push(
        { v: ent.bbox.min_y, kind: "Linha↔Linha" },
        { v: (ent.bbox.min_y + ent.bbox.max_y) * 0.5, kind: "Centro Y" },
        { v: ent.bbox.max_y, kind: "Linha↔Linha" }
      );
    }
  }

  let bestXDelta = 0;
  let bestXDist = tolMm;
  let alignX: number | undefined;
  let kindX = "";

  for (const dxVal of dragXs) {
    for (const rx of refXs) {
      const dist = Math.abs(rx.v - dxVal);
      if (dist <= bestXDist) {
        bestXDist = dist;
        bestXDelta = rx.v - dxVal;
        alignX = rx.v;
        kindX = rx.kind;
      }
    }
  }

  let bestYDelta = 0;
  let bestYDist = tolMm;
  let alignY: number | undefined;
  let kindY = "";

  for (const dyVal of dragYs) {
    for (const ry of refYs) {
      const dist = Math.abs(ry.v - dyVal);
      if (dist <= bestYDist) {
        bestYDist = dist;
        bestYDelta = ry.v - dyVal;
        alignY = ry.v;
        kindY = ry.kind;
      }
    }
  }

  if (alignX !== undefined || alignY !== undefined) {
    return {
      dx: bestXDelta,
      dy: bestYDelta,
      point: {
        x: alignX ?? (movedBb.min_x + movedBb.max_x) * 0.5,
        y: alignY ?? (movedBb.min_y + movedBb.max_y) * 0.5,
      },
      kind: kindX || kindY,
      alignX,
      alignY,
    };
  }

  if (snap.grid && gridStepMm >= 1) {
    const gx = Math.round(movedBb.min_x / gridStepMm) * gridStepMm;
    const gy = Math.round(movedBb.min_y / gridStepMm) * gridStepMm;
    if (Math.hypot(gx - movedBb.min_x, gy - movedBb.min_y) <= tolMm) {
      return {
        dx: gx - movedBb.min_x,
        dy: gy - movedBb.min_y,
        point: { x: gx, y: gy },
        kind: "Grade",
      };
    }
  }

  return null;
}

function drawCurvedRotateArrow(ctx: CanvasRenderingContext2D, cx: number, cy: number, quadAngle: number, hovered: boolean) {
  ctx.save();
  ctx.translate(cx, cy);
  ctx.rotate(quadAngle);
  ctx.strokeStyle = hovered ? "#FFD038" : "#F5B800";
  ctx.lineWidth = hovered ? 2.2 : 1.6;
  ctx.beginPath();
  ctx.arc(0, 0, 7, -0.9, 0.9);
  ctx.stroke();
  // Arrow tips
  ctx.fillStyle = hovered ? "#FFD038" : "#F5B800";
  ctx.beginPath();
  ctx.arc(4.3, -5.5, 2.1, 0, Math.PI * 2);
  ctx.arc(4.3, 5.5, 2.1, 0, Math.PI * 2);
  ctx.fill();
  ctx.restore();
}

function computeCornerHandles(
  bb: BBox2,
  radii: [number, number, number, number],
  viewport: Viewport
): Array<{ cornerIdx: 0 | 1 | 2 | 3; vx: number; vy: number; hx: number; hy: number; rMm: number }> {
  const sx0 = bb.min_x * viewport.scale + viewport.offsetX;
  const sy0 = bb.min_y * viewport.scale + viewport.offsetY;
  const sx1 = bb.max_x * viewport.scale + viewport.offsetX;
  const sy1 = bb.max_y * viewport.scale + viewport.offsetY;
  const maxInsetPx = Math.max(12, Math.min(sx1 - sx0, sy1 - sy0) * 0.44);
  const dirs: Array<[0 | 1 | 2 | 3, number, number, number, number]> = [
    [0, sx0, sy0, 1, 1],   // TL
    [1, sx1, sy0, -1, 1],  // TR
    [2, sx1, sy1, -1, -1], // BR
    [3, sx0, sy1, 1, -1],  // BL
  ];
  return dirs.map(([cornerIdx, vx, vy, dx, dy]) => {
    const rMm = Math.max(0, radii[cornerIdx] ?? 0);
    const insetPx = Math.max(12, Math.min(maxInsetPx, rMm * viewport.scale));
    return {
      cornerIdx,
      vx,
      vy,
      hx: vx + dx * insetPx,
      hy: vy + dy * insetPx,
      rMm,
    };
  });
}

function computeUniversalFilletHandles(
  ent: RenderEntityDto,
  viewport: Viewport
): Array<{
  spIdx: number;
  nodeIdx: number;
  vxMm: number;
  vyMm: number;
  vx: number;
  vy: number;
  hx: number;
  hy: number;
  ux: number;
  uy: number;
  maxRadiusMm: number;
}> {
  const bez = ent.bezier_subpaths;
  if (!bez) return [];
  const handles: Array<{
    spIdx: number;
    nodeIdx: number;
    vxMm: number;
    vyMm: number;
    vx: number;
    vy: number;
    hx: number;
    hy: number;
    ux: number;
    uy: number;
    maxRadiusMm: number;
  }> = [];
  for (let spIdx = 0; spIdx < bez.length; spIdx++) {
    const sp = bez[spIdx];
    const n = sp.nodes.length;
    if (n < 3) continue;
    for (let i = 0; i < n; i++) {
      if (handles.length >= 16) break;
      if (!sp.closed && (i === 0 || i === n - 1)) continue;
      const curr = sp.nodes[i];
      if (curr.handle_in || curr.handle_out) continue;
      const prev = sp.nodes[(i - 1 + n) % n];
      const next = sp.nodes[(i + 1) % n];
      if (prev.handle_out || next.handle_in) continue;
      const vpx = prev.pos.x - curr.pos.x;
      const vpy = prev.pos.y - curr.pos.y;
      const vnx = next.pos.x - curr.pos.x;
      const vny = next.pos.y - curr.pos.y;
      const lp = Math.hypot(vpx, vpy);
      const ln = Math.hypot(vnx, vny);
      if (lp < 1.0 || ln < 1.0) continue;
      const upx = vpx / lp;
      const upy = vpy / lp;
      const unx = vnx / ln;
      const uny = vny / ln;
      const dot = Math.max(-1, Math.min(1, upx * unx + upy * uny));
      const theta = Math.acos(dot);
      if (theta < 0.08 || theta > Math.PI - 0.08) continue;
      const bx = upx + unx;
      const by = upy + uny;
      const bl = Math.hypot(bx, by);
      if (bl < 1e-5) continue;
      const ux = bx / bl;
      const uy = by / bl;
      const maxRadiusMm = Math.min(lp, ln) * 0.45 * Math.tan(theta * 0.5);
      const vx = curr.pos.x * viewport.scale + viewport.offsetX;
      const vy = curr.pos.y * viewport.scale + viewport.offsetY;
      handles.push({
        spIdx,
        nodeIdx: i,
        vxMm: curr.pos.x,
        vyMm: curr.pos.y,
        vx,
        vy,
        hx: vx + ux * 14,
        hy: vy + uy * 14,
        ux,
        uy,
        maxRadiusMm,
      });
    }
  }
  return handles;
}

function drawRoundedRectPathPx(
  ctx: CanvasRenderingContext2D,
  x: number,
  y: number,
  w: number,
  h: number,
  radiiPx: [number, number, number, number]
) {
  const maxR = Math.max(0, Math.min(w, h) * 0.5);
  const [tl, tr, br, bl] = radiiPx.map((r) => Math.max(0, Math.min(maxR, r))) as [
    number,
    number,
    number,
    number,
  ];
  ctx.beginPath();
  ctx.moveTo(x + tl, y);
  ctx.lineTo(x + w - tr, y);
  if (tr > 0) ctx.arcTo(x + w, y, x + w, y + tr, tr);
  ctx.lineTo(x + w, y + h - br);
  if (br > 0) ctx.arcTo(x + w, y + h, x + w - br, y + h, br);
  ctx.lineTo(x + bl, y + h);
  if (bl > 0) ctx.arcTo(x, y + h, x, y + h - bl, bl);
  ctx.lineTo(x, y + tl);
  if (tl > 0) ctx.arcTo(x, y, x + tl, y, tl);
  ctx.closePath();
}

function segmentIntersectsAABB(
  a: Point2,
  b: Point2,
  minX: number,
  minY: number,
  maxX: number,
  maxY: number
): boolean {
  const dx = b.x - a.x;
  const dy = b.y - a.y;
  let t0 = 0;
  let t1 = 1;
  const clip = (p: number, q: number): boolean => {
    if (Math.abs(p) <= 1e-12) return q >= 0;
    const r = q / p;
    if (p < 0) {
      if (r > t1) return false;
      if (r > t0) t0 = r;
    } else {
      if (r < t0) return false;
      if (r < t1) t1 = r;
    }
    return true;
  };
  return (
    clip(-dx, a.x - minX) &&
    clip(dx, maxX - a.x) &&
    clip(-dy, a.y - minY) &&
    clip(dy, maxY - a.y) &&
    t0 <= t1
  );
}

function entityIntersectsBox(
  ent: RenderEntityDto,
  minX: number,
  minY: number,
  maxX: number,
  maxY: number
): boolean {
  for (const sp of ent.subpaths) {
    const n = sp.points.length;
    if (n === 0) continue;
    if (n === 1) {
      const p = sp.points[0];
      if (p.x >= minX && p.x <= maxX && p.y >= minY && p.y <= maxY) return true;
      continue;
    }
    const segCount = sp.closed ? n : n - 1;
    for (let i = 0; i < segCount; i++) {
      if (segmentIntersectsAABB(sp.points[i], sp.points[(i + 1) % n], minX, minY, maxX, maxY)) {
        return true;
      }
    }
  }
  return false;
}

export function VectorCanvas(props: Props) {
  const containerRef = useRef<HTMLDivElement | null>(null);
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const lastCursorPxRef = useRef<Point2>({ x: 180, y: 140 });
  const rasterCacheRef = useRef<Map<string, HTMLImageElement>>(new Map());
  const [rasterRev, setRasterRev] = useState(0);
  const [viewport, setViewport] = useState<Viewport>({ scale: 0.65, offsetX: 80, offsetY: 60 });
  const [rotateMode, setRotateMode] = useState(false);
  const [customPivot, setCustomPivot] = useState<Point2 | null>(null);
  const [spaceDown, setSpaceDown] = useState(false);
  const [liveSnap, setLiveSnap] = useState<SnapTarget | null>(null);
  const [contextMenu, setContextMenu] = useState<ContextMenuState | null>(null);
  const [hoverInfo, setHoverInfo] = useState<{
    kind:
      | "rotate"
      | "skew"
      | "pivot"
      | "resize"
      | "guide_x"
      | "guide_y"
      | "node"
      | "handle"
      | "corner_radius"
      | null;
    handleId?: HandleId;
    cornerIdx?: 0 | 1 | 2 | 3;
    guideId?: string;
    label?: string;
  }>({ kind: null });

  // Active Bezier Pen draft nodes (`activeTool === "bezier"`)
  const [bezierDraft, setBezierDraft] = useState<BezierNode[]>([]);
  const [bezierPreviewHandle, setBezierPreviewHandle] = useState<Point2 | null>(null);
  const [bezierCursorMm, setBezierCursorMm] = useState<Point2 | null>(null);

  type DragState =
    | { mode: "pan"; lastPx: Point2 }
    | { mode: "move"; startMm: Point2; currMm: Point2; didMove: boolean }
    | {
        mode: "draw" | "marquee" | "zoom_box";
        startPx: Point2;
        currPx: Point2;
        startMm: Point2;
        currMm: Point2;
        constrain?: boolean;
      }
    | { mode: "freehand"; points: Point2[] }
    | { mode: "bezier_pull"; anchorIdx: number }
    | { mode: "bezier_close_pull" }
    | { mode: "resize"; handle: HandleId; origBb: BBox2; currBb: BBox2 }
    | { mode: "rotate"; pivot: Point2; startAngle: number; deltaDeg: number }
    | { mode: "skew"; edge: "n" | "s" | "e" | "w"; pivot: Point2; origBb: BBox2; skewXDeg: number; skewYDeg: number }
    | { mode: "pivot"; pivot: Point2 }
    | { mode: "new_guide"; axis: "x" | "y"; posMm: number }
    | { mode: "move_guide"; guideId: string; axis: "x" | "y"; posMm: number; cursorPx: Point2 }
    | { mode: "drag_node"; subpathIdx: number; nodeIdx: number; startPos: Point2; currPos: Point2 }
    | { mode: "drag_handle"; subpathIdx: number; nodeIdx: number; isOut: boolean; currPos: Point2 }
    | {
        mode: "drag_segment";
        subpathIdx: number;
        segIdx: number;
        t: number;
        startMm: Point2;
        handleOut: Point2;
        handleIn: Point2;
        didMove: boolean;
      }
    | {
        mode: "corner_radius";
        entityId: number;
        cornerIdx: 0 | 1 | 2 | 3;
        origRadii: [number, number, number, number];
        currRadii: [number, number, number, number];
        singleCorner: boolean;
        bbox: BBox2;
      }
    | {
        mode: "fillet_corner";
        entityId: number;
        spIdx: number;
        nodeIdx: number;
        vxMm: number;
        vyMm: number;
        ux: number;
        uy: number;
        currRadius: number;
        maxRadius: number;
        singleCorner: boolean;
      }
    | {
        mode: "node_marquee";
        startPx: Point2;
        currPx: Point2;
        startMm: Point2;
        currMm: Point2;
        shift: boolean;
      }
    | { mode: "drag_dim"; dimId: number; offsetPt: Point2; didMove: boolean };

  const [drag, setDrag] = useState<DragState | null>(null);
  const [threePtDraft, setThreePtDraft] = useState<{
    p1: Point2;
    p2: Point2 | null;
    cursor: Point2;
  } | null>(null);
  const [selectedNodeKeys, setSelectedNodeKeys] = useState<string[]>([]);
  const [showSimRapids, setShowSimRapids] = useState(true);
  const [showSimOrder, setShowSimOrder] = useState(true);
  const [dimFirstPt, setDimFirstPt] = useState<number | null>(null);
  const [dimHoverTarget, setDimHoverTarget] = useState<DimHitTarget | null>(null);
  const [dimDraft, setDimDraft] = useState<
    | { stage: "picked_one"; targetA: DimHitTarget; cursorMm: Point2; shiftKey: boolean }
    | { stage: "picked_two"; targetA: DimHitTarget; targetB: DimHitTarget; cursorMm: Point2; shiftKey: boolean }
    | null
  >(null);
  const [selectedDimId, setSelectedDimId] = useState<number | null>(null);
  const [hoverDimId, setHoverDimId] = useState<number | null>(null);
  const [dimCursorMm, setDimCursorMm] = useState<Point2 | null>(null);
  const [dimBanner, setDimBanner] = useState<string | null>(null);
  const [measurePts, setMeasurePts] = useState<{ p1: Point2 | null; p2: Point2 | null; locked: boolean }>({
    p1: null,
    p2: null,
    locked: false,
  });
  const [inlineDimEdit, setInlineDimEdit] = useState<{
    dimId: number | null;
    kind: CanvasDimKind | null;
    a: DimAnchor | null;
    b: DimAnchor | null;
    offsetPt: Point2 | null;
    measuredMm?: number;
    referenceOnly?: boolean;
    expr: string;
    xPx: number;
    yPx: number;
  } | null>(null);
  const dimHitBoxesRef = useRef<
    Array<{
      dimId: number;
      expr: string;
      kind: CanvasDimKind;
      a: DimAnchor;
      b: DimAnchor | null;
      offsetPt: Point2;
      referenceOnly: boolean;
      isSketchDim?: boolean;
      x: number;
      y: number;
      w: number;
      h: number;
    }>
  >([]);

  useEffect(() => {
    setSelectedNodeKeys([]);
  }, [props.entityNodes?.entity_id, props.activeTool]);

  useEffect(() => {
    props.onDimensionBusyChange?.(Boolean(dimDraft || inlineDimEdit));
  }, [dimDraft, inlineDimEdit, props]);

  useEffect(() => {
    if (!dimBanner) return;
    const t = window.setTimeout(() => setDimBanner(null), 3800);
    return () => window.clearTimeout(t);
  }, [dimBanner]);

  useEffect(() => {
    if (props.activeTool !== "dimension") {
      setDimFirstPt(null);
      setDimDraft(null);
      setDimHoverTarget(null);
      setDimCursorMm(null);
      setHoverDimId(null);
    }
    if (props.activeTool !== "measure") {
      setMeasurePts({ p1: null, p2: null, locked: false });
    }
    if (props.activeTool !== "rect3pt" && props.activeTool !== "ellipse3pt") {
      setThreePtDraft(null);
    }
  }, [props.activeTool]);

  useEffect(() => {
    setRotateMode(false);
    setCustomPivot(null);
  }, [props.selectedIds.join(",")]);

  useEffect(() => {
    if (props.focusCanvasTrigger > 0) {
      canvasRef.current?.focus({ preventScroll: true });
    }
  }, [props.focusCanvasTrigger]);

  useEffect(() => {
    props.onBezierDraftActiveChange(bezierDraft.length >= 2);
  }, [bezierDraft.length, props.onBezierDraftActiveChange]);

  useEffect(() => {
    if (props.activeTool !== "bezier") {
      setBezierDraft([]);
      setBezierPreviewHandle(null);
      setBezierCursorMm(null);
    }
  }, [props.activeTool]);

  const inlineInputRef = useRef<HTMLInputElement | null>(null);
  const inlineEditKey = inlineDimEdit
    ? `${inlineDimEdit.dimId ?? "new"}:${inlineDimEdit.xPx}:${inlineDimEdit.yPx}`
    : "";

  useEffect(() => {
    if (inlineDimEdit && inlineInputRef.current) {
      inlineInputRef.current.focus();
      inlineInputRef.current.select();
    }
  }, [inlineEditKey]);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const tgt = e.target as HTMLElement | null;
      const inInput =
        tgt &&
        (tgt.tagName === "INPUT" ||
          tgt.tagName === "TEXTAREA" ||
          tgt.tagName === "SELECT" ||
          tgt.isContentEditable);
      if (e.code === "Space" && !inInput) setSpaceDown(true);
      if (!inInput && selectedDimId != null && (e.key === "Delete" || e.key === "Backspace")) {
        e.preventDefault();
        e.stopPropagation();
        props.onDeleteCanvasDimension(selectedDimId);
        setSelectedDimId(null);
        return;
      }
      if (e.key === "Escape") {
        if (dimDraft) {
          setDimDraft(null);
          return;
        }
        if (inlineDimEdit) {
          setInlineDimEdit(null);
          return;
        }
        if (selectedDimId != null) {
          setSelectedDimId(null);
        }
      }
      if (props.activeTool === "bezier" && e.key === "Enter" && bezierDraft.length >= 2) {
        e.preventDefault();
        e.stopPropagation();
        props.onCreateBezier([{ nodes: bezierDraft, closed: false }]);
        setBezierDraft([]);
        setBezierPreviewHandle(null);
        setBezierCursorMm(null);
      }
      if (props.activeTool === "bezier" && e.key === "Escape") {
        setBezierDraft([]);
        setBezierPreviewHandle(null);
        setBezierCursorMm(null);
      }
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
  }, [bezierDraft, dimDraft, inlineDimEdit, props, selectedDimId]);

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

    // Bed origin crosshair + subtle BeeWorks hex marker
    ctx.strokeStyle = "#F5B800";
    ctx.lineWidth = 1.4;
    ctx.beginPath();
    ctx.moveTo(bx - 8, by);
    ctx.lineTo(bx + 10, by);
    ctx.moveTo(bx, by - 8);
    ctx.lineTo(bx, by + 10);
    ctx.stroke();
    ctx.beginPath();
    for (let i = 0; i < 6; i++) {
      const a = (i / 6) * Math.PI * 2 - Math.PI / 6;
      const hx = bx + Math.cos(a) * 5.2;
      const hy = by + Math.sin(a) * 5.2;
      if (i === 0) ctx.moveTo(hx, hy);
      else ctx.lineTo(hx, hy);
    }
    ctx.closePath();
    ctx.fillStyle = "rgba(245, 184, 0, 0.16)";
    ctx.fill();
    ctx.stroke();

    // Guide lines (existing + moving/new)
    if (props.showGuides) {
      ctx.save();
      for (const g of props.guides) {
        const beingMoved = drag?.mode === "move_guide" && drag.guideId === g.id;
        const pos = beingMoved ? drag.posMm : g.posMm;
        const isHovered = hoverInfo.guideId === g.id || beingMoved;
        ctx.strokeStyle = isHovered ? "#FFD038" : "#38BDF8";
        ctx.lineWidth = isHovered ? 1.6 : 1;
        ctx.setLineDash([5, 4]);
        ctx.beginPath();
        if (g.axis === "x") {
          const sx = toX(pos);
          ctx.moveTo(sx, 0);
          ctx.lineTo(sx, height);
        } else {
          const sy = toY(pos);
          ctx.moveTo(0, sy);
          ctx.lineTo(width, sy);
        }
        ctx.stroke();
      }
      if (drag?.mode === "new_guide") {
        ctx.strokeStyle = "#FFD038";
        ctx.lineWidth = 1.6;
        ctx.setLineDash([5, 4]);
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

    // Entities + 60 FPS Live Transform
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
        return { x: drag.pivot.x + lx * c - ly * s, y: drag.pivot.y + lx * s + ly * c };
      }
      if (drag.mode === "skew") {
        const tx = Math.tan((drag.skewXDeg * Math.PI) / 180);
        const ty = Math.tan((drag.skewYDeg * Math.PI) / 180);
        const lx = p.x - drag.pivot.x;
        const ly = p.y - drag.pivot.y;
        return { x: drag.pivot.x + lx + ly * tx, y: drag.pivot.y + ly + lx * ty };
      }
      return p;
    };

    const layerOutputMap = new Map<number, boolean>(
      props.layers.map((l) => [l.id, l.params.is_output])
    );

    for (const r of props.rasters ?? []) {
      if (!r.preview_png_base64) continue;
      const cacheKey = `${r.id}:${r.preview_png_base64.length}:${r.preview_png_base64.slice(0, 24)}`;
      let img = rasterCacheRef.current.get(cacheKey);
      if (!img) {
        img = new Image();
        img.onload = () => setRasterRev((v) => v + 1);
        img.src = `data:image/png;base64,${r.preview_png_base64}`;
        rasterCacheRef.current.set(cacheKey, img);
      }
      if (img.complete && img.naturalWidth > 0) {
        const isOut = layerOutputMap.get(r.layer_id) ?? true;
        ctx.save();
        ctx.imageSmoothingEnabled = false;
        ctx.globalAlpha = isOut ? 0.92 : 0.35;
        ctx.drawImage(
          img,
          toX(r.origin_x_mm),
          toY(r.origin_y_mm),
          r.width_mm * viewport.scale,
          r.height_mm * viewport.scale
        );
        ctx.strokeStyle = "#38BDF8";
        ctx.lineWidth = 1;
        ctx.setLineDash([4, 3]);
        ctx.strokeRect(
          toX(r.origin_x_mm),
          toY(r.origin_y_mm),
          r.width_mm * viewport.scale,
          r.height_mm * viewport.scale
        );
        ctx.restore();
      }
    }

    for (const ent of props.entities) {
      if (!ent.visible) continue;
      if (props.activeTool === "shape" && props.entityNodes?.entity_id === ent.id) continue;
      if (drag?.mode === "corner_radius" && drag.entityId === ent.id) continue;
      const isSelected = selSet.has(ent.id);
      const isOutput = layerOutputMap.get(ent.layer_id) ?? true;
      const isConstr = Boolean(ent.is_construction);
      ctx.save();
      ctx.strokeStyle = isSelected ? "#FFD038" : isConstr ? "#A3A8B3" : ent.color_hex;
      ctx.lineWidth = isSelected ? 2.1 : isConstr ? 1.1 : 1.4;
      ctx.lineJoin = "round";
      ctx.lineCap = "round";
      if (isConstr) {
        ctx.globalAlpha = isSelected ? 0.9 : 0.72;
        ctx.setLineDash([8, 4, 2, 4]);
      } else if (!isOutput) {
        ctx.globalAlpha = isSelected ? 0.55 : 0.32;
        ctx.setLineDash([6, 4]);
      }

      const bezierSps = ent.bezier_subpaths;
      if (bezierSps && bezierSps.length > 0) {
        for (const sp of bezierSps) {
          const n = sp.nodes.length;
          if (n < 2) continue;
          const nodes = isSelected
            ? sp.nodes.map((node) => ({
                ...node,
                pos: mapSelectedPoint(node.pos),
                handle_in: node.handle_in ? mapSelectedPoint(node.handle_in) : null,
                handle_out: node.handle_out ? mapSelectedPoint(node.handle_out) : null,
              }))
            : sp.nodes;
          ctx.beginPath();
          ctx.moveTo(toX(nodes[0].pos.x), toY(nodes[0].pos.y));
          const segCount = sp.closed ? n : n - 1;
          for (let i = 0; i < segCount; i++) {
            const a = nodes[i];
            const b = nodes[(i + 1) % n];
            if (a.handle_out || b.handle_in) {
              const c1 = a.handle_out ?? a.pos;
              const c2 = b.handle_in ?? b.pos;
              ctx.bezierCurveTo(
                toX(c1.x),
                toY(c1.y),
                toX(c2.x),
                toY(c2.y),
                toX(b.pos.x),
                toY(b.pos.y)
              );
            } else {
              ctx.lineTo(toX(b.pos.x), toY(b.pos.y));
            }
          }
          if (sp.closed) ctx.closePath();
          ctx.stroke();
        }
      } else {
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
        }
      }
      ctx.restore();
    }

    // Live interactive corner radius preview at 60 FPS
    if (drag?.mode === "corner_radius") {
      const bb = drag.bbox;
      const x = toX(bb.min_x);
      const y = toY(bb.min_y);
      const w = (bb.max_x - bb.min_x) * viewport.scale;
      const h = (bb.max_y - bb.min_y) * viewport.scale;
      const radiiPx: [number, number, number, number] = [
        drag.currRadii[0] * viewport.scale,
        drag.currRadii[1] * viewport.scale,
        drag.currRadii[2] * viewport.scale,
        drag.currRadii[3] * viewport.scale,
      ];
      ctx.save();
      ctx.strokeStyle = "#FFD038";
      ctx.lineWidth = 2.1;
      drawRoundedRectPathPx(ctx, x, y, w, h, radiiPx);
      ctx.stroke();
      ctx.restore();
    }

    // F10 Interactive Bezier Nodes & Control Handles Overlay
    if (props.activeTool === "shape" && props.entityNodes) {
      props.entityNodes.subpaths.forEach((sp, spIdx) => {
        const nCount = sp.nodes.length;
        const getN = (idx: number): BezierNode => {
          const base = sp.nodes[idx];
          const key = `${spIdx}:${idx}`;
          const draggedNodeMoved =
            drag?.mode === "drag_node" &&
            ((drag.subpathIdx === spIdx && drag.nodeIdx === idx) ||
              (selectedNodeKeys.includes(`${drag.subpathIdx}:${drag.nodeIdx}`) &&
                selectedNodeKeys.includes(key)));
          if (drag?.mode === "drag_node" && draggedNodeMoved) {
            const dx = drag.currPos.x - drag.startPos.x;
            const dy = drag.currPos.y - drag.startPos.y;
            return {
              ...base,
              pos: { x: base.pos.x + dx, y: base.pos.y + dy },
              handle_in: base.handle_in ? { x: base.handle_in.x + dx, y: base.handle_in.y + dy } : null,
              handle_out: base.handle_out ? { x: base.handle_out.x + dx, y: base.handle_out.y + dy } : null,
            };
          }
          if (drag?.mode === "drag_handle" && drag.subpathIdx === spIdx && drag.nodeIdx === idx) {
            return {
              ...base,
              handle_out: drag.isOut ? drag.currPos : base.handle_out,
              handle_in: !drag.isOut ? drag.currPos : base.handle_in,
            };
          }
          if (drag?.mode === "drag_segment" && drag.subpathIdx === spIdx && nCount >= 2) {
            const nextIdx = (drag.segIdx + 1) % nCount;
            if (idx === drag.segIdx) {
              return { ...base, handle_out: drag.handleOut };
            }
            if (idx === nextIdx) {
              return { ...base, handle_in: drag.handleIn };
            }
          }
          return base;
        };

        const segCount = sp.closed ? nCount : Math.max(0, nCount - 1);
        for (let s = 0; s < segCount; s++) {
          const a = getN(s);
          const b = getN((s + 1) % nCount);
          const isSegSel =
            props.selectedSegment?.entityId === props.entityNodes?.entity_id &&
            props.selectedSegment?.subpathIdx === spIdx &&
            props.selectedSegment?.segIdx === s;
          ctx.strokeStyle = isSegSel ? "#38BDF8" : "#F5B800";
          ctx.lineWidth = isSegSel ? 2.6 : 1.6;
          ctx.beginPath();
          ctx.moveTo(toX(a.pos.x), toY(a.pos.y));
          if (a.handle_out || b.handle_in) {
            const c1 = a.handle_out ?? a.pos;
            const c2 = b.handle_in ?? b.pos;
            ctx.bezierCurveTo(toX(c1.x), toY(c1.y), toX(c2.x), toY(c2.y), toX(b.pos.x), toY(b.pos.y));
          } else {
            ctx.lineTo(toX(b.pos.x), toY(b.pos.y));
          }
          ctx.stroke();

          if (isSegSel) {
            const midPt = evalCubic(a.pos, a.handle_out ?? a.pos, b.handle_in ?? b.pos, b.pos, 0.5);
            ctx.fillStyle = "#38BDF8";
            ctx.beginPath();
            ctx.arc(toX(midPt.x), toY(midPt.y), 3, 0, Math.PI * 2);
            ctx.fill();
          }
        }

        // Collect all Corel-style visible handles (selected node + adjacent handles + selected segment handles)
        const visibleHandles: Array<{ anchor: Point2; handle: Point2 }> = [];
        const selNode = props.selectedNodeRef;
        const selSeg = props.selectedSegment;
        if (selNode && selNode.entityId === props.entityNodes?.entity_id && selNode.subpathIdx === spIdx) {
          const selIdx = selNode.nodeIdx;
          if (selIdx >= 0 && selIdx < nCount) {
            const curN = getN(selIdx);
            if (curN.handle_in) visibleHandles.push({ anchor: curN.pos, handle: curN.handle_in });
            if (curN.handle_out) visibleHandles.push({ anchor: curN.pos, handle: curN.handle_out });
            if (sp.closed || selIdx > 0) {
              const prevN = getN((selIdx - 1 + nCount) % nCount);
              if (prevN.handle_out) visibleHandles.push({ anchor: prevN.pos, handle: prevN.handle_out });
            }
            if (sp.closed || selIdx + 1 < nCount) {
              const nextN = getN((selIdx + 1) % nCount);
              if (nextN.handle_in) visibleHandles.push({ anchor: nextN.pos, handle: nextN.handle_in });
            }
          }
        }
        if (
          selSeg &&
          selSeg.entityId === props.entityNodes?.entity_id &&
          selSeg.subpathIdx === spIdx &&
          nCount >= 2
        ) {
          const sIdx = selSeg.segIdx;
          if (sIdx >= 0 && sIdx < segCount) {
            const sa = getN(sIdx);
            const sb = getN((sIdx + 1) % nCount);
            if (sa.handle_out) visibleHandles.push({ anchor: sa.pos, handle: sa.handle_out });
            if (sb.handle_in) visibleHandles.push({ anchor: sb.pos, handle: sb.handle_in });
          }
        }

        if (visibleHandles.length > 0) {
          ctx.save();
          ctx.strokeStyle = "#38BDF8";
          ctx.lineWidth = 1.2;
          ctx.setLineDash([3, 2]);
          for (const vh of visibleHandles) {
            ctx.beginPath();
            ctx.moveTo(toX(vh.anchor.x), toY(vh.anchor.y));
            ctx.lineTo(toX(vh.handle.x), toY(vh.handle.y));
            ctx.stroke();
          }
          ctx.restore();
          for (const vh of visibleHandles) {
            ctx.fillStyle = "#38BDF8";
            ctx.strokeStyle = "#0D0E10";
            ctx.lineWidth = 1.2;
            ctx.beginPath();
            ctx.arc(toX(vh.handle.x), toY(vh.handle.y), 4.2, 0, Math.PI * 2);
            ctx.fill();
            ctx.stroke();
          }
        }

        // Draw nodes
        for (let ni = 0; ni < nCount; ni++) {
          const n = getN(ni);
          const isNodeSel =
            (props.selectedNodeRef?.entityId === props.entityNodes?.entity_id &&
              props.selectedNodeRef?.subpathIdx === spIdx &&
              props.selectedNodeRef?.nodeIdx === ni) ||
            selectedNodeKeys.includes(`${spIdx}:${ni}`);

          const nx = toX(n.pos.x);
          const ny = toY(n.pos.y);
          ctx.fillStyle = isNodeSel ? "#FFD038" : ni === 0 && sp.closed ? "#2DD4BF" : "#38BDF8";
          ctx.strokeStyle = "#0D0E10";
          ctx.lineWidth = 1.2;
          if (n.node_type === "Cusp") {
            ctx.fillRect(nx - 4, ny - 4, 8, 8);
            ctx.strokeRect(nx - 4, ny - 4, 8, 8);
          } else {
            ctx.beginPath();
            ctx.arc(nx, ny, 4.5, 0, Math.PI * 2);
            ctx.fill();
            ctx.stroke();
          }
        }
      });
    }

    // Active Bezier Pen Draft (`activeTool === "bezier"`)
    if (props.activeTool === "bezier" && bezierDraft.length > 0) {
      ctx.save();
      ctx.strokeStyle = "#F5B800";
      ctx.lineWidth = 1.8;
      ctx.beginPath();
      ctx.moveTo(toX(bezierDraft[0].pos.x), toY(bezierDraft[0].pos.y));
      for (let i = 1; i < bezierDraft.length; i++) {
        const a = bezierDraft[i - 1];
        const b = bezierDraft[i];
        if (a.handle_out || b.handle_in) {
          const c1 = a.handle_out ?? a.pos;
          const c2 = b.handle_in ?? b.pos;
          ctx.bezierCurveTo(toX(c1.x), toY(c1.y), toX(c2.x), toY(c2.y), toX(b.pos.x), toY(b.pos.y));
        } else {
          ctx.lineTo(toX(b.pos.x), toY(b.pos.y));
        }
      }
      if (drag?.mode === "bezier_close_pull" && bezierDraft.length >= 2) {
        const last = bezierDraft[bezierDraft.length - 1];
        const first = bezierDraft[0];
        const c1 = last.handle_out ?? last.pos;
        const c2 = first.handle_in ?? first.pos;
        ctx.bezierCurveTo(toX(c1.x), toY(c1.y), toX(c2.x), toY(c2.y), toX(first.pos.x), toY(first.pos.y));
      }
      ctx.stroke();

      // Elastic preview to cursor & magnetic close highlight
      const closeTolMm = Math.max(4, 11 / viewport.scale);
      const isHoverClose =
        bezierDraft.length >= 2 &&
        bezierCursorMm !== null &&
        drag?.mode !== "bezier_pull" &&
        drag?.mode !== "bezier_close_pull" &&
        Math.hypot(bezierDraft[0].pos.x - bezierCursorMm.x, bezierDraft[0].pos.y - bezierCursorMm.y) <= closeTolMm;

      if (bezierCursorMm && drag?.mode !== "bezier_pull" && drag?.mode !== "bezier_close_pull") {
        const last = bezierDraft[bezierDraft.length - 1];
        const endPt = isHoverClose ? bezierDraft[0].pos : bezierCursorMm;
        ctx.save();
        ctx.strokeStyle = isHoverClose ? "#2DD4BF" : "#38BDF8";
        ctx.lineWidth = isHoverClose ? 1.5 : 1.1;
        ctx.setLineDash([4, 3]);
        ctx.beginPath();
        ctx.moveTo(toX(last.pos.x), toY(last.pos.y));
        if (last.handle_out) {
          ctx.bezierCurveTo(
            toX(last.handle_out.x),
            toY(last.handle_out.y),
            toX(endPt.x),
            toY(endPt.y),
            toX(endPt.x),
            toY(endPt.y)
          );
        } else {
          ctx.lineTo(toX(endPt.x), toY(endPt.y));
        }
        ctx.stroke();
        ctx.restore();
      }

      if (isHoverClose) {
        const fp = bezierDraft[0].pos;
        ctx.strokeStyle = "#2DD4BF";
        ctx.lineWidth = 1.6;
        ctx.beginPath();
        ctx.arc(toX(fp.x), toY(fp.y), 9, 0, Math.PI * 2);
        ctx.stroke();
        ctx.fillStyle = "#1E2127";
        ctx.fillRect(toX(fp.x) + 12, toY(fp.y) - 18, 162, 18);
        ctx.strokeRect(toX(fp.x) + 12, toY(fp.y) - 18, 162, 18);
        ctx.fillStyle = "#2DD4BF";
        ctx.font = "10px 'JetBrains Mono', monospace";
        ctx.fillText("Fechar (arraste p/ curvar)", toX(fp.x) + 17, toY(fp.y) - 6);
      }

      for (let i = 0; i < bezierDraft.length; i++) {
        const p = bezierDraft[i].pos;
        ctx.fillStyle = i === 0 ? "#2DD4BF" : "#38BDF8";
        ctx.fillRect(toX(p.x) - 3.5, toY(p.y) - 3.5, 7, 7);
      }
      if (bezierPreviewHandle && bezierDraft.length > 0) {
        const anchor = drag?.mode === "bezier_close_pull" ? bezierDraft[0] : bezierDraft[bezierDraft.length - 1];
        ctx.strokeStyle = "#38BDF8";
        ctx.setLineDash([3, 2]);
        ctx.beginPath();
        if (anchor.handle_in) {
          ctx.moveTo(toX(anchor.handle_in.x), toY(anchor.handle_in.y));
        } else {
          ctx.moveTo(toX(anchor.pos.x), toY(anchor.pos.y));
        }
        ctx.lineTo(toX(bezierPreviewHandle.x), toY(bezierPreviewHandle.y));
        ctx.stroke();
        ctx.setLineDash([]);
        ctx.fillStyle = "#38BDF8";
        ctx.beginPath();
        ctx.arc(toX(bezierPreviewHandle.x), toY(bezierPreviewHandle.y), 3.5, 0, Math.PI * 2);
        if (anchor.handle_in) {
          ctx.arc(toX(anchor.handle_in.x), toY(anchor.handle_in.y), 3.5, 0, Math.PI * 2);
        }
        ctx.fill();
      }
      ctx.restore();
    }

    // Selection Bounding Box & Handles (with clear Hover Rotation Arrows!)
    const rawBb = combinedBBox(props.entities, props.selectedIds);
    const singleSelEnt =
      props.selectedIds.length === 1
        ? props.entities.find((e) => e.id === props.selectedIds[0]) ?? null
        : null;
    if (
      singleSelEnt &&
      singleSelEnt.bbox &&
      singleSelEnt.corner_radii != null &&
      (props.activeTool === "shape" || (props.activeTool === "select" && !rotateMode))
    ) {
      const activeRadii =
        drag?.mode === "corner_radius" && drag.entityId === singleSelEnt.id
          ? drag.currRadii
          : singleSelEnt.corner_radii;
      const cornerHandles = computeCornerHandles(singleSelEnt.bbox, activeRadii, viewport);
      ctx.save();
      for (const ch of cornerHandles) {
        const isHot =
          (hoverInfo.kind === "corner_radius" && hoverInfo.cornerIdx === ch.cornerIdx) ||
          (drag?.mode === "corner_radius" &&
            (!drag.singleCorner || drag.cornerIdx === ch.cornerIdx));
        ctx.strokeStyle = "rgba(56, 189, 248, 0.55)";
        ctx.lineWidth = 1;
        ctx.setLineDash([2, 2]);
        ctx.beginPath();
        ctx.moveTo(ch.vx, ch.vy);
        ctx.lineTo(ch.hx, ch.hy);
        ctx.stroke();

        ctx.setLineDash([]);
        ctx.fillStyle = isHot ? "#FFD038" : "#15171B";
        ctx.strokeStyle = isHot ? "#FFD038" : "#F5B800";
        ctx.lineWidth = 1.6;
        ctx.beginPath();
        ctx.arc(ch.hx, ch.hy, isHot ? 5.2 : 4.2, 0, Math.PI * 2);
        ctx.fill();
        ctx.stroke();
      }
      if (drag?.mode === "corner_radius") {
        const activeCh = cornerHandles[drag.cornerIdx];
        const rVal = drag.currRadii[drag.cornerIdx];
        const label = drag.singleCorner
          ? `${["TL", "TR", "BR", "BL"][drag.cornerIdx]}: ${rVal.toFixed(1)} mm`
          : `R Cantos: ${rVal.toFixed(1)} mm`;
        const boxW = label.length * 6.6 + 14;
        ctx.fillStyle = "#1E2127";
        ctx.fillRect(activeCh.hx + 10, activeCh.hy - 18, boxW, 18);
        ctx.strokeStyle = "#F5B800";
        ctx.strokeRect(activeCh.hx + 10, activeCh.hy - 18, boxW, 18);
        ctx.fillStyle = "#FFD038";
        ctx.font = "10px 'JetBrains Mono', monospace";
        ctx.fillText(label, activeCh.hx + 16, activeCh.hy - 5);
      }
      ctx.restore();
    }
    if (
      singleSelEnt &&
      !singleSelEnt.corner_radii &&
      (props.activeTool === "shape" || (props.activeTool === "select" && !rotateMode))
    ) {
      const fHandles = computeUniversalFilletHandles(singleSelEnt, viewport);
      if (fHandles.length > 0) {
        ctx.save();
        for (const fh of fHandles) {
          const isHot =
            drag?.mode === "fillet_corner" &&
            (!drag.singleCorner || (drag.spIdx === fh.spIdx && drag.nodeIdx === fh.nodeIdx));
          ctx.strokeStyle = "rgba(56, 189, 248, 0.55)";
          ctx.lineWidth = 1;
          ctx.setLineDash([2, 2]);
          ctx.beginPath();
          ctx.moveTo(fh.vx, fh.vy);
          ctx.lineTo(fh.hx, fh.hy);
          ctx.stroke();
          ctx.setLineDash([]);
          ctx.fillStyle = isHot ? "#FFD038" : "#15171B";
          ctx.strokeStyle = isHot ? "#FFD038" : "#2DD4BF";
          ctx.lineWidth = 1.6;
          ctx.beginPath();
          ctx.arc(fh.hx, fh.hy, isHot ? 5.0 : 4.0, 0, Math.PI * 2);
          ctx.fill();
          ctx.stroke();
        }
        if (drag?.mode === "fillet_corner") {
          const hpx = toX(drag.vxMm + drag.ux * Math.max(2, drag.currRadius));
          const hpy = toY(drag.vyMm + drag.uy * Math.max(2, drag.currRadius));
          const label = `${drag.singleCorner ? "Canto" : "Todos Cantos"}: ${drag.currRadius.toFixed(1)} mm`;
          const bw = label.length * 6.6 + 14;
          ctx.fillStyle = "#1E2127";
          ctx.fillRect(hpx + 10, hpy - 18, bw, 18);
          ctx.strokeStyle = "#2DD4BF";
          ctx.strokeRect(hpx + 10, hpy - 18, bw, 18);
          ctx.fillStyle = "#2DD4BF";
          ctx.font = "10px 'JetBrains Mono', monospace";
          ctx.fillText(label, hpx + 16, hpy - 5);
        }
        ctx.restore();
      }
    }
    if (rawBb && props.activeTool === "select") {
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
        ctx.save();
        ctx.strokeStyle = "#FFD038";
        ctx.lineWidth = 1.4;
        ctx.beginPath();
        ctx.moveTo(smx - 5, smy - 5);
        ctx.lineTo(smx + 5, smy + 5);
        ctx.moveTo(smx + 5, smy - 5);
        ctx.lineTo(smx - 5, smy + 5);
        ctx.stroke();
        ctx.restore();
        const boxHandles: Array<[HandleId, number, number]> = [
          ["nw", sx0, sy0],
          ["n", smx, sy0],
          ["ne", sx1, sy0],
          ["e", sx1, smy],
          ["se", sx1, sy1],
          ["s", smx, sy1],
          ["sw", sx0, sy1],
          ["w", sx0, smy],
        ];
        ctx.lineWidth = 1;
        for (const [hid, hx, hy] of boxHandles) {
          const hovered = hoverInfo.kind === "resize" && hoverInfo.handleId === hid;
          ctx.fillStyle = hovered ? "#FFD038" : "#F5B800";
          ctx.strokeStyle = "#0D0E10";
          ctx.fillRect(hx - 4, hy - 4, 8, 8);
          ctx.strokeRect(hx - 4, hy - 4, 8, 8);
        }
      } else {
        // Explicit Curved Rotation Arrows at 4 corners!
        drawCurvedRotateArrow(ctx, sx0 - 6, sy0 - 6, -Math.PI * 0.75, hoverInfo.handleId === "nw");
        drawCurvedRotateArrow(ctx, sx1 + 6, sy0 - 6, -Math.PI * 0.25, hoverInfo.handleId === "ne");
        drawCurvedRotateArrow(ctx, sx1 + 6, sy1 + 6, Math.PI * 0.25, hoverInfo.handleId === "se");
        drawCurvedRotateArrow(ctx, sx0 - 6, sy1 + 6, Math.PI * 0.75, hoverInfo.handleId === "sw");

        // Skew arrows on 4 edges
        const edges: Array<[HandleId, number, number]> = [
          ["n", smx, sy0],
          ["e", sx1, smy],
          ["s", smx, sy1],
          ["w", sx0, smy],
        ];
        for (const [eid, hx, hy] of edges) {
          const hovered = hoverInfo.kind === "skew" && hoverInfo.handleId === eid;
          ctx.fillStyle = hovered ? "#FFD038" : "#2E260C";
          ctx.strokeStyle = hovered ? "#FFD038" : "#F5B800";
          ctx.lineWidth = 1.5;
          ctx.beginPath();
          ctx.moveTo(hx, hy - 5);
          ctx.lineTo(hx + 5, hy);
          ctx.lineTo(hx, hy + 5);
          ctx.lineTo(hx - 5, hy);
          ctx.closePath();
          ctx.fill();
          ctx.stroke();
        }

        // Draggable pivot crosshair
        ctx.strokeStyle = hoverInfo.kind === "pivot" ? "#FFD038" : "#38BDF8";
        ctx.lineWidth = 1.5;
        ctx.beginPath();
        ctx.arc(px, py, 6, 0, Math.PI * 2);
        ctx.moveTo(px - 9, py);
        ctx.lineTo(px + 9, py);
        ctx.moveTo(px, py - 9);
        ctx.lineTo(px, py + 9);
        ctx.stroke();

        // Live rotation readout HUD
        if (drag?.mode === "rotate") {
          ctx.fillStyle = "#1E2127";
          ctx.fillRect(px + 12, py - 14, 72, 18);
          ctx.strokeStyle = "#F5B800";
          ctx.strokeRect(px + 12, py - 14, 72, 18);
          ctx.fillStyle = "#FFD038";
          ctx.font = "11px 'JetBrains Mono', monospace";
          ctx.fillText(`${drag.deltaDeg >= 0 ? "+" : ""}${drag.deltaDeg.toFixed(1)}°`, px + 18, py - 1);
        }
      }
    }

    // Live Snap Visual Guides (Point↔Point & Line↔Line)
    if (liveSnap) {
      ctx.save();
      ctx.strokeStyle = "#38BDF8";
      ctx.lineWidth = 1.1;
      ctx.setLineDash([4, 3]);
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
      ctx.lineWidth = 1.8;
      ctx.beginPath();
      ctx.moveTo(spx, spy - 6);
      ctx.lineTo(spx + 6, spy);
      ctx.lineTo(spx, spy + 6);
      ctx.lineTo(spx - 6, spy);
      ctx.closePath();
      ctx.stroke();

      ctx.fillStyle = "#1E2127";
      const labelW = liveSnap.kind.length * 6.5 + 10;
      ctx.fillRect(spx + 9, spy - 18, labelW, 16);
      ctx.fillStyle = "#FFD038";
      ctx.font = "10px 'JetBrains Mono', monospace";
      ctx.fillText(liveSnap.kind, spx + 14, spy - 7);
      ctx.restore();
    }

    // Live Guide Drag HUD
    if (drag?.mode === "move_guide") {
      ctx.save();
      ctx.fillStyle = "#1E2127";
      ctx.fillRect(drag.cursorPx.x + 12, drag.cursorPx.y - 16, 86, 18);
      ctx.strokeStyle = "#38BDF8";
      ctx.strokeRect(drag.cursorPx.x + 12, drag.cursorPx.y - 16, 86, 18);
      ctx.fillStyle = "#FFD038";
      ctx.font = "10px 'JetBrains Mono', monospace";
      ctx.fillText(`${drag.axis.toUpperCase()}: ${drag.posMm.toFixed(1)}mm`, drag.cursorPx.x + 16, drag.cursorPx.y - 3);
      ctx.restore();
    }

    // Hover hint badge for rotate/skew
    if (!drag && hoverInfo.label) {
      ctx.save();
      ctx.fillStyle = "rgba(30, 33, 39, 0.94)";
      ctx.fillRect(RULER_SIZE + 8, RULER_SIZE + 8, 170, 20);
      ctx.strokeStyle = "#F5B800";
      ctx.strokeRect(RULER_SIZE + 8, RULER_SIZE + 8, 170, 20);
      ctx.fillStyle = "#FFD038";
      ctx.font = "10px 'JetBrains Mono', monospace";
      ctx.fillText(hoverInfo.label, RULER_SIZE + 14, RULER_SIZE + 22);
      ctx.restore();
    }

    // Fusion / SolidCraft Technical Dimension Renderer
    dimHitBoxesRef.current = [];

    const drawGapLine = (x1: number, y1: number, x2: number, y2: number, cx: number, cy: number, gapHalfW: number, gapHalfH: number) => {
      const dx = x2 - x1;
      const dy = y2 - y1;
      const len = Math.hypot(dx, dy);
      if (len < 1) return;
      const ux = dx / len;
      const uy = dy / len;
      const tCenter = ((cx - x1) * ux + (cy - y1) * uy) / len;
      const halfSpan =
        Math.abs(ux) * gapHalfW > Math.abs(uy) * gapHalfH
          ? gapHalfW / Math.max(0.25, Math.abs(ux))
          : gapHalfH / Math.max(0.25, Math.abs(uy));
      const tGapStart = tCenter - halfSpan / len;
      const tGapEnd = tCenter + halfSpan / len;

      if (tGapStart > 0.02 && tGapEnd < 0.98 && len > halfSpan * 2.2) {
        ctx.beginPath();
        ctx.moveTo(x1, y1);
        ctx.lineTo(x1 + dx * tGapStart, y1 + dy * tGapStart);
        ctx.moveTo(x1 + dx * tGapEnd, y1 + dy * tGapEnd);
        ctx.lineTo(x2, y2);
        ctx.stroke();
      } else {
        ctx.beginPath();
        ctx.moveTo(x1, y1);
        ctx.lineTo(x2, y2);
        ctx.stroke();
      }
    };

    const drawTechnicalDimension = (opts: {
      dimId: number | null;
      kind: CanvasDimKind;
      a: DimAnchor;
      b: DimAnchor | null;
      offsetPt: Point2;
      targetExpr: string;
      valueMm: number;
      referenceOnly: boolean;
      isPreview?: boolean;
      isSelected?: boolean;
      isHovered?: boolean;
    }) => {
      const entA = opts.a.entity_id != null ? props.entities.find((e) => e.id === opts.a.entity_id) : undefined;
      const bbA = entA?.bbox;
      const strokeCol = opts.isSelected || opts.isHovered
        ? "#FFD038"
        : opts.isPreview
          ? "#2DD4BF"
          : opts.referenceOnly
            ? "#A3A8B3"
            : "#38BDF8";

      ctx.save();
      ctx.strokeStyle = strokeCol;
      ctx.fillStyle = strokeCol;
      ctx.lineWidth = opts.isSelected || opts.isHovered ? 1.55 : 1.1;
      ctx.font = "11px 'JetBrains Mono', monospace";

      const prefix = opts.kind === "diameter" ? "Ø " : opts.kind === "radius" ? "R " : "";
      const normRaw = opts.targetExpr.trim().replace(",", ".").replace(/\s*(mm|cm)$/i, "");
      const isPureNum = normRaw !== "" && !Number.isNaN(Number(normRaw)) && !/[a-zA-Z]/.test(opts.targetExpr);
      const numLabel = `${prefix}${opts.valueMm.toFixed(2)} mm`;
      const text = opts.referenceOnly
        ? `(${numLabel})`
        : isPureNum
          ? numLabel
          : `${prefix}${opts.targetExpr} = ${opts.valueMm.toFixed(2)} mm`;

      const textWidth = ctx.measureText(text).width;
      const gapHalfW = textWidth * 0.5 + 8;
      const gapHalfH = 9;

      const offX = toX(opts.offsetPt.x);
      const offY = toY(opts.offsetPt.y);
      let labelX = offX;
      let labelY = offY;

      if (opts.kind === "object_width" && bbA) {
        const x1 = toX(bbA.min_x);
        const x2 = toX(bbA.max_x);
        const refY = opts.offsetPt.y < (bbA.min_y + bbA.max_y) * 0.5 ? toY(bbA.min_y) : toY(bbA.max_y);
        const dir = offY >= refY ? 1 : -1;
        labelX = offX >= Math.min(x1, x2) + 8 && offX <= Math.max(x1, x2) - 8 ? (x1 + x2) * 0.5 : offX;
        labelY = offY;

        ctx.globalAlpha = 0.72;
        ctx.beginPath();
        ctx.moveTo(x1, refY);
        ctx.lineTo(x1, offY + dir * 5);
        ctx.moveTo(x2, refY);
        ctx.lineTo(x2, offY + dir * 5);
        ctx.stroke();
        ctx.globalAlpha = 1;

        drawGapLine(x1, offY, x2, offY, labelX, labelY, gapHalfW, gapHalfH);
        drawArrowHead(ctx, x1, offY, Math.PI, 7);
        drawArrowHead(ctx, x2, offY, 0, 7);
      } else if (opts.kind === "object_height" && bbA) {
        const y1 = toY(bbA.min_y);
        const y2 = toY(bbA.max_y);
        const refX = opts.offsetPt.x < (bbA.min_x + bbA.max_x) * 0.5 ? toX(bbA.min_x) : toX(bbA.max_x);
        const dir = offX >= refX ? 1 : -1;
        labelX = offX;
        labelY = offY >= Math.min(y1, y2) + 8 && offY <= Math.max(y1, y2) - 8 ? (y1 + y2) * 0.5 : offY;

        ctx.globalAlpha = 0.72;
        ctx.beginPath();
        ctx.moveTo(refX, y1);
        ctx.lineTo(offX + dir * 5, y1);
        ctx.moveTo(refX, y2);
        ctx.lineTo(offX + dir * 5, y2);
        ctx.stroke();
        ctx.globalAlpha = 1;

        drawGapLine(offX, y1, offX, y2, labelX, labelY, gapHalfW, gapHalfH);
        drawArrowHead(ctx, offX, y1, -Math.PI * 0.5, 7);
        drawArrowHead(ctx, offX, y2, Math.PI * 0.5, 7);
      } else if (opts.kind === "diameter" || opts.kind === "radius") {
        const cPt = resolveDimAnchorFront(props.entities, opts.a);
        const rMm = bbA ? Math.max(bbA.max_x - bbA.min_x, bbA.max_y - bbA.min_y) * 0.5 : opts.valueMm * 0.5;
        const cx = toX(cPt.x);
        const cy = toY(cPt.y);
        const ang = Math.atan2(offY - cy, offX - cx);
        const rPx = rMm * viewport.scale;
        const edgeX = cx + Math.cos(ang) * rPx;
        const edgeY = cy + Math.sin(ang) * rPx;
        const oppX = cx - Math.cos(ang) * rPx;
        const oppY = cy - Math.sin(ang) * rPx;
        const elbowSign = offX >= cx ? 1 : -1;
        const elbowEndX = offX + elbowSign * (textWidth * 0.5 + 10);

        ctx.beginPath();
        if (opts.kind === "diameter") {
          ctx.moveTo(oppX, oppY);
          ctx.lineTo(edgeX, edgeY);
        } else {
          ctx.moveTo(cx, cy);
          ctx.lineTo(edgeX, edgeY);
        }
        ctx.lineTo(offX, offY);
        ctx.lineTo(elbowEndX, offY);
        ctx.stroke();
        drawArrowHead(ctx, edgeX, edgeY, ang, 7);
        if (opts.kind === "diameter") {
          drawArrowHead(ctx, oppX, oppY, ang + Math.PI, 7);
        }
        labelX = offX + elbowSign * (textWidth * 0.5 + 8);
        labelY = offY - 9;
      } else {
        const pa = resolveDimAnchorFront(props.entities, opts.a);
        const pb = opts.b ? resolveDimAnchorFront(props.entities, opts.b) : pa;
        const ax = toX(pa.x);
        const ay = toY(pa.y);
        const bx = toX(pb.x);
        const by = toY(pb.y);
        if (opts.kind === "distance_x") {
          labelX = offX >= Math.min(ax, bx) + 8 && offX <= Math.max(ax, bx) - 8 ? (ax + bx) * 0.5 : offX;
          labelY = offY;
          ctx.globalAlpha = 0.72;
          ctx.beginPath();
          ctx.moveTo(ax, ay);
          ctx.lineTo(ax, offY + (offY >= ay ? 5 : -5));
          ctx.moveTo(bx, by);
          ctx.lineTo(bx, offY + (offY >= by ? 5 : -5));
          ctx.stroke();
          ctx.globalAlpha = 1;
          drawGapLine(ax, offY, bx, offY, labelX, labelY, gapHalfW, gapHalfH);
          drawArrowHead(ctx, ax, offY, bx >= ax ? Math.PI : 0, 7);
          drawArrowHead(ctx, bx, offY, bx >= ax ? 0 : Math.PI, 7);
        } else if (opts.kind === "distance_y") {
          labelX = offX;
          labelY = offY >= Math.min(ay, by) + 8 && offY <= Math.max(ay, by) - 8 ? (ay + by) * 0.5 : offY;
          ctx.globalAlpha = 0.72;
          ctx.beginPath();
          ctx.moveTo(ax, ay);
          ctx.lineTo(offX + (offX >= ax ? 5 : -5), ay);
          ctx.moveTo(bx, by);
          ctx.lineTo(offX + (offX >= bx ? 5 : -5), by);
          ctx.stroke();
          ctx.globalAlpha = 1;
          drawGapLine(offX, ay, offX, by, labelX, labelY, gapHalfW, gapHalfH);
          drawArrowHead(ctx, offX, ay, by >= ay ? -Math.PI * 0.5 : Math.PI * 0.5, 7);
          drawArrowHead(ctx, offX, by, by >= ay ? Math.PI * 0.5 : -Math.PI * 0.5, 7);
        } else {
          const dx = bx - ax;
          const dy = by - ay;
          const len = Math.max(1e-4, Math.hypot(dx, dy));
          const ux = dx / len;
          const uy = dy / len;
          const nx = -uy;
          const ny = ux;
          const signedOff = (offX - ax) * nx + (offY - ay) * ny;
          const p1x = ax + nx * signedOff;
          const p1y = ay + ny * signedOff;
          const p2x = bx + nx * signedOff;
          const p2y = by + ny * signedOff;
          const extDir = signedOff >= 0 ? 1 : -1;
          labelX = (p1x + p2x) * 0.5;
          labelY = (p1y + p2y) * 0.5;

          ctx.globalAlpha = 0.72;
          ctx.beginPath();
          ctx.moveTo(ax, ay);
          ctx.lineTo(p1x + nx * extDir * 5, p1y + ny * extDir * 5);
          ctx.moveTo(bx, by);
          ctx.lineTo(p2x + nx * extDir * 5, p2y + ny * extDir * 5);
          ctx.stroke();
          ctx.globalAlpha = 1;
          drawGapLine(p1x, p1y, p2x, p2y, labelX, labelY, gapHalfW, gapHalfH);
          const ang = Math.atan2(p2y - p1y, p2x - p1x);
          drawArrowHead(ctx, p1x, p1y, ang + Math.PI, 7);
          drawArrowHead(ctx, p2x, p2y, ang, 7);
        }
      }

      const boxW = textWidth + 14;
      const boxH = 18;
      const rx = Math.max(RULER_SIZE + 4, labelX - boxW * 0.5);
      const ry = Math.max(RULER_SIZE + 4, labelY - 9);

      if (opts.isSelected || opts.isHovered || !isPureNum) {
        ctx.fillStyle = "rgba(13, 14, 16, 0.88)";
        ctx.fillRect(rx, ry, boxW, boxH);
        ctx.strokeStyle = strokeCol;
        ctx.lineWidth = opts.isSelected ? 1.4 : 0.9;
        ctx.strokeRect(rx, ry, boxW, boxH);
      }
      ctx.fillStyle = opts.isSelected || opts.isHovered ? "#FFD038" : "#F4F5F7";
      ctx.fillText(text, rx + 7, ry + 13);

      if (opts.dimId != null) {
        dimHitBoxesRef.current.push({
          dimId: opts.dimId,
          expr: opts.targetExpr,
          kind: opts.kind,
          a: opts.a,
          b: opts.b,
          offsetPt: opts.offsetPt,
          referenceOnly: opts.referenceOnly,
          x: rx,
          y: ry,
          w: boxW,
          h: boxH,
        });
      }
      ctx.restore();
    };

    if (props.activeTool === "dimension") {
      if (dimHoverTarget) {
        ctx.save();
        ctx.strokeStyle = "#38BDF8";
        ctx.fillStyle = "#38BDF8";
        ctx.lineWidth = 2.6;
        if (dimHoverTarget.isCircle && dimHoverTarget.circleRadius != null) {
          const c = dimHoverTarget.highlightPts[0];
          ctx.beginPath();
          ctx.arc(toX(c.x), toY(c.y), dimHoverTarget.circleRadius * viewport.scale, 0, Math.PI * 2);
          ctx.stroke();
        } else if (dimHoverTarget.highlightPts.length >= 2) {
          ctx.beginPath();
          ctx.moveTo(toX(dimHoverTarget.highlightPts[0].x), toY(dimHoverTarget.highlightPts[0].y));
          ctx.lineTo(toX(dimHoverTarget.highlightPts[1].x), toY(dimHoverTarget.highlightPts[1].y));
          ctx.stroke();
        }
        for (const p of dimHoverTarget.highlightPts) {
          const pxp = toX(p.x);
          const pyp = toY(p.y);
          ctx.fillRect(pxp - 3, pyp - 3, 6, 6);
        }
        ctx.restore();
      }
      if (dimDraft) {
        const targets =
          dimDraft.stage === "picked_two"
            ? [dimDraft.targetA, dimDraft.targetB]
            : [dimDraft.targetA];
        ctx.save();
        for (const t of targets) {
          ctx.fillStyle = "#2DD4BF";
          for (const p of t.highlightPts) {
            const pxp = toX(p.x);
            const pyp = toY(p.y);
            ctx.beginPath();
            ctx.arc(pxp, pyp, 4.2, 0, Math.PI * 2);
            ctx.fill();
          }
        }
        ctx.restore();
        if (dimDraft.stage === "picked_one" && dimDraft.targetA.isPointOnly) {
          const pA = resolveDimAnchorFront(props.entities, dimDraft.targetA.anchor);
          ctx.save();
          ctx.strokeStyle = "#2DD4BF";
          ctx.lineWidth = 1.1;
          ctx.setLineDash([4, 4]);
          ctx.beginPath();
          ctx.moveTo(toX(pA.x), toY(pA.y));
          ctx.lineTo(toX(dimDraft.cursorMm.x), toY(dimDraft.cursorMm.y));
          ctx.stroke();
          ctx.restore();
        } else {
          const inferred = inferDraftDim(
            props.entities,
            dimDraft.targetA,
            dimDraft.stage === "picked_two" ? dimDraft.targetB : null,
            dimDraft.cursorMm,
            dimDraft.shiftKey
          );
          drawTechnicalDimension({
            dimId: null,
            kind: inferred.kind,
            a: inferred.a,
            b: inferred.b,
            offsetPt: inferred.offsetPt,
            targetExpr: inferred.valueMm.toFixed(2),
            valueMm: inferred.valueMm,
            referenceOnly: false,
            isPreview: true,
          });
        }
      }
      if (inlineDimEdit && inlineDimEdit.dimId === null && inlineDimEdit.kind && inlineDimEdit.a && inlineDimEdit.offsetPt) {
        drawTechnicalDimension({
          dimId: null,
          kind: inlineDimEdit.kind,
          a: inlineDimEdit.a,
          b: inlineDimEdit.b,
          offsetPt: inlineDimEdit.offsetPt,
          targetExpr: inlineDimEdit.expr,
          valueMm: inlineDimEdit.measuredMm ?? 0,
          referenceOnly: Boolean(inlineDimEdit.referenceOnly),
          isPreview: true,
        });
      }
      if (dimCursorMm) {
        const cxp = toX(dimCursorMm.x);
        const cyp = toY(dimCursorMm.y);
        ctx.save();
        ctx.font = "10.5px 'JetBrains Mono', monospace";
        ctx.fillStyle = "rgba(198, 203, 212, 0.85)";
        ctx.fillText(
          `${dimCursorMm.x.toFixed(2)} mm, ${dimCursorMm.y.toFixed(2)} mm`,
          cxp + 12,
          cyp + 18
        );
        ctx.restore();
      }
    }

    if (props.showDimensions) {
      for (const dim of props.dimensions) {
        const liveOffset =
          drag?.mode === "drag_dim" && drag.dimId === dim.id ? drag.offsetPt : dim.offset_pt;
        drawTechnicalDimension({
          dimId: dim.id,
          kind: dim.kind,
          a: dim.a,
          b: dim.b,
          offsetPt: liveOffset,
          targetExpr: dim.target_expr,
          valueMm: dim.value_mm,
          referenceOnly: dim.reference_only,
          isSelected: selectedDimId === dim.id,
          isHovered: hoverDimId === dim.id,
        });
      }
    }

    if (props.sketch) {
      const sk = props.sketch;
      const statusCol =
        props.sketchReport?.status === "fully_constrained"
          ? "#2DD4BF"
          : props.sketchReport?.status === "over_constrained"
            ? "#F59E0B"
            : "#38BDF8";
      const ptMap = new Map(sk.points.map((p) => [p.id, p]));
      ctx.save();
      for (const pt of sk.points) {
        const pxPt = toX(pt.x);
        const pyPt = toY(pt.y);
        const isFirst = dimFirstPt === pt.id;
        ctx.fillStyle = isFirst ? "#FFD038" : pt.fixed ? "#F5B800" : statusCol;
        ctx.strokeStyle = "#0D0E10";
        ctx.lineWidth = 1;
        ctx.beginPath();
        ctx.arc(pxPt, pyPt, isFirst ? 5.0 : 3.2, 0, Math.PI * 2);
        ctx.fill();
        ctx.stroke();
      }
      ctx.font = "10px 'JetBrains Mono', monospace";
      for (const c of sk.constraints) {
        if (c.type === "distance_x_y") {
          const a = ptMap.get(c.p1);
          const b = ptMap.get(c.p2);
          if (!a || !b) continue;
          const ax = toX(a.x);
          const ay = toY(a.y);
          const bx = toX(b.x);
          const by = toY(b.y);
          const off = -20;
          const lx = c.axis === "y" ? Math.max(ax, bx) + 20 : (ax + bx) * 0.5;
          const ly = c.axis === "x" ? Math.min(ay, by) + off : (ay + by) * 0.5;
          ctx.strokeStyle = statusCol;
          ctx.lineWidth = 1;
          ctx.setLineDash([3, 2]);
          ctx.beginPath();
          if (c.axis === "x") {
            ctx.moveTo(ax, ay);
            ctx.lineTo(ax, ly);
            ctx.lineTo(bx, ly);
            ctx.lineTo(bx, by);
          } else if (c.axis === "y") {
            ctx.moveTo(ax, ay);
            ctx.lineTo(lx, ay);
            ctx.lineTo(lx, by);
            ctx.lineTo(bx, by);
          } else {
            ctx.moveTo(ax, ay);
            ctx.lineTo(bx, by);
          }
          ctx.stroke();
          ctx.setLineDash([]);
          const text = c.reference_only
            ? `(${c.value_mm.toFixed(1)})`
            : `${c.target_expr}=${c.value_mm.toFixed(1)}`;
          const tw = ctx.measureText(text).width + 12;
          const rx = lx - tw * 0.5;
          const ry = ly - 10;
          ctx.fillStyle = "rgba(13, 14, 16, 0.92)";
          ctx.fillRect(rx, ry, tw, 17);
          ctx.strokeStyle = statusCol;
          ctx.strokeRect(rx, ry, tw, 17);
          ctx.fillStyle = statusCol;
          ctx.fillText(text, rx + 6, ry + 12);
          dimHitBoxesRef.current.push({
            dimId: c.id,
            expr: c.target_expr,
            kind: "distance_aligned",
            a: { entity_id: null, kind: "bed_point", subpath_idx: null, node_idx: null, fallback_pt: a },
            b: { entity_id: null, kind: "bed_point", subpath_idx: null, node_idx: null, fallback_pt: b },
            offsetPt: a,
            referenceOnly: c.reference_only,
            isSketchDim: true,
            x: rx,
            y: ry,
            w: tw,
            h: 17,
          });
        } else if (c.type === "radius_or_diameter") {
          const ce = sk.entities.find((e) => e.kind === "circle" && e.id === c.circle_id);
          if (!ce || ce.kind !== "circle") continue;
          const cp = ptMap.get(ce.center);
          if (!cp) continue;
          const cx = toX(cp.x + ce.radius * 0.72);
          const cy = toY(cp.y - ce.radius * 0.72);
          const text = `${c.is_diameter ? "Ø" : "R"} ${c.target_expr}=${c.value_mm.toFixed(1)}`;
          const tw = ctx.measureText(text).width + 12;
          const rx = cx + 8;
          const ry = cy - 18;
          ctx.strokeStyle = statusCol;
          ctx.beginPath();
          ctx.moveTo(toX(cp.x), toY(cp.y));
          ctx.lineTo(rx, ry + 8);
          ctx.stroke();
          ctx.fillStyle = "rgba(13, 14, 16, 0.92)";
          ctx.fillRect(rx, ry, tw, 17);
          ctx.strokeRect(rx, ry, tw, 17);
          ctx.fillStyle = statusCol;
          ctx.fillText(text, rx + 6, ry + 12);
          dimHitBoxesRef.current.push({
            dimId: c.id,
            expr: c.target_expr,
            kind: c.is_diameter ? "diameter" : "radius",
            a: { entity_id: null, kind: "bed_point", subpath_idx: null, node_idx: null, fallback_pt: cp },
            b: null,
            offsetPt: cp,
            referenceOnly: c.reference_only,
            isSketchDim: true,
            x: rx,
            y: ry,
            w: tw,
            h: 17,
          });
        }
      }
      ctx.restore();
    }

    // CAM Overlay
    if (props.activeTool === "measure" && measurePts.p1 && measurePts.p2) {
      const a = measurePts.p1;
      const b = measurePts.p2;
      const ax = toX(a.x);
      const ay = toY(a.y);
      const bx = toX(b.x);
      const by = toY(b.y);
      const dx = b.x - a.x;
      const dy = b.y - a.y;
      const dist = Math.hypot(dx, dy);
      const angDeg = ((Math.atan2(dy, dx) * 180) / Math.PI).toFixed(1);
      ctx.save();
      ctx.strokeStyle = "rgba(56, 189, 248, 0.55)";
      ctx.lineWidth = 1;
      ctx.setLineDash([4, 4]);
      ctx.beginPath();
      ctx.moveTo(ax, ay);
      ctx.lineTo(bx, ay);
      ctx.lineTo(bx, by);
      ctx.stroke();
      ctx.setLineDash([]);
      ctx.strokeStyle = "#2DD4BF";
      ctx.lineWidth = 1.7;
      ctx.beginPath();
      ctx.moveTo(ax, ay);
      ctx.lineTo(bx, by);
      ctx.stroke();
      for (const [pxp, pyp] of [[ax, ay], [bx, by]]) {
        ctx.fillStyle = "#FFD038";
        ctx.beginPath();
        ctx.arc(pxp, pyp, 4, 0, Math.PI * 2);
        ctx.fill();
      }
      const lbl = `L: ${dist.toFixed(2)} mm · ΔX: ${Math.abs(dx).toFixed(2)} · ΔY: ${Math.abs(dy).toFixed(2)} · ${angDeg}°`;
      ctx.font = "10.5px 'JetBrains Mono', monospace";
      const lw = ctx.measureText(lbl).width + 14;
      const mx = Math.max(RULER_SIZE + 8, Math.min(width - lw - 8, (ax + bx) * 0.5 - lw * 0.5));
      const my = Math.max(RULER_SIZE + 8, (ay + by) * 0.5 - 26);
      ctx.fillStyle = "rgba(13, 14, 16, 0.94)";
      ctx.fillRect(mx, my, lw, 20);
      ctx.strokeStyle = "#2DD4BF";
      ctx.lineWidth = 1;
      ctx.strokeRect(mx, my, lw, 20);
      ctx.fillStyle = "#F4F5F7";
      ctx.fillText(lbl, mx + 7, my + 14);
      ctx.restore();
    }

    if (props.camPlan && (props.showCamOverlay || props.activeTool === "simulate" || props.simPlaying || props.simProgress < 100)) {
      const workBb = props.camPlan.toolpath.work_bbox;
      if (workBb) {
        const ax = toX(workBb.min_x);
        const ay = toY(workBb.min_y);
        const aw = (workBb.max_x - workBb.min_x) * viewport.scale;
        const ah = (workBb.max_y - workBb.min_y) * viewport.scale;
        ctx.save();
        ctx.strokeStyle = "#2DD4BF";
        ctx.lineWidth = 1.4;
        ctx.setLineDash([7, 4]);
        ctx.strokeRect(ax, ay, aw, ah);
        ctx.setLineDash([]);
        const label = `Área Laser: ${(workBb.max_x - workBb.min_x).toFixed(1)}×${(workBb.max_y - workBb.min_y).toFixed(1)} mm`;
        ctx.font = "10px 'JetBrains Mono', monospace";
        const lw = ctx.measureText(label).width + 12;
        ctx.fillStyle = "rgba(13, 14, 16, 0.92)";
        ctx.fillRect(ax, ay - 20, lw, 17);
        ctx.strokeStyle = "#2DD4BF";
        ctx.strokeRect(ax, ay - 20, lw, 17);
        ctx.fillStyle = "#2DD4BF";
        ctx.fillText(label, ax + 6, ay - 8);
        ctx.restore();
      }
      const segs = props.camPlan.toolpath.segments;
      const maxIdx = Math.ceil((segs.length * props.simProgress) / 100);
      let headPt: Point2 | null = null;
      const seenEntityOrder = new Set<number>();
      let orderCounter = 1;
      for (let i = 0; i < Math.min(maxIdx, segs.length); i++) {
        const s = segs[i];
        headPt = s.end;
        if (s.kind === "Rapid" && !showSimRapids) {
          continue;
        }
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
        if (s.kind !== "Rapid") {
          const sxp = toX(s.start.x);
          const syp = toY(s.start.y);
          const exp = toX(s.end.x);
          const eyp = toY(s.end.y);
          const segPx = Math.hypot(exp - sxp, eyp - syp);
          if (segPx >= 26) {
            const mx = (sxp + exp) * 0.5;
            const my = (syp + eyp) * 0.5;
            const ang = Math.atan2(eyp - syp, exp - sxp);
            ctx.fillStyle = s.kind === "Engrave" ? "#60A5FA" : s.kind === "LeadIn" || s.kind === "LeadOut" ? "#2DD4BF" : "#FFD038";
            ctx.beginPath();
            ctx.moveTo(mx + Math.cos(ang) * 5, my + Math.sin(ang) * 5);
            ctx.lineTo(mx - Math.cos(ang - 0.55) * 6, my - Math.sin(ang - 0.55) * 6);
            ctx.lineTo(mx - Math.cos(ang + 0.55) * 6, my - Math.sin(ang + 0.55) * 6);
            ctx.closePath();
            ctx.fill();
          }
        }
        ctx.restore();
        if (
          showSimOrder &&
          s.kind !== "Rapid" &&
          s.entity_id !== null &&
          !seenEntityOrder.has(s.entity_id)
        ) {
          seenEntityOrder.add(s.entity_id);
          const bx = toX(s.start.x);
          const by = toY(s.start.y);
          ctx.save();
          ctx.fillStyle = "#15171B";
          ctx.strokeStyle = "#F5B800";
          ctx.lineWidth = 1.2;
          ctx.beginPath();
          ctx.arc(bx, by, 9, 0, Math.PI * 2);
          ctx.fill();
          ctx.stroke();
          ctx.fillStyle = "#FFD038";
          ctx.font = "9px 'JetBrains Mono', monospace";
          ctx.fillText(`#${orderCounter++}`, bx - 6, by + 3);
          ctx.restore();
        }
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
      for (let ii = 0; ii < props.camPlan.issues.length; ii++) {
        const issue = props.camPlan.issues[ii];
        const ent = props.entities.find((e) => e.id === issue.entity_id);
        const cxMm = ent?.bbox ? (ent.bbox.min_x + ent.bbox.max_x) * 0.5 : props.bedWidthMm * 0.5 + ii * 14;
        const cyMm = ent?.bbox ? (ent.bbox.min_y + ent.bbox.max_y) * 0.5 : props.bedHeightMm * 0.5;
        const ix = toX(cxMm);
        const iy = toY(cyMm) - 12;
        ctx.save();
        ctx.fillStyle = "#2E260C";
        ctx.strokeStyle = "#F59E0B";
        ctx.lineWidth = 1.6;
        ctx.beginPath();
        ctx.arc(ix, iy, 8, 0, Math.PI * 2);
        ctx.fill();
        ctx.stroke();
        ctx.fillStyle = "#F59E0B";
        ctx.font = "bold 10px 'JetBrains Mono', monospace";
        ctx.fillText("!", ix - 2.5, iy + 3.5);
        ctx.restore();
      }
    }

    if (props.jobOriginMm) {
      const ox = toX(props.jobOriginMm.x);
      const oy = toY(props.jobOriginMm.y);
      ctx.save();
      // Marcador permanente da Origem de Corte do Objeto (ZERO vermelho: Ouro + Ciano)
      ctx.fillStyle = "#FFD038";
      ctx.strokeStyle = "#0D0E10";
      ctx.lineWidth = 1.6;
      ctx.fillRect(ox - 5, oy - 5, 10, 10);
      ctx.strokeRect(ox - 5, oy - 5, 10, 10);
      ctx.strokeStyle = "#2DD4BF";
      ctx.lineWidth = 1.2;
      ctx.strokeRect(ox - 7, oy - 7, 14, 14);
      ctx.fillStyle = "rgba(13, 14, 16, 0.85)";
      ctx.fillRect(ox - 46, oy - 22, 42, 13);
      ctx.fillStyle = "#FFD038";
      ctx.font = "9px 'JetBrains Mono', monospace";
      ctx.fillText("ORIGEM", ox - 42, oy - 12);
      ctx.restore();
    }

    if (props.headPosMm) {
      const hx = toX(props.headPosMm.x);
      const hy = toY(props.headPosMm.y);
      ctx.save();
      ctx.strokeStyle = "#2DD4BF";
      ctx.fillStyle = "rgba(13, 14, 16, 0.9)";
      ctx.lineWidth = 1.6;
      ctx.beginPath();
      ctx.arc(hx, hy, 8, 0, Math.PI * 2);
      ctx.stroke();
      ctx.beginPath();
      ctx.moveTo(hx - 14, hy);
      ctx.lineTo(hx + 14, hy);
      ctx.moveTo(hx, hy - 14);
      ctx.lineTo(hx, hy + 14);
      ctx.stroke();
      const tag = `HEAD ${props.headPosMm.x.toFixed(1)}, ${props.headPosMm.y.toFixed(1)}`;
      ctx.font = "10px 'JetBrains Mono', monospace";
      const tw = ctx.measureText(tag).width + 10;
      ctx.fillRect(hx + 11, hy - 20, tw, 16);
      ctx.strokeRect(hx + 11, hy - 20, tw, 16);
      ctx.fillStyle = "#2DD4BF";
      ctx.fillText(tag, hx + 16, hy - 9);
      ctx.restore();
    }

    // Live Draw / Freehand / Marquee / Zoom box preview
    if (drag && drag.mode === "freehand" && drag.points.length >= 2) {
      ctx.save();
      ctx.strokeStyle = "#F5B800";
      ctx.lineWidth = 1.6;
      ctx.beginPath();
      ctx.moveTo(toX(drag.points[0].x), toY(drag.points[0].y));
      for (let i = 1; i < drag.points.length; i++) {
        ctx.lineTo(toX(drag.points[i].x), toY(drag.points[i].y));
      }
      ctx.stroke();
      ctx.restore();
    } else if (
      drag &&
      (drag.mode === "draw" ||
        drag.mode === "marquee" ||
        drag.mode === "node_marquee" ||
        drag.mode === "zoom_box")
    ) {
      const sx0 = drag.mode === "draw" ? toX(drag.startMm.x) : drag.startPx.x;
      const sy0 = drag.mode === "draw" ? toY(drag.startMm.y) : drag.startPx.y;
      const sx1 = drag.mode === "draw" ? toX(drag.currMm.x) : drag.currPx.x;
      const sy1 = drag.mode === "draw" ? toY(drag.currMm.y) : drag.currPx.y;
      const x0 = Math.min(sx0, sx1);
      const y0 = Math.min(sy0, sy1);
      const w = Math.abs(sx1 - sx0);
      const h = Math.abs(sy1 - sy0);
      const wMm = Math.abs(drag.currMm.x - drag.startMm.x);
      const hMm = Math.abs(drag.currMm.y - drag.startMm.y);
      ctx.save();
      if (drag.mode === "node_marquee") {
        ctx.strokeStyle = "#38BDF8";
        ctx.fillStyle = "rgba(56, 189, 248, 0.12)";
        ctx.lineWidth = 1.3;
        ctx.setLineDash([4, 3]);
        ctx.fillRect(x0, y0, w, h);
        ctx.strokeRect(x0, y0, w, h);
        if (Math.max(w, h) > 16) {
          ctx.setLineDash([]);
          ctx.font = "10px 'JetBrains Mono', monospace";
          const lbl = "Selecionar Nós";
          const lw = ctx.measureText(lbl).width + 10;
          ctx.fillStyle = "rgba(13, 14, 16, 0.92)";
          ctx.fillRect(x0, Math.max(RULER_SIZE + 4, y0 - 20), lw, 17);
          ctx.strokeRect(x0, Math.max(RULER_SIZE + 4, y0 - 20), lw, 17);
          ctx.fillStyle = "#38BDF8";
          ctx.fillText(lbl, x0 + 5, Math.max(RULER_SIZE + 16, y0 - 8));
        }
      } else if (drag.mode === "marquee") {
        const isCrossing = drag.currPx.x < drag.startPx.x;
        ctx.strokeStyle = isCrossing ? "#2DD4BF" : "#38BDF8";
        ctx.fillStyle = isCrossing ? "rgba(45, 212, 191, 0.12)" : "rgba(56, 189, 248, 0.10)";
        ctx.lineWidth = 1.3;
        ctx.setLineDash(isCrossing ? [5, 4] : []);
        ctx.fillRect(x0, y0, w, h);
        ctx.strokeRect(x0, y0, w, h);
        if (Math.max(w, h) > 18) {
          ctx.setLineDash([]);
          const label = isCrossing ? "Cruzamento (tocar)" : "Janela (inteiro)";
          ctx.font = "10px 'JetBrains Mono', monospace";
          const lw = ctx.measureText(label).width + 10;
          const lx = Math.min(x0, sx1);
          const ly = Math.max(RULER_SIZE + 4, y0 - 20);
          ctx.fillStyle = "rgba(13, 14, 16, 0.92)";
          ctx.fillRect(lx, ly, lw, 17);
          ctx.strokeRect(lx, ly, lw, 17);
          ctx.fillStyle = isCrossing ? "#2DD4BF" : "#38BDF8";
          ctx.fillText(label, lx + 5, ly + 12);
        }
      } else if (drag.mode === "zoom_box") {
        ctx.strokeStyle = "#F5B800";
        ctx.fillStyle = "rgba(245, 184, 0, 0.08)";
        ctx.setLineDash([4, 3]);
        ctx.fillRect(x0, y0, w, h);
        ctx.strokeRect(x0, y0, w, h);
      } else if (props.activeTool === "line") {
        ctx.strokeStyle = "#F5B800";
        ctx.lineWidth = 1.6;
        ctx.beginPath();
        ctx.moveTo(sx0, sy0);
        ctx.lineTo(sx1, sy1);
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
      if (drag.mode === "draw" && Math.max(wMm, hMm) > 0.5) {
        let hud = "";
        if (props.activeTool === "ellipse") {
          hud =
            Math.abs(wMm - hMm) < 0.05
              ? `Ø ${wMm.toFixed(1)} mm (1:1)`
              : `${wMm.toFixed(1)} × ${hMm.toFixed(1)} mm (Shift: círculo)`;
        } else if (props.activeTool === "rect") {
          hud =
            Math.abs(wMm - hMm) < 0.05
              ? `${wMm.toFixed(1)} × ${hMm.toFixed(1)} mm (1:1)`
              : `${wMm.toFixed(1)} × ${hMm.toFixed(1)} mm`;
        } else if (props.activeTool === "line") {
          const ldx = drag.currMm.x - drag.startMm.x;
          const ldy = drag.currMm.y - drag.startMm.y;
          const len = Math.hypot(ldx, ldy);
          const ang = ((Math.atan2(ldy, ldx) * 180) / Math.PI).toFixed(0);
          const inferTag =
            len > 2 && Math.abs(ldy) / len < 0.05
              ? " [H]"
              : len > 2 && Math.abs(ldx) / len < 0.05
                ? " [V]"
                : "";
          hud = `${len.toFixed(1)} mm · ${ang}°${inferTag}`;
        } else {
          hud = `R: ${(Math.max(wMm, hMm) * 0.5).toFixed(1)} mm`;
        }
        const bwHud = hud.length * 6.4 + 14;
        ctx.fillStyle = "#1E2127";
        ctx.fillRect(sx1 + 12, sy1 - 20, bwHud, 18);
        ctx.strokeStyle = "#F5B800";
        ctx.lineWidth = 1;
        ctx.strokeRect(sx1 + 12, sy1 - 20, bwHud, 18);
        ctx.fillStyle = "#FFD038";
        ctx.font = "10px 'JetBrains Mono', monospace";
        ctx.fillText(hud, sx1 + 18, sy1 - 7);
      }
      ctx.restore();
    }

    if (threePtDraft && (props.activeTool === "rect3pt" || props.activeTool === "ellipse3pt")) {
      ctx.save();
      const s1x = threePtDraft.p1.x * viewport.scale + viewport.offsetX;
      const s1y = threePtDraft.p1.y * viewport.scale + viewport.offsetY;
      const p2 = threePtDraft.p2 ?? threePtDraft.cursor;
      const s2x = p2.x * viewport.scale + viewport.offsetX;
      const s2y = p2.y * viewport.scale + viewport.offsetY;
      ctx.strokeStyle = "#F5B800";
      ctx.lineWidth = 1.6;
      ctx.setLineDash([5, 3]);
      ctx.beginPath();
      ctx.moveTo(s1x, s1y);
      ctx.lineTo(s2x, s2y);
      ctx.stroke();

      if (threePtDraft.p2) {
        const dx = threePtDraft.p2.x - threePtDraft.p1.x;
        const dy = threePtDraft.p2.y - threePtDraft.p1.y;
        const len = Math.hypot(dx, dy);
        if (len > 0.2) {
          const ux = dx / len;
          const uy = dy / len;
          const nx = -uy;
          const ny = ux;
          const h = (threePtDraft.cursor.x - threePtDraft.p1.x) * nx + (threePtDraft.cursor.y - threePtDraft.p1.y) * ny;
          ctx.setLineDash([]);
          if (props.activeTool === "rect3pt") {
            const p3r = { x: threePtDraft.p2.x + nx * h, y: threePtDraft.p2.y + ny * h };
            const p4r = { x: threePtDraft.p1.x + nx * h, y: threePtDraft.p1.y + ny * h };
            ctx.beginPath();
            ctx.moveTo(s1x, s1y);
            ctx.lineTo(s2x, s2y);
            ctx.lineTo(p3r.x * viewport.scale + viewport.offsetX, p3r.y * viewport.scale + viewport.offsetY);
            ctx.lineTo(p4r.x * viewport.scale + viewport.offsetX, p4r.y * viewport.scale + viewport.offsetY);
            ctx.closePath();
            ctx.stroke();
          } else {
            const cx = (threePtDraft.p1.x + threePtDraft.p2.x) * 0.5;
            const cy = (threePtDraft.p1.y + threePtDraft.p2.y) * 0.5;
            const ang = Math.atan2(dy, dx);
            ctx.beginPath();
            ctx.ellipse(
              cx * viewport.scale + viewport.offsetX,
              cy * viewport.scale + viewport.offsetY,
              (len * 0.5) * viewport.scale,
              Math.max(1, Math.abs(h) * viewport.scale),
              ang,
              0,
              Math.PI * 2
            );
            ctx.stroke();
          }
        }
      }
      ctx.restore();
    }

    // Technical Rulers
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
    bezierCursorMm,
    bezierDraft,
    bezierPreviewHandle,
    customPivot,
    drag,
    hoverInfo,
    liveSnap,
    props.activeTool,
    props.bedHeightMm,
    props.bedWidthMm,
    props.camPlan,
    props.showCamOverlay,
    props.headPosMm,
    props.jobOriginMm,
    props.entities,
    props.rasters,
    rasterRev,
    props.entityNodes,
    props.gridStepMm,
    props.guides,
    props.layers,
    props.selectedIds,
    props.selectedNodeRef,
    props.selectedSegment,
    props.showGrid,
    props.showGuides,
    props.showRulers,
    props.simPlaying,
    props.simProgress,
    props.sketch,
    props.sketchReport,
    props.dimensions,
    props.showDimensions,
    dimDraft,
    dimHoverTarget,
    dimCursorMm,
    inlineDimEdit,
    measurePts,
    selectedDimId,
    hoverDimId,
    dimFirstPt,
    rotateMode,
    selectedNodeKeys,
    showSimOrder,
    showSimRapids,
    viewport,
  ]);

  const localPoint = (clientX: number, clientY: number): Point2 => {
    const rect = canvasRef.current?.getBoundingClientRect();
    return { x: clientX - (rect?.left ?? 0), y: clientY - (rect?.top ?? 0) };
  };

  const detectHandleHit = (px: Point2, bb: BBox2, isRotate: boolean): HandleId | null => {
    const x0 = bb.min_x * viewport.scale + viewport.offsetX;
    const y0 = bb.min_y * viewport.scale + viewport.offsetY;
    const x1 = bb.max_x * viewport.scale + viewport.offsetX;
    const y1 = bb.max_y * viewport.scale + viewport.offsetY;
    const mx = (x0 + x1) * 0.5;
    const my = (y0 + y1) * 0.5;
    const pad = isRotate ? 6 : 0;
    const map: Array<[HandleId, number, number]> = [
      ["nw", x0 - pad, y0 - pad],
      ["n", mx, y0],
      ["ne", x1 + pad, y0 - pad],
      ["e", x1, my],
      ["se", x1 + pad, y1 + pad],
      ["s", mx, y1],
      ["sw", x0 - pad, y1 + pad],
      ["w", x0, my],
    ];
    for (const [id, hx, hy] of map) {
      if (Math.abs(px.x - hx) <= 9 && Math.abs(px.y - hy) <= 9) return id;
    }
    return null;
  };

  const hitTestGuide = (mm: Point2): GuideLine | undefined => {
    if (!props.showGuides) return undefined;
    const tol = Math.max(2.5, 7 / viewport.scale);
    return props.guides.find((g) =>
      g.axis === "x" ? Math.abs(mm.x - g.posMm) <= tol : Math.abs(mm.y - g.posMm) <= tol
    );
  };

  const hitTestF10NodeOrHandle = (px: Point2) => {
    if (!props.entityNodes) return null;
    for (let spIdx = 0; spIdx < props.entityNodes.subpaths.length; spIdx++) {
      const sp = props.entityNodes.subpaths[spIdx];
      const nCount = sp.nodes.length;
      const hitHandle = (h: Point2 | null) => {
        if (!h) return false;
        const hx = h.x * viewport.scale + viewport.offsetX;
        const hy = h.y * viewport.scale + viewport.offsetY;
        return Math.hypot(px.x - hx, px.y - hy) <= 7.5;
      };

      // Check handles of selected node + adjacent segment handles
      if (
        props.selectedNodeRef?.entityId === props.entityNodes.entity_id &&
        props.selectedNodeRef.subpathIdx === spIdx
      ) {
        const selIdx = props.selectedNodeRef.nodeIdx;
        if (selIdx >= 0 && selIdx < nCount) {
          const node = sp.nodes[selIdx];
          if (hitHandle(node.handle_out)) return { kind: "handle" as const, subpathIdx: spIdx, nodeIdx: selIdx, isOut: true };
          if (hitHandle(node.handle_in)) return { kind: "handle" as const, subpathIdx: spIdx, nodeIdx: selIdx, isOut: false };
          if (sp.closed || selIdx > 0) {
            const pIdx = (selIdx - 1 + nCount) % nCount;
            if (hitHandle(sp.nodes[pIdx].handle_out)) return { kind: "handle" as const, subpathIdx: spIdx, nodeIdx: pIdx, isOut: true };
          }
          if (sp.closed || selIdx + 1 < nCount) {
            const nxtIdx = (selIdx + 1) % nCount;
            if (hitHandle(sp.nodes[nxtIdx].handle_in)) return { kind: "handle" as const, subpathIdx: spIdx, nodeIdx: nxtIdx, isOut: false };
          }
        }
      }

      // Check handles of selected segment
      if (
        props.selectedSegment?.entityId === props.entityNodes.entity_id &&
        props.selectedSegment.subpathIdx === spIdx &&
        nCount >= 2
      ) {
        const sIdx = props.selectedSegment.segIdx;
        const nextIdx = (sIdx + 1) % nCount;
        if (sIdx < nCount && hitHandle(sp.nodes[sIdx].handle_out)) {
          return { kind: "handle" as const, subpathIdx: spIdx, nodeIdx: sIdx, isOut: true };
        }
        if (sIdx < nCount && hitHandle(sp.nodes[nextIdx].handle_in)) {
          return { kind: "handle" as const, subpathIdx: spIdx, nodeIdx: nextIdx, isOut: false };
        }
      }

      for (let ni = 0; ni < nCount; ni++) {
        const node = sp.nodes[ni];
        const nx = node.pos.x * viewport.scale + viewport.offsetX;
        const ny = node.pos.y * viewport.scale + viewport.offsetY;
        if (Math.hypot(px.x - nx, px.y - ny) <= 8) {
          return { kind: "node" as const, subpathIdx: spIdx, nodeIdx: ni, pos: node.pos };
        }
      }
    }
    return null;
  };

  const hitTestF10Segment = (mm: Point2) => {
    if (!props.entityNodes) return null;
    const segTol = Math.max(3, 8 / viewport.scale);
    let best: { subpathIdx: number; segIdx: number; dist: number; t: number } | null = null;
    for (let spIdx = 0; spIdx < props.entityNodes.subpaths.length; spIdx++) {
      const sp = props.entityNodes.subpaths[spIdx];
      const n = sp.nodes.length;
      const sc = sp.closed ? n : Math.max(0, n - 1);
      for (let s = 0; s < sc; s++) {
        const { dist, t } = pointToBezierSegmentDist(mm, sp.nodes[s], sp.nodes[(s + 1) % n]);
        if (dist <= segTol && (!best || dist < best.dist)) {
          best = { subpathIdx: spIdx, segIdx: s, dist, t };
        }
      }
    }
    return best;
  };

  const hitTestCornerHandle = (px: Point2): { entity: RenderEntityDto; cornerIdx: 0 | 1 | 2 | 3 } | null => {
    if (props.selectedIds.length !== 1) return null;
    if (props.activeTool !== "shape" && !(props.activeTool === "select" && !rotateMode)) return null;
    const ent = props.entities.find((e) => e.id === props.selectedIds[0]);
    if (!ent || !ent.bbox || ent.corner_radii == null) return null;
    const handles = computeCornerHandles(ent.bbox, ent.corner_radii, viewport);
    for (const h of handles) {
      if (Math.hypot(px.x - h.hx, px.y - h.hy) <= 8) {
        return { entity: ent, cornerIdx: h.cornerIdx };
      }
    }
    return null;
  };

  const hitTestUniversalFillet = (px: Point2) => {
    if (props.selectedIds.length !== 1) return null;
    if (props.activeTool !== "shape" && !(props.activeTool === "select" && !rotateMode)) return null;
    const ent = props.entities.find((e) => e.id === props.selectedIds[0]);
    if (!ent || ent.corner_radii != null) return null;
    const handles = computeUniversalFilletHandles(ent, viewport);
    for (const fh of handles) {
      if (Math.hypot(px.x - fh.hx, px.y - fh.hy) <= 8) {
        return { entity: ent, ...fh };
      }
    }
    return null;
  };

  const handleMouseDown = (e: React.MouseEvent<HTMLCanvasElement>) => {
    canvasRef.current?.focus({ preventScroll: true });
    setContextMenu(null);
    const px = localPoint(e.clientX, e.clientY);
    lastCursorPxRef.current = px;
    const mm = pxToMm(px);

    // 1. Pull new guide from Rulers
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

    // 2. Grab existing Guide Line anywhere along its line (fixes "não consigo mover a linha guia"!)
    const gHit = hitTestGuide(mm);
    if (gHit && (props.activeTool === "select" || props.activeTool === "shape")) {
      setDrag({ mode: "move_guide", guideId: gHit.id, axis: gHit.axis, posMm: gHit.posMm, cursorPx: px });
      return;
    }

    if (props.activeTool === "zoom") {
      setDrag({ mode: "zoom_box", startPx: px, currPx: px, startMm: mm, currMm: mm });
      return;
    }

    if (props.activeTool === "text") {
      props.onPlaceTextAt(liveSnap ? liveSnap.point : mm);
      return;
    }

    if (props.activeTool === "measure") {
      const target = liveSnap ? liveSnap.point : mm;
      if (!measurePts.p1 || measurePts.locked) {
        setMeasurePts({ p1: target, p2: target, locked: false });
      } else {
        setMeasurePts({ p1: measurePts.p1, p2: target, locked: true });
      }
      return;
    }

    // 1.7. If floating dimension editor is open, clicking on canvas dismisses it cleanly
    if (inlineDimEdit) {
      setInlineDimEdit(null);
      return;
    }

    // 1.8. Grab/select existing Dimension pill anywhere on canvas (unless creating a new dimension)
    if (!dimDraft) {
      const hitDim = dimHitBoxesRef.current.find(
        (d) => px.x >= d.x && px.x <= d.x + d.w && px.y >= d.y && px.y <= d.y + d.h
      );
      if (hitDim && !hitDim.isSketchDim) {
        setSelectedDimId(hitDim.dimId);
        setDrag({ mode: "drag_dim", dimId: hitDim.dimId, offsetPt: hitDim.offsetPt, didMove: false });
        return;
      }
    }
    setSelectedDimId(null);

    if (props.activeTool === "dimension") {
      const hit = hitTestDimTarget(mm, props.entities, viewport.scale);
      if (!dimDraft) {
        if (hit) {
          setDimDraft({ stage: "picked_one", targetA: hit, cursorMm: mm, shiftKey: e.shiftKey });
        }
        return;
      }

      if (dimDraft.stage === "picked_one") {
        const ptA = resolveDimAnchorFront(props.entities, dimDraft.targetA.anchor);
        const ptHit = hit ? resolveDimAnchorFront(props.entities, hit.anchor) : null;
        const distinctTarget =
          hit &&
          ptHit &&
          (hit.entity.id !== dimDraft.targetA.entity.id ||
            hit.anchor.kind !== dimDraft.targetA.anchor.kind ||
            Math.hypot(ptHit.x - ptA.x, ptHit.y - ptA.y) > Math.max(3, 8 / viewport.scale));
        if (hit && distinctTarget) {
          setDimDraft({
            stage: "picked_two",
            targetA: dimDraft.targetA,
            targetB: hit,
            cursorMm: mm,
            shiftKey: e.shiftKey,
          });
          return;
        }
        if (dimDraft.targetA.isPointOnly) {
          return;
        }
        const inferred = inferDraftDim(props.entities, dimDraft.targetA, null, mm, e.shiftKey);
        setDimDraft(null);
        setInlineDimEdit({
          dimId: null,
          kind: inferred.kind,
          a: inferred.a,
          b: inferred.b,
          offsetPt: inferred.offsetPt,
          measuredMm: inferred.valueMm,
          referenceOnly: false,
          expr: `${inferred.valueMm.toFixed(2)} mm`,
          xPx: Math.max(32, px.x + 12),
          yPx: Math.max(32, px.y + 12),
        });
        return;
      }

      if (dimDraft.stage === "picked_two") {
        const inferred = inferDraftDim(
          props.entities,
          dimDraft.targetA,
          dimDraft.targetB,
          mm,
          e.shiftKey
        );
        setDimDraft(null);
        setInlineDimEdit({
          dimId: null,
          kind: inferred.kind,
          a: inferred.a,
          b: inferred.b,
          offsetPt: inferred.offsetPt,
          measuredMm: inferred.valueMm,
          referenceOnly: false,
          expr: `${inferred.valueMm.toFixed(2)} mm`,
          xPx: Math.max(32, px.x + 12),
          yPx: Math.max(32, px.y + 12),
        });
        return;
      }
      return;
    }

    if (props.activeTool === "freehand") {
      setDrag({ mode: "freehand", points: [mm] });
      return;
    }

    if (props.activeTool === "bezier") {
      const target = liveSnap ? liveSnap.point : mm;
      if (
        bezierDraft.length >= 2 &&
        Math.hypot(bezierDraft[0].pos.x - target.x, bezierDraft[0].pos.y - target.y) <=
          Math.max(4, 11 / viewport.scale)
      ) {
        setDrag({ mode: "bezier_close_pull" });
        return;
      }
      const nextNodes: BezierNode[] = [
        ...bezierDraft,
        { pos: target, handle_in: null, handle_out: null, node_type: "Smooth" },
      ];
      setBezierDraft(nextNodes);
      setDrag({ mode: "bezier_pull", anchorIdx: nextNodes.length - 1 });
      return;
    }

    if (props.activeTool === "rect3pt" || props.activeTool === "ellipse3pt") {
      const target = liveSnap ? liveSnap.point : mm;
      if (!threePtDraft) {
        setThreePtDraft({ p1: target, p2: null, cursor: target });
      } else if (!threePtDraft.p2) {
        if (Math.hypot(target.x - threePtDraft.p1.x, target.y - threePtDraft.p1.y) >= 1.0) {
          setThreePtDraft({ p1: threePtDraft.p1, p2: target, cursor: target });
        }
      } else {
        if (props.activeTool === "rect3pt") {
          props.onCreateRect3Points?.(threePtDraft.p1, threePtDraft.p2, target);
        } else {
          props.onCreateEllipse3Points?.(threePtDraft.p1, threePtDraft.p2, target);
        }
        setThreePtDraft(null);
      }
      return;
    }

    if (
      props.activeTool === "rect" ||
      props.activeTool === "ellipse" ||
      props.activeTool === "polygon" ||
      props.activeTool === "star" ||
      props.activeTool === "spiral" ||
      props.activeTool === "common_shape" ||
      props.activeTool === "impact" ||
      props.activeTool === "graph_paper" ||
      props.activeTool === "table" ||
      props.activeTool === "line"
    ) {
      const snapped = liveSnap ? liveSnap.point : mm;
      setDrag({
        mode: "draw",
        startPx: px,
        currPx: px,
        startMm: snapped,
        currMm: snapped,
        constrain: e.shiftKey || e.ctrlKey,
      });
      return;
    }

    // 2.5. Grab Interactive Corner Rounding Handle (Select mode & F10 Shape mode)
    const cornerHit = hitTestCornerHandle(px);
    if (cornerHit && cornerHit.entity.bbox && cornerHit.entity.corner_radii) {
      const orig = [...cornerHit.entity.corner_radii] as [number, number, number, number];
      setDrag({
        mode: "corner_radius",
        entityId: cornerHit.entity.id,
        cornerIdx: cornerHit.cornerIdx,
        origRadii: orig,
        currRadii: [...orig] as [number, number, number, number],
        singleCorner: e.shiftKey,
        bbox: cornerHit.entity.bbox,
      });
      return;
    }
    const filletHit = hitTestUniversalFillet(px);
    if (filletHit) {
      setDrag({
        mode: "fillet_corner",
        entityId: filletHit.entity.id,
        spIdx: filletHit.spIdx,
        nodeIdx: filletHit.nodeIdx,
        vxMm: filletHit.vxMm,
        vyMm: filletHit.vyMm,
        ux: filletHit.ux,
        uy: filletHit.uy,
        currRadius: 0,
        maxRadius: filletHit.maxRadiusMm,
        singleCorner: e.shiftKey,
      });
      return;
    }

    // F10 Shape / Node editing tool
    if (props.activeTool === "shape") {
      const hitNode = hitTestF10NodeOrHandle(px);
      if (hitNode && props.entityNodes) {
        if (hitNode.kind === "handle") {
          setDrag({
            mode: "drag_handle",
            subpathIdx: hitNode.subpathIdx,
            nodeIdx: hitNode.nodeIdx,
            isOut: hitNode.isOut,
            currPos: mm,
          });
          return;
        }
        const key = `${hitNode.subpathIdx}:${hitNode.nodeIdx}`;
        if (e.shiftKey) {
          setSelectedNodeKeys((prev) =>
            prev.includes(key) ? prev.filter((k) => k !== key) : [...prev, key]
          );
        } else if (!selectedNodeKeys.includes(key)) {
          setSelectedNodeKeys([key]);
        }
        props.onSelectSegment(null);
        props.onSelectNode({
          entityId: props.entityNodes.entity_id,
          subpathIdx: hitNode.subpathIdx,
          nodeIdx: hitNode.nodeIdx,
        });
        setDrag({
          mode: "drag_node",
          subpathIdx: hitNode.subpathIdx,
          nodeIdx: hitNode.nodeIdx,
          startPos: hitNode.pos,
          currPos: hitNode.pos,
        });
        return;
      }

      // Check segment click/drag for Linha/Curva/+Nó or direct curve bend!
      const segHit = hitTestF10Segment(mm);
      if (segHit && props.entityNodes) {
        const sp = props.entityNodes.subpaths[segHit.subpathIdx];
        const a = sp.nodes[segHit.segIdx];
        const b = sp.nodes[(segHit.segIdx + 1) % sp.nodes.length];
        props.onSelectNode(null);
        props.onSelectSegment({
          entityId: props.entityNodes.entity_id,
          subpathIdx: segHit.subpathIdx,
          segIdx: segHit.segIdx,
        });
        setDrag({
          mode: "drag_segment",
          subpathIdx: segHit.subpathIdx,
          segIdx: segHit.segIdx,
          t: segHit.t,
          startMm: mm,
          handleOut: a.handle_out ?? lerpPt(a.pos, b.pos, 1 / 3),
          handleIn: b.handle_in ?? lerpPt(a.pos, b.pos, 2 / 3),
          didMove: false,
        });
        return;
      }

      if (props.entityNodes) {
        setDrag({
          mode: "node_marquee",
          startPx: px,
          currPx: px,
          startMm: mm,
          currMm: mm,
          shift: e.shiftKey,
        });
        return;
      }

      const entHit = hitTestEntities(mm, props.entities, Math.max(3, 8 / viewport.scale));
      if (entHit) {
        props.onSelectIds([entHit.id]);
        props.onSelectNode(null);
      }
      return;
    }

    // Active selection handles (Resize vs Rotate/Skew + Pivot + Center X drag)
    const selBb = combinedBBox(props.entities, props.selectedIds);
    if (selBb && props.activeTool === "select") {
      const pivMm = customPivot ?? {
        x: (selBb.min_x + selBb.max_x) * 0.5,
        y: (selBb.min_y + selBb.max_y) * 0.5,
      };
      if (!rotateMode) {
        const cxPx = ((selBb.min_x + selBb.max_x) * 0.5) * viewport.scale + viewport.offsetX;
        const cyPx = ((selBb.min_y + selBb.max_y) * 0.5) * viewport.scale + viewport.offsetY;
        if (Math.hypot(px.x - cxPx, px.y - cyPx) <= 10) {
          setDrag({ mode: "move", startMm: mm, currMm: mm, didMove: false });
          return;
        }
      }
      if (rotateMode) {
        const ppx = pivMm.x * viewport.scale + viewport.offsetX;
        const ppy = pivMm.y * viewport.scale + viewport.offsetY;
        if (Math.hypot(px.x - ppx, px.y - ppy) <= 9) {
          setDrag({ mode: "pivot", pivot: pivMm });
          return;
        }
      }

      const handleHit = detectHandleHit(px, selBb, rotateMode);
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
    lastCursorPxRef.current = px;
    const mm = pxToMm(px);
    props.onCursorMoveMm(mm);

    if (!drag) {
      // Hover inspection for clear cursor & rotation cues!
      const gHit = hitTestGuide(mm);
      if (gHit && (props.activeTool === "select" || props.activeTool === "shape")) {
        setHoverInfo({
          kind: gHit.axis === "x" ? "guide_x" : "guide_y",
          guideId: gHit.id,
          label: `Mover Guia ${gHit.axis.toUpperCase()} (${gHit.posMm.toFixed(1)} mm)`,
        });
        setLiveSnap(null);
        return;
      }

      const cHit = hitTestCornerHandle(px);
      if (cHit) {
        setHoverInfo({
          kind: "corner_radius",
          cornerIdx: cHit.cornerIdx,
          label: "Arredondar Cantos (Shift: individual)",
        });
        setLiveSnap(null);
        return;
      }

      if (props.activeTool === "shape" && props.entityNodes) {
        const hitN = hitTestF10NodeOrHandle(px);
        if (hitN) {
          setHoverInfo({
            kind: hitN.kind,
            label: hitN.kind === "handle" ? "Ajustar Alça Tangente" : "Mover Nó (Duplo clique: -Nó)",
          });
          setLiveSnap(null);
          return;
        }
        const hitSeg = hitTestF10Segment(mm);
        if (hitSeg) {
          setHoverInfo({
            kind: null,
            label: "Arrastar curva · Duplo clique: +Nó",
          });
          setLiveSnap(null);
          return;
        }
      }

      const selBb = combinedBBox(props.entities, props.selectedIds);
      if (selBb && props.activeTool === "select") {
        if (rotateMode) {
          const pivMm = customPivot ?? {
            x: (selBb.min_x + selBb.max_x) * 0.5,
            y: (selBb.min_y + selBb.max_y) * 0.5,
          };
          const ppx = pivMm.x * viewport.scale + viewport.offsetX;
          const ppy = pivMm.y * viewport.scale + viewport.offsetY;
          if (Math.hypot(px.x - ppx, px.y - ppy) <= 9) {
            setHoverInfo({ kind: "pivot", label: "Arrastar Pivô de Rotação" });
            return;
          }
        }
        const hHit = detectHandleHit(px, selBb, rotateMode);
        if (hHit) {
          if (!rotateMode) {
            setHoverInfo({ kind: "resize", handleId: hHit });
          } else if (hHit === "nw" || hHit === "ne" || hHit === "se" || hHit === "sw") {
            setHoverInfo({ kind: "rotate", handleId: hHit, label: "Girar Objeto (Ctrl: 15°)" });
          } else {
            setHoverInfo({ kind: "skew", handleId: hHit, label: "Inclinar (Skew)" });
          }
          return;
        }
      }
      setHoverInfo({ kind: null });

      const hitDimBox =
        props.showDimensions && !dimDraft
          ? dimHitBoxesRef.current.find(
              (d) => px.x >= d.x && px.x <= d.x + d.w && px.y >= d.y && px.y <= d.y + d.h
            )
          : undefined;
      setHoverDimId(hitDimBox && !hitDimBox.isSketchDim ? hitDimBox.dimId : null);

      if (props.activeTool === "dimension") {
        setDimCursorMm(mm);
        const hit = hitTestDimTarget(mm, props.entities, viewport.scale);
        setDimHoverTarget(hit);
        if (dimDraft) {
          setDimDraft({ ...dimDraft, cursorMm: mm, shiftKey: e.shiftKey });
        }
      } else {
        setDimHoverTarget(null);
        setDimCursorMm(null);
      }

      if (
        props.activeTool === "rect" ||
        props.activeTool === "rect3pt" ||
        props.activeTool === "ellipse" ||
        props.activeTool === "ellipse3pt" ||
        props.activeTool === "polygon" ||
        props.activeTool === "star" ||
        props.activeTool === "spiral" ||
        props.activeTool === "common_shape" ||
        props.activeTool === "impact" ||
        props.activeTool === "graph_paper" ||
        props.activeTool === "table" ||
        props.activeTool === "line" ||
        props.activeTool === "bezier" ||
        props.activeTool === "text" ||
        props.activeTool === "measure"
      ) {
        const s = computeSinglePointSnap(
          mm,
          props.entities,
          [],
          props.guides,
          props.bedWidthMm,
          props.bedHeightMm,
          props.gridStepMm,
          viewport.scale,
          props.snap
        );
        setLiveSnap(s);
        if (threePtDraft) {
          setThreePtDraft((prev) => (prev ? { ...prev, cursor: s ? s.point : mm } : null));
        }
        if (props.activeTool === "bezier") {
          setBezierCursorMm(s ? s.point : mm);
        }
        if (props.activeTool === "measure" && measurePts.p1 && !measurePts.locked) {
          setMeasurePts((prev) => ({ ...prev, p2: s ? s.point : mm }));
        }
      } else {
        setLiveSnap(null);
        setBezierCursorMm(null);
      }
      return;
    }

    if (drag.mode === "drag_dim") {
      setDrag({ ...drag, offsetPt: mm, didMove: true });
      return;
    }

    if (drag.mode === "pan") {
      const dx = px.x - drag.lastPx.x;
      const dy = px.y - drag.lastPx.y;
      setViewport((v) => ({ ...v, offsetX: v.offsetX + dx, offsetY: v.offsetY + dy }));
      setDrag({ mode: "pan", lastPx: px });
      return;
    }

    if (drag.mode === "move_guide") {
      const snapped = computeSinglePointSnap(
        mm,
        props.entities,
        [],
        [],
        props.bedWidthMm,
        props.bedHeightMm,
        props.gridStepMm,
        viewport.scale,
        props.snap
      );
      const posMm = drag.axis === "x" ? (snapped ? snapped.point.x : mm.x) : (snapped ? snapped.point.y : mm.y);
      setLiveSnap(snapped);
      setDrag({ ...drag, posMm, cursorPx: px });
      return;
    }

    if (drag.mode === "new_guide") {
      setDrag({ mode: "new_guide", axis: drag.axis, posMm: drag.axis === "x" ? mm.x : mm.y });
      return;
    }

    if (drag.mode === "move") {
      const rawDx = mm.x - drag.startMm.x;
      const rawDy = mm.y - drag.startMm.y;
      const snapHit = computeSelectionMoveSnap(
        props.entities,
        props.selectedIds,
        rawDx,
        rawDy,
        props.guides,
        props.bedWidthMm,
        props.bedHeightMm,
        props.gridStepMm,
        viewport.scale,
        props.snap
      );
      setLiveSnap(snapHit);
      const currMm = snapHit ? { x: mm.x + snapHit.dx, y: mm.y + snapHit.dy } : mm;
      const moved = Math.hypot(currMm.x - drag.startMm.x, currMm.y - drag.startMm.y) > 0.3;
      setDrag({ ...drag, currMm, didMove: drag.didMove || moved });
      return;
    }

    if (drag.mode === "freehand") {
      const last = drag.points[drag.points.length - 1];
      if (!last || Math.hypot(mm.x - last.x, mm.y - last.y) >= 1.2) {
        setDrag({ mode: "freehand", points: [...drag.points, mm] });
      }
      return;
    }

    if (drag.mode === "bezier_pull") {
      const anchor = bezierDraft[drag.anchorIdx];
      if (anchor && Math.hypot(mm.x - anchor.pos.x, mm.y - anchor.pos.y) > 1.5) {
        setBezierPreviewHandle(mm);
        const dx = mm.x - anchor.pos.x;
        const dy = mm.y - anchor.pos.y;
        setBezierDraft((prev) =>
          prev.map((n, i) =>
            i === drag.anchorIdx
              ? {
                  ...n,
                  handle_out: mm,
                  handle_in: { x: anchor.pos.x - dx, y: anchor.pos.y - dy },
                }
              : n
          )
        );
      }
      return;
    }

    if (drag.mode === "bezier_close_pull") {
      const first = bezierDraft[0];
      if (first && Math.hypot(mm.x - first.pos.x, mm.y - first.pos.y) > 1.0) {
        setBezierPreviewHandle(mm);
        const dx = mm.x - first.pos.x;
        const dy = mm.y - first.pos.y;
        setBezierDraft((prev) =>
          prev.map((n, i) =>
            i === 0
              ? {
                  ...n,
                  node_type: "Smooth",
                  handle_out: mm,
                  handle_in: { x: first.pos.x - dx, y: first.pos.y - dy },
                }
              : n
          )
        );
      }
      return;
    }

    if (drag.mode === "drag_segment" && props.entityNodes) {
      if (!drag.didMove && Math.hypot(mm.x - drag.startMm.x, mm.y - drag.startMm.y) <= 0.4) {
        return;
      }
      const sp = props.entityNodes.subpaths[drag.subpathIdx];
      if (!sp) return;
      const a = sp.nodes[drag.segIdx];
      const b = sp.nodes[(drag.segIdx + 1) % sp.nodes.length];
      if (!a || !b) return;
      const bent = bendCubicThroughPoint(a, b, drag.t, mm);
      setDrag({
        ...drag,
        handleOut: bent.handleOut,
        handleIn: bent.handleIn,
        didMove: true,
      });
      return;
    }

    if (drag.mode === "drag_node") {
      const snapped = computeSinglePointSnap(
        mm,
        props.entities,
        props.selectedIds,
        props.guides,
        props.bedWidthMm,
        props.bedHeightMm,
        props.gridStepMm,
        viewport.scale,
        props.snap
      );
      setLiveSnap(snapped);
      setDrag({ ...drag, currPos: snapped ? snapped.point : mm });
      return;
    }

    if (drag.mode === "drag_handle") {
      setDrag({ ...drag, currPos: mm });
      return;
    }

    if (drag.mode === "corner_radius") {
      const bb = drag.bbox;
      const w = Math.max(0.2, bb.max_x - bb.min_x);
      const h = Math.max(0.2, bb.max_y - bb.min_y);
      const maxR = Math.max(0, Math.min(w, h) * 0.5 - 1e-4);
      const cornersMm: Array<[number, number, number, number]> = [
        [bb.min_x, bb.min_y, 1, 1],
        [bb.max_x, bb.min_y, -1, 1],
        [bb.max_x, bb.max_y, -1, -1],
        [bb.min_x, bb.max_y, 1, -1],
      ];
      const [cx, cy, sx, sy] = cornersMm[drag.cornerIdx];
      const dxIn = (mm.x - cx) * sx;
      const dyIn = (mm.y - cy) * sy;
      const rawR = Math.max(0, Math.min(maxR, (dxIn + dyIn) * 0.5));
      const nextR = Math.round(rawR * 2) / 2;
      const single = e.shiftKey || drag.singleCorner;
      const currRadii: [number, number, number, number] = single
        ? (drag.currRadii.map((v, i) => (i === drag.cornerIdx ? nextR : v)) as [
            number,
            number,
            number,
            number,
          ])
        : [nextR, nextR, nextR, nextR];
      setDrag({ ...drag, currRadii, singleCorner: single });
      return;
    }

    if (drag.mode === "fillet_corner") {
      const proj = (mm.x - drag.vxMm) * drag.ux + (mm.y - drag.vyMm) * drag.uy;
      const clamped = Math.max(0, Math.min(drag.maxRadius, Math.round(proj * 2) / 2));
      setDrag({ ...drag, currRadius: clamped, singleCorner: e.shiftKey || drag.singleCorner });
      return;
    }

    if (drag.mode === "node_marquee") {
      setDrag({ ...drag, currPx: px, currMm: mm });
      return;
    }

    if (drag.mode === "pivot") {
      setDrag({ mode: "pivot", pivot: mm });
      return;
    }

    if (drag.mode === "resize") {
      const snapped = computeSinglePointSnap(
        mm,
        props.entities,
        props.selectedIds,
        props.guides,
        props.bedWidthMm,
        props.bedHeightMm,
        props.gridStepMm,
        viewport.scale,
        props.snap
      );
      setLiveSnap(snapped);
      const target = snapped ? snapped.point : mm;
      const o = drag.origBb;
      const next = { ...drag.origBb };
      if (drag.handle.includes("w")) next.min_x = Math.min(o.max_x - 1, target.x);
      if (drag.handle.includes("e")) next.max_x = Math.max(o.min_x + 1, target.x);
      if (drag.handle.includes("n")) next.min_y = Math.min(o.max_y - 1, target.y);
      if (drag.handle.includes("s")) next.max_y = Math.max(o.min_y + 1, target.y);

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
      const snapped =
        drag.mode === "draw"
          ? computeSinglePointSnap(
              mm,
              props.entities,
              [],
              props.guides,
              props.bedWidthMm,
              props.bedHeightMm,
              props.gridStepMm,
              viewport.scale,
              props.snap
            )
          : null;
      setLiveSnap(snapped);
      let nextMm = snapped ? snapped.point : mm;
      const constrain = drag.mode === "draw" && (e.shiftKey || e.ctrlKey);
      if (constrain) {
        if (props.activeTool === "line") {
          const dx = nextMm.x - drag.startMm.x;
          const dy = nextMm.y - drag.startMm.y;
          const len = Math.hypot(dx, dy);
          const ang = Math.round(Math.atan2(dy, dx) / (Math.PI / 12)) * (Math.PI / 12);
          nextMm = { x: drag.startMm.x + Math.cos(ang) * len, y: drag.startMm.y + Math.sin(ang) * len };
        } else {
          const dx = nextMm.x - drag.startMm.x;
          const dy = nextMm.y - drag.startMm.y;
          const side = Math.max(Math.abs(dx), Math.abs(dy));
          nextMm = {
            x: drag.startMm.x + (dx < 0 ? -side : side),
            y: drag.startMm.y + (dy < 0 ? -side : side),
          };
        }
      }
      const nextPx =
        drag.mode === "draw"
          ? { x: nextMm.x * viewport.scale + viewport.offsetX, y: nextMm.y * viewport.scale + viewport.offsetY }
          : px;
      setDrag({ ...drag, currPx: nextPx, currMm: nextMm, constrain });
    }
  };

  const handleMouseUp = (e: React.MouseEvent<HTMLCanvasElement>) => {
    setLiveSnap(null);
    if (!drag) return;
    const px = localPoint(e.clientX, e.clientY);

    if (drag.mode === "drag_dim") {
      if (drag.didMove) {
        props.onMoveCanvasDimension(drag.dimId, drag.offsetPt);
      }
      setDrag(null);
      return;
    }

    if (drag.mode === "new_guide") {
      if ((drag.axis === "y" && px.y > RULER_SIZE) || (drag.axis === "x" && px.x > RULER_SIZE)) {
        props.onAddGuide(drag.axis, drag.posMm);
      }
    } else if (drag.mode === "move_guide") {
      if (
        props.showRulers &&
        ((drag.axis === "y" && px.y <= RULER_SIZE) || (drag.axis === "x" && px.x <= RULER_SIZE))
      ) {
        props.onRemoveGuide(drag.guideId);
      } else {
        props.onMoveGuide(drag.guideId, drag.posMm);
      }
    } else if (drag.mode === "move") {
      if (drag.didMove) {
        props.onCommitMove(drag.currMm.x - drag.startMm.x, drag.currMm.y - drag.startMm.y);
      } else if (props.selectedIds.length >= 1) {
        setRotateMode((r) => !r);
      }
    } else if (drag.mode === "freehand") {
      if (drag.points.length >= 2) props.onCreateFreehand(drag.points);
    } else if (drag.mode === "bezier_pull") {
      setBezierPreviewHandle(null);
    } else if (drag.mode === "bezier_close_pull") {
      props.onCreateBezier([{ nodes: bezierDraft, closed: true }]);
      setBezierDraft([]);
      setBezierPreviewHandle(null);
      setBezierCursorMm(null);
    } else if (drag.mode === "drag_segment") {
      if (drag.didMove) {
        props.onCommitSegmentHandles(drag.subpathIdx, drag.segIdx, drag.handleOut, drag.handleIn);
      }
    } else if (drag.mode === "drag_node") {
      const dx = drag.currPos.x - drag.startPos.x;
      const dy = drag.currPos.y - drag.startPos.y;
      if (Math.hypot(dx, dy) > 0.1) {
        const dragKey = `${drag.subpathIdx}:${drag.nodeIdx}`;
        if (props.entityNodes && selectedNodeKeys.length > 1 && selectedNodeKeys.includes(dragKey)) {
          const pairs: Array<[number, number]> = selectedNodeKeys.map((k) => {
            const [s, n] = k.split(":").map(Number);
            return [s, n];
          });
          props.onCommitMoveNodesBatch(props.entityNodes.entity_id, pairs, dx, dy);
        } else {
          props.onCommitNodeMove(drag.subpathIdx, drag.nodeIdx, dx, dy);
        }
      }
    } else if (drag.mode === "drag_handle") {
      props.onCommitHandleMove(drag.subpathIdx, drag.nodeIdx, drag.isOut, drag.currPos);
    } else if (drag.mode === "corner_radius") {
      const changed = drag.currRadii.some((v, i) => Math.abs(v - drag.origRadii[i]) > 0.05);
      if (changed) {
        props.onCommitCornerRadii4(drag.entityId, drag.currRadii);
      }
    } else if (drag.mode === "fillet_corner") {
      if (drag.currRadius > 0.05) {
        props.onCommitFilletCorners(
          drag.entityId,
          drag.currRadius,
          drag.singleCorner ? [[drag.spIdx, drag.nodeIdx]] : undefined
        );
      }
    } else if (drag.mode === "node_marquee") {
      const movedPx = Math.hypot(drag.currPx.x - drag.startPx.x, drag.currPx.y - drag.startPx.y);
      if (movedPx > 4 && props.entityNodes) {
        const minX = Math.min(drag.startMm.x, drag.currMm.x);
        const maxX = Math.max(drag.startMm.x, drag.currMm.x);
        const minY = Math.min(drag.startMm.y, drag.currMm.y);
        const maxY = Math.max(drag.startMm.y, drag.currMm.y);
        const hitKeys: string[] = [];
        let firstRef: SelectedNodeRef | null = null;
        props.entityNodes.subpaths.forEach((sp, spIdx) => {
          sp.nodes.forEach((n, nodeIdx) => {
            if (n.pos.x >= minX && n.pos.x <= maxX && n.pos.y >= minY && n.pos.y <= maxY) {
              hitKeys.push(`${spIdx}:${nodeIdx}`);
              if (!firstRef) {
                firstRef = { entityId: props.entityNodes!.entity_id, subpathIdx: spIdx, nodeIdx };
              }
            }
          });
        });
        setSelectedNodeKeys((prev) => (drag.shift ? Array.from(new Set([...prev, ...hitKeys])) : hitKeys));
        if (firstRef) props.onSelectNode(firstRef);
      } else {
        const entHit = hitTestEntities(pxToMm(drag.currPx), props.entities, Math.max(3, 8 / viewport.scale));
        if (entHit && entHit.id !== props.entityNodes?.entity_id) {
          props.onSelectIds([entHit.id]);
          props.onSelectNode(null);
          setSelectedNodeKeys([]);
        } else {
          setSelectedNodeKeys([]);
          props.onSelectNode(null);
        }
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
      if (Math.abs(drag.deltaDeg) > 0.1) props.onCommitRotate(drag.deltaDeg, drag.pivot);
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
      const isCrossing = drag.currMm.x < drag.startMm.x;
      if (maxX - minX > 1 || maxY - minY > 1) {
        const matched = props.entities
          .filter((ent) => {
            if (!ent.visible || !ent.bbox) return false;
            if (!isCrossing) {
              return (
                ent.bbox.min_x >= minX &&
                ent.bbox.max_x <= maxX &&
                ent.bbox.min_y >= minY &&
                ent.bbox.max_y <= maxY
              );
            }
            const overlapsBox =
              ent.bbox.max_x >= minX &&
              ent.bbox.min_x <= maxX &&
              ent.bbox.max_y >= minY &&
              ent.bbox.min_y <= maxY;
            return overlapsBox && entityIntersectsBox(ent, minX, minY, maxX, maxY);
          })
          .map((ent) => ent.id);
        props.onSelectIds(matched);
      }
    } else if (drag.mode === "draw") {
      let x0 = Math.min(drag.startMm.x, drag.currMm.x);
      let y0 = Math.min(drag.startMm.y, drag.currMm.y);
      let w = Math.abs(drag.currMm.x - drag.startMm.x);
      let h = Math.abs(drag.currMm.y - drag.startMm.y);
      if ((e.shiftKey || e.ctrlKey || drag.constrain) && props.activeTool !== "line") {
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
        props.onCreatePolygon(x0 + w * 0.5, y0 + h * 0.5, Math.max(w, h) * 0.5, false);
      } else if (props.activeTool === "star" && Math.max(w, h) >= 2) {
        props.onCreatePolygon(x0 + w * 0.5, y0 + h * 0.5, Math.max(w, h) * 0.5, true);
      } else if (props.activeTool === "spiral" && Math.max(w, h) >= 2) {
        props.onCreateSpiral?.(x0 + w * 0.5, y0 + h * 0.5, Math.max(w, h) * 0.5);
      } else if (props.activeTool === "common_shape" && w >= 2 && h >= 2) {
        props.onCreateCommonShape?.(x0, y0, w, h);
      } else if (props.activeTool === "graph_paper" && w >= 2 && h >= 2) {
        props.onCreateGraphPaper?.(x0, y0, w, h);
      } else if (props.activeTool === "table" && w >= 2 && h >= 2) {
        props.onCreateTableGrid?.(x0, y0, w, h);
      } else if (props.activeTool === "impact" && Math.max(w, h) >= 3) {
        props.onCreateImpact?.(x0 + w * 0.5, y0 + h * 0.5, Math.max(w, h) * 0.5);
      }
    }
    setDrag(null);
  };

  const handleDoubleClick = (e: React.MouseEvent<HTMLCanvasElement>) => {
    const px = localPoint(e.clientX, e.clientY);
    const mm = pxToMm(px);

    const hitDim = dimHitBoxesRef.current.find(
      (d) => px.x >= d.x && px.x <= d.x + d.w && px.y >= d.y && px.y <= d.y + d.h
    );
    if (hitDim) {
      setInlineDimEdit({
        dimId: hitDim.dimId,
        kind: hitDim.kind,
        a: hitDim.a,
        b: hitDim.b,
        offsetPt: hitDim.offsetPt,
        referenceOnly: hitDim.referenceOnly,
        expr: hitDim.expr,
        xPx: hitDim.x,
        yPx: hitDim.y,
      });
      return;
    }

    if (props.activeTool === "bezier" && bezierDraft.length >= 2) {
      props.onCreateBezier([{ nodes: bezierDraft, closed: false }]);
      setBezierDraft([]);
      setBezierPreviewHandle(null);
      setBezierCursorMm(null);
      return;
    }

    if (props.activeTool === "shape" && props.entityNodes) {
      const hitNode = hitTestF10NodeOrHandle(px);
      if (hitNode && hitNode.kind === "node") {
        props.onDeleteNodeAt(hitNode.subpathIdx, hitNode.nodeIdx);
        return;
      }
      const segHit = hitTestF10Segment(mm);
      if (segHit) {
        props.onInsertNodeAtSeg(segHit.subpathIdx, segHit.segIdx, segHit.t);
        return;
      }
    }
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
    if (props.activeTool === "shape" && props.entityNodes) {
      const hitNode = hitTestF10NodeOrHandle(px);
      if (hitNode && hitNode.kind === "node") {
        props.onSelectSegment(null);
        props.onSelectNode({
          entityId: props.entityNodes.entity_id,
          subpathIdx: hitNode.subpathIdx,
          nodeIdx: hitNode.nodeIdx,
        });
        setContextMenu({
          clientX: e.clientX,
          clientY: e.clientY,
          nodeMenu: {
            subpathIdx: hitNode.subpathIdx,
            nodeIdx: hitNode.nodeIdx,
            hasNode: true,
            hasSeg: false,
          },
        });
        return;
      }
      const segHit = hitTestF10Segment(mm);
      if (segHit) {
        props.onSelectNode(null);
        props.onSelectSegment({
          entityId: props.entityNodes.entity_id,
          subpathIdx: segHit.subpathIdx,
          segIdx: segHit.segIdx,
        });
        setContextMenu({
          clientX: e.clientX,
          clientY: e.clientY,
          nodeMenu: {
            subpathIdx: segHit.subpathIdx,
            segIdx: segHit.segIdx,
            t: segHit.t,
            hasNode: false,
            hasSeg: true,
          },
        });
        return;
      }
    }
    const gHit = hitTestGuide(mm);
    setContextMenu({ clientX: e.clientX, clientY: e.clientY, guideId: gHit?.id });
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

  const resolveCursor = (): string => {
    if (drag?.mode === "pan" || spaceDown || props.activeTool === "pan") return "grab";
    if (hoverDimId != null || drag?.mode === "drag_dim") return "pointer";
    if (drag?.mode === "rotate" || hoverInfo.kind === "rotate") return ROTATE_CURSOR;
    if (hoverInfo.kind === "skew") return hoverInfo.handleId === "n" || hoverInfo.handleId === "s" ? "ew-resize" : "ns-resize";
    if (hoverInfo.kind === "pivot") return "move";
    if (hoverInfo.kind === "guide_x" || (drag?.mode === "move_guide" && drag.axis === "x")) return "col-resize";
    if (hoverInfo.kind === "guide_y" || (drag?.mode === "move_guide" && drag.axis === "y")) return "row-resize";
    if (hoverInfo.kind === "corner_radius" || drag?.mode === "corner_radius") return "pointer";
    if (hoverInfo.kind === "resize") {
      const h = hoverInfo.handleId;
      if (h === "nw" || h === "se") return "nwse-resize";
      if (h === "ne" || h === "sw") return "nesw-resize";
      if (h === "n" || h === "s") return "ns-resize";
      return "ew-resize";
    }
    if (props.activeTool === "zoom") return "zoom-in";
    if (props.activeTool === "select") return "default";
    return "crosshair";
  };

  const showSimBar = Boolean(
    props.camPlan && (props.activeTool === "simulate" || props.simPlaying || props.simProgress < 100)
  );

  const nudgeAnchorPx = (() => {
    const el = containerRef.current;
    const maxW = el ? el.clientWidth : 900;
    const maxH = el ? el.clientHeight : 600;
    const selBb = combinedBBox(props.entities, props.selectedIds);
    const rawX = selBb ? selBb.max_x * viewport.scale + viewport.offsetX + 12 : lastCursorPxRef.current.x + 12;
    const rawY = selBb ? selBb.max_y * viewport.scale + viewport.offsetY + 12 : lastCursorPxRef.current.y + 12;
    return {
      x: Math.max(36, Math.min(maxW - 250, rawX)),
      y: Math.max(36, Math.min(maxH - 48, rawY)),
    };
  })();

  return (
    <div ref={containerRef} className="canvas-stage">
      <canvas
        ref={canvasRef}
        tabIndex={0}
        className="canvas-element"
        style={{ cursor: resolveCursor() }}
        onMouseDown={handleMouseDown}
        onMouseMove={handleMouseMove}
        onMouseUp={handleMouseUp}
        onDoubleClick={handleDoubleClick}
        onContextMenu={handleContextMenu}
        onWheel={handleWheel}
      />

      <QuickNudgePopover
        open={props.quickNudgeOpen}
        anchorPx={nudgeAnchorPx}
        nudgeMm={props.nudgeMm}
        unitMode={props.unitMode}
        onCommitNudge={props.onCommitNudge}
        onCommitAndMove={props.onCommitNudgeAndMove}
        onClose={props.onCloseQuickNudge}
      />

      {inlineDimEdit && (() => {
        const el = containerRef.current;
        const maxW = el ? el.clientWidth : 900;
        const maxH = el ? el.clientHeight : 600;
        const cardX = Math.max(30, Math.min(maxW - 235, inlineDimEdit.xPx));
        const cardY = Math.max(30, Math.min(maxH - 115, inlineDimEdit.yPx));
        const nextDimNum =
          inlineDimEdit.dimId ??
          (props.dimensions.reduce((m, d) => Math.max(m, d.id), 0) + 1);
        const kindBadge: Record<CanvasDimKind, string> = {
          object_width: "Largura",
          object_height: "Altura",
          diameter: "Diâmetro Ø",
          radius: "Raio R",
          edge_length: "Aresta",
          distance_x: "Distância X",
          distance_y: "Distância Y",
          distance_aligned: "Alinhada",
        };
        const submitCard = () => {
          if (inlineDimEdit.kind && inlineDimEdit.a && inlineDimEdit.offsetPt) {
            props.onUpsertCanvasDimension({
              id: inlineDimEdit.dimId,
              kind: inlineDimEdit.kind,
              a: inlineDimEdit.a,
              b: inlineDimEdit.b,
              target_expr: inlineDimEdit.expr,
              offset_pt: inlineDimEdit.offsetPt,
              reference_only: inlineDimEdit.referenceOnly ?? false,
            });
            setDimBanner(
              `Cota d${nextDimNum} aplicada — selecione o próximo elemento ou pressione Esc para sair`
            );
          } else if (inlineDimEdit.dimId != null) {
            props.onEditDimension(inlineDimEdit.dimId, inlineDimEdit.expr);
          }
          setInlineDimEdit(null);
          canvasRef.current?.focus({ preventScroll: true });
        };
        return (
          <div
            className="dim-popover-card"
            style={{ left: cardX, top: cardY }}
            onMouseDown={(e) => e.stopPropagation()}
          >
            <div className="dim-popover-header">
              <span>Cota: d{nextDimNum}</span>
              {inlineDimEdit.kind && (
                <span className="dim-popover-badge">{kindBadge[inlineDimEdit.kind]}</span>
              )}
            </div>
            <input
              ref={inlineInputRef}
              type="text"
              className="dim-popover-input"
              placeholder="ex: 200 mm, 12 cm ou d1/2"
              value={inlineDimEdit.expr}
              onChange={(e) => setInlineDimEdit({ ...inlineDimEdit, expr: e.target.value })}
              onKeyDown={(e) => {
                if (e.key === "Enter" || e.code === "NumpadEnter") {
                  e.preventDefault();
                  e.stopPropagation();
                  submitCard();
                } else if (e.key === "Escape") {
                  e.preventDefault();
                  e.stopPropagation();
                  setInlineDimEdit(null);
                  canvasRef.current?.focus({ preventScroll: true });
                }
              }}
            />
            <div className="dim-popover-actions">
              {(inlineDimEdit.kind === "diameter" || inlineDimEdit.kind === "radius") && (
                <button
                  type="button"
                  className="dim-popover-chip active"
                  onMouseDown={(e) => e.preventDefault()}
                  onClick={() => {
                    const nextKind: CanvasDimKind =
                      inlineDimEdit.kind === "diameter" ? "radius" : "diameter";
                    const curNum = parseFloat(inlineDimEdit.expr.replace(",", "."));
                    const nextExpr = Number.isFinite(curNum)
                      ? `${(nextKind === "radius" ? curNum * 0.5 : curNum * 2).toFixed(2)} mm`
                      : inlineDimEdit.expr;
                    setInlineDimEdit({ ...inlineDimEdit, kind: nextKind, expr: nextExpr });
                  }}
                  title="Alternar entre Diâmetro (Ø) e Raio (R)"
                >
                  {inlineDimEdit.kind === "diameter" ? "Ø → R" : "R → Ø"}
                </button>
              )}
              <button
                type="button"
                className={`dim-popover-chip ${inlineDimEdit.referenceOnly ? "active" : ""}`}
                onMouseDown={(e) => e.preventDefault()}
                onClick={() =>
                  setInlineDimEdit({
                    ...inlineDimEdit,
                    referenceOnly: !inlineDimEdit.referenceOnly,
                  })
                }
                title="Marcar apenas como medida de referência (não altera o objeto)"
              >
                Ref
              </button>
              <button
                type="button"
                className="dim-popover-chip"
                onMouseDown={(e) => e.preventDefault()}
                onClick={() => {
                  setInlineDimEdit(null);
                  canvasRef.current?.focus({ preventScroll: true });
                }}
                title="Cancelar (Esc)"
              >
                ×
              </button>
              <button
                type="button"
                className="dim-popover-chip primary"
                onMouseDown={(e) => e.preventDefault()}
                onClick={submitCard}
                title="Aplicar cota (Enter)"
              >
                ✓ Aplicar
              </button>
            </div>
          </div>
        );
      })()}

      {props.activeTool === "dimension" && (
        <div className="dim-status-pill" role="status">
          <span className="dim-status-dot" />
          <span>
            {dimBanner
              ? dimBanner
              : dimDraft?.stage === "picked_two"
                ? "Mova o mouse para escolher X / Y / Alinhado (Shift) e clique para posicionar"
                : dimDraft?.stage === "picked_one"
                  ? dimDraft.targetA.isPointOnly
                    ? "Ponto marcado — clique no 2º ponto, borda ou centro"
                    : "Clique no espaço livre para cotar esta borda/furo ou em outro alvo para medir distância"
                  : "Cota Inteligente (D): Passe sobre uma borda, furo ou canto e clique · Clique na cota para arrastar"}
          </span>
        </div>
      )}

      {showSimBar && props.camPlan && (
        <div className="sim-float-bar">
          <button
            type="button"
            className="btn-secondary"
            style={{ height: 26, padding: "0 8px" }}
            title="Reiniciar (0%)"
            onClick={() => props.onChangeSimProgress(0)}
          >
            ◀
          </button>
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
            style={{ width: 150, accentColor: "#F5B800" }}
          />
          <select
            className="compact-select mono"
            style={{ height: 24, width: 58 }}
            value={String(props.simSpeed)}
            onChange={(e) => props.onChangeSimSpeed(Number(e.target.value) || 1)}
            title="Velocidade da simulação"
          >
            <option value="1">1×</option>
            <option value="5">5×</option>
            <option value="20">20×</option>
          </select>
          <button
            type="button"
            className={`btn-secondary ${showSimRapids ? "active" : ""}`}
            style={{ height: 24, padding: "0 6px", fontSize: 10 }}
            onClick={() => setShowSimRapids((v) => !v)}
          >
            Rápidos
          </button>
          <button
            type="button"
            className={`btn-secondary ${showSimOrder ? "active" : ""}`}
            style={{ height: 24, padding: "0 6px", fontSize: 10 }}
            onClick={() => setShowSimOrder((v) => !v)}
          >
            Ordem #
          </button>
          {(() => {
            const totalS = Math.max(0, props.camPlan.stats.estimated_total_time_s);
            const curS = totalS * (props.simProgress / 100);
            const fmt = (s: number) => {
              const sec = Math.floor(s % 60);
              const min = Math.floor(s / 60);
              return `${String(min).padStart(2, "0")}:${String(sec).padStart(2, "0")}`;
            };
            const sav = props.camPlan.stats.two_opt_savings_pct ?? 0;
            return (
              <span className="mono" style={{ fontSize: 10, color: "var(--gold-hover)" }}>
                {fmt(curS)}/{fmt(totalS)} · Corte {props.camPlan.stats.total_cut_mm.toFixed(0)}mm · Vazio{" "}
                {props.camPlan.stats.total_rapid_mm.toFixed(0)}mm
                {sav > 0.1 ? ` · 2-Opt -${sav.toFixed(1)}%` : ""}
              </span>
            );
          })()}
          {props.camPlan.issues.length > 0 && props.onAutoFix && (
            <button
              type="button"
              className="btn-secondary"
              style={{ height: 24, padding: "0 7px", fontSize: 10, borderColor: "#F59E0B", color: "#F59E0B" }}
              onClick={props.onAutoFix}
              title="Corrigir automaticamente segmentos duplicados/micro/vazios"
            >
              Auto-Fix ({props.camPlan.issues.length})
            </button>
          )}
        </div>
      )}

      {contextMenu && (
        <div className="context-menu" style={{ left: contextMenu.clientX, top: contextMenu.clientY }}>
          {contextMenu.nodeMenu ? (
            <>
              {contextMenu.nodeMenu.hasSeg && (
                <>
                  <button
                    type="button"
                    className="menu-item"
                    onClick={() => {
                      props.onNodeContextAction("add_node", contextMenu.nodeMenu!);
                      setContextMenu(null);
                    }}
                  >
                    <span>+ Adicionar Nó aqui</span>
                    <span className="menu-kbd">2× Clique</span>
                  </button>
                  <button
                    type="button"
                    className="menu-item"
                    onClick={() => {
                      props.onNodeContextAction("to_curve", contextMenu.nodeMenu!);
                      setContextMenu(null);
                    }}
                  >
                    <span>Converter em Curva</span>
                    <span className="menu-kbd" />
                  </button>
                  <button
                    type="button"
                    className="menu-item"
                    onClick={() => {
                      props.onNodeContextAction("to_line", contextMenu.nodeMenu!);
                      setContextMenu(null);
                    }}
                  >
                    <span>Converter em Linha Reta</span>
                    <span className="menu-kbd" />
                  </button>
                  <div className="menu-divider" />
                </>
              )}
              {contextMenu.nodeMenu.hasNode && (
                <>
                  <button
                    type="button"
                    className="menu-item"
                    onClick={() => {
                      props.onNodeContextAction("cusp", contextMenu.nodeMenu!);
                      setContextMenu(null);
                    }}
                  >
                    <span>Nó Cúspide</span>
                    <span className="menu-kbd" />
                  </button>
                  <button
                    type="button"
                    className="menu-item"
                    onClick={() => {
                      props.onNodeContextAction("smooth", contextMenu.nodeMenu!);
                      setContextMenu(null);
                    }}
                  >
                    <span>Nó Suave</span>
                    <span className="menu-kbd" />
                  </button>
                  <button
                    type="button"
                    className="menu-item"
                    onClick={() => {
                      props.onNodeContextAction("symmetrical", contextMenu.nodeMenu!);
                      setContextMenu(null);
                    }}
                  >
                    <span>Nó Simétrico</span>
                    <span className="menu-kbd" />
                  </button>
                  <div className="menu-divider" />
                  <button
                    type="button"
                    className="menu-item"
                    onClick={() => {
                      props.onNodeContextAction("del_node", contextMenu.nodeMenu!);
                      setContextMenu(null);
                    }}
                  >
                    <span>Excluir Nó</span>
                    <span className="menu-kbd">2× Clique</span>
                  </button>
                  <button
                    type="button"
                    className="menu-item"
                    onClick={() => {
                      props.onNodeContextAction("break", contextMenu.nodeMenu!);
                      setContextMenu(null);
                    }}
                  >
                    <span>Quebrar Contorno no Nó</span>
                    <span className="menu-kbd" />
                  </button>
                  <button
                    type="button"
                    className="menu-item"
                    onClick={() => {
                      props.onNodeContextAction("set_start", contextMenu.nodeMenu!);
                      setContextMenu(null);
                    }}
                  >
                    <span>★ Definir Início do Laser</span>
                    <span className="menu-kbd" />
                  </button>
                  <div className="menu-divider" />
                </>
              )}
              <button
                type="button"
                className="menu-item"
                onClick={() => {
                  props.onNodeContextAction("close", contextMenu.nodeMenu!);
                  setContextMenu(null);
                }}
              >
                <span>Fechar Contorno</span>
                <span className="menu-kbd" />
              </button>
            </>
          ) : (
            <>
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
            </>
          )}
        </div>
      )}
    </div>
  );
}
