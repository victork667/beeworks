//! Ferramentas de navegação e inspeção (`Zoom`, `Pan`, `Measure` e `Simulate`).
//! Inclui `SaveExitAndReturnState` (`F2` zoom 1x), `F3` zoom out, `F4` enquadrar objetos
//! e menu contextual de zoom.

use super::{ToolInputCtx, ZOOM_DRAG_DISTANCE_PX};
use crate::theme;
use crate::ui_state::{CanvasInteraction, ToolReturnTrigger, UiState};
use bw_app::AppState;
use bw_cad::{BBox2, Point2};
use eframe::egui::{self, Pos2, Rect, Stroke};

pub fn start_pan_drag(ctx: &mut ToolInputCtx<'_>, pos: Pos2) {
    ctx.ui_state.interaction = CanvasInteraction::Panning { last_pos: pos };
}

pub fn drag_pan(ctx: &mut ToolInputCtx<'_>, pos: Pos2) {
    if let CanvasInteraction::Panning { last_pos } = ctx.ui_state.interaction {
        let delta = pos - last_pos;
        ctx.ui_state.camera.center_mm.x -= (delta.x / ctx.ui_state.camera.px_per_mm) as f64;
        ctx.ui_state.camera.center_mm.y -= (delta.y / ctx.ui_state.camera.px_per_mm) as f64;
        ctx.ui_state.interaction = CanvasInteraction::Panning { last_pos: pos };
    }
}

pub fn start_zoom_drag(ctx: &mut ToolInputCtx<'_>, pos: Pos2) {
    ctx.ui_state.interaction = CanvasInteraction::ZoomBox {
        start_screen: pos,
        cur_screen: pos,
    };
}

pub fn drag_zoom_box(ctx: &mut ToolInputCtx<'_>, pos: Pos2) {
    if let CanvasInteraction::ZoomBox { start_screen, .. } = ctx.ui_state.interaction {
        ctx.ui_state.interaction = CanvasInteraction::ZoomBox {
            start_screen,
            cur_screen: pos,
        };
    }
}

pub fn finish_zoom_box(ctx: &mut ToolInputCtx<'_>, start_screen: Pos2, cur_screen: Pos2) {
    if start_screen.distance(cur_screen) < ZOOM_DRAG_DISTANCE_PX {
        let factor = if ctx.shift_down { 1.0 / 1.35 } else { 1.35 };
        ctx.ui_state
            .camera
            .zoom_at(cur_screen, ctx.viewport, factor);
        let _ = ctx.ui_state.pop_tool_return(ToolReturnTrigger::OneShotZoom);
        return;
    }

    let w1 = ctx
        .ui_state
        .camera
        .screen_to_world(start_screen, ctx.viewport);
    let w2 = ctx.ui_state.camera.screen_to_world(cur_screen, ctx.viewport);
    let bb = BBox2 {
        min_x: w1.x.min(w2.x),
        min_y: w1.y.min(w2.y),
        max_x: w1.x.max(w2.x),
        max_y: w1.y.max(w2.y),
    };
    if bb.width() > 2.0 && bb.height() > 2.0 {
        ctx.ui_state.camera.zoom_to_bbox(bb, ctx.viewport);
    } else {
        let factor = if ctx.shift_down { 1.0 / 1.35 } else { 1.35 };
        ctx.ui_state
            .camera
            .zoom_at(cur_screen, ctx.viewport, factor);
    }
    let _ = ctx.ui_state.pop_tool_return(ToolReturnTrigger::OneShotZoom);
}

pub fn zoom_click(ctx: &mut ToolInputCtx<'_>, pos: Pos2) {
    let factor = if ctx.shift_down { 1.0 / 1.35 } else { 1.35 };
    ctx.ui_state.camera.zoom_at(pos, ctx.viewport, factor);
    let _ = ctx.ui_state.pop_tool_return(ToolReturnTrigger::OneShotZoom);
}

pub fn measure_click(ctx: &mut ToolInputCtx<'_>, snapped: Point2) {
    if ctx.ui_state.measure.p1.is_none() || ctx.ui_state.measure.locked {
        ctx.ui_state.measure.p1 = Some(snapped);
        ctx.ui_state.measure.p2 = Some(snapped);
        ctx.ui_state.measure.locked = false;
    } else {
        ctx.ui_state.measure.p2 = Some(snapped);
        ctx.ui_state.measure.locked = true;
    }
}

pub fn draw_zoom_overlay(painter: &egui::Painter, ui_state: &UiState) {
    let pal = theme::palette(ui_state.dark_theme);
    if let CanvasInteraction::ZoomBox {
        start_screen,
        cur_screen,
    } = ui_state.interaction
    {
        let r = Rect::from_two_pos(start_screen, cur_screen);
        painter.rect_filled(r, 0.0, pal.gold_primary.gamma_multiply(0.10));
        painter.rect_stroke(
            r,
            0.0,
            Stroke::new(1.2, pal.gold_primary),
            egui::StrokeKind::Outside,
        );
    }
}

pub fn zoom_context_menu(response: &egui::Response, _app: &mut AppState, ui_state: &mut UiState) {
    response.context_menu(|ui| {
        if ui.button("Zoom + (Aproximar)").clicked() {
            ui_state.camera.px_per_mm = (ui_state.camera.px_per_mm * 1.4).min(80.0);
            ui.close();
        }
        if ui.button("Zoom − (Afastar · F3)").clicked() {
            ui_state.camera.px_per_mm = (ui_state.camera.px_per_mm / 1.4).max(0.05);
            ui.close();
        }
        ui.separator();
        if ui.button("100% Real  (Ctrl+1)").clicked() {
            ui_state.camera.px_per_mm = 1.0;
            ui_state.camera.needs_initial_fit = false;
            ui.close();
        }
        if ui.button("Todos os Objetos  (F4)").clicked() {
            ui_state.zoom_objects_pending = true;
            ui.close();
        }
        if ui.button("Mesa Completa  (Shift+F4 / Ctrl+0)").clicked() {
            ui_state.camera.needs_initial_fit = true;
            ui.close();
        }
        if ui
            .add_enabled(!ui_state.selected_ids.is_empty(), egui::Button::new("Seleção  (Shift+F2)"))
            .clicked()
        {
            ui_state.zoom_selection_pending = true;
            ui.close();
        }
    });
}
