//! Curvas **B-Spline** cúbicas uniformes por pontos de controle (CVs), à moda da ferramenta
//! *B-Spline* do CorelDRAW (*clean-room*).
//!
//! - A curva **tangencia o polígono de controle** sem passar pelos CVs internos *flutuantes*.
//! - CV **ancorado** (`clamped`): nas pontas de uma curva aberta a curva começa/termina
//!   exatamente nele, tangente ao primeiro/último lado do polígono (ponto fantasma refletido);
//!   em CVs internos (ou em curvas fechadas) a curva passa por ele (multiplicidade 3).
//! - A conversão para Bézier é **exata** (cada vão uniforme vira um cúbico), então a curva é
//!   C2 em todos os vãos e qualquer transformação afim pode ser aplicada aos próprios CVs.

use crate::corners::linear_min_scale;
use crate::geometry::{
    BezierNode, CadError, NodeType, Path2D, Point2, Result, SubPath, Transform2D,
};
use serde::{Deserialize, Serialize};

/// Mínimo de CVs para uma B-Spline aberta.
pub const BSPLINE_MIN_OPEN_CVS: usize = 2;
/// Mínimo de CVs para fechar uma B-Spline.
pub const BSPLINE_MIN_CLOSED_CVS: usize = 3;
/// Limite de CVs por curva (proteção contra entrada patológica).
pub const BSPLINE_MAX_CVS: usize = 4096;

const EPS: f64 = 1e-9;

/// Ponto de controle de uma B-Spline.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BSplineCv {
    pub pos: Point2,
    /// `true` = ancorado na curva; `false` = flutuante (puxa a curva sem tocá-la).
    #[serde(default)]
    pub clamped: bool,
}

impl BSplineCv {
    pub const fn floating(pos: Point2) -> Self {
        Self {
            pos,
            clamped: false,
        }
    }

    pub const fn clamped(pos: Point2) -> Self {
        Self { pos, clamped: true }
    }
}

/// Meta paramétrica viva de uma B-Spline (`EntitySourceMeta::BSpline`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BSplineMeta {
    pub control_points: Vec<BSplineCv>,
    pub closed: bool,
}

/// Lado da B-Spline aberta por onde ela é continuada.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BSplineEnd {
    Start,
    End,
}

fn mix(points: &[(Point2, f64)]) -> Point2 {
    let mut x = 0.0;
    let mut y = 0.0;
    for (p, w) in points {
        x += p.x * w;
        y += p.y * w;
    }
    Point2::new(x, y)
}

fn reflect(about: Point2, p: Point2) -> Point2 {
    Point2::new(2.0 * about.x - p.x, 2.0 * about.y - p.y)
}

fn validate(cvs: &[BSplineCv], closed: bool) -> Result<()> {
    let min = if closed {
        BSPLINE_MIN_CLOSED_CVS
    } else {
        BSPLINE_MIN_OPEN_CVS
    };
    if cvs.len() < min {
        return Err(CadError::InvalidGeometry(format!(
            "B-Spline {} exige ao menos {min} pontos de controle",
            if closed { "fechada" } else { "aberta" }
        )));
    }
    if cvs.len() > BSPLINE_MAX_CVS {
        return Err(CadError::InvalidGeometry(format!(
            "B-Spline limitada a {BSPLINE_MAX_CVS} pontos de controle"
        )));
    }
    if cvs
        .iter()
        .any(|c| !c.pos.x.is_finite() || !c.pos.y.is_finite())
    {
        return Err(CadError::InvalidGeometry(
            "pontos de controle devem ser finitos".into(),
        ));
    }
    let first = cvs[0].pos;
    if cvs.iter().all(|c| c.pos.distance_to(first) < 1e-6) {
        return Err(CadError::InvalidGeometry(
            "pontos de controle coincidentes".into(),
        ));
    }
    Ok(())
}

