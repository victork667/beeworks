//! Ferramenta Forma / Editor de Nós Bézier (`F10`).

use super::{apply_magnetic_snap, draw_live_hud, ToolInputCtx};
use crate::theme;
use crate::ui_state::{CanvasInteraction, ToastLevel, UiState};
use bw_app::{
    AppState, ApplyNodeBatchReq, CommitNodeEditReq, CornerRadiiStyledReq, MoveNodesEditedReq,
    NodeBatchOp, NodeEditOp, NodeTopologyOp, NodeTopologyReq, SnapJoinEndpointReq,
};
use bw_cad::{point_in_polygon, BBox2, NodeMirrorAxis, NodeType, Point2};
use eframe::egui::{self, CursorIcon, Pos2, Rect, Stroke, Vec2};

fn active_entity_nodes(ui_state: &UiState, entity_id: u64) -> Vec<(usize, usize)> {
    if ui_state.selected_nodes.is_empty() {
        ui_state
            .selected_node
            .filter(|&(id, _, _)| id == entity_id)
            .map(|(_, sp, ni)| vec![(sp, ni)])
            .unwrap_or_default()
    } else {
        ui_state
            .selected_nodes
            .iter()
            .filter(|&&(id, _, _)| id == entity_id)
            .map(|&(_, sp, ni)| (sp, ni))
            .collect()
    }
}

fn find_snap_join_endpoint(
    ui_state: &UiState,
    viewport: Rect,
    app: &AppState,
    entity_id: u64,
    origin_world: Point2,
    cur_world: Point2,
) -> Option<(usize, usize, Point2, Point2)> {
    let pairs = active_entity_nodes(ui_state, entity_id);
    if pairs.len() != 1 {
        return None;
    }
    let (sp_idx, node_idx) = pairs[0];
    let ent = app.active_tab().doc.entity(entity_id)?;
    let sp = ent.path.subpaths.get(sp_idx)?;
    if sp.closed || sp.nodes.len() < 3 {
        return None;
    }
    if node_idx != 0 && node_idx + 1 != sp.nodes.len() {
        return None;
    }
    let opp_idx = if node_idx == 0 {
        sp.nodes.len() - 1
    } else {
        0
    };
    let node_pos = sp.nodes[node_idx].pos;
    let opp_pos = sp.nodes[opp_idx].pos;
    let dx = cur_world.x - origin_world.x;
    let dy = cur_world.y - origin_world.y;
    let moved_pos = Point2::new(node_pos.x + dx, node_pos.y + dy);
    let dist_px = ui_state
        .camera
        .world_to_screen(moved_pos, viewport)
        .distance(ui_state.camera.world_to_screen(opp_pos, viewport));
    if dist_px <= 14.0 {
        let locked_cur = Point2::new(
            origin_world.x + (opp_pos.x - node_pos.x),
            origin_world.y + (opp_pos.y - node_pos.y),
        );
        Some((sp_idx, node_idx, opp_pos, locked_cur))
    } else {
        None
    }
}

/// Cursor contextual da ferramenta Forma (`F10`) ao pairar no canvas.
pub fn hover_cursor(pos: Pos2, viewport: Rect, app: &AppState, ui_state: &UiState) -> CursorIcon {
    let Some(&ent_id) = ui_state.selected_ids.first() else {
        return CursorIcon::Default;
    };
    let Some(ent) = app.active_tab().doc.entity(ent_id) else {
        return CursorIcon::Default;
    };
    if let Some(radii) = ent.corner_radii {
        if let Some(bb) = ent.path.bbox(0.05) {
            let max_r = (bb.width().min(bb.height()) * 0.5).max(1.0);
            for hp in rect_corner_handle_world_positions(bb, radii, max_r) {
                if ui_state.camera.world_to_screen(hp, viewport).distance(pos) <= 11.5 {
                    return CursorIcon::Grab;
                }
            }
        }
    }
    for sp in &ent.path.subpaths {
        for node in &sp.nodes {
            if let Some(h) = node.handle_out.or(node.handle_in) {
                if ui_state.camera.world_to_screen(h, viewport).distance(pos) <= 11.0 {
                    return CursorIcon::Grab;
                }
            }
            if let Some(h) = node.handle_in {
                if ui_state.camera.world_to_screen(h, viewport).distance(pos) <= 11.0 {
                    return CursorIcon::Grab;
                }
            }
            if ui_state.camera.world_to_screen(node.pos, viewport).distance(pos) <= 12.0 {
                return CursorIcon::Grab;
            }
        }
    }
    let world = ui_state.camera.screen_to_world(pos, viewport);
    let tol_mm = (10.0 / ui_state.camera.px_per_mm).max(1.0) as f64;
    if let Some((_, _, dist, _, _)) = ent.path.nearest_segment(world) {
        if dist <= tol_mm {
            return CursorIcon::Crosshair;
        }
    }
    CursorIcon::PointingHand
}

