//! Ferramenta Forma / Editor de Nós Bézier (`F10`).

use super::{apply_magnetic_snap, draw_live_hud, ToolInputCtx};
use crate::theme;
use crate::ui_state::{CanvasInteraction, UiState};
use bw_app::{AppState, CommitNodeEditReq, MoveNodesBatchReq, NodeEditOp, NodeTopologyOp, NodeTopologyReq};
use bw_cad::{BBox2, NodeType, Point2};
use eframe::egui::{self, Pos2, Rect, Stroke, Vec2};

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
                };
                return;
            }
        }
    }

    ctx.ui_state.interaction = CanvasInteraction::MarqueeNodes {
        start_screen: pos,
        cur_screen: pos,
    };
}

pub fn dragged(ctx: &mut ToolInputCtx<'_>, pos: Pos2, raw_world: Point2) {
    match ctx.ui_state.interaction.clone() {
        CanvasInteraction::DraggingNode {
            entity_id,
            origin_world,
            ..
        } => {
            let snapped = apply_magnetic_snap(raw_world, ctx.app, ctx.ui_state, None);
            ctx.ui_state.interaction = CanvasInteraction::DraggingNode {
                entity_id,
                origin_world,
                cur_world: snapped,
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
                    [r_val; 4]
                };
                ctx.ui_state.interaction = CanvasInteraction::DraggingCornerHandle {
                    entity_id,
                    corner_idx,
                    start_radii,
                    cur_radii: next_r,
                };
            }
        }
        CanvasInteraction::MarqueeNodes { start_screen, .. } => {
            ctx.ui_state.interaction = CanvasInteraction::MarqueeNodes {
                start_screen,
                cur_screen: pos,
            };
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
        } => {
            let dx = cur_world.x - origin_world.x;
            let dy = cur_world.y - origin_world.y;
            if dx.abs() > 1e-4 || dy.abs() > 1e-4 {
                let pairs: Vec<(usize, usize)> = if ctx.ui_state.selected_nodes.is_empty() {
                    ctx.ui_state
                        .selected_node
                        .map(|(_, sp, ni)| vec![(sp, ni)])
                        .unwrap_or_default()
                } else {
                    ctx.ui_state
                        .selected_nodes
                        .iter()
                        .filter(|&&(id, _, _)| id == entity_id)
                        .map(|&(_, sp, ni)| (sp, ni))
                        .collect()
                };
                let _ = ctx.app.move_nodes_batch(MoveNodesBatchReq {
                    entity_id,
                    nodes: pairs,
                    dx,
                    dy,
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
            let _ = ctx.app.commit_node_edit(CommitNodeEditReq {
                entity_id,
                edit: NodeEditOp::MoveHandle {
                    subpath_idx,
                    node_idx,
                    is_out,
                    new_pos: cur_pos,
                },
            });
        }
        CanvasInteraction::DraggingCornerHandle {
            entity_id,
            cur_radii,
            ..
        } => {
            let _ = ctx.app.apply_corner_radii_4(bw_app::CornerRadii4Req {
                ids: vec![entity_id],
                radii: cur_radii,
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
        CanvasInteraction::DraggingCornerHandle { cur_radii, .. } => {
            draw_live_hud(ui, painter, &format!("Raio Canto: {:.1} {u}", cur_radii[0] * f));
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
        } else {
            ui.label("Clique ou arraste uma caixa p/ selecionar nós.");
        }
    });
}
