use crate::theme::{
    color_from_hex, BG_ELEVATED, BG_GRAPHITE, BG_OBSIDIAN, BORDER_HAIR, GOLD_HOVER, GOLD_PRIMARY,
    INK_MUTED, INK_PRIMARY, INK_SECONDARY, STATE_ALERT, STATE_PREVIEW, STATE_READY,
};
use crate::ui::icons::draw_origin_reticle;
use crate::ui_state::{
    CanvasInteraction, SelectionTransformMode, ToastLevel, ToolKind, UiState,
};
use bw_app::{
    Add3PointsReq, AddBezierPathReq, AddCommonShapeReq, AddEllipseModeReq, AddEllipseReq,
    AddFreehandReq, AddGridReq, AddImpactReq, AddLineReq, AddPolygonReq, AddRectReq, AddSpiralReq,
    AddStarPolygonReq, AddVectorTextReq, Anchor9Dto, AppState, BooleanOpDto, BooleanReq,
    CommitNodeEditReq, DuplicateReq, MoveCanvasDimReq, MoveNodesBatchReq, NodeEditOp,
    NodeTopologyOp, NodeTopologyReq, PasteReq, SetBoundsReq, TransformReq, UpsertCanvasDimReq,
};
use bw_cad::{
    move_node_handle, move_nodes_batch, rectangle_with_4_radii, BBox2, BezierNode, EllipseMode,
    NodeType, Point2, SnapConfig, SnapKind, SubPath, Transform2D,
};
use eframe::egui::{self, Color32, CursorIcon, Pos2, Rect, Stroke, Vec2};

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
    draw_interaction_overlay(ui, &painter, viewport, app, ui_state);
    draw_measure_overlay(&painter, viewport, ui_state);
    draw_snap_indicator(&painter, viewport, ui_state);
    update_canvas_cursor(ui, &response, viewport, app, ui_state);

    if ui_state.camera.show_rulers {
        draw_rulers(ui, available, viewport, ui_state);
    }
    show_inline_dim_editor(ui.ctx(), app, ui_state);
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

