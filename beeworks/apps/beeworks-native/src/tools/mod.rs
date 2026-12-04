//! Arquitetura modular de ferramentas do canvas do BeeWorks.
//!
//! Cada família de ferramentas recebe o contexto da interação sem acoplar
//! lógica de máquinas de estado ao loop de renderização do viewport.

pub mod bspline;
pub mod corner_round;
pub mod creators;
pub mod curves;
pub mod glyph;
pub mod nav;
pub mod node_edit;
pub mod pick;
pub mod shapes_core;
pub mod smart_dim;

use crate::theme;
use crate::ui_state::{CanvasCamera, CanvasInteraction, ToolKind, UiState};
use bw_app::{Anchor9Dto, AppState};
use bw_cad::{BBox2, Document, Entity, Point2, SnapConfig, Transform2D};
use eframe::egui::{self, CursorIcon, Pos2, Rect, Stroke, Vec2};

/// Limiar mínimo em pixels antes de efetivar um arrasto acidental na Pick/NodeEdit.
pub const START_DRAG_DISTANCE_PX: f32 = 4.0;
/// Limiar 2x na ferramenta Zoom para distinguir clique de ZoomBox.
pub const ZOOM_DRAG_DISTANCE_PX: f32 = 8.0;
/// Margem interna do viewport (em pixels) que ativa o auto-pan durante arrasto.
pub const AUTO_PAN_MARGIN_PX: f32 = 12.0;
/// Velocidade base do auto-pan nas bordas do viewport (em pixels/segundo).
pub const AUTO_PAN_SPEED_PX_S: f32 = 420.0;

/// Contexto injetado em cada evento de ferramenta no canvas.
pub struct ToolInputCtx<'a> {
    pub ui: &'a egui::Ui,
    pub viewport: Rect,
    pub app: &'a mut AppState,
    pub ui_state: &'a mut UiState,
    pub shift_down: bool,
    pub ctrl_down: bool,
    pub alt_down: bool,
    pub secondary_down: bool,
}

/// Expande `hit_id` para todos os membros do grupo se o objeto pertencer a um grupo
/// e o usuário não estiver segurando `Ctrl` (seleção individual dentro do grupo).
pub fn expand_group_selection(doc: &Document, hit_id: u64, ctrl_child: bool) -> Vec<u64> {
    if ctrl_child {
        return vec![hit_id];
    }
    let group_id = doc
        .entities
        .iter()
        .find(|e| e.id == hit_id)
        .and_then(|e| e.group_id);
    match group_id {
        Some(gid) => {
            let ids: Vec<u64> = doc
                .entities
                .iter()
                .filter(|e| e.visible && !e.locked && e.group_id == Some(gid))
                .map(|e| e.id)
                .collect();
            if ids.is_empty() {
                vec![hit_id]
            } else {
                ids
            }
        }
        None => vec![hit_id],
    }
}

/// Retorna apenas entidades cuja **borda** (`on_edge`) está sob `world`, ordenadas pela menor distância.
/// Permite clicar ou abrir caixa de seleção dentro de objetos fechados sem preenchimento sem sequestrá-los.
pub fn hit_test_edge_entities_stack(
    entities: &[Entity],
    world: Point2,
    px_per_mm: f32,
) -> Vec<u64> {
    let tol = (11.5 / px_per_mm).max(1.2) as f64;
    let mut edge_hits: Vec<(u64, f64)> = Vec::new();

    for ent in entities.iter().rev() {
        if !ent.visible || ent.locked {
            continue;
        }
        let Some(bb) = ent.path.bbox(0.2) else {
            continue;
        };
        if world.x < bb.min_x - tol
            || world.x > bb.max_x + tol
            || world.y < bb.min_y - tol
            || world.y > bb.max_y + tol
        {
            continue;
        }
        if let Some((true, edge_dist)) = ent.path.hit_test(world, tol) {
            edge_hits.push((ent.id, edge_dist));
        }
    }

    edge_hits.sort_by(|a, b| a.1.total_cmp(&b.1));
    edge_hits.into_iter().map(|(id, _)| id).collect()
}

/// Retorna a pilha ordenada (topo primeiro) de entidades atingidas sob `world` para `Alt+Clique`
/// (*dig-through*), priorizando contornos exatos sobre o interior fechado de formas maiores.
pub fn hit_test_entities_stack(entities: &[Entity], world: Point2, px_per_mm: f32) -> Vec<u64> {
    let tol = (11.5 / px_per_mm).max(1.2) as f64;
    let mut edge_hits: Vec<(u64, f64)> = Vec::new();
    let mut inside_hits: Vec<(u64, f64)> = Vec::new();

    for ent in entities.iter().rev() {
        if !ent.visible || ent.locked {
            continue;
        }
        let Some(bb) = ent.path.bbox(0.2) else {
            continue;
        };
        if world.x < bb.min_x - tol
            || world.x > bb.max_x + tol
            || world.y < bb.min_y - tol
            || world.y > bb.max_y + tol
        {
            continue;
        }
        if let Some((on_edge, edge_dist)) = ent.path.hit_test(world, tol) {
            if on_edge {
                edge_hits.push((ent.id, edge_dist));
            } else {
                inside_hits.push((ent.id, bb.width() * bb.height()));
            }
        }
    }

    edge_hits.sort_by(|a, b| a.1.total_cmp(&b.1));
    inside_hits.sort_by(|a, b| a.1.total_cmp(&b.1));

    let mut stack: Vec<u64> = edge_hits.into_iter().map(|(id, _)| id).collect();
    for (id, _) in inside_hits {
        if !stack.contains(&id) {
            stack.push(id);
        }
    }
    stack
}

