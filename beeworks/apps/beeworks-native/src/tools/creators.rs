//! Ferramentas de criação rápida complementares (Espiral, Formas Básicas, Papel Gráfico,
//! Tabela, Linhas de Impacto e Texto).
//!
//! Retângulo, Elipse, Polígono/Estrela e as variantes de 3 pontos vivem em
//! [`super::shapes_core`] (primitivas paramétricas da Fase 04).

use super::{apply_magnetic_snap, draw_flat_polylines, draw_live_hud, shapes_core, ToolInputCtx};
use crate::theme;
use crate::ui_state::{CanvasInteraction, ToastLevel, ToolCreationSettings, ToolKind, UiState};
use bw_app::{
    AddCommonShapeReq, AddGridReq, AddImpactReq, AddSpiralReq, AddVectorTextReq, AppState,
};
use bw_cad::{
    create_grid_lines_no_duplicates, create_spiral_in_box, CommonShapeMeta, ImpactMeta, Path2D,
    Point2,
};
use eframe::egui::{self, Rect, Stroke};

pub fn apply_creation_modifiers(
    tool: ToolKind,
    start: Point2,
    cur: Point2,
    ctrl_down: bool,
    shift_down: bool,
) -> (Point2, Point2) {
    if tool == ToolKind::Line || tool == ToolKind::SmartDim {
        let end = if ctrl_down {
            shapes_core::lock_angle_15(start, cur)
        } else {
            cur
        };
        return (start, end);
    }
    shapes_core::constrained_box(start, cur, ctrl_down, shift_down)
}

/// Ferramentas de caixa tratadas por este módulo.
pub fn is_creator_box_tool(tool: ToolKind) -> bool {
    matches!(
        tool,
        ToolKind::Spiral
            | ToolKind::CommonShape
            | ToolKind::GraphPaper
            | ToolKind::TableGrid
            | ToolKind::Impact
    )
}

pub fn start_shape_drag(ctx: &mut ToolInputCtx<'_>, snapped: Point2) {
    if is_creator_box_tool(ctx.ui_state.active_tool) {
        ctx.ui_state.interaction = CanvasInteraction::DrawingShape {
            tool: ctx.ui_state.active_tool,
            start_world: snapped,
            cur_world: snapped,
        };
    }
}

pub fn dragged(ctx: &mut ToolInputCtx<'_>, raw_world: Point2) {
    if let CanvasInteraction::DrawingShape {
        tool, start_world, ..
    } = ctx.ui_state.interaction.clone()
    {
        let snapped = apply_magnetic_snap(raw_world, ctx.app, ctx.ui_state, None);
        ctx.ui_state.interaction = CanvasInteraction::DrawingShape {
            tool,
            start_world,
            cur_world: snapped,
        };
    }
}

pub fn finish_interaction(ctx: &mut ToolInputCtx<'_>, finished: CanvasInteraction) {
    if let CanvasInteraction::DrawingShape {
        tool,
        start_world,
        cur_world,
    } = finished
    {
        let (p1, p2) = apply_creation_modifiers(
            tool,
            start_world,
            cur_world,
            ctx.ctrl_down,
            ctx.shift_down,
        );
        commit_quick_shape(ctx.app, ctx.ui_state, tool, p1, p2);
    }
}

pub fn clicked(ctx: &mut ToolInputCtx<'_>, world: Point2) {
    if ctx.ui_state.active_tool == ToolKind::Text {
        let res = ctx.app.add_vector_text(AddVectorTextReq {
            text: ctx.ui_state.tool_cfg.text_value.clone(),
            font_family: ctx.ui_state.tool_cfg.text_font.clone(),
            height_mm: ctx.ui_state.tool_cfg.text_height_mm,
            x: world.x,
            y: world.y,
            tracking_pct: ctx.ui_state.tool_cfg.text_tracking_pct,
            pen_index: ctx.ui_state.active_pen_index,
        });
        match res {
            Ok(_) => {
                if let Some(last) = ctx.app.active_tab().doc.entities.last() {
                    ctx.ui_state.selected_ids = vec![last.id];
                }
                ctx.ui_state.set_active_tool(ToolKind::Select);
            }
            Err(e) => ctx.ui_state.notify(ToastLevel::Warn, e),
        }
    }
}