/// Sequência de controle efetiva (CVs ancorados internos triplicados + fantasmas nas pontas).
fn expanded_sequence(cvs: &[BSplineCv], closed: bool) -> Vec<Point2> {
    let n = cvs.len();
    let mut q: Vec<Point2> = Vec::with_capacity(n * 3 + 2);
    for (i, cv) in cvs.iter().enumerate() {
        let interior = closed || (i > 0 && i + 1 < n);
        let reps = if cv.clamped && interior { 3 } else { 1 };
        for _ in 0..reps {
            q.push(cv.pos);
        }
    }
    if closed {
        return q;
    }
    let first_neighbor = |q: &[Point2]| q.iter().copied().find(|p| p.distance_to(q[0]) > EPS);
    let last_neighbor = |q: &[Point2]| {
        let last = q[q.len() - 1];
        q.iter().rev().copied().find(|p| p.distance_to(last) > EPS)
    };
    let mut clamp_start = cvs[0].clamped;
    let mut clamp_end = cvs[n - 1].clamped;
    // Poucos pontos efetivos: ancora as pontas para garantir ao menos um vão.
    if q.len() + usize::from(clamp_start) + usize::from(clamp_end) < 4 {
        clamp_start = true;
        clamp_end = true;
    }
    if clamp_start {
        if let Some(nb) = first_neighbor(&q) {
            q.insert(0, reflect(q[0], nb));
        }
    }
    if clamp_end {
        if let Some(nb) = last_neighbor(&q) {
            let last = q[q.len() - 1];
            q.push(reflect(last, nb));
        }
    }
    q
}

/// Converte um vão uniforme `(q0, q1, q2, q3)` nos 4 pontos de controle Bézier exatos.
fn span_to_bezier(q0: Point2, q1: Point2, q2: Point2, q3: Point2) -> [Point2; 4] {
    [
        mix(&[(q0, 1.0 / 6.0), (q1, 4.0 / 6.0), (q2, 1.0 / 6.0)]),
        mix(&[(q1, 2.0 / 3.0), (q2, 1.0 / 3.0)]),
        mix(&[(q1, 1.0 / 3.0), (q2, 2.0 / 3.0)]),
        mix(&[(q1, 1.0 / 6.0), (q2, 4.0 / 6.0), (q3, 1.0 / 6.0)]),
    ]
}

fn node_type_for(pos: Point2, h_in: Option<Point2>, h_out: Option<Point2>) -> NodeType {
    let (Some(a), Some(b)) = (h_in, h_out) else {
        return NodeType::Cusp;
    };
    let va = Point2::new(pos.x - a.x, pos.y - a.y);
    let vb = Point2::new(b.x - pos.x, b.y - pos.y);
    let la = va.x.hypot(va.y);
    let lb = vb.x.hypot(vb.y);
    if la < EPS || lb < EPS {
        return NodeType::Cusp;
    }
    let cross = (va.x * vb.y - va.y * vb.x) / (la * lb);
    let dotp = (va.x * vb.x + va.y * vb.y) / (la * lb);
    if cross.abs() > 1e-6 || dotp < 0.0 {
        NodeType::Cusp
    } else if (la - lb).abs() <= 1e-6 * la.max(lb).max(1.0) {
        NodeType::Symmetrical
    } else {
        NodeType::Smooth
    }
}

/// Gera a curva Bézier exata da B-Spline definida por `cvs`.
pub fn bspline_control_pts_to_path2d(cvs: &[BSplineCv], closed: bool) -> Result<Path2D> {
    validate(cvs, closed)?;
    let q = expanded_sequence(cvs, closed);
    let m = q.len();
    let spans: Vec<[Point2; 4]> = if closed {
        (0..m)
            .map(|i| span_to_bezier(q[i], q[(i + 1) % m], q[(i + 2) % m], q[(i + 3) % m]))
            .collect()
    } else {
        if m < 4 {
            return Err(CadError::InvalidGeometry(
                "B-Spline sem vãos suficientes".into(),
            ));
        }
        (0..=m - 4)
            .map(|i| span_to_bezier(q[i], q[i + 1], q[i + 2], q[i + 3]))
            .collect()
    };
    // Vãos degenerados (CV triplicado) colapsam num ponto: descartados.
    let spans: Vec<[Point2; 4]> = spans
        .into_iter()
        .filter(|s| s.iter().any(|p| p.distance_to(s[0]) > EPS))
        .collect();
    if spans.is_empty() {
        return Err(CadError::InvalidGeometry("B-Spline degenerada".into()));
    }

    let clean = |h: Point2, p: Point2| (h.distance_to(p) > EPS).then_some(h);
    let mut nodes: Vec<BezierNode> = Vec::with_capacity(spans.len() + 1);
    nodes.push(BezierNode {
        pos: spans[0][0],
        handle_in: None,
        handle_out: clean(spans[0][1], spans[0][0]),
        node_type: NodeType::Cusp,
    });
    for (k, s) in spans.iter().enumerate() {
        let next_out = spans.get(k + 1).map(|n| n[1]);
        if closed && k + 1 == spans.len() {
            nodes[0].handle_in = clean(s[2], s[3]);
            break;
        }
        nodes.push(BezierNode {
            pos: s[3],
            handle_in: clean(s[2], s[3]),
            handle_out: next_out.and_then(|h| clean(h, s[3])),
            node_type: NodeType::Cusp,
        });
    }
    for nd in &mut nodes {
        nd.node_type = node_type_for(nd.pos, nd.handle_in, nd.handle_out);
    }
    if !closed {
        if let Some(first) = nodes.first_mut() {
            first.node_type = NodeType::Cusp;
        }
        if let Some(last) = nodes.last_mut() {
            last.node_type = NodeType::Cusp;
        }
    }
    Ok(Path2D {
        subpaths: vec![SubPath { nodes, closed }],
    })
}