/// Hit-test normal pela borda/contorno (não captura interior vazio de formas sem preenchimento).
pub fn hit_test_entity(entities: &[Entity], world: Point2, px_per_mm: f32) -> Option<u64> {
    hit_test_edge_entities_stack(entities, world, px_per_mm)
        .into_iter()
        .next()
}

/// Testa interseção exata entre segmento `[a, b]` e o retângulo `bb` (algoritmo Liang-Barsky).
fn segment_intersects_bbox(a: Point2, b: Point2, bb: BBox2) -> bool {
    if bb.contains_point(a) || bb.contains_point(b) {
        return true;
    }
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let mut t0 = 0.0_f64;
    let mut t1 = 1.0_f64;
    for (p, q) in [
        (-dx, a.x - bb.min_x),
        (dx, bb.max_x - a.x),
        (-dy, a.y - bb.min_y),
        (dy, bb.max_y - a.y),
    ] {
        if p.abs() <= 1e-12 {
            if q < 0.0 {
                return false;
            }
        } else {
            let r = q / p;
            if p < 0.0 {
                if r > t1 {
                    return false;
                }
                if r > t0 {
                    t0 = r;
                }
            } else {
                if r < t0 {
                    return false;
                }
                if r < t1 {
                    t1 = r;
                }
            }
        }
    }
    t0 <= t1
}

/// Regra direcional de Marquee em modo aramado:
/// - Esq→Dir (`crossing == false`): exige contenção 100% dentro de `sel_bb`.
/// - Dir→Esq (`crossing == true`): exige que o contorno realmente toque/entre em `sel_bb`,
///   evitando selecionar um objeto grande externo quando o arrasto ocorre só no seu vão livre interno.
pub fn marquee_matches_entity(ent: &Entity, eb: BBox2, sel_bb: BBox2, crossing: bool) -> bool {
    let fully_inside = sel_bb.contains_point(Point2::new(eb.min_x, eb.min_y))
        && sel_bb.contains_point(Point2::new(eb.max_x, eb.max_y));
    if !crossing {
        return fully_inside;
    }
    if fully_inside {
        return true;
    }
    if !eb.intersects(sel_bb) {
        return false;
    }
    for (points, closed) in ent.path.flatten(0.25) {
        let n = points.len();
        if n == 0 {
            continue;
        }
        if points.iter().any(|&p| sel_bb.contains_point(p)) {
            return true;
        }
        let segs = if closed { n } else { n.saturating_sub(1) };
        for i in 0..segs {
            let p1 = points[i];
            let p2 = points[(i + 1) % n];
            if segment_intersects_bbox(p1, p2, sel_bb) {
                return true;
            }
        }
    }
    false
}

/// Regra direcional pura por BBox (mantida para testes de caixa simples).
#[cfg(test)]
pub fn marquee_matches_bbox(eb: BBox2, sel_bb: BBox2, crossing: bool) -> bool {
    if crossing {
        eb.intersects(sel_bb)
    } else {
        sel_bb.contains_point(Point2::new(eb.min_x, eb.min_y))
            && sel_bb.contains_point(Point2::new(eb.max_x, eb.max_y))
    }
}

/// Orquestrador magnético (`AnchorManager`): nós, meios, centros, cantos, bordas (`Edge`),
/// guias de usuário, origem da mesa e linhas guia dinâmicas com BBox arrastada.
pub fn apply_magnetic_snap(
    world: Point2,
    app: &AppState,
    ui_state: &mut UiState,
    dragged_bbox: Option<BBox2>,
) -> Point2 {
    ui_state.snap_guide_x = None;
    ui_state.snap_guide_y = None;
    if !ui_state.snap.enabled {
        ui_state.hovered_snap = None;
        return world;
    }

    let radius = (8.0 / ui_state.camera.px_per_mm as f64).clamp(0.8, 8.0);
    let cfg = SnapConfig {
        radius_mm: radius,
        grid_step_mm: ui_state.camera.grid_step_mm.max(1.0),
        enable_nodes: ui_state.snap.nodes,
        enable_midpoints: ui_state.snap.midpoints,
        enable_edges: ui_state.snap.edges,
        enable_centers: ui_state.snap.centers,
        enable_grid: ui_state.snap.grid,
        enable_origin: ui_state.snap.origin,
    };
    let hit = bw_cad::find_snap(world, &app.active_tab().doc, &ui_state.selected_ids, &cfg);
    ui_state.hovered_snap = hit;
    let mut out = hit.map(|h| h.point).unwrap_or(world);

    let mut best_dx: Option<(f64, f64, f64)> = None;
    let mut best_dy: Option<(f64, f64, f64)> = None;

    let src_xs: Vec<f64> = if let Some(bb) = dragged_bbox {
        vec![bb.min_x, bb.center().x, bb.max_x]
    } else {
        vec![out.x]
    };
    let src_ys: Vec<f64> = if let Some(bb) = dragged_bbox {
        vec![bb.min_y, bb.center().y, bb.max_y]
    } else {
        vec![out.y]
    };

    let mut try_x = |target_x: f64| {
        for &sx in &src_xs {
            let d = target_x - sx;
            let err = d.abs();
            if err <= radius && best_dx.map(|(_, _, be)| err < be).unwrap_or(true) {
                best_dx = Some((d, target_x, err));
            }
        }
    };
    let mut try_y = |target_y: f64| {
        for &sy in &src_ys {
            let d = target_y - sy;
            let err = d.abs();
            if err <= radius && best_dy.map(|(_, _, be)| err < be).unwrap_or(true) {
                best_dy = Some((d, target_y, err));
            }
        }
    };

    if ui_state.snap.edges {
        for ent in &app.active_tab().doc.entities {
            if !ent.visible || ui_state.selected_ids.contains(&ent.id) {
                continue;
            }
            if let Some(bb) = ent.path.bbox(0.2) {
                try_x(bb.min_x);
                try_x(bb.max_x);
                try_x(bb.center().x);
                try_y(bb.min_y);
                try_y(bb.max_y);
                try_y(bb.center().y);
            }
        }
    }
    if ui_state.snap.guides {
        for g in &ui_state.camera.guides {
            if g.axis == "v" {
                try_x(g.position_mm);
            } else {
                try_y(g.position_mm);
            }
        }
    }

    if let Some((dx, gx, _)) = best_dx {
        if hit.is_none() || dragged_bbox.is_some() || ui_state.snap.guides {
            out.x += dx;
            ui_state.snap_guide_x = Some(gx);
        }
    }
    if let Some((dy, gy, _)) = best_dy {
        if hit.is_none() || dragged_bbox.is_some() || ui_state.snap.guides {
            out.y += dy;
            ui_state.snap_guide_y = Some(gy);
        }
    }

    out
}

