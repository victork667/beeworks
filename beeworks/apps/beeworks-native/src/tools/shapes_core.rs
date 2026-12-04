//! Primitivas Core (Fase 04) fiéis ao CorelDRAW (*clean-room*).
//!
//! - **`Retângulo (F6)`**: canto a canto; `Ctrl` = quadrado, `Shift` = a partir do centro.
//! - **`Retângulo de 3 Pontos`**: 1º arrasto define base e inclinação (`Ctrl` trava 15°),
//!   o movimento seguinte define a altura perpendicular e o clique confirma.
//! - **`Elipse (F7)`** / **`Elipse de 3 Pontos`**: mesmos modificadores; tipo Elipse/Setor/Arco
//!   da barra e **alça azul** de Arco/Setor (`CrazyArcPieEditingBehaviour`): arrastar por fora
//!   gera Arco aberto, por dentro gera Setor fechado, `Ctrl` trava 15°.
//! - **`Polígono / Estrela / Estrela Complexa (Y)`** ajustados à caixa do arrasto.
//!
//! Toda prévia é gerada pela mesma meta paramétrica que será gravada (`prévia == resultado`),
//! sem mutar o `Document` durante o arrasto, e cada criação/edição gera exatamente 1 passo de Undo.

use super::{apply_magnetic_snap, draw_flat_polylines, draw_live_hud, pick, ToolInputCtx};
use crate::theme;
use crate::ui_state::{
    CanvasInteraction, SelectionTransformMode, ToastLevel, ToolCreationSettings, ToolKind, UiState,
};
use bw_app::{AddPrimitiveReq, AppState, UpdateEllipseArcReq};
use bw_cad::{
    ArcHandle, EllipseArcDrag, EllipseMeta, EllipseMode, Entity, EntitySourceMeta, Point2,
    PolygonKind, PolygonStarMeta, RectangleMeta,
};
use eframe::egui::{self, CursorIcon, Pos2, Rect, Stroke, Vec2};

/// Menor dimensão de arrasto (mm) para criar uma forma; abaixo disso o gesto é um clique.
pub const MIN_DRAG_MM: f64 = 0.5;
/// Raio de captura (px) das alças azuis de Arco/Setor.
pub const ARC_HANDLE_HIT_PX: f32 = 9.0;
/// Distância mínima (px) entre uma alça azul e uma alça de escala do `Pick` para que a
/// alça azul seja oferecida no `Pick` (evita sequestrar o redimensionamento lateral).
pub const PICK_HANDLE_CLEARANCE_PX: f32 = 12.0;
/// Comprimento mínimo (mm) da base nas ferramentas de 3 pontos.
const MIN_BASE_MM: f64 = 0.2;

/// Ferramentas de caixa (canto a canto) desta fase.
pub fn is_box_tool(tool: ToolKind) -> bool {
    matches!(
        tool,
        ToolKind::Rect | ToolKind::Ellipse | ToolKind::Polygon | ToolKind::Star
    )
}

/// Ferramentas de 3 pontos desta fase.
pub fn is_three_point_tool(tool: ToolKind) -> bool {
    matches!(tool, ToolKind::Rect3Pt | ToolKind::Ellipse3Pt)
}

/// `true` para qualquer ferramenta de primitiva core (`F6`, `F7`, `Y` e variantes 3 pontos).
pub fn is_shape_core_tool(tool: ToolKind) -> bool {
    is_box_tool(tool) || is_three_point_tool(tool)
}

/// `true` para as ferramentas de elipse (onde a alça azul tem prioridade total).
pub fn is_ellipse_tool(tool: ToolKind) -> bool {
    matches!(tool, ToolKind::Ellipse | ToolKind::Ellipse3Pt)
}

/// Caixa de criação com modificadores Corel: `Ctrl` = proporção 1:1, `Shift` = a partir do centro.
pub fn constrained_box(start: Point2, cur: Point2, ctrl: bool, shift: bool) -> (Point2, Point2) {
    let mut dx = cur.x - start.x;
    let mut dy = cur.y - start.y;
    if ctrl {
        let side = dx.abs().max(dy.abs());
        dx = if dx >= 0.0 { side } else { -side };
        dy = if dy >= 0.0 { side } else { -side };
    }
    if shift {
        (
            Point2::new(start.x - dx, start.y - dy),
            Point2::new(start.x + dx, start.y + dy),
        )
    } else {
        (start, Point2::new(start.x + dx, start.y + dy))
    }
}

