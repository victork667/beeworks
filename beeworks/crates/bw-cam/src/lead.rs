use bw_cad::Point2;
use serde::{Deserialize, Serialize};
use std::f64::consts::FRAC_PI_2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum LeadType {
    #[default]
    None,
    Line,
    Arc90,
    ArcPlusLine,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LeadConfig {
    pub kind: LeadType,
    pub lead_in_mm: f64,
    pub lead_out_mm: f64,
    pub angle_deg: f64,
    pub is_hole: bool,
}

impl Default for LeadConfig {
    fn default() -> Self {
        Self {
            kind: LeadType::None,
            lead_in_mm: 2.0,
            lead_out_mm: 1.5,
            angle_deg: 45.0,
            is_hole: false,
        }
    }
}

/// Signed shoelace area of a closed polygon (`> 0` for counter-clockwise).
pub fn signed_polygon_area(pts: &[Point2]) -> f64 {
    if pts.len() < 3 {
        return 0.0;
    }
    let mut sum = 0.0;
    for i in 0..pts.len() {
        let a = pts[i];
        let b = pts[(i + 1) % pts.len()];
        sum += a.x * b.y - b.x * a.y;
    }
    0.5 * sum
}

fn unit_vec(dx: f64, dy: f64) -> (f64, f64) {
    let len = (dx * dx + dy * dy).sqrt();
    if len <= 1e-12 {
        (1.0, 0.0)
    } else {
        (dx / len, dy / len)
    }
}

/// Returns `(tangent, scrap_normal)` at vertex `idx` of a closed contour.
///
/// Holes place lead-ins/outs inside the polygon (scrap = interior);
/// outer contours place them outside (scrap = exterior).
fn tangent_and_scrap_normal(contour: &[Point2], idx: usize, is_hole: bool) -> ((f64, f64), (f64, f64)) {
    let n = contour.len();
    let prev = contour[(idx + n - 1) % n];
    let curr = contour[idx % n];
    let next = contour[(idx + 1) % n];

    let t_in = unit_vec(curr.x - prev.x, curr.y - prev.y);
    let t_out = unit_vec(next.x - curr.x, next.y - curr.y);
    let tangent = unit_vec(t_in.0 + t_out.0, t_in.1 + t_out.1);

    let area = signed_polygon_area(contour);
    let is_ccw = area >= 0.0;

    // Right-hand normal of tangent `(tx, ty)` is `(ty, -tx)`.
    // For CCW, right-hand normal points outward and left-hand `(-ty, tx)` points inward.
    let outward = if is_ccw {
        (tangent.1, -tangent.0)
    } else {
        (-tangent.1, tangent.0)
    };
    let scrap_normal = if is_hole {
        (-outward.0, -outward.1)
    } else {
        outward
    };
    (tangent, scrap_normal)
}

fn build_arc_points(
    center: Point2,
    radius: f64,
    start_angle: f64,
    end_angle: f64,
    steps: usize,
) -> Vec<Point2> {
    let mut pts = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let t = (i as f64) / (steps as f64);
        let ang = start_angle + (end_angle - start_angle) * t;
        pts.push(Point2::new(
            center.x + radius * ang.cos(),
            center.y + radius * ang.sin(),
        ));
    }
    pts
}

fn compute_arc_to_entry(
    entry: Point2,
    tangent: (f64, f64),
    scrap_normal: (f64, f64),
    radius: f64,
    is_lead_in: bool,
) -> Vec<Point2> {
    // Circle center offset from entry along scrap_normal.
    let center = Point2::new(
        entry.x + scrap_normal.0 * radius,
        entry.y + scrap_normal.1 * radius,
    );
    // Vector from center back to entry is `-scrap_normal`.
    let entry_ang = (-scrap_normal.1).atan2(-scrap_normal.0);
    // Cross product of radial `(-normal)` and desired velocity direction determines +/-90 deg sweep.
    let vel = tangent;
    let rx = -scrap_normal.0;
    let ry = -scrap_normal.1;
    let cross = rx * vel.1 - ry * vel.0;
    let dir_sign = if cross >= 0.0 { 1.0 } else { -1.0 };

    if is_lead_in {
        let start_ang = entry_ang - dir_sign * FRAC_PI_2;
        build_arc_points(center, radius, start_ang, entry_ang, 6)
    } else {
        let end_ang = entry_ang + dir_sign * FRAC_PI_2;
        build_arc_points(center, radius, entry_ang, end_ang, 6)
    }
}

