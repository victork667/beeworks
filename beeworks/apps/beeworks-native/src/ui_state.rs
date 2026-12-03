use bw_app::Anchor9Dto;
use bw_cad::{BBox2, BezierNode, CommonShapeKind, Point2, SnapHit};
use eframe::egui::{self, Pos2, Rect, TextureHandle};
use std::collections::HashMap;
use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolKind {
    Select,
    NodeEdit,
    ZoomPan,
    Line,
    Bezier,
    Freehand,
    Rect,
    Rect3Pt,
    Ellipse,
    Ellipse3Pt,
    Polygon,
    Star,
    Spiral,
    CommonShape,
    GraphPaper,
    TableGrid,
    Impact,
    Text,
    SmartDim,
    Sketch,
}

impl ToolKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Select => "Seleção",
            Self::NodeEdit => "Forma / Nós",
            Self::ZoomPan => "Zoom / Pan",
            Self::Line => "Linha 2P",
            Self::Bezier => "Bézier",
            Self::Freehand => "Mão Livre",
            Self::Rect => "Retângulo",
            Self::Rect3Pt => "Ret. 3 Pts",
            Self::Ellipse => "Elipse",
            Self::Ellipse3Pt => "Elipse 3 Pts",
            Self::Polygon => "Polígono",
            Self::Star => "Estrela",
            Self::Spiral => "Espiral",
            Self::CommonShape => "Formas Comuns",
            Self::GraphPaper => "Papel Milim.",
            Self::TableGrid => "Tabela",
            Self::Impact => "Impacto",
            Self::Text => "Texto",
            Self::SmartDim => "Cota",
            Self::Sketch => "Sketch",
        }
    }

    pub fn short_badge(self) -> &'static str {
        match self {
            Self::Select => "SEL",
            Self::NodeEdit => "NOS",
            Self::ZoomPan => "ZOM",
            Self::Line => "LIN",
            Self::Bezier => "BEZ",
            Self::Freehand => "MAO",
            Self::Rect => "RET",
            Self::Rect3Pt => "R3P",
            Self::Ellipse => "ELI",
            Self::Ellipse3Pt => "E3P",
            Self::Polygon => "POL",
            Self::Star => "EST",
            Self::Spiral => "ESP",
            Self::CommonShape => "FRM",
            Self::GraphPaper => "GRD",
            Self::TableGrid => "TAB",
            Self::Impact => "IMP",
            Self::Text => "TXT",
            Self::SmartDim => "COT",
            Self::Sketch => "SKT",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DockTab {
    Layers,
    Cam,
    Machine,
    SketchVars,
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
pub enum ActiveModal {
    LayerEdit(u32),
    NewDoc { name: String, bed_w: f64, bed_h: f64 },
    ArrayRect { count_x: usize, count_y: usize, offset_x: f64, offset_y: f64 },
    ArrayCircular { count: usize, radius_mm: f64, total_angle_deg: f64, rotate_copies: bool },
    Export { format: String, only_selected: bool, dpi: u32 },
    MachineSetup,
    QuickNudge,
    About,
}

#[derive(Debug, Clone)]
pub struct CanvasCamera {
    pub center_mm: Point2,
    pub px_per_mm: f32,
    pub show_grid: bool,
    pub show_rulers: bool,
    pub snap_enabled: bool,
    pub needs_initial_fit: bool,
}

impl Default for CanvasCamera {
    fn default() -> Self {
        Self {
            center_mm: Point2::new(650.0, 450.0),
            px_per_mm: 0.75,
            show_grid: true,
            show_rulers: true,
            snap_enabled: true,
            needs_initial_fit: true,
        }
    }
}

impl CanvasCamera {
    pub fn fit_bed(&mut self, bed_w: f64, bed_h: f64, viewport: Rect) {
        let vw = (viewport.width() - 48.0).max(120.0) as f64;
        let vh = (viewport.height() - 48.0).max(120.0) as f64;
        let scale_x = vw / bed_w.max(10.0);
        let scale_y = vh / bed_h.max(10.0);
        self.px_per_mm = (scale_x.min(scale_y) as f32).clamp(0.08, 40.0);
        self.center_mm = Point2::new(bed_w * 0.5, bed_h * 0.5);
        self.needs_initial_fit = false;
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
    pub radius_str: String,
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
            radius_str: "4.0".to_string(),
            lock_aspect: true,
            synced_hash: u64::MAX,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ToolCreationSettings {
    pub polygon_sides: u32,
    pub star_points: u32,
    pub star_inner_ratio: f64,
    pub spiral_turns: usize,
    pub spiral_log: bool,
    pub common_shape: CommonShapeKind,
    pub grid_cols: usize,
    pub grid_rows: usize,
    pub impact_rays: usize,
    pub text_value: String,
    pub text_font: String,
    pub text_height_mm: f64,
    pub nudge_mm: f64,
    pub kerf_offset_mm: f64,
    pub new_var_name: String,
    pub new_var_val: f64,
}

impl Default for ToolCreationSettings {
    fn default() -> Self {
        Self {
            polygon_sides: 6,
            star_points: 5,
            star_inner_ratio: 0.45,
            spiral_turns: 4,
            spiral_log: false,
            common_shape: CommonShapeKind::Arrow,
            grid_cols: 4,
            grid_rows: 3,
            impact_rays: 18,
            text_value: "BEEWORKS".to_string(),
            text_font: "Arial".to_string(),
            text_height_mm: 24.0,
            nudge_mm: 1.0,
            kerf_offset_mm: 0.15,
            new_var_name: "largura".to_string(),
            new_var_val: 100.0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct MachineUiFields {
    pub port_name: String,
    pub udp_ip: String,
    pub use_udp: bool,
    pub simulate_offline: bool,
    pub confirmed_by_operator: bool,
    pub detected_ports: Vec<String>,
    pub download_name: String,
    pub jog_step_mm: f64,
    pub reg_addr_hex: String,
    pub reg_val_str: String,
}

impl Default for MachineUiFields {
    fn default() -> Self {
        Self {
            port_name: "COM5".to_string(),
            udp_ip: "192.168.1.100".to_string(),
            use_udp: false,
            simulate_offline: true,
            confirmed_by_operator: false,
            detected_ports: Vec::new(),
            download_name: "Doc001".to_string(),
            jog_step_mm: 10.0,
            reg_addr_hex: "0x0200".to_string(),
            reg_val_str: "0".to_string(),
        }
    }
}

pub struct UiState {
    pub active_tool: ToolKind,
    pub dock_tab: DockTab,
    pub show_welcome: bool,
    pub selected_ids: Vec<u64>,
    pub selected_node: Option<(u64, usize, usize)>,
    pub selected_raster_id: Option<u64>,
    pub active_pen_index: u8,
    pub camera: CanvasCamera,
    pub interaction: CanvasInteraction,
    pub pointer_world_mm: Option<Point2>,
    pub hovered_snap: Option<SnapHit>,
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
    pub cam_use_two_opt: bool,
    pub cam_lead_kind: bw_cam::LeadType,
    pub compiled_summary: Option<bw_app::CompiledSummaryDto>,
    pub sim_playing: bool,
    pub sim_progress: f32,
    pub dock_width: f32,
    pub system_fonts: Vec<String>,
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            active_tool: ToolKind::Select,
            dock_tab: DockTab::Layers,
            show_welcome: false,
            selected_ids: Vec::new(),
            selected_node: None,
            selected_raster_id: None,
            active_pen_index: 0,
            camera: CanvasCamera::default(),
            interaction: CanvasInteraction::Idle,
            pointer_world_mm: None,
            hovered_snap: None,
            prop_buf: PropertyBarBuffers::default(),
            tool_cfg: ToolCreationSettings::default(),
            machine_ui: MachineUiFields::default(),
            modal: None,
            toast: None,
            logo_texture: None,
            raster_textures: HashMap::new(),
            cam_kerf_mm: 0.0,
            cam_lead_mm: 0.0,
            cam_inside_first: true,
            cam_use_two_opt: true,
            cam_lead_kind: bw_cam::LeadType::None,
            compiled_summary: None,
            sim_playing: false,
            sim_progress: 0.0,
            dock_width: 344.0,
            system_fonts: bw_cad::list_system_fonts(),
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

    pub fn sync_prop_buffers(&mut self, bbox: Option<BBox2>) {
        let hash = match bbox {
            Some(b) => {
                let bits = b.min_x.to_bits()
                    ^ b.min_y.to_bits().rotate_left(7)
                    ^ b.width().to_bits().rotate_left(13)
                    ^ b.height().to_bits().rotate_left(19);
                bits ^ (self.selected_ids.len() as u64)
            }
            None => 0,
        };
        if self.prop_buf.synced_hash != hash {
            if let Some(b) = bbox {
                self.prop_buf.x_str = format!("{:.2}", b.min_x);
                self.prop_buf.y_str = format!("{:.2}", b.min_y);
                self.prop_buf.w_str = format!("{:.2}", b.width());
                self.prop_buf.h_str = format!("{:.2}", b.height());
            } else {
                self.prop_buf.x_str = "0.00".to_string();
                self.prop_buf.y_str = "0.00".to_string();
                self.prop_buf.w_str = "0.00".to_string();
                self.prop_buf.h_str = "0.00".to_string();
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
}