/// Trava a direção `origin -> p` em múltiplos de 15° preservando o comprimento.
pub fn lock_angle_15(origin: Point2, p: Point2) -> Point2 {
    let dx = p.x - origin.x;
    let dy = p.y - origin.y;
    let len = dx.hypot(dy);
    if len < 1e-12 {
        return p;
    }
    let step = std::f64::consts::PI / 12.0;
    let ang = (dy.atan2(dx) / step).round() * step;
    Point2::new(origin.x + len * ang.cos(), origin.y + len * ang.sin())
}

/// Tipo efetivo do polígono: a ferramenta `Estrela` nunca produz um polígono simples.
pub fn effective_polygon_kind(tool: ToolKind, cfg: &ToolCreationSettings) -> PolygonKind {
    match (tool, cfg.polygon_kind) {
        (ToolKind::Star, PolygonKind::Polygon) => PolygonKind::Star,
        (_, kind) => kind,
    }
}

/// Nitidez configurada para o tipo de polígono.
pub fn polygon_sharpness_for(kind: PolygonKind, cfg: &ToolCreationSettings) -> u32 {
    match kind {
        PolygonKind::Polygon => 0,
        PolygonKind::Star => cfg.star_sharpness,
        PolygonKind::ComplexStar => cfg.complex_star_sharpness,
    }
}

/// Meta paramétrica da forma definida pela caixa `a..b` (já com modificadores aplicados).
/// `regular` (`Ctrl`) mantém polígonos/estrelas regulares inscritos na caixa; sem ele o
/// polígono preenche exatamente a caixa do arrasto.
pub fn meta_from_box(
    tool: ToolKind,
    a: Point2,
    b: Point2,
    cfg: &ToolCreationSettings,
    regular: bool,
) -> Option<EntitySourceMeta> {
    let raw_w = (b.x - a.x).abs();
    let raw_h = (b.y - a.y).abs();
    if !raw_w.is_finite() || !raw_h.is_finite() || (raw_w < MIN_DRAG_MM && raw_h < MIN_DRAG_MM) {
        return None;
    }
    let w = raw_w.max(MIN_DRAG_MM);
    let h = raw_h.max(MIN_DRAG_MM);
    let min = Point2::new(a.x.min(b.x), a.y.min(b.y));
    let max = Point2::new(min.x + w, min.y + h);
    match tool {
        ToolKind::Rect => RectangleMeta::axis_aligned(min.x, min.y, w, h)
            .ok()
            .map(EntitySourceMeta::Rectangle),
        ToolKind::Ellipse => {
            EllipseMeta::axis_aligned(min.x + w * 0.5, min.y + h * 0.5, w * 0.5, h * 0.5)
                .and_then(|m| {
                    m.with_arc(cfg.ellipse_mode, cfg.ellipse_start_deg, cfg.ellipse_end_deg)
                })
                .ok()
                .map(EntitySourceMeta::EllipseArc)
        }
        ToolKind::Polygon | ToolKind::Star => {
            let kind = effective_polygon_kind(tool, cfg);
            let sharp = polygon_sharpness_for(kind, cfg);
            let built = if regular {
                PolygonStarMeta::regular_in_box(min, max, kind, cfg.polygon_sides, sharp)
            } else {
                PolygonStarMeta::fitted_to_box(min, max, kind, cfg.polygon_sides, sharp)
            };
            built.ok().map(EntitySourceMeta::PolygonStar)
        }
        _ => None,
    }
}

/// Meta paramétrica das ferramentas de 3 pontos (`p1 -> p2` base/eixo, `p3` altura).
pub fn meta_from_three_points(
    tool: ToolKind,
    p1: Point2,
    p2: Point2,
    p3: Point2,
    cfg: &ToolCreationSettings,
) -> Option<EntitySourceMeta> {
    match tool {
        ToolKind::Rect3Pt => RectangleMeta::from_three_points(p1, p2, p3)
            .ok()
            .map(EntitySourceMeta::Rectangle),
        ToolKind::Ellipse3Pt => EllipseMeta::from_three_points(p1, p2, p3)
            .and_then(|m| m.with_arc(cfg.ellipse_mode, cfg.ellipse_start_deg, cfg.ellipse_end_deg))
            .ok()
            .map(EntitySourceMeta::EllipseArc),
        _ => None,
    }
}

fn corner_radii_for(meta: &EntitySourceMeta, cfg: &ToolCreationSettings) -> Option<[f64; 4]> {
    match meta {
        EntitySourceMeta::Rectangle(rect) => {
            let r = cfg
                .rect_corner_radius_mm
                .clamp(0.0, rect.max_corner_radius());
            Some([r; 4])
        }
        _ => None,
    }
}

