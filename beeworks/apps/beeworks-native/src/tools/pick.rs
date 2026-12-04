//! Implementação completa da ferramenta `Pick Tool` (Seleção) fiel ao CorelDRAW.
//!
//! Inclui seleção em 2 estágios (`Scale` <-> `RotateSkew`), pivô arrastável com snap,
//! seleção em grupo + `Ctrl+clique` em filho, `Alt+clique` (*dig-through*), `Alt+arrasto`
//! por cruzamento, mover *marquee* com botão direito, duplicação em voo (`RMB`/`Space`/`Numpad +`)
//! e limiar anti-arrasto acidental (`START_DRAG_DISTANCE_PX`).

use super::{
    apply_magnetic_snap, compute_preview_transform, compute_resize_params, draw_live_hud,
    expand_group_selection, hit_test_edge_entities_stack, hit_test_entities_stack,
    hit_test_entity, marquee_matches_entity, ToolInputCtx, START_DRAG_DISTANCE_PX,
};
use crate::theme;
use crate::ui::icons::draw_origin_reticle;
use crate::ui_state::{CanvasInteraction, SelectionTransformMode, ToolKind, UiState};
use bw_app::{
    Anchor9Dto, AppState, BooleanOpDto, BooleanReq, DuplicateReq, PasteReq, SetBoundsReq,
    TransformReq,
};
use bw_cad::{BBox2, Point2};
use eframe::egui::{self, CursorIcon, Pos2, Rect, Stroke, Vec2};

/// Retorna as 8 alças periféricas da caixa de seleção em coordenadas de tela.
pub fn handle_positions(r: Rect) -> [(Anchor9Dto, Pos2); 8] {
    let cx = (r.min.x + r.max.x) * 0.5;
    let cy = (r.min.y + r.max.y) * 0.5;
    [
        (Anchor9Dto::TopLeft, r.left_top()),
        (Anchor9Dto::TopCenter, Pos2::new(cx, r.min.y)),
        (Anchor9Dto::TopRight, r.right_top()),
        (Anchor9Dto::MidRight, Pos2::new(r.max.x, cy)),
        (Anchor9Dto::BottomRight, r.right_bottom()),
        (Anchor9Dto::BottomCenter, Pos2::new(cx, r.max.y)),
        (Anchor9Dto::BottomLeft, r.left_bottom()),
        (Anchor9Dto::MidLeft, Pos2::new(r.min.x, cy)),
    ]
}

pub fn cursor_for_handle(anchor: Anchor9Dto) -> CursorIcon {
    match anchor {
        Anchor9Dto::TopLeft | Anchor9Dto::BottomRight => CursorIcon::ResizeNwSe,
        Anchor9Dto::TopRight | Anchor9Dto::BottomLeft => CursorIcon::ResizeNeSw,
        Anchor9Dto::MidLeft | Anchor9Dto::MidRight => CursorIcon::ResizeHorizontal,
        Anchor9Dto::TopCenter | Anchor9Dto::BottomCenter => CursorIcon::ResizeVertical,
        Anchor9Dto::Center => CursorIcon::Move,
    }
}

const CENTER_HANDLE_RADIUS_PX: f32 = 13.0;

pub fn hover_cursor(
    pos: Pos2,
    viewport: Rect,
    app: &AppState,
    ui_state: &UiState,
) -> CursorIcon {
    if let Some(bb) = ui_state.selection_bbox(&app.active_tab().doc.entities) {
        let tl = ui_state
            .camera
            .world_to_screen(Point2::new(bb.min_x, bb.min_y), viewport);
        let br = ui_state
            .camera
            .world_to_screen(Point2::new(bb.max_x, bb.max_y), viewport);
        let r = Rect::from_two_pos(tl, br);
        if ui_state.transform_mode == SelectionTransformMode::RotateSkew {
            let pivot_mm = ui_state.rotate_pivot_mm.unwrap_or_else(|| bb.center());
            let pivot_s = ui_state.camera.world_to_screen(pivot_mm, viewport);
            if pivot_s.distance(pos) <= 12.0 {
                return CursorIcon::Move;
            }
        }
        if let Some((anchor, _)) = handle_positions(r)
            .into_iter()
            .find(|(_, hp)| hp.distance(pos) <= 11.0)
        {
            return match ui_state.transform_mode {
                SelectionTransformMode::Scale => cursor_for_handle(anchor),
                SelectionTransformMode::RotateSkew => CursorIcon::PointingHand,
            };
        }
        if r.center().distance(pos) <= CENTER_HANDLE_RADIUS_PX {
            return CursorIcon::Move;
        }
    }
    let world = ui_state.camera.screen_to_world(pos, viewport);
    if hit_test_entity(
        &app.active_tab().doc.entities,
        world,
        ui_state.camera.px_per_mm,
    )
    .is_some()
    {
        return CursorIcon::Move;
    }
    CursorIcon::Default
}

