use crate::theme::{
    color_from_hex, BG_ELEVATED, BG_GRAPHITE, BG_OBSIDIAN, BORDER_HAIR, GOLD_HOVER, GOLD_PRIMARY,
    INK_MUTED, INK_PRIMARY, INK_SECONDARY, STATE_ALERT, STATE_PREVIEW, STATE_READY,
};
use crate::ui::icons::draw_origin_reticle;
use crate::ui_state::{CanvasInteraction, ToastLevel, ToolKind, UiState};
use bw_app::{
    Add3PointsReq, AddBezierPathReq, AddCommonShapeReq, AddEllipseModeReq, AddEllipseReq,
    AddFreehandReq, AddGridReq, AddImpactReq, AddLineReq, AddPolygonReq, AddRectReq, AddSpiralReq,
    AddStarPolygonReq, AddVectorTextReq, Anchor9Dto, AppState, CommitNodeEditReq, NodeEditOp,
    NodeTopologyOp, NodeTopologyReq, SetBoundsReq, TransformReq, UpsertCanvasDimReq,
};
use bw_cad::{BBox2, BezierNode, EllipseMode, NodeType, Point2, SnapConfig, SnapKind, SubPath};
use eframe::egui::{self, Color32, Pos2, Rect, Stroke, Vec2};

pub fn show_canvas(ui: &mut egui::Ui, app: &mut AppState, ui_state: &mut UiState) {
    let available = ui.available_rect_before_wrap();
    let ruler_size = if ui_state.camera.show_rulers { 20.0 } else { 0.0 };
    let viewport = Rect::from_min_max(
        Pos2::new(available.min.x + ruler_size, available.min.y + ruler_size),
        available.max,
    );
    ui_state.last_viewport = Some(viewport);

    let (bed_w, bed_h) = {
        let doc = &app.active_tab().doc;
        (doc.bed_width_mm, doc.bed_height_mm)
    };
    if ui_state.camera.needs_initial_fit && viewport.width() > 40.0 && viewport.height() > 40.0 {
        ui_state.camera.fit_bed(bed_w, bed_h, viewport);
    }
    if ui_state.zoom_selection_pending {
        ui_state.zoom_selection_pending = false;
        if let Some(bb) = ui_state.selection_bbox(&app.active_tab().doc.entities) {
            ui_state.camera.zoom_to_bbox(bb, viewport);
        }
    }

    let response = ui.allocate_rect(viewport, egui::Sense::click_and_drag());
    let painter = ui.painter_at(viewport);
    painter.rect_filled(viewport, 0.0, BG_OBSIDIAN);

    let bed_tl = ui_state.camera.world_to_screen(Point2::new(0.0, 0.0), viewport);
    let bed_br = ui_state.camera.world_to_screen(Point2::new(bed_w, bed_h), viewport);
    let bed_rect = Rect::from_two_pos(bed_tl, bed_br);
    painter.rect_filled(bed_rect, 0.0, Color32::from_rgb(0x11, 0x13, 0x17));

    if ui_state.camera.show_grid {
        draw_metric_grid(&painter, viewport, bed_rect, bed_w, bed_h, ui_state);
    }
    if ui_state.camera.show_guides {
        draw_guides(&painter, viewport, ui_state);
    }
    painter.rect_stroke(
        bed_rect,
        0.0,
        Stroke::new(1.0, BORDER_HAIR),
        egui::StrokeKind::Outside,
    );
    draw_origin_reticle(&painter, bed_tl);

    draw_rasters(ui.ctx(), &painter, viewport, app, ui_state);
    draw_entities(&painter, viewport, app, ui_state);
    if ui_state.camera.show_dimensions {
        draw_canvas_dimensions(&painter, viewport, app, ui_state);
    }

    if ui_state.active_tool == ToolKind::NodeEdit {
        draw_node_edit_overlay(&painter, viewport, app, ui_state);
    } else {
        draw_selection_overlay(&painter, viewport, app, ui_state);
    }

    if ui_state.sim_playing && app.active_tab().cam_plan.is_some() {
        let dt = ui.input(|i| i.stable_dt);
        ui_state.sim_progress = (ui_state.sim_progress + dt * 0.14 * ui_state.sim_speed) % 1.0;
        ui.ctx().request_repaint();
    }
    draw_cam_overlay(&painter, viewport, app, ui_state);

    handle_canvas_input(ui, &response, viewport, app, ui_state);
    draw_interaction_overlay(&painter, viewport, ui_state);
    draw_measure_overlay(&painter, viewport, ui_state);
    draw_snap_indicator(&painter, viewport, ui_state);

    if ui_state.camera.show_rulers {
        draw_rulers(ui, available, viewport, ui_state);
    }
}

fn draw_metric_grid(
    painter: &egui::Painter,
    viewport: Rect,
    bed_rect: Rect,
    bed_w: f64,
    bed_h: f64,
    ui_state: &UiState,
) {
    let base = ui_state.camera.grid_step_mm.max(5.0);
    let px_per_mm = ui_state.camera.px_per_mm;
    let step_mm = if px_per_mm * (base as f32) < 18.0 {
        base * 2.0
    } else {
        base
    };
    let clipped_bed = bed_rect.intersect(viewport);
    if !clipped_bed.is_positive() {
        return;
    }

    let minor_stroke = Stroke::new(1.0, Color32::from_rgb(0x1B, 0x1E, 0x24));
    let major_stroke = Stroke::new(1.0, Color32::from_rgb(0x23, 0x27, 0x30));

    let mut x = 0.0;
    let mut idx = 0;
    while x <= bed_w + 1e-4 {
        let sx = ui_state.camera.world_to_screen(Point2::new(x, 0.0), viewport).x;
        if sx >= clipped_bed.min.x && sx <= clipped_bed.max.x {
            let st = if idx % 5 == 0 { major_stroke } else { minor_stroke };
            painter.line_segment(
                [Pos2::new(sx, clipped_bed.min.y), Pos2::new(sx, clipped_bed.max.y)],
                st,
            );
        }
        x += step_mm;
        idx += 1;
    }

    let mut y = 0.0;
    idx = 0;
    while y <= bed_h + 1e-4 {
        let sy = ui_state.camera.world_to_screen(Point2::new(0.0, y), viewport).y;
        if sy >= clipped_bed.min.y && sy <= clipped_bed.max.y {
            let st = if idx % 5 == 0 { major_stroke } else { minor_stroke };
            painter.line_segment(
                [Pos2::new(clipped_bed.min.x, sy), Pos2::new(clipped_bed.max.x, sy)],
                st,
            );
        }
        y += step_mm;
        idx += 1;
    }
}

fn pipeline_hash(r: &bw_cad::RasterEntity) -> u64 {
    let b = (r.pipeline.brightness * 100.0).round() as i64 as u64;
    let c = (r.pipeline.contrast * 100.0).round() as i64 as u64;
    let inv = u64::from(r.pipeline.invert);
    let d: u64 = match r.pipeline.dither {
        bw_cad::DitherAlgorithm::Threshold => 1,
        bw_cad::DitherAlgorithm::FloydSteinberg => 2,
        bw_cad::DitherAlgorithm::Atkinson => 3,
    };
    b ^ c.rotate_left(11) ^ inv.rotate_left(23) ^ d.rotate_left(31) ^ (r.grayscale.len() as u64)
}