/// Geometria de prévia exatamente igual à que será gravada.
pub fn preview_path(meta: &EntitySourceMeta, cfg: &ToolCreationSettings) -> Option<bw_cad::Path2D> {
    meta.build_path(corner_radii_for(meta, cfg), cfg.rect_corner_style)
        .ok()
}

/// Grava a primitiva (1 checkpoint), seleciona-a e mantém a ferramenta ativa (como no Corel).
fn commit_meta(app: &mut AppState, ui_state: &mut UiState, meta: EntitySourceMeta) {
    let corner_radii = corner_radii_for(&meta, &ui_state.tool_cfg);
    let res = app.add_primitive(AddPrimitiveReq {
        meta,
        corner_radii,
        corner_style: ui_state.tool_cfg.rect_corner_style,
        pen_index: ui_state.active_pen_index,
        name: None,
    });
    ui_state.interaction = CanvasInteraction::Idle;
    match res {
        Ok(_) => {
            if let Some(last) = app.active_tab().doc.entities.last() {
                ui_state.selected_ids = vec![last.id];
            }
            ui_state.transform_mode = SelectionTransformMode::Scale;
            ui_state.rotate_pivot_mm = None;
            ui_state.prop_buf.synced_hash = u64::MAX;
        }
        Err(e) => ui_state.notify(ToastLevel::Warn, e),
    }
}

// ---------------------------------------------------------------------------
// Eventos de entrada
// ---------------------------------------------------------------------------

/// Início de arrasto nas ferramentas core (alça azul tem prioridade nas ferramentas de elipse).
pub fn start_drag(ctx: &mut ToolInputCtx<'_>, pos: Pos2, snapped: Point2) {
    let tool = ctx.ui_state.active_tool;
    if is_ellipse_tool(tool)
        && matches!(ctx.ui_state.interaction, CanvasInteraction::Idle)
        && start_arc_handle_drag(ctx, pos)
    {
        return;
    }
    if is_three_point_tool(tool) {
        // Na 2ª etapa (altura) o arrasto é tratado como clique na soltura.
        if matches!(ctx.ui_state.interaction, CanvasInteraction::Idle) {
            ctx.ui_state.interaction = CanvasInteraction::Drawing3PtBase {
                tool,
                p1: snapped,
                cur_world: snapped,
            };
        }
        return;
    }
    if is_box_tool(tool) {
        ctx.ui_state.interaction = CanvasInteraction::DrawingShape {
            tool,
            start_world: snapped,
            cur_world: snapped,
        };
    }
}

/// Continuação do arrasto: atualiza apenas o estado transitório (sem tocar o `Document`).
pub fn dragged(ctx: &mut ToolInputCtx<'_>, raw_world: Point2) {
    match ctx.ui_state.interaction.clone() {
        CanvasInteraction::DrawingShape {
            tool, start_world, ..
        } => {
            let snapped = apply_magnetic_snap(raw_world, ctx.app, ctx.ui_state, None);
            ctx.ui_state.interaction = CanvasInteraction::DrawingShape {
                tool,
                start_world,
                cur_world: snapped,
            };
        }
        CanvasInteraction::Drawing3PtBase { tool, p1, .. } => {
            let snapped = apply_magnetic_snap(raw_world, ctx.app, ctx.ui_state, None);
            let cur = if ctx.ctrl_down {
                lock_angle_15(p1, snapped)
            } else {
                snapped
            };
            ctx.ui_state.interaction = CanvasInteraction::Drawing3PtBase {
                tool,
                p1,
                cur_world: cur,
            };
        }
        CanvasInteraction::Picking3Points { pts, .. } => {
            let snapped = apply_magnetic_snap(raw_world, ctx.app, ctx.ui_state, None);
            ctx.ui_state.interaction = CanvasInteraction::Picking3Points {
                pts,
                cur_world: snapped,
            };
        }
        CanvasInteraction::DraggingEllipseArc {
            entity_id,
            mut drag,
            preview,
        } => {
            let next = drag.update(raw_world, ctx.ctrl_down).unwrap_or(preview);
            ctx.ui_state.interaction = CanvasInteraction::DraggingEllipseArc {
                entity_id,
                drag,
                preview: next,
            };
        }
        _ => {}
    }
}

