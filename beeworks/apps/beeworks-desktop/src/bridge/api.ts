import { invoke } from "@tauri-apps/api/core";
import {
  buildSampleSketchWeb,
  evalSketchExprWeb,
  exportDocumentWeb,
  filletSubPathCorners,
  parseVectorBytesWeb,
  sketchToEntitiesWeb,
  solveSketchWeb,
} from "./webVectorIO";
import type {
  AlignOp,
  Anchor9,
  BezierNode,
  BooleanOp,
  CamPlan,
  CamRunReq,
  CompiledSummaryDto,
  DistanceAxis,
  EllipseMode,
  EntityNodesDto,
  ExportedFileDto,
  ExportFormat,
  HardwareProbeDto,
  Layer,
  LayerParams,
  NodeType,
  PaletteItemDto,
  Point2,
  PulseCalibrationDto,
  RenderEntityDto,
  RenderSubpathDto,
  RotaryCalibrationDto,
  SerialPortDto,
  SketchConstraint,
  SketchSolveReport,
  SubPath,
  ToolpathSegment,
  WorkspaceSnapshot,
} from "../types/beeworks";

export function isTauriRuntime(): boolean {
  return (
    typeof window !== "undefined" &&
    ("__TAURI_INTERNALS__" in window || "__TAURI__" in window)
  );
}

const WEB_PALETTE: PaletteItemDto[] = [
  { pen_index: 0, name: "Ouro Corte", hex: "#F5B800", rgb: [245, 184, 0], default_mode: "Cut" },
  { pen_index: 1, name: "Azul Preview", hex: "#38BDF8", rgb: [56, 189, 248], default_mode: "Engrave" },
  { pen_index: 2, name: "Teal Furação", hex: "#2DD4BF", rgb: [45, 212, 191], default_mode: "Hole" },
  { pen_index: 3, name: "Violeta", hex: "#A78BFA", rgb: [167, 139, 250], default_mode: "Cut" },
  { pen_index: 4, name: "Esmeralda", hex: "#4ADE80", rgb: [74, 222, 128], default_mode: "Cut" },
  { pen_index: 5, name: "Âmbar Industrial", hex: "#F59E0B", rgb: [245, 158, 11], default_mode: "Cut" },
  { pen_index: 6, name: "Cobalto", hex: "#60A5FA", rgb: [96, 165, 250], default_mode: "Engrave" },
  { pen_index: 7, name: "Branco Gelo", hex: "#F4F5F7", rgb: [244, 245, 247], default_mode: "Cut" },
  { pen_index: 8, name: "Ciano", hex: "#22D3EE", rgb: [34, 211, 238], default_mode: "Cut" },
  { pen_index: 9, name: "Lavanda", hex: "#C084FC", rgb: [192, 132, 252], default_mode: "Engrave" },
  { pen_index: 10, name: "Lima", hex: "#A3E635", rgb: [163, 230, 53], default_mode: "Cut" },
  { pen_index: 11, name: "Laranja Tático", hex: "#FB923C", rgb: [251, 146, 60], default_mode: "Cut" },
  { pen_index: 12, name: "Índigo", hex: "#818CF8", rgb: [129, 140, 248], default_mode: "Cut" },
  { pen_index: 13, name: "Menta", hex: "#34D399", rgb: [52, 211, 153], default_mode: "Cut" },
  { pen_index: 14, name: "Amarelo Claro", hex: "#FDE047", rgb: [253, 224, 71], default_mode: "Cut" },
  { pen_index: 15, name: "Ardósia", hex: "#94A3B8", rgb: [148, 163, 184], default_mode: "Engrave" },
];

function computeBBox(points: Point2[]) {
  if (points.length === 0) return null;
  let min_x = points[0].x;
  let min_y = points[0].y;
  let max_x = points[0].x;
  let max_y = points[0].y;
  for (const p of points) {
    if (p.x < min_x) min_x = p.x;
    if (p.y < min_y) min_y = p.y;
    if (p.x > max_x) max_x = p.x;
    if (p.y > max_y) max_y = p.y;
  }
  return { min_x, min_y, max_x, max_y };
}

function makeDefaultLayer(pen: number): Layer {
  const sw = WEB_PALETTE[pen % WEB_PALETTE.length];
  const engrave = sw.default_mode === "Engrave";
  return {
    id: sw.pen_index,
    name: `C${String(sw.pen_index).padStart(2, "0")} · ${sw.name}`,
    color_hex: sw.hex,
    params: {
      pen_index: sw.pen_index,
      work_mode: sw.default_mode,
      is_output: true,
      air_blow: true,
      use_laser1: true,
      use_laser2: false,
      speed_mms: engrave ? 300 : 25,
      laser1_work_power_pct: engrave ? 25 : 70,
      laser1_corner_power_pct: engrave ? 15 : 45,
      laser2_work_power_pct: 0,
      laser2_corner_power_pct: 0,
      overlap_mm: 0,
      laser_on_delay_ms: 0,
      laser_off_delay_ms: 0,
      scan_gap_mm: 0.08,
      engrave_direction: "XSwing",
    },
  };
}

function makeRectPoints(x: number, y: number, w: number, h: number): Point2[] {
  return [
    { x, y },
    { x: x + w, y },
    { x: x + w, y: y + h },
    { x, y: y + h },
  ];
}

const KAPPA = 0.5522847498307936;

function lerpPt(a: Point2, b: Point2, t: number): Point2 {
  return { x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t };
}

function sampleSubPath(sp: SubPath): RenderSubpathDto {
  const n = sp.nodes.length;
  if (n === 0) return { points: [], closed: sp.closed };
  if (n === 1) return { points: [{ ...sp.nodes[0].pos }], closed: sp.closed };
  const pts: Point2[] = [{ ...sp.nodes[0].pos }];
  const segCount = sp.closed ? n : n - 1;
  for (let i = 0; i < segCount; i++) {
    const a = sp.nodes[i];
    const b = sp.nodes[(i + 1) % n];
    if (!a.handle_out && !b.handle_in) {
      if (!(sp.closed && i === segCount - 1)) {
        pts.push({ ...b.pos });
      }
    } else {
      const p0 = a.pos;
      const p1 = a.handle_out ?? a.pos;
      const p2 = b.handle_in ?? b.pos;
      const p3 = b.pos;
      const steps = 48;
      for (let s = 1; s <= steps; s++) {
        if (sp.closed && i === segCount - 1 && s === steps) continue;
        const t = s / steps;
        const mt = 1 - t;
        pts.push({
          x: mt * mt * mt * p0.x + 3 * mt * mt * t * p1.x + 3 * mt * t * t * p2.x + t * t * t * p3.x,
          y: mt * mt * mt * p0.y + 3 * mt * mt * t * p1.y + 3 * mt * t * t * p2.y + t * t * t * p3.y,
        });
      }
    }
  }
  return { points: pts, closed: sp.closed };
}

function buildEllipseSubPath(cx: number, cy: number, rx: number, ry: number): SubPath {
  const kx = rx * KAPPA;
  const ky = ry * KAPPA;
  return {
    closed: true,
    nodes: [
      {
        pos: { x: cx + rx, y: cy },
        handle_in: { x: cx + rx, y: cy - ky },
        handle_out: { x: cx + rx, y: cy + ky },
        node_type: "Symmetrical",
      },
      {
        pos: { x: cx, y: cy + ry },
        handle_in: { x: cx + kx, y: cy + ry },
        handle_out: { x: cx - kx, y: cy + ry },
        node_type: "Symmetrical",
      },
      {
        pos: { x: cx - rx, y: cy },
        handle_in: { x: cx - rx, y: cy + ky },
        handle_out: { x: cx - rx, y: cy - ky },
        node_type: "Symmetrical",
      },
      {
        pos: { x: cx, y: cy - ry },
        handle_in: { x: cx - kx, y: cy - ry },
        handle_out: { x: cx + kx, y: cy - ry },
        node_type: "Symmetrical",
      },
    ],
  };
}

function buildRoundedRectSubPath(
  x: number,
  y: number,
  w: number,
  h: number,
  radii: [number, number, number, number]
): SubPath {
  const maxR = Math.max(0, Math.min(w, h) * 0.5 - 1e-4);
  const [tl, tr, br, bl] = radii.map((r) => Math.max(0, Math.min(maxR, r))) as [
    number,
    number,
    number,
    number,
  ];
  const nodes: BezierNode[] = [];
  const push = (pos: Point2, handle_in: Point2 | null, handle_out: Point2 | null) =>
    nodes.push({ pos, handle_in, handle_out, node_type: "Cusp" });

  // Top-Left corner
  if (tl > 1e-4) {
    push({ x, y: y + tl }, null, { x, y: y + tl * (1 - KAPPA) });
    push({ x: x + tl, y }, { x: x + tl * (1 - KAPPA), y }, null);
  } else {
    push({ x, y }, null, null);
  }
  // Top-Right corner
  if (tr > 1e-4) {
    push({ x: x + w - tr, y }, null, { x: x + w - tr * (1 - KAPPA), y });
    push({ x: x + w, y: y + tr }, { x: x + w, y: y + tr * (1 - KAPPA) }, null);
  } else {
    push({ x: x + w, y }, null, null);
  }
  // Bottom-Right corner
  if (br > 1e-4) {
    push({ x: x + w, y: y + h - br }, null, { x: x + w, y: y + h - br * (1 - KAPPA) });
    push({ x: x + w - br, y: y + h }, { x: x + w - br * (1 - KAPPA), y: y + h }, null);
  } else {
    push({ x: x + w, y: y + h }, null, null);
  }
  // Bottom-Left corner
  if (bl > 1e-4) {
    push({ x: x + bl, y: y + h }, null, { x: x + bl * (1 - KAPPA), y: y + h });
    push({ x, y: y + h - bl }, { x, y: y + h - bl * (1 - KAPPA) }, null);
  } else {
    push({ x, y: y + h }, null, null);
  }
  return { nodes, closed: true };
}

