//! "Bolinha" de **arredondamento de cantos vivos** na `F10`, para qualquer objeto
//! (polígono, estrela, curva, forma comum, texto convertido...), igual à alça do retângulo.
//!
//! Cada canto vivo ganha uma alça dourada sobre a bissetriz. Para o Filete ela acompanha o
//! centro do arco (como a alça do retângulo); para Concha/Chanfro, o ponto cuja projeção em
//! cada lado é o início do corte. Um afastamento fixo de tela a mantém fora do nó do vértice.
//! Arrastar ajusta **ao vivo** todos os cantos do objeto, deslocando-os pelo mesmo valor e
//! preservando as diferenças (modo delta do Corel); com **`Ctrl`** só o canto agarrado muda
//! (raio individual), exatamente como nos retângulos. A bolinha segue o cursor 1:1 até o
//! limite dos lados, com um único passo de Undo por gesto. `Esc` desfaz o gesto inteiro.
//!
//! Retângulos com raios próprios continuam com as 4 alças independentes de `node_edit`.

use super::{draw_live_hud, shapes_core, ToolInputCtx};
use crate::theme;
use crate::ui_state::{CanvasInteraction, ToastLevel, ToolKind, UiState};
use bw_app::{AppState, SetCornerRoundingDetailReq};
use bw_cad::{CornerOverride, CornerStyle, Entity, Point2, SharpCorner};
use eframe::egui::{self, CursorIcon, Pos2, Rect, Stroke};

/// Raio (px) de captura da bolinha.
pub const ROUND_HIT_PX: f32 = 9.0;
/// Afastamento (px) da bolinha além do ponto geométrico (com raio 0 não cobre o nó).
pub const ROUND_MIN_OFFSET_PX: f32 = 18.0;
/// Cantos quase rasos (ângulo interno acima disso) não recebem bolinha (evita alças distantes).
pub const ROUND_MAX_INTERIOR_DEG: f64 = 170.0;
/// Acima desta quantidade de cantos a bolinha é omitida (use o campo "Cantos" da barra).
pub const ROUND_MAX_HANDLES: usize = 128;

/// Objeto selecionado na `F10` que aceita a bolinha (não-retângulo com cantos vivos).
fn target<'a>(app: &'a AppState, ui_state: &UiState) -> Option<&'a Entity> {
    if ui_state.active_tool != ToolKind::NodeEdit || ui_state.selected_ids.len() != 1 {
        return None;
    }
    let ent = app
        .active_tab()
        .doc
        .entity(ui_state.selected_ids[0])
        .filter(|e| e.visible && !e.locked)?;
    // Retângulo com raios: já tem as 4 alças independentes (`node_edit`).
    if ent.corner_radii.is_some() && shapes_core::rectangle_frame_of(ent).is_some() {
        return None;
    }
    Some(ent)
}

/// Cantos vivos com bolinha do objeto (geometria-base, sem o arredondamento aplicado).
pub fn handle_corners(ent: &Entity) -> Vec<SharpCorner> {
    let max_half = (ROUND_MAX_INTERIOR_DEG * 0.5).to_radians();
    let corners: Vec<SharpCorner> = bw_cad::sharp_corners(&ent.unrounded_path())
        .into_iter()
        .filter(|c| c.half_angle <= max_half)
        .collect();
    if corners.len() > ROUND_MAX_HANDLES {
        return Vec::new();
    }
    corners
}

/// Afastamento da bolinha em mm no zoom atual.
pub fn min_offset_mm(ui_state: &UiState) -> f64 {
    f64::from(ROUND_MIN_OFFSET_PX / ui_state.camera.px_per_mm.max(1e-3))
}

/// Posição de tela de cada bolinha visível (`entity_id`, canto, tela).
pub fn visible_handles(
    app: &AppState,
    ui_state: &UiState,
    viewport: Rect,
) -> Vec<(u64, SharpCorner, Pos2)> {
    let Some(ent) = target(app, ui_state) else {
        return Vec::new();
    };
    let style = ent.corner_style;
    let min_off = min_offset_mm(ui_state);
    handle_corners(ent)
        .into_iter()
        .map(|c| {
            let w = c.handle_point(ent.corner_round_at(c.subpath, c.node), style, min_off);
            (ent.id, c, ui_state.camera.world_to_screen(w, viewport))
        })
        .collect()
}