/// Auto-pan suave (`ZOOAutoPan`) quando um arrasto ativo aproxima-se da borda interna do viewport.
pub fn apply_auto_pan(ui: &egui::Ui, viewport: Rect, ui_state: &mut UiState, pos: Pos2) {
    let active_drag = !matches!(
        ui_state.interaction,
        CanvasInteraction::Idle
            | CanvasInteraction::Panning { .. }
            | CanvasInteraction::DrawingBezier { .. }
            | CanvasInteraction::DrawingBSpline { .. }
            | CanvasInteraction::Picking3Points { .. }
    );
    if !active_drag {
        return;
    }
    let dt = ui.input(|i| i.stable_dt).clamp(0.001, 0.05);
    let mut pan_px = Vec2::ZERO;
    if pos.x < viewport.min.x + AUTO_PAN_MARGIN_PX {
        pan_px.x = -AUTO_PAN_SPEED_PX_S * dt;
    } else if pos.x > viewport.max.x - AUTO_PAN_MARGIN_PX {
        pan_px.x = AUTO_PAN_SPEED_PX_S * dt;
    }
    if pos.y < viewport.min.y + AUTO_PAN_MARGIN_PX {
        pan_px.y = -AUTO_PAN_SPEED_PX_S * dt;
    } else if pos.y > viewport.max.y - AUTO_PAN_MARGIN_PX {
        pan_px.y = AUTO_PAN_SPEED_PX_S * dt;
    }
    if pan_px != Vec2::ZERO {
        ui_state.camera.center_mm.x += (pan_px.x / ui_state.camera.px_per_mm) as f64;
        ui_state.camera.center_mm.y += (pan_px.y / ui_state.camera.px_per_mm) as f64;
        ui.ctx().request_repaint();
    }
}

/// Calcula a matriz de pré-visualização congelada durante operações de transformação.
pub fn compute_preview_transform(interaction: &CanvasInteraction) -> Option<(Transform2D, bool)> {
    match interaction {
        CanvasInteraction::DraggingSelection {
            origin_world,
            cur_world,
            duplicate_on_drop,
            ..
        } => {
            let dx = cur_world.x - origin_world.x;
            let dy = cur_world.y - origin_world.y;
            Some((Transform2D::translate(dx, dy), *duplicate_on_drop))
        }
        CanvasInteraction::ResizingHandle {
            anchor,
            start_bbox,
            cur_world,
            from_center,
            keep_aspect,
        } => {
            let (_, _, _, _, xform) =
                compute_resize_params(*anchor, *start_bbox, *cur_world, *from_center, *keep_aspect);
            Some((xform, false))
        }
        CanvasInteraction::RotatingSelection {
            pivot_mm,
            delta_deg,
            ..
        } => Some((Transform2D::rotate_deg_around(*delta_deg, *pivot_mm), false)),
        CanvasInteraction::SkewingSelection {
            pivot_mm,
            skew_x_deg,
            skew_y_deg,
            ..
        } => Some((
            Transform2D::skew_around(skew_x_deg.to_radians(), skew_y_deg.to_radians(), *pivot_mm),
            false,
        )),
        _ => None,
    }
}