/// Encerramento do arrasto (commit atômico ou avanço de etapa).
pub fn finish_interaction(ctx: &mut ToolInputCtx<'_>, finished: CanvasInteraction) {
    match finished {
        CanvasInteraction::DrawingShape {
            tool,
            start_world,
            cur_world,
        } => {
            let (a, b) = constrained_box(start_world, cur_world, ctx.ctrl_down, ctx.shift_down);
            match meta_from_box(tool, a, b, &ctx.ui_state.tool_cfg, ctx.ctrl_down) {
                Some(meta) => commit_meta(ctx.app, ctx.ui_state, meta),
                None => ctx.ui_state.interaction = CanvasInteraction::Idle,
            }
        }
        CanvasInteraction::Drawing3PtBase { p1, cur_world, .. } => {
            let p2 = if ctx.ctrl_down {
                lock_angle_15(p1, cur_world)
            } else {
                cur_world
            };
            ctx.ui_state.interaction = if p1.distance_to(p2) < MIN_BASE_MM {
                // Arrasto curto = clique: o 1º ponto fica fixado e o 2º virá por clique.
                CanvasInteraction::Picking3Points {
                    pts: vec![p1],
                    cur_world: p2,
                }
            } else {
                CanvasInteraction::Picking3Points {
                    pts: vec![p1, p2],
                    cur_world: p2,
                }
            };
        }
        CanvasInteraction::Picking3Points { pts, cur_world } => {
            ctx.ui_state.interaction = CanvasInteraction::Picking3Points { pts, cur_world };
            three_point_click(ctx, cur_world);
        }
        CanvasInteraction::DraggingEllipseArc {
            entity_id,
            drag,
            preview,
        } => {
            ctx.ui_state.interaction = CanvasInteraction::Idle;
            if preview != drag.origin {
                let res = ctx.app.update_ellipse_arc_params(UpdateEllipseArcReq {
                    ids: vec![entity_id],
                    mode: Some(preview.mode),
                    start_deg: Some(preview.start_deg),
                    end_deg: Some(preview.end_deg),
                    swap_direction: false,
                    merge_with_previous: false,
                });
                if let Err(e) = res {
                    ctx.ui_state.notify(ToastLevel::Warn, e);
                }
                ctx.ui_state.prop_buf.synced_hash = u64::MAX;
            }
        }
        other => ctx.ui_state.interaction = other,
    }
}

/// Clique simples: etapas das ferramentas de 3 pontos ou seleção do objeto sob o cursor.
pub fn clicked(ctx: &mut ToolInputCtx<'_>, raw_world: Point2, snapped: Point2) {
    let tool = ctx.ui_state.active_tool;
    if is_three_point_tool(tool) {
        three_point_click(ctx, snapped);
        return;
    }
    // Como no Corel: clicar num objeto com a ferramenta de forma seleciona-o
    // (permite editar a alça azul / parâmetros sem trocar de ferramenta).
    let hit = super::hit_test_entity(
        &ctx.app.active_tab().doc.entities,
        raw_world,
        ctx.ui_state.camera.px_per_mm,
    );
    match hit {
        Some(id) => {
            ctx.ui_state.selected_ids =
                super::expand_group_selection(&ctx.app.active_tab().doc, id, ctx.ctrl_down);
        }
        None if !ctx.shift_down => ctx.ui_state.selected_ids.clear(),
        None => {}
    }
    ctx.ui_state.transform_mode = SelectionTransformMode::Scale;
    ctx.ui_state.prop_buf.synced_hash = u64::MAX;
}

fn three_point_click(ctx: &mut ToolInputCtx<'_>, world: Point2) {
    let tool = ctx.ui_state.active_tool;
    let pts = match &ctx.ui_state.interaction {
        CanvasInteraction::Picking3Points { pts, .. } => pts.clone(),
        _ => Vec::new(),
    };
    match pts.len() {
        0 => {
            ctx.ui_state.interaction = CanvasInteraction::Picking3Points {
                pts: vec![world],
                cur_world: world,
            };
        }
        1 => {
            let p2 = if ctx.ctrl_down {
                lock_angle_15(pts[0], world)
            } else {
                world
            };
            if pts[0].distance_to(p2) >= MIN_BASE_MM {
                ctx.ui_state.interaction = CanvasInteraction::Picking3Points {
                    pts: vec![pts[0], p2],
                    cur_world: p2,
                };
            }
        }
        _ => match meta_from_three_points(tool, pts[0], pts[1], world, &ctx.ui_state.tool_cfg) {
            Some(meta) => commit_meta(ctx.app, ctx.ui_state, meta),
            None => ctx.ui_state.notify(
                ToastLevel::Warn,
                "Altura muito pequena — afaste o cursor da linha base",
            ),
        },
    }
}

// ---------------------------------------------------------------------------
// Alça azul de Arco / Setor
// ---------------------------------------------------------------------------

/// Elipse paramétrica editável pela alça azul (seleção única, visível e desbloqueada).
pub fn arc_edit_target(app: &AppState, ui_state: &UiState) -> Option<(u64, EllipseMeta)> {
    if ui_state.selected_ids.len() != 1 {
        return None;
    }
    let ent = app.active_tab().doc.entity(ui_state.selected_ids[0])?;
    if !ent.visible || ent.locked {
        return None;
    }
    ent.ellipse_meta().map(|m| (ent.id, *m))
}

