import { invoke } from "@tauri-apps/api/core";
import type {
  AlignOp,
  Anchor9,
  BooleanOp,
  CamPlan,
  CamRunReq,
  CompiledSummaryDto,
  EllipseMode,
  EntityNodesDto,
  HardwareProbeDto,
  Layer,
  LayerParams,
  NodeType,
  PaletteItemDto,
  Point2,
  PulseCalibrationDto,
  RenderEntityDto,
  RotaryCalibrationDto,
  SerialPortDto,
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

function makeEllipsePoints(cx: number, cy: number, rx: number, ry: number, steps = 32): Point2[] {
  const pts: Point2[] = [];
  for (let i = 0; i < steps; i++) {
    const a = (i / steps) * Math.PI * 2;
    pts.push({ x: cx + Math.cos(a) * rx, y: cy + Math.sin(a) * ry });
  }
  return pts;
}

interface PreviewTab {
  id: number;
  snap: WorkspaceSnapshot;
  undoStack: WorkspaceSnapshot[];
  redoStack: WorkspaceSnapshot[];
  nextEntityId: number;
}

class LocalFallbackStore {
  private tabs: PreviewTab[] = [];
  private activeTabId = 1;
  private nextTabId = 2;
  private clipboard: RenderEntityDto[] = [];

  constructor() {
    const l0 = makeDefaultLayer(0);
    const l1 = makeDefaultLayer(1);
    const e1 = makeRectPoints(500, 350, 300, 200);
    const e2 = makeEllipsePoints(565, 450, 26, 26);
    const e3 = makeRectPoints(620, 405, 140, 90);
    this.tabs.push({
      id: 1,
      nextEntityId: 4,
      undoStack: [],
      redoStack: [],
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
    tab.undoStack.push(this.clone(tab.snap));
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

  addEntity(pts: Point2[], closed: boolean, pen: number, name: string) {
    this.checkpoint();
    const layer = this.ensureLayer(pen);
    const tab = this.active();
    tab.snap.entities.push({
      id: tab.nextEntityId++,
      layer_id: layer.id,
      group_id: null,
      name,
      visible: true,
      locked: false,
      color_hex: layer.color_hex,
      bbox: computeBBox(pts),
      subpaths: [{ points: pts, closed }],
    });
    return this.buildSnapshot();
  }

  deleteEntities(ids: number[]) {
    this.checkpoint();
    const set = new Set(ids);
    this.active().snap.entities = this.active().snap.entities.filter((e) => !set.has(e.id));
    return this.buildSnapshot();
  }

  copySelection(ids: number[]) {
    const set = new Set(ids);
    this.clipboard = this.clone(this.active().snap.entities.filter((e) => set.has(e.id)));
    return this.buildSnapshot();
  }

  pasteClipboard(dx: number, dy: number) {
    if (this.clipboard.length === 0) return this.buildSnapshot();
    this.checkpoint();
    const tab = this.active();
    for (const item of this.clipboard) {
      const cloned = this.clone(item);
      cloned.id = tab.nextEntityId++;
      for (const sp of cloned.subpaths) {
        sp.points = sp.points.map((p) => ({ x: p.x + dx, y: p.y + dy }));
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

    for (const ent of targets) {
      for (const sp of ent.subpaths) {
        sp.points = sp.points.map((pt) => {
          const lx = (pt.x - px) * sx;
          const ly = (pt.y - py) * sy;
          const kx = lx + ly * tSkewX;
          const ky = ly + lx * tSkewY;
          const rx = kx * cos - ky * sin;
          const ry = kx * sin + ky * cos;
          return { x: px + rx + req.dx, y: py + ry + req.dy };
        });
      }
      ent.bbox = computeBBox(ent.subpaths.flatMap((s) => s.points));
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

  undo() {
    const tab = this.active();
    const prev = tab.undoStack.pop();
    if (!prev) return this.buildSnapshot();
    tab.redoStack.push(this.clone(tab.snap));
    tab.snap = prev;
    return this.buildSnapshot();
  }

  redo() {
    const tab = this.active();
    const next = tab.redoStack.pop();
    if (!next) return this.buildSnapshot();
    tab.undoStack.push(this.clone(tab.snap));
    tab.snap = next;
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
      if (!ent.visible) continue;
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
    const timeS = totalCut / 25 + totalRapid / 300;
    const plan: CamPlan = {
      issues: [],
      blocking_error_count: 0,
      toolpath: {
        name: tab.snap.doc_name,
        segments,
        rapid_speed_mms: 300,
        corner_overhead_s: 0.008,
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
  }): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("add_rectangle", { req })
      : Promise.resolve(
          fallback.addEntity(
            makeRectPoints(req.x, req.y, req.width, req.height),
            true,
            req.pen_index,
            req.name ?? "Retângulo"
          )
        ),

  addEllipse: (req: {
    cx: number;
    cy: number;
    rx: number;
    ry: number;
    pen_index: number;
    name?: string;
  }): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("add_ellipse", { req })
      : Promise.resolve(
          fallback.addEntity(
            makeEllipsePoints(req.cx, req.cy, req.rx, req.ry),
            true,
            req.pen_index,
            req.name ?? "Elipse"
          )
        ),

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
      : Promise.reject(new Error("Arredondamento Bézier preciso disponível no runtime Tauri.")),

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
      : Promise.resolve(fallback.getWorkspace()),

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
  }): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("import_bytes_doc", { req })
      : Promise.reject(new Error("Importação multi-formato executa no runtime desktop Tauri.")),

  exportSvgString: (): Promise<string> =>
    isTauriRuntime()
      ? invoke("export_svg_string")
      : Promise.resolve(`<svg xmlns="http://www.w3.org/2000/svg"></svg>`),

  runCamPlan: (req: CamRunReq): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("run_cam_plan", { req })
      : Promise.resolve(fallback.runCamPlan(req)),

  autoFixGeometry: (): Promise<[number, WorkspaceSnapshot]> =>
    isTauriRuntime()
      ? invoke("auto_fix_geometry")
      : Promise.resolve([0, fallback.getWorkspace()]),

  compileCurrentJob: (): Promise<CompiledSummaryDto> =>
    isTauriRuntime()
      ? invoke("compile_current_job")
      : Promise.resolve({
          profile: "PhSoft34",
          raw_bytes_len: 512,
          packet_count: 1,
          max_packet_len: 514,
          estimated_total_time_s: 12.5,
          header_preview_hex: "C0 01 C6 00",
        }),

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
    const ent = fallback.getWorkspace().entities.find((e) => e.id === entity_id);
    return Promise.resolve({
      entity_id,
      subpaths: (ent?.subpaths ?? []).map((sp) => ({
        closed: sp.closed,
        nodes: sp.points.map((p) => ({
          pos: p,
          handle_in: null,
          handle_out: null,
          node_type: "Cusp" as NodeType,
        })),
      })),
    });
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
  ): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("commit_node_edit", { req: { entity_id, edit } })
      : Promise.resolve(fallback.getWorkspace()),

  nodeTopologyOp: (
    entity_id: number,
    subpath_idx: number,
    node_idx: number,
    op: "close" | "join_ends" | "break_at_node" | "reverse" | "set_start_node"
  ): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("node_topology_op", { req: { entity_id, subpath_idx, node_idx, op } })
      : Promise.resolve(fallback.getWorkspace()),

  addBezierPath: (req: {
    subpaths: SubPath[];
    pen_index: number;
    name?: string;
  }): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("add_bezier_path", { req })
      : Promise.resolve(
          fallback.addEntity(
            req.subpaths[0]?.nodes.map((n) => n.pos) ?? [],
            req.subpaths[0]?.closed ?? false,
            req.pen_index,
            req.name ?? "Curva Bézier"
          )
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
      : Promise.reject(new Error("Arredondamento 4 cantos requer runtime desktop Tauri.")),

  convertToCurves: (ids: number[]): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("convert_to_curves", { ids })
      : Promise.resolve(fallback.getWorkspace()),
};
