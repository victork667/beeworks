use crate::theme::{self, color_from_hex, BeePalette};
use crate::tools::{
    self, apply_magnetic_snap, compute_preview_transform, draw_flat_polylines,
    draw_tool_interaction_overlay, node_edit, pick, resolve_tool_cursor, shapes_core, smart_dim,
    ToolInputCtx,
};
use crate::ui::icons::{draw_origin_reticle, draw_tool_icon};
use crate::ui_state::{CanvasInteraction, ToolKind, UiState};
use bw_app::{AppState, MoveCanvasDimReq, UpsertCanvasDimReq};
use bw_cad::{
    move_node_handle_mirror, move_nodes_edited, BBox2, Point2,
    SnapKind,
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
    if ui_state.zoom_objects_pending {
        ui_state.zoom_objects_pending = false;
        let mut all_bb: Option<BBox2> = None;
        for ent in &app.active_tab().doc.entities {
            if !ent.visible {
                continue;
            }
            if let Some(bb) = ent.path.bbox(0.1) {
                all_bb = Some(match all_bb {
                    Some(acc) => acc.union(bb),
                    None => bb,
                });
            }
        }
        if let Some(bb) = all_bb {
            ui_state.camera.zoom_to_bbox(bb, viewport);
        } else {
            ui_state.camera.fit_bed(bed_w, bed_h, viewport);
        }
    }
    if ui_state.zoom_selection_pending {
        ui_state.zoom_selection_pending = false;
        if let Some(bb) = ui_state.selection_bbox(&app.active_tab().doc.entities) {
            ui_state.camera.zoom_to_bbox(bb, viewport);
        }
    }

    let pal = theme::from_ui(ui);
    let response = ui.allocate_rect(viewport, egui::Sense::click_and_drag());
    let painter = ui.painter_at(viewport);
    painter.rect_filled(viewport, 0.0, pal.bg_obsidian);

    let bed_tl = ui_state.camera.world_to_screen(Point2::new(0.0, 0.0), viewport);
    let bed_br = ui_state.camera.world_to_screen(Point2::new(bed_w, bed_h), viewport);
    let bed_rect = Rect::from_two_pos(bed_tl, bed_br);
    if !pal.dark {
        let shadow_r = bed_rect.translate(Vec2::new(3.0, 3.0));
        painter.rect_filled(shadow_r, 0.0, Color32::from_black_alpha(18));
    }
    painter.rect_filled(bed_rect, 0.0, pal.bg_canvas_bed);

    if ui_state.camera.show_grid {
        draw_metric_grid(&painter, viewport, bed_rect, bed_w, bed_h, ui_state, &pal);
    }
    if ui_state.camera.show_guides {
        draw_guides(&painter, viewport, ui_state, &pal);
    }
    painter.rect_stroke(
        bed_rect,
        0.0,
        Stroke::new(1.0, pal.border_hair),
        egui::StrokeKind::Outside,
    );
    draw_origin_reticle(&painter, bed_tl, &pal);

    draw_rasters(ui.ctx(), &painter, viewport, app, ui_state, &pal);
    draw_entities(&painter, viewport, app, ui_state, &pal);

    if ui_state.camera.show_dimensions {
        draw_canvas_dimensions(&painter, viewport, app, ui_state, &pal);
    }

    if ui_state.active_tool == ToolKind::NodeEdit {
        node_edit::draw_node_edit_overlay(&painter, viewport, app, ui_state);
    } else {
        pick::draw_selection_overlay(&painter, viewport, app, ui_state);
    }
    shapes_core::draw_arc_handles(&painter, viewport, app, ui_state);
    crate::tools::bspline::draw_persistent_overlay(&painter, viewport, app, ui_state);
    crate::tools::glyph::draw_glyph_handles(&painter, viewport, app, ui_state);
    crate::tools::corner_round::draw_handles(&painter, viewport, app, ui_state);

    if ui_state.sim_playing && app.active_tab().cam_plan.is_some() {
        let dt = ui.input(|i| i.stable_dt);
        ui_state.sim_progress = (ui_state.sim_progress + dt * 0.14 * ui_state.sim_speed) % 1.0;
        ui.ctx().request_repaint();
    }
    draw_cam_overlay(&painter, viewport, app, ui_state, &pal);

    handle_canvas_input(ui, &response, viewport, app, ui_state);
    draw_tool_interaction_overlay(ui, &painter, viewport, app, ui_state);
    draw_measure_overlay(&painter, viewport, ui_state, &pal);
    draw_snap_indicator(&painter, viewport, ui_state, &pal);
    draw_cursor_tool_badge(&painter, &response, viewport, ui_state, &pal);
    update_canvas_cursor(ui, &response, viewport, app, ui_state);

    if ui_state.camera.show_rulers {
        draw_rulers(ui, available, viewport, ui_state, &pal);
    }
    show_inline_dim_editor(ui.ctx(), app, ui_state, &pal);
}

