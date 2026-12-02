export type WorkMode =
  | "Cut"
  | "Engrave"
  | "Hole"
  | "CenterHole"
  | "EngraveThenCut";

export type EngraveDirection =
  | "XSwing"
  | "XUnilateralism"
  | "YSwing"
  | "YUnilateralism";

export type SortAlgorithm =
  | "None"
  | "NearestNeighbor"
  | "TwoOpt"
  | "ByLayer";

export type LeadType = "None" | "Line" | "Arc90" | "ArcPlusLine";

export type MoveKind = "Rapid" | "Cut" | "Engrave" | "LeadIn" | "LeadOut";

export type AlignOp =
  | "center_on_bed"
  | "center_horizontal"
  | "center_vertical"
  | "left"
  | "right"
  | "top"
  | "bottom";

export type BooleanOp =
  | "weld"
  | "trim"
  | "intersect"
  | "xor"
  | "front_minus_back"
  | "back_minus_front";

export type DistributeOp = "centers_h" | "centers_v" | "spacing_h" | "spacing_v";

export type Anchor9 =
  | "top_left"
  | "top_center"
  | "top_right"
  | "mid_left"
  | "center"
  | "mid_right"
  | "bottom_left"
  | "bottom_center"
  | "bottom_right";

export type ToolKind =
  | "select"
  | "shape"
  | "zoom"
  | "pan"
  | "bezier"
  | "freehand"
  | "line"
  | "rect"
  | "rect3pt"
  | "ellipse"
  | "ellipse3pt"
  | "polygon"
  | "star"
  | "spiral"
  | "common_shape"
  | "impact"
  | "graph_paper"
  | "text"
  | "table"
  | "dimension"
  | "measure"
  | "simulate";

export type CommonShapeKind =
  | "arrow"
  | "heart"
  | "badge"
  | "cross"
  | "hex_bolt"
  | "banner";

export type UnitMode = "mm" | "cm";

export type NodeType = "Cusp" | "Smooth" | "Symmetrical";

export type EllipseMode = "Full" | "Pie" | "Arc";

export interface Point2 {
  x: number;
  y: number;
}

export interface BezierNode {
  pos: Point2;
  handle_in: Point2 | null;
  handle_out: Point2 | null;
  node_type: NodeType;
}

export interface SubPath {
  nodes: BezierNode[];
  closed: boolean;
}

export interface EntityNodesDto {
  entity_id: number;
  subpaths: SubPath[];
  corner_radii?: [number, number, number, number] | null;
}

export interface SelectedNodeRef {
  entityId: number;
  subpathIdx: number;
  nodeIdx: number;
}

export interface BBox2 {
  min_x: number;
  min_y: number;
  max_x: number;
  max_y: number;
}

export interface GuideLine {
  id: string;
  axis: "x" | "y";
  posMm: number;
}

export interface SnapSettings {
  enabled: boolean;
  nodes: boolean;
  centers: boolean;
  midpoints: boolean;
  edges: boolean;
  grid: boolean;
  guides: boolean;
  origin: boolean;
}

export interface LayerParams {
  pen_index: number;
  work_mode: WorkMode;
  is_output: boolean;
  air_blow: boolean;
  use_laser1: boolean;
  use_laser2: boolean;
  speed_mms: number;
  laser1_work_power_pct: number;
  laser1_corner_power_pct: number;
  laser2_work_power_pct: number;
  laser2_corner_power_pct: number;
  overlap_mm: number;
  laser_on_delay_ms: number;
  laser_off_delay_ms: number;
  scan_gap_mm: number;
  engrave_direction: EngraveDirection;
}

export interface Layer {
  id: number;
  name: string;
  color_hex: string;
  params: LayerParams;
}

export interface PaletteItemDto {
  pen_index: number;
  name: string;
  hex: string;
  rgb: [number, number, number];
  default_mode: WorkMode;
}

export interface RenderSubpathDto {
  points: Point2[];
  closed: boolean;
}

export interface RenderEntityDto {
  id: number;
  layer_id: number;
  group_id: number | null;
  name: string | null;
  visible: boolean;
  locked: boolean;
  color_hex: string;
  bbox: BBox2 | null;
  subpaths: RenderSubpathDto[];
  bezier_subpaths?: SubPath[];
  corner_radii?: [number, number, number, number] | null;
  is_construction?: boolean;
}

export interface TabSummaryDto {
  id: number;
  name: string;
  dirty: boolean;
}

export interface GeometryIssue {
  entity_id: number;
  layer_id: number;
  kind: string;
  severity: "Warning" | "Error";
  message: string;
  auto_fixable: boolean;
}

export interface ToolpathSegment {
  kind: MoveKind;
  layer_id: number;
  entity_id: number | null;
  start: Point2;
  end: Point2;
  speed_mms: number;
  power_pct: number;
  nesting_depth: number;
}

export interface ToolpathProgram {
  name: string;
  segments: ToolpathSegment[];
  rapid_speed_mms: number;
  corner_overhead_s: number;
  work_bbox?: BBox2 | null;
}

