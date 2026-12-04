use crate::error::{ImportError, Result};
use crate::options::{FileFormat, ImportOptions, ImportReport, ImportResult};
use bw_cad::{
    nearest_palette_pen, BezierNode, Document, NodeType, Path2D, Point2, RasterEntity,
    RasterPipeline, SubPath,
};
use bw_protocol::WorkMode;

const MAX_ENTITY_COUNT: usize = 200_000;
const MAX_POINT_COUNT: usize = 0x00A0_0000;
const MAX_LAYER_COUNT: usize = 512;
const DEFAULT_PWJ_RASTER_DPI: f64 = 96.0;

#[derive(Debug, Clone, Copy)]
struct Cursor<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Cursor<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    fn remaining(&self) -> usize {
        self.data.len().saturating_sub(self.pos)
    }

    fn read_bytes(&mut self, len: usize) -> Option<&'a [u8]> {
        let end = self.pos.checked_add(len)?;
        if end > self.data.len() {
            return None;
        }
        let slice = &self.data[self.pos..end];
        self.pos = end;
        Some(slice)
    }

    fn read_u8(&mut self) -> Option<u8> {
        self.read_bytes(1).map(|b| b[0])
    }

    fn read_i32_le(&mut self) -> Option<i32> {
        let b = self.read_bytes(4)?;
        Some(i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn read_u32_le(&mut self) -> Option<u32> {
        let b = self.read_bytes(4)?;
        Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn read_f32_le(&mut self) -> Option<f32> {
        let b = self.read_bytes(4)?;
        Some(f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn skip(&mut self, len: usize) -> bool {
        let Some(end) = self.pos.checked_add(len) else {
            return false;
        };
        if end > self.data.len() {
            return false;
        }
        self.pos = end;
        true
    }
}

#[derive(Debug, Clone)]
struct RawPwjEntity {
    entity_type: u8,
    points: Vec<(f32, f32)>,
    point_types: Vec<u8>,
    layer_index: u32,
    color_ref: u32,
    reverse_path: bool,
    image_box_mm: Option<(f64, f64, f64, f64)>,
    image_bytes: Option<Vec<u8>>,
    image_parse_warning: Option<String>,
}

#[derive(Debug, Clone, Copy)]
struct RawPwjLayer {
    work_mode: Option<WorkMode>,
    color_ref: u32,
    is_output: bool,
}

#[derive(Debug, Clone)]
struct ParsedPwjFile {
    version: i32,
    entities: Vec<RawPwjEntity>,
    layers: Vec<RawPwjLayer>,
}

fn color_ref_to_rgb(color_ref: u32) -> (u8, u8, u8) {
    let r = (color_ref & 0xFF) as u8;
    let g = ((color_ref >> 8) & 0xFF) as u8;
    let b = ((color_ref >> 16) & 0xFF) as u8;
    (r, g, b)
}

fn map_pwj_work_mode(raw: u32) -> Option<WorkMode> {
    match raw {
        0 => Some(WorkMode::Cut),
        1 => Some(WorkMode::Engrave),
        2 => Some(WorkMode::Hole),
        3 => Some(WorkMode::CenterHole),
        4 => Some(WorkMode::EngraveThenCut),
        _ => None,
    }
}

fn layer_record_stride(version: i32) -> usize {
    if version <= 8 {
        288
    } else if version == 9 {
        240
    } else if version <= 11 {
        248
    } else {
        256
    }
}

fn header_magic_plausible(magic: &[u8]) -> bool {
    if magic.is_empty() {
        return false;
    }
    // Check C-string style magic header (printable ASCII followed by NUL terminator(s))
    let Some(nul_pos) = magic.iter().position(|&b| b == 0) else {
        return magic.iter().all(|b| b.is_ascii_graphic() || *b == b' ');
    };
    nul_pos > 0
        && magic[..nul_pos]
            .iter()
            .all(|b| b.is_ascii_graphic() || *b == b' ')
        && magic[nul_pos..].iter().all(|&b| b == 0)
}

fn read_f64_le_from(slice: &[u8], offset: usize) -> Option<f64> {
    let end = offset.checked_add(8)?;
    let b = slice.get(offset..end)?;
    Some(f64::from_le_bytes([
        b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
    ]))
}

fn read_u32_le_from(slice: &[u8], offset: usize) -> Option<u32> {
    let end = offset.checked_add(4)?;
    let b = slice.get(offset..end)?;
    Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn parse_entity(cur: &mut Cursor<'_>, version: i32) -> std::result::Result<RawPwjEntity, String> {
    let entity_type = cur
        .read_u8()
        .ok_or_else(|| "unexpected EOF reading entity type".to_string())?;

    let has_base = version >= 2 || entity_type != 8;
    let mut points = Vec::new();
    let mut point_types = Vec::new();
    let mut layer_index = 0u32;
    let mut color_ref = 0u32;
    let mut reverse_path = false;

    if has_base {
        let point_count_raw = cur
            .read_i32_le()
            .ok_or_else(|| "unexpected EOF reading point_count".to_string())?;
        if point_count_raw < 0 || (point_count_raw as usize) > MAX_POINT_COUNT {
            return Err(format!("invalid point_count: {point_count_raw}"));
        }
        let point_count = point_count_raw as usize;
        let min_bytes = point_count
            .checked_mul(9)
            .ok_or_else(|| "point buffer overflow".to_string())?;
        if min_bytes > cur.remaining() {
            return Err(format!(
                "truncated point payload: need {min_bytes} B, have {} B",
                cur.remaining()
            ));
        }

        if point_count > 0 {
            points.reserve(point_count);
            for _ in 0..point_count {
                let x = cur
                    .read_f32_le()
                    .ok_or_else(|| "unexpected EOF reading point X".to_string())?;
                let y = cur
                    .read_f32_le()
                    .ok_or_else(|| "unexpected EOF reading point Y".to_string())?;
                if !x.is_finite() || !y.is_finite() {
                    return Err("non-finite coordinate in PWJ PathData".to_string());
                }
                points.push((x, y));
            }
            let raw_types = cur
                .read_bytes(point_count)
                .ok_or_else(|| "unexpected EOF reading GDI+ PathPointType".to_string())?;
            for &t in raw_types {
                match t & 0x07 {
                    0 | 1 | 3 => {}
                    other => {
                        return Err(format!("invalid GDI+ PathPointType nibble: {other}"));
                    }
                }
            }
            point_types.extend_from_slice(raw_types);
        }

        let _field_94 = cur
            .read_i32_le()
            .ok_or_else(|| "unexpected EOF reading entity field_94".to_string())?;
        let _field_98 = cur
            .read_i32_le()
            .ok_or_else(|| "unexpected EOF reading entity field_98".to_string())?;
        layer_index = cur
            .read_u32_le()
            .ok_or_else(|| "unexpected EOF reading entity layer_index".to_string())?;
        color_ref = cur
            .read_u32_le()
            .ok_or_else(|| "unexpected EOF reading entity COLORREF".to_string())?;

        if version < 5 {
            let rev = cur
                .read_u32_le()
                .ok_or_else(|| "unexpected EOF reading entity reverse_flag".to_string())?;
            reverse_path = rev != 0;
        }

        if !cur.skip(16) {
            return Err("unexpected EOF reading entity tail_16".to_string());
        }
        if version >= 11 {
            if !cur.skip(96) {
                return Err("unexpected EOF reading v11+ entity metadata (96B)".to_string());
            }
        } else if version >= 3 && !cur.skip(24) {
            return Err("unexpected EOF reading v3..v10 entity metadata (24B)".to_string());
        }
        if version >= 4 && cur.read_u32_le().is_none() {
            return Err("unexpected EOF reading entity_tag".to_string());
        }
    }

    let mut image_box_mm = None;
    let mut image_bytes = None;
    let mut image_parse_warning = None;

    match entity_type {
        6 => {
            // CPHShapeImage: 72-byte metadata block + img_len + pal_count * 4 + 4-byte trailer
            let meta = cur
                .read_bytes(72)
                .ok_or_else(|| "unexpected EOF reading CPHShapeImage metadata".to_string())?;
            let x_mm = read_f64_le_from(meta, 4).unwrap_or(0.0);
            let y_mm = read_f64_le_from(meta, 12).unwrap_or(0.0);
            let w_mm = read_f64_le_from(meta, 20).unwrap_or(0.0);
            let h_mm = read_f64_le_from(meta, 28).unwrap_or(0.0);
            if x_mm.is_finite()
                && y_mm.is_finite()
                && w_mm.is_finite()
                && h_mm.is_finite()
                && w_mm > 0.0
                && h_mm > 0.0
            {
                image_box_mm = Some((x_mm, y_mm, w_mm, h_mm));
            }

            let img_len = read_u32_le_from(meta, 36).unwrap_or(0) as usize;
            let pal_count = read_u32_le_from(meta, 56).unwrap_or(0) as usize;
            let pal_bytes = pal_count
                .checked_mul(4)
                .ok_or_else(|| "image palette length overflow".to_string())?;
            let total_extra = img_len
                .checked_add(pal_bytes)
                .and_then(|v| v.checked_add(4))
                .ok_or_else(|| "image payload size overflow".to_string())?;
            if total_extra > cur.remaining() {
                return Err(format!(
                    "truncated CPHShapeImage payload: need {total_extra} B, have {} B",
                    cur.remaining()
                ));
            }
            if img_len > 0 {
                let raw_img = cur
                    .read_bytes(img_len)
                    .ok_or_else(|| "unexpected EOF reading CPHShapeImage pixels".to_string())?;
                image_bytes = Some(raw_img.to_vec());
            } else {
                image_parse_warning = Some("PWJ image entity has empty payload.".to_string());
            }
            if !cur.skip(pal_bytes + 4) {
                return Err("unexpected EOF reading CPHShapeImage trailer".to_string());
            }
        }
        10 => {
            // CPHShapeVisual: 8 trailing bytes
            if !cur.skip(8) {
                return Err("unexpected EOF reading CPHShapeVisual trailer".to_string());
            }
        }
        _ => {}
    }

    Ok(RawPwjEntity {
        entity_type,
        points,
        point_types,
        layer_index,
        color_ref,
        reverse_path,
        image_box_mm,
        image_bytes,
        image_parse_warning,
    })
}

fn try_parse_layout(
    bytes: &[u8],
    header_len: usize,
    require_exact_eof: bool,
) -> std::result::Result<(ParsedPwjFile, usize), String> {
    if bytes.len() < header_len + 8 {
        return Err("file too short for PWJ/PWJX header".to_string());
    }
    let magic = &bytes[..header_len];
    if !header_magic_plausible(magic) {
        return Err("invalid PWJ/PWJX magic prefix".to_string());
    }

    let mut cur = Cursor::new(bytes);
    if !cur.skip(header_len) {
        return Err("invalid header length".to_string());
    }

    let version = cur
        .read_i32_le()
        .ok_or_else(|| "unexpected EOF reading version".to_string())?;
    let valid_version = if header_len == 5 {
        (1..=11).contains(&version)
    } else {
        (12..=32).contains(&version)
    };
    if !valid_version {
        return Err(format!(
            "version {version} incompatible with {header_len}-byte header"
        ));
    }

    let entity_count_raw = cur
        .read_i32_le()
        .ok_or_else(|| "unexpected EOF reading entity_count".to_string())?;
    if entity_count_raw < 0 || (entity_count_raw as usize) > MAX_ENTITY_COUNT {
        return Err(format!("invalid entity_count: {entity_count_raw}"));
    }
    let entity_count = entity_count_raw as usize;

    let mut entities = Vec::with_capacity(entity_count.min(4096));
    for idx in 0..entity_count {
        let ent = parse_entity(&mut cur, version)
            .map_err(|e| format!("entity #{idx} parse error: {e}"))?;
        entities.push(ent);
    }

    let mut layers = Vec::new();
    if cur.remaining() >= 4 {
        let layer_count_raw = cur
            .read_i32_le()
            .ok_or_else(|| "unexpected EOF reading layer_count".to_string())?;
        if layer_count_raw < 0 || (layer_count_raw as usize) > MAX_LAYER_COUNT {
            return Err(format!("invalid layer_count: {layer_count_raw}"));
        }
        let layer_count = layer_count_raw as usize;
        let stride = layer_record_stride(version);
        let needed = layer_count
            .checked_mul(stride)
            .ok_or_else(|| "layer table overflow".to_string())?;
        if needed > cur.remaining() {
            return Err(format!(
                "truncated layer table: need {needed} B, have {} B",
                cur.remaining()
            ));
        }

        layers.reserve(layer_count);
        for _ in 0..layer_count {
            let rec = cur
                .read_bytes(stride)
                .ok_or_else(|| "unexpected EOF reading layer record".to_string())?;
            let mode_raw = read_u32_le_from(rec, 4).unwrap_or(0);
            let color_ref = read_u32_le_from(rec, 8).unwrap_or(0);
            let is_output_raw = read_u32_le_from(rec, 12).unwrap_or(1);
            layers.push(RawPwjLayer {
                work_mode: map_pwj_work_mode(mode_raw),
                color_ref,
                is_output: is_output_raw != 0,
            });
        }
    } else if cur.remaining() != 0 {
        return Err(format!(
            "unexpected {} trailing bytes after entities",
            cur.remaining()
        ));
    }

    let trailing = cur.remaining();
    if require_exact_eof && trailing != 0 {
        return Err(format!(
            "layout left {trailing} unconsumed trailing bytes"
        ));
    }

    Ok((
        ParsedPwjFile {
            version,
            entities,
            layers,
        },
        trailing,
    ))
}

fn close_cur_subpath(cur_nodes: &mut Vec<BezierNode>, subpaths: &mut Vec<SubPath>) {
    if cur_nodes.len() >= 2 {
        if cur_nodes.len() >= 3 {
            if let (Some(first), Some(last)) = (cur_nodes.first(), cur_nodes.last()) {
                if first.pos.distance_to(last.pos) < 1e-4 {
                    if let Some(popped) = cur_nodes.pop() {
                        if popped.handle_in.is_some() {
                            cur_nodes[0].handle_in = popped.handle_in;
                        }
                    }
                }
            }
        }
        subpaths.push(SubPath {
            nodes: std::mem::take(cur_nodes),
            closed: true,
        });
    } else {
        cur_nodes.clear();
    }
}

fn flush_open_subpath(cur_nodes: &mut Vec<BezierNode>, subpaths: &mut Vec<SubPath>) {
    if cur_nodes.len() >= 2 {
        subpaths.push(SubPath {
            nodes: std::mem::take(cur_nodes),
            closed: false,
        });
    } else {
        cur_nodes.clear();
    }
}

fn gdi_path_to_path2d(points: &[(f32, f32)], types: &[u8], reverse: bool) -> Option<Path2D> {
    if points.len() != types.len() || points.len() < 2 {
        return None;
    }

    let mut subpaths: Vec<SubPath> = Vec::new();
    let mut cur_nodes: Vec<BezierNode> = Vec::new();
    let mut i = 0usize;

    while i < points.len() {
        let pt = Point2::new(points[i].0 as f64, points[i].1 as f64);
        let t = types[i];
        let kind = t & 0x07;
        let close = (t & 0x80) != 0;

        match kind {
            0 => {
                // PathPointTypeStart
                flush_open_subpath(&mut cur_nodes, &mut subpaths);
                cur_nodes.push(BezierNode::corner(pt));
                if close {
                    close_cur_subpath(&mut cur_nodes, &mut subpaths);
                }
                i += 1;
            }
            1 => {
                // PathPointTypeLine
                cur_nodes.push(BezierNode::corner(pt));
                if close {
                    close_cur_subpath(&mut cur_nodes, &mut subpaths);
                }
                i += 1;
            }
            3 => {
                // PathPointTypeBezier (consumes 3 consecutive points: ctrl1, ctrl2, end)
                if i + 2 < points.len() && !cur_nodes.is_empty() {
                    let c1 = pt;
                    let c2 = Point2::new(points[i + 1].0 as f64, points[i + 1].1 as f64);
                    let end = Point2::new(points[i + 2].0 as f64, points[i + 2].1 as f64);
                    let end_close = (types[i + 2] & 0x80) != 0 || close;
                    if let Some(last) = cur_nodes.last_mut() {
                        last.handle_out = Some(c1);
                    }
                    cur_nodes.push(BezierNode {
                        pos: end,
                        handle_in: Some(c2),
                        handle_out: None,
                        node_type: NodeType::Cusp,
                    });
                    if end_close {
                        close_cur_subpath(&mut cur_nodes, &mut subpaths);
                    }
                    i += 3;
                } else {
                    cur_nodes.push(BezierNode::corner(pt));
                    if close {
                        close_cur_subpath(&mut cur_nodes, &mut subpaths);
                    }
                    i += 1;
                }
            }
            _ => {
                i += 1;
            }
        }
    }

    flush_open_subpath(&mut cur_nodes, &mut subpaths);
    if subpaths.is_empty() {
        return None;
    }

    let mut path = Path2D { subpaths };
    if reverse {
        path.reverse();
    }
    Some(path)
}

fn entity_bbox_from_points(points: &[(f32, f32)]) -> Option<(f64, f64, f64, f64)> {
    if points.is_empty() {
        return None;
    }
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for &(x, y) in points {
        let xf = x as f64;
        let yf = y as f64;
        min_x = min_x.min(xf);
        min_y = min_y.min(yf);
        max_x = max_x.max(xf);
        max_y = max_y.max(yf);
    }
    let w = max_x - min_x;
    let h = max_y - min_y;
    if w > 0.0 && h > 0.0 {
        Some((min_x, min_y, w, h))
    } else {
        None
    }
}

fn resolve_pen_for_entity(
    ent: &RawPwjEntity,
    layers: &[RawPwjLayer],
    map_colors: bool,
) -> (u8, Option<RawPwjLayer>) {
    let layer_info = layers.get(ent.layer_index as usize).copied();
    if !map_colors {
        return (0, layer_info);
    }
    let raw_color = if ent.color_ref != 0 {
        ent.color_ref
    } else if let Some(l) = layer_info {
        l.color_ref
    } else {
        0
    };
    let pen = nearest_palette_pen(color_ref_to_rgb(raw_color));
    (pen, layer_info)
}

/// Imports a binary LaserSoft `.pwj` (v1..v11) or `.pwjx` (v12+) project file.
pub fn import_pwj_bytes(bytes: &[u8], name: &str, opts: &ImportOptions) -> Result<ImportResult> {
    let parsed = try_parse_layout(bytes, 5, true)
        .or_else(|_| try_parse_layout(bytes, 6, true))
        .or_else(|_| try_parse_layout(bytes, 5, false))
        .or_else(|_| try_parse_layout(bytes, 6, false))
        .map_err(|e| ImportError::ParseError(format!("invalid or unsupported PWJ/PWJX binary layout: {e}")))?
        .0;

    let mut doc = Document::new(name, opts.bed_width_mm, opts.bed_height_mm);
    let mut warnings = Vec::new();
    let mut configured_layers = std::collections::HashSet::new();

    if parsed.version < 2 {
        warnings.push(format!(
            "PWJ v{} legacy format detected; imported compatible geometry.",
            parsed.version
        ));
    }

    for (idx, ent) in parsed.entities.iter().enumerate() {
        let (pen_u8, layer_info) =
            resolve_pen_for_entity(ent, &parsed.layers, opts.map_colors_to_layers);
        let layer_id = doc.ensure_layer_for_pen(pen_u8);

        if let Some(info) = layer_info {
            if configured_layers.insert(layer_id) {
                if let Some(layer) = doc.layers.iter_mut().find(|l| l.id == layer_id) {
                    if let Some(mode) = info.work_mode {
                        layer.params.work_mode = mode;
                    }
                    layer.params.is_output = info.is_output;
                }
            }
        }

        if ent.entity_type == 6 {
            if let Some(warn) = &ent.image_parse_warning {
                warnings.push(warn.clone());
            }
            if let Some(raw_img) = &ent.image_bytes {
                match image::load_from_memory(raw_img) {
                    Ok(img) => {
                        let luma = img.to_luma8();
                        let (pw, ph) = luma.dimensions();
                        if pw > 0 && ph > 0 {
                            let (x_mm, y_mm, w_mm, h_mm) = entity_bbox_from_points(&ent.points)
                                .or(ent.image_box_mm)
                                .unwrap_or((
                                    0.0,
                                    0.0,
                                    (pw as f64 / DEFAULT_PWJ_RASTER_DPI) * 25.4,
                                    (ph as f64 / DEFAULT_PWJ_RASTER_DPI) * 25.4,
                                ));
                            doc.add_raster(RasterEntity {
                                id: 0,
                                layer_id,
                                pos_mm: Point2::new(x_mm, y_mm),
                                width_mm: w_mm,
                                height_mm: h_mm,
                                pixel_width: pw,
                                pixel_height: ph,
                                dpi_x: (pw as f64 * 25.4 / w_mm.max(1e-3)),
                                dpi_y: (ph as f64 * 25.4 / h_mm.max(1e-3)),
                                grayscale: luma.into_raw(),
                                pipeline: RasterPipeline::default(),
                            });
                        }
                    }
                    Err(err) => {
                        warnings.push(format!(
                            "PWJ raster entity #{} uses an unrecognized raw bitmap container ({}); skipped.",
                            idx + 1,
                            err
                        ));
                    }
                }
            }
            continue;
        }

        if let Some(path2d) = gdi_path_to_path2d(&ent.points, &ent.point_types, ent.reverse_path) {
            let label = match ent.entity_type {
                7 => Some(format!("pwj_text_{}", idx + 1)),
                10 => Some(format!("pwj_visual_{}", idx + 1)),
                _ => None,
            };
            doc.add_entity(layer_id, path2d, label);
        }
    }

    let report = ImportReport {
        format: FileFormat::Pwj,
        entity_count: doc.entities.len(),
        raster_count: doc.rasters.len(),
        layer_count: doc.layers.len(),
        merged_segments: 0,
        closed_shapes: 0,
        removed_duplicates: 0,
        warnings,
    };

    Ok(ImportResult {
        document: doc,
        report,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::import_bytes;
    use bw_cad::BEEWORKS_DEFAULT_PALETTE;
    use std::path::Path;

    struct PwjFixtureBuilder {
        version: i32,
        entities: Vec<Vec<u8>>,
        layers: Vec<Vec<u8>>,
    }

    impl PwjFixtureBuilder {
        fn new(version: i32) -> Self {
            Self {
                version,
                entities: Vec::new(),
                layers: Vec::new(),
            }
        }

        fn push_entity(
            &mut self,
            entity_type: u8,
            pts: &[(f32, f32, u8)],
            layer_idx: u32,
            color_ref: u32,
            reverse_v4: bool,
            extra: &[u8],
        ) {
            let mut buf = Vec::new();
            buf.push(entity_type);
            buf.extend_from_slice(&(pts.len() as i32).to_le_bytes());
            for &(x, y, _) in pts {
                buf.extend_from_slice(&x.to_le_bytes());
                buf.extend_from_slice(&y.to_le_bytes());
            }
            for &(_, _, t) in pts {
                buf.push(t);
            }
            buf.extend_from_slice(&0i32.to_le_bytes()); // field_94
            buf.extend_from_slice(&0i32.to_le_bytes()); // field_98
            buf.extend_from_slice(&layer_idx.to_le_bytes());
            buf.extend_from_slice(&color_ref.to_le_bytes());
            if self.version < 5 {
                buf.extend_from_slice(&(if reverse_v4 { 1u32 } else { 0u32 }).to_le_bytes());
            }
            buf.extend_from_slice(&[0u8; 16]); // tail_16
            if self.version >= 11 {
                buf.extend_from_slice(&[0u8; 96]);
            } else if self.version >= 3 {
                buf.extend_from_slice(&[0u8; 24]);
            }
            if self.version >= 4 {
                buf.extend_from_slice(&1u32.to_le_bytes()); // entity_tag
            }
            buf.extend_from_slice(extra);
            self.entities.push(buf);
        }

        fn push_layer(&mut self, work_mode: u32, color_ref: u32, is_output: bool) {
            let stride = layer_record_stride(self.version);
            let mut rec = vec![0u8; stride];
            rec[4..8].copy_from_slice(&work_mode.to_le_bytes());
            rec[8..12].copy_from_slice(&color_ref.to_le_bytes());
            rec[12..16].copy_from_slice(&(if is_output { 1u32 } else { 0u32 }).to_le_bytes());
            self.layers.push(rec);
        }

        fn build(self) -> Vec<u8> {
            let mut out = Vec::new();
            if self.version >= 12 {
                out.extend_from_slice(b"PWJX\0\0");
            } else {
                out.extend_from_slice(b"PWJ1\0");
            }
            out.extend_from_slice(&self.version.to_le_bytes());
            out.extend_from_slice(&(self.entities.len() as i32).to_le_bytes());
            for e in self.entities {
                out.extend_from_slice(&e);
            }
            if !self.layers.is_empty() {
                out.extend_from_slice(&(self.layers.len() as i32).to_le_bytes());
                for l in self.layers {
                    out.extend_from_slice(&l);
                }
            }
            out
        }
    }

    #[test]
    fn imports_pwj_v11_polylines_and_cubic_beziers_with_zero_red_mapping() {
        let mut builder = PwjFixtureBuilder::new(11);
        // Layer 0: Win32 Red COLORREF 0x000000FF (R=255, G=0, B=0) -> Cut, output=true
        builder.push_layer(0, 0x0000_00FF, true);
        // Layer 1: Win32 Cyan-Blue COLORREF 0x00F8BD38 (B=248, G=189, R=56) -> Engrave, output=false
        builder.push_layer(1, 0x00F8_BD38, false);

        // Closed rectangle 40x20 mm + duplicate close vertex
        builder.push_entity(
            1,
            &[
                (10.0, 10.0, 0x00),
                (50.0, 10.0, 0x01),
                (50.0, 30.0, 0x01),
                (10.0, 30.0, 0x01),
                (10.0, 10.0, 0x81),
            ],
            0,
            0x0000_00FF,
            false,
            &[],
        );

        // Open cubic Bezier stroke on Layer 1
        builder.push_entity(
            2,
            &[
                (0.0, 0.0, 0x00),
                (10.0, 20.0, 0x03),
                (30.0, 20.0, 0x03),
                (40.0, 0.0, 0x03),
            ],
            1,
            0x00F8_BD38,
            false,
            &[],
        );

        let bytes = builder.build();
        let res = import_bytes(FileFormat::Pwj, &bytes, "TestPWJ11", &ImportOptions::default())
            .expect("v11 PWJ fixture should parse");

        assert_eq!(res.report.format, FileFormat::Pwj);
        assert_eq!(res.document.entities.len(), 2);

        let rect = &res.document.entities[0];
        assert_eq!(rect.path.subpaths.len(), 1);
        assert!(rect.path.subpaths[0].closed);
        assert_eq!(rect.path.subpaths[0].nodes.len(), 4);

        let bez = &res.document.entities[1];
        assert_eq!(bez.path.subpaths.len(), 1);
        assert!(!bez.path.subpaths[0].closed);
        assert_eq!(bez.path.subpaths[0].nodes.len(), 2);
        assert!(bez.path.subpaths[0].nodes[0].handle_out.is_some());
        assert!(bez.path.subpaths[0].nodes[1].handle_in.is_some());

        // Strict ZERO-RED invariant check across all layers
        for layer in &res.document.layers {
            assert!(
                BEEWORKS_DEFAULT_PALETTE
                    .iter()
                    .any(|sw| sw.hex.eq_ignore_ascii_case(&layer.color_hex)),
                "imported layer {} color {} is outside ZERO-RED BeeWorks palette",
                layer.name,
                layer.color_hex
            );
        }

        assert_eq!(FileFormat::from_path(Path::new("job.pwj")).unwrap(), FileFormat::Pwj);
        assert_eq!(FileFormat::from_path(Path::new("job.PWJX")).unwrap(), FileFormat::Pwj);

        let rect_layer = res
            .document
            .layers
            .iter()
            .find(|l| l.id == rect.layer_id)
            .unwrap();
        assert_eq!(rect_layer.color_hex, "#F5B800"); // legacy red steered to BeeWorks Gold
        assert_eq!(rect_layer.params.work_mode, WorkMode::Cut);
        assert!(rect_layer.params.is_output);

        let bez_layer = res
            .document
            .layers
            .iter()
            .find(|l| l.id == bez.layer_id)
            .unwrap();
        assert_eq!(bez_layer.params.work_mode, WorkMode::Engrave);
        assert!(!bez_layer.params.is_output);
    }

    #[test]
    fn imports_pwjx_v12_text_visual_and_embedded_png_image() {
        let mut builder = PwjFixtureBuilder::new(12);
        builder.push_layer(0, 0x0000_B8F5, true);

        // CPHShapeText (entity_type 7) -> glyph outline already stored in PathData
        builder.push_entity(
            7,
            &[(5.0, 5.0, 0x00), (15.0, 5.0, 0x01), (15.0, 15.0, 0x81)],
            0,
            0x0000_B8F5,
            false,
            &[],
        );

        // CPHShapeVisual (entity_type 10) -> 8 extra trailer bytes
        builder.push_entity(
            10,
            &[(20.0, 20.0, 0x00), (60.0, 20.0, 0x01)],
            0,
            0x0000_B8F5,
            false,
            &[1, 0, 0, 0, 2, 0, 0, 0],
        );

        // CPHShapeImage (entity_type 6) with valid PNG payload
        let img = image::ImageBuffer::from_pixel(4u32, 4u32, image::Luma([128u8]));
        let mut png_bytes = Vec::new();
        image::DynamicImage::ImageLuma8(img)
            .write_to(&mut std::io::Cursor::new(&mut png_bytes), image::ImageFormat::Png)
            .unwrap();

        let mut img_extra = vec![0u8; 72];
        img_extra[4..12].copy_from_slice(&5.0f64.to_le_bytes());
        img_extra[12..20].copy_from_slice(&10.0f64.to_le_bytes());
        img_extra[20..28].copy_from_slice(&40.0f64.to_le_bytes());
        img_extra[28..36].copy_from_slice(&40.0f64.to_le_bytes());
        img_extra[36..40].copy_from_slice(&(png_bytes.len() as u32).to_le_bytes());
        img_extra.extend_from_slice(&png_bytes);
        img_extra.extend_from_slice(&[0u8; 4]); // trailer

        builder.push_entity(6, &[], 0, 0x0000_B8F5, false, &img_extra);

        let bytes = builder.build();
        let res = import_bytes(FileFormat::Pwj, &bytes, "TestPWJX", &ImportOptions::default())
            .expect("v12 PWJX fixture should parse");

        assert_eq!(res.document.entities.len(), 2);
        assert_eq!(res.document.rasters.len(), 1);
        assert_eq!(res.document.rasters[0].width_mm, 40.0);
        assert_eq!(res.document.rasters[0].pixel_width, 4);
    }

    #[test]
    fn rejects_truncated_or_corrupt_pwj_without_panic() {
        let mut builder = PwjFixtureBuilder::new(11);
        builder.push_entity(1, &[(0.0, 0.0, 0), (10.0, 0.0, 1)], 0, 0, false, &[]);
        let mut valid = builder.build();
        valid.truncate(valid.len().saturating_sub(8));

        let err = import_bytes(FileFormat::Pwj, &valid, "Truncated", &ImportOptions::default())
            .unwrap_err();
        assert!(matches!(err, ImportError::ParseError(_)));

        let garbage = b"NOT_A_PWJ_FILE_PAYLOAD_123456";
        let err2 = import_bytes(FileFormat::Pwj, garbage, "Garbage", &ImportOptions::default())
            .unwrap_err();
        assert!(matches!(err2, ImportError::ParseError(_)));
    }
}