fn hit(
    app: &AppState,
    ui_state: &UiState,
    viewport: Rect,
    pos: Pos2,
) -> Option<(u64, SharpCorner, Pos2)> {
    visible_handles(app, ui_state, viewport)
        .into_iter()
        .filter(|(_, _, s)| s.distance(pos) <= ROUND_HIT_PX)
        .min_by(|a, b| a.2.distance(pos).total_cmp(&b.2.distance(pos)))
}

/// Inicia o arrasto da bolinha. Retorna `true` quando capturou o evento.
pub fn start_drag(ctx: &mut ToolInputCtx<'_>, pos: Pos2) -> bool {
    if ctx.secondary_down || !matches!(ctx.ui_state.interaction, CanvasInteraction::Idle) {
        return false;
    }
    let Some((entity_id, corner, screen)) = hit(ctx.app, ctx.ui_state, ctx.viewport, pos) else {
        return false;
    };
    let (start_radius, start_overrides) = ctx
        .app
        .active_tab()
        .doc
        .entity(entity_id)
        .map_or((0.0, Vec::new()), |e| {
            (e.corner_round_radius(), e.corner_round_overrides().to_vec())
        });
    ctx.ui_state.interaction = CanvasInteraction::DraggingRoundCorner {
        entity_id,
        corner,
        grab_world: ctx.ui_state.camera.screen_to_world(screen, ctx.viewport),
        start_radius,
        start_overrides,
        started: false,
    };
    true
}

/// Raio resultante do arrasto (modo delta, limitado ao que o canto agarrado comporta).
///
/// O delta absorve a folga entre o clique e o centro exato da bolinha (até `ROUND_HIT_PX`).
pub fn radius_for_drag(
    corner: &SharpCorner,
    style: CornerStyle,
    offset: f64,
    grab_world: Point2,
    start_radius: f64,
    cursor_world: Point2,
) -> f64 {
    let grab_r = corner.radius_from_point(grab_world, style, offset);
    let cur_r = corner.radius_from_point(cursor_world, style, offset);
    // Pegando a bolinha já saturada/zerada, o delta é relativo ao raio efetivo do canto.
    let base = start_radius.min(corner.max_radius(style).max(0.0));
    (base + cur_r - grab_r).clamp(0.0, corner.max_radius(style).max(0.0))
}

/// Raios resultantes (padrão, individuais) para o canto agarrado passar a `corner_radius`.
///
/// `single = true` (`Ctrl`): só esse canto muda. Senão todos deslocam pelo mesmo delta,
/// preservando as diferenças entre cantos (como os 4 raios do retângulo sem `Ctrl`).
pub fn rounding_after_drag(
    corner: &SharpCorner,
    start_radius: f64,
    start_overrides: &[CornerOverride],
    corner_radius: f64,
    single: bool,
) -> (f64, Vec<CornerOverride>) {
    let start_at = start_overrides
        .iter()
        .find(|o| o.subpath == corner.subpath && o.node == corner.node)
        .map_or(start_radius, |o| o.radius);
    if single {
        let mut overrides: Vec<CornerOverride> = start_overrides
            .iter()
            .filter(|o| !(o.subpath == corner.subpath && o.node == corner.node))
            .copied()
            .collect();
        overrides.push(CornerOverride {
            subpath: corner.subpath,
            node: corner.node,
            radius: corner_radius,
        });
        return (start_radius, overrides);
    }
    let delta = corner_radius - start_at;
    let overrides = start_overrides
        .iter()
        .map(|o| CornerOverride {
            radius: (o.radius + delta).max(0.0),
            ..*o
        })
        .collect();
    ((start_radius + delta).max(0.0), overrides)
}

/// Arrasto: atualiza os raios vivos do objeto (Undo agrupado no gesto).
pub fn dragged(ctx: &mut ToolInputCtx<'_>, raw_world: Point2) {
    let CanvasInteraction::DraggingRoundCorner {
        entity_id,
        corner,
        grab_world,
        start_radius,
        start_overrides,
        started,
    } = ctx.ui_state.interaction.clone()
    else {
        return;
    };
    let Some(ent) = ctx.app.active_tab().doc.entity(entity_id) else {
        ctx.ui_state.interaction = CanvasInteraction::Idle;
        return;
    };
    let style = ent.corner_style;
    let start_at = start_overrides
        .iter()
        .find(|o| o.subpath == corner.subpath && o.node == corner.node)
        .map_or(start_radius, |o| o.radius);
    let offset = min_offset_mm(ctx.ui_state);
    let corner_radius = radius_for_drag(&corner, style, offset, grab_world, start_at, raw_world);
    let (radius, overrides) = rounding_after_drag(
        &corner,
        start_radius,
        &start_overrides,
        corner_radius,
        ctx.ctrl_down,
    );
    match ctx
        .app
        .set_corner_rounding_detail(SetCornerRoundingDetailReq {
            entity_id,
            radius_mm: radius,
            overrides,
            merge_with_previous: started,
        }) {
        Ok(_) => {
            ctx.ui_state.interaction = CanvasInteraction::DraggingRoundCorner {
                entity_id,
                corner,
                grab_world,
                start_radius,
                start_overrides,
                started: true,
            };
            ctx.ui_state.prop_buf.synced_hash = u64::MAX;
        }
        Err(e) => {
            ctx.ui_state.interaction = CanvasInteraction::Idle;
            ctx.ui_state.notify(ToastLevel::Warn, e);
        }
    }
}

