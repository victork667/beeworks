import { invoke } from "@tauri-apps/api/core";
import { open as dialogOpen, save as dialogSave, confirm as dialogConfirm } from "@tauri-apps/plugin-dialog";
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
  BBox2,
  BezierNode,
  BooleanOp,
  CamPlan,
  CamRunReq,
  CanvasDimension,
  CanvasDimKind,
  CommonShapeKind,
  CompiledSummaryDto,
  DimAnchor,
  DistanceAxis,
  DistributeOp,
  DitherAlgorithm,
  EllipseMode,
  EntityNodesDto,
  ExportedFileDto,
  ExportFormat,
  ExportToPathReq,
  GuardedMachineActionReq,
  GuideLine,
  HardwareProbeDto,
  InternalDocDto,
  Layer,
  LayerParams,
  LoadedProjectDto,
  RecentFileEntry,
  MachineBackupDto,
  MachineConnectReq,
  MachineStatusDto,
  NodeType,
  PaletteItemDto,
  Point2,
  PulseCalibrationDto,
  QuickConstraintOp,
  RegisterDiffDto,
  RenderEntityDto,
  RenderSubpathDto,
  RotaryCalibrationDto,
  SafeWriteRegisterReq,
  SerialPortDto,
  SketchConstraint,
  SketchSolveReport,
  SketchVariable,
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
  nextDimId: number;
}

function defaultGlobalVarsWeb(): SketchVariable[] {
  return [
    { name: "espessura", value_mm: 3.0, description: "Espessura do material (mm)" },
    { name: "kerf", value_mm: 0.15, description: "Compensação de feixe (mm)" },
  ];
}

function utf8ToBase64(text: string): string {
  const bytes = new TextEncoder().encode(text);
  let bin = "";
  for (let i = 0; i < bytes.length; i += 8192) {
    bin += String.fromCharCode(...bytes.subarray(i, i + 8192));
  }
  return btoa(bin);
}

function normalizeDimExprWeb(raw: string): string {
  const s = raw.trim().replace(/,/g, ".");
  const lower = s.toLowerCase();
  if (lower.endsWith("mm")) {
    return s.slice(0, -2).trim();
  }
  if (lower.endsWith("cm")) {
    const inner = s.slice(0, -2).trim();
    if (inner) return `(${inner}) * 10`;
  }
  return s;
}

function buildDimEvalVarsWeb(
  globalVars: SketchVariable[],
  dims: CanvasDimension[],
  excludeId?: number | null
): SketchVariable[] {
  const vars = globalVars.map((v) => ({ ...v }));
  for (const d of dims) {
    if (excludeId != null && d.id === excludeId) continue;
    const dName = `d${d.id}`;
    if (!vars.some((v) => v.name === dName)) {
      vars.push({ name: dName, value_mm: d.value_mm, description: null });
    }
  }
  return vars;
}