/// Atualiza teclas em voo durante arrasto (`RMB`, `Space`, `Numpad +`) para duplicação rápida.
pub fn poll_in_flight_modifiers(ui: &egui::Ui, ui_state: &mut UiState) {
    if let CanvasInteraction::DraggingSelection { duplicate_on_drop, .. } = &mut ui_state.interaction {
        let rmb = ui.input(|i| i.pointer.secondary_clicked());
        let space = ui.input(|i| i.key_pressed(egui::Key::Space));
        let num_plus = ui.input(|i| i.key_pressed(egui::Key::Plus));
        if rmb || num_plus {
            *duplicate_on_drop = !*duplicate_on_drop;
        } else if space {
            *duplicate_on_drop = true;
        }
    }
}

pub fn start_drag(ctx: &mut ToolInputCtx<'_>, pos: Pos2, raw_world: Point2) {
    // Alça azul de Arco/Setor: só oferecida quando não colide com as alças de escala.
    if super::shapes_core::start_arc_handle_drag(ctx, pos) {
        return;
    }
    if let Some(bb) = ctx
        .ui_state
        .selection_bbox(&ctx.app.active_tab().doc.entities)
    {
        let tl = ctx
            .ui_state
            .camera
            .world_to_screen(Point2::new(bb.min_x, bb.min_y), ctx.viewport);
        let br = ctx
            .ui_state
            .camera
            .world_to_screen(Point2::new(bb.max_x, bb.max_y), ctx.viewport);
        let r = Rect::from_two_pos(tl, br);

        if ctx.ui_state.transform_mode == SelectionTransformMode::RotateSkew {
            let pivot_mm = ctx.ui_state.rotate_pivot_mm.unwrap_or_else(|| bb.center());
            let pivot_s = ctx.ui_state.camera.world_to_screen(pivot_mm, ctx.viewport);
            if pivot_s.distance(pos) <= 12.0 {
                ctx.ui_state.interaction = CanvasInteraction::DraggingPivot { pivot_mm };
                return;
            }
        }

        if let Some((anchor, _)) = handle_positions(r)
            .into_iter()
            .find(|(_, hp)| hp.distance(pos) <= 11.0)
        {
            match ctx.ui_state.transform_mode {
                SelectionTransformMode::Scale => {
                    ctx.ui_state.interaction = CanvasInteraction::ResizingHandle {
                        anchor,
                        start_bbox: bb,
                        cur_world: raw_world,
                        from_center: ctx.ctrl_down,
                        keep_aspect: ctx.shift_down || ctx.ui_state.prop_buf.lock_aspect,
                    };
                }
                SelectionTransformMode::RotateSkew => {
                    let pivot_mm = ctx.ui_state.rotate_pivot_mm.unwrap_or_else(|| bb.center());
                    let is_corner = matches!(
                        anchor,
                        Anchor9Dto::TopLeft
                            | Anchor9Dto::TopRight
                            | Anchor9Dto::BottomLeft
                            | Anchor9Dto::BottomRight
                    );
                    if is_corner {
                        let ang = (raw_world.y - pivot_mm.y).atan2(raw_world.x - pivot_mm.x);
                        ctx.ui_state.interaction = CanvasInteraction::RotatingSelection {
                            pivot_mm,
                            start_angle_rad: ang,
                            delta_deg: 0.0,
                        };
                    } else {
                        ctx.ui_state.interaction = CanvasInteraction::SkewingSelection {
                            edge: anchor,
                            start_bbox: bb,
                            pivot_mm,
                            skew_x_deg: 0.0,
                            skew_y_deg: 0.0,
                        };
                    }
                }
            }
            return;
        }
        // Alça central `X` da seleção atual permite arrastar sem precisar mirar na linha externa.
        if r.center().distance(pos) <= CENTER_HANDLE_RADIUS_PX {
            ctx.ui_state.interaction = CanvasInteraction::DraggingSelection {
                origin_world: raw_world,
                cur_world: raw_world,
                start_screen: pos,
                start_bbox: bb,
                duplicate_on_drop: false,
            };
            return;
        }
    }

    if let Some(hit_id) = hit_test_entity(
        &ctx.app.active_tab().doc.entities,
        raw_world,
        ctx.ui_state.camera.px_per_mm,
    ) {
        if !ctx.ui_state.selected_ids.contains(&hit_id) {
            let expanded = expand_group_selection(&ctx.app.active_tab().doc, hit_id, ctx.ctrl_down);
            if ctx.shift_down {
                for id in expanded {
                    if !ctx.ui_state.selected_ids.contains(&id) {
                        ctx.ui_state.selected_ids.push(id);
                    }
                }
            } else {
                ctx.ui_state.selected_ids = expanded;
            }
            ctx.ui_state.transform_mode = SelectionTransformMode::Scale;
            ctx.ui_state.rotate_pivot_mm = None;
        }
        if let Some(bb) = ctx
            .ui_state
            .selection_bbox(&ctx.app.active_tab().doc.entities)
        {
            ctx.ui_state.interaction = CanvasInteraction::DraggingSelection {
                origin_world: raw_world,
                cur_world: raw_world,
                start_screen: pos,
                start_bbox: bb,
                duplicate_on_drop: false,
            };
        }
    } else {
        if !ctx.shift_down {
            ctx.ui_state.selected_ids.clear();
            ctx.ui_state.transform_mode = SelectionTransformMode::Scale;
            ctx.ui_state.rotate_pivot_mm = None;
        }
        ctx.ui_state.interaction = CanvasInteraction::MarqueeSelect {
            start_screen: pos,
            cur_screen: pos,
            last_pointer: pos,
        };
    }
}