function alignBezierContinuity(node: BezierNode, movedOut: boolean) {
  if (node.node_type === "Cusp") return;
  if (movedOut) {
    if (!node.handle_out) return;
    const dx = node.handle_out.x - node.pos.x;
    const dy = node.handle_out.y - node.pos.y;
    const len = Math.hypot(dx, dy);
    if (len < 1e-6) return;
    const prevLen =
      node.node_type === "Symmetrical" || !node.handle_in
        ? len
        : Math.hypot(node.handle_in.x - node.pos.x, node.handle_in.y - node.pos.y);
    node.handle_in = {
      x: node.pos.x - (dx / len) * prevLen,
      y: node.pos.y - (dy / len) * prevLen,
    };
  } else {
    if (!node.handle_in) return;
    const dx = node.handle_in.x - node.pos.x;
    const dy = node.handle_in.y - node.pos.y;
    const len = Math.hypot(dx, dy);
    if (len < 1e-6) return;
    const prevLen =
      node.node_type === "Symmetrical" || !node.handle_out
        ? len
        : Math.hypot(node.handle_out.x - node.pos.x, node.handle_out.y - node.pos.y);
    node.handle_out = {
      x: node.pos.x - (dx / len) * prevLen,
      y: node.pos.y - (dy / len) * prevLen,
    };
  }
}

interface FallbackStateSnapshot {
  snap: WorkspaceSnapshot;
  bezierPaths: Record<number, SubPath[]>;
}

interface PreviewTab {
  id: number;
  snap: WorkspaceSnapshot;
  bezierPaths: Record<number, SubPath[]>;
  undoStack: FallbackStateSnapshot[];
  redoStack: FallbackStateSnapshot[];
  nextEntityId: number;
}

class LocalFallbackStore {
  private tabs: PreviewTab[] = [];
  private activeTabId = 1;
  private nextTabId = 2;
  private clipboard: Array<{ entity: RenderEntityDto; bezier?: SubPath[] }> = [];

  constructor() {
    const l0 = makeDefaultLayer(0);
    const l1 = makeDefaultLayer(1);
    const bp1 = [buildRoundedRectSubPath(500, 350, 300, 200, [8, 8, 8, 8])];
    const e1 = sampleSubPath(bp1[0]).points;
    const bp2 = [buildEllipseSubPath(565, 450, 26, 26)];
    const e2 = sampleSubPath(bp2[0]).points;
    const bp3 = [buildRoundedRectSubPath(620, 405, 140, 90, [4, 4, 4, 4])];
    const e3 = sampleSubPath(bp3[0]).points;
    this.tabs.push({
      id: 1,
      nextEntityId: 4,
      undoStack: [],
      redoStack: [],
      bezierPaths: {
        1: bp1,
        2: bp2,
        3: bp3,
      },
      snap: {
        tabs: [{ id: 1, name: "Projeto BeeWorks 01", dirty: false }],
        active_tab_id: 1,
        has_clipboard: false,
        doc_name: "Projeto BeeWorks 01",
        bed_width_mm: 1300,
        bed_height_mm: 900,
        layers: [l0, l1],
        entities: [
          {
            id: 1,
            layer_id: 0,
            group_id: null,
            name: "Placa Externa",
            visible: true,
            locked: false,
            color_hex: l0.color_hex,
            bbox: computeBBox(e1),
            subpaths: [{ points: e1, closed: true }],
            bezier_subpaths: this.clone(bp1),
            corner_radii: [8, 8, 8, 8],
          },
          {
            id: 2,
            layer_id: 0,
            group_id: null,
            name: "Furo Fixação",
            visible: true,
            locked: false,
            color_hex: l0.color_hex,
            bbox: computeBBox(e2),
            subpaths: [{ points: e2, closed: true }],
            bezier_subpaths: this.clone(bp2),
            corner_radii: null,
          },
          {
            id: 3,
            layer_id: 1,
            group_id: null,
            name: "Selo Gravação",
            visible: true,
            locked: false,
            color_hex: l1.color_hex,
            bbox: computeBBox(e3),
            subpaths: [{ points: e3, closed: true }],
            bezier_subpaths: this.clone(bp3),
            corner_radii: [4, 4, 4, 4],
          },
        ],
        palette: WEB_PALETTE,
        can_undo: false,
        can_redo: false,
        layer_errors: [],
        cam_plan: null,
      },
    });
  }

  private clone<T>(v: T): T {
    return JSON.parse(JSON.stringify(v)) as T;
  }

  private active(): PreviewTab {
    return this.tabs.find((t) => t.id === this.activeTabId) ?? this.tabs[0];
  }

  private buildSnapshot(): WorkspaceSnapshot {
    const tab = this.active();
    const out = this.clone(tab.snap);
    for (const ent of out.entities) {
      if (tab.bezierPaths[ent.id]) {
        ent.bezier_subpaths = this.clone(tab.bezierPaths[ent.id]);
      }
    }
    out.tabs = this.tabs.map((t) => ({
      id: t.id,
      name: t.snap.doc_name,
      dirty: t.undoStack.length > 0,
    }));
    out.active_tab_id = tab.id;
    out.has_clipboard = this.clipboard.length > 0;
    out.can_undo = tab.undoStack.length > 0;
    out.can_redo = tab.redoStack.length > 0;
    return out;
  }

  private checkpoint() {
    const tab = this.active();
    tab.undoStack.push({
      snap: this.clone(tab.snap),
      bezierPaths: this.clone(tab.bezierPaths),
    });
    tab.redoStack = [];
  }

  private ensureLayer(pen: number): Layer {
    const tab = this.active();
    const found = tab.snap.layers.find((l) => l.id === pen);
    if (found) return found;
    const created = makeDefaultLayer(pen);
    tab.snap.layers.push(created);
    return created;
  }

  private ensureBezier(ent: RenderEntityDto): SubPath[] {
    const tab = this.active();
    if (!tab.bezierPaths[ent.id]) {
      tab.bezierPaths[ent.id] = ent.subpaths.map((sp) => ({
        closed: sp.closed,
        nodes: sp.points.map((p) => ({
          pos: { ...p },
          handle_in: null,
          handle_out: null,
          node_type: "Cusp" as NodeType,
        })),
      }));
    }
    return tab.bezierPaths[ent.id];
  }

  private syncEntityFromBezier(ent: RenderEntityDto, subpaths: SubPath[]) {
    ent.subpaths = subpaths.map(sampleSubPath);
    ent.bezier_subpaths = this.clone(subpaths);
    ent.bbox = computeBBox(ent.subpaths.flatMap((s) => s.points));
  }

  getWorkspace() {
    return this.buildSnapshot();
  }

  createTab(name?: string, w = 1300, h = 900) {
    const id = this.nextTabId++;
    this.tabs.push({
      id,
      nextEntityId: 1,
      undoStack: [],
      redoStack: [],
      bezierPaths: {},
      snap: {
        tabs: [],
        active_tab_id: id,
        has_clipboard: false,
        doc_name: name ?? `Sem Título-${id}`,
        bed_width_mm: w,
        bed_height_mm: h,
        layers: [makeDefaultLayer(0), makeDefaultLayer(1)],
        entities: [],
        palette: WEB_PALETTE,
        can_undo: false,
        can_redo: false,
        layer_errors: [],
        cam_plan: null,
      },
    });
    this.activeTabId = id;
    return this.buildSnapshot();
  }

  switchTab(id: number) {
    if (this.tabs.some((t) => t.id === id)) this.activeTabId = id;
    return this.buildSnapshot();
  }

  closeTab(id: number) {
    if (this.tabs.length <= 1) {
      return this.createTab();
    }
    const idx = this.tabs.findIndex((t) => t.id === id);
    if (idx >= 0) {
      this.tabs.splice(idx, 1);
      if (this.activeTabId === id) {
        this.activeTabId = this.tabs[Math.min(idx, this.tabs.length - 1)].id;
      }
    }
    return this.buildSnapshot();
  }