function base64ToUtf8(b64: string): string {
  const bin = atob(b64.trim());
  const bytes = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) {
    bytes[i] = bin.charCodeAt(i);
  }
  return new TextDecoder().decode(bytes);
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
      nextDimId: 1,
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
        dimensions: [],
        global_vars: defaultGlobalVarsWeb(),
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
    const entityIds = new Set(out.entities.map((e) => e.id));
    out.dimensions = (out.dimensions ?? [])
      .filter(
        (d) =>
          (d.a.entity_id == null || entityIds.has(d.a.entity_id)) &&
          (d.b?.entity_id == null || entityIds.has(d.b.entity_id))
      )
      .map((d) => ({
        ...d,
        value_mm: this.measureDimWeb(out.entities, tab.bezierPaths, d) ?? d.value_mm,
      }));
    out.global_vars = out.global_vars ?? defaultGlobalVarsWeb();
    const usedLayers = new Set<number>([
      ...out.entities.map((e) => e.layer_id),
      ...(out.rasters ?? []).map((r) => r.layer_id),
    ]);
    out.layers = out.layers.filter((l) => usedLayers.has(l.id));
    const layerOutMap = new Map(out.layers.map((l) => [l.id, l.params.is_output]));
    const visEnts = out.entities.filter((e) => e.visible && !e.is_construction);
    const outEnts = visEnts.filter((e) => layerOutMap.get(e.layer_id) ?? true);
    const refList = outEnts.length > 0 ? outEnts : visEnts;
    const boxes = refList.map((e) => e.bbox).filter((b): b is BBox2 => Boolean(b));
    out.job_origin =
      boxes.length > 0
        ? {
            x: Math.min(...boxes.map((b) => b.min_x)),
            y: Math.min(...boxes.map((b) => b.min_y)),
          }
        : null;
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
      nextDimId: 1,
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
        dimensions: [],
        global_vars: defaultGlobalVarsWeb(),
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

  private resolveAnchorWeb(
    entities: RenderEntityDto[],
    bezierPaths: Record<number, SubPath[]>,
    anchor: DimAnchor
  ): Point2 {
    if (anchor.entity_id == null) return anchor.fallback_pt;
    const ent = entities.find((e) => e.id === anchor.entity_id);
    if (!ent) return anchor.fallback_pt;
    const bb = ent.bbox;
    const bbCenter = bb
      ? { x: (bb.min_x + bb.max_x) * 0.5, y: (bb.min_y + bb.max_y) * 0.5 }
      : anchor.fallback_pt;
    if (anchor.kind === "entity_center" || anchor.kind === "entity_circle") {
      return bbCenter;
    }
    if (bb) {
      if (anchor.kind === "edge_left") return { x: bb.min_x, y: bbCenter.y };
      if (anchor.kind === "edge_right") return { x: bb.max_x, y: bbCenter.y };
      if (anchor.kind === "edge_top") return { x: bbCenter.x, y: bb.min_y };
      if (anchor.kind === "edge_bottom") return { x: bbCenter.x, y: bb.max_y };
      if (anchor.kind === "corner_top_left") return { x: bb.min_x, y: bb.min_y };
      if (anchor.kind === "corner_top_right") return { x: bb.max_x, y: bb.min_y };
      if (anchor.kind === "corner_bottom_right") return { x: bb.max_x, y: bb.max_y };
      if (anchor.kind === "corner_bottom_left") return { x: bb.min_x, y: bb.max_y };
    }
    const bps = bezierPaths[ent.id] ?? ent.bezier_subpaths;
    if (anchor.kind === "entity_vertex" && anchor.subpath_idx != null && anchor.node_idx != null) {
      const sp = bps?.[anchor.subpath_idx];
      const node = sp?.nodes?.[anchor.node_idx];
      if (node) return { ...node.pos };
    }
    if (anchor.kind === "entity_midpoint" && anchor.subpath_idx != null && anchor.node_idx != null) {
      const sp = bps?.[anchor.subpath_idx];
      if (sp && sp.nodes.length > 0) {
        const a = sp.nodes[anchor.node_idx % sp.nodes.length].pos;
        const ni2 = sp.closed
          ? (anchor.node_idx + 1) % sp.nodes.length
          : Math.min(sp.nodes.length - 1, anchor.node_idx + 1);
        const b = sp.nodes[ni2].pos;
        return { x: (a.x + b.x) * 0.5, y: (a.y + b.y) * 0.5 };
      }
    }
    if (anchor.kind === "bed_point") return anchor.fallback_pt;
    return bbCenter;
  }

  private measureDimWeb(
    entities: RenderEntityDto[],
    bezierPaths: Record<number, SubPath[]>,
    dim: CanvasDimension
  ): number | null {
    const entA = dim.a.entity_id != null ? entities.find((e) => e.id === dim.a.entity_id) : undefined;
    if (dim.kind === "object_width") {
      return entA?.bbox ? entA.bbox.max_x - entA.bbox.min_x : null;
    }
    if (dim.kind === "object_height") {
      return entA?.bbox ? entA.bbox.max_y - entA.bbox.min_y : null;
    }
    if (dim.kind === "diameter") {
      return entA?.bbox
        ? Math.max(entA.bbox.max_x - entA.bbox.min_x, entA.bbox.max_y - entA.bbox.min_y)
        : null;
    }
    if (dim.kind === "radius") {
      return entA?.bbox
        ? Math.max(entA.bbox.max_x - entA.bbox.min_x, entA.bbox.max_y - entA.bbox.min_y) * 0.5
        : null;
    }
    const pa = this.resolveAnchorWeb(entities, bezierPaths, dim.a);
    const pb = dim.b ? this.resolveAnchorWeb(entities, bezierPaths, dim.b) : pa;
    if (dim.kind === "edge_length") {
      if (dim.b) return Math.hypot(pb.x - pa.x, pb.y - pa.y);
      return entA?.bbox
        ? Math.max(entA.bbox.max_x - entA.bbox.min_x, entA.bbox.max_y - entA.bbox.min_y)
        : null;
    }
    if (dim.kind === "distance_x") return Math.abs(pb.x - pa.x);
    if (dim.kind === "distance_y") return Math.abs(pb.y - pa.y);
    return Math.hypot(pb.x - pa.x, pb.y - pa.y);
  }

  private applyTransformToEntityNoCheckpoint(
    ent: RenderEntityDto,
    dx: number,
    dy: number,
    sx: number,
    sy: number,
    px: number,
    py: number
  ) {
    const tab = this.active();
    const mapPt = (pt: Point2): Point2 => ({
      x: px + (pt.x - px) * sx + dx,
      y: py + (pt.y - py) * sy + dy,
    });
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

  private resizeAxisPreservingRadiiWeb(
    ent: RenderEntityDto,
    newW?: number,
    newH?: number
  ) {
    if (!ent.bbox) return;
    const tab = this.active();
    const curW = Math.max(1e-6, ent.bbox.max_x - ent.bbox.min_x);
    const curH = Math.max(1e-6, ent.bbox.max_y - ent.bbox.min_y);
    const w = Math.max(0.05, newW ?? curW);
    const h = Math.max(0.05, newH ?? curH);
    const cx = (ent.bbox.min_x + ent.bbox.max_x) * 0.5;
    const cy = (ent.bbox.min_y + ent.bbox.max_y) * 0.5;
    if (ent.corner_radii) {
      const sp = buildRoundedRectSubPath(cx - w * 0.5, cy - h * 0.5, w, h, ent.corner_radii);
      tab.bezierPaths[ent.id] = [sp];
      this.syncEntityFromBezier(ent, [sp]);
      return;
    }
    const sx = newW != null ? w / curW : 1;
    const sy = newH != null ? h / curH : 1;
    this.applyTransformToEntityNoCheckpoint(ent, 0, 0, sx, sy, cx, cy);
  }

  private applyCanvasDimWeb(dim: CanvasDimension, vars: SketchVariable[]): number {
    const tab = this.active();
    const normExpr = normalizeDimExprWeb(dim.target_expr);
    const rawVal = evalSketchExprWeb(normExpr, vars);
    if (!Number.isFinite(rawVal)) {
      throw new Error("Expressão inválida na cota");
    }
    if (dim.reference_only) {
      return this.measureDimWeb(tab.snap.entities, tab.bezierPaths, dim) ?? Math.abs(rawVal);
    }
    const targetVal = Math.max(0.05, Math.abs(rawVal));
    const entA = dim.a.entity_id != null ? tab.snap.entities.find((e) => e.id === dim.a.entity_id) : undefined;
    if (dim.kind === "object_width" && entA?.bbox) {
      this.resizeAxisPreservingRadiiWeb(entA, targetVal, undefined);
    } else if (dim.kind === "object_height" && entA?.bbox) {
      this.resizeAxisPreservingRadiiWeb(entA, undefined, targetVal);
    } else if ((dim.kind === "diameter" || dim.kind === "radius") && entA?.bbox) {
      const curD = Math.max(
        1e-6,
        entA.bbox.max_x - entA.bbox.min_x,
        entA.bbox.max_y - entA.bbox.min_y
      );
      const desired = dim.kind === "radius" ? targetVal * 2 : targetVal;
      const s = desired / curD;
      const px = (entA.bbox.min_x + entA.bbox.max_x) * 0.5;
      const py = (entA.bbox.min_y + entA.bbox.max_y) * 0.5;
      this.applyTransformToEntityNoCheckpoint(entA, 0, 0, s, s, px, py);
    } else if (dim.kind === "edge_length" && entA) {
      const pa = this.resolveAnchorWeb(tab.snap.entities, tab.bezierPaths, dim.a);
      const pb = dim.b
        ? this.resolveAnchorWeb(tab.snap.entities, tab.bezierPaths, dim.b)
        : pa;
      const dx = pb.x - pa.x;
      const dy = pb.y - pa.y;
      const curLen = Math.max(1e-6, Math.hypot(dx, dy));
      const bps = tab.bezierPaths[entA.id];
      const isSingleOpenSeg =
        bps &&
        dim.a.subpath_idx != null &&
        dim.b?.entity_id === entA.id &&
        dim.b.subpath_idx === dim.a.subpath_idx &&
        dim.a.node_idx != null &&
        dim.b.node_idx != null &&
        dim.a.node_idx !== dim.b.node_idx &&
        !bps[dim.a.subpath_idx]?.closed &&
        bps[dim.a.subpath_idx]?.nodes.length === 2;
      if (isSingleOpenSeg && dim.a.subpath_idx != null && dim.b?.node_idx != null) {
        const sp = bps[dim.a.subpath_idx];
        const ux = dx / curLen;
        const uy = dy / curLen;
        sp.nodes[dim.b.node_idx].pos = { x: pa.x + ux * targetVal, y: pa.y + uy * targetVal };
        this.syncEntityFromBezier(entA, bps);
      } else if (entA.bbox) {
        const s = targetVal / curLen;
        const px = (entA.bbox.min_x + entA.bbox.max_x) * 0.5;
        const py = (entA.bbox.min_y + entA.bbox.max_y) * 0.5;
        this.applyTransformToEntityNoCheckpoint(entA, 0, 0, s, s, px, py);
      }
    } else if (
      (dim.kind === "distance_x" ||
        dim.kind === "distance_y" ||
        dim.kind === "distance_aligned") &&
      dim.b?.entity_id != null
    ) {
      const entB = tab.snap.entities.find((e) => e.id === dim.b?.entity_id);
      if (entB) {
        if (dim.a.entity_id === entB.id && dim.kind !== "distance_aligned") {
          if (dim.kind === "distance_x") {
            this.resizeAxisPreservingRadiiWeb(entB, targetVal, undefined);
          } else {
            this.resizeAxisPreservingRadiiWeb(entB, undefined, targetVal);
          }
        } else {
          const pa = this.resolveAnchorWeb(tab.snap.entities, tab.bezierPaths, dim.a);
          const pb = this.resolveAnchorWeb(tab.snap.entities, tab.bezierPaths, dim.b);
          let dx = 0;
          let dy = 0;
          if (dim.kind === "distance_x") {
            const sign = pb.x >= pa.x ? 1 : -1;
            dx = pa.x + sign * targetVal - pb.x;
          } else if (dim.kind === "distance_y") {
            const sign = pb.y >= pa.y ? 1 : -1;
            dy = pa.y + sign * targetVal - pb.y;
          } else {
            const vx = pb.x - pa.x;
            const vy = pb.y - pa.y;
            const len = Math.hypot(vx, vy);
            if (len < 1e-6) {
              dx = targetVal;
            } else {
              dx = pa.x + (vx / len) * targetVal - pb.x;
              dy = pa.y + (vy / len) * targetVal - pb.y;
            }
          }
          this.applyTransformToEntityNoCheckpoint(entB, dx, dy, 1, 1, 0, 0);
        }
      }
    }
    return this.measureDimWeb(tab.snap.entities, tab.bezierPaths, dim) ?? targetVal;
  }

  upsertCanvasDimension(req: {
    id?: number | null;
    kind: CanvasDimKind;
    a: DimAnchor;
    b?: DimAnchor | null;
    target_expr: string;
    offset_pt: Point2;
    reference_only?: boolean | null;
  }): WorkspaceSnapshot {
    const expr = req.target_expr.trim();
    if (!expr) throw new Error("Informe um valor ou expressão para a cota");
    const tab = this.active();
    const gVars = tab.snap.global_vars ?? defaultGlobalVarsWeb();
    const dims = (tab.snap.dimensions = tab.snap.dimensions ?? []);
    const preVars = buildDimEvalVarsWeb(gVars, dims, req.id);
    evalSketchExprWeb(normalizeDimExprWeb(expr), preVars);

    this.checkpoint();
    const existing = req.id != null ? dims.find((d) => d.id === req.id) : undefined;
    const dim: CanvasDimension = existing
      ? {
          ...existing,
          kind: req.kind,
          a: req.a,
          b: req.b ?? null,
          target_expr: expr,
          offset_pt: req.offset_pt,
          reference_only: req.reference_only ?? existing.reference_only,
        }
      : {
          id: tab.nextDimId++,
          kind: req.kind,
          a: req.a,
          b: req.b ?? null,
          target_expr: expr,
          value_mm: 0,
          offset_pt: req.offset_pt,
          reference_only: req.reference_only ?? false,
        };
    const evalVars = buildDimEvalVarsWeb(gVars, dims, dim.id);
    dim.value_mm = this.applyCanvasDimWeb(dim, evalVars);
    if (!existing) dims.push(dim);
    else Object.assign(existing, dim);

    for (let pass = 0; pass < 2; pass++) {
      for (const other of dims) {
        if (other.id === dim.id || other.reference_only) continue;
        try {
          const cVars = buildDimEvalVarsWeb(gVars, dims, other.id);
          other.value_mm = this.applyCanvasDimWeb(other, cVars);
        } catch {
          // keep previous value if expression references missing symbol
        }
      }
    }
    return this.buildSnapshot();
  }

  moveCanvasDimension(id: number, offset_pt: Point2): WorkspaceSnapshot {
    const dims = this.active().snap.dimensions ?? [];
    const dim = dims.find((d) => d.id === id);
    if (dim) dim.offset_pt = offset_pt;
    return this.buildSnapshot();
  }

  deleteCanvasDimension(id: number): WorkspaceSnapshot {
    const tab = this.active();
    this.checkpoint();
    tab.snap.dimensions = (tab.snap.dimensions ?? []).filter((d) => d.id !== id);
    return this.buildSnapshot();
  }

  upsertGlobalVar(name: string, valueMm: number, description?: string | null): WorkspaceSnapshot {
    const trimmed = name.trim();
    if (!trimmed || !Number.isFinite(valueMm)) {
      throw new Error("Nome e valor válidos são obrigatórios");
    }
    this.checkpoint();
    const tab = this.active();
    const vars = (tab.snap.global_vars = tab.snap.global_vars ?? defaultGlobalVarsWeb());
    const found = vars.find((v) => v.name === trimmed);
    if (found) {
      found.value_mm = valueMm;
      found.description = description ?? found.description ?? null;
    } else {
      vars.push({ name: trimmed, value_mm: valueMm, description: description ?? null });
    }
    if (tab.snap.sketch) {
      const skVar = tab.snap.sketch.variables.find((v) => v.name === trimmed);
      if (skVar) {
        skVar.value_mm = valueMm;
      } else {
        tab.snap.sketch.variables.push({ name: trimmed, value_mm: valueMm, description: description ?? null });
      }
      this.syncSketchWeb();
    }
    const dims = tab.snap.dimensions ?? [];
    for (const d of dims) {
      if (!d.reference_only) {
        const evalVars = buildDimEvalVarsWeb(vars, dims, d.id);
        d.value_mm = this.applyCanvasDimWeb(d, evalVars);
      }
    }
    return this.buildSnapshot();
  }

  deleteGlobalVar(name: string): WorkspaceSnapshot {
    this.checkpoint();
    const tab = this.active();
    tab.snap.global_vars = (tab.snap.global_vars ?? []).filter((v) => v.name !== name);
    if (tab.snap.sketch) {
      tab.snap.sketch.variables = tab.snap.sketch.variables.filter((v) => v.name !== name);
      this.syncSketchWeb();
    }
    return this.buildSnapshot();
  }

  applyQuickConstraint(op: QuickConstraintOp, entityIds: number[]): WorkspaceSnapshot {
    const unique = Array.from(new Set(entityIds));
    if (unique.length < 2) {
      throw new Error("Selecione pelo menos 2 objetos para aplicar a restrição");
    }
    const tab = this.active();
    const base = tab.snap.entities.find((e) => e.id === unique[0]);
    if (!base?.bbox) throw new Error("Objeto de referência sem geometria");
    this.checkpoint();
    const baseCx = (base.bbox.min_x + base.bbox.max_x) * 0.5;
    const baseCy = (base.bbox.min_y + base.bbox.max_y) * 0.5;
    const baseSpan = Math.max(1e-6, base.bbox.max_x - base.bbox.min_x, base.bbox.max_y - base.bbox.min_y);

    for (const eid of unique.slice(1)) {
      const ent = tab.snap.entities.find((e) => e.id === eid);
      if (!ent?.bbox) continue;
      const cx = (ent.bbox.min_x + ent.bbox.max_x) * 0.5;
      const cy = (ent.bbox.min_y + ent.bbox.max_y) * 0.5;
      const span = Math.max(1e-6, ent.bbox.max_x - ent.bbox.min_x, ent.bbox.max_y - ent.bbox.min_y);
      if (op === "concentric") {
        this.applyTransformToEntityNoCheckpoint(ent, baseCx - cx, baseCy - cy, 1, 1, 0, 0);
      } else if (op === "equal_size") {
        const s = baseSpan / span;
        this.applyTransformToEntityNoCheckpoint(ent, 0, 0, s, s, cx, cy);
      } else if (op === "horizontal") {
        this.applyTransformToEntityNoCheckpoint(ent, 0, baseCy - cy, 1, 1, 0, 0);
      } else if (op === "vertical") {
        this.applyTransformToEntityNoCheckpoint(ent, baseCx - cx, 0, 1, 1, 0, 0);
      }
    }
    return this.buildSnapshot();
  }

  saveProjectBw(req: {
    guides: GuideLine[];
    unit_mode: string;
    grid_step_mm: number;
    nudge_mm: number;
    cam_config: Record<string, unknown> | null;
  }): ExportedFileDto {
    const tab = this.active();
    const maxLayerId = Math.max(15, ...tab.snap.layers.map((l) => l.id));
    const proj = {
      format: "beeworks-project",
      version: 1,
      doc: {
        name: tab.snap.doc_name,
        bed_width_mm: tab.snap.bed_width_mm,
        bed_height_mm: tab.snap.bed_height_mm,
        layers: tab.snap.layers,
        entities: tab.snap.entities.map((e) => ({
          id: e.id,
          layer_id: e.layer_id,
          group_id: e.group_id,
          name: e.name,
          visible: e.visible,
          locked: e.locked,
          path: {
            subpaths:
              tab.bezierPaths[e.id] ??
              e.bezier_subpaths ??
              e.subpaths.map((sp) => ({
                closed: sp.closed,
                nodes: sp.points.map((p) => ({
                  pos: { ...p },
                  handle_in: null,
                  handle_out: null,
                  node_type: "Cusp" as NodeType,
                })),
              })),
          },
          corner_radii: e.corner_radii ?? null,
          is_construction: Boolean(e.is_construction),
        })),
        next_layer_id: maxLayerId + 1,
        next_entity_id: tab.nextEntityId,
        next_group_id: 1,
      },
      dimensions: tab.snap.dimensions ?? [],
      variables: tab.snap.global_vars ?? defaultGlobalVarsWeb(),
      guides: req.guides,
      unit_mode: req.unit_mode,
      grid_step_mm: req.grid_step_mm,
      nudge_mm: req.nudge_mm,
      cam_config: req.cam_config,
    };
    const json = JSON.stringify(proj, null, 2);
    const b64 = utf8ToBase64(json);
    const stem = tab.snap.doc_name.trim().replace(/[^a-zA-Z0-9_-]/g, "_") || "projeto_beeworks";
    const filename = stem.toLowerCase().endsWith(".bw") ? stem : `${stem}.bw`;
    return {
      filename,
      mime: "application/vnd.beeworks+json",
      content_base64: b64,
      byte_len: json.length,
    };
  }

  loadProjectBw(bytesBase64: string, filename?: string): LoadedProjectDto {
    const json = base64ToUtf8(bytesBase64);
    const parsed = JSON.parse(json) as {
      format: string;
      version: number;
      doc: {
        name: string;
        bed_width_mm: number;
        bed_height_mm: number;
        layers: Layer[];
        entities: Array<{
          id: number;
          layer_id: number;
          group_id: number | null;
          name: string | null;
          visible: boolean;
          locked: boolean;
          path: { subpaths: SubPath[] };
          corner_radii?: [number, number, number, number] | null;
          is_construction?: boolean;
        }>;
        next_entity_id?: number;
      };
      dimensions?: CanvasDimension[];
      variables?: SketchVariable[];
      guides?: GuideLine[];
      unit_mode?: string;
      grid_step_mm?: number;
      nudge_mm?: number;
      cam_config?: Record<string, unknown> | null;
    };
    if (parsed.format !== "beeworks-project" || parsed.version !== 1) {
      throw new Error("Formato/versão .bw não suportado");
    }
    const id = this.nextTabId++;
    const bezierPaths: Record<number, SubPath[]> = {};
    const entities: RenderEntityDto[] = parsed.doc.entities.map((e) => {
      const sps = e.path?.subpaths ?? [];
      bezierPaths[e.id] = this.clone(sps);
      const renderSps = sps.map(sampleSubPath);
      const layer = parsed.doc.layers.find((l) => l.id === e.layer_id) ?? makeDefaultLayer(0);
      return {
        id: e.id,
        layer_id: e.layer_id,
        group_id: e.group_id,
        name: e.name,
        visible: e.visible,
        locked: e.locked,
        color_hex: layer.color_hex,
        bbox: computeBBox(renderSps.flatMap((s) => s.points)),
        subpaths: renderSps,
        bezier_subpaths: this.clone(sps),
        corner_radii: e.corner_radii ?? null,
        is_construction: Boolean(e.is_construction),
      };
    });
    const maxEntId = entities.reduce((m, e) => Math.max(m, e.id), 0);
    const dims = parsed.dimensions ?? [];
    const maxDimId = dims.reduce((m, d) => Math.max(m, d.id), 0);
    const fallbackName = filename?.replace(/\.bw$/i, "") || `Projeto ${id}`;
    this.tabs.push({
      id,
      nextEntityId: Math.max(parsed.doc.next_entity_id ?? 1, maxEntId + 1),
      nextDimId: maxDimId + 1,
      undoStack: [],
      redoStack: [],
      bezierPaths,
      snap: {
        tabs: [],
        active_tab_id: id,
        has_clipboard: false,
        doc_name: parsed.doc.name?.trim() ? parsed.doc.name : fallbackName,
        bed_width_mm: parsed.doc.bed_width_mm || 1300,
        bed_height_mm: parsed.doc.bed_height_mm || 900,
        layers: parsed.doc.layers.length > 0 ? parsed.doc.layers : [makeDefaultLayer(0)],
        entities,
        palette: WEB_PALETTE,
        can_undo: false,
        can_redo: false,
        layer_errors: [],
        cam_plan: null,
        dimensions: dims,
        global_vars:
          parsed.variables && parsed.variables.length > 0
            ? parsed.variables
            : defaultGlobalVarsWeb(),
      },
    });
    this.activeTabId = id;
    return {
      snapshot: this.buildSnapshot(),
      guides: parsed.guides ?? [],
      unit_mode: parsed.unit_mode ?? "mm",
      grid_step_mm: parsed.grid_step_mm ?? 10,
      nudge_mm: parsed.nudge_mm ?? 0.5,
      cam_config: parsed.cam_config ?? null,
    };
  }

  distributeSelection(ids: number[], op: DistributeOp, toBed: boolean): WorkspaceSnapshot {
    const tab = this.active();
    const items = tab.snap.entities
      .filter((e) => ids.includes(e.id) && e.bbox)
      .map((e) => ({ ent: e, bb: e.bbox! }));
    if (items.length < 2) throw new Error("Selecione pelo menos 2 objetos para distribuir");
    if (items.length === 2 && !toBed) return this.buildSnapshot();
    this.checkpoint();
    const isH = op === "centers_h" || op === "spacing_h";
    items.sort((a, b) =>
      isH
        ? (a.bb.min_x + a.bb.max_x) * 0.5 - (b.bb.min_x + b.bb.max_x) * 0.5
        : (a.bb.min_y + a.bb.max_y) * 0.5 - (b.bb.min_y + b.bb.max_y) * 0.5
    );
    const n = items.length;
    if (op === "centers_h") {
      const minC = toBed ? (items[0].bb.max_x - items[0].bb.min_x) * 0.5 : (items[0].bb.min_x + items[0].bb.max_x) * 0.5;
      const maxC = toBed ? tab.snap.bed_width_mm - (items[n - 1].bb.max_x - items[n - 1].bb.min_x) * 0.5 : (items[n - 1].bb.min_x + items[n - 1].bb.max_x) * 0.5;
      const step = (maxC - minC) / Math.max(1, n - 1);
      items.forEach((it, idx) => {
        const dx = minC + idx * step - (it.bb.min_x + it.bb.max_x) * 0.5;
        this.applyTransformToEntityNoCheckpoint(it.ent, dx, 0, 1, 1, 0, 0);
      });
    } else if (op === "centers_v") {
      const minC = toBed ? (items[0].bb.max_y - items[0].bb.min_y) * 0.5 : (items[0].bb.min_y + items[0].bb.max_y) * 0.5;
      const maxC = toBed ? tab.snap.bed_height_mm - (items[n - 1].bb.max_y - items[n - 1].bb.min_y) * 0.5 : (items[n - 1].bb.min_y + items[n - 1].bb.max_y) * 0.5;
      const step = (maxC - minC) / Math.max(1, n - 1);
      items.forEach((it, idx) => {
        const dy = minC + idx * step - (it.bb.min_y + it.bb.max_y) * 0.5;
        this.applyTransformToEntityNoCheckpoint(it.ent, 0, dy, 1, 1, 0, 0);
      });
    } else if (op === "spacing_h") {
      const sumW = items.reduce((s, it) => s + (it.bb.max_x - it.bb.min_x), 0);
      const startX = toBed ? 0 : items[0].bb.min_x;
      const endX = toBed ? tab.snap.bed_width_mm : items[n - 1].bb.max_x;
      const gap = (endX - startX - sumW) / (toBed ? n + 1 : Math.max(1, n - 1));
      let cursor = toBed ? startX + gap : startX;
      for (const it of items) {
        const w = it.bb.max_x - it.bb.min_x;
        this.applyTransformToEntityNoCheckpoint(it.ent, cursor - it.bb.min_x, 0, 1, 1, 0, 0);
        cursor += w + gap;
      }
    } else {
      const sumH = items.reduce((s, it) => s + (it.bb.max_y - it.bb.min_y), 0);
      const startY = toBed ? 0 : items[0].bb.min_y;
      const endY = toBed ? tab.snap.bed_height_mm : items[n - 1].bb.max_y;
      const gap = (endY - startY - sumH) / (toBed ? n + 1 : Math.max(1, n - 1));
      let cursor = toBed ? startY + gap : startY;
      for (const it of items) {
        const h = it.bb.max_y - it.bb.min_y;
        this.applyTransformToEntityNoCheckpoint(it.ent, 0, cursor - it.bb.min_y, 1, 1, 0, 0);
        cursor += h + gap;
      }
    }
    return this.buildSnapshot();
  }

  autoBoundarySelection(ids: number[]): WorkspaceSnapshot {
    const tab = this.active();
    const targets = tab.snap.entities.filter((e) => ids.includes(e.id) && e.bbox);
    if (targets.length === 0) throw new Error("Selecione pelo menos 1 objeto");
    const bb = computeBBox(targets.flatMap((t) => t.subpaths.flatMap((s) => s.points)));
    if (!bb) throw new Error("Seleção sem geometria");
    const sp = buildRoundedRectSubPath(
      bb.min_x,
      bb.min_y,
      bb.max_x - bb.min_x,
      bb.max_y - bb.min_y,
      [0, 0, 0, 0]
    );
    return this.addEntity([], true, targets[0].layer_id, "Limite Externo", null, [sp]);
  }

  arrayRectSelection(req: {
    ids: number[];
    count_x: number;
    count_y: number;
    offset_x_mm: number;
    offset_y_mm: number;
    dislocation_x_mm: number;
    dislocation_y_mm: number;
  }): WorkspaceSnapshot {
    const tab = this.active();
    const originals = tab.snap.entities.filter((e) => req.ids.includes(e.id) && e.bbox);
    if (originals.length === 0) throw new Error("Nenhuma entidade selecionada");
    const bb = computeBBox(originals.flatMap((t) => t.subpaths.flatMap((s) => s.points)))!;
    const stepX = bb.max_x - bb.min_x + req.offset_x_mm;
    const stepY = bb.max_y - bb.min_y + req.offset_y_mm;
    this.checkpoint();
    for (let iy = 0; iy < Math.max(1, req.count_y); iy++) {
      for (let ix = 0; ix < Math.max(1, req.count_x); ix++) {
        if (ix === 0 && iy === 0) continue;
        const dx = ix * stepX + iy * req.dislocation_x_mm;
        const dy = iy * stepY + ix * req.dislocation_y_mm;
        for (const orig of originals) {
          const clone = this.clone(orig);
          clone.id = tab.nextEntityId++;
          const bps = tab.bezierPaths[orig.id] ?? orig.bezier_subpaths;
          if (bps) {
            tab.bezierPaths[clone.id] = this.clone(bps);
          }
          this.applyTransformToEntityNoCheckpoint(clone, dx, dy, 1, 1, 0, 0);
          tab.snap.entities.push(clone);
        }
      }
    }
    return this.buildSnapshot();
  }

  arrayCircularSelection(req: {
    ids: number[];
    count: number;
    radius_mm: number;
    total_angle_deg: number;
    rotate_copies: boolean;
  }): WorkspaceSnapshot {
    const tab = this.active();
    const originals = tab.snap.entities.filter((e) => req.ids.includes(e.id) && e.bbox);
    if (originals.length === 0) throw new Error("Nenhuma entidade selecionada");
    const count = Math.max(2, req.count);
    const bb = computeBBox(originals.flatMap((t) => t.subpaths.flatMap((s) => s.points)))!;
    const selC = { x: (bb.min_x + bb.max_x) * 0.5, y: (bb.min_y + bb.max_y) * 0.5 };
    const piv = { x: selC.x, y: selC.y + req.radius_mm };
    const baseVec = { x: selC.x - piv.x, y: selC.y - piv.y };
    const stepDeg =
      Math.abs(req.total_angle_deg) >= 359.9
        ? req.total_angle_deg / count
        : req.total_angle_deg / Math.max(1, count - 1);
    this.checkpoint();
    for (let i = 1; i < count; i++) {
      const angRad = ((stepDeg * i) * Math.PI) / 180;
      const cosA = Math.cos(angRad);
      const sinA = Math.sin(angRad);
      const tx = piv.x + baseVec.x * cosA - baseVec.y * sinA;
      const ty = piv.y + baseVec.x * sinA + baseVec.y * cosA;
      const dx = tx - selC.x;
      const dy = ty - selC.y;
      const mapPt = (pt: Point2): Point2 => {
        if (!req.rotate_copies) return { x: pt.x + dx, y: pt.y + dy };
        const lx = pt.x - selC.x;
        const ly = pt.y - selC.y;
        return {
          x: selC.x + lx * cosA - ly * sinA + dx,
          y: selC.y + lx * sinA + ly * cosA + dy,
        };
      };
      for (const orig of originals) {
        const clone = this.clone(orig);
        clone.id = tab.nextEntityId++;
        const bps = tab.bezierPaths[orig.id] ?? orig.bezier_subpaths;
        if (bps) {
          const nextBps = this.clone(bps);
          for (const sp of nextBps) {
            sp.nodes = sp.nodes.map((n) => ({
              ...n,
              pos: mapPt(n.pos),
              handle_in: n.handle_in ? mapPt(n.handle_in) : null,
              handle_out: n.handle_out ? mapPt(n.handle_out) : null,
            }));
          }
          tab.bezierPaths[clone.id] = nextBps;
          this.syncEntityFromBezier(clone, nextBps);
        } else {
          clone.subpaths.forEach((sp) => (sp.points = sp.points.map(mapPt)));
          clone.bbox = computeBBox(clone.subpaths.flatMap((s) => s.points));
        }
        tab.snap.entities.push(clone);
      }
    }
    return this.buildSnapshot();
  }

  offsetCopiesSelection(req: {
    ids: number[];
    step_mm: number;
    copies: number;
    keep_original: boolean;
  }): WorkspaceSnapshot {
    const tab = this.active();
    const originals = tab.snap.entities.filter((e) => req.ids.includes(e.id) && e.bbox);
    if (originals.length === 0) throw new Error("Nenhuma entidade selecionada");
    this.checkpoint();
    const created: number[] = [];
    for (const orig of originals) {
      const bb = orig.bbox!;
      const w = Math.max(1e-6, bb.max_x - bb.min_x);
      const h = Math.max(1e-6, bb.max_y - bb.min_y);
      const px = (bb.min_x + bb.max_x) * 0.5;
      const py = (bb.min_y + bb.max_y) * 0.5;
      for (let c = 1; c <= Math.max(1, req.copies); c++) {
        const delta = req.step_mm * c;
        const nw = Math.max(0.5, w + delta * 2);
        const nh = Math.max(0.5, h + delta * 2);
        const clone = this.clone(orig);
        clone.id = tab.nextEntityId++;
        clone.name = orig.name ? `${orig.name} (Contorno ${c})` : `Contorno ${c}`;
        const bps = tab.bezierPaths[orig.id] ?? orig.bezier_subpaths;
        if (bps) tab.bezierPaths[clone.id] = this.clone(bps);
        this.applyTransformToEntityNoCheckpoint(clone, 0, 0, nw / w, nh / h, px, py);
        tab.snap.entities.push(clone);
        created.push(clone.id);
      }
    }
    if (!req.keep_original && created.length > 0) {
      const rem = new Set(req.ids);
      tab.snap.entities = tab.snap.entities.filter((e) => !rem.has(e.id));
    }
    return this.buildSnapshot();
  }

  renameEntity(id: number, name: string): WorkspaceSnapshot {
    this.checkpoint();
    const ent = this.active().snap.entities.find((e) => e.id === id);
    if (ent) ent.name = name.trim() || null;
    return this.buildSnapshot();
  }

  setEntityFlags(req: { id: number; visible?: boolean; locked?: boolean; name?: string }): WorkspaceSnapshot {
    this.checkpoint();
    const ent = this.active().snap.entities.find((e) => e.id === req.id);
    if (ent) {
      if (req.visible !== undefined) ent.visible = req.visible;
      if (req.locked !== undefined) ent.locked = req.locked;
      if (req.name !== undefined) ent.name = req.name.trim() || null;
    }
    return this.buildSnapshot();
  }

  updateRasterPipeline(req: {
    id: number;
    brightness: number;
    contrast: number;
    invert: boolean;
    dither: DitherAlgorithm;
    dot_size_mm: number;
  }): WorkspaceSnapshot {
    this.checkpoint();
    const rasters = this.active().snap.rasters ?? [];
    const r = rasters.find((x) => x.id === req.id);
    if (r) {
      r.pipeline = {
        brightness: req.brightness,
        contrast: req.contrast,
        invert: req.invert,
        dither: req.dither,
        dot_size_mm: req.dot_size_mm,
      };
    }
    return this.buildSnapshot();
  }

  private machineStatusState: MachineStatusDto = {
    state: "disconnected",
    endpoint: null,
    mode: null,
    machine_key: null,
    head_x_mm: null,
    head_y_mm: null,
    bed_x_mm: null,
    bed_y_mm: null,
    work_state: "Offline",
    last_error: null,
    wire_log: [],
  };
  private machineRegs = new Map<number, number>([
    [0x0200, 0x00038000],
    [0x0183, 0x39363838],
    [0x0184, 0x00003639],
    [0x0026, 1300000],
    [0x0036, 900000],
  ]);
  private machineBackups: MachineBackupDto[] = [];
  private machineDocs: InternalDocDto[] = [
    { slot: 1, name: "DEMO_COLMEIA.RD", size_bytes: 2048 },
    { slot: 2, name: "PLACA_3MM.RD", size_bytes: 4096 },
  ];

  machineStatus(): MachineStatusDto {
    return { ...this.machineStatusState, wire_log: [...this.machineStatusState.wire_log] };
  }

  machineConnectReadonly(req: MachineConnectReq): MachineStatusDto {
    if (!req.simulate_offline) {
      throw new Error("Hardware físico requer runtime desktop Tauri (use Simulador Seguro no navegador).");
    }
    this.machineStatusState = {
      state: "connected_read_only",
      endpoint: "SIM-OFFLINE (PhSoft34)",
      mode: "simulated",
      machine_key: "968869",
      head_x_mm: 0,
      head_y_mm: 0,
      bed_x_mm: 1300,
      bed_y_mm: 900,
      work_state: "Ready (Read-Only)",
      last_error: null,
      wire_log: [
        {
          ts_unix: Math.floor(Date.now() / 1000),
          direction: "RX",
          command: "ReadCode_CardInfo",
          detail: "0x0183/0x0184 -> machine_key=968869 (Simulador Seguro)",
        },
      ],
    };
    return this.machineStatus();
  }

  machineDisconnect(): MachineStatusDto {
    this.machineStatusState = {
      ...this.machineStatusState,
      state: "disconnected",
      work_state: "Offline",
    };
    return this.machineStatus();
  }

  machineCaptureBackup(label?: string): MachineBackupDto {
    if (this.machineStatusState.state === "disconnected") {
      throw new Error("Conecte antes de capturar backup.");
    }
    const entries = Array.from(this.machineRegs.entries()).map(([register, raw_u32]) => ({
      register,
      name: `reg_0x${register.toString(16).padStart(4, "0")}`,
      group: "Snapshot",
      raw_u32,
      error: null,
    }));
    const dto: MachineBackupDto = {
      index: this.machineBackups.length,
      label: label?.trim() || `Backup #${this.machineBackups.length + 1}`,
      snapshot: {
        captured_at_unix: Math.floor(Date.now() / 1000),
        endpoint: this.machineStatusState.endpoint ?? "SIM-OFFLINE",
        wire_profile: "PhSoft34",
        entries,
      },
    };
    this.machineBackups.push(dto);
    return dto;
  }

  machineDiffBackup(before_index: number, after_index: number): RegisterDiffDto[] {
    const a = this.machineBackups[before_index];
    const b = this.machineBackups[after_index];
    if (!a || !b) throw new Error("Índices de backup inválidos.");
    const mapB = new Map(b.snapshot.entries.map((e) => [e.register, e.raw_u32]));
    const diffs: RegisterDiffDto[] = [];
    for (const ea of a.snapshot.entries) {
      const vb = mapB.get(ea.register) ?? null;
      if (ea.raw_u32 !== vb) {
        diffs.push({
          register: ea.register,
          register_hex: `0x${ea.register.toString(16).toUpperCase().padStart(4, "0")}`,
          name: ea.name,
          before: ea.raw_u32,
          after: vb,
        });
      }
    }
    return diffs;
  }

  machineWriteRegisterSafe(req: SafeWriteRegisterReq): MachineStatusDto {
    if (!req.confirmed_by_operator) throw new Error("Confirmação do operador obrigatória.");
    if (this.machineStatusState.state === "disconnected") throw new Error("Controladora desconectada.");
    if ([0x0183, 0x0184, 0x0200, 0x0223, 0x0233].includes(req.register)) {
      throw new Error(`Registrador somente leitura 0x${req.register.toString(16).toUpperCase()}`);
    }
    this.machineRegs.set(req.register, req.value);
    if (req.register === 0x0026) this.machineStatusState.bed_x_mm = req.value / 1000;
    if (req.register === 0x0036) this.machineStatusState.bed_y_mm = req.value / 1000;
    this.machineStatusState.wire_log.push({
      ts_unix: Math.floor(Date.now() / 1000),
      direction: "TX/RX",
      command: "WriteRegisterVerified",
      detail: `0x${req.register.toString(16).padStart(4, "0")} <= 0x${req.value.toString(16)}`,
    });
    return this.machineStatus();
  }

  machineExecuteGuarded(req: GuardedMachineActionReq): MachineStatusDto {
    if (req.action === "stop") {
      if (this.machineStatusState.state !== "disconnected") {
        this.machineStatusState.state = "connected_read_only";
        this.machineStatusState.work_state = "Parado (Segurança)";
      }
      this.machineStatusState.wire_log.push({
        ts_unix: Math.floor(Date.now() / 1000),
        direction: "TX",
        command: "EmergencyStop",
        detail: "Parada de segurança imediata",
      });
      return this.machineStatus();
    }
    if (this.machineStatusState.state === "disconnected") throw new Error("Controladora desconectada.");
    if (!req.confirmed_by_operator) throw new Error(`Ação '${req.action}' requer confirmação explícita.`);
    if (req.action === "jog") {
      const delta = req.delta_mm ?? 10;
      if ((req.axis ?? "X") === "X") {
        this.machineStatusState.head_x_mm = Math.max(0, (this.machineStatusState.head_x_mm ?? 0) + delta);
      } else {
        this.machineStatusState.head_y_mm = Math.max(0, (this.machineStatusState.head_y_mm ?? 0) + delta);
      }
      this.machineStatusState.state = "armed_confirmed";
    } else if (req.action === "datum") {
      this.machineStatusState.head_x_mm = 0;
      this.machineStatusState.head_y_mm = 0;
      this.machineStatusState.state = "armed_confirmed";
    } else if (req.action === "pause") {
      const paused = this.machineStatusState.state === "executing";
      this.machineStatusState.state = paused ? "armed_confirmed" : "executing";
      this.machineStatusState.work_state = paused ? "Pausado" : "Executando Trabalho";
    } else if (req.action === "run_box" || req.action === "clip_box") {
      this.machineStatusState.state = "executing";
      this.machineStatusState.work_state = req.action === "clip_box" ? "Clip Box" : "Enquadrando (Run Box)";
    } else if (req.action === "pulse") {
      this.machineStatusState.state = "armed_confirmed";
      this.machineStatusState.work_state = "Pulso Teste (15% / 80ms)";
    } else if (req.action === "download") {
      const slot = Math.max(0, ...this.machineDocs.map((d) => d.slot)) + 1;
      const nm = (req.doc_name || "JOB_BW.RD").slice(0, 32);
      this.machineDocs.push({ slot, name: nm, size_bytes: 1024 });
      this.machineStatusState.state = "armed_confirmed";
      this.machineStatusState.work_state = `Pronto: ${nm}`;
    } else if (req.action === "start") {
      this.machineStatusState.state = "executing";
      this.machineStatusState.work_state = "Executando Trabalho";
    }
    this.machineStatusState.wire_log.push({
      ts_unix: Math.floor(Date.now() / 1000),
      direction: "TX",
      command: req.action.toUpperCase(),
      detail: "Confirmado pelo operador",
    });
    return this.machineStatus();
  }

  machineListInternalDocs(): InternalDocDto[] {
    return [...this.machineDocs];
  }

  machineDeleteInternalDoc(slot: number, confirmed: boolean): InternalDocDto[] {
    if (!confirmed) throw new Error("Exclusão exige confirmação do operador.");
    this.machineDocs = this.machineDocs.filter((d) => d.slot !== slot);
    return [...this.machineDocs];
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

  importFileDoc: (
    path: string,
    center_on_bed = true,
    merge_tol_mm = 0.05,
    dedup_tol_mm = 0.01
  ): Promise<WorkspaceSnapshot> => {
    if (isTauriRuntime()) {
      return invoke("import_file_doc", {
        req: { path, center_on_bed, merge_tol_mm, dedup_tol_mm },
      });
    }
    return Promise.reject(new Error("Importação direta por caminho requer runtime desktop Tauri"));
  },

  exportSvgString: (): Promise<string> =>
    isTauriRuntime()
      ? invoke("export_svg_string")
      : Promise.resolve(atob(fallback.exportDocument("svg", false).content_base64)),

  exportDocument: (req: { format: ExportFormat; only_output_layers: boolean }): Promise<ExportedFileDto> =>
    isTauriRuntime()
      ? invoke("export_document", { req })
      : Promise.resolve(fallback.exportDocument(req.format, req.only_output_layers)),

  exportDocumentToPath: (req: ExportToPathReq): Promise<ExportedFileDto> =>
    isTauriRuntime()
      ? invoke("export_document_to_path", { req })
      : Promise.resolve(fallback.exportDocument(req.format ?? "svg", req.only_output_layers)),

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

  addRect3Points: (req: {
    p1: Point2;
    p2: Point2;
    p3: Point2;
    pen_index: number;
  }): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("add_rect_3_points", { req })
      : Promise.resolve(
          fallback.addEntity(
            [
              req.p1,
              req.p2,
              {
                x: req.p2.x + (req.p3.x - req.p1.x),
                y: req.p2.y + (req.p3.y - req.p1.y),
              },
              req.p3,
            ],
            true,
            req.pen_index,
            "Retângulo 3P"
          )
        ),

  addEllipse3Points: (req: {
    p1: Point2;
    p2: Point2;
    p3: Point2;
    pen_index: number;
  }): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("add_ellipse_3_points", { req })
      : beeworksApi.addEllipse({
          cx: (req.p1.x + req.p2.x) * 0.5,
          cy: (req.p1.y + req.p2.y) * 0.5,
          rx: Math.max(2, Math.hypot(req.p2.x - req.p1.x, req.p2.y - req.p1.y) * 0.5),
          ry: Math.max(2, Math.hypot(req.p3.x - req.p1.x, req.p3.y - req.p1.y) * 0.5),
          pen_index: req.pen_index,
        }),

  addSpiral: (req: {
    cx: number;
    cy: number;
    radius_mm: number;
    turns: number;
    logarithmic: boolean;
    pen_index: number;
  }): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("add_spiral", { req })
      : beeworksApi.addPolygon({
          cx: req.cx,
          cy: req.cy,
          radius: req.radius_mm,
          sides: 12,
          pen_index: req.pen_index,
          name: `Espiral ${req.turns}v`,
        }),

  addCommonShape: (req: {
    x: number;
    y: number;
    width: number;
    height: number;
    kind: CommonShapeKind;
    pen_index: number;
  }): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("add_common_shape", { req })
      : beeworksApi.addRectangle({
          x: req.x,
          y: req.y,
          width: req.width,
          height: req.height,
          corner_radius_mm: 0,
          pen_index: req.pen_index,
          name: `Forma (${req.kind})`,
        }),

  addGraphPaper: (req: {
    x: number;
    y: number;
    width: number;
    height: number;
    cols: number;
    rows: number;
    pen_index: number;
  }): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("add_graph_paper", { req })
      : beeworksApi.addRectangle({
          x: req.x,
          y: req.y,
          width: req.width,
          height: req.height,
          corner_radius_mm: 0,
          pen_index: req.pen_index,
          name: `Papel Gráfico ${req.cols}x${req.rows}`,
        }),

  addTableGrid: (req: {
    x: number;
    y: number;
    width: number;
    height: number;
    cols: number;
    rows: number;
    pen_index: number;
  }): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("add_table_grid", { req })
      : beeworksApi.addRectangle({
          x: req.x,
          y: req.y,
          width: req.width,
          height: req.height,
          corner_radius_mm: 0,
          pen_index: req.pen_index,
          name: `Tabela ${req.cols}x${req.rows}`,
        }),

  addImpact: (req: {
    cx: number;
    cy: number;
    outer_r: number;
    inner_r: number;
    rays: number;
    pen_index: number;
  }): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("add_impact", { req })
      : beeworksApi.addStarPolygon({
          cx: req.cx,
          cy: req.cy,
          outer_r: req.outer_r,
          inner_ratio: req.inner_r / Math.max(1, req.outer_r),
          sides: req.rays,
          is_star: true,
          pen_index: req.pen_index,
          name: `Impacto ${req.rays}r`,
        }),

  listSystemFonts: (): Promise<string[]> =>
    isTauriRuntime()
      ? invoke("list_system_fonts")
      : Promise.resolve([
          "Vetorial (Simplex/Offline)",
          "Arial",
          "Segoe UI",
          "Consolas",
          "Times New Roman",
        ]),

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

  upsertCanvasDimension: (req: {
    id?: number | null;
    kind: CanvasDimKind;
    a: DimAnchor;
    b?: DimAnchor | null;
    target_expr: string;
    offset_pt: Point2;
    reference_only?: boolean | null;
  }): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("upsert_canvas_dimension", { req })
      : Promise.resolve(fallback.upsertCanvasDimension(req)),

  moveCanvasDimension: (id: number, offset_pt: Point2): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("move_canvas_dimension", { req: { id, offset_pt } })
      : Promise.resolve(fallback.moveCanvasDimension(id, offset_pt)),

  deleteCanvasDimension: (id: number): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("delete_canvas_dimension", { id })
      : Promise.resolve(fallback.deleteCanvasDimension(id)),

  upsertGlobalVar: (req: {
    name: string;
    value_mm: number;
    description?: string | null;
  }): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("upsert_global_var", { req })
      : Promise.resolve(fallback.upsertGlobalVar(req.name, req.value_mm, req.description)),

  deleteGlobalVar: (name: string): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("delete_global_var", { name })
      : Promise.resolve(fallback.deleteGlobalVar(name)),

  applyQuickConstraint: (
    op: QuickConstraintOp,
    entity_ids: number[]
  ): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("apply_quick_constraint", { req: { op, entity_ids } })
      : Promise.resolve(fallback.applyQuickConstraint(op, entity_ids)),

  saveProjectBw: (req: {
    guides: GuideLine[];
    unit_mode: string;
    grid_step_mm: number;
    nudge_mm: number;
    cam_config: Record<string, unknown> | null;
  }): Promise<ExportedFileDto> =>
    isTauriRuntime()
      ? invoke("save_project_bw", { req })
      : Promise.resolve(fallback.saveProjectBw(req)),

  loadProjectBw: (bytes_base64: string, filename?: string): Promise<LoadedProjectDto> =>
    isTauriRuntime()
      ? invoke("load_project_bw", { req: { bytes_base64, filename: filename ?? null } })
      : Promise.resolve(fallback.loadProjectBw(bytes_base64, filename)),

  saveProjectBwToPath: (req: {
    path: string;
    guides: GuideLine[];
    unit_mode: string;
    grid_step_mm: number;
    nudge_mm: number;
    cam_config: Record<string, unknown> | null;
  }): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("save_project_bw_to_path", { req })
      : Promise.resolve({ ...fallback.getWorkspace(), doc_file_path: req.path, doc_dirty: false }),

  loadProjectBwFromPath: (path: string): Promise<LoadedProjectDto> =>
    isTauriRuntime()
      ? invoke("load_project_bw_from_path", { req: { path } })
      : Promise.reject(new Error("Abertura direta por caminho requer runtime desktop Tauri")),

  listRecentFiles: (): Promise<RecentFileEntry[]> =>
    isTauriRuntime()
      ? invoke("list_recent_files")
      : Promise.resolve([]),

  togglePinRecentFile: (path: string): Promise<RecentFileEntry[]> =>
    isTauriRuntime()
      ? invoke("toggle_pin_recent_file", { path })
      : Promise.resolve([]),

  removeRecentFile: (path: string): Promise<RecentFileEntry[]> =>
    isTauriRuntime()
      ? invoke("remove_recent_file", { path })
      : Promise.resolve([]),

  createTemplateDocument: (
    template_id: string,
    bed_width_mm?: number,
    bed_height_mm?: number
  ): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("create_template_document", {
          req: { template_id, bed_width_mm: bed_width_mm ?? null, bed_height_mm: bed_height_mm ?? null },
        })
      : Promise.resolve(fallback.createTab(`Modelo ${template_id}`, bed_width_mm, bed_height_mm)),

  isDesktopNative: (): boolean => isTauriRuntime(),

  pickOpenFileDialog: async (options: {
    title: string;
    filters: Array<{ name: string; extensions: string[] }>;
  }): Promise<string | null> => {
    if (!isTauriRuntime()) return null;
    const selected = await dialogOpen({
      title: options.title,
      multiple: false,
      directory: false,
      filters: options.filters,
    });
    if (typeof selected === "string" && selected.trim()) return selected;
    return null;
  },

  pickSaveFileDialog: async (options: {
    title: string;
    defaultPath?: string;
    filters: Array<{ name: string; extensions: string[] }>;
  }): Promise<string | null> => {
    if (!isTauriRuntime()) return null;
    const selected = await dialogSave({
      title: options.title,
      defaultPath: options.defaultPath,
      filters: options.filters,
    });
    if (typeof selected === "string" && selected.trim()) return selected;
    return null;
  },

  confirmDialog: async (message: string, title = "BeeWorks"): Promise<boolean> => {
    if (!isTauriRuntime()) {
      return window.confirm(message);
    }
    return dialogConfirm(message, { title, kind: "warning" });
  },

  distributeSelection: (
    ids: number[],
    op: DistributeOp,
    to_bed: boolean
  ): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("distribute_selection", { req: { ids, op, to_bed } })
      : Promise.resolve(fallback.distributeSelection(ids, op, to_bed)),

  autoBoundarySelection: (ids: number[]): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("auto_boundary_selection", { ids })
      : Promise.resolve(fallback.autoBoundarySelection(ids)),

  arrayRectSelection: (req: {
    ids: number[];
    count_x: number;
    count_y: number;
    offset_x_mm: number;
    offset_y_mm: number;
    dislocation_x_mm: number;
    dislocation_y_mm: number;
  }): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("array_rect_selection", { req })
      : Promise.resolve(fallback.arrayRectSelection(req)),

  arrayCircularSelection: (req: {
    ids: number[];
    count: number;
    radius_mm: number;
    total_angle_deg: number;
    rotate_copies: boolean;
  }): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("array_circular_selection", { req })
      : Promise.resolve(fallback.arrayCircularSelection(req)),

  offsetCopiesSelection: (req: {
    ids: number[];
    step_mm: number;
    copies: number;
    keep_original: boolean;
  }): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("offset_copies_selection", { req })
      : Promise.resolve(fallback.offsetCopiesSelection(req)),

  renameEntity: (id: number, name: string): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("rename_entity", { req: { id, name } })
      : Promise.resolve(fallback.renameEntity(id, name)),

  setEntityFlags: (req: { id: number; visible?: boolean; locked?: boolean; name?: string }): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("set_entity_flags", { req })
      : Promise.resolve(fallback.setEntityFlags(req)),

  updateRasterPipeline: (req: {
    id: number;
    brightness: number;
    contrast: number;
    invert: boolean;
    dither: DitherAlgorithm;
    dot_size_mm: number;
  }): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("update_raster_pipeline", { req })
      : Promise.resolve(fallback.updateRasterPipeline(req)),

  machineConnectReadonly: (req: MachineConnectReq): Promise<MachineStatusDto> =>
    isTauriRuntime()
      ? invoke("machine_connect_readonly", { req })
      : Promise.resolve().then(() => fallback.machineConnectReadonly(req)),

  machineDisconnect: (): Promise<MachineStatusDto> =>
    isTauriRuntime()
      ? invoke("machine_disconnect")
      : Promise.resolve(fallback.machineDisconnect()),

  machineStatus: (): Promise<MachineStatusDto> =>
    isTauriRuntime()
      ? invoke("machine_status")
      : Promise.resolve(fallback.machineStatus()),

  machineCaptureBackup: (label?: string): Promise<MachineBackupDto> =>
    isTauriRuntime()
      ? invoke("machine_capture_backup", { label: label ?? null })
      : Promise.resolve().then(() => fallback.machineCaptureBackup(label)),

  machineDiffBackup: (before_index: number, after_index: number): Promise<RegisterDiffDto[]> =>
    isTauriRuntime()
      ? invoke("machine_diff_backup", { req: { before_index, after_index } })
      : Promise.resolve().then(() => fallback.machineDiffBackup(before_index, after_index)),

  machineWriteRegisterSafe: (req: SafeWriteRegisterReq): Promise<MachineStatusDto> =>
    isTauriRuntime()
      ? invoke("machine_write_register_safe", { req })
      : Promise.resolve().then(() => fallback.machineWriteRegisterSafe(req)),

  machineExecuteGuarded: (req: GuardedMachineActionReq): Promise<MachineStatusDto> =>
    isTauriRuntime()
      ? invoke("machine_execute_guarded", { req })
      : Promise.resolve().then(() => fallback.machineExecuteGuarded(req)),

  machineListInternalDocs: (): Promise<InternalDocDto[]> =>
    isTauriRuntime()
      ? invoke("machine_list_internal_docs")
      : Promise.resolve(fallback.machineListInternalDocs()),

  machineDeleteInternalDoc: (slot: number, confirmed_by_operator: boolean): Promise<InternalDocDto[]> =>
    isTauriRuntime()
      ? invoke("machine_delete_internal_doc", { req: { slot, confirmed_by_operator } })
      : Promise.resolve().then(() => fallback.machineDeleteInternalDoc(slot, confirmed_by_operator)),
};
