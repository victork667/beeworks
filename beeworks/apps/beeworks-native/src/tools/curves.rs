//! Ferramentas de Curvas (`Bezier`, `Pen`, `Freehand` e `Linha 2 Pontos`) compartilhando o núcleo fluido `BezierFreehandCore`.

use super::{apply_magnetic_snap, creators, draw_flat_polylines, draw_live_hud, ToolInputCtx};
use crate::theme;
use crate::ui_state::{CanvasInteraction, ToastLevel, ToolKind, UiState};
use bw_app::{
    AddBezierPathReq, AddFreehandStrokesReq, AddLineReq, AppState, CommitNodeEditReq, DuplicateReq,
    NodeEditOp,
};
use bw_cad::{backtrack_trim_polyline, BezierNode, NodeType, Point2, SubPath};
use eframe::egui::{self, Key, Pos2, Rect, Stroke, Vec2};

/// Resultado de detecção do modo `AutoAddDel` da `Pen` em estado `Idle`.
#[derive(Debug, Clone, Copy)]
enum PenHoverHit {
    DeleteNode { entity_id: u64, sp_idx: usize, node_idx: usize, pos: Point2 },
    InsertOnSeg { entity_id: u64, sp_idx: usize, seg_idx: usize, t: f64, pos: Point2 },
}

/// Encontra ponto terminal aberto de uma curva existente para retomada contínua com `Bezier` ou `Pen`.
pub fn find_open_bezier_endpoint(
    app: &AppState,
    ui_state: &UiState,
    pos: Pos2,
    viewport: Rect,
) -> Option<(u64, usize, usize, Point2)> {
    let doc = &app.active_tab().doc;
    let check_entity = |ent: &bw_cad::Entity| -> Option<(u64, usize, usize, Point2)> {
        if !ent.visible || ent.locked {
            return None;
        }
        for (sp_idx, sp) in ent.path.subpaths.iter().enumerate() {
            if sp.closed || sp.nodes.len() < 2 {
                continue;
            }
            let last_idx = sp.nodes.len() - 1;
            for n_idx in [last_idx, 0] {
                let pt = sp.nodes[n_idx].pos;
                if ui_state.camera.world_to_screen(pt, viewport).distance(pos) <= 12.0 {
                    return Some((ent.id, sp_idx, n_idx, pt));
                }
            }
        }
        None
    };

    for &id in &ui_state.selected_ids {
        if let Some(ent) = doc.entity(id) {
            if let Some(hit) = check_entity(ent) {
                return Some(hit);
            }
        }
    }
    for ent in doc.entities.iter().rev() {
        if let Some(hit) = check_entity(ent) {
            return Some(hit);
        }
    }
    None
}

fn find_pen_auto_add_del_hit(
    app: &AppState,
    ui_state: &UiState,
    pos: Pos2,
    viewport: Rect,
) -> Option<PenHoverHit> {
    if !ui_state.tool_cfg.pen_auto_add_del {
        return None;
    }
    let doc = &app.active_tab().doc;
    let world = ui_state.camera.screen_to_world(pos, viewport);
    let candidates: Vec<&bw_cad::Entity> = if !ui_state.selected_ids.is_empty() {
        ui_state
            .selected_ids
            .iter()
            .filter_map(|&id| doc.entity(id))
            .filter(|e| e.visible && !e.locked)
            .collect()
    } else {
        doc.entities
            .iter()
            .rev()
            .filter(|e| e.visible && !e.locked)
            .collect()
    };

    for ent in &candidates {
        for (sp_idx, sp) in ent.path.subpaths.iter().enumerate() {
            let last_idx = sp.nodes.len().saturating_sub(1);
            for (n_idx, n) in sp.nodes.iter().enumerate() {
                // Keep open endpoints reserved for resuming the open curve
                if !sp.closed && (n_idx == 0 || n_idx == last_idx) {
                    continue;
                }
                if ui_state.camera.world_to_screen(n.pos, viewport).distance(pos) <= 9.5 {
                    let min_keep = if sp.closed { 3 } else { 2 };
                    if sp.nodes.len() > min_keep {
                        return Some(PenHoverHit::DeleteNode {
                            entity_id: ent.id,
                            sp_idx,
                            node_idx: n_idx,
                            pos: n.pos,
                        });
                    }
                }
            }
        }
    }

    let tol_mm = (9.5 / ui_state.camera.px_per_mm).max(0.8) as f64;
    for ent in &candidates {
        if let Some((sp_idx, seg_idx, dist, cp, t)) = ent.path.nearest_segment(world) {
            if dist <= tol_mm {
                return Some(PenHoverHit::InsertOnSeg {
                    entity_id: ent.id,
                    sp_idx,
                    seg_idx,
                    t,
                    pos: cp,
                });
            }
        }
    }
    None
}