  setBedSize(w: number, h: number, name?: string) {
    this.checkpoint();
    const tab = this.active();
    tab.snap.bed_width_mm = w;
    tab.snap.bed_height_mm = h;
    if (name) tab.snap.doc_name = name;
    return this.buildSnapshot();
  }

  addEntity(
    pts: Point2[],
    closed: boolean,
    pen: number,
    name: string,
    cornerRadii: [number, number, number, number] | null = null,
    initialSubpaths?: SubPath[]
  ) {
    this.checkpoint();
    const layer = this.ensureLayer(pen);
    const tab = this.active();
    const id = tab.nextEntityId++;
    const subpathsToStore: SubPath[] = initialSubpaths
      ? this.clone(initialSubpaths)
      : [
          {
            closed,
            nodes: pts.map((p) => ({
              pos: { ...p },
              handle_in: null,
              handle_out: null,
              node_type: "Cusp" as NodeType,
            })),
          },
        ];
    const renderSubpaths = subpathsToStore.map(sampleSubPath);
    const bbox = computeBBox(renderSubpaths.flatMap((s) => s.points));
    tab.snap.entities.push({
      id,
      layer_id: layer.id,
      group_id: null,
      name,
      visible: true,
      locked: false,
      color_hex: layer.color_hex,
      bbox,
      subpaths: renderSubpaths,
      bezier_subpaths: this.clone(subpathsToStore),
      corner_radii: cornerRadii,
      is_construction: false,
    });
    tab.bezierPaths[id] = subpathsToStore;
    return this.buildSnapshot();
  }

  deleteEntities(ids: number[]) {
    this.checkpoint();
    const set = new Set(ids);
    const tab = this.active();
    tab.snap.entities = tab.snap.entities.filter((e) => !set.has(e.id));
    for (const id of ids) delete tab.bezierPaths[id];
    return this.buildSnapshot();
  }

  copySelection(ids: number[]) {
    const set = new Set(ids);
    const tab = this.active();
    this.clipboard = tab.snap.entities
      .filter((e) => set.has(e.id))
      .map((e) => ({
        entity: this.clone(e),
        bezier: tab.bezierPaths[e.id] ? this.clone(tab.bezierPaths[e.id]) : undefined,
      }));
    return this.buildSnapshot();
  }

  pasteClipboard(dx: number, dy: number) {
    if (this.clipboard.length === 0) return this.buildSnapshot();
    this.checkpoint();
    const tab = this.active();
    for (const item of this.clipboard) {
      const cloned = this.clone(item.entity);
      const newId = tab.nextEntityId++;
      cloned.id = newId;
      for (const sp of cloned.subpaths) {
        sp.points = sp.points.map((p) => ({ x: p.x + dx, y: p.y + dy }));
      }
      if (item.bezier) {
        tab.bezierPaths[newId] = this.clone(item.bezier).map((sp) => ({
          ...sp,
          nodes: sp.nodes.map((n) => ({
            ...n,
            pos: { x: n.pos.x + dx, y: n.pos.y + dy },
            handle_in: n.handle_in ? { x: n.handle_in.x + dx, y: n.handle_in.y + dy } : null,
            handle_out: n.handle_out ? { x: n.handle_out.x + dx, y: n.handle_out.y + dy } : null,
          })),
        }));
      }
      cloned.bbox = computeBBox(cloned.subpaths.flatMap((s) => s.points));
      tab.snap.entities.push(cloned);
    }
    return this.buildSnapshot();
  }

  duplicateSelection(ids: number[], dx: number, dy: number) {
    this.copySelection(ids);
    return this.pasteClipboard(dx, dy);
  }

  transformSelection(req: {
    ids: number[];
    dx: number;
    dy: number;
    scale_x?: number;
    scale_y?: number;
    rotate_deg?: number;
    pivot_x?: number;
    pivot_y?: number;
    skew_x_deg?: number;
    skew_y_deg?: number;
  }) {
    const tab = this.active();
    const targets = tab.snap.entities.filter((e) => req.ids.includes(e.id));
    if (targets.length === 0) return this.buildSnapshot();
    this.checkpoint();
    const allBb = computeBBox(targets.flatMap((t) => t.subpaths.flatMap((s) => s.points)));
    const px = req.pivot_x ?? (allBb ? (allBb.min_x + allBb.max_x) * 0.5 : 0);
    const py = req.pivot_y ?? (allBb ? (allBb.min_y + allBb.max_y) * 0.5 : 0);
    const sx = req.scale_x ?? 1;
    const sy = req.scale_y ?? 1;
    const rad = ((req.rotate_deg ?? 0) * Math.PI) / 180;
    const cos = Math.cos(rad);
    const sin = Math.sin(rad);
    const tSkewX = Math.tan(((req.skew_x_deg ?? 0) * Math.PI) / 180);
    const tSkewY = Math.tan(((req.skew_y_deg ?? 0) * Math.PI) / 180);

    const mapPt = (pt: Point2): Point2 => {
      const lx = (pt.x - px) * sx;
      const ly = (pt.y - py) * sy;
      const kx = lx + ly * tSkewX;
      const ky = ly + lx * tSkewY;
      const rx = kx * cos - ky * sin;
      const ry = kx * sin + ky * cos;
      return { x: px + rx + req.dx, y: py + ry + req.dy };
    };

    for (const ent of targets) {
      if (Math.abs(req.rotate_deg ?? 0) > 1e-4 || Math.abs(req.skew_x_deg ?? 0) > 1e-4 || Math.abs(req.skew_y_deg ?? 0) > 1e-4) {
        ent.corner_radii = null;
      }
      if (tab.bezierPaths[ent.id]) {
        for (const sp of tab.bezierPaths[ent.id]) {
          sp.nodes = sp.nodes.map((n) => ({
            ...n,
            pos: mapPt(n.pos),
            handle_in: n.handle_in ? mapPt(n.handle_in) : null,
            handle_out: n.handle_out ? mapPt(n.handle_out) : null,
          }));
        }
        this.syncEntityFromBezier(ent, tab.bezierPaths[ent.id]);
      } else {
        for (const sp of ent.subpaths) {
          sp.points = sp.points.map(mapPt);
        }
        ent.bbox = computeBBox(ent.subpaths.flatMap((s) => s.points));
      }
    }
    return this.buildSnapshot();
  }

  setSelectionBounds(req: {
    ids: number[];
    anchor: Anchor9;
    x_mm?: number;
    y_mm?: number;
    width_mm?: number;
    height_mm?: number;
    keep_aspect: boolean;
  }) {
    const tab = this.active();
    const targets = tab.snap.entities.filter((e) => req.ids.includes(e.id));
    const bb = computeBBox(targets.flatMap((t) => t.subpaths.flatMap((s) => s.points)));
    if (!bb) return this.buildSnapshot();
    const w = Math.max(0.1, bb.max_x - bb.min_x);
    const h = Math.max(0.1, bb.max_y - bb.min_y);
    const sx = req.width_mm ? req.width_mm / w : req.height_mm && req.keep_aspect ? req.height_mm / h : 1;
    const sy = req.height_mm ? req.height_mm / h : req.width_mm && req.keep_aspect ? req.width_mm / w : 1;
    const cx = (bb.min_x + bb.max_x) * 0.5;
    const cy = (bb.min_y + bb.max_y) * 0.5;
    const ax = req.anchor.includes("left") ? bb.min_x : req.anchor.includes("right") ? bb.max_x : cx;
    const ay = req.anchor.includes("top") ? bb.min_y : req.anchor.includes("bottom") ? bb.max_y : cy;
    return this.transformSelection({
      ids: req.ids,
      dx: (req.x_mm ?? ax) - ax,
      dy: (req.y_mm ?? ay) - ay,
      scale_x: sx,
      scale_y: sy,
      pivot_x: ax,
      pivot_y: ay,
    });
  }