pub fn rect_corner_handle_world_positions(
    bb: BBox2,
    radii: [f64; 4],
    max_r: f64,
) -> [Point2; 4] {
    let inset = |r: f64| r.clamp(3.0, max_r * 0.9);
    [
        Point2::new(bb.min_x + inset(radii[0]), bb.min_y + inset(radii[0])),
        Point2::new(bb.max_x - inset(radii[1]), bb.min_y + inset(radii[1])),
        Point2::new(bb.max_x - inset(radii[2]), bb.max_y - inset(radii[2])),
        Point2::new(bb.min_x + inset(radii[3]), bb.max_y - inset(radii[3])),
    ]
}

pub fn start_drag(ctx: &mut ToolInputCtx<'_>, pos: Pos2, world: Point2) {
    let Some(&ent_id) = ctx.ui_state.selected_ids.first() else {
        return;
    };
    let Some(ent) = ctx.app.active_tab().doc.entity(ent_id) else {
        return;
    };

    if let Some(radii) = ent.corner_radii {
        if let Some(bb) = ent.path.bbox(0.05) {
            let max_r = (bb.width().min(bb.height()) * 0.5).max(1.0);
            for (c_idx, hp) in rect_corner_handle_world_positions(bb, radii, max_r)
                .into_iter()
                .enumerate()
            {
                if ctx
                    .ui_state
                    .camera
                    .world_to_screen(hp, ctx.viewport)
                    .distance(pos)
                    <= 11.5
                {
                    ctx.ui_state.interaction = CanvasInteraction::DraggingCornerHandle {
                        entity_id: ent_id,
                        corner_idx: c_idx,
                        start_radii: radii,
                        cur_radii: radii,
                        style: ent.corner_style,
                    };
                    return;
                }
            }
        }
    }

    for (sp_idx, sp) in ent.path.subpaths.iter().enumerate() {
        for (n_idx, node) in sp.nodes.iter().enumerate() {
            if let Some(h_out) = node.handle_out {
                if ctx
                    .ui_state
                    .camera
                    .world_to_screen(h_out, ctx.viewport)
                    .distance(pos)
                    <= 11.0
                {
                    ctx.ui_state.selected_node = Some((ent_id, sp_idx, n_idx));
                    ctx.ui_state.interaction = CanvasInteraction::DraggingBezierHandle {
                        entity_id: ent_id,
                        subpath_idx: sp_idx,
                        node_idx: n_idx,
                        is_out: true,
                        cur_pos: h_out,
                    };
                    return;
                }
            }
            if let Some(h_in) = node.handle_in {
                if ctx
                    .ui_state
                    .camera
                    .world_to_screen(h_in, ctx.viewport)
                    .distance(pos)
                    <= 11.0
                {
                    ctx.ui_state.selected_node = Some((ent_id, sp_idx, n_idx));
                    ctx.ui_state.interaction = CanvasInteraction::DraggingBezierHandle {
                        entity_id: ent_id,
                        subpath_idx: sp_idx,
                        node_idx: n_idx,
                        is_out: false,
                        cur_pos: h_in,
                    };
                    return;
                }
            }
            if ctx
                .ui_state
                .camera
                .world_to_screen(node.pos, ctx.viewport)
                .distance(pos)
                <= 12.0
            {
                let key = (ent_id, sp_idx, n_idx);
                if !ctx.ui_state.selected_nodes.contains(&key) {
                    if ctx.shift_down {
                        ctx.ui_state.selected_nodes.push(key);
                    } else {
                        ctx.ui_state.selected_nodes = vec![key];
                    }
                }
                ctx.ui_state.selected_node = Some(key);
                ctx.ui_state.interaction = CanvasInteraction::DraggingNode {
                    entity_id: ent_id,
                    origin_world: node.pos,
                    cur_world: world,
                    snap_join_pt: None,
                };
                return;
            }
        }
    }

    if ctx.alt_down {
        ctx.ui_state.interaction = CanvasInteraction::LassoNodes {
            points: vec![pos],
        };
    } else {
        ctx.ui_state.interaction = CanvasInteraction::MarqueeNodes {
            start_screen: pos,
            cur_screen: pos,
        };
    }
}

