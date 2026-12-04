use serde::{Deserialize, Serialize};
use std::f64::consts::TAU;
use thiserror::Error;

const KAPPA: f64 = 0.552_284_749_830_793_6;
const MAX_FLATTEN_DEPTH: u8 = 12;

#[derive(Debug, Error)]
pub enum CadError {
    #[error("invalid geometry parameter: {0}")]
    InvalidGeometry(String),

    #[error("empty selection or entity not found")]
    EmptySelection,

    #[error("boolean or offset operation failed: {0}")]
    OperationFailed(String),
}

pub type Result<T> = std::result::Result<T, CadError>;

/// 2D point in millimeters (`f64`).
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Point2 {
    pub x: f64,
    pub y: f64,
}

impl Point2 {
    #[inline]
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    #[inline]
    pub fn distance_to(self, other: Point2) -> f64 {
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        (dx * dx + dy * dy).sqrt()
    }

    #[inline]
    pub fn lerp(self, other: Point2, t: f64) -> Point2 {
        Point2::new(
            self.x + (other.x - self.x) * t,
            self.y + (other.y - self.y) * t,
        )
    }

    #[inline]
    pub fn midpoint(self, other: Point2) -> Point2 {
        self.lerp(other, 0.5)
    }
}

/// Axis-aligned bounding box in millimeters.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BBox2 {
    pub min_x: f64,
    pub min_y: f64,
    pub max_x: f64,
    pub max_y: f64,
}

impl BBox2 {
    pub fn from_points(pts: &[Point2]) -> Option<Self> {
        let first = *pts.first()?;
        let mut bbox = Self {
            min_x: first.x,
            min_y: first.y,
            max_x: first.x,
            max_y: first.y,
        };
        for p in &pts[1..] {
            bbox.include_point(*p);
        }
        Some(bbox)
    }

    #[inline]
    pub fn include_point(&mut self, p: Point2) {
        if p.x < self.min_x {
            self.min_x = p.x;
        }
        if p.y < self.min_y {
            self.min_y = p.y;
        }
        if p.x > self.max_x {
            self.max_x = p.x;
        }
        if p.y > self.max_y {
            self.max_y = p.y;
        }
    }

    #[inline]
    pub fn union(self, other: BBox2) -> BBox2 {
        BBox2 {
            min_x: self.min_x.min(other.min_x),
            min_y: self.min_y.min(other.min_y),
            max_x: self.max_x.max(other.max_x),
            max_y: self.max_y.max(other.max_y),
        }
    }

    #[inline]
    pub fn width(self) -> f64 {
        self.max_x - self.min_x
    }

    #[inline]
    pub fn height(self) -> f64 {
        self.max_y - self.min_y
    }

    #[inline]
    pub fn center(self) -> Point2 {
        Point2::new(
            (self.min_x + self.max_x) * 0.5,
            (self.min_y + self.max_y) * 0.5,
        )
    }

    #[inline]
    pub fn contains_point(self, p: Point2) -> bool {
        p.x >= self.min_x && p.x <= self.max_x && p.y >= self.min_y && p.y <= self.max_y
    }

    #[inline]
    pub fn intersects(self, other: BBox2) -> bool {
        self.min_x <= other.max_x
            && self.max_x >= other.min_x
            && self.min_y <= other.max_y
            && self.max_y >= other.min_y
    }
}

/// 2D affine matrix `[a, b, c, d, tx, ty]` (`x' = a*x + c*y + tx`, `y' = b*x + d*y + ty`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Transform2D {
    pub m: [f64; 6],
}

impl Default for Transform2D {
    fn default() -> Self {
        Self::identity()
    }
}

impl Transform2D {
    #[inline]
    pub const fn identity() -> Self {
        Self {
            m: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
        }
    }

    #[inline]
    pub const fn translate(dx: f64, dy: f64) -> Self {
        Self {
            m: [1.0, 0.0, 0.0, 1.0, dx, dy],
        }
    }

    #[inline]
    pub fn scale_around(sx: f64, sy: f64, pivot: Point2) -> Self {
        Self::translate(-pivot.x, -pivot.y)
            .then(Self {
                m: [sx, 0.0, 0.0, sy, 0.0, 0.0],
            })
            .then(Self::translate(pivot.x, pivot.y))
    }