  alignSelection(ids: number[], op: AlignOp) {
    const tab = this.active();
    const targets = tab.snap.entities.filter((e) => ids.includes(e.id) && e.bbox);
    const selBb = computeBBox(targets.flatMap((t) => t.subpaths.flatMap((s) => s.points)));
    if (!selBb) return this.buildSnapshot();
    this.checkpoint();
    if (op === "center_on_bed") {
      const dx = tab.snap.bed_width_mm * 0.5 - (selBb.min_x + selBb.max_x) * 0.5;
      const dy = tab.snap.bed_height_mm * 0.5 - (selBb.min_y + selBb.max_y) * 0.5;
      for (const ent of targets) {
        for (const sp of ent.subpaths) sp.points = sp.points.map((p) => ({ x: p.x + dx, y: p.y + dy }));
        if (tab.bezierPaths[ent.id]) {
          for (const sp of tab.bezierPaths[ent.id]) {
            sp.nodes = sp.nodes.map((n) => ({
              ...n,
              pos: { x: n.pos.x + dx, y: n.pos.y + dy },
              handle_in: n.handle_in ? { x: n.handle_in.x + dx, y: n.handle_in.y + dy } : null,
              handle_out: n.handle_out ? { x: n.handle_out.x + dx, y: n.handle_out.y + dy } : null,
            }));
          }
        }
        ent.bbox = computeBBox(ent.subpaths.flatMap((s) => s.points));
      }
    } else {
      for (const ent of targets) {
        if (!ent.bbox) continue;
        let dx = 0;
        let dy = 0;
        if (op === "left") dx = selBb.min_x - ent.bbox.min_x;
        if (op === "right") dx = selBb.max_x - ent.bbox.max_x;
        if (op === "top") dy = selBb.min_y - ent.bbox.min_y;
        if (op === "bottom") dy = selBb.max_y - ent.bbox.max_y;
        if (op === "center_horizontal")
          dx = (selBb.min_x + selBb.max_x) * 0.5 - (ent.bbox.min_x + ent.bbox.max_x) * 0.5;
        if (op === "center_vertical")
          dy = (selBb.min_y + selBb.max_y) * 0.5 - (ent.bbox.min_y + ent.bbox.max_y) * 0.5;
        for (const sp of ent.subpaths) sp.points = sp.points.map((p) => ({ x: p.x + dx, y: p.y + dy }));
        if (tab.bezierPaths[ent.id]) {
          for (const sp of tab.bezierPaths[ent.id]) {
            sp.nodes = sp.nodes.map((n) => ({
              ...n,
              pos: { x: n.pos.x + dx, y: n.pos.y + dy },
              handle_in: n.handle_in ? { x: n.handle_in.x + dx, y: n.handle_in.y + dy } : null,
              handle_out: n.handle_out ? { x: n.handle_out.x + dx, y: n.handle_out.y + dy } : null,
            }));
          }
        }
        ent.bbox = computeBBox(ent.subpaths.flatMap((s) => s.points));
      }
    }
    return this.buildSnapshot();
  }

  assignLayer(ids: number[], pen: number) {
    this.checkpoint();
    const layer = this.ensureLayer(pen);
    const set = new Set(ids);
    for (const ent of this.active().snap.entities) {
      if (set.has(ent.id)) {
        ent.layer_id = layer.id;
        ent.color_hex = layer.color_hex;
      }
    }
    return this.buildSnapshot();
  }

  updateLayer(layerId: number, params: LayerParams) {
    this.checkpoint();
    const layer = this.active().snap.layers.find((l) => l.id === layerId);
    if (layer) layer.params = params;
    return this.buildSnapshot();
  }

  moveLayerOrder(layerId: number, delta: number) {
    const layers = this.active().snap.layers;
    const idx = layers.findIndex((l) => l.id === layerId);
    if (idx < 0) return this.buildSnapshot();
    const next = Math.max(0, Math.min(layers.length - 1, idx + delta));
    if (next !== idx) {
      this.checkpoint();
      const [item] = layers.splice(idx, 1);
      layers.splice(next, 0, item);
    }
    return this.buildSnapshot();
  }

  toggleLayerOutput(layerId: number, isOutput: boolean) {
    this.checkpoint();
    const layer = this.active().snap.layers.find((l) => l.id === layerId);
    if (layer) layer.params.is_output = isOutput;
    return this.buildSnapshot();
  }

  undo() {
    const tab = this.active();
    const prev = tab.undoStack.pop();
    if (!prev) return this.buildSnapshot();
    tab.redoStack.push({
      snap: this.clone(tab.snap),
      bezierPaths: this.clone(tab.bezierPaths),
    });
    tab.snap = prev.snap;
    tab.bezierPaths = prev.bezierPaths;
    return this.buildSnapshot();
  }

  redo() {
    const tab = this.active();
    const next = tab.redoStack.pop();
    if (!next) return this.buildSnapshot();
    tab.undoStack.push({
      snap: this.clone(tab.snap),
      bezierPaths: this.clone(tab.bezierPaths),
    });
    tab.snap = next.snap;
    tab.bezierPaths = next.bezierPaths;
    return this.buildSnapshot();
  }

  getEntityNodes(entityId: number): EntityNodesDto {
    const tab = this.active();
    const ent = tab.snap.entities.find((e) => e.id === entityId);
    if (!ent) return { entity_id: entityId, subpaths: [], corner_radii: null };
    const subpaths = this.ensureBezier(ent);
    return {
      entity_id: entityId,
      subpaths: this.clone(subpaths),
      corner_radii: ent.corner_radii ?? null,
    };
  }

  commitNodeEdit(
    entityId: number,
    edit:
      | { op: "move_node"; subpath_idx: number; node_idx: number; dx: number; dy: number }
      | { op: "move_handle"; subpath_idx: number; node_idx: number; is_out: boolean; new_pos: Point2 }
      | { op: "set_node_type"; subpath_idx: number; node_idx: number; node_type: NodeType }
      | { op: "insert_node"; subpath_idx: number; seg_idx: number; t: number }
      | { op: "delete_node"; subpath_idx: number; node_idx: number }
      | { op: "segment_to_line"; subpath_idx: number; seg_idx: number }
      | { op: "segment_to_curve"; subpath_idx: number; seg_idx: number }
      | {
          op: "set_segment_handles";
          subpath_idx: number;
          seg_idx: number;
          handle_out: Point2;
          handle_in: Point2;
        }
  ): WorkspaceSnapshot {
    const tab = this.active();
    const ent = tab.snap.entities.find((e) => e.id === entityId);
    if (!ent) return this.buildSnapshot();
    this.checkpoint();
    const sps = this.ensureBezier(ent);
    const sp = sps[edit.subpath_idx];
    if (!sp) return this.buildSnapshot();

    if (edit.op === "move_node") {
      const n = sp.nodes[edit.node_idx];
      if (n) {
        n.pos = { x: n.pos.x + edit.dx, y: n.pos.y + edit.dy };
        if (n.handle_in) n.handle_in = { x: n.handle_in.x + edit.dx, y: n.handle_in.y + edit.dy };
        if (n.handle_out) n.handle_out = { x: n.handle_out.x + edit.dx, y: n.handle_out.y + edit.dy };
      }
    } else if (edit.op === "move_handle") {
      const n = sp.nodes[edit.node_idx];
      if (n) {
        if (edit.is_out) n.handle_out = { ...edit.new_pos };
        else n.handle_in = { ...edit.new_pos };
        alignBezierContinuity(n, edit.is_out);
      }
    } else if (edit.op === "set_node_type") {
      const n = sp.nodes[edit.node_idx];
      if (n) {
        n.node_type = edit.node_type;
        alignBezierContinuity(n, Boolean(n.handle_out));
      }
    } else if (edit.op === "insert_node") {
      const count = sp.nodes.length;
      if (count >= 2 && edit.seg_idx < (sp.closed ? count : count - 1)) {
        const nextIdx = (edit.seg_idx + 1) % count;
        const a = sp.nodes[edit.seg_idx];
        const b = sp.nodes[nextIdx];
        const t = Math.max(0.01, Math.min(0.99, edit.t));
        if (!a.handle_out && !b.handle_in) {
          const mid = lerpPt(a.pos, b.pos, t);
          sp.nodes.splice(edit.seg_idx + 1, 0, {
            pos: mid,
            handle_in: null,
            handle_out: null,
            node_type: "Cusp",
          });
        } else {
          const p0 = a.pos;
          const p1 = a.handle_out ?? a.pos;
          const p2 = b.handle_in ?? b.pos;
          const p3 = b.pos;
          const q0 = lerpPt(p0, p1, t);
          const q1 = lerpPt(p1, p2, t);
          const q2 = lerpPt(p2, p3, t);
          const r0 = lerpPt(q0, q1, t);
          const r1 = lerpPt(q1, q2, t);
          const s = lerpPt(r0, r1, t);
          a.handle_out = q0;
          b.handle_in = q2;
          sp.nodes.splice(edit.seg_idx + 1, 0, {
            pos: s,
            handle_in: r0,
            handle_out: r1,
            node_type: "Smooth",
          });
        }
      }
    } else if (edit.op === "delete_node") {
      const minNodes = sp.closed ? 3 : 2;
      if (sp.nodes.length > minNodes && edit.node_idx < sp.nodes.length) {
        sp.nodes.splice(edit.node_idx, 1);
      }
    } else if (edit.op === "segment_to_line") {
      const count = sp.nodes.length;
      if (count >= 2) {
        sp.nodes[edit.seg_idx].handle_out = null;
        sp.nodes[(edit.seg_idx + 1) % count].handle_in = null;
      }
    } else if (edit.op === "segment_to_curve") {
      const count = sp.nodes.length;
      if (count >= 2) {
        const a = sp.nodes[edit.seg_idx];
        const b = sp.nodes[(edit.seg_idx + 1) % count];
        a.handle_out = lerpPt(a.pos, b.pos, 1 / 3);
        b.handle_in = lerpPt(a.pos, b.pos, 2 / 3);
      }
    } else if (edit.op === "set_segment_handles") {
      const count = sp.nodes.length;
      if (count >= 2) {
        sp.nodes[edit.seg_idx].handle_out = { ...edit.handle_out };
        sp.nodes[(edit.seg_idx + 1) % count].handle_in = { ...edit.handle_in };
      }
    }

    ent.corner_radii = null;
    this.syncEntityFromBezier(ent, sps);
    return this.buildSnapshot();
  }

