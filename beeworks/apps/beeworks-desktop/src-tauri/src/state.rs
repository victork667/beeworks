use base64::{engine::general_purpose::STANDARD as BASE64_STANDARD, Engine as _};
use bw_cad::{
    align_entities, boolean_paths, offset_path, transform_entities, AlignOp, BBox2, BooleanOpKind,
    CommandHistory, Document, Layer, Path2D, Point2, Transform2D, BEEWORKS_DEFAULT_PALETTE,
    swatch_for_pen,
};
use bw_cam::{
    auto_fix_minimal_entities, build_cam_plan, compile_to_phsoft, CamPlan, CheckConfig, LeadType,
    OptimizeConfig, SortAlgorithm,
};
use bw_comm::{
    discover_ftdi_ports, list_all_serial_ports, FtdiSerialTransport, LaserSession, SerialConfig,
    UdpConfig, UdpNetworkTransport, DEFAULT_DEVICE_UDP_PORT, DEFAULT_LOCAL_UDP_PORT,
};
use bw_import::{import_bytes, import_file, DxfUnitMode, FileFormat, ImportOptions};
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
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceSnapshot {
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

pub struct AppState {
    pub doc: Document,
    pub history: CommandHistory,
    pub cam_plan: Option<CamPlan>,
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

impl AppState {
    /// Initializes BeeWorks desktop state with a clean sample nested layout (`1300x900 mm`).
    pub fn new_demo() -> Self {
        let mut doc = Document::new("Projeto BeeWorks 01", 1300.0, 900.0);
        let cut_layer = doc.ensure_layer_for_pen(0);
        let engrave_layer = doc.ensure_layer_for_pen(1);

        if let Ok(outer) = Path2D::rectangle(500.0, 350.0, 300.0, 200.0, 8.0) {
            doc.add_entity(cut_layer, outer, Some("Placa Externa".to_string()));
        }
        if let Ok(hole) = Path2D::ellipse(565.0, 450.0, 26.0, 26.0) {
            doc.add_entity(cut_layer, hole, Some("Furo Fixação".to_string()));
        }
        if let Ok(badge) = Path2D::rectangle(620.0, 405.0, 140.0, 90.0, 4.0) {
            doc.add_entity(engrave_layer, badge, Some("Selo Gravação".to_string()));
        }

        let mut state = Self {
            doc,
            history: CommandHistory::default(),
            cam_plan: None,
            check_cfg: CheckConfig::default(),
            opt_cfg: OptimizeConfig {
                lead_kind: LeadType::Line,
                lead_in_mm: 2.0,
                lead_out_mm: 1.5,
                ..Default::default()
            },
            hourly_rate: 120.0,
            material_cost_m2: 45.0,
        };
        state.recompute_cam_if_present();
        state
    }

    fn recompute_cam_if_present(&mut self) {
        if self.cam_plan.is_some() {
            self.cam_plan = Some(build_cam_plan(
                &self.doc,
                &self.check_cfg,
                &self.opt_cfg,
                self.hourly_rate,
                self.material_cost_m2,
            ));
        }
    }

    pub fn snapshot(&self) -> WorkspaceSnapshot {
        let entities = self
            .doc
            .entities
            .iter()
            .map(|e| {
                let color_hex = self
                    .doc
                    .layers
                    .iter()
                    .find(|l| l.id == e.layer_id)
                    .map(|l| l.color_hex.clone())
                    .unwrap_or_else(|| swatch_for_pen(0).hex.to_string());
                let flat = e.path.flatten(0.1);
                let bbox = e.path.bbox(0.1);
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

        let layer_errors = self
            .doc
            .validate_layers()
            .into_iter()
            .map(|(layer_id, err)| format!("Camada {layer_id}: {err}"))
            .collect();

        WorkspaceSnapshot {
            doc_name: self.doc.name.clone(),
            bed_width_mm: self.doc.bed_width_mm,
            bed_height_mm: self.doc.bed_height_mm,
            layers: self.doc.layers.clone(),
            entities,
            palette,
            can_undo: self.history.can_undo(),
            can_redo: self.history.can_redo(),
            layer_errors,
            cam_plan: self.cam_plan.clone(),
        }
    }

    pub fn new_document(&mut self, name: String, bed_w: f64, bed_h: f64) -> WorkspaceSnapshot {
        self.history.checkpoint(&self.doc);
        self.doc = Document::new(name, bed_w, bed_h);
        self.cam_plan = None;
        self.snapshot()
    }

    pub fn add_rectangle(&mut self, req: AddRectReq) -> Result<WorkspaceSnapshot, String> {
        let path = Path2D::rectangle(req.x, req.y, req.width, req.height, req.corner_radius_mm)
            .map_err(|e| e.to_string())?;
        self.history.checkpoint(&self.doc);
        let layer_id = self.doc.ensure_layer_for_pen(req.pen_index);
        self.doc.add_entity(layer_id, path, req.name);
        self.recompute_cam_if_present();
        Ok(self.snapshot())
    }

    pub fn add_ellipse(&mut self, req: AddEllipseReq) -> Result<WorkspaceSnapshot, String> {
        let path = Path2D::ellipse(req.cx, req.cy, req.rx, req.ry).map_err(|e| e.to_string())?;
        self.history.checkpoint(&self.doc);
        let layer_id = self.doc.ensure_layer_for_pen(req.pen_index);
        self.doc.add_entity(layer_id, path, req.name);
        self.recompute_cam_if_present();
        Ok(self.snapshot())
    }

    pub fn add_polygon(&mut self, req: AddPolygonReq) -> Result<WorkspaceSnapshot, String> {
        let path = Path2D::regular_polygon(req.cx, req.cy, req.radius, req.sides)
            .map_err(|e| e.to_string())?;
        self.history.checkpoint(&self.doc);
        let layer_id = self.doc.ensure_layer_for_pen(req.pen_index);
        self.doc.add_entity(layer_id, path, req.name);
        self.recompute_cam_if_present();
        Ok(self.snapshot())
    }

    pub fn add_line(&mut self, req: AddLineReq) -> Result<WorkspaceSnapshot, String> {
        let path = Path2D::line(Point2::new(req.x1, req.y1), Point2::new(req.x2, req.y2));
        self.history.checkpoint(&self.doc);
        let layer_id = self.doc.ensure_layer_for_pen(req.pen_index);
        self.doc.add_entity(layer_id, path, req.name);
        self.recompute_cam_if_present();
        Ok(self.snapshot())
    }

    pub fn delete_entities(&mut self, ids: &[u64]) -> WorkspaceSnapshot {
        if ids.is_empty() {
            return self.snapshot();
        }
        self.history.checkpoint(&self.doc);
        for &id in ids {
            self.doc.remove_entity(id);
        }
        self.recompute_cam_if_present();
        self.snapshot()
    }

    pub fn transform_selection(&mut self, req: TransformReq) -> Result<WorkspaceSnapshot, String> {
        if req.ids.is_empty() {
            return Err("Nenhuma entidade selecionada".to_string());
        }
        let pivot = self
            .doc
            .selection_bbox(&req.ids)
            .map(|b| b.center())
            .unwrap_or_default();

        let mut xform = Transform2D::identity();
        if let (Some(sx), Some(sy)) = (req.scale_x, req.scale_y) {
            xform = xform.then(Transform2D::scale_around(sx, sy, pivot));
        }
        if let Some(deg) = req.rotate_deg {
            if deg.abs() > 1e-6 {
                xform = xform.then(Transform2D::rotate_deg_around(deg, pivot));
            }
        }
        if req.dx.abs() > 1e-9 || req.dy.abs() > 1e-9 {
            xform = xform.then(Transform2D::translate(req.dx, req.dy));
        }

        self.history.checkpoint(&self.doc);
        transform_entities(&mut self.doc, &req.ids, &xform).map_err(|e| e.to_string())?;
        self.recompute_cam_if_present();
        Ok(self.snapshot())
    }

    pub fn align_selection(&mut self, req: AlignReq) -> Result<WorkspaceSnapshot, String> {
        if req.ids.is_empty() {
            return Err("Nenhuma entidade selecionada".to_string());
        }
        self.history.checkpoint(&self.doc);
        align_entities(&mut self.doc, &req.ids, req.op.into()).map_err(|e| e.to_string())?;
        self.recompute_cam_if_present();
        Ok(self.snapshot())
    }

    pub fn boolean_selection(&mut self, req: BooleanReq) -> Result<WorkspaceSnapshot, String> {
        let target = self
            .doc
            .entity(req.target_id)
            .ok_or_else(|| "Entidade alvo não encontrada".to_string())?
            .clone();
        let tool = self
            .doc
            .entity(req.tool_id)
            .ok_or_else(|| "Entidade ferramenta não encontrada".to_string())?
            .clone();

        let result_path = boolean_paths(&target.path, &tool.path, req.op.into(), 0.05)
            .map_err(|e| e.to_string())?;

        self.history.checkpoint(&self.doc);
        self.doc.remove_entity(req.target_id);
        self.doc.remove_entity(req.tool_id);
        self.doc
            .add_entity(target.layer_id, result_path, target.name);
        self.recompute_cam_if_present();
        Ok(self.snapshot())
    }

    pub fn offset_selection(&mut self, req: OffsetReq) -> Result<WorkspaceSnapshot, String> {
        if req.ids.is_empty() {
            return Err("Nenhuma entidade selecionada".to_string());
        }
        let mut updates: Vec<(u64, Path2D)> = Vec::with_capacity(req.ids.len());
        for &id in &req.ids {
            let ent = self
                .doc
                .entity(id)
                .ok_or_else(|| format!("Entidade {id} não encontrada"))?;
            let new_path = offset_path(&ent.path, req.delta_mm, 0.05).map_err(|e| e.to_string())?;
            updates.push((id, new_path));
        }

        self.history.checkpoint(&self.doc);
        for (id, new_path) in updates {
            if let Some(ent) = self.doc.entity_mut(id) {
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
        self.history.checkpoint(&self.doc);
        let layer_id = self.doc.ensure_layer_for_pen(req.pen_index);
        for &id in &req.ids {
            if let Some(ent) = self.doc.entity_mut(id) {
                ent.layer_id = layer_id;
            }
        }
        self.recompute_cam_if_present();
        self.snapshot()
    }

    pub fn update_layer_params(&mut self, req: UpdateLayerReq) -> Result<WorkspaceSnapshot, String> {
        let has_open = self
            .doc
            .entities
            .iter()
            .filter(|e| e.layer_id == req.layer_id && e.visible)
            .any(|e| !e.path.is_all_closed());

        if req.params.is_output {
            req.params.validate(has_open).map_err(|e| e.to_string())?;
        } else {
            req.params.validate(false).map_err(|e| e.to_string())?;
        }

        if !self.doc.layers.iter().any(|l| l.id == req.layer_id) {
            return Err(format!("Camada {} não encontrada", req.layer_id));
        }

        self.history.checkpoint(&self.doc);
        if let Some(l) = self.doc.layers.iter_mut().find(|l| l.id == req.layer_id) {
            l.params = req.params;
        }
        self.recompute_cam_if_present();
        Ok(self.snapshot())
    }

    pub fn undo(&mut self) -> WorkspaceSnapshot {
        if self.history.undo(&mut self.doc) {
            self.recompute_cam_if_present();
        }
        self.snapshot()
    }

    pub fn redo(&mut self) -> WorkspaceSnapshot {
        if self.history.redo(&mut self.doc) {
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
        self.history.checkpoint(&self.doc);
        self.doc = imported.document;
        self.cam_plan = None;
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
        self.history.checkpoint(&self.doc);
        self.doc = imported.document;
        self.cam_plan = None;
        Ok(self.snapshot())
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
        self.cam_plan = Some(build_cam_plan(
            &self.doc,
            &self.check_cfg,
            &self.opt_cfg,
            self.hourly_rate,
            self.material_cost_m2,
        ));
        self.snapshot()
    }

    pub fn auto_fix_geometry(&mut self) -> Result<(usize, WorkspaceSnapshot), String> {
        self.history.checkpoint(&self.doc);
        let removed = auto_fix_minimal_entities(&mut self.doc, &self.check_cfg);
        self.cam_plan = Some(build_cam_plan(
            &self.doc,
            &self.check_cfg,
            &self.opt_cfg,
            self.hourly_rate,
            self.material_cost_m2,
        ));
        Ok((removed, self.snapshot()))
    }

    pub fn compile_current_job(&mut self) -> Result<CompiledSummaryDto, String> {
        let plan = if let Some(existing) = &self.cam_plan {
            existing.clone()
        } else {
            let built = build_cam_plan(
                &self.doc,
                &self.check_cfg,
                &self.opt_cfg,
                self.hourly_rate,
                self.material_cost_m2,
            );
            self.cam_plan = Some(built.clone());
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
            &self.doc.layers,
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
        let new_um =
            calc_pulse_unit_um(req.current_um, req.expected_mm, req.measured_mm).map_err(|e| e.to_string())?;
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
}