fn commit_quick_shape(
    app: &mut AppState,
    ui_state: &mut UiState,
    tool: ToolKind,
    start: Point2,
    end: Point2,
) {
    let min_x = start.x.min(end.x);
    let min_y = start.y.min(end.y);
    let w = (end.x - start.x).abs();
    let h = (end.y - start.y).abs();
    if w < 0.5 && h < 0.5 {
        return;
    }

    let pen = ui_state.active_pen_index;
    let cx = min_x + w * 0.5;
    let cy = min_y + h * 0.5;
    let r = (w.max(h) * 0.5).max(1.0);
    let cfg = &ui_state.tool_cfg;

    let res = match tool {
        ToolKind::Spiral => app.add_spiral(AddSpiralReq {
            cx,
            cy,
            radius_mm: r,
            turns: cfg.spiral_turns,
            logarithmic: cfg.spiral_log,
            pen_index: pen,
            expansion: Some(cfg.spiral_expansion),
            size_mm: Some([w.max(1.0), h.max(1.0)]),
        }),
        ToolKind::CommonShape => app.add_common_shape(AddCommonShapeReq {
            x: min_x,
            y: min_y,
            width: w.max(2.0),
            height: h.max(2.0),
            kind: cfg.common_shape,
            pen_index: pen,
            glyph: None,
        }),
        ToolKind::GraphPaper => app.add_graph_paper(AddGridReq {
            x: min_x,
            y: min_y,
            width: w.max(4.0),
            height: h.max(4.0),
            cols: cfg.grid_cols.max(1),
            rows: cfg.grid_rows.max(1),
            pen_index: pen,
        }),
        ToolKind::TableGrid => app.add_table_grid(AddGridReq {
            x: min_x,
            y: min_y,
            width: w.max(4.0),
            height: h.max(4.0),
            cols: cfg.grid_cols.max(1),
            rows: cfg.grid_rows.max(1),
            pen_index: pen,
        }),
        ToolKind::Impact => app.add_impact(AddImpactReq {
            cx,
            cy,
            outer_r: r.max(2.0),
            inner_r: r.max(2.0) * (cfg.impact_inner_pct / 100.0),
            rays: cfg.impact_rays.max(4),
            pen_index: pen,
            size_mm: Some([w.max(4.0), h.max(4.0)]),
        }),
        _ => return,
    };

    match res {
        Ok(_) => {
            if let Some(last) = app.active_tab().doc.entities.last() {
                ui_state.selected_ids = vec![last.id];
            }
            ui_state.clear_dim_selection();
            ui_state.prop_buf.synced_hash = u64::MAX;
            // Como no Corel (e nas primitivas da Fase 04) a ferramenta continua ativa.
        }
        Err(e) => ui_state.notify(ToastLevel::Warn, e),
    }
}

/// Prévia idêntica ao resultado gravado (mesmos construtores paramétricos).
fn build_preview_path(
    tool: ToolKind,
    m1: Point2,
    m2: Point2,
    cfg: &ToolCreationSettings,
) -> Option<Path2D> {
    let min_x = m1.x.min(m2.x);
    let min_y = m1.y.min(m2.y);
    let w = (m2.x - m1.x).abs();
    let h = (m2.y - m1.y).abs();
    if w < 0.5 && h < 0.5 {
        return None;
    }
    let cx = min_x + w * 0.5;
    let cy = min_y + h * 0.5;
    let boxed = |mw: f64, mh: f64| {
        let (bw, bh) = (w.max(mw), h.max(mh));
        (
            Point2::new(cx - bw * 0.5, cy - bh * 0.5),
            Point2::new(cx + bw * 0.5, cy + bh * 0.5),
        )
    };

    match tool {
        ToolKind::Spiral => {
            let (a, b) = boxed(1.0, 1.0);
            create_spiral_in_box(a, b, cfg.spiral_turns, cfg.spiral_log, cfg.spiral_expansion)
                .ok()
        }
        ToolKind::CommonShape => {
            let a = Point2::new(min_x, min_y);
            let b = Point2::new(min_x + w.max(2.0), min_y + h.max(2.0));
            CommonShapeMeta::in_box(a, b, cfg.common_shape)
                .and_then(|m| m.build_path())
                .ok()
        }
        ToolKind::GraphPaper | ToolKind::TableGrid => create_grid_lines_no_duplicates(
            min_x,
            min_y,
            w.max(4.0),
            h.max(4.0),
            cfg.grid_cols.max(1),
            cfg.grid_rows.max(1),
        )
        .ok(),
        ToolKind::Impact => {
            let (a, b) = boxed(4.0, 4.0);
            let rays = u32::try_from(cfg.impact_rays).unwrap_or(bw_cad::IMPACT_RAYS_MAX);
            ImpactMeta::in_box(a, b, rays, cfg.impact_inner_pct)
                .and_then(|m| m.build_path())
                .ok()
        }
        _ => None,
    }
}

pub fn draw_interaction_overlay(
    ui: &egui::Ui,
    painter: &egui::Painter,
    viewport: Rect,
    _app: &AppState,
    ui_state: &UiState,
    f: f64,
    u: &str,
) {
    let ctrl_down = ui.input(|i| i.modifiers.ctrl);
    let shift_down = ui.input(|i| i.modifiers.shift);

    if let CanvasInteraction::DrawingShape {
        tool,
        start_world,
        cur_world,
    } = &ui_state.interaction
    {
        let pal = theme::from_ui(ui);
        let preview_col = if pal.dark { pal.gold_primary } else { pal.gold_hover };
        let (m1, m2) =
            apply_creation_modifiers(*tool, *start_world, *cur_world, ctrl_down, shift_down);
        let p1 = ui_state.camera.world_to_screen(m1, viewport);
        let p2 = ui_state.camera.world_to_screen(m2, viewport);
        let r = Rect::from_two_pos(p1, p2);
        if let Some(preview_path) = build_preview_path(*tool, m1, m2, &ui_state.tool_cfg)
        {
            painter.rect_stroke(
                r,
                0.0,
                Stroke::new(0.8, pal.state_preview.gamma_multiply(0.35)),
                egui::StrokeKind::Outside,
            );
            let flat = preview_path.flatten(0.35);
            draw_flat_polylines(
                painter,
                viewport,
                &ui_state.camera,
                &flat,
                None,
                Stroke::new(1.6, preview_col),
            );
        } else {
            painter.rect_stroke(
                r,
                0.0,
                Stroke::new(1.4, preview_col),
                egui::StrokeKind::Outside,
            );
        }
        draw_live_hud(
            ui,
            painter,
            &format!(
                "L:{:.1} × A:{:.1} {u}",
                (m2.x - m1.x).abs() * f,
                (m2.y - m1.y).abs() * f
            ),
        );
    }
}