    #[inline]
    pub fn rotate_deg_around(deg: f64, pivot: Point2) -> Self {
        let rad = deg.to_radians();
        let (sin, cos) = rad.sin_cos();
        Self::translate(-pivot.x, -pivot.y)
            .then(Self {
                m: [cos, sin, -sin, cos, 0.0, 0.0],
            })
            .then(Self::translate(pivot.x, pivot.y))
    }

    #[inline]
    pub fn mirror_h_around(pivot: Point2) -> Self {
        Self::scale_around(-1.0, 1.0, pivot)
    }

    #[inline]
    pub fn mirror_v_around(pivot: Point2) -> Self {
        Self::scale_around(1.0, -1.0, pivot)
    }

    /// Affine skew transformation centered on `pivot` (`x' = x + y * tan(sx)`, `y' = y + x * tan(sy)`).
    #[inline]
    pub fn skew_around(skew_x_rad: f64, skew_y_rad: f64, pivot: Point2) -> Self {
        let tx = skew_x_rad.tan();
        let ty = skew_y_rad.tan();
        Self::translate(-pivot.x, -pivot.y)
            .then(Self {
                m: [1.0, ty, tx, 1.0, 0.0, 0.0],
            })
            .then(Self::translate(pivot.x, pivot.y))
    }

    /// Composes `self` followed by `next` (`next(self(p))`).
    #[inline]
    pub fn then(self, next: Transform2D) -> Transform2D {
        let [a1, b1, c1, d1, tx1, ty1] = self.m;
        let [a2, b2, c2, d2, tx2, ty2] = next.m;
        Transform2D {
            m: [
                a2 * a1 + c2 * b1,
                b2 * a1 + d2 * b1,
                a2 * c1 + c2 * d1,
                b2 * c1 + d2 * d1,
                a2 * tx1 + c2 * ty1 + tx2,
                b2 * tx1 + d2 * ty1 + ty2,
            ],
        }
    }

    #[inline]
    pub fn apply(self, p: Point2) -> Point2 {
        let [a, b, c, d, tx, ty] = self.m;
        Point2::new(a * p.x + c * p.y + tx, b * p.x + d * p.y + ty)
    }

    /// Builds a frame from its `origin` and the images `u` / `v` of the local X / Y unit axes.
    #[inline]
    pub const fn from_basis(origin: Point2, u: Point2, v: Point2) -> Self {
        Self {
            m: [u.x, u.y, v.x, v.y, origin.x, origin.y],
        }
    }

    /// Applies only the linear part (no translation) to a direction vector.
    #[inline]
    pub fn apply_vector(self, v: Point2) -> Point2 {
        let [a, b, c, d, _, _] = self.m;
        Point2::new(a * v.x + c * v.y, b * v.x + d * v.y)
    }

    /// Determinant of the linear part (`< 0` when the transform mirrors).
    #[inline]
    pub fn determinant(self) -> f64 {
        let [a, b, c, d, _, _] = self.m;
        a * d - b * c
    }

    /// Exact affine inverse, or `None` when the linear part is singular/non-finite.
    pub fn inverse(self) -> Option<Transform2D> {
        let [a, b, c, d, tx, ty] = self.m;
        let det = self.determinant();
        if !det.is_finite() || det.abs() < 1e-12 {
            return None;
        }
        let ia = d / det;
        let ib = -b / det;
        let ic = -c / det;
        let id = a / det;
        Some(Transform2D {
            m: [ia, ib, ic, id, -(ia * tx + ic * ty), -(ib * tx + id * ty)],
        })
    }
}

/// CorelDRAW-compatible Bézier node continuity mode (`F10` Shape Tool).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum NodeType {
    /// Independent incoming/outgoing control handles (sharp corner).
    #[default]
    Cusp,
    /// Collinear opposite directions with independent handle lengths.
    Smooth,
    /// Collinear opposite directions with equal handle lengths.
    Symmetrical,
}