pub fn dragged(ctx: &mut ToolInputCtx<'_>, pos: Pos2, raw_world: Point2) {
    match ctx.ui_state.interaction.clone() {
        CanvasInteraction::DraggingSelection {
            origin_world,
            start_screen,
            start_bbox,
            duplicate_on_drop,
            ..
        } => {
            // Limiar anti-arrasto acidental (StartDragDistance)
            if pos.distance(start_screen) < START_DRAG_DISTANCE_PX && !duplicate_on_drop {
                return;
            }
            let mut target = raw_world;
            if ctx.ctrl_down {
                if (raw_world.x - origin_world.x).abs() >= (raw_world.y - origin_world.y).abs() {
                    target.y = origin_world.y;
                } else {
                    target.x = origin_world.x;
                }
            }
            let dx0 = target.x - origin_world.x;
            let dy0 = target.y - origin_world.y;
            let moved_bb = BBox2 {
                min_x: start_bbox.min_x + dx0,
                min_y: start_bbox.min_y + dy0,
                max_x: start_bbox.max_x + dx0,
                max_y: start_bbox.max_y + dy0,
            };
            let snapped = apply_magnetic_snap(target, ctx.app, ctx.ui_state, Some(moved_bb));
            ctx.ui_state.interaction = CanvasInteraction::DraggingSelection {
                origin_world,
                cur_world: snapped,
                start_screen,
                start_bbox,
                duplicate_on_drop,
            };
        }
        CanvasInteraction::ResizingHandle {
            anchor,
            start_bbox,
            ..
        } => {
            let snapped = apply_magnetic_snap(raw_world, ctx.app, ctx.ui_state, None);
            ctx.ui_state.interaction = CanvasInteraction::ResizingHandle {
                anchor,
                start_bbox,
                cur_world: snapped,
                from_center: ctx.ctrl_down,
                keep_aspect: ctx.shift_down || ctx.ui_state.prop_buf.lock_aspect,
            };
        }
        CanvasInteraction::RotatingSelection {
            pivot_mm,
            start_angle_rad,
            ..
        } => {
            let cur_ang = (raw_world.y - pivot_mm.y).atan2(raw_world.x - pivot_mm.x);
            let mut deg = (cur_ang - start_angle_rad).to_degrees();
            if ctx.ctrl_down {
                deg = (deg / 15.0).round() * 15.0;
            }
            ctx.ui_state.interaction = CanvasInteraction::RotatingSelection {
                pivot_mm,
                start_angle_rad,
                delta_deg: deg,
            };
        }
        CanvasInteraction::SkewingSelection {
            edge,
            start_bbox,
            pivot_mm,
            ..
        } => {
            let (sx, sy) = match edge {
                Anchor9Dto::TopCenter | Anchor9Dto::BottomCenter => {
                    let dx = raw_world.x - pivot_mm.x;
                    let h = (start_bbox.height() * 0.5).max(5.0);
                    let sign = if edge == Anchor9Dto::TopCenter { -1.0 } else { 1.0 };
                    (sign * (dx / h).atan().to_degrees().clamp(-65.0, 65.0), 0.0)
                }
                Anchor9Dto::MidLeft | Anchor9Dto::MidRight => {
                    let dy = raw_world.y - pivot_mm.y;
                    let w = (start_bbox.width() * 0.5).max(5.0);
                    let sign = if edge == Anchor9Dto::MidLeft { -1.0 } else { 1.0 };
                    (0.0, sign * (dy / w).atan().to_degrees().clamp(-65.0, 65.0))
                }
                _ => (0.0, 0.0),
            };
            ctx.ui_state.interaction = CanvasInteraction::SkewingSelection {
                edge,
                start_bbox,
                pivot_mm,
                skew_x_deg: sx,
                skew_y_deg: sy,
            };
        }
        CanvasInteraction::DraggingPivot { .. } => {
            let mut snapped = apply_magnetic_snap(raw_world, ctx.app, ctx.ui_state, None);
            if let Some(bb) = ctx
                .ui_state
                .selection_bbox(&ctx.app.active_tab().doc.entities)
            {
                let c = bb.center();
                let rad = (8.0 / ctx.ui_state.camera.px_per_mm as f64).clamp(0.8, 8.0);
                if raw_world.distance_to(c) <= rad {
                    snapped = c;
                }
            }
            ctx.ui_state.rotate_pivot_mm = Some(snapped);
            ctx.ui_state.interaction = CanvasInteraction::DraggingPivot { pivot_mm: snapped };
        }
        CanvasInteraction::MarqueeSelect {
            mut start_screen,
            mut cur_screen,
            last_pointer,
        } => {
            // Segurar Botão Direito durante Marquee move o retângulo inteiro em voo (re_corel::CStateMarquee)
            if ctx.secondary_down {
                let delta = pos - last_pointer;
                start_screen += delta;
                cur_screen += delta;
            } else {
                cur_screen = pos;
            }
            ctx.ui_state.interaction = CanvasInteraction::MarqueeSelect {
                start_screen,
                cur_screen,
                last_pointer: pos,
            };
        }
        _ => {}
    }
}

