use crate::error::{ImportError, Result};
use crate::options::{FileFormat, ImportOptions, ImportReport, ImportResult};
use bw_cad::{Document, Path2D, Point2};

fn flush_polyline(doc: &mut Document, pen: u8, pts: &mut Vec<Point2>) {
    if pts.len() >= 2 {
        let closed = pts.len() >= 3 && pts.first().unwrap().distance_to(*pts.last().unwrap()) < 1e-4;
        if closed {
            pts.pop();
        }
        if let Ok(path) = Path2D::polyline(pts, closed) {
            doc.ensure_layer_for_pen(pen);
            doc.add_entity(pen as u32, path, None);
        }
    }
    pts.clear();
}

/// Parses HPGL/PLT plotter streams (`IN`, `SP`, `PU`, `PD`, `PA`, `PR`, `CI`).
pub fn import_plt_bytes(bytes: &[u8], name: &str, opts: &ImportOptions) -> Result<ImportResult> {
    let text = std::str::from_utf8(bytes)
        .map_err(|e| ImportError::ParseError(format!("PLT is not valid ASCII/UTF-8: {e}")))?;

    let scale = 1.0 / opts.plt_units_per_mm.max(1e-6);
    let mut doc = Document::new(name, opts.bed_width_mm, opts.bed_height_mm);
    let mut current_pen: u8 = 0;
    let mut current_pos = Point2::new(0.0, 0.0);
    let mut pen_down = false;
    let mut relative = false;
    let mut active_pts: Vec<Point2> = Vec::new();
    let mut warnings = Vec::new();

    for raw_stmt in text.split(';') {
        let stmt = raw_stmt.trim();
        if stmt.len() < 2 {
            continue;
        }
        let op = stmt[..2].to_ascii_uppercase();
        let arg_str = stmt[2..].trim();
        let nums: Vec<f64> = arg_str
            .split(|c: char| c == ',' || c.is_whitespace())
            .filter(|s| !s.is_empty())
            .filter_map(|s| s.parse::<f64>().ok())
            .collect();

        match op.as_str() {
            "IN" => {
                flush_polyline(&mut doc, current_pen, &mut active_pts);
                pen_down = false;
                relative = false;
                current_pos = Point2::new(0.0, 0.0);
            }
            "SP" => {
                flush_polyline(&mut doc, current_pen, &mut active_pts);
                if let Some(&pen_num) = nums.first() {
                    let p = (pen_num.max(1.0) as u8).saturating_sub(1);
                    current_pen = if opts.map_colors_to_layers { p % 16 } else { 0 };
                    doc.ensure_layer_for_pen(current_pen);
                }
            }
            "PA" => {
                relative = false;
                for pair in nums.as_chunks::<2>().0 {
                    let pt = Point2::new(pair[0] * scale, pair[1] * scale);
                    if pen_down {
                        if active_pts.is_empty() {
                            active_pts.push(current_pos);
                        }
                        active_pts.push(pt);
                    }
                    current_pos = pt;
                }
            }
            "PR" => {
                relative = true;
                for pair in nums.as_chunks::<2>().0 {
                    let pt = Point2::new(
                        current_pos.x + pair[0] * scale,
                        current_pos.y + pair[1] * scale,
                    );
                    if pen_down {
                        if active_pts.is_empty() {
                            active_pts.push(current_pos);
                        }
                        active_pts.push(pt);
                    }
                    current_pos = pt;
                }
            }
            "PU" => {
                flush_polyline(&mut doc, current_pen, &mut active_pts);
                pen_down = false;
                for pair in nums.as_chunks::<2>().0 {
                    current_pos = if relative {
                        Point2::new(
                            current_pos.x + pair[0] * scale,
                            current_pos.y + pair[1] * scale,
                        )
                    } else {
                        Point2::new(pair[0] * scale, pair[1] * scale)
                    };
                }
            }
            "PD" => {
                pen_down = true;
                if active_pts.is_empty() {
                    active_pts.push(current_pos);
                }
                for pair in nums.as_chunks::<2>().0 {
                    let pt = if relative {
                        Point2::new(
                            current_pos.x + pair[0] * scale,
                            current_pos.y + pair[1] * scale,
                        )
                    } else {
                        Point2::new(pair[0] * scale, pair[1] * scale)
                    };
                    active_pts.push(pt);
                    current_pos = pt;
                }
            }
            "CI" => {
                flush_polyline(&mut doc, current_pen, &mut active_pts);
                if let Some(&r_units) = nums.first() {
                    let r_mm = (r_units * scale).abs();
                    if r_mm > 1e-4 {
                        if let Ok(circle) = Path2D::ellipse(current_pos.x, current_pos.y, r_mm, r_mm)
                        {
                            doc.ensure_layer_for_pen(current_pen);
                            doc.add_entity(current_pen as u32, circle, None);
                        }
                    }
                }
            }
            _ => {}
        }
    }
    flush_polyline(&mut doc, current_pen, &mut active_pts);

    if doc.entities.is_empty() {
        warnings.push("PLT file produced no vector entities.".to_string());
    }

    let report = ImportReport {
        format: FileFormat::Plt,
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