pub fn dragged(ctx: &mut ToolInputCtx<'_>, pos: Pos2, raw_world: Point2) {
    match ctx.ui_state.interaction.clone() {
        CanvasInteraction::DraggingNode {
            entity_id,
            origin_world,
            ..
        } => {
            let snapped = apply_magnetic_snap(raw_world, ctx.app, ctx.ui_state, None);
            let snap_join =
                find_snap_join_endpoint(ctx.ui_state, ctx.viewport, ctx.app, entity_id, origin_world, snapped);
            let (final_cur, snap_join_pt) = match snap_join {
                Some((_, _, opp_pos, locked_cur)) => (locked_cur, Some(opp_pos)),
                None => (snapped, None),
            };
            ctx.ui_state.interaction = CanvasInteraction::DraggingNode {
                entity_id,
                origin_world,
                cur_world: final_cur,
                snap_join_pt,
            };
        }
        CanvasInteraction::DraggingBezierHandle {
            entity_id,
            subpath_idx,
            node_idx,
            is_out,
            ..
        } => {
            let snapped = apply_magnetic_snap(raw_world, ctx.app, ctx.ui_state, None);
            ctx.ui_state.interaction = CanvasInteraction::DraggingBezierHandle {
                entity_id,
                subpath_idx,
                node_idx,
                is_out,
                cur_pos: snapped,
            };
        }
        CanvasInteraction::DraggingCornerHandle {
            entity_id,
            corner_idx,
            start_radii,
            style,
            ..
        } => {
            if let Some(bb) = ctx
                .app
                .active_tab()
                .doc
                .entity(entity_id)
                .and_then(|e| e.path.bbox(0.05))
            {
                let max_r = (bb.width().min(bb.height()) * 0.5).max(0.5);
                let (cx, cy) = match corner_idx {
                    0 => ((raw_world.x - bb.min_x), (raw_world.y - bb.min_y)),
                    1 => ((bb.max_x - raw_world.x), (raw_world.y - bb.min_y)),
                    2 => ((bb.max_x - raw_world.x), (bb.max_y - raw_world.y)),
                    _ => ((raw_world.x - bb.min_x), (bb.max_y - raw_world.y)),
                };
                let r_val = cx.min(cy).clamp(0.0, max_r);
                let next_r = if ctx.ctrl_down {
                    let mut arr = start_radii;
                    arr[corner_idx] = r_val;
                    arr
                } else {
                    // CorelDRAW delta mode: shifts all 4 corners equally preserving existing differences
                    let delta = r_val - start_radii[corner_idx];
                    start_radii.map(|s| (s + delta).clamp(0.0, max_r))
                };
                ctx.ui_state.interaction = CanvasInteraction::DraggingCornerHandle {
                    entity_id,
                    corner_idx,
                    start_radii,
                    cur_radii: next_r,
                    style,
                };
            }
        }
        CanvasInteraction::MarqueeNodes { start_screen, .. } => {
            ctx.ui_state.interaction = CanvasInteraction::MarqueeNodes {
                start_screen,
                cur_screen: pos,
            };
        }
        CanvasInteraction::LassoNodes { mut points } => {
            if points
                .last()
                .map(|last| last.distance(pos) >= 4.0)
                .unwrap_or(true)
            {
                points.push(pos);
            }
            ctx.ui_state.interaction = CanvasInteraction::LassoNodes { points };
        }
        _ => {}
    }
}