  nodeTopologyOp(
    entityId: number,
    subpathIdx: number,
    nodeIdx: number,
    op: "close" | "join_ends" | "break_at_node" | "reverse" | "set_start_node"
  ): WorkspaceSnapshot {
    const tab = this.active();
    const ent = tab.snap.entities.find((e) => e.id === entityId);
    if (!ent) return this.buildSnapshot();
    this.checkpoint();
    const sps = this.ensureBezier(ent);
    const sp = sps[subpathIdx];
    if (!sp || sp.nodes.length === 0) return this.buildSnapshot();

    if (op === "close" || op === "join_ends") {
      sp.closed = true;
    } else if (op === "reverse") {
      sp.nodes.reverse();
      for (const n of sp.nodes) {
        const tmp = n.handle_in;
        n.handle_in = n.handle_out;
        n.handle_out = tmp;
      }
    } else if (op === "set_start_node") {
      if (sp.closed && nodeIdx < sp.nodes.length) {
        sp.nodes = [...sp.nodes.slice(nodeIdx), ...sp.nodes.slice(0, nodeIdx)];
      }
    } else if (op === "break_at_node") {
      if (sp.closed && nodeIdx < sp.nodes.length) {
        sp.nodes = [...sp.nodes.slice(nodeIdx), ...sp.nodes.slice(0, nodeIdx)];
        sp.closed = false;
      } else if (!sp.closed && nodeIdx > 0 && nodeIdx < sp.nodes.length - 1) {
        const left = sp.nodes.slice(0, nodeIdx + 1);
        const right = sp.nodes.slice(nodeIdx);
        sp.nodes = left;
        sps.splice(subpathIdx + 1, 0, { closed: false, nodes: right });
      }
    }

    ent.corner_radii = null;
    this.syncEntityFromBezier(ent, sps);
    return this.buildSnapshot();
  }

  applyCornerRadii4(ids: number[], radii: [number, number, number, number]): WorkspaceSnapshot {
    const tab = this.active();
    const targets = tab.snap.entities.filter((e) => ids.includes(e.id) && e.bbox);
    if (targets.length === 0) return this.buildSnapshot();
    this.checkpoint();
    for (const ent of targets) {
      if (ent.corner_radii != null) {
        const bb = ent.bbox!;
        const w = Math.max(0.2, bb.max_x - bb.min_x);
        const h = Math.max(0.2, bb.max_y - bb.min_y);
        const maxR = Math.max(0, Math.min(w, h) * 0.5 - 1e-4);
        const clamped = radii.map((r) => Math.max(0, Math.min(maxR, r))) as [
          number,
          number,
          number,
          number,
        ];
        const sp = buildRoundedRectSubPath(bb.min_x, bb.min_y, w, h, clamped);
        tab.bezierPaths[ent.id] = [sp];
        ent.corner_radii = clamped;
        this.syncEntityFromBezier(ent, [sp]);
      } else {
        const sps = filletSubPathCorners(this.ensureBezier(ent), radii[0]);
        tab.bezierPaths[ent.id] = sps;
        ent.corner_radii = null;
        this.syncEntityFromBezier(ent, sps);
      }
    }
    return this.buildSnapshot();
  }

  moveNodesBatch(entityId: number, nodes: Array<[number, number]>, dx: number, dy: number): WorkspaceSnapshot {
    const tab = this.active();
    const ent = tab.snap.entities.find((e) => e.id === entityId);
    if (!ent || nodes.length === 0) return this.buildSnapshot();
    this.checkpoint();
    const sps = this.ensureBezier(ent);
    for (const [spIdx, nodeIdx] of nodes) {
      const n = sps[spIdx]?.nodes[nodeIdx];
      if (!n) continue;
      n.pos = { x: n.pos.x + dx, y: n.pos.y + dy };
      if (n.handle_in) n.handle_in = { x: n.handle_in.x + dx, y: n.handle_in.y + dy };
      if (n.handle_out) n.handle_out = { x: n.handle_out.x + dx, y: n.handle_out.y + dy };
    }
    ent.corner_radii = null;
    this.syncEntityFromBezier(ent, sps);
    return this.buildSnapshot();
  }

  filletEntityCorners(entityId: number, radiusMm: number, nodes?: Array<[number, number]>): WorkspaceSnapshot {
    const tab = this.active();
    const ent = tab.snap.entities.find((e) => e.id === entityId);
    if (!ent) return this.buildSnapshot();
    this.checkpoint();
    const sps = filletSubPathCorners(this.ensureBezier(ent), radiusMm, nodes);
    tab.bezierPaths[ent.id] = sps;
    ent.corner_radii = null;
    this.syncEntityFromBezier(ent, sps);
    return this.buildSnapshot();
  }

  importBytesWeb(filename: string, base64: string, centerOnBed: boolean): WorkspaceSnapshot {
    const tab = this.active();
    const shapes = parseVectorBytesWeb(
      filename,
      base64,
      tab.snap.bed_width_mm,
      tab.snap.bed_height_mm,
      centerOnBed
    );
    this.checkpoint();
    tab.snap.entities = [];
    tab.bezierPaths = {};
    tab.snap.cam_plan = null;
    tab.snap.sketch = null;
    tab.snap.sketch_report = null;
    for (const sh of shapes) {
      const layer = this.ensureLayer(sh.penIndex);
      const id = tab.nextEntityId++;
      const renderSubpaths = sh.subpaths.map(sampleSubPath);
      const bbox = computeBBox(renderSubpaths.flatMap((s) => s.points));
      tab.bezierPaths[id] = this.clone(sh.subpaths);
      tab.snap.entities.push({
        id,
        layer_id: layer.id,
        group_id: null,
        name: sh.name,
        visible: true,
        locked: false,
        color_hex: layer.color_hex,
        bbox,
        subpaths: renderSubpaths,
        bezier_subpaths: this.clone(sh.subpaths),
        corner_radii: null,
        is_construction: false,
      });
    }
    return this.buildSnapshot();
  }

  exportDocument(format: ExportFormat, onlyOutputLayers: boolean): ExportedFileDto {
    const tab = this.active();
    return exportDocumentWeb(
      tab.snap.doc_name,
      tab.snap.bed_width_mm,
      tab.snap.bed_height_mm,
      tab.snap.layers,
      tab.snap.entities,
      format,
      onlyOutputLayers
    );
  }

  toggleConstruction(ids: number[]): WorkspaceSnapshot {
    if (ids.length === 0) return this.buildSnapshot();
    this.checkpoint();
    const set = new Set(ids);
    for (const ent of this.active().snap.entities) {
      if (set.has(ent.id)) ent.is_construction = !ent.is_construction;
    }
    return this.buildSnapshot();
  }

  private syncSketchWeb() {
    const tab = this.active();
    const sk = tab.snap.sketch;
    if (!sk) {
      tab.snap.sketch_report = null;
      return;
    }
    const report: SketchSolveReport = solveSketchWeb(sk);
    tab.snap.sketch_report = report;
    const synced = sketchToEntitiesWeb(sk);
    tab.snap.entities = tab.snap.entities.filter(
      (e) => !(e.name?.startsWith("Esboço ") || e.name?.startsWith("Construção "))
    );
    const layer0 = this.ensureLayer(0);
    for (const sh of synced) {
      const id = tab.nextEntityId++;
      const renderSubpaths = sh.subpaths.map(sampleSubPath);
      const bbox = computeBBox(renderSubpaths.flatMap((s) => s.points));
      tab.bezierPaths[id] = this.clone(sh.subpaths);
      tab.snap.entities.push({
        id,
        layer_id: layer0.id,
        group_id: null,
        name: sh.name,
        visible: true,
        locked: false,
        color_hex: layer0.color_hex,
        bbox,
        subpaths: renderSubpaths,
        bezier_subpaths: this.clone(sh.subpaths),
        corner_radii: null,
        is_construction: sh.construction,
      });
    }
  }

  createOrOpenSketch(presetPlate: boolean): WorkspaceSnapshot {
    this.checkpoint();
    const tab = this.active();
    if (!tab.snap.sketch || presetPlate) {
      tab.snap.sketch = presetPlate
        ? buildSampleSketchWeb(tab.snap.bed_width_mm * 0.5, tab.snap.bed_height_mm * 0.5)
        : {
            id: 1,
            name: "Esboço 01",
            points: [],
            entities: [],
            variables: [],
            constraints: [],
            next_id: 1,
          };
    }
    this.syncSketchWeb();
    return this.buildSnapshot();
  }

  closeSketch(): WorkspaceSnapshot {
    this.checkpoint();
    const tab = this.active();
    tab.snap.sketch = null;
    tab.snap.sketch_report = null;
    return this.buildSnapshot();
  }