impl BSplineMeta {
    /// Cria e valida a meta.
    pub fn new(control_points: Vec<BSplineCv>, closed: bool) -> Result<Self> {
        validate(&control_points, closed)?;
        Ok(Self {
            control_points,
            closed,
        })
    }

    pub fn build_path(&self) -> Result<Path2D> {
        bspline_control_pts_to_path2d(&self.control_points, self.closed)
    }

    /// Transformação afim exata (aplicada aos CVs). Retorna a escala para raios de canto.
    pub(crate) fn apply_transform(&mut self, t: &Transform2D) -> Option<f64> {
        if t.determinant().abs() < 1e-12 || !t.m.iter().all(|v| v.is_finite()) {
            return None;
        }
        for cv in &mut self.control_points {
            cv.pos = t.apply(cv.pos);
        }
        Some(linear_min_scale(t))
    }

    /// Continua uma B-Spline **aberta** pela ponta indicada. `added` está na ordem em que os
    /// pontos foram lançados (afastando-se da ponta); a ordem final do caminho é preservada.
    /// A antiga ponta vira CV interno **flutuante** (continuação suave, como no desenho).
    pub fn extended(&self, end: BSplineEnd, added: &[BSplineCv]) -> Result<Self> {
        if self.closed {
            return Err(CadError::InvalidGeometry(
                "B-Spline fechada não pode ser continuada".into(),
            ));
        }
        let mut cvs = self.control_points.clone();
        match end {
            BSplineEnd::End => {
                if let (Some(old_end), false) = (cvs.last_mut(), added.is_empty()) {
                    old_end.clamped = false;
                }
                cvs.extend_from_slice(added);
            }
            BSplineEnd::Start => {
                if let (Some(old_start), false) = (cvs.first_mut(), added.is_empty()) {
                    old_start.clamped = false;
                }
                let mut prefix: Vec<BSplineCv> = added.iter().rev().copied().collect();
                prefix.extend(cvs);
                cvs = prefix;
            }
        }
        Self::new(cvs, false)
    }

    /// Insere um CV no meio do lado `idx -> idx+1` (`Numpad +`). Retorna o índice inserido.
    pub fn insert_after(&mut self, idx: usize) -> Result<usize> {
        let n = self.control_points.len();
        if idx >= n {
            return Err(CadError::InvalidGeometry(
                "ponto de controle inexistente".into(),
            ));
        }
        let (a, b) = if idx + 1 < n {
            (idx, idx + 1)
        } else if self.closed {
            (idx, 0)
        } else {
            // Último CV de curva aberta: insere antes dele.
            (idx - 1, idx)
        };
        let pa = self.control_points[a].pos;
        let pb = self.control_points[b].pos;
        let mid = BSplineCv::floating(Point2::new((pa.x + pb.x) * 0.5, (pa.y + pb.y) * 0.5));
        let at = if b == 0 { n } else { b };
        self.control_points.insert(at, mid);
        validate(&self.control_points, self.closed)?;
        Ok(at)
    }

    /// Remove o CV `idx` (`Numpad -`), respeitando o mínimo do tipo de curva.
    pub fn remove(&mut self, idx: usize) -> Result<()> {
        let min = if self.closed {
            BSPLINE_MIN_CLOSED_CVS
        } else {
            BSPLINE_MIN_OPEN_CVS
        };
        if idx >= self.control_points.len() {
            return Err(CadError::InvalidGeometry(
                "ponto de controle inexistente".into(),
            ));
        }
        if self.control_points.len() <= min {
            return Err(CadError::InvalidGeometry(format!(
                "a B-Spline precisa de ao menos {min} pontos de controle"
            )));
        }
        let removed = self.control_points.remove(idx);
        if let Err(e) = validate(&self.control_points, self.closed) {
            self.control_points.insert(idx, removed);
            return Err(e);
        }
        Ok(())
    }

