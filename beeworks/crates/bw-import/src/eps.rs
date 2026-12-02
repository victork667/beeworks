use crate::error::{ImportError, Result};
use crate::options::{FileFormat, ImportOptions, ImportReport, ImportResult};
use bw_cad::{swatch_for_pen, BezierNode, Document, NodeType, Path2D, Point2, SubPath, BEEWORKS_DEFAULT_PALETTE};
use serde::{Deserialize, Serialize};
use std::fmt::Write as _;

const MM_TO_PT: f64 = 72.0 / 25.4;
const PT_TO_MM: f64 = 25.4 / 72.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EpsPsLevel {
    #[default]
    Level2,
    Level3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EpsColorSpace {
    #[default]
    Rgb,
    Cmyk,
    Grayscale,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EpsBoundsMode {
    #[default]
    Objects,
    Page,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct EpsExportOptions {
    pub ps_level: EpsPsLevel,
    pub color_space: EpsColorSpace,
    pub text_as_curves: bool,
    pub bounds_mode: EpsBoundsMode,
    pub stroke_width_pt: f64,
}

impl Default for EpsExportOptions {
    fn default() -> Self {
        Self {
            ps_level: EpsPsLevel::Level2,
            color_space: EpsColorSpace::Rgb,
            text_as_curves: true,
            bounds_mode: EpsBoundsMode::Objects,
            stroke_width_pt: 0.5,
        }
    }
}

/// Exports the given `Document` to PostScript Level 2/3 `.EPS` with exact cubic Bézier curves.
pub fn export_eps(doc: &Document, eps: &EpsExportOptions) -> String {
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;

    if eps.bounds_mode == EpsBoundsMode::Objects {
        for ent in &doc.entities {
            if !ent.visible || ent.is_construction {
                continue;
            }
            if let Some(bb) = ent.path.bbox(0.05) {
                min_x = min_x.min(bb.min_x);
                min_y = min_y.min(bb.min_y);
                max_x = max_x.max(bb.max_x);
                max_y = max_y.max(bb.max_y);
            }
        }
    }
    if !min_x.is_finite() {
        min_x = 0.0;
        min_y = 0.0;
        max_x = doc.bed_width_mm.max(10.0);
        max_y = doc.bed_height_mm.max(10.0);
    }

    let width_pt = ((max_x - min_x).max(1.0)) * MM_TO_PT;
    let height_pt = ((max_y - min_y).max(1.0)) * MM_TO_PT;
    let ref_top_mm = if eps.bounds_mode == EpsBoundsMode::Page {
        doc.bed_height_mm
    } else {
        max_y
    };
    let origin_x_mm = if eps.bounds_mode == EpsBoundsMode::Page {
        0.0
    } else {
        min_x
    };

    let map_x = |x: f64| -> f64 { (x - origin_x_mm) * MM_TO_PT };
    let map_y = |y: f64| -> f64 { (ref_top_mm - y) * MM_TO_PT };

    let level_tag = match eps.ps_level {
        EpsPsLevel::Level2 => "2",
        EpsPsLevel::Level3 => "3",
    };

    let mut out = String::with_capacity(4096);
    out.push_str("%!PS-Adobe-3.0 EPSF-3.0\n");
    out.push_str("%%Creator: BeeWorks CAD/CAM Export\n");
    let _ = writeln!(out, "%%Title: {}", doc.name);
    let _ = writeln!(out, "%%LanguageLevel: {level_tag}");
    let _ = writeln!(
        out,
        "%%BoundingBox: 0 0 {} {}",
        width_pt.ceil() as i64,
        height_pt.ceil() as i64
    );
    let _ = writeln!(
        out,
        "%%HiResBoundingBox: 0.0000 0.0000 {:.4} {:.4}",
        width_pt, height_pt
    );
    out.push_str("%%EndComments\n");
    out.push_str("gsave\n");
    let _ = writeln!(out, "{:.3} setlinewidth", eps.stroke_width_pt.max(0.05));
    out.push_str("1 setlinejoin 1 setlinecap\n");

    for ent in &doc.entities {
        if !ent.visible || ent.is_construction {
            continue;
        }
        let pen = doc
            .layers
            .iter()
            .find(|l| l.id == ent.layer_id)
            .map(|l| l.params.pen_index)
            .unwrap_or(0);
        let (r, g, b) = swatch_for_pen(pen).rgb;
        match eps.color_space {
            EpsColorSpace::Rgb => {
                let _ = writeln!(
                    out,
                    "{:.4} {:.4} {:.4} setrgbcolor",
                    r as f64 / 255.0,
                    g as f64 / 255.0,
                    b as f64 / 255.0
                );
            }
            EpsColorSpace::Grayscale => {
                let gray = (0.299 * r as f64 + 0.587 * g as f64 + 0.114 * b as f64) / 255.0;
                let _ = writeln!(out, "{gray:.4} setgray");
            }
            EpsColorSpace::Cmyk => {
                let rf = r as f64 / 255.0;
                let gf = g as f64 / 255.0;
                let bf = b as f64 / 255.0;
                let k = 1.0 - rf.max(gf).max(bf);
                let (c, m, y) = if (1.0 - k) > 1e-6 {
                    ((1.0 - rf - k) / (1.0 - k), (1.0 - gf - k) / (1.0 - k), (1.0 - bf - k) / (1.0 - k))
                } else {
                    (0.0, 0.0, 0.0)
                };
                let _ = writeln!(out, "{c:.4} {m:.4} {y:.4} {k:.4} setcmykcolor");
            }
        }

        for sp in &ent.path.subpaths {
            let n = sp.nodes.len();
            if n < 2 {
                continue;
            }
            out.push_str("newpath\n");
            let _ = writeln!(
                out,
                "{:.4} {:.4} moveto",
                map_x(sp.nodes[0].pos.x),
                map_y(sp.nodes[0].pos.y)
            );
            let segs = if sp.closed { n } else { n - 1 };
            for i in 0..segs {
                let a = &sp.nodes[i];
                let b_node = &sp.nodes[(i + 1) % n];
                if a.handle_out.is_some() || b_node.handle_in.is_some() {
                    let c1 = a.handle_out.unwrap_or(a.pos);
                    let c2 = b_node.handle_in.unwrap_or(b_node.pos);
                    let _ = writeln!(
                        out,
                        "{:.4} {:.4} {:.4} {:.4} {:.4} {:.4} curveto",
                        map_x(c1.x),
                        map_y(c1.y),
                        map_x(c2.x),
                        map_y(c2.y),
                        map_x(b_node.pos.x),
                        map_y(b_node.pos.y)
                    );
                } else if !(sp.closed && i + 1 == segs) {
                    let _ = writeln!(
                        out,
                        "{:.4} {:.4} lineto",
                        map_x(b_node.pos.x),
                        map_y(b_node.pos.y)
                    );
                }
            }
            if sp.closed {
                out.push_str("closepath\n");
            }
            out.push_str("stroke\n");
        }
    }

    out.push_str("grestore\n%%EOF\n");
    out
}

#[derive(Clone, Copy)]
struct PsState {
    matrix: [f64; 6],
    rgb: (u8, u8, u8),
}

impl Default for PsState {
    fn default() -> Self {
        Self {
            matrix: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
            rgb: (245, 184, 0),
        }
    }
}

fn mul_mat(a: [f64; 6], b: [f64; 6]) -> [f64; 6] {
    [
        a[0] * b[0] + a[2] * b[1],
        a[1] * b[0] + a[3] * b[1],
        a[0] * b[2] + a[2] * b[3],
        a[1] * b[2] + a[3] * b[3],
        a[0] * b[4] + a[2] * b[5] + a[4],
        a[1] * b[4] + a[3] * b[5] + a[5],
    ]
}

fn apply_mat(m: [f64; 6], x: f64, y: f64) -> Point2 {
    Point2::new(m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5])
}

fn nearest_pen_for_rgb(rgb: (u8, u8, u8)) -> u8 {
    let mut best_pen = 0u8;
    let mut best_d = u32::MAX;
    for sw in BEEWORKS_DEFAULT_PALETTE {
        let dr = rgb.0 as i32 - sw.rgb.0 as i32;
        let dg = rgb.1 as i32 - sw.rgb.1 as i32;
        let db = rgb.2 as i32 - sw.rgb.2 as i32;
        let d = (dr * dr + dg * dg + db * db) as u32;
        if d < best_d {
            best_d = d;
            best_pen = sw.pen_index;
        }
    }
    best_pen
}

/// Pure-Rust parser for vector PostScript `.EPS` paths (`moveto`/`m`, `lineto`/`l`, `curveto`/`c`, `closepath`/`h`).
/// Returns `ExternalToolMissing` if no vector paths are present so complex EPS cleanly asks for Ghostscript.
pub fn import_eps_bytes(bytes: &[u8], name: &str, opts: &ImportOptions) -> Result<ImportResult> {
    let text = String::from_utf8_lossy(bytes);
    let mut bbox_pt: Option<[f64; 4]> = None;

    for line in text.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed
            .strip_prefix("%%HiResBoundingBox:")
            .or_else(|| trimmed.strip_prefix("%%BoundingBox:"))
        {
            let vals: Vec<f64> = rest
                .split_whitespace()
                .filter_map(|s| s.parse::<f64>().ok())
                .collect();
            if vals.len() == 4 {
                bbox_pt = Some([vals[0], vals[1], vals[2], vals[3]]);
                if trimmed.starts_with("%%HiResBoundingBox:") {
                    break;
                }
            }
        }
    }

    let mut stack: Vec<f64> = Vec::new();
    let mut gs = PsState::default();
    let mut gs_stack: Vec<PsState> = Vec::new();
    let mut current_subpath: Option<SubPath> = None;
    let mut current_pt = Point2::new(0.0, 0.0);
    let mut collected: Vec<(u8, SubPath)> = Vec::new();

    let flush_subpath = |sp_opt: &mut Option<SubPath>, pen: u8, out: &mut Vec<(u8, SubPath)>| {
        if let Some(mut sp) = sp_opt.take() {
            if sp.closed && sp.nodes.len() > 2 {
                let first = sp.nodes[0].pos;
                let last = sp.nodes.last().unwrap().pos;
                if (first.x - last.x).hypot(first.y - last.y) < 1e-4 {
                    let tail_in = sp.nodes.pop().and_then(|n| n.handle_in);
                    if sp.nodes[0].handle_in.is_none() {
                        sp.nodes[0].handle_in = tail_in;
                    }
                }
            }
            if sp.nodes.len() >= 2 {
                out.push((pen, sp));
            }
        }
    };

    for raw_line in text.lines() {
        let line_no_comment = raw_line.split('%').next().unwrap_or("").trim();
        if line_no_comment.is_empty() {
            continue;
        }
        for tok in line_no_comment.split_whitespace() {
            if let Ok(v) = tok.parse::<f64>() {
                stack.push(v);
                continue;
            }
            match tok {
                "gsave" | "q" => gs_stack.push(gs),
                "grestore" | "Q" => {
                    if let Some(prev) = gs_stack.pop() {
                        gs = prev;
                    }
                }
                "translate" if stack.len() >= 2 => {
                    let ty = stack.pop().unwrap();
                    let tx = stack.pop().unwrap();
                    gs.matrix = mul_mat(gs.matrix, [1.0, 0.0, 0.0, 1.0, tx, ty]);
                }
                "scale" if stack.len() >= 2 => {
                    let sy = stack.pop().unwrap();
                    let sx = stack.pop().unwrap();
                    gs.matrix = mul_mat(gs.matrix, [sx, 0.0, 0.0, sy, 0.0, 0.0]);
                }
                "cm" | "concat" if stack.len() >= 6 => {
                    let f = stack.pop().unwrap();
                    let e = stack.pop().unwrap();
                    let d = stack.pop().unwrap();
                    let c = stack.pop().unwrap();
                    let b = stack.pop().unwrap();
                    let a = stack.pop().unwrap();
                    gs.matrix = mul_mat(gs.matrix, [a, b, c, d, e, f]);
                }
                "setrgbcolor" | "rg" | "RG" if stack.len() >= 3 => {
                    let b = (stack.pop().unwrap().clamp(0.0, 1.0) * 255.0).round() as u8;
                    let g = (stack.pop().unwrap().clamp(0.0, 1.0) * 255.0).round() as u8;
                    let r = (stack.pop().unwrap().clamp(0.0, 1.0) * 255.0).round() as u8;
                    gs.rgb = (r, g, b);
                }
                "setgray" | "g" | "G" if !stack.is_empty() => {
                    let gr = (stack.pop().unwrap().clamp(0.0, 1.0) * 255.0).round() as u8;
                    gs.rgb = (gr, gr, gr);
                }
                "setcmykcolor" | "k" | "K" if stack.len() >= 4 => {
                    let k = stack.pop().unwrap().clamp(0.0, 1.0);
                    let y = stack.pop().unwrap().clamp(0.0, 1.0);
                    let m = stack.pop().unwrap().clamp(0.0, 1.0);
                    let c = stack.pop().unwrap().clamp(0.0, 1.0);
                    let r = ((1.0 - c) * (1.0 - k) * 255.0).round() as u8;
                    let g = ((1.0 - m) * (1.0 - k) * 255.0).round() as u8;
                    let b = ((1.0 - y) * (1.0 - k) * 255.0).round() as u8;
                    gs.rgb = (r, g, b);
                }
                "newpath" | "n" => {
                    current_subpath = None;
                }
                "moveto" | "m" if stack.len() >= 2 => {
                    let y = stack.pop().unwrap();
                    let x = stack.pop().unwrap();
                    flush_subpath(
                        &mut current_subpath,
                        nearest_pen_for_rgb(gs.rgb),
                        &mut collected,
                    );
                    let p = apply_mat(gs.matrix, x, y);
                    current_pt = p;
                    current_subpath = Some(SubPath {
                        nodes: vec![BezierNode {
                            pos: p,
                            handle_in: None,
                            handle_out: None,
                            node_type: NodeType::Cusp,
                        }],
                        closed: false,
                    });
                }
                "lineto" | "l" if stack.len() >= 2 => {
                    let y = stack.pop().unwrap();
                    let x = stack.pop().unwrap();
                    let p = apply_mat(gs.matrix, x, y);
                    current_pt = p;
                    if let Some(ref mut sp) = current_subpath {
                        sp.nodes.push(BezierNode {
                            pos: p,
                            handle_in: None,
                            handle_out: None,
                            node_type: NodeType::Cusp,
                        });
                    }
                }
                "curveto" | "c" if stack.len() >= 6 => {
                    let y3 = stack.pop().unwrap();
                    let x3 = stack.pop().unwrap();
                    let y2 = stack.pop().unwrap();
                    let x2 = stack.pop().unwrap();
                    let y1 = stack.pop().unwrap();
                    let x1 = stack.pop().unwrap();
                    let p1 = apply_mat(gs.matrix, x1, y1);
                    let p2 = apply_mat(gs.matrix, x2, y2);
                    let p3 = apply_mat(gs.matrix, x3, y3);
                    current_pt = p3;
                    if let Some(ref mut sp) = current_subpath {
                        if let Some(prev) = sp.nodes.last_mut() {
                            prev.handle_out = Some(p1);
                        }
                        sp.nodes.push(BezierNode {
                            pos: p3,
                            handle_in: Some(p2),
                            handle_out: None,
                            node_type: NodeType::Cusp,
                        });
                    }
                }
                "v" if stack.len() >= 4 => {
                    let y3 = stack.pop().unwrap();
                    let x3 = stack.pop().unwrap();
                    let y2 = stack.pop().unwrap();
                    let x2 = stack.pop().unwrap();
                    let p2 = apply_mat(gs.matrix, x2, y2);
                    let p3 = apply_mat(gs.matrix, x3, y3);
                    let p1 = current_pt;
                    current_pt = p3;
                    if let Some(ref mut sp) = current_subpath {
                        if let Some(prev) = sp.nodes.last_mut() {
                            prev.handle_out = Some(p1);
                        }
                        sp.nodes.push(BezierNode {
                            pos: p3,
                            handle_in: Some(p2),
                            handle_out: None,
                            node_type: NodeType::Cusp,
                        });
                    }
                }
                "closepath" | "h" => {
                    if let Some(ref mut sp) = current_subpath {
                        sp.closed = true;
                    }
                }
                "stroke" | "S" | "s" | "fill" | "f" | "F" | "B" | "b" => {
                    if tok == "s" || tok == "b" {
                        if let Some(ref mut sp) = current_subpath {
                            sp.closed = true;
                        }
                    }
                    flush_subpath(
                        &mut current_subpath,
                        nearest_pen_for_rgb(gs.rgb),
                        &mut collected,
                    );
                }
                _ => {
                    stack.clear();
                }
            }
        }
    }
    flush_subpath(
        &mut current_subpath,
        nearest_pen_for_rgb(gs.rgb),
        &mut collected,
    );

    if collected.is_empty() {
        return Err(ImportError::ExternalToolMissing {
            tool: "Ghostscript",
            formats: ".EPS / .PS",
            install_hint: "winget install ArtifexSoftware.GhostScript",
        });
    }

    let top_y_pt = bbox_pt.map(|b| b[3]).unwrap_or_else(|| {
        collected
            .iter()
            .flat_map(|(_, sp)| sp.nodes.iter().map(|n| n.pos.y))
            .fold(f64::NEG_INFINITY, f64::max)
    });
    let left_x_pt = bbox_pt.map(|b| b[0]).unwrap_or(0.0);

    let convert_pt = |p: Point2| -> Point2 {
        Point2::new((p.x - left_x_pt) * PT_TO_MM, (top_y_pt - p.y) * PT_TO_MM)
    };

    let mut doc = Document::new(name, opts.bed_width_mm, opts.bed_height_mm);
    let mut warnings = Vec::new();
    for (pen, mut sp) in collected {
        for n in &mut sp.nodes {
            n.pos = convert_pt(n.pos);
            n.handle_in = n.handle_in.map(convert_pt);
            n.handle_out = n.handle_out.map(convert_pt);
        }
        let target_pen = if opts.map_colors_to_layers { pen } else { 0 };
        let layer_id = doc.ensure_layer_for_pen(target_pen);
        doc.add_entity(layer_id, Path2D { subpaths: vec![sp] }, None);
    }
    if bbox_pt.is_none() {
        warnings.push("EPS sem %%BoundingBox: dimensões calculadas pela geometria.".to_string());
    }

    let entity_count = doc.entities.len();
    let layer_count = doc.layers.len();
    Ok(ImportResult {
        document: doc,
        report: ImportReport {
            format: FileFormat::Eps,
            entity_count,
            raster_count: 0,
            layer_count,
            merged_segments: 0,
            closed_shapes: 0,
            removed_duplicates: 0,
            warnings,
        },
    })
}