pub fn finish_interaction(
    ctx: &mut ToolInputCtx<'_>,
    finished: CanvasInteraction,
    end_pos: Option<Pos2>,
) {
    match finished {
        CanvasInteraction::DraggingSelection {
            origin_world,
            cur_world,
            start_screen,
            duplicate_on_drop,
            ..
        } => {
            let moved_px = end_pos.map(|p| p.distance(start_screen)).unwrap_or(99.0);
            let dx = cur_world.x - origin_world.x;
            let dy = cur_world.y - origin_world.y;
            if (moved_px >= START_DRAG_DISTANCE_PX || duplicate_on_drop)
                && (dx.abs() > 1e-4 || dy.abs() > 1e-4 || duplicate_on_drop)
            {
                if duplicate_on_drop {
                    let prev_len = ctx.app.active_tab().doc.entities.len();
                    let _ = ctx.app.duplicate_selection(DuplicateReq {
                        ids: ctx.ui_state.selected_ids.clone(),
                        dx,
                        dy,
                    });
                    let new_ids: Vec<u64> = ctx
                        .app
                        .active_tab()
                        .doc
                        .entities
                        .iter()
                        .skip(prev_len)
                        .map(|e| e.id)
                        .collect();
                    if !new_ids.is_empty() {
                        ctx.ui_state.selected_ids = new_ids;
                    }
                } else {
                    let _ = ctx.app.transform_selection(TransformReq {
                        ids: ctx.ui_state.selected_ids.clone(),
                        dx,
                        dy,
                        scale_x: None,
                        scale_y: None,
                        rotate_deg: None,
                        pivot_x: None,
                        pivot_y: None,
                        skew_x_deg: None,
                        skew_y_deg: None,
                    });
                }
                ctx.ui_state.prop_buf.synced_hash = u64::MAX;
            }
        }
        CanvasInteraction::ResizingHandle {
            anchor,
            start_bbox,
            cur_world,
            from_center,
            keep_aspect,
        } => {
            let (opp, width_mm, height_mm, _, _) =
                compute_resize_params(anchor, start_bbox, cur_world, from_center, keep_aspect);
            let _ = ctx.app.set_selection_bounds(SetBoundsReq {
                ids: ctx.ui_state.selected_ids.clone(),
                anchor: opp,
                x_mm: None,
                y_mm: None,
                width_mm,
                height_mm,
                keep_aspect: false,
            });
            ctx.ui_state.prop_buf.synced_hash = u64::MAX;
        }
        CanvasInteraction::RotatingSelection {
            pivot_mm,
            delta_deg,
            ..
        } => {
            if delta_deg.abs() > 1e-3 {
                let _ = ctx.app.transform_selection(TransformReq {
                    ids: ctx.ui_state.selected_ids.clone(),
                    dx: 0.0,
                    dy: 0.0,
                    scale_x: None,
                    scale_y: None,
                    rotate_deg: Some(delta_deg),
                    pivot_x: Some(pivot_mm.x),
                    pivot_y: Some(pivot_mm.y),
                    skew_x_deg: None,
                    skew_y_deg: None,
                });
                ctx.ui_state.prop_buf.synced_hash = u64::MAX;
            }
        }
        CanvasInteraction::SkewingSelection {
            pivot_mm,
            skew_x_deg,
            skew_y_deg,
            ..
        } => {
            if skew_x_deg.abs() > 1e-3 || skew_y_deg.abs() > 1e-3 {
                let _ = ctx.app.transform_selection(TransformReq {
                    ids: ctx.ui_state.selected_ids.clone(),
                    dx: 0.0,
                    dy: 0.0,
                    scale_x: None,
                    scale_y: None,
                    rotate_deg: None,
                    pivot_x: Some(pivot_mm.x),
                    pivot_y: Some(pivot_mm.y),
                    skew_x_deg: Some(skew_x_deg),
                    skew_y_deg: Some(skew_y_deg),
                });
                ctx.ui_state.prop_buf.synced_hash = u64::MAX;
            }
        }
        CanvasInteraction::MarqueeSelect {
            start_screen,
            cur_screen,
            ..
        } => {
            let w1 = ctx
                .ui_state
                .camera
                .screen_to_world(start_screen, ctx.viewport);
            let w2 = ctx.ui_state.camera.screen_to_world(cur_screen, ctx.viewport);
            let sel_bb = BBox2 {
                min_x: w1.x.min(w2.x),
                min_y: w1.y.min(w2.y),
                max_x: w1.x.max(w2.x),
                max_y: w1.y.max(w2.y),
            };
            let is_crossing = cur_screen.x < start_screen.x || ctx.alt_down;
            let mut hit_ids: Vec<u64> = Vec::new();
            for ent in &ctx.app.active_tab().doc.entities {
                if !ent.visible || ent.locked {
                    continue;
                }
                if let Some(eb) = ent.path.bbox(0.1) {
                    if marquee_matches_entity(ent, eb, sel_bb, is_crossing) {
                        hit_ids.extend(expand_group_selection(&ctx.app.active_tab().doc, ent.id, false));
                    }
                }
            }
            if !ctx.shift_down {
                ctx.ui_state.clear_dim_selection();
                ctx.ui_state.selected_guide_idx = None;
            }
            for id in hit_ids {
                if !ctx.ui_state.selected_ids.contains(&id) {
                    ctx.ui_state.selected_ids.push(id);
                }
            }
            // Select any technical dimensions touched/enclosed by the marquee box
            if ctx.ui_state.camera.show_dimensions {
                let marquee_screen = Rect::from_two_pos(start_screen, cur_screen);
                let tab = ctx.app.active_tab();
                let f = ctx.ui_state.unit_mode.factor();
                let u = ctx.ui_state.unit_mode.label();
                for dim in &tab.dimensions {
                    let pill = super::smart_dim::dim_pill_rect(
                        dim,
                        ctx.viewport,
                        &ctx.ui_state.camera,
                        &tab.doc,
                        f,
                        u,
                    );
                    if marquee_screen.intersects(pill) && !ctx.ui_state.selected_dim_ids.contains(&dim.id)
                    {
                        ctx.ui_state.selected_dim_ids.push(dim.id);
                    }
                }
                ctx.ui_state.selected_dim_id = ctx.ui_state.selected_dim_ids.last().copied();
            }
        }
        _ => {}
    }
}

