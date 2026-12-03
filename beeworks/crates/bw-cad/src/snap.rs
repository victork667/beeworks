use crate::document::Document;
use crate::geometry::Point2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapKind {
    Node,
    Midpoint,
    Edge,
    BBoxCenter,
    BBoxCorner,
    BedOrigin,
    Grid,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SnapConfig {
    pub radius_mm: f64,
    pub grid_step_mm: f64,
    pub enable_nodes: bool,
    pub enable_midpoints: bool,
    pub enable_edges: bool,
    pub enable_centers: bool,
    pub enable_grid: bool,
    pub enable_origin: bool,
}

impl Default for SnapConfig {
    fn default() -> Self {
        Self {
            radius_mm: 2.5,
            grid_step_mm: 10.0,
            enable_nodes: true,
            enable_midpoints: true,
            enable_edges: true,
            enable_centers: true,
            enable_grid: true,
            enable_origin: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SnapHit {
    pub point: Point2,
    pub kind: SnapKind,
    pub distance_mm: f64,
    pub target_entity: Option<u64>,
}

/// Finds the closest magnetic snap candidate within `cfg.radius_mm`.
pub fn find_snap(
    cursor: Point2,
    doc: &Document,
    exclude_entities: &[u64],
    cfg: &SnapConfig,
) -> Option<SnapHit> {
    let mut best: Option<SnapHit> = None;
    let consider = |best: &mut Option<SnapHit>, pt: Point2, kind: SnapKind, ent: Option<u64>| {
        let d = cursor.distance_to(pt);
        if d <= cfg.radius_mm {
            let replace = match *best {
                None => true,
                Some(prev) => d < prev.distance_mm,
            };
            if replace {
                *best = Some(SnapHit {
                    point: pt,
                    kind,
                    distance_mm: d,
                    target_entity: ent,
                });
            }
        }
    };

    if cfg.enable_origin {
        consider(&mut best, Point2::new(0.0, 0.0), SnapKind::BedOrigin, None);
        consider(
            &mut best,
            Point2::new(doc.bed_width_mm * 0.5, doc.bed_height_mm * 0.5),
            SnapKind::BedOrigin,
            None,
        );
    }

    for ent in &doc.entities {
        if !ent.visible || exclude_entities.contains(&ent.id) {
            continue;
        }
        if cfg.enable_nodes || cfg.enable_midpoints {
            for sp in &ent.path.subpaths {
                let len = sp.nodes.len();
                for (i, n) in sp.nodes.iter().enumerate() {
                    if cfg.enable_nodes {
                        consider(&mut best, n.pos, SnapKind::Node, Some(ent.id));
                    }
                    if cfg.enable_midpoints && (sp.closed || i + 1 < len) {
                        let next = &sp.nodes[(i + 1) % len];
                        consider(&mut best, n.pos.midpoint(next.pos), SnapKind::Midpoint, Some(ent.id));
                    }
                }
            }
        }
        if cfg.enable_centers {
            if let Some(bb) = ent.path.bbox(0.1) {
                consider(&mut best, bb.center(), SnapKind::BBoxCenter, Some(ent.id));
                for c in [
                    Point2::new(bb.min_x, bb.min_y),
                    Point2::new(bb.max_x, bb.min_y),
                    Point2::new(bb.max_x, bb.max_y),
                    Point2::new(bb.min_x, bb.max_y),
                ] {
                    consider(&mut best, c, SnapKind::BBoxCorner, Some(ent.id));
                }
            }
        }
    }

    // Only consider segment/curve edges when no discrete structural anchor is already tightly locked.
    let strong_point_lock = best
        .map(|h| h.distance_mm <= cfg.radius_mm * 0.75)
        .unwrap_or(false);
    if cfg.enable_edges && !strong_point_lock {
        for ent in &doc.entities {
            if !ent.visible || exclude_entities.contains(&ent.id) {
                continue;
            }
            if let Some(bb) = ent.path.bbox(0.2) {
                if cursor.x < bb.min_x - cfg.radius_mm
                    || cursor.x > bb.max_x + cfg.radius_mm
                    || cursor.y < bb.min_y - cfg.radius_mm
                    || cursor.y > bb.max_y + cfg.radius_mm
                {
                    continue;
                }
            }
            if let Some((_, _, dist, nearest_pt, _)) = ent.path.nearest_segment(cursor) {
                if dist <= cfg.radius_mm {
                    consider(&mut best, nearest_pt, SnapKind::Edge, Some(ent.id));
                }
            }
        }
    }

    if cfg.enable_grid && cfg.grid_step_mm > 0.0 {
        let gx = (cursor.x / cfg.grid_step_mm).round() * cfg.grid_step_mm;
        let gy = (cursor.y / cfg.grid_step_mm).round() * cfg.grid_step_mm;
        consider(&mut best, Point2::new(gx, gy), SnapKind::Grid, None);
    }

    best
}