fn arc_handles(meta: &EllipseMeta) -> Vec<(ArcHandle, Point2)> {
    let (s, e) = meta.arc_handles_world();
    if meta.is_full_geometry() {
        vec![(ArcHandle::Start, s)]
    } else {
        vec![(ArcHandle::Start, s), (ArcHandle::End, e)]
    }
}

pub(crate) fn pick_handle_screen_positions(
    app: &AppState,
    ui_state: &UiState,
    viewport: Rect,
) -> Vec<Pos2> {
    let Some(bb) = ui_state.selection_bbox(&app.active_tab().doc.entities) else {
        return Vec::new();
    };
    let tl = ui_state
        .camera
        .world_to_screen(Point2::new(bb.min_x, bb.min_y), viewport);
    let br = ui_state
        .camera
        .world_to_screen(Point2::new(bb.max_x, bb.max_y), viewport);
    let r = Rect::from_two_pos(tl, br);
    let mut out: Vec<Pos2> = pick::handle_positions(r).iter().map(|(_, p)| *p).collect();
    out.push(r.center());
    out
}

/// Alças azuis disponíveis na ferramenta ativa, em coordenadas de tela.
/// No `Pick` só entram as que não se sobrepõem às alças de escala/centro.
pub fn visible_arc_handles(
    app: &AppState,
    ui_state: &UiState,
    viewport: Rect,
) -> Vec<(u64, EllipseMeta, ArcHandle, Pos2)> {
    let tool = ui_state.active_tool;
    let tool_ok = tool == ToolKind::NodeEdit
        || is_ellipse_tool(tool)
        || (tool == ToolKind::Select && ui_state.transform_mode == SelectionTransformMode::Scale);
    if !tool_ok {
        return Vec::new();
    }
    let Some((id, meta)) = arc_edit_target(app, ui_state) else {
        return Vec::new();
    };
    let blockers = if tool == ToolKind::Select {
        pick_handle_screen_positions(app, ui_state, viewport)
    } else {
        Vec::new()
    };
    arc_handles(&meta)
        .into_iter()
        .map(|(h, w)| (h, ui_state.camera.world_to_screen(w, viewport)))
        .filter(|(_, s)| {
            blockers
                .iter()
                .all(|b| b.distance(*s) >= PICK_HANDLE_CLEARANCE_PX)
        })
        .map(|(h, s)| (id, meta, h, s))
        .collect()
}

/// Alça azul sob o cursor (a mais próxima dentro de [`ARC_HANDLE_HIT_PX`]).
pub fn hit_arc_handle(
    app: &AppState,
    ui_state: &UiState,
    viewport: Rect,
    pos: Pos2,
) -> Option<(u64, EllipseMeta, ArcHandle)> {
    visible_arc_handles(app, ui_state, viewport)
        .into_iter()
        .map(|(id, meta, h, s)| (id, meta, h, s.distance(pos)))
        .filter(|(_, _, _, d)| *d <= ARC_HANDLE_HIT_PX)
        .min_by(|a, b| a.3.total_cmp(&b.3))
        .map(|(id, meta, h, _)| (id, meta, h))
}

/// Inicia o arrasto da alça azul quando o cursor está sobre ela.
pub fn start_arc_handle_drag(ctx: &mut ToolInputCtx<'_>, pos: Pos2) -> bool {
    let Some((entity_id, meta, handle)) = hit_arc_handle(ctx.app, ctx.ui_state, ctx.viewport, pos)
    else {
        return false;
    };
    ctx.ui_state.interaction = CanvasInteraction::DraggingEllipseArc {
        entity_id,
        drag: Box::new(EllipseArcDrag::begin(&meta, handle)),
        preview: meta,
    };
    true
}

/// Cursor sobre uma alça azul.
pub fn arc_hover_cursor(
    app: &AppState,
    ui_state: &UiState,
    viewport: Rect,
    pos: Pos2,
) -> Option<CursorIcon> {
    hit_arc_handle(app, ui_state, viewport, pos).map(|_| CursorIcon::Grab)
}