fn draw_metric_grid(
    painter: &egui::Painter,
    viewport: Rect,
    bed_rect: Rect,
    bed_w: f64,
    bed_h: f64,
    ui_state: &UiState,
    pal: &BeePalette,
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

    let minor_stroke = Stroke::new(1.0, pal.grid_minor);
    let major_stroke = Stroke::new(1.0, pal.grid_major);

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
    pal: &BeePalette,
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
                        Stroke::new(1.4, pal.state_preview),
                        egui::StrokeKind::Outside,
                    );
                }
            }
        }
    }
}

fn draw_entities(
    painter: &egui::Painter,
    viewport: Rect,
    app: &AppState,
    ui_state: &mut UiState,
    pal: &BeePalette,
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
    let camera = ui_state.camera.clone();
    let resuming_target = match &ui_state.interaction {
        CanvasInteraction::DrawingBezier {
            continue_target, ..
        } => *continue_target,
        _ => None,
    };

    for ent in &doc.entities {
        if !ent.visible {
            continue;
        }
        let is_selected = ui_state.selected_ids.contains(&ent.id);
        let layer_hex = doc
            .layers
            .iter()
            .find(|l| l.id == ent.layer_id)
            .map(|l| l.color_hex.as_str())
            .unwrap_or("#F5B800");
        let base_color = if ent.is_construction {
            pal.state_preview.gamma_multiply(0.65)
        } else {
            theme::canvas_stroke_color(pal, color_from_hex(layer_hex))
        };
        let stroke = if is_selected {
            Stroke::new(2.0, pal.gold_hover)
        } else {
            Stroke::new(1.35, base_color)
        };

        let cached = ui_state.cached_entity(ent, flatten_tol);
        if (preview.is_none() || !is_selected)
            && !cached.bbox_mm.map(|bb| bb.intersects(view_bb)).unwrap_or(true)
        {
            continue;
        }
        let resuming_sp_idx = match resuming_target {
            Some((c_ent, c_sp)) if c_ent == ent.id => Some(c_sp),
            _ => None,
        };
        let filtered_flat: Vec<(Vec<Point2>, bool)>;
        let flat: &[(Vec<Point2>, bool)] = if let Some(skip_sp) = resuming_sp_idx {
            filtered_flat = cached
                .subpaths
                .iter()
                .enumerate()
                .filter(|(idx, _)| *idx != skip_sp)
                .map(|(_, s)| s.clone())
                .collect();
            if filtered_flat.is_empty() {
                continue;
            }
            &filtered_flat
        } else {
            &cached.subpaths
        };

        if let Some((xform, keep_orig)) = preview {
            if is_selected {
                if keep_orig {
                    draw_flat_polylines(
                        painter,
                        viewport,
                        &camera,
                        flat,
                        None,
                        Stroke::new(1.2, base_color.gamma_multiply(0.6)),
                    );
                }
                draw_flat_polylines(
                    painter,
                    viewport,
                    &camera,
                    flat,
                    Some(xform),
                    Stroke::new(1.8, pal.gold_primary),
                );
                continue;
            }
        }
        draw_flat_polylines(painter, viewport, &camera, flat, None, stroke);
    }

    draw_transient_node_preview(painter, viewport, &doc, ui_state, flatten_tol, pal);
}