fn load_open_curve_for_bezier(
    app: &AppState,
    ui_state: &mut UiState,
    ent_id: u64,
    sp_idx: usize,
    node_idx: usize,
    cur_world: Point2,
    dragging_handle: bool,
) -> bool {
    let Some(ent) = app.active_tab().doc.entity(ent_id) else {
        return false;
    };
    let Some(mut sp) = ent.path.subpaths.get(sp_idx).cloned() else {
        return false;
    };
    if sp.closed || sp.nodes.len() < 2 {
        return false;
    }
    if node_idx == 0 {
        sp.reverse();
    }
    ui_state.paused_bezier_anchor = None;
    ui_state.interaction = CanvasInteraction::DrawingBezier {
        nodes: sp.nodes,
        cur_world,
        dragging_handle,
        close_on_release: false,
        continue_target: Some((ent_id, sp_idx)),
        force_next_cusp: false,
        next_symmetric: true,
    };
    true
}

/// Persiste um rascunho de curva aberta preservado ao trocar de ferramenta.
pub fn flush_pending_bezier(app: &mut AppState, ui_state: &mut UiState) {
    if let Some(pending) = ui_state.pending_bezier_commit.take() {
        commit_bezier_with_target(
            app,
            ui_state,
            pending.nodes,
            pending.closed,
            pending.continue_target,
        );
    }
}

pub fn commit_bezier_with_target(
    app: &mut AppState,
    ui_state: &mut UiState,
    nodes: Vec<BezierNode>,
    closed: bool,
    continue_target: Option<(u64, usize)>,
) {
    if nodes.len() < 2 {
        return;
    }
    ui_state.paused_bezier_anchor = None;
    if let Some((ent_id, sp_idx)) = continue_target {
        if app
            .replace_entity_subpath(
                ent_id,
                sp_idx,
                SubPath {
                    nodes: nodes.clone(),
                    closed,
                },
            )
            .is_ok()
        {
            ui_state.selected_ids = vec![ent_id];
            return;
        }
    }
    let name = if ui_state.active_tool == ToolKind::Pen {
        Some("Caneta Bézier".to_string())
    } else {
        None
    };
    let _ = app.add_bezier_path(AddBezierPathReq {
        subpaths: vec![SubPath { nodes, closed }],
        pen_index: ui_state.active_pen_index,
        name,
    });
    if let Some(last) = app.active_tab().doc.entities.last() {
        ui_state.selected_ids = vec![last.id];
    }
}

/// Processa atalhos em voo específicos das curvas (`C`, `S`, `Backspace` na `Bezier`/`Pen` e `Tab` no `Freehand`).
pub fn poll_in_flight_keys(ui: &egui::Ui, ui_state: &mut UiState) {
    match &mut ui_state.interaction {
        CanvasInteraction::DrawingBezier {
            nodes,
            force_next_cusp,
            next_symmetric,
            ..
        } => {
            if ui.input(|i| i.key_pressed(Key::C)) {
                *force_next_cusp = true;
                if let Some(last) = nodes.last_mut() {
                    last.node_type = NodeType::Cusp;
                    last.handle_out = None;
                }
            } else if ui.input(|i| i.key_pressed(Key::S)) {
                *next_symmetric = !*next_symmetric;
                *force_next_cusp = false;
                if let Some(last) = nodes.last_mut() {
                    last.node_type = if *next_symmetric {
                        NodeType::Symmetrical
                    } else {
                        NodeType::Smooth
                    };
                    if let Some(ho) = last.handle_out {
                        if *next_symmetric {
                            let dx = ho.x - last.pos.x;
                            let dy = ho.y - last.pos.y;
                            last.handle_in = Some(Point2::new(last.pos.x - dx, last.pos.y - dy));
                        }
                    }
                }
            } else if ui.input(|i| i.key_pressed(Key::Backspace)) && nodes.len() > 1 {
                nodes.pop();
            }
        }
        CanvasInteraction::DrawingFreehand {
            segments,
            cur_world,
        } if ui.input(|i| i.key_pressed(Key::Tab)) => {
            let was_straight = segments.last().map(|s| s.1).unwrap_or(false);
            let anchor = segments
                .last()
                .and_then(|s| s.0.last().copied())
                .unwrap_or(*cur_world);
            segments.push((vec![anchor], !was_straight));
        }
        _ => {}
    }
}