/// Cubic Bézier node storing absolute positions for anchor and handles.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BezierNode {
    pub pos: Point2,
    pub handle_in: Option<Point2>,
    pub handle_out: Option<Point2>,
    pub node_type: NodeType,
}

impl BezierNode {
    pub fn corner(pos: Point2) -> Self {
        Self {
            pos,
            handle_in: None,
            handle_out: None,
            node_type: NodeType::Cusp,
        }
    }

    pub fn transform(&mut self, t: &Transform2D) {
        self.pos = t.apply(self.pos);
        self.handle_in = self.handle_in.map(|h| t.apply(h));
        self.handle_out = self.handle_out.map(|h| t.apply(h));
    }

    /// Updates `handle_out` and enforces `Smooth` / `Symmetrical` constraints on `handle_in`.
    pub fn set_handle_out(&mut self, new_out: Option<Point2>) {
        self.handle_out = new_out;
        let Some(out_pt) = new_out else {
            return;
        };
        let dx = out_pt.x - self.pos.x;
        let dy = out_pt.y - self.pos.y;
        let len_out = (dx * dx + dy * dy).sqrt();
        if len_out <= 1e-12 {
            return;
        }
        let ux = -dx / len_out;
        let uy = -dy / len_out;

        match self.node_type {
            NodeType::Cusp => {}
            NodeType::Smooth => {
                if let Some(in_pt) = self.handle_in {
                    let len_in = self.pos.distance_to(in_pt);
                    if len_in > 1e-12 {
                        self.handle_in = Some(Point2::new(
                            self.pos.x + ux * len_in,
                            self.pos.y + uy * len_in,
                        ));
                    }
                }
            }
            NodeType::Symmetrical => {
                self.handle_in = Some(Point2::new(
                    self.pos.x + ux * len_out,
                    self.pos.y + uy * len_out,
                ));
            }
        }
    }

    /// Updates `handle_in` and enforces `Smooth` / `Symmetrical` constraints on `handle_out`.
    pub fn set_handle_in(&mut self, new_in: Option<Point2>) {
        self.handle_in = new_in;
        let Some(in_pt) = new_in else {
            return;
        };
        let dx = in_pt.x - self.pos.x;
        let dy = in_pt.y - self.pos.y;
        let len_in = (dx * dx + dy * dy).sqrt();
        if len_in <= 1e-12 {
            return;
        }
        let ux = -dx / len_in;
        let uy = -dy / len_in;

        match self.node_type {
            NodeType::Cusp => {}
            NodeType::Smooth => {
                if let Some(out_pt) = self.handle_out {
                    let len_out = self.pos.distance_to(out_pt);
                    if len_out > 1e-12 {
                        self.handle_out = Some(Point2::new(
                            self.pos.x + ux * len_out,
                            self.pos.y + uy * len_out,
                        ));
                    }
                }
            }
            NodeType::Symmetrical => {
                self.handle_out = Some(Point2::new(
                    self.pos.x + ux * len_in,
                    self.pos.y + uy * len_in,
                ));
            }
        }
    }
}

/// Single continuous open or closed Bézier subpath.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct SubPath {
    pub nodes: Vec<BezierNode>,
    pub closed: bool,
}

fn flatten_cubic_recursive(
    p0: Point2,
    p1: Point2,
    p2: Point2,
    p3: Point2,
    tol_sq: f64,
    depth: u8,
    out: &mut Vec<Point2>,
) {
    if depth >= MAX_FLATTEN_DEPTH {
        out.push(p3);
        return;
    }
    let dx = p3.x - p0.x;
    let dy = p3.y - p0.y;
    let d_sq = dx * dx + dy * dy;

    let flat = if d_sq < 1e-12 {
        p0.distance_to(p1).powi(2).max(p0.distance_to(p2).powi(2)) <= tol_sq
    } else {
        let cross1 = (p1.x - p0.x) * dy - (p1.y - p0.y) * dx;
        let cross2 = (p2.x - p0.x) * dy - (p2.y - p0.y) * dx;
        (cross1 * cross1) / d_sq <= tol_sq && (cross2 * cross2) / d_sq <= tol_sq
    };

    if flat {
        out.push(p3);
        return;
    }

    let p01 = p0.midpoint(p1);
    let p12 = p1.midpoint(p2);
    let p23 = p2.midpoint(p3);
    let p012 = p01.midpoint(p12);
    let p123 = p12.midpoint(p23);
    let p0123 = p012.midpoint(p123);

    flatten_cubic_recursive(p0, p01, p012, p0123, tol_sq, depth + 1, out);
    flatten_cubic_recursive(p0123, p123, p23, p3, tol_sq, depth + 1, out);
}

