use crate::geometry::{BezierNode, CadError, Path2D, Point2, Result, SubPath};
use crate::nodes::{create_ellipse_mode, EllipseMode};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SketchPoint {
    pub id: u64,
    pub x: f64,
    pub y: f64,
    #[serde(default)]
    pub fixed: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SketchEntity {
    Line {
        id: u64,
        p1: u64,
        p2: u64,
        #[serde(default)]
        construction: bool,
    },
    Circle {
        id: u64,
        center: u64,
        radius: f64,
        #[serde(default)]
        construction: bool,
    },
    Arc {
        id: u64,
        center: u64,
        start: u64,
        end: u64,
        #[serde(default)]
        construction: bool,
    },
}

impl SketchEntity {
    pub fn id(&self) -> u64 {
        match *self {
            SketchEntity::Line { id, .. }
            | SketchEntity::Circle { id, .. }
            | SketchEntity::Arc { id, .. } => id,
        }
    }

    pub fn is_construction(&self) -> bool {
        match *self {
            SketchEntity::Line { construction, .. }
            | SketchEntity::Circle { construction, .. }
            | SketchEntity::Arc { construction, .. } => construction,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SketchVariable {
    pub name: String,
    pub value_mm: f64,
    #[serde(default)]
    pub description: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DistanceAxis {
    X,
    Y,
    Aligned,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SketchConstraint {
    Coincident {
        p1: u64,
        p2: u64,
    },
    Horizontal {
        line_id: u64,
    },
    Vertical {
        line_id: u64,
    },
    Parallel {
        l1: u64,
        l2: u64,
    },
    Perpendicular {
        l1: u64,
        l2: u64,
    },
    Concentric {
        c1: u64,
        c2: u64,
    },
    Tangent {
        line_id: u64,
        circle_id: u64,
    },
    EqualLength {
        l1: u64,
        l2: u64,
    },
    EqualRadius {
        c1: u64,
        c2: u64,
    },
    Midpoint {
        point_id: u64,
        line_id: u64,
    },
    Symmetric {
        p1: u64,
        p2: u64,
        axis_line_id: u64,
    },
    Fixed {
        point_id: u64,
    },
    DistanceXY {
        id: u64,
        p1: u64,
        p2: u64,
        axis: DistanceAxis,
        target_expr: String,
        value_mm: f64,
        #[serde(default)]
        reference_only: bool,
    },
    RadiusOrDiameter {
        id: u64,
        circle_id: u64,
        is_diameter: bool,
        target_expr: String,
        value_mm: f64,
        #[serde(default)]
        reference_only: bool,
    },
    Angle {
        id: u64,
        l1: u64,
        l2: u64,
        target_expr: String,
        value_deg: f64,
        #[serde(default)]
        reference_only: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SketchStatus {
    UnderConstrained,
    FullyConstrained,
    OverConstrained,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SketchSolveReport {
    pub status: SketchStatus,
    pub dof: usize,
    pub max_residual: f64,
    pub iterations: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParametricSketch {
    pub id: u64,
    pub name: String,
    pub points: Vec<SketchPoint>,
    pub entities: Vec<SketchEntity>,
    pub variables: Vec<SketchVariable>,
    pub constraints: Vec<SketchConstraint>,
    pub next_id: u64,
}

struct ExprParser<'a> {
    bytes: &'a [u8],
    pos: usize,
    vars: &'a [SketchVariable],
}

impl<'a> ExprParser<'a> {
    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_whitespace() {
            self.pos += 1;
        }
    }

    fn parse_expr(&mut self) -> Result<f64> {
        let mut val = self.parse_term()?;
        loop {
            self.skip_ws();
            if self.pos >= self.bytes.len() {
                break;
            }
            match self.bytes[self.pos] {
                b'+' => {
                    self.pos += 1;
                    val += self.parse_term()?;
                }
                b'-' => {
                    self.pos += 1;
                    val -= self.parse_term()?;
                }
                _ => break,
            }
        }
        Ok(val)
    }

    fn parse_term(&mut self) -> Result<f64> {
        let mut val = self.parse_factor()?;
        loop {
            self.skip_ws();
            if self.pos >= self.bytes.len() {
                break;
            }
            match self.bytes[self.pos] {
                b'*' => {
                    self.pos += 1;
                    val *= self.parse_factor()?;
                }
                b'/' => {
                    self.pos += 1;
                    let rhs = self.parse_factor()?;
                    if rhs.abs() <= 1e-12 {
                        return Err(CadError::InvalidGeometry("division by zero in expression".into()));
                    }
                    val /= rhs;
                }
                _ => break,
            }
        }
        Ok(val)
    }

    fn parse_factor(&mut self) -> Result<f64> {
        self.skip_ws();
        if self.pos >= self.bytes.len() {
            return Err(CadError::InvalidGeometry("unexpected end of expression".into()));
        }
        let ch = self.bytes[self.pos];
        if ch == b'+' {
            self.pos += 1;
            return self.parse_factor();
        }
        if ch == b'-' {
            self.pos += 1;
            return Ok(-self.parse_factor()?);
        }
        if ch == b'(' {
            self.pos += 1;
            let v = self.parse_expr()?;
            self.skip_ws();
            if self.pos >= self.bytes.len() || self.bytes[self.pos] != b')' {
                return Err(CadError::InvalidGeometry("unclosed parenthesis in expression".into()));
            }
            self.pos += 1;
            return Ok(v);
        }
        if ch.is_ascii_digit() || ch == b'.' {
            let start = self.pos;
            while self.pos < self.bytes.len()
                && (self.bytes[self.pos].is_ascii_digit()
                    || self.bytes[self.pos] == b'.'
                    || self.bytes[self.pos] == b',')
            {
                self.pos += 1;
            }
            let raw = std::str::from_utf8(&self.bytes[start..self.pos])
                .map_err(|_| CadError::InvalidGeometry("invalid UTF-8 in number".into()))?
                .replace(',', ".");
            let n: f64 = raw
                .parse()
                .map_err(|_| CadError::InvalidGeometry(format!("invalid number '{raw}'")))?;
            return Ok(n);
        }
        if ch.is_ascii_alphabetic() || ch == b'_' {
            let start = self.pos;
            while self.pos < self.bytes.len()
                && (self.bytes[self.pos].is_ascii_alphanumeric() || self.bytes[self.pos] == b'_')
            {
                self.pos += 1;
            }
            let ident = std::str::from_utf8(&self.bytes[start..self.pos])
                .map_err(|_| CadError::InvalidGeometry("invalid variable identifier".into()))?;
            if let Some(v) = self
                .vars
                .iter()
                .find(|v| v.name == ident)
                .or_else(|| self.vars.iter().find(|v| v.name.eq_ignore_ascii_case(ident)))
            {
                return Ok(v.value_mm);
            }
            return Err(CadError::InvalidGeometry(format!(
                "unknown sketch variable '{ident}'"
            )));
        }
        Err(CadError::InvalidGeometry(format!(
            "unexpected token '{}' in expression",
            ch as char
        )))
    }
}

/// Evaluates an arithmetic expression against global sketch variables (e.g. `"espessura - 0.15"`).
pub fn eval_sketch_expr(expr: &str, vars: &[SketchVariable]) -> Result<f64> {
    let trimmed = expr.trim();
    if trimmed.is_empty() {
        return Err(CadError::InvalidGeometry("empty sketch expression".into()));
    }
    let mut parser = ExprParser {
        bytes: trimmed.as_bytes(),
        pos: 0,
        vars,
    };
    let val = parser.parse_expr()?;
    parser.skip_ws();
    if parser.pos != parser.bytes.len() {
        return Err(CadError::InvalidGeometry(format!(
            "unexpected trailing characters in expression '{trimmed}'"
        )));
    }
    if !val.is_finite() {
        return Err(CadError::InvalidGeometry("non-finite expression result".into()));
    }
    Ok(val)
}

impl Default for ParametricSketch {
    fn default() -> Self {
        Self::new(1, "Esboço 01")
    }
}

impl ParametricSketch {
    pub fn new(id: u64, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
            points: Vec::new(),
            entities: Vec::new(),
            variables: Vec::new(),
            constraints: Vec::new(),
            next_id: 1,
        }
    }

    pub fn alloc_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    pub fn add_point(&mut self, x: f64, y: f64, fixed: bool) -> u64 {
        let id = self.alloc_id();
        self.points.push(SketchPoint { id, x, y, fixed });
        id
    }

    pub fn add_line(&mut self, p1: u64, p2: u64, construction: bool) -> u64 {
        let id = self.alloc_id();
        self.entities.push(SketchEntity::Line {
            id,
            p1,
            p2,
            construction,
        });
        id
    }

    pub fn add_circle(&mut self, center: u64, radius: f64, construction: bool) -> u64 {
        let id = self.alloc_id();
        self.entities.push(SketchEntity::Circle {
            id,
            center,
            radius: radius.max(0.1),
            construction,
        });
        id
    }

    pub fn add_arc(&mut self, center: u64, start: u64, end: u64, construction: bool) -> u64 {
        let id = self.alloc_id();
        self.entities.push(SketchEntity::Arc {
            id,
            center,
            start,
            end,
            construction,
        });
        id
    }

    pub fn upsert_variable(&mut self, name: impl Into<String>, value_mm: f64, description: Option<String>) {
        let name = name.into();
        if let Some(existing) = self.variables.iter_mut().find(|v| v.name == name) {
            existing.value_mm = value_mm;
            if description.is_some() {
                existing.description = description;
            }
        } else {
            self.variables.push(SketchVariable {
                name,
                value_mm,
                description,
            });
        }
    }

    /// Creates a ready-to-edit laser bracket sketch (`largura=120`, `altura=60`, `espessura=3.0`,
    /// `kerf_encaixe=0.15`) with concentric mounting holes and construction centerline.
    pub fn sample_parametric_plate(cx: f64, cy: f64) -> Self {
        let mut sk = Self::new(1, "Esboço Paramétrico 01");
        sk.upsert_variable("largura", 120.0, Some("Largura externa da placa".into()));
        sk.upsert_variable("altura", 60.0, Some("Altura externa da placa".into()));
        sk.upsert_variable("espessura", 3.0, Some("Espessura da chapa (MDF/Acrílico)".into()));
        sk.upsert_variable("kerf_encaixe", 0.15, Some("Folga de corte laser".into()));

        let x0 = cx - 60.0;
        let y0 = cy - 30.0;
        let p0 = sk.add_point(x0, y0, true);
        let p1 = sk.add_point(x0 + 120.0, y0, false);
        let p2 = sk.add_point(x0 + 120.0, y0 + 60.0, false);
        let p3 = sk.add_point(x0, y0 + 60.0, false);

        let l_top = sk.add_line(p0, p1, false);
        let l_right = sk.add_line(p1, p2, false);
        let l_bot = sk.add_line(p2, p3, false);
        let l_left = sk.add_line(p3, p0, false);

        // Construction axis line
        let c_top = sk.add_point(cx, y0, false);
        let c_bot = sk.add_point(cx, y0 + 60.0, false);
        let _axis = sk.add_line(c_top, c_bot, true);
        sk.constraints.push(SketchConstraint::Midpoint {
            point_id: c_top,
            line_id: l_top,
        });
        sk.constraints.push(SketchConstraint::Midpoint {
            point_id: c_bot,
            line_id: l_bot,
        });

        // Holes linked with EqualRadius and centered vertically
        let h1_c = sk.add_point(x0 + 25.0, cy, false);
        let h2_c = sk.add_point(x0 + 95.0, cy, false);
        let c1 = sk.add_circle(h1_c, 4.0, false);
        let c2 = sk.add_circle(h2_c, 4.0, false);

        sk.constraints.push(SketchConstraint::Horizontal { line_id: l_top });
        sk.constraints.push(SketchConstraint::Vertical { line_id: l_right });
        sk.constraints.push(SketchConstraint::Horizontal { line_id: l_bot });
        sk.constraints.push(SketchConstraint::Vertical { line_id: l_left });
        sk.constraints.push(SketchConstraint::EqualRadius { c1, c2 });

        let d1 = sk.alloc_id();
        sk.constraints.push(SketchConstraint::DistanceXY {
            id: d1,
            p1: p0,
            p2: p1,
            axis: DistanceAxis::X,
            target_expr: "largura".into(),
            value_mm: 120.0,
            reference_only: false,
        });
        let d2 = sk.alloc_id();
        sk.constraints.push(SketchConstraint::DistanceXY {
            id: d2,
            p1,
            p2,
            axis: DistanceAxis::Y,
            target_expr: "altura".into(),
            value_mm: 60.0,
            reference_only: false,
        });
        let d3 = sk.alloc_id();
        sk.constraints.push(SketchConstraint::RadiusOrDiameter {
            id: d3,
            circle_id: c1,
            is_diameter: true,
            target_expr: "espessura * 2 + 2".into(),
            value_mm: 8.0,
            reference_only: false,
        });
        let _ = solve_sketch(&mut sk);
        sk
    }

    /// Converts all sketch entities into BeeWorks `Path2D` entries tagged `(path, is_construction, label)`.
    pub fn to_document_paths(&self) -> Vec<(Path2D, bool, String)> {
        let pt_map: HashMap<u64, Point2> = self
            .points
            .iter()
            .map(|p| (p.id, Point2::new(p.x, p.y)))
            .collect();

        let mut out: Vec<(Path2D, bool, String)> = Vec::new();
        let mut real_lines: Vec<(u64, u64, u64)> = Vec::new();

        for ent in &self.entities {
            match *ent {
                SketchEntity::Line {
                    id,
                    p1,
                    p2,
                    construction,
                } => {
                    if construction {
                        if let (Some(&a), Some(&b)) = (pt_map.get(&p1), pt_map.get(&p2)) {
                            out.push((Path2D::line(a, b), true, format!("Construção L{id}")));
                        }
                    } else {
                        real_lines.push((id, p1, p2));
                    }
                }
                SketchEntity::Circle {
                    id,
                    center,
                    radius,
                    construction,
                } => {
                    if let Some(&c) = pt_map.get(&center) {
                        if let Ok(path) = Path2D::ellipse(c.x, c.y, radius.max(0.1), radius.max(0.1)) {
                            let label = if construction {
                                format!("Construção C{id}")
                            } else {
                                format!("Esboço C{id}")
                            };
                            out.push((path, construction, label));
                        }
                    }
                }
                SketchEntity::Arc {
                    id,
                    center,
                    start,
                    end,
                    construction,
                } => {
                    if let (Some(&c), Some(&s), Some(&e)) =
                        (pt_map.get(&center), pt_map.get(&start), pt_map.get(&end))
                    {
                        let r = c.distance_to(s).max(0.1);
                        let a0 = (s.y - c.y).atan2(s.x - c.x).to_degrees();
                        let a1 = (e.y - c.y).atan2(e.x - c.x).to_degrees();
                        if let Ok(path) = create_ellipse_mode(c.x, c.y, r, r, a0, a1, EllipseMode::Arc) {
                            let label = if construction {
                                format!("Construção A{id}")
                            } else {
                                format!("Esboço A{id}")
                            };
                            out.push((path, construction, label));
                        }
                    }
                }
            }
        }

        // Chain connected real lines into closed/open polylines when endpoints meet.
        let mut used = vec![false; real_lines.len()];
        let mut poly_idx = 1usize;
        for start_i in 0..real_lines.len() {
            if used[start_i] {
                continue;
            }
            used[start_i] = true;
            let (_, p1, p2) = real_lines[start_i];
            let mut chain_pts: Vec<u64> = vec![p1, p2];
            loop {
                let tail = *chain_pts.last().unwrap();
                if chain_pts.len() >= 3 && tail == chain_pts[0] {
                    break;
                }
                let mut found = None;
                for (j, &(_, a, b)) in real_lines.iter().enumerate() {
                    if used[j] {
                        continue;
                    }
                    if a == tail {
                        found = Some((j, b));
                        break;
                    } else if b == tail {
                        found = Some((j, a));
                        break;
                    }
                }
                if let Some((j, next_pt)) = found {
                    used[j] = true;
                    chain_pts.push(next_pt);
                } else {
                    break;
                }
            }
            let closed = chain_pts.len() >= 4 && chain_pts.first() == chain_pts.last();
            if closed {
                chain_pts.pop();
            }
            let pts: Vec<Point2> = chain_pts
                .iter()
                .filter_map(|pid| pt_map.get(pid).copied())
                .collect();
            if pts.len() >= 2 {
                let nodes = pts.into_iter().map(BezierNode::corner).collect::<Vec<_>>();
                let path = Path2D {
                    subpaths: vec![SubPath { nodes, closed }],
                };
                out.push((path, false, format!("Esboço Perfil {poly_idx}")));
                poly_idx += 1;
            }
        }

        out
    }
}

struct SolverState {
    pt_idx: HashMap<u64, usize>,
    line_pts: HashMap<u64, (u64, u64)>,
    circle_info: HashMap<u64, (u64, usize)>,
    free_vars: Vec<FreeVar>,
    dist_signs: HashMap<u64, f64>,
}

enum FreeVar {
    PointX(usize),
    PointY(usize),
    CircleRadius(usize),
}

fn eval_residuals(
    q: &[f64],
    sketch: &ParametricSketch,
    st: &SolverState,
) -> Vec<f64> {
    let mut pts: Vec<(f64, f64)> = sketch.points.iter().map(|p| (p.x, p.y)).collect();
    let mut radii: Vec<f64> = sketch
        .entities
        .iter()
        .map(|e| match *e {
            SketchEntity::Circle { radius, .. } => radius,
            _ => 0.0,
        })
        .collect();

    for (vi, fv) in st.free_vars.iter().enumerate() {
        match *fv {
            FreeVar::PointX(pi) => pts[pi].0 = q[vi],
            FreeVar::PointY(pi) => pts[pi].1 = q[vi],
            FreeVar::CircleRadius(ei) => radii[ei] = q[vi].max(0.05),
        }
    }

    let get_pt = |id: u64| -> Option<(f64, f64)> {
        st.pt_idx.get(&id).map(|&idx| pts[idx])
    };
    let get_line = |lid: u64| -> Option<((f64, f64), (f64, f64))> {
        let (p1, p2) = st.line_pts.get(&lid)?;
        Some((get_pt(*p1)?, get_pt(*p2)?))
    };
    let get_circle = |cid: u64| -> Option<((f64, f64), f64)> {
        let &(center_id, ent_idx) = st.circle_info.get(&cid)?;
        Some((get_pt(center_id)?, radii[ent_idx]))
    };

    let mut res = Vec::new();
    for c in &sketch.constraints {
        match *c {
            SketchConstraint::Coincident { p1, p2 } => {
                if let (Some(a), Some(b)) = (get_pt(p1), get_pt(p2)) {
                    res.push(a.0 - b.0);
                    res.push(a.1 - b.1);
                }
            }
            SketchConstraint::Horizontal { line_id } => {
                if let Some((a, b)) = get_line(line_id) {
                    res.push(b.1 - a.1);
                }
            }
            SketchConstraint::Vertical { line_id } => {
                if let Some((a, b)) = get_line(line_id) {
                    res.push(b.0 - a.0);
                }
            }
            SketchConstraint::Parallel { l1, l2 } => {
                if let (Some((a1, a2)), Some((b1, b2))) = (get_line(l1), get_line(l2)) {
                    let dx1 = a2.0 - a1.0;
                    let dy1 = a2.1 - a1.1;
                    let dx2 = b2.0 - b1.0;
                    let dy2 = b2.1 - b1.1;
                    let l_a = dx1.hypot(dy1).max(1e-6);
                    let l_b = dx2.hypot(dy2).max(1e-6);
                    res.push(((dx1 / l_a) * (dy2 / l_b) - (dy1 / l_a) * (dx2 / l_b)) * 20.0);
                }
            }
            SketchConstraint::Perpendicular { l1, l2 } => {
                if let (Some((a1, a2)), Some((b1, b2))) = (get_line(l1), get_line(l2)) {
                    let dx1 = a2.0 - a1.0;
                    let dy1 = a2.1 - a1.1;
                    let dx2 = b2.0 - b1.0;
                    let dy2 = b2.1 - b1.1;
                    let l_a = dx1.hypot(dy1).max(1e-6);
                    let l_b = dx2.hypot(dy2).max(1e-6);
                    res.push(((dx1 / l_a) * (dx2 / l_b) + (dy1 / l_a) * (dy2 / l_b)) * 20.0);
                }
            }
            SketchConstraint::Concentric { c1, c2 } => {
                if let (Some((a, _)), Some((b, _))) = (get_circle(c1), get_circle(c2)) {
                    res.push(a.0 - b.0);
                    res.push(a.1 - b.1);
                }
            }
            SketchConstraint::Tangent { line_id, circle_id } => {
                if let (Some((p1, p2)), Some((c, r))) = (get_line(line_id), get_circle(circle_id)) {
                    let dx = p2.0 - p1.0;
                    let dy = p2.1 - p1.1;
                    let len = dx.hypot(dy).max(1e-6);
                    let dist = ((c.0 - p1.0) * dy - (c.1 - p1.1) * dx).abs() / len;
                    res.push(dist - r);
                }
            }
            SketchConstraint::EqualLength { l1, l2 } => {
                if let (Some((a1, a2)), Some((b1, b2))) = (get_line(l1), get_line(l2)) {
                    let len1 = (a2.0 - a1.0).hypot(a2.1 - a1.1);
                    let len2 = (b2.0 - b1.0).hypot(b2.1 - b1.1);
                    res.push(len1 - len2);
                }
            }
            SketchConstraint::EqualRadius { c1, c2 } => {
                if let (Some((_, r1)), Some((_, r2))) = (get_circle(c1), get_circle(c2)) {
                    res.push(r1 - r2);
                }
            }
            SketchConstraint::Midpoint { point_id, line_id } => {
                if let (Some(p), Some((a, b))) = (get_pt(point_id), get_line(line_id)) {
                    res.push(p.0 - 0.5 * (a.0 + b.0));
                    res.push(p.1 - 0.5 * (a.1 + b.1));
                }
            }
            SketchConstraint::Symmetric {
                p1,
                p2,
                axis_line_id,
            } => {
                if let (Some(a), Some(b), Some((l1, l2))) =
                    (get_pt(p1), get_pt(p2), get_line(axis_line_id))
                {
                    let mx = 0.5 * (a.0 + b.0);
                    let my = 0.5 * (a.1 + b.1);
                    let dx = l2.0 - l1.0;
                    let dy = l2.1 - l1.1;
                    let len = dx.hypot(dy).max(1e-6);
                    res.push(((mx - l1.0) * dy - (my - l1.1) * dx) / len);
                    res.push(((b.0 - a.0) * dx + (b.1 - a.1) * dy) / len);
                }
            }
            SketchConstraint::Fixed { .. } => {}
            SketchConstraint::DistanceXY {
                id,
                p1,
                p2,
                axis,
                value_mm,
                reference_only,
                ..
            } => {
                if reference_only {
                    continue;
                }
                if let (Some(a), Some(b)) = (get_pt(p1), get_pt(p2)) {
                    let sign = *st.dist_signs.get(&id).unwrap_or(&1.0);
                    match axis {
                        DistanceAxis::X => res.push(sign * (b.0 - a.0) - value_mm),
                        DistanceAxis::Y => res.push(sign * (b.1 - a.1) - value_mm),
                        DistanceAxis::Aligned => {
                            res.push((b.0 - a.0).hypot(b.1 - a.1) - value_mm);
                        }
                    }
                }
            }
            SketchConstraint::RadiusOrDiameter {
                circle_id,
                is_diameter,
                value_mm,
                reference_only,
                ..
            } => {
                if reference_only {
                    continue;
                }
                if let Some((_, r)) = get_circle(circle_id) {
                    let measured = if is_diameter { r * 2.0 } else { r };
                    res.push(measured - value_mm);
                }
            }
            SketchConstraint::Angle {
                l1,
                l2,
                value_deg,
                reference_only,
                ..
            } => {
                if reference_only {
                    continue;
                }
                if let (Some((a1, a2)), Some((b1, b2))) = (get_line(l1), get_line(l2)) {
                    let dx1 = a2.0 - a1.0;
                    let dy1 = a2.1 - a1.1;
                    let dx2 = b2.0 - b1.0;
                    let dy2 = b2.1 - b1.1;
                    let la = dx1.hypot(dy1).max(1e-6);
                    let lb = dx2.hypot(dy2).max(1e-6);
                    let ux1 = dx1 / la;
                    let uy1 = dy1 / la;
                    let ux2 = dx2 / lb;
                    let uy2 = dy2 / lb;
                    let cross = ux1 * uy2 - uy1 * ux2;
                    let dot = ux1 * ux2 + uy1 * uy2;
                    let target = value_deg.to_radians();
                    res.push((cross * target.cos() - dot * target.sin()) * 20.0);
                }
            }
        }
    }
    res
}

fn solve_linear_system(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Option<Vec<f64>> {
    let n = b.len();
    if n == 0 {
        return Some(Vec::new());
    }
    for col in 0..n {
        let mut piv_row = col;
        let mut piv_val = a[col][col].abs();
        for (r, row) in a.iter().enumerate().skip(col + 1) {
            if row[col].abs() > piv_val {
                piv_val = row[col].abs();
                piv_row = r;
            }
        }
        if piv_val <= 1e-12 {
            return None;
        }
        if piv_row != col {
            a.swap(col, piv_row);
            b.swap(col, piv_row);
        }
        let diag = a[col][col];
        for r in (col + 1)..n {
            let factor = a[r][col] / diag;
            if factor.abs() <= 1e-15 {
                continue;
            }
            for c in col..n {
                a[r][c] -= factor * a[col][c];
            }
            b[r] -= factor * b[col];
        }
    }
    let mut x = vec![0.0; n];
    for i in (0..n).rev() {
        let mut sum = b[i];
        for c in (i + 1)..n {
            sum -= a[i][c] * x[c];
        }
        x[i] = sum / a[i][i];
    }
    Some(x)
}

fn matrix_rank(mut m: Vec<Vec<f64>>, tol: f64) -> usize {
    if m.is_empty() || m[0].is_empty() {
        return 0;
    }
    let rows = m.len();
    let cols = m[0].len();
    let mut rank = 0;
    for col in 0..cols {
        if rank >= rows {
            break;
        }
        let mut best_row = rank;
        let mut best_val = m[rank][col].abs();
        for (r, row) in m.iter().enumerate().skip(rank + 1) {
            if row[col].abs() > best_val {
                best_val = row[col].abs();
                best_row = r;
            }
        }
        if best_val <= tol {
            continue;
        }
        m.swap(rank, best_row);
        let piv = m[rank][col];
        for r in (rank + 1)..rows {
            let factor = m[r][col] / piv;
            if factor.abs() <= 1e-15 {
                continue;
            }
            for c in col..cols {
                m[r][c] -= factor * m[rank][c];
            }
        }
        rank += 1;
    }
    rank
}

/// Evaluates all variable expressions and runs the 2D Levenberg-Marquardt geometric solver.
pub fn solve_sketch(sketch: &mut ParametricSketch) -> SketchSolveReport {
    let vars_snapshot = sketch.variables.clone();
    for c in &mut sketch.constraints {
        match c {
            SketchConstraint::DistanceXY {
                target_expr,
                value_mm,
                ..
            } => {
                if let Ok(v) = eval_sketch_expr(target_expr, &vars_snapshot) {
                    *value_mm = v.abs();
                }
            }
            SketchConstraint::RadiusOrDiameter {
                target_expr,
                value_mm,
                ..
            } => {
                if let Ok(v) = eval_sketch_expr(target_expr, &vars_snapshot) {
                    *value_mm = v.max(0.1);
                }
            }
            SketchConstraint::Angle {
                target_expr,
                value_deg,
                ..
            } => {
                if let Ok(v) = eval_sketch_expr(target_expr, &vars_snapshot) {
                    *value_deg = v;
                }
            }
            _ => {}
        }
    }

    let mut fixed_ids: HashSet<u64> = sketch
        .points
        .iter()
        .filter(|p| p.fixed)
        .map(|p| p.id)
        .collect();
    for c in &sketch.constraints {
        if let SketchConstraint::Fixed { point_id } = *c {
            fixed_ids.insert(point_id);
        }
    }

    let pt_idx: HashMap<u64, usize> = sketch
        .points
        .iter()
        .enumerate()
        .map(|(i, p)| (p.id, i))
        .collect();
    let mut line_pts = HashMap::new();
    let mut circle_info = HashMap::new();

    let mut free_vars = Vec::new();
    let mut q = Vec::new();

    for (pi, p) in sketch.points.iter().enumerate() {
        if !fixed_ids.contains(&p.id) {
            free_vars.push(FreeVar::PointX(pi));
            q.push(p.x);
            free_vars.push(FreeVar::PointY(pi));
            q.push(p.y);
        }
    }
    for (ei, ent) in sketch.entities.iter().enumerate() {
        match *ent {
            SketchEntity::Line { id, p1, p2, .. } => {
                line_pts.insert(id, (p1, p2));
            }
            SketchEntity::Circle {
                id,
                center,
                radius,
                ..
            } => {
                circle_info.insert(id, (center, ei));
                free_vars.push(FreeVar::CircleRadius(ei));
                q.push(radius);
            }
            SketchEntity::Arc { .. } => {}
        }
    }

    let mut dist_signs = HashMap::new();
    for c in &sketch.constraints {
        if let SketchConstraint::DistanceXY {
            id, p1, p2, axis, ..
        } = *c
        {
            if let (Some(&i1), Some(&i2)) = (pt_idx.get(&p1), pt_idx.get(&p2)) {
                let sign = match axis {
                    DistanceAxis::X => {
                        if sketch.points[i2].x - sketch.points[i1].x >= -1e-6 {
                            1.0
                        } else {
                            -1.0
                        }
                    }
                    DistanceAxis::Y => {
                        if sketch.points[i2].y - sketch.points[i1].y >= -1e-6 {
                            1.0
                        } else {
                            -1.0
                        }
                    }
                    DistanceAxis::Aligned => 1.0,
                };
                dist_signs.insert(id, sign);
            }
        }
    }

    let st = SolverState {
        pt_idx,
        line_pts,
        circle_info,
        free_vars,
        dist_signs,
    };

    let num_vars = q.len();
    let mut lambda = 1e-3_f64;
    let mut iterations = 0usize;
    let h = 1e-6_f64;
    let mut r = eval_residuals(&q, sketch, &st);
    let mut max_res = r.iter().map(|v| v.abs()).fold(0.0_f64, f64::max);

    if num_vars > 0 && !r.is_empty() {
        for iter in 0..60 {
            iterations = iter + 1;
            if max_res < 1e-6 {
                break;
            }
            let m = r.len();
            let mut jac = vec![vec![0.0; num_vars]; m];
            for col in 0..num_vars {
                let orig = q[col];
                q[col] = orig + h;
                let r_plus = eval_residuals(&q, sketch, &st);
                q[col] = orig - h;
                let r_minus = eval_residuals(&q, sketch, &st);
                q[col] = orig;
                for row in 0..m {
                    jac[row][col] = (r_plus[row] - r_minus[row]) / (2.0 * h);
                }
            }

            let mut jtj = vec![vec![0.0; num_vars]; num_vars];
            let mut jtr = vec![0.0; num_vars];
            for row in 0..m {
                for i in 0..num_vars {
                    let ji = jac[row][i];
                    jtr[i] -= ji * r[row];
                    for j in i..num_vars {
                        let v = ji * jac[row][j];
                        jtj[i][j] += v;
                    }
                }
            }
            for i in 0..num_vars {
                for j in 0..i {
                    jtj[i][j] = jtj[j][i];
                }
                jtj[i][i] += lambda;
            }

            let cur_cost: f64 = r.iter().map(|v| v * v).sum();
            let Some(delta) = solve_linear_system(jtj, jtr) else {
                lambda *= 10.0;
                continue;
            };
            let mut cand_q = q.clone();
            for i in 0..num_vars {
                cand_q[i] += delta[i];
                if matches!(st.free_vars[i], FreeVar::CircleRadius(_)) {
                    cand_q[i] = cand_q[i].max(0.05);
                }
            }
            let cand_r = eval_residuals(&cand_q, sketch, &st);
            let cand_cost: f64 = cand_r.iter().map(|v| v * v).sum();
            if cand_cost <= cur_cost + 1e-12 {
                q = cand_q;
                r = cand_r;
                max_res = r.iter().map(|v| v.abs()).fold(0.0_f64, f64::max);
                lambda = (lambda * 0.3).max(1e-9);
                if delta.iter().map(|d| d.abs()).fold(0.0_f64, f64::max) < 1e-8 && max_res < 1e-6 {
                    break;
                }
            } else {
                lambda = (lambda * 5.0).min(1e6);
            }
        }
    }

    // Write back solved coordinates/radii
    for (vi, fv) in st.free_vars.iter().enumerate() {
        match *fv {
            FreeVar::PointX(pi) => sketch.points[pi].x = q[vi],
            FreeVar::PointY(pi) => sketch.points[pi].y = q[vi],
            FreeVar::CircleRadius(ei) => {
                if let SketchEntity::Circle { radius, .. } = &mut sketch.entities[ei] {
                    *radius = q[vi].max(0.05);
                }
            }
        }
    }

    // Final Jacobian rank for exact DOF calculation
    let final_r = eval_residuals(&q, sketch, &st);
    let m = final_r.len();
    let max_residual = final_r.iter().map(|v| v.abs()).fold(0.0_f64, f64::max);
    let rank = if num_vars > 0 && m > 0 {
        let mut jac = vec![vec![0.0; num_vars]; m];
        for col in 0..num_vars {
            let orig = q[col];
            q[col] = orig + h;
            let r_plus = eval_residuals(&q, sketch, &st);
            q[col] = orig - h;
            let r_minus = eval_residuals(&q, sketch, &st);
            q[col] = orig;
            for row in 0..m {
                jac[row][col] = (r_plus[row] - r_minus[row]) / (2.0 * h);
            }
        }
        matrix_rank(jac, 1e-5)
    } else {
        0
    };
    let dof = num_vars.saturating_sub(rank);
    let status = if max_residual > 1e-3 {
        SketchStatus::OverConstrained
    } else if dof == 0 && max_residual <= 1e-5 {
        SketchStatus::FullyConstrained
    } else {
        SketchStatus::UnderConstrained
    };

    SketchSolveReport {
        status,
        dof,
        max_residual,
        iterations,
    }
}