/// Calcula parâmetros de redimensionamento 9-pontos em mm + matriz de prévia congelada.
pub fn compute_resize_params(
    anchor: Anchor9Dto,
    start_bb: BBox2,
    cur_world: Point2,
    from_center: bool,
    keep_aspect: bool,
) -> (Anchor9Dto, Option<f64>, Option<f64>, BBox2, Transform2D) {
    let w0 = start_bb.width().max(0.5);
    let h0 = start_bb.height().max(0.5);
    let center = start_bb.center();

    let (opp, raw_w, raw_h) = if from_center {
        let half_w = match anchor {
            Anchor9Dto::TopCenter | Anchor9Dto::BottomCenter => None,
            _ => Some((cur_world.x - center.x).abs().max(0.25)),
        };
        let half_h = match anchor {
            Anchor9Dto::MidLeft | Anchor9Dto::MidRight => None,
            _ => Some((cur_world.y - center.y).abs().max(0.25)),
        };
        (
            Anchor9Dto::Center,
            half_w.map(|hw| hw * 2.0),
            half_h.map(|hh| hh * 2.0),
        )
    } else {
        let opp = match anchor {
            Anchor9Dto::TopLeft => Anchor9Dto::BottomRight,
            Anchor9Dto::TopCenter => Anchor9Dto::BottomCenter,
            Anchor9Dto::TopRight => Anchor9Dto::BottomLeft,
            Anchor9Dto::MidRight => Anchor9Dto::MidLeft,
            Anchor9Dto::BottomRight => Anchor9Dto::TopLeft,
            Anchor9Dto::BottomCenter => Anchor9Dto::TopCenter,
            Anchor9Dto::BottomLeft => Anchor9Dto::TopRight,
            Anchor9Dto::MidLeft => Anchor9Dto::MidRight,
            Anchor9Dto::Center => Anchor9Dto::Center,
        };
        let (rw, rh) = match anchor {
            Anchor9Dto::TopLeft => (
                Some((start_bb.max_x - cur_world.x).max(0.5)),
                Some((start_bb.max_y - cur_world.y).max(0.5)),
            ),
            Anchor9Dto::BottomLeft => (
                Some((start_bb.max_x - cur_world.x).max(0.5)),
                Some((cur_world.y - start_bb.min_y).max(0.5)),
            ),
            Anchor9Dto::TopRight => (
                Some((cur_world.x - start_bb.min_x).max(0.5)),
                Some((start_bb.max_y - cur_world.y).max(0.5)),
            ),
            Anchor9Dto::BottomRight => (
                Some((cur_world.x - start_bb.min_x).max(0.5)),
                Some((cur_world.y - start_bb.min_y).max(0.5)),
            ),
            Anchor9Dto::MidLeft => (Some((start_bb.max_x - cur_world.x).max(0.5)), None),
            Anchor9Dto::MidRight => (Some((cur_world.x - start_bb.min_x).max(0.5)), None),
            Anchor9Dto::TopCenter => (None, Some((start_bb.max_y - cur_world.y).max(0.5))),
            Anchor9Dto::BottomCenter => (None, Some((cur_world.y - start_bb.min_y).max(0.5))),
            Anchor9Dto::Center => (None, None),
        };
        (opp, rw, rh)
    };

    let (w_mm, h_mm) = if keep_aspect {
        match (raw_w, raw_h) {
            (Some(w), Some(h)) => {
                let s = (w / w0).max(h / h0);
                (Some((w0 * s).max(0.5)), Some((h0 * s).max(0.5)))
            }
            (Some(w), None) => (Some(w), Some((h0 * (w / w0)).max(0.5))),
            (None, Some(h)) => (Some((w0 * (h / h0)).max(0.5)), Some(h)),
            (None, None) => (None, None),
        }
    } else {
        (raw_w, raw_h)
    };

    let sx = w_mm.map(|w| w / w0).unwrap_or(1.0);
    let sy = h_mm.map(|h| h / h0).unwrap_or(1.0);
    let pivot = UiState::anchor_coord(start_bb, opp);
    let xform = Transform2D::scale_around(sx, sy, pivot);
    let min_pt = xform.apply(Point2::new(start_bb.min_x, start_bb.min_y));
    let max_pt = xform.apply(Point2::new(start_bb.max_x, start_bb.max_y));
    let new_bb = BBox2 {
        min_x: min_pt.x.min(max_pt.x),
        min_y: min_pt.y.min(max_pt.y),
        max_x: min_pt.x.max(max_pt.x),
        max_y: min_pt.y.max(max_pt.y),
    };
    (opp, w_mm, h_mm, new_bb, xform)
}

/// Desenha polilinhas já planificadas aplicando transformação opcional em tela.
pub fn draw_flat_polylines(
    painter: &egui::Painter,
    viewport: Rect,
    cam: &CanvasCamera,
    flat: &[(Vec<Point2>, bool)],
    xform: Option<Transform2D>,
    stroke: Stroke,
) {
    for (pts, closed) in flat {
        if pts.len() < 2 {
            continue;
        }
        let mut screen_pts: Vec<Pos2> = pts
            .iter()
            .map(|p| {
                let wp = xform.map(|m| m.apply(*p)).unwrap_or(*p);
                cam.world_to_screen(wp, viewport)
            })
            .collect();
        if *closed && screen_pts.first() != screen_pts.last() {
            if let Some(&first) = screen_pts.first() {
                screen_pts.push(first);
            }
        }
        painter.add(egui::Shape::line(screen_pts, stroke));
    }
}

/// Desenha badge flutuante numérico ao lado do cursor durante operações interativas.
pub fn draw_live_hud(ui: &egui::Ui, painter: &egui::Painter, text: &str) {
    let Some(pos) = ui.input(|i| i.pointer.latest_pos()) else {
        return;
    };
    let pal = theme::from_ui(ui);
    let anchor = Pos2::new(pos.x + 34.0, pos.y + 18.0);
    let badge = Rect::from_min_size(anchor, Vec2::new((text.len() as f32) * 6.4 + 12.0, 19.0));
    painter.rect_filled(badge, 4.0, pal.bg_surface);
    painter.rect_stroke(
        badge,
        4.0,
        Stroke::new(1.0, pal.gold_primary),
        egui::StrokeKind::Inside,
    );
    painter.text(
        badge.center(),
        egui::Align2::CENTER_CENTER,
        text,
        egui::FontId::monospace(10.5),
        pal.gold_hover,
    );
}