  addSketchLine(req: { x1: number; y1: number; x2: number; y2: number; construction: boolean; auto_h: boolean; auto_v: boolean }): WorkspaceSnapshot {
    this.checkpoint();
    const tab = this.active();
    if (!tab.snap.sketch) this.createOrOpenSketch(false);
    const sk = tab.snap.sketch!;
    const findOrAdd = (x: number, y: number) => {
      const ex = sk.points.find((p) => Math.hypot(p.x - x, p.y - y) <= 0.5);
      if (ex) return ex.id;
      const pid = sk.next_id++;
      sk.points.push({ id: pid, x, y, fixed: false });
      return pid;
    };
    const p1 = findOrAdd(req.x1, req.y1);
    const p2 = findOrAdd(req.x2, req.y2);
    const lid = sk.next_id++;
    sk.entities.push({ kind: "line", id: lid, p1, p2, construction: req.construction });
    if (req.auto_h) sk.constraints.push({ type: "horizontal", line_id: lid });
    else if (req.auto_v) sk.constraints.push({ type: "vertical", line_id: lid });
    this.syncSketchWeb();
    return this.buildSnapshot();
  }

  addSketchCircle(req: { cx: number; cy: number; radius: number; construction: boolean }): WorkspaceSnapshot {
    this.checkpoint();
    const tab = this.active();
    if (!tab.snap.sketch) this.createOrOpenSketch(false);
    const sk = tab.snap.sketch!;
    const ex = sk.points.find((p) => Math.hypot(p.x - req.cx, p.y - req.cy) <= 0.5);
    const cid = ex ? ex.id : sk.next_id++;
    if (!ex) sk.points.push({ id: cid, x: req.cx, y: req.cy, fixed: false });
    sk.entities.push({
      kind: "circle",
      id: sk.next_id++,
      center: cid,
      radius: Math.max(0.5, req.radius),
      construction: req.construction,
    });
    this.syncSketchWeb();
    return this.buildSnapshot();
  }

  addSketchConstraint(constraint: SketchConstraint): WorkspaceSnapshot {
    const tab = this.active();
    if (!tab.snap.sketch) return this.buildSnapshot();
    this.checkpoint();
    tab.snap.sketch.constraints.push(constraint);
    this.syncSketchWeb();
    return this.buildSnapshot();
  }

  addSmartDimension(req: { axis: DistanceAxis; p1?: number; p2?: number; circle_id?: number; is_diameter?: boolean; target_expr: string }): WorkspaceSnapshot {
    const tab = this.active();
    const sk = tab.snap.sketch;
    if (!sk) throw new Error("Abra ou crie um Esboço Paramétrico primeiro.");
    const val = evalSketchExprWeb(req.target_expr, sk.variables);
    this.checkpoint();
    const id = sk.next_id++;
    if (req.circle_id !== undefined) {
      sk.constraints.push({
        type: "radius_or_diameter",
        id,
        circle_id: req.circle_id,
        is_diameter: req.is_diameter ?? true,
        target_expr: req.target_expr,
        value_mm: Math.max(0.1, val),
        reference_only: false,
      });
    } else if (req.p1 !== undefined && req.p2 !== undefined) {
      sk.constraints.push({
        type: "distance_x_y",
        id,
        p1: req.p1,
        p2: req.p2,
        axis: req.axis,
        target_expr: req.target_expr,
        value_mm: Math.abs(val),
        reference_only: false,
      });
    }
    this.syncSketchWeb();
    return this.buildSnapshot();
  }

  editDimensionExpression(dimId: number, targetExpr: string, referenceOnly?: boolean): WorkspaceSnapshot {
    const tab = this.active();
    const sk = tab.snap.sketch;
    if (!sk) return this.buildSnapshot();
    const val = evalSketchExprWeb(targetExpr, sk.variables);
    this.checkpoint();
    for (const c of sk.constraints) {
      if ((c.type === "distance_x_y" || c.type === "radius_or_diameter" || c.type === "angle") && c.id === dimId) {
        c.target_expr = targetExpr;
        if (c.type === "distance_x_y") c.value_mm = Math.abs(val);
        else if (c.type === "radius_or_diameter") c.value_mm = Math.max(0.1, val);
        else c.value_deg = val;
        if (referenceOnly !== undefined) c.reference_only = referenceOnly;
      }
    }
    this.syncSketchWeb();
    return this.buildSnapshot();
  }

  upsertSketchVariable(name: string, valueMm: number, description?: string | null): WorkspaceSnapshot {
    this.checkpoint();
    const tab = this.active();
    if (!tab.snap.sketch) this.createOrOpenSketch(false);
    const sk = tab.snap.sketch!;
    const existing = sk.variables.find((v) => v.name === name);
    if (existing) {
      existing.value_mm = valueMm;
      if (description !== undefined) existing.description = description;
    } else {
      sk.variables.push({ name, value_mm: valueMm, description: description ?? null });
    }
    this.syncSketchWeb();
    return this.buildSnapshot();
  }

  deleteSketchVariable(name: string): WorkspaceSnapshot {
    const tab = this.active();
    if (!tab.snap.sketch) return this.buildSnapshot();
    this.checkpoint();
    tab.snap.sketch.variables = tab.snap.sketch.variables.filter((v) => v.name !== name);
    this.syncSketchWeb();
    return this.buildSnapshot();
  }

  solveAndSyncSketch(): WorkspaceSnapshot {
    this.syncSketchWeb();
    return this.buildSnapshot();
  }

  convertToCurves(ids: number[]): WorkspaceSnapshot {
    const tab = this.active();
    const set = new Set(ids);
    if (ids.length === 0) return this.buildSnapshot();
    this.checkpoint();
    for (const ent of tab.snap.entities) {
      if (!set.has(ent.id)) continue;
      ent.corner_radii = null;
      if (ent.name && !ent.name.endsWith(" (Curva)")) {
        ent.name = `${ent.name} (Curva)`;
      }
    }
    return this.buildSnapshot();
  }

  runCamPlan(req: CamRunReq) {
    const tab = this.active();
    const segments: ToolpathSegment[] = [];
    let cur: Point2 = { x: 0, y: 0 };
    let totalCut = 0;
    let totalRapid = 0;
    let jumps = 0;
    for (const ent of tab.snap.entities) {
      if (!ent.visible || ent.is_construction) continue;
      const layer = tab.snap.layers.find((l) => l.id === ent.layer_id);
      if (!layer || !layer.params.is_output) continue;
      for (const sp of ent.subpaths) {
        if (sp.points.length < 2) continue;
        const first = sp.points[0];
        const rLen = Math.hypot(first.x - cur.x, first.y - cur.y);
        if (rLen > 1e-4) {
          segments.push({
            kind: "Rapid",
            layer_id: layer.id,
            entity_id: ent.id,
            start: cur,
            end: first,
            speed_mms: 300,
            power_pct: 0,
            nesting_depth: 0,
          });
          totalRapid += rLen;
          jumps++;
          cur = first;
        }
        const count = sp.closed ? sp.points.length : sp.points.length - 1;
        for (let i = 0; i < count; i++) {
          const a = sp.points[i];
          const b = sp.points[(i + 1) % sp.points.length];
          const d = Math.hypot(b.x - a.x, b.y - a.y);
          totalCut += d;
          segments.push({
            kind: "Cut",
            layer_id: layer.id,
            entity_id: ent.id,
            start: a,
            end: b,
            speed_mms: layer.params.speed_mms,
            power_pct: layer.params.laser1_work_power_pct,
            nesting_depth: 0,
          });
          cur = b;
        }
      }
    }
    const visiblePts = tab.snap.entities
      .filter((e) => e.visible && !e.is_construction)
      .flatMap((e) => e.subpaths.flatMap((s) => s.points));
    const work_bbox = computeBBox(visiblePts);
    const timeS = totalCut / 25 + totalRapid / 300;
    const plan: CamPlan = {
      issues: [],
      blocking_error_count: 0,
      toolpath: {
        name: tab.snap.doc_name,
        segments,
        rapid_speed_mms: 300,
        corner_overhead_s: 0.008,
        work_bbox,
      },
      stats: {
        total_cut_mm: totalCut,
        total_engrave_mm: 0,
        total_lead_mm: 0,
        total_rapid_mm: totalRapid,
        estimated_cut_time_s: totalCut / 25,
        estimated_engrave_time_s: 0,
        estimated_rapid_time_s: totalRapid / 300,
        estimated_total_time_s: timeS,
        segment_count: segments.length,
        rapid_jump_count: jumps,
      },
      cost: {
        machine_cost: (timeS / 3600) * req.hourly_rate,
        material_cost: 0.25 * req.material_cost_m2,
        total_cost: (timeS / 3600) * req.hourly_rate + 0.25 * req.material_cost_m2,
      },
    };
    tab.snap.cam_plan = plan;
    return this.buildSnapshot();
  }
}

const fallback = new LocalFallbackStore();

