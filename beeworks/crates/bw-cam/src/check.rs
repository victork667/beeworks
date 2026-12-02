use bw_cad::{BBox2, Document, Entity, Point2};
use bw_protocol::WorkMode;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum IssueKind {
    EmptyPath,
    ZeroLengthContour,
    OpenContourInEngrave,
    DuplicateSegment,
    NearDuplicateContour,
    OutOfBed,
    SelfIntersecting,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum IssueSeverity {
    Warning,
    Error,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GeometryIssue {
    pub entity_id: u64,
    pub layer_id: u32,
    pub kind: IssueKind,
    pub severity: IssueSeverity,
    pub message: String,
    pub auto_fixable: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CheckConfig {
    pub flatten_tolerance_mm: f64,
    pub min_length_mm: f64,
    pub duplicate_tol_mm: f64,
    pub check_bed_bounds: bool,
}

impl Default for CheckConfig {
    fn default() -> Self {
        Self {
            flatten_tolerance_mm: 0.05,
            min_length_mm: 0.05,
            duplicate_tol_mm: 0.02,
            check_bed_bounds: true,
        }
    }
}

#[derive(Clone, Copy)]
struct ContourSignature {
    layer_id: u32,
    bbox: BBox2,
    total_length: f64,
    first: Point2,
    mid: Point2,
}

impl ContourSignature {
    fn matches(&self, other: &Self, tol: f64) -> bool {
        if self.layer_id != other.layer_id {
            return false;
        }
        (self.total_length - other.total_length).abs() <= tol * 4.0
            && (self.bbox.min_x - other.bbox.min_x).abs() <= tol
            && (self.bbox.min_y - other.bbox.min_y).abs() <= tol
            && (self.bbox.max_x - other.bbox.max_x).abs() <= tol
            && (self.bbox.max_y - other.bbox.max_y).abs() <= tol
            && self.first.distance_to(other.first) <= tol
            && self.mid.distance_to(other.mid) <= tol
    }
}

pub fn polyline_length(pts: &[Point2], closed: bool) -> f64 {
    if pts.len() < 2 {
        return 0.0;
    }
    let mut len = 0.0;
    for pair in pts.windows(2) {
        len += pair[0].distance_to(pair[1]);
    }
    if closed {
        len += pts[pts.len() - 1].distance_to(pts[0]);
    }
    len
}

fn entity_flattened_stats(entity: &Entity, tol: f64) -> (Vec<(Vec<Point2>, bool)>, f64) {
    let flat = entity.path.flatten(tol);
    let total_len: f64 = flat
        .iter()
        .map(|(pts, closed)| polyline_length(pts, *closed))
        .sum();
    (flat, total_len)
}

fn segments_intersect_strict(a1: Point2, a2: Point2, b1: Point2, b2: Point2) -> bool {
    let max_ax = a1.x.max(a2.x);
    let min_ax = a1.x.min(a2.x);
    let max_bx = b1.x.max(b2.x);
    let min_bx = b1.x.min(b2.x);
    if max_ax < min_bx || max_bx < min_ax {
        return false;
    }
    let max_ay = a1.y.max(a2.y);
    let min_ay = a1.y.min(a2.y);
    let max_by = b1.y.max(b2.y);
    let min_by = b1.y.min(b2.y);
    if max_ay < min_by || max_by < min_ay {
        return false;
    }

    fn orient(p: Point2, q: Point2, r: Point2) -> f64 {
        (q.x - p.x) * (r.y - p.y) - (q.y - p.y) * (r.x - p.x)
    }

    let o1 = orient(a1, a2, b1);
    let o2 = orient(a1, a2, b2);
    let o3 = orient(b1, b2, a1);
    let o4 = orient(b1, b2, a2);
    const EPS: f64 = 1e-9;

    (o1 * o2 < -EPS) && (o3 * o4 < -EPS)
}

fn has_self_intersection(pts: &[Point2], closed: bool) -> bool {
    let n = pts.len();
    let seg_count = if closed { n } else { n.saturating_sub(1) };
    if !(4..=600).contains(&seg_count) {
        return false;
    }
    for i in 0..seg_count {
        let a1 = pts[i];
        let a2 = pts[(i + 1) % n];
        for j in (i + 2)..seg_count {
            if closed && i == 0 && j + 1 == seg_count {
                continue;
            }
            let b1 = pts[j];
            let b2 = pts[(j + 1) % n];
            if segments_intersect_strict(a1, a2, b1, b2) {
                return true;
            }
        }
    }
    false
}

fn contour_signature(
    entity: &Entity,
    flat: &[(Vec<Point2>, bool)],
    total_len: f64,
) -> Option<ContourSignature> {
    let (pts, _) = flat.first()?;
    if pts.is_empty() {
        return None;
    }
    let mut all_pts = Vec::new();
    for (sub, _) in flat {
        all_pts.extend_from_slice(sub);
    }
    let bbox = BBox2::from_points(&all_pts)?;
    let mid = pts[pts.len() / 2];
    Some(ContourSignature {
        layer_id: entity.layer_id,
        bbox,
        total_length: total_len,
        first: pts[0],
        mid,
    })
}

/// Inspects visible entities in active output layers for CAM/laser geometry defects.
pub fn check_document(doc: &Document, cfg: &CheckConfig) -> Vec<GeometryIssue> {
    let mut issues = Vec::new();
    let mut seen_signatures: Vec<ContourSignature> = Vec::new();

    for entity in &doc.entities {
        if !entity.visible || entity.is_construction {
            continue;
        }
        let layer = doc.layers.iter().find(|l| l.id == entity.layer_id);
        if let Some(l) = layer {
            if !l.params.is_output {
                continue;
            }
        }

        let (flat, total_len) = entity_flattened_stats(entity, cfg.flatten_tolerance_mm);
        let has_points = flat.iter().any(|(pts, _)| pts.len() >= 2);
        if entity.path.subpaths.is_empty() || !has_points {
            issues.push(GeometryIssue {
                entity_id: entity.id,
                layer_id: entity.layer_id,
                kind: IssueKind::EmptyPath,
                severity: IssueSeverity::Error,
                message: format!("Entity {} has no drawable vertices", entity.id),
                auto_fixable: true,
            });
            continue;
        }

        if total_len < cfg.min_length_mm {
            issues.push(GeometryIssue {
                entity_id: entity.id,
                layer_id: entity.layer_id,
                kind: IssueKind::ZeroLengthContour,
                severity: IssueSeverity::Warning,
                message: format!(
                    "Entity {} total length ({total_len:.4} mm) is below {:.3} mm",
                    entity.id, cfg.min_length_mm
                ),
                auto_fixable: true,
            });
        }

        if let Some(l) = layer {
            if matches!(l.params.work_mode, WorkMode::Engrave) && !entity.path.is_all_closed() {
                issues.push(GeometryIssue {
                    entity_id: entity.id,
                    layer_id: entity.layer_id,
                    kind: IssueKind::OpenContourInEngrave,
                    severity: IssueSeverity::Error,
                    message: format!(
                        "Entity {} has open subpath(s) on Engrave layer '{}'",
                        entity.id, l.name
                    ),
                    auto_fixable: false,
                });
            }
        }

        let mut dup_seg_reported = false;
        let mut self_ix_reported = false;
        for (pts, closed) in &flat {
            if !dup_seg_reported && pts.windows(2).any(|w| w[0].distance_to(w[1]) < cfg.duplicate_tol_mm) {
                dup_seg_reported = true;
                issues.push(GeometryIssue {
                    entity_id: entity.id,
                    layer_id: entity.layer_id,
                    kind: IssueKind::DuplicateSegment,
                    severity: IssueSeverity::Warning,
                    message: format!("Entity {} contains micro/duplicate adjacent segment", entity.id),
                    auto_fixable: false,
                });
            }
            if !self_ix_reported && has_self_intersection(pts, *closed) {
                self_ix_reported = true;
                issues.push(GeometryIssue {
                    entity_id: entity.id,
                    layer_id: entity.layer_id,
                    kind: IssueKind::SelfIntersecting,
                    severity: IssueSeverity::Warning,
                    message: format!("Entity {} contour is self-intersecting", entity.id),
                    auto_fixable: false,
                });
            }
        }

        if let Some(sig) = contour_signature(entity, &flat, total_len) {
            if seen_signatures
                .iter()
                .any(|prev| prev.matches(&sig, cfg.duplicate_tol_mm))
            {
                issues.push(GeometryIssue {
                    entity_id: entity.id,
                    layer_id: entity.layer_id,
                    kind: IssueKind::NearDuplicateContour,
                    severity: IssueSeverity::Warning,
                    message: format!(
                        "Entity {} duplicates another contour on layer {}",
                        entity.id, entity.layer_id
                    ),
                    auto_fixable: true,
                });
            } else {
                seen_signatures.push(sig);
            }

            if cfg.check_bed_bounds
                && (sig.bbox.min_x < -1e-4
                    || sig.bbox.min_y < -1e-4
                    || sig.bbox.max_x > doc.bed_width_mm + 1e-4
                    || sig.bbox.max_y > doc.bed_height_mm + 1e-4)
            {
                issues.push(GeometryIssue {
                    entity_id: entity.id,
                    layer_id: entity.layer_id,
                    kind: IssueKind::OutOfBed,
                    severity: IssueSeverity::Warning,
                    message: format!(
                        "Entity {} extends outside machine bed ({:.1}x{:.1} mm)",
                        entity.id, doc.bed_width_mm, doc.bed_height_mm
                    ),
                    auto_fixable: false,
                });
            }
        }
    }

    issues
}

/// Removes empty paths, micro-contours below `min_length_mm`, and duplicate contours on the same layer.
pub fn auto_fix_minimal_entities(doc: &mut Document, cfg: &CheckConfig) -> usize {
    let mut to_remove: HashSet<u64> = HashSet::new();
    let mut seen_signatures: Vec<ContourSignature> = Vec::new();

    for entity in &doc.entities {
        if !entity.visible || entity.is_construction {
            continue;
        }
        let (flat, total_len) = entity_flattened_stats(entity, cfg.flatten_tolerance_mm);
        let has_points = flat.iter().any(|(pts, _)| pts.len() >= 2);
        if entity.path.subpaths.is_empty() || !has_points || total_len < cfg.min_length_mm {
            to_remove.insert(entity.id);
            continue;
        }
        if let Some(sig) = contour_signature(entity, &flat, total_len) {
            if seen_signatures
                .iter()
                .any(|prev| prev.matches(&sig, cfg.duplicate_tol_mm))
            {
                to_remove.insert(entity.id);
            } else {
                seen_signatures.push(sig);
            }
        }
    }

    let removed = to_remove.len();
    doc.entities.retain(|e| !to_remove.contains(&e.id));
    removed
}