pub fn start_drag(ctx: &mut ToolInputCtx<'_>, pos: Pos2, snapped: Point2) {
    match ctx.ui_state.active_tool {
        ToolKind::Bezier | ToolKind::Pen => start_bezier_or_pen_drag(ctx, pos, snapped),
        ToolKind::Freehand => {
            ctx.ui_state.interaction = CanvasInteraction::DrawingFreehand {
                segments: vec![(vec![snapped], false)],
                cur_world: snapped,
            };
        }
        ToolKind::Line
            if !matches!(ctx.ui_state.interaction, CanvasInteraction::DrawingShape { .. }) =>
        {
            ctx.ui_state.interaction = CanvasInteraction::DrawingShape {
                tool: ToolKind::Line,
                start_world: snapped,
                cur_world: snapped,
            };
        }
        _ => {}
    }
}

fn pen_constrain_point(
    active_tool: ToolKind,
    nodes: &[BezierNode],
    pt: Point2,
    ctrl_down: bool,
) -> Point2 {
    if active_tool != ToolKind::Pen || !ctrl_down {
        return pt;
    }
    let Some(last) = nodes.last() else {
        return pt;
    };
    let dx = pt.x - last.pos.x;
    let dy = pt.y - last.pos.y;
    let len = (dx * dx + dy * dy).sqrt();
    if len <= 1e-4 {
        return pt;
    }
    let step = std::f64::consts::PI / 12.0; // 15 deg
    let ang = (dy.atan2(dx) / step).round() * step;
    Point2::new(last.pos.x + len * ang.cos(), last.pos.y + len * ang.sin())
}

fn start_bezier_or_pen_drag(ctx: &mut ToolInputCtx<'_>, pos: Pos2, snapped: Point2) {
    // Ctrl+Alt+Drag in Pen duplicates selected/clicked object rapidly (Corel Pen shortcut)
    if ctx.ui_state.active_tool == ToolKind::Pen
        && ctx.ctrl_down
        && ctx.alt_down
        && matches!(ctx.ui_state.interaction, CanvasInteraction::Idle)
        && !ctx.ui_state.selected_ids.is_empty()
    {
        let _ = ctx.app.duplicate_selection(DuplicateReq {
            ids: ctx.ui_state.selected_ids.clone(),
            dx: ctx.ui_state.tool_cfg.dup_dx_mm,
            dy: ctx.ui_state.tool_cfg.dup_dy_mm,
        });
        ctx.ui_state
            .notify(ToastLevel::Info, "Objeto duplicado pela Caneta (Ctrl+Alt).");
        return;
    }

    let active_tool = ctx.ui_state.active_tool;
    let ctrl_down = ctx.ctrl_down;
    match &mut ctx.ui_state.interaction {
        CanvasInteraction::DrawingBezier {
            nodes,
            cur_world,
            dragging_handle,
            close_on_release,
            force_next_cusp,
            next_symmetric,
            ..
        } => {
            let can_close = nodes.len() >= 3
                && ctx
                    .ui_state
                    .camera
                    .world_to_screen(nodes[0].pos, ctx.viewport)
                    .distance(pos)
                    <= 12.0;
            if can_close {
                *cur_world = nodes[0].pos;
                *dragging_handle = true;
                *close_on_release = true;
            } else {
                let target_pt = pen_constrain_point(active_tool, nodes, snapped, ctrl_down);
                let mut n = BezierNode::corner(target_pt);
                if *force_next_cusp {
                    n.node_type = NodeType::Cusp;
                } else {
                    n.node_type = if *next_symmetric {
                        NodeType::Symmetrical
                    } else {
                        NodeType::Smooth
                    };
                }
                nodes.push(n);
                *cur_world = target_pt;
                *dragging_handle = true;
                *close_on_release = false;
                *force_next_cusp = false;
            }
        }
        _ => {
            if let Some((ent_id, sp_idx, node_idx, end_pt)) =
                find_open_bezier_endpoint(ctx.app, ctx.ui_state, pos, ctx.viewport)
            {
                if load_open_curve_for_bezier(
                    ctx.app,
                    ctx.ui_state,
                    ent_id,
                    sp_idx,
                    node_idx,
                    end_pt,
                    true,
                ) {
                    return;
                }
            }
            if let Some(anchor) = ctx.ui_state.paused_bezier_anchor.take() {
                if ctx
                    .ui_state
                    .camera
                    .world_to_screen(anchor.pos, ctx.viewport)
                    .distance(pos)
                    <= 12.0
                {
                    ctx.ui_state.interaction = CanvasInteraction::DrawingBezier {
                        nodes: vec![anchor],
                        cur_world: snapped,
                        dragging_handle: true,
                        close_on_release: false,
                        continue_target: None,
                        force_next_cusp: false,
                        next_symmetric: true,
                    };
                    return;
                }
                ctx.ui_state.paused_bezier_anchor = None;
            }
            ctx.ui_state.interaction = CanvasInteraction::DrawingBezier {
                nodes: vec![BezierNode::corner(snapped)],
                cur_world: snapped,
                dragging_handle: true,
                close_on_release: false,
                continue_target: None,
                force_next_cusp: false,
                next_symmetric: true,
            };
        }
    }
}

