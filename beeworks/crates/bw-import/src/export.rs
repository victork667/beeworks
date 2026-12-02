use crate::error::Result;
use bw_cad::{swatch_for_pen, Document, Entity, Layer};
use lopdf::content::{Content, Operation};
use lopdf::{dictionary, Object, Stream};
use serde::{Deserialize, Serialize};
use std::fmt::Write as _;

const MM_TO_PDF_PT: f64 = 72.0 / 25.4;
const HPGL_UNITS_PER_MM: f64 = 40.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExportFormat {
    Svg,
    Dxf,
    Plt,
    Pdf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct ExportOptions {
    pub only_output_layers: bool,
}

fn should_export_entity<'a>(
    doc: &'a Document,
    ent: &Entity,
    opts: &ExportOptions,
) -> Option<&'a Layer> {
    if !ent.visible || ent.is_construction {
        return None;
    }
    let layer = doc.layers.iter().find(|l| l.id == ent.layer_id);
    if opts.only_output_layers {
        if let Some(l) = layer {
            if !l.params.is_output {
                return None;
            }
        }
    }
    layer
}

fn pen_to_aci(pen_index: u8) -> i32 {
    match pen_index % 16 {
        0 => 2,  // Ouro -> Yellow
        1 => 5,  // Azul -> Blue
        2 => 4,  // Teal -> Cyan
        3 => 6,  // Violeta -> Magenta
        4 => 3,  // Esmeralda -> Green
        5 => 30, // Ambar -> Orange
        7 => 7,  // Branco
        _ => 2,
    }
}

/// Exports visible non-construction geometry to clean SVG with native cubic Bézier commands (`C`).
pub fn export_svg(doc: &Document, opts: &ExportOptions) -> String {
    let mut svg = String::new();
    let _ = writeln!(
        svg,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{:.3}mm" height="{:.3}mm" viewBox="0 0 {:.3} {:.3}">"#,
        doc.bed_width_mm, doc.bed_height_mm, doc.bed_width_mm, doc.bed_height_mm
    );

    for ent in &doc.entities {
        if !ent.visible || ent.is_construction {
            continue;
        }
        let layer = doc.layers.iter().find(|l| l.id == ent.layer_id);
        if opts.only_output_layers && layer.is_some_and(|l| !l.params.is_output) {
            continue;
        }
        let stroke = layer
            .map(|l| l.color_hex.as_str())
            .unwrap_or("#F5B800");

        for sp in &ent.path.subpaths {
            let n = sp.nodes.len();
            if n < 2 {
                continue;
            }
            let mut d = format!("M {:.4} {:.4}", sp.nodes[0].pos.x, sp.nodes[0].pos.y);
            let segs = if sp.closed { n } else { n - 1 };
            for i in 0..segs {
                let a = &sp.nodes[i];
                let b = &sp.nodes[(i + 1) % n];
                if a.handle_out.is_some() || b.handle_in.is_some() {
                    let c1 = a.handle_out.unwrap_or(a.pos);
                    let c2 = b.handle_in.unwrap_or(b.pos);
                    let _ = write!(
                        d,
                        " C {:.4} {:.4}, {:.4} {:.4}, {:.4} {:.4}",
                        c1.x, c1.y, c2.x, c2.y, b.pos.x, b.pos.y
                    );
                } else if !(sp.closed && i + 1 == segs) {
                    let _ = write!(d, " L {:.4} {:.4}", b.pos.x, b.pos.y);
                }
            }
            if sp.closed {
                d.push_str(" Z");
            }
            let _ = writeln!(
                svg,
                r#"  <path d="{d}" fill="none" stroke="{stroke}" stroke-width="0.2" />"#
            );
        }
    }

    svg.push_str("</svg>\n");
    svg
}

/// Exports visible non-construction geometry to AC1009 DXF (`$INSUNITS = 4` mm, POLYLINE/VERTEX).
pub fn export_dxf(doc: &Document, opts: &ExportOptions) -> String {
    let mut out = String::new();
    // HEADER section
    out.push_str("0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1009\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n");

    // TABLES section (LAYERS)
    out.push_str("0\nSECTION\n2\nTABLES\n0\nTABLE\n2\nLAYER\n70\n");
    let _ = writeln!(out, "{}", doc.layers.len().max(1));
    for l in &doc.layers {
        let lname = format!("C{:02}", l.params.pen_index);
        let aci = pen_to_aci(l.params.pen_index);
        let _ = write!(
            out,
            "0\nLAYER\n2\n{lname}\n70\n0\n62\n{aci}\n6\nCONTINUOUS\n"
        );
    }
    out.push_str("0\nENDTAB\n0\nENDSEC\n");

    // ENTITIES section
    out.push_str("0\nSECTION\n2\nENTITIES\n");
    for ent in &doc.entities {
        if !ent.visible || ent.is_construction {
            continue;
        }
        let layer = should_export_entity(doc, ent, opts);
        if opts.only_output_layers && doc.layers.iter().any(|l| l.id == ent.layer_id && !l.params.is_output) {
            continue;
        }
        let pen = layer.map(|l| l.params.pen_index).unwrap_or(0);
        let lname = format!("C{:02}", pen);
        let aci = pen_to_aci(pen);

        for (pts, closed) in ent.path.flatten(0.01) {
            if pts.len() < 2 {
                continue;
            }
            let flag = if closed { 1 } else { 0 };
            let _ = write!(
                out,
                "0\nPOLYLINE\n8\n{lname}\n62\n{aci}\n66\n1\n70\n{flag}\n"
            );
            for p in pts {
                let y_dxf = doc.bed_height_mm - p.y;
                let _ = write!(
                    out,
                    "0\nVERTEX\n8\n{lname}\n10\n{:.4}\n20\n{:.4}\n30\n0.0\n",
                    p.x, y_dxf
                );
            }
            out.push_str("0\nSEQEND\n");
        }
    }
    out.push_str("0\nENDSEC\n0\nEOF\n");
    out
}