fn draw_transient_node_preview(
    painter: &egui::Painter,
    viewport: Rect,
    doc: &bw_cad::Document,
    ui_state: &UiState,
    tol: f64,
    pal: &BeePalette,
) {
    let preview_path: Option<bw_cad::Path2D> = match &ui_state.interaction {
        CanvasInteraction::DraggingNode {
            entity_id,
            origin_world,
            cur_world,
            ..
        } => doc.entity(*entity_id).map(|ent| {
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
            let _ = move_nodes_edited(
                &mut p,
                &pairs,
                dx,
                dy,
                ui_state.node_mirror_axis,
                ui_state.node_elastic_mode,
            );
            p
        }),
        CanvasInteraction::DraggingBezierHandle {
            entity_id,
            subpath_idx,
            node_idx,
            is_out,
            cur_pos,
        } => doc.entity(*entity_id).map(|ent| {
            let mut p = ent.path.clone();
            let _ = move_node_handle_mirror(
                &mut p,
                *subpath_idx,
                *node_idx,
                *is_out,
                *cur_pos,
                ui_state.node_mirror_axis,
            );
            p
        }),
        CanvasInteraction::DraggingCornerHandle {
            entity_id,
            cur_radii,
            style,
            ..
        } => doc.entity(*entity_id).and_then(|ent| {
            let rect = shapes_core::rectangle_frame_of(ent)?;
            let max_r = rect.max_corner_radius();
            let radii = cur_radii.map(|r| r.clamp(0.0, max_r));
            rect.build_path(Some(radii), *style).ok()
        }),
        CanvasInteraction::DraggingEllipseArc { .. } => shapes_core::arc_drag_preview_path(ui_state),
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
            Stroke::new(1.8, pal.state_ready),
        );
    }
}

fn draw_canvas_dimensions(
    painter: &egui::Painter,
    viewport: Rect,
    app: &AppState,
    ui_state: &UiState,
    pal: &BeePalette,
) {
    let tab = app.active_tab();
    let f = ui_state.unit_mode.factor();
    let u = ui_state.unit_mode.label();
    for dim in &tab.dimensions {
        let off_pt = if let CanvasInteraction::MovingDim { dim_id, pos_mm } = &ui_state.interaction {
            if *dim_id == dim.id {
                *pos_mm
            } else {
                dim.offset_pt
            }
        } else {
            dim.offset_pt
        };
        smart_dim::draw_technical_dimension(
            painter,
            viewport,
            &ui_state.camera,
            &tab.doc,
            dim.kind,
            &dim.a,
            dim.b.as_ref(),
            off_pt,
            dim.value_mm,
            f,
            u,
            dim.reference_only,
            ui_state.is_dim_selected(dim.id),
            ui_state.hovered_dim_id == Some(dim.id),
            false,
            pal,
        );
    }
}

fn draw_cam_overlay(
    painter: &egui::Painter,
    viewport: Rect,
    app: &AppState,
    ui_state: &UiState,
    pal: &BeePalette,
) {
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
                painter.line_segment(
                    [p1, p2],
                    Stroke::new(0.9, pal.state_alert.gamma_multiply(0.55)),
                );
            } else {
                painter.line_segment(
                    [p1, p2],
                    Stroke::new(1.1, pal.state_preview.gamma_multiply(0.55)),
                );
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
                painter.line_segment([p1, p2], Stroke::new(2.2, pal.state_ready));
            }
        }
        let head = ui_state.camera.world_to_screen(segs[cur_idx].end, viewport);
        painter.circle_filled(head, 5.0, pal.gold_primary);
        painter.circle_stroke(head, 8.0, Stroke::new(1.2, pal.state_ready));
    }
}

fn draw_guides(
    painter: &egui::Painter,
    viewport: Rect,
    ui_state: &UiState,
    pal: &BeePalette,
) {
    let f = ui_state.unit_mode.factor();
    let u = ui_state.unit_mode.label();
    for (idx, g) in ui_state.camera.guides.iter().enumerate() {
        let is_hov = ui_state.hovered_guide_idx == Some(idx);
        let is_sel = ui_state.selected_guide_idx == Some(idx);
        let active = is_hov || is_sel;
        let col = if active {
            pal.gold_primary
        } else {
            pal.state_preview.gamma_multiply(0.65)
        };
        let width = if is_sel { 1.7 } else if is_hov { 1.4 } else { 1.0 };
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
                if is_sel {
                    let lbl = format!("Y: {:.1} {u}", pos_mm * f);
                    let chip = Rect::from_min_size(
                        Pos2::new(viewport.min.x + 6.0, sy - 16.0),
                        Vec2::new((lbl.len() as f32) * 6.2 + 10.0, 15.0),
                    );
                    painter.rect_filled(chip, 3.0, pal.bg_surface);
                    painter.rect_stroke(chip, 3.0, Stroke::new(1.0, pal.gold_primary), egui::StrokeKind::Inside);
                    painter.text(chip.center(), egui::Align2::CENTER_CENTER, lbl, egui::FontId::monospace(9.5), pal.gold_hover);
                }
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
                if is_sel {
                    let lbl = format!("X: {:.1} {u}", pos_mm * f);
                    let chip = Rect::from_min_size(
                        Pos2::new(sx + 6.0, viewport.min.y + 6.0),
                        Vec2::new((lbl.len() as f32) * 6.2 + 10.0, 15.0),
                    );
                    painter.rect_filled(chip, 3.0, pal.bg_surface);
                    painter.rect_stroke(chip, 3.0, Stroke::new(1.0, pal.gold_primary), egui::StrokeKind::Inside);
                    painter.text(chip.center(), egui::Align2::CENTER_CENTER, lbl, egui::FontId::monospace(9.5), pal.gold_hover);
                }
            }
        }
    }
}

