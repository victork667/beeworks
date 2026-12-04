//! Alça de **glifo** (Fase 05): losango amarelo com borda ciano (ZERO VERMELHO) que ajusta
//! as proporções de uma Forma Comum paramétrica (haste/cabeça da seta, braços da cruz,
//! furo da porca...) ou o **miolo** do Impacto. Visível na `F10`, nas ferramentas
//! Formas Comuns/Impacto e no `Pick` quando não colide com as alças de escala.
//! O arrasto recalcula ao vivo e gera um único passo de Undo.

use super::{apply_magnetic_snap, draw_live_hud, shapes_core, ToolInputCtx};
use crate::theme;
use crate::ui_state::{CanvasInteraction, SelectionTransformMode, ToastLevel, ToolKind, UiState};
use bw_app::{AppState, UpdateCommonShapeReq, UpdateImpactReq};
use bw_cad::Point2;
use eframe::egui::{self, CursorIcon, Pos2, Rect, Stroke};

/// Raio (px) de captura da alça de glifo.
pub const GLYPH_HIT_PX: f32 = 9.0;

/// Alças de glifo visíveis na ferramenta ativa (`entity_id`, posição de tela).
pub fn visible_glyphs(app: &AppState, ui_state: &UiState, viewport: Rect) -> Vec<(u64, Pos2)> {
    let tool = ui_state.active_tool;
    let tool_ok = matches!(
        tool,
        ToolKind::NodeEdit | ToolKind::CommonShape | ToolKind::Impact
    ) || (tool == ToolKind::Select
        && ui_state.transform_mode == SelectionTransformMode::Scale);
    if !tool_ok || ui_state.selected_ids.len() != 1 {
        return Vec::new();
    }
    let Some(ent) = app
        .active_tab()
        .doc
        .entity(ui_state.selected_ids[0])
        .filter(|e| e.visible && !e.locked)
    else {
        return Vec::new();
    };
    let world = if let Some(m) = ent.common_shape_meta() {
        m.glyph_world()
    } else {
        ent.impact_meta().map(|m| m.glyph_world())
    };
    let Some(world) = world else {
        return Vec::new();
    };
    let s = ui_state.camera.world_to_screen(world, viewport);
    if tool == ToolKind::Select {
        let blockers = shapes_core::pick_handle_screen_positions(app, ui_state, viewport);
        if blockers
            .iter()
            .any(|b| b.distance(s) < shapes_core::PICK_HANDLE_CLEARANCE_PX)
        {
            return Vec::new();
        }
    }
    vec![(ent.id, s)]
}

fn hit(app: &AppState, ui_state: &UiState, viewport: Rect, pos: Pos2) -> Option<u64> {
    visible_glyphs(app, ui_state, viewport)
        .into_iter()
        .find(|(_, s)| s.distance(pos) <= GLYPH_HIT_PX)
        .map(|(id, _)| id)
}

/// Inicia o arrasto da alça de glifo. Retorna `true` quando capturou o evento.
pub fn start_drag(ctx: &mut ToolInputCtx<'_>, pos: Pos2) -> bool {
    if ctx.secondary_down {
        return false;
    }
    let Some(entity_id) = hit(ctx.app, ctx.ui_state, ctx.viewport, pos) else {
        return false;
    };
    ctx.ui_state.interaction = CanvasInteraction::DraggingGlyph {
        entity_id,
        started: false,
    };
    true
}