/// Exports visible non-construction geometry to HPGL / PLT (`40 units/mm`).
pub fn export_plt(doc: &Document, opts: &ExportOptions) -> String {
    let mut out = String::from("IN;\n");
    let mut active_pen: Option<u8> = None;

    for ent in &doc.entities {
        if !ent.visible || ent.is_construction {
            continue;
        }
        let layer = doc.layers.iter().find(|l| l.id == ent.layer_id);
        if opts.only_output_layers && layer.is_some_and(|l| !l.params.is_output) {
            continue;
        }
        let pen = layer.map(|l| l.params.pen_index).unwrap_or(0) + 1;
        if active_pen != Some(pen) {
            let _ = writeln!(out, "SP{pen};");
            active_pen = Some(pen);
        }

        for (pts, closed) in ent.path.flatten(0.02) {
            if pts.len() < 2 {
                continue;
            }
            let x0 = (pts[0].x * HPGL_UNITS_PER_MM).round() as i64;
            let y0 = ((doc.bed_height_mm - pts[0].y) * HPGL_UNITS_PER_MM).round() as i64;
            let _ = writeln!(out, "PU{x0},{y0};");
            for p in &pts[1..] {
                let x = (p.x * HPGL_UNITS_PER_MM).round() as i64;
                let y = ((doc.bed_height_mm - p.y) * HPGL_UNITS_PER_MM).round() as i64;
                let _ = writeln!(out, "PD{x},{y};");
            }
            if closed {
                let _ = writeln!(out, "PD{x0},{y0};");
            }
        }
    }

    out.push_str("PU;\nSP0;\n");
    out
}

/// Exports visible non-construction geometry to a PDF 1.4 vector file with exact cubic Bézier paths.
pub fn export_pdf(doc: &Document, opts: &ExportOptions) -> Result<Vec<u8>> {
    let mut pdf = lopdf::Document::with_version("1.4");
    let pages_id = pdf.new_object_id();
    let w_pt = (doc.bed_width_mm * MM_TO_PDF_PT) as f32;
    let h_pt = (doc.bed_height_mm * MM_TO_PDF_PT) as f32;

    let mut ops: Vec<Operation> = Vec::new();
    ops.push(Operation::new("w", vec![Object::Real(0.5)]));

    for ent in &doc.entities {
        if !ent.visible || ent.is_construction {
            continue;
        }
        let layer = doc.layers.iter().find(|l| l.id == ent.layer_id);
        if opts.only_output_layers && layer.is_some_and(|l| !l.params.is_output) {
            continue;
        }
        let pen = layer.map(|l| l.params.pen_index).unwrap_or(0);
        let sw = swatch_for_pen(pen);
        let (r, g, b) = sw.rgb;
        ops.push(Operation::new(
            "RG",
            vec![
                Object::Real(r as f32 / 255.0),
                Object::Real(g as f32 / 255.0),
                Object::Real(b as f32 / 255.0),
            ],
        ));

        for sp in &ent.path.subpaths {
            let n = sp.nodes.len();
            if n < 2 {
                continue;
            }
            let map_x = |x: f64| -> Object { Object::Real((x * MM_TO_PDF_PT) as f32) };
            let map_y = |y: f64| -> Object {
                Object::Real(((doc.bed_height_mm - y) * MM_TO_PDF_PT) as f32)
            };
            ops.push(Operation::new(
                "m",
                vec![map_x(sp.nodes[0].pos.x), map_y(sp.nodes[0].pos.y)],
            ));
            let segs = if sp.closed { n } else { n - 1 };
            for i in 0..segs {
                let a = &sp.nodes[i];
                let b = &sp.nodes[(i + 1) % n];
                if a.handle_out.is_some() || b.handle_in.is_some() {
                    let c1 = a.handle_out.unwrap_or(a.pos);
                    let c2 = b.handle_in.unwrap_or(b.pos);
                    ops.push(Operation::new(
                        "c",
                        vec![
                            map_x(c1.x),
                            map_y(c1.y),
                            map_x(c2.x),
                            map_y(c2.y),
                            map_x(b.pos.x),
                            map_y(b.pos.y),
                        ],
                    ));
                } else if !(sp.closed && i + 1 == segs) {
                    ops.push(Operation::new("l", vec![map_x(b.pos.x), map_y(b.pos.y)]));
                }
            }
            if sp.closed {
                ops.push(Operation::new("h", vec![]));
            }
            ops.push(Operation::new("S", vec![]));
        }
    }

    let content = Content { operations: ops };
    let content_bytes = content.encode().map_err(|e| {
        crate::error::ImportError::ParseError(format!("PDF encode error: {e}"))
    })?;
    let content_id = pdf.add_object(Stream::new(dictionary! {}, content_bytes));
    let page_id = pdf.add_object(dictionary! {
        "Type" => "Page",
        "Parent" => pages_id,
        "MediaBox" => vec![0.into(), 0.into(), Object::Real(w_pt), Object::Real(h_pt)],
        "Contents" => content_id,
    });
    pdf.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Kids" => vec![page_id.into()],
            "Count" => 1,
        }),
    );
    let catalog_id = pdf.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => pages_id,
    });
    pdf.trailer.set("Root", catalog_id);

    let mut out = Vec::new();
    pdf.save_to(&mut out)?;
    Ok(out)
}