fn draw_measure_overlay(
    painter: &egui::Painter,
    viewport: Rect,
    ui_state: &UiState,
    pal: &BeePalette,
) {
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
        Stroke::new(1.0, pal.state_ready.gamma_multiply(0.55)),
        3.0,
        3.0,
    ));
    painter.line_segment([s1, s2], Stroke::new(1.8, pal.state_ready));
    painter.circle_filled(s1, 3.5, pal.gold_primary);
    painter.circle_filled(s2, 3.5, pal.state_ready);

    let f = ui_state.unit_mode.factor();
    let u = ui_state.unit_mode.label();
    let dist = p1.distance_to(p2) * f;
    let dx = (p2.x - p1.x).abs() * f;
    let dy = (p2.y - p1.y).abs() * f;
    let ang = (p2.y - p1.y).atan2(p2.x - p1.x).to_degrees();
    let txt = format!("{dist:.2} {u}  (ΔX:{dx:.2} ΔY:{dy:.2} · {ang:.1}°)");
    let mid = Pos2::new((s1.x + s2.x) * 0.5, (s1.y + s2.y) * 0.5 - 14.0);
    let badge = Rect::from_center_size(mid, Vec2::new((txt.len() as f32) * 6.3 + 12.0, 20.0));
    painter.rect_filled(badge, 4.0, pal.bg_surface);
    painter.rect_stroke(
        badge,
        4.0,
        Stroke::new(1.0, pal.state_ready),
        egui::StrokeKind::Inside,
    );
    painter.text(
        mid,
        egui::Align2::CENTER_CENTER,
        txt,
        egui::FontId::monospace(10.5),
        pal.state_ready,
    );
}