export interface SimulationStats {
  total_cut_mm: number;
  total_engrave_mm: number;
  total_lead_mm: number;
  total_rapid_mm: number;
  estimated_cut_time_s: number;
  estimated_engrave_time_s: number;
  estimated_rapid_time_s: number;
  estimated_total_time_s: number;
  segment_count: number;
  rapid_jump_count: number;
  two_opt_savings_pct?: number;
}

export type DitherAlgorithm = "Threshold" | "FloydSteinberg" | "Atkinson";

export interface RasterPipeline {
  brightness: number;
  contrast: number;
  invert: boolean;
  dither: DitherAlgorithm;
  dot_size_mm: number;
}

export interface RenderRasterDto {
  id: number;
  layer_id: number;
  origin_x_mm: number;
  origin_y_mm: number;
  width_mm: number;
  height_mm: number;
  pixel_width: number;
  pixel_height: number;
  dpi_x: number;
  dpi_y: number;
  pipeline: RasterPipeline;
  preview_png_base64: string;
}

export interface CostEstimate {
  machine_cost: number;
  material_cost: number;
  total_cost: number;
}

export interface CamPlan {
  issues: GeometryIssue[];
  blocking_error_count: number;
  toolpath: ToolpathProgram;
  stats: SimulationStats;
  cost: CostEstimate;
}

export interface WorkspaceSnapshot {
  tabs: TabSummaryDto[];
  active_tab_id: number;
  has_clipboard: boolean;
  doc_name: string;
  bed_width_mm: number;
  bed_height_mm: number;
  layers: Layer[];
  entities: RenderEntityDto[];
  palette: PaletteItemDto[];
  can_undo: boolean;
  can_redo: boolean;
  layer_errors: string[];
  cam_plan: CamPlan | null;
  sketch?: ParametricSketch | null;
  sketch_report?: SketchSolveReport | null;
  dimensions?: CanvasDimension[];
  global_vars?: SketchVariable[];
  rasters?: RenderRasterDto[];
  job_origin?: Point2 | null;
  doc_file_path?: string | null;
  doc_dirty?: boolean;
}

export interface RecentFileEntry {
  path: string;
  name: string;
  last_opened_epoch: number;
  file_size_bytes: number;
  bed_width_mm: number;
  bed_height_mm: number;
  entity_count: number;
  thumbnail_svg: string;
  pinned: boolean;
}

export type JobOriginMode =
  | "top_left_of_job"
  | "top_center_of_job"
  | "top_right_of_job"
  | "mid_left_of_job"
  | "center_of_job"
  | "mid_right_of_job"
  | "bottom_left_of_job"
  | "bottom_center_of_job"
  | "bottom_right_of_job"
  | "absolute_bed";

export interface CamRunReq {
  inside_first: boolean;
  algorithm: SortAlgorithm;
  auto_start_point: boolean;
  lead_kind: LeadType;
  lead_in_mm: number;
  lead_out_mm: number;
  kerf_mm: number;
  hourly_rate: number;
  material_cost_m2: number;
  origin_mode?: JobOriginMode;
}

export interface CompiledSummaryDto {
  profile: string;
  raw_bytes_len: number;
  packet_count: number;
  max_packet_len: number;
  estimated_total_time_s: number;
  header_preview_hex: string;
  work_bbox?: BBox2 | null;
}

export interface SerialPortDto {
  port_name: string;
  vid: number;
  pid: number;
  is_ftdi: boolean;
  product: string | null;
  serial_number: string | null;
}

export interface HardwareProbeDto {
  endpoint_label: string;
  machine_key: string;
  board_tag: string;
  secondary_code: string;
  head_x_mm: number | null;
  head_y_mm: number | null;
  origin_x_mm: number | null;
  origin_y_mm: number | null;
  work_area_x_mm: number | null;
  work_area_y_mm: number | null;
  status_flags_hex: string | null;
}

export interface PulseCalibrationDto {
  new_um: number;
  error_pct: number;
}

export interface RotaryCalibrationDto {
  pulses_per_round: number;
  rotary_pulse_unit_um: number | null;
}

export type ExportFormat =
  | "svg"
  | "dxf"
  | "plt"
  | "pdf"
  | "eps"
  | "ai"
  | "png"
  | "jpg"
  | "bmp"
  | "webp"
  | "rd";

export interface ExportToPathReq {
  path: string;
  format?: ExportFormat;
  only_output_layers: boolean;
  only_selected?: boolean;
  selected_ids?: number[];
  bounds_mode?: "objects" | "page";
  eps_ps_level?: "level2" | "level3";
  eps_color_space?: "rgb" | "cmyk" | "grayscale";
  text_as_curves?: boolean;
  dpi?: number;
  transparent_bg?: boolean;
}

export interface ExportedFileDto {
  filename: string;
  mime: string;
  content_base64: string;
  byte_len: number;
}

export interface SketchPoint {
  id: number;
  x: number;
  y: number;
  fixed: boolean;
}

export type SketchEntity =
  | { kind: "line"; id: number; p1: number; p2: number; construction: boolean }
  | { kind: "circle"; id: number; center: number; radius: number; construction: boolean }
  | { kind: "arc"; id: number; center: number; start: number; end: number; construction: boolean };

