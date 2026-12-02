import { invoke } from "@tauri-apps/api/core";
import type {
  AlignOp,
  BooleanOp,
  CamPlan,
  CamRunReq,
  CompiledSummaryDto,
  HardwareProbeDto,
  Layer,
  LayerParams,
  PaletteItemDto,
  Point2,
  PulseCalibrationDto,
  RotaryCalibrationDto,
  SerialPortDto,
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

function createWebPreviewState(): WorkspaceSnapshot {
  const l0 = makeDefaultLayer(0);
  const l1 = makeDefaultLayer(1);
  const e1Pts = makeRectPoints(500, 350, 300, 200);
  const e2Pts = makeEllipsePoints(565, 450, 26, 26);
  const e3Pts = makeRectPoints(620, 405, 140, 90);
  return {
    doc_name: "Projeto BeeWorks (Web Preview)",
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
        bbox: computeBBox(e1Pts),
        subpaths: [{ points: e1Pts, closed: true }],
      },
      {
        id: 2,
        layer_id: 0,
        group_id: null,
        name: "Furo Fixação",
        visible: true,
        locked: false,
        color_hex: l0.color_hex,
        bbox: computeBBox(e2Pts),
        subpaths: [{ points: e2Pts, closed: true }],
      },
      {
        id: 3,
        layer_id: 1,
        group_id: null,
        name: "Selo Gravação",
        visible: true,
        locked: false,
        color_hex: l1.color_hex,
        bbox: computeBBox(e3Pts),
        subpaths: [{ points: e3Pts, closed: true }],
      },
    ],
    palette: WEB_PALETTE,
    can_undo: false,
    can_redo: false,
    layer_errors: [],
    cam_plan: null,
  };
}

class WebPreviewFallback {
  private snap: WorkspaceSnapshot = createWebPreviewState();
  private undoStack: WorkspaceSnapshot[] = [];
  private redoStack: WorkspaceSnapshot[] = [];
  private nextId = 4;

  private clone(s: WorkspaceSnapshot): WorkspaceSnapshot {
    return JSON.parse(JSON.stringify(s)) as WorkspaceSnapshot;
  }

  private checkpoint() {
    this.undoStack.push(this.clone(this.snap));
    this.redoStack = [];
    this.snap.can_undo = this.undoStack.length > 0;
    this.snap.can_redo = false;
  }

  private ensureLayer(pen: number): Layer {
    const existing = this.snap.layers.find((l) => l.id === pen);
    if (existing) return existing;
    const created = makeDefaultLayer(pen);
    this.snap.layers.push(created);
    return created;
  }

  getWorkspace(): WorkspaceSnapshot {
    return this.clone(this.snap);
  }

  newDocument(name: string, bed_w: number, bed_h: number): WorkspaceSnapshot {
    this.checkpoint();
    this.snap = {
      ...this.snap,
      doc_name: name,
      bed_width_mm: bed_w,
      bed_height_mm: bed_h,
      layers: [makeDefaultLayer(0), makeDefaultLayer(1)],
      entities: [],
      cam_plan: null,
      can_undo: true,
      can_redo: false,
    };
    return this.getWorkspace();
  }

  addEntity(pts: Point2[], closed: boolean, pen: number, name: string): WorkspaceSnapshot {
    this.checkpoint();
    const layer = this.ensureLayer(pen);
    const id = this.nextId++;
    this.snap.entities.push({
      id,
      layer_id: layer.id,
      group_id: null,
      name,
      visible: true,
      locked: false,
      color_hex: layer.color_hex,
      bbox: computeBBox(pts),
      subpaths: [{ points: pts, closed }],
    });
    return this.getWorkspace();
  }

  deleteEntities(ids: number[]): WorkspaceSnapshot {
    if (ids.length === 0) return this.getWorkspace();
    this.checkpoint();
    const set = new Set(ids);
    this.snap.entities = this.snap.entities.filter((e) => !set.has(e.id));
    return this.getWorkspace();
  }

  transformSelection(ids: number[], dx: number, dy: number): WorkspaceSnapshot {
    if (ids.length === 0) return this.getWorkspace();
    this.checkpoint();
    const set = new Set(ids);
    for (const ent of this.snap.entities) {
      if (!set.has(ent.id)) continue;
      for (const sp of ent.subpaths) {
        sp.points = sp.points.map((p) => ({ x: p.x + dx, y: p.y + dy }));
      }
      ent.bbox = computeBBox(ent.subpaths.flatMap((s) => s.points));
    }
    return this.getWorkspace();
  }