/// `Esc` durante o arrasto: desfaz o gesto (que gerou no máximo 1 passo de Undo).
pub fn cancel_drag(app: &mut AppState, ui_state: &mut UiState) -> bool {
    let CanvasInteraction::DraggingRoundCorner { started, .. } = ui_state.interaction else {
        return false;
    };
    if started {
        app.undo();
        ui_state.prop_buf.synced_hash = u64::MAX;
    }
    ui_state.interaction = CanvasInteraction::Idle;
    true
}

/// Cursor sobre a bolinha.
pub fn hover_cursor(
    app: &AppState,
    ui_state: &UiState,
    viewport: Rect,
    pos: Pos2,
) -> Option<CursorIcon> {
    hit(app, ui_state, viewport, pos).map(|_| CursorIcon::Grab)
}

fn draw_ball(painter: &egui::Painter, s: Pos2, pal: &theme::BeePalette, active: bool) {
    let r = if active { 5.5 } else { 4.5 };
    painter.circle_filled(s, r, pal.gold_primary);
    painter.circle_stroke(
        s,
        r,
        Stroke::new(
            1.3,
            if active {
                pal.state_preview
            } else {
                pal.bg_canvas_bed
            },
        ),
    );
}

/// Desenha as bolinhas (no arrasto, só a ativa, com a guia vértice → alça).
pub fn draw_handles(painter: &egui::Painter, viewport: Rect, app: &AppState, ui_state: &UiState) {
    let pal = theme::palette(ui_state.dark_theme);
    match &ui_state.interaction {
        CanvasInteraction::DraggingRoundCorner {
            entity_id, corner, ..
        } => {
            let Some(ent) = app.active_tab().doc.entity(*entity_id) else {
                return;
            };
            let w = corner.handle_point(
                ent.corner_round_at(corner.subpath, corner.node),
                ent.corner_style,
                min_offset_mm(ui_state),
            );
            let s = ui_state.camera.world_to_screen(w, viewport);
            let v = ui_state.camera.world_to_screen(corner.pos, viewport);
            painter.add(egui::Shape::dashed_line(
                &[v, s],
                Stroke::new(1.0, pal.state_preview),
                4.0,
                3.0,
            ));
            draw_ball(painter, s, &pal, true);
        }
        CanvasInteraction::Idle => {
            for (_, _, s) in visible_handles(app, ui_state, viewport) {
                draw_ball(painter, s, &pal, false);
            }
        }
        _ => {}
    }
}

fn style_label(style: CornerStyle) -> &'static str {
    match style {
        CornerStyle::Fillet => "Arredondar",
        CornerStyle::Scallop => "Concha",
        CornerStyle::Chamfer => "Chanfro",
    }
}

/// HUD do arrasto: raio do canto agarrado, estilo e cantos afetados (`Ctrl` = só ele).
pub fn draw_drag_hud(ui: &egui::Ui, painter: &egui::Painter, app: &AppState, ui_state: &UiState) {
    let CanvasInteraction::DraggingRoundCorner {
        entity_id, corner, ..
    } = &ui_state.interaction
    else {
        return;
    };
    let (entity_id, corner) = (*entity_id, *corner);
    let Some(ent) = app.active_tab().doc.entity(entity_id) else {
        return;
    };
    let f = ui_state.unit_mode.factor();
    let u = ui_state.unit_mode.label();
    let r = ent.corner_round_at(corner.subpath, corner.node) * f;
    let scope = if ui.input(|i| i.modifiers.ctrl) {
        "só este canto (Ctrl)".to_string()
    } else {
        format!(
            "{} canto(s)",
            bw_cad::count_sharp_corners(&ent.unrounded_path())
        )
    };
    draw_live_hud(
        ui,
        painter,
        &format!("{}: {r:.2} {u} · {scope}", style_label(ent.corner_style)),
    );
}