/// Despacha início de arrasto para a ferramenta ativa (após filtros de pan, zoom e guias).
pub fn dispatch_drag_started(ctx: &mut ToolInputCtx<'_>, pos: Pos2, raw_world: Point2, snapped: Point2) {
    match ctx.ui_state.active_tool {
        ToolKind::Zoom => nav::start_zoom_drag(ctx, pos),
        ToolKind::Pan => nav::start_pan_drag(ctx, pos),
        ToolKind::NodeEdit => {
            // Na `F10` a alça azul de Arco/Setor tem prioridade sobre nós e marquee.
            if !shapes_core::start_arc_handle_drag(ctx, pos)
                && !bspline::start_cv_drag(ctx, pos)
                && !glyph::start_drag(ctx, pos)
                && !corner_round::start_drag(ctx, pos)
            {
                node_edit::start_drag(ctx, pos, snapped);
            }
        }
        ToolKind::Bezier | ToolKind::Pen | ToolKind::Freehand | ToolKind::Line => {
            curves::start_drag(ctx, pos, snapped)
        }
        ToolKind::BSpline => bspline::start_drag(ctx, pos, raw_world, snapped),
        ToolKind::Select => {
            if !glyph::start_drag(ctx, pos) {
                pick::start_drag(ctx, pos, raw_world);
            }
        }
        ToolKind::SmartDim => smart_dim::start_drag(ctx, raw_world),
        t if shapes_core::is_shape_core_tool(t) => shapes_core::start_drag(ctx, pos, snapped),
        _ => {
            if !glyph::start_drag(ctx, pos) {
                creators::start_shape_drag(ctx, snapped);
            }
        }
    }
}

/// Despacha continuação de arrasto conforme a interação ativa.
pub fn dispatch_dragged(ctx: &mut ToolInputCtx<'_>, pos: Pos2, raw_world: Point2) {
    apply_auto_pan(ctx.ui, ctx.viewport, ctx.ui_state, pos);

    match ctx.ui_state.interaction.clone() {
        CanvasInteraction::Panning { .. } => nav::drag_pan(ctx, pos),
        CanvasInteraction::ZoomBox { .. } => nav::drag_zoom_box(ctx, pos),
        CanvasInteraction::DraggingSelection { .. }
        | CanvasInteraction::ResizingHandle { .. }
        | CanvasInteraction::RotatingSelection { .. }
        | CanvasInteraction::SkewingSelection { .. }
        | CanvasInteraction::DraggingPivot { .. }
        | CanvasInteraction::MarqueeSelect { .. } => pick::dragged(ctx, pos, raw_world),
        CanvasInteraction::DraggingNode { .. }
        | CanvasInteraction::DraggingBezierHandle { .. }
        | CanvasInteraction::DraggingCornerHandle { .. }
        | CanvasInteraction::MarqueeNodes { .. }
        | CanvasInteraction::LassoNodes { .. } => node_edit::dragged(ctx, pos, raw_world),
        CanvasInteraction::DrawingShape {
            tool: ToolKind::Line,
            ..
        }
        | CanvasInteraction::DrawingFreehand { .. }
        | CanvasInteraction::DrawingBezier { .. } => {
            curves::dragged(ctx, raw_world);
        }
        CanvasInteraction::DrawingShape { tool, .. } if shapes_core::is_box_tool(tool) => {
            shapes_core::dragged(ctx, raw_world);
        }
        CanvasInteraction::Drawing3PtBase { .. }
        | CanvasInteraction::Picking3Points { .. }
        | CanvasInteraction::DraggingEllipseArc { .. } => {
            shapes_core::dragged(ctx, raw_world);
        }
        CanvasInteraction::DrawingShape { .. } => {
            creators::dragged(ctx, raw_world);
        }
        CanvasInteraction::SmartDimPickedOne { .. } => {
            smart_dim::dragged(ctx, raw_world);
        }
        CanvasInteraction::DrawingBSpline { .. } => bspline::dragged(ctx, raw_world),
        CanvasInteraction::DraggingBSplineCv { .. } => bspline::drag_cv(ctx, raw_world),
        CanvasInteraction::DraggingGlyph { .. } => glyph::dragged(ctx, raw_world),
        CanvasInteraction::DraggingRoundCorner { .. } => corner_round::dragged(ctx, raw_world),
        _ => {}
    }
}

/// Despacha encerramento de arrasto (commit único atômico para Undo).
pub fn dispatch_drag_stopped(ctx: &mut ToolInputCtx<'_>, end_pos: Option<Pos2>) {
    if matches!(
        ctx.ui_state.interaction,
        CanvasInteraction::SmartDimPickedOne { .. }
    ) {
        smart_dim::finish_drag(ctx, end_pos);
        return;
    }
    let finished = std::mem::replace(&mut ctx.ui_state.interaction, CanvasInteraction::Idle);
    match finished {
        CanvasInteraction::Panning { .. } => {
            if let Some(prev) = ctx.ui_state.suspended_interaction.take() {
                ctx.ui_state.interaction = prev;
            }
        }
        CanvasInteraction::ZoomBox { start_screen, cur_screen } => {
            nav::finish_zoom_box(ctx, start_screen, cur_screen);
        }
        CanvasInteraction::DraggingSelection { .. }
        | CanvasInteraction::ResizingHandle { .. }
        | CanvasInteraction::RotatingSelection { .. }
        | CanvasInteraction::SkewingSelection { .. }
        | CanvasInteraction::MarqueeSelect { .. } => pick::finish_interaction(ctx, finished, end_pos),
        CanvasInteraction::DraggingNode { .. }
        | CanvasInteraction::DraggingBezierHandle { .. }
        | CanvasInteraction::DraggingCornerHandle { .. }
        | CanvasInteraction::MarqueeNodes { .. }
        | CanvasInteraction::LassoNodes { .. } => node_edit::finish_interaction(ctx, finished),
        CanvasInteraction::DrawingShape {
            tool: ToolKind::Line,
            ..
        }
        | CanvasInteraction::DrawingFreehand { .. }
        | CanvasInteraction::DrawingBezier { .. } => {
            curves::finish_drag(ctx, finished);
        }
        CanvasInteraction::DrawingShape { tool, .. } if shapes_core::is_box_tool(tool) => {
            shapes_core::finish_interaction(ctx, finished);
        }
        CanvasInteraction::Drawing3PtBase { .. }
        | CanvasInteraction::Picking3Points { .. }
        | CanvasInteraction::DraggingEllipseArc { .. } => {
            shapes_core::finish_interaction(ctx, finished);
        }
        CanvasInteraction::DrawingShape { .. } => {
            creators::finish_interaction(ctx, finished);
        }
        CanvasInteraction::DrawingBSpline { .. } => bspline::finish_drag(ctx, finished),
        CanvasInteraction::DraggingBSplineCv { .. }
        | CanvasInteraction::DraggingGlyph { .. }
        | CanvasInteraction::DraggingRoundCorner { .. } => {
            // Já gravado ao vivo (1 passo de Undo agrupado); volta ao repouso.
        }
        _ => {}
    }
}