pub fn dragged(ctx: &mut ToolInputCtx<'_>, raw_world: Point2) {
    match ctx.ui_state.interaction.clone() {
        CanvasInteraction::DrawingBezier {
            mut nodes,
            dragging_handle: true,
            close_on_release,
            continue_target,
            force_next_cusp,
            next_symmetric,
            ..
        } => {
            let snapped = apply_magnetic_snap(raw_world, ctx.app, ctx.ui_state, None);
            let target_idx = if close_on_release {
                0
            } else {
                nodes.len().saturating_sub(1)
            };
            if let Some(node) = nodes.get_mut(target_idx) {
                let dx = snapped.x - node.pos.x;
                let dy = snapped.y - node.pos.y;
                if dx.abs() > 1e-4 || dy.abs() > 1e-4 {
                    node.handle_out = Some(snapped);
                    if !ctx.alt_down && !force_next_cusp || close_on_release {
                        node.handle_in = Some(Point2::new(node.pos.x - dx, node.pos.y - dy));
                        node.node_type = if next_symmetric {
                            NodeType::Symmetrical
                        } else {
                            NodeType::Smooth
                        };
                    } else {
                        // Alt during drag breaks symmetry cleanly on this node (cusp corner)
                        node.node_type = NodeType::Cusp;
                    }
                }
            }
            ctx.ui_state.interaction = CanvasInteraction::DrawingBezier {
                nodes,
                cur_world: snapped,
                dragging_handle: true,
                close_on_release,
                continue_target,
                force_next_cusp,
                next_symmetric,
            };
        }
        CanvasInteraction::DrawingFreehand {
            mut segments,
            cur_world: _,
        } => {
            let snapped = apply_magnetic_snap(raw_world, ctx.app, ctx.ui_state, None);
            if ctx.shift_down {
                // Shift during Freehand drag erases trailing points backward (backtrack erase)
                if let Some((pts, _)) = segments.last_mut() {
                    let tol = ((10.0 / ctx.ui_state.camera.px_per_mm) as f64).max(1.5);
                    backtrack_trim_polyline(pts, snapped, tol);
                }
            } else if let Some((pts, is_straight)) = segments.last_mut() {
                if *is_straight {
                    if pts.len() == 1 {
                        pts.push(snapped);
                    } else if let Some(last) = pts.last_mut() {
                        *last = snapped;
                    }
                } else if pts
                    .last()
                    .map(|p| p.distance_to(raw_world) > 0.55)
                    .unwrap_or(true)
                {
                    pts.push(raw_world);
                }
            }
            ctx.ui_state.interaction = CanvasInteraction::DrawingFreehand {
                segments,
                cur_world: snapped,
            };
        }
        CanvasInteraction::DrawingShape {
            tool: ToolKind::Line,
            start_world,
            ..
        } => {
            let snapped = apply_magnetic_snap(raw_world, ctx.app, ctx.ui_state, None);
            ctx.ui_state.interaction = CanvasInteraction::DrawingShape {
                tool: ToolKind::Line,
                start_world,
                cur_world: snapped,
            };
        }
        _ => {}
    }
}

