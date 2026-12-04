use base64::{engine::general_purpose::STANDARD as BASE64_STANDARD, Engine as _};
use bw_cad::{
    align_entities, align_nodes, array_clone, array_clone_circular, auto_boundary,
    auto_reduce_bezier_nodes, boolean_paths, break_apart_entity, break_subpath_at_node,
    close_subpath, combine_entities,
    create_grid_lines_no_duplicates,
    delete_node, distribute_entities,
    distribute_nodes, eval_sketch_expr, fit_freehand_strokes_with_corners,
    group_entities, insert_node_de_casteljau, join_end_nodes, list_system_fonts, move_node, move_node_handle,
    move_node_handle_mirror, move_nodes_edited, offset_copies, offset_path,
    rectangle_with_4_radii_styled, reverse_subpath, segment_to_curve,
    segment_to_line, set_node_type, set_segment_handles, set_start_node, simplify_polyline_rdp,
    solve_sketch, swatch_for_pen, transform_entities, ungroup_entities, vectorize_text, AlignOp,
    BBox2, BooleanOpKind, CommandHistory, CommonShapeKind, CornerStyle, DistanceAxis,
    DistributeOp, DitherAlgorithm, Document, EllipseMode, Entity, Layer, NodeAlignAxis,
    NodeMirrorAxis, NodeType, ParametricSketch, Path2D, Point2, RasterEntity, RasterPipeline,
    SketchConstraint, SketchSolveReport, SketchVariable, SubPath, Transform2D,
    BEEWORKS_DEFAULT_PALETTE, EllipseMeta, EntitySourceMeta, PolygonKind, PolygonStarMeta,
    PrimitiveKind, RectangleMeta, star_sharpness_from_inner_ratio, count_sharp_corners,
    create_spiral_in_box, round_sharp_corners, BSplineCv, BSplineEnd, BSplineMeta,
    CommonShapeMeta, ImpactMeta, CornerOverride,
};
use bw_cam::{
    auto_fix_minimal_entities, build_cam_plan, compile_to_phsoft, compute_job_origin, CamPlan,
    CheckConfig, CompiledJob, JobOriginMode, LeadType, OptimizeConfig, SortAlgorithm,
};
use bw_comm::{
    discover_ftdi_ports, list_all_serial_ports, FtdiSerialTransport, LaserSession, MockTransport,
    SerialConfig, UdpConfig, UdpNetworkTransport, DEFAULT_DEVICE_UDP_PORT, DEFAULT_LOCAL_UDP_PORT,
};
use bw_import::{
    apply_raster_pipeline, export_ai, export_dxf, export_eps, export_pdf, export_plt,
    export_raster, export_svg, filter_document_for_export, import_bytes, import_file, DxfUnitMode,
    EpsBoundsMode, EpsColorSpace, EpsExportOptions, EpsPsLevel, ExportOptions, FileFormat,
    ImportOptions, RasterExportFormat,
};
use bw_protocol::{
    calc_pulse_unit_um, calc_rotary_pulse_unit_um, calc_rotary_pulses_per_round,
    encode_write_register, lookup_register, registers_in_group, AccessMode, AxisCode,
    DeviceCommand, DocumentOp, FramingMode, LayerParams, RealtimeCommand, RegisterGroup,
    RegisterSnapshot, RegisterSnapshotEntry, WireProfile, WorkMode,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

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
    #[serde(default)]
    pub corner_style: CornerStyle,
    pub is_construction: bool,
    /// Meta paramétrica viva (Retângulo / Elipse-Arco-Setor / Polígono-Estrela).
    #[serde(default)]
    pub source_meta: Option<EntitySourceMeta>,
    /// Raio do arredondamento vivo dos cantos vivos (0 = sem arredondamento).
    #[serde(default)]
    pub corner_round_mm: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RenderRasterDto {
    pub id: u64,
    pub layer_id: u32,
    pub origin_x_mm: f64,
    pub origin_y_mm: f64,
    pub width_mm: f64,
    pub height_mm: f64,
    pub pixel_width: u32,
    pub pixel_height: u32,
    pub dpi_x: f64,
    pub dpi_y: f64,
    pub pipeline: RasterPipeline,
    pub preview_png_base64: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateRasterPipelineReq {
    pub id: u64,
    pub brightness: f32,
    pub contrast: f32,
    pub invert: bool,
    pub dither: DitherAlgorithm,
    pub dot_size_mm: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MachineLifecycleState {
    Disconnected,
    ConnectedReadOnly,
    ArmedConfirmed,
    Executing,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WireLogDto {
    pub ts_unix: u64,
    pub direction: String,
    pub command: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MachineStatusDto {
    pub state: MachineLifecycleState,
    pub endpoint: Option<String>,
    pub mode: Option<String>,
    pub machine_key: Option<String>,
    pub head_x_mm: Option<f64>,
    pub head_y_mm: Option<f64>,
    pub bed_x_mm: Option<f64>,
    pub bed_y_mm: Option<f64>,
    pub work_state: Option<String>,
    pub last_error: Option<String>,
    pub wire_log: Vec<WireLogDto>,
}

impl Default for MachineStatusDto {
    fn default() -> Self {
        Self {
            state: MachineLifecycleState::Disconnected,
            endpoint: None,
            mode: None,
            machine_key: None,
            head_x_mm: None,
            head_y_mm: None,
            bed_x_mm: None,
            bed_y_mm: None,
            work_state: Some("Offline".to_string()),
            last_error: None,
            wire_log: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MachineBackupDto {
    pub index: usize,
    pub label: String,
    pub snapshot: RegisterSnapshot,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegisterDiffDto {
    pub register: u16,
    pub register_hex: String,
    pub name: String,
    pub before: Option<u32>,
    pub after: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InternalDocDto {
    pub slot: u8,
    pub name: String,
    pub size_bytes: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MachineConnectReq {
    pub mode: String,
    pub usb_port: Option<String>,
    pub udp_ip: Option<String>,
    pub timeout_ms: Option<u64>,
    pub simulate_offline: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SafeWriteRegisterReq {
    pub register: u16,
    pub value: u32,
    pub confirmed_by_operator: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuardedMachineActionReq {
    pub action: String,
    pub axis: Option<String>,
    pub delta_mm: Option<f64>,
    pub doc_name: Option<String>,
    pub confirmed_by_operator: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiffBackupReq {
    pub before_index: usize,
    pub after_index: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeleteInternalDocReq {
    pub slot: u8,
    pub confirmed_by_operator: bool,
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
    pub dimensions: Vec<CanvasDimension>,
    pub global_vars: Vec<SketchVariable>,
    #[serde(default)]
    pub rasters: Vec<RenderRasterDto>,
    #[serde(default)]
    pub job_origin: Option<Point2>,
    #[serde(default)]
    pub doc_file_path: Option<String>,
    #[serde(default)]
    pub doc_dirty: bool,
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
    #[serde(default)]
    pub corner_style: CornerStyle,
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
    MoveHandleMirror {
        subpath_idx: usize,
        node_idx: usize,
        is_out: bool,
        new_pos: Point2,
        mirror: NodeMirrorAxis,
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

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum NodeBatchOp {
    AlignHorizontal,
    AlignVertical,
    DistributeHorizontal,
    DistributeVertical,
    AutoReduce { tol_mm: f64 },
    DeleteBatch,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApplyNodeBatchReq {
    pub entity_id: u64,
    pub nodes: Vec<(usize, usize)>,
    pub op: NodeBatchOp,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MoveNodesEditedReq {
    pub entity_id: u64,
    pub nodes: Vec<(usize, usize)>,
    pub dx: f64,
    pub dy: f64,
    #[serde(default)]
    pub mirror: NodeMirrorAxis,
    #[serde(default)]
    pub elastic: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnapJoinEndpointReq {
    pub entity_id: u64,
    pub subpath_idx: usize,
    pub node_idx: usize,
    pub dx: f64,
    pub dy: f64,
    pub snap_tol_mm: f64,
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
pub struct AddFreehandStrokesReq {
    pub segments: Vec<(Vec<Point2>, bool)>,
    pub smooth_tol_mm: f64,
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

/// Cria `Polígono`, `Estrela` ou `Estrela Complexa` paramétrico (`Y`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AddPolygonStarReq {
    pub cx: f64,
    pub cy: f64,
    pub radius: f64,
    pub kind: PolygonKind,
    pub points: u32,
    pub sharpness: u32,
    pub pen_index: u8,
    pub name: Option<String>,
}

/// Insere uma primitiva paramétrica já montada pela ferramenta (prévia == resultado).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AddPrimitiveReq {
    pub meta: EntitySourceMeta,
    #[serde(default)]
    pub corner_radii: Option<[f64; 4]>,
    #[serde(default)]
    pub corner_style: CornerStyle,
    pub pen_index: u8,
    pub name: Option<String>,
}

/// Altera tipo/ângulos de elipses paramétricas selecionadas (barra ou alça azul).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateEllipseArcReq {
    pub ids: Vec<u64>,
    pub mode: Option<EllipseMode>,
    pub start_deg: Option<f64>,
    pub end_deg: Option<f64>,
    /// `Alterar Direção`: troca início e fim (o arco passa a cobrir o trecho complementar).
    #[serde(default)]
    pub swap_direction: bool,
    /// Agrupa com a edição anterior da mesma seleção num único passo de Undo (arrasto contínuo).
    #[serde(default)]
    pub merge_with_previous: bool,
}

/// Altera tipo, pontas e nitidez de polígonos/estrelas paramétricos selecionados.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdatePolygonStarReq {
    pub ids: Vec<u64>,
    pub kind: Option<PolygonKind>,
    pub points: Option<u32>,
    pub sharpness: Option<u32>,
    #[serde(default)]
    pub merge_with_previous: bool,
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
pub struct Add3PointsReq {
    pub p1: Point2,
    pub p2: Point2,
    pub p3: Point2,
    pub pen_index: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AddSpiralReq {
    pub cx: f64,
    pub cy: f64,
    pub radius_mm: f64,
    pub turns: usize,
    pub logarithmic: bool,
    pub pen_index: u8,
    /// Fator de expansão da Espiral Logarítmica (`1..=100`, padrão 50).
    #[serde(default)]
    pub expansion: Option<f64>,
    /// Caixa `[largura, altura]` centrada em `(cx, cy)`; `None` = círculo de `radius_mm`.
    #[serde(default)]
    pub size_mm: Option<[f64; 2]>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AddCommonShapeReq {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub kind: CommonShapeKind,
    pub pen_index: u8,
    /// Glifo inicial (`None` = padrão do tipo).
    #[serde(default)]
    pub glyph: Option<[f64; 2]>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AddGridReq {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub cols: usize,
    pub rows: usize,
    pub pen_index: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AddImpactReq {
    pub cx: f64,
    pub cy: f64,
    pub outer_r: f64,
    pub inner_r: f64,
    pub rays: usize,
    pub pen_index: u8,
    /// Caixa `[largura, altura]` centrada em `(cx, cy)` (impacto elíptico); `None` = círculo.
    #[serde(default)]
    pub size_mm: Option<[f64; 2]>,
}

/// Altera tipo/glifo de Formas Comuns paramétricas (barra ou alça amarela/ciano).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateCommonShapeReq {
    pub ids: Vec<u64>,
    pub kind: Option<CommonShapeKind>,
    pub glyph: Option<[f64; 2]>,
    /// Ajusta só um eixo do glifo (`0` = X, `1` = Y) preservando o outro em cada forma.
    #[serde(default)]
    pub glyph_axis: Option<(usize, f64)>,
    #[serde(default)]
    pub merge_with_previous: bool,
}

/// Altera raios/miolo de Impactos paramétricos.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateImpactReq {
    pub ids: Vec<u64>,
    pub rays: Option<u32>,
    pub inner_pct: Option<f64>,
    #[serde(default)]
    pub merge_with_previous: bool,
}

/// Cria uma B-Spline paramétrica a partir dos CVs da ferramenta.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AddBSplineReq {
    pub control_points: Vec<BSplineCv>,
    pub closed: bool,
    pub pen_index: u8,
    #[serde(default)]
    pub name: Option<String>,
}

/// Substitui os CVs de uma B-Spline (edição `F10`; arrasto contínuo agrupa num só Undo).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateBSplineReq {
    pub entity_id: u64,
    pub control_points: Vec<BSplineCv>,
    pub closed: bool,
    #[serde(default)]
    pub merge_with_previous: bool,
}

/// Estende uma B-Spline aberta pelo início ou pelo fim (ordem dos CVs preservada).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtendBSplineReq {
    pub entity_id: u64,
    pub end: BSplineEnd,
    /// CVs na ordem em que foram clicados (a partir da extremidade estendida).
    pub added: Vec<BSplineCv>,
    #[serde(default)]
    pub close: bool,
}

/// Arredondamento vivo dos cantos vivos de qualquer objeto (`None` mantém o valor atual).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SetCornerRoundingReq {
    pub ids: Vec<u64>,
    pub radius_mm: Option<f64>,
    pub style: Option<CornerStyle>,
    #[serde(default)]
    pub merge_with_previous: bool,
}

/// Raio padrão + raios individuais por canto de **um** objeto (`Ctrl` + bolinha na `F10`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SetCornerRoundingDetailReq {
    pub entity_id: u64,
    pub radius_mm: f64,
    #[serde(default)]
    pub overrides: Vec<CornerOverride>,
    #[serde(default)]
    pub merge_with_previous: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CornerRadii4Req {
    pub ids: Vec<u64>,
    pub radii: [f64; 4],
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CornerRadiiStyledReq {
    pub ids: Vec<u64>,
    pub radii: [f64; 4],
    pub style: CornerStyle,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BooleanOpDto {
    Weld,
    Trim,
    Intersect,
    Xor,
    FrontMinusBack,
    BackMinusFront,
}

impl From<BooleanOpDto> for BooleanOpKind {
    fn from(v: BooleanOpDto) -> Self {
        match v {
            BooleanOpDto::Weld => BooleanOpKind::Weld,
            BooleanOpDto::Trim => BooleanOpKind::Trim,
            BooleanOpDto::Intersect => BooleanOpKind::Intersect,
            BooleanOpDto::Xor => BooleanOpKind::Xor,
            BooleanOpDto::FrontMinusBack => BooleanOpKind::FrontMinusBack,
            BooleanOpDto::BackMinusFront => BooleanOpKind::BackMinusFront,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DistributeOpDto {
    CentersH,
    CentersV,
    SpacingH,
    SpacingV,
}

impl From<DistributeOpDto> for DistributeOp {
    fn from(v: DistributeOpDto) -> Self {
        match v {
            DistributeOpDto::CentersH => DistributeOp::CentersH,
            DistributeOpDto::CentersV => DistributeOp::CentersV,
            DistributeOpDto::SpacingH => DistributeOp::SpacingH,
            DistributeOpDto::SpacingV => DistributeOp::SpacingV,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DistributeReq {
    pub ids: Vec<u64>,
    pub op: DistributeOpDto,
    pub to_bed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArrayRectReq {
    pub ids: Vec<u64>,
    pub count_x: usize,
    pub count_y: usize,
    pub offset_x_mm: f64,
    pub offset_y_mm: f64,
    pub dislocation_x_mm: f64,
    pub dislocation_y_mm: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArrayCircularReq {
    pub ids: Vec<u64>,
    pub count: usize,
    pub radius_mm: f64,
    pub total_angle_deg: f64,
    pub rotate_copies: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OffsetCopiesReq {
    pub ids: Vec<u64>,
    pub step_mm: f64,
    pub copies: usize,
    pub keep_original: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RenameEntityReq {
    pub id: u64,
    pub name: String,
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
    #[serde(default)]
    pub origin_mode: JobOriginMode,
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
    /// Estilo do canto (`None` = Arredondado/Fillet).
    #[serde(default)]
    pub style: Option<CornerStyle>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportDocReq {
    pub format: String,
    pub only_output_layers: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportToPathReq {
    pub path: String,
    #[serde(default)]
    pub format: Option<String>,
    pub only_output_layers: bool,
    #[serde(default)]
    pub only_selected: bool,
    #[serde(default)]
    pub selected_ids: Vec<u64>,
    #[serde(default)]
    pub bounds_mode: Option<String>,
    #[serde(default)]
    pub eps_ps_level: Option<String>,
    #[serde(default)]
    pub eps_color_space: Option<String>,
    #[serde(default)]
    pub text_as_curves: Option<bool>,
    #[serde(default)]
    pub dpi: Option<u32>,
    #[serde(default)]
    pub transparent_bg: Option<bool>,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DimAnchorKind {
    EntityCenter,
    EntityVertex,
    EntityMidpoint,
    EntityCircle,
    BedPoint,
    EdgeLeft,
    EdgeRight,
    EdgeTop,
    EdgeBottom,
    CornerTopLeft,
    CornerTopRight,
    CornerBottomRight,
    CornerBottomLeft,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DimAnchor {
    pub entity_id: Option<u64>,
    pub kind: DimAnchorKind,
    pub subpath_idx: Option<usize>,
    pub node_idx: Option<usize>,
    pub fallback_pt: Point2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CanvasDimKind {
    ObjectWidth,
    ObjectHeight,
    Diameter,
    Radius,
    EdgeLength,
    DistanceX,
    DistanceY,
    DistanceAligned,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CanvasDimension {
    pub id: u64,
    pub kind: CanvasDimKind,
    pub a: DimAnchor,
    pub b: Option<DimAnchor>,
    pub target_expr: String,
    pub value_mm: f64,
    pub offset_pt: Point2,
    pub reference_only: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpsertCanvasDimReq {
    pub id: Option<u64>,
    pub kind: CanvasDimKind,
    pub a: DimAnchor,
    pub b: Option<DimAnchor>,
    pub target_expr: String,
    pub offset_pt: Point2,
    pub reference_only: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MoveCanvasDimReq {
    pub id: u64,
    pub offset_pt: Point2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuickConstraintOp {
    Concentric,
    EqualSize,
    Horizontal,
    Vertical,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuickConstraintReq {
    pub op: QuickConstraintOp,
    pub entity_ids: Vec<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuideLineDto {
    pub id: String,
    pub axis: String,
    #[serde(rename = "posMm", alias = "position_mm")]
    pub position_mm: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BeeWorksProjectFile {
    pub format: String,
    pub version: u32,
    pub doc: Document,
    pub dimensions: Vec<CanvasDimension>,
    pub variables: Vec<SketchVariable>,
    pub guides: Vec<GuideLineDto>,
    pub unit_mode: String,
    pub grid_step_mm: f64,
    pub nudge_mm: f64,
    pub cam_config: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveProjectBwReq {
    pub guides: Vec<GuideLineDto>,
    pub unit_mode: String,
    pub grid_step_mm: f64,
    pub nudge_mm: f64,
    pub cam_config: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveProjectPathReq {
    pub path: String,
    pub guides: Vec<GuideLineDto>,
    pub unit_mode: String,
    pub grid_step_mm: f64,
    pub nudge_mm: f64,
    pub cam_config: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoadProjectBwReq {
    pub bytes_base64: String,
    pub filename: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoadProjectPathReq {
    pub path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecentFileEntry {
    pub path: String,
    pub name: String,
    pub last_opened_epoch: u64,
    pub file_size_bytes: u64,
    pub bed_width_mm: f64,
    pub bed_height_mm: f64,
    pub entity_count: usize,
    pub thumbnail_svg: String,
    #[serde(default)]
    pub pinned: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateTemplateReq {
    pub template_id: String,
    pub bed_width_mm: Option<f64>,
    pub bed_height_mm: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoadedProjectDto {
    pub snapshot: WorkspaceSnapshot,
    pub guides: Vec<GuideLineDto>,
    pub unit_mode: String,
    pub grid_step_mm: f64,
    pub nudge_mm: f64,
    pub cam_config: Option<serde_json::Value>,
}

pub struct DocumentTab {
    pub id: u64,
    pub doc: Document,
    pub file_path: Option<String>,
    pub history: CommandHistory,
    pub cam_plan: Option<CamPlan>,
    pub dirty: bool,
    pub sketch: Option<ParametricSketch>,
    pub sketch_report: Option<SketchSolveReport>,
    pub dimensions: Vec<CanvasDimension>,
    pub next_dim_id: u64,
    pub global_vars: Vec<SketchVariable>,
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
    pub machine_status: MachineStatusDto,
    pub machine_conn: Option<MachineConnectReq>,
    pub machine_backups: Vec<MachineBackupDto>,
    pub machine_docs: Vec<InternalDocDto>,
    pub simulated_regs: BTreeMap<u16, u32>,
    pub simulate_mode: bool,
    pub recent_store_path: PathBuf,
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

fn default_global_vars() -> Vec<SketchVariable> {
    vec![
        SketchVariable {
            name: "espessura".to_string(),
            value_mm: 3.0,
            description: Some("Espessura do material (mm)".to_string()),
        },
        SketchVariable {
            name: "kerf".to_string(),
            value_mm: 0.15,
            description: Some("Compensação de feixe (mm)".to_string()),
        },
    ]
}

fn normalize_dim_expr(raw: &str) -> String {
    let mut s = raw.trim().replace(',', ".");
    let lower = s.to_ascii_lowercase();
    if lower.ends_with("mm") {
        s = s[..s.len() - 2].trim().to_string();
    } else if lower.ends_with("cm") {
        let inner = s[..s.len() - 2].trim();
        if !inner.is_empty() {
            return format!("({inner}) * 10");
        }
    }
    s
}

fn build_dim_eval_vars(
    global_vars: &[SketchVariable],
    dims: &[CanvasDimension],
    exclude_id: Option<u64>,
) -> Vec<SketchVariable> {
    let mut vars = global_vars.to_vec();
    for d in dims {
        if Some(d.id) == exclude_id {
            continue;
        }
        let d_name = format!("d{}", d.id);
        if !vars.iter().any(|v| v.name == d_name) {
            vars.push(SketchVariable {
                name: d_name,
                value_mm: d.value_mm,
                description: None,
            });
        }
    }
    vars
}

/// Meta de retângulo da entidade. Para retângulos legados (só `corner_radii`) e demais
/// formas, deriva o retângulo alinhado à bbox (comportamento clássico de "4 cantos").
fn rectangle_meta_for(ent: &Entity) -> Option<RectangleMeta> {
    if let Some(rect) = ent.rectangle_meta() {
        return Some(*rect);
    }
    let bb = ent.path.bbox(0.01)?;
    RectangleMeta::axis_aligned(bb.min_x, bb.min_y, bb.width(), bb.height()).ok()
}

/// `true` quando o nome foi gerado automaticamente pelo tipo de polígono (renomeável ao vivo).
fn is_auto_polygon_label(name: &str) -> bool {
    [PolygonKind::Polygon, PolygonKind::Star, PolygonKind::ComplexStar]
        .iter()
        .any(|k| k.label() == name)
}

fn resize_entity_axis_preserving_radii(
    doc: &mut Document,
    eid: u64,
    new_w: Option<f64>,
    new_h: Option<f64>,
) -> Result<(), String> {
    let ent = doc
        .entity(eid)
        .ok_or_else(|| format!("Entidade {eid} não encontrada"))?;
    let bb = ent
        .path
        .bbox(0.01)
        .ok_or_else(|| format!("Entidade {eid} sem geometria"))?;
    let cur_w = bb.width().max(1e-6);
    let cur_h = bb.height().max(1e-6);
    let w = new_w.unwrap_or(cur_w).max(0.05);
    let h = new_h.unwrap_or(cur_h).max(0.05);
    let center = bb.center();

    if ent.source_meta.is_some() || ent.corner_round.is_some() {
        // Primitiva viva (ou cantos arredondados vivos): a escala vai para o referencial/base;
        // retângulos preservam os raios.
        let radii = ent.corner_radii;
        let sx = w / cur_w;
        let sy = h / cur_h;
        if let Some(ent_mut) = doc.entity_mut(eid) {
            ent_mut.apply_transform(&Transform2D::scale_around(sx, sy, center));
            if let (Some(r0), Some(rect)) = (radii, ent_mut.rectangle_meta().copied()) {
                let max_r = rect.max_corner_radius();
                ent_mut.corner_radii = Some(r0.map(|r| r.clamp(0.0, max_r)));
                if ent_mut.rebuild_from_meta().is_err() {
                    ent_mut.clear_parametric();
                }
            }
        }
        return Ok(());
    }

    if let Some(radii) = ent.corner_radii {
        let max_r = (w.min(h) * 0.5 - 1e-4).max(0.0);
        let clamped = radii.map(|r| r.clamp(0.0, max_r));
        let path = rectangle_with_4_radii_styled(
            center.x - w * 0.5,
            center.y - h * 0.5,
            w,
            h,
            clamped,
            ent.corner_style,
        )
        .map_err(|e| e.to_string())?;
        if let Some(ent_mut) = doc.entity_mut(eid) {
            ent_mut.path = path;
            ent_mut.corner_radii = Some(radii);
        }
        return Ok(());
    }

    let sx = new_w.map(|v| v / cur_w).unwrap_or(1.0);
    let sy = new_h.map(|v| v / cur_h).unwrap_or(1.0);
    transform_entities(doc, &[eid], &Transform2D::scale_around(sx, sy, center))
        .map_err(|e| e.to_string())
}

fn resolve_dim_anchor(doc: &Document, anchor: &DimAnchor) -> Point2 {
    let Some(eid) = anchor.entity_id else {
        return anchor.fallback_pt;
    };
    let Some(ent) = doc.entity(eid) else {
        return anchor.fallback_pt;
    };
    match anchor.kind {
        DimAnchorKind::EntityCenter | DimAnchorKind::EntityCircle => ent
            .path
            .bbox(0.01)
            .map(|b| b.center())
            .unwrap_or(anchor.fallback_pt),
        DimAnchorKind::EdgeLeft => ent
            .path
            .bbox(0.01)
            .map(|b| Point2::new(b.min_x, (b.min_y + b.max_y) * 0.5))
            .unwrap_or(anchor.fallback_pt),
        DimAnchorKind::EdgeRight => ent
            .path
            .bbox(0.01)
            .map(|b| Point2::new(b.max_x, (b.min_y + b.max_y) * 0.5))
            .unwrap_or(anchor.fallback_pt),
        DimAnchorKind::EdgeTop => ent
            .path
            .bbox(0.01)
            .map(|b| Point2::new((b.min_x + b.max_x) * 0.5, b.min_y))
            .unwrap_or(anchor.fallback_pt),
        DimAnchorKind::EdgeBottom => ent
            .path
            .bbox(0.01)
            .map(|b| Point2::new((b.min_x + b.max_x) * 0.5, b.max_y))
            .unwrap_or(anchor.fallback_pt),
        DimAnchorKind::CornerTopLeft => ent
            .path
            .bbox(0.01)
            .map(|b| Point2::new(b.min_x, b.min_y))
            .unwrap_or(anchor.fallback_pt),
        DimAnchorKind::CornerTopRight => ent
            .path
            .bbox(0.01)
            .map(|b| Point2::new(b.max_x, b.min_y))
            .unwrap_or(anchor.fallback_pt),
        DimAnchorKind::CornerBottomRight => ent
            .path
            .bbox(0.01)
            .map(|b| Point2::new(b.max_x, b.max_y))
            .unwrap_or(anchor.fallback_pt),
        DimAnchorKind::CornerBottomLeft => ent
            .path
            .bbox(0.01)
            .map(|b| Point2::new(b.min_x, b.max_y))
            .unwrap_or(anchor.fallback_pt),
        DimAnchorKind::EntityVertex => {
            if let (Some(si), Some(ni)) = (anchor.subpath_idx, anchor.node_idx) {
                if let Some(sp) = ent.path.subpaths.get(si) {
                    if let Some(node) = sp.nodes.get(ni) {
                        return node.pos;
                    }
                }
            }
            ent.path
                .bbox(0.01)
                .map(|b| b.center())
                .unwrap_or(anchor.fallback_pt)
        }
        DimAnchorKind::EntityMidpoint => {
            if let (Some(si), Some(ni)) = (anchor.subpath_idx, anchor.node_idx) {
                if let Some(sp) = ent.path.subpaths.get(si) {
                    if !sp.nodes.is_empty() {
                        let a = sp.nodes[ni % sp.nodes.len()].pos;
                        let next_idx = if sp.closed {
                            (ni + 1) % sp.nodes.len()
                        } else {
                            (ni + 1).min(sp.nodes.len() - 1)
                        };
                        let b = sp.nodes[next_idx].pos;
                        return Point2::new((a.x + b.x) * 0.5, (a.y + b.y) * 0.5);
                    }
                }
            }
            ent.path
                .bbox(0.01)
                .map(|b| b.center())
                .unwrap_or(anchor.fallback_pt)
        }
        DimAnchorKind::BedPoint => anchor.fallback_pt,
    }
}

fn measure_canvas_dim(doc: &Document, dim: &CanvasDimension) -> Option<f64> {
    match dim.kind {
        CanvasDimKind::ObjectWidth => {
            let eid = dim.a.entity_id?;
            let bb = doc.entity(eid)?.path.bbox(0.01)?;
            Some(bb.width())
        }
        CanvasDimKind::ObjectHeight => {
            let eid = dim.a.entity_id?;
            let bb = doc.entity(eid)?.path.bbox(0.01)?;
            Some(bb.height())
        }
        CanvasDimKind::Diameter => {
            let eid = dim.a.entity_id?;
            let bb = doc.entity(eid)?.path.bbox(0.01)?;
            Some(bb.width().max(bb.height()))
        }
        CanvasDimKind::Radius => {
            let eid = dim.a.entity_id?;
            let bb = doc.entity(eid)?.path.bbox(0.01)?;
            Some(bb.width().max(bb.height()) * 0.5)
        }
        CanvasDimKind::EdgeLength => {
            let pa = resolve_dim_anchor(doc, &dim.a);
            if let Some(ref b_anc) = dim.b {
                let pb = resolve_dim_anchor(doc, b_anc);
                Some((pb.x - pa.x).hypot(pb.y - pa.y))
            } else {
                let eid = dim.a.entity_id?;
                let bb = doc.entity(eid)?.path.bbox(0.01)?;
                Some(bb.width().max(bb.height()))
            }
        }
        CanvasDimKind::DistanceX => {
            let pa = resolve_dim_anchor(doc, &dim.a);
            let pb = resolve_dim_anchor(doc, dim.b.as_ref()?);
            Some((pb.x - pa.x).abs())
        }
        CanvasDimKind::DistanceY => {
            let pa = resolve_dim_anchor(doc, &dim.a);
            let pb = resolve_dim_anchor(doc, dim.b.as_ref()?);
            Some((pb.y - pa.y).abs())
        }
        CanvasDimKind::DistanceAligned => {
            let pa = resolve_dim_anchor(doc, &dim.a);
            let pb = resolve_dim_anchor(doc, dim.b.as_ref()?);
            Some((pb.x - pa.x).hypot(pb.y - pa.y))
        }
    }
}

fn apply_canvas_dim_to_doc(
    doc: &mut Document,
    dim: &CanvasDimension,
    vars: &[SketchVariable],
) -> Result<f64, String> {
    let norm = normalize_dim_expr(&dim.target_expr);
    let raw_val = eval_sketch_expr(&norm, vars).map_err(|e| e.to_string())?;
    if !raw_val.is_finite() {
        return Err("Valor numérico inválido na cota".to_string());
    }
    if dim.reference_only {
        return Ok(measure_canvas_dim(doc, dim).unwrap_or(raw_val.abs()));
    }
    let target_val = raw_val.abs().max(0.05);

    match dim.kind {
        CanvasDimKind::ObjectWidth => {
            let eid = dim
                .a
                .entity_id
                .ok_or_else(|| "Cota de largura requer entidade".to_string())?;
            resize_entity_axis_preserving_radii(doc, eid, Some(target_val), None)?;
        }
        CanvasDimKind::ObjectHeight => {
            let eid = dim
                .a
                .entity_id
                .ok_or_else(|| "Cota de altura requer entidade".to_string())?;
            resize_entity_axis_preserving_radii(doc, eid, None, Some(target_val))?;
        }
        CanvasDimKind::Diameter | CanvasDimKind::Radius => {
            let eid = dim
                .a
                .entity_id
                .ok_or_else(|| "Cota radial requer entidade".to_string())?;
            let bb = doc
                .entity(eid)
                .and_then(|e| e.path.bbox(0.01))
                .ok_or_else(|| format!("Entidade {eid} não encontrada"))?;
            let desired_diam = if dim.kind == CanvasDimKind::Radius {
                target_val * 2.0
            } else {
                target_val
            };
            let s = desired_diam / bb.width().max(bb.height()).max(1e-6);
            transform_entities(doc, &[eid], &Transform2D::scale_around(s, s, bb.center()))
                .map_err(|e| e.to_string())?;
        }
        CanvasDimKind::EdgeLength => {
            let eid = dim
                .a
                .entity_id
                .ok_or_else(|| "Cota de aresta requer entidade".to_string())?;
            let pa = resolve_dim_anchor(doc, &dim.a);
            let pb = dim
                .b
                .as_ref()
                .map(|b| resolve_dim_anchor(doc, b))
                .unwrap_or(pa);
            let dx = pb.x - pa.x;
            let dy = pb.y - pa.y;
            let cur_len = dx.hypot(dy).max(1e-6);

            let mut moved_single_segment = false;
            if let (Some(si_a), Some(ni_a), Some(b_anc)) = (
                dim.a.subpath_idx,
                dim.a.node_idx,
                dim.b.as_ref(),
            ) {
                if b_anc.entity_id == Some(eid) {
                    if let (Some(si_b), Some(ni_b)) = (b_anc.subpath_idx, b_anc.node_idx) {
                        if si_a == si_b && ni_a != ni_b {
                            if let Some(ent) = doc.entity_mut(eid) {
                                if let Some(sp) = ent.path.subpaths.get(si_a) {
                                    if !sp.closed && sp.nodes.len() == 2 {
                                        let ux = dx / cur_len;
                                        let uy = dy / cur_len;
                                        let new_pos = Point2::new(
                                            pa.x + ux * target_val,
                                            pa.y + uy * target_val,
                                        );
                                        let _ = move_node(
                                            &mut ent.path,
                                            si_a,
                                            ni_b,
                                            new_pos.x,
                                            new_pos.y,
                                        );
                                        ent.clear_parametric();
                                        moved_single_segment = true;
                                    }
                                }
                            }
                        }
                    }
                }
            }
            if !moved_single_segment {
                let bb = doc
                    .entity(eid)
                    .and_then(|e| e.path.bbox(0.01))
                    .ok_or_else(|| format!("Entidade {eid} não encontrada"))?;
                let s = target_val / cur_len;
                transform_entities(doc, &[eid], &Transform2D::scale_around(s, s, bb.center()))
                    .map_err(|e| e.to_string())?;
            }
        }
        CanvasDimKind::DistanceX | CanvasDimKind::DistanceY | CanvasDimKind::DistanceAligned => {
            let b_anc = dim
                .b
                .as_ref()
                .ok_or_else(|| "Cota de distância requer dois alvos".to_string())?;
            let eid_b = b_anc
                .entity_id
                .ok_or_else(|| "Segundo alvo deve pertencer a um objeto".to_string())?;
            if doc.entity(eid_b).is_none() {
                return Err(format!("Entidade {eid_b} não encontrada"));
            }
            if dim.a.entity_id == Some(eid_b) && dim.kind != CanvasDimKind::DistanceAligned {
                if dim.kind == CanvasDimKind::DistanceX {
                    resize_entity_axis_preserving_radii(doc, eid_b, Some(target_val), None)?;
                } else {
                    resize_entity_axis_preserving_radii(doc, eid_b, None, Some(target_val))?;
                }
            } else {
                let pa = resolve_dim_anchor(doc, &dim.a);
                let pb = resolve_dim_anchor(doc, b_anc);
                let (dx, dy) = match dim.kind {
                    CanvasDimKind::DistanceX => {
                        let sign = if pb.x >= pa.x { 1.0 } else { -1.0 };
                        ((pa.x + sign * target_val) - pb.x, 0.0)
                    }
                    CanvasDimKind::DistanceY => {
                        let sign = if pb.y >= pa.y { 1.0 } else { -1.0 };
                        (0.0, (pa.y + sign * target_val) - pb.y)
                    }
                    CanvasDimKind::DistanceAligned => {
                        let vx = pb.x - pa.x;
                        let vy = pb.y - pa.y;
                        let len = vx.hypot(vy);
                        if len < 1e-6 {
                            (target_val, 0.0)
                        } else {
                            let ux = vx / len;
                            let uy = vy / len;
                            ((pa.x + ux * target_val) - pb.x, (pa.y + uy * target_val) - pb.y)
                        }
                    }
                    _ => (0.0, 0.0),
                };
                transform_entities(doc, &[eid_b], &Transform2D::translate(dx, dy))
                    .map_err(|e| e.to_string())?;
            }
        }
    }

    Ok(measure_canvas_dim(doc, dim).unwrap_or(target_val))
}

fn default_recent_store_path() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .or_else(|| std::env::var_os("XDG_CONFIG_HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("com.beeworks.lasercam").join("recent_files.json")
}

fn generate_thumbnail_svg(doc: &Document) -> String {
    use std::fmt::Write as _;
    let bw = doc.bed_width_mm.max(10.0);
    let bh = doc.bed_height_mm.max(10.0);
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;

    for e in &doc.entities {
        if !e.visible {
            continue;
        }
        if let Some(bb) = e.path.bbox(0.8) {
            min_x = min_x.min(bb.min_x);
            min_y = min_y.min(bb.min_y);
            max_x = max_x.max(bb.max_x);
            max_y = max_y.max(bb.max_y);
        }
    }
    if !min_x.is_finite() {
        min_x = 0.0;
        min_y = 0.0;
        max_x = bw;
        max_y = bh;
    }
    let span_x = (max_x - min_x).max(10.0);
    let span_y = (max_y - min_y).max(10.0);
    let pad_x = span_x * 0.14;
    let pad_y = span_y * 0.14;
    let vx = min_x - pad_x;
    let vy = min_y - pad_y;
    let vw = span_x + pad_x * 2.0;
    let vh = span_y + pad_y * 2.0;
    let stroke_w = (vw.max(vh) * 0.012).max(0.35);

    let mut out = String::with_capacity(1024);
    let _ = write!(
        out,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{vx:.2} {vy:.2} {vw:.2} {vh:.2}\" preserveAspectRatio=\"xMidYMid meet\">"
    );
    let _ = write!(
        out,
        "<rect x=\"{vx:.2}\" y=\"{vy:.2}\" width=\"{vw:.2}\" height=\"{vh:.2}\" fill=\"#0D0E10\"/>"
    );
    let _ = write!(
        out,
        "<rect x=\"0\" y=\"0\" width=\"{bw:.2}\" height=\"{bh:.2}\" fill=\"none\" stroke=\"#2A2E37\" stroke-width=\"{:.2}\" stroke-dasharray=\"{:.2} {:.2}\"/>",
        stroke_w * 0.8,
        stroke_w * 3.0,
        stroke_w * 2.0
    );

    for e in doc.entities.iter().filter(|e| e.visible).take(120) {
        let color = doc
            .layers
            .iter()
            .find(|l| l.id == e.layer_id)
            .map(|l| l.color_hex.as_str())
            .unwrap_or("#F5B800");
        let polylines = e.path.flatten(0.8);
        for (pts, closed) in polylines {
            if pts.len() < 2 {
                continue;
            }
            let mut d = String::new();
            for (idx, pt) in pts.iter().enumerate() {
                if idx == 0 {
                    let _ = write!(d, "M{:.2} {:.2}", pt.x, pt.y);
                } else {
                    let _ = write!(d, " L{:.2} {:.2}", pt.x, pt.y);
                }
            }
            if closed {
                d.push('Z');
            }
            let dash = if e.is_construction {
                " stroke-dasharray=\"2 2\""
            } else {
                ""
            };
            let _ = write!(
                out,
                "<path d=\"{d}\" fill=\"none\" stroke=\"{color}\" stroke-width=\"{stroke_w:.2}\" stroke-linejoin=\"round\"{dash}/>"
            );
        }
    }
    out.push_str("</svg>");
    out
}

impl AppState {
    /// Initializes BeeWorks desktop state with a sample nested tab (`1300x900 mm`).
    pub fn new_demo() -> Self {
        let doc = make_demo_document("Projeto BeeWorks 01", 1300.0, 900.0);
        let tab = DocumentTab {
            id: 1,
            doc,
            file_path: None,
            history: CommandHistory::default(),
            cam_plan: None,
            dirty: false,
            sketch: None,
            sketch_report: None,
            dimensions: Vec::new(),
            next_dim_id: 1,
            global_vars: default_global_vars(),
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
            machine_status: MachineStatusDto::default(),
            machine_conn: None,
            machine_backups: Vec::new(),
            machine_docs: Vec::new(),
            simulated_regs: BTreeMap::new(),
            simulate_mode: false,
            recent_store_path: default_recent_store_path(),
        }
    }

    pub fn active_tab(&self) -> &DocumentTab {
        self.tabs
            .iter()
            .find(|t| t.id == self.active_tab_id)
            .unwrap_or(&self.tabs[0])
    }

    pub fn active_tab_mut(&mut self) -> &mut DocumentTab {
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

    /// Checkpoint agrupado por operação + seleção (`MergeChangedData`): arrastos contínuos
    /// de campos/alças geram exatamente 1 passo de Undo.
    fn checkpoint_live_edit(&mut self, op: &str, ids: &[u64], merge_with_previous: bool) {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        op.hash(&mut hasher);
        ids.hash(&mut hasher);
        let key = hasher.finish();
        let tab = self.active_tab_mut();
        tab.history
            .checkpoint_merged(&tab.doc, key, merge_with_previous);
        tab.dirty = true;
    }

    /// Insere uma primitiva paramétrica na camada da caneta `pen_index` (1 checkpoint).
    fn commit_parametric(
        &mut self,
        pen_index: u8,
        meta: EntitySourceMeta,
        corner_radii: Option<[f64; 4]>,
        name: Option<String>,
    ) -> Result<WorkspaceSnapshot, String> {
        meta.build_path(corner_radii, CornerStyle::default())
            .map_err(|e| e.to_string())?;
        self.checkpoint_active();
        let tab = self.active_tab_mut();
        let layer_id = tab.doc.ensure_layer_for_pen(pen_index);
        tab.doc
            .add_parametric_entity(layer_id, meta, corner_radii, CornerStyle::default(), name)
            .map_err(|e| e.to_string())?;
        self.recompute_cam_if_present();
        Ok(self.snapshot())
    }

    /// Insere uma primitiva paramétrica (`Retângulo`, `Elipse`, `Polígono`) em 1 checkpoint.
    /// Retângulos recebem raios `[0; 4]` quando nenhum é informado (cantos editáveis no `F10`).
    pub fn add_primitive(&mut self, req: AddPrimitiveReq) -> Result<WorkspaceSnapshot, String> {
        let radii = match req.meta {
            EntitySourceMeta::Rectangle(rect) => {
                let max_r = rect.max_corner_radius();
                let r = req.corner_radii.unwrap_or([0.0; 4]);
                if r.iter().any(|v| !v.is_finite() || *v < 0.0) {
                    return Err("Raios de canto devem ser >= 0 mm".to_string());
                }
                Some(r.map(|v| v.min(max_r)))
            }
            _ => None,
        };
        let name = req.name.or_else(|| {
            Some(
                match &req.meta {
                    EntitySourceMeta::Rectangle(_) => "Retângulo",
                    EntitySourceMeta::EllipseArc(m) => match m.mode {
                        EllipseMode::Full => "Elipse",
                        EllipseMode::Pie => "Setor",
                        EllipseMode::Arc => "Arco",
                    },
                    EntitySourceMeta::PolygonStar(m) => m.kind.label(),
                    EntitySourceMeta::BSpline(_) => "B-Spline",
                    EntitySourceMeta::CommonShape(m) => m.kind.label(),
                    EntitySourceMeta::Impact(_) => "Impacto",
                }
                .to_string(),
            )
        });
        req.meta
            .build_path(radii, req.corner_style)
            .map_err(|e| e.to_string())?;
        self.checkpoint_active();
        let tab = self.active_tab_mut();
        let layer_id = tab.doc.ensure_layer_for_pen(req.pen_index);
        tab.doc
            .add_parametric_entity(layer_id, req.meta, radii, req.corner_style, name)
            .map_err(|e| e.to_string())?;
        self.recompute_cam_if_present();
        Ok(self.snapshot())
    }

    /// Ids visíveis e desbloqueados cuja origem paramétrica é `kind`
    /// (duplo clique no ícone da ferramenta seleciona formas equivalentes).
    pub fn entity_ids_with_primitive(&self, kind: PrimitiveKind) -> Vec<u64> {
        self.active_tab()
            .doc
            .entities
            .iter()
            .filter(|e| e.visible && !e.locked)
            .filter(|e| e.source_meta.as_ref().map(|m| m.kind()) == Some(kind))
            .map(|e| e.id)
            .collect()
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
                    corner_style: e.corner_style,
                    is_construction: e.is_construction,
                    source_meta: e.source_meta.clone(),
                    corner_round_mm: e.corner_round_radius(),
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

fn encode_raster_preview_png_base64(raster: &RasterEntity) -> String {
    use image::codecs::png::PngEncoder;
    use image::{ExtendedColorType, ImageEncoder};

    let dithered = apply_raster_pipeline(raster);
    let expected = (raster.pixel_width as usize).saturating_mul(raster.pixel_height as usize);
    if raster.pixel_width == 0 || raster.pixel_height == 0 || dithered.len() < expected {
        return String::new();
    }
    let mut rgba = Vec::with_capacity(expected * 4);
    for &px in dithered.iter().take(expected) {
        if px < 128 {
            // Âmbar BeeWorks #F5B800 para pontos de queima (ZERO vermelho)
            rgba.extend_from_slice(&[245, 184, 0, 235]);
        } else {
            rgba.extend_from_slice(&[0, 0, 0, 0]);
        }
    }
    let mut png_bytes = Vec::new();
    let encoder = PngEncoder::new(&mut png_bytes);
    if encoder
        .write_image(
            &rgba,
            raster.pixel_width,
            raster.pixel_height,
            ExtendedColorType::Rgba8,
        )
        .is_err()
    {
        return String::new();
    }
    BASE64_STANDARD.encode(&png_bytes)
}

        let resolved_dimensions = active
            .dimensions
            .iter()
            .filter(|d| {
                d.a.entity_id.is_none_or(|eid| doc.entity(eid).is_some())
                    && d.b
                        .as_ref()
                        .and_then(|b| b.entity_id)
                        .is_none_or(|eid| doc.entity(eid).is_some())
            })
            .cloned()
            .map(|mut d| {
                if let Some(m) = measure_canvas_dim(doc, &d) {
                    d.value_mm = m;
                }
                d
            })
            .collect();

        let rasters = doc
            .rasters
            .iter()
            .map(|r| RenderRasterDto {
                id: r.id,
                layer_id: r.layer_id,
                origin_x_mm: r.pos_mm.x,
                origin_y_mm: r.pos_mm.y,
                width_mm: r.width_mm,
                height_mm: r.height_mm,
                pixel_width: r.pixel_width,
                pixel_height: r.pixel_height,
                dpi_x: r.dpi_x,
                dpi_y: r.dpi_y,
                pipeline: r.pipeline.clone(),
                preview_png_base64: encode_raster_preview_png_base64(r),
            })
            .collect();

        let job_origin = {
            let out_ids: Vec<u64> = doc
                .entities
                .iter()
                .filter(|e| {
                    e.visible
                        && !e.is_construction
                        && doc
                            .layers
                            .iter()
                            .find(|l| l.id == e.layer_id)
                            .is_some_and(|l| l.params.is_output)
                })
                .map(|e| e.id)
                .collect();
            let vis_ids: Vec<u64> = doc
                .entities
                .iter()
                .filter(|e| e.visible && !e.is_construction)
                .map(|e| e.id)
                .collect();
            let bb = doc.selection_bbox(&out_ids).or(doc.selection_bbox(&vis_ids));
            bb.map(|b| {
                compute_job_origin(Some(b), self.opt_cfg.origin_mode, self.opt_cfg.start_origin)
            })
        };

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
            dimensions: resolved_dimensions,
            global_vars: active.global_vars.clone(),
            rasters,
            job_origin,
            doc_file_path: active.file_path.clone(),
            doc_dirty: active.dirty,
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
        let mut empty_doc = Document::new(name, bed_w, bed_h);
        empty_doc.prune_empty_layers();
        self.tabs.push(DocumentTab {
            id,
            doc: empty_doc,
            file_path: None,
            history: CommandHistory::default(),
            cam_plan: None,
            dirty: false,
            sketch: None,
            sketch_report: None,
            dimensions: Vec::new(),
            next_dim_id: 1,
            global_vars: default_global_vars(),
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
            let mut doc = Document::new(format!("Sem Título-{new_id}"), 1300.0, 900.0);
            doc.prune_empty_layers();
            self.tabs[0] = DocumentTab {
                id: new_id,
                doc,
                file_path: None,
                history: CommandHistory::default(),
                cam_plan: None,
                dirty: false,
                sketch: None,
                sketch_report: None,
                dimensions: Vec::new(),
                next_dim_id: 1,
                global_vars: default_global_vars(),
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
        tab.file_path = None;
        tab.cam_plan = None;
        tab.sketch = None;
        tab.sketch_report = None;
        tab.dimensions.clear();
        tab.next_dim_id = 1;
        tab.global_vars = default_global_vars();
        tab.doc.prune_empty_layers();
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
        // Valida raio <= min(w, h) / 2 com a mesma regra do gerador clássico.
        Path2D::rectangle(req.x, req.y, req.width, req.height, req.corner_radius_mm)
            .map_err(|e| e.to_string())?;
        let meta = RectangleMeta::axis_aligned(req.x, req.y, req.width, req.height)
            .map_err(|e| e.to_string())?;
        let r = req.corner_radius_mm.max(0.0);
        self.commit_parametric(
            req.pen_index,
            EntitySourceMeta::Rectangle(meta),
            Some([r; 4]),
            req.name,
        )
    }

    pub fn add_ellipse(&mut self, req: AddEllipseReq) -> Result<WorkspaceSnapshot, String> {
        let meta =
            EllipseMeta::axis_aligned(req.cx, req.cy, req.rx, req.ry).map_err(|e| e.to_string())?;
        self.commit_parametric(req.pen_index, EntitySourceMeta::EllipseArc(meta), None, req.name)
    }

    pub fn add_polygon(&mut self, req: AddPolygonReq) -> Result<WorkspaceSnapshot, String> {
        if req.sides < 3 {
            return Err("Polígono requer ao menos 3 lados".to_string());
        }
        let meta = PolygonStarMeta::new(
            req.cx,
            req.cy,
            req.radius,
            PolygonKind::Polygon,
            u32::try_from(req.sides).unwrap_or(u32::MAX),
            0,
        )
        .map_err(|e| e.to_string())?;
        self.commit_parametric(req.pen_index, EntitySourceMeta::PolygonStar(meta), None, req.name)
    }

    /// Cria `Polígono` / `Estrela` / `Estrela Complexa` paramétrico (nitidez saneada pelo tipo).
    pub fn add_polygon_star(&mut self, req: AddPolygonStarReq) -> Result<WorkspaceSnapshot, String> {
        let meta = PolygonStarMeta::new(
            req.cx,
            req.cy,
            req.radius,
            req.kind,
            req.points,
            req.sharpness,
        )
        .map_err(|e| e.to_string())?;
        let label = req.name.unwrap_or_else(|| req.kind.label().to_string());
        self.commit_parametric(
            req.pen_index,
            EntitySourceMeta::PolygonStar(meta),
            None,
            Some(label),
        )
    }

    /// Atualiza ao vivo tipo/ângulos de elipses paramétricas (ignora outras entidades).
    pub fn update_ellipse_arc_params(
        &mut self,
        req: UpdateEllipseArcReq,
    ) -> Result<WorkspaceSnapshot, String> {
        let mut updates: Vec<(u64, EllipseMeta)> = Vec::new();
        for &id in &req.ids {
            let Some(cur) = self.active_tab().doc.entity(id).and_then(|e| e.ellipse_meta()) else {
                continue;
            };
            let mode = req.mode.unwrap_or(cur.mode);
            let mut start = req.start_deg.unwrap_or(cur.start_deg);
            let mut end = req.end_deg.unwrap_or(cur.end_deg);
            if req.swap_direction {
                std::mem::swap(&mut start, &mut end);
            }
            let next = cur.with_arc(mode, start, end).map_err(|e| e.to_string())?;
            next.build_path().map_err(|e| e.to_string())?;
            if next != *cur {
                updates.push((id, next));
            }
        }
        if updates.is_empty() {
            return if req
                .ids
                .iter()
                .any(|&id| self.active_tab().doc.entity(id).and_then(|e| e.ellipse_meta()).is_some())
            {
                Ok(self.snapshot())
            } else {
                Err("Nenhuma elipse paramétrica selecionada".to_string())
            };
        }
        self.checkpoint_live_edit("ellipse_arc", &req.ids, req.merge_with_previous);
        let tab = self.active_tab_mut();
        for (id, meta) in updates {
            if let Some(ent) = tab.doc.entity_mut(id) {
                ent.source_meta = Some(EntitySourceMeta::EllipseArc(meta));
                if ent.rebuild_from_meta().is_err() {
                    ent.clear_parametric();
                }
            }
        }
        self.recompute_cam_if_present();
        Ok(self.snapshot())
    }

    /// Atualiza ao vivo tipo, pontas e nitidez de polígonos/estrelas paramétricos.
    pub fn update_polygon_star_params(
        &mut self,
        req: UpdatePolygonStarReq,
    ) -> Result<WorkspaceSnapshot, String> {
        let mut updates: Vec<(u64, PolygonStarMeta)> = Vec::new();
        let mut any_polygon = false;
        for &id in &req.ids {
            let Some(cur) = self.active_tab().doc.entity(id).and_then(|e| e.polygon_meta()) else {
                continue;
            };
            any_polygon = true;
            let mut next = *cur;
            if let Some(kind) = req.kind {
                next.kind = kind;
            }
            if let Some(points) = req.points {
                next.points = points;
            }
            if let Some(sharpness) = req.sharpness {
                next.sharpness = sharpness;
            }
            let next = next.sanitized();
            next.build_path().map_err(|e| e.to_string())?;
            if next != *cur {
                updates.push((id, next));
            }
        }
        if !any_polygon {
            return Err("Nenhum polígono/estrela paramétrico selecionado".to_string());
        }
        if updates.is_empty() {
            return Ok(self.snapshot());
        }
        self.checkpoint_live_edit("polygon_star", &req.ids, req.merge_with_previous);
        let tab = self.active_tab_mut();
        for (id, meta) in updates {
            if let Some(ent) = tab.doc.entity_mut(id) {
                ent.source_meta = Some(EntitySourceMeta::PolygonStar(meta));
                if ent.name.as_deref().is_some_and(is_auto_polygon_label) {
                    ent.name = Some(meta.kind.label().to_string());
                }
                if ent.rebuild_from_meta().is_err() {
                    ent.clear_parametric();
                }
            }
        }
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
        tab.dimensions.retain(|d| {
            let linked_a = d.a.entity_id.is_some_and(|eid| ids.contains(&eid));
            let linked_b = d
                .b
                .as_ref()
                .and_then(|b| b.entity_id)
                .is_some_and(|eid| ids.contains(&eid));
            !(linked_a || linked_b)
        });
        tab.doc.prune_empty_layers();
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
            let layer_id = tab.doc.ensure_layer_for_pen((item.layer_id % 16) as u8);
            tab.doc.add_entity_like(&item, &xf, layer_id);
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
            tab.doc.add_entity_like(&item, &xf, item.layer_id);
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
        tab.doc.prune_empty_layers();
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
        let mut updates: Vec<(u64, Entity)> = Vec::new();
        {
            let doc = &self.active_tab().doc;
            for &id in &req.ids {
                let Some(ent) = doc.entity(id) else {
                    continue;
                };
                let mut next = ent.clone();
                if ent.corner_radii.is_some() || ent.rectangle_meta().is_some() {
                    let Some(rect) = rectangle_meta_for(ent) else {
                        continue;
                    };
                    let max_r = (rect.max_corner_radius() - 1e-4).max(0.0);
                    let r = req.radius_mm.min(max_r);
                    next.path = rect
                        .build_path(Some([r; 4]), ent.corner_style)
                        .map_err(|e| e.to_string())?;
                    next.corner_radii = Some([r; 4]);
                    next.source_meta = Some(EntitySourceMeta::Rectangle(rect));
                } else {
                    // Arredondamento vivo: parte sempre da origem de cantos vivos.
                    next.set_corner_rounding(req.radius_mm)
                        .map_err(|e| e.to_string())?;
                }
                updates.push((id, next));
            }
        }
        if updates.is_empty() {
            return Err("Nenhuma entidade válida selecionada".to_string());
        }
        self.checkpoint_active();
        let tab = self.active_tab_mut();
        for (id, next) in updates {
            if let Some(ent) = tab.doc.entity_mut(id) {
                *ent = next;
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

    pub fn distribute_selection(&mut self, req: DistributeReq) -> Result<WorkspaceSnapshot, String> {
        if req.ids.len() < 2 {
            return Err("Selecione pelo menos 2 objetos para distribuir".to_string());
        }
        self.checkpoint_active();
        let tab = self.active_tab_mut();
        distribute_entities(&mut tab.doc, &req.ids, req.op.into(), req.to_bed)
            .map_err(|e| e.to_string())?;
        self.recompute_cam_if_present();
        Ok(self.snapshot())
    }

    pub fn auto_boundary_selection(&mut self, ids: &[u64]) -> Result<WorkspaceSnapshot, String> {
        if ids.is_empty() {
            return Err("Selecione pelo menos 1 objeto fechado".to_string());
        }
        let (paths, layer_id) = {
            let doc = &self.active_tab().doc;
            let mut paths = Vec::new();
            let mut layer = 0u32;
            for &id in ids {
                if let Some(ent) = doc.entity(id) {
                    if paths.is_empty() {
                        layer = ent.layer_id;
                    }
                    paths.push(ent.path.clone());
                }
            }
            (paths, layer)
        };
        let boundary = auto_boundary(&paths, 0.05).map_err(|e| e.to_string())?;
        self.checkpoint_active();
        let tab = self.active_tab_mut();
        tab.doc
            .add_entity(layer_id, boundary, Some("Limite Externo".to_string()));
        self.recompute_cam_if_present();
        Ok(self.snapshot())
    }

    pub fn array_rect_selection(&mut self, req: ArrayRectReq) -> Result<WorkspaceSnapshot, String> {
        if req.ids.is_empty() {
            return Err("Nenhuma entidade selecionada".to_string());
        }
        self.checkpoint_active();
        let tab = self.active_tab_mut();
        array_clone(
            &mut tab.doc,
            &req.ids,
            req.count_x,
            req.count_y,
            req.offset_x_mm,
            req.offset_y_mm,
            req.dislocation_x_mm,
            req.dislocation_y_mm,
        )
        .map_err(|e| e.to_string())?;
        self.recompute_cam_if_present();
        Ok(self.snapshot())
    }

    pub fn array_circular_selection(
        &mut self,
        req: ArrayCircularReq,
    ) -> Result<WorkspaceSnapshot, String> {
        if req.ids.is_empty() {
            return Err("Nenhuma entidade selecionada".to_string());
        }
        self.checkpoint_active();
        let tab = self.active_tab_mut();
        array_clone_circular(
            &mut tab.doc,
            &req.ids,
            req.count,
            req.radius_mm,
            req.total_angle_deg,
            req.rotate_copies,
            None,
        )
        .map_err(|e| e.to_string())?;
        self.recompute_cam_if_present();
        Ok(self.snapshot())
    }

    pub fn offset_copies_selection(
        &mut self,
        req: OffsetCopiesReq,
    ) -> Result<WorkspaceSnapshot, String> {
        if req.ids.is_empty() {
            return Err("Nenhuma entidade selecionada".to_string());
        }
        self.checkpoint_active();
        let tab = self.active_tab_mut();
        offset_copies(
            &mut tab.doc,
            &req.ids,
            req.step_mm,
            req.copies,
            req.keep_original,
        )
        .map_err(|e| e.to_string())?;
        self.recompute_cam_if_present();
        Ok(self.snapshot())
    }

    pub fn rename_entity(&mut self, req: RenameEntityReq) -> Result<WorkspaceSnapshot, String> {
        self.set_entity_flags(EntityFlagsReq {
            id: req.id,
            visible: None,
            locked: None,
            name: Some(req.name),
        })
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
        tab.doc.prune_empty_layers();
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
                ent.clear_parametric();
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
        tab.doc.prune_empty_layers();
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
        if let Some(saved) = tab
            .doc
            .layers
            .iter()
            .find(|l| l.id == req.layer_id)
            .map(|l| l.params.clone())
        {
            tab.doc.save_layer_preset(&saved);
        }
        self.recompute_cam_if_present();
        Ok(self.snapshot())
    }

    pub fn move_layer_order(&mut self, req: MoveLayerReq) -> Result<WorkspaceSnapshot, String> {
        if self.active_tab().doc.layers.len() < 2 {
            return Ok(self.snapshot());
        }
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
                tab.doc.prune_empty_layers();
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
                tab.doc.prune_empty_layers();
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
        tab.doc.prune_empty_layers();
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
        tab.doc.prune_empty_layers();
        tab.cam_plan = None;
        Ok(self.snapshot())
    }

    pub fn export_svg_string(&self) -> Result<String, String> {
        Ok(export_svg(&self.active_tab().doc, &ExportOptions::default()))
    }

    fn write_bytes_atomic(target: &Path, bytes: &[u8]) -> Result<(), String> {
        if let Some(parent) = target.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| format!("Falha ao preparar pasta de destino: {e}"))?;
            }
        }
        let tmp_name = format!(
            ".{}.bw_tmp",
            target
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("export")
        );
        let tmp_path = target.with_file_name(tmp_name);
        std::fs::write(&tmp_path, bytes)
            .map_err(|e| format!("Falha ao gravar arquivo temporário: {e}"))?;
        if let Err(_rename_err) = std::fs::rename(&tmp_path, target) {
            std::fs::write(target, bytes)
                .map_err(|e| format!("Falha ao gravar arquivo: {e}"))?;
            let _ = std::fs::remove_file(&tmp_path);
        }
        Ok(())
    }

    fn encode_doc_with_format(
        &self,
        doc: &Document,
        fmt: &str,
        opts: &ExportOptions,
        eps_opts: &EpsExportOptions,
        raster_opts: (u32, bool, bool),
    ) -> Result<(Vec<u8>, &'static str, &'static str), String> {
        let (dpi, transparent_bg, page_bounds) = raster_opts;
        match fmt {
            "svg" => Ok((
                export_svg(doc, opts).into_bytes(),
                "svg",
                "image/svg+xml",
            )),
            "dxf" => Ok((
                export_dxf(doc, opts).into_bytes(),
                "dxf",
                "application/dxf",
            )),
            "plt" | "hpgl" => Ok((
                export_plt(doc, opts).into_bytes(),
                "plt",
                "application/vnd.hp-hpgl",
            )),
            "pdf" => Ok((
                export_pdf(doc, opts).map_err(|e| e.to_string())?,
                "pdf",
                "application/pdf",
            )),
            "eps" | "ps" => Ok((
                export_eps(doc, eps_opts).into_bytes(),
                "eps",
                "application/postscript",
            )),
            "ai" => Ok((
                export_ai(doc, opts).map_err(|e| e.to_string())?,
                "ai",
                "application/postscript",
            )),
            "png" | "jpg" | "jpeg" | "bmp" | "webp" => {
                let (rf, ext, mime, transp) = match fmt {
                    "png" => (RasterExportFormat::Png, "png", "image/png", transparent_bg),
                    "webp" => (RasterExportFormat::Webp, "webp", "image/webp", transparent_bg),
                    "bmp" => (RasterExportFormat::Bmp, "bmp", "image/bmp", false),
                    _ => (RasterExportFormat::Jpg, "jpg", "image/jpeg", false),
                };
                let bytes = export_raster(doc, opts, rf, dpi, transp, page_bounds)
                    .map_err(|e| e.to_string())?;
                Ok((bytes, ext, mime))
            }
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
                Ok((compiled.raw_bytes, "rd", "application/octet-stream"))
            }
            other => Err(format!("Formato de exportação não suportado: {other}")),
        }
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

        let (bytes, ext, mime) = self.encode_doc_with_format(
            doc,
            &fmt,
            &opts,
            &EpsExportOptions::default(),
            (150, true, false),
        )?;

        Ok(ExportedFileDto {
            filename: format!("{stem}.{ext}"),
            mime: mime.to_string(),
            byte_len: bytes.len(),
            content_base64: BASE64_STANDARD.encode(&bytes),
        })
    }

    pub fn export_document_to_path(&mut self, req: ExportToPathReq) -> Result<ExportedFileDto, String> {
        let raw_path = req.path.trim();
        if raw_path.is_empty() {
            return Err("Caminho de exportação inválido".to_string());
        }
        let target_path = PathBuf::from(raw_path);
        let fmt = req
            .format
            .as_deref()
            .map(|s| s.trim().to_ascii_lowercase())
            .filter(|s| !s.is_empty())
            .or_else(|| {
                target_path
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|e| e.to_ascii_lowercase())
            })
            .unwrap_or_else(|| "svg".to_string());

        let doc_raw = &self.active_tab().doc;
        let sel_slice = if req.only_selected && !req.selected_ids.is_empty() {
            Some(req.selected_ids.as_slice())
        } else {
            None
        };
        let filtered_doc = filter_document_for_export(doc_raw, req.only_output_layers, sel_slice);
        let opts = ExportOptions {
            only_output_layers: req.only_output_layers,
        };
        let page_bounds = req.bounds_mode.as_deref() == Some("page");
        let eps_opts = EpsExportOptions {
            ps_level: match req.eps_ps_level.as_deref() {
                Some("level3") => EpsPsLevel::Level3,
                _ => EpsPsLevel::Level2,
            },
            color_space: match req.eps_color_space.as_deref() {
                Some("cmyk") => EpsColorSpace::Cmyk,
                Some("grayscale") => EpsColorSpace::Grayscale,
                _ => EpsColorSpace::Rgb,
            },
            text_as_curves: req.text_as_curves.unwrap_or(true),
            bounds_mode: if page_bounds {
                EpsBoundsMode::Page
            } else {
                EpsBoundsMode::Objects
            },
            stroke_width_pt: 0.5,
        };
        let dpi = req.dpi.unwrap_or(150);
        let transparent_bg = req.transparent_bg.unwrap_or(true);

        let (bytes, ext, mime) = self.encode_doc_with_format(
            &filtered_doc,
            &fmt,
            &opts,
            &eps_opts,
            (dpi, transparent_bg, page_bounds),
        )?;
        let final_path = if target_path.extension().is_some() {
            target_path
        } else {
            target_path.with_extension(ext)
        };
        Self::write_bytes_atomic(&final_path, &bytes)?;

        let filename = final_path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("exportado")
            .to_string();
        Ok(ExportedFileDto {
            filename,
            mime: mime.to_string(),
            byte_len: bytes.len(),
            content_base64: String::new(),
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
            origin_mode: req.origin_mode,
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
            tab.doc.prune_empty_layers();
            tab.cam_plan = Some(build_cam_plan(&tab.doc, &check_cfg, &opt_cfg, hourly, mat));
            count
        };
        Ok((removed, self.snapshot()))
    }

    fn compile_current_job_full(&mut self) -> Result<(CompiledJob, CompiledSummaryDto), String> {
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

        let summary = CompiledSummaryDto {
            profile: compiled.profile,
            raw_bytes_len: compiled.raw_bytes.len(),
            packet_count: compiled.packets.len(),
            max_packet_len,
            estimated_total_time_s: compiled.stats.estimated_total_time_s,
            header_preview_hex,
            work_bbox: compiled.work_bbox,
        };
        Ok((compiled, summary))
    }

    pub fn compile_current_job(&mut self) -> Result<CompiledSummaryDto, String> {
        self.compile_current_job_full().map(|(_, summary)| summary)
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
            corner_style: ent.corner_style,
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
            NodeEditOp::MoveHandleMirror {
                subpath_idx,
                node_idx,
                is_out,
                new_pos,
                mirror,
            } => move_node_handle_mirror(&mut path, subpath_idx, node_idx, is_out, new_pos, mirror),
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
            ent.clear_parametric();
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
            ent.clear_parametric();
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

    /// Replaces a single subpath of an existing entity atomically (used when resuming an open curve).
    pub fn replace_entity_subpath(
        &mut self,
        entity_id: u64,
        subpath_idx: usize,
        subpath: SubPath,
    ) -> Result<WorkspaceSnapshot, String> {
        if subpath.nodes.len() < 2 {
            return Err("Curva Bézier requer ao menos 2 nós".to_string());
        }
        let mut path = self
            .active_tab()
            .doc
            .entity(entity_id)
            .ok_or_else(|| format!("Entidade {entity_id} não encontrada"))?
            .path
            .clone();
        let slot = path
            .subpaths
            .get_mut(subpath_idx)
            .ok_or_else(|| "Subcaminho não encontrado".to_string())?;
        *slot = subpath;

        self.checkpoint_active();
        if let Some(ent) = self.active_tab_mut().doc.entity_mut(entity_id) {
            ent.path = path;
            ent.clear_parametric();
        }
        self.recompute_cam_if_present();
        Ok(self.snapshot())
    }

    /// Creates a smoothed Bézier curve from mixed freehand & straight (`Tab`) segments atomically.
    pub fn add_freehand_strokes(
        &mut self,
        req: AddFreehandStrokesReq,
    ) -> Result<WorkspaceSnapshot, String> {
        let path = fit_freehand_strokes_with_corners(
            &req.segments,
            req.closed,
            req.smooth_tol_mm.clamp(0.05, 5.0),
        )
        .map_err(|e| e.to_string())?;
        self.checkpoint_active();
        let tab = self.active_tab_mut();
        let layer_id = tab.doc.ensure_layer_for_pen(req.pen_index);
        tab.doc
            .add_entity(layer_id, path, Some("Mão Livre".to_string()));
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

    /// Compatibilidade (desktop/CLI): estrela simples por razão interna → nitidez equivalente.
    pub fn add_star_polygon(&mut self, req: AddStarPolygonReq) -> Result<WorkspaceSnapshot, String> {
        if req.sides < 3 {
            return Err("Polígono/estrela requer ao menos 3 pontas".to_string());
        }
        let points = u32::try_from(req.sides).unwrap_or(u32::MAX);
        let (kind, sharpness) = if req.is_star {
            (
                PolygonKind::Star,
                star_sharpness_from_inner_ratio(points, req.inner_ratio),
            )
        } else {
            (PolygonKind::Polygon, 0)
        };
        self.add_polygon_star(AddPolygonStarReq {
            cx: req.cx,
            cy: req.cy,
            radius: req.outer_r,
            kind,
            points,
            sharpness,
            pen_index: req.pen_index,
            name: req.name,
        })
    }

    /// Elipse / Arco / Setor paramétrico (ângulos anti-horários visuais, convenção Corel).
    pub fn add_ellipse_mode(&mut self, req: AddEllipseModeReq) -> Result<WorkspaceSnapshot, String> {
        let meta = EllipseMeta::axis_aligned(req.cx, req.cy, req.rx, req.ry)
            .and_then(|m| m.with_arc(req.mode, req.start_deg, req.end_deg))
            .map_err(|e| e.to_string())?;
        let label = match req.mode {
            EllipseMode::Full => "Elipse",
            EllipseMode::Pie => "Setor",
            EllipseMode::Arc => "Arco",
        };
        self.commit_parametric(
            req.pen_index,
            EntitySourceMeta::EllipseArc(meta),
            None,
            Some(label.to_string()),
        )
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
        Ok(self.commit_generated_path(req.pen_index, path, format!("Texto: {}", req.text)))
    }

    fn commit_generated_path(
        &mut self,
        pen_index: u8,
        path: Path2D,
        label: String,
    ) -> WorkspaceSnapshot {
        self.checkpoint_active();
        let tab = self.active_tab_mut();
        let layer_id = tab.doc.ensure_layer_for_pen(pen_index);
        tab.doc.add_entity(layer_id, path, Some(label));
        self.recompute_cam_if_present();
        self.snapshot()
    }

    pub fn add_rect_3_points(&mut self, req: Add3PointsReq) -> Result<WorkspaceSnapshot, String> {
        let meta =
            RectangleMeta::from_three_points(req.p1, req.p2, req.p3).map_err(|e| e.to_string())?;
        self.commit_parametric(
            req.pen_index,
            EntitySourceMeta::Rectangle(meta),
            Some([0.0; 4]),
            Some("Retângulo 3P".to_string()),
        )
    }

    pub fn add_ellipse_3_points(&mut self, req: Add3PointsReq) -> Result<WorkspaceSnapshot, String> {
        let meta =
            EllipseMeta::from_three_points(req.p1, req.p2, req.p3).map_err(|e| e.to_string())?;
        self.commit_parametric(
            req.pen_index,
            EntitySourceMeta::EllipseArc(meta),
            None,
            Some("Elipse 3P".to_string()),
        )
    }

    /// Espiral Simétrica/Logarítmica (Bézier suave) ajustada à caixa, com fator de expansão.
    pub fn add_spiral(&mut self, req: AddSpiralReq) -> Result<WorkspaceSnapshot, String> {
        let [w, h] = req
            .size_mm
            .unwrap_or([req.radius_mm * 2.0, req.radius_mm * 2.0]);
        if !req.cx.is_finite() || !req.cy.is_finite() {
            return Err("Centro da espiral inválido".to_string());
        }
        let path = create_spiral_in_box(
            Point2::new(req.cx - w * 0.5, req.cy - h * 0.5),
            Point2::new(req.cx + w * 0.5, req.cy + h * 0.5),
            req.turns,
            req.logarithmic,
            req.expansion.unwrap_or(50.0),
        )
        .map_err(|e| e.to_string())?;
        Ok(self.commit_generated_path(req.pen_index, path, format!("Espiral {}v", req.turns)))
    }

    /// Forma Comum paramétrica (glifo editável, continua viva ao mover/girar/escalar).
    pub fn add_common_shape(&mut self, req: AddCommonShapeReq) -> Result<WorkspaceSnapshot, String> {
        let mut meta = CommonShapeMeta::in_box(
            Point2::new(req.x, req.y),
            Point2::new(req.x + req.width, req.y + req.height),
            req.kind,
        )
        .map_err(|e| e.to_string())?;
        if let Some(g) = req.glyph {
            meta = meta.with_glyph(g);
        }
        self.commit_parametric(
            req.pen_index,
            EntitySourceMeta::CommonShape(meta),
            None,
            Some(req.kind.label().to_string()),
        )
    }

    /// Atualiza ao vivo tipo/glifo de Formas Comuns paramétricas.
    pub fn update_common_shape_params(
        &mut self,
        req: UpdateCommonShapeReq,
    ) -> Result<WorkspaceSnapshot, String> {
        let mut updates: Vec<(u64, CommonShapeMeta)> = Vec::new();
        let mut any = false;
        for &id in &req.ids {
            let Some(cur) = self.active_tab().doc.entity(id).and_then(|e| e.common_shape_meta())
            else {
                continue;
            };
            any = true;
            let mut next = *cur;
            if let Some(kind) = req.kind {
                next = next.with_kind(kind);
            }
            if let Some(g) = req.glyph {
                next = next.with_glyph(g);
            }
            if let Some((axis, v)) = req.glyph_axis {
                let mut g = next.glyph;
                if let Some(slot) = g.get_mut(axis) {
                    *slot = v;
                }
                next = next.with_glyph(g);
            }
            next.build_path().map_err(|e| e.to_string())?;
            if next != *cur {
                updates.push((id, next));
            }
        }
        if !any {
            return Err("Nenhuma Forma Comum paramétrica selecionada".to_string());
        }
        if updates.is_empty() {
            return Ok(self.snapshot());
        }
        self.checkpoint_live_edit("common_shape", &req.ids, req.merge_with_previous);
        let tab = self.active_tab_mut();
        for (id, meta) in updates {
            if let Some(ent) = tab.doc.entity_mut(id) {
                let old_label = ent.common_shape_meta().map(|m| m.kind.label());
                if ent.name.as_deref().is_some() && ent.name.as_deref() == old_label {
                    ent.name = Some(meta.kind.label().to_string());
                }
                ent.source_meta = Some(EntitySourceMeta::CommonShape(meta));
                if ent.rebuild_from_meta().is_err() {
                    ent.clear_parametric();
                }
            }
        }
        self.recompute_cam_if_present();
        Ok(self.snapshot())
    }

    /// Atualiza ao vivo raios/miolo de Impactos paramétricos.
    pub fn update_impact_params(
        &mut self,
        req: UpdateImpactReq,
    ) -> Result<WorkspaceSnapshot, String> {
        let mut updates: Vec<(u64, ImpactMeta)> = Vec::new();
        let mut any = false;
        for &id in &req.ids {
            let Some(cur) = self.active_tab().doc.entity(id).and_then(|e| e.impact_meta()) else {
                continue;
            };
            any = true;
            let mut next = *cur;
            if let Some(r) = req.rays {
                next.rays = r;
            }
            if let Some(p) = req.inner_pct {
                next.inner_pct = p;
            }
            let next = next.sanitized();
            if next != *cur {
                updates.push((id, next));
            }
        }
        if !any {
            return Err("Nenhum Impacto paramétrico selecionado".to_string());
        }
        if updates.is_empty() {
            return Ok(self.snapshot());
        }
        self.checkpoint_live_edit("impact", &req.ids, req.merge_with_previous);
        let tab = self.active_tab_mut();
        for (id, meta) in updates {
            if let Some(ent) = tab.doc.entity_mut(id) {
                ent.source_meta = Some(EntitySourceMeta::Impact(meta));
                if ent.rebuild_from_meta().is_err() {
                    ent.clear_parametric();
                }
            }
        }
        self.recompute_cam_if_present();
        Ok(self.snapshot())
    }

    /// Insere uma B-Spline paramétrica (1 checkpoint).
    pub fn add_bspline(&mut self, req: AddBSplineReq) -> Result<WorkspaceSnapshot, String> {
        let meta = BSplineMeta::new(req.control_points, req.closed).map_err(|e| e.to_string())?;
        self.commit_parametric(
            req.pen_index,
            EntitySourceMeta::BSpline(meta),
            None,
            Some(req.name.unwrap_or_else(|| "B-Spline".to_string())),
        )
    }

    /// Substitui os CVs de uma B-Spline existente (arrasto `F10` com `merge_with_previous`).
    pub fn update_bspline(&mut self, req: UpdateBSplineReq) -> Result<WorkspaceSnapshot, String> {
        let Some(cur) = self
            .active_tab()
            .doc
            .entity(req.entity_id)
            .and_then(|e| e.bspline_meta())
            .cloned()
        else {
            return Err("A entidade não é uma B-Spline paramétrica".to_string());
        };
        let next = BSplineMeta::new(req.control_points, req.closed).map_err(|e| e.to_string())?;
        if next == cur {
            return Ok(self.snapshot());
        }
        self.checkpoint_live_edit("bspline_cvs", &[req.entity_id], req.merge_with_previous);
        self.replace_bspline_meta(req.entity_id, next);
        Ok(self.snapshot())
    }

    /// Estende uma B-Spline aberta a partir do primeiro ou do último CV (1 checkpoint).
    pub fn extend_bspline(&mut self, req: ExtendBSplineReq) -> Result<WorkspaceSnapshot, String> {
        let Some(cur) = self
            .active_tab()
            .doc
            .entity(req.entity_id)
            .and_then(|e| e.bspline_meta())
            .cloned()
        else {
            return Err("A entidade não é uma B-Spline paramétrica".to_string());
        };
        if cur.closed {
            return Err("B-Spline fechada não pode ser estendida".to_string());
        }
        let mut next = cur.extended(req.end, &req.added).map_err(|e| e.to_string())?;
        if req.close {
            next = BSplineMeta::new(next.control_points, true).map_err(|e| e.to_string())?;
        }
        self.checkpoint_active();
        self.replace_bspline_meta(req.entity_id, next);
        Ok(self.snapshot())
    }

    fn replace_bspline_meta(&mut self, id: u64, meta: BSplineMeta) {
        let tab = self.active_tab_mut();
        if let Some(ent) = tab.doc.entity_mut(id) {
            ent.source_meta = Some(EntitySourceMeta::BSpline(meta));
            if ent.rebuild_from_meta().is_err() {
                ent.clear_parametric();
            }
        }
        self.recompute_cam_if_present();
    }

    /// Arredondamento **vivo** dos cantos vivos de qualquer objeto (Fillet/Scallop/Chamfer).
    ///
    /// Retângulos usam os 4 raios paramétricos; os demais guardam a origem e regeneram o caminho,
    /// então arrastar o valor nunca re-arredonda o resultado anterior. `merge_with_previous`
    /// agrupa um arrasto contínuo num único passo de Undo.
    pub fn set_corner_rounding(
        &mut self,
        req: SetCornerRoundingReq,
    ) -> Result<WorkspaceSnapshot, String> {
        if req.ids.is_empty() {
            return Err("Selecione um ou mais objetos para arredondar".to_string());
        }
        if let Some(r) = req.radius_mm {
            if !r.is_finite() || r < 0.0 {
                return Err("Raio de canto deve ser >= 0 mm".to_string());
            }
        }
        let mut updates: Vec<(u64, Entity)> = Vec::new();
        {
            let doc = &self.active_tab().doc;
            for &id in &req.ids {
                let Some(ent) = doc.entity(id) else {
                    continue;
                };
                if ent.locked {
                    continue;
                }
                // Retângulos legados (só `corner_radii`) ganham a meta para usar os 4 raios.
                let is_rect = ent.rectangle_meta().is_some() || ent.corner_radii.is_some();
                if !is_rect
                    && ent.corner_round.is_none()
                    && count_sharp_corners(&ent.path) == 0
                {
                    continue;
                }
                let mut next = ent.clone();
                if is_rect && ent.rectangle_meta().is_none() {
                    let Some(rect) = rectangle_meta_for(ent) else {
                        continue;
                    };
                    next.source_meta = Some(EntitySourceMeta::Rectangle(rect));
                }
                if let Some(style) = req.style {
                    next.corner_style = style;
                }
                let radius = req.radius_mm.unwrap_or_else(|| {
                    if is_rect {
                        next.corner_radii.map_or(0.0, |r| r[0])
                    } else {
                        next.corner_round_radius()
                    }
                });
                if req.radius_mm.is_none() && (is_rect || next.corner_round.is_some()) {
                    // Só o estilo mudou: regenera preservando raios (inclusive individuais).
                    next.rebuild_from_meta().map_err(|e| e.to_string())?;
                } else {
                    next.set_corner_rounding(radius).map_err(|e| e.to_string())?;
                }
                if next != *ent {
                    updates.push((id, next));
                }
            }
        }
        if updates.is_empty() {
            let any_candidate = req.ids.iter().any(|id| {
                self.active_tab().doc.entity(*id).is_some_and(|e| {
                    e.rectangle_meta().is_some()
                        || e.corner_round.is_some()
                        || count_sharp_corners(&e.path) > 0
                })
            });
            if !any_candidate {
                return Err("Nenhum canto vivo na seleção".to_string());
            }
            return Ok(self.snapshot());
        }
        self.checkpoint_live_edit("corner_rounding", &req.ids, req.merge_with_previous);
        let tab = self.active_tab_mut();
        for (id, next) in updates {
            if let Some(ent) = tab.doc.entity_mut(id) {
                *ent = next;
            }
        }
        self.recompute_cam_if_present();
        Ok(self.snapshot())
    }

    /// Define raio padrão e raios individuais por canto de um objeto (ao vivo, 1 Undo/gesto).
    ///
    /// Retângulos usam os 4 raios próprios e recebem só o padrão.
    pub fn set_corner_rounding_detail(
        &mut self,
        req: SetCornerRoundingDetailReq,
    ) -> Result<WorkspaceSnapshot, String> {
        if !req.radius_mm.is_finite() || req.radius_mm < 0.0 {
            return Err("Raio de canto deve ser >= 0 mm".to_string());
        }
        if req
            .overrides
            .iter()
            .any(|o| !o.radius.is_finite() || o.radius < 0.0)
        {
            return Err("Raio de canto deve ser >= 0 mm".to_string());
        }
        let next = {
            let ent = self
                .active_tab()
                .doc
                .entity(req.entity_id)
                .ok_or_else(|| "Objeto não encontrado".to_string())?;
            if ent.locked {
                return Err("Objeto bloqueado".to_string());
            }
            if ent.rectangle_meta().is_none()
                && ent.corner_round.is_none()
                && count_sharp_corners(&ent.path) == 0
            {
                return Err("Nenhum canto vivo na seleção".to_string());
            }
            let mut next = ent.clone();
            next.set_corner_rounding_detail(req.radius_mm, req.overrides)
                .map_err(|e| e.to_string())?;
            if next == *ent {
                return Ok(self.snapshot());
            }
            next
        };
        self.checkpoint_live_edit(
            "corner_rounding_detail",
            &[req.entity_id],
            req.merge_with_previous,
        );
        if let Some(ent) = self.active_tab_mut().doc.entity_mut(req.entity_id) {
            *ent = next;
        }
        self.recompute_cam_if_present();
        Ok(self.snapshot())
    }

    pub fn add_graph_paper(&mut self, req: AddGridReq) -> Result<WorkspaceSnapshot, String> {
        let path = create_grid_lines_no_duplicates(
            req.x,
            req.y,
            req.width,
            req.height,
            req.cols,
            req.rows,
        )
        .map_err(|e| e.to_string())?;
        Ok(self.commit_generated_path(
            req.pen_index,
            path,
            format!("Papel Gráfico {}x{}", req.cols, req.rows),
        ))
    }

    pub fn add_table_grid(&mut self, req: AddGridReq) -> Result<WorkspaceSnapshot, String> {
        let path = create_grid_lines_no_duplicates(
            req.x,
            req.y,
            req.width,
            req.height,
            req.cols,
            req.rows,
        )
        .map_err(|e| e.to_string())?;
        Ok(self.commit_generated_path(
            req.pen_index,
            path,
            format!("Tabela {}x{}", req.cols, req.rows),
        ))
    }

    /// Impacto paramétrico (raios/miolo editáveis; elíptico quando `size_mm` é informado).
    pub fn add_impact(&mut self, req: AddImpactReq) -> Result<WorkspaceSnapshot, String> {
        if !req.outer_r.is_finite() || req.outer_r < 1.0 {
            return Err("Raio externo do impacto deve ser >= 1 mm".to_string());
        }
        let [w, h] = req.size_mm.unwrap_or([req.outer_r * 2.0, req.outer_r * 2.0]);
        let inner_pct = (req.inner_r / req.outer_r) * 100.0;
        let rays = u32::try_from(req.rays).unwrap_or(u32::MAX);
        let meta = ImpactMeta::in_box(
            Point2::new(req.cx - w * 0.5, req.cy - h * 0.5),
            Point2::new(req.cx + w * 0.5, req.cy + h * 0.5),
            rays,
            inner_pct,
        )
        .map_err(|e| e.to_string())?;
        let label = format!("Impacto {}r", meta.rays);
        self.commit_parametric(req.pen_index, EntitySourceMeta::Impact(meta), None, Some(label))
    }

    pub fn list_system_fonts(&self) -> Vec<String> {
        list_system_fonts()
    }

    pub fn apply_corner_radii_4(
        &mut self,
        req: CornerRadii4Req,
    ) -> Result<WorkspaceSnapshot, String> {
        self.apply_corner_radii_internal(&req.ids, req.radii, None, None)
    }

    /// Como [`Self::apply_corner_radii_4`], mas um arrasto contínuo (`merge_with_previous`)
    /// gera um único passo de Undo.
    pub fn apply_corner_radii_4_live(
        &mut self,
        req: CornerRadii4Req,
        merge_with_previous: bool,
    ) -> Result<WorkspaceSnapshot, String> {
        self.apply_corner_radii_internal(&req.ids, req.radii, None, Some(merge_with_previous))
    }

    pub fn apply_corner_radii_styled(
        &mut self,
        req: CornerRadiiStyledReq,
    ) -> Result<WorkspaceSnapshot, String> {
        self.apply_corner_radii_internal(&req.ids, req.radii, Some(req.style), None)
    }

    pub fn apply_corner_style(
        &mut self,
        ids: &[u64],
        style: CornerStyle,
    ) -> Result<WorkspaceSnapshot, String> {
        if ids.is_empty() {
            return Err("Selecione um ou mais retângulos".to_string());
        }
        let mut updates: Vec<(u64, Path2D, [f64; 4], RectangleMeta)> = Vec::new();
        {
            let doc = &self.active_tab().doc;
            for &id in ids {
                let Some(ent) = doc.entity(id) else {
                    continue;
                };
                let Some(radii) = ent.corner_radii else {
                    continue;
                };
                let Some(rect) = rectangle_meta_for(ent) else {
                    continue;
                };
                let max_r = (rect.max_corner_radius() - 1e-4).max(0.0);
                let clamped = radii.map(|r| r.clamp(0.0, max_r));
                let path = rect
                    .build_path(Some(clamped), style)
                    .map_err(|e| e.to_string())?;
                updates.push((id, path, clamped, rect));
            }
        }
        if updates.is_empty() {
            return Err("Nenhum retângulo paramétrico selecionado".to_string());
        }
        self.checkpoint_active();
        let tab = self.active_tab_mut();
        for (id, path, clamped, rect) in updates {
            if let Some(ent) = tab.doc.entity_mut(id) {
                ent.path = path;
                ent.corner_radii = Some(clamped);
                ent.corner_style = style;
                ent.source_meta = Some(EntitySourceMeta::Rectangle(rect));
            }
        }
        self.recompute_cam_if_present();
        Ok(self.snapshot())
    }

    fn apply_corner_radii_internal(
        &mut self,
        ids: &[u64],
        radii: [f64; 4],
        override_style: Option<CornerStyle>,
        live_merge: Option<bool>,
    ) -> Result<WorkspaceSnapshot, String> {
        if ids.is_empty() {
            return Err("Selecione um ou mais objetos".to_string());
        }
        let mut updates: Vec<(u64, Path2D, [f64; 4], CornerStyle, RectangleMeta)> = Vec::new();
        {
            let doc = &self.active_tab().doc;
            for &id in ids {
                let Some(ent) = doc.entity(id) else {
                    continue;
                };
                let Some(rect) = rectangle_meta_for(ent) else {
                    continue;
                };
                let style = override_style.unwrap_or(ent.corner_style);
                let max_r = (rect.max_corner_radius() - 1e-4).max(0.0);
                let clamped = radii.map(|r| r.clamp(0.0, max_r));
                let path = rect
                    .build_path(Some(clamped), style)
                    .map_err(|e| e.to_string())?;
                updates.push((id, path, clamped, style, rect));
            }
        }
        if updates.is_empty() {
            return Err("Nenhuma geometria válida selecionada".to_string());
        }
        match live_merge {
            Some(merge) => self.checkpoint_live_edit("corner_radii4", ids, merge),
            None => self.checkpoint_active(),
        }
        let tab = self.active_tab_mut();
        for (id, path, clamped, style, rect) in updates {
            if let Some(ent) = tab.doc.entity_mut(id) {
                ent.path = path;
                ent.corner_radii = Some(clamped);
                ent.corner_style = style;
                ent.source_meta = Some(EntitySourceMeta::Rectangle(rect));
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
                ent.clear_parametric();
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
        self.move_nodes_edited(MoveNodesEditedReq {
            entity_id: req.entity_id,
            nodes: req.nodes,
            dx: req.dx,
            dy: req.dy,
            mirror: NodeMirrorAxis::None,
            elastic: false,
        })
    }

    pub fn move_nodes_edited(&mut self, req: MoveNodesEditedReq) -> Result<WorkspaceSnapshot, String> {
        if req.nodes.is_empty() {
            return Ok(self.snapshot());
        }
        let mut path = self
            .active_tab()
            .doc
            .entity(req.entity_id)
            .ok_or_else(|| "Entidade não encontrada".to_string())?
            .path
            .clone();
        move_nodes_edited(
            &mut path,
            &req.nodes,
            req.dx,
            req.dy,
            req.mirror,
            req.elastic,
        )
        .map_err(|e| e.to_string())?;
        self.checkpoint_active();
        if let Some(ent) = self.active_tab_mut().doc.entity_mut(req.entity_id) {
            ent.path = path;
            ent.clear_parametric();
        }
        self.recompute_cam_if_present();
        Ok(self.snapshot())
    }

    /// Translates an open endpoint node and atomically joins opposite ends of its subpath.
    pub fn snap_join_endpoint(&mut self, req: SnapJoinEndpointReq) -> Result<WorkspaceSnapshot, String> {
        let mut path = self
            .active_tab()
            .doc
            .entity(req.entity_id)
            .ok_or_else(|| "Entidade não encontrada".to_string())?
            .path
            .clone();
        move_node(&mut path, req.subpath_idx, req.node_idx, req.dx, req.dy)
            .map_err(|e| e.to_string())?;
        join_end_nodes(&mut path, req.subpath_idx, req.snap_tol_mm.max(0.05))
            .map_err(|e| e.to_string())?;
        self.checkpoint_active();
        if let Some(ent) = self.active_tab_mut().doc.entity_mut(req.entity_id) {
            ent.path = path;
            ent.clear_parametric();
        }
        self.recompute_cam_if_present();
        Ok(self.snapshot())
    }

    /// Applies batch operations (`Align`, `Distribute`, `AutoReduce`, `DeleteBatch`) in 1 Undo checkpoint.
    pub fn apply_node_batch(&mut self, req: ApplyNodeBatchReq) -> Result<(WorkspaceSnapshot, usize), String> {
        let mut path = self
            .active_tab()
            .doc
            .entity(req.entity_id)
            .ok_or_else(|| "Entidade não encontrada".to_string())?
            .path
            .clone();

        let count_changed = match req.op {
            NodeBatchOp::AlignHorizontal => {
                align_nodes(&mut path, &req.nodes, NodeAlignAxis::Horizontal)
                    .map_err(|e| e.to_string())?;
                req.nodes.len()
            }
            NodeBatchOp::AlignVertical => {
                align_nodes(&mut path, &req.nodes, NodeAlignAxis::Vertical)
                    .map_err(|e| e.to_string())?;
                req.nodes.len()
            }
            NodeBatchOp::DistributeHorizontal => {
                distribute_nodes(&mut path, &req.nodes, NodeAlignAxis::Horizontal)
                    .map_err(|e| e.to_string())?;
                req.nodes.len()
            }
            NodeBatchOp::DistributeVertical => {
                distribute_nodes(&mut path, &req.nodes, NodeAlignAxis::Vertical)
                    .map_err(|e| e.to_string())?;
                req.nodes.len()
            }
            NodeBatchOp::AutoReduce { tol_mm } => {
                let scope = (!req.nodes.is_empty()).then_some(req.nodes.as_slice());
                auto_reduce_bezier_nodes(&mut path, scope, tol_mm).map_err(|e| e.to_string())?
            }
            NodeBatchOp::DeleteBatch => {
                let mut uniq = req.nodes.clone();
                uniq.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)));
                uniq.dedup();
                let mut deleted = 0usize;
                for (sp_idx, node_idx) in uniq {
                    if delete_node(&mut path, sp_idx, node_idx).is_ok() {
                        deleted += 1;
                    }
                }
                if deleted == 0 {
                    return Err("Nenhum nó elegível para exclusão (mínimo exigido pelo contorno)"
                        .to_string());
                }
                deleted
            }
        };

        self.checkpoint_active();
        if let Some(ent) = self.active_tab_mut().doc.entity_mut(req.entity_id) {
            ent.path = path;
            ent.clear_parametric();
        }
        self.recompute_cam_if_present();
        Ok((self.snapshot(), count_changed))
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
            let style = req.style.unwrap_or(CornerStyle::Fillet);
            ent.path = round_sharp_corners(&ent.path, req.radius_mm, style, filter_slice);
            ent.clear_parametric();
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

    pub fn upsert_canvas_dimension(
        &mut self,
        req: UpsertCanvasDimReq,
    ) -> Result<WorkspaceSnapshot, String> {
        if req.target_expr.trim().is_empty() {
            return Err("Informe um valor ou expressão para a cota".to_string());
        }
        let norm_preview = normalize_dim_expr(&req.target_expr);
        let pre_vars = build_dim_eval_vars(
            &self.active_tab().global_vars,
            &self.active_tab().dimensions,
            req.id,
        );
        let _ = eval_sketch_expr(&norm_preview, &pre_vars).map_err(|e| e.to_string())?;

        self.checkpoint_active();
        {
            let tab = self.active_tab_mut();
            let mut dim = if let Some(existing_id) = req.id {
                let existing = tab
                    .dimensions
                    .iter()
                    .find(|d| d.id == existing_id)
                    .cloned()
                    .ok_or_else(|| format!("Cota {existing_id} não encontrada"))?;
                CanvasDimension {
                    id: existing.id,
                    kind: req.kind,
                    a: req.a,
                    b: req.b,
                    target_expr: req.target_expr.trim().to_string(),
                    value_mm: existing.value_mm,
                    offset_pt: req.offset_pt,
                    reference_only: req.reference_only.unwrap_or(existing.reference_only),
                }
            } else {
                let id = tab.next_dim_id;
                tab.next_dim_id += 1;
                CanvasDimension {
                    id,
                    kind: req.kind,
                    a: req.a,
                    b: req.b,
                    target_expr: req.target_expr.trim().to_string(),
                    value_mm: 0.0,
                    offset_pt: req.offset_pt,
                    reference_only: req.reference_only.unwrap_or(false),
                }
            };

            let eval_vars = build_dim_eval_vars(&tab.global_vars, &tab.dimensions, Some(dim.id));
            let measured = apply_canvas_dim_to_doc(&mut tab.doc, &dim, &eval_vars)?;
            dim.value_mm = measured;

            if let Some(pos) = tab.dimensions.iter().position(|d| d.id == dim.id) {
                tab.dimensions[pos] = dim.clone();
            } else {
                tab.dimensions.push(dim.clone());
            }

            // Atualiza cotas dependentes (ex: d2 = d1 / 4) em cascata
            for _pass in 0..2 {
                let snapshot_dims = tab.dimensions.clone();
                for other in snapshot_dims {
                    if other.id == dim.id || other.reference_only {
                        continue;
                    }
                    let cascade_vars =
                        build_dim_eval_vars(&tab.global_vars, &tab.dimensions, Some(other.id));
                    if let Ok(val) = apply_canvas_dim_to_doc(&mut tab.doc, &other, &cascade_vars) {
                        if let Some(slot) = tab.dimensions.iter_mut().find(|x| x.id == other.id) {
                            slot.value_mm = val;
                        }
                    }
                }
            }
        }
        self.recompute_cam_if_present();
        Ok(self.snapshot())
    }

    pub fn move_canvas_dimension(&mut self, req: MoveCanvasDimReq) -> WorkspaceSnapshot {
        let tab = self.active_tab_mut();
        if let Some(dim) = tab.dimensions.iter_mut().find(|d| d.id == req.id) {
            dim.offset_pt = req.offset_pt;
        }
        self.snapshot()
    }

    pub fn delete_canvas_dimension(&mut self, id: u64) -> WorkspaceSnapshot {
        self.delete_canvas_dimensions(&[id])
    }

    /// Removes multiple canvas dimensions atomically in one Undo checkpoint.
    pub fn delete_canvas_dimensions(&mut self, ids: &[u64]) -> WorkspaceSnapshot {
        if ids.is_empty() {
            return self.snapshot();
        }
        self.checkpoint_active();
        let tab = self.active_tab_mut();
        tab.dimensions.retain(|d| !ids.contains(&d.id));
        self.snapshot()
    }

    pub fn upsert_global_var(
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
            if let Some(existing) = tab.global_vars.iter_mut().find(|v| v.name == name) {
                existing.value_mm = req.value_mm;
                existing.description = req.description.clone();
            } else {
                tab.global_vars.push(SketchVariable {
                    name: name.clone(),
                    value_mm: req.value_mm,
                    description: req.description.clone(),
                });
            }
            if let Some(sk) = &mut tab.sketch {
                sk.upsert_variable(name, req.value_mm, req.description);
            }
            let dims = tab.dimensions.clone();
            for mut d in dims {
                if !d.reference_only {
                    let vars = build_dim_eval_vars(&tab.global_vars, &tab.dimensions, Some(d.id));
                    if let Ok(val) = apply_canvas_dim_to_doc(&mut tab.doc, &d, &vars) {
                        d.value_mm = val;
                        if let Some(slot) = tab.dimensions.iter_mut().find(|x| x.id == d.id) {
                            slot.value_mm = val;
                        }
                    }
                }
            }
        }
        self.sync_active_sketch_internal();
        self.recompute_cam_if_present();
        Ok(self.snapshot())
    }

    pub fn delete_global_var(&mut self, name: &str) -> WorkspaceSnapshot {
        self.checkpoint_active();
        let tab = self.active_tab_mut();
        tab.global_vars.retain(|v| v.name != name);
        if let Some(sk) = &mut tab.sketch {
            sk.variables.retain(|v| v.name != name);
        }
        self.sync_active_sketch_internal();
        self.recompute_cam_if_present();
        self.snapshot()
    }

    pub fn apply_quick_constraint(
        &mut self,
        req: QuickConstraintReq,
    ) -> Result<WorkspaceSnapshot, String> {
        let mut unique = Vec::new();
        for id in req.entity_ids {
            if !unique.contains(&id) {
                unique.push(id);
            }
        }
        if unique.len() < 2 {
            return Err("Selecione pelo menos 2 objetos para aplicar a restrição".to_string());
        }
        self.checkpoint_active();
        {
            let tab = self.active_tab_mut();
            let base_bb = tab
                .doc
                .entity(unique[0])
                .and_then(|e| e.path.bbox(0.01))
                .ok_or_else(|| "Objeto de referência sem geometria".to_string())?;
            let base_c = base_bb.center();
            let base_span = base_bb.width().max(base_bb.height()).max(1e-6);

            for &eid in &unique[1..] {
                let Some(bb) = tab.doc.entity(eid).and_then(|e| e.path.bbox(0.01)) else {
                    continue;
                };
                let c = bb.center();
                let xform = match req.op {
                    QuickConstraintOp::Concentric => {
                        Transform2D::translate(base_c.x - c.x, base_c.y - c.y)
                    }
                    QuickConstraintOp::EqualSize => {
                        let span = bb.width().max(bb.height()).max(1e-6);
                        let s = base_span / span;
                        Transform2D::scale_around(s, s, c)
                    }
                    QuickConstraintOp::Horizontal => Transform2D::translate(0.0, base_c.y - c.y),
                    QuickConstraintOp::Vertical => Transform2D::translate(base_c.x - c.x, 0.0),
                };
                transform_entities(&mut tab.doc, &[eid], &xform).map_err(|e| e.to_string())?;
            }
        }
        self.recompute_cam_if_present();
        Ok(self.snapshot())
    }

    fn build_bw_project_bytes(
        tab: &DocumentTab,
        guides: Vec<GuideLineDto>,
        unit_mode: String,
        grid_step_mm: f64,
        nudge_mm: f64,
        cam_config: Option<serde_json::Value>,
    ) -> Result<Vec<u8>, String> {
        let proj = BeeWorksProjectFile {
            format: "beeworks-project".to_string(),
            version: 1,
            doc: tab.doc.clone(),
            dimensions: tab.dimensions.clone(),
            variables: tab.global_vars.clone(),
            guides,
            unit_mode,
            grid_step_mm,
            nudge_mm,
            cam_config,
        };
        serde_json::to_vec_pretty(&proj)
            .map_err(|e| format!("Falha ao serializar projeto .bw: {e}"))
    }

    fn open_bw_project_bytes(
        &mut self,
        bytes: &[u8],
        filename: Option<&str>,
        file_path: Option<String>,
    ) -> Result<LoadedProjectDto, String> {
        let mut proj: BeeWorksProjectFile = serde_json::from_slice(bytes)
            .map_err(|e| format!("Arquivo .bw inválido: {e}"))?;
        if proj.format != "beeworks-project" || proj.version != 1 {
            return Err(format!(
                "Formato/versão .bw não suportado ({} v{})",
                proj.format, proj.version
            ));
        }
        if proj.doc.name.trim().is_empty() {
            if let Some(fname) = filename {
                let stem = Path::new(fname)
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("Projeto");
                proj.doc.name = stem.to_string();
            }
        }
        proj.doc.prune_empty_layers();
        let next_dim_id = proj
            .dimensions
            .iter()
            .map(|d| d.id)
            .max()
            .unwrap_or(0)
            + 1;
        let vars = if proj.variables.is_empty() {
            default_global_vars()
        } else {
            proj.variables
        };
        let id = self.next_tab_id;
        self.next_tab_id += 1;
        self.tabs.push(DocumentTab {
            id,
            doc: proj.doc,
            file_path: file_path.clone(),
            history: CommandHistory::default(),
            cam_plan: None,
            dirty: false,
            sketch: None,
            sketch_report: None,
            dimensions: proj.dimensions,
            next_dim_id,
            global_vars: vars,
        });
        self.active_tab_id = id;
        if let Some(path) = file_path {
            let byte_len = bytes.len() as u64;
            let tab_ref = self.active_tab();
            let entry = RecentFileEntry {
                path,
                name: tab_ref.doc.name.clone(),
                last_opened_epoch: Self::now_unix_secs(),
                file_size_bytes: byte_len,
                bed_width_mm: tab_ref.doc.bed_width_mm,
                bed_height_mm: tab_ref.doc.bed_height_mm,
                entity_count: tab_ref.doc.entities.len(),
                thumbnail_svg: generate_thumbnail_svg(&tab_ref.doc),
                pinned: false,
            };
            self.upsert_recent_entry(entry);
        }
        Ok(LoadedProjectDto {
            snapshot: self.snapshot(),
            guides: proj.guides,
            unit_mode: proj.unit_mode,
            grid_step_mm: proj.grid_step_mm,
            nudge_mm: proj.nudge_mm,
            cam_config: proj.cam_config,
        })
    }

    fn read_recent_files_raw(&self) -> Vec<RecentFileEntry> {
        let Ok(bytes) = std::fs::read(&self.recent_store_path) else {
            return Vec::new();
        };
        serde_json::from_slice::<Vec<RecentFileEntry>>(&bytes).unwrap_or_default()
    }

    fn write_recent_files_raw(&self, list: &[RecentFileEntry]) -> Result<(), String> {
        if let Some(parent) = self.recent_store_path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Falha ao criar pasta de recentes: {e}"))?;
        }
        let bytes = serde_json::to_vec_pretty(list)
            .map_err(|e| format!("Falha ao serializar recentes: {e}"))?;
        std::fs::write(&self.recent_store_path, bytes)
            .map_err(|e| format!("Falha ao gravar recentes: {e}"))
    }

    fn upsert_recent_entry(&self, mut entry: RecentFileEntry) {
        let mut list = self.read_recent_files_raw();
        let norm_new = entry.path.to_ascii_lowercase();
        if let Some(existing) = list
            .iter()
            .find(|r| r.path.to_ascii_lowercase() == norm_new)
        {
            entry.pinned = existing.pinned;
        }
        list.retain(|r| r.path.to_ascii_lowercase() != norm_new);
        list.push(entry);
        list.sort_by(|a, b| {
            b.pinned
                .cmp(&a.pinned)
                .then_with(|| b.last_opened_epoch.cmp(&a.last_opened_epoch))
        });
        list.truncate(24);
        let _ = self.write_recent_files_raw(&list);
    }

    pub fn save_project_bw(&mut self, req: SaveProjectBwReq) -> Result<ExportedFileDto, String> {
        let tab = self.active_tab_mut();
        let bytes = Self::build_bw_project_bytes(
            tab,
            req.guides,
            req.unit_mode,
            req.grid_step_mm,
            req.nudge_mm,
            req.cam_config,
        )?;
        let base_name: String = tab
            .doc
            .name
            .trim()
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let stem = if base_name.is_empty() {
            "projeto_beeworks".to_string()
        } else {
            base_name
        };
        let filename = if stem.to_ascii_lowercase().ends_with(".bw") {
            stem
        } else {
            format!("{stem}.bw")
        };
        tab.dirty = false;
        let byte_len = bytes.len();
        Ok(ExportedFileDto {
            filename,
            mime: "application/vnd.beeworks+json".to_string(),
            content_base64: BASE64_STANDARD.encode(bytes),
            byte_len,
        })
    }

    pub fn save_project_bw_to_path(
        &mut self,
        req: SaveProjectPathReq,
    ) -> Result<WorkspaceSnapshot, String> {
        let raw_path = req.path.trim();
        if raw_path.is_empty() {
            return Err("Caminho de destino inválido".to_string());
        }
        let target_path = if raw_path.to_ascii_lowercase().ends_with(".bw") {
            PathBuf::from(raw_path)
        } else {
            PathBuf::from(format!("{raw_path}.bw"))
        };
        if let Some(parent) = target_path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| format!("Falha ao preparar pasta de destino: {e}"))?;
            }
        }
        let stem_name = target_path
            .file_stem()
            .and_then(|s| s.to_str())
            .filter(|s| !s.trim().is_empty())
            .map(|s| s.to_string());

        let (bytes, doc_name, bed_w, bed_h, entity_count, thumb) = {
            let tab = self.active_tab_mut();
            if let Some(ref title) = stem_name {
                tab.doc.name = title.clone();
            }
            let bytes = Self::build_bw_project_bytes(
                tab,
                req.guides,
                req.unit_mode,
                req.grid_step_mm,
                req.nudge_mm,
                req.cam_config,
            )?;
            let thumb = generate_thumbnail_svg(&tab.doc);
            (
                bytes,
                tab.doc.name.clone(),
                tab.doc.bed_width_mm,
                tab.doc.bed_height_mm,
                tab.doc.entities.len(),
                thumb,
            )
        };

        let tmp_path = target_path.with_extension("bw.tmp");
        std::fs::write(&tmp_path, &bytes)
            .map_err(|e| format!("Falha ao gravar arquivo temporário: {e}"))?;
        if let Err(_rename_err) = std::fs::rename(&tmp_path, &target_path) {
            std::fs::write(&target_path, &bytes)
                .map_err(|e| format!("Falha ao gravar projeto .bw: {e}"))?;
            let _ = std::fs::remove_file(&tmp_path);
        }

        let canonical_str = target_path.to_string_lossy().to_string();
        {
            let tab = self.active_tab_mut();
            tab.file_path = Some(canonical_str.clone());
            tab.dirty = false;
        }
        self.upsert_recent_entry(RecentFileEntry {
            path: canonical_str,
            name: doc_name,
            last_opened_epoch: Self::now_unix_secs(),
            file_size_bytes: bytes.len() as u64,
            bed_width_mm: bed_w,
            bed_height_mm: bed_h,
            entity_count,
            thumbnail_svg: thumb,
            pinned: false,
        });
        Ok(self.snapshot())
    }

    pub fn load_project_bw(&mut self, req: LoadProjectBwReq) -> Result<LoadedProjectDto, String> {
        let bytes = BASE64_STANDARD
            .decode(req.bytes_base64.trim())
            .map_err(|e| format!("Base64 inválido do projeto .bw: {e}"))?;
        self.open_bw_project_bytes(&bytes, req.filename.as_deref(), None)
    }

    pub fn load_project_bw_from_path(
        &mut self,
        req: LoadProjectPathReq,
    ) -> Result<LoadedProjectDto, String> {
        let path_str = req.path.trim().to_string();
        if path_str.is_empty() {
            return Err("Caminho do projeto vazio".to_string());
        }
        let bytes = std::fs::read(&path_str)
            .map_err(|e| format!("Falha ao ler arquivo '{}': {e}", path_str))?;
        let fname = Path::new(&path_str)
            .file_name()
            .and_then(|s| s.to_str())
            .map(|s| s.to_string());
        self.open_bw_project_bytes(&bytes, fname.as_deref(), Some(path_str))
    }

    pub fn list_recent_files(&self) -> Vec<RecentFileEntry> {
        let mut list = self.read_recent_files_raw();
        list.sort_by(|a, b| {
            b.pinned
                .cmp(&a.pinned)
                .then_with(|| b.last_opened_epoch.cmp(&a.last_opened_epoch))
        });
        list
    }

    pub fn toggle_pin_recent_file(&mut self, path: &str) -> Result<Vec<RecentFileEntry>, String> {
        let target = path.trim().to_ascii_lowercase();
        let mut list = self.read_recent_files_raw();
        let mut found = false;
        for item in &mut list {
            if item.path.to_ascii_lowercase() == target {
                item.pinned = !item.pinned;
                found = true;
            }
        }
        if !found {
            return Err("Arquivo recente não encontrado na lista".to_string());
        }
        list.sort_by(|a, b| {
            b.pinned
                .cmp(&a.pinned)
                .then_with(|| b.last_opened_epoch.cmp(&a.last_opened_epoch))
        });
        self.write_recent_files_raw(&list)?;
        Ok(list)
    }

    pub fn remove_recent_file(&mut self, path: &str) -> Result<Vec<RecentFileEntry>, String> {
        let target = path.trim().to_ascii_lowercase();
        let mut list = self.read_recent_files_raw();
        list.retain(|r| r.path.to_ascii_lowercase() != target);
        self.write_recent_files_raw(&list)?;
        Ok(list)
    }

    pub fn create_template_document(
        &mut self,
        req: CreateTemplateReq,
    ) -> Result<WorkspaceSnapshot, String> {
        let bed_w = req.bed_width_mm.unwrap_or(1300.0).max(50.0);
        let bed_h = req.bed_height_mm.unwrap_or(900.0).max(50.0);
        let tpl = req.template_id.trim();

        let (title, mut doc) = match tpl {
            "box_finger" => {
                let mut d = Document::new("Modelo Caixa Encaixe 100x70", bed_w, bed_h);
                let cut = d.ensure_layer_for_pen(0);
                let mark = d.ensure_layer_for_pen(1);
                if let Ok(base) = Path2D::rectangle(120.0, 120.0, 100.0, 70.0, 2.0) {
                    d.add_entity(cut, base, Some("Base 100x70".into()));
                }
                if let Ok(side_a) = Path2D::rectangle(235.0, 120.0, 100.0, 45.0, 2.0) {
                    d.add_entity(cut, side_a, Some("Lateral Frontal".into()));
                }
                if let Ok(side_b) = Path2D::rectangle(235.0, 180.0, 70.0, 45.0, 2.0) {
                    d.add_entity(cut, side_b, Some("Lateral Esquerda".into()));
                }
                if let Ok(lbl) = vectorize_text("MDF 3MM", "Sans", 7.0, Point2::new(136.0, 152.0), 100.0) {
                    d.add_entity(mark, lbl, Some("Etiqueta MDF".into()));
                }
                ("Modelo Caixa Encaixe 100x70".to_string(), d)
            }
            "keychain" => {
                let mut d = Document::new("Modelo Chaveiro Tag 55x35", bed_w, bed_h);
                let cut = d.ensure_layer_for_pen(0);
                let engrave = d.ensure_layer_for_pen(1);
                if let Ok(tag) = Path2D::rectangle(120.0, 120.0, 55.0, 35.0, 8.0) {
                    let id = d.add_entity(cut, tag, Some("Corpo Chaveiro".into()));
                    d.set_entity_corner_radii(id, Some([8.0, 8.0, 8.0, 8.0]));
                }
                if let Ok(hole) = Path2D::ellipse(130.0, 137.5, 2.6, 2.6) {
                    d.add_entity(cut, hole, Some("Furo Argola".into()));
                }
                if let Ok(txt) = vectorize_text("BEEWORKS", "Sans", 6.5, Point2::new(136.0, 141.0), 105.0) {
                    d.add_entity(engrave, txt, Some("Gravação Nome".into()));
                }
                ("Modelo Chaveiro Tag 55x35".to_string(), d)
            }
            "power_matrix" => {
                let mut d = Document::new("Matriz Teste Potência x Vel", bed_w, bed_h);
                let frame = d.ensure_layer_for_pen(0);
                let mut idx = 0u8;
                for row in 0..4 {
                    for col in 0..5 {
                        let pen = (idx % 6) + 1;
                        let lyr = d.ensure_layer_for_pen(pen);
                        if let Some(layer) = d.layers.iter_mut().find(|l| l.id == lyr) {
                            layer.params.speed_mms = 20.0 + (col as f64) * 35.0;
                            layer.params.laser1_work_power_pct = 20.0 + (row as f32) * 20.0;
                            layer.params.laser1_corner_power_pct =
                                layer.params.laser1_work_power_pct * 0.8;
                        }
                        let x = 120.0 + (col as f64) * 22.0;
                        let y = 120.0 + (row as f64) * 22.0;
                        if let Ok(cell) = Path2D::rectangle(x, y, 16.0, 16.0, 1.0) {
                            d.add_entity(
                                lyr,
                                cell,
                                Some(format!("Teste R{}C{}", row + 1, col + 1)),
                            );
                        }
                        idx = idx.wrapping_add(1);
                    }
                }
                if let Ok(outer) = Path2D::rectangle(112.0, 112.0, 120.0, 98.0, 4.0) {
                    d.add_entity(frame, outer, Some("Moldura Teste".into()));
                }
                ("Matriz Teste Potência x Vel".to_string(), d)
            }
            "tech_plate" => {
                let mut d = Document::new("Placa Técnica 200x120", bed_w, bed_h);
                let cut = d.ensure_layer_for_pen(0);
                let engrave = d.ensure_layer_for_pen(1);
                if let Ok(plate) = Path2D::rectangle(120.0, 120.0, 200.0, 120.0, 6.0) {
                    let id = d.add_entity(cut, plate, Some("Chapa Principal".into()));
                    d.set_entity_corner_radii(id, Some([6.0, 6.0, 6.0, 6.0]));
                }
                for (hx, hy, lbl) in [
                    (132.0, 132.0, "Furo Sup Esq"),
                    (308.0, 132.0, "Furo Sup Dir"),
                    (132.0, 228.0, "Furo Inf Esq"),
                    (308.0, 228.0, "Furo Inf Dir"),
                ] {
                    if let Ok(h) = Path2D::ellipse(hx, hy, 2.5, 2.5) {
                        d.add_entity(cut, h, Some(lbl.into()));
                    }
                }
                if let Ok(txt) = vectorize_text("SERIE 001", "Sans", 10.0, Point2::new(160.0, 185.0), 110.0) {
                    d.add_entity(engrave, txt, Some("Identificação".into()));
                }
                ("Placa Técnica 200x120".to_string(), d)
            }
            other => return Err(format!("Modelo '{other}' desconhecido")),
        };

        doc.name = title;
        doc.prune_empty_layers();
        let id = self.next_tab_id;
        self.next_tab_id += 1;
        self.tabs.push(DocumentTab {
            id,
            doc,
            file_path: None,
            history: CommandHistory::default(),
            cam_plan: None,
            dirty: false,
            sketch: None,
            sketch_report: None,
            dimensions: Vec::new(),
            next_dim_id: 1,
            global_vars: default_global_vars(),
        });
        self.active_tab_id = id;
        Ok(self.snapshot())
    }

    pub fn update_raster_pipeline(
        &mut self,
        req: UpdateRasterPipelineReq,
    ) -> Result<WorkspaceSnapshot, String> {
        self.checkpoint_active();
        {
            let tab = self.active_tab_mut();
            let raster = tab
                .doc
                .rasters
                .iter_mut()
                .find(|r| r.id == req.id)
                .ok_or_else(|| format!("Imagem raster {} não encontrada", req.id))?;
            raster.pipeline = RasterPipeline {
                brightness: req.brightness.clamp(-1.0, 1.0),
                contrast: req.contrast.clamp(0.1, 4.0),
                invert: req.invert,
                dither: req.dither,
                dot_size_mm: req.dot_size_mm.clamp(0.02, 2.0),
            };
        }
        self.recompute_cam_if_present();
        Ok(self.snapshot())
    }

    fn now_unix_secs() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0)
    }

    fn push_wire_log(&mut self, direction: &str, command: &str, detail: String) {
        self.machine_status.wire_log.push(WireLogDto {
            ts_unix: Self::now_unix_secs(),
            direction: direction.to_string(),
            command: command.to_string(),
            detail,
        });
        if self.machine_status.wire_log.len() > 60 {
            let excess = self.machine_status.wire_log.len() - 60;
            self.machine_status.wire_log.drain(0..excess);
        }
    }

    pub fn machine_status(&self) -> MachineStatusDto {
        self.machine_status.clone()
    }

    pub fn machine_connect_readonly(
        &mut self,
        req: MachineConnectReq,
    ) -> Result<MachineStatusDto, String> {
        if req.simulate_offline == Some(true) {
            let mut regs = BTreeMap::new();
            const GROUPS: [RegisterGroup; 6] = [
                RegisterGroup::Status,
                RegisterGroup::Telemetry,
                RegisterGroup::CardIdentity,
                RegisterGroup::AxisRangeAndLimits,
                RegisterGroup::FactoryLaserAndIo,
                RegisterGroup::UserCraftsParams,
            ];
            for g in GROUPS {
                for r in registers_in_group(g) {
                    regs.insert(r, 0);
                }
            }
            regs.insert(0x0200, 0x0003_8000);
            regs.insert(0x0183, 0x3936_3838); // "9688"
            regs.insert(0x0184, 0x0000_3639); // "69" -> "968869"
            regs.insert(0x0026, 1_300_000);
            regs.insert(0x0036, 900_000);
            regs.insert(0x0223, 0);
            regs.insert(0x0233, 0);

            self.simulated_regs = regs;
            self.simulate_mode = true;
            self.machine_conn = Some(req);
            if self.machine_docs.is_empty() {
                self.machine_docs = vec![
                    InternalDocDto {
                        slot: 1,
                        name: "DEMO_COLMEIA.RD".to_string(),
                        size_bytes: 2048,
                    },
                    InternalDocDto {
                        slot: 2,
                        name: "PLACA_3MM.RD".to_string(),
                        size_bytes: 4096,
                    },
                ];
            }
            self.machine_status = MachineStatusDto {
                state: MachineLifecycleState::ConnectedReadOnly,
                endpoint: Some("SIM-OFFLINE (PhSoft34)".to_string()),
                mode: Some("simulated".to_string()),
                machine_key: Some("968869".to_string()),
                head_x_mm: Some(0.0),
                head_y_mm: Some(0.0),
                bed_x_mm: Some(1300.0),
                bed_y_mm: Some(900.0),
                work_state: Some("Ready (Read-Only)".to_string()),
                last_error: None,
                wire_log: Vec::new(),
            };
            self.push_wire_log(
                "RX",
                "ReadCode_CardInfo",
                "0x0183/0x0184 -> machine_key=968869 (Simulador Seguro)".to_string(),
            );
            return Ok(self.machine_status.clone());
        }

        let probe = AppState::probe_hardware(&HardwareProbeReq {
            mode: req.mode.clone(),
            usb_port: req.usb_port.clone(),
            udp_ip: req.udp_ip.clone(),
            timeout_ms: req.timeout_ms.unwrap_or(500),
        })?;
        self.simulate_mode = false;
        self.machine_conn = Some(req.clone());
        self.machine_status = MachineStatusDto {
            state: MachineLifecycleState::ConnectedReadOnly,
            endpoint: Some(probe.endpoint_label.clone()),
            mode: Some(req.mode),
            machine_key: Some(probe.machine_key.clone()),
            head_x_mm: probe.head_x_mm,
            head_y_mm: probe.head_y_mm,
            bed_x_mm: probe.work_area_x_mm,
            bed_y_mm: probe.work_area_y_mm,
            work_state: probe.status_flags_hex.clone(),
            last_error: None,
            wire_log: Vec::new(),
        };
        self.push_wire_log(
            "RX",
            "ProbeReadOnly",
            format!("Conectado em {} ({})", probe.endpoint_label, probe.machine_key),
        );
        Ok(self.machine_status.clone())
    }

    pub fn machine_disconnect(&mut self) -> MachineStatusDto {
        self.simulate_mode = false;
        self.machine_conn = None;
        self.machine_status.state = MachineLifecycleState::Disconnected;
        self.machine_status.work_state = Some("Offline".to_string());
        self.push_wire_log("SYS", "Disconnect", "Sessão encerrada com segurança".to_string());
        self.machine_status.clone()
    }

    pub fn machine_capture_backup(
        &mut self,
        label: Option<String>,
    ) -> Result<MachineBackupDto, String> {
        if self.machine_status.state == MachineLifecycleState::Disconnected {
            return Err("Conecte a controladora (ou Simulador Offline) antes de capturar backup.".to_string());
        }
        const ALL_GROUPS: [RegisterGroup; 6] = [
            RegisterGroup::Status,
            RegisterGroup::Telemetry,
            RegisterGroup::CardIdentity,
            RegisterGroup::AxisRangeAndLimits,
            RegisterGroup::FactoryLaserAndIo,
            RegisterGroup::UserCraftsParams,
        ];

        let snapshot = if self.simulate_mode {
            let mut entries = Vec::new();
            let mut seen = std::collections::BTreeSet::new();
            for g in ALL_GROUPS {
                for reg_id in registers_in_group(g) {
                    if !seen.insert(reg_id) {
                        continue;
                    }
                    let meta = lookup_register(reg_id);
                    let name = meta.map(|m| m.name).unwrap_or("unknown").to_string();
                    let group = meta.map(|m| m.group.as_str()).unwrap_or("Unknown").to_string();
                    let val = self.simulated_regs.get(&reg_id).copied();
                    entries.push(RegisterSnapshotEntry {
                        register: reg_id,
                        name,
                        group,
                        raw_u32: val,
                        error: None,
                    });
                }
            }
            RegisterSnapshot {
                captured_at_unix: Self::now_unix_secs(),
                endpoint: self
                    .machine_status
                    .endpoint
                    .clone()
                    .unwrap_or_else(|| "SIM-OFFLINE".to_string()),
                wire_profile: WireProfile::PhSoft34,
                entries,
            }
        } else {
            let conn = self
                .machine_conn
                .clone()
                .ok_or_else(|| "Configuração de conexão ausente".to_string())?;
            let timeout = Duration::from_millis(conn.timeout_ms.unwrap_or(500).max(100));
            if conn.mode.eq_ignore_ascii_case("udp") {
                let ip_str = conn.udp_ip.as_deref().unwrap_or("192.168.1.100");
                let ip: Ipv4Addr = ip_str.parse().map_err(|e| format!("IP UDP inválido: {e}"))?;
                let cfg = UdpConfig::new(
                    ip,
                    DEFAULT_DEVICE_UDP_PORT,
                    Ipv4Addr::new(0, 0, 0, 0),
                    DEFAULT_LOCAL_UDP_PORT,
                    timeout,
                    1,
                )
                .map_err(|e| e.to_string())?;
                let mut session = LaserSession::new(UdpNetworkTransport::new(cfg), WireProfile::PhSoft34);
                session.connect().map_err(|e| e.to_string())?;
                session.capture_snapshot(&ALL_GROUPS)
            } else {
                let port_name = conn.usb_port.as_deref().unwrap_or("COM5");
                let mut cfg = SerialConfig::lasersoft_default(port_name);
                cfg.timeout = timeout;
                let mut session = LaserSession::new(FtdiSerialTransport::new(cfg), WireProfile::PhSoft34);
                session.connect().map_err(|e| e.to_string())?;
                session.capture_snapshot(&ALL_GROUPS)
            }
        };

        let index = self.machine_backups.len();
        let lbl = label
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| format!("Backup #{}", index + 1));
        let dto = MachineBackupDto {
            index,
            label: lbl.clone(),
            snapshot,
        };
        self.machine_backups.push(dto.clone());
        self.push_wire_log(
            "RX",
            "CaptureSnapshot",
            format!("{lbl} ({} registradores nos 6 grupos)", dto.snapshot.entries.len()),
        );
        Ok(dto)
    }

    pub fn machine_diff_backup(&self, req: DiffBackupReq) -> Result<Vec<RegisterDiffDto>, String> {
        let before = self
            .machine_backups
            .get(req.before_index)
            .ok_or_else(|| format!("Backup #{} não encontrado", req.before_index))?;
        let after = self
            .machine_backups
            .get(req.after_index)
            .ok_or_else(|| format!("Backup #{} não encontrado", req.after_index))?;
        Ok(before
            .snapshot
            .diff(&after.snapshot)
            .into_iter()
            .map(|d| RegisterDiffDto {
                register: d.register,
                register_hex: format!("0x{:04X}", d.register),
                name: d.name,
                before: d.before,
                after: d.after,
            })
            .collect())
    }

    pub fn machine_write_register_safe(
        &mut self,
        req: SafeWriteRegisterReq,
    ) -> Result<MachineStatusDto, String> {
        if !req.confirmed_by_operator {
            return Err(
                "Ação bloqueada: confirmação explícita do operador obrigatória para gravar registrador."
                    .to_string(),
            );
        }
        if self.machine_status.state == MachineLifecycleState::Disconnected {
            return Err("Controladora desconectada: conecte antes de gravar registradores.".to_string());
        }
        if let Some(def) = lookup_register(req.register) {
            if def.access == AccessMode::ReadOnly {
                return Err(format!(
                    "Registrador somente leitura 0x{:04X} ({}) não pode ser gravado.",
                    req.register, def.name
                ));
            }
        }

        if self.simulate_mode {
            // Valida framing e readback usando MockTransport real do bw-comm
            let wire_ack = WireProfile::PhSoft34.encode_payload(
                &encode_write_register(req.register, req.value).map_err(|e| e.to_string())?,
            );
            let mut mock = MockTransport::new("SIM-OFFLINE").with_framing(FramingMode::RawStream);
            mock.push_rx_ok(wire_ack.clone());
            mock.push_rx_ok(wire_ack);
            let mut session = LaserSession::new(mock, WireProfile::PhSoft34);
            session.connect().map_err(|e| e.to_string())?;
            session
                .write_register_verified(req.register, req.value)
                .map_err(|e| e.to_string())?;
            self.simulated_regs.insert(req.register, req.value);
            if req.register == 0x0026 {
                self.machine_status.bed_x_mm = Some(req.value as f64 / 1000.0);
            } else if req.register == 0x0036 {
                self.machine_status.bed_y_mm = Some(req.value as f64 / 1000.0);
            }
        } else {
            let conn = self
                .machine_conn
                .clone()
                .ok_or_else(|| "Configuração de conexão ausente".to_string())?;
            let timeout = Duration::from_millis(conn.timeout_ms.unwrap_or(500).max(100));
            if conn.mode.eq_ignore_ascii_case("udp") {
                let ip_str = conn.udp_ip.as_deref().unwrap_or("192.168.1.100");
                let ip: Ipv4Addr = ip_str.parse().map_err(|e| format!("IP UDP inválido: {e}"))?;
                let cfg = UdpConfig::new(
                    ip,
                    DEFAULT_DEVICE_UDP_PORT,
                    Ipv4Addr::new(0, 0, 0, 0),
                    DEFAULT_LOCAL_UDP_PORT,
                    timeout,
                    1,
                )
                .map_err(|e| e.to_string())?;
                let mut session = LaserSession::new(UdpNetworkTransport::new(cfg), WireProfile::PhSoft34);
                session.connect().map_err(|e| e.to_string())?;
                session
                    .write_register_verified(req.register, req.value)
                    .map_err(|e| e.to_string())?;
            } else {
                let port_name = conn.usb_port.as_deref().unwrap_or("COM5");
                let mut cfg = SerialConfig::lasersoft_default(port_name);
                cfg.timeout = timeout;
                let mut session = LaserSession::new(FtdiSerialTransport::new(cfg), WireProfile::PhSoft34);
                session.connect().map_err(|e| e.to_string())?;
                session
                    .write_register_verified(req.register, req.value)
                    .map_err(|e| e.to_string())?;
            }
        }

        self.push_wire_log(
            "TX/RX",
            "WriteRegisterVerified",
            format!("0x{:04X} <= 0x{:08X} (confirmado)", req.register, req.value),
        );
        Ok(self.machine_status.clone())
    }

    fn sanitize_controller_filename(raw: &str) -> String {
        let mut out = String::with_capacity(32);
        for ch in raw.trim().chars() {
            if out.len() >= 32 {
                break;
            }
            if ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' || ch == '.' {
                out.push(ch.to_ascii_uppercase());
            } else if ch.is_whitespace() && !out.ends_with('_') {
                out.push('_');
            }
        }
        let cleaned = out.trim_matches('_').to_string();
        if cleaned.is_empty() {
            "BEEWORK".to_string()
        } else {
            cleaned
        }
    }

    fn dispatch_with_transport<T: bw_comm::LaserTransport, R>(
        transport: T,
        op: impl FnOnce(&mut LaserSession<T>) -> Result<R, String>,
    ) -> Result<R, String> {
        let mut session = LaserSession::new(transport, WireProfile::PhSoft34);
        session.connect().map_err(|e| e.to_string())?;
        op(&mut session)
    }

    fn dispatch_real_device_command(&self, cmd: &DeviceCommand) -> Result<(), String> {
        let conn = self
            .machine_conn
            .as_ref()
            .ok_or_else(|| "Configuração de conexão ausente".to_string())?;
        let timeout = Duration::from_millis(conn.timeout_ms.unwrap_or(800).max(200));
        if conn.mode.eq_ignore_ascii_case("udp") {
            let ip_str = conn.udp_ip.as_deref().unwrap_or("192.168.1.100");
            let ip: Ipv4Addr = ip_str.parse().map_err(|e| format!("IP UDP inválido: {e}"))?;
            let cfg = UdpConfig::new(
                ip,
                DEFAULT_DEVICE_UDP_PORT,
                Ipv4Addr::new(0, 0, 0, 0),
                DEFAULT_LOCAL_UDP_PORT,
                timeout,
                1,
            )
            .map_err(|e| e.to_string())?;
            Self::dispatch_with_transport(UdpNetworkTransport::new(cfg), |s| {
                s.send_command(cmd).map(|_| ()).map_err(|e| e.to_string())
            })
        } else {
            let port_name = conn.usb_port.as_deref().unwrap_or("COM5");
            let mut cfg = SerialConfig::lasersoft_default(port_name);
            cfg.timeout = timeout;
            Self::dispatch_with_transport(FtdiSerialTransport::new(cfg), |s| {
                s.send_command(cmd).map(|_| ()).map_err(|e| e.to_string())
            })
        }
    }

    fn dispatch_real_download(
        &self,
        filename: &str,
        raw_bytes: &[u8],
        preview_width_mm: f64,
        preview_height_mm: f64,
    ) -> Result<(), String> {
        let conn = self
            .machine_conn
            .as_ref()
            .ok_or_else(|| "Configuração de conexão ausente".to_string())?;
        let timeout = Duration::from_millis(conn.timeout_ms.unwrap_or(1500).max(500));
        let cancel = AtomicBool::new(false);
        if conn.mode.eq_ignore_ascii_case("udp") {
            let ip_str = conn.udp_ip.as_deref().unwrap_or("192.168.1.100");
            let ip: Ipv4Addr = ip_str.parse().map_err(|e| format!("IP UDP inválido: {e}"))?;
            let cfg = UdpConfig::new(
                ip,
                DEFAULT_DEVICE_UDP_PORT,
                Ipv4Addr::new(0, 0, 0, 0),
                DEFAULT_LOCAL_UDP_PORT,
                timeout,
                1,
            )
            .map_err(|e| e.to_string())?;
            Self::dispatch_with_transport(UdpNetworkTransport::new(cfg), |s| {
                s.download_job_with_header(
                    filename,
                    raw_bytes,
                    preview_width_mm,
                    preview_height_mm,
                    &cancel,
                    |_| {},
                )
                .map_err(|e| e.to_string())
            })
        } else {
            let port_name = conn.usb_port.as_deref().unwrap_or("COM5");
            let mut cfg = SerialConfig::lasersoft_default(port_name);
            cfg.timeout = timeout;
            Self::dispatch_with_transport(FtdiSerialTransport::new(cfg), |s| {
                s.download_job_with_header(
                    filename,
                    raw_bytes,
                    preview_width_mm,
                    preview_height_mm,
                    &cancel,
                    |_| {},
                )
                .map_err(|e| e.to_string())
            })
        }
    }

    pub fn machine_execute_guarded(
        &mut self,
        req: GuardedMachineActionReq,
    ) -> Result<MachineStatusDto, String> {
        let act = req.action.trim().to_ascii_lowercase();
        if act == "stop" {
            if !self.simulate_mode && self.machine_status.state != MachineLifecycleState::Disconnected {
                let _ = self.dispatch_real_device_command(&DeviceCommand::Realtime(RealtimeCommand::Stop));
            }
            if self.machine_status.state != MachineLifecycleState::Disconnected {
                self.machine_status.state = MachineLifecycleState::ConnectedReadOnly;
                self.machine_status.work_state = Some("Parado (Segurança)".to_string());
            }
            self.push_wire_log(
                "TX",
                "EmergencyStop",
                "Parada imediata executada (sem bloqueio de confirmação)".to_string(),
            );
            return Ok(self.machine_status.clone());
        }

        if self.machine_status.state == MachineLifecycleState::Disconnected {
            return Err("Controladora desconectada: realize leitura inicial antes de operar.".to_string());
        }
        if !req.confirmed_by_operator {
            return Err(format!(
                "Ação física '{}' bloqueada sem confirmação explícita do operador.",
                req.action
            ));
        }

        match act.as_str() {
            "jog" => {
                let axis_str = req.axis.as_deref().unwrap_or("X").to_ascii_uppercase();
                let delta = req.delta_mm.unwrap_or(10.0);
                let axis_code = match axis_str.as_str() {
                    "Y" => AxisCode::Y,
                    "Z" => AxisCode::Z,
                    "U" => AxisCode::U,
                    _ => AxisCode::X,
                };
                if !self.simulate_mode {
                    self.dispatch_real_device_command(&DeviceCommand::Realtime(RealtimeCommand::Jog {
                        axis: axis_code,
                        delta_mm: delta,
                        speed_mms: 100.0,
                    }))?;
                }
                let bed_w = self.active_tab().doc.bed_width_mm;
                let bed_h = self.active_tab().doc.bed_height_mm;
                let cur_x = self.machine_status.head_x_mm.unwrap_or(0.0);
                let cur_y = self.machine_status.head_y_mm.unwrap_or(0.0);
                if axis_str == "X" {
                    self.machine_status.head_x_mm = Some((cur_x + delta).clamp(0.0, bed_w));
                } else if axis_str == "Y" {
                    self.machine_status.head_y_mm = Some((cur_y + delta).clamp(0.0, bed_h));
                }
                self.machine_status.state = MachineLifecycleState::ArmedConfirmed;
                self.push_wire_log("TX", "JogAxis", format!("Eixo {axis_str} {delta:+.2} mm"));
            }
            "datum" => {
                if !self.simulate_mode {
                    self.dispatch_real_device_command(&DeviceCommand::Realtime(RealtimeCommand::Datum))?;
                }
                self.machine_status.head_x_mm = Some(0.0);
                self.machine_status.head_y_mm = Some(0.0);
                self.machine_status.state = MachineLifecycleState::ArmedConfirmed;
                self.push_wire_log("TX", "Datum", "Retorno à origem X=0, Y=0 confirmado".to_string());
            }
            "run_box" => {
                let (_, compiled) = self.compile_current_job_full()?;
                if !self.simulate_mode {
                    self.dispatch_real_device_command(&DeviceCommand::Realtime(RealtimeCommand::RunBox))?;
                }
                let msg = compiled
                    .work_bbox
                    .map(|b| format!("Box [{:.1},{:.1}]->[{:.1},{:.1}] mm", b.min_x, b.min_y, b.max_x, b.max_y))
                    .unwrap_or_else(|| "Box vazio na mesa".to_string());
                self.machine_status.state = MachineLifecycleState::Executing;
                self.machine_status.work_state = Some("Enquadrando (Run Box)".to_string());
                self.push_wire_log("TX", "RunBox", msg);
            }
            "clip_box" => {
                let (_, compiled) = self.compile_current_job_full()?;
                if !self.simulate_mode {
                    self.dispatch_real_device_command(&DeviceCommand::Realtime(RealtimeCommand::ClipBox))?;
                }
                let msg = compiled
                    .work_bbox
                    .map(|b| format!("ClipBox [{:.1}×{:.1}] mm", b.width(), b.height()))
                    .unwrap_or_else(|| "ClipBox vazio".to_string());
                self.machine_status.state = MachineLifecycleState::Executing;
                self.machine_status.work_state = Some("Recortando Box (Clip)".to_string());
                self.push_wire_log("TX", "ClipBox", msg);
            }
            "pause" => {
                if !self.simulate_mode {
                    self.dispatch_real_device_command(&DeviceCommand::Realtime(RealtimeCommand::PauseContinue))?;
                }
                let next_paused = self.machine_status.state == MachineLifecycleState::Executing;
                self.machine_status.state = if next_paused {
                    MachineLifecycleState::ArmedConfirmed
                } else {
                    MachineLifecycleState::Executing
                };
                self.machine_status.work_state = Some(if next_paused {
                    "Pausado".to_string()
                } else {
                    "Executando Trabalho".to_string()
                });
                self.push_wire_log("TX", "PauseContinue", self.machine_status.work_state.clone().unwrap_or_default());
            }
            "pulse" => {
                if !self.simulate_mode {
                    self.dispatch_real_device_command(&DeviceCommand::Realtime(RealtimeCommand::Pulse {
                        power_pct: 15.0,
                        duration_ms: 80,
                    }))?;
                }
                self.machine_status.state = MachineLifecycleState::ArmedConfirmed;
                self.machine_status.work_state = Some("Pulso Teste (15% / 80ms)".to_string());
                self.push_wire_log("TX", "LaserPulse", "Pulso de alinhamento 15% · 80ms".to_string());
            }
            "download" => {
                let raw_name = req
                    .doc_name
                    .as_deref()
                    .unwrap_or(&self.active_tab().doc.name);
                let short_name = Self::sanitize_controller_filename(raw_name);
                let (compiled, summary) = self.compile_current_job_full()?;
                let (preview_w_mm, preview_h_mm) = compiled
                    .work_bbox
                    .map(|bb| (bb.width(), bb.height()))
                    .unwrap_or((160.0, 160.0));
                if !self.simulate_mode {
                    self.dispatch_real_download(
                        &short_name,
                        &compiled.raw_bytes,
                        preview_w_mm,
                        preview_h_mm,
                    )?;
                }
                let next_slot = self
                    .machine_docs
                    .iter()
                    .map(|d| d.slot)
                    .max()
                    .unwrap_or(0)
                    .saturating_add(1);
                self.machine_docs.push(InternalDocDto {
                    slot: next_slot,
                    name: short_name.clone(),
                    size_bytes: summary.raw_bytes_len,
                });
                self.machine_status.state = MachineLifecycleState::ArmedConfirmed;
                self.machine_status.work_state = Some(format!("Pronto: {short_name}"));
                self.push_wire_log(
                    "TX",
                    "DownloadDocument",
                    format!("{short_name}: {} bytes + cabeçalho 0xE8 0x02 ({} pacotes <=1024 B)", summary.raw_bytes_len, summary.packet_count),
                );
            }
            "start" => {
                let (_, summary) = self.compile_current_job_full()?;
                let slot_opt = req
                    .doc_name
                    .as_deref()
                    .and_then(|s| s.trim().parse::<u16>().ok())
                    .filter(|&n| n > 0);
                if !self.simulate_mode {
                    let cmd = match slot_opt {
                        Some(slot) => DeviceCommand::DocumentControl {
                            op: DocumentOp::Start,
                            filename: Some(slot.to_string()),
                        },
                        None => DeviceCommand::Realtime(RealtimeCommand::StartWork),
                    };
                    self.dispatch_real_device_command(&cmd)?;
                }
                self.machine_status.state = MachineLifecycleState::Executing;
                self.machine_status.work_state = Some("Executando Trabalho".to_string());
                self.push_wire_log(
                    "TX",
                    "StartJob",
                    format!("Corte iniciado via 0xD8 0x43 ({} bytes)", summary.raw_bytes_len),
                );
            }
            other => {
                return Err(format!("Ação de máquina desconhecida: {other}"));
            }
        }
        Ok(self.machine_status.clone())
    }

    pub fn machine_list_internal_docs(&self) -> Vec<InternalDocDto> {
        self.machine_docs.clone()
    }

    pub fn machine_delete_internal_doc(
        &mut self,
        req: DeleteInternalDocReq,
    ) -> Result<Vec<InternalDocDto>, String> {
        if self.machine_status.state == MachineLifecycleState::Disconnected {
            return Err("Controladora desconectada.".to_string());
        }
        if !req.confirmed_by_operator {
            return Err("Exclusão na memória interna exige confirmação do operador.".to_string());
        }
        let cmd = DeviceCommand::DocumentControl {
            op: DocumentOp::Delete,
            filename: Some(req.slot.to_string()),
        };
        let cmd_bytes = cmd.encode_command().map_err(|e| e.to_string())?;
        if !self.simulate_mode {
            self.dispatch_real_device_command(&cmd)?;
        }
        let before = self.machine_docs.len();
        self.machine_docs.retain(|d| d.slot != req.slot);
        if self.machine_docs.len() == before {
            return Err(format!("Documento slot #{} não encontrado.", req.slot));
        }
        self.push_wire_log(
            "TX",
            "DeleteInternalDoc",
            format!("Slot #{} removido ({} bytes cmd)", req.slot, cmd_bytes.len()),
        );
        Ok(self.machine_docs.clone())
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
            origin_mode: JobOriginMode::TopLeftOfJob,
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

    #[test]
    fn desktop_state_canvas_dimensions_resize_and_move_objects() {
        let mut state = AppState::new_demo();
        state.new_document("CotasFusion".into(), 1000.0, 600.0);

        let snap1 = state
            .add_rectangle(AddRectReq {
                x: 50.0,
                y: 50.0,
                width: 80.0,
                height: 40.0,
                corner_radius_mm: 0.0,
                pen_index: 0,
                name: Some("Placa".into()),
            })
            .unwrap();
        let rect_id = snap1.entities[0].id;

        let snap2 = state
            .add_ellipse(AddEllipseReq {
                cx: 200.0,
                cy: 70.0,
                rx: 10.0,
                ry: 10.0,
                pen_index: 0,
                name: Some("Furo".into()),
            })
            .unwrap();
        let hole_id = snap2.entities[1].id;

        let snapped_var = state
            .upsert_global_var(SketchVariableReq {
                name: "largura_placa".into(),
                value_mm: 120.0,
                description: None,
            })
            .unwrap();
        assert!(snapped_var
            .global_vars
            .iter()
            .any(|v| v.name == "largura_placa" && (v.value_mm - 120.0).abs() < 1e-6));

        let sized = state
            .upsert_canvas_dimension(UpsertCanvasDimReq {
                id: None,
                kind: CanvasDimKind::ObjectWidth,
                a: DimAnchor {
                    entity_id: Some(rect_id),
                    kind: DimAnchorKind::EntityCenter,
                    subpath_idx: None,
                    node_idx: None,
                    fallback_pt: Point2::new(90.0, 70.0),
                },
                b: None,
                target_expr: "largura_placa".into(),
                offset_pt: Point2::new(90.0, 30.0),
                reference_only: Some(false),
            })
            .unwrap();
        let rect_bb = sized.entities[0].bbox.unwrap();
        assert!((rect_bb.width() - 120.0).abs() < 1e-3);

        let diam = state
            .upsert_canvas_dimension(UpsertCanvasDimReq {
                id: None,
                kind: CanvasDimKind::Diameter,
                a: DimAnchor {
                    entity_id: Some(hole_id),
                    kind: DimAnchorKind::EntityCircle,
                    subpath_idx: None,
                    node_idx: None,
                    fallback_pt: Point2::new(200.0, 70.0),
                },
                b: None,
                target_expr: "30".into(),
                offset_pt: Point2::new(225.0, 45.0),
                reference_only: Some(false),
            })
            .unwrap();
        let hole_bb = diam.entities[1].bbox.unwrap();
        assert!((hole_bb.width() - 30.0).abs() < 1e-2);

        let spaced = state
            .upsert_canvas_dimension(UpsertCanvasDimReq {
                id: None,
                kind: CanvasDimKind::DistanceX,
                a: DimAnchor {
                    entity_id: Some(rect_id),
                    kind: DimAnchorKind::EntityCenter,
                    subpath_idx: None,
                    node_idx: None,
                    fallback_pt: Point2::new(90.0, 70.0),
                },
                b: Some(DimAnchor {
                    entity_id: Some(hole_id),
                    kind: DimAnchorKind::EntityCenter,
                    subpath_idx: None,
                    node_idx: None,
                    fallback_pt: Point2::new(200.0, 70.0),
                }),
                target_expr: "200".into(),
                offset_pt: Point2::new(190.0, 20.0),
                reference_only: Some(false),
            })
            .unwrap();
        let c_rect = spaced.entities[0].bbox.unwrap().center();
        let c_hole = spaced.entities[1].bbox.unwrap().center();
        assert!(((c_hole.x - c_rect.x).abs() - 200.0).abs() < 1e-2);

        // Alterar variável global atualiza cota automaticamente
        let updated = state
            .upsert_global_var(SketchVariableReq {
                name: "largura_placa".into(),
                value_mm: 150.0,
                description: None,
            })
            .unwrap();
        assert!((updated.entities[0].bbox.unwrap().width() - 150.0).abs() < 1e-3);
    }

    #[test]
    fn desktop_state_saves_and_loads_bw_project_roundtrip() {
        let mut state = AppState::new_demo();
        state.new_document("Suporte Laser".into(), 1000.0, 700.0);
        let s1 = state
            .add_rectangle(AddRectReq {
                x: 20.0,
                y: 20.0,
                width: 100.0,
                height: 50.0,
                corner_radius_mm: 4.0,
                pen_index: 0,
                name: Some("Base".into()),
            })
            .unwrap();
        let eid = s1.entities[0].id;
        state
            .upsert_canvas_dimension(UpsertCanvasDimReq {
                id: None,
                kind: CanvasDimKind::ObjectWidth,
                a: DimAnchor {
                    entity_id: Some(eid),
                    kind: DimAnchorKind::EntityCenter,
                    subpath_idx: None,
                    node_idx: None,
                    fallback_pt: Point2::new(70.0, 45.0),
                },
                b: None,
                target_expr: "110".into(),
                offset_pt: Point2::new(70.0, 10.0),
                reference_only: Some(false),
            })
            .unwrap();

        let saved = state
            .save_project_bw(SaveProjectBwReq {
                guides: vec![GuideLineDto {
                    id: "g1".into(),
                    axis: "x".into(),
                    position_mm: 250.0,
                }],
                unit_mode: "mm".into(),
                grid_step_mm: 10.0,
                nudge_mm: 0.5,
                cam_config: None,
            })
            .unwrap();
        assert!(saved.filename.ends_with(".bw"));

        let loaded = state
            .load_project_bw(LoadProjectBwReq {
                bytes_base64: saved.content_base64,
                filename: Some(saved.filename),
            })
            .unwrap();
        assert_eq!(loaded.snapshot.doc_name, "Suporte Laser");
        assert_eq!(loaded.snapshot.dimensions.len(), 1);
        assert_eq!(loaded.guides.len(), 1);
        assert!((loaded.guides[0].position_mm - 250.0).abs() < 1e-6);
        assert!((loaded.snapshot.entities[0].bbox.unwrap().width() - 110.0).abs() < 1e-3);
    }

    #[test]
    fn desktop_state_dimension_edge_to_hole_units_and_d1_refs() {
        let mut state = AppState::new_demo();
        state.new_document("SolidCraftCotas".into(), 1000.0, 600.0);

        let s1 = state
            .add_rectangle(AddRectReq {
                x: 100.0,
                y: 100.0,
                width: 80.0,
                height: 60.0,
                corner_radius_mm: 6.0,
                pen_index: 0,
                name: Some("Chapa".into()),
            })
            .unwrap();
        let plate_id = s1.entities[0].id;

        let s2 = state
            .add_ellipse(AddEllipseReq {
                cx: 160.0,
                cy: 130.0,
                rx: 8.0,
                ry: 8.0,
                pen_index: 0,
                name: Some("Furo".into()),
            })
            .unwrap();
        let hole_id = s2.entities[1].id;

        // d1 com vírgula decimal + sufixo mm preservando corner_radii
        let after_d1 = state
            .upsert_canvas_dimension(UpsertCanvasDimReq {
                id: None,
                kind: CanvasDimKind::ObjectWidth,
                a: DimAnchor {
                    entity_id: Some(plate_id),
                    kind: DimAnchorKind::EdgeTop,
                    subpath_idx: None,
                    node_idx: None,
                    fallback_pt: Point2::new(140.0, 100.0),
                },
                b: None,
                target_expr: "200,5 mm".into(),
                offset_pt: Point2::new(140.0, 75.0),
                reference_only: Some(false),
            })
            .unwrap();
        let plate_ent = &after_d1.entities[0];
        let plate_bb = plate_ent.bbox.unwrap();
        assert!((plate_bb.width() - 200.5).abs() < 1e-3);
        assert_eq!(plate_ent.corner_radii, Some([6.0, 6.0, 6.0, 6.0]));

        // d2 medindo borda esquerda da chapa ate centro do furo referenciando d1
        let after_d2 = state
            .upsert_canvas_dimension(UpsertCanvasDimReq {
                id: None,
                kind: CanvasDimKind::DistanceX,
                a: DimAnchor {
                    entity_id: Some(plate_id),
                    kind: DimAnchorKind::EdgeLeft,
                    subpath_idx: None,
                    node_idx: None,
                    fallback_pt: Point2::new(plate_bb.min_x, 130.0),
                },
                b: Some(DimAnchor {
                    entity_id: Some(hole_id),
                    kind: DimAnchorKind::EntityCircle,
                    subpath_idx: None,
                    node_idx: None,
                    fallback_pt: Point2::new(160.0, 130.0),
                }),
                target_expr: "d1 / 4".into(),
                offset_pt: Point2::new(70.0, 60.0),
                reference_only: Some(false),
            })
            .unwrap();
        let plate_left_1 = after_d2.entities[0].bbox.unwrap().min_x;
        let hole_cx_1 = after_d2.entities[1].bbox.unwrap().center().x;
        assert!(((hole_cx_1 - plate_left_1) - 50.125).abs() < 1e-2);

        // Alterar d1 para "20 cm" (= 200 mm) recalcula d2 em cascata para 50.0 mm
        let after_cm = state
            .upsert_canvas_dimension(UpsertCanvasDimReq {
                id: Some(1),
                kind: CanvasDimKind::ObjectWidth,
                a: DimAnchor {
                    entity_id: Some(plate_id),
                    kind: DimAnchorKind::EdgeTop,
                    subpath_idx: None,
                    node_idx: None,
                    fallback_pt: Point2::new(140.0, 100.0),
                },
                b: None,
                target_expr: "20 cm".into(),
                offset_pt: Point2::new(140.0, 75.0),
                reference_only: Some(false),
            })
            .unwrap();
        let plate_bb_2 = after_cm.entities[0].bbox.unwrap();
        let hole_cx_2 = after_cm.entities[1].bbox.unwrap().center().x;
        assert!((plate_bb_2.width() - 200.0).abs() < 1e-3);
        assert!(((hole_cx_2 - plate_bb_2.min_x) - 50.0).abs() < 1e-2);
    }

    #[test]
    fn desktop_state_entrega4_distribute_array_boundary_and_rename() {
        let mut state = AppState::new_demo();
        state.new_document("Entrega4Desktop".into(), 1000.0, 600.0);

        let s1 = state
            .add_rectangle(AddRectReq {
                x: 10.0,
                y: 10.0,
                width: 30.0,
                height: 20.0,
                corner_radius_mm: 0.0,
                pen_index: 0,
                name: Some("Peca".into()),
            })
            .unwrap();
        let id1 = s1.entities[0].id;

        let renamed = state
            .rename_entity(RenameEntityReq {
                id: id1,
                name: "SuportePrincipal".into(),
            })
            .unwrap();
        assert_eq!(
            renamed.entities[0].name.as_deref(),
            Some("SuportePrincipal")
        );

        let arr = state
            .array_rect_selection(ArrayRectReq {
                ids: vec![id1],
                count_x: 3,
                count_y: 1,
                offset_x_mm: 10.0,
                offset_y_mm: 0.0,
                dislocation_x_mm: 0.0,
                dislocation_y_mm: 0.0,
            })
            .unwrap();
        assert_eq!(arr.entities.len(), 3);

        let all_ids: Vec<u64> = arr.entities.iter().map(|e| e.id).collect();
        let dist = state
            .distribute_selection(DistributeReq {
                ids: all_ids.clone(),
                op: DistributeOpDto::SpacingH,
                to_bed: false,
            })
            .unwrap();
        assert_eq!(dist.entities.len(), 3);

        let bnd = state.auto_boundary_selection(&[id1]).unwrap();
        assert_eq!(bnd.entities.len(), 4);

        let offs = state
            .offset_copies_selection(OffsetCopiesReq {
                ids: vec![id1],
                step_mm: 2.0,
                copies: 2,
                keep_original: true,
            })
            .unwrap();
        assert_eq!(offs.entities.len(), 6);
    }

    #[test]
    fn desktop_state_entrega5_raster_pipeline_and_cam_savings() {
        use image::{ImageBuffer, ImageEncoder, Luma};

        let mut img: ImageBuffer<Luma<u8>, Vec<u8>> = ImageBuffer::new(4, 4);
        for (x, y, px) in img.enumerate_pixels_mut() {
            let val = if (x + y) % 2 == 0 { 20 } else { 220 };
            *px = Luma([val]);
        }
        let mut png_raw = Vec::new();
        image::codecs::png::PngEncoder::new(&mut png_raw)
            .write_image(img.as_raw(), 4, 4, image::ExtendedColorType::L8)
            .unwrap();

        let mut state = AppState::new_demo();
        let snap1 = state
            .import_bytes_doc(ImportBytesReq {
                filename: "teste_raster.png".into(),
                content_base64: BASE64_STANDARD.encode(&png_raw),
                center_on_bed: true,
                merge_tol_mm: 0.05,
                dedup_tol_mm: 0.01,
            })
            .unwrap();
        assert_eq!(snap1.rasters.len(), 1);
        let r0 = &snap1.rasters[0];
        assert!(!r0.preview_png_base64.is_empty());
        let before_preview = r0.preview_png_base64.clone();

        let snap2 = state
            .update_raster_pipeline(UpdateRasterPipelineReq {
                id: r0.id,
                brightness: 0.05,
                contrast: 1.5,
                invert: true,
                dither: DitherAlgorithm::Atkinson,
                dot_size_mm: 0.12,
            })
            .unwrap();
        assert_eq!(snap2.rasters[0].pipeline.dither, DitherAlgorithm::Atkinson);
        assert!(snap2.rasters[0].pipeline.invert);
        assert_ne!(snap2.rasters[0].preview_png_base64, before_preview);

        let undone = state.undo();
        assert!(!undone.rasters[0].pipeline.invert);
        let redone = state.redo();
        assert!(redone.rasters[0].pipeline.invert);

        // Valida two_opt_savings_pct na simulação CAM com geometrias dispersas
        state.new_document("SavingsCam".into(), 600.0, 400.0);
        for (x, y) in [(250.0, 250.0), (20.0, 20.0), (240.0, 240.0), (30.0, 30.0)] {
            state
                .add_rectangle(AddRectReq {
                    x,
                    y,
                    width: 8.0,
                    height: 8.0,
                    corner_radius_mm: 0.0,
                    pen_index: 0,
                    name: None,
                })
                .unwrap();
        }
        let cam_ws = state.run_cam_plan(CamRunReq {
            algorithm: SortAlgorithm::TwoOpt,
            inside_first: true,
            auto_start_point: true,
            lead_kind: LeadType::None,
            lead_in_mm: 0.0,
            lead_out_mm: 0.0,
            kerf_mm: 0.0,
            hourly_rate: 100.0,
            material_cost_m2: 40.0,
            origin_mode: JobOriginMode::TopLeftOfJob,
        });
        let plan = cam_ws.cam_plan.unwrap();
        assert!(plan.stats.two_opt_savings_pct >= 0.0);
        assert!(plan.stats.two_opt_savings_pct > 20.0);
    }

    #[test]
    fn desktop_state_entrega6_safety_guards_and_snapshot_diff() {
        let mut state = AppState::new_demo();

        // 1. Conectar em modo simulado somente leitura
        let status = state
            .machine_connect_readonly(MachineConnectReq {
                mode: "usb".into(),
                usb_port: Some("COM5".into()),
                udp_ip: None,
                timeout_ms: Some(300),
                simulate_offline: Some(true),
            })
            .unwrap();
        assert_eq!(status.state, MachineLifecycleState::ConnectedReadOnly);
        assert_eq!(status.machine_key.as_deref(), Some("968869"));

        // 2. Ações físicas SEM confirmação devem falhar
        assert!(state
            .machine_execute_guarded(GuardedMachineActionReq {
                action: "jog".into(),
                axis: Some("X".into()),
                delta_mm: Some(10.0),
                doc_name: None,
                confirmed_by_operator: false,
            })
            .is_err());
        assert!(state
            .machine_execute_guarded(GuardedMachineActionReq {
                action: "start".into(),
                axis: None,
                delta_mm: None,
                doc_name: None,
                confirmed_by_operator: false,
            })
            .is_err());
        assert!(state
            .machine_write_register_safe(SafeWriteRegisterReq {
                register: 0x0026,
                value: 1_250_000,
                confirmed_by_operator: false,
            })
            .is_err());

        // 3. Parada de segurança funciona MESMO sem confirmação explícita
        let stopped = state
            .machine_execute_guarded(GuardedMachineActionReq {
                action: "stop".into(),
                axis: None,
                delta_mm: None,
                doc_name: None,
                confirmed_by_operator: false,
            })
            .unwrap();
        assert_eq!(stopped.state, MachineLifecycleState::ConnectedReadOnly);

        // 4. Escrita em registrador ReadOnly (0x0183) é bloqueada mesmo COM confirmação
        assert!(state
            .machine_write_register_safe(SafeWriteRegisterReq {
                register: 0x0183,
                value: 1234,
                confirmed_by_operator: true,
            })
            .is_err());

        // 5. Backup antes, escrita verificada em 0x0026 (ReadWrite), backup depois e diff
        let b0 = state.machine_capture_backup(Some("Antes".into())).unwrap();
        let after_write = state
            .machine_write_register_safe(SafeWriteRegisterReq {
                register: 0x0026,
                value: 1_400_000,
                confirmed_by_operator: true,
            })
            .unwrap();
        assert_eq!(after_write.bed_x_mm, Some(1400.0));
        let b1 = state.machine_capture_backup(Some("Depois".into())).unwrap();
        let diffs = state
            .machine_diff_backup(DiffBackupReq {
                before_index: b0.index,
                after_index: b1.index,
            })
            .unwrap();
        assert_eq!(diffs.len(), 1);
        assert_eq!(diffs[0].register, 0x0026);
        assert_eq!(diffs[0].before, Some(1_300_000));
        assert_eq!(diffs[0].after, Some(1_400_000));

        // 6. Jog e Download/Delete na memória interna com confirmação
        let jogged = state
            .machine_execute_guarded(GuardedMachineActionReq {
                action: "jog".into(),
                axis: Some("X".into()),
                delta_mm: Some(25.0),
                doc_name: None,
                confirmed_by_operator: true,
            })
            .unwrap();
        assert_eq!(jogged.head_x_mm, Some(25.0));

        let before_docs = state.machine_list_internal_docs().len();
        state
            .machine_execute_guarded(GuardedMachineActionReq {
                action: "download".into(),
                axis: None,
                delta_mm: None,
                doc_name: Some("PECA_TESTE.RD".into()),
                confirmed_by_operator: true,
            })
            .unwrap();
        let docs = state.machine_list_internal_docs();
        assert_eq!(docs.len(), before_docs + 1);
        let new_slot = docs.last().unwrap().slot;
        let after_del = state
            .machine_delete_internal_doc(DeleteInternalDocReq {
                slot: new_slot,
                confirmed_by_operator: true,
            })
            .unwrap();
        assert_eq!(after_del.len(), before_docs);
    }

    #[test]
    fn desktop_state_entrega7a_prune_layers_job_origin_and_download() {
        let mut state = AppState::new_demo();
        let empty = state.new_document("Vazio".into(), 1000.0, 600.0);
        assert!(empty.layers.is_empty());
        assert!(empty.job_origin.is_none());

        let with_rect = state
            .add_rectangle(AddRectReq {
                x: 120.0,
                y: 80.0,
                width: 60.0,
                height: 40.0,
                corner_radius_mm: 0.0,
                pen_index: 0,
                name: Some("Peca7A".into()),
            })
            .unwrap();
        assert_eq!(with_rect.layers.len(), 1);
        assert_eq!(with_rect.layers[0].id, 0);
        let orig = with_rect.job_origin.expect("job_origin deve ser calculada");
        assert!((orig.x - 120.0).abs() < 1e-6);
        assert!((orig.y - 80.0).abs() < 1e-6);

        // Trocar para pen 2 (Teal): camada 0 fantasma deve sumir e restar apenas camada 2
        let reassigned = state.assign_layer(AssignLayerReq {
            ids: vec![with_rect.entities[0].id],
            pen_index: 2,
        });
        assert_eq!(reassigned.layers.len(), 1);
        assert_eq!(reassigned.layers[0].id, 2);

        state
            .machine_connect_readonly(MachineConnectReq {
                mode: "usb".into(),
                usb_port: Some("COM5".into()),
                udp_ip: None,
                timeout_ms: Some(200),
                simulate_offline: Some(true),
            })
            .unwrap();
        let paused = state
            .machine_execute_guarded(GuardedMachineActionReq {
                action: "pause".into(),
                axis: None,
                delta_mm: None,
                doc_name: None,
                confirmed_by_operator: true,
            })
            .unwrap();
        assert_eq!(paused.state, MachineLifecycleState::Executing);
        let pulsed = state
            .machine_execute_guarded(GuardedMachineActionReq {
                action: "pulse".into(),
                axis: None,
                delta_mm: None,
                doc_name: None,
                confirmed_by_operator: true,
            })
            .unwrap();
        assert_eq!(pulsed.state, MachineLifecycleState::ArmedConfirmed);
    }

    #[test]
    fn desktop_state_entrega7b_save_load_path_and_recent_files() {
        let mut state = AppState::new_demo();
        let tmp_dir = std::env::temp_dir().join("bw_test_entrega7b");
        let _ = std::fs::remove_dir_all(&tmp_dir);
        std::fs::create_dir_all(&tmp_dir).unwrap();
        state.recent_store_path = tmp_dir.join("recents.json");
        let target = tmp_dir.join("suporte_motor.bw");

        let saved_snap = state
            .save_project_bw_to_path(SaveProjectPathReq {
                path: target.to_string_lossy().to_string(),
                guides: Vec::new(),
                unit_mode: "mm".into(),
                grid_step_mm: 10.0,
                nudge_mm: 1.0,
                cam_config: None,
            })
            .unwrap();
        assert_eq!(saved_snap.doc_name, "suporte_motor");
        assert!(!saved_snap.doc_dirty);
        assert_eq!(
            saved_snap.doc_file_path.as_deref(),
            Some(target.to_string_lossy().as_ref())
        );
        assert!(target.exists());

        let recents = state.list_recent_files();
        assert_eq!(recents.len(), 1);
        assert!(recents[0].thumbnail_svg.contains("<svg"));
        assert!(!recents[0].pinned);

        let pinned = state
            .toggle_pin_recent_file(&target.to_string_lossy())
            .unwrap();
        assert!(pinned[0].pinned);

        let loaded = state
            .load_project_bw_from_path(LoadProjectPathReq {
                path: target.to_string_lossy().to_string(),
            })
            .unwrap();
        assert_eq!(loaded.snapshot.doc_name, "suporte_motor");

        let tpl = state
            .create_template_document(CreateTemplateReq {
                template_id: "keychain".into(),
                bed_width_mm: Some(600.0),
                bed_height_mm: Some(400.0),
            })
            .unwrap();
        assert_eq!(tpl.bed_width_mm, 600.0);
        assert!(tpl.entities.len() >= 2);

        let after_remove = state
            .remove_recent_file(&target.to_string_lossy())
            .unwrap();
        assert!(after_remove.is_empty());
        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn desktop_state_entrega7c_export_eps_ai_png_and_rd_to_path() {
        let mut state = AppState::new_demo();
        let tmp_dir = std::env::temp_dir().join("bw_test_entrega7c");
        let _ = std::fs::remove_dir_all(&tmp_dir);
        std::fs::create_dir_all(&tmp_dir).unwrap();

        for (fname, expected_magic) in [
            ("saida.eps", b"%!PS-Adobe-3.0 EPSF-3.0".as_slice()),
            ("saida.ai", b"%PDF-1.4".as_slice()),
            ("saida.png", &[0x89, b'P', b'N', b'G']),
        ] {
            let p = tmp_dir.join(fname);
            let res = state
                .export_document_to_path(ExportToPathReq {
                    path: p.to_string_lossy().to_string(),
                    format: None,
                    only_output_layers: false,
                    only_selected: false,
                    selected_ids: Vec::new(),
                    bounds_mode: Some("objects".into()),
                    eps_ps_level: Some("level3".into()),
                    eps_color_space: Some("cmyk".into()),
                    text_as_curves: Some(true),
                    dpi: Some(150),
                    transparent_bg: Some(true),
                })
                .unwrap();
            assert!(res.byte_len > 20);
            let disk = std::fs::read(&p).unwrap();
            assert!(disk.starts_with(expected_magic), "magic inválido em {fname}");
        }

        let rd_path = tmp_dir.join("maquina.rd");
        let rd_res = state
            .export_document_to_path(ExportToPathReq {
                path: rd_path.to_string_lossy().to_string(),
                format: Some("rd".into()),
                only_output_layers: true,
                only_selected: false,
                selected_ids: Vec::new(),
                bounds_mode: None,
                eps_ps_level: None,
                eps_color_space: None,
                text_as_curves: None,
                dpi: None,
                transparent_bg: None,
            })
            .unwrap();
        assert!(rd_res.byte_len > 10);
        assert!(rd_path.exists());
        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn desktop_state_entrega7d_corel_flyouts_and_system_fonts() {
        let mut state = AppState::new_demo();
        let ws = state.new_document("7D".into(), 600.0, 400.0);
        assert!(ws.entities.is_empty());

        let ws = state
            .add_rect_3_points(Add3PointsReq {
                p1: Point2::new(10.0, 10.0),
                p2: Point2::new(110.0, 10.0),
                p3: Point2::new(60.0, 60.0),
                pen_index: 0,
            })
            .unwrap();
        assert_eq!(ws.entities.len(), 1);

        let ws = state
            .add_ellipse_3_points(Add3PointsReq {
                p1: Point2::new(150.0, 40.0),
                p2: Point2::new(230.0, 40.0),
                p3: Point2::new(190.0, 70.0),
                pen_index: 1,
            })
            .unwrap();
        assert_eq!(ws.entities.len(), 2);

        let ws = state
            .add_spiral(AddSpiralReq {
                cx: 300.0,
                cy: 200.0,
                radius_mm: 40.0,
                turns: 3,
                logarithmic: false,
                pen_index: 0,
                expansion: None,
                size_mm: None,
            })
            .unwrap();
        assert_eq!(ws.entities.len(), 3);

        let ws = state
            .add_graph_paper(AddGridReq {
                x: 20.0,
                y: 120.0,
                width: 100.0,
                height: 60.0,
                cols: 5,
                rows: 3,
                pen_index: 2,
            })
            .unwrap();
        assert_eq!(ws.entities.len(), 4);

        let ws = state
            .add_impact(AddImpactReq {
                cx: 450.0,
                cy: 200.0,
                outer_r: 45.0,
                inner_r: 12.0,
                rays: 18,
                pen_index: 0,
                size_mm: None,
            })
            .unwrap();
        assert_eq!(ws.entities.len(), 5);

        let ws = state
            .add_common_shape(AddCommonShapeReq {
                x: 150.0,
                y: 250.0,
                width: 60.0,
                height: 50.0,
                kind: CommonShapeKind::Arrow,
                pen_index: 0,
                glyph: None,
            })
            .unwrap();
        assert_eq!(ws.entities.len(), 6);

        let fonts = state.list_system_fonts();
        assert!(!fonts.is_empty());
    }

    #[test]
    fn machine_download_sanitizes_name_and_executes_guarded_start_and_delete() {
        let mut state = AppState::new_demo();
        state
            .machine_connect_readonly(MachineConnectReq {
                mode: "usb".to_string(),
                usb_port: Some("COM5".to_string()),
                udp_ip: None,
                timeout_ms: Some(400),
                simulate_offline: Some(true),
            })
            .unwrap();

        let status_dl = state
            .machine_execute_guarded(GuardedMachineActionReq {
                action: "download".to_string(),
                axis: None,
                delta_mm: None,
                doc_name: Some("Placa Corte 01".to_string()),
                confirmed_by_operator: true,
            })
            .unwrap();
        assert_eq!(status_dl.state, MachineLifecycleState::ArmedConfirmed);
        let docs = state.machine_list_internal_docs();
        assert_eq!(docs.last().unwrap().name, "PLACA_CORTE_01");

        let status_start = state
            .machine_execute_guarded(GuardedMachineActionReq {
                action: "start".to_string(),
                axis: None,
                delta_mm: None,
                doc_name: None,
                confirmed_by_operator: true,
            })
            .unwrap();
        assert_eq!(status_start.state, MachineLifecycleState::Executing);
    }

    #[test]
    fn snap_to_join_closes_single_open_endpoint() {
        let mut state = AppState::new_demo();
        let open_sp = SubPath {
            nodes: vec![
                bw_cad::BezierNode::corner(Point2::new(10.0, 10.0)),
                bw_cad::BezierNode::corner(Point2::new(40.0, 10.0)),
                bw_cad::BezierNode::corner(Point2::new(25.0, 35.0)),
                bw_cad::BezierNode::corner(Point2::new(10.6, 10.4)),
            ],
            closed: false,
        };
        let ws = state
            .add_bezier_path(AddBezierPathReq {
                subpaths: vec![open_sp],
                pen_index: 0,
                name: Some("OpenTri".to_string()),
            })
            .unwrap();
        let ent_id = ws.entities.last().unwrap().id;
        let snap_ws = state
            .snap_join_endpoint(SnapJoinEndpointReq {
                entity_id: ent_id,
                subpath_idx: 0,
                node_idx: 3,
                dx: -0.5,
                dy: -0.35,
                snap_tol_mm: 1.5,
            })
            .unwrap();
        let updated = snap_ws.entities.iter().find(|e| e.id == ent_id).unwrap();
        assert!(updated.bezier_subpaths[0].closed);
        assert_eq!(updated.bezier_subpaths[0].nodes.len(), 3);

        // Atomic 1-step undo restores the open 4-node contour cleanly
        let undo_ws = state.undo();
        let reverted = undo_ws.entities.iter().find(|e| e.id == ent_id).unwrap();
        assert!(!reverted.bezier_subpaths[0].closed);
        assert_eq!(reverted.bezier_subpaths[0].nodes.len(), 4);
    }

    #[test]
    fn node_batch_delete_and_corner_style_undo_are_atomic() {
        let mut state = AppState::new_demo();
        let rect_id = state.snapshot().entities[0].id;
        let ws_styled = state
            .apply_corner_radii_styled(CornerRadiiStyledReq {
                ids: vec![rect_id],
                radii: [6.0, 6.0, 6.0, 6.0],
                style: CornerStyle::Chamfer,
            })
            .unwrap();
        let ent = ws_styled.entities.iter().find(|e| e.id == rect_id).unwrap();
        assert_eq!(ent.corner_style, CornerStyle::Chamfer);
        assert_eq!(ent.corner_radii, Some([6.0, 6.0, 6.0, 6.0]));

        let (ws_del, deleted) = state
            .apply_node_batch(ApplyNodeBatchReq {
                entity_id: rect_id,
                nodes: vec![(0, 1), (0, 3)],
                op: NodeBatchOp::DeleteBatch,
            })
            .unwrap();
        assert_eq!(deleted, 2);
        let ent_after = ws_del.entities.iter().find(|e| e.id == rect_id).unwrap();
        assert_eq!(ent_after.bezier_subpaths[0].nodes.len(), 6);
        assert_eq!(ent_after.corner_radii, None);

        // Single undo restores both deleted nodes + chamfered corner state
        let ws_undo = state.undo();
        let ent_undo = ws_undo.entities.iter().find(|e| e.id == rect_id).unwrap();
        assert_eq!(ent_undo.bezier_subpaths[0].nodes.len(), 8);
        assert_eq!(ent_undo.corner_style, CornerStyle::Chamfer);
    }

    #[test]
    fn delete_entity_removes_linked_dimensions_and_supports_batch_dim_delete() {
        let mut state = AppState::new_demo();
        let snap = state.snapshot();
        let id1 = snap.entities[0].id;
        let id2 = snap.entities[1].id;
        let _ = state.upsert_canvas_dimension(UpsertCanvasDimReq {
            id: None,
            kind: CanvasDimKind::ObjectWidth,
            a: DimAnchor {
                entity_id: Some(id1),
                kind: DimAnchorKind::EntityCenter,
                subpath_idx: None,
                node_idx: None,
                fallback_pt: Point2::new(0.0, 0.0),
            },
            b: None,
            target_expr: "50".to_string(),
            offset_pt: Point2::new(10.0, -8.0),
            reference_only: Some(true),
        });
        let _ = state.upsert_canvas_dimension(UpsertCanvasDimReq {
            id: None,
            kind: CanvasDimKind::ObjectWidth,
            a: DimAnchor {
                entity_id: Some(id2),
                kind: DimAnchorKind::EntityCenter,
                subpath_idx: None,
                node_idx: None,
                fallback_pt: Point2::new(100.0, 0.0),
            },
            b: None,
            target_expr: "40".to_string(),
            offset_pt: Point2::new(110.0, -8.0),
            reference_only: Some(true),
        });
        assert_eq!(state.active_tab().dimensions.len(), 2);

        // Deleting entity 1 deletes its linked dimension directly from tab.dimensions
        let after_del = state.delete_entities(&[id1]);
        assert_eq!(state.active_tab().dimensions.len(), 1);
        assert_eq!(after_del.dimensions.len(), 1);
        assert_eq!(after_del.dimensions[0].a.entity_id, Some(id2));

        // Batch delete removes all remaining dimensions cleanly
        let all_ids: Vec<u64> = state.active_tab().dimensions.iter().map(|d| d.id).collect();
        let cleared = state.delete_canvas_dimensions(&all_ids);
        assert!(state.active_tab().dimensions.is_empty());
        assert!(cleared.dimensions.is_empty());
    }

    fn undo_depth(state: &AppState) -> usize {
        state.active_tab().history.undo_depth()
    }

    #[test]
    fn polygon_meta_updates_live_and_clears_on_convert_to_curves() {
        let mut state = AppState::new_demo();
        state.new_document("Fase04Poly".into(), 600.0, 400.0);
        let ws = state
            .add_polygon_star(AddPolygonStarReq {
                cx: 100.0,
                cy: 100.0,
                radius: 30.0,
                kind: PolygonKind::Polygon,
                points: 6,
                sharpness: 0,
                pen_index: 0,
                name: None,
            })
            .expect("polygon");
        let id = ws.entities[0].id;
        assert_eq!(ws.entities[0].bezier_subpaths[0].nodes.len(), 6);
        let depth0 = undo_depth(&state);

        // Live drag on "Pontas" (3 frames) + switching to complex star = 2 undo steps total.
        for (i, pts) in [7_u32, 8, 9].into_iter().enumerate() {
            state
                .update_polygon_star_params(UpdatePolygonStarReq {
                    ids: vec![id],
                    kind: None,
                    points: Some(pts),
                    sharpness: None,
                    merge_with_previous: i > 0,
                })
                .expect("live points");
        }
        assert_eq!(undo_depth(&state), depth0 + 1);
        let ws = state
            .update_polygon_star_params(UpdatePolygonStarReq {
                ids: vec![id],
                kind: Some(PolygonKind::ComplexStar),
                points: None,
                sharpness: Some(99),
                merge_with_previous: false,
            })
            .expect("complex");
        assert_eq!(undo_depth(&state), depth0 + 2);
        let ent = ws.entities.iter().find(|e| e.id == id).expect("ent");
        let meta = ent
            .source_meta
            .as_ref()
            .and_then(|m| m.as_polygon().copied())
            .expect("meta");
        assert_eq!(meta.kind, PolygonKind::ComplexStar);
        assert_eq!(meta.points, 9);
        assert_eq!(meta.sharpness, 3, "complex star sharpness clamps to UpdateMaxSharpness");
        assert_eq!(ent.name.as_deref(), Some("Estrela Complexa"));
        assert_eq!(ent.bezier_subpaths.len(), 1);
        assert_eq!(ent.bezier_subpaths[0].nodes.len(), 9);

        // Center survives every live edit.
        let doc_ent = state.active_tab().doc.entity(id).expect("doc ent");
        let center = doc_ent.polygon_meta().expect("meta").center_world();
        assert!((center.x - 100.0).abs() < 1e-9 && (center.y - 100.0).abs() < 1e-9);

        // Undo walks back one step per gesture.
        state.undo();
        let back = state
            .active_tab()
            .doc
            .entity(id)
            .and_then(|e| e.polygon_meta().copied());
        assert_eq!(back.map(|m| (m.kind, m.points)), Some((PolygonKind::Polygon, 9)));
        state.redo();

        // Ctrl+Q removes the live meta; further parametric updates are rejected.
        let ws = state.convert_to_curves(&[id]);
        let ent = ws.entities.iter().find(|e| e.id == id).expect("ent");
        assert!(ent.source_meta.is_none());
        assert!(state
            .update_polygon_star_params(UpdatePolygonStarReq {
                ids: vec![id],
                kind: None,
                points: Some(12),
                sharpness: None,
                merge_with_previous: false,
            })
            .is_err());
    }

    #[test]
    fn ellipse_arc_params_toggle_modes_swap_direction_and_ignore_non_ellipses() {
        let mut state = AppState::new_demo();
        state.new_document("Fase04Ell".into(), 600.0, 400.0);
        let ws = state
            .add_ellipse(AddEllipseReq {
                cx: 50.0,
                cy: 60.0,
                rx: 30.0,
                ry: 20.0,
                pen_index: 0,
                name: None,
            })
            .expect("ellipse");
        let id = ws.entities[0].id;
        let rect_ws = state
            .add_rectangle(AddRectReq {
                x: 200.0,
                y: 10.0,
                width: 40.0,
                height: 20.0,
                corner_radius_mm: 0.0,
                pen_index: 0,
                name: None,
            })
            .expect("rect");
        let rect_id = rect_ws.entities[1].id;
        assert!(matches!(
            rect_ws.entities[1].source_meta,
            Some(EntitySourceMeta::Rectangle(_))
        ));

        // Full -> Pie uses the stored default 0..270 range (Corel defaults).
        let ws = state
            .update_ellipse_arc_params(UpdateEllipseArcReq {
                ids: vec![id, rect_id],
                mode: Some(EllipseMode::Pie),
                start_deg: None,
                end_deg: None,
                swap_direction: false,
                merge_with_previous: false,
            })
            .expect("pie");
        let ent = ws.entities.iter().find(|e| e.id == id).expect("ent");
        let meta = ent
            .source_meta
            .as_ref()
            .and_then(|m| m.as_ellipse().copied())
            .expect("meta");
        assert_eq!(meta.mode, EllipseMode::Pie);
        assert!((meta.sweep_deg() - 270.0).abs() < 1e-9);
        assert!(ent.bezier_subpaths[0].closed);

        // Change direction keeps the complementary quarter.
        let ws = state
            .update_ellipse_arc_params(UpdateEllipseArcReq {
                ids: vec![id],
                mode: Some(EllipseMode::Arc),
                start_deg: None,
                end_deg: None,
                swap_direction: true,
                merge_with_previous: false,
            })
            .expect("arc swapped");
        let meta = ws
            .entities
            .iter()
            .find(|e| e.id == id)
            .and_then(|e| e.source_meta.as_ref())
            .and_then(|m| m.as_ellipse().copied())
            .expect("meta");
        assert_eq!(meta.mode, EllipseMode::Arc);
        assert!((meta.sweep_deg() - 90.0).abs() < 1e-9);
        // Rectangle untouched by ellipse edits.
        let rect_after = state.active_tab().doc.entity(rect_id).expect("rect");
        assert!(rect_after.rectangle_meta().is_some());

        // Only rectangles selected -> explicit error, document untouched.
        let depth = undo_depth(&state);
        assert!(state
            .update_ellipse_arc_params(UpdateEllipseArcReq {
                ids: vec![rect_id],
                mode: Some(EllipseMode::Arc),
                start_deg: None,
                end_deg: None,
                swap_direction: false,
                merge_with_previous: false,
            })
            .is_err());
        assert_eq!(undo_depth(&state), depth);
    }

    #[test]
    fn rotated_rectangle_keeps_orientation_when_corners_are_rounded_and_duplicated() {
        let mut state = AppState::new_demo();
        state.new_document("Fase04Rect".into(), 600.0, 400.0);
        let ws = state
            .add_rect_3_points(Add3PointsReq {
                p1: Point2::new(0.0, 0.0),
                p2: Point2::new(30.0, 30.0),
                p3: Point2::new(-10.0, 10.0),
                pen_index: 0,
            })
            .expect("3pt rect");
        let id = ws.entities[0].id;
        let before = state.active_tab().doc.entity(id).expect("rect").clone();
        let rect = *before.rectangle_meta().expect("rect meta");
        assert!((rect.width - 1800.0_f64.sqrt()).abs() < 1e-9);

        state
            .apply_corner_radii_4(CornerRadii4Req {
                ids: vec![id],
                radii: [3.0; 4],
            })
            .expect("rounded");
        let after = state.active_tab().doc.entity(id).expect("rect");
        let meta_after = after.rectangle_meta().expect("still rect");
        // The frame (rotation) is preserved: corners did not snap to an axis-aligned bbox.
        assert_eq!(meta_after.frame, rect.frame);
        assert_eq!(after.path.subpaths[0].nodes.len(), 8);

        // Rotating + duplicating keeps the primitive live on the copy.
        state
            .transform_selection(TransformReq {
                ids: vec![id],
                dx: 0.0,
                dy: 0.0,
                scale_x: None,
                scale_y: None,
                rotate_deg: Some(20.0),
                pivot_x: None,
                pivot_y: None,
                skew_x_deg: None,
                skew_y_deg: None,
            })
            .expect("rotated");
        let ws = state
            .duplicate_selection(DuplicateReq {
                ids: vec![id],
                dx: 50.0,
                dy: 0.0,
            })
            .expect("dup");
        let copy = ws.entities.last().expect("copy");
        assert_ne!(copy.id, id);
        assert!(matches!(copy.source_meta, Some(EntitySourceMeta::Rectangle(_))));
        assert_eq!(copy.corner_radii, Some([3.0; 4]));

        // Free node edit drops the live meta (it becomes plain curves).
        state
            .commit_node_edit(CommitNodeEditReq {
                entity_id: id,
                edit: NodeEditOp::MoveNode {
                    subpath_idx: 0,
                    node_idx: 0,
                    dx: 1.0,
                    dy: 0.0,
                },
            })
            .expect("node edit");
        let edited = state.active_tab().doc.entity(id).expect("edited");
        assert!(edited.source_meta.is_none() && edited.corner_radii.is_none());
    }

    #[test]
    fn primitive_creation_is_one_checkpoint_and_selectable_by_kind() {
        let mut state = AppState::new_demo();
        state.new_document("Fase04Kinds".into(), 600.0, 400.0);
        let d0 = undo_depth(&state);
        state
            .add_ellipse_3_points(Add3PointsReq {
                p1: Point2::new(0.0, 0.0),
                p2: Point2::new(40.0, 0.0),
                p3: Point2::new(20.0, 10.0),
                pen_index: 0,
            })
            .expect("ell 3pt");
        state
            .add_star_polygon(AddStarPolygonReq {
                cx: 100.0,
                cy: 100.0,
                outer_r: 20.0,
                inner_ratio: 0.45,
                sides: 5,
                is_star: true,
                pen_index: 0,
                name: None,
            })
            .expect("star");
        state
            .add_ellipse_mode(AddEllipseModeReq {
                cx: 200.0,
                cy: 100.0,
                rx: 10.0,
                ry: 10.0,
                start_deg: 0.0,
                end_deg: 90.0,
                mode: EllipseMode::Arc,
                pen_index: 0,
            })
            .expect("arc");
        assert_eq!(undo_depth(&state), d0 + 3);
        assert_eq!(state.entity_ids_with_primitive(PrimitiveKind::Ellipse).len(), 2);
        assert_eq!(state.entity_ids_with_primitive(PrimitiveKind::Polygon).len(), 1);
        assert!(state
            .entity_ids_with_primitive(PrimitiveKind::Rectangle)
            .is_empty());
        // Invalid parameters never create a checkpoint.
        assert!(state
            .add_polygon_star(AddPolygonStarReq {
                cx: 0.0,
                cy: 0.0,
                radius: -1.0,
                kind: PolygonKind::Star,
                points: 5,
                sharpness: 50,
                pen_index: 0,
                name: None,
            })
            .is_err());
        assert_eq!(undo_depth(&state), d0 + 3);
    }

    fn last_id(ws: &WorkspaceSnapshot) -> u64 {
        ws.entities.last().expect("entity").id
    }

    fn scale_req(id: u64, s: f64) -> TransformReq {
        TransformReq {
            ids: vec![id],
            dx: 0.0,
            dy: 0.0,
            scale_x: Some(s),
            scale_y: Some(s),
            rotate_deg: None,
            pivot_x: None,
            pivot_y: None,
            skew_x_deg: None,
            skew_y_deg: None,
        }
    }

    #[test]
    fn bspline_api_creates_edits_and_extends_with_one_undo_step_per_gesture() {
        let mut state = AppState::new_demo();
        let cvs = vec![
            BSplineCv::clamped(Point2::new(0.0, 0.0)),
            BSplineCv::floating(Point2::new(20.0, 30.0)),
            BSplineCv::floating(Point2::new(40.0, -10.0)),
            BSplineCv::clamped(Point2::new(60.0, 20.0)),
        ];
        let ws = state
            .add_bspline(AddBSplineReq {
                control_points: cvs.clone(),
                closed: false,
                pen_index: 0,
                name: None,
            })
            .expect("bspline");
        let id = last_id(&ws);
        let ent = state.active_tab().doc.entity(id).expect("ent");
        assert_eq!(ent.bspline_meta().expect("meta").control_points, cvs);
        assert_eq!(ent.path.subpaths[0].nodes[0].pos, Point2::new(0.0, 0.0));
        assert_eq!(ent.name.as_deref(), Some("B-Spline"));

        // F10 drag of one CV over 3 frames = 1 undo step.
        let d0 = undo_depth(&state);
        for (i, y) in [32.0, 36.0, 40.0].into_iter().enumerate() {
            let mut moved = cvs.clone();
            moved[1].pos.y = y;
            state
                .update_bspline(UpdateBSplineReq {
                    entity_id: id,
                    control_points: moved,
                    closed: false,
                    merge_with_previous: i > 0,
                })
                .expect("drag cv");
        }
        assert_eq!(undo_depth(&state), d0 + 1);
        let ent = state.active_tab().doc.entity(id).expect("ent");
        assert_eq!(ent.bspline_meta().expect("meta").control_points[1].pos.y, 40.0);

        // Extension from the end and from the start keep the CV order.
        state
            .extend_bspline(ExtendBSplineReq {
                entity_id: id,
                end: BSplineEnd::End,
                added: vec![
                    BSplineCv::floating(Point2::new(80.0, 0.0)),
                    BSplineCv::clamped(Point2::new(100.0, 10.0)),
                ],
                close: false,
            })
            .expect("extend end");
        state
            .extend_bspline(ExtendBSplineReq {
                entity_id: id,
                end: BSplineEnd::Start,
                added: vec![
                    BSplineCv::floating(Point2::new(-20.0, 0.0)),
                    BSplineCv::clamped(Point2::new(-40.0, 10.0)),
                ],
                close: false,
            })
            .expect("extend start");
        assert_eq!(undo_depth(&state), d0 + 3);
        let meta = state
            .active_tab()
            .doc
            .entity(id)
            .and_then(|e| e.bspline_meta())
            .cloned()
            .expect("meta");
        assert_eq!(meta.control_points.len(), 8);
        assert_eq!(meta.control_points[0].pos, Point2::new(-40.0, 10.0));
        assert_eq!(meta.control_points[1].pos, Point2::new(-20.0, 0.0));
        assert_eq!(meta.control_points[2].pos, Point2::new(0.0, 0.0));
        assert_eq!(meta.control_points[7].pos, Point2::new(100.0, 10.0));

        // Scaling keeps it a B-Spline; Ctrl+Q turns it into plain curves.
        state.transform_selection(scale_req(id, 2.0)).expect("scale");
        assert!(state.active_tab().doc.entity(id).expect("e").bspline_meta().is_some());
        state.undo();
        state.undo();
        let meta = state
            .active_tab()
            .doc
            .entity(id)
            .and_then(|e| e.bspline_meta())
            .cloned()
            .expect("meta");
        assert_eq!(meta.control_points.len(), 6);
        state.convert_to_curves(&[id]);
        assert!(state.active_tab().doc.entity(id).expect("e").bspline_meta().is_none());
        assert!(state
            .add_bspline(AddBSplineReq {
                control_points: vec![BSplineCv::clamped(Point2::new(0.0, 0.0))],
                closed: false,
                pen_index: 0,
                name: None,
            })
            .is_err());
    }

    #[test]
    fn common_shape_impact_and_spiral_are_parametric_and_live_editable() {
        let mut state = AppState::new_demo();
        let ws = state
            .add_common_shape(AddCommonShapeReq {
                x: 10.0,
                y: 10.0,
                width: 60.0,
                height: 40.0,
                kind: CommonShapeKind::Arrow,
                pen_index: 0,
                glyph: None,
            })
            .expect("arrow");
        let id = last_id(&ws);
        let d0 = undo_depth(&state);
        for (i, g) in [[0.62, 0.30], [0.66, 0.34], [0.70, 0.40]].into_iter().enumerate() {
            state
                .update_common_shape_params(UpdateCommonShapeReq {
                    ids: vec![id],
                    kind: None,
                    glyph: Some(g),
                    glyph_axis: None,
                    merge_with_previous: i > 0,
                })
                .expect("glyph drag");
        }
        assert_eq!(undo_depth(&state), d0 + 1);
        let meta = *state
            .active_tab()
            .doc
            .entity(id)
            .and_then(|e| e.common_shape_meta())
            .expect("meta");
        assert_eq!(meta.glyph, [0.70, 0.40]);
        state
            .update_common_shape_params(UpdateCommonShapeReq {
                ids: vec![id],
                kind: Some(CommonShapeKind::Cross),
                glyph: None,
                glyph_axis: None,
                merge_with_previous: false,
            })
            .expect("kind");
        let ent = state.active_tab().doc.entity(id).expect("ent");
        assert_eq!(ent.common_shape_meta().expect("m").glyph, [0.34, 0.34]);
        assert_eq!(ent.name.as_deref(), Some("Cruz"));
        state.transform_selection(scale_req(id, 1.5)).expect("scale");
        let ent = state.active_tab().doc.entity(id).expect("ent");
        let m = ent.common_shape_meta().expect("still live");
        assert!((m.rect.width - 90.0).abs() < 1e-9 && (m.rect.height - 60.0).abs() < 1e-9);

        let ws = state
            .add_impact(AddImpactReq {
                cx: 200.0,
                cy: 100.0,
                outer_r: 40.0,
                inner_r: 12.0,
                rays: 18,
                pen_index: 0,
                size_mm: Some([120.0, 60.0]),
            })
            .expect("impact");
        let iid = last_id(&ws);
        let bb = ws.entities.last().and_then(|e| e.bbox).expect("bb");
        assert!(bb.width() > bb.height() * 1.5, "elliptical impact");
        let ws = state
            .update_impact_params(UpdateImpactReq {
                ids: vec![iid],
                rays: Some(24),
                inner_pct: Some(50.0),
                merge_with_previous: false,
            })
            .expect("rays");
        let e = ws.entities.iter().find(|e| e.id == iid).expect("e");
        assert_eq!(e.bezier_subpaths.len(), 24);
        assert!(state.update_impact_params(UpdateImpactReq {
            ids: vec![id],
            rays: Some(8),
            inner_pct: None,
            merge_with_previous: false,
        })
        .is_err());

        let ws = state
            .add_spiral(AddSpiralReq {
                cx: 300.0,
                cy: 200.0,
                radius_mm: 0.0,
                turns: 4,
                logarithmic: true,
                pen_index: 0,
                expansion: Some(90.0),
                size_mm: Some([80.0, 50.0]),
            })
            .expect("spiral");
        let bb = ws.entities.last().and_then(|e| e.bbox).expect("bb");
        assert!((bb.width() - 80.0).abs() < 0.05 && (bb.height() - 50.0).abs() < 0.05);
    }

    #[test]
    fn corner_rounding_is_live_for_any_object_with_one_undo_step_per_drag() {
        let mut state = AppState::new_demo();
        let ws = state
            .add_polygon_star(AddPolygonStarReq {
                cx: 100.0,
                cy: 100.0,
                radius: 30.0,
                kind: PolygonKind::Polygon,
                points: 6,
                sharpness: 0,
                pen_index: 0,
                name: None,
            })
            .expect("hex");
        let hex = last_id(&ws);
        let d0 = undo_depth(&state);
        let mut after_two = None;
        for (i, r) in [2.0, 3.0, 4.0, 2.0].into_iter().enumerate() {
            let ws = state
                .set_corner_rounding(SetCornerRoundingReq {
                    ids: vec![hex],
                    radius_mm: Some(r),
                    style: None,
                    merge_with_previous: i > 0,
                })
                .expect("live radius");
            let e = ws.entities.iter().find(|e| e.id == hex).expect("e");
            assert_eq!(e.corner_round_mm, r);
            if i == 0 {
                after_two = Some(e.bezier_subpaths.clone());
            }
            if i == 3 {
                assert_eq!(Some(e.bezier_subpaths.clone()), after_two, "never cumulative");
            }
        }
        assert_eq!(undo_depth(&state), d0 + 1);
        let ent = state.active_tab().doc.entity(hex).expect("hex");
        assert!(ent.polygon_meta().is_some(), "polygon stays parametric");
        assert_eq!(ent.path.subpaths[0].nodes.len(), 12);
        state
            .set_corner_rounding(SetCornerRoundingReq {
                ids: vec![hex],
                radius_mm: None,
                style: Some(CornerStyle::Chamfer),
                merge_with_previous: false,
            })
            .expect("style");
        let ent = state.active_tab().doc.entity(hex).expect("hex");
        assert_eq!(ent.corner_style, CornerStyle::Chamfer);
        assert!(ent.path.subpaths[0].nodes.iter().all(|n| n.handle_out.is_none()));
        assert_eq!(undo_depth(&state), d0 + 2);

        // Free curve (after Ctrl+Q): rounding keeps a sharp base and scales with the object.
        state.convert_to_curves(&[hex]);
        state
            .apply_corner_radius(CornerRadiusReq {
                ids: vec![hex],
                radius_mm: 3.0,
            })
            .expect("radius");
        let once = state.active_tab().doc.entity(hex).expect("e").path.clone();
        state
            .apply_corner_radius(CornerRadiusReq {
                ids: vec![hex],
                radius_mm: 3.0,
            })
            .expect("radius again");
        assert_eq!(state.active_tab().doc.entity(hex).expect("e").path, once);
        let ws = state.transform_selection(scale_req(hex, 2.0)).expect("scale");
        let e = ws.entities.iter().find(|e| e.id == hex).expect("e");
        assert!((e.corner_round_mm - 6.0).abs() < 1e-9);

        // Rectangles route to their 4 parametric radii.
        let ws = state
            .add_primitive(AddPrimitiveReq {
                meta: EntitySourceMeta::Rectangle(
                    RectangleMeta::axis_aligned(0.0, 0.0, 40.0, 20.0).expect("r"),
                ),
                corner_radii: None,
                corner_style: CornerStyle::Fillet,
                pen_index: 0,
                name: None,
            })
            .expect("rect");
        let rect = last_id(&ws);
        let ws = state
            .set_corner_rounding(SetCornerRoundingReq {
                ids: vec![rect, hex],
                radius_mm: Some(5.0),
                style: None,
                merge_with_previous: false,
            })
            .expect("mixed");
        let r = ws.entities.iter().find(|e| e.id == rect).expect("r");
        assert_eq!(r.corner_radii, Some([5.0; 4]));
        assert_eq!(r.corner_round_mm, 0.0);

        // Lines have no sharp corner; F10 per-node rounding bakes the result.
        let ws = state
            .add_line(AddLineReq {
                x1: 0.0,
                y1: 0.0,
                x2: 50.0,
                y2: 0.0,
                pen_index: 0,
                name: None,
            })
            .expect("line");
        let line = last_id(&ws);
        assert!(state
            .set_corner_rounding(SetCornerRoundingReq {
                ids: vec![line],
                radius_mm: Some(2.0),
                style: None,
                merge_with_previous: false,
            })
            .is_err());
        state
            .fillet_entity_corners(FilletCornersReq {
                entity_id: hex,
                radius_mm: 1.0,
                nodes: Some(vec![(0, 0)]),
                style: Some(CornerStyle::Scallop),
            })
            .expect("bake");
        assert!(state.active_tab().doc.entity(hex).expect("e").corner_round.is_none());
    }
}

