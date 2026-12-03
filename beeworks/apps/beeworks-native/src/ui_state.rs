use bw_app::{
    Anchor9Dto, GuardedMachineActionReq, GuideLineDto, PulseCalibrationDto, RegisterDiffDto,
    RotaryCalibrationDto,
};
use bw_cad::{BBox2, BezierNode, CommonShapeKind, EllipseMode, Point2, SnapHit};
use eframe::egui::{self, Pos2, Rect, TextureHandle};
use std::collections::HashMap;
use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolKind {
    Select,
    NodeEdit,
    Zoom,
    Pan,
    Bezier,
    Freehand,
    Line,
    Rect,
    Rect3Pt,
    Ellipse,
    Ellipse3Pt,
    Polygon,
    Star,
    Spiral,
    CommonShape,
    Impact,
    GraphPaper,
    Text,
    TableGrid,
    SmartDim,
    Measure,
    Simulate,
}

impl ToolKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Select => "Seleção (V)",
            Self::NodeEdit => "Forma / Nós Bézier (F10)",
            Self::Zoom => "Zoom (Z)",
            Self::Pan => "Mão / Pan (H)",
            Self::Bezier => "Caneta Bézier (B)",
            Self::Freehand => "Mão Livre / Polilinha (F5)",
            Self::Line => "Linha 2 Pontos (L)",
            Self::Rect => "Retângulo (F6)",
            Self::Rect3Pt => "Retângulo de 3 Pontos",
            Self::Ellipse => "Elipse / Arco (F7)",
            Self::Ellipse3Pt => "Elipse de 3 Pontos",
            Self::Polygon => "Polígono (Y)",
            Self::Star => "Estrela",
            Self::Spiral => "Espiral (A)",
            Self::CommonShape => "Formas Comuns",
            Self::Impact => "Ferramenta de Impacto",
            Self::GraphPaper => "Papel Gráfico (G)",
            Self::Text => "Texto (F8)",
            Self::TableGrid => "Tabela",
            Self::SmartDim => "Cota Inteligente (D)",
            Self::Measure => "Medição / Trena (M)",
            Self::Simulate => "Simulador CAM (S)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DockTab {
    Laser,
    Objects,
    Align,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WelcomeSection {
    Start,
    Workspace,
    Templates,
    Shortcuts,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnitMode {
    Mm,
    Cm,
}

impl UnitMode {
    pub fn factor(self) -> f64 {
        match self {
            Self::Mm => 1.0,
            Self::Cm => 0.1,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Mm => "mm",
            Self::Cm => "cm",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArrayTab {
    Rect,
    Circular,
    Offset,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MachineTab {
    Status,
    Params,
    Backup,
    Calib,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportTab {
    General,
    Advanced,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastLevel {
    Info,
    Success,
    Warn,
}

#[derive(Debug, Clone)]
pub struct ToastState {
    pub message: String,
    pub level: ToastLevel,
    pub created_at: Instant,
}

#[derive(Debug, Clone)]
pub struct SnapSettingsUi {
    pub enabled: bool,
    pub nodes: bool,
    pub edges: bool,
    pub centers: bool,
    pub midpoints: bool,
    pub guides: bool,
    pub grid: bool,
    pub origin: bool,
    pub popup_open: bool,
    pub btn_rect: Option<Rect>,
}

impl Default for SnapSettingsUi {
    fn default() -> Self {
        Self {
            enabled: true,
            nodes: true,
            edges: true,
            centers: true,
            midpoints: true,
            guides: true,
            grid: true,
            origin: true,
            popup_open: false,
            btn_rect: None,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct MeasureState {
    pub p1: Option<Point2>,
    pub p2: Option<Point2>,
    pub locked: bool,
}

#[derive(Debug, Clone)]
pub enum ActiveModal {
    LayerEdit(u32),
    NewDoc {
        name: String,
        bed_w: f64,
        bed_h: f64,
    },
    Array {
        tab: ArrayTab,
        count_x: usize,
        count_y: usize,
        offset_x: f64,
        offset_y: f64,
        disloc_x: f64,
        disloc_y: f64,
        circ_count: usize,
        circ_radius: f64,
        circ_angle: f64,
        circ_rotate: bool,
        off_out: bool,
        off_step: f64,
        off_copies: usize,
        off_keep_orig: bool,
    },
    Export {
        tab: ExportTab,
        format: String,
        only_selected: bool,
        only_output_layers: bool,
        bounds_mode: String,
        ps_level: String,
        color_space: String,
        text_as_curves: bool,
        dpi: u32,
        transparent_bg: bool,
    },
    MachineSetup {
        tab: MachineTab,
    },
    SketchVariables {
        var_name: String,
        var_val: String,
        var_desc: String,
        dim_edits: HashMap<u64, String>,
    },
    QuickNudge {
        text_buf: String,
    },
    ConfirmPhysical {
        title: String,
        detail: String,
        req: GuardedMachineActionReq,
        after_download_start: bool,
    },
    Shortcuts,
    About,
}

#[derive(Debug, Clone)]
pub struct CanvasCamera {
    pub center_mm: Point2,
    pub px_per_mm: f32,
    pub show_grid: bool,
    pub show_rulers: bool,
    pub show_guides: bool,
    pub show_dimensions: bool,
    pub show_cam_overlay: bool,
    pub grid_step_mm: f64,
    pub guides: Vec<GuideLineDto>,
    pub needs_initial_fit: bool,
}

impl Default for CanvasCamera {
    fn default() -> Self {
        Self {
            center_mm: Point2::new(650.0, 450.0),
            px_per_mm: 0.72,
            show_grid: true,
            show_rulers: true,
            show_guides: true,
            show_dimensions: false,
            show_cam_overlay: false,
            grid_step_mm: 50.0,
            guides: Vec::new(),
            needs_initial_fit: true,
        }
    }
}

impl CanvasCamera {
    pub fn fit_bed(&mut self, bed_w: f64, bed_h: f64, viewport: Rect) {
        let vw = (viewport.width() - 84.0).max(120.0) as f64;
        let vh = (viewport.height() - 64.0).max(120.0) as f64;
        let scale_x = vw / bed_w.max(10.0);
        let scale_y = vh / bed_h.max(10.0);
        self.px_per_mm = ((scale_x.min(scale_y) * 0.92) as f32).clamp(0.08, 40.0);
        self.center_mm = Point2::new(bed_w * 0.5, bed_h * 0.5);
        self.needs_initial_fit = false;
    }

    pub fn zoom_to_bbox(&mut self, bbox: BBox2, viewport: Rect) {
        let w = bbox.width().max(5.0);
        let h = bbox.height().max(5.0);
        let vw = (viewport.width() - 120.0).max(100.0) as f64;
        let vh = (viewport.height() - 100.0).max(100.0) as f64;
        let scale_x = vw / w;
        let scale_y = vh / h;
        self.px_per_mm = ((scale_x.min(scale_y) * 0.85) as f32).clamp(0.08, 40.0);
        self.center_mm = bbox.center();
    }

    pub fn world_to_screen(&self, p: Point2, viewport: Rect) -> Pos2 {
        let vc = viewport.center();
        let dx = (p.x - self.center_mm.x) as f32 * self.px_per_mm;
        let dy = (p.y - self.center_mm.y) as f32 * self.px_per_mm;
        Pos2::new(vc.x + dx, vc.y + dy)
    }

    pub fn screen_to_world(&self, pos: Pos2, viewport: Rect) -> Point2 {
        let vc = viewport.center();
        let x = self.center_mm.x + ((pos.x - vc.x) / self.px_per_mm) as f64;
        let y = self.center_mm.y + ((pos.y - vc.y) / self.px_per_mm) as f64;
        Point2::new(x, y)
    }

    pub fn zoom_at(&mut self, cursor: Pos2, viewport: Rect, factor: f32) {
        let before = self.screen_to_world(cursor, viewport);
        self.px_per_mm = (self.px_per_mm * factor).clamp(0.05, 80.0);
        let after = self.screen_to_world(cursor, viewport);
        self.center_mm.x += before.x - after.x;
        self.center_mm.y += before.y - after.y;
    }
}

#[derive(Debug, Clone)]
pub enum CanvasInteraction {
    Idle,
    Panning {
        last_pos: Pos2,
    },
    ZoomBox {
        start_screen: Pos2,
        cur_screen: Pos2,
    },
    DraggingSelection {
        last_world: Point2,
    },
    ResizingHandle {
        anchor: Anchor9Dto,
        start_bbox: BBox2,
        last_world: Point2,
    },
    DraggingNode {
        entity_id: u64,
        subpath_idx: usize,
        node_idx: usize,
        last_world: Point2,
    },
    DraggingBezierHandle {
        entity_id: u64,
        subpath_idx: usize,
        node_idx: usize,
        is_out: bool,
    },
    DraggingGuide {
        axis: String,
        pos_mm: f64,
    },
    MarqueeSelect {
        start_screen: Pos2,
        cur_screen: Pos2,
    },
    DrawingShape {
        tool: ToolKind,
        start_world: Point2,
        cur_world: Point2,
    },
    DrawingFreehand {
        points: Vec<Point2>,
    },
    DrawingBezier {
        nodes: Vec<BezierNode>,
        cur_world: Point2,
    },
    Picking3Points {
        pts: Vec<Point2>,
        cur_world: Point2,
    },
}

#[derive(Debug, Clone)]
pub struct PropertyBarBuffers {
    pub x_str: String,
    pub y_str: String,
    pub w_str: String,
    pub h_str: String,
    pub angle_str: String,
    pub radii4: [f64; 4],
    pub lock_corners: bool,
    pub lock_aspect: bool,
    pub synced_hash: u64,
}

impl Default for PropertyBarBuffers {
    fn default() -> Self {
        Self {
            x_str: "0.00".to_string(),
            y_str: "0.00".to_string(),
            w_str: "0.00".to_string(),
            h_str: "0.00".to_string(),
            angle_str: "0.0".to_string(),
            radii4: [0.0; 4],
            lock_corners: true,
            lock_aspect: true,
            synced_hash: u64::MAX,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ToolCreationSettings {
    pub polygon_sides: u32,
    pub poly_is_star: bool,
    pub star_inner_ratio: f64,
    pub ellipse_mode: EllipseMode,
    pub ellipse_start_deg: f64,
    pub ellipse_end_deg: f64,
    pub spiral_turns: usize,
    pub spiral_log: bool,
    pub common_shape: CommonShapeKind,
    pub grid_cols: usize,
    pub grid_rows: usize,
    pub impact_rays: usize,
    pub impact_inner_pct: f64,
    pub text_value: String,
    pub text_font: String,
    pub text_height_mm: f64,
    pub text_tracking_pct: f64,
    pub nudge_mm: f64,
    pub dup_dx_mm: f64,
    pub dup_dy_mm: f64,
    pub kerf_offset_mm: f64,
}

impl Default for ToolCreationSettings {
    fn default() -> Self {
        Self {
            polygon_sides: 6,
            poly_is_star: false,
            star_inner_ratio: 0.45,
            ellipse_mode: EllipseMode::Full,
            ellipse_start_deg: 0.0,
            ellipse_end_deg: 270.0,
            spiral_turns: 4,
            spiral_log: false,
            common_shape: CommonShapeKind::Arrow,
            grid_cols: 4,
            grid_rows: 3,
            impact_rays: 24,
            impact_inner_pct: 30.0,
            text_value: "BEEWORKS".to_string(),
            text_font: "Arial".to_string(),
            text_height_mm: 24.0,
            text_tracking_pct: 100.0,
            nudge_mm: 1.0,
            dup_dx_mm: 10.0,
            dup_dy_mm: 10.0,
            kerf_offset_mm: 0.15,
        }
    }
}

#[derive(Debug, Clone)]
pub struct MachineUiFields {
    pub port_name: String,
    pub udp_ip: String,
    pub use_udp: bool,
    pub simulate_offline: bool,
    pub detected_ports: Vec<String>,
    pub download_name: String,
    pub jog_step_mm: f64,
    pub reg_addr_hex: String,
    pub reg_val_str: String,
    pub write_confirmed: bool,
    pub backup_label: String,
    pub diff_before_idx: usize,
    pub diff_after_idx: usize,
    pub diff_rows: Option<Vec<RegisterDiffDto>>,
    pub cal_current_um: f64,
    pub cal_expected_mm: f64,
    pub cal_measured_mm: f64,
    pub pulse_res: Option<PulseCalibrationDto>,
    pub rot_microsteps: u32,
    pub rot_driven_teeth: f64,
    pub rot_motor_teeth: f64,
    pub rot_diameter_mm: f64,
    pub rotary_res: Option<RotaryCalibrationDto>,
}

impl Default for MachineUiFields {
    fn default() -> Self {
        Self {
            port_name: "COM5".to_string(),
            udp_ip: "192.168.1.100".to_string(),
            use_udp: false,
            simulate_offline: false,
            detected_ports: Vec::new(),
            download_name: "BEEWORK".to_string(),
            jog_step_mm: 10.0,
            reg_addr_hex: "0x0026".to_string(),
            reg_val_str: "1300000".to_string(),
            write_confirmed: false,
            backup_label: String::new(),
            diff_before_idx: 0,
            diff_after_idx: 1,
            diff_rows: None,
            cal_current_um: 12.5,
            cal_expected_mm: 100.0,
            cal_measured_mm: 98.5,
            pulse_res: None,
            rot_microsteps: 6400,
            rot_driven_teeth: 48.0,
            rot_motor_teeth: 16.0,
            rot_diameter_mm: 80.0,
            rotary_res: None,
        }
    }
}

pub struct UiState {
    pub active_tool: ToolKind,
    pub dock_tab: DockTab,
    pub right_dock_collapsed: bool,
    pub show_welcome: bool,
    pub welcome_section: WelcomeSection,
    pub welcome_bed_preset: usize,
    pub welcome_search: String,
    pub unit_mode: UnitMode,
    pub anchor9: Anchor9Dto,
    pub selected_ids: Vec<u64>,
    pub selected_node: Option<(u64, usize, usize)>,
    pub selected_seg: Option<(u64, usize, usize)>,
    pub selected_raster_id: Option<u64>,
    pub active_pen_index: u8,
    pub camera: CanvasCamera,
    pub snap: SnapSettingsUi,
    pub interaction: CanvasInteraction,
    pub measure: MeasureState,
    pub pointer_world_mm: Option<Point2>,
    pub hovered_snap: Option<SnapHit>,
    pub snap_guide_x: Option<f64>,
    pub snap_guide_y: Option<f64>,
    pub last_viewport: Option<Rect>,
    pub prop_buf: PropertyBarBuffers,
    pub tool_cfg: ToolCreationSettings,
    pub machine_ui: MachineUiFields,
    pub modal: Option<ActiveModal>,
    pub toast: Option<ToastState>,
    pub logo_texture: Option<TextureHandle>,
    pub raster_textures: HashMap<u64, (u64, TextureHandle)>,
    pub cam_kerf_mm: f64,
    pub cam_lead_mm: f64,
    pub cam_inside_first: bool,
    pub cam_sort_algo: bw_cam::SortAlgorithm,
    pub cam_lead_kind: bw_cam::LeadType,
    pub cam_origin_mode: bw_cam::JobOriginMode,
    pub compiled_summary: Option<bw_app::CompiledSummaryDto>,
    pub sim_playing: bool,
    pub sim_progress: f32,
    pub sim_speed: f32,
    pub dock_width: f32,
    pub system_fonts: Vec<String>,
    pub bed_w_buf: String,
    pub bed_h_buf: String,
    pub dist_to_bed: bool,
    pub selected_layer_id: u32,
    pub renaming_entity_id: Option<u64>,
    pub rename_buf: String,
    pub zoom_selection_pending: bool,
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            active_tool: ToolKind::Select,
            dock_tab: DockTab::Laser,
            right_dock_collapsed: false,
            show_welcome: false,
            welcome_section: WelcomeSection::Start,
            welcome_bed_preset: 0,
            welcome_search: String::new(),
            unit_mode: UnitMode::Mm,
            anchor9: Anchor9Dto::TopLeft,
            selected_ids: Vec::new(),
            selected_node: None,
            selected_seg: None,
            selected_raster_id: None,
            active_pen_index: 0,
            camera: CanvasCamera::default(),
            snap: SnapSettingsUi::default(),
            interaction: CanvasInteraction::Idle,
            measure: MeasureState::default(),
            pointer_world_mm: None,
            hovered_snap: None,
            snap_guide_x: None,
            snap_guide_y: None,
            last_viewport: None,
            prop_buf: PropertyBarBuffers::default(),
            tool_cfg: ToolCreationSettings::default(),
            machine_ui: MachineUiFields::default(),
            modal: None,
            toast: None,
            logo_texture: None,
            raster_textures: HashMap::new(),
            cam_kerf_mm: 0.2,
            cam_lead_mm: 2.0,
            cam_inside_first: true,
            cam_sort_algo: bw_cam::SortAlgorithm::TwoOpt,
            cam_lead_kind: bw_cam::LeadType::Line,
            cam_origin_mode: bw_cam::JobOriginMode::TopLeftOfJob,
            compiled_summary: None,
            sim_playing: false,
            sim_progress: 0.0,
            sim_speed: 1.0,
            dock_width: 326.0,
            system_fonts: bw_cad::list_system_fonts(),
            bed_w_buf: "1300.0".to_string(),
            bed_h_buf: "900.0".to_string(),
            dist_to_bed: false,
            selected_layer_id: 1,
            renaming_entity_id: None,
            rename_buf: String::new(),
            zoom_selection_pending: false,
        }
    }
}

impl UiState {
    pub fn notify(&mut self, level: ToastLevel, msg: impl Into<String>) {
        self.toast = Some(ToastState {
            message: msg.into(),
            level,
            created_at: Instant::now(),
        });
    }

    pub fn active_toast(&mut self) -> Option<&ToastState> {
        if let Some(t) = &self.toast {
            if t.created_at.elapsed().as_secs_f32() > 5.0 {
                self.toast = None;
            }
        }
        self.toast.as_ref()
    }

    pub fn selection_bbox(&self, entities: &[bw_cad::Entity]) -> Option<BBox2> {
        let mut acc: Option<BBox2> = None;
        for e in entities {
            if self.selected_ids.contains(&e.id) {
                if let Some(bb) = e.path.bbox(0.05) {
                    acc = Some(match acc {
                        Some(cur) => cur.union(bb),
                        None => bb,
                    });
                }
            }
        }
        acc
    }

    pub fn anchor_coord(bb: BBox2, anchor: Anchor9Dto) -> Point2 {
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

    pub fn sync_prop_buffers(&mut self, doc: &bw_cad::Document) {
        let bbox = self.selection_bbox(&doc.entities);
        let factor = self.unit_mode.factor();
        let radii = if self.selected_ids.len() == 1 {
            doc.entities
                .iter()
                .find(|e| e.id == self.selected_ids[0])
                .and_then(|e| e.corner_radii)
        } else {
            None
        };
        let r_hash = radii
            .map(|r| {
                r[0].to_bits()
                    ^ r[1].to_bits().rotate_left(3)
                    ^ r[2].to_bits().rotate_left(6)
                    ^ r[3].to_bits().rotate_left(9)
            })
            .unwrap_or(1);

        let hash = match bbox {
            Some(b) => {
                let bits = b.min_x.to_bits()
                    ^ b.min_y.to_bits().rotate_left(7)
                    ^ b.width().to_bits().rotate_left(13)
                    ^ b.height().to_bits().rotate_left(19);
                bits ^ (self.selected_ids.len() as u64)
                    ^ ((self.anchor9 as u64).rotate_left(23))
                    ^ ((self.unit_mode as u64).rotate_left(27))
                    ^ r_hash
            }
            None => (self.unit_mode as u64).rotate_left(27),
        };
        if self.prop_buf.synced_hash != hash {
            if let Some(b) = bbox {
                let pt = Self::anchor_coord(b, self.anchor9);
                self.prop_buf.x_str = format!("{:.2}", pt.x * factor);
                self.prop_buf.y_str = format!("{:.2}", pt.y * factor);
                self.prop_buf.w_str = format!("{:.2}", b.width() * factor);
                self.prop_buf.h_str = format!("{:.2}", b.height() * factor);
                if let Some(cr) = radii {
                    self.prop_buf.radii4 = cr;
                    self.prop_buf.lock_corners = (cr[0] - cr[1]).abs() < 1e-3
                        && (cr[0] - cr[2]).abs() < 1e-3
                        && (cr[0] - cr[3]).abs() < 1e-3;
                } else {
                    self.prop_buf.radii4 = [0.0; 4];
                }
            } else {
                self.prop_buf.x_str = "0.00".to_string();
                self.prop_buf.y_str = "0.00".to_string();
                self.prop_buf.w_str = "0.00".to_string();
                self.prop_buf.h_str = "0.00".to_string();
                self.prop_buf.radii4 = [0.0; 4];
            }
            self.prop_buf.synced_hash = hash;
        }
    }

    pub fn ensure_logo_texture(&mut self, ctx: &egui::Context) {
        if self.logo_texture.is_some() {
            return;
        }
        let bytes = include_bytes!("../../../../id-visual/logo.jpg");
        if let Ok(img) = image::load_from_memory(bytes) {
            let rgba = img.to_rgba8();
            let size = [rgba.width() as usize, rgba.height() as usize];
            let color_img = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
            self.logo_texture = Some(ctx.load_texture(
                "beeworks_brand_logo",
                color_img,
                egui::TextureOptions::LINEAR,
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn camera_roundtrips_world_and_screen_coordinates() {
        let mut cam = CanvasCamera::default();
        let viewport = Rect::from_min_max(Pos2::new(40.0, 20.0), Pos2::new(1040.0, 720.0));
        cam.fit_bed(1300.0, 900.0, viewport);
        let world = Point2::new(650.0, 450.0);
        let screen = cam.world_to_screen(world, viewport);
        let back = cam.screen_to_world(screen, viewport);
        assert!((back.x - world.x).abs() < 1e-3);
        assert!((back.y - world.y).abs() < 1e-3);
    }

    #[test]
    fn snap_settings_defaults_all_enabled() {
        let s = SnapSettingsUi::default();
        assert!(s.enabled && s.nodes && s.edges && s.centers && s.midpoints && s.guides && s.grid && s.origin);
        assert!(!s.popup_open);
    }
}