  alignSelection(ids: number[], op: AlignOp): WorkspaceSnapshot {
    if (ids.length === 0) return this.getWorkspace();
    const targets = this.snap.entities.filter((e) => ids.includes(e.id) && e.bbox);
    if (targets.length === 0) return this.getWorkspace();
    this.checkpoint();
    const allPts = targets.flatMap((t) => t.subpaths.flatMap((s) => s.points));
    const selBb = computeBBox(allPts);
    if (!selBb) return this.getWorkspace();

    if (op === "center_on_bed") {
      const dx = this.snap.bed_width_mm * 0.5 - (selBb.min_x + selBb.max_x) * 0.5;
      const dy = this.snap.bed_height_mm * 0.5 - (selBb.min_y + selBb.max_y) * 0.5;
      for (const ent of targets) {
        for (const sp of ent.subpaths) {
          sp.points = sp.points.map((p) => ({ x: p.x + dx, y: p.y + dy }));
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
        for (const sp of ent.subpaths) {
          sp.points = sp.points.map((p) => ({ x: p.x + dx, y: p.y + dy }));
        }
        ent.bbox = computeBBox(ent.subpaths.flatMap((s) => s.points));
      }
    }
    return this.getWorkspace();
  }

  assignLayer(ids: number[], pen: number): WorkspaceSnapshot {
    if (ids.length === 0) return this.getWorkspace();
    this.checkpoint();
    const layer = this.ensureLayer(pen);
    const set = new Set(ids);
    for (const ent of this.snap.entities) {
      if (set.has(ent.id)) {
        ent.layer_id = layer.id;
        ent.color_hex = layer.color_hex;
      }
    }
    return this.getWorkspace();
  }

  updateLayer(layerId: number, params: LayerParams): WorkspaceSnapshot {
    this.checkpoint();
    const layer = this.snap.layers.find((l) => l.id === layerId);
    if (layer) layer.params = params;
    return this.getWorkspace();
  }

  undo(): WorkspaceSnapshot {
    const prev = this.undoStack.pop();
    if (!prev) return this.getWorkspace();
    this.redoStack.push(this.clone(this.snap));
    this.snap = prev;
    this.snap.can_undo = this.undoStack.length > 0;
    this.snap.can_redo = this.redoStack.length > 0;
    return this.getWorkspace();
  }

  redo(): WorkspaceSnapshot {
    const next = this.redoStack.pop();
    if (!next) return this.getWorkspace();
    this.undoStack.push(this.clone(this.snap));
    this.snap = next;
    this.snap.can_undo = this.undoStack.length > 0;
    this.snap.can_redo = this.redoStack.length > 0;
    return this.getWorkspace();
  }

  runCamPlan(req: CamRunReq): WorkspaceSnapshot {
    const segments: ToolpathSegment[] = [];
    let cur: Point2 = { x: 0, y: 0 };
    let totalCut = 0;
    let totalRapid = 0;
    let jumps = 0;
    for (const ent of this.snap.entities) {
      if (!ent.visible) continue;
      const layer = this.snap.layers.find((l) => l.id === ent.layer_id);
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
        name: this.snap.doc_name,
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
    this.snap.cam_plan = plan;
    return this.getWorkspace();
  }
}

const webFallback = new WebPreviewFallback();

export const beeworksApi = {
  getWorkspace: (): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("get_workspace")
      : Promise.resolve(webFallback.getWorkspace()),

  newDocument: (name: string, bed_w: number, bed_h: number): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("new_document", { name, bedW: bed_w, bedH: bed_h })
      : Promise.resolve(webFallback.newDocument(name, bed_w, bed_h)),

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
          webFallback.addEntity(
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
          webFallback.addEntity(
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
    return Promise.resolve(
      webFallback.addEntity(pts, true, req.pen_index, req.name ?? "Polígono")
    );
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
          webFallback.addEntity(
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
      : Promise.resolve(webFallback.deleteEntities(ids)),

  transformSelection: (req: {
    ids: number[];
    dx: number;
    dy: number;
    scale_x?: number;
    scale_y?: number;
    rotate_deg?: number;
  }): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("transform_selection", { req })
      : Promise.resolve(webFallback.transformSelection(req.ids, req.dx, req.dy)),

  alignSelection: (ids: number[], op: AlignOp): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("align_selection", { req: { ids, op } })
      : Promise.resolve(webFallback.alignSelection(ids, op)),

  booleanSelection: (target_id: number, tool_id: number, op: BooleanOp): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("boolean_selection", { req: { target_id, tool_id, op } })
      : Promise.reject(new Error("Operações booleanas completas requerem runtime Tauri nativo.")),

  offsetSelection: (ids: number[], delta_mm: number): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("offset_selection", { req: { ids, delta_mm } })
      : Promise.reject(new Error("Kerf offset precisa do motor cavalier_contours no Tauri nativo.")),

  assignLayer: (ids: number[], pen_index: number): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("assign_layer", { req: { ids, pen_index } })
      : Promise.resolve(webFallback.assignLayer(ids, pen_index)),

  updateLayerParams: (layer_id: number, params: LayerParams): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("update_layer_params", { req: { layer_id, params } })
      : Promise.resolve(webFallback.updateLayer(layer_id, params)),

  undo: (): Promise<WorkspaceSnapshot> =>
    isTauriRuntime() ? invoke("undo_action") : Promise.resolve(webFallback.undo()),

  redo: (): Promise<WorkspaceSnapshot> =>
    isTauriRuntime() ? invoke("redo_action") : Promise.resolve(webFallback.redo()),

  importBytes: (req: {
    filename: string;
    content_base64: string;
    center_on_bed: boolean;
    merge_tol_mm: number;
    dedup_tol_mm: number;
  }): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("import_bytes_doc", { req })
      : Promise.reject(new Error("Importação multi-formato executa via backend Rust Tauri.")),

  runCamPlan: (req: CamRunReq): Promise<WorkspaceSnapshot> =>
    isTauriRuntime()
      ? invoke("run_cam_plan", { req })
      : Promise.resolve(webFallback.runCamPlan(req)),

  autoFixGeometry: (): Promise<[number, WorkspaceSnapshot]> =>
    isTauriRuntime()
      ? invoke("auto_fix_geometry")
      : Promise.resolve([0, webFallback.getWorkspace()]),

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
    isTauriRuntime()
      ? invoke("scan_serial_ports")
      : Promise.resolve([]),

  probeHardware: (req: {
    mode: string;
    usb_port?: string;
    udp_ip?: string;
    timeout_ms: number;
  }): Promise<HardwareProbeDto> =>
    isTauriRuntime()
      ? invoke("probe_hardware", { req })
      : Promise.reject(new Error("Conexão USB/UDP física disponível apenas no app desktop Tauri.")),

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
};