/// Desenha as alças azuis (`#38BDF8`) e, durante o arrasto, raios guia + prévia das alças.
pub fn draw_arc_handles(
    painter: &egui::Painter,
    viewport: Rect,
    app: &AppState,
    ui_state: &UiState,
) {
    let pal = theme::palette(ui_state.dark_theme);
    if let CanvasInteraction::DraggingEllipseArc { preview, .. } = &ui_state.interaction {
        let c = ui_state
            .camera
            .world_to_screen(preview.center_world(), viewport);
        for (_, w) in arc_handles(preview) {
            let s = ui_state.camera.world_to_screen(w, viewport);
            painter.line_segment(
                [c, s],
                Stroke::new(1.0, pal.state_preview.gamma_multiply(0.7)),
            );
            draw_arc_handle_marker(painter, s, &pal, true);
        }
        painter.circle_filled(c, 2.5, pal.state_preview);
        return;
    }
    for (_, _, _, s) in visible_arc_handles(app, ui_state, viewport) {
        draw_arc_handle_marker(painter, s, &pal, false);
    }
}

fn draw_arc_handle_marker(painter: &egui::Painter, s: Pos2, pal: &theme::BeePalette, active: bool) {
    let r = if active { 5.5 } else { 4.5 };
    painter.circle_filled(s, r, pal.state_preview);
    painter.circle_stroke(s, r, Stroke::new(1.2, pal.bg_canvas_bed));
}

// ---------------------------------------------------------------------------
// Overlays de criação + HUD
// ---------------------------------------------------------------------------

fn mode_label(mode: EllipseMode) -> &'static str {
    match mode {
        EllipseMode::Full => "Elipse",
        EllipseMode::Pie => "Setor",
        EllipseMode::Arc => "Arco",
    }
}

fn draw_meta_preview(
    painter: &egui::Painter,
    viewport: Rect,
    ui_state: &UiState,
    meta: &EntitySourceMeta,
    stroke: Stroke,
) {
    if let Some(path) = preview_path(meta, &ui_state.tool_cfg) {
        let tol = (0.35 / ui_state.camera.px_per_mm as f64).clamp(0.02, 1.5);
        draw_flat_polylines(
            painter,
            viewport,
            &ui_state.camera,
            &path.flatten(tol),
            None,
            stroke,
        );
    }
}