fn find_hovered_guide(
    pos: Pos2,
    viewport: Rect,
    app: &AppState,
    ui_state: &UiState,
) -> Option<usize> {
    // Only interactive in Select tool so guides act cleanly as non-blocking snap references when drawing.
    if ui_state.active_tool != ToolKind::Select || !ui_state.camera.show_guides {
        return None;
    }
    if pick::hover_cursor(pos, viewport, app, ui_state) != CursorIcon::Default {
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

fn find_dim_at(
    pos: Pos2,
    viewport: Rect,
    app: &AppState,
    ui_state: &UiState,
) -> Option<(u64, String, Point2)> {
    if !ui_state.camera.show_dimensions {
        return None;
    }
    let tab = app.active_tab();
    let f = ui_state.unit_mode.factor();
    let u = ui_state.unit_mode.label();
    for dim in tab.dimensions.iter().rev() {
        let rect = smart_dim::dim_pill_rect(dim, viewport, &ui_state.camera, &tab.doc, f, u);
        if rect.contains(pos) {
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
    let middle_down = ui.input(|i| i.pointer.middle_down());
    let secondary_down = ui.input(|i| i.pointer.secondary_down());

    pick::poll_in_flight_modifiers(ui, ui_state);
    crate::tools::curves::poll_in_flight_keys(ui, ui_state);

    if let Some(hover_pos) = response.hover_pos() {
        ui_state.hovered_guide_idx = find_hovered_guide(hover_pos, viewport, app, ui_state);
        let in_dim_pick = matches!(
            ui_state.interaction,
            CanvasInteraction::SmartDimPickedOne { .. }
                | CanvasInteraction::SmartDimPickedTwo { .. }
        );
        ui_state.hovered_dim_id = if in_dim_pick {
            None
        } else {
            find_dim_at(hover_pos, viewport, app, ui_state).map(|(id, _, _)| id)
        };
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
        smart_dim::handle_hover_move(app, ui_state, raw_world, shift_down);

        if ui_state.active_tool == ToolKind::Measure
            && ui_state.measure.p1.is_some()
            && !ui_state.measure.locked
        {
            ui_state.measure.p2 = Some(snapped);
        }
        if let CanvasInteraction::DrawingBezier {
            cur_world,
            dragging_handle: false,
            ..
        } = &mut ui_state.interaction
        {
            *cur_world = snapped;
        }
        if let CanvasInteraction::DrawingShape {
            tool: ToolKind::Line,
            cur_world,
            ..
        } = &mut ui_state.interaction
        {
            *cur_world = snapped;
        }
        if let CanvasInteraction::Picking3Points { cur_world, .. } = &mut ui_state.interaction {
            *cur_world = snapped;
        }
        if let CanvasInteraction::DrawingBSpline {
            cur_world,
            rmb_anchor: None,
            ..
        } = &mut ui_state.interaction
        {
            *cur_world = snapped;
        }

        let scroll_delta = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll_delta.abs() > 0.1 {
            let factor = (1.0 + scroll_delta * 0.0015).clamp(0.75, 1.35);
            ui_state.camera.zoom_at(hover_pos, viewport, factor);
        }
    } else if matches!(ui_state.interaction, CanvasInteraction::Idle) {
        ui_state.hovered_guide_idx = None;
        ui_state.hovered_dim_id = None;
    }

    if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
        if let CanvasInteraction::DrawingBezier {
            nodes,
            continue_target,
            ..
        } = std::mem::replace(&mut ui_state.interaction, CanvasInteraction::Idle)
        {
            crate::tools::curves::commit_bezier_with_target(
                app,
                ui_state,
                nodes,
                false,
                continue_target,
            );
        }
    }

    if response.drag_started() {
        if ui_state.inline_dim_edit.is_none() {
            ui.ctx().memory_mut(|m| {
                if let Some(id) = m.focused() {
                    m.surrender_focus(id);
                }
            });
        }
        if let Some(pos) = response.interact_pointer_pos() {
            let raw_world = ui_state.camera.screen_to_world(pos, viewport);
            let snapped = apply_magnetic_snap(raw_world, app, ui_state, None);

            if middle_down {
                if matches!(
                    ui_state.interaction,
                    CanvasInteraction::DrawingBezier { .. } | CanvasInteraction::Picking3Points { .. }
                ) {
                    ui_state.suspended_interaction = Some(std::mem::replace(
                        &mut ui_state.interaction,
                        CanvasInteraction::Panning { last_pos: pos },
                    ));
                } else {
                    ui_state.interaction = CanvasInteraction::Panning { last_pos: pos };
                }
            } else if !matches!(
                ui_state.interaction,
                CanvasInteraction::SmartDimPickedOne { .. }
                    | CanvasInteraction::SmartDimPickedTwo { .. }
            ) && find_dim_at(pos, viewport, app, ui_state).is_some()
            {
                if let Some((dim_id, _, off_pt)) = find_dim_at(pos, viewport, app, ui_state) {
                    ui_state.select_single_dim(Some(dim_id));
                    ui_state.selected_ids.clear();
                    ui_state.selected_guide_idx = None;
                    ui_state.interaction = CanvasInteraction::MovingDim {
                        dim_id,
                        pos_mm: off_pt,
                    };
                }
            } else if let Some(g_idx) = find_hovered_guide(pos, viewport, app, ui_state) {
                let (g_axis, g_pos) = {
                    let g = &ui_state.camera.guides[g_idx];
                    (g.axis.clone(), g.position_mm)
                };
                ui_state.selected_guide_idx = Some(g_idx);
                ui_state.selected_ids.clear();
                ui_state.clear_dim_selection();
                ui_state.interaction = CanvasInteraction::MovingGuide {
                    index: g_idx,
                    axis: g_axis,
                    pos_mm: g_pos,
                };
            } else {
                let mut ctx = ToolInputCtx {
                    ui,
                    viewport,
                    app,
                    ui_state,
                    shift_down,
                    ctrl_down,
                    alt_down,
                    secondary_down,
                };
                tools::dispatch_drag_started(&mut ctx, pos, raw_world, snapped);
            }
        }
    }

    if response.dragged() {
        if let Some(pos) = response.interact_pointer_pos() {
            let raw_world = ui_state.camera.screen_to_world(pos, viewport);
            match ui_state.interaction.clone() {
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
                _ => {
                    let mut ctx = ToolInputCtx {
                        ui,
                        viewport,
                        app,
                        ui_state,
                        shift_down,
                        ctrl_down,
                        alt_down,
                        secondary_down,
                    };
                    tools::dispatch_dragged(&mut ctx, pos, raw_world);
                }
            }
        }
    }

    if response.drag_stopped() {
        let end_pos = response.interact_pointer_pos();
        match ui_state.interaction.clone() {
            CanvasInteraction::MovingGuide { index, pos_mm, .. } => {
                ui_state.interaction = CanvasInteraction::Idle;
                if index < ui_state.camera.guides.len() {
                    if end_pos.map(|p| !viewport.contains(p)).unwrap_or(false) {
                        ui_state.camera.guides.remove(index);
                        ui_state.hovered_guide_idx = None;
                        ui_state.selected_guide_idx = None;
                    } else {
                        ui_state.camera.guides[index].position_mm = pos_mm;
                        ui_state.selected_guide_idx = Some(index);
                    }
                }
            }
            CanvasInteraction::MovingDim { dim_id, pos_mm } => {
                ui_state.interaction = CanvasInteraction::Idle;
                let _ = app.move_canvas_dimension(MoveCanvasDimReq {
                    id: dim_id,
                    offset_pt: pos_mm,
                });
            }
            _ => {
                let mut ctx = ToolInputCtx {
                    ui,
                    viewport,
                    app,
                    ui_state,
                    shift_down,
                    ctrl_down,
                    alt_down,
                    secondary_down,
                };
                tools::dispatch_drag_stopped(&mut ctx, end_pos);
            }
        }
    }

    if response.double_clicked() {
        if let Some(pos) = response.interact_pointer_pos() {
            let raw_world = ui_state.camera.screen_to_world(pos, viewport);
            if let Some((dim_id, expr, _)) = find_dim_at(pos, viewport, app, ui_state) {
                ui_state.select_single_dim(Some(dim_id));
                ui_state.inline_dim_edit = Some((dim_id, expr, pos));
                ui_state.inline_dim_focused = false;
                return;
            }
            if let Some(g_idx) = find_hovered_guide(pos, viewport, app, ui_state) {
                ui_state.camera.guides.remove(g_idx);
                ui_state.hovered_guide_idx = None;
                ui_state.selected_guide_idx = None;
                return;
            }
            let mut ctx = ToolInputCtx {
                ui,
                viewport,
                app,
                ui_state,
                shift_down,
                ctrl_down,
                alt_down,
                secondary_down,
            };
            if tools::dispatch_double_clicked(&mut ctx, pos, raw_world) {
                return;
            }
        }
    }

    if ui_state.active_tool == ToolKind::Zoom && response.secondary_clicked() {
        if let Some(pos) = response.interact_pointer_pos() {
            ui_state.camera.zoom_at(pos, viewport, 1.0 / 1.35);
            let _ = ui_state.pop_tool_return(crate::ui_state::ToolReturnTrigger::OneShotZoom);
        }
    }

    if response.clicked() {
        if ui_state.inline_dim_edit.is_none() {
            ui.ctx().memory_mut(|m| {
                if let Some(id) = m.focused() {
                    m.surrender_focus(id);
                }
            });
        }
        if let Some(pos) = response.interact_pointer_pos() {
            let in_dim_pick = matches!(
                ui_state.interaction,
                CanvasInteraction::SmartDimPickedOne { .. }
                    | CanvasInteraction::SmartDimPickedTwo { .. }
            );
            if !in_dim_pick {
                if let Some((dim_id, _, _)) = find_dim_at(pos, viewport, app, ui_state) {
                    if shift_down {
                        ui_state.toggle_dim_selected(dim_id);
                    } else {
                        ui_state.select_single_dim(Some(dim_id));
                    }
                    ui_state.selected_ids.clear();
                    ui_state.selected_guide_idx = None;
                    return;
                }
                if !shift_down {
                    ui_state.clear_dim_selection();
                }
            }
            if let Some(g_idx) = find_hovered_guide(pos, viewport, app, ui_state) {
                ui_state.selected_guide_idx = Some(g_idx);
                ui_state.selected_ids.clear();
                ui_state.clear_dim_selection();
                return;
            }
            if !shift_down {
                ui_state.selected_guide_idx = None;
            }
            let raw_world = ui_state.camera.screen_to_world(pos, viewport);
            let snapped = apply_magnetic_snap(raw_world, app, ui_state, None);
            let mut ctx = ToolInputCtx {
                ui,
                viewport,
                app,
                ui_state,
                shift_down,
                ctrl_down,
                alt_down,
                secondary_down,
            };
            tools::dispatch_clicked(&mut ctx, pos, raw_world, snapped);
        }
    }

    tools::dispatch_context_menu(response, app, ui_state);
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
    if let CanvasInteraction::MovingGuide { axis, .. } = &ui_state.interaction {
        ui.ctx().set_cursor_icon(if axis == "h" {
            CursorIcon::ResizeVertical
        } else {
            CursorIcon::ResizeHorizontal
        });
        return;
    }
    if matches!(ui_state.interaction, CanvasInteraction::MovingDim { .. }) {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        return;
    }
    if matches!(ui_state.interaction, CanvasInteraction::Idle) {
        if ui_state.hovered_dim_id.is_some() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            return;
        }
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
    }
    let icon = resolve_tool_cursor(ui, response, viewport, app, ui_state);
    ui.ctx().set_cursor_icon(icon);
}

/// Desenha o mini ícone da ferramenta ativa no canto inferior direito do ponteiro dentro do canvas.
fn draw_cursor_tool_badge(
    painter: &egui::Painter,
    response: &egui::Response,
    viewport: Rect,
    ui_state: &UiState,
    pal: &BeePalette,
) {
    if ui_state.active_tool == ToolKind::Select || ui_state.inline_dim_edit.is_some() {
        return;
    }
    let Some(pos) = response.hover_pos() else {
        return;
    };
    if !viewport.contains(pos) {
        return;
    }
    let badge_rect = Rect::from_min_size(pos + Vec2::new(12.0, 12.0), Vec2::splat(18.0));
    painter.rect_filled(badge_rect, 4.0, pal.bg_surface.gamma_multiply(0.96));
    painter.rect_stroke(
        badge_rect,
        4.0,
        Stroke::new(1.0, pal.gold_primary.gamma_multiply(0.85)),
        egui::StrokeKind::Inside,
    );
    draw_tool_icon(
        painter,
        badge_rect.shrink(1.5),
        ui_state.active_tool,
        pal.gold_hover,
        false,
        pal,
    );
}

fn show_inline_dim_editor(
    ctx: &egui::Context,
    app: &mut AppState,
    ui_state: &mut UiState,
    pal: &BeePalette,
) {
    let Some((dim_id, mut expr, pos)) = ui_state.inline_dim_edit.clone() else {
        return;
    };
    let mut commit = false;
    let mut cancel = false;
    let mut delete_dim = false;
    let mut toggle_ref = false;
    let is_ref = app
        .active_tab()
        .dimensions
        .iter()
        .find(|d| d.id == dim_id)
        .map(|d| d.reference_only)
        .unwrap_or(false);

    egui::Area::new(egui::Id::unique("inline_dim_edit_area"))
        .order(egui::Order::Foreground)
        .fixed_pos(Pos2::new(pos.x - 50.0, pos.y - 14.0))
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(pal.bg_surface)
                .stroke(Stroke::new(1.2, pal.gold_primary))
                .corner_radius(6.0)
                .inner_margin(egui::Margin::same(5))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let enter_before = ui.input(|i| i.key_pressed(egui::Key::Enter));
                        let te = ui.add(
                            egui::TextEdit::singleline(&mut expr)
                                .desired_width(110.0)
                                .font(egui::FontId::monospace(11.5)),
                        );
                        if !ui_state.inline_dim_focused {
                            te.request_focus();
                            ui_state.inline_dim_focused = true;
                        }
                        if enter_before && (te.has_focus() || te.lost_focus()) {
                            commit = true;
                        }
                        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                            cancel = true;
                        }
                        if ui.small_button("OK").clicked() {
                            commit = true;
                        }
                        let ref_lbl = if is_ref { "Ref✓" } else { "Ref" };
                        if ui
                            .small_button(ref_lbl)
                            .on_hover_text("Alternar cota apenas de referência (não redimensiona)")
                            .clicked()
                        {
                            toggle_ref = true;
                        }
                        if ui
                            .small_button("Excluir")
                            .on_hover_text("Remover esta cota (Del)")
                            .clicked()
                        {
                            delete_dim = true;
                        }
                    });
                });
        });

    if cancel {
        ui_state.inline_dim_edit = None;
    } else if delete_dim {
        app.delete_canvas_dimension(dim_id);
        ui_state.clear_dim_selection();
        if ui_state.hovered_dim_id == Some(dim_id) {
            ui_state.hovered_dim_id = None;
        }
        ui_state.inline_dim_edit = None;
    } else if commit || toggle_ref {
        if let Some(dim) = app
            .active_tab()
            .dimensions
            .iter()
            .find(|d| d.id == dim_id)
            .cloned()
        {
            let next_ref = if toggle_ref {
                !dim.reference_only
            } else {
                false
            };
            let _ = app.upsert_canvas_dimension(UpsertCanvasDimReq {
                id: Some(dim_id),
                kind: dim.kind,
                a: dim.a,
                b: dim.b,
                target_expr: expr,
                offset_pt: dim.offset_pt,
                reference_only: Some(next_ref),
            });
        }
        ui_state.inline_dim_edit = None;
    } else {
        ui_state.inline_dim_edit = Some((dim_id, expr, pos));
    }
}