pub fn finish_drag(ctx: &mut ToolInputCtx<'_>, finished: CanvasInteraction) {
    match finished {
        CanvasInteraction::DrawingBezier {
            nodes,
            cur_world,
            close_on_release,
            continue_target,
            force_next_cusp,
            next_symmetric,
            ..
        } => {
            if close_on_release && nodes.len() >= 3 {
                commit_bezier_with_target(ctx.app, ctx.ui_state, nodes, true, continue_target);
            } else {
                ctx.ui_state.interaction = CanvasInteraction::DrawingBezier {
                    nodes,
                    cur_world,
                    dragging_handle: false,
                    close_on_release: false,
                    continue_target,
                    force_next_cusp,
                    next_symmetric,
                };
            }
        }
        CanvasInteraction::DrawingFreehand { segments, cur_world } => {
            let first_pt = segments.first().and_then(|s| s.0.first().copied());
            let last_pt = segments.last().and_then(|s| s.0.last().copied()).unwrap_or(cur_world);
            let total_pts: usize = segments.iter().map(|s| s.0.len()).sum();
            let auto_closed = if ctx.ui_state.tool_cfg.freehand_auto_close && total_pts >= 4 {
                if let Some(p0) = first_pt {
                    let dist_px = ctx
                        .ui_state
                        .camera
                        .world_to_screen(p0, ctx.viewport)
                        .distance(ctx.ui_state.camera.world_to_screen(last_pt, ctx.viewport));
                    dist_px <= 12.0 && p0.distance_to(last_pt) <= 10.0
                } else {
                    false
                }
            } else {
                false
            };

            if total_pts >= 2 {
                let _ = ctx.app.add_freehand_strokes(AddFreehandStrokesReq {
                    segments,
                    smooth_tol_mm: ctx.ui_state.tool_cfg.freehand_smooth_mm,
                    closed: auto_closed,
                    pen_index: ctx.ui_state.active_pen_index,
                });
                if let Some(last) = ctx.app.active_tab().doc.entities.last() {
                    ctx.ui_state.selected_ids = vec![last.id];
                }
            }
        }
        CanvasInteraction::DrawingShape {
            tool: ToolKind::Line,
            start_world,
            cur_world,
        } => {
            let (p1, p2) = creators::apply_creation_modifiers(
                ToolKind::Line,
                start_world,
                cur_world,
                ctx.ctrl_down,
                ctx.shift_down,
            );
            if p1.distance_to(p2) >= 0.3 {
                let _ = ctx.app.add_line(AddLineReq {
                    x1: p1.x,
                    y1: p1.y,
                    x2: p2.x,
                    y2: p2.y,
                    pen_index: ctx.ui_state.active_pen_index,
                    name: None,
                });
                if let Some(last) = ctx.app.active_tab().doc.entities.last() {
                    ctx.ui_state.selected_ids = vec![last.id];
                }
            } else {
                // Short click starts two-click line placement seamlessly!
                ctx.ui_state.interaction = CanvasInteraction::DrawingShape {
                    tool: ToolKind::Line,
                    start_world,
                    cur_world,
                };
            }
        }
        _ => {}
    }
}

pub fn clicked(ctx: &mut ToolInputCtx<'_>, pos: Pos2, world: Point2) {
    match ctx.ui_state.active_tool {
        ToolKind::Line => match ctx.ui_state.interaction.clone() {
            CanvasInteraction::DrawingShape {
                tool: ToolKind::Line,
                start_world,
                ..
            } => {
                let (p1, p2) = creators::apply_creation_modifiers(
                    ToolKind::Line,
                    start_world,
                    world,
                    ctx.ctrl_down,
                    ctx.shift_down,
                );
                ctx.ui_state.interaction = CanvasInteraction::Idle;
                if p1.distance_to(p2) >= 0.3 {
                    let _ = ctx.app.add_line(AddLineReq {
                        x1: p1.x,
                        y1: p1.y,
                        x2: p2.x,
                        y2: p2.y,
                        pen_index: ctx.ui_state.active_pen_index,
                        name: None,
                    });
                    if let Some(last) = ctx.app.active_tab().doc.entities.last() {
                        ctx.ui_state.selected_ids = vec![last.id];
                    }
                }
            }
            _ => {
                ctx.ui_state.interaction = CanvasInteraction::DrawingShape {
                    tool: ToolKind::Line,
                    start_world: world,
                    cur_world: world,
                };
            }
        },
        ToolKind::Bezier | ToolKind::Pen => handle_bezier_or_pen_click(ctx, pos, world),
        _ => {}
    }
}

