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
    Eps,
    Ai,
    Png,
    Jpg,
    Bmp,
    Webp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RasterExportFormat {
    Png,
    Jpg,
    Bmp,
    Webp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DxfExportUnits {
    #[default]
    Millimeters,
    Centimeters,
    Inches,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct ExportOptions {
    pub only_output_layers: bool,
}

pub fn filter_document_for_export(
    doc: &Document,
    only_output_layers: bool,
    selected_ids: Option<&[u64]>,
) -> Document {
    let mut filtered = doc.clone();
    filtered.entities.retain(|ent| {
        if !ent.visible || ent.is_construction {
            return false;
        }
        if let Some(sel) = selected_ids {
            if !sel.contains(&ent.id) {
                return false;
            }
        }
        if only_output_layers {
            if let Some(layer) = doc.layers.iter().find(|l| l.id == ent.layer_id) {
                if !layer.params.is_output {
                    return false;
                }
            }
        }
        true
    });
    filtered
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

/// Exports visible non-construction geometry as Illustrator-compatible `.AI` (PDF 1.4 vector container).
pub fn export_ai(doc: &Document, opts: &ExportOptions) -> Result<Vec<u8>> {
    export_pdf(doc, opts)
}

fn blend_px(buf: &mut [u8], w: u32, h: u32, x: i32, y: i32, rgba: [u8; 4]) {
    if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 {
        return;
    }
    let idx = ((y as u32 * w + x as u32) as usize) * 4;
    buf[idx] = rgba[0];
    buf[idx + 1] = rgba[1];
    buf[idx + 2] = rgba[2];
    buf[idx + 3] = rgba[3];
}

struct RasterCanvas<'a> {
    buf: &'a mut [u8],
    w: u32,
    h: u32,
}

fn draw_line_rgba(
    canvas: &mut RasterCanvas<'_>,
    p0: (i32, i32),
    p1: (i32, i32),
    rgba: [u8; 4],
    radius: i32,
) {
    let mut x = p0.0;
    let mut y = p0.1;
    let dx = (p1.0 - p0.0).abs();
    let dy = -(p1.1 - p0.1).abs();
    let sx = if p0.0 < p1.0 { 1 } else { -1 };
    let sy = if p0.1 < p1.1 { 1 } else { -1 };
    let mut err = dx + dy;
    loop {
        for oy in -radius..=radius {
            for ox in -radius..=radius {
                blend_px(canvas.buf, canvas.w, canvas.h, x + ox, y + oy, rgba);
            }
        }
        if x == p1.0 && y == p1.1 {
            break;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x += sx;
        }
        if e2 <= dx {
            err += dx;
            y += sy;
        }
    }
}

fn rgba_to_rgb(rgba: &[u8]) -> Vec<u8> {
    rgba.as_chunks::<4>()
        .0
        .iter()
        .flat_map(|c| [c[0], c[1], c[2]])
        .collect()
}

/// Rasterizes the document at `dpi` into `PNG`, `JPEG`, `BMP` or `WEBP` bytes.
pub fn export_raster(
    doc: &Document,
    opts: &ExportOptions,
    format: RasterExportFormat,
    dpi: u32,
    transparent_bg: bool,
    only_bed_page: bool,
) -> Result<Vec<u8>> {
    use image::codecs::bmp::BmpEncoder;
    use image::codecs::jpeg::JpegEncoder;
    use image::codecs::png::PngEncoder;
    use image::codecs::webp::WebPEncoder;
    use image::{ExtendedColorType, ImageEncoder};

    let dpi_clamped = dpi.clamp(72, 600) as f64;
    let mut min_x = 0.0;
    let mut min_y = 0.0;
    let mut max_x = doc.bed_width_mm.max(10.0);
    let mut max_y = doc.bed_height_mm.max(10.0);

    if !only_bed_page {
        let mut bx0 = f64::INFINITY;
        let mut by0 = f64::INFINITY;
        let mut bx1 = f64::NEG_INFINITY;
        let mut by1 = f64::NEG_INFINITY;
        for ent in &doc.entities {
            if should_export_entity(doc, ent, opts).is_none() && doc.layers.iter().all(|l| l.id != ent.layer_id) {
                continue;
            }
            if !ent.visible || ent.is_construction {
                continue;
            }
            if opts.only_output_layers
                && doc
                    .layers
                    .iter()
                    .find(|l| l.id == ent.layer_id)
                    .is_some_and(|l| !l.params.is_output)
            {
                continue;
            }
            if let Some(bb) = ent.path.bbox(0.05) {
                bx0 = bx0.min(bb.min_x);
                by0 = by0.min(bb.min_y);
                bx1 = bx1.max(bb.max_x);
                by1 = by1.max(bb.max_y);
            }
        }
        if bx0.is_finite() {
            let pad = ((bx1 - bx0).max(by1 - by0) * 0.05).max(2.0);
            min_x = bx0 - pad;
            min_y = by0 - pad;
            max_x = bx1 + pad;
            max_y = by1 + pad;
        }
    }

    let span_x = (max_x - min_x).max(1.0);
    let span_y = (max_y - min_y).max(1.0);
    let raw_scale = dpi_clamped / 25.4;
    let max_dim = 3200.0;
    let scale = raw_scale.min(max_dim / span_x).min(max_dim / span_y).max(0.5);
    let px_w = (span_x * scale).round().clamp(16.0, 3200.0) as u32;
    let px_h = (span_y * scale).round().clamp(16.0, 3200.0) as u32;

    let bg: [u8; 4] = if transparent_bg && matches!(format, RasterExportFormat::Png | RasterExportFormat::Webp) {
        [0, 0, 0, 0]
    } else {
        [13, 14, 16, 255]
    };
    let mut rgba = vec![0u8; (px_w as usize) * (px_h as usize) * 4];
    for chunk in rgba.as_chunks_mut::<4>().0 {
        chunk.copy_from_slice(&bg);
    }

    let stroke_radius = if scale >= 4.0 { 1 } else { 0 };
    let mut canvas = RasterCanvas {
        buf: &mut rgba,
        w: px_w,
        h: px_h,
    };
    for ent in &doc.entities {
        if !ent.visible || ent.is_construction {
            continue;
        }
        let layer = doc.layers.iter().find(|l| l.id == ent.layer_id);
        if opts.only_output_layers && layer.is_some_and(|l| !l.params.is_output) {
            continue;
        }
        let pen = layer.map(|l| l.params.pen_index).unwrap_or(0);
        let (r, g, b) = swatch_for_pen(pen).rgb;
        let color = [r, g, b, 255];
        for (pts, closed) in ent.path.flatten(0.15) {
            if pts.len() < 2 {
                continue;
            }
            for i in 0..(pts.len() - 1) {
                let x0 = ((pts[i].x - min_x) * scale).round() as i32;
                let y0 = ((pts[i].y - min_y) * scale).round() as i32;
                let x1 = ((pts[i + 1].x - min_x) * scale).round() as i32;
                let y1 = ((pts[i + 1].y - min_y) * scale).round() as i32;
                draw_line_rgba(&mut canvas, (x0, y0), (x1, y1), color, stroke_radius);
            }
            if closed {
                let first = pts[0];
                let last = pts[pts.len() - 1];
                draw_line_rgba(
                    &mut canvas,
                    (
                        ((last.x - min_x) * scale).round() as i32,
                        ((last.y - min_y) * scale).round() as i32,
                    ),
                    (
                        ((first.x - min_x) * scale).round() as i32,
                        ((first.y - min_y) * scale).round() as i32,
                    ),
                    color,
                    stroke_radius,
                );
            }
        }
    }

    let mut out = Vec::new();
    match format {
        RasterExportFormat::Png => {
            PngEncoder::new(&mut out)
                .write_image(&rgba, px_w, px_h, ExtendedColorType::Rgba8)
                .map_err(|e| crate::error::ImportError::ParseError(format!("PNG encode error: {e}")))?;
        }
        RasterExportFormat::Webp => {
            WebPEncoder::new_lossless(&mut out)
                .write_image(&rgba, px_w, px_h, ExtendedColorType::Rgba8)
                .map_err(|e| crate::error::ImportError::ParseError(format!("WEBP encode error: {e}")))?;
        }
        RasterExportFormat::Bmp => {
            let rgb = rgba_to_rgb(&rgba);
            BmpEncoder::new(&mut out)
                .write_image(&rgb, px_w, px_h, ExtendedColorType::Rgb8)
                .map_err(|e| crate::error::ImportError::ParseError(format!("BMP encode error: {e}")))?;
        }
        RasterExportFormat::Jpg => {
            let rgb = rgba_to_rgb(&rgba);
            JpegEncoder::new_with_quality(&mut out, 92)
                .write_image(&rgb, px_w, px_h, ExtendedColorType::Rgb8)
                .map_err(|e| crate::error::ImportError::ParseError(format!("JPEG encode error: {e}")))?;
        }
    }
    Ok(out)
}