pub fn clicked(ctx: &mut ToolInputCtx<'_>, raw_world: Point2) {
    ctx.ui_state.selected_raster_id = ctx
        .app
        .active_tab()
        .doc
        .rasters
        .iter()
        .find(|r| {
            raw_world.x >= r.pos_mm.x
                && raw_world.x <= r.pos_mm.x + r.width_mm
                && raw_world.y >= r.pos_mm.y
                && raw_world.y <= r.pos_mm.y + r.height_mm
        })
        .map(|r| r.id);

    let stack = if ctx.alt_down {
        hit_test_entities_stack(
            &ctx.app.active_tab().doc.entities,
            raw_world,
            ctx.ui_state.camera.px_per_mm,
        )
    } else {
        hit_test_edge_entities_stack(
            &ctx.app.active_tab().doc.entities,
            raw_world,
            ctx.ui_state.camera.px_per_mm,
        )
    };

    if stack.is_empty() && !ctx.shift_down && !ctx.alt_down {
        if let Some(bb) = ctx.ui_state.selection_bbox(&ctx.app.active_tab().doc.entities) {
            let click_s = ctx.ui_state.camera.world_to_screen(raw_world, ctx.viewport);
            let center_s = ctx.ui_state.camera.world_to_screen(bb.center(), ctx.viewport);
            if click_s.distance(center_s) <= CENTER_HANDLE_RADIUS_PX {
                ctx.ui_state.transform_mode = match ctx.ui_state.transform_mode {
                    SelectionTransformMode::Scale => SelectionTransformMode::RotateSkew,
                    SelectionTransformMode::RotateSkew => SelectionTransformMode::Scale,
                };
                return;
            }
        }
    }

    if let Some(&top_id) = stack.first() {
        // Alt+clique cicla entre objetos empilhados no mesmo ponto (*dig-through*)
        let chosen_id = if ctx.alt_down && stack.len() > 1 {
            let same_spot = ctx
                .ui_state
                .last_click_world
                .map(|p| p.distance_to(raw_world) <= 2.5)
                .unwrap_or(false);
            if same_spot {
                ctx.ui_state.alt_click_cycle_idx = (ctx.ui_state.alt_click_cycle_idx + 1) % stack.len();
            } else {
                ctx.ui_state.alt_click_cycle_idx = 0;
            }
            ctx.ui_state.last_click_world = Some(raw_world);
            stack[ctx.ui_state.alt_click_cycle_idx]
        } else {
            ctx.ui_state.alt_click_cycle_idx = 0;
            ctx.ui_state.last_click_world = Some(raw_world);
            top_id
        };

        let expanded = expand_group_selection(&ctx.app.active_tab().doc, chosen_id, ctx.ctrl_down);
        if ctx.shift_down {
            let all_selected = expanded
                .iter()
                .all(|id| ctx.ui_state.selected_ids.contains(id));
            if all_selected {
                ctx.ui_state.selected_ids.retain(|id| !expanded.contains(id));
            } else {
                for id in expanded {
                    if !ctx.ui_state.selected_ids.contains(&id) {
                        ctx.ui_state.selected_ids.push(id);
                    }
                }
            }
        } else if !ctx.alt_down && ctx.ui_state.selected_ids == expanded {
            ctx.ui_state.transform_mode = match ctx.ui_state.transform_mode {
                SelectionTransformMode::Scale => SelectionTransformMode::RotateSkew,
                SelectionTransformMode::RotateSkew => SelectionTransformMode::Scale,
            };
        } else {
            ctx.ui_state.selected_ids = expanded;
            ctx.ui_state.transform_mode = SelectionTransformMode::Scale;
            ctx.ui_state.rotate_pivot_mm = None;
        }
    } else if !ctx.shift_down {
        ctx.ui_state.selected_ids.clear();
        ctx.ui_state.transform_mode = SelectionTransformMode::Scale;
        ctx.ui_state.rotate_pivot_mm = None;
    }
}