pub fn finish_interaction(ctx: &mut ToolInputCtx<'_>, finished: CanvasInteraction) {
    match finished {
        CanvasInteraction::DraggingNode {
            entity_id,
            origin_world,
            cur_world,
            snap_join_pt,
        } => {
            let dx = cur_world.x - origin_world.x;
            let dy = cur_world.y - origin_world.y;
            let pairs = active_entity_nodes(ctx.ui_state, entity_id);
            if snap_join_pt.is_some() && pairs.len() == 1 {
                let (sp_idx, n_idx) = pairs[0];
                let snap_tol_mm = ((16.0 / ctx.ui_state.camera.px_per_mm) as f64).max(1.5);
                if ctx
                    .app
                    .snap_join_endpoint(SnapJoinEndpointReq {
                        entity_id,
                        subpath_idx: sp_idx,
                        node_idx: n_idx,
                        dx,
                        dy,
                        snap_tol_mm,
                    })
                    .is_ok()
                {
                    ctx.ui_state.selected_nodes.clear();
                    ctx.ui_state.selected_node = Some((entity_id, sp_idx, 0));
                    ctx.ui_state.notify(
                        ToastLevel::Info,
                        "Contorno fechado automaticamente (SnapToJoin).",
                    );
                    return;
                }
            }
            if (dx.abs() > 1e-4 || dy.abs() > 1e-4) && !pairs.is_empty() {
                let _ = ctx.app.move_nodes_edited(MoveNodesEditedReq {
                    entity_id,
                    nodes: pairs,
                    dx,
                    dy,
                    mirror: ctx.ui_state.node_mirror_axis,
                    elastic: ctx.ui_state.node_elastic_mode,
                });
            }
        }
        CanvasInteraction::DraggingBezierHandle {
            entity_id,
            subpath_idx,
            node_idx,
            is_out,
            cur_pos,
        } => {
            let edit = if ctx.ui_state.node_mirror_axis != NodeMirrorAxis::None {
                NodeEditOp::MoveHandleMirror {
                    subpath_idx,
                    node_idx,
                    is_out,
                    new_pos: cur_pos,
                    mirror: ctx.ui_state.node_mirror_axis,
                }
            } else {
                NodeEditOp::MoveHandle {
                    subpath_idx,
                    node_idx,
                    is_out,
                    new_pos: cur_pos,
                }
            };
            let _ = ctx.app.commit_node_edit(CommitNodeEditReq { entity_id, edit });
        }
        CanvasInteraction::DraggingCornerHandle {
            entity_id,
            cur_radii,
            style,
            ..
        } => {
            let _ = ctx.app.apply_corner_radii_styled(CornerRadiiStyledReq {
                ids: vec![entity_id],
                radii: cur_radii,
                style,
            });
            ctx.ui_state.prop_buf.synced_hash = u64::MAX;
        }
        CanvasInteraction::MarqueeNodes {
            start_screen,
            cur_screen,
        } => {
            if let Some(&ent_id) = ctx.ui_state.selected_ids.first() {
                if let Some(ent) = ctx.app.active_tab().doc.entity(ent_id) {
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
                    if !ctx.shift_down {
                        ctx.ui_state.selected_nodes.clear();
                    }
                    for (sp_idx, sp) in ent.path.subpaths.iter().enumerate() {
                        for (n_idx, n) in sp.nodes.iter().enumerate() {
                            if bb.contains_point(n.pos) {
                                let key = (ent_id, sp_idx, n_idx);
                                if !ctx.ui_state.selected_nodes.contains(&key) {
                                    ctx.ui_state.selected_nodes.push(key);
                                }
                            }
                        }
                    }
                    ctx.ui_state.selected_node = ctx.ui_state.selected_nodes.last().copied();
                }
            }
        }
        CanvasInteraction::LassoNodes { points } if points.len() >= 3 => {
            if let Some(&ent_id) = ctx.ui_state.selected_ids.first() {
                if let Some(ent) = ctx.app.active_tab().doc.entity(ent_id) {
                    let poly_world: Vec<Point2> = points
                        .iter()
                        .map(|p| ctx.ui_state.camera.screen_to_world(*p, ctx.viewport))
                        .collect();
                    if !ctx.shift_down {
                        ctx.ui_state.selected_nodes.clear();
                    }
                    for (sp_idx, sp) in ent.path.subpaths.iter().enumerate() {
                        for (n_idx, n) in sp.nodes.iter().enumerate() {
                            if point_in_polygon(n.pos, &poly_world) {
                                let key = (ent_id, sp_idx, n_idx);
                                if !ctx.ui_state.selected_nodes.contains(&key) {
                                    ctx.ui_state.selected_nodes.push(key);
                                }
                            }
                        }
                    }
                    ctx.ui_state.selected_node = ctx.ui_state.selected_nodes.last().copied();
                }
            }
        }
        _ => {}
    }
}