fn compute_preview_transform(interaction: &CanvasInteraction) -> Option<(Transform2D, bool)> {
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

fn compute_resize_params(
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

fn draw_entities(
    painter: &egui::Painter,
    viewport: Rect,
    app: &AppState,
    ui_state: &mut UiState,
) {
    let view_min = ui_state.camera.screen_to_world(viewport.min, viewport);
    let view_max = ui_state.camera.screen_to_world(viewport.max, viewport);
    let view_bb = BBox2 {
        min_x: view_min.x,
        min_y: view_min.y,
        max_x: view_max.x,
        max_y: view_max.y,
    };

    let flatten_tol = (0.35 / ui_state.camera.px_per_mm as f64).clamp(0.02, 1.5);
    let preview = compute_preview_transform(&ui_state.interaction);
    let doc = app.active_tab().doc.clone();

    for ent in &doc.entities {
        if !ent.visible {
            continue;
        }
        let is_selected = ui_state.selected_ids.contains(&ent.id);
        if preview.is_none() || !is_selected {
            if let Some(bb) = ent.path.bbox(0.2) {
                if !bb.intersects(view_bb) {
                    continue;
                }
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
        let stroke = if is_selected {
            Stroke::new(2.0, GOLD_HOVER)
        } else {
            Stroke::new(1.3, base_color)
        };

        let camera = ui_state.camera.clone();
        let flat = ui_state.cached_flatten(ent, flatten_tol);

        // If preview transform is active and keep_original (duplicate_on_drop) is true, draw original dim too
        if let Some((xform, keep_orig)) = preview {
            if is_selected {
                if keep_orig {
                    draw_flat_polylines(painter, viewport, &camera, flat, None, Stroke::new(1.2, base_color.gamma_multiply(0.6)));
                }
                draw_flat_polylines(painter, viewport, &camera, flat, Some(xform), Stroke::new(1.8, GOLD_PRIMARY));
                continue;
            }
        }
        draw_flat_polylines(painter, viewport, &camera, flat, None, stroke);
    }

    // Transient curve ghost when dragging node/handle/corner in F10
    draw_transient_node_preview(painter, viewport, &doc, ui_state, flatten_tol);
}

fn draw_flat_polylines(
    painter: &egui::Painter,
    viewport: Rect,
    cam: &crate::ui_state::CanvasCamera,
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

fn draw_transient_node_preview(
    painter: &egui::Painter,
    viewport: Rect,
    doc: &bw_cad::Document,
    ui_state: &UiState,
    tol: f64,
) {
    let preview_path: Option<bw_cad::Path2D> = match &ui_state.interaction {
        CanvasInteraction::DraggingNode {
            entity_id,
            origin_world,
            cur_world,
        } => {
            doc.entity(*entity_id).map(|ent| {
                let mut p = ent.path.clone();
                let dx = cur_world.x - origin_world.x;
                let dy = cur_world.y - origin_world.y;
                let pairs: Vec<(usize, usize)> = if ui_state.selected_nodes.is_empty() {
                    ui_state
                        .selected_node
                        .map(|(_, sp, ni)| vec![(sp, ni)])
                        .unwrap_or_default()
                } else {
                    ui_state
                        .selected_nodes
                        .iter()
                        .filter(|&&(id, _, _)| id == *entity_id)
                        .map(|&(_, sp, ni)| (sp, ni))
                        .collect()
                };
                let _ = move_nodes_batch(&mut p, &pairs, dx, dy);
                p
            })
        }
        CanvasInteraction::DraggingBezierHandle {
            entity_id,
            subpath_idx,
            node_idx,
            is_out,
            cur_pos,
        } => doc.entity(*entity_id).map(|ent| {
            let mut p = ent.path.clone();
            let _ = move_node_handle(&mut p, *subpath_idx, *node_idx, *is_out, *cur_pos);
            p
        }),
        CanvasInteraction::DraggingCornerHandle {
            entity_id,
            cur_radii,
            ..
        } => doc.entity(*entity_id).and_then(|ent| {
            let bb = ent.path.bbox(0.05)?;
            rectangle_with_4_radii(bb.min_x, bb.min_y, bb.width(), bb.height(), *cur_radii).ok()
        }),
        _ => None,
    };

    if let Some(path) = preview_path {
        let flat = path.flatten(tol);
        draw_flat_polylines(
            painter,
            viewport,
            &ui_state.camera,
            &flat,
            None,
            Stroke::new(1.8, STATE_READY),
        );
    }
}

fn draw_canvas_dimensions(
    painter: &egui::Painter,
    viewport: Rect,
    app: &AppState,
    ui_state: &UiState,
) {
    let tab = app.active_tab();
    let f = ui_state.unit_mode.factor();
    let u = ui_state.unit_mode.label();
    for dim in &tab.dimensions {
        let p_a = ui_state.camera.world_to_screen(dim.a.fallback_pt, viewport);
        let p_b = dim
            .b
            .as_ref()
            .map(|b| ui_state.camera.world_to_screen(b.fallback_pt, viewport))
            .unwrap_or(p_a);
        let off_pt = if let CanvasInteraction::MovingDim { dim_id, pos_mm } = &ui_state.interaction {
            if *dim_id == dim.id {
                *pos_mm
            } else {
                dim.offset_pt
            }
        } else {
            dim.offset_pt
        };
        let p_off = ui_state.camera.world_to_screen(off_pt, viewport);
        let col = if dim.reference_only { STATE_READY } else { STATE_PREVIEW };
        painter.line_segment([p_a, p_off], Stroke::new(1.0, col.gamma_multiply(0.6)));
        painter.line_segment([p_b, p_off], Stroke::new(1.0, col.gamma_multiply(0.6)));
        let label = format!("{:.2} {u}", dim.value_mm * f);
        let pill = Rect::from_center_size(p_off, Vec2::new((label.len() as f32) * 6.5 + 10.0, 17.0));
        painter.rect_filled(pill, 2.0, BG_OBSIDIAN);
        painter.rect_stroke(pill, 2.0, Stroke::new(1.0, col), egui::StrokeKind::Inside);
        painter.text(
            p_off,
            egui::Align2::CENTER_CENTER,
            label,
            egui::FontId::monospace(10.0),
            col,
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

    let tl = ui_state.camera.world_to_screen(Point2::new(bb.min_x, bb.min_y), viewport);
    let br = ui_state.camera.world_to_screen(Point2::new(bb.max_x, bb.max_y), viewport);
    let r = Rect::from_two_pos(tl, br);
    painter.rect_stroke(
        r,
        0.0,
        Stroke::new(1.0, STATE_PREVIEW),
        egui::StrokeKind::Outside,
    );

    match ui_state.transform_mode {
        SelectionTransformMode::Scale => {
            // Center X marker
            let c = r.center();
            painter.line_segment(
                [Pos2::new(c.x - 4.0, c.y - 4.0), Pos2::new(c.x + 4.0, c.y + 4.0)],
                Stroke::new(1.1, STATE_PREVIEW),
            );
            painter.line_segment(
                [Pos2::new(c.x + 4.0, c.y - 4.0), Pos2::new(c.x - 4.0, c.y + 4.0)],
                Stroke::new(1.1, STATE_PREVIEW),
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
        SelectionTransformMode::RotateSkew => {
            let pivot_w = match &ui_state.interaction {
                CanvasInteraction::DraggingPivot { pivot_mm } => *pivot_mm,
                _ => ui_state.rotate_pivot_mm.unwrap_or_else(|| bb.center()),
            };
            let pivot_s = ui_state.camera.world_to_screen(pivot_w, viewport);
            draw_origin_reticle(painter, pivot_s);

            for (anchor, pt) in handle_positions(r) {
                let is_corner = matches!(
                    anchor,
                    Anchor9Dto::TopLeft
                        | Anchor9Dto::TopRight
                        | Anchor9Dto::BottomLeft
                        | Anchor9Dto::BottomRight
                );
                if is_corner {
                    painter.circle_filled(pt, 4.5, BG_OBSIDIAN);
                    painter.circle_stroke(pt, 4.5, Stroke::new(1.5, GOLD_PRIMARY));
                    painter.circle_filled(pt, 1.5, GOLD_HOVER);
                } else {
                    let skew_rect = Rect::from_center_size(pt, Vec2::new(8.0, 4.5));
                    painter.rect_filled(skew_rect, 1.0, BG_OBSIDIAN);
                    painter.rect_stroke(
                        skew_rect,
                        1.0,
                        Stroke::new(1.3, STATE_READY),
                        egui::StrokeKind::Outside,
                    );
                }
            }
        }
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

    // Highlight selected segment
    if let Some((sid, sp_idx, seg_idx)) = ui_state.selected_seg {
        if sid == ent_id {
            if let Some(sp) = ent.path.subpaths.get(sp_idx) {
                if seg_idx < sp.segment_count() {
                    let a = &sp.nodes[seg_idx];
                    let b = &sp.nodes[(seg_idx + 1) % sp.nodes.len()];
                    let p1 = ui_state.camera.world_to_screen(a.pos, viewport);
                    let p2 = ui_state.camera.world_to_screen(b.pos, viewport);
                    painter.line_segment([p1, p2], Stroke::new(2.2, STATE_READY.gamma_multiply(0.55)));
                }
            }
        }
    }

    // Rectangle live 4-corner handles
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
                painter.rect_filled(hr, 1.5, GOLD_PRIMARY);
                painter.rect_stroke(hr, 1.5, Stroke::new(1.0, BG_OBSIDIAN), egui::StrokeKind::Outside);
            }
        }
    }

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

            let is_sel = ui_state.selected_node == Some((ent_id, sp_idx, n_idx))
                || ui_state.selected_nodes.contains(&(ent_id, sp_idx, n_idx));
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
            let n_rect = Rect::from_center_size(p_node, Vec2::splat(if is_sel { 8.5 } else { 6.5 }));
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

fn rect_corner_handle_world_positions(bb: BBox2, radii: [f64; 4], max_r: f64) -> [Point2; 4] {
    let inset = |r: f64| r.clamp(3.0, max_r * 0.9);
    [
        Point2::new(bb.min_x + inset(radii[0]), bb.min_y + inset(radii[0])),
        Point2::new(bb.max_x - inset(radii[1]), bb.min_y + inset(radii[1])),
        Point2::new(bb.max_x - inset(radii[2]), bb.max_y - inset(radii[2])),
        Point2::new(bb.min_x + inset(radii[3]), bb.max_y - inset(radii[3])),
    ]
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
    for (idx, g) in ui_state.camera.guides.iter().enumerate() {
        let is_hov = ui_state.hovered_guide_idx == Some(idx);
        let col = if is_hov {
            GOLD_PRIMARY
        } else {
            STATE_PREVIEW.gamma_multiply(0.65)
        };
        let width = if is_hov { 1.6 } else { 1.0 };
        let pos_mm = match &ui_state.interaction {
            CanvasInteraction::MovingGuide { index, pos_mm, .. } if *index == idx => *pos_mm,
            _ => g.position_mm,
        };
        if g.axis == "h" {
            let sy = ui_state.camera.world_to_screen(Point2::new(0.0, pos_mm), viewport).y;
            if sy >= viewport.min.y && sy <= viewport.max.y {
                painter.add(egui::Shape::dashed_line(
                    &[Pos2::new(viewport.min.x, sy), Pos2::new(viewport.max.x, sy)],
                    Stroke::new(width, col),
                    5.0,
                    4.0,
                ));
            }
        } else {
            let sx = ui_state.camera.world_to_screen(Point2::new(pos_mm, 0.0), viewport).x;
            if sx >= viewport.min.x && sx <= viewport.max.x {
                painter.add(egui::Shape::dashed_line(
                    &[Pos2::new(sx, viewport.min.y), Pos2::new(sx, viewport.max.y)],
                    Stroke::new(width, col),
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

fn apply_magnetic_snap(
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
        enable_centers: ui_state.snap.centers,
        enable_grid: ui_state.snap.grid,
        enable_origin: ui_state.snap.origin,
    };
    let hit = bw_cad::find_snap(world, &app.active_tab().doc, &ui_state.selected_ids, &cfg);
    ui_state.hovered_snap = hit;
    let mut out = hit.map(|h| h.point).unwrap_or(world);

    // AnchorManager: BBox-to-Neighbor Edge alignment + User Guides
    let mut best_dx: Option<(f64, f64, f64)> = None; // (delta, target_x, abs_err)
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

fn find_hovered_guide(
    pos: Pos2,
    viewport: Rect,
    ui_state: &UiState,
) -> Option<usize> {
    if !ui_state.camera.show_guides {
        return None;
    }
    for (idx, g) in ui_state.camera.guides.iter().enumerate() {
        if g.axis == "h" {
            let sy = ui_state.camera.world_to_screen(Point2::new(0.0, g.position_mm), viewport).y;
            if (pos.y - sy).abs() <= 5.0 {
                return Some(idx);
            }
        } else {
            let sx = ui_state.camera.world_to_screen(Point2::new(g.position_mm, 0.0), viewport).x;
            if (pos.x - sx).abs() <= 5.0 {
                return Some(idx);
            }
        }
    }
    None
}

fn find_dim_at(pos: Pos2, viewport: Rect, app: &AppState, ui_state: &UiState) -> Option<(u64, String, Point2)> {
    if !ui_state.camera.show_dimensions {
        return None;
    }
    for dim in &app.active_tab().dimensions {
        let p_off = ui_state.camera.world_to_screen(dim.offset_pt, viewport);
        if p_off.distance(pos) <= 22.0 {
            return Some((dim.id, dim.target_expr.clone(), dim.offset_pt));
        }
    }
    None
}

fn handle_canvas_input(
    ui: &egui::Ui,
    response: &egui::Response,
    viewport: Rect,
    app: &mut AppState,
    ui_state: &mut UiState,
) {
    let shift_down = ui.input(|i| i.modifiers.shift);
    let ctrl_down = ui.input(|i| i.modifiers.ctrl);
    let alt_down = ui.input(|i| i.modifiers.alt);
    let space_down = ui.input(|i| i.key_down(egui::Key::Space));
    let middle_down = ui.input(|i| i.pointer.middle_down());

    // Corel trick: right-click while dragging selection marks duplicate_on_drop
    if let CanvasInteraction::DraggingSelection { duplicate_on_drop, .. } = &mut ui_state.interaction {
        if ui.input(|i| i.pointer.secondary_clicked()) {
            *duplicate_on_drop = !*duplicate_on_drop;
        }
    }

    if let Some(hover_pos) = response.hover_pos() {
        ui_state.hovered_guide_idx = find_hovered_guide(hover_pos, viewport, ui_state);
        let raw_world = ui_state.camera.screen_to_world(hover_pos, viewport);
        let snapped = if ui_state.active_tool != ToolKind::Select {
            apply_magnetic_snap(raw_world, app, ui_state, None)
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
    } else if matches!(ui_state.interaction, CanvasInteraction::Idle) {
        ui_state.hovered_guide_idx = None;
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
            let world = apply_magnetic_snap(raw_world, app, ui_state, None);

            if middle_down || space_down || ui_state.active_tool == ToolKind::Pan {
                ui_state.interaction = CanvasInteraction::Panning { last_pos: pos };
            } else if ui_state.active_tool == ToolKind::Zoom {
                ui_state.interaction = CanvasInteraction::ZoomBox {
                    start_screen: pos,
                    cur_screen: pos,
                };
            } else if let Some((dim_id, _, off_pt)) = find_dim_at(pos, viewport, app, ui_state) {
                ui_state.interaction = CanvasInteraction::MovingDim {
                    dim_id,
                    pos_mm: off_pt,
                };
            } else if let Some(g_idx) = find_hovered_guide(pos, viewport, ui_state) {
                let g = &ui_state.camera.guides[g_idx];
                ui_state.interaction = CanvasInteraction::MovingGuide {
                    index: g_idx,
                    axis: g.axis.clone(),
                    pos_mm: g.position_mm,
                };
            } else if ui_state.active_tool == ToolKind::NodeEdit {
                start_node_edit_drag(pos, world, shift_down, viewport, app, ui_state);
            } else if ui_state.active_tool == ToolKind::Freehand {
                ui_state.interaction = CanvasInteraction::DrawingFreehand {
                    points: vec![world],
                };
            } else if ui_state.active_tool == ToolKind::Select {
                if let Some(bb) = ui_state.selection_bbox(&app.active_tab().doc.entities) {
                    let tl = ui_state.camera.world_to_screen(Point2::new(bb.min_x, bb.min_y), viewport);
                    let br = ui_state.camera.world_to_screen(Point2::new(bb.max_x, bb.max_y), viewport);
                    let r = Rect::from_two_pos(tl, br);

                    // Pivot handle check in RotateSkew mode
                    if ui_state.transform_mode == SelectionTransformMode::RotateSkew {
                        let pivot_mm = ui_state.rotate_pivot_mm.unwrap_or_else(|| bb.center());
                        let pivot_s = ui_state.camera.world_to_screen(pivot_mm, viewport);
                        if pivot_s.distance(pos) <= 9.0 {
                            ui_state.interaction = CanvasInteraction::DraggingPivot { pivot_mm };
                            return;
                        }
                    }

                    if let Some((anchor, _)) = handle_positions(r)
                        .into_iter()
                        .find(|(_, hp)| hp.distance(pos) <= 8.0)
                    {
                        match ui_state.transform_mode {
                            SelectionTransformMode::Scale => {
                                ui_state.interaction = CanvasInteraction::ResizingHandle {
                                    anchor,
                                    start_bbox: bb,
                                    cur_world: raw_world,
                                    from_center: ctrl_down,
                                    keep_aspect: shift_down || ui_state.prop_buf.lock_aspect,
                                };
                            }
                            SelectionTransformMode::RotateSkew => {
                                let pivot_mm = ui_state.rotate_pivot_mm.unwrap_or_else(|| bb.center());
                                let is_corner = matches!(
                                    anchor,
                                    Anchor9Dto::TopLeft
                                        | Anchor9Dto::TopRight
                                        | Anchor9Dto::BottomLeft
                                        | Anchor9Dto::BottomRight
                                );
                                if is_corner {
                                    let ang = (raw_world.y - pivot_mm.y).atan2(raw_world.x - pivot_mm.x);
                                    ui_state.interaction = CanvasInteraction::RotatingSelection {
                                        pivot_mm,
                                        start_angle_rad: ang,
                                        delta_deg: 0.0,
                                    };
                                } else {
                                    ui_state.interaction = CanvasInteraction::SkewingSelection {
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
                        ui_state.transform_mode = SelectionTransformMode::Scale;
                        ui_state.rotate_pivot_mm = None;
                    }
                    if let Some(bb) = ui_state.selection_bbox(&app.active_tab().doc.entities) {
                        ui_state.interaction = CanvasInteraction::DraggingSelection {
                            origin_world: raw_world,
                            cur_world: raw_world,
                            start_bbox: bb,
                            duplicate_on_drop: false,
                        };
                    }
                } else {
                    if !shift_down {
                        ui_state.selected_ids.clear();
                        ui_state.transform_mode = SelectionTransformMode::Scale;
                        ui_state.rotate_pivot_mm = None;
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
            match ui_state.interaction.clone() {
                CanvasInteraction::Panning { last_pos } => {
                    let delta = pos - last_pos;
                    ui_state.camera.center_mm.x -= (delta.x / ui_state.camera.px_per_mm) as f64;
                    ui_state.camera.center_mm.y -= (delta.y / ui_state.camera.px_per_mm) as f64;
                    ui_state.interaction = CanvasInteraction::Panning { last_pos: pos };
                }
                CanvasInteraction::ZoomBox { start_screen, .. } => {
                    ui_state.interaction = CanvasInteraction::ZoomBox {
                        start_screen,
                        cur_screen: pos,
                    };
                }
                CanvasInteraction::DraggingSelection {
                    origin_world,
                    start_bbox,
                    duplicate_on_drop,
                    ..
                } => {
                    let mut target = raw_world;
                    if ctrl_down {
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
                    let snapped = apply_magnetic_snap(target, app, ui_state, Some(moved_bb));
                    ui_state.interaction = CanvasInteraction::DraggingSelection {
                        origin_world,
                        cur_world: snapped,
                        start_bbox,
                        duplicate_on_drop,
                    };
                }
                CanvasInteraction::ResizingHandle {
                    anchor,
                    start_bbox,
                    ..
                } => {
                    let snapped = apply_magnetic_snap(raw_world, app, ui_state, None);
                    ui_state.interaction = CanvasInteraction::ResizingHandle {
                        anchor,
                        start_bbox,
                        cur_world: snapped,
                        from_center: ctrl_down,
                        keep_aspect: shift_down || ui_state.prop_buf.lock_aspect,
                    };
                }
                CanvasInteraction::RotatingSelection {
                    pivot_mm,
                    start_angle_rad,
                    ..
                } => {
                    let cur_ang = (raw_world.y - pivot_mm.y).atan2(raw_world.x - pivot_mm.x);
                    let mut deg = (cur_ang - start_angle_rad).to_degrees();
                    if ctrl_down {
                        deg = (deg / 15.0).round() * 15.0;
                    }
                    ui_state.interaction = CanvasInteraction::RotatingSelection {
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
                    ui_state.interaction = CanvasInteraction::SkewingSelection {
                        edge,
                        start_bbox,
                        pivot_mm,
                        skew_x_deg: sx,
                        skew_y_deg: sy,
                    };
                }
                CanvasInteraction::DraggingPivot { .. } => {
                    let snapped = apply_magnetic_snap(raw_world, app, ui_state, None);
                    ui_state.rotate_pivot_mm = Some(snapped);
                    ui_state.interaction = CanvasInteraction::DraggingPivot { pivot_mm: snapped };
                }
                CanvasInteraction::DraggingNode {
                    entity_id,
                    origin_world,
                    ..
                } => {
                    let snapped = apply_magnetic_snap(raw_world, app, ui_state, None);
                    ui_state.interaction = CanvasInteraction::DraggingNode {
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
                    let snapped = apply_magnetic_snap(raw_world, app, ui_state, None);
                    ui_state.interaction = CanvasInteraction::DraggingBezierHandle {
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
                    if let Some(bb) = app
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
                        let next_r = if ctrl_down {
                            let mut arr = start_radii;
                            arr[corner_idx] = r_val;
                            arr
                        } else {
                            [r_val; 4]
                        };
                        ui_state.interaction = CanvasInteraction::DraggingCornerHandle {
                            entity_id,
                            corner_idx,
                            start_radii,
                            cur_radii: next_r,
                        };
                    }
                }
                CanvasInteraction::MarqueeNodes { start_screen, .. } => {
                    ui_state.interaction = CanvasInteraction::MarqueeNodes {
                        start_screen,
                        cur_screen: pos,
                    };
                }
                CanvasInteraction::MovingGuide { index, axis, .. } => {
                    let val = if axis == "h" { raw_world.y } else { raw_world.x };
                    ui_state.interaction = CanvasInteraction::MovingGuide {
                        index,
                        axis,
                        pos_mm: val,
                    };
                }
                CanvasInteraction::MovingDim { dim_id, .. } => {
                    ui_state.interaction = CanvasInteraction::MovingDim {
                        dim_id,
                        pos_mm: raw_world,
                    };
                }
                CanvasInteraction::MarqueeSelect { start_screen, .. } => {
                    ui_state.interaction = CanvasInteraction::MarqueeSelect {
                        start_screen,
                        cur_screen: pos,
                    };
                }
                CanvasInteraction::DrawingShape {
                    tool,
                    start_world,
                    ..
                } => {
                    let snapped = apply_magnetic_snap(raw_world, app, ui_state, None);
                    ui_state.interaction = CanvasInteraction::DrawingShape {
                        tool,
                        start_world,
                        cur_world: snapped,
                    };
                }
                CanvasInteraction::DrawingFreehand { mut points } => {
                    if points.last().map(|p| p.distance_to(raw_world) > 0.6).unwrap_or(true) {
                        points.push(raw_world);
                    }
                    ui_state.interaction = CanvasInteraction::DrawingFreehand { points };
                }
                _ => {}
            }
        }
    }

    if response.drag_stopped() {
        let finished = std::mem::replace(&mut ui_state.interaction, CanvasInteraction::Idle);
        match finished {
            CanvasInteraction::DraggingSelection {
                origin_world,
                cur_world,
                duplicate_on_drop,
                ..
            } => {
                let dx = cur_world.x - origin_world.x;
                let dy = cur_world.y - origin_world.y;
                if dx.abs() > 1e-4 || dy.abs() > 1e-4 {
                    if duplicate_on_drop {
                        let prev_len = app.active_tab().doc.entities.len();
                        let _ = app.duplicate_selection(DuplicateReq {
                            ids: ui_state.selected_ids.clone(),
                            dx,
                            dy,
                        });
                        let new_ids: Vec<u64> = app
                            .active_tab()
                            .doc
                            .entities
                            .iter()
                            .skip(prev_len)
                            .map(|e| e.id)
                            .collect();
                        if !new_ids.is_empty() {
                            ui_state.selected_ids = new_ids;
                        }
                    } else {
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
                    }
                    ui_state.prop_buf.synced_hash = u64::MAX;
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
                let _ = app.set_selection_bounds(SetBoundsReq {
                    ids: ui_state.selected_ids.clone(),
                    anchor: opp,
                    x_mm: None,
                    y_mm: None,
                    width_mm,
                    height_mm,
                    keep_aspect: false,
                });
                ui_state.prop_buf.synced_hash = u64::MAX;
            }
            CanvasInteraction::RotatingSelection {
                pivot_mm,
                delta_deg,
                ..
            } => {
                if delta_deg.abs() > 1e-3 {
                    let _ = app.transform_selection(TransformReq {
                        ids: ui_state.selected_ids.clone(),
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
                    ui_state.prop_buf.synced_hash = u64::MAX;
                }
            }
            CanvasInteraction::SkewingSelection {
                pivot_mm,
                skew_x_deg,
                skew_y_deg,
                ..
            } => {
                if skew_x_deg.abs() > 1e-3 || skew_y_deg.abs() > 1e-3 {
                    let _ = app.transform_selection(TransformReq {
                        ids: ui_state.selected_ids.clone(),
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
                    ui_state.prop_buf.synced_hash = u64::MAX;
                }
            }
            CanvasInteraction::DraggingNode {
                entity_id,
                origin_world,
                cur_world,
            } => {
                let dx = cur_world.x - origin_world.x;
                let dy = cur_world.y - origin_world.y;
                if dx.abs() > 1e-4 || dy.abs() > 1e-4 {
                    let pairs: Vec<(usize, usize)> = if ui_state.selected_nodes.is_empty() {
                        ui_state
                            .selected_node
                            .map(|(_, sp, ni)| vec![(sp, ni)])
                            .unwrap_or_default()
                    } else {
                        ui_state
                            .selected_nodes
                            .iter()
                            .filter(|&&(id, _, _)| id == entity_id)
                            .map(|&(_, sp, ni)| (sp, ni))
                            .collect()
                    };
                    let _ = app.move_nodes_batch(MoveNodesBatchReq {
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
                let _ = app.commit_node_edit(CommitNodeEditReq {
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
                let _ = app.apply_corner_radii_4(bw_app::CornerRadii4Req {
                    ids: vec![entity_id],
                    radii: cur_radii,
                });
                ui_state.prop_buf.synced_hash = u64::MAX;
            }
            CanvasInteraction::MarqueeNodes {
                start_screen,
                cur_screen,
            } => {
                if let Some(&ent_id) = ui_state.selected_ids.first() {
                    if let Some(ent) = app.active_tab().doc.entity(ent_id) {
                        let w1 = ui_state.camera.screen_to_world(start_screen, viewport);
                        let w2 = ui_state.camera.screen_to_world(cur_screen, viewport);
                        let bb = BBox2 {
                            min_x: w1.x.min(w2.x),
                            min_y: w1.y.min(w2.y),
                            max_x: w1.x.max(w2.x),
                            max_y: w1.y.max(w2.y),
                        };
                        if !shift_down {
                            ui_state.selected_nodes.clear();
                        }
                        for (sp_idx, sp) in ent.path.subpaths.iter().enumerate() {
                            for (n_idx, n) in sp.nodes.iter().enumerate() {
                                if bb.contains_point(n.pos) {
                                    let key = (ent_id, sp_idx, n_idx);
                                    if !ui_state.selected_nodes.contains(&key) {
                                        ui_state.selected_nodes.push(key);
                                    }
                                }
                            }
                        }
                        ui_state.selected_node = ui_state.selected_nodes.last().copied();
                    }
                }
            }
            CanvasInteraction::MovingGuide { index, pos_mm, .. } => {
                if index < ui_state.camera.guides.len() {
                    if let Some(p) = response.interact_pointer_pos() {
                        if !viewport.contains(p) {
                            ui_state.camera.guides.remove(index);
                            ui_state.hovered_guide_idx = None;
                        } else {
                            ui_state.camera.guides[index].position_mm = pos_mm;
                        }
                    } else {
                        ui_state.camera.guides[index].position_mm = pos_mm;
                    }
                }
            }
            CanvasInteraction::MovingDim { dim_id, pos_mm } => {
                let _ = app.move_canvas_dimension(MoveCanvasDimReq {
                    id: dim_id,
                    offset_pt: pos_mm,
                });
            }
            CanvasInteraction::ZoomBox {
                start_screen,
                cur_screen,
            } => {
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
            CanvasInteraction::MarqueeSelect {
                start_screen,
                cur_screen,
            } => {
                let w1 = ui_state.camera.screen_to_world(start_screen, viewport);
                let w2 = ui_state.camera.screen_to_world(cur_screen, viewport);
                let sel_bb = BBox2 {
                    min_x: w1.x.min(w2.x),
                    min_y: w1.y.min(w2.y),
                    max_x: w1.x.max(w2.x),
                    max_y: w1.y.max(w2.y),
                };
                let alt_cross = alt_down;
                for ent in &app.active_tab().doc.entities {
                    if !ent.visible || ent.locked {
                        continue;
                    }
                    if let Some(eb) = ent.path.bbox(0.1) {
                        let hit = if alt_cross {
                            eb.intersects(sel_bb)
                        } else {
                            sel_bb.contains_point(Point2::new(eb.min_x, eb.min_y))
                                && sel_bb.contains_point(Point2::new(eb.max_x, eb.max_y))
                        };
                        if hit && !ui_state.selected_ids.contains(&ent.id) {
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
                let (p1, p2) = apply_creation_modifiers(tool, start_world, cur_world, ctrl_down, shift_down);
                commit_quick_shape(app, ui_state, tool, p1, p2);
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

    if response.double_clicked() {
        if let Some(pos) = response.interact_pointer_pos() {
            let raw_world = ui_state.camera.screen_to_world(pos, viewport);
            if let Some((dim_id, expr, _)) = find_dim_at(pos, viewport, app, ui_state) {
                ui_state.inline_dim_edit = Some((dim_id, expr, pos));
                return;
            }
            if let Some(g_idx) = find_hovered_guide(pos, viewport, ui_state) {
                ui_state.camera.guides.remove(g_idx);
                ui_state.hovered_guide_idx = None;
                return;
            }
            if ui_state.active_tool == ToolKind::Select {
                if let Some(hit_id) =
                    hit_test_entity(&app.active_tab().doc.entities, raw_world, ui_state.camera.px_per_mm)
                {
                    ui_state.selected_ids = vec![hit_id];
                    ui_state.active_tool = ToolKind::NodeEdit;
                    return;
                }
            } else if ui_state.active_tool == ToolKind::NodeEdit {
                // Double click on node deletes it; double click on segment inserts at exact t!
                if let Some(&ent_id) = ui_state.selected_ids.first() {
                    if let Some(ent) = app.active_tab().doc.entity(ent_id) {
                        for (sp_idx, sp) in ent.path.subpaths.iter().enumerate() {
                            for (n_idx, n) in sp.nodes.iter().enumerate() {
                                if ui_state.camera.world_to_screen(n.pos, viewport).distance(pos) <= 8.0 {
                                    let _ = app.commit_node_edit(CommitNodeEditReq {
                                        entity_id: ent_id,
                                        edit: NodeEditOp::DeleteNode {
                                            subpath_idx: sp_idx,
                                            node_idx: n_idx,
                                        },
                                    });
                                    ui_state.selected_nodes.retain(|&k| k != (ent_id, sp_idx, n_idx));
                                    ui_state.selected_node = ui_state.selected_nodes.last().copied();
                                    return;
                                }
                            }
                        }
                        let tol_mm = (7.0 / ui_state.camera.px_per_mm).max(0.8) as f64;
                        if let Some((sp_idx, seg_idx, dist, _, t)) = ent.path.nearest_segment(raw_world) {
                            if dist <= tol_mm {
                                let _ = app.commit_node_edit(CommitNodeEditReq {
                                    entity_id: ent_id,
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
            let world = apply_magnetic_snap(raw_world, app, ui_state, None);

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
                    select_node_or_segment_at(pos, raw_world, shift_down, viewport, app, ui_state);
                }
                ToolKind::Select => {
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
                        } else if ui_state.selected_ids == vec![hit_id] {
                            // Corel 2nd-click toggle: Scale <-> Rotate/Skew
                            ui_state.transform_mode = match ui_state.transform_mode {
                                SelectionTransformMode::Scale => SelectionTransformMode::RotateSkew,
                                SelectionTransformMode::RotateSkew => SelectionTransformMode::Scale,
                            };
                        } else {
                            ui_state.selected_ids = vec![hit_id];
                            ui_state.transform_mode = SelectionTransformMode::Scale;
                            ui_state.rotate_pivot_mm = None;
                        }
                    } else if !shift_down {
                        ui_state.selected_ids.clear();
                        ui_state.transform_mode = SelectionTransformMode::Scale;
                        ui_state.rotate_pivot_mm = None;
                    }
                }
                _ => {}
            }
        }
    }

    // Context menu for Select & NodeEdit
    if ui_state.active_tool == ToolKind::Select {
        let mut ctx_op: Option<fn(&mut AppState, &mut UiState)> = None;
        response.context_menu(|ui| {
            let has_sel = !ui_state.selected_ids.is_empty();
            let has_two = ui_state.selected_ids.len() >= 2;
            let exact_two = ui_state.selected_ids.len() == 2;
            if let Some(g_idx) = ui_state.hovered_guide_idx {
                if ui.button("Remover Linha-Guia").clicked() {
                    if g_idx < ui_state.camera.guides.len() {
                        ui_state.camera.guides.remove(g_idx);
                    }
                    ui_state.hovered_guide_idx = None;
                    ui.close();
                    return;
                }
                ui.separator();
            }
            if ui.add_enabled(has_sel, egui::Button::new("Copiar  (Ctrl+C)")).clicked() {
                let _ = app.copy_selection(&ui_state.selected_ids);
                ui.close();
            }
            if ui.add_enabled(!app.clipboard.is_empty(), egui::Button::new("Colar  (Ctrl+V)")).clicked() {
                let _ = app.paste_clipboard(PasteReq {
                    dx: ui_state.tool_cfg.dup_dx_mm,
                    dy: ui_state.tool_cfg.dup_dy_mm,
                });
                ui.close();
            }
            if ui.add_enabled(has_sel, egui::Button::new("Duplicar  (Ctrl+D)")).clicked() {
                let _ = app.duplicate_selection(DuplicateReq {
                    ids: ui_state.selected_ids.clone(),
                    dx: ui_state.tool_cfg.dup_dx_mm,
                    dy: ui_state.tool_cfg.dup_dy_mm,
                });
                ui.close();
            }
            ui.separator();
            if ui.add_enabled(has_sel, egui::Button::new("Editar Nós  (F10)")).clicked() {
                ui_state.active_tool = ToolKind::NodeEdit;
                ui.close();
            }
            if ui.add_enabled(has_sel, egui::Button::new("Centralizar na Mesa  (P)")).clicked() {
                let _ = app.align_selection(bw_app::AlignReq {
                    ids: ui_state.selected_ids.clone(),
                    op: bw_app::AlignOpDto::CenterOnBed,
                });
                ui.close();
            }
            if ui.add_enabled(has_two, egui::Button::new("Agrupar  (Ctrl+G)")).clicked() {
                let _ = app.group_selection(&ui_state.selected_ids);
                ui.close();
            }
            if ui.add_enabled(has_sel, egui::Button::new("Desagrupar  (Ctrl+U)")).clicked() {
                app.ungroup_selection(&ui_state.selected_ids);
                ui.close();
            }
            if ui.add_enabled(exact_two, egui::Button::new("Soldar")).clicked() {
                let _ = app.boolean_selection(BooleanReq {
                    target_id: ui_state.selected_ids[0],
                    tool_id: ui_state.selected_ids[1],
                    op: BooleanOpDto::Weld,
                });
                ui_state.selected_ids.clear();
                ui.close();
            }
            if ui.add_enabled(exact_two, egui::Button::new("Aparar")).clicked() {
                let _ = app.boolean_selection(BooleanReq {
                    target_id: ui_state.selected_ids[0],
                    tool_id: ui_state.selected_ids[1],
                    op: BooleanOpDto::Trim,
                });
                ui_state.selected_ids.clear();
                ui.close();
            }
            if ui.add_enabled(has_sel, egui::Button::new("Converter em Curvas  (Ctrl+Q)")).clicked() {
                app.convert_to_curves(&ui_state.selected_ids);
                ui.close();
            }
            if ui.add_enabled(has_sel, egui::Button::new("Construção  (X)")).clicked() {
                app.toggle_construction(&ui_state.selected_ids);
                ui.close();
            }
            ui.separator();
            if ui.add_enabled(has_sel, egui::Button::new("Excluir  (Del)")).clicked() {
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
    } else if ui_state.active_tool == ToolKind::NodeEdit {
        response.context_menu(|ui| {
            if let Some((ent_id, sp_idx, n_idx)) = ui_state.selected_node {
                ui.label(rich_text_info(format!("Nó #{n_idx} (subpath {sp_idx})")));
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
                    ui_state.selected_nodes.retain(|&k| k != (ent_id, sp_idx, n_idx));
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
}

fn rich_text_info(s: String) -> egui::RichText {
    egui::RichText::new(s).color(GOLD_PRIMARY).size(11.5)
}

fn apply_creation_modifiers(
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
            let snapped_ang = (ang / (std::f64::consts::PI / 12.0)).round() * (std::f64::consts::PI / 12.0);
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

fn select_node_or_segment_at(
    pos: Pos2,
    raw_world: Point2,
    shift_down: bool,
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
            if ui_state.camera.world_to_screen(node.pos, viewport).distance(pos) <= 8.0 {
                let key = (ent_id, sp_idx, n_idx);
                if shift_down {
                    if let Some(p) = ui_state.selected_nodes.iter().position(|&k| k == key) {
                        ui_state.selected_nodes.remove(p);
                    } else {
                        ui_state.selected_nodes.push(key);
                    }
                } else {
                    ui_state.selected_nodes = vec![key];
                }
                ui_state.selected_node = ui_state.selected_nodes.last().copied();
                ui_state.selected_seg = None;
                return;
            }
        }
    }
    let tol_mm = (7.0 / ui_state.camera.px_per_mm).max(0.8) as f64;
    if let Some((sp_idx, seg_idx, dist, _, _)) = ent.path.nearest_segment(raw_world) {
        if dist <= tol_mm {
            ui_state.selected_seg = Some((ent_id, sp_idx, seg_idx));
            if !shift_down {
                ui_state.selected_nodes.clear();
                ui_state.selected_node = None;
            }
            return;
        }
    }
    if !shift_down {
        ui_state.selected_nodes.clear();
        ui_state.selected_node = None;
        ui_state.selected_seg = None;
    }
}

fn start_node_edit_drag(
    pos: Pos2,
    world: Point2,
    shift_down: bool,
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

    // Check rectangle corner handles first
    if let Some(radii) = ent.corner_radii {
        if let Some(bb) = ent.path.bbox(0.05) {
            let max_r = (bb.width().min(bb.height()) * 0.5).max(1.0);
            for (c_idx, hp) in rect_corner_handle_world_positions(bb, radii, max_r)
                .into_iter()
                .enumerate()
            {
                if ui_state.camera.world_to_screen(hp, viewport).distance(pos) <= 8.0 {
                    ui_state.interaction = CanvasInteraction::DraggingCornerHandle {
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
                if ui_state.camera.world_to_screen(h_out, viewport).distance(pos) <= 7.0 {
                    ui_state.selected_node = Some((ent_id, sp_idx, n_idx));
                    ui_state.interaction = CanvasInteraction::DraggingBezierHandle {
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
                if ui_state.camera.world_to_screen(h_in, viewport).distance(pos) <= 7.0 {
                    ui_state.selected_node = Some((ent_id, sp_idx, n_idx));
                    ui_state.interaction = CanvasInteraction::DraggingBezierHandle {
                        entity_id: ent_id,
                        subpath_idx: sp_idx,
                        node_idx: n_idx,
                        is_out: false,
                        cur_pos: h_in,
                    };
                    return;
                }
            }
            if ui_state.camera.world_to_screen(node.pos, viewport).distance(pos) <= 8.0 {
                let key = (ent_id, sp_idx, n_idx);
                if !ui_state.selected_nodes.contains(&key) {
                    if shift_down {
                        ui_state.selected_nodes.push(key);
                    } else {
                        ui_state.selected_nodes = vec![key];
                    }
                }
                ui_state.selected_node = Some(key);
                ui_state.interaction = CanvasInteraction::DraggingNode {
                    entity_id: ent_id,
                    origin_world: node.pos,
                    cur_world: world,
                };
                return;
            }
        }
    }

    // Empty area drag in NodeEdit -> Marquee select multiple nodes
    ui_state.interaction = CanvasInteraction::MarqueeNodes {
        start_screen: pos,
        cur_screen: pos,
    };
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

fn draw_interaction_overlay(
    ui: &egui::Ui,
    painter: &egui::Painter,
    viewport: Rect,
    _app: &AppState,
    ui_state: &UiState,
) {
    let ctrl_down = ui.input(|i| i.modifiers.ctrl);
    let shift_down = ui.input(|i| i.modifiers.shift);
    let f = ui_state.unit_mode.factor();
    let u = ui_state.unit_mode.label();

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
        CanvasInteraction::ZoomBox {
            start_screen,
            cur_screen,
        } => {
            let r = Rect::from_two_pos(*start_screen, *cur_screen);
            painter.rect_filled(r, 0.0, GOLD_PRIMARY.gamma_multiply(0.10));
            painter.rect_stroke(
                r,
                0.0,
                Stroke::new(1.2, GOLD_PRIMARY),
                egui::StrokeKind::Outside,
            );
        }
        CanvasInteraction::MarqueeSelect {
            start_screen,
            cur_screen,
        }
        | CanvasInteraction::MarqueeNodes {
            start_screen,
            cur_screen,
        } => {
            let r = Rect::from_two_pos(*start_screen, *cur_screen);
            painter.rect_filled(r, 0.0, STATE_PREVIEW.gamma_multiply(0.12));
            painter.rect_stroke(
                r,
                0.0,
                Stroke::new(1.0, STATE_PREVIEW),
                egui::StrokeKind::Outside,
            );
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
        CanvasInteraction::DraggingCornerHandle { cur_radii, .. } => {
            draw_live_hud(ui, painter, &format!("Raio Canto: {:.1} {u}", cur_radii[0] * f));
        }
        CanvasInteraction::DrawingShape {
            tool,
            start_world,
            cur_world,
        } => {
            let (m1, m2) = apply_creation_modifiers(*tool, *start_world, *cur_world, ctrl_down, shift_down);
            let p1 = ui_state.camera.world_to_screen(m1, viewport);
            let p2 = ui_state.camera.world_to_screen(m2, viewport);
            let r = Rect::from_two_pos(p1, p2);
            match tool {
                ToolKind::Line | ToolKind::SmartDim => {
                    painter.line_segment([p1, p2], Stroke::new(1.5, GOLD_PRIMARY));
                    let dist = m1.distance_to(m2) * f;
                    let ang = (m2.y - m1.y).atan2(m2.x - m1.x).to_degrees();
                    draw_live_hud(ui, painter, &format!("{dist:.1} {u} · {ang:.1}°"));
                }
                ToolKind::Ellipse => {
                    let rx = r.width() * 0.5;
                    let ry = r.height() * 0.5;
                    painter.circle_stroke(r.center(), rx.max(ry), Stroke::new(1.2, STATE_READY));
                    draw_live_hud(
                        ui,
                        painter,
                        &format!("L:{:.1} × A:{:.1} {u}", (m2.x - m1.x).abs() * f, (m2.y - m1.y).abs() * f),
                    );
                }
                _ => {
                    painter.rect_stroke(
                        r,
                        0.0,
                        Stroke::new(1.4, GOLD_PRIMARY),
                        egui::StrokeKind::Outside,
                    );
                    draw_live_hud(
                        ui,
                        painter,
                        &format!("L:{:.1} × A:{:.1} {u}", (m2.x - m1.x).abs() * f, (m2.y - m1.y).abs() * f),
                    );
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
        CanvasInteraction::Picking3Points { pts, cur_world } => {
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

fn draw_live_hud(ui: &egui::Ui, painter: &egui::Painter, text: &str) {
    let Some(pos) = ui.input(|i| i.pointer.latest_pos()) else {
        return;
    };
    let anchor = Pos2::new(pos.x + 14.0, pos.y + 18.0);
    let badge = Rect::from_min_size(anchor, Vec2::new((text.len() as f32) * 6.4 + 12.0, 19.0));
    painter.rect_filled(badge, 3.0, BG_OBSIDIAN);
    painter.rect_stroke(badge, 3.0, Stroke::new(1.0, GOLD_PRIMARY), egui::StrokeKind::Inside);
    painter.text(
        badge.center(),
        egui::Align2::CENTER_CENTER,
        text,
        egui::FontId::monospace(10.5),
        GOLD_HOVER,
    );
}

fn update_canvas_cursor(
    ui: &egui::Ui,
    response: &egui::Response,
    viewport: Rect,
    app: &AppState,
    ui_state: &UiState,
) {
    if !response.hovered() && matches!(ui_state.interaction, CanvasInteraction::Idle) {
        return;
    }
    let icon = match &ui_state.interaction {
        CanvasInteraction::Panning { .. } | CanvasInteraction::DraggingSelection { .. } => CursorIcon::Grabbing,
        CanvasInteraction::ResizingHandle { anchor, .. } => cursor_for_handle(*anchor),
        CanvasInteraction::RotatingSelection { .. } | CanvasInteraction::SkewingSelection { .. } => CursorIcon::PointingHand,
        CanvasInteraction::MovingGuide { axis, .. } => {
            if axis == "h" { CursorIcon::ResizeVertical } else { CursorIcon::ResizeHorizontal }
        }
        CanvasInteraction::Idle => {
            if let Some(pos) = response.hover_pos() {
                if let Some(idx) = ui_state.hovered_guide_idx {
                    if let Some(g) = ui_state.camera.guides.get(idx) {
                        ui.ctx().set_cursor_icon(if g.axis == "h" {
                            CursorIcon::ResizeVertical
                        } else {
                            CursorIcon::ResizeHorizontal
                        });
                        return;
                    }
                }
                if ui_state.active_tool == ToolKind::Select {
                    if let Some(bb) = ui_state.selection_bbox(&app.active_tab().doc.entities) {
                        let tl = ui_state.camera.world_to_screen(Point2::new(bb.min_x, bb.min_y), viewport);
                        let br = ui_state.camera.world_to_screen(Point2::new(bb.max_x, bb.max_y), viewport);
                        let r = Rect::from_two_pos(tl, br);
                        if let Some((anchor, _)) = handle_positions(r)
                            .into_iter()
                            .find(|(_, hp)| hp.distance(pos) <= 8.0)
                        {
                            ui.ctx().set_cursor_icon(match ui_state.transform_mode {
                                SelectionTransformMode::Scale => cursor_for_handle(anchor),
                                SelectionTransformMode::RotateSkew => CursorIcon::PointingHand,
                            });
                            return;
                        }
                    }
                    CursorIcon::Default
                } else {
                    match ui_state.active_tool {
                        ToolKind::Pan => CursorIcon::Grab,
                        ToolKind::Zoom => CursorIcon::ZoomIn,
                        ToolKind::NodeEdit => CursorIcon::PointingHand,
                        ToolKind::Text => CursorIcon::Text,
                        _ => CursorIcon::Crosshair,
                    }
                }
            } else {
                CursorIcon::Default
            }
        }
        _ => CursorIcon::Crosshair,
    };
    ui.ctx().set_cursor_icon(icon);
}

fn cursor_for_handle(anchor: Anchor9Dto) -> CursorIcon {
    match anchor {
        Anchor9Dto::TopLeft | Anchor9Dto::BottomRight => CursorIcon::ResizeNwSe,
        Anchor9Dto::TopRight | Anchor9Dto::BottomLeft => CursorIcon::ResizeNeSw,
        Anchor9Dto::MidLeft | Anchor9Dto::MidRight => CursorIcon::ResizeHorizontal,
        Anchor9Dto::TopCenter | Anchor9Dto::BottomCenter => CursorIcon::ResizeVertical,
        Anchor9Dto::Center => CursorIcon::Move,
    }
}

fn show_inline_dim_editor(ctx: &egui::Context, app: &mut AppState, ui_state: &mut UiState) {
    let Some((dim_id, mut expr, pos)) = ui_state.inline_dim_edit.clone() else {
        return;
    };
    let mut commit = false;
    let mut cancel = false;
    egui::Area::new(egui::Id::unique("inline_dim_edit_area"))
        .order(egui::Order::Foreground)
        .fixed_pos(Pos2::new(pos.x - 50.0, pos.y - 14.0))
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(BG_GRAPHITE)
                .stroke(Stroke::new(1.2, GOLD_PRIMARY))
                .corner_radius(3.0)
                .inner_margin(egui::Margin::same(5))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let te = ui.add(
                            egui::TextEdit::singleline(&mut expr)
                                .desired_width(110.0)
                                .font(egui::FontId::monospace(11.5)),
                        );
                        te.request_focus();
                        if te.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                            commit = true;
                        }
                        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                            cancel = true;
                        }
                        if ui.small_button("OK").clicked() {
                            commit = true;
                        }
                    });
                });
        });

    if cancel {
        ui_state.inline_dim_edit = None;
    } else if commit {
        if let Some(dim) = app.active_tab().dimensions.iter().find(|d| d.id == dim_id).cloned() {
            let _ = app.upsert_canvas_dimension(UpsertCanvasDimReq {
                id: Some(dim_id),
                kind: dim.kind,
                a: dim.a,
                b: dim.b,
                target_expr: expr,
                offset_pt: dim.offset_pt,
                reference_only: Some(false),
            });
        }
        ui_state.inline_dim_edit = None;
    } else {
        ui_state.inline_dim_edit = Some((dim_id, expr, pos));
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

/// Geometry-aware entity hit-testing:
/// 1) Closest contour stroke hit within pixel tolerance (`on_edge`),
/// 2) Smallest-area closed entity whose interior contains `world` (so nested holes are clickable!).
fn hit_test_entity(entities: &[bw_cad::Entity], world: Point2, px_per_mm: f32) -> Option<u64> {
    let tol = (6.5 / px_per_mm).max(0.8) as f64;
    let mut best_edge: Option<(u64, f64)> = None;
    let mut best_inside: Option<(u64, f64)> = None;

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
                if best_edge.map(|(_, d)| edge_dist < d).unwrap_or(true) {
                    best_edge = Some((ent.id, edge_dist));
                }
            } else {
                let area = bb.width() * bb.height();
                if best_inside.map(|(_, a)| area < a).unwrap_or(true) {
                    best_inside = Some((ent.id, area));
                }
            }
        }
    }

    best_edge.map(|e| e.0).or_else(|| best_inside.map(|e| e.0))
}