pub fn double_clicked(ctx: &mut ToolInputCtx<'_>, raw_world: Point2) -> bool {
    if let Some(hit_id) = hit_test_entity(
        &ctx.app.active_tab().doc.entities,
        raw_world,
        ctx.ui_state.camera.px_per_mm,
    ) {
        ctx.ui_state.selected_ids = vec![hit_id];
        ctx.ui_state.set_active_tool(ToolKind::NodeEdit);
        return true;
    }
    false
}

/// Desenha moldura de seleção em 2 estágios (escala vs rotação/skew + pivô arrastável).
pub fn draw_selection_overlay(
    painter: &egui::Painter,
    viewport: Rect,
    app: &AppState,
    ui_state: &UiState,
) {
    let Some(base_bb) = ui_state.selection_bbox(&app.active_tab().doc.entities) else {
        return;
    };
    let preview = compute_preview_transform(&ui_state.interaction);
    let bb = if let Some((xform, _)) = preview {
        let corners = [
            xform.apply(Point2::new(base_bb.min_x, base_bb.min_y)),
            xform.apply(Point2::new(base_bb.max_x, base_bb.min_y)),
            xform.apply(Point2::new(base_bb.max_x, base_bb.max_y)),
            xform.apply(Point2::new(base_bb.min_x, base_bb.max_y)),
        ];
        BBox2::from_points(&corners).unwrap_or(base_bb)
    } else {
        base_bb
    };

    let tl = ui_state
        .camera
        .world_to_screen(Point2::new(bb.min_x, bb.min_y), viewport);
    let br = ui_state
        .camera
        .world_to_screen(Point2::new(bb.max_x, bb.max_y), viewport);
    let pal = theme::palette(ui_state.dark_theme);
    let r = Rect::from_two_pos(tl, br);
    painter.rect_stroke(
        r,
        0.0,
        Stroke::new(1.0, pal.state_preview),
        egui::StrokeKind::Outside,
    );

    match ui_state.transform_mode {
        SelectionTransformMode::Scale => {
            let c = r.center();
            painter.line_segment(
                [Pos2::new(c.x - 4.0, c.y - 4.0), Pos2::new(c.x + 4.0, c.y + 4.0)],
                Stroke::new(1.1, pal.state_preview),
            );
            painter.line_segment(
                [Pos2::new(c.x + 4.0, c.y - 4.0), Pos2::new(c.x - 4.0, c.y + 4.0)],
                Stroke::new(1.1, pal.state_preview),
            );
            for (_, pt) in handle_positions(r) {
                let h_rect = Rect::from_center_size(pt, Vec2::splat(7.0));
                painter.rect_filled(h_rect, 1.0, pal.bg_canvas_bed);
                painter.rect_stroke(
                    h_rect,
                    1.0,
                    Stroke::new(1.3, pal.gold_primary),
                    egui::StrokeKind::Outside,
                );
            }
        }
        SelectionTransformMode::RotateSkew => {
            let pivot_w = match &ui_state.interaction {
                CanvasInteraction::DraggingPivot { pivot_mm } => *pivot_mm,
                _ => ui_state.rotate_pivot_mm.unwrap_or_else(|| bb.center()),
            };
            let pivot_s = ui_state.camera.world_to_screen(pivot_w, viewport);
            draw_origin_reticle(painter, pivot_s, &pal);

            for (anchor, pt) in handle_positions(r) {
                let is_corner = matches!(
                    anchor,
                    Anchor9Dto::TopLeft
                        | Anchor9Dto::TopRight
                        | Anchor9Dto::BottomLeft
                        | Anchor9Dto::BottomRight
                );
                if is_corner {
                    painter.circle_filled(pt, 4.5, pal.bg_canvas_bed);
                    painter.circle_stroke(pt, 4.5, Stroke::new(1.5, pal.gold_primary));
                    painter.circle_filled(pt, 1.5, pal.gold_hover);
                } else {
                    let skew_rect = Rect::from_center_size(pt, Vec2::new(8.0, 4.5));
                    painter.rect_filled(skew_rect, 1.0, pal.bg_canvas_bed);
                    painter.rect_stroke(
                        skew_rect,
                        1.0,
                        Stroke::new(1.3, pal.state_ready),
                        egui::StrokeKind::Outside,
                    );
                }
            }
        }
    }
}

