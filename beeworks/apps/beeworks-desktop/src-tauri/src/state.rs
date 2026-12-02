use base64::{engine::general_purpose::STANDARD as BASE64_STANDARD, Engine as _};
use bw_cad::{
    align_entities, boolean_paths, break_apart_entity, break_subpath_at_node, close_subpath,
    combine_entities, create_ellipse_mode, create_star_or_polygon, delete_node,
    fillet_path_corners, group_entities, insert_node_de_casteljau, join_end_nodes, move_node,
    move_node_handle, move_nodes_batch, offset_path, rectangle_with_4_radii, reverse_subpath,
    segment_to_curve, segment_to_line, set_node_type, set_segment_handles, set_start_node,
    simplify_polyline_rdp, solve_sketch, swatch_for_pen, transform_entities, ungroup_entities,
    vectorize_text, AlignOp, BBox2, BooleanOpKind, CommandHistory, DistanceAxis, Document,
    EllipseMode, Entity, Layer, NodeType, ParametricSketch, Path2D, Point2, SketchConstraint,
    SketchSolveReport, SubPath, Transform2D, BEEWORKS_DEFAULT_PALETTE,
};
use bw_cam::{
    auto_fix_minimal_entities, build_cam_plan, compile_to_phsoft, CamPlan, CheckConfig, LeadType,
    OptimizeConfig, SortAlgorithm,
};
use bw_comm::{
    discover_ftdi_ports, list_all_serial_ports, FtdiSerialTransport, LaserSession, SerialConfig,
    UdpConfig, UdpNetworkTransport, DEFAULT_DEVICE_UDP_PORT, DEFAULT_LOCAL_UDP_PORT,
};
use bw_import::{
    export_dxf, export_pdf, export_plt, export_svg, import_bytes, import_file, DxfUnitMode,
    ExportOptions, FileFormat, ImportOptions,
};
use bw_protocol::{
    calc_pulse_unit_um, calc_rotary_pulse_unit_um, calc_rotary_pulses_per_round, FramingMode,
    LayerParams, WireProfile, WorkMode,
};
use serde::{Deserialize, Serialize};
use std::net::Ipv4Addr;
use std::path::Path;
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PaletteItemDto {
    pub pen_index: u8,
    pub name: String,
    pub hex: String,
    pub rgb: [u8; 3],
    pub default_mode: WorkMode,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RenderSubpathDto {
    pub points: Vec<Point2>,
    pub closed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RenderEntityDto {
    pub id: u64,
    pub layer_id: u32,
    pub group_id: Option<u64>,
    pub name: Option<String>,
    pub visible: bool,
    pub locked: bool,
    pub color_hex: String,
    pub bbox: Option<BBox2>,
    pub subpaths: Vec<RenderSubpathDto>,
    pub bezier_subpaths: Vec<SubPath>,
    pub corner_radii: Option<[f64; 4]>,
    pub is_construction: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TabSummaryDto {
    pub id: u64,
    pub name: String,
    pub dirty: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceSnapshot {
    pub tabs: Vec<TabSummaryDto>,
    pub active_tab_id: u64,
    pub has_clipboard: bool,
    pub doc_name: String,
    pub bed_width_mm: f64,
    pub bed_height_mm: f64,
    pub layers: Vec<Layer>,
    pub entities: Vec<RenderEntityDto>,
    pub palette: Vec<PaletteItemDto>,
    pub can_undo: bool,
    pub can_redo: bool,
    pub layer_errors: Vec<String>,
    pub cam_plan: Option<CamPlan>,
    pub sketch: Option<ParametricSketch>,
    pub sketch_report: Option<SketchSolveReport>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateTabReq {
    pub name: Option<String>,
    pub bed_width_mm: Option<f64>,
    pub bed_height_mm: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SetBedSizeReq {
    pub width_mm: f64,
    pub height_mm: f64,
    pub name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AddRectReq {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub corner_radius_mm: f64,
    pub pen_index: u8,
    pub name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AddEllipseReq {
    pub cx: f64,
    pub cy: f64,
    pub rx: f64,
    pub ry: f64,
    pub pen_index: u8,
    pub name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AddPolygonReq {
    pub cx: f64,
    pub cy: f64,
    pub radius: f64,
    pub sides: usize,
    pub pen_index: u8,
    pub name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AddLineReq {
    pub x1: f64,
    pub y1: f64,
    pub x2: f64,
    pub y2: f64,
    pub pen_index: u8,
    pub name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransformReq {
    pub ids: Vec<u64>,
    pub dx: f64,
    pub dy: f64,
    pub scale_x: Option<f64>,
    pub scale_y: Option<f64>,
    pub rotate_deg: Option<f64>,
    pub pivot_x: Option<f64>,
    pub pivot_y: Option<f64>,
    pub skew_x_deg: Option<f64>,
    pub skew_y_deg: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Anchor9Dto {
    TopLeft,
    TopCenter,
    TopRight,
    MidLeft,
    Center,
    MidRight,
    BottomLeft,
    BottomCenter,
    BottomRight,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SetBoundsReq {
    pub ids: Vec<u64>,
    pub anchor: Anchor9Dto,
    pub x_mm: Option<f64>,
    pub y_mm: Option<f64>,
    pub width_mm: Option<f64>,
    pub height_mm: Option<f64>,
    pub keep_aspect: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MirrorReq {
    pub ids: Vec<u64>,
    pub horizontal: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CornerRadiusReq {
    pub ids: Vec<u64>,
    pub radius_mm: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PasteReq {
    pub dx: f64,
    pub dy: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DuplicateReq {
    pub ids: Vec<u64>,
    pub dx: f64,
    pub dy: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EntityNodesDto {
    pub entity_id: u64,
    pub subpaths: Vec<SubPath>,
    pub corner_radii: Option<[f64; 4]>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum NodeEditOp {
    MoveNode {
        subpath_idx: usize,
        node_idx: usize,
        dx: f64,
        dy: f64,
    },
    MoveHandle {
        subpath_idx: usize,
        node_idx: usize,
        is_out: bool,
        new_pos: Point2,
    },
    SetNodeType {
        subpath_idx: usize,
        node_idx: usize,
        node_type: NodeType,
    },
    InsertNode {
        subpath_idx: usize,
        seg_idx: usize,
        t: f64,
    },
    DeleteNode {
        subpath_idx: usize,
        node_idx: usize,
    },
    SegmentToLine {
        subpath_idx: usize,
        seg_idx: usize,
    },
    SegmentToCurve {
        subpath_idx: usize,
        seg_idx: usize,
    },
    SetSegmentHandles {
        subpath_idx: usize,
        seg_idx: usize,
        handle_out: Point2,
        handle_in: Point2,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommitNodeEditReq {
    pub entity_id: u64,
    pub edit: NodeEditOp,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NodeTopologyOp {
    Close,
    JoinEnds,
    BreakAtNode,
    Reverse,
    SetStartNode,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NodeTopologyReq {
    pub entity_id: u64,
    pub subpath_idx: usize,
    pub node_idx: usize,
    pub op: NodeTopologyOp,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AddBezierPathReq {
    pub subpaths: Vec<SubPath>,
    pub pen_index: u8,
    pub name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AddFreehandReq {
    pub points: Vec<Point2>,
    pub simplify_tol_mm: f64,
    pub closed: bool,
    pub pen_index: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AddStarPolygonReq {
    pub cx: f64,
    pub cy: f64,
    pub outer_r: f64,
    pub inner_ratio: f64,
    pub sides: usize,
    pub is_star: bool,
    pub pen_index: u8,
    pub name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AddEllipseModeReq {
    pub cx: f64,
    pub cy: f64,
    pub rx: f64,
    pub ry: f64,
    pub start_deg: f64,
    pub end_deg: f64,
    pub mode: EllipseMode,
    pub pen_index: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AddVectorTextReq {
    pub text: String,
    pub font_family: String,
    pub height_mm: f64,
    pub x: f64,
    pub y: f64,
    pub tracking_pct: f64,
    pub pen_index: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CornerRadii4Req {
    pub ids: Vec<u64>,
    pub radii: [f64; 4],
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AlignOpDto {
    CenterOnBed,
    CenterHorizontal,
    CenterVertical,
    Left,
    Right,
    Top,
    Bottom,
}

impl From<AlignOpDto> for AlignOp {
    fn from(v: AlignOpDto) -> Self {
        match v {
            AlignOpDto::CenterOnBed => AlignOp::CenterOnBed,
            AlignOpDto::CenterHorizontal => AlignOp::CenterHorizontal,
            AlignOpDto::CenterVertical => AlignOp::CenterVertical,
            AlignOpDto::Left => AlignOp::Left,
            AlignOpDto::Right => AlignOp::Right,
            AlignOpDto::Top => AlignOp::Top,
            AlignOpDto::Bottom => AlignOp::Bottom,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AlignReq {
    pub ids: Vec<u64>,
    pub op: AlignOpDto,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BooleanOpDto {
    Weld,
    Trim,
    Intersect,
    Xor,
}

impl From<BooleanOpDto> for BooleanOpKind {
    fn from(v: BooleanOpDto) -> Self {
        match v {
            BooleanOpDto::Weld => BooleanOpKind::Weld,
            BooleanOpDto::Trim => BooleanOpKind::Trim,
            BooleanOpDto::Intersect => BooleanOpKind::Intersect,
            BooleanOpDto::Xor => BooleanOpKind::Xor,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BooleanReq {
    pub target_id: u64,
    pub tool_id: u64,
    pub op: BooleanOpDto,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OffsetReq {
    pub ids: Vec<u64>,
    pub delta_mm: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssignLayerReq {
    pub ids: Vec<u64>,
    pub pen_index: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateLayerReq {
    pub layer_id: u32,
    pub params: LayerParams,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MoveLayerReq {
    pub layer_id: u32,
    pub delta: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToggleLayerOutputReq {
    pub layer_id: u32,
    pub is_output: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EntityFlagsReq {
    pub id: u64,
    pub visible: Option<bool>,
    pub locked: Option<bool>,
    pub name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportBytesReq {
    pub filename: String,
    pub content_base64: String,
    pub center_on_bed: bool,
    pub merge_tol_mm: f64,
    pub dedup_tol_mm: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportPathReq {
    pub path: String,
    pub center_on_bed: bool,
    pub merge_tol_mm: f64,
    pub dedup_tol_mm: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CamRunReq {
    pub inside_first: bool,
    pub algorithm: SortAlgorithm,
    pub auto_start_point: bool,
    pub lead_kind: LeadType,
    pub lead_in_mm: f64,
    pub lead_out_mm: f64,
    pub kerf_mm: f64,
    pub hourly_rate: f64,
    pub material_cost_m2: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompiledSummaryDto {
    pub profile: WireProfile,
    pub raw_bytes_len: usize,
    pub packet_count: usize,
    pub max_packet_len: usize,
    pub estimated_total_time_s: f64,
    pub header_preview_hex: String,
    pub work_bbox: Option<BBox2>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SerialPortDto {
    pub port_name: String,
    pub vid: u16,
    pub pid: u16,
    pub is_ftdi: bool,
    pub product: Option<String>,
    pub serial_number: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HardwareProbeReq {
    pub mode: String,
    pub usb_port: Option<String>,
    pub udp_ip: Option<String>,
    pub timeout_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HardwareProbeDto {
    pub endpoint_label: String,
    pub machine_key: String,
    pub board_tag: String,
    pub secondary_code: String,
    pub head_x_mm: Option<f64>,
    pub head_y_mm: Option<f64>,
    pub origin_x_mm: Option<f64>,
    pub origin_y_mm: Option<f64>,
    pub work_area_x_mm: Option<f64>,
    pub work_area_y_mm: Option<f64>,
    pub status_flags_hex: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CalPulseReq {
    pub current_um: f64,
    pub expected_mm: f64,
    pub measured_mm: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PulseCalibrationDto {
    pub new_um: f64,
    pub error_pct: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CalRotaryReq {
    pub microsteps: u32,
    pub driven_teeth: f64,
    pub motor_teeth: f64,
    pub diameter_mm: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RotaryCalibrationDto {
    pub pulses_per_round: f64,
    pub rotary_pulse_unit_um: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MoveNodesBatchReq {
    pub entity_id: u64,
    pub nodes: Vec<(usize, usize)>,
    pub dx: f64,
    pub dy: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FilletCornersReq {
    pub entity_id: u64,
    pub radius_mm: f64,
    pub nodes: Option<Vec<(usize, usize)>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportDocReq {
    pub format: String,
    pub only_output_layers: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportedFileDto {
    pub filename: String,
    pub mime: String,
    pub content_base64: String,
    pub byte_len: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SketchLineReq {
    pub x1: f64,
    pub y1: f64,
    pub x2: f64,
    pub y2: f64,
    pub construction: bool,
    pub auto_h: bool,
    pub auto_v: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SketchCircleReq {
    pub cx: f64,
    pub cy: f64,
    pub radius: f64,
    pub construction: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SketchVariableReq {
    pub name: String,
    pub value_mm: f64,
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SketchDimEditReq {
    pub dim_id: u64,
    pub target_expr: String,
    pub reference_only: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SmartDimReq {
    pub axis: DistanceAxis,
    pub p1: Option<u64>,
    pub p2: Option<u64>,
    pub circle_id: Option<u64>,
    pub is_diameter: Option<bool>,
    pub target_expr: String,
}

pub struct DocumentTab {
    pub id: u64,
    pub doc: Document,
    pub history: CommandHistory,
    pub cam_plan: Option<CamPlan>,
    pub dirty: bool,
    pub sketch: Option<ParametricSketch>,
    pub sketch_report: Option<SketchSolveReport>,
}

pub struct AppState {
    pub tabs: Vec<DocumentTab>,
    pub active_tab_id: u64,
    pub next_tab_id: u64,
    pub clipboard: Vec<Entity>,
    pub check_cfg: CheckConfig,
    pub opt_cfg: OptimizeConfig,
    pub hourly_rate: f64,
    pub material_cost_m2: f64,
}

impl Default for AppState {
    fn default() -> Self {
        Self::new_demo()
    }
}

fn anchor_point(bb: BBox2, anchor: Anchor9Dto) -> Point2 {
    let cx = (bb.min_x + bb.max_x) * 0.5;
    let cy = (bb.min_y + bb.max_y) * 0.5;
    match anchor {
        Anchor9Dto::TopLeft => Point2::new(bb.min_x, bb.min_y),
        Anchor9Dto::TopCenter => Point2::new(cx, bb.min_y),
        Anchor9Dto::TopRight => Point2::new(bb.max_x, bb.min_y),
        Anchor9Dto::MidLeft => Point2::new(bb.min_x, cy),
        Anchor9Dto::Center => Point2::new(cx, cy),
        Anchor9Dto::MidRight => Point2::new(bb.max_x, cy),
        Anchor9Dto::BottomLeft => Point2::new(bb.min_x, bb.max_y),
        Anchor9Dto::BottomCenter => Point2::new(cx, bb.max_y),
        Anchor9Dto::BottomRight => Point2::new(bb.max_x, bb.max_y),
    }
}

fn make_demo_document(name: &str, bed_w: f64, bed_h: f64) -> Document {
    let mut doc = Document::new(name, bed_w, bed_h);
    let cut_layer = doc.ensure_layer_for_pen(0);
    let engrave_layer = doc.ensure_layer_for_pen(1);

    if let Ok(outer) = Path2D::rectangle(500.0, 350.0, 300.0, 200.0, 8.0) {
        let id = doc.add_entity(cut_layer, outer, Some("Placa Externa".to_string()));
        doc.set_entity_corner_radii(id, Some([8.0, 8.0, 8.0, 8.0]));
    }
    if let Ok(hole) = Path2D::ellipse(565.0, 450.0, 26.0, 26.0) {
        doc.add_entity(cut_layer, hole, Some("Furo Fixação".to_string()));
    }
    if let Ok(badge) = Path2D::rectangle(620.0, 405.0, 140.0, 90.0, 4.0) {
        let id = doc.add_entity(engrave_layer, badge, Some("Selo Gravação".to_string()));
        doc.set_entity_corner_radii(id, Some([4.0, 4.0, 4.0, 4.0]));
    }
    doc
}

impl AppState {
    /// Initializes BeeWorks desktop state with a sample nested tab (`1300x900 mm`).
    pub fn new_demo() -> Self {
        let doc = make_demo_document("Projeto BeeWorks 01", 1300.0, 900.0);
        let tab = DocumentTab {
            id: 1,
            doc,
            history: CommandHistory::default(),
            cam_plan: None,
            dirty: false,
            sketch: None,
            sketch_report: None,
        };
        Self {
            tabs: vec![tab],
            active_tab_id: 1,
            next_tab_id: 2,
            clipboard: Vec::new(),
            check_cfg: CheckConfig::default(),
            opt_cfg: OptimizeConfig {
                lead_kind: LeadType::Line,
                lead_in_mm: 2.0,
                lead_out_mm: 1.5,
                ..Default::default()
            },
            hourly_rate: 120.0,
            material_cost_m2: 45.0,
        }
    }

    fn active_tab(&self) -> &DocumentTab {
        self.tabs
            .iter()
            .find(|t| t.id == self.active_tab_id)
            .unwrap_or(&self.tabs[0])
    }

    fn active_tab_mut(&mut self) -> &mut DocumentTab {
        let target_id = self.active_tab_id;
        let idx = self
            .tabs
            .iter()
            .position(|t| t.id == target_id)
            .unwrap_or(0);
        &mut self.tabs[idx]
    }

    fn checkpoint_active(&mut self) {
        let tab = self.active_tab_mut();
        tab.history.checkpoint(&tab.doc);
        tab.dirty = true;
    }

    fn recompute_cam_if_present(&mut self) {
        let check_cfg = self.check_cfg;
        let opt_cfg = self.opt_cfg;
        let hourly = self.hourly_rate;
        let mat_cost = self.material_cost_m2;
        let tab = self.active_tab_mut();
        if tab.cam_plan.is_some() {
            tab.cam_plan = Some(build_cam_plan(
                &tab.doc,
                &check_cfg,
                &opt_cfg,
                hourly,
                mat_cost,
            ));
        }
    }

    pub fn snapshot(&self) -> WorkspaceSnapshot {
        let active = self.active_tab();
        let doc = &active.doc;

        let entities = doc
            .entities
            .iter()
            .map(|e| {
                let color_hex = doc
                    .layers
                    .iter()
                    .find(|l| l.id == e.layer_id)
                    .map(|l| l.color_hex.clone())
                    .unwrap_or_else(|| swatch_for_pen(0).hex.to_string());
                let flat = e.path.flatten(0.01);
                let bbox = e.path.bbox(0.01);
                let subpaths = flat
                    .into_iter()
                    .map(|(points, closed)| RenderSubpathDto { points, closed })
                    .collect();
                RenderEntityDto {
                    id: e.id,
                    layer_id: e.layer_id,
                    group_id: e.group_id,
                    name: e.name.clone(),
                    visible: e.visible,
                    locked: e.locked,
                    color_hex,
                    bbox,
                    subpaths,
                    bezier_subpaths: e.path.subpaths.clone(),
                    corner_radii: e.corner_radii,
                    is_construction: e.is_construction,
                }
            })
            .collect();

        let palette = BEEWORKS_DEFAULT_PALETTE
            .iter()
            .map(|sw| PaletteItemDto {
                pen_index: sw.pen_index,
                name: sw.name.to_string(),
                hex: sw.hex.to_string(),
                rgb: [sw.rgb.0, sw.rgb.1, sw.rgb.2],
                default_mode: sw.default_mode,
            })
            .collect();

        let layer_errors = doc
            .validate_layers()
            .into_iter()
            .map(|(layer_id, err)| format!("Camada {layer_id}: {err}"))
            .collect();

        let tabs = self
            .tabs
            .iter()
            .map(|t| TabSummaryDto {
                id: t.id,
                name: t.doc.name.clone(),
                dirty: t.dirty,
            })
            .collect();

        WorkspaceSnapshot {
            tabs,
            active_tab_id: active.id,
            has_clipboard: !self.clipboard.is_empty(),
            doc_name: doc.name.clone(),
            bed_width_mm: doc.bed_width_mm,
            bed_height_mm: doc.bed_height_mm,
            layers: doc.layers.clone(),
            entities,
            palette,
            can_undo: active.history.can_undo(),
            can_redo: active.history.can_redo(),
            layer_errors,
            cam_plan: active.cam_plan.clone(),
            sketch: active.sketch.clone(),
            sketch_report: active.sketch_report.clone(),
        }
    }

    pub fn create_tab(&mut self, req: CreateTabReq) -> WorkspaceSnapshot {
        let id = self.next_tab_id;
        self.next_tab_id += 1;
        let name = req
            .name
            .unwrap_or_else(|| format!("Sem Título-{id}"));
        let bed_w = req.bed_width_mm.unwrap_or(1300.0).max(10.0);
        let bed_h = req.bed_height_mm.unwrap_or(900.0).max(10.0);
        self.tabs.push(DocumentTab {
            id,
            doc: Document::new(name, bed_w, bed_h),
            history: CommandHistory::default(),
            cam_plan: None,
            dirty: false,
            sketch: None,
            sketch_report: None,
        });
        self.active_tab_id = id;
        self.snapshot()
    }

    pub fn switch_tab(&mut self, tab_id: u64) -> Result<WorkspaceSnapshot, String> {
        if !self.tabs.iter().any(|t| t.id == tab_id) {
            return Err(format!("Aba {tab_id} não encontrada"));
        }
        self.active_tab_id = tab_id;
        Ok(self.snapshot())
    }

    pub fn close_tab(&mut self, tab_id: u64) -> Result<WorkspaceSnapshot, String> {
        let Some(pos) = self.tabs.iter().position(|t| t.id == tab_id) else {
            return Err(format!("Aba {tab_id} não encontrada"));
        };
        if self.tabs.len() == 1 {
            let new_id = self.next_tab_id;
            self.next_tab_id += 1;
            self.tabs[0] = DocumentTab {
                id: new_id,
                doc: Document::new(format!("Sem Título-{new_id}"), 1300.0, 900.0),
                history: CommandHistory::default(),
                cam_plan: None,
                dirty: false,
                sketch: None,
                sketch_report: None,
            };
            self.active_tab_id = new_id;
            return Ok(self.snapshot());
        }
        self.tabs.remove(pos);
        if self.active_tab_id == tab_id {
            let fallback_idx = pos.min(self.tabs.len() - 1);
            self.active_tab_id = self.tabs[fallback_idx].id;
        }
        Ok(self.snapshot())
    }

    pub fn new_document(&mut self, name: String, bed_w: f64, bed_h: f64) -> WorkspaceSnapshot {
        self.checkpoint_active();
        let tab = self.active_tab_mut();
        tab.doc = Document::new(name, bed_w, bed_h);
        tab.cam_plan = None;
        self.snapshot()
    }

    pub fn set_bed_size(&mut self, req: SetBedSizeReq) -> Result<WorkspaceSnapshot, String> {
        if !req.width_mm.is_finite()
            || !req.height_mm.is_finite()
            || req.width_mm < 10.0
            || req.height_mm < 10.0
        {
            return Err("Dimensões da mesa devem ser >= 10 mm".to_string());
        }
        self.checkpoint_active();
        let tab = self.active_tab_mut();
        tab.doc.bed_width_mm = req.width_mm;
        tab.doc.bed_height_mm = req.height_mm;
        if let Some(name) = req.name {
            if !name.trim().is_empty() {
                tab.doc.name = name;
            }
        }
        self.recompute_cam_if_present();
        Ok(self.snapshot())
    }

    pub fn add_rectangle(&mut self, req: AddRectReq) -> Result<WorkspaceSnapshot, String> {
        let path = Path2D::rectangle(req.x, req.y, req.width, req.height, req.corner_radius_mm)
            .map_err(|e| e.to_string())?;
        let r = req.corner_radius_mm.max(0.0);
        self.checkpoint_active();
        let tab = self.active_tab_mut();
        let layer_id = tab.doc.ensure_layer_for_pen(req.pen_index);
        let id = tab.doc.add_entity(layer_id, path, req.name);
        tab.doc.set_entity_corner_radii(id, Some([r, r, r, r]));
        self.recompute_cam_if_present();
        Ok(self.snapshot())
    }

    pub fn add_ellipse(&mut self, req: AddEllipseReq) -> Result<WorkspaceSnapshot, String> {
        let path = Path2D::ellipse(req.cx, req.cy, req.rx, req.ry).map_err(|e| e.to_string())?;
        self.checkpoint_active();
        let tab = self.active_tab_mut();
        let layer_id = tab.doc.ensure_layer_for_pen(req.pen_index);
        tab.doc.add_entity(layer_id, path, req.name);
        self.recompute_cam_if_present();
        Ok(self.snapshot())
    }

    pub fn add_polygon(&mut self, req: AddPolygonReq) -> Result<WorkspaceSnapshot, String> {
        let path = Path2D::regular_polygon(req.cx, req.cy, req.radius, req.sides)
            .map_err(|e| e.to_string())?;
        self.checkpoint_active();
        let tab = self.active_tab_mut();
        let layer_id = tab.doc.ensure_layer_for_pen(req.pen_index);
        tab.doc.add_entity(layer_id, path, req.name);
        self.recompute_cam_if_present();
        Ok(self.snapshot())
    }

    pub fn add_line(&mut self, req: AddLineReq) -> Result<WorkspaceSnapshot, String> {
        let path = Path2D::line(Point2::new(req.x1, req.y1), Point2::new(req.x2, req.y2));
        self.checkpoint_active();
        let tab = self.active_tab_mut();
        let layer_id = tab.doc.ensure_layer_for_pen(req.pen_index);
        tab.doc.add_entity(layer_id, path, req.name);
        self.recompute_cam_if_present();
        Ok(self.snapshot())
    }

    pub fn delete_entities(&mut self, ids: &[u64]) -> WorkspaceSnapshot {
        if ids.is_empty() {
            return self.snapshot();
        }
        self.checkpoint_active();
        let tab = self.active_tab_mut();
        for &id in ids {
            tab.doc.remove_entity(id);
        }
        self.recompute_cam_if_present();
        self.snapshot()
    }

    pub fn copy_selection(&mut self, ids: &[u64]) -> Result<WorkspaceSnapshot, String> {
        if ids.is_empty() {
            return Err("Selecione ao menos um objeto para copiar".to_string());
        }
        let copied: Vec<Entity> = {
            let doc = &self.active_tab().doc;
            ids.iter().filter_map(|&id| doc.entity(id).cloned()).collect()
        };
        if copied.is_empty() {
            return Err("Nenhum objeto válido encontrado para copiar".to_string());
        }
        self.clipboard = copied;
        Ok(self.snapshot())
    }

    pub fn paste_clipboard(&mut self, req: PasteReq) -> Result<WorkspaceSnapshot, String> {
        if self.clipboard.is_empty() {
            return Err("Área de transferência vazia".to_string());
        }
        let items = self.clipboard.clone();
        self.checkpoint_active();
        let tab = self.active_tab_mut();
        let xf = Transform2D::translate(req.dx, req.dy);
        for item in items {
            let mut path = item.path.clone();
            path.transform(&xf);
            let layer_id = tab.doc.ensure_layer_for_pen((item.layer_id % 16) as u8);
            tab.doc.add_entity(layer_id, path, item.name);
        }
        self.recompute_cam_if_present();
        Ok(self.snapshot())
    }

    pub fn duplicate_selection(&mut self, req: DuplicateReq) -> Result<WorkspaceSnapshot, String> {
        if req.ids.is_empty() {
            return Err("Selecione ao menos um objeto para duplicar".to_string());
        }
        let originals: Vec<Entity> = {
            let doc = &self.active_tab().doc;
            req.ids
                .iter()
                .filter_map(|&id| doc.entity(id).cloned())
                .collect()
        };
        if originals.is_empty() {
            return Err("Objetos não encontrados para duplicação".to_string());
        }
        self.checkpoint_active();
        let tab = self.active_tab_mut();
        let xf = Transform2D::translate(req.dx, req.dy);
        for item in originals {
            let mut path = item.path;
            path.transform(&xf);
            tab.doc.add_entity(item.layer_id, path, item.name);
        }
        self.recompute_cam_if_present();
        Ok(self.snapshot())
    }

    pub fn group_selection(&mut self, ids: &[u64]) -> Result<WorkspaceSnapshot, String> {
        self.checkpoint_active();
        let tab = self.active_tab_mut();
        group_entities(&mut tab.doc, ids).map_err(|e| e.to_string())?;
        Ok(self.snapshot())
    }

    pub fn ungroup_selection(&mut self, ids: &[u64]) -> WorkspaceSnapshot {
        if ids.is_empty() {
            return self.snapshot();
        }
        self.checkpoint_active();
        let tab = self.active_tab_mut();
        ungroup_entities(&mut tab.doc, ids);
        self.snapshot()
    }

    pub fn combine_selection(&mut self, ids: &[u64]) -> Result<WorkspaceSnapshot, String> {
        self.checkpoint_active();
        let tab = self.active_tab_mut();
        combine_entities(&mut tab.doc, ids).map_err(|e| e.to_string())?;
        self.recompute_cam_if_present();
        Ok(self.snapshot())
    }

    pub fn break_apart_selection(&mut self, id: u64) -> Result<WorkspaceSnapshot, String> {
        self.checkpoint_active();
        let tab = self.active_tab_mut();
        break_apart_entity(&mut tab.doc, id).map_err(|e| e.to_string())?;
        self.recompute_cam_if_present();
        Ok(self.snapshot())
    }

    pub fn transform_selection(&mut self, req: TransformReq) -> Result<WorkspaceSnapshot, String> {
        if req.ids.is_empty() {
            return Err("Nenhuma entidade selecionada".to_string());
        }
        let default_pivot = self
            .active_tab()
            .doc
            .selection_bbox(&req.ids)
            .map(|b| b.center())
            .unwrap_or_default();
        let pivot = Point2::new(
            req.pivot_x.unwrap_or(default_pivot.x),
            req.pivot_y.unwrap_or(default_pivot.y),
        );

        let mut xform = Transform2D::identity();
        let sx = req.scale_x.unwrap_or(1.0);
        let sy = req.scale_y.unwrap_or(1.0);
        if (sx - 1.0).abs() > 1e-9 || (sy - 1.0).abs() > 1e-9 {
            xform = xform.then(Transform2D::scale_around(sx, sy, pivot));
        }
        let skx = req.skew_x_deg.unwrap_or(0.0);
        let sky = req.skew_y_deg.unwrap_or(0.0);
        if skx.abs() > 1e-6 || sky.abs() > 1e-6 {
            xform = xform.then(Transform2D::skew_around(
                skx.to_radians(),
                sky.to_radians(),
                pivot,
            ));
        }
        if let Some(deg) = req.rotate_deg {
            if deg.abs() > 1e-6 {
                xform = xform.then(Transform2D::rotate_deg_around(deg, pivot));
            }
        }
        if req.dx.abs() > 1e-9 || req.dy.abs() > 1e-9 {
            xform = xform.then(Transform2D::translate(req.dx, req.dy));
        }

        self.checkpoint_active();
        let tab = self.active_tab_mut();
        transform_entities(&mut tab.doc, &req.ids, &xform).map_err(|e| e.to_string())?;
        self.recompute_cam_if_present();
        Ok(self.snapshot())
    }

    pub fn set_selection_bounds(&mut self, req: SetBoundsReq) -> Result<WorkspaceSnapshot, String> {
        if req.ids.is_empty() {
            return Err("Nenhuma entidade selecionada".to_string());
        }
        let bb = self
            .active_tab()
            .doc
            .selection_bbox(&req.ids)
            .ok_or_else(|| "Seleção sem geometria válida".to_string())?;

        let cur_w = bb.width().max(1e-4);
        let cur_h = bb.height().max(1e-4);
        let (sx, sy) = match (req.width_mm, req.height_mm) {
            (Some(w), Some(h)) => {
                if w <= 0.1 || h <= 0.1 {
                    return Err("Largura e altura devem ser > 0.1 mm".to_string());
                }
                (w / cur_w, h / cur_h)
            }
            (Some(w), None) => {
                if w <= 0.1 {
                    return Err("Largura deve ser > 0.1 mm".to_string());
                }
                let s = w / cur_w;
                (s, if req.keep_aspect { s } else { 1.0 })
            }
            (None, Some(h)) => {
                if h <= 0.1 {
                    return Err("Altura deve ser > 0.1 mm".to_string());
                }
                let s = h / cur_h;
                (if req.keep_aspect { s } else { 1.0 }, s)
            }
            (None, None) => (1.0, 1.0),
        };

        let anchor = anchor_point(bb, req.anchor);
        let target_x = req.x_mm.unwrap_or(anchor.x);
        let target_y = req.y_mm.unwrap_or(anchor.y);
        let dx = target_x - anchor.x;
        let dy = target_y - anchor.y;

        let xform = Transform2D::scale_around(sx, sy, anchor).then(Transform2D::translate(dx, dy));
        self.checkpoint_active();
        let tab = self.active_tab_mut();
        transform_entities(&mut tab.doc, &req.ids, &xform).map_err(|e| e.to_string())?;
        self.recompute_cam_if_present();
        Ok(self.snapshot())
    }

    pub fn mirror_selection(&mut self, req: MirrorReq) -> Result<WorkspaceSnapshot, String> {
        if req.ids.is_empty() {
            return Err("Nenhuma entidade selecionada".to_string());
        }
        let bb = self
            .active_tab()
            .doc
            .selection_bbox(&req.ids)
            .ok_or_else(|| "Seleção sem geometria válida".to_string())?;
        let pivot = bb.center();
        let xf = if req.horizontal {
            Transform2D::mirror_h_around(pivot)
        } else {
            Transform2D::mirror_v_around(pivot)
        };
        self.checkpoint_active();
        let tab = self.active_tab_mut();
        transform_entities(&mut tab.doc, &req.ids, &xf).map_err(|e| e.to_string())?;
        self.recompute_cam_if_present();
        Ok(self.snapshot())
    }

    pub fn apply_corner_radius(&mut self, req: CornerRadiusReq) -> Result<WorkspaceSnapshot, String> {
        if req.ids.is_empty() {
            return Err("Selecione um ou mais objetos para arredondar".to_string());
        }
        if !req.radius_mm.is_finite() || req.radius_mm < 0.0 {
            return Err("Raio de canto deve ser >= 0 mm".to_string());
        }
        let mut updates: Vec<(u64, Path2D, Option<[f64; 4]>)> = Vec::new();
        {
            let doc = &self.active_tab().doc;
            for &id in &req.ids {
                let Some(ent) = doc.entity(id) else {
                    continue;
                };
                if ent.corner_radii.is_some() {
                    let Some(bb) = ent.path.bbox(0.01) else {
                        continue;
                    };
                    let max_r = (bb.width().min(bb.height()) * 0.5 - 1e-4).max(0.0);
                    let r = req.radius_mm.min(max_r);
                    let rounded = Path2D::rectangle(bb.min_x, bb.min_y, bb.width(), bb.height(), r)
                        .map_err(|e| e.to_string())?;
                    updates.push((id, rounded, Some([r, r, r, r])));
                } else {
                    let rounded = fillet_path_corners(&ent.path, req.radius_mm, None);
                    updates.push((id, rounded, None));
                }
            }
        }
        if updates.is_empty() {
            return Err("Nenhuma entidade válida selecionada".to_string());
        }
        self.checkpoint_active();
        let tab = self.active_tab_mut();
        for (id, path, radii) in updates {
            if let Some(ent) = tab.doc.entity_mut(id) {
                ent.path = path;
                ent.corner_radii = radii;
            }
        }
        self.recompute_cam_if_present();
        Ok(self.snapshot())
    }

    pub fn align_selection(&mut self, req: AlignReq) -> Result<WorkspaceSnapshot, String> {
        if req.ids.is_empty() {
            return Err("Nenhuma entidade selecionada".to_string());
        }
        self.checkpoint_active();
        let tab = self.active_tab_mut();
        align_entities(&mut tab.doc, &req.ids, req.op.into()).map_err(|e| e.to_string())?;
        self.recompute_cam_if_present();
        Ok(self.snapshot())
    }

    pub fn boolean_selection(&mut self, req: BooleanReq) -> Result<WorkspaceSnapshot, String> {
        let (target, tool) = {
            let doc = &self.active_tab().doc;
            let target = doc
                .entity(req.target_id)
                .ok_or_else(|| "Entidade alvo não encontrada".to_string())?
                .clone();
            let tool = doc
                .entity(req.tool_id)
                .ok_or_else(|| "Entidade ferramenta não encontrada".to_string())?
                .clone();
            (target, tool)
        };

        let result_path = boolean_paths(&target.path, &tool.path, req.op.into(), 0.05)
            .map_err(|e| e.to_string())?;

        self.checkpoint_active();
        let tab = self.active_tab_mut();
        tab.doc.remove_entity(req.target_id);
        tab.doc.remove_entity(req.tool_id);
        tab.doc
            .add_entity(target.layer_id, result_path, target.name);
        self.recompute_cam_if_present();
        Ok(self.snapshot())
    }

    pub fn offset_selection(&mut self, req: OffsetReq) -> Result<WorkspaceSnapshot, String> {
        if req.ids.is_empty() {
            return Err("Nenhuma entidade selecionada".to_string());
        }
        let mut updates: Vec<(u64, Path2D)> = Vec::with_capacity(req.ids.len());
        {
            let doc = &self.active_tab().doc;
            for &id in &req.ids {
                let ent = doc
                    .entity(id)
                    .ok_or_else(|| format!("Entidade {id} não encontrada"))?;
                let new_path =
                    offset_path(&ent.path, req.delta_mm, 0.05).map_err(|e| e.to_string())?;
                updates.push((id, new_path));
            }
        }

        self.checkpoint_active();
        let tab = self.active_tab_mut();
        for (id, new_path) in updates {
            if let Some(ent) = tab.doc.entity_mut(id) {
                ent.path = new_path;
            }
        }
        self.recompute_cam_if_present();
        Ok(self.snapshot())
    }

    pub fn assign_layer(&mut self, req: AssignLayerReq) -> WorkspaceSnapshot {
        if req.ids.is_empty() {
            return self.snapshot();
        }
        self.checkpoint_active();
        let tab = self.active_tab_mut();
        let layer_id = tab.doc.ensure_layer_for_pen(req.pen_index);
        for &id in &req.ids {
            if let Some(ent) = tab.doc.entity_mut(id) {
                ent.layer_id = layer_id;
            }
        }
        self.recompute_cam_if_present();
        self.snapshot()
    }

    pub fn update_layer_params(&mut self, req: UpdateLayerReq) -> Result<WorkspaceSnapshot, String> {
        {
            let doc = &self.active_tab().doc;
            let has_open = doc
                .entities
                .iter()
                .filter(|e| e.layer_id == req.layer_id && e.visible)
                .any(|e| !e.path.is_all_closed());

            if req.params.is_output {
                req.params.validate(has_open).map_err(|e| e.to_string())?;
            } else {
                req.params.validate(false).map_err(|e| e.to_string())?;
            }

            if !doc.layers.iter().any(|l| l.id == req.layer_id) {
                return Err(format!("Camada {} não encontrada", req.layer_id));
            }
        }

        self.checkpoint_active();
        let tab = self.active_tab_mut();
        if let Some(l) = tab.doc.layers.iter_mut().find(|l| l.id == req.layer_id) {
            l.params = req.params;
        }
        self.recompute_cam_if_present();
        Ok(self.snapshot())
    }

    pub fn move_layer_order(&mut self, req: MoveLayerReq) -> Result<WorkspaceSnapshot, String> {
        let idx = self
            .active_tab()
            .doc
            .layers
            .iter()
            .position(|l| l.id == req.layer_id)
            .ok_or_else(|| format!("Camada {} não encontrada", req.layer_id))?;
        let new_idx = (idx as isize + req.delta as isize)
            .clamp(0, (self.active_tab().doc.layers.len() - 1) as isize) as usize;
        if new_idx != idx {
            self.checkpoint_active();
            let tab = self.active_tab_mut();
            let layer = tab.doc.layers.remove(idx);
            tab.doc.layers.insert(new_idx, layer);
            self.recompute_cam_if_present();
        }
        Ok(self.snapshot())
    }

    pub fn toggle_layer_output(
        &mut self,
        req: ToggleLayerOutputReq,
    ) -> Result<WorkspaceSnapshot, String> {
        let mut params = self
            .active_tab()
            .doc
            .layers
            .iter()
            .find(|l| l.id == req.layer_id)
            .ok_or_else(|| format!("Camada {} não encontrada", req.layer_id))?
            .params
            .clone();
        params.is_output = req.is_output;
        self.update_layer_params(UpdateLayerReq {
            layer_id: req.layer_id,
            params,
        })
    }

    pub fn set_entity_flags(&mut self, req: EntityFlagsReq) -> Result<WorkspaceSnapshot, String> {
        if self.active_tab().doc.entity(req.id).is_none() {
            return Err(format!("Entidade {} não encontrada", req.id));
        }
        self.checkpoint_active();
        let tab = self.active_tab_mut();
        if let Some(ent) = tab.doc.entity_mut(req.id) {
            if let Some(v) = req.visible {
                ent.visible = v;
            }
            if let Some(l) = req.locked {
                ent.locked = l;
            }
            if let Some(n) = req.name {
                ent.name = if n.trim().is_empty() { None } else { Some(n) };
            }
        }
        self.recompute_cam_if_present();
        Ok(self.snapshot())
    }

    pub fn undo(&mut self) -> WorkspaceSnapshot {
        let changed = {
            let tab = self.active_tab_mut();
            let did = tab.history.undo(&mut tab.doc);
            if did {
                tab.dirty = true;
            }
            did
        };
        if changed {
            self.recompute_cam_if_present();
        }
        self.snapshot()
    }

    pub fn redo(&mut self) -> WorkspaceSnapshot {
        let changed = {
            let tab = self.active_tab_mut();
            let did = tab.history.redo(&mut tab.doc);
            if did {
                tab.dirty = true;
            }
            did
        };
        if changed {
            self.recompute_cam_if_present();
        }
        self.snapshot()
    }

    pub fn import_bytes_doc(&mut self, req: ImportBytesReq) -> Result<WorkspaceSnapshot, String> {
        let raw = BASE64_STANDARD
            .decode(req.content_base64.trim())
            .map_err(|e| format!("Base64 inválido: {e}"))?;
        let path = Path::new(&req.filename);
        let format = FileFormat::from_path(path).map_err(|e| e.to_string())?;
        let opts = ImportOptions {
            center_on_bed: req.center_on_bed,
            merge_connected_tolerance_mm: req.merge_tol_mm,
            dedup_tolerance_mm: req.dedup_tol_mm,
            dxf_unit: DxfUnitMode::Auto,
            ..Default::default()
        };
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Importado");
        let imported = import_bytes(format, &raw, stem, &opts).map_err(|e| e.to_string())?;
        self.checkpoint_active();
        let tab = self.active_tab_mut();
        tab.doc = imported.document;
        tab.cam_plan = None;
        Ok(self.snapshot())
    }

    pub fn import_file_doc(&mut self, req: ImportPathReq) -> Result<WorkspaceSnapshot, String> {
        let opts = ImportOptions {
            center_on_bed: req.center_on_bed,
            merge_connected_tolerance_mm: req.merge_tol_mm,
            dedup_tolerance_mm: req.dedup_tol_mm,
            dxf_unit: DxfUnitMode::Auto,
            ..Default::default()
        };
        let imported = import_file(Path::new(&req.path), &opts).map_err(|e| e.to_string())?;
        self.checkpoint_active();
        let tab = self.active_tab_mut();
        tab.doc = imported.document;
        tab.cam_plan = None;
        Ok(self.snapshot())
    }

    pub fn export_svg_string(&self) -> Result<String, String> {
        Ok(export_svg(&self.active_tab().doc, &ExportOptions::default()))
    }

    pub fn export_document(&mut self, req: ExportDocReq) -> Result<ExportedFileDto, String> {
        let fmt = req.format.trim().to_ascii_lowercase();
        let doc = &self.active_tab().doc;
        let opts = ExportOptions {
            only_output_layers: req.only_output_layers,
        };
        let safe_name = doc
            .name
            .chars()
            .map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
            .collect::<String>();
        let stem = if safe_name.is_empty() {
            "projeto_beeworks".to_string()
        } else {
            safe_name
        };

        let (bytes, ext, mime): (Vec<u8>, &str, &str) = match fmt.as_str() {
            "svg" => (
                export_svg(doc, &opts).into_bytes(),
                "svg",
                "image/svg+xml",
            ),
            "dxf" => (
                export_dxf(doc, &opts).into_bytes(),
                "dxf",
                "application/dxf",
            ),
            "plt" | "hpgl" => (
                export_plt(doc, &opts).into_bytes(),
                "plt",
                "application/vnd.hp-hpgl",
            ),
            "pdf" => (
                export_pdf(doc, &opts).map_err(|e| e.to_string())?,
                "pdf",
                "application/pdf",
            ),
            "rd" => {
                let plan = build_cam_plan(
                    doc,
                    &self.check_cfg,
                    &self.opt_cfg,
                    self.hourly_rate,
                    self.material_cost_m2,
                );
                if plan.blocking_error_count > 0 {
                    return Err(format!(
                        "{} erros bloqueantes impedem gerar .rd",
                        plan.blocking_error_count
                    ));
                }
                let compiled = compile_to_phsoft(
                    &plan.toolpath,
                    &doc.layers,
                    WireProfile::PhSoft34,
                    FramingMode::RawStream,
                )
                .map_err(|e| e.to_string())?;
                (compiled.raw_bytes, "rd", "application/octet-stream")
            }
            other => return Err(format!("Formato de exportação não suportado: {other}")),
        };

        Ok(ExportedFileDto {
            filename: format!("{stem}.{ext}"),
            mime: mime.to_string(),
            byte_len: bytes.len(),
            content_base64: BASE64_STANDARD.encode(&bytes),
        })
    }

    pub fn run_cam_plan(&mut self, req: CamRunReq) -> WorkspaceSnapshot {
        self.opt_cfg = OptimizeConfig {
            inside_first: req.inside_first,
            algorithm: req.algorithm,
            auto_start_point: req.auto_start_point,
            lead_kind: req.lead_kind,
            lead_in_mm: req.lead_in_mm,
            lead_out_mm: req.lead_out_mm,
            kerf_mm: req.kerf_mm,
            ..self.opt_cfg
        };
        self.hourly_rate = req.hourly_rate;
        self.material_cost_m2 = req.material_cost_m2;
        let check_cfg = self.check_cfg;
        let opt_cfg = self.opt_cfg;
        let hourly = self.hourly_rate;
        let mat = self.material_cost_m2;
        let tab = self.active_tab_mut();
        tab.cam_plan = Some(build_cam_plan(&tab.doc, &check_cfg, &opt_cfg, hourly, mat));
        self.snapshot()
    }

    pub fn auto_fix_geometry(&mut self) -> Result<(usize, WorkspaceSnapshot), String> {
        self.checkpoint_active();
        let check_cfg = self.check_cfg;
        let opt_cfg = self.opt_cfg;
        let hourly = self.hourly_rate;
        let mat = self.material_cost_m2;
        let removed = {
            let tab = self.active_tab_mut();
            let count = auto_fix_minimal_entities(&mut tab.doc, &check_cfg);
            tab.cam_plan = Some(build_cam_plan(&tab.doc, &check_cfg, &opt_cfg, hourly, mat));
            count
        };
        Ok((removed, self.snapshot()))
    }

    pub fn compile_current_job(&mut self) -> Result<CompiledSummaryDto, String> {
        let check_cfg = self.check_cfg;
        let opt_cfg = self.opt_cfg;
        let hourly = self.hourly_rate;
        let mat = self.material_cost_m2;
        let tab = self.active_tab_mut();
        let plan = if let Some(existing) = &tab.cam_plan {
            existing.clone()
        } else {
            let built = build_cam_plan(&tab.doc, &check_cfg, &opt_cfg, hourly, mat);
            tab.cam_plan = Some(built.clone());
            built
        };

        if plan.blocking_error_count > 0 {
            return Err(format!(
                "Existem {} erros bloqueantes de geometria/camada antes da compilação",
                plan.blocking_error_count
            ));
        }

        let compiled = compile_to_phsoft(
            &plan.toolpath,
            &tab.doc.layers,
            WireProfile::PhSoft34,
            FramingMode::Checksum16Header,
        )
        .map_err(|e| e.to_string())?;

        let max_packet_len = compiled.packets.iter().map(|p| p.len()).max().unwrap_or(0);
        let preview_bytes = compiled
            .packets
            .first()
            .map(|p| &p[..p.len().min(16)])
            .unwrap_or(&[]);
        let header_preview_hex = preview_bytes
            .iter()
            .map(|b| format!("{b:02X}"))
            .collect::<Vec<_>>()
            .join(" ");

        Ok(CompiledSummaryDto {
            profile: compiled.profile,
            raw_bytes_len: compiled.raw_bytes.len(),
            packet_count: compiled.packets.len(),
            max_packet_len,
            estimated_total_time_s: compiled.stats.estimated_total_time_s,
            header_preview_hex,
            work_bbox: compiled.work_bbox,
        })
    }

    pub fn scan_serial_ports() -> Result<Vec<SerialPortDto>, String> {
        let ports = list_all_serial_ports().map_err(|e| e.to_string())?;
        Ok(ports
            .into_iter()
            .map(|p| SerialPortDto {
                port_name: p.port_name,
                vid: p.vid,
                pid: p.pid,
                is_ftdi: p.is_ftdi,
                product: p.product,
                serial_number: p.serial_number,
            })
            .collect())
    }

    /// Strictly read-only USB/UDP controller probe & telemetry snapshot.
    pub fn probe_hardware(req: &HardwareProbeReq) -> Result<HardwareProbeDto, String> {
        let timeout = Duration::from_millis(req.timeout_ms.max(150));
        if req.mode.eq_ignore_ascii_case("udp") {
            let ip_str = req
                .udp_ip
                .as_deref()
                .ok_or_else(|| "Informe o IP da controladora para modo UDP".to_string())?;
            let device_ip: Ipv4Addr = ip_str
                .trim()
                .parse()
                .map_err(|e| format!("IP UDP inválido '{ip_str}': {e}"))?;
            let local_ip = Ipv4Addr::new(0, 0, 0, 0);
            let cfg = UdpConfig::new(
                device_ip,
                DEFAULT_DEVICE_UDP_PORT,
                local_ip,
                DEFAULT_LOCAL_UDP_PORT,
                timeout,
                1,
            )
            .map_err(|e| e.to_string())?;
            let mut session = LaserSession::new(UdpNetworkTransport::new(cfg), WireProfile::PhSoft34);
            session.connect().map_err(|e| e.to_string())?;
            let id = session.read_card_identity();
            let tel = session.read_live_telemetry();
            let label = session.endpoint_label();
            let _ = session.disconnect();

            return Ok(HardwareProbeDto {
                endpoint_label: label,
                machine_key: id.machine_key,
                board_tag: id.board_tag,
                secondary_code: id.secondary_code,
                head_x_mm: tel.head_x_mm,
                head_y_mm: tel.head_y_mm,
                origin_x_mm: tel.origin_x_mm,
                origin_y_mm: tel.origin_y_mm,
                work_area_x_mm: tel.work_area_x_mm,
                work_area_y_mm: tel.work_area_y_mm,
                status_flags_hex: tel.status_flags.map(|v| format!("0x{v:08X}")),
            });
        }

        let port = if let Some(explicit) = &req.usb_port {
            explicit.clone()
        } else {
            let ftdi = discover_ftdi_ports().map_err(|e| e.to_string())?;
            ftdi.into_iter()
                .next()
                .map(|d| d.port_name)
                .ok_or_else(|| {
                    "Nenhuma porta FTDI (VID_0403) detectada. Conecte a máquina via USB ou use o modo UDP."
                        .to_string()
                })?
        };
        let mut cfg = SerialConfig::lasersoft_default(port);
        cfg.timeout = timeout;
        let mut session = LaserSession::new(FtdiSerialTransport::new(cfg), WireProfile::PhSoft34);
        session.connect().map_err(|e| e.to_string())?;
        let id = session.read_card_identity();
        let tel = session.read_live_telemetry();
        let label = session.endpoint_label();
        let _ = session.disconnect();

        Ok(HardwareProbeDto {
            endpoint_label: label,
            machine_key: id.machine_key,
            board_tag: id.board_tag,
            secondary_code: id.secondary_code,
            head_x_mm: tel.head_x_mm,
            head_y_mm: tel.head_y_mm,
            origin_x_mm: tel.origin_x_mm,
            origin_y_mm: tel.origin_y_mm,
            work_area_x_mm: tel.work_area_x_mm,
            work_area_y_mm: tel.work_area_y_mm,
            status_flags_hex: tel.status_flags.map(|v| format!("0x{v:08X}")),
        })
    }

    pub fn calc_pulse(req: &CalPulseReq) -> Result<PulseCalibrationDto, String> {
        let new_um = calc_pulse_unit_um(req.current_um, req.expected_mm, req.measured_mm)
            .map_err(|e| e.to_string())?;
        let error_pct = ((req.measured_mm - req.expected_mm) / req.expected_mm) * 100.0;
        Ok(PulseCalibrationDto { new_um, error_pct })
    }

    pub fn calc_rotary(req: &CalRotaryReq) -> Result<RotaryCalibrationDto, String> {
        let pulses_per_round =
            calc_rotary_pulses_per_round(req.microsteps, req.driven_teeth, req.motor_teeth)
                .map_err(|e| e.to_string())?;
        let rotary_pulse_unit_um = match req.diameter_mm {
            Some(diam) => Some(
                calc_rotary_pulse_unit_um(pulses_per_round, diam).map_err(|e| e.to_string())?,
            ),
            None => None,
        };
        Ok(RotaryCalibrationDto {
            pulses_per_round,
            rotary_pulse_unit_um,
        })
    }

    pub fn get_entity_nodes(&self, entity_id: u64) -> Result<EntityNodesDto, String> {
        let ent = self
            .active_tab()
            .doc
            .entity(entity_id)
            .ok_or_else(|| format!("Entidade {entity_id} não encontrada"))?;
        Ok(EntityNodesDto {
            entity_id: ent.id,
            subpaths: ent.path.subpaths.clone(),
            corner_radii: ent.corner_radii,
        })
    }

    pub fn commit_node_edit(&mut self, req: CommitNodeEditReq) -> Result<WorkspaceSnapshot, String> {
        let mut path = self
            .active_tab()
            .doc
            .entity(req.entity_id)
            .ok_or_else(|| format!("Entidade {} não encontrada", req.entity_id))?
            .path
            .clone();

        match req.edit {
            NodeEditOp::MoveNode {
                subpath_idx,
                node_idx,
                dx,
                dy,
            } => move_node(&mut path, subpath_idx, node_idx, dx, dy),
            NodeEditOp::MoveHandle {
                subpath_idx,
                node_idx,
                is_out,
                new_pos,
            } => move_node_handle(&mut path, subpath_idx, node_idx, is_out, new_pos),
            NodeEditOp::SetNodeType {
                subpath_idx,
                node_idx,
                node_type,
            } => set_node_type(&mut path, subpath_idx, node_idx, node_type),
            NodeEditOp::InsertNode {
                subpath_idx,
                seg_idx,
                t,
            } => insert_node_de_casteljau(&mut path, subpath_idx, seg_idx, t).map(|_| ()),
            NodeEditOp::DeleteNode {
                subpath_idx,
                node_idx,
            } => delete_node(&mut path, subpath_idx, node_idx),
            NodeEditOp::SegmentToLine {
                subpath_idx,
                seg_idx,
            } => segment_to_line(&mut path, subpath_idx, seg_idx),
            NodeEditOp::SegmentToCurve {
                subpath_idx,
                seg_idx,
            } => segment_to_curve(&mut path, subpath_idx, seg_idx),
            NodeEditOp::SetSegmentHandles {
                subpath_idx,
                seg_idx,
                handle_out,
                handle_in,
            } => set_segment_handles(&mut path, subpath_idx, seg_idx, handle_out, handle_in),
        }
        .map_err(|e| e.to_string())?;

        self.checkpoint_active();
        if let Some(ent) = self.active_tab_mut().doc.entity_mut(req.entity_id) {
            ent.path = path;
            ent.corner_radii = None;
        }
        self.recompute_cam_if_present();
        Ok(self.snapshot())
    }

    pub fn node_topology_op(&mut self, req: NodeTopologyReq) -> Result<WorkspaceSnapshot, String> {
        let mut path = self
            .active_tab()
            .doc
            .entity(req.entity_id)
            .ok_or_else(|| format!("Entidade {} não encontrada", req.entity_id))?
            .path
            .clone();

        match req.op {
            NodeTopologyOp::Close => close_subpath(&mut path, req.subpath_idx),
            NodeTopologyOp::JoinEnds => join_end_nodes(&mut path, req.subpath_idx, 1.5),
            NodeTopologyOp::BreakAtNode => {
                break_subpath_at_node(&mut path, req.subpath_idx, req.node_idx)
            }
            NodeTopologyOp::Reverse => reverse_subpath(&mut path, req.subpath_idx),
            NodeTopologyOp::SetStartNode => {
                set_start_node(&mut path, req.subpath_idx, req.node_idx)
            }
        }
        .map_err(|e| e.to_string())?;

        self.checkpoint_active();
        if let Some(ent) = self.active_tab_mut().doc.entity_mut(req.entity_id) {
            ent.path = path;
            ent.corner_radii = None;
        }
        self.recompute_cam_if_present();
        Ok(self.snapshot())
    }

    pub fn add_bezier_path(&mut self, req: AddBezierPathReq) -> Result<WorkspaceSnapshot, String> {
        if req.subpaths.is_empty() || req.subpaths[0].nodes.len() < 2 {
            return Err("Curva Bézier requer ao menos 2 nós".to_string());
        }
        self.checkpoint_active();
        let tab = self.active_tab_mut();
        let layer_id = tab.doc.ensure_layer_for_pen(req.pen_index);
        tab.doc.add_entity(
            layer_id,
            Path2D {
                subpaths: req.subpaths,
            },
            req.name.or_else(|| Some("Curva Bézier".to_string())),
        );
        self.recompute_cam_if_present();
        Ok(self.snapshot())
    }

    pub fn add_freehand_path(&mut self, req: AddFreehandReq) -> Result<WorkspaceSnapshot, String> {
        let simplified = simplify_polyline_rdp(&req.points, req.simplify_tol_mm.max(0.05));
        let path = Path2D::polyline(&simplified, req.closed).map_err(|e| e.to_string())?;
        self.checkpoint_active();
        let tab = self.active_tab_mut();
        let layer_id = tab.doc.ensure_layer_for_pen(req.pen_index);
        tab.doc
            .add_entity(layer_id, path, Some("Traço Livre".to_string()));
        self.recompute_cam_if_present();
        Ok(self.snapshot())
    }

    pub fn add_star_polygon(&mut self, req: AddStarPolygonReq) -> Result<WorkspaceSnapshot, String> {
        let path = create_star_or_polygon(
            req.cx,
            req.cy,
            req.outer_r,
            req.inner_ratio,
            req.sides,
            req.is_star,
        )
        .map_err(|e| e.to_string())?;
        self.checkpoint_active();
        let tab = self.active_tab_mut();
        let layer_id = tab.doc.ensure_layer_for_pen(req.pen_index);
        let label = req.name.unwrap_or_else(|| {
            if req.is_star {
                "Estrela".to_string()
            } else {
                "Polígono".to_string()
            }
        });
        tab.doc.add_entity(layer_id, path, Some(label));
        self.recompute_cam_if_present();
        Ok(self.snapshot())
    }

    pub fn add_ellipse_mode(&mut self, req: AddEllipseModeReq) -> Result<WorkspaceSnapshot, String> {
        let path = create_ellipse_mode(
            req.cx,
            req.cy,
            req.rx,
            req.ry,
            req.start_deg,
            req.end_deg,
            req.mode,
        )
        .map_err(|e| e.to_string())?;
        self.checkpoint_active();
        let tab = self.active_tab_mut();
        let layer_id = tab.doc.ensure_layer_for_pen(req.pen_index);
        tab.doc.add_entity(layer_id, path, Some("Elipse/Arco".to_string()));
        self.recompute_cam_if_present();
        Ok(self.snapshot())
    }

    pub fn add_vector_text(&mut self, req: AddVectorTextReq) -> Result<WorkspaceSnapshot, String> {
        let path = vectorize_text(
            &req.text,
            &req.font_family,
            req.height_mm,
            Point2::new(req.x, req.y),
            req.tracking_pct,
        )
        .map_err(|e| e.to_string())?;
        self.checkpoint_active();
        let tab = self.active_tab_mut();
        let layer_id = tab.doc.ensure_layer_for_pen(req.pen_index);
        tab.doc
            .add_entity(layer_id, path, Some(format!("Texto: {}", req.text)));
        self.recompute_cam_if_present();
        Ok(self.snapshot())
    }

    pub fn apply_corner_radii_4(
        &mut self,
        req: CornerRadii4Req,
    ) -> Result<WorkspaceSnapshot, String> {
        if req.ids.is_empty() {
            return Err("Selecione um ou mais objetos".to_string());
        }
        let mut updates: Vec<(u64, Path2D, [f64; 4])> = Vec::new();
        {
            let doc = &self.active_tab().doc;
            for &id in &req.ids {
                let Some(ent) = doc.entity(id) else {
                    continue;
                };
                let Some(bb) = ent.path.bbox(0.05) else {
                    continue;
                };
                let max_r = (bb.width().min(bb.height()) * 0.5 - 1e-4).max(0.0);
                let clamped = [
                    req.radii[0].clamp(0.0, max_r),
                    req.radii[1].clamp(0.0, max_r),
                    req.radii[2].clamp(0.0, max_r),
                    req.radii[3].clamp(0.0, max_r),
                ];
                let path =
                    rectangle_with_4_radii(bb.min_x, bb.min_y, bb.width(), bb.height(), clamped)
                        .map_err(|e| e.to_string())?;
                updates.push((id, path, clamped));
            }
        }
        if updates.is_empty() {
            return Err("Nenhuma geometria válida selecionada".to_string());
        }
        self.checkpoint_active();
        let tab = self.active_tab_mut();
        for (id, path, clamped) in updates {
            if let Some(ent) = tab.doc.entity_mut(id) {
                ent.path = path;
                ent.corner_radii = Some(clamped);
            }
        }
        self.recompute_cam_if_present();
        Ok(self.snapshot())
    }

    pub fn convert_to_curves(&mut self, ids: &[u64]) -> WorkspaceSnapshot {
        if ids.is_empty() {
            return self.snapshot();
        }
        self.checkpoint_active();
        let tab = self.active_tab_mut();
        for &id in ids {
            if let Some(ent) = tab.doc.entity_mut(id) {
                ent.corner_radii = None;
                if let Some(name) = &ent.name {
                    if !name.ends_with(" (Curva)") {
                        ent.name = Some(format!("{name} (Curva)"));
                    }
                }
            }
        }
        self.snapshot()
    }

    pub fn move_nodes_batch(&mut self, req: MoveNodesBatchReq) -> Result<WorkspaceSnapshot, String> {
        if req.nodes.is_empty() {
            return Ok(self.snapshot());
        }
        self.checkpoint_active();
        let tab = self.active_tab_mut();
        let ent = tab
            .doc
            .entity_mut(req.entity_id)
            .ok_or_else(|| "Entidade não encontrada".to_string())?;
        move_nodes_batch(&mut ent.path, &req.nodes, req.dx, req.dy).map_err(|e| e.to_string())?;
        ent.corner_radii = None;
        self.recompute_cam_if_present();
        Ok(self.snapshot())
    }

    pub fn fillet_entity_corners(
        &mut self,
        req: FilletCornersReq,
    ) -> Result<WorkspaceSnapshot, String> {
        if !req.radius_mm.is_finite() || req.radius_mm < 0.0 {
            return Err("Raio de canto deve ser >= 0 mm".to_string());
        }
        self.checkpoint_active();
        {
            let tab = self.active_tab_mut();
            let ent = tab
                .doc
                .entity_mut(req.entity_id)
                .ok_or_else(|| "Entidade não encontrada".to_string())?;
            let filter_slice = req.nodes.as_deref();
            ent.path = fillet_path_corners(&ent.path, req.radius_mm, filter_slice);
            ent.corner_radii = None;
        }
        self.recompute_cam_if_present();
        Ok(self.snapshot())
    }

    pub fn toggle_construction(&mut self, ids: &[u64]) -> WorkspaceSnapshot {
        if ids.is_empty() {
            return self.snapshot();
        }
        self.checkpoint_active();
        let tab = self.active_tab_mut();
        for &id in ids {
            if let Some(ent) = tab.doc.entity_mut(id) {
                ent.is_construction = !ent.is_construction;
            }
        }
        self.recompute_cam_if_present();
        self.snapshot()
    }

    fn sync_active_sketch_internal(&mut self) {
        let tab = self.active_tab_mut();
        let Some(sk) = &mut tab.sketch else {
            tab.sketch_report = None;
            return;
        };
        let report = solve_sketch(sk);
        let paths = sk.to_document_paths();
        tab.sketch_report = Some(report);

        // Replace previously synchronized sketch entities in document.
        tab.doc.entities.retain(|e| {
            !e.name
                .as_deref()
                .is_some_and(|n| n.starts_with("Esboço ") || n.starts_with("Construção "))
        });
        let layer0 = tab.doc.ensure_layer_for_pen(0);
        for (path, is_constr, label) in paths {
            let eid = tab.doc.add_entity(layer0, path, Some(label));
            if let Some(e) = tab.doc.entity_mut(eid) {
                e.is_construction = is_constr;
            }
        }
    }

    pub fn create_or_open_sketch(&mut self, preset_plate: bool) -> WorkspaceSnapshot {
        self.checkpoint_active();
        {
            let tab = self.active_tab_mut();
            if tab.sketch.is_none() || preset_plate {
                let cx = tab.doc.bed_width_mm * 0.5;
                let cy = tab.doc.bed_height_mm * 0.5;
                tab.sketch = Some(if preset_plate {
                    ParametricSketch::sample_parametric_plate(cx, cy)
                } else {
                    ParametricSketch::new(1, "Esboço 01")
                });
            }
        }
        self.sync_active_sketch_internal();
        self.recompute_cam_if_present();
        self.snapshot()
    }

    pub fn close_sketch(&mut self) -> WorkspaceSnapshot {
        self.checkpoint_active();
        let tab = self.active_tab_mut();
        tab.sketch = None;
        tab.sketch_report = None;
        self.snapshot()
    }

    pub fn add_sketch_line(&mut self, req: SketchLineReq) -> WorkspaceSnapshot {
        self.checkpoint_active();
        {
            let tab = self.active_tab_mut();
            if tab.sketch.is_none() {
                tab.sketch = Some(ParametricSketch::new(1, "Esboço 01"));
            }
            if let Some(sk) = &mut tab.sketch {
                let find_or_add = |sk: &mut ParametricSketch, x: f64, y: f64| -> u64 {
                    if let Some(existing) = sk
                        .points
                        .iter()
                        .find(|p| (p.x - x).hypot(p.y - y) <= 0.5)
                        .map(|p| p.id)
                    {
                        existing
                    } else {
                        sk.add_point(x, y, false)
                    }
                };
                let p1 = find_or_add(sk, req.x1, req.y1);
                let p2 = find_or_add(sk, req.x2, req.y2);
                let lid = sk.add_line(p1, p2, req.construction);
                if req.auto_h {
                    sk.constraints.push(SketchConstraint::Horizontal { line_id: lid });
                } else if req.auto_v {
                    sk.constraints.push(SketchConstraint::Vertical { line_id: lid });
                }
            }
        }
        self.sync_active_sketch_internal();
        self.recompute_cam_if_present();
        self.snapshot()
    }

    pub fn add_sketch_circle(&mut self, req: SketchCircleReq) -> WorkspaceSnapshot {
        self.checkpoint_active();
        {
            let tab = self.active_tab_mut();
            if tab.sketch.is_none() {
                tab.sketch = Some(ParametricSketch::new(1, "Esboço 01"));
            }
            if let Some(sk) = &mut tab.sketch {
                let cid = if let Some(existing) = sk
                    .points
                    .iter()
                    .find(|p| (p.x - req.cx).hypot(p.y - req.cy) <= 0.5)
                    .map(|p| p.id)
                {
                    existing
                } else {
                    sk.add_point(req.cx, req.cy, false)
                };
                sk.add_circle(cid, req.radius.max(0.5), req.construction);
            }
        }
        self.sync_active_sketch_internal();
        self.recompute_cam_if_present();
        self.snapshot()
    }

    pub fn add_sketch_constraint(
        &mut self,
        constraint: SketchConstraint,
    ) -> Result<WorkspaceSnapshot, String> {
        self.checkpoint_active();
        {
            let tab = self.active_tab_mut();
            let sk = tab
                .sketch
                .as_mut()
                .ok_or_else(|| "Nenhum esboço paramétrico ativo".to_string())?;
            sk.constraints.push(constraint);
        }
        self.sync_active_sketch_internal();
        self.recompute_cam_if_present();
        Ok(self.snapshot())
    }

    pub fn add_smart_dimension(&mut self, req: SmartDimReq) -> Result<WorkspaceSnapshot, String> {
        self.checkpoint_active();
        {
            let tab = self.active_tab_mut();
            let sk = tab
                .sketch
                .as_mut()
                .ok_or_else(|| "Abra ou crie um Esboço Paramétrico primeiro".to_string())?;
            let id = sk.alloc_id();
            if let Some(circle_id) = req.circle_id {
                let val = bw_cad::eval_sketch_expr(&req.target_expr, &sk.variables)
                    .map_err(|e| e.to_string())?;
                sk.constraints.push(SketchConstraint::RadiusOrDiameter {
                    id,
                    circle_id,
                    is_diameter: req.is_diameter.unwrap_or(true),
                    target_expr: req.target_expr,
                    value_mm: val,
                    reference_only: false,
                });
            } else if let (Some(p1), Some(p2)) = (req.p1, req.p2) {
                let val = bw_cad::eval_sketch_expr(&req.target_expr, &sk.variables)
                    .map_err(|e| e.to_string())?;
                sk.constraints.push(SketchConstraint::DistanceXY {
                    id,
                    p1,
                    p2,
                    axis: req.axis,
                    target_expr: req.target_expr,
                    value_mm: val,
                    reference_only: false,
                });
            } else {
                return Err("Informe pontos ou círculo para a cota inteligente".to_string());
            }
        }
        self.sync_active_sketch_internal();
        self.recompute_cam_if_present();
        Ok(self.snapshot())
    }

    pub fn edit_dimension_expression(
        &mut self,
        req: SketchDimEditReq,
    ) -> Result<WorkspaceSnapshot, String> {
        self.checkpoint_active();
        {
            let tab = self.active_tab_mut();
            let sk = tab
                .sketch
                .as_mut()
                .ok_or_else(|| "Nenhum esboço ativo".to_string())?;
            let val = bw_cad::eval_sketch_expr(&req.target_expr, &sk.variables)
                .map_err(|e| e.to_string())?;
            let mut found = false;
            for c in &mut sk.constraints {
                match c {
                    SketchConstraint::DistanceXY {
                        id,
                        target_expr,
                        value_mm,
                        reference_only,
                        ..
                    } if *id == req.dim_id => {
                        *target_expr = req.target_expr.clone();
                        *value_mm = val.abs();
                        if let Some(ro) = req.reference_only {
                            *reference_only = ro;
                        }
                        found = true;
                    }
                    SketchConstraint::RadiusOrDiameter {
                        id,
                        target_expr,
                        value_mm,
                        reference_only,
                        ..
                    } if *id == req.dim_id => {
                        *target_expr = req.target_expr.clone();
                        *value_mm = val.max(0.1);
                        if let Some(ro) = req.reference_only {
                            *reference_only = ro;
                        }
                        found = true;
                    }
                    SketchConstraint::Angle {
                        id,
                        target_expr,
                        value_deg,
                        reference_only,
                        ..
                    } if *id == req.dim_id => {
                        *target_expr = req.target_expr.clone();
                        *value_deg = val;
                        if let Some(ro) = req.reference_only {
                            *reference_only = ro;
                        }
                        found = true;
                    }
                    _ => {}
                }
            }
            if !found {
                return Err(format!("Cota {} não encontrada", req.dim_id));
            }
        }
        self.sync_active_sketch_internal();
        self.recompute_cam_if_present();
        Ok(self.snapshot())
    }

    pub fn upsert_sketch_variable(
        &mut self,
        req: SketchVariableReq,
    ) -> Result<WorkspaceSnapshot, String> {
        let name = req.name.trim().to_string();
        if name.is_empty() || !req.value_mm.is_finite() {
            return Err("Nome e valor válidos são obrigatórios para a variável".to_string());
        }
        self.checkpoint_active();
        {
            let tab = self.active_tab_mut();
            if tab.sketch.is_none() {
                tab.sketch = Some(ParametricSketch::new(1, "Esboço 01"));
            }
            if let Some(sk) = &mut tab.sketch {
                sk.upsert_variable(name, req.value_mm, req.description);
            }
        }
        self.sync_active_sketch_internal();
        self.recompute_cam_if_present();
        Ok(self.snapshot())
    }

    pub fn delete_sketch_variable(&mut self, name: &str) -> WorkspaceSnapshot {
        self.checkpoint_active();
        if let Some(sk) = &mut self.active_tab_mut().sketch {
            sk.variables.retain(|v| v.name != name);
        }
        self.sync_active_sketch_internal();
        self.recompute_cam_if_present();
        self.snapshot()
    }

    pub fn solve_and_sync_sketch(&mut self) -> WorkspaceSnapshot {
        self.sync_active_sketch_internal();
        self.recompute_cam_if_present();
        self.snapshot()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_state_palette_obeys_zero_red_rule() {
        let state = AppState::new_demo();
        let snap = state.snapshot();
        assert_eq!(snap.palette.len(), 16);
        for sw in &snap.palette {
            let [r, g, b] = sw.rgb;
            assert!(
                !(r > 170 && g < 80 && b < 80),
                "palette item {} ({}) violates zero-red invariant",
                sw.name,
                sw.hex
            );
        }
    }

    #[test]
    fn desktop_state_primitives_align_boolean_kerf_undo_redo() {
        let mut state = AppState::new_demo();
        state.new_document("TesteCAD".into(), 1000.0, 600.0);

        let snap1 = state
            .add_rectangle(AddRectReq {
                x: 10.0,
                y: 10.0,
                width: 60.0,
                height: 40.0,
                corner_radius_mm: 0.0,
                pen_index: 0,
                name: Some("R1".into()),
            })
            .unwrap();
        let id1 = snap1.entities[0].id;

        let snap2 = state
            .add_rectangle(AddRectReq {
                x: 40.0,
                y: 20.0,
                width: 60.0,
                height: 40.0,
                corner_radius_mm: 0.0,
                pen_index: 0,
                name: Some("R2".into()),
            })
            .unwrap();
        let id2 = snap2.entities[1].id;

        let aligned = state
            .align_selection(AlignReq {
                ids: vec![id1],
                op: AlignOpDto::CenterOnBed,
            })
            .unwrap();
        let bb = aligned.entities[0].bbox.unwrap();
        assert!((bb.center().x - 500.0).abs() < 1e-4);
        assert!((bb.center().y - 300.0).abs() < 1e-4);

        let undone = state.undo();
        assert!(undone.can_redo);
        assert!((undone.entities[0].bbox.unwrap().min_x - 10.0).abs() < 1e-4);

        let redone = state.redo();
        assert!((redone.entities[0].bbox.unwrap().center().x - 500.0).abs() < 1e-4);
        state.undo();

        let welded = state
            .boolean_selection(BooleanReq {
                target_id: id1,
                tool_id: id2,
                op: BooleanOpDto::Weld,
            })
            .unwrap();
        assert_eq!(welded.entities.len(), 1);
        let merged_id = welded.entities[0].id;

        let offsetted = state
            .offset_selection(OffsetReq {
                ids: vec![merged_id],
                delta_mm: 0.5,
            })
            .unwrap();
        let obb = offsetted.entities[0].bbox.unwrap();
        assert!(obb.width() > 90.5);
    }

    #[test]
    fn desktop_state_layer_params_validation_and_update() {
        let mut state = AppState::new_demo();
        let snap = state.snapshot();
        let cut_layer = snap.layers[0].clone();
        let mut bad_params = cut_layer.params.clone();
        bad_params.laser1_work_power_pct = 30.0;
        bad_params.laser1_corner_power_pct = 60.0;

        let err = state
            .update_layer_params(UpdateLayerReq {
                layer_id: cut_layer.id,
                params: bad_params,
            })
            .unwrap_err();
        assert!(err.contains("corner"));

        let mut good_params = cut_layer.params;
        good_params.speed_mms = 18.0;
        good_params.laser1_work_power_pct = 82.0;
        good_params.laser1_corner_power_pct = 50.0;
        let updated = state
            .update_layer_params(UpdateLayerReq {
                layer_id: cut_layer.id,
                params: good_params,
            })
            .unwrap();
        assert!((updated.layers[0].params.speed_mms - 18.0).abs() < 1e-6);
    }

    #[test]
    fn desktop_state_import_svg_bytes_and_cam_plan_compile() {
        let mut state = AppState::new_demo();
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="120mm" height="80mm" viewBox="0 0 120 80">
  <rect x="10" y="10" width="100" height="60" fill="none" stroke="#F5B800" stroke-width="0.5"/>
  <rect x="30" y="25" width="30" height="30" fill="none" stroke="#38BDF8" stroke-width="0.5"/>
</svg>"##;
        let imported = state
            .import_bytes_doc(ImportBytesReq {
                filename: "sample.svg".into(),
                content_base64: BASE64_STANDARD.encode(svg),
                center_on_bed: true,
                merge_tol_mm: 0.05,
                dedup_tol_mm: 0.01,
            })
            .unwrap();
        assert_eq!(imported.entities.len(), 2);

        let planned = state.run_cam_plan(CamRunReq {
            inside_first: true,
            algorithm: SortAlgorithm::TwoOpt,
            auto_start_point: true,
            lead_kind: LeadType::Line,
            lead_in_mm: 2.0,
            lead_out_mm: 1.5,
            kerf_mm: 0.2,
            hourly_rate: 120.0,
            material_cost_m2: 45.0,
        });
        let cam = planned.cam_plan.expect("cam plan generated");
        assert_eq!(cam.blocking_error_count, 0);
        assert!(cam.stats.total_cut_mm > 0.0);

        let compiled = state.compile_current_job().unwrap();
        assert_eq!(compiled.profile, WireProfile::PhSoft34);
        assert!(compiled.raw_bytes_len > 10);
        assert!(compiled.max_packet_len <= 1024);
    }

    #[test]
    fn desktop_state_autofix_removes_empty_and_duplicate_entities() {
        let mut state = AppState::new_demo();
        state.new_document("FixTest".into(), 600.0, 400.0);
        state
            .add_rectangle(AddRectReq {
                x: 20.0,
                y: 20.0,
                width: 40.0,
                height: 40.0,
                corner_radius_mm: 0.0,
                pen_index: 0,
                name: Some("Orig".into()),
            })
            .unwrap();
        state
            .add_rectangle(AddRectReq {
                x: 20.0,
                y: 20.0,
                width: 40.0,
                height: 40.0,
                corner_radius_mm: 0.0,
                pen_index: 0,
                name: Some("Dup".into()),
            })
            .unwrap();
        state
            .add_line(AddLineReq {
                x1: 50.0,
                y1: 50.0,
                x2: 50.01,
                y2: 50.0,
                pen_index: 0,
                name: Some("Micro".into()),
            })
            .unwrap();

        let (removed, after) = state.auto_fix_geometry().unwrap();
        assert_eq!(removed, 2);
        assert_eq!(after.entities.len(), 1);
    }

    #[test]
    fn desktop_state_calibration_calculators_match_protocol() {
        let pulse = AppState::calc_pulse(&CalPulseReq {
            current_um: 12.5,
            expected_mm: 100.0,
            measured_mm: 98.5,
        })
        .unwrap();
        assert!((pulse.new_um - 12.3125).abs() < 1e-6);
        assert!((pulse.error_pct + 1.5).abs() < 1e-6);

        let rotary = AppState::calc_rotary(&CalRotaryReq {
            microsteps: 6400,
            driven_teeth: 48.0,
            motor_teeth: 16.0,
            diameter_mm: Some(80.0),
        })
        .unwrap();
        assert!((rotary.pulses_per_round - 19200.0).abs() < 1e-6);
        assert!(rotary.rotary_pulse_unit_um.unwrap() > 13.0);
    }

    #[test]
    fn desktop_state_multi_tabs_and_bed_size() {
        let mut state = AppState::new_demo();
        assert_eq!(state.snapshot().tabs.len(), 1);

        let t2 = state.create_tab(CreateTabReq {
            name: Some("Peça MDF 3mm".into()),
            bed_width_mm: Some(900.0),
            bed_height_mm: Some(600.0),
        });
        assert_eq!(t2.tabs.len(), 2);
        assert_eq!(t2.doc_name, "Peça MDF 3mm");
        assert!((t2.bed_width_mm - 900.0).abs() < 1e-6);

        let resized = state
            .set_bed_size(SetBedSizeReq {
                width_mm: 1000.0,
                height_mm: 700.0,
                name: None,
            })
            .unwrap();
        assert!((resized.bed_width_mm - 1000.0).abs() < 1e-6);

        let switched = state.switch_tab(1).unwrap();
        assert_eq!(switched.entities.len(), 3);

        let closed = state.close_tab(2).unwrap();
        assert_eq!(closed.tabs.len(), 1);
    }

    #[test]
    fn desktop_state_bounds_9point_mirror_skew_and_corner_radius() {
        let mut state = AppState::new_demo();
        state.new_document("BoundsTest".into(), 1000.0, 600.0);
        let s = state
            .add_rectangle(AddRectReq {
                x: 100.0,
                y: 100.0,
                width: 80.0,
                height: 40.0,
                corner_radius_mm: 0.0,
                pen_index: 0,
                name: Some("Box".into()),
            })
            .unwrap();
        let id = s.entities[0].id;

        let bounded = state
            .set_selection_bounds(SetBoundsReq {
                ids: vec![id],
                anchor: Anchor9Dto::Center,
                x_mm: Some(250.0),
                y_mm: Some(200.0),
                width_mm: Some(120.0),
                height_mm: Some(60.0),
                keep_aspect: false,
            })
            .unwrap();
        let bb = bounded.entities[0].bbox.unwrap();
        assert!((bb.center().x - 250.0).abs() < 1e-3);
        assert!((bb.center().y - 200.0).abs() < 1e-3);
        assert!((bb.width() - 120.0).abs() < 1e-3);
        assert!((bb.height() - 60.0).abs() < 1e-3);

        let rounded = state
            .apply_corner_radius(CornerRadiusReq {
                ids: vec![id],
                radius_mm: 8.0,
            })
            .unwrap();
        assert!(rounded.entities[0].subpaths[0].points.len() > 8);

        let skewed = state
            .transform_selection(TransformReq {
                ids: vec![id],
                dx: 0.0,
                dy: 0.0,
                scale_x: None,
                scale_y: None,
                rotate_deg: None,
                pivot_x: None,
                pivot_y: None,
                skew_x_deg: Some(15.0),
                skew_y_deg: None,
            })
            .unwrap();
        assert!(skewed.entities[0].bbox.unwrap().width() > 125.0);

        let mirrored = state
            .mirror_selection(MirrorReq {
                ids: vec![id],
                horizontal: true,
            })
            .unwrap();
        assert!((mirrored.entities[0].bbox.unwrap().center().x - 250.0).abs() < 1e-3);
    }

    #[test]
    fn desktop_state_copy_paste_duplicate_group_and_combine() {
        let mut state = AppState::new_demo();
        state.new_document("EditOps".into(), 1000.0, 600.0);
        let s1 = state
            .add_rectangle(AddRectReq {
                x: 20.0,
                y: 20.0,
                width: 40.0,
                height: 30.0,
                corner_radius_mm: 0.0,
                pen_index: 0,
                name: Some("P1".into()),
            })
            .unwrap();
        let id1 = s1.entities[0].id;

        let copied = state.copy_selection(&[id1]).unwrap();
        assert!(copied.has_clipboard);
        let pasted = state.paste_clipboard(PasteReq { dx: 15.0, dy: 0.0 }).unwrap();
        assert_eq!(pasted.entities.len(), 2);

        let dup = state
            .duplicate_selection(DuplicateReq {
                ids: vec![id1],
                dx: 5.0,
                dy: 5.0,
            })
            .unwrap();
        assert_eq!(dup.entities.len(), 3);
        let all_ids: Vec<u64> = dup.entities.iter().map(|e| e.id).collect();

        let grouped = state.group_selection(&all_ids).unwrap();
        assert!(grouped.entities.iter().all(|e| e.group_id.is_some()));

        let combined = state.combine_selection(&all_ids[..2]).unwrap();
        assert_eq!(combined.entities.len(), 2);
    }

    #[test]
    fn desktop_state_layer_reordering_and_svg_export() {
        let mut state = AppState::new_demo();
        let before = state.snapshot();
        assert_eq!(before.layers[0].id, 0);
        assert_eq!(before.layers[1].id, 1);

        let moved = state
            .move_layer_order(MoveLayerReq {
                layer_id: 1,
                delta: -1,
            })
            .unwrap();
        assert_eq!(moved.layers[0].id, 1);
        assert_eq!(moved.layers[1].id, 0);

        let toggled = state
            .toggle_layer_output(ToggleLayerOutputReq {
                layer_id: 1,
                is_output: false,
            })
            .unwrap();
        assert!(!toggled.layers[0].params.is_output);

        let svg = state.export_svg_string().unwrap();
        assert!(svg.contains("<svg "));
        assert!(svg.contains("<path d="));
    }

    #[test]
    fn desktop_state_node_edit_topology_and_undo_roundtrip() {
        let mut state = AppState::new_demo();
        state.new_document("NodesTest".into(), 1000.0, 600.0);
        let s = state
            .add_rectangle(AddRectReq {
                x: 50.0,
                y: 50.0,
                width: 80.0,
                height: 40.0,
                corner_radius_mm: 0.0,
                pen_index: 0,
                name: Some("Plate".into()),
            })
            .unwrap();
        let id = s.entities[0].id;
        assert_eq!(s.entities[0].corner_radii, Some([0.0, 0.0, 0.0, 0.0]));

        let r4 = state
            .apply_corner_radii_4(CornerRadii4Req {
                ids: vec![id],
                radii: [10.0, 5.0, 0.0, 2.0],
            })
            .unwrap();
        assert_eq!(r4.entities[0].corner_radii, Some([10.0, 5.0, 0.0, 2.0]));
        assert_eq!(
            state.get_entity_nodes(id).unwrap().corner_radii,
            Some([10.0, 5.0, 0.0, 2.0])
        );
        state.undo();

        let nodes_before = state.get_entity_nodes(id).unwrap();
        assert_eq!(nodes_before.subpaths[0].nodes.len(), 4);

        state
            .commit_node_edit(CommitNodeEditReq {
                entity_id: id,
                edit: NodeEditOp::InsertNode {
                    subpath_idx: 0,
                    seg_idx: 0,
                    t: 0.5,
                },
            })
            .unwrap();
        assert_eq!(state.get_entity_nodes(id).unwrap().subpaths[0].nodes.len(), 5);

        state
            .commit_node_edit(CommitNodeEditReq {
                entity_id: id,
                edit: NodeEditOp::MoveNode {
                    subpath_idx: 0,
                    node_idx: 1,
                    dx: 0.0,
                    dy: -10.0,
                },
            })
            .unwrap();
        let moved_nodes = state.get_entity_nodes(id).unwrap();
        assert!((moved_nodes.subpaths[0].nodes[1].pos.y - 40.0).abs() < 1e-6);
        assert_eq!(moved_nodes.corner_radii, None);

        state.undo();
        let undone_nodes = state.get_entity_nodes(id).unwrap();
        assert!((undone_nodes.subpaths[0].nodes[1].pos.y - 50.0).abs() < 1e-6);

        state.undo();
        assert_eq!(
            state.get_entity_nodes(id).unwrap().corner_radii,
            Some([0.0, 0.0, 0.0, 0.0])
        );

        state
            .node_topology_op(NodeTopologyReq {
                entity_id: id,
                subpath_idx: 0,
                node_idx: 2,
                op: NodeTopologyOp::SetStartNode,
            })
            .unwrap();

        let h_out = Point2::new(70.0, 20.0);
        let h_in = Point2::new(110.0, 20.0);
        state
            .commit_node_edit(CommitNodeEditReq {
                entity_id: id,
                edit: NodeEditOp::SetSegmentHandles {
                    subpath_idx: 0,
                    seg_idx: 0,
                    handle_out: h_out,
                    handle_in: h_in,
                },
            })
            .unwrap();
        let curved = state.get_entity_nodes(id).unwrap();
        assert_eq!(curved.subpaths[0].nodes[0].handle_out, Some(h_out));
        assert_eq!(curved.subpaths[0].nodes[1].handle_in, Some(h_in));
        state
            .commit_node_edit(CommitNodeEditReq {
                entity_id: id,
                edit: NodeEditOp::InsertNode {
                    subpath_idx: 0,
                    seg_idx: 0,
                    t: 0.5,
                },
            })
            .unwrap();
        assert_eq!(state.get_entity_nodes(id).unwrap().subpaths[0].nodes.len(), 5);
        state.undo();
        assert_eq!(state.get_entity_nodes(id).unwrap().subpaths[0].nodes.len(), 4);
    }

    #[test]
    fn desktop_state_bezier_freehand_star_and_text_creation() {
        let mut state = AppState::new_demo();
        state.new_document("CreateTools".into(), 1000.0, 600.0);

        let star = state
            .add_star_polygon(AddStarPolygonReq {
                cx: 200.0,
                cy: 200.0,
                outer_r: 35.0,
                inner_ratio: 0.45,
                sides: 5,
                is_star: true,
                pen_index: 0,
                name: None,
            })
            .unwrap();
        assert_eq!(star.entities.len(), 1);

        let free = state
            .add_freehand_path(AddFreehandReq {
                points: vec![
                    Point2::new(10.0, 10.0),
                    Point2::new(20.0, 10.05),
                    Point2::new(30.0, 10.0),
                    Point2::new(30.0, 30.0),
                ],
                simplify_tol_mm: 0.2,
                closed: false,
                pen_index: 0,
            })
            .unwrap();
        assert_eq!(free.entities.len(), 2);

        let txt = state
            .add_vector_text(AddVectorTextReq {
                text: "BEE".into(),
                font_family: "BeeWorks Vetorial".into(),
                height_mm: 24.0,
                x: 80.0,
                y: 80.0,
                tracking_pct: 5.0,
                pen_index: 1,
            })
            .unwrap();
        assert_eq!(txt.entities.len(), 3);
        let r4 = state
            .apply_corner_radii_4(CornerRadii4Req {
                ids: vec![star.entities[0].id],
                radii: [6.0, 0.0, 6.0, 0.0],
            })
            .unwrap();
        assert_eq!(r4.entities.len(), 3);
    }
}