pub fn clicked(ctx: &mut ToolInputCtx<'_>, pos: Pos2, raw_world: Point2) {
    let Some(&ent_id) = ctx.ui_state.selected_ids.first() else {
        return;
    };
    let Some(ent) = ctx.app.active_tab().doc.entity(ent_id) else {
        return;
    };
    for (sp_idx, sp) in ent.path.subpaths.iter().enumerate() {
        for (n_idx, node) in sp.nodes.iter().enumerate() {
            if ctx
                .ui_state
                .camera
                .world_to_screen(node.pos, ctx.viewport)
                .distance(pos)
                <= 12.0
            {
                let key = (ent_id, sp_idx, n_idx);
                if ctx.shift_down {
                    if let Some(p) = ctx.ui_state.selected_nodes.iter().position(|&k| k == key) {
                        ctx.ui_state.selected_nodes.remove(p);
                    } else {
                        ctx.ui_state.selected_nodes.push(key);
                    }
                } else {
                    ctx.ui_state.selected_nodes = vec![key];
                }
                ctx.ui_state.selected_node = ctx.ui_state.selected_nodes.last().copied();
                ctx.ui_state.selected_seg = None;
                return;
            }
        }
    }
    let tol_mm = (11.5 / ctx.ui_state.camera.px_per_mm).max(1.2) as f64;
    if let Some((sp_idx, seg_idx, dist, _, _)) = ent.path.nearest_segment(raw_world) {
        if dist <= tol_mm {
            ctx.ui_state.selected_seg = Some((ent_id, sp_idx, seg_idx));
            if !ctx.shift_down {
                ctx.ui_state.selected_nodes.clear();
                ctx.ui_state.selected_node = None;
            }
            return;
        }
    }
    if !ctx.shift_down {
        ctx.ui_state.selected_nodes.clear();
        ctx.ui_state.selected_node = None;
        ctx.ui_state.selected_seg = None;
    }
}