pub fn draw_interaction_overlay(
    ui: &egui::Ui,
    painter: &egui::Painter,
    ui_state: &UiState,
    alt_down: bool,
    f: f64,
    u: &str,
) {
    let pal = theme::from_ui(ui);
    match &ui_state.interaction {
        CanvasInteraction::MarqueeSelect {
            start_screen,
            cur_screen,
            ..
        } => {
            let r = Rect::from_two_pos(*start_screen, *cur_screen);
            let is_crossing = cur_screen.x < start_screen.x || alt_down;
            if is_crossing {
                painter.rect_filled(r, 0.0, pal.state_ready.gamma_multiply(0.10));
                let pts = [
                    r.left_top(),
                    r.right_top(),
                    r.right_bottom(),
                    r.left_bottom(),
                    r.left_top(),
                ];
                painter.add(egui::Shape::dashed_line(
                    &pts,
                    Stroke::new(1.2, pal.state_ready),
                    5.0,
                    4.0,
                ));
                draw_live_hud(ui, painter, "Cruzamento (Dir→Esq)");
            } else {
                painter.rect_filled(r, 0.0, pal.state_preview.gamma_multiply(0.12));
                painter.rect_stroke(
                    r,
                    0.0,
                    Stroke::new(1.0, pal.state_preview),
                    egui::StrokeKind::Outside,
                );
                if r.width() > 6.0 || r.height() > 6.0 {
                    draw_live_hud(ui, painter, "Janela (Esq→Dir)");
                }
            }
        }
        CanvasInteraction::DraggingSelection {
            origin_world,
            cur_world,
            duplicate_on_drop,
            ..
        } => {
            let dx = (cur_world.x - origin_world.x) * f;
            let dy = (cur_world.y - origin_world.y) * f;
            let txt = if *duplicate_on_drop {
                format!("+ Duplicar  ΔX:{dx:.1}  ΔY:{dy:.1} {u}")
            } else {
                format!("ΔX:{dx:.1}  ΔY:{dy:.1} {u}")
            };
            draw_live_hud(ui, painter, &txt);
        }
        CanvasInteraction::ResizingHandle {
            anchor,
            start_bbox,
            cur_world,
            from_center,
            keep_aspect,
        } => {
            let (_, _, _, new_bb, _) =
                compute_resize_params(*anchor, *start_bbox, *cur_world, *from_center, *keep_aspect);
            draw_live_hud(
                ui,
                painter,
                &format!("L:{:.1} × A:{:.1} {u}", new_bb.width() * f, new_bb.height() * f),
            );
        }
        CanvasInteraction::RotatingSelection { delta_deg, .. } => {
            draw_live_hud(ui, painter, &format!("Rotação: {delta_deg:+.1}°"));
        }
        CanvasInteraction::SkewingSelection {
            skew_x_deg,
            skew_y_deg,
            ..
        } => {
            draw_live_hud(
                ui,
                painter,
                &format!("Inclinação: X:{skew_x_deg:+.1}°  Y:{skew_y_deg:+.1}°"),
            );
        }
        _ => {}
    }
}