fn handle_bezier_or_pen_click(ctx: &mut ToolInputCtx<'_>, pos: Pos2, world: Point2) {
    if matches!(ctx.ui_state.interaction, CanvasInteraction::Idle) {
        if let Some((ent_id, sp_idx, node_idx, _)) =
            find_open_bezier_endpoint(ctx.app, ctx.ui_state, pos, ctx.viewport)
        {
            if load_open_curve_for_bezier(
                ctx.app,
                ctx.ui_state,
                ent_id,
                sp_idx,
                node_idx,
                world,
                false,
            ) {
                return;
            }
        }
    }

    // Pen AutoAddDel when clicking directly on existing path nodes/segments while Idle
    if ctx.ui_state.active_tool == ToolKind::Pen
        && matches!(ctx.ui_state.interaction, CanvasInteraction::Idle)
    {
        if let Some(hit) = find_pen_auto_add_del_hit(ctx.app, ctx.ui_state, pos, ctx.viewport) {
            match hit {
                PenHoverHit::DeleteNode {
                    entity_id,
                    sp_idx,
                    node_idx,
                    ..
                } => {
                    let _ = ctx.app.commit_node_edit(CommitNodeEditReq {
                        entity_id,
                        edit: NodeEditOp::DeleteNode {
                            subpath_idx: sp_idx,
                            node_idx,
                        },
                    });
                    return;
                }
                PenHoverHit::InsertOnSeg {
                    entity_id,
                    sp_idx,
                    seg_idx,
                    t,
                    ..
                } => {
                    let _ = ctx.app.commit_node_edit(CommitNodeEditReq {
                        entity_id,
                        edit: NodeEditOp::InsertNode {
                            subpath_idx: sp_idx,
                            seg_idx,
                            t,
                        },
                    });
                    return;
                }
            }
        }
    }

    let is_pen = ctx.ui_state.active_tool == ToolKind::Pen;
    match &mut ctx.ui_state.interaction {
        CanvasInteraction::DrawingBezier {
            nodes,
            continue_target,
            force_next_cusp,
            next_symmetric,
            ..
        } => {
            let px_close = ctx
                .ui_state
                .camera
                .world_to_screen(nodes[0].pos, ctx.viewport)
                .distance(pos)
                <= 12.0;
            if nodes.len() >= 3 && (px_close || nodes[0].pos.distance_to(world) <= 2.5) {
                let taken = std::mem::take(nodes);
                let target = *continue_target;
                ctx.ui_state.interaction = CanvasInteraction::Idle;
                commit_bezier_with_target(ctx.app, ctx.ui_state, taken, true, target);
            } else if is_pen
                && nodes.last().is_some_and(|n| {
                    n.handle_out.is_some()
                        && ctx
                            .ui_state
                            .camera
                            .world_to_screen(n.pos, ctx.viewport)
                            .distance(pos)
                            <= 9.0
                })
            {
                // Corel/Illustrator Pen: clicking back on the last anchor retracts its outgoing handle for a sharp corner
                if let Some(last) = nodes.last_mut() {
                    last.handle_out = None;
                    last.node_type = NodeType::Cusp;
                }
                *force_next_cusp = false;
                ctx.ui_state
                    .notify(ToastLevel::Info, "Pen: alça de saída recolhida (canto).");
            } else {
                let target_pt = pen_constrain_point(ctx.ui_state.active_tool, nodes, world, ctx.ctrl_down);
                let mut n = BezierNode::corner(target_pt);
                n.node_type = if *force_next_cusp {
                    NodeType::Cusp
                } else if *next_symmetric {
                    NodeType::Symmetrical
                } else {
                    NodeType::Smooth
                };
                *force_next_cusp = false;
                nodes.push(n);
            }
        }
        _ => {
            if let Some(anchor) = ctx.ui_state.paused_bezier_anchor.take() {
                if ctx
                    .ui_state
                    .camera
                    .world_to_screen(anchor.pos, ctx.viewport)
                    .distance(pos)
                    <= 12.0
                {
                    ctx.ui_state.interaction = CanvasInteraction::DrawingBezier {
                        nodes: vec![anchor],
                        cur_world: world,
                        dragging_handle: false,
                        close_on_release: false,
                        continue_target: None,
                        force_next_cusp: false,
                        next_symmetric: true,
                    };
                } else {
                    ctx.ui_state.interaction = CanvasInteraction::DrawingBezier {
                        nodes: vec![anchor, BezierNode::corner(world)],
                        cur_world: world,
                        dragging_handle: false,
                        close_on_release: false,
                        continue_target: None,
                        force_next_cusp: false,
                        next_symmetric: true,
                    };
                }
                return;
            }
            ctx.ui_state.interaction = CanvasInteraction::DrawingBezier {
                nodes: vec![BezierNode::corner(world)],
                cur_world: world,
                dragging_handle: false,
                close_on_release: false,
                continue_target: None,
                force_next_cusp: false,
                next_symmetric: true,
            };
        }
    }
}

pub fn double_clicked(ctx: &mut ToolInputCtx<'_>) -> bool {
    if matches!(ctx.ui_state.active_tool, ToolKind::Bezier | ToolKind::Pen) {
        if let CanvasInteraction::DrawingBezier {
            nodes,
            continue_target,
            ..
        } = std::mem::replace(&mut ctx.ui_state.interaction, CanvasInteraction::Idle)
        {
            if nodes.len() >= 2 {
                commit_bezier_with_target(ctx.app, ctx.ui_state, nodes, false, continue_target);
                return true;
            }
        }
    }
    false
}

