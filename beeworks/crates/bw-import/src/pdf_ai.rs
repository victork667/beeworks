use crate::error::{ImportError, Result};
use crate::options::{FileFormat, ImportOptions, ImportReport, ImportResult};
use bw_cad::{nearest_palette_pen, BezierNode, Document, NodeType, Path2D, Point2, SubPath, Transform2D};
use lopdf::content::Content;
use lopdf::{Document as PdfDoc, Object};

/// PDF user space unit is 1/72 inch -> 25.4 / 72.0 mm.
const PDF_PT_TO_MM: f64 = 25.4 / 72.0;

fn obj_f64(obj: &Object) -> Option<f64> {
    match obj {
        Object::Integer(i) => Some(*i as f64),
        Object::Real(f) => Some(*f as f64),
        _ => None,
    }
}

#[derive(Clone, Copy)]
struct PdfState {
    ctm: Transform2D,
    stroke_rgb: (u8, u8, u8),
    fill_rgb: (u8, u8, u8),
}

impl Default for PdfState {
    fn default() -> Self {
        Self {
            ctm: Transform2D::identity(),
            stroke_rgb: (245, 184, 0),
            fill_rgb: (56, 189, 248),
        }
    }
}

fn cmyk_to_rgb(c: f64, m: f64, y: f64, k: f64) -> (u8, u8, u8) {
    let r = (255.0 * (1.0 - c) * (1.0 - k)).clamp(0.0, 255.0) as u8;
    let g = (255.0 * (1.0 - m) * (1.0 - k)).clamp(0.0, 255.0) as u8;
    let b = (255.0 * (1.0 - y) * (1.0 - k)).clamp(0.0, 255.0) as u8;
    (r, g, b)
}

fn page_height_pt(pdf: &PdfDoc, page_id: lopdf::ObjectId) -> f64 {
    if let Ok(dict) = pdf.get_dictionary(page_id) {
        if let Ok(Object::Array(arr)) = dict.get(b"MediaBox") {
            if arr.len() >= 4 {
                let y0 = obj_f64(&arr[1]).unwrap_or(0.0);
                let y1 = obj_f64(&arr[3]).unwrap_or(792.0);
                return (y1 - y0).abs().max(1.0);
            }
        }
    }
    792.0
}

