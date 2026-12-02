use crate::error::{ImportError, Result};
use crate::options::{FileFormat, ImportOptions, ImportReport, ImportResult};
use bw_cad::{nearest_palette_pen, BezierNode, Document, NodeType, Path2D, Point2, SubPath};
use usvg::tiny_skia_path::PathSegment;

/// SVG standard user unit is 96 DPI -> 25.4 / 96.0 mm per SVG user unit.
const SVG_PX_TO_MM: f64 = 25.4 / 96.0;

fn extract_node_pen(path: &usvg::Path, map_colors: bool) -> u32 {
    if !map_colors {
        return 0;
    }
    if let Some(stroke) = path.stroke() {
        if let usvg::Paint::Color(c) = stroke.paint() {
            return nearest_palette_pen((c.red, c.green, c.blue)) as u32;
        }
    }
    if let Some(fill) = path.fill() {
        if let usvg::Paint::Color(c) = fill.paint() {
            return nearest_palette_pen((c.red, c.green, c.blue)) as u32;
        }
    }
    0
}

fn collect_usvg_group(
    group: &usvg::Group,
    doc: &mut Document,
    opts: &ImportOptions,
    warnings: &mut Vec<String>,
) {
    for node in group.children() {
        match node {
            usvg::Node::Group(sub) => collect_usvg_group(sub, doc, opts, warnings),
            usvg::Node::Path(path) => {
                if !path.is_visible() {
                    continue;
                }
                let pen_id = extract_node_pen(path, opts.map_colors_to_layers);
                doc.ensure_layer_for_pen(pen_id as u8);

                let ts = path.abs_transform();
                let xf = |x: f32, y: f32| -> Point2 {
                    let mut pt = usvg::tiny_skia_path::Point::from_xy(x, y);
                    ts.map_point(&mut pt);
                    Point2::new(pt.x as f64 * SVG_PX_TO_MM, pt.y as f64 * SVG_PX_TO_MM)
                };

                let mut subpaths: Vec<SubPath> = Vec::new();
                let mut cur_nodes: Vec<BezierNode> = Vec::new();

                for seg in path.data().segments() {
                    match seg {
                        PathSegment::MoveTo(p) => {
                            if cur_nodes.len() >= 2 {
                                subpaths.push(SubPath {
                                    nodes: std::mem::take(&mut cur_nodes),
                                    closed: false,
                                });
                            } else {
                                cur_nodes.clear();
                            }
                            cur_nodes.push(BezierNode::corner(xf(p.x, p.y)));
                        }
                        PathSegment::LineTo(p) => {
                            cur_nodes.push(BezierNode::corner(xf(p.x, p.y)));
                        }
                        PathSegment::QuadTo(p1, p2) => {
                            let q1 = xf(p1.x, p1.y);
                            let q2 = xf(p2.x, p2.y);
                            if let Some(last) = cur_nodes.last_mut() {
                                let p0 = last.pos;
                                // Exact degree elevation from quadratic (p0, q1, q2) to cubic
                                let c1 = Point2::new(
                                    p0.x + (2.0 / 3.0) * (q1.x - p0.x),
                                    p0.y + (2.0 / 3.0) * (q1.y - p0.y),
                                );
                                let c2 = Point2::new(
                                    q2.x + (2.0 / 3.0) * (q1.x - q2.x),
                                    q2.y + (2.0 / 3.0) * (q1.y - q2.y),
                                );
                                last.handle_out = Some(c1);
                                cur_nodes.push(BezierNode {
                                    pos: q2,
                                    handle_in: Some(c2),
                                    handle_out: None,
                                    node_type: NodeType::Cusp,
                                });
                            }
                        }
                        PathSegment::CubicTo(p1, p2, p3) => {
                            let c1 = xf(p1.x, p1.y);
                            let c2 = xf(p2.x, p2.y);
                            let end = xf(p3.x, p3.y);
                            if let Some(last) = cur_nodes.last_mut() {
                                last.handle_out = Some(c1);
                            }
                            cur_nodes.push(BezierNode {
                                pos: end,
                                handle_in: Some(c2),
                                handle_out: None,
                                node_type: NodeType::Cusp,
                            });
                        }
                        PathSegment::Close => {
                            if cur_nodes.len() >= 2 {
                                if cur_nodes.len() >= 3
                                    && cur_nodes.first().unwrap().pos.distance_to(cur_nodes.last().unwrap().pos)
                                        < 1e-4
                                {
                                    let last = cur_nodes.pop().unwrap();
                                    if last.handle_in.is_some() {
                                        cur_nodes[0].handle_in = last.handle_in;
                                    }
                                }
                                subpaths.push(SubPath {
                                    nodes: std::mem::take(&mut cur_nodes),
                                    closed: true,
                                });
                            } else {
                                cur_nodes.clear();
                            }
                        }
                    }
                }

                if cur_nodes.len() >= 2 {
                    subpaths.push(SubPath {
                        nodes: cur_nodes,
                        closed: false,
                    });
                }

                if !subpaths.is_empty() {
                    let name = if path.id().is_empty() {
                        None
                    } else {
                        Some(path.id().to_string())
                    };
                    doc.add_entity(pen_id, Path2D { subpaths }, name);
                }
            }
            usvg::Node::Text(_) => {
                warnings.push("SVG <text> without outline paths was skipped; convert text to curves before exporting if needed.".to_string());
            }
            usvg::Node::Image(_) => {
                warnings.push("Embedded raster <image> inside SVG was skipped.".to_string());
            }
        }
    }
}

pub fn import_svg_bytes(bytes: &[u8], name: &str, opts: &ImportOptions) -> Result<ImportResult> {
    let usvg_opts = usvg::Options::default();
    let tree = usvg::Tree::from_data(bytes, &usvg_opts)
        .map_err(|e| ImportError::ParseError(format!("SVG parse error: {e}")))?;

    let mut doc = Document::new(name, opts.bed_width_mm, opts.bed_height_mm);
    let mut warnings = Vec::new();
    collect_usvg_group(tree.root(), &mut doc, opts, &mut warnings);

    let report = ImportReport {
        format: FileFormat::Svg,
        entity_count: doc.entities.len(),
        raster_count: doc.rasters.len(),
        layer_count: doc.layers.len(),
        merged_segments: 0,
        closed_shapes: 0,
        removed_duplicates: 0,
        warnings,
    };
    Ok(ImportResult { document: doc, report })
}