/// Arrasto: converte o cursor em parâmetros do glifo e atualiza ao vivo (Undo agrupado).
pub fn dragged(ctx: &mut ToolInputCtx<'_>, raw_world: Point2) {
    let CanvasInteraction::DraggingGlyph { entity_id, started } = ctx.ui_state.interaction else {
        return;
    };
    let world = apply_magnetic_snap(raw_world, ctx.app, ctx.ui_state, None);
    let Some(ent) = ctx.app.active_tab().doc.entity(entity_id) else {
        return;
    };
    let res = if let Some(meta) = ent.common_shape_meta() {
        let Some(glyph) = meta.glyph_from_world(world) else {
            return;
        };
        ctx.app.update_common_shape_params(UpdateCommonShapeReq {
            ids: vec![entity_id],
            kind: None,
            glyph: Some(glyph),
            glyph_axis: None,
            merge_with_previous: started,
        })
    } else if let Some(meta) = ent.impact_meta() {
        let Some(pct) = meta.inner_pct_from_world(world) else {
            return;
        };
        ctx.app.update_impact_params(UpdateImpactReq {
            ids: vec![entity_id],
            rays: None,
            inner_pct: Some(pct),
            merge_with_previous: started,
        })
    } else {
        return;
    };
    match res {
        Ok(_) => {
            ctx.ui_state.interaction = CanvasInteraction::DraggingGlyph {
                entity_id,
                started: true,
            };
            ctx.ui_state.prop_buf.synced_hash = u64::MAX;
        }
        Err(e) => ctx.ui_state.notify(ToastLevel::Warn, e),
    }
}

/// Cursor sobre a alça de glifo.
pub fn hover_cursor(
    app: &AppState,
    ui_state: &UiState,
    viewport: Rect,
    pos: Pos2,
) -> Option<CursorIcon> {
    hit(app, ui_state, viewport, pos).map(|_| CursorIcon::Grab)
}

fn draw_marker(painter: &egui::Painter, s: Pos2, pal: &theme::BeePalette, active: bool) {
    let r = if active { 6.5 } else { 5.5 };
    let pts = vec![
        Pos2::new(s.x, s.y - r),
        Pos2::new(s.x + r, s.y),
        Pos2::new(s.x, s.y + r),
        Pos2::new(s.x - r, s.y),
    ];
    painter.add(egui::Shape::convex_polygon(
        pts,
        pal.gold_primary,
        Stroke::new(1.4, pal.state_preview),
    ));
}

/// Desenha as alças de glifo visíveis.
pub fn draw_glyph_handles(
    painter: &egui::Painter,
    viewport: Rect,
    app: &AppState,
    ui_state: &UiState,
) {
    let pal = theme::palette(ui_state.dark_theme);
    let active = match ui_state.interaction {
        CanvasInteraction::DraggingGlyph { entity_id, .. } => Some(entity_id),
        _ => None,
    };
    if let Some(id) = active {
        // Durante o arrasto a alça segue a geometria regenerada.
        if let Some(ent) = app.active_tab().doc.entity(id) {
            let w = ent
                .common_shape_meta()
                .and_then(|m| m.glyph_world())
                .or_else(|| ent.impact_meta().map(|m| m.glyph_world()));
            if let Some(w) = w {
                draw_marker(
                    painter,
                    ui_state.camera.world_to_screen(w, viewport),
                    &pal,
                    true,
                );
            }
        }
        return;
    }
    for (_, s) in visible_glyphs(app, ui_state, viewport) {
        draw_marker(painter, s, &pal, false);
    }
}

/// HUD durante o arrasto (glifo normalizado ou miolo em %).
pub fn draw_drag_hud(ui: &egui::Ui, painter: &egui::Painter, app: &AppState, ui_state: &UiState) {
    let CanvasInteraction::DraggingGlyph { entity_id, .. } = ui_state.interaction else {
        return;
    };
    let Some(ent) = app.active_tab().doc.entity(entity_id) else {
        return;
    };
    let text = if let Some(m) = ent.common_shape_meta() {
        format!(
            "{} · glifo {:.0}% × {:.0}%",
            m.kind.label(),
            m.glyph[0] * 100.0,
            m.glyph[1] * 100.0
        )
    } else if let Some(m) = ent.impact_meta() {
        format!("Impacto · miolo {:.0}% · {} raios", m.inner_pct, m.rays)
    } else {
        return;
    };
    draw_live_hud(ui, painter, &text);
}