fn draw_snap_indicator(
    painter: &egui::Painter,
    viewport: Rect,
    ui_state: &UiState,
    pal: &BeePalette,
) {
    if let Some(gx) = ui_state.snap_guide_x {
        let sx = ui_state.camera.world_to_screen(Point2::new(gx, 0.0), viewport).x;
        painter.add(egui::Shape::dashed_line(
            &[Pos2::new(sx, viewport.min.y), Pos2::new(sx, viewport.max.y)],
            Stroke::new(1.0, pal.state_ready.gamma_multiply(0.75)),
            4.0,
            4.0,
        ));
    }
    if let Some(gy) = ui_state.snap_guide_y {
        let sy = ui_state.camera.world_to_screen(Point2::new(0.0, gy), viewport).y;
        painter.add(egui::Shape::dashed_line(
            &[Pos2::new(viewport.min.x, sy), Pos2::new(viewport.max.x, sy)],
            Stroke::new(1.0, pal.state_ready.gamma_multiply(0.75)),
            4.0,
            4.0,
        ));
    }
    let Some(hit) = ui_state.hovered_snap else {
        return;
    };
    let s = ui_state.camera.world_to_screen(hit.point, viewport);
    let col = match hit.kind {
        SnapKind::Node | SnapKind::BBoxCorner => pal.gold_primary,
        SnapKind::BBoxCenter | SnapKind::Midpoint => pal.state_preview,
        SnapKind::Edge | SnapKind::BedOrigin => pal.state_ready,
        SnapKind::Grid => pal.ink_primary,
    };
    painter.circle_stroke(s, 5.5, Stroke::new(1.4, col));
    let lbl = match hit.kind {
        SnapKind::Node => "Nó",
        SnapKind::Midpoint => "Meio",
        SnapKind::Edge => "Borda",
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

fn draw_rulers(
    ui: &mut egui::Ui,
    outer: Rect,
    viewport: Rect,
    ui_state: &mut UiState,
    pal: &BeePalette,
) {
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
                let new_idx = ui_state.camera.guides.len();
                ui_state.camera.guides.push(bw_app::GuideLineDto {
                    id: format!("g_{}", new_idx + 1),
                    axis,
                    position_mm: pos_mm,
                });
                ui_state.camera.show_guides = true;
                ui_state.selected_guide_idx = Some(new_idx);
                ui_state.selected_ids.clear();
                ui_state.clear_dim_selection();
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
                let new_idx = ui_state.camera.guides.len();
                ui_state.camera.guides.push(bw_app::GuideLineDto {
                    id: format!("g_{}", new_idx + 1),
                    axis,
                    position_mm: pos_mm,
                });
                ui_state.camera.show_guides = true;
                ui_state.selected_guide_idx = Some(new_idx);
                ui_state.selected_ids.clear();
                ui_state.clear_dim_selection();
            }
        }
    }

    painter.rect_filled(top_bar, 0.0, pal.bg_graphite);
    painter.rect_filled(left_bar, 0.0, pal.bg_graphite);
    painter.rect_filled(corner, 0.0, pal.bg_elevated);
    painter.line_segment(
        [Pos2::new(outer.min.x, viewport.min.y), Pos2::new(outer.max.x, viewport.min.y)],
        Stroke::new(1.0, pal.border_hair),
    );
    painter.line_segment(
        [Pos2::new(viewport.min.x, outer.min.y), Pos2::new(viewport.min.x, outer.max.y)],
        Stroke::new(1.0, pal.border_hair),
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
                Stroke::new(1.0, pal.ink_muted),
            );
            painter.text(
                Pos2::new(sx + 2.0, top_bar.min.y + 2.0),
                egui::Align2::LEFT_TOP,
                format!("{gx:.0}"),
                egui::FontId::monospace(9.5),
                pal.ink_secondary,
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
                Stroke::new(1.0, pal.ink_muted),
            );
            painter.text(
                Pos2::new(left_bar.min.x + 2.0, sy + 1.0),
                egui::Align2::LEFT_TOP,
                format!("{gy:.0}"),
                egui::FontId::monospace(9.0),
                pal.ink_secondary,
            );
        }
        gy += step;
    }
}