/// Despacha clique simples para a ferramenta ativa.
pub fn dispatch_clicked(ctx: &mut ToolInputCtx<'_>, pos: Pos2, raw_world: Point2, snapped: Point2) {
    match ctx.ui_state.active_tool {
        ToolKind::Zoom => nav::zoom_click(ctx, pos),
        ToolKind::Measure => nav::measure_click(ctx, snapped),
        ToolKind::Select => pick::clicked(ctx, raw_world),
        ToolKind::NodeEdit => {
            if !bspline::f10_clicked(ctx, pos) {
                node_edit::clicked(ctx, pos, raw_world);
            }
        }
        ToolKind::BSpline => bspline::clicked(ctx, pos, snapped),
        ToolKind::SmartDim => smart_dim::clicked(ctx, raw_world),
        ToolKind::Bezier | ToolKind::Pen | ToolKind::Line => curves::clicked(ctx, pos, snapped),
        t if shapes_core::is_shape_core_tool(t) => shapes_core::clicked(ctx, raw_world, snapped),
        _ => creators::clicked(ctx, snapped),
    }
}

/// Despacha duplo clique contextual (Pick → `F10`, `F10` → inserir/excluir nó em `t` exato).
pub fn dispatch_double_clicked(ctx: &mut ToolInputCtx<'_>, pos: Pos2, raw_world: Point2) -> bool {
    match ctx.ui_state.active_tool {
        ToolKind::Select => pick::double_clicked(ctx, raw_world),
        ToolKind::NodeEdit => node_edit::double_clicked(ctx, pos, raw_world),
        ToolKind::Bezier | ToolKind::Pen => curves::double_clicked(ctx),
        ToolKind::BSpline => bspline::double_clicked(ctx),
        _ => false,
    }
}

/// Despacha menu de contexto por ferramenta ativa (priorizando cotas sob hover/seleção).
pub fn dispatch_context_menu(response: &egui::Response, app: &mut AppState, ui_state: &mut UiState) {
    if !matches!(ui_state.interaction, CanvasInteraction::Idle) {
        return;
    }
    if ui_state.active_tool != ToolKind::Select {
        if let Some(dim_id) = ui_state.hovered_dim_id.or(ui_state.selected_dim_id) {
            response.context_menu(|ui| {
                draw_dimension_context_items(ui, app, ui_state, dim_id);
            });
            return;
        }
    }
    match ui_state.active_tool {
        ToolKind::Select => pick::context_menu(response, app, ui_state),
        ToolKind::NodeEdit => node_edit::context_menu(response, app, ui_state),
        ToolKind::Zoom => nav::zoom_context_menu(response, app, ui_state),
        _ => {}
    }
}

/// Itens de menu contextual compartilhados para edição e exclusão de uma cota.
pub fn draw_dimension_context_items(
    ui: &mut egui::Ui,
    app: &mut AppState,
    ui_state: &mut UiState,
    dim_id: u64,
) {
    let Some(dim) = app
        .active_tab()
        .dimensions
        .iter()
        .find(|d| d.id == dim_id)
        .cloned()
    else {
        return;
    };
    if ui.button("Editar Valor da Cota...").clicked() {
        let pos = ui
            .input(|i| i.pointer.latest_pos())
            .unwrap_or_else(|| Pos2::new(400.0, 300.0));
        ui_state.selected_dim_id = Some(dim_id);
        ui_state.inline_dim_edit = Some((dim_id, dim.target_expr.clone(), pos));
        ui.close();
    }
    let ref_lbl = if dim.reference_only {
        "Tornar Cota Paramétrica (Dirigida)"
    } else {
        "Marcar Apenas Referência (Ref)"
    };
    if ui.button(ref_lbl).clicked() {
        let _ = app.upsert_canvas_dimension(bw_app::UpsertCanvasDimReq {
            id: Some(dim_id),
            kind: dim.kind,
            a: dim.a,
            b: dim.b,
            target_expr: dim.target_expr,
            offset_pt: dim.offset_pt,
            reference_only: Some(!dim.reference_only),
        });
        ui.close();
    }
    if ui.button("Excluir Cota  (Del)").clicked() {
        let mut to_del = ui_state.collect_selected_dim_ids();
        if !to_del.contains(&dim_id) {
            to_del.push(dim_id);
        }
        app.delete_canvas_dimensions(&to_del);
        ui_state.clear_dim_selection();
        if ui_state.hovered_dim_id == Some(dim_id) {
            ui_state.hovered_dim_id = None;
        }
        ui_state.inline_dim_edit = None;
        ui.close();
    }
    if app.active_tab().dimensions.len() >= 2 && ui.button("Selecionar Todas as Cotas").clicked() {
        let dims = app.active_tab().dimensions.clone();
        ui_state.select_all_dims(&dims);
        ui_state.selected_ids.clear();
        ui.close();
    }
}