pub fn context_menu(response: &egui::Response, app: &mut AppState, ui_state: &mut UiState) {
    let mut ctx_op: Option<fn(&mut AppState, &mut UiState)> = None;
    response.context_menu(|ui| {
        let has_sel = !ui_state.selected_ids.is_empty();
        let has_two = ui_state.selected_ids.len() >= 2;
        let exact_two = ui_state.selected_ids.len() == 2;
        if let Some(dim_id) = ui_state.hovered_dim_id.or(ui_state.selected_dim_id) {
            super::draw_dimension_context_items(ui, app, ui_state, dim_id);
            ui.separator();
        }
        if let Some(g_idx) = ui_state.selected_guide_idx.or(ui_state.hovered_guide_idx) {
            if ui.button("Remover Linha-Guia").clicked() {
                if g_idx < ui_state.camera.guides.len() {
                    ui_state.camera.guides.remove(g_idx);
                }
                ui_state.hovered_guide_idx = None;
                ui_state.selected_guide_idx = None;
                ui.close();
                return;
            }
            ui.separator();
        }
        if ui
            .add_enabled(has_sel, egui::Button::new("Copiar  (Ctrl+C)"))
            .clicked()
        {
            let _ = app.copy_selection(&ui_state.selected_ids);
            ui.close();
        }
        if ui
            .add_enabled(!app.clipboard.is_empty(), egui::Button::new("Colar  (Ctrl+V)"))
            .clicked()
        {
            let _ = app.paste_clipboard(PasteReq {
                dx: ui_state.tool_cfg.dup_dx_mm,
                dy: ui_state.tool_cfg.dup_dy_mm,
            });
            ui.close();
        }
        if ui
            .add_enabled(has_sel, egui::Button::new("Duplicar  (Ctrl+D)"))
            .clicked()
        {
            let _ = app.duplicate_selection(DuplicateReq {
                ids: ui_state.selected_ids.clone(),
                dx: ui_state.tool_cfg.dup_dx_mm,
                dy: ui_state.tool_cfg.dup_dy_mm,
            });
            ui.close();
        }
        ui.separator();
        if ui
            .add_enabled(has_sel, egui::Button::new("Editar Nós  (F10)"))
            .clicked()
        {
            ui_state.set_active_tool(ToolKind::NodeEdit);
            ui.close();
        }
        if ui
            .add_enabled(has_sel, egui::Button::new("Centralizar na Mesa  (P)"))
            .clicked()
        {
            let _ = app.align_selection(bw_app::AlignReq {
                ids: ui_state.selected_ids.clone(),
                op: bw_app::AlignOpDto::CenterOnBed,
            });
            ui.close();
        }
        if ui
            .add_enabled(has_two, egui::Button::new("Agrupar  (Ctrl+G)"))
            .clicked()
        {
            let _ = app.group_selection(&ui_state.selected_ids);
            ui.close();
        }
        if ui
            .add_enabled(has_sel, egui::Button::new("Desagrupar  (Ctrl+U)"))
            .clicked()
        {
            app.ungroup_selection(&ui_state.selected_ids);
            ui.close();
        }
        if ui
            .add_enabled(exact_two, egui::Button::new("Soldar"))
            .clicked()
        {
            let _ = app.boolean_selection(BooleanReq {
                target_id: ui_state.selected_ids[0],
                tool_id: ui_state.selected_ids[1],
                op: BooleanOpDto::Weld,
            });
            ui_state.selected_ids.clear();
            ui.close();
        }
        if ui
            .add_enabled(exact_two, egui::Button::new("Aparar"))
            .clicked()
        {
            let _ = app.boolean_selection(BooleanReq {
                target_id: ui_state.selected_ids[0],
                tool_id: ui_state.selected_ids[1],
                op: BooleanOpDto::Trim,
            });
            ui_state.selected_ids.clear();
            ui.close();
        }
        ui.menu_button("Grupos de Seleção (0..9)", |ui| {
            for slot in 1..=9 {
                let count = ui_state.selection_groups[slot].len();
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(has_sel, egui::Button::new(format!("Salvar {slot}")))
                        .clicked()
                    {
                        ui_state.save_selection_group(slot);
                        ui.close();
                    }
                    if ui
                        .add_enabled(count > 0, egui::Button::new(format!("Alt+{slot} ({count})")))
                        .clicked()
                    {
                        ui_state.recall_selection_group(slot, &app.active_tab().doc.entities);
                        ui.close();
                    }
                });
            }
        });
        if ui
            .add_enabled(has_sel, egui::Button::new("Converter em Curvas  (Ctrl+Q)"))
            .clicked()
        {
            app.convert_to_curves(&ui_state.selected_ids);
            ui.close();
        }
        if ui
            .add_enabled(has_sel, egui::Button::new("Construção  (X)"))
            .clicked()
        {
            app.toggle_construction(&ui_state.selected_ids);
            ui.close();
        }
        ui.separator();
        if ui
            .add_enabled(has_sel, egui::Button::new("Excluir  (Del)"))
            .clicked()
        {
            ctx_op = Some(|a, u| {
                a.delete_entities(&u.selected_ids);
                u.selected_ids.clear();
            });
            ui.close();
        }
    });
    if let Some(op) = ctx_op {
        op(app, ui_state);
    }
}