pub fn double_clicked(ctx: &mut ToolInputCtx<'_>, pos: Pos2, raw_world: Point2) -> bool {
    let Some(&ent_id) = ctx.ui_state.selected_ids.first() else {
        return false;
    };
    let Some(ent) = ctx.app.active_tab().doc.entity(ent_id).cloned() else {
        return false;
    };
    for (sp_idx, sp) in ent.path.subpaths.iter().enumerate() {
        for (n_idx, n) in sp.nodes.iter().enumerate() {
            if ctx
                .ui_state
                .camera
                .world_to_screen(n.pos, ctx.viewport)
                .distance(pos)
                <= 8.0
            {
                let _ = ctx.app.commit_node_edit(CommitNodeEditReq {
                    entity_id: ent_id,
                    edit: NodeEditOp::DeleteNode {
                        subpath_idx: sp_idx,
                        node_idx: n_idx,
                    },
                });
                ctx.ui_state
                    .selected_nodes
                    .retain(|&k| k != (ent_id, sp_idx, n_idx));
                ctx.ui_state.selected_node = ctx.ui_state.selected_nodes.last().copied();
                return true;
            }
        }
    }
    let tol_mm = (11.5 / ctx.ui_state.camera.px_per_mm).max(1.2) as f64;
    if let Some((sp_idx, seg_idx, dist, _, t)) = ent.path.nearest_segment(raw_world) {
        if dist <= tol_mm {
            let _ = ctx.app.commit_node_edit(CommitNodeEditReq {
                entity_id: ent_id,
                edit: NodeEditOp::InsertNode {
                    subpath_idx: sp_idx,
                    seg_idx,
                    t,
                },
            });
            return true;
        }
    }
    false
}

pub fn draw_node_edit_overlay(
    painter: &egui::Painter,
    viewport: Rect,
    app: &AppState,
    ui_state: &UiState,
) {
    let Some(&ent_id) = ui_state.selected_ids.first() else {
        return;
    };
    let Some(ent) = app.active_tab().doc.entity(ent_id) else {
        return;
    };

    let pal = theme::palette(ui_state.dark_theme);
    if let Some((sid, sp_idx, seg_idx)) = ui_state.selected_seg {
        if sid == ent_id {
            if let Some(sp) = ent.path.subpaths.get(sp_idx) {
                if seg_idx < sp.segment_count() {
                    let a = &sp.nodes[seg_idx];
                    let b = &sp.nodes[(seg_idx + 1) % sp.nodes.len()];
                    let p1 = ui_state.camera.world_to_screen(a.pos, viewport);
                    let p2 = ui_state.camera.world_to_screen(b.pos, viewport);
                    painter.line_segment(
                        [p1, p2],
                        Stroke::new(2.2, pal.state_ready.gamma_multiply(0.55)),
                    );
                }
            }
        }
    }

    if let Some(radii) = ent.corner_radii {
        if let Some(bb) = ent.path.bbox(0.05) {
            let active_radii = match &ui_state.interaction {
                CanvasInteraction::DraggingCornerHandle {
                    entity_id,
                    cur_radii,
                    ..
                } if *entity_id == ent_id => *cur_radii,
                _ => radii,
            };
            let max_r = (bb.width().min(bb.height()) * 0.5).max(1.0);
            let pts = rect_corner_handle_world_positions(bb, active_radii, max_r);
            for p in pts {
                let sp = ui_state.camera.world_to_screen(p, viewport);
                let hr = Rect::from_center_size(sp, Vec2::splat(7.5));
                painter.rect_filled(hr, 1.5, pal.gold_primary);
                painter.rect_stroke(
                    hr,
                    1.5,
                    Stroke::new(1.0, pal.bg_canvas_bed),
                    egui::StrokeKind::Outside,
                );
            }
        }
    }

    for (sp_idx, sp) in ent.path.subpaths.iter().enumerate() {
        for (n_idx, node) in sp.nodes.iter().enumerate() {
            let p_node = ui_state.camera.world_to_screen(node.pos, viewport);
            if let Some(h_in) = node.handle_in {
                let p_in = ui_state.camera.world_to_screen(h_in, viewport);
                painter.line_segment([p_node, p_in], Stroke::new(1.0, pal.state_preview));
                painter.circle_filled(p_in, 3.5, pal.state_preview);
            }
            if let Some(h_out) = node.handle_out {
                let p_out = ui_state.camera.world_to_screen(h_out, viewport);
                painter.line_segment([p_node, p_out], Stroke::new(1.0, pal.state_ready));
                painter.circle_filled(p_out, 3.5, pal.state_ready);
            }

            let is_sel = ui_state.selected_node == Some((ent_id, sp_idx, n_idx))
                || ui_state.selected_nodes.contains(&(ent_id, sp_idx, n_idx));
            let is_start = n_idx == 0;
            let fill = if is_sel {
                pal.gold_primary
            } else if is_start {
                pal.state_ready
            } else {
                pal.bg_canvas_bed
            };
            let stroke_col = match node.node_type {
                NodeType::Cusp => pal.gold_primary,
                NodeType::Smooth => pal.state_preview,
                NodeType::Symmetrical => pal.state_ready,
            };
            let n_rect =
                Rect::from_center_size(p_node, Vec2::splat(if is_sel { 8.5 } else { 6.5 }));
            painter.rect_filled(
                n_rect,
                if node.node_type == NodeType::Cusp { 0.0 } else { 3.0 },
                fill,
            );
            painter.rect_stroke(
                n_rect,
                if node.node_type == NodeType::Cusp { 0.0 } else { 3.0 },
                Stroke::new(1.4, stroke_col),
                egui::StrokeKind::Outside,
            );
        }
    }
}