/// Generates lead-in points terminating at `contour[start_idx]`, oriented into scrap.
pub fn generate_lead_in(contour: &[Point2], start_idx: usize, cfg: &LeadConfig) -> Vec<Point2> {
    if cfg.kind == LeadType::None || cfg.lead_in_mm <= 1e-4 || contour.len() < 3 {
        return Vec::new();
    }
    let idx = start_idx % contour.len();
    let entry = contour[idx];
    let (tangent, normal) = tangent_and_scrap_normal(contour, idx, cfg.is_hole);
    let len = cfg.lead_in_mm;

    match cfg.kind {
        LeadType::None => Vec::new(),
        LeadType::Line => {
            let rad = cfg.angle_deg.clamp(15.0, 90.0).to_radians();
            let start = Point2::new(
                entry.x + normal.0 * (len * rad.sin()) - tangent.0 * (len * rad.cos()),
                entry.y + normal.1 * (len * rad.sin()) - tangent.1 * (len * rad.cos()),
            );
            vec![start, entry]
        }
        LeadType::Arc90 => compute_arc_to_entry(entry, tangent, normal, len, true),
        LeadType::ArcPlusLine => {
            let arc_r = (len * 0.6).max(0.2);
            let line_len = (len * 0.4).max(0.2);
            let mut arc = compute_arc_to_entry(entry, tangent, normal, arc_r, true);
            if let Some(&arc_start) = arc.first() {
                // Tangent at arc start points along `normal`.
                let pre_start = Point2::new(
                    arc_start.x + normal.0 * line_len,
                    arc_start.y + normal.1 * line_len,
                );
                let mut out = Vec::with_capacity(arc.len() + 1);
                out.push(pre_start);
                out.append(&mut arc);
                out
            } else {
                arc
            }
        }
    }
}

/// Generates lead-out points starting at `contour[start_idx]`, exiting into scrap.
pub fn generate_lead_out(contour: &[Point2], start_idx: usize, cfg: &LeadConfig) -> Vec<Point2> {
    if cfg.kind == LeadType::None || cfg.lead_out_mm <= 1e-4 || contour.len() < 3 {
        return Vec::new();
    }
    let idx = start_idx % contour.len();
    let exit = contour[idx];
    let (tangent, normal) = tangent_and_scrap_normal(contour, idx, cfg.is_hole);
    let len = cfg.lead_out_mm;

    match cfg.kind {
        LeadType::None => Vec::new(),
        LeadType::Line => {
            let rad = cfg.angle_deg.clamp(15.0, 90.0).to_radians();
            let end = Point2::new(
                exit.x + normal.0 * (len * rad.sin()) + tangent.0 * (len * rad.cos()),
                exit.y + normal.1 * (len * rad.sin()) + tangent.1 * (len * rad.cos()),
            );
            vec![exit, end]
        }
        LeadType::Arc90 => compute_arc_to_entry(exit, tangent, normal, len, false),
        LeadType::ArcPlusLine => {
            let arc_r = (len * 0.6).max(0.2);
            let line_len = (len * 0.4).max(0.2);
            let mut arc = compute_arc_to_entry(exit, tangent, normal, arc_r, false);
            if let Some(&arc_end) = arc.last() {
                arc.push(Point2::new(
                    arc_end.x + normal.0 * line_len,
                    arc_end.y + normal.1 * line_len,
                ));
            }
            arc
        }
    }
}