/// Overlays transitórios das ferramentas core (caixa, 3 pontos e alça azul) com HUD.
pub fn draw_overlay(
    ui: &egui::Ui,
    painter: &egui::Painter,
    viewport: Rect,
    ui_state: &UiState,
    f: f64,
    u: &str,
) {
    let pal = theme::from_ui(ui);
    let preview_col = if pal.dark {
        pal.gold_primary
    } else {
        pal.gold_hover
    };
    let (ctrl, shift) = ui.input(|i| (i.modifiers.ctrl, i.modifiers.shift));
    match &ui_state.interaction {
        CanvasInteraction::DrawingShape {
            tool,
            start_world,
            cur_world,
        } => {
            let (a, b) = constrained_box(*start_world, *cur_world, ctrl, shift);
            let sa = ui_state.camera.world_to_screen(a, viewport);
            let sb = ui_state.camera.world_to_screen(b, viewport);
            painter.rect_stroke(
                Rect::from_two_pos(sa, sb),
                0.0,
                Stroke::new(0.8, pal.state_preview.gamma_multiply(0.35)),
                egui::StrokeKind::Outside,
            );
            if let Some(meta) = meta_from_box(*tool, a, b, &ui_state.tool_cfg, ctrl) {
                draw_meta_preview(
                    painter,
                    viewport,
                    ui_state,
                    &meta,
                    Stroke::new(1.6, preview_col),
                );
            }
            if shift {
                painter.circle_filled(
                    ui_state.camera.world_to_screen(*start_world, viewport),
                    2.5,
                    pal.state_preview,
                );
            }
            let w = (b.x - a.x).abs() * f;
            let h = (b.y - a.y).abs() * f;
            let extra = match tool {
                ToolKind::Polygon | ToolKind::Star => {
                    let kind = effective_polygon_kind(*tool, &ui_state.tool_cfg);
                    format!(" · {} {}", kind.label(), ui_state.tool_cfg.polygon_sides)
                }
                ToolKind::Ellipse => format!(" · {}", mode_label(ui_state.tool_cfg.ellipse_mode)),
                _ => String::new(),
            };
            draw_live_hud(ui, painter, &format!("L:{w:.1} × A:{h:.1} {u}{extra}"));
        }
        CanvasInteraction::Drawing3PtBase { p1, cur_world, .. } => {
            let s1 = ui_state.camera.world_to_screen(*p1, viewport);
            let s2 = ui_state.camera.world_to_screen(*cur_world, viewport);
            painter.line_segment([s1, s2], Stroke::new(1.6, preview_col));
            painter.circle_filled(s1, 3.5, preview_col);
            painter.circle_filled(s2, 3.5, preview_col);
            let len = p1.distance_to(*cur_world) * f;
            let ang = -(cur_world.y - p1.y).atan2(cur_world.x - p1.x).to_degrees();
            draw_live_hud(ui, painter, &format!("Base {len:.1} {u} · {ang:.1}°"));
        }
        CanvasInteraction::Picking3Points { pts, cur_world } => {
            let tool = ui_state.active_tool;
            let mut spts: Vec<Pos2> = pts
                .iter()
                .map(|p| ui_state.camera.world_to_screen(*p, viewport))
                .collect();
            match pts.len() {
                1 => {
                    let p2 = if ctrl {
                        lock_angle_15(pts[0], *cur_world)
                    } else {
                        *cur_world
                    };
                    spts.push(ui_state.camera.world_to_screen(p2, viewport));
                    painter.line_segment([spts[0], spts[1]], Stroke::new(1.6, preview_col));
                    let len = pts[0].distance_to(p2) * f;
                    let ang = -(p2.y - pts[0].y).atan2(p2.x - pts[0].x).to_degrees();
                    draw_live_hud(ui, painter, &format!("Base {len:.1} {u} · {ang:.1}°"));
                }
                2 => {
                    painter.line_segment([spts[0], spts[1]], Stroke::new(1.1, pal.state_preview));
                    if let Some(meta) =
                        meta_from_three_points(tool, pts[0], pts[1], *cur_world, &ui_state.tool_cfg)
                    {
                        draw_meta_preview(
                            painter,
                            viewport,
                            ui_state,
                            &meta,
                            Stroke::new(1.6, preview_col),
                        );
                    }
                    let dx = pts[1].x - pts[0].x;
                    let dy = pts[1].y - pts[0].y;
                    let len = dx.hypot(dy).max(1e-9);
                    let (nx, ny) = (-dy / len, dx / len);
                    let base = if tool == ToolKind::Ellipse3Pt {
                        pts[0].midpoint(pts[1])
                    } else {
                        pts[0]
                    };
                    let h = ((cur_world.x - base.x) * nx + (cur_world.y - base.y) * ny).abs() * f;
                    let lbl = if tool == ToolKind::Ellipse3Pt {
                        "Semi-eixo"
                    } else {
                        "Altura"
                    };
                    draw_live_hud(
                        ui,
                        painter,
                        &format!("{lbl} {h:.1} {u} · clique para confirmar"),
                    );
                }
                _ => {}
            }
            for pt in spts {
                painter.circle_filled(pt, 3.5, preview_col);
            }
        }
        CanvasInteraction::DraggingEllipseArc { preview, .. } => {
            let txt = if preview.is_full_geometry() {
                "Elipse completa".to_string()
            } else {
                format!(
                    "{} {:.1}° → {:.1}° ({:.1}°){}",
                    mode_label(preview.mode),
                    preview.start_deg,
                    preview.end_deg,
                    preview.sweep_deg(),
                    if ctrl { " · 15°" } else { "" }
                )
            };
            draw_live_hud(ui, painter, &txt);
        }
        _ => {}
    }
}