/// Desenha overlays transitórios da interação atual (marquee, guias, preview de formas, HUD).
pub fn draw_tool_interaction_overlay(
    ui: &egui::Ui,
    painter: &egui::Painter,
    viewport: Rect,
    app: &AppState,
    ui_state: &UiState,
) {
    let f = ui_state.unit_mode.factor();
    let u = ui_state.unit_mode.label();
    let alt_down = ui.input(|i| i.modifiers.alt);

    match &ui_state.interaction {
        CanvasInteraction::ZoomBox { .. } => nav::draw_zoom_overlay(painter, ui_state),
        CanvasInteraction::MarqueeSelect { .. }
        | CanvasInteraction::DraggingSelection { .. }
        | CanvasInteraction::ResizingHandle { .. }
        | CanvasInteraction::RotatingSelection { .. }
        | CanvasInteraction::SkewingSelection { .. } => {
            pick::draw_interaction_overlay(ui, painter, ui_state, alt_down, f, u);
        }
        CanvasInteraction::MarqueeNodes { .. }
        | CanvasInteraction::LassoNodes { .. }
        | CanvasInteraction::DraggingCornerHandle { .. }
        | CanvasInteraction::DraggingNode { .. } => {
            node_edit::draw_interaction_overlay(ui, painter, ui_state, f, u);
        }
        CanvasInteraction::DrawingShape {
            tool: ToolKind::Line,
            ..
        }
        | CanvasInteraction::DrawingFreehand { .. }
        | CanvasInteraction::DrawingBezier { .. } => {
            curves::draw_overlay(ui, painter, viewport, app, ui_state, f, u);
        }
        CanvasInteraction::DrawingShape { tool, .. } if shapes_core::is_box_tool(*tool) => {
            shapes_core::draw_overlay(ui, painter, viewport, ui_state, f, u);
        }
        CanvasInteraction::Drawing3PtBase { .. }
        | CanvasInteraction::Picking3Points { .. }
        | CanvasInteraction::DraggingEllipseArc { .. } => {
            shapes_core::draw_overlay(ui, painter, viewport, ui_state, f, u);
        }
        CanvasInteraction::DrawingShape { .. } => {
            creators::draw_interaction_overlay(ui, painter, viewport, app, ui_state, f, u);
        }
        CanvasInteraction::SmartDimPickedOne { .. }
        | CanvasInteraction::SmartDimPickedTwo { .. } => {
            smart_dim::draw_overlay(ui, painter, viewport, app, ui_state, f, u);
        }
        CanvasInteraction::DrawingBSpline { .. } => {
            bspline::draw_overlay(ui, painter, viewport, app, ui_state);
        }
        CanvasInteraction::DraggingGlyph { .. } => glyph::draw_drag_hud(ui, painter, app, ui_state),
        CanvasInteraction::DraggingRoundCorner { .. } => {
            corner_round::draw_drag_hud(ui, painter, app, ui_state);
        }
        _ => {
            if matches!(ui_state.active_tool, ToolKind::Bezier | ToolKind::Pen) {
                curves::draw_overlay(ui, painter, viewport, app, ui_state, f, u);
            } else if ui_state.active_tool == ToolKind::SmartDim {
                smart_dim::draw_overlay(ui, painter, viewport, app, ui_state, f, u);
            }
        }
    }
}