pub fn draw_interaction_overlay(
    ui: &egui::Ui,
    painter: &egui::Painter,
    ui_state: &UiState,
    f: f64,
    u: &str,
) {
    let pal = theme::from_ui(ui);
    match &ui_state.interaction {
        CanvasInteraction::MarqueeNodes {
            start_screen,
            cur_screen,
        } => {
            let r = Rect::from_two_pos(*start_screen, *cur_screen);
            painter.rect_filled(r, 0.0, pal.state_preview.gamma_multiply(0.12));
            painter.rect_stroke(
                r,
                0.0,
                Stroke::new(1.0, pal.state_preview),
                egui::StrokeKind::Outside,
            );
        }
        CanvasInteraction::LassoNodes { points } => {
            if points.len() >= 2 {
                let mut closed = points.clone();
                closed.push(points[0]);
                painter.add(egui::Shape::line(closed, Stroke::new(1.4, pal.state_preview)));
                draw_live_hud(ui, painter, "Laço Livre de Nós (Alt+Arrasto)");
            }
        }
        CanvasInteraction::DraggingNode {
            origin_world,
            cur_world,
            snap_join_pt,
            ..
        } => {
            if let Some(target_pt) = snap_join_pt {
                if let Some(vp) = ui_state.last_viewport {
                    let sp = ui_state.camera.world_to_screen(*target_pt, vp);
                    painter.circle_stroke(sp, 9.5, Stroke::new(2.2, pal.state_ready));
                    painter.circle_filled(sp, 3.5, pal.state_ready);
                }
                draw_live_hud(ui, painter, "Soltar p/ Fechar Contorno");
            } else {
                let dx = (cur_world.x - origin_world.x) * f;
                let dy = (cur_world.y - origin_world.y) * f;
                draw_live_hud(ui, painter, &format!("ΔX: {dx:.1} {u}  ΔY: {dy:.1} {u}"));
            }
        }
        CanvasInteraction::DraggingCornerHandle {
            corner_idx,
            cur_radii,
            ..
        } => {
            let ctrl = ui.input(|i| i.modifiers.ctrl);
            draw_live_hud(
                ui,
                painter,
                &format!(
                    "Canto {}: {:.1} {u}{}",
                    corner_idx + 1,
                    cur_radii[*corner_idx] * f,
                    if ctrl { " (Único)" } else { "" }
                ),
            );
        }
        _ => {}
    }
}

