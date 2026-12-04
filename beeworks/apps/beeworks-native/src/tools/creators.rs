//! Ferramentas de criação rápida (Formas, Bézier, Mão Livre, Texto e Cotas).

use super::{apply_magnetic_snap, draw_flat_polylines, draw_live_hud, ToolInputCtx};
use crate::theme;
use crate::ui_state::{CanvasInteraction, ToastLevel, ToolCreationSettings, ToolKind, UiState};
use bw_app::{
    Add3PointsReq, AddBezierPathReq, AddCommonShapeReq, AddEllipseModeReq, AddEllipseReq,
    AddFreehandReq, AddGridReq, AddImpactReq, AddLineReq, AddPolygonReq, AddRectReq, AddSpiralReq,
    AddStarPolygonReq, AddVectorTextReq, AppState,
};
use bw_cad::{
    create_common_shape, create_ellipse_3_points, create_ellipse_mode,
    create_grid_lines_no_duplicates, create_impact_lines, create_rect_3_points, create_spiral,
    create_star_or_polygon, BezierNode, EllipseMode, Path2D, Point2, SubPath,
};
use eframe::egui::{self, Pos2, Rect, Stroke};

pub fn apply_creation_modifiers(
    tool: ToolKind,
    start: Point2,
    cur: Point2,
    ctrl_down: bool,
    shift_down: bool,
) -> (Point2, Point2) {
    let mut dx = cur.x - start.x;
    let mut dy = cur.y - start.y;

    if ctrl_down {
        if tool == ToolKind::Line || tool == ToolKind::SmartDim {
            let len = (dx * dx + dy * dy).sqrt();
            let ang = dy.atan2(dx);
            let snapped_ang =
                (ang / (std::f64::consts::PI / 12.0)).round() * (std::f64::consts::PI / 12.0);
            dx = len * snapped_ang.cos();
            dy = len * snapped_ang.sin();
        } else {
            let side = dx.abs().max(dy.abs());
            dx = if dx >= 0.0 { side } else { -side };
            dy = if dy >= 0.0 { side } else { -side };
        }
    }

    if shift_down && tool != ToolKind::Line && tool != ToolKind::SmartDim {
        (
            Point2::new(start.x - dx, start.y - dy),
            Point2::new(start.x + dx, start.y + dy),
        )
    } else {
        (start, Point2::new(start.x + dx, start.y + dy))
    }
}

pub fn start_freehand_drag(ctx: &mut ToolInputCtx<'_>, snapped: Point2) {
    ctx.ui_state.interaction = CanvasInteraction::DrawingFreehand {
        points: vec![snapped],
    };
}

pub fn start_shape_drag(ctx: &mut ToolInputCtx<'_>, snapped: Point2) {
    if !matches!(
        ctx.ui_state.active_tool,
        ToolKind::Bezier
            | ToolKind::Rect3Pt
            | ToolKind::Ellipse3Pt
            | ToolKind::Text
            | ToolKind::Measure
            | ToolKind::Simulate
    ) {
        ctx.ui_state.interaction = CanvasInteraction::DrawingShape {
            tool: ctx.ui_state.active_tool,
            start_world: snapped,
            cur_world: snapped,
        };
    }
}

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
        CanvasInteraction::DrawingFreehand { mut points } => {
            if points
                .last()
                .map(|p| p.distance_to(raw_world) > 0.6)
                .unwrap_or(true)
            {
                points.push(raw_world);
            }
            ctx.ui_state.interaction = CanvasInteraction::DrawingFreehand { points };
        }
        _ => {}
    }
}

pub fn finish_interaction(ctx: &mut ToolInputCtx<'_>, finished: CanvasInteraction) {
    match finished {
        CanvasInteraction::DrawingShape {
            tool,
            start_world,
            cur_world,
        } => {
            let (p1, p2) = apply_creation_modifiers(
                tool,
                start_world,
                cur_world,
                ctx.ctrl_down,
                ctx.shift_down,
            );
            commit_quick_shape(ctx.app, ctx.ui_state, tool, p1, p2);
        }
        CanvasInteraction::DrawingFreehand { points } if points.len() >= 2 => {
            let _ = ctx.app.add_freehand_path(AddFreehandReq {
                points,
                simplify_tol_mm: 0.35,
                closed: false,
                pen_index: ctx.ui_state.active_pen_index,
            });
            if let Some(last) = ctx.app.active_tab().doc.entities.last() {
                ctx.ui_state.selected_ids = vec![last.id];
            }
            ctx.ui_state.set_active_tool(ToolKind::Select);
        }
        _ => {}
    }
}