/// Prévia congelada da elipse durante o arrasto da alça azul (desenhada sobre a original).
pub fn arc_drag_preview_path(ui_state: &UiState) -> Option<bw_cad::Path2D> {
    match &ui_state.interaction {
        CanvasInteraction::DraggingEllipseArc { preview, .. } => preview.build_path().ok(),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// Retângulo paramétrico para as alças de canto do `F10`
// ---------------------------------------------------------------------------

/// Referencial de retângulo para as alças de canto: meta viva ou retângulo legado (bbox).
pub fn rectangle_frame_of(ent: &Entity) -> Option<RectangleMeta> {
    if let Some(rect) = ent.rectangle_meta() {
        return Some(*rect);
    }
    if ent.corner_radii.is_some() && ent.source_meta.is_none() {
        let bb = ent.path.bbox(0.05)?;
        return RectangleMeta::axis_aligned(bb.min_x, bb.min_y, bb.width(), bb.height()).ok();
    }
    None
}

/// Posições das 4 alças de raio de canto `[TL, TR, BR, BL]` (no espaço local, levadas ao mundo).
pub fn rect_corner_handle_world_positions(rect: &RectangleMeta, radii: [f64; 4]) -> [Point2; 4] {
    let max_r = rect.max_corner_radius().max(0.5);
    let inset = |r: f64| r.clamp(3.0_f64.min(max_r * 0.9), (max_r * 0.9).max(0.1));
    let (w, h) = (rect.width, rect.height);
    [
        Point2::new(inset(radii[0]), inset(radii[0])),
        Point2::new(w - inset(radii[1]), inset(radii[1])),
        Point2::new(w - inset(radii[2]), h - inset(radii[2])),
        Point2::new(inset(radii[3]), h - inset(radii[3])),
    ]
    .map(|p| rect.frame.apply(p))
}

/// Raio do canto `corner_idx` correspondente ao cursor (medido no espaço local do retângulo).
pub fn corner_radius_from_cursor(
    rect: &RectangleMeta,
    corner_idx: usize,
    world: Point2,
) -> Option<f64> {
    let l = rect.world_to_local(world)?;
    let (w, h) = (rect.width, rect.height);
    let (cx, cy) = match corner_idx {
        0 => (l.x, l.y),
        1 => (w - l.x, l.y),
        2 => (w - l.x, h - l.y),
        _ => (l.x, h - l.y),
    };
    Some(cx.min(cy).clamp(0.0, rect.max_corner_radius()))
}

/// Ícone de tamanho de alça usado pelas barras/overlays desta família.
pub fn handle_size() -> Vec2 {
    Vec2::splat(7.5)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> ToolCreationSettings {
        ToolCreationSettings::default()
    }

    #[test]
    fn constrained_box_applies_ctrl_square_and_shift_center() {
        let s = Point2::new(10.0, 10.0);
        let c = Point2::new(40.0, 20.0);
        let (a, b) = constrained_box(s, c, false, false);
        assert_eq!((a, b), (s, c));
        let (a, b) = constrained_box(s, c, true, false);
        assert_eq!(b, Point2::new(40.0, 40.0));
        assert_eq!(a, s);
        let (a, b) = constrained_box(s, c, false, true);
        assert_eq!(a, Point2::new(-20.0, 0.0));
        assert_eq!(b, Point2::new(40.0, 20.0));
        let (a, b) = constrained_box(s, c, true, true);
        assert_eq!(a, Point2::new(-20.0, -20.0));
        assert_eq!(b, Point2::new(40.0, 40.0));
    }

    #[test]
    fn meta_from_box_builds_each_primitive_and_rejects_clicks() {
        let c = cfg();
        let a = Point2::new(0.0, 0.0);
        let b = Point2::new(30.0, 20.0);
        assert!(matches!(
            meta_from_box(ToolKind::Rect, a, b, &c, false),
            Some(EntitySourceMeta::Rectangle(_))
        ));
        let Some(EntitySourceMeta::EllipseArc(e)) =
            meta_from_box(ToolKind::Ellipse, a, b, &c, false)
        else {
            panic!("ellipse meta expected");
        };
        assert!((e.rx - 15.0).abs() < 1e-12 && (e.ry - 10.0).abs() < 1e-12);
        let mut star_cfg = c.clone();
        star_cfg.polygon_kind = PolygonKind::Polygon;
        let Some(EntitySourceMeta::PolygonStar(p)) =
            meta_from_box(ToolKind::Star, a, b, &star_cfg, false)
        else {
            panic!("star meta expected");
        };
        assert_eq!(
            p.kind,
            PolygonKind::Star,
            "Star tool never produces a plain polygon"
        );
        assert!(meta_from_box(ToolKind::Rect, a, Point2::new(0.2, 0.3), &c, false).is_none());
        // A drag along one axis still creates a valid (thin) shape.
        assert!(meta_from_box(ToolKind::Rect, a, Point2::new(25.0, 0.0), &c, false).is_some());
    }

    #[test]
    fn three_point_metas_and_angle_lock() {
        let c = cfg();
        let p1 = Point2::new(0.0, 0.0);
        let locked = lock_angle_15(p1, Point2::new(10.0, 2.0));
        assert!((locked.y / locked.x - 15.0_f64.to_radians().tan()).abs() < 1e-9);
        assert!(meta_from_three_points(
            ToolKind::Rect3Pt,
            p1,
            Point2::new(20.0, 0.0),
            Point2::new(5.0, 8.0),
            &c
        )
        .is_some());
        assert!(meta_from_three_points(
            ToolKind::Ellipse3Pt,
            p1,
            Point2::new(20.0, 0.0),
            Point2::new(5.0, 0.0),
            &c
        )
        .is_none());
    }

    #[test]
    fn rotated_rect_corner_handles_follow_local_frame() {
        let rect = RectangleMeta::from_three_points(
            Point2::new(0.0, 0.0),
            Point2::new(0.0, 40.0),
            Point2::new(-20.0, 0.0),
        )
        .expect("rotated rect");
        let handles = rect_corner_handle_world_positions(&rect, [5.0; 4]);
        for (i, h) in handles.iter().enumerate() {
            let r = corner_radius_from_cursor(&rect, i, *h).expect("radius");
            assert!((r - 5.0).abs() < 1e-9, "corner {i}: {r}");
        }
    }
}
