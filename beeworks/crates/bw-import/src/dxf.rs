use crate::error::{ImportError, Result};
use crate::options::{DxfUnitMode, FileFormat, ImportOptions, ImportReport, ImportResult};
use bw_cad::{nearest_palette_pen, BezierNode, Document, Path2D, Point2, SubPath};
use dxf::entities::EntityType;
use dxf::enums::Units;
use dxf::Drawing;
use std::collections::HashMap;
use std::io::Cursor;

fn resolve_dxf_scale_mm(drawing: &Drawing, mode: DxfUnitMode) -> f64 {
    match mode {
        DxfUnitMode::Millimeters => 1.0,
        DxfUnitMode::Inches => 25.4,
        DxfUnitMode::Auto => match drawing.header.default_drawing_units {
            Units::Inches => 25.4,
            Units::Feet => 304.8,
            Units::Centimeters => 10.0,
            Units::Meters => 1000.0,
            _ => 1.0,
        },
    }
}

fn aci_color_to_rgb(index: i16) -> (u8, u8, u8) {
    match index {
        1 => (255, 0, 0),
        2 => (245, 184, 0),
        3 => (74, 222, 128),
        4 => (34, 211, 238),
        5 => (56, 189, 248),
        6 => (192, 132, 252),
        7 => (244, 245, 247),
        8 | 9 => (148, 163, 184),
        30 => (251, 146, 60),
        _ => (245, 184, 0),
    }
}

fn bulge_arc_points(a: Point2, b: Point2, bulge: f64) -> Vec<Point2> {
    if bulge.abs() < 1e-6 {
        return vec![b];
    }
    let chord = a.distance_to(b);
    if chord < 1e-9 {
        return vec![b];
    }
    let theta = 4.0 * bulge.atan();
    let r = (chord * 0.5) / (theta * 0.5).sin().abs();
    let steps = ((theta.abs() * r / 0.25).ceil() as usize).clamp(4, 72);
    let mid = a.midpoint(b);
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let nx = -dy / chord;
    let ny = dx / chord;
    let h = (chord * 0.5) / (theta * 0.5).tan();
    let sign = if bulge > 0.0 { 1.0 } else { -1.0 };
    let cx = mid.x + nx * h * sign;
    let cy = mid.y + ny * h * sign;
    let start_ang = (a.y - cy).atan2(a.x - cx);

    (1..=steps)
        .map(|i| {
            let ang = start_ang + theta * (i as f64 / steps as f64);
            Point2::new(cx + r * ang.cos(), cy + r * ang.sin())
        })
        .collect()
}