pub fn clicked(ctx: &mut ToolInputCtx<'_>, world: Point2) {
    match ctx.ui_state.active_tool {
        ToolKind::Bezier => handle_bezier_click(world, ctx.app, ctx.ui_state),
        ToolKind::Rect3Pt | ToolKind::Ellipse3Pt => {
            handle_3pt_click(ctx.ui_state.active_tool, world, ctx.app, ctx.ui_state);
        }
        ToolKind::Text => {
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
        _ => {}
    }
}

pub fn commit_bezier_nodes(
    app: &mut AppState,
    ui_state: &mut UiState,
    nodes: Vec<BezierNode>,
    closed: bool,
) {
    if nodes.len() < 2 {
        return;
    }
    let _ = app.add_bezier_path(AddBezierPathReq {
        subpaths: vec![SubPath { nodes, closed }],
        pen_index: ui_state.active_pen_index,
        name: None,
    });
    if let Some(last) = app.active_tab().doc.entities.last() {
        ui_state.selected_ids = vec![last.id];
    }
    ui_state.set_active_tool(ToolKind::Select);
}

fn handle_bezier_click(world: Point2, app: &mut AppState, ui_state: &mut UiState) {
    match &mut ui_state.interaction {
        CanvasInteraction::DrawingBezier { nodes, .. } => {
            if nodes.len() >= 3 && nodes[0].pos.distance_to(world) <= 2.5 {
                let taken = std::mem::take(nodes);
                ui_state.interaction = CanvasInteraction::Idle;
                commit_bezier_nodes(app, ui_state, taken, true);
            } else {
                nodes.push(BezierNode::corner(world));
            }
        }
        _ => {
            ui_state.interaction = CanvasInteraction::DrawingBezier {
                nodes: vec![BezierNode::corner(world)],
                cur_world: world,
            };
        }
    }
}

fn handle_3pt_click(tool: ToolKind, world: Point2, app: &mut AppState, ui_state: &mut UiState) {
    match &mut ui_state.interaction {
        CanvasInteraction::Picking3Points { pts, .. } => {
            pts.push(world);
            if pts.len() >= 3 {
                let (p1, p2, p3) = (pts[0], pts[1], pts[2]);
                ui_state.interaction = CanvasInteraction::Idle;
                let req = Add3PointsReq {
                    p1,
                    p2,
                    p3,
                    pen_index: ui_state.active_pen_index,
                };
                let res = if tool == ToolKind::Rect3Pt {
                    app.add_rect_3_points(req)
                } else {
                    app.add_ellipse_3_points(req)
                };
                match res {
                    Ok(_) => {
                        if let Some(last) = app.active_tab().doc.entities.last() {
                            ui_state.selected_ids = vec![last.id];
                        }
                        ui_state.set_active_tool(ToolKind::Select);
                    }
                    Err(e) => ui_state.notify(ToastLevel::Warn, e),
                }
            }
        }
        _ => {
            ui_state.interaction = CanvasInteraction::Picking3Points {
                pts: vec![world],
                cur_world: world,
            };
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

    let res = match tool {
        ToolKind::Rect => app.add_rectangle(AddRectReq {
            x: min_x,
            y: min_y,
            width: w.max(1.0),
            height: h.max(1.0),
            corner_radius_mm: 0.0,
            pen_index: pen,
            name: None,
        }),
        ToolKind::Ellipse => {
            if ui_state.tool_cfg.ellipse_mode == EllipseMode::Full {
                app.add_ellipse(AddEllipseReq {
                    cx,
                    cy,
                    rx: (w * 0.5).max(0.5),
                    ry: (h * 0.5).max(0.5),
                    pen_index: pen,
                    name: None,
                })
            } else {
                app.add_ellipse_mode(AddEllipseModeReq {
                    cx,
                    cy,
                    rx: (w * 0.5).max(0.5),
                    ry: (h * 0.5).max(0.5),
                    start_deg: ui_state.tool_cfg.ellipse_start_deg,
                    end_deg: ui_state.tool_cfg.ellipse_end_deg,
                    mode: ui_state.tool_cfg.ellipse_mode,
                    pen_index: pen,
                })
            }
        }
        ToolKind::Line => app.add_line(AddLineReq {
            x1: start.x,
            y1: start.y,
            x2: end.x,
            y2: end.y,
            pen_index: pen,
            name: None,
        }),
        ToolKind::Polygon => {
            if ui_state.tool_cfg.poly_is_star {
                app.add_star_polygon(AddStarPolygonReq {
                    cx,
                    cy,
                    outer_r: r,
                    inner_ratio: ui_state.tool_cfg.star_inner_ratio,
                    sides: ui_state.tool_cfg.polygon_sides as usize,
                    is_star: true,
                    pen_index: pen,
                    name: None,
                })
            } else {
                app.add_polygon(AddPolygonReq {
                    cx,
                    cy,
                    radius: r,
                    sides: ui_state.tool_cfg.polygon_sides as usize,
                    pen_index: pen,
                    name: None,
                })
            }
        }
        ToolKind::Star => app.add_star_polygon(AddStarPolygonReq {
            cx,
            cy,
            outer_r: r,
            inner_ratio: ui_state.tool_cfg.star_inner_ratio,
            sides: ui_state.tool_cfg.polygon_sides as usize,
            is_star: true,
            pen_index: pen,
            name: None,
        }),
        ToolKind::Spiral => app.add_spiral(AddSpiralReq {
            cx,
            cy,
            radius_mm: r,
            turns: ui_state.tool_cfg.spiral_turns,
            logarithmic: ui_state.tool_cfg.spiral_log,
            pen_index: pen,
        }),
        ToolKind::CommonShape => app.add_common_shape(AddCommonShapeReq {
            x: min_x,
            y: min_y,
            width: w.max(2.0),
            height: h.max(2.0),
            kind: ui_state.tool_cfg.common_shape,
            pen_index: pen,
        }),
        ToolKind::GraphPaper => app.add_graph_paper(AddGridReq {
            x: min_x,
            y: min_y,
            width: w.max(4.0),
            height: h.max(4.0),
            cols: ui_state.tool_cfg.grid_cols.max(1),
            rows: ui_state.tool_cfg.grid_rows.max(1),
            pen_index: pen,
        }),
        ToolKind::TableGrid => app.add_table_grid(AddGridReq {
            x: min_x,
            y: min_y,
            width: w.max(4.0),
            height: h.max(4.0),
            cols: ui_state.tool_cfg.grid_cols.max(1),
            rows: ui_state.tool_cfg.grid_rows.max(1),
            pen_index: pen,
        }),
        ToolKind::Impact => app.add_impact(AddImpactReq {
            cx,
            cy,
            outer_r: r,
            inner_r: (r * (ui_state.tool_cfg.impact_inner_pct / 100.0)).max(1.0),
            rays: ui_state.tool_cfg.impact_rays.max(4),
            pen_index: pen,
        }),
        _ => return,
    };

    match res {
        Ok(_) => {
            if let Some(last) = app.active_tab().doc.entities.last() {
                ui_state.selected_ids = vec![last.id];
            }
            ui_state.set_active_tool(ToolKind::Select);
        }
        Err(e) => ui_state.notify(ToastLevel::Warn, e),
    }
}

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
    let r = (w.max(h) * 0.5).max(1.5);

    match tool {
        ToolKind::Ellipse => {
            let rx = (w * 0.5).max(0.5);
            let ry = (h * 0.5).max(0.5);
            if cfg.ellipse_mode == EllipseMode::Full {
                Path2D::ellipse(cx, cy, rx, ry).ok()
            } else {
                create_ellipse_mode(
                    cx,
                    cy,
                    rx,
                    ry,
                    cfg.ellipse_start_deg,
                    cfg.ellipse_end_deg,
                    cfg.ellipse_mode,
                )
                .ok()
            }
        }
        ToolKind::Polygon => create_star_or_polygon(
            cx,
            cy,
            r,
            cfg.star_inner_ratio,
            (cfg.polygon_sides as usize).max(3),
            cfg.poly_is_star,
        )
        .ok(),
        ToolKind::Star => create_star_or_polygon(
            cx,
            cy,
            r,
            cfg.star_inner_ratio,
            (cfg.polygon_sides as usize).max(3),
            true,
        )
        .ok(),
        ToolKind::Spiral => create_spiral(cx, cy, r, cfg.spiral_turns.max(1), cfg.spiral_log).ok(),
        ToolKind::CommonShape => {
            create_common_shape(min_x, min_y, w.max(1.0), h.max(1.0), cfg.common_shape).ok()
        }
        ToolKind::GraphPaper | ToolKind::TableGrid => create_grid_lines_no_duplicates(
            min_x,
            min_y,
            w.max(2.0),
            h.max(2.0),
            cfg.grid_cols.max(1),
            cfg.grid_rows.max(1),
        )
        .ok(),
        ToolKind::Impact => {
            let outer_r = r.max(2.0);
            let inner_r = (outer_r * (cfg.impact_inner_pct / 100.0)).max(0.8);
            create_impact_lines(cx, cy, outer_r, inner_r, cfg.impact_rays.max(4)).ok()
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

    match &ui_state.interaction {
        CanvasInteraction::DrawingShape {
            tool,
            start_world,
            cur_world,
        } => {
            let pal = theme::from_ui(ui);
            let preview_col = if pal.dark { pal.gold_primary } else { pal.gold_hover };
            let (m1, m2) =
                apply_creation_modifiers(*tool, *start_world, *cur_world, ctrl_down, shift_down);
            let p1 = ui_state.camera.world_to_screen(m1, viewport);
            let p2 = ui_state.camera.world_to_screen(m2, viewport);
            let r = Rect::from_two_pos(p1, p2);
            match tool {
                ToolKind::Line => {
                    painter.line_segment([p1, p2], Stroke::new(1.5, preview_col));
                    let dist = m1.distance_to(m2) * f;
                    let ang = (m2.y - m1.y).atan2(m2.x - m1.x).to_degrees();
                    draw_live_hud(ui, painter, &format!("{dist:.1} {u} · {ang:.1}°"));
                }
                ToolKind::Rect => {
                    painter.rect_stroke(
                        r,
                        0.0,
                        Stroke::new(1.5, preview_col),
                        egui::StrokeKind::Outside,
                    );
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
                _ => {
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
        }
        CanvasInteraction::DrawingFreehand { points } => {
            let pal = theme::from_ui(ui);
            let preview_col = if pal.dark { pal.gold_primary } else { pal.gold_hover };
            if points.len() >= 2 {
                let spts: Vec<Pos2> = points
                    .iter()
                    .map(|p| ui_state.camera.world_to_screen(*p, viewport))
                    .collect();
                painter.add(egui::Shape::line(spts, Stroke::new(1.6, preview_col)));
            }
        }
        CanvasInteraction::DrawingBezier { nodes, cur_world } => {
            let pal = theme::from_ui(ui);
            let preview_col = if pal.dark { pal.gold_primary } else { pal.gold_hover };
            let mut spts: Vec<Pos2> = nodes
                .iter()
                .map(|n| ui_state.camera.world_to_screen(n.pos, viewport))
                .collect();
            let cur_s = ui_state.camera.world_to_screen(*cur_world, viewport);
            spts.push(cur_s);
            if spts.len() >= 2 {
                painter.add(egui::Shape::line(spts.clone(), Stroke::new(1.4, preview_col)));
            }
            for pt in spts {
                painter.circle_filled(pt, 3.0, pal.state_ready);
            }
        }
        CanvasInteraction::Picking3Points { pts, cur_world } => {
            let pal = theme::from_ui(ui);
            let preview_col = if pal.dark { pal.gold_primary } else { pal.gold_hover };
            if pts.len() == 2 {
                let path = match ui_state.active_tool {
                    ToolKind::Ellipse3Pt => create_ellipse_3_points(pts[0], pts[1], *cur_world).ok(),
                    _ => create_rect_3_points(pts[0], pts[1], *cur_world).ok(),
                };
                if let Some(p) = path {
                    let flat = p.flatten(0.35);
                    draw_flat_polylines(
                        painter,
                        viewport,
                        &ui_state.camera,
                        &flat,
                        None,
                        Stroke::new(1.6, preview_col),
                    );
                }
            }
            let mut spts: Vec<Pos2> = pts
                .iter()
                .map(|p| ui_state.camera.world_to_screen(*p, viewport))
                .collect();
            spts.push(ui_state.camera.world_to_screen(*cur_world, viewport));
            if spts.len() >= 2 {
                painter.add(egui::Shape::line(
                    spts.clone(),
                    Stroke::new(1.1, pal.state_preview),
                ));
            }
            for pt in spts {
                painter.circle_filled(pt, 3.5, preview_col);
            }
        }
        _ => {}
    }
}