pub fn import_pdf_or_ai_bytes(
    bytes: &[u8],
    format: FileFormat,
    name: &str,
    opts: &ImportOptions,
) -> Result<ImportResult> {
    if !bytes.starts_with(b"%PDF-") {
        if matches!(format, FileFormat::Ai) {
            return Err(ImportError::ExternalToolMissing {
                tool: "Ghostscript",
                formats: "legacy PostScript .AI / .EPS",
                install_hint: "winget install ArtifexSoftware.GhostScript (or re-save .AI with 'Create PDF Compatible File')",
            });
        }
        return Err(ImportError::ParseError(
            "invalid PDF/AI header (missing %PDF-)".to_string(),
        ));
    }

    let pdf = PdfDoc::load_mem(bytes)
        .map_err(|e| ImportError::ParseError(format!("PDF/AI load error: {e}")))?;

    let mut doc = Document::new(name, opts.bed_width_mm, opts.bed_height_mm);
    let mut warnings = Vec::new();
    let mut warned_text = false;

    for (_page_num, page_id) in pdf.get_pages() {
        let h_pt = page_height_pt(&pdf, page_id);
        let raw_content = match pdf.get_page_content(page_id) {
            Ok(c) => c,
            Err(_) => continue,
        };
        let content = Content::decode(&raw_content)
            .map_err(|e| ImportError::ParseError(format!("PDF stream decode error: {e}")))?;

        let mut stack: Vec<PdfState> = Vec::new();
        let mut state = PdfState::default();
        let mut subpaths: Vec<SubPath> = Vec::new();
        let mut cur_nodes: Vec<BezierNode> = Vec::new();

        let to_mm = |pt: Point2, st: &PdfState| -> Point2 {
            let p = st.ctm.apply(pt);
            Point2::new(p.x * PDF_PT_TO_MM, (h_pt - p.y) * PDF_PT_TO_MM)
        };

        let flush_open = |cur: &mut Vec<BezierNode>, subs: &mut Vec<SubPath>| {
            if cur.len() >= 2 {
                subs.push(SubPath {
                    nodes: std::mem::take(cur),
                    closed: false,
                });
            } else {
                cur.clear();
            }
        };

        let close_current = |cur: &mut Vec<BezierNode>, subs: &mut Vec<SubPath>| {
            if cur.len() >= 2 {
                if cur.len() >= 3 && cur.first().unwrap().pos.distance_to(cur.last().unwrap().pos) < 1e-4
                {
                    let last = cur.pop().unwrap();
                    if last.handle_in.is_some() {
                        cur[0].handle_in = last.handle_in;
                    }
                }
                subs.push(SubPath {
                    nodes: std::mem::take(cur),
                    closed: true,
                });
            } else {
                cur.clear();
            }
        };

        for op in &content.operations {
            let ops = &op.operands;
            match op.operator.as_str() {
                "q" => stack.push(state),
                "Q" => {
                    if let Some(prev) = stack.pop() {
                        state = prev;
                    }
                }
                "cm" if ops.len() >= 6 => {
                    if let (Some(a), Some(b), Some(c), Some(d), Some(e), Some(f)) = (
                        obj_f64(&ops[0]),
                        obj_f64(&ops[1]),
                        obj_f64(&ops[2]),
                        obj_f64(&ops[3]),
                        obj_f64(&ops[4]),
                        obj_f64(&ops[5]),
                    ) {
                        let m = Transform2D {
                            m: [a, b, c, d, e, f],
                        };
                        state.ctm = m.then(state.ctm);
                    }
                }
                "RG" if ops.len() >= 3 => {
                    if let (Some(r), Some(g), Some(b)) =
                        (obj_f64(&ops[0]), obj_f64(&ops[1]), obj_f64(&ops[2]))
                    {
                        state.stroke_rgb = (
                            (r * 255.0).clamp(0.0, 255.0) as u8,
                            (g * 255.0).clamp(0.0, 255.0) as u8,
                            (b * 255.0).clamp(0.0, 255.0) as u8,
                        );
                    }
                }
                "rg" if ops.len() >= 3 => {
                    if let (Some(r), Some(g), Some(b)) =
                        (obj_f64(&ops[0]), obj_f64(&ops[1]), obj_f64(&ops[2]))
                    {
                        state.fill_rgb = (
                            (r * 255.0).clamp(0.0, 255.0) as u8,
                            (g * 255.0).clamp(0.0, 255.0) as u8,
                            (b * 255.0).clamp(0.0, 255.0) as u8,
                        );
                    }
                }
                "K" if ops.len() >= 4 => {
                    if let (Some(c), Some(m), Some(y), Some(k)) = (
                        obj_f64(&ops[0]),
                        obj_f64(&ops[1]),
                        obj_f64(&ops[2]),
                        obj_f64(&ops[3]),
                    ) {
                        state.stroke_rgb = cmyk_to_rgb(c, m, y, k);
                    }
                }
                "k" if ops.len() >= 4 => {
                    if let (Some(c), Some(m), Some(y), Some(k)) = (
                        obj_f64(&ops[0]),
                        obj_f64(&ops[1]),
                        obj_f64(&ops[2]),
                        obj_f64(&ops[3]),
                    ) {
                        state.fill_rgb = cmyk_to_rgb(c, m, y, k);
                    }
                }
                "m" if ops.len() >= 2 => {
                    flush_open(&mut cur_nodes, &mut subpaths);
                    if let (Some(x), Some(y)) = (obj_f64(&ops[0]), obj_f64(&ops[1])) {
                        cur_nodes.push(BezierNode::corner(to_mm(Point2::new(x, y), &state)));
                    }
                }
                "l" if ops.len() >= 2 => {
                    if let (Some(x), Some(y)) = (obj_f64(&ops[0]), obj_f64(&ops[1])) {
                        cur_nodes.push(BezierNode::corner(to_mm(Point2::new(x, y), &state)));
                    }
                }
                "c" if ops.len() >= 6 => {
                    if let (Some(x1), Some(y1), Some(x2), Some(y2), Some(x3), Some(y3)) = (
                        obj_f64(&ops[0]),
                        obj_f64(&ops[1]),
                        obj_f64(&ops[2]),
                        obj_f64(&ops[3]),
                        obj_f64(&ops[4]),
                        obj_f64(&ops[5]),
                    ) {
                        let c1 = to_mm(Point2::new(x1, y1), &state);
                        let c2 = to_mm(Point2::new(x2, y2), &state);
                        let end = to_mm(Point2::new(x3, y3), &state);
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
                }
                "v" if ops.len() >= 4 => {
                    if let (Some(x2), Some(y2), Some(x3), Some(y3)) = (
                        obj_f64(&ops[0]),
                        obj_f64(&ops[1]),
                        obj_f64(&ops[2]),
                        obj_f64(&ops[3]),
                    ) {
                        let c2 = to_mm(Point2::new(x2, y2), &state);
                        let end = to_mm(Point2::new(x3, y3), &state);
                        cur_nodes.push(BezierNode {
                            pos: end,
                            handle_in: Some(c2),
                            handle_out: None,
                            node_type: NodeType::Cusp,
                        });
                    }
                }
                "y" if ops.len() >= 4 => {
                    if let (Some(x1), Some(y1), Some(x3), Some(y3)) = (
                        obj_f64(&ops[0]),
                        obj_f64(&ops[1]),
                        obj_f64(&ops[2]),
                        obj_f64(&ops[3]),
                    ) {
                        let c1 = to_mm(Point2::new(x1, y1), &state);
                        let end = to_mm(Point2::new(x3, y3), &state);
                        if let Some(last) = cur_nodes.last_mut() {
                            last.handle_out = Some(c1);
                        }
                        cur_nodes.push(BezierNode {
                            pos: end,
                            handle_in: Some(end),
                            handle_out: None,
                            node_type: NodeType::Cusp,
                        });
                    }
                }
                "h" => close_current(&mut cur_nodes, &mut subpaths),
                "re" if ops.len() >= 4 => {
                    flush_open(&mut cur_nodes, &mut subpaths);
                    if let (Some(x), Some(y), Some(w), Some(h)) = (
                        obj_f64(&ops[0]),
                        obj_f64(&ops[1]),
                        obj_f64(&ops[2]),
                        obj_f64(&ops[3]),
                    ) {
                        let pts = vec![
                            BezierNode::corner(to_mm(Point2::new(x, y), &state)),
                            BezierNode::corner(to_mm(Point2::new(x + w, y), &state)),
                            BezierNode::corner(to_mm(Point2::new(x + w, y + h), &state)),
                            BezierNode::corner(to_mm(Point2::new(x, y + h), &state)),
                        ];
                        subpaths.push(SubPath {
                            nodes: pts,
                            closed: true,
                        });
                    }
                }
                "s" | "b" | "b*" => {
                    close_current(&mut cur_nodes, &mut subpaths);
                    if !subpaths.is_empty() {
                        let pen = if opts.map_colors_to_layers {
                            nearest_palette_pen(state.stroke_rgb)
                        } else {
                            0
                        };
                        let lid = doc.ensure_layer_for_pen(pen);
                        doc.add_entity(
                            lid,
                            Path2D {
                                subpaths: std::mem::take(&mut subpaths),
                            },
                            None,
                        );
                    }
                }
                "S" | "f" | "F" | "f*" | "B" | "B*" => {
                    flush_open(&mut cur_nodes, &mut subpaths);
                    if !subpaths.is_empty() {
                        let rgb = if op.operator == "S" {
                            state.stroke_rgb
                        } else {
                            state.fill_rgb
                        };
                        let pen = if opts.map_colors_to_layers {
                            nearest_palette_pen(rgb)
                        } else {
                            0
                        };
                        let lid = doc.ensure_layer_for_pen(pen);
                        doc.add_entity(
                            lid,
                            Path2D {
                                subpaths: std::mem::take(&mut subpaths),
                            },
                            None,
                        );
                    }
                }
                "n" => {
                    cur_nodes.clear();
                    subpaths.clear();
                }
                "BT" if !warned_text => {
                    warned_text = true;
                    warnings.push(
                        "PDF/AI contains live text objects (BT); convert text to outlines/curves in Illustrator or CorelDRAW for cutting."
                            .to_string(),
                    );
                }
                _ => {}
            }
        }
    }

    let report = ImportReport {
        format,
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