export interface SketchVariable {
  name: string;
  value_mm: number;
  description?: string | null;
}

export type DistanceAxis = "x" | "y" | "aligned";

export type SketchConstraint =
  | { type: "coincident"; p1: number; p2: number }
  | { type: "horizontal"; line_id: number }
  | { type: "vertical"; line_id: number }
  | { type: "parallel"; l1: number; l2: number }
  | { type: "perpendicular"; l1: number; l2: number }
  | { type: "concentric"; c1: number; c2: number }
  | { type: "tangent"; line_id: number; circle_id: number }
  | { type: "equal_length"; l1: number; l2: number }
  | { type: "equal_radius"; c1: number; c2: number }
  | { type: "midpoint"; point_id: number; line_id: number }
  | { type: "symmetric"; p1: number; p2: number; axis_line_id: number }
  | { type: "fixed"; point_id: number }
  | {
      type: "distance_x_y";
      id: number;
      p1: number;
      p2: number;
      axis: DistanceAxis;
      target_expr: string;
      value_mm: number;
      reference_only: boolean;
    }
  | {
      type: "radius_or_diameter";
      id: number;
      circle_id: number;
      is_diameter: boolean;
      target_expr: string;
      value_mm: number;
      reference_only: boolean;
    }
  | {
      type: "angle";
      id: number;
      l1: number;
      l2: number;
      target_expr: string;
      value_deg: number;
      reference_only: boolean;
    };

export type SketchStatus = "under_constrained" | "fully_constrained" | "over_constrained";

export interface SketchSolveReport {
  status: SketchStatus;
  dof: number;
  max_residual: number;
  iterations: number;
}

export interface ParametricSketch {
  id: number;
  name: string;
  points: SketchPoint[];
  entities: SketchEntity[];
  variables: SketchVariable[];
  constraints: SketchConstraint[];
  next_id: number;
}

export type DimAnchorKind =
  | "entity_center"
  | "entity_vertex"
  | "entity_midpoint"
  | "entity_circle"
  | "bed_point"
  | "edge_left"
  | "edge_right"
  | "edge_top"
  | "edge_bottom"
  | "corner_top_left"
  | "corner_top_right"
  | "corner_bottom_right"
  | "corner_bottom_left";

export interface DimAnchor {
  entity_id: number | null;
  kind: DimAnchorKind;
  subpath_idx: number | null;
  node_idx: number | null;
  fallback_pt: Point2;
}

export type CanvasDimKind =
  | "object_width"
  | "object_height"
  | "diameter"
  | "radius"
  | "edge_length"
  | "distance_x"
  | "distance_y"
  | "distance_aligned";

export interface CanvasDimension {
  id: number;
  kind: CanvasDimKind;
  a: DimAnchor;
  b: DimAnchor | null;
  target_expr: string;
  value_mm: number;
  offset_pt: Point2;
  reference_only: boolean;
}

export type QuickConstraintOp = "concentric" | "equal_size" | "horizontal" | "vertical";

export interface LoadedProjectDto {
  snapshot: WorkspaceSnapshot;
  guides: GuideLine[];
  unit_mode: string;
  grid_step_mm: number;
  nudge_mm: number;
  cam_config: Record<string, unknown> | null;
}

export type MachineLifecycleState =
  | "disconnected"
  | "connected_read_only"
  | "armed_confirmed"
  | "executing"
  | "error";

export interface WireLogDto {
  ts_unix: number;
  direction: string;
  command: string;
  detail: string;
}

export interface MachineStatusDto {
  state: MachineLifecycleState;
  endpoint: string | null;
  mode: string | null;
  machine_key: string | null;
  head_x_mm: number | null;
  head_y_mm: number | null;
  bed_x_mm: number | null;
  bed_y_mm: number | null;
  work_state: string | null;
  last_error: string | null;
  wire_log: WireLogDto[];
}

export interface RegisterSnapshotEntry {
  register: number;
  name: string;
  group: string;
  raw_u32: number | null;
  error: string | null;
}

export interface RegisterSnapshot {
  captured_at_unix: number;
  endpoint: string;
  wire_profile: string;
  entries: RegisterSnapshotEntry[];
}

export interface MachineBackupDto {
  index: number;
  label: string;
  snapshot: RegisterSnapshot;
}

export interface RegisterDiffDto {
  register: number;
  register_hex: string;
  name: string;
  before: number | null;
  after: number | null;
}

export interface InternalDocDto {
  slot: number;
  name: string;
  size_bytes: number;
}

export interface MachineConnectReq {
  mode: string;
  usb_port?: string;
  udp_ip?: string;
  timeout_ms?: number;
  simulate_offline?: boolean;
}

export interface SafeWriteRegisterReq {
  register: number;
  value: number;
  confirmed_by_operator: boolean;
}

export interface GuardedMachineActionReq {
  action: "stop" | "jog" | "datum" | "run_box" | "clip_box" | "pause" | "pulse" | "download" | "start";
  axis?: "X" | "Y";
  delta_mm?: number;
  doc_name?: string;
  confirmed_by_operator: boolean;
}