impl SubPath {
    pub fn transform(&mut self, t: &Transform2D) {
        for n in &mut self.nodes {
            n.transform(t);
        }
    }

    pub fn reverse(&mut self) {
        self.nodes.reverse();
        for n in &mut self.nodes {
            std::mem::swap(&mut n.handle_in, &mut n.handle_out);
        }
    }

    /// Adaptive De Casteljau flattening into polyline vertices (in mm).
    pub fn flatten(&self, tolerance_mm: f64) -> Vec<Point2> {
        if self.nodes.is_empty() {
            return Vec::new();
        }
        let tol = tolerance_mm.max(1e-4);
        let tol_sq = tol * tol;
        let mut pts = Vec::with_capacity(self.nodes.len() * 2);
        pts.push(self.nodes[0].pos);

        let seg_count = if self.closed {
            self.nodes.len()
        } else {
            self.nodes.len().saturating_sub(1)
        };

        for i in 0..seg_count {
            let a = &self.nodes[i];
            let b = &self.nodes[(i + 1) % self.nodes.len()];
            match (a.handle_out, b.handle_in) {
                (None, None) => pts.push(b.pos),
                (h_out, h_in) => {
                    let c1 = h_out.unwrap_or(a.pos);
                    let c2 = h_in.unwrap_or(b.pos);
                    flatten_cubic_recursive(a.pos, c1, c2, b.pos, tol_sq, 0, &mut pts);
                }
            }
        }
        pts
    }

    pub fn segment_count(&self) -> usize {
        if self.closed {
            self.nodes.len()
        } else {
            self.nodes.len().saturating_sub(1)
        }
    }

    /// Finds `(distance_mm, closest_point, t)` from `pt` to segment `seg_idx`.
    pub fn nearest_point_on_segment(
        &self,
        seg_idx: usize,
        pt: Point2,
    ) -> Option<(f64, Point2, f64)> {
        let count = self.segment_count();
        if seg_idx >= count || self.nodes.len() < 2 {
            return None;
        }
        let a = &self.nodes[seg_idx];
        let b = &self.nodes[(seg_idx + 1) % self.nodes.len()];
        match (a.handle_out, b.handle_in) {
            (None, None) => {
                let (d_sq, t) = point_to_line_dist_sq(pt, a.pos, b.pos);
                let cp = a.pos.lerp(b.pos, t);
                Some((d_sq.sqrt(), cp, t))
            }
            (h_out, h_in) => {
                let c1 = h_out.unwrap_or(a.pos);
                let c2 = h_in.unwrap_or(b.pos);
                let steps = 24usize;
                let mut best_t = 0.0;
                let mut best_d_sq = f64::INFINITY;
                for s in 0..=steps {
                    let t = s as f64 / steps as f64;
                    let p = eval_cubic(a.pos, c1, c2, b.pos, t);
                    let dx = p.x - pt.x;
                    let dy = p.y - pt.y;
                    let d_sq = dx * dx + dy * dy;
                    if d_sq < best_d_sq {
                        best_d_sq = d_sq;
                        best_t = t;
                    }
                }
                let mut lo = (best_t - 1.0 / steps as f64).max(0.0);
                let mut hi = (best_t + 1.0 / steps as f64).min(1.0);
                let phi = 0.618_033_988_749_894_9_f64;
                for _ in 0..10 {
                    let t1 = hi - phi * (hi - lo);
                    let t2 = lo + phi * (hi - lo);
                    let p1 = eval_cubic(a.pos, c1, c2, b.pos, t1);
                    let p2 = eval_cubic(a.pos, c1, c2, b.pos, t2);
                    let d1 = (p1.x - pt.x).powi(2) + (p1.y - pt.y).powi(2);
                    let d2 = (p2.x - pt.x).powi(2) + (p2.y - pt.y).powi(2);
                    if d1 < d2 {
                        hi = t2;
                    } else {
                        lo = t1;
                    }
                }
                let t = 0.5 * (lo + hi);
                let cp = eval_cubic(a.pos, c1, c2, b.pos, t);
                Some((cp.distance_to(pt), cp, t))
            }
        }
    }