fn draw_rasters(
    ctx: &egui::Context,
    painter: &egui::Painter,
    viewport: Rect,
    app: &AppState,
    ui_state: &mut UiState,
) {
    let rasters = &app.active_tab().doc.rasters;
    for r in rasters {
        let h_key = pipeline_hash(r);
        let rebuild = match ui_state.raster_textures.get(&r.id) {
            Some((prev_h, _)) => *prev_h != h_key,
            None => true,
        };
        if rebuild {
            let w = r.pixel_width.max(1) as usize;
            let h = r.pixel_height.max(1) as usize;
            let processed = bw_import::apply_raster_pipeline(r);
            let mut rgba = Vec::with_capacity(w * h * 4);
            for idx in 0..(w * h) {
                let g = *processed.get(idx).unwrap_or(&255);
                rgba.extend_from_slice(&[g, g, g, 255]);
            }
            let img = egui::ColorImage::from_rgba_unmultiplied([w, h], &rgba);
            let tex = ctx.load_texture(format!("raster_{}", r.id), img, egui::TextureOptions::NEAREST);
            ui_state.raster_textures.insert(r.id, (h_key, tex));
        }
        if let Some((_, tex)) = ui_state.raster_textures.get(&r.id) {
            let p0 = ui_state.camera.world_to_screen(r.pos_mm, viewport);
            let p1 = ui_state.camera.world_to_screen(
                Point2::new(r.pos_mm.x + r.width_mm, r.pos_mm.y + r.height_mm),
                viewport,
            );
            let rect = Rect::from_two_pos(p0, p1);
            if rect.intersects(viewport) {
                painter.image(
                    tex.id(),
                    rect,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
                if ui_state.selected_raster_id == Some(r.id) {
                    painter.rect_stroke(
                        rect,
                        0.0,
                        Stroke::new(1.4, STATE_PREVIEW),
                        egui::StrokeKind::Outside,
                    );
                }
            }
        }
    }
}

fn draw_entities(painter: &egui::Painter, viewport: Rect, app: &AppState, ui_state: &UiState) {
    let doc = &app.active_tab().doc;
    let view_min = ui_state.camera.screen_to_world(viewport.min, viewport);
    let view_max = ui_state.camera.screen_to_world(viewport.max, viewport);
    let view_bb = BBox2 {
        min_x: view_min.x,
        min_y: view_min.y,
        max_x: view_max.x,
        max_y: view_max.y,
    };

    let flatten_tol = (0.35 / ui_state.camera.px_per_mm as f64).clamp(0.02, 1.5);

    for ent in &doc.entities {
        if !ent.visible {
            continue;
        }
        if let Some(bb) = ent.path.bbox(0.2) {
            if !bb.intersects(view_bb) {
                continue;
            }
        }
        let layer_hex = doc
            .layers
            .iter()
            .find(|l| l.id == ent.layer_id)
            .map(|l| l.color_hex.as_str())
            .unwrap_or("#F5B800");
        let base_color = if ent.is_construction {
            STATE_PREVIEW.gamma_multiply(0.65)
        } else {
            color_from_hex(layer_hex)
        };
        let is_selected = ui_state.selected_ids.contains(&ent.id);
        let stroke = if is_selected {
            Stroke::new(2.0, GOLD_HOVER)
        } else {
            Stroke::new(1.3, base_color)
        };

        for (pts, closed) in ent.path.flatten(flatten_tol) {
            if pts.len() < 2 {
                continue;
            }
            let mut screen_pts: Vec<Pos2> = pts
                .iter()
                .map(|p| ui_state.camera.world_to_screen(*p, viewport))
                .collect();
            if closed && screen_pts.first() != screen_pts.last() {
                if let Some(&first) = screen_pts.first() {
                    screen_pts.push(first);
                }
            }
            painter.add(egui::Shape::line(screen_pts, stroke));
        }
    }
}

fn draw_canvas_dimensions(
    painter: &egui::Painter,
    viewport: Rect,
    app: &AppState,
    ui_state: &UiState,
) {
    let tab = app.active_tab();
    for dim in &tab.dimensions {
        let p_a = ui_state.camera.world_to_screen(dim.a.fallback_pt, viewport);
        let p_b = dim
            .b
            .as_ref()
            .map(|b| ui_state.camera.world_to_screen(b.fallback_pt, viewport))
            .unwrap_or(p_a);
        let p_off = ui_state.camera.world_to_screen(dim.offset_pt, viewport);
        painter.line_segment([p_a, p_off], Stroke::new(1.0, STATE_READY.gamma_multiply(0.6)));
        painter.line_segment([p_b, p_off], Stroke::new(1.0, STATE_READY.gamma_multiply(0.6)));
        painter.text(
            p_off,
            egui::Align2::CENTER_CENTER,
            format!("{:.2} mm", dim.value_mm),
            egui::FontId::monospace(10.5),
            STATE_READY,
        );
    }
}

fn handle_positions(r: Rect) -> [(Anchor9Dto, Pos2); 8] {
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

fn draw_selection_overlay(
    painter: &egui::Painter,
    viewport: Rect,
    app: &AppState,
    ui_state: &UiState,
) {
    let Some(bb) = ui_state.selection_bbox(&app.active_tab().doc.entities) else {
        return;
    };
    let tl = ui_state.camera.world_to_screen(Point2::new(bb.min_x, bb.min_y), viewport);
    let br = ui_state.camera.world_to_screen(Point2::new(bb.max_x, bb.max_y), viewport);
    let r = Rect::from_two_pos(tl, br);
    painter.rect_stroke(
        r,
        0.0,
        Stroke::new(1.0, STATE_PREVIEW),
        egui::StrokeKind::Outside,
    );

    for (_, pt) in handle_positions(r) {
        let h_rect = Rect::from_center_size(pt, Vec2::splat(7.0));
        painter.rect_filled(h_rect, 1.0, BG_OBSIDIAN);
        painter.rect_stroke(
            h_rect,
            1.0,
            Stroke::new(1.3, GOLD_PRIMARY),
            egui::StrokeKind::Outside,
        );
    }
}

fn draw_node_edit_overlay(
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

    for (sp_idx, sp) in ent.path.subpaths.iter().enumerate() {
        for (n_idx, node) in sp.nodes.iter().enumerate() {
            let p_node = ui_state.camera.world_to_screen(node.pos, viewport);
            if let Some(h_in) = node.handle_in {
                let p_in = ui_state.camera.world_to_screen(h_in, viewport);
                painter.line_segment([p_node, p_in], Stroke::new(1.0, STATE_PREVIEW));
                painter.circle_filled(p_in, 3.5, STATE_PREVIEW);
            }
            if let Some(h_out) = node.handle_out {
                let p_out = ui_state.camera.world_to_screen(h_out, viewport);
                painter.line_segment([p_node, p_out], Stroke::new(1.0, STATE_READY));
                painter.circle_filled(p_out, 3.5, STATE_READY);
            }

            let is_sel = ui_state.selected_node == Some((ent_id, sp_idx, n_idx));
            let is_start = n_idx == 0;
            let fill = if is_sel {
                GOLD_PRIMARY
            } else if is_start {
                STATE_READY
            } else {
                BG_OBSIDIAN
            };
            let stroke_col = match node.node_type {
                NodeType::Cusp => GOLD_PRIMARY,
                NodeType::Smooth => STATE_PREVIEW,
                NodeType::Symmetrical => STATE_READY,
            };
            let n_rect = Rect::from_center_size(p_node, Vec2::splat(if is_sel { 8.0 } else { 6.5 }));
            painter.rect_filled(n_rect, if node.node_type == NodeType::Cusp { 0.0 } else { 3.0 }, fill);
            painter.rect_stroke(
                n_rect,
                if node.node_type == NodeType::Cusp { 0.0 } else { 3.0 },
                Stroke::new(1.4, stroke_col),
                egui::StrokeKind::Outside,
            );
        }
    }
}

fn draw_cam_overlay(painter: &egui::Painter, viewport: Rect, app: &AppState, ui_state: &UiState) {
    let Some(plan) = &app.active_tab().cam_plan else {
        return;
    };
    let segs = &plan.toolpath.segments;
    if segs.is_empty() {
        return;
    }

    if ui_state.camera.show_cam_overlay
        || ui_state.active_tool == ToolKind::Simulate
        || ui_state.sim_playing
        || ui_state.sim_progress > 0.0
    {
        for seg in segs {
            let p1 = ui_state.camera.world_to_screen(seg.start, viewport);
            let p2 = ui_state.camera.world_to_screen(seg.end, viewport);
            if matches!(seg.kind, bw_cam::MoveKind::Rapid) {
                painter.line_segment([p1, p2], Stroke::new(0.9, STATE_ALERT.gamma_multiply(0.5)));
            } else {
                painter.line_segment([p1, p2], Stroke::new(1.1, STATE_PREVIEW.gamma_multiply(0.45)));
            }
        }
    }

    if ui_state.sim_playing || ui_state.sim_progress > 0.0 {
        let total = segs.len();
        let cur_idx = ((ui_state.sim_progress * total as f32) as usize).min(total - 1);
        for seg in &segs[..=cur_idx] {
            if !matches!(seg.kind, bw_cam::MoveKind::Rapid) {
                let p1 = ui_state.camera.world_to_screen(seg.start, viewport);
                let p2 = ui_state.camera.world_to_screen(seg.end, viewport);
                painter.line_segment([p1, p2], Stroke::new(2.2, STATE_READY));
            }
        }
        let head = ui_state.camera.world_to_screen(segs[cur_idx].end, viewport);
        painter.circle_filled(head, 5.0, GOLD_PRIMARY);
        painter.circle_stroke(head, 8.0, Stroke::new(1.2, STATE_READY));
    }
}

fn draw_guides(painter: &egui::Painter, viewport: Rect, ui_state: &UiState) {
    let col = STATE_PREVIEW.gamma_multiply(0.65);
    for g in &ui_state.camera.guides {
        if g.axis == "h" {
            let sy = ui_state.camera.world_to_screen(Point2::new(0.0, g.position_mm), viewport).y;
            if sy >= viewport.min.y && sy <= viewport.max.y {
                painter.add(egui::Shape::dashed_line(
                    &[Pos2::new(viewport.min.x, sy), Pos2::new(viewport.max.x, sy)],
                    Stroke::new(1.0, col),
                    5.0,
                    4.0,
                ));
            }
        } else {
            let sx = ui_state.camera.world_to_screen(Point2::new(g.position_mm, 0.0), viewport).x;
            if sx >= viewport.min.x && sx <= viewport.max.x {
                painter.add(egui::Shape::dashed_line(
                    &[Pos2::new(sx, viewport.min.y), Pos2::new(sx, viewport.max.y)],
                    Stroke::new(1.0, col),
                    5.0,
                    4.0,
                ));
            }
        }
    }
}

fn draw_measure_overlay(painter: &egui::Painter, viewport: Rect, ui_state: &UiState) {
    if ui_state.active_tool != ToolKind::Measure {
        return;
    }
    let (Some(p1), Some(p2)) = (ui_state.measure.p1, ui_state.measure.p2) else {
        return;
    };
    let s1 = ui_state.camera.world_to_screen(p1, viewport);
    let s2 = ui_state.camera.world_to_screen(p2, viewport);
    let corner = Pos2::new(s2.x, s1.y);
    painter.add(egui::Shape::dashed_line(
        &[s1, corner, s2],
        Stroke::new(1.0, STATE_READY.gamma_multiply(0.45)),
        3.0,
        3.0,
    ));
    painter.line_segment([s1, s2], Stroke::new(1.8, STATE_READY));
    painter.circle_filled(s1, 3.5, GOLD_PRIMARY);
    painter.circle_filled(s2, 3.5, STATE_READY);

    let f = ui_state.unit_mode.factor();
    let u = ui_state.unit_mode.label();
    let dist = p1.distance_to(p2) * f;
    let dx = (p2.x - p1.x).abs() * f;
    let dy = (p2.y - p1.y).abs() * f;
    let ang = (p2.y - p1.y).atan2(p2.x - p1.x).to_degrees();
    let txt = format!("{dist:.2} {u}  (ΔX:{dx:.2} ΔY:{dy:.2} · {ang:.1}°)");
    let mid = Pos2::new((s1.x + s2.x) * 0.5, (s1.y + s2.y) * 0.5 - 14.0);
    let badge = Rect::from_center_size(mid, Vec2::new((txt.len() as f32) * 6.3 + 12.0, 20.0));
    painter.rect_filled(badge, 3.0, BG_OBSIDIAN);
    painter.rect_stroke(badge, 3.0, Stroke::new(1.0, STATE_READY), egui::StrokeKind::Inside);
    painter.text(
        mid,
        egui::Align2::CENTER_CENTER,
        txt,
        egui::FontId::monospace(10.5),
        STATE_READY,
    );
}

fn apply_magnetic_snap(world: Point2, app: &AppState, ui_state: &mut UiState) -> Point2 {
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
        enable_centers: ui_state.snap.centers,
        enable_grid: ui_state.snap.grid,
        enable_origin: ui_state.snap.origin,
    };
    let hit = bw_cad::find_snap(world, &app.active_tab().doc, &ui_state.selected_ids, &cfg);
    ui_state.hovered_snap = hit;
    let mut out = hit.map(|h| h.point).unwrap_or(world);

    // Additional Snap: Edge-to-Edge alignment (Linha <-> Linha) and User Guides
    let mut best_x: Option<(f64, f64)> = None;
    let mut best_y: Option<(f64, f64)> = None;
    let consider_x = |cand: f64, cur: Point2, best: &mut Option<(f64, f64)>| {
        let d = (cur.x - cand).abs();
        if d <= radius && best.map(|(_, bd)| d < bd).unwrap_or(true) {
            *best = Some((cand, d));
        }
    };
    let consider_y = |cand: f64, cur: Point2, best: &mut Option<(f64, f64)>| {
        let d = (cur.y - cand).abs();
        if d <= radius && best.map(|(_, bd)| d < bd).unwrap_or(true) {
            *best = Some((cand, d));
        }
    };

    if ui_state.snap.edges {
        for ent in &app.active_tab().doc.entities {
            if !ent.visible || ui_state.selected_ids.contains(&ent.id) {
                continue;
            }
            if let Some(bb) = ent.path.bbox(0.2) {
                consider_x(bb.min_x, out, &mut best_x);
                consider_x(bb.max_x, out, &mut best_x);
                consider_x((bb.min_x + bb.max_x) * 0.5, out, &mut best_x);
                consider_y(bb.min_y, out, &mut best_y);
                consider_y(bb.max_y, out, &mut best_y);
                consider_y((bb.min_y + bb.max_y) * 0.5, out, &mut best_y);
            }
        }
    }
    if ui_state.snap.guides {
        for g in &ui_state.camera.guides {
            if g.axis == "v" {
                consider_x(g.position_mm, out, &mut best_x);
            } else {
                consider_y(g.position_mm, out, &mut best_y);
            }
        }
    }

    if let Some((x, _)) = best_x {
        if hit.is_none() || ui_state.snap.edges || ui_state.snap.guides {
            out.x = x;
            ui_state.snap_guide_x = Some(x);
        }
    }
    if let Some((y, _)) = best_y {
        if hit.is_none() || ui_state.snap.edges || ui_state.snap.guides {
            out.y = y;
            ui_state.snap_guide_y = Some(y);
        }
    }

    out
}

fn handle_canvas_input(
    ui: &egui::Ui,
    response: &egui::Response,
    viewport: Rect,
    app: &mut AppState,
    ui_state: &mut UiState,
) {
    let shift_down = ui.input(|i| i.modifiers.shift);
    let alt_down = ui.input(|i| i.modifiers.alt);
    let space_down = ui.input(|i| i.key_down(egui::Key::Space));
    let middle_down = ui.input(|i| i.pointer.middle_down());

    if let Some(hover_pos) = response.hover_pos() {
        let raw_world = ui_state.camera.screen_to_world(hover_pos, viewport);
        let snapped = if ui_state.active_tool != ToolKind::Select {
            apply_magnetic_snap(raw_world, app, ui_state)
        } else {
            ui_state.hovered_snap = None;
            ui_state.snap_guide_x = None;
            ui_state.snap_guide_y = None;
            raw_world
        };
        ui_state.pointer_world_mm = Some(snapped);

        if ui_state.active_tool == ToolKind::Measure
            && ui_state.measure.p1.is_some()
            && !ui_state.measure.locked
        {
            ui_state.measure.p2 = Some(snapped);
        }
        if let CanvasInteraction::DrawingBezier { cur_world, .. } = &mut ui_state.interaction {
            *cur_world = snapped;
        }
        if let CanvasInteraction::Picking3Points { cur_world, .. } = &mut ui_state.interaction {
            *cur_world = snapped;
        }

        let scroll_delta = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll_delta.abs() > 0.1 {
            let factor = (1.0 + scroll_delta * 0.0015).clamp(0.75, 1.35);
            ui_state.camera.zoom_at(hover_pos, viewport, factor);
        }
    }

    // Enter finishes Bezier curve drawing
    if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
        if let CanvasInteraction::DrawingBezier { nodes, .. } =
            std::mem::replace(&mut ui_state.interaction, CanvasInteraction::Idle)
        {
            commit_bezier_nodes(app, ui_state, nodes, false);
        }
    }

    if response.drag_started() {
        if let Some(pos) = response.interact_pointer_pos() {
            let raw_world = ui_state.camera.screen_to_world(pos, viewport);
            let world = apply_magnetic_snap(raw_world, app, ui_state);

            if middle_down || space_down || alt_down || ui_state.active_tool == ToolKind::Pan {
                ui_state.interaction = CanvasInteraction::Panning { last_pos: pos };
            } else if ui_state.active_tool == ToolKind::Zoom {
                ui_state.interaction = CanvasInteraction::ZoomBox {
                    start_screen: pos,
                    cur_screen: pos,
                };
            } else if ui_state.active_tool == ToolKind::NodeEdit {
                start_node_edit_drag(pos, world, viewport, app, ui_state);
            } else if ui_state.active_tool == ToolKind::Freehand {
                ui_state.interaction = CanvasInteraction::DrawingFreehand {
                    points: vec![world],
                };
            } else if ui_state.active_tool == ToolKind::Select {
                // Check 9-point handles first
                if let Some(bb) = ui_state.selection_bbox(&app.active_tab().doc.entities) {
                    let tl = ui_state.camera.world_to_screen(Point2::new(bb.min_x, bb.min_y), viewport);
                    let br = ui_state.camera.world_to_screen(Point2::new(bb.max_x, bb.max_y), viewport);
                    let r = Rect::from_two_pos(tl, br);
                    if let Some((anchor, _)) = handle_positions(r)
                        .into_iter()
                        .find(|(_, hp)| hp.distance(pos) <= 7.0)
                    {
                        ui_state.interaction = CanvasInteraction::ResizingHandle {
                            anchor,
                            start_bbox: bb,
                            last_world: raw_world,
                        };
                        return;
                    }
                }

                if let Some(hit_id) =
                    hit_test_entity(&app.active_tab().doc.entities, raw_world, ui_state.camera.px_per_mm)
                {
                    if !ui_state.selected_ids.contains(&hit_id) {
                        if shift_down {
                            ui_state.selected_ids.push(hit_id);
                        } else {
                            ui_state.selected_ids = vec![hit_id];
                        }
                    }
                    ui_state.interaction = CanvasInteraction::DraggingSelection {
                        last_world: world,
                    };
                } else {
                    if !shift_down {
                        ui_state.selected_ids.clear();
                    }
                    ui_state.interaction = CanvasInteraction::MarqueeSelect {
                        start_screen: pos,
                        cur_screen: pos,
                    };
                }
            } else if !matches!(
                ui_state.active_tool,
                ToolKind::Bezier
                    | ToolKind::Rect3Pt
                    | ToolKind::Ellipse3Pt
                    | ToolKind::Text
                    | ToolKind::Measure
                    | ToolKind::Simulate
            ) {
                ui_state.interaction = CanvasInteraction::DrawingShape {
                    tool: ui_state.active_tool,
                    start_world: world,
                    cur_world: world,
                };
            }
        }
    }

    if response.dragged() {
        if let Some(pos) = response.interact_pointer_pos() {
            let raw_world = ui_state.camera.screen_to_world(pos, viewport);
            let world = apply_magnetic_snap(raw_world, app, ui_state);
            match &mut ui_state.interaction {
                CanvasInteraction::Panning { last_pos } => {
                    let delta = pos - *last_pos;
                    ui_state.camera.center_mm.x -= (delta.x / ui_state.camera.px_per_mm) as f64;
                    ui_state.camera.center_mm.y -= (delta.y / ui_state.camera.px_per_mm) as f64;
                    *last_pos = pos;
                }
                CanvasInteraction::ZoomBox { cur_screen, .. } => {
                    *cur_screen = pos;
                }
                CanvasInteraction::DraggingGuide { axis, pos_mm } => {
                    *pos_mm = if axis == "h" { raw_world.y } else { raw_world.x };
                }
                CanvasInteraction::DraggingSelection { last_world } => {
                    let dx = world.x - last_world.x;
                    let dy = world.y - last_world.y;
                    if dx.abs() > 1e-4 || dy.abs() > 1e-4 {
                        let _ = app.transform_selection(TransformReq {
                            ids: ui_state.selected_ids.clone(),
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
                        *last_world = world;
                    }
                }
                CanvasInteraction::ResizingHandle {
                    anchor,
                    start_bbox,
                    last_world,
                } => {
                    *last_world = raw_world;
                    let a = *anchor;
                    let sb = *start_bbox;
                    apply_handle_resize(app, &ui_state.selected_ids, a, sb, raw_world, shift_down);
                }
                CanvasInteraction::DraggingNode {
                    entity_id,
                    subpath_idx,
                    node_idx,
                    last_world,
                } => {
                    let dx = world.x - last_world.x;
                    let dy = world.y - last_world.y;
                    if dx.abs() > 1e-4 || dy.abs() > 1e-4 {
                        let _ = app.commit_node_edit(CommitNodeEditReq {
                            entity_id: *entity_id,
                            edit: NodeEditOp::MoveNode {
                                subpath_idx: *subpath_idx,
                                node_idx: *node_idx,
                                dx,
                                dy,
                            },
                        });
                        *last_world = world;
                    }
                }
                CanvasInteraction::DraggingBezierHandle {
                    entity_id,
                    subpath_idx,
                    node_idx,
                    is_out,
                } => {
                    let _ = app.commit_node_edit(CommitNodeEditReq {
                        entity_id: *entity_id,
                        edit: NodeEditOp::MoveHandle {
                            subpath_idx: *subpath_idx,
                            node_idx: *node_idx,
                            is_out: *is_out,
                            new_pos: world,
                        },
                    });
                }
                CanvasInteraction::MarqueeSelect { cur_screen, .. } => {
                    *cur_screen = pos;
                }
                CanvasInteraction::DrawingShape { cur_world, .. } => {
                    *cur_world = world;
                }
                CanvasInteraction::DrawingFreehand { points }
                    if points.last().map(|p| p.distance_to(raw_world) > 0.6).unwrap_or(true) =>
                {
                    points.push(raw_world);
                }
                _ => {}
            }
        }
    }

    if response.drag_stopped() {
        let finished = std::mem::replace(&mut ui_state.interaction, CanvasInteraction::Idle);
        match finished {
            CanvasInteraction::ZoomBox { start_screen, cur_screen } => {
                let w1 = ui_state.camera.screen_to_world(start_screen, viewport);
                let w2 = ui_state.camera.screen_to_world(cur_screen, viewport);
                let bb = BBox2 {
                    min_x: w1.x.min(w2.x),
                    min_y: w1.y.min(w2.y),
                    max_x: w1.x.max(w2.x),
                    max_y: w1.y.max(w2.y),
                };
                if bb.width() > 2.0 && bb.height() > 2.0 {
                    ui_state.camera.zoom_to_bbox(bb, viewport);
                } else {
                    let factor = if shift_down { 1.0 / 1.35 } else { 1.35 };
                    ui_state.camera.zoom_at(cur_screen, viewport, factor);
                }
            }
            CanvasInteraction::MarqueeSelect { start_screen, cur_screen } => {
                let w1 = ui_state.camera.screen_to_world(start_screen, viewport);
                let w2 = ui_state.camera.screen_to_world(cur_screen, viewport);
                let sel_bb = BBox2 {
                    min_x: w1.x.min(w2.x),
                    min_y: w1.y.min(w2.y),
                    max_x: w1.x.max(w2.x),
                    max_y: w1.y.max(w2.y),
                };
                for ent in &app.active_tab().doc.entities {
                    if !ent.visible || ent.locked {
                        continue;
                    }
                    if let Some(eb) = ent.path.bbox(0.1) {
                        if eb.intersects(sel_bb) && !ui_state.selected_ids.contains(&ent.id) {
                            ui_state.selected_ids.push(ent.id);
                        }
                    }
                }
            }
            CanvasInteraction::DrawingShape {
                tool,
                start_world,
                cur_world,
            } => {
                commit_quick_shape(app, ui_state, tool, start_world, cur_world);
            }
            CanvasInteraction::DrawingFreehand { points } if points.len() >= 2 => {
                let _ = app.add_freehand_path(AddFreehandReq {
                    points,
                    simplify_tol_mm: 0.35,
                    closed: false,
                    pen_index: ui_state.active_pen_index,
                });
                if let Some(last) = app.active_tab().doc.entities.last() {
                    ui_state.selected_ids = vec![last.id];
                }
                ui_state.active_tool = ToolKind::Select;
            }
            _ => {}
        }
    }

    if response.double_clicked() && ui_state.active_tool == ToolKind::Select {
        if let Some(pos) = response.interact_pointer_pos() {
            let raw_world = ui_state.camera.screen_to_world(pos, viewport);
            if let Some(hit_id) =
                hit_test_entity(&app.active_tab().doc.entities, raw_world, ui_state.camera.px_per_mm)
            {
                ui_state.selected_ids = vec![hit_id];
                ui_state.active_tool = ToolKind::NodeEdit;
                return;
            }
        }
    }

    if ui_state.active_tool == ToolKind::Zoom && response.secondary_clicked() {
        if let Some(pos) = response.interact_pointer_pos() {
            ui_state.camera.zoom_at(pos, viewport, 1.0 / 1.35);
        }
    }

    if response.clicked() {
        if let Some(pos) = response.interact_pointer_pos() {
            let raw_world = ui_state.camera.screen_to_world(pos, viewport);
            let world = apply_magnetic_snap(raw_world, app, ui_state);

            match ui_state.active_tool {
                ToolKind::Zoom => {
                    let factor = if shift_down { 1.0 / 1.35 } else { 1.35 };
                    ui_state.camera.zoom_at(pos, viewport, factor);
                }
                ToolKind::Measure => {
                    if ui_state.measure.p1.is_none() || ui_state.measure.locked {
                        ui_state.measure.p1 = Some(world);
                        ui_state.measure.p2 = Some(world);
                        ui_state.measure.locked = false;
                    } else {
                        ui_state.measure.p2 = Some(world);
                        ui_state.measure.locked = true;
                    }
                }
                ToolKind::Bezier => handle_bezier_click(world, app, ui_state),
                ToolKind::Rect3Pt | ToolKind::Ellipse3Pt => {
                    handle_3pt_click(ui_state.active_tool, world, app, ui_state);
                }
                ToolKind::Text => {
                    let res = app.add_vector_text(AddVectorTextReq {
                        text: ui_state.tool_cfg.text_value.clone(),
                        font_family: ui_state.tool_cfg.text_font.clone(),
                        height_mm: ui_state.tool_cfg.text_height_mm,
                        x: world.x,
                        y: world.y,
                        tracking_pct: ui_state.tool_cfg.text_tracking_pct,
                        pen_index: ui_state.active_pen_index,
                    });
                    match res {
                        Ok(_) => {
                            if let Some(last) = app.active_tab().doc.entities.last() {
                                ui_state.selected_ids = vec![last.id];
                            }
                            ui_state.active_tool = ToolKind::Select;
                        }
                        Err(e) => ui_state.notify(ToastLevel::Warn, e),
                    }
                }
                ToolKind::NodeEdit => {
                    select_node_at(pos, viewport, app, ui_state);
                }
                ToolKind::Select => {
                    // Check raster click
                    ui_state.selected_raster_id = app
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

                    if let Some(hit_id) =
                        hit_test_entity(&app.active_tab().doc.entities, raw_world, ui_state.camera.px_per_mm)
                    {
                        if shift_down {
                            if let Some(pos_id) =
                                ui_state.selected_ids.iter().position(|&id| id == hit_id)
                            {
                                ui_state.selected_ids.remove(pos_id);
                            } else {
                                ui_state.selected_ids.push(hit_id);
                            }
                        } else {
                            ui_state.selected_ids = vec![hit_id];
                        }
                    } else if !shift_down {
                        ui_state.selected_ids.clear();
                    }
                }
                _ => {}
            }
        }
    }

    // Context menu for NodeEdit
    if ui_state.active_tool == ToolKind::NodeEdit {
        response.context_menu(|ui| {
            if let Some((ent_id, sp_idx, n_idx)) = ui_state.selected_node {
                ui.label(rich_text_info(format!("Nó #{n_idx} (subpath {sp_idx})")));
                ui.separator();
                if ui.button("Cúspide (Corner)").clicked() {
                    let _ = app.commit_node_edit(CommitNodeEditReq {
                        entity_id: ent_id,
                        edit: NodeEditOp::SetNodeType {
                            subpath_idx: sp_idx,
                            node_idx: n_idx,
                            node_type: NodeType::Cusp,
                        },
                    });
                    ui.close();
                }
                if ui.button("Suave (Smooth)").clicked() {
                    let _ = app.commit_node_edit(CommitNodeEditReq {
                        entity_id: ent_id,
                        edit: NodeEditOp::SetNodeType {
                            subpath_idx: sp_idx,
                            node_idx: n_idx,
                            node_type: NodeType::Smooth,
                        },
                    });
                    ui.close();
                }
                if ui.button("Simétrico").clicked() {
                    let _ = app.commit_node_edit(CommitNodeEditReq {
                        entity_id: ent_id,
                        edit: NodeEditOp::SetNodeType {
                            subpath_idx: sp_idx,
                            node_idx: n_idx,
                            node_type: NodeType::Symmetrical,
                        },
                    });
                    ui.close();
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
                    ui_state.selected_node = None;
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
                ui.label("Selecione um nó da geometria para editar.");
            }
        });
    }
}

fn rich_text_info(s: String) -> egui::RichText {
    egui::RichText::new(s).color(GOLD_PRIMARY).size(11.5)
}

fn apply_handle_resize(
    app: &mut AppState,
    selected_ids: &[u64],
    anchor: Anchor9Dto,
    start_bb: BBox2,
    cur_world: Point2,
    keep_aspect: bool,
) {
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

    let (width_mm, height_mm) = match anchor {
        Anchor9Dto::TopLeft | Anchor9Dto::BottomLeft => (
            Some((start_bb.max_x - cur_world.x).max(0.5)),
            Some(match anchor {
                Anchor9Dto::TopLeft => (start_bb.max_y - cur_world.y).max(0.5),
                _ => (cur_world.y - start_bb.min_y).max(0.5),
            }),
        ),
        Anchor9Dto::TopRight | Anchor9Dto::BottomRight => (
            Some((cur_world.x - start_bb.min_x).max(0.5)),
            Some(match anchor {
                Anchor9Dto::TopRight => (start_bb.max_y - cur_world.y).max(0.5),
                _ => (cur_world.y - start_bb.min_y).max(0.5),
            }),
        ),
        Anchor9Dto::MidLeft => (Some((start_bb.max_x - cur_world.x).max(0.5)), None),
        Anchor9Dto::MidRight => (Some((cur_world.x - start_bb.min_x).max(0.5)), None),
        Anchor9Dto::TopCenter => (None, Some((start_bb.max_y - cur_world.y).max(0.5))),
        Anchor9Dto::BottomCenter => (None, Some((cur_world.y - start_bb.min_y).max(0.5))),
        Anchor9Dto::Center => (None, None),
    };

    let _ = app.set_selection_bounds(SetBoundsReq {
        ids: selected_ids.to_vec(),
        anchor: opp,
        x_mm: None,
        y_mm: None,
        width_mm,
        height_mm,
        keep_aspect,
    });
}

fn select_node_at(pos: Pos2, viewport: Rect, app: &AppState, ui_state: &mut UiState) {
    let Some(&ent_id) = ui_state.selected_ids.first() else {
        return;
    };
    let Some(ent) = app.active_tab().doc.entity(ent_id) else {
        return;
    };
    for (sp_idx, sp) in ent.path.subpaths.iter().enumerate() {
        for (n_idx, node) in sp.nodes.iter().enumerate() {
            if ui_state.camera.world_to_screen(node.pos, viewport).distance(pos) <= 8.0 {
                ui_state.selected_node = Some((ent_id, sp_idx, n_idx));
                return;
            }
        }
    }
}

fn start_node_edit_drag(
    pos: Pos2,
    world: Point2,
    viewport: Rect,
    app: &AppState,
    ui_state: &mut UiState,
) {
    let Some(&ent_id) = ui_state.selected_ids.first() else {
        return;
    };
    let Some(ent) = app.active_tab().doc.entity(ent_id) else {
        return;
    };
    for (sp_idx, sp) in ent.path.subpaths.iter().enumerate() {
        for (n_idx, node) in sp.nodes.iter().enumerate() {
            if let Some(h_out) = node.handle_out {
                if ui_state.camera.world_to_screen(h_out, viewport).distance(pos) <= 7.0 {
                    ui_state.selected_node = Some((ent_id, sp_idx, n_idx));
                    ui_state.interaction = CanvasInteraction::DraggingBezierHandle {
                        entity_id: ent_id,
                        subpath_idx: sp_idx,
                        node_idx: n_idx,
                        is_out: true,
                    };
                    return;
                }
            }
            if let Some(h_in) = node.handle_in {
                if ui_state.camera.world_to_screen(h_in, viewport).distance(pos) <= 7.0 {
                    ui_state.selected_node = Some((ent_id, sp_idx, n_idx));
                    ui_state.interaction = CanvasInteraction::DraggingBezierHandle {
                        entity_id: ent_id,
                        subpath_idx: sp_idx,
                        node_idx: n_idx,
                        is_out: false,
                    };
                    return;
                }
            }
            if ui_state.camera.world_to_screen(node.pos, viewport).distance(pos) <= 8.0 {
                ui_state.selected_node = Some((ent_id, sp_idx, n_idx));
                ui_state.interaction = CanvasInteraction::DraggingNode {
                    entity_id: ent_id,
                    subpath_idx: sp_idx,
                    node_idx: n_idx,
                    last_world: world,
                };
                return;
            }
        }
    }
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

fn commit_bezier_nodes(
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
    ui_state.active_tool = ToolKind::Select;
}

fn handle_3pt_click(tool: ToolKind, world: Point2, app: &mut AppState, ui_state: &mut UiState) {
    match &mut ui_state.interaction {
        CanvasInteraction::Picking3Points { pts, .. } => {
            pts.push(world);
            if pts.len() >= 3 {
                let p1 = pts[0];
                let p2 = pts[1];
                let p3 = pts[2];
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
                        ui_state.active_tool = ToolKind::Select;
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
        ToolKind::SmartDim => {
            let _ = app.upsert_canvas_dimension(UpsertCanvasDimReq {
                id: None,
                kind: bw_app::CanvasDimKind::DistanceAligned,
                a: bw_app::DimAnchor {
                    entity_id: None,
                    kind: bw_app::DimAnchorKind::BedPoint,
                    subpath_idx: None,
                    node_idx: None,
                    fallback_pt: start,
                },
                b: Some(bw_app::DimAnchor {
                    entity_id: None,
                    kind: bw_app::DimAnchorKind::BedPoint,
                    subpath_idx: None,
                    node_idx: None,
                    fallback_pt: end,
                }),
                target_expr: format!("{:.2}", start.distance_to(end)),
                offset_pt: Point2::new((start.x + end.x) * 0.5, (start.y + end.y) * 0.5 - 8.0),
                reference_only: Some(true),
            });
            ui_state.active_tool = ToolKind::Select;
            return;
        }
        _ => return,
    };

    match res {
        Ok(_) => {
            if let Some(last) = app.active_tab().doc.entities.last() {
                ui_state.selected_ids = vec![last.id];
            }
            ui_state.active_tool = ToolKind::Select;
        }
        Err(e) => ui_state.notify(ToastLevel::Warn, e),
    }
}

fn draw_interaction_overlay(painter: &egui::Painter, viewport: Rect, ui_state: &UiState) {
    match &ui_state.interaction {
        CanvasInteraction::DraggingGuide { axis, pos_mm } => {
            if axis == "h" {
                let sy = ui_state.camera.world_to_screen(Point2::new(0.0, *pos_mm), viewport).y;
                painter.line_segment(
                    [Pos2::new(viewport.min.x, sy), Pos2::new(viewport.max.x, sy)],
                    Stroke::new(1.2, STATE_PREVIEW),
                );
            } else {
                let sx = ui_state.camera.world_to_screen(Point2::new(*pos_mm, 0.0), viewport).x;
                painter.line_segment(
                    [Pos2::new(sx, viewport.min.y), Pos2::new(sx, viewport.max.y)],
                    Stroke::new(1.2, STATE_PREVIEW),
                );
            }
        }
        CanvasInteraction::ZoomBox { start_screen, cur_screen } => {
            let r = Rect::from_two_pos(*start_screen, *cur_screen);
            painter.rect_filled(r, 0.0, GOLD_PRIMARY.gamma_multiply(0.10));
            painter.rect_stroke(r, 0.0, Stroke::new(1.2, GOLD_PRIMARY), egui::StrokeKind::Outside);
        }
        CanvasInteraction::MarqueeSelect { start_screen, cur_screen } => {
            let r = Rect::from_two_pos(*start_screen, *cur_screen);
            painter.rect_filled(r, 0.0, STATE_PREVIEW.gamma_multiply(0.12));
            painter.rect_stroke(r, 0.0, Stroke::new(1.0, STATE_PREVIEW), egui::StrokeKind::Outside);
        }
        CanvasInteraction::DrawingShape { tool, start_world, cur_world } => {
            let p1 = ui_state.camera.world_to_screen(*start_world, viewport);
            let p2 = ui_state.camera.world_to_screen(*cur_world, viewport);
            let r = Rect::from_two_pos(p1, p2);
            match tool {
                ToolKind::Line | ToolKind::SmartDim => {
                    painter.line_segment([p1, p2], Stroke::new(1.5, GOLD_PRIMARY));
                }
                ToolKind::Ellipse => {
                    let rx = r.width() * 0.5;
                    let ry = r.height() * 0.5;
                    painter.circle_stroke(r.center(), rx.max(ry), Stroke::new(1.2, STATE_READY));
                }
                _ => {
                    painter.rect_stroke(r, 0.0, Stroke::new(1.4, GOLD_PRIMARY), egui::StrokeKind::Outside);
                }
            }
        }
        CanvasInteraction::DrawingFreehand { points } => {
            if points.len() >= 2 {
                let spts: Vec<Pos2> = points
                    .iter()
                    .map(|p| ui_state.camera.world_to_screen(*p, viewport))
                    .collect();
                painter.add(egui::Shape::line(spts, Stroke::new(1.6, GOLD_PRIMARY)));
            }
        }
        CanvasInteraction::DrawingBezier { nodes, cur_world } => {
            let mut spts: Vec<Pos2> = nodes
                .iter()
                .map(|n| ui_state.camera.world_to_screen(n.pos, viewport))
                .collect();
            let cur_s = ui_state.camera.world_to_screen(*cur_world, viewport);
            spts.push(cur_s);
            if spts.len() >= 2 {
                painter.add(egui::Shape::line(spts.clone(), Stroke::new(1.4, GOLD_PRIMARY)));
            }
            for pt in spts {
                painter.circle_filled(pt, 3.0, STATE_READY);
            }
        }
        CanvasInteraction::Picking3Points { pts, cur_world, .. } => {
            let mut spts: Vec<Pos2> = pts
                .iter()
                .map(|p| ui_state.camera.world_to_screen(*p, viewport))
                .collect();
            spts.push(ui_state.camera.world_to_screen(*cur_world, viewport));
            if spts.len() >= 2 {
                painter.add(egui::Shape::line(spts.clone(), Stroke::new(1.3, STATE_PREVIEW)));
            }
            for pt in spts {
                painter.circle_filled(pt, 3.5, GOLD_PRIMARY);
            }
        }
        _ => {}
    }
}

fn draw_snap_indicator(painter: &egui::Painter, viewport: Rect, ui_state: &UiState) {
    if let Some(gx) = ui_state.snap_guide_x {
        let sx = ui_state.camera.world_to_screen(Point2::new(gx, 0.0), viewport).x;
        painter.add(egui::Shape::dashed_line(
            &[Pos2::new(sx, viewport.min.y), Pos2::new(sx, viewport.max.y)],
            Stroke::new(1.0, STATE_READY.gamma_multiply(0.75)),
            4.0,
            4.0,
        ));
    }
    if let Some(gy) = ui_state.snap_guide_y {
        let sy = ui_state.camera.world_to_screen(Point2::new(0.0, gy), viewport).y;
        painter.add(egui::Shape::dashed_line(
            &[Pos2::new(viewport.min.x, sy), Pos2::new(viewport.max.x, sy)],
            Stroke::new(1.0, STATE_READY.gamma_multiply(0.75)),
            4.0,
            4.0,
        ));
    }
    let Some(hit) = ui_state.hovered_snap else {
        return;
    };
    let s = ui_state.camera.world_to_screen(hit.point, viewport);
    let col = match hit.kind {
        SnapKind::Node | SnapKind::BBoxCorner => GOLD_PRIMARY,
        SnapKind::BBoxCenter | SnapKind::Midpoint => STATE_PREVIEW,
        SnapKind::BedOrigin => STATE_READY,
        SnapKind::Grid => INK_PRIMARY,
    };
    painter.circle_stroke(s, 5.5, Stroke::new(1.4, col));
    let lbl = match hit.kind {
        SnapKind::Node => "Nó",
        SnapKind::Midpoint => "Meio",
        SnapKind::BBoxCenter => "Centro",
        SnapKind::BBoxCorner => "Canto",
        SnapKind::BedOrigin => "Origem",
        SnapKind::Grid => "Grade",
    };
    painter.text(
        Pos2::new(s.x + 8.0, s.y - 8.0),
        egui::Align2::LEFT_BOTTOM,
        lbl,
        egui::FontId::proportional(10.5),
        col,
    );
}

fn draw_rulers(ui: &mut egui::Ui, outer: Rect, viewport: Rect, ui_state: &mut UiState) {
    let painter = ui.painter_at(outer);
    let top_bar = Rect::from_min_max(
        Pos2::new(viewport.min.x, outer.min.y),
        Pos2::new(outer.max.x, viewport.min.y),
    );
    let left_bar = Rect::from_min_max(
        Pos2::new(outer.min.x, viewport.min.y),
        Pos2::new(viewport.min.x, outer.max.y),
    );
    let corner = Rect::from_min_max(outer.min, viewport.min);

    let top_resp = ui.interact(top_bar, ui.scope_id().with("top_ruler_drag"), egui::Sense::drag());
    let left_resp = ui.interact(left_bar, ui.scope_id().with("left_ruler_drag"), egui::Sense::drag());
    if top_resp.drag_started() || top_resp.dragged() {
        if let Some(p) = top_resp.interact_pointer_pos() {
            let w = ui_state.camera.screen_to_world(p, viewport);
            ui_state.interaction = CanvasInteraction::DraggingGuide {
                axis: "h".to_string(),
                pos_mm: w.y,
            };
        }
    } else if top_resp.drag_stopped() {
        if let CanvasInteraction::DraggingGuide { axis, pos_mm } =
            std::mem::replace(&mut ui_state.interaction, CanvasInteraction::Idle)
        {
            if axis == "h" && pos_mm >= 0.0 {
                ui_state.camera.guides.push(bw_app::GuideLineDto {
                    id: format!("g_{}", ui_state.camera.guides.len() + 1),
                    axis,
                    position_mm: pos_mm,
                });
                ui_state.camera.show_guides = true;
            }
        }
    }
    if left_resp.drag_started() || left_resp.dragged() {
        if let Some(p) = left_resp.interact_pointer_pos() {
            let w = ui_state.camera.screen_to_world(p, viewport);
            ui_state.interaction = CanvasInteraction::DraggingGuide {
                axis: "v".to_string(),
                pos_mm: w.x,
            };
        }
    } else if left_resp.drag_stopped() {
        if let CanvasInteraction::DraggingGuide { axis, pos_mm } =
            std::mem::replace(&mut ui_state.interaction, CanvasInteraction::Idle)
        {
            if axis == "v" && pos_mm >= 0.0 {
                ui_state.camera.guides.push(bw_app::GuideLineDto {
                    id: format!("g_{}", ui_state.camera.guides.len() + 1),
                    axis,
                    position_mm: pos_mm,
                });
                ui_state.camera.show_guides = true;
            }
        }
    }

    painter.rect_filled(top_bar, 0.0, BG_GRAPHITE);
    painter.rect_filled(left_bar, 0.0, BG_GRAPHITE);
    painter.rect_filled(corner, 0.0, BG_ELEVATED);
    painter.line_segment(
        [Pos2::new(outer.min.x, viewport.min.y), Pos2::new(outer.max.x, viewport.min.y)],
        Stroke::new(1.0, BORDER_HAIR),
    );
    painter.line_segment(
        [Pos2::new(viewport.min.x, outer.min.y), Pos2::new(viewport.min.x, outer.max.y)],
        Stroke::new(1.0, BORDER_HAIR),
    );

    let step = if ui_state.camera.px_per_mm >= 3.0 {
        10.0
    } else if ui_state.camera.px_per_mm >= 0.8 {
        50.0
    } else {
        100.0
    };

    let w_start = ui_state.camera.screen_to_world(viewport.min, viewport);
    let w_end = ui_state.camera.screen_to_world(viewport.max, viewport);

    let mut gx = (w_start.x / step).floor() * step;
    while gx <= w_end.x {
        let sx = ui_state.camera.world_to_screen(Point2::new(gx, 0.0), viewport).x;
        if sx >= top_bar.min.x && sx <= top_bar.max.x {
            painter.line_segment(
                [Pos2::new(sx, top_bar.max.y - 6.0), Pos2::new(sx, top_bar.max.y)],
                Stroke::new(1.0, INK_MUTED),
            );
            painter.text(
                Pos2::new(sx + 2.0, top_bar.min.y + 2.0),
                egui::Align2::LEFT_TOP,
                format!("{gx:.0}"),
                egui::FontId::monospace(9.5),
                INK_SECONDARY,
            );
        }
        gx += step;
    }

    let mut gy = (w_start.y / step).floor() * step;
    while gy <= w_end.y {
        let sy = ui_state.camera.world_to_screen(Point2::new(0.0, gy), viewport).y;
        if sy >= left_bar.min.y && sy <= left_bar.max.y {
            painter.line_segment(
                [Pos2::new(left_bar.max.x - 6.0, sy), Pos2::new(left_bar.max.x, sy)],
                Stroke::new(1.0, INK_MUTED),
            );
            painter.text(
                Pos2::new(left_bar.min.x + 2.0, sy + 1.0),
                egui::Align2::LEFT_TOP,
                format!("{gy:.0}"),
                egui::FontId::monospace(9.0),
                INK_SECONDARY,
            );
        }
        gy += step;
    }
}

fn hit_test_entity(entities: &[bw_cad::Entity], world: Point2, px_per_mm: f32) -> Option<u64> {
    let tol = (6.0 / px_per_mm).max(0.8) as f64;
    for ent in entities.iter().rev() {
        if !ent.visible || ent.locked {
            continue;
        }
        if let Some(bb) = ent.path.bbox(0.1) {
            if world.x >= bb.min_x - tol
                && world.x <= bb.max_x + tol
                && world.y >= bb.min_y - tol
                && world.y <= bb.max_y + tol
            {
                return Some(ent.id);
            }
        }
    }
    None
}