/// Resolve o cursor dinâmico do sistema conforme estado/hover da ferramenta ativa.
pub fn resolve_tool_cursor(
    ui: &egui::Ui,
    response: &egui::Response,
    viewport: Rect,
    app: &AppState,
    ui_state: &UiState,
) -> CursorIcon {
    match &ui_state.interaction {
        CanvasInteraction::Panning { .. } => CursorIcon::Grabbing,
        CanvasInteraction::DraggingSelection { duplicate_on_drop, .. } => {
            if *duplicate_on_drop {
                CursorIcon::Copy
            } else {
                CursorIcon::Grabbing
            }
        }
        CanvasInteraction::ResizingHandle { anchor, .. } => pick::cursor_for_handle(*anchor),
        CanvasInteraction::RotatingSelection { .. } | CanvasInteraction::SkewingSelection { .. } => {
            CursorIcon::PointingHand
        }
        CanvasInteraction::DraggingNode { .. }
        | CanvasInteraction::DraggingBezierHandle { .. }
        | CanvasInteraction::DraggingCornerHandle { .. }
        | CanvasInteraction::DraggingEllipseArc { .. }
        | CanvasInteraction::DraggingBSplineCv { .. }
        | CanvasInteraction::DraggingGlyph { .. }
        | CanvasInteraction::DraggingRoundCorner { .. } => CursorIcon::Grabbing,
        CanvasInteraction::MarqueeNodes { .. } | CanvasInteraction::LassoNodes { .. } => {
            CursorIcon::Crosshair
        }
        CanvasInteraction::MarqueeSelect { .. } if ui.input(|i| i.pointer.secondary_down()) => {
            CursorIcon::Move
        }
        CanvasInteraction::Idle => {
            if let Some(pos) = response.hover_pos() {
                if let Some(c) = shapes_core::arc_hover_cursor(app, ui_state, viewport, pos) {
                    return c;
                }
                if let Some(c) = bspline::hover_cursor(app, ui_state, viewport, pos) {
                    return c;
                }
                if let Some(c) = corner_round::hover_cursor(app, ui_state, viewport, pos) {
                    return c;
                }
                if let Some(c) = glyph::hover_cursor(app, ui_state, viewport, pos) {
                    return c;
                }
                if ui_state.active_tool == ToolKind::Select {
                    return pick::hover_cursor(pos, viewport, app, ui_state);
                }
                if ui_state.active_tool == ToolKind::NodeEdit {
                    return node_edit::hover_cursor(pos, viewport, app, ui_state);
                }
            }
            match ui_state.active_tool {
                ToolKind::Pan => CursorIcon::Grab,
                ToolKind::Zoom => {
                    if ui.input(|i| i.modifiers.shift) {
                        CursorIcon::ZoomOut
                    } else {
                        CursorIcon::ZoomIn
                    }
                }
                ToolKind::NodeEdit => CursorIcon::PointingHand,
                ToolKind::SmartDim => smart_dim::cursor_icon(),
                ToolKind::Text => CursorIcon::Text,
                ToolKind::Select => CursorIcon::Default,
                _ => CursorIcon::Crosshair,
            }
        }
        _ => CursorIcon::Crosshair,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bw_cad::{group_entities, Path2D};

    #[test]
    fn expand_group_selection_returns_siblings_or_single_child_with_ctrl() {
        let mut doc = Document::new("Grp", 1000.0, 600.0);
        let e1 = doc.add_entity(
            0,
            Path2D::rectangle(0.0, 0.0, 20.0, 20.0, 0.0).expect("r1"),
            None,
        );
        let e2 = doc.add_entity(
            0,
            Path2D::rectangle(30.0, 0.0, 20.0, 20.0, 0.0).expect("r2"),
            None,
        );
        let e3 = doc.add_entity(
            0,
            Path2D::rectangle(70.0, 0.0, 20.0, 20.0, 0.0).expect("r3"),
            None,
        );
        group_entities(&mut doc, &[e1, e2]).expect("grouped");

        let whole = expand_group_selection(&doc, e1, false);
        assert_eq!(whole, vec![e1, e2]);
        let child = expand_group_selection(&doc, e1, true);
        assert_eq!(child, vec![e1]);
        assert_eq!(expand_group_selection(&doc, e3, false), vec![e3]);
    }

    #[test]
    fn hit_test_entities_stack_orders_overlapping_shapes_for_dig_through() {
        let mut doc = Document::new("Stack", 1000.0, 600.0);
        let outer = doc.add_entity(
            0,
            Path2D::rectangle(0.0, 0.0, 100.0, 100.0, 0.0).expect("outer"),
            None,
        );
        let inner = doc.add_entity(
            0,
            Path2D::rectangle(20.0, 20.0, 40.0, 40.0, 0.0).expect("inner"),
            None,
        );
        // Point inside both rectangles: smaller area (`inner`) must come first, then `outer`.
        let stack = hit_test_entities_stack(&doc.entities, Point2::new(40.0, 40.0), 1.0);
        assert_eq!(stack, vec![inner, outer]);

        // Wireframe normal hit-test inside empty interior of `outer` (>11.5 px from all edges) must NOT hijack `outer`
        assert_eq!(hit_test_entity(&doc.entities, Point2::new(80.0, 80.0), 1.0), None);
        // Clicking near (~8 px from) the border of `inner` selects `inner` with comfortable tolerance
        assert_eq!(
            hit_test_entity(&doc.entities, Point2::new(12.0, 35.0), 1.0),
            Some(inner)
        );
    }

    #[test]
    fn directional_marquee_distinguishes_window_vs_crossing() {
        let sel = BBox2 {
            min_x: 10.0,
            min_y: 10.0,
            max_x: 50.0,
            max_y: 50.0,
        };
        let inside = BBox2 {
            min_x: 15.0,
            min_y: 15.0,
            max_x: 35.0,
            max_y: 35.0,
        };
        let touching = BBox2 {
            min_x: 0.0,
            min_y: 20.0,
            max_x: 20.0,
            max_y: 40.0,
        };
        // Window (Esq -> Dir, crossing = false): only completely enclosed shapes match
        assert!(marquee_matches_bbox(inside, sel, false));
        assert!(!marquee_matches_bbox(touching, sel, false));
        // Crossing (Dir -> Esq, crossing = true): touching shapes also match
        assert!(marquee_matches_bbox(inside, sel, true));
        assert!(marquee_matches_bbox(touching, sel, true));
    }

    #[test]
    fn crossing_marquee_inside_hollow_outer_rect_does_not_select_outer() {
        let mut doc = Document::new("Hollow", 1000.0, 600.0);
        let outer_id = doc.add_entity(
            0,
            Path2D::rectangle(0.0, 0.0, 200.0, 150.0, 0.0).expect("outer"),
            None,
        );
        let inner_id = doc.add_entity(
            0,
            Path2D::rectangle(70.0, 50.0, 40.0, 40.0, 0.0).expect("inner"),
            None,
        );
        let outer = doc.entity(outer_id).expect("outer");
        let inner = doc.entity(inner_id).expect("inner");
        let outer_bb = outer.path.bbox(0.1).expect("outer bb");
        let inner_bb = inner.path.bbox(0.1).expect("inner bb");

        // Caixa R->L inteiramente dentro do vão livre de `outer`, tocando `inner`
        let sel_inside_hollow = BBox2 {
            min_x: 60.0,
            min_y: 40.0,
            max_x: 120.0,
            max_y: 100.0,
        };
        assert!(!marquee_matches_entity(outer, outer_bb, sel_inside_hollow, true));
        assert!(marquee_matches_entity(inner, inner_bb, sel_inside_hollow, true));

        // Caixa R->L cruzando a borda esquerda de `outer`
        let sel_touching_outer = BBox2 {
            min_x: -10.0,
            min_y: 40.0,
            max_x: 20.0,
            max_y: 80.0,
        };
        assert!(marquee_matches_entity(outer, outer_bb, sel_touching_outer, true));
    }
}