    /// Even-odd ray-casting test on closed subpaths.
    pub fn contains_point_even_odd(&self, pt: Point2, tol_mm: f64) -> bool {
        if !self.closed {
            return false;
        }
        let pts = self.flatten(tol_mm);
        point_in_ring_even_odd(pt, &pts)
    }
}

/// Evaluates a cubic Bézier curve at `t in [0, 1]`.
#[inline]
pub fn eval_cubic(p0: Point2, c1: Point2, c2: Point2, p3: Point2, t: f64) -> Point2 {
    let u = 1.0 - t;
    let uu = u * u;
    let tt = t * t;
    let w0 = uu * u;
    let w1 = 3.0 * uu * t;
    let w2 = 3.0 * u * tt;
    let w3 = tt * t;
    Point2::new(
        w0 * p0.x + w1 * c1.x + w2 * c2.x + w3 * p3.x,
        w0 * p0.y + w1 * c1.y + w2 * c2.y + w3 * p3.y,
    )
}

#[inline]
fn point_to_line_dist_sq(pt: Point2, a: Point2, b: Point2) -> (f64, f64) {
    let vx = b.x - a.x;
    let vy = b.y - a.y;
    let len_sq = vx * vx + vy * vy;
    if len_sq <= 1e-18 {
        let dx = pt.x - a.x;
        let dy = pt.y - a.y;
        return (dx * dx + dy * dy, 0.0);
    }
    let t = (((pt.x - a.x) * vx + (pt.y - a.y) * vy) / len_sq).clamp(0.0, 1.0);
    let px = a.x + vx * t;
    let py = a.y + vy * t;
    let dx = pt.x - px;
    let dy = pt.y - py;
    (dx * dx + dy * dy, t)
}

fn point_in_ring_even_odd(pt: Point2, ring: &[Point2]) -> bool {
    if ring.len() < 3 {
        return false;
    }
    let mut inside = false;
    let mut j = ring.len() - 1;
    for (i, pi) in ring.iter().enumerate() {
        let pj = &ring[j];
        let crosses = (pi.y > pt.y) != (pj.y > pt.y);
        if crosses {
            let x_int = pj.x + (pt.y - pj.y) * (pi.x - pj.x) / (pi.y - pj.y);
            if pt.x < x_int {
                inside = !inside;
            }
        }
        j = i;
    }
    inside
}

/// Canonical multi-subpath 2D vector path.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Path2D {
    pub subpaths: Vec<SubPath>,
}

impl Path2D {
    pub fn line(a: Point2, b: Point2) -> Self {
        Self {
            subpaths: vec![SubPath {
                nodes: vec![BezierNode::corner(a), BezierNode::corner(b)],
                closed: false,
            }],
        }
    }

    pub fn polyline(points: &[Point2], closed: bool) -> Result<Self> {
        if points.len() < 2 {
            return Err(CadError::InvalidGeometry(
                "polyline requires at least 2 points".to_string(),
            ));
        }
        let nodes = points.iter().copied().map(BezierNode::corner).collect();
        Ok(Self {
            subpaths: vec![SubPath { nodes, closed }],
        })
    }