pub fn import_dxf_bytes(bytes: &[u8], name: &str, opts: &ImportOptions) -> Result<ImportResult> {
    let mut cursor = Cursor::new(bytes);
    let drawing = Drawing::load(&mut cursor)
        .map_err(|e| ImportError::ParseError(format!("DXF load error: {e}")))?;

    let scale = resolve_dxf_scale_mm(&drawing, opts.dxf_unit);
    let mut doc = Document::new(name, opts.bed_width_mm, opts.bed_height_mm);
    let mut warnings = Vec::new();

    let mut layer_pen_map: HashMap<String, u32> = HashMap::new();
    for layer in drawing.layers() {
        let pen = if opts.map_colors_to_layers {
            let aci = layer.color.index().unwrap_or(2) as i16;
            nearest_palette_pen(aci_color_to_rgb(aci))
        } else {
            0
        };
        let lid = doc.ensure_layer_for_pen(pen);
        layer_pen_map.insert(layer.name.clone(), lid);
    }

    for ent in drawing.entities() {
        let layer_id = if opts.map_colors_to_layers {
            if let Some(aci) = ent.common.color.index() {
                let pen = nearest_palette_pen(aci_color_to_rgb(aci as i16));
                doc.ensure_layer_for_pen(pen)
            } else {
                *layer_pen_map.get(&ent.common.layer).unwrap_or(&0)
            }
        } else {
            0
        };

        match &ent.specific {
            EntityType::Line(line) => {
                let p1 = Point2::new(line.p1.x * scale, -line.p1.y * scale);
                let p2 = Point2::new(line.p2.x * scale, -line.p2.y * scale);
                doc.add_entity(layer_id, Path2D::line(p1, p2), None);
            }
            EntityType::Circle(c) => {
                let r = (c.radius * scale).abs();
                if r > 1e-6 {
                    if let Ok(path) = Path2D::ellipse(c.center.x * scale, -c.center.y * scale, r, r)
                    {
                        doc.add_entity(layer_id, path, None);
                    }
                }
            }
            EntityType::Arc(arc) => {
                let r = (arc.radius * scale).abs();
                if r > 1e-6 {
                    let cx = arc.center.x * scale;
                    let cy = -arc.center.y * scale;
                    let a0 = arc.start_angle.to_radians();
                    let mut a1 = arc.end_angle.to_radians();
                    if a1 <= a0 {
                        a1 += std::f64::consts::TAU;
                    }
                    let span = a1 - a0;
                    let steps = ((span * r / 0.25).ceil() as usize).clamp(8, 180);
                    let pts: Vec<Point2> = (0..=steps)
                        .map(|i| {
                            let ang = a0 + span * (i as f64 / steps as f64);
                            Point2::new(cx + r * ang.cos(), cy - r * ang.sin())
                        })
                        .collect();
                    if let Ok(path) = Path2D::polyline(&pts, false) {
                        doc.add_entity(layer_id, path, None);
                    }
                }
            }
            EntityType::Ellipse(el) => {
                let cx = el.center.x * scale;
                let cy = -el.center.y * scale;
                let rx = (el.major_axis.x.hypot(el.major_axis.y) * scale).abs();
                let ry = (rx * el.minor_axis_ratio).abs();
                if rx > 1e-6 && ry > 1e-6 {
                    let rot = (-el.major_axis.y).atan2(el.major_axis.x);
                    let a0 = el.start_parameter;
                    let mut a1 = el.end_parameter;
                    if a1 <= a0 {
                        a1 += std::f64::consts::TAU;
                    }
                    let closed = (a1 - a0 - std::f64::consts::TAU).abs() < 1e-3;
                    let steps = 64usize;
                    let (sr, cr) = rot.sin_cos();
                    let pts: Vec<Point2> = (0..=if closed { steps - 1 } else { steps })
                        .map(|i| {
                            let t = a0 + (a1 - a0) * (i as f64 / steps as f64);
                            let lx = rx * t.cos();
                            let ly = -ry * t.sin();
                            Point2::new(cx + lx * cr - ly * sr, cy + lx * sr + ly * cr)
                        })
                        .collect();
                    if let Ok(path) = Path2D::polyline(&pts, closed) {
                        doc.add_entity(layer_id, path, None);
                    }
                }
            }
            EntityType::LwPolyline(lw) => {
                if lw.vertices.len() >= 2 {
                    let closed = lw.is_closed();
                    let mut pts = Vec::new();
                    let n = lw.vertices.len();
                    let count = if closed { n } else { n - 1 };
                    pts.push(Point2::new(
                        lw.vertices[0].x * scale,
                        -lw.vertices[0].y * scale,
                    ));
                    for i in 0..count {
                        let v0 = &lw.vertices[i];
                        let v1 = &lw.vertices[(i + 1) % n];
                        let p0 = Point2::new(v0.x * scale, -v0.y * scale);
                        let p1 = Point2::new(v1.x * scale, -v1.y * scale);
                        let seg_pts = bulge_arc_points(p0, p1, -v0.bulge);
                        pts.extend(seg_pts);
                    }
                    if closed && pts.len() >= 3 {
                        pts.pop();
                    }
                    if let Ok(path) = Path2D::polyline(&pts, closed) {
                        doc.add_entity(layer_id, path, None);
                    }
                }
            }
            EntityType::Polyline(pl) => {
                let pts: Vec<Point2> = pl
                    .vertices()
                    .map(|v| Point2::new(v.location.x * scale, -v.location.y * scale))
                    .collect();
                if let Ok(path) = Path2D::polyline(&pts, pl.is_closed()) {
                    doc.add_entity(layer_id, path, None);
                }
            }
            EntityType::Spline(sp) => {
                let raw_pts: Vec<Point2> = if !sp.fit_points.is_empty() {
                    sp.fit_points
                        .iter()
                        .map(|p| Point2::new(p.x * scale, -p.y * scale))
                        .collect()
                } else {
                    sp.control_points
                        .iter()
                        .map(|p| Point2::new(p.x * scale, -p.y * scale))
                        .collect()
                };
                if raw_pts.len() >= 2 {
                    let nodes = raw_pts.into_iter().map(BezierNode::corner).collect();
                    let path = Path2D {
                        subpaths: vec![SubPath {
                            nodes,
                            closed: sp.is_closed(),
                        }],
                    };
                    doc.add_entity(layer_id, path, None);
                }
            }
            EntityType::Text(_) | EntityType::MText(_) => {
                warnings.push("DXF TEXT/MTEXT entity skipped; explode text to polylines/curves in CAD before export.".to_string());
            }
            _ => {}
        }
    }

    let report = ImportReport {
        format: FileFormat::Dxf,
        entity_count: doc.entities.len(),
        raster_count: 0,
        layer_count: doc.layers.len(),
        merged_segments: 0,
        closed_shapes: 0,
        removed_duplicates: 0,
        warnings,
    };
    Ok(ImportResult { document: doc, report })
}
