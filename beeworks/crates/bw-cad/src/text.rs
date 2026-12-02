use crate::geometry::{BezierNode, CadError, NodeType, Path2D, Point2, Result, SubPath};
use std::path::Path;
use ttf_parser::{Face, OutlineBuilder};

struct GlyphCollector {
    subpaths: Vec<SubPath>,
    current: Vec<BezierNode>,
    cursor: Point2,
    offset_x: f64,
    baseline_y: f64,
    scale: f64,
}

impl GlyphCollector {
    fn map_pt(&self, x: f32, y: f32) -> Point2 {
        Point2::new(
            self.offset_x + (x as f64) * self.scale,
            self.baseline_y - (y as f64) * self.scale,
        )
    }

    fn flush_current(&mut self, closed: bool) {
        if self.current.len() >= 2 {
            let nodes = std::mem::take(&mut self.current);
            if closed && nodes.len() >= 2 && nodes[0].pos.distance_to(nodes[nodes.len() - 1].pos) < 1e-5 {
                let mut trimmed = nodes;
                let last_in = trimmed.last().and_then(|n| n.handle_in);
                trimmed.pop();
                if let Some(first) = trimmed.first_mut() {
                    if last_in.is_some() {
                        first.handle_in = last_in;
                    }
                }
                if trimmed.len() >= 3 {
                    self.subpaths.push(SubPath { nodes: trimmed, closed: true });
                }
            } else {
                self.subpaths.push(SubPath { nodes, closed });
            }
        } else {
            self.current.clear();
        }
    }
}

impl OutlineBuilder for GlyphCollector {
    fn move_to(&mut self, x: f32, y: f32) {
        self.flush_current(false);
        let p = self.map_pt(x, y);
        self.cursor = p;
        self.current.push(BezierNode::corner(p));
    }

    fn line_to(&mut self, x: f32, y: f32) {
        let p = self.map_pt(x, y);
        self.cursor = p;
        self.current.push(BezierNode::corner(p));
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        // Elevate quadratic Bezier (p0, q1, p2) to cubic Bezier (p0, c1, c2, p2).
        let p0 = self.cursor;
        let q1 = self.map_pt(x1, y1);
        let p2 = self.map_pt(x, y);
        let c1 = p0.lerp(q1, 2.0 / 3.0);
        let c2 = p2.lerp(q1, 2.0 / 3.0);
        if let Some(prev) = self.current.last_mut() {
            prev.handle_out = Some(c1);
        }
        self.current.push(BezierNode {
            pos: p2,
            handle_in: Some(c2),
            handle_out: None,
            node_type: NodeType::Cusp,
        });
        self.cursor = p2;
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let c1 = self.map_pt(x1, y1);
        let c2 = self.map_pt(x2, y2);
        let p3 = self.map_pt(x, y);
        if let Some(prev) = self.current.last_mut() {
            prev.handle_out = Some(c1);
        }
        self.current.push(BezierNode {
            pos: p3,
            handle_in: Some(c2),
            handle_out: None,
            node_type: NodeType::Cusp,
        });
        self.cursor = p3;
    }

    fn close(&mut self) {
        self.flush_current(true);
    }
}

fn font_search_dirs() -> Vec<&'static Path> {
    vec![
        Path::new(r"C:\Windows\Fonts"),
        Path::new("/usr/share/fonts/truetype/dejavu"),
        Path::new("/usr/share/fonts"),
        Path::new("/System/Library/Fonts/Supplemental"),
    ]
}

fn extract_ttf_family_name(bytes: &[u8]) -> Option<String> {
    let face = Face::parse(bytes, 0).ok()?;
    for name in face.names() {
        if name.name_id == ttf_parser::name_id::TYPOGRAPHIC_FAMILY
            || name.name_id == ttf_parser::name_id::FAMILY
        {
            if let Some(s) = name.to_string() {
                let trimmed = s.trim().to_string();
                if !trimmed.is_empty() {
                    return Some(trimmed);
                }
            }
        }
    }
    None
}

/// Lists installed TrueType/OpenType system font families plus BeeWorks built-in `Vetorial (Simplex/Offline)`.
pub fn list_system_fonts() -> Vec<String> {
    use std::collections::BTreeSet;
    let mut set = BTreeSet::new();
    set.insert("Vetorial (Simplex/Offline)".to_string());

    for dir in font_search_dirs() {
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten().take(400) {
            let p = entry.path();
            let Some(ext) = p.extension().and_then(|e| e.to_str()) else {
                continue;
            };
            if !matches!(ext.to_ascii_lowercase().as_str(), "ttf" | "otf") {
                continue;
            }
            if let Ok(bytes) = std::fs::read(&p) {
                if let Some(fam) = extract_ttf_family_name(&bytes) {
                    set.insert(fam);
                }
            }
        }
    }
    set.into_iter().collect()
}