    /// Creates a rectangle with optional rounded corners (validating `r <= min(w, h) / 2`).
    pub fn rectangle(x: f64, y: f64, w: f64, h: f64, corner_radius_mm: f64) -> Result<Self> {
        if !w.is_finite() || !h.is_finite() || w <= 0.0 || h <= 0.0 {
            return Err(CadError::InvalidGeometry(
                "rectangle width and height must be positive".to_string(),
            ));
        }
        if !corner_radius_mm.is_finite() || corner_radius_mm < 0.0 {
            return Err(CadError::InvalidGeometry(
                "corner radius cannot be negative".to_string(),
            ));
        }
        let max_r = w.min(h) * 0.5;
        if corner_radius_mm > max_r + 1e-9 {
            return Err(CadError::InvalidGeometry(format!(
                "corner_radius_mm ({corner_radius_mm}) exceeds half of min dimension ({max_r})"
            )));
        }

        if corner_radius_mm <= 1e-9 {
            return Self::polyline(
                &[
                    Point2::new(x, y),
                    Point2::new(x + w, y),
                    Point2::new(x + w, y + h),
                    Point2::new(x, y + h),
                ],
                true,
            );
        }

        let r = corner_radius_mm.min(max_r);
        let k = r * KAPPA;
        let nodes = vec![
            BezierNode {
                pos: Point2::new(x + r, y),
                handle_in: Some(Point2::new(x + r - k, y)),
                handle_out: None,
                node_type: NodeType::Smooth,
            },
            BezierNode {
                pos: Point2::new(x + w - r, y),
                handle_in: None,
                handle_out: Some(Point2::new(x + w - r + k, y)),
                node_type: NodeType::Smooth,
            },
            BezierNode {
                pos: Point2::new(x + w, y + r),
                handle_in: Some(Point2::new(x + w, y + r - k)),
                handle_out: None,
                node_type: NodeType::Smooth,
            },
            BezierNode {
                pos: Point2::new(x + w, y + h - r),
                handle_in: None,
                handle_out: Some(Point2::new(x + w, y + h - r + k)),
                node_type: NodeType::Smooth,
            },
            BezierNode {
                pos: Point2::new(x + w - r, y + h),
                handle_in: Some(Point2::new(x + w - r + k, y + h)),
                handle_out: None,
                node_type: NodeType::Smooth,
            },
            BezierNode {
                pos: Point2::new(x + r, y + h),
                handle_in: None,
                handle_out: Some(Point2::new(x + r - k, y + h)),
                node_type: NodeType::Smooth,
            },
            BezierNode {
                pos: Point2::new(x, y + h - r),
                handle_in: Some(Point2::new(x, y + h - r + k)),
                handle_out: None,
                node_type: NodeType::Smooth,
            },
            BezierNode {
                pos: Point2::new(x, y + r),
                handle_in: None,
                handle_out: Some(Point2::new(x, y + r - k)),
                node_type: NodeType::Smooth,
            },
        ];

        Ok(Self {
            subpaths: vec![SubPath {
                nodes,
                closed: true,
            }],
        })
    }

    /// Creates a 4-node cubic Bézier ellipse centered at `(cx, cy)`.
    pub fn ellipse(cx: f64, cy: f64, rx: f64, ry: f64) -> Result<Self> {
        if !rx.is_finite() || !ry.is_finite() || rx <= 0.0 || ry <= 0.0 {
            return Err(CadError::InvalidGeometry(
                "ellipse radii must be positive".to_string(),
            ));
        }
        let kx = rx * KAPPA;
        let ky = ry * KAPPA;
        let nodes = vec![
            BezierNode {
                pos: Point2::new(cx + rx, cy),
                handle_in: Some(Point2::new(cx + rx, cy - ky)),
                handle_out: Some(Point2::new(cx + rx, cy + ky)),
                node_type: NodeType::Symmetrical,
            },
            BezierNode {
                pos: Point2::new(cx, cy + ry),
                handle_in: Some(Point2::new(cx + kx, cy + ry)),
                handle_out: Some(Point2::new(cx - kx, cy + ry)),
                node_type: NodeType::Symmetrical,
            },
            BezierNode {
                pos: Point2::new(cx - rx, cy),
                handle_in: Some(Point2::new(cx - rx, cy + ky)),
                handle_out: Some(Point2::new(cx - rx, cy - ky)),
                node_type: NodeType::Symmetrical,
            },
            BezierNode {
                pos: Point2::new(cx, cy - ry),
                handle_in: Some(Point2::new(cx - kx, cy - ry)),
                handle_out: Some(Point2::new(cx + kx, cy - ry)),
                node_type: NodeType::Symmetrical,
            },
        ];
        Ok(Self {
            subpaths: vec![SubPath {
                nodes,
                closed: true,
            }],
        })
    }