pub fn draw_overlay(
    ui: &egui::Ui,
    painter: &egui::Painter,
    viewport: Rect,
    app: &AppState,
    ui_state: &UiState,
    f: f64,
    u: &str,
) {
    let pal = theme::from_ui(ui);
    let preview_col = if pal.dark { pal.gold_primary } else { pal.gold_hover };
    let ctrl_down = ui.input(|i| i.modifiers.ctrl);
    let shift_down = ui.input(|i| i.modifiers.shift);

    match &ui_state.interaction {
        CanvasInteraction::DrawingBezier {
            nodes,
            cur_world,
            dragging_handle,
            close_on_release,
            force_next_cusp,
            ..
        } => {
            if nodes.len() >= 2 {
                let sp = SubPath {
                    nodes: nodes.clone(),
                    closed: *close_on_release,
                };
                draw_flat_polylines(
                    painter,
                    viewport,
                    &ui_state.camera,
                    &[(sp.flatten(0.2), *close_on_release)],
                    None,
                    Stroke::new(1.7, preview_col),
                );
            }
            let is_pen = ui_state.active_tool == ToolKind::Pen;
            let preview_target = pen_constrain_point(ui_state.active_tool, nodes, *cur_world, ctrl_down);
            // Live rubber-band curve preview belongs exclusively to Pen (classic CorelDRAW Bezier has no trailing band)
            if is_pen && !*dragging_handle {
                if let Some(last) = nodes.last() {
                    let preview_sp = SubPath {
                        nodes: vec![*last, BezierNode::corner(preview_target)],
                        closed: false,
                    };
                    draw_flat_polylines(
                        painter,
                        viewport,
                        &ui_state.camera,
                        &[(preview_sp.flatten(0.15), false)],
                        None,
                        Stroke::new(1.8, pal.state_preview),
                    );
                    let ts = ui_state.camera.world_to_screen(preview_target, viewport);
                    painter.circle_stroke(ts, 4.5, Stroke::new(1.5, pal.state_preview));
                }
            }
            // Highlight snap-to-close ring on node 0
            if nodes.len() >= 3 {
                let p0s = ui_state.camera.world_to_screen(nodes[0].pos, viewport);
                let cur_s = ui_state.camera.world_to_screen(preview_target, viewport);
                if p0s.distance(cur_s) <= 12.0 {
                    painter.circle_stroke(p0s, 8.5, Stroke::new(2.0, pal.state_ready));
                }
            }
            for (idx, n) in nodes.iter().enumerate() {
                let ps = ui_state.camera.world_to_screen(n.pos, viewport);
                if let Some(hi) = n.handle_in {
                    let hs = ui_state.camera.world_to_screen(hi, viewport);
                    painter.line_segment([ps, hs], Stroke::new(1.0, pal.state_preview));
                    painter.circle_filled(hs, 3.2, pal.state_preview);
                }
                if let Some(ho) = n.handle_out {
                    let hs = ui_state.camera.world_to_screen(ho, viewport);
                    painter.line_segment([ps, hs], Stroke::new(1.0, pal.state_ready));
                    painter.circle_filled(hs, 3.2, pal.state_ready);
                }
                let node_col = if idx == 0 { pal.gold_primary } else { pal.state_ready };
                painter.rect_filled(
                    Rect::from_center_size(ps, Vec2::splat(if idx == 0 { 6.5 } else { 5.5 })),
                    if n.node_type == NodeType::Cusp { 0.0 } else { 3.0 },
                    node_col,
                );
            }
            let mode_lbl = if is_pen {
                if let Some(last) = nodes.last() {
                    let dist = last.pos.distance_to(preview_target) * f;
                    let ang = (preview_target.y - last.pos.y)
                        .atan2(preview_target.x - last.pos.x)
                        .to_degrees();
                    if ctrl_down {
                        format!("Pen [Trava 15°] · {dist:.1} {u} · {ang:.0}°")
                    } else {
                        format!("Pen · {dist:.1} {u} · {ang:.1}° · Clique no nó: Recolher alça")
                    }
                } else {
                    "Caneta (Pen) · Prévia ao vivo · Esc: Fim".to_string()
                }
            } else if *force_next_cusp {
                "Bézier [Cúspide] · Arraste: Curva · Enter: Fim".to_string()
            } else {
                "Bézier · C: Cúspide · S: Simetr. · Alt: Quebrar · Enter: Fim".to_string()
            };
            draw_live_hud(ui, painter, &mode_lbl);
        }
        CanvasInteraction::DrawingFreehand { segments, cur_world } => {
            let mut first_pt = None;
            let mut last_pt = None;
            for (pts, is_straight) in segments {
                if first_pt.is_none() {
                    first_pt = pts.first().copied();
                }
                if let Some(lp) = pts.last() {
                    last_pt = Some(*lp);
                }
                if pts.len() >= 2 {
                    let spts: Vec<Pos2> = pts
                        .iter()
                        .map(|p| ui_state.camera.world_to_screen(*p, viewport))
                        .collect();
                    let col = if *is_straight {
                        pal.state_preview
                    } else {
                        preview_col
                    };
                    painter.add(egui::Shape::line(spts, Stroke::new(1.6, col)));
                }
            }
            if let (Some(p0), Some(pn)) = (first_pt, last_pt) {
                let s0 = ui_state.camera.world_to_screen(p0, viewport);
                let sn = ui_state.camera.world_to_screen(pn, viewport);
                if ui_state.tool_cfg.freehand_auto_close && s0.distance(sn) <= 12.0 {
                    painter.circle_stroke(s0, 8.5, Stroke::new(2.0, pal.state_ready));
                }
            }
            let cur_s = ui_state.camera.world_to_screen(*cur_world, viewport);
            if shift_down {
                painter.circle_stroke(cur_s, 8.0, Stroke::new(1.6, pal.gold_hover));
                draw_live_hud(ui, painter, "Borracha Backtrack (Shift)");
            } else if segments.last().map(|s| s.1).unwrap_or(false) {
                draw_live_hud(ui, painter, "Segmento Reto (Tab p/ Curva)");
            } else {
                draw_live_hud(ui, painter, "Mão Livre · Shift: Voltar/Apagar · Tab: Reta");
            }
        }
        CanvasInteraction::DrawingShape {
            tool: ToolKind::Line,
            start_world,
            cur_world,
        } => {
            let (p1, p2) = creators::apply_creation_modifiers(
                ToolKind::Line,
                *start_world,
                *cur_world,
                ctrl_down,
                shift_down,
            );
            let s1 = ui_state.camera.world_to_screen(p1, viewport);
            let s2 = ui_state.camera.world_to_screen(p2, viewport);
            painter.line_segment([s1, s2], Stroke::new(1.6, preview_col));
            painter.circle_filled(s1, 3.0, pal.state_ready);
            painter.circle_filled(s2, 3.0, pal.state_ready);
            let len_mm = p1.distance_to(p2);
            let ang_deg = (p2.y - p1.y).atan2(p2.x - p1.x).to_degrees();
            draw_live_hud(
                ui,
                painter,
                &format!("Compr.: {:.2} {u} · {ang_deg:.1}°", len_mm * f),
            );
        }
        CanvasInteraction::Idle if matches!(ui_state.active_tool, ToolKind::Bezier | ToolKind::Pen) => {
            if let Some(anchor) = ui_state.paused_bezier_anchor {
                let ps = ui_state.camera.world_to_screen(anchor.pos, viewport);
                painter.rect_filled(
                    Rect::from_center_size(ps, Vec2::splat(6.5)),
                    1.0,
                    pal.gold_primary,
                );
            }
            if let Some(hover_pos) = ui.input(|i| i.pointer.latest_pos()) {
                if let Some((_, _, _, pt)) =
                    find_open_bezier_endpoint(app, ui_state, hover_pos, viewport)
                {
                    let sp = ui_state.camera.world_to_screen(pt, viewport);
                    painter.circle_stroke(sp, 8.5, Stroke::new(2.0, pal.state_ready));
                    painter.circle_filled(sp, 3.5, pal.state_ready);
                    draw_live_hud(ui, painter, "Continuar Curva Aberta");
                    return;
                }
                if ui_state.active_tool == ToolKind::Pen {
                    if let Some(hit) = find_pen_auto_add_del_hit(app, ui_state, hover_pos, viewport)
                    {
                        match hit {
                            PenHoverHit::DeleteNode { pos, .. } => {
                                let sp = ui_state.camera.world_to_screen(pos, viewport);
                                painter.circle_stroke(sp, 8.5, Stroke::new(1.8, pal.gold_hover));
                                painter.line_segment(
                                    [Pos2::new(sp.x - 4.0, sp.y), Pos2::new(sp.x + 4.0, sp.y)],
                                    Stroke::new(2.0, pal.gold_hover),
                                );
                                draw_live_hud(ui, painter, "Pen (-): Excluir Nó");
                            }
                            PenHoverHit::InsertOnSeg { pos, .. } => {
                                let sp = ui_state.camera.world_to_screen(pos, viewport);
                                painter.circle_stroke(sp, 8.0, Stroke::new(1.8, pal.state_ready));
                                painter.line_segment(
                                    [Pos2::new(sp.x - 4.0, sp.y), Pos2::new(sp.x + 4.0, sp.y)],
                                    Stroke::new(1.8, pal.state_ready),
                                );
                                painter.line_segment(
                                    [Pos2::new(sp.x, sp.y - 4.0), Pos2::new(sp.x, sp.y + 4.0)],
                                    Stroke::new(1.8, pal.state_ready),
                                );
                                draw_live_hud(ui, painter, "Pen (+): Inserir Nó");
                            }
                        }
                    }
                }
            }
        }
        _ => {}
    }
}