pub fn context_menu(response: &egui::Response, app: &mut AppState, ui_state: &mut UiState) {
    response.context_menu(|ui| {
        let pal = theme::from_ui(ui);
        if let Some((ent_id, sp_idx, n_idx)) = ui_state.selected_node {
            ui.label(
                egui::RichText::new(format!("Nó #{n_idx} (subpath {sp_idx})"))
                    .color(pal.gold_hover)
                    .size(11.5),
            );
            ui.separator();
            for (nt, lbl) in [
                (NodeType::Cusp, "Cúspide (Corner)"),
                (NodeType::Smooth, "Suave (Smooth)"),
                (NodeType::Symmetrical, "Simétrico"),
            ] {
                if ui.button(lbl).clicked() {
                    let _ = app.commit_node_edit(CommitNodeEditReq {
                        entity_id: ent_id,
                        edit: NodeEditOp::SetNodeType {
                            subpath_idx: sp_idx,
                            node_idx: n_idx,
                            node_type: nt,
                        },
                    });
                    ui.close();
                }
            }
            ui.separator();
            if ui.button("Excluir Nó").clicked() {
                let _ = app.commit_node_edit(CommitNodeEditReq {
                    entity_id: ent_id,
                    edit: NodeEditOp::DeleteNode {
                        subpath_idx: sp_idx,
                        node_idx: n_idx,
                    },
                });
                ui_state
                    .selected_nodes
                    .retain(|&k| k != (ent_id, sp_idx, n_idx));
                ui_state.selected_node = ui_state.selected_nodes.last().copied();
                ui.close();
            }
            if ui.button("Quebrar no Nó").clicked() {
                let _ = app.node_topology_op(NodeTopologyReq {
                    entity_id: ent_id,
                    subpath_idx: sp_idx,
                    node_idx: n_idx,
                    op: NodeTopologyOp::BreakAtNode,
                });
                ui.close();
            }
            if ui.button("Definir Nó Inicial").clicked() {
                let _ = app.node_topology_op(NodeTopologyReq {
                    entity_id: ent_id,
                    subpath_idx: sp_idx,
                    node_idx: n_idx,
                    op: NodeTopologyOp::SetStartNode,
                });
                ui.close();
            }
            if ui.button("Fechar Contorno").clicked() {
                let _ = app.node_topology_op(NodeTopologyReq {
                    entity_id: ent_id,
                    subpath_idx: sp_idx,
                    node_idx: n_idx,
                    op: NodeTopologyOp::Close,
                });
                ui.close();
            }
            if ui.button("Inverter Direção").clicked() {
                let _ = app.node_topology_op(NodeTopologyReq {
                    entity_id: ent_id,
                    subpath_idx: sp_idx,
                    node_idx: n_idx,
                    op: NodeTopologyOp::Reverse,
                });
                ui.close();
            }
            let batch_nodes = active_entity_nodes(ui_state, ent_id);
            if batch_nodes.len() >= 2 {
                ui.separator();
                if ui.button("Alinhar Horizontal").clicked() {
                    let _ = app.apply_node_batch(ApplyNodeBatchReq {
                        entity_id: ent_id,
                        nodes: batch_nodes.clone(),
                        op: NodeBatchOp::AlignHorizontal,
                    });
                    ui.close();
                }
                if ui.button("Alinhar Vertical").clicked() {
                    let _ = app.apply_node_batch(ApplyNodeBatchReq {
                        entity_id: ent_id,
                        nodes: batch_nodes.clone(),
                        op: NodeBatchOp::AlignVertical,
                    });
                    ui.close();
                }
            }
            if batch_nodes.len() >= 3 {
                if ui.button("Distribuir Horizontal").clicked() {
                    let _ = app.apply_node_batch(ApplyNodeBatchReq {
                        entity_id: ent_id,
                        nodes: batch_nodes.clone(),
                        op: NodeBatchOp::DistributeHorizontal,
                    });
                    ui.close();
                }
                if ui.button("Distribuir Vertical").clicked() {
                    let _ = app.apply_node_batch(ApplyNodeBatchReq {
                        entity_id: ent_id,
                        nodes: batch_nodes,
                        op: NodeBatchOp::DistributeVertical,
                    });
                    ui.close();
                }
            }
        } else {
            ui.label("Clique ou arraste uma caixa p/ selecionar nós.");
        }
    });
}