export const beeworksApi = {
  getWorkspace: (): Promise<WorkspaceSnapshot> =>
    isTauriRuntime() ? invoke("get_workspace") : Promise.resolve(fallback.getWorkspace()),

  createTab: (req: { name?: string; bed_width_mm?: number; bed_height_mm?: number } = {}): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("create_tab", { req })
      : Promise.resolve(fallback.createTab(req.name, req.bed_width_mm, req.bed_height_mm)),

  switchTab: (tab_id: number): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("switch_tab", { tabId: tab_id })
      : Promise.resolve(fallback.switchTab(tab_id)),

  closeTab: (tab_id: number): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("close_tab", { tabId: tab_id })
      : Promise.resolve(fallback.closeTab(tab_id)),

  setBedSize: (req: { width_mm: number; height_mm: number; name?: string }): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("set_bed_size", { req })
      : Promise.resolve(fallback.setBedSize(req.width_mm, req.height_mm, req.name)),

  addRectangle: (req: {
    x: number;
    y: number;
    width: number;
    height: number;
    corner_radius_mm: number;
    pen_index: number;
    name?: string;
  }): Promise<WorkspaceSnapshot> => {
    if (isTauriRuntime()) return invoke("add_rectangle", { req });
    const r = Math.max(0, req.corner_radius_mm || 0);
    const radii: [number, number, number, number] = [r, r, r, r];
    const sp = buildRoundedRectSubPath(req.x, req.y, req.width, req.height, radii);
    return Promise.resolve(
      fallback.addEntity([], true, req.pen_index, req.name ?? "Retângulo", radii, [sp])
    );
  },

  addEllipse: (req: {
    cx: number;
    cy: number;
    rx: number;
    ry: number;
    pen_index: number;
    name?: string;
  }): Promise<WorkspaceSnapshot> => {
    if (isTauriRuntime()) return invoke("add_ellipse", { req });
    const sp = buildEllipseSubPath(req.cx, req.cy, req.rx, req.ry);
    return Promise.resolve(
      fallback.addEntity(
        sampleSubPath(sp).points,
        true,
        req.pen_index,
        req.name ?? "Elipse",
        null,
        [sp]
      )
    );
  },

  addPolygon: (req: {
    cx: number;
    cy: number;
    radius: number;
    sides: number;
    pen_index: number;
    name?: string;
  }): Promise<WorkspaceSnapshot> => {
    if (isTauriRuntime()) return invoke("add_polygon", { req });
    const pts: Point2[] = [];
    const n = Math.max(3, req.sides);
    for (let i = 0; i < n; i++) {
      const a = (i / n) * Math.PI * 2 - Math.PI / 2;
      pts.push({ x: req.cx + Math.cos(a) * req.radius, y: req.cy + Math.sin(a) * req.radius });
    }
    return Promise.resolve(fallback.addEntity(pts, true, req.pen_index, req.name ?? "Polígono"));
  },

  addLine: (req: {
    x1: number;
    y1: number;
    x2: number;
    y2: number;
    pen_index: number;
    name?: string;
  }): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("add_line", { req })
      : Promise.resolve(
          fallback.addEntity(
            [
              { x: req.x1, y: req.y1 },
              { x: req.x2, y: req.y2 },
            ],
            false,
            req.pen_index,
            req.name ?? "Linha"
          )
        ),

  deleteEntities: (ids: number[]): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("delete_entities", { ids })
      : Promise.resolve(fallback.deleteEntities(ids)),

  copySelection: (ids: number[]): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("copy_selection", { ids })
      : Promise.resolve(fallback.copySelection(ids)),

  pasteClipboard: (dx: number, dy: number): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("paste_clipboard", { req: { dx, dy } })
      : Promise.resolve(fallback.pasteClipboard(dx, dy)),

  duplicateSelection: (ids: number[], dx: number, dy: number): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("duplicate_selection", { req: { ids, dx, dy } })
      : Promise.resolve(fallback.duplicateSelection(ids, dx, dy)),

  groupSelection: (ids: number[]): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("group_selection", { ids })
      : Promise.resolve(fallback.getWorkspace()),

  ungroupSelection: (ids: number[]): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("ungroup_selection", { ids })
      : Promise.resolve(fallback.getWorkspace()),

  combineSelection: (ids: number[]): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("combine_selection", { ids })
      : Promise.reject(new Error("Combinar disponível no executável desktop Tauri.")),

  breakApartSelection: (id: number): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("break_apart_selection", { id })
      : Promise.reject(new Error("Separar disponível no executável desktop Tauri.")),

  transformSelection: (req: {
    ids: number[];
    dx: number;
    dy: number;
    scale_x?: number;
    scale_y?: number;
    rotate_deg?: number;
    pivot_x?: number;
    pivot_y?: number;
    skew_x_deg?: number;
    skew_y_deg?: number;
  }): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("transform_selection", { req })
      : Promise.resolve(fallback.transformSelection(req)),

  setSelectionBounds: (req: {
    ids: number[];
    anchor: Anchor9;
    x_mm?: number;
    y_mm?: number;
    width_mm?: number;
    height_mm?: number;
    keep_aspect: boolean;
  }): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("set_selection_bounds", { req })
      : Promise.resolve(fallback.setSelectionBounds(req)),

  mirrorSelection: (ids: number[], horizontal: boolean): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("mirror_selection", { req: { ids, horizontal } })
      : Promise.resolve(
          fallback.transformSelection({
            ids,
            dx: 0,
            dy: 0,
            scale_x: horizontal ? -1 : 1,
            scale_y: horizontal ? 1 : -1,
          })
        ),

  applyCornerRadius: (ids: number[], radius_mm: number): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("apply_corner_radius", { req: { ids, radius_mm } })
      : Promise.resolve(fallback.applyCornerRadii4(ids, [radius_mm, radius_mm, radius_mm, radius_mm])),

  alignSelection: (ids: number[], op: AlignOp): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("align_selection", { req: { ids, op } })
      : Promise.resolve(fallback.alignSelection(ids, op)),

  booleanSelection: (target_id: number, tool_id: number, op: BooleanOp): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("boolean_selection", { req: { target_id, tool_id, op } })
      : Promise.reject(new Error("Operações booleanas requerem runtime desktop Tauri.")),

  offsetSelection: (ids: number[], delta_mm: number): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("offset_selection", { req: { ids, delta_mm } })
      : Promise.reject(new Error("Kerf offset requer runtime desktop Tauri.")),

  assignLayer: (ids: number[], pen_index: number): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("assign_layer", { req: { ids, pen_index } })
      : Promise.resolve(fallback.assignLayer(ids, pen_index)),

  updateLayerParams: (layer_id: number, params: LayerParams): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("update_layer_params", { req: { layer_id, params } })
      : Promise.resolve(fallback.updateLayer(layer_id, params)),

  moveLayerOrder: (layer_id: number, delta: number): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("move_layer_order", { req: { layer_id, delta } })
      : Promise.resolve(fallback.moveLayerOrder(layer_id, delta)),

  toggleLayerOutput: (layer_id: number, is_output: boolean): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("toggle_layer_output", { req: { layer_id, is_output } })
      : Promise.resolve(fallback.toggleLayerOutput(layer_id, is_output)),

  undo: (): Promise<WorkspaceSnapshot> =>
    isTauriRuntime() ? invoke("undo_action") : Promise.resolve(fallback.undo()),

  redo: (): Promise<WorkspaceSnapshot> =>
    isTauriRuntime() ? invoke("redo_action") : Promise.resolve(fallback.redo()),

  importBytes: (req: {
    filename: string;
    content_base64: string;
    center_on_bed: boolean;
    merge_tol_mm: number;
    dedup_tol_mm: number;
  }): Promise<WorkspaceSnapshot> => {
    if (isTauriRuntime()) return invoke("import_bytes_doc", { req });
    try {
      return Promise.resolve(
        fallback.importBytesWeb(req.filename, req.content_base64, req.center_on_bed)
      );
    } catch (err) {
      return Promise.reject(err);
    }
  },

  exportSvgString: (): Promise<string> =>
    isTauriRuntime()
      ? invoke("export_svg_string")
      : Promise.resolve(atob(fallback.exportDocument("svg", false).content_base64)),

  exportDocument: (req: { format: ExportFormat; only_output_layers: boolean }): Promise<ExportedFileDto> =>
    isTauriRuntime()
      ? invoke("export_document", { req })
      : Promise.resolve(fallback.exportDocument(req.format, req.only_output_layers)),

  runCamPlan: (req: CamRunReq): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("run_cam_plan", { req })
      : Promise.resolve(fallback.runCamPlan(req)),

  autoFixGeometry: (): Promise<[number, WorkspaceSnapshot]> =>
    isTauriRuntime()
      ? invoke("auto_fix_geometry")
      : Promise.resolve([0, fallback.getWorkspace()]),

  compileCurrentJob: (): Promise<CompiledSummaryDto> => {
    if (isTauriRuntime()) return invoke("compile_current_job");
    const ws = fallback.getWorkspace();
    const work_bbox =
      ws.cam_plan?.toolpath.work_bbox ??
      computeBBox(ws.entities.filter((e) => e.visible).flatMap((e) => e.subpaths.flatMap((s) => s.points)));
    const hasCut = (ws.cam_plan?.toolpath.segments.length ?? 0) > 0;
    return Promise.resolve({
      profile: "PhSoft34",
      raw_bytes_len: hasCut ? 512 : 42,
      packet_count: 1,
      max_packet_len: hasCut ? 514 : 44,
      estimated_total_time_s: ws.cam_plan?.stats.estimated_total_time_s ?? 0,
      header_preview_hex: hasCut ? "C0 01 E7 03" : "C0 01 E7 03",
      work_bbox,
    });
  },

  scanSerialPorts: (): Promise<SerialPortDto[]> =>
    isTauriRuntime() ? invoke("scan_serial_ports") : Promise.resolve([]),

  probeHardware: (req: {
    mode: string;
    usb_port?: string;
    udp_ip?: string;
    timeout_ms: number;
  }): Promise<HardwareProbeDto> =>
    isTauriRuntime()
      ? invoke("probe_hardware", { req })
      : Promise.reject(new Error("Leitura USB/UDP física disponível no app desktop Tauri.")),

  calcPulse: (req: {
    current_um: number;
    expected_mm: number;
    measured_mm: number;
  }): Promise<PulseCalibrationDto> => {
    if (isTauriRuntime()) return invoke("calc_pulse_calibration", { req });
    const new_um = req.current_um * (req.measured_mm / req.expected_mm);
    const error_pct = ((req.measured_mm - req.expected_mm) / req.expected_mm) * 100;
    return Promise.resolve({ new_um, error_pct });
  },

  calcRotary: (req: {
    microsteps: number;
    driven_teeth: number;
    motor_teeth: number;
    diameter_mm?: number;
  }): Promise<RotaryCalibrationDto> => {
    if (isTauriRuntime()) return invoke("calc_rotary_calibration", { req });
    const pulses_per_round = req.microsteps * (req.driven_teeth / req.motor_teeth);
    const rotary_pulse_unit_um = req.diameter_mm
      ? (Math.PI * req.diameter_mm * 1000) / pulses_per_round
      : null;
    return Promise.resolve({ pulses_per_round, rotary_pulse_unit_um });
  },

  getEntityNodes: (entity_id: number): Promise<EntityNodesDto> => {
    if (isTauriRuntime()) return invoke("get_entity_nodes", { entityId: entity_id });
    return Promise.resolve(fallback.getEntityNodes(entity_id));
  },

  commitNodeEdit: (
    entity_id: number,
    edit:
      | { op: "move_node"; subpath_idx: number; node_idx: number; dx: number; dy: number }
      | { op: "move_handle"; subpath_idx: number; node_idx: number; is_out: boolean; new_pos: Point2 }
      | { op: "set_node_type"; subpath_idx: number; node_idx: number; node_type: NodeType }
      | { op: "insert_node"; subpath_idx: number; seg_idx: number; t: number }
      | { op: "delete_node"; subpath_idx: number; node_idx: number }
      | { op: "segment_to_line"; subpath_idx: number; seg_idx: number }
      | { op: "segment_to_curve"; subpath_idx: number; seg_idx: number }
      | {
          op: "set_segment_handles";
          subpath_idx: number;
          seg_idx: number;
          handle_out: Point2;
          handle_in: Point2;
        }
  ): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("commit_node_edit", { req: { entity_id, edit } })
      : Promise.resolve(fallback.commitNodeEdit(entity_id, edit)),

  nodeTopologyOp: (
    entity_id: number,
    subpath_idx: number,
    node_idx: number,
    op: "close" | "join_ends" | "break_at_node" | "reverse" | "set_start_node"
  ): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("node_topology_op", { req: { entity_id, subpath_idx, node_idx, op } })
      : Promise.resolve(fallback.nodeTopologyOp(entity_id, subpath_idx, node_idx, op)),

  addBezierPath: (req: {
    subpaths: SubPath[];
    pen_index: number;
    name?: string;
  }): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("add_bezier_path", { req })
      : Promise.resolve(
          fallback.addEntity([], false, req.pen_index, req.name ?? "Curva Bézier", null, req.subpaths)
        ),

  addFreehandPath: (req: {
    points: Point2[];
    simplify_tol_mm: number;
    closed: boolean;
    pen_index: number;
  }): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("add_freehand_path", { req })
      : Promise.resolve(fallback.addEntity(req.points, req.closed, req.pen_index, "Traço Livre")),

  addStarPolygon: (req: {
    cx: number;
    cy: number;
    outer_r: number;
    inner_ratio: number;
    sides: number;
    is_star: boolean;
    pen_index: number;
    name?: string;
  }): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("add_star_polygon", { req })
      : beeworksApi.addPolygon({
          cx: req.cx,
          cy: req.cy,
          radius: req.outer_r,
          sides: req.sides,
          pen_index: req.pen_index,
          name: req.name,
        }),

  addEllipseMode: (req: {
    cx: number;
    cy: number;
    rx: number;
    ry: number;
    start_deg: number;
    end_deg: number;
    mode: EllipseMode;
    pen_index: number;
  }): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("add_ellipse_mode", { req })
      : beeworksApi.addEllipse({
          cx: req.cx,
          cy: req.cy,
          rx: req.rx,
          ry: req.ry,
          pen_index: req.pen_index,
        }),

  addVectorText: (req: {
    text: string;
    font_family: string;
    height_mm: number;
    x: number;
    y: number;
    tracking_pct: number;
    pen_index: number;
  }): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("add_vector_text", { req })
      : Promise.resolve(
          fallback.addEntity(
            makeRectPoints(req.x, req.y, req.text.length * req.height_mm * 0.7, req.height_mm),
            true,
            req.pen_index,
            `Texto: ${req.text}`
          )
        ),

  applyCornerRadii4: (ids: number[], radii: [number, number, number, number]): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("apply_corner_radii_4", { req: { ids, radii } })
      : Promise.resolve(fallback.applyCornerRadii4(ids, radii)),

  convertToCurves: (ids: number[]): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("convert_to_curves", { ids })
      : Promise.resolve(fallback.convertToCurves(ids)),

  moveNodesBatch: (
    entity_id: number,
    nodes: Array<[number, number]>,
    dx: number,
    dy: number
  ): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("move_nodes_batch", { req: { entity_id, nodes, dx, dy } })
      : Promise.resolve(fallback.moveNodesBatch(entity_id, nodes, dx, dy)),

  filletEntityCorners: (
    entity_id: number,
    radius_mm: number,
    nodes?: Array<[number, number]>
  ): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("fillet_entity_corners", { req: { entity_id, radius_mm, nodes: nodes ?? null } })
      : Promise.resolve(fallback.filletEntityCorners(entity_id, radius_mm, nodes)),

  toggleConstruction: (ids: number[]): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("toggle_construction", { ids })
      : Promise.resolve(fallback.toggleConstruction(ids)),

  createOrOpenSketch: (preset_plate: boolean): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("create_or_open_sketch", { presetPlate: preset_plate })
      : Promise.resolve(fallback.createOrOpenSketch(preset_plate)),

  closeSketch: (): Promise<WorkspaceSnapshot> =>
    isTauriRuntime() ? invoke("close_sketch") : Promise.resolve(fallback.closeSketch()),

  addSketchLine: (req: {
    x1: number;
    y1: number;
    x2: number;
    y2: number;
    construction: boolean;
    auto_h: boolean;
    auto_v: boolean;
  }): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("add_sketch_line", { req })
      : Promise.resolve(fallback.addSketchLine(req)),

  addSketchCircle: (req: {
    cx: number;
    cy: number;
    radius: number;
    construction: boolean;
  }): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("add_sketch_circle", { req })
      : Promise.resolve(fallback.addSketchCircle(req)),

  addSketchConstraint: (constraint: SketchConstraint): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("add_sketch_constraint", { constraint })
      : Promise.resolve(fallback.addSketchConstraint(constraint)),

  addSmartDimension: (req: {
    axis: DistanceAxis;
    p1?: number;
    p2?: number;
    circle_id?: number;
    is_diameter?: boolean;
    target_expr: string;
  }): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("add_smart_dimension", { req })
      : Promise.resolve(fallback.addSmartDimension(req)),

  editDimensionExpression: (req: {
    dim_id: number;
    target_expr: string;
    reference_only?: boolean;
  }): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("edit_dimension_expression", { req })
      : Promise.resolve(
          fallback.editDimensionExpression(req.dim_id, req.target_expr, req.reference_only)
        ),

  upsertSketchVariable: (req: {
    name: string;
    value_mm: number;
    description?: string | null;
  }): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("upsert_sketch_variable", { req })
      : Promise.resolve(fallback.upsertSketchVariable(req.name, req.value_mm, req.description)),

  deleteSketchVariable: (name: string): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("delete_sketch_variable", { name })
      : Promise.resolve(fallback.deleteSketchVariable(name)),

  solveAndSyncSketch: (): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("solve_and_sync_sketch")
      : Promise.resolve(fallback.solveAndSyncSketch()),
};