    /// Alterna ancorado/flutuante do CV `idx` (`V`).
    pub fn toggle_clamped(&mut self, idx: usize) -> Result<()> {
        let cv = self
            .control_points
            .get_mut(idx)
            .ok_or_else(|| CadError::InvalidGeometry("ponto de controle inexistente".into()))?;
        cv.clamped = !cv.clamped;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pts(v: &[(f64, f64)]) -> Vec<Point2> {
        v.iter().map(|&(x, y)| Point2::new(x, y)).collect()
    }

    fn open_default(points: &[Point2]) -> Vec<BSplineCv> {
        let n = points.len();
        points
            .iter()
            .enumerate()
            .map(|(i, p)| BSplineCv {
                pos: *p,
                clamped: i == 0 || i + 1 == n,
            })
            .collect()
    }

    fn approx(a: Point2, b: Point2, tol: f64) -> bool {
        a.distance_to(b) <= tol
    }

    fn segments(path: &Path2D) -> Vec<[Point2; 4]> {
        let sp = &path.subpaths[0];
        let n = sp.nodes.len();
        let count = if sp.closed { n } else { n - 1 };
        (0..count)
            .map(|i| {
                let a = sp.nodes[i];
                let b = sp.nodes[(i + 1) % n];
                [
                    a.pos,
                    a.handle_out.unwrap_or(a.pos),
                    b.handle_in.unwrap_or(b.pos),
                    b.pos,
                ]
            })
            .collect()
    }

    #[test]
    fn bspline_clamped_passes_through_endpoints_and_remains_c2_smooth() {
        let p = pts(&[
            (0.0, 0.0),
            (20.0, 30.0),
            (50.0, -10.0),
            (80.0, 25.0),
            (100.0, 0.0),
        ]);
        let path = bspline_control_pts_to_path2d(&open_default(&p), false).expect("bspline");
        let segs = segments(&path);
        assert!(approx(segs[0][0], p[0], 1e-9), "starts on the first CV");
        assert!(
            approx(segs[segs.len() - 1][3], p[4], 1e-9),
            "ends on the last CV"
        );
        // Tangent to the control polygon at both ends.
        let d0 = Point2::new(segs[0][1].x - segs[0][0].x, segs[0][1].y - segs[0][0].y);
        let e0 = Point2::new(p[1].x - p[0].x, p[1].y - p[0].y);
        assert!((d0.x * e0.y - d0.y * e0.x).abs() < 1e-9 && d0.x * e0.x + d0.y * e0.y > 0.0);
        // Interior floating CVs are not interpolated.
        for cv in &p[1..4] {
            assert!(path.subpaths[0]
                .nodes
                .iter()
                .all(|n| n.pos.distance_to(*cv) > 1.0));
        }
        // C2: first and second derivatives match at every interior junction.
        for w in segs.windows(2) {
            let (a, b) = (w[0], w[1]);
            let d1a = Point2::new(a[3].x - a[2].x, a[3].y - a[2].y);
            let d1b = Point2::new(b[1].x - b[0].x, b[1].y - b[0].y);
            assert!(approx(d1a, d1b, 1e-9), "C1 broken");
            let d2a = Point2::new(
                a[3].x - 2.0 * a[2].x + a[1].x,
                a[3].y - 2.0 * a[2].y + a[1].y,
            );
            let d2b = Point2::new(
                b[2].x - 2.0 * b[1].x + b[0].x,
                b[2].y - 2.0 * b[1].y + b[0].y,
            );
            assert!(approx(d2a, d2b, 1e-9), "C2 broken");
        }
        for nd in &path.subpaths[0].nodes[1..path.subpaths[0].nodes.len() - 1] {
            assert_eq!(nd.node_type, NodeType::Symmetrical);
        }
    }

    #[test]
    fn bspline_extension_from_start_and_end_preserves_order() {
        let base = BSplineMeta::new(
            open_default(&pts(&[(10.0, 0.0), (20.0, 10.0), (30.0, 0.0)])),
            false,
        )
        .expect("base");
        let end_added = [
            BSplineCv::floating(Point2::new(40.0, 10.0)),
            BSplineCv::clamped(Point2::new(50.0, 0.0)),
        ];
        let ext = base.extended(BSplineEnd::End, &end_added).expect("end");
        let xs: Vec<f64> = ext.control_points.iter().map(|c| c.pos.x).collect();
        assert_eq!(xs, vec![10.0, 20.0, 30.0, 40.0, 50.0]);
        // Points placed moving away from the start: 0 then -10 -> final order -10, 0, 10, ...
        let start_added = [
            BSplineCv::floating(Point2::new(0.0, 10.0)),
            BSplineCv::clamped(Point2::new(-10.0, 0.0)),
        ];
        let ext2 = ext
            .extended(BSplineEnd::Start, &start_added)
            .expect("start");
        let xs: Vec<f64> = ext2.control_points.iter().map(|c| c.pos.x).collect();
        assert_eq!(xs, vec![-10.0, 0.0, 10.0, 20.0, 30.0, 40.0, 50.0]);
        // Former ends become smooth interior CVs; the new ends are the clamped ones.
        let clamped: Vec<bool> = ext2.control_points.iter().map(|c| c.clamped).collect();
        assert_eq!(clamped, vec![true, false, false, false, false, false, true]);
        let path = ext2.build_path().expect("path");
        let nodes = &path.subpaths[0].nodes;
        assert!(approx(nodes[0].pos, Point2::new(-10.0, 0.0), 1e-9));
        assert!(approx(
            nodes[nodes.len() - 1].pos,
            Point2::new(50.0, 0.0),
            1e-9
        ));
        let mut closed = ext2.clone();
        closed.closed = true;
        assert!(closed.extended(BSplineEnd::End, &end_added).is_err());
    }

    #[test]
    fn bspline_minimums_clamped_interior_cv_and_closed_periodic_curve() {
        assert!(BSplineMeta::new(vec![BSplineCv::clamped(Point2::new(0.0, 0.0))], false).is_err());
        let two =
            BSplineMeta::new(open_default(&pts(&[(0.0, 0.0), (30.0, 0.0)])), false).expect("2 CVs");
        let p = two.build_path().expect("line");
        assert!(approx(
            p.subpaths[0].nodes[1].pos,
            Point2::new(30.0, 0.0),
            1e-9
        ));
        assert!(BSplineMeta::new(open_default(&pts(&[(0.0, 0.0), (5.0, 5.0)])), true).is_err());

        // A clamped interior CV is interpolated (the curve touches it).
        let mut cvs = open_default(&pts(&[(0.0, 0.0), (20.0, 20.0), (40.0, 0.0)]));
        cvs[1].clamped = true;
        let p = bspline_control_pts_to_path2d(&cvs, false).expect("clamped interior");
        assert!(p.subpaths[0]
            .nodes
            .iter()
            .any(|n| approx(n.pos, Point2::new(20.0, 20.0), 1e-9)));

        // Closed with floating CVs: periodic, every node symmetrical, no node on a CV.
        let sq = pts(&[(0.0, 0.0), (40.0, 0.0), (40.0, 40.0), (0.0, 40.0)]);
        let cl: Vec<BSplineCv> = sq.iter().map(|p| BSplineCv::floating(*p)).collect();
        let mut meta = BSplineMeta::new(cl, true).expect("closed");
        let path = meta.build_path().expect("closed path");
        assert!(path.subpaths[0].closed);
        assert_eq!(path.subpaths[0].nodes.len(), 4);
        assert!(path.subpaths[0]
            .nodes
            .iter()
            .all(|n| n.node_type == NodeType::Symmetrical));

        // Insert / remove / toggle keep the minimums.
        let at = meta.insert_after(3).expect("insert");
        assert_eq!(at, 4);
        assert_eq!(meta.control_points[4].pos, Point2::new(0.0, 20.0));
        meta.remove(0).expect("remove");
        meta.remove(0).expect("remove");
        assert!(meta.remove(0).is_err(), "closed keeps 3 CVs");
        meta.toggle_clamped(1).expect("toggle");
        assert!(meta.control_points[1].clamped);

        // Affine transforms map CVs exactly.
        let t = Transform2D::rotate_deg_around(30.0, Point2::new(0.0, 0.0));
        let before = meta.build_path().expect("before");
        let mut moved = before.clone();
        moved.transform(&t);
        assert_eq!(meta.apply_transform(&t), Some(1.0));
        let after = meta.build_path().expect("after");
        for (a, b) in after.subpaths[0].nodes.iter().zip(&moved.subpaths[0].nodes) {
            assert!(approx(a.pos, b.pos, 1e-9));
        }
    }
}