    /// Creates a regular polygon with `sides >= 3`.
    pub fn regular_polygon(cx: f64, cy: f64, radius: f64, sides: usize) -> Result<Self> {
        if sides < 3 || !radius.is_finite() || radius <= 0.0 {
            return Err(CadError::InvalidGeometry(
                "regular polygon requires sides >= 3 and radius > 0".to_string(),
            ));
        }
        let pts: Vec<Point2> = (0..sides)
            .map(|i| {
                let angle = (i as f64 / sides as f64) * TAU - std::f64::consts::FRAC_PI_2;
                Point2::new(cx + radius * angle.cos(), cy + radius * angle.sin())
            })
            .collect();
        Self::polyline(&pts, true)
    }

    pub fn transform(&mut self, t: &Transform2D) {
        for sp in &mut self.subpaths {
            sp.transform(t);
        }
    }

    pub fn reverse(&mut self) {
        for sp in &mut self.subpaths {
            sp.reverse();
        }
    }

    pub fn flatten(&self, tolerance_mm: f64) -> Vec<(Vec<Point2>, bool)> {
        self.subpaths
            .iter()
            .map(|sp| (sp.flatten(tolerance_mm), sp.closed))
            .collect()
    }

    pub fn bbox(&self, tolerance_mm: f64) -> Option<BBox2> {
        let mut combined: Option<BBox2> = None;
        for sp in &self.subpaths {
            let pts = sp.flatten(tolerance_mm);
            if let Some(bb) = BBox2::from_points(&pts) {
                combined = Some(match combined {
                    Some(cur) => cur.union(bb),
                    None => bb,
                });
            }
        }
        combined
    }

    pub fn is_all_closed(&self) -> bool {
        !self.subpaths.is_empty() && self.subpaths.iter().all(|sp| sp.closed)
    }

    /// Finds the closest segment across all subpaths: `(subpath_idx, seg_idx, dist_mm, closest_pt, t)`.
    pub fn nearest_segment(&self, pt: Point2) -> Option<(usize, usize, f64, Point2, f64)> {
        let mut best: Option<(usize, usize, f64, Point2, f64)> = None;
        for (sp_idx, sp) in self.subpaths.iter().enumerate() {
            for seg_idx in 0..sp.segment_count() {
                if let Some((d, cp, t)) = sp.nearest_point_on_segment(seg_idx, pt) {
                    if best.map(|b| d < b.2).unwrap_or(true) {
                        best = Some((sp_idx, seg_idx, d, cp, t));
                    }
                }
            }
        }
        best
    }

    /// Real geometric hit-test: checks contour stroke (`edge_tol_mm`) first, then even-odd closed interior.
    /// Returns `Some((on_edge, edge_distance_mm))`.
    pub fn hit_test(&self, pt: Point2, edge_tol_mm: f64) -> Option<(bool, f64)> {
        let mut min_edge = f64::INFINITY;
        for sp in &self.subpaths {
            let flat = sp.flatten(0.25);
            if flat.len() < 2 {
                continue;
            }
            for w in flat.windows(2) {
                let (d_sq, _) = point_to_line_dist_sq(pt, w[0], w[1]);
                min_edge = min_edge.min(d_sq.sqrt());
            }
            if sp.closed && flat.len() >= 2 {
                let (d_sq, _) = point_to_line_dist_sq(pt, flat[flat.len() - 1], flat[0]);
                min_edge = min_edge.min(d_sq.sqrt());
            }
        }
        if min_edge <= edge_tol_mm {
            return Some((true, min_edge));
        }

        // Parity across closed subpaths naturally leaves compound holes transparent.
        let mut inside = false;
        for sp in &self.subpaths {
            if sp.contains_point_even_odd(pt, 0.25) {
                inside = !inside;
            }
        }
        if inside {
            Some((false, min_edge))
        } else {
            None
        }
    }
}