fn find_system_font_bytes(family: &str) -> Option<Vec<u8>> {
    let lower = family.trim().to_ascii_lowercase();
    if lower.is_empty() || lower.contains("vetorial") || lower.contains("simplex") {
        return None;
    }
    let quick_candidate = if lower.contains("consolas") || lower.contains("mono") {
        Some("consola.ttf")
    } else if lower.contains("times") {
        Some("times.ttf")
    } else if lower.contains("segoe") {
        Some("segoeui.ttf")
    } else if lower == "arial" || lower == "sans" {
        Some("arial.ttf")
    } else {
        None
    };

    for dir in font_search_dirs() {
        if let Some(cand) = quick_candidate {
            if let Ok(bytes) = std::fs::read(dir.join(cand)) {
                return Some(bytes);
            }
        }
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten().take(400) {
            let p = entry.path();
            let Some(ext) = p.extension().and_then(|e| e.to_str()) else {
                continue;
            };
            if !matches!(ext.to_ascii_lowercase().as_str(), "ttf" | "otf") {
                continue;
            }
            if let Ok(bytes) = std::fs::read(&p) {
                if let Some(fam) = extract_ttf_family_name(&bytes) {
                    if fam.to_ascii_lowercase() == lower {
                        return Some(bytes);
                    }
                }
            }
        }
    }
    None
}

fn build_geometric_box_glyph(ch: char, x0: f64, y0: f64, h_mm: f64) -> Vec<SubPath> {
    if ch.is_whitespace() {
        return Vec::new();
    }
    let w = h_mm * 0.62;
    let t = (h_mm * 0.14).max(0.2);
    let make_rect = |rx: f64, ry: f64, rw: f64, rh: f64| SubPath {
        nodes: vec![
            BezierNode::corner(Point2::new(rx, ry)),
            BezierNode::corner(Point2::new(rx + rw, ry)),
            BezierNode::corner(Point2::new(rx + rw, ry + rh)),
            BezierNode::corner(Point2::new(rx, ry + rh)),
        ],
        closed: true,
    };

    // Deterministic closed-contour geometric glyphs compatible with Cut and Engrave modes.
    match ch.to_ascii_uppercase() {
        'I' | '1' | '|' => vec![make_rect(x0 + w * 0.38, y0, t, h_mm)],
        'O' | '0' | 'D' | 'Q' => vec![
            make_rect(x0, y0, w, h_mm),
            make_rect(x0 + t, y0 + t, w - 2.0 * t, h_mm - 2.0 * t),
        ],
        '-' | '_' => vec![make_rect(x0, y0 + h_mm * 0.45, w, t)],
        '.' => vec![make_rect(x0 + w * 0.35, y0 + h_mm - t, t, t)],
        _ => vec![
            make_rect(x0, y0, w, h_mm),
            make_rect(x0 + t, y0 + t, w * 0.5, h_mm * 0.35),
        ],
    }
}

/// Vectorizes `text` into canonical `Path2D` closed curves in millimeters (`Corel Convert to Curves`).
///
/// Uses `ttf-parser` with installed TrueType system fonts when available, falling back to a
/// deterministic offline closed-contour geometric glyph builder so tests and headless builds work anywhere.
pub fn vectorize_text(
    text: &str,
    font_family: &str,
    height_mm: f64,
    origin: Point2,
    tracking_pct: f64,
) -> Result<Path2D> {
    if text.trim().is_empty() {
        return Err(CadError::InvalidGeometry(
            "text string cannot be empty".into(),
        ));
    }
    if !height_mm.is_finite() || height_mm <= 0.5 {
        return Err(CadError::InvalidGeometry(
            "text height_mm must be > 0.5 mm".into(),
        ));
    }

    if let Some(font_bytes) = find_system_font_bytes(font_family) {
        if let Ok(face) = Face::parse(&font_bytes, 0) {
            let units_per_em = (face.units_per_em() as f64).max(1.0);
            let scale = height_mm / units_per_em;
            let baseline_y = origin.y + (face.ascender() as f64) * scale;
            let mut cursor_x = origin.x;
            let tracking_extra = height_mm * (tracking_pct / 100.0);
            let mut all_subpaths = Vec::new();

            for ch in text.chars() {
                if ch == '\n' {
                    continue;
                }
                if let Some(gid) = face.glyph_index(ch) {
                    let mut collector = GlyphCollector {
                        subpaths: Vec::new(),
                        current: Vec::new(),
                        cursor: Point2::default(),
                        offset_x: cursor_x,
                        baseline_y,
                        scale,
                    };
                    face.outline_glyph(gid, &mut collector);
                    collector.flush_current(false);
                    all_subpaths.extend(collector.subpaths);

                    let adv = face.glyph_hor_advance(gid).unwrap_or((units_per_em * 0.5) as u16) as f64;
                    cursor_x += adv * scale + tracking_extra;
                }
            }

            if !all_subpaths.is_empty() {
                return Ok(Path2D {
                    subpaths: all_subpaths,
                });
            }
        }
    }

    // Offline deterministic geometric fallback
    let mut all_subpaths = Vec::new();
    let mut cursor_x = origin.x;
    let advance = height_mm * 0.78 + height_mm * (tracking_pct / 100.0);
    for ch in text.chars() {
        all_subpaths.extend(build_geometric_box_glyph(ch, cursor_x, origin.y, height_mm));
        cursor_x += advance;
    }
    if all_subpaths.is_empty() {
        return Err(CadError::InvalidGeometry(
            "no drawable characters in text".into(),
        ));
    }
    Ok(Path2D {
        subpaths: all_subpaths,
    })
}
