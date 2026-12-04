//! Primitivas especiais (Fase 05): **Espiral** com fator de expansão contínuo, **Formas Comuns**
//! paramétricas com glifo ajustável e **Impacto** paramétrico (raios/miolo).
//!
//! Formas Comuns e Impacto vivem num [`RectangleMeta`] (caixa + referencial), então
//! mover/girar/escalar mantém o objeto editável. O **glifo** é um parâmetro 2D por tipo de forma
//! (ex.: largura da haste e da cabeça da seta) arrastável no canvas por uma alça
//! amarela/ciano (regra ZERO VERMELHO).

use crate::geometry::{
    BBox2, BezierNode, CadError, NodeType, Path2D, Point2, Result, SubPath, Transform2D,
};
use crate::nodes::CommonShapeKind;
use crate::primitives::RectangleMeta;
use serde::{Deserialize, Serialize};
use std::f64::consts::{PI, TAU};

/// Fator de expansão mínimo/máximo da Espiral Logarítmica (`EnableExpansion` 1..100).
pub const SPIRAL_EXPANSION_MIN: f64 = 1.0;
pub const SPIRAL_EXPANSION_MAX: f64 = 100.0;
/// Voltas mínima/máxima da Espiral.
pub const SPIRAL_TURNS_MIN: usize = 1;
pub const SPIRAL_TURNS_MAX: usize = 100;
/// Raios mínimo/máximo do Impacto.
pub const IMPACT_RAYS_MIN: u32 = 4;
pub const IMPACT_RAYS_MAX: u32 = 180;
/// Miolo mínimo/máximo do Impacto (% do raio externo).
pub const IMPACT_INNER_MIN_PCT: f64 = 5.0;
pub const IMPACT_INNER_MAX_PCT: f64 = 85.0;

const SEGMENTS_PER_TURN: usize = 8;

// ---------------------------------------------------------------------------
// Espiral
// ---------------------------------------------------------------------------

/// Crescimento por volta da espiral logarítmica para um fator `1..=100`.
fn spiral_growth(expansion: f64) -> f64 {
    1.0 + 4.0 * (expansion.clamp(SPIRAL_EXPANSION_MIN, SPIRAL_EXPANSION_MAX) / 100.0)
}

/// Raio normalizado `r(θ)` e derivada `dr/dθ` (0 no centro, 1 no fim da última volta).
fn spiral_radius(theta: f64, turns: f64, logarithmic: bool, expansion: f64) -> (f64, f64) {
    let total = turns * TAU;
    if !logarithmic {
        return (theta / total, 1.0 / total);
    }
    let g = spiral_growth(expansion);
    let denom = g.powf(turns) - 1.0;
    let k = g.ln() / TAU;
    let gt = g.powf(theta / TAU);
    ((gt - 1.0) / denom, k * gt / denom)
}

/// Raio normalizado da espiral na fração `frac` (0..1) do percurso (útil em testes e HUD).
pub fn spiral_radius_at_fraction(
    turns: usize,
    logarithmic: bool,
    expansion: f64,
    frac: f64,
) -> f64 {
    let turns = turns.clamp(SPIRAL_TURNS_MIN, SPIRAL_TURNS_MAX) as f64;
    spiral_radius(
        frac.clamp(0.0, 1.0) * turns * TAU,
        turns,
        logarithmic,
        expansion,
    )
    .0
}

/// Espiral contínua (Bézier suave, 8 segmentos por volta) ajustada exatamente à caixa `a..b`.
///
/// `logarithmic = false` gera a espiral Simétrica (Arquimediana); `true` a Logarítmica, cujo
/// crescimento por volta aumenta com `expansion` (`1..=100`).
pub fn create_spiral_in_box(
    a: Point2,
    b: Point2,
    turns: usize,
    logarithmic: bool,
    expansion: f64,
) -> Result<Path2D> {
    let w = (b.x - a.x).abs();
    let h = (b.y - a.y).abs();
    if !w.is_finite() || !h.is_finite() || w < 1.0 || h < 1.0 {
        return Err(CadError::InvalidGeometry(
            "espiral exige largura e altura >= 1 mm".into(),
        ));
    }
    let t = turns.clamp(SPIRAL_TURNS_MIN, SPIRAL_TURNS_MAX);
    let tf = t as f64;
    let steps = t * SEGMENTS_PER_TURN;
    let dtheta = TAU / SEGMENTS_PER_TURN as f64;
    let sample = |i: usize| {
        let theta = i as f64 * dtheta;
        let (r, dr) = spiral_radius(theta, tf, logarithmic, expansion);
        let (s, c) = theta.sin_cos();
        let p = Point2::new(r * c, r * s);
        let d = Point2::new(dr * c - r * s, dr * s + r * c);
        (p, d)
    };
    let mut nodes = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let (p, d) = sample(i);
        let k = dtheta / 3.0;
        nodes.push(BezierNode {
            pos: p,
            handle_in: (i > 0).then(|| Point2::new(p.x - d.x * k, p.y - d.y * k)),
            handle_out: (i < steps).then(|| Point2::new(p.x + d.x * k, p.y + d.y * k)),
            node_type: if i == 0 || i == steps {
                NodeType::Cusp
            } else {
                NodeType::Smooth
            },
        });
    }
    let unit = Path2D {
        subpaths: vec![SubPath {
            nodes,
            closed: false,
        }],
    };
    fit_to_box(unit, a, b)
}

/// Escala/translada `path` para que sua caixa delimitadora coincida com `a..b`.
fn fit_to_box(mut path: Path2D, a: Point2, b: Point2) -> Result<Path2D> {
    let t = fit_transform(&path, a, b)?;
    path.transform(&t);
    Ok(path)
}

/// Caixa delimitadora **exata** (extremos analíticos das cúbicas, independente de tolerância).
pub fn exact_bbox(path: &Path2D) -> Option<BBox2> {
    let mut pts: Vec<Point2> = Vec::new();
    for sp in &path.subpaths {
        let n = sp.nodes.len();
        if n == 0 {
            continue;
        }
        let seg_count = if sp.closed { n } else { n - 1 };
        pts.push(sp.nodes[0].pos);
        for i in 0..seg_count {
            let a = &sp.nodes[i];
            let b = &sp.nodes[(i + 1) % n];
            let p0 = a.pos;
            let p3 = b.pos;
            let p1 = a.handle_out.unwrap_or(p0);
            let p2 = b.handle_in.unwrap_or(p3);
            pts.push(p3);
            let eval = |t: f64| {
                let mt = 1.0 - t;
                let (w0, w1, w2, w3) =
                    (mt * mt * mt, 3.0 * mt * mt * t, 3.0 * mt * t * t, t * t * t);
                Point2::new(
                    w0 * p0.x + w1 * p1.x + w2 * p2.x + w3 * p3.x,
                    w0 * p0.y + w1 * p1.y + w2 * p2.y + w3 * p3.y,
                )
            };
            for (c0, c1, c2, c3) in [(p0.x, p1.x, p2.x, p3.x), (p0.y, p1.y, p2.y, p3.y)] {
                // B'(t)/3 = a t² + b t + c
                let qa = -c0 + 3.0 * c1 - 3.0 * c2 + c3;
                let qb = 2.0 * (c0 - 2.0 * c1 + c2);
                let qc = c1 - c0;
                let mut roots = [f64::NAN; 2];
                if qa.abs() < 1e-12 {
                    if qb.abs() > 1e-12 {
                        roots[0] = -qc / qb;
                    }
                } else {
                    let disc = qb * qb - 4.0 * qa * qc;
                    if disc >= 0.0 {
                        let sq = disc.sqrt();
                        roots = [(-qb + sq) / (2.0 * qa), (-qb - sq) / (2.0 * qa)];
                    }
                }
                for t in roots {
                    if t.is_finite() && t > 0.0 && t < 1.0 {
                        pts.push(eval(t));
                    }
                }
            }
        }
    }
    BBox2::from_points(&pts)
}

fn fit_transform(path: &Path2D, a: Point2, b: Point2) -> Result<Transform2D> {
    let bb =
        exact_bbox(path).ok_or_else(|| CadError::InvalidGeometry("forma sem extensão".into()))?;
    let (uw, uh) = (bb.width().max(1e-9), bb.height().max(1e-9));
    let min = Point2::new(a.x.min(b.x), a.y.min(b.y));
    let (w, h) = ((b.x - a.x).abs(), (b.y - a.y).abs());
    Ok(Transform2D::translate(-bb.min_x, -bb.min_y)
        .then(Transform2D::scale_around(
            w / uw,
            h / uh,
            Point2::new(0.0, 0.0),
        ))
        .then(Transform2D::translate(min.x, min.y)))
}

// ---------------------------------------------------------------------------
// Formas Comuns paramétricas
// ---------------------------------------------------------------------------

impl CommonShapeKind {
    /// Todos os tipos, na ordem da barra.
    pub const ALL: [CommonShapeKind; 6] = [
        CommonShapeKind::Arrow,
        CommonShapeKind::Heart,
        CommonShapeKind::Badge,
        CommonShapeKind::Cross,
        CommonShapeKind::HexBolt,
        CommonShapeKind::Banner,
    ];

    pub fn label(self) -> &'static str {
        match self {
            CommonShapeKind::Arrow => "Seta",
            CommonShapeKind::Heart => "Coração",
            CommonShapeKind::Badge => "Distintivo",
            CommonShapeKind::Cross => "Cruz",
            CommonShapeKind::HexBolt => "Porca Sextavada",
            CommonShapeKind::Banner => "Faixa",
        }
    }

    /// Glifo padrão (reproduz as proporções clássicas).
    pub fn default_glyph(self) -> [f64; 2] {
        match self {
            CommonShapeKind::Arrow => [0.60, 0.28],
            CommonShapeKind::Heart => [0.5, 0.25],
            CommonShapeKind::Badge => [0.15, 0.70],
            CommonShapeKind::Cross => [0.34, 0.34],
            CommonShapeKind::HexBolt => [0.44, 0.5],
            CommonShapeKind::Banner => [0.12, 0.5],
        }
    }

    /// Limita o glifo ao intervalo válido do tipo (`[min_x, max_x, min_y, max_y]`).
    pub fn glyph_bounds(self) -> [f64; 4] {
        match self {
            CommonShapeKind::Arrow => [0.10, 0.95, 0.02, 0.48],
            CommonShapeKind::Heart => [0.5, 0.5, 0.05, 0.45],
            CommonShapeKind::Badge => [0.0, 0.40, 0.30, 0.95],
            CommonShapeKind::Cross => [0.02, 0.48, 0.02, 0.48],
            CommonShapeKind::HexBolt => [0.10, 0.85, 0.5, 0.5],
            CommonShapeKind::Banner => [0.0, 0.45, 0.5, 0.5],
        }
    }

    fn clamp_glyph(self, g: [f64; 2]) -> [f64; 2] {
        let [x0, x1, y0, y1] = self.glyph_bounds();
        let gx = if g[0].is_finite() {
            g[0]
        } else {
            self.default_glyph()[0]
        };
        let gy = if g[1].is_finite() {
            g[1]
        } else {
            self.default_glyph()[1]
        };
        [gx.clamp(x0, x1), gy.clamp(y0, y1)]
    }
}

fn dedup_closed(pts: Vec<Point2>) -> Vec<Point2> {
    let mut out: Vec<Point2> = Vec::with_capacity(pts.len());
    for p in pts {
        if out.last().map(|l| l.distance_to(p) > 1e-9).unwrap_or(true) {
            out.push(p);
        }
    }
    while out.len() > 2 && out[0].distance_to(out[out.len() - 1]) <= 1e-9 {
        out.pop();
    }
    out
}

/// Geometria unitária (`[0,1]²`, y para baixo) e posição do glifo no mesmo espaço.
fn common_unit_geometry(kind: CommonShapeKind, g: [f64; 2]) -> Result<(Path2D, Point2)> {
    let p = Point2::new;
    let [gx, gy] = kind.clamp_glyph(g);
    match kind {
        CommonShapeKind::Arrow => Ok((
            Path2D::polyline(
                &[
                    p(0.0, gy),
                    p(gx, gy),
                    p(gx, 0.0),
                    p(1.0, 0.5),
                    p(gx, 1.0),
                    p(gx, 1.0 - gy),
                    p(0.0, 1.0 - gy),
                ],
                true,
            )?,
            p(gx, gy),
        )),
        CommonShapeKind::Cross => {
            let (ax, ay, bx, by) = (gx, gy, 1.0 - gx, 1.0 - gy);
            Ok((
                Path2D::polyline(
                    &[
                        p(ax, 0.0),
                        p(bx, 0.0),
                        p(bx, ay),
                        p(1.0, ay),
                        p(1.0, by),
                        p(bx, by),
                        p(bx, 1.0),
                        p(ax, 1.0),
                        p(ax, by),
                        p(0.0, by),
                        p(0.0, ay),
                        p(ax, ay),
                    ],
                    true,
                )?,
                p(ax, ay),
            ))
        }
        CommonShapeKind::Badge => {
            let ch = (gx * (0.22 / 0.15)).min(gy - 0.05).max(0.0);
            let pts = dedup_closed(vec![
                p(gx, 0.0),
                p(1.0 - gx, 0.0),
                p(1.0, ch),
                p(1.0, gy),
                p(0.5, 1.0),
                p(0.0, gy),
                p(0.0, ch),
            ]);
            Ok((Path2D::polyline(&pts, true)?, p(gx, gy)))
        }
        CommonShapeKind::Banner => {
            let pts = dedup_closed(vec![
                p(0.0, 0.0),
                p(1.0, 0.0),
                p(1.0 - gx, 0.5),
                p(1.0, 1.0),
                p(0.0, 1.0),
                p(gx, 0.5),
            ]);
            Ok((Path2D::polyline(&pts, true)?, p(gx, 0.5)))
        }
        CommonShapeKind::HexBolt => {
            let outer = Path2D::regular_polygon(0.5, 0.5, 0.5, 6)?;
            let inradius = 0.5 * (PI / 6.0).cos();
            let hole_r = gx * inradius;
            let inner = Path2D::ellipse(0.5, 0.5, hole_r, hole_r)?;
            Ok((
                Path2D {
                    subpaths: outer.subpaths.into_iter().chain(inner.subpaths).collect(),
                },
                p(0.5 + hole_r, 0.5),
            ))
        }
        CommonShapeKind::Heart => {
            let c = p(0.5, gy);
            let tip = p(0.5, 1.0);
            let r = p(1.0, 0.30);
            let l = p(0.0, 0.30);
            let node = |pos: Point2, hin: Point2, hout: Point2, t: NodeType| BezierNode {
                pos,
                handle_in: Some(hin),
                handle_out: Some(hout),
                node_type: t,
            };
            let nodes = vec![
                node(c, p(0.45, -0.10), p(0.55, -0.10), NodeType::Cusp),
                node(r, p(1.0, -0.10), p(1.0, 0.60), NodeType::Smooth),
                node(tip, p(0.62, 0.78), p(0.38, 0.78), NodeType::Cusp),
                node(l, p(0.0, 0.60), p(0.0, -0.10), NodeType::Smooth),
            ];
            Ok((
                Path2D {
                    subpaths: vec![SubPath {
                        nodes,
                        closed: true,
                    }],
                },
                c,
            ))
        }
    }
}

/// Meta viva de uma Forma Comum (`EntitySourceMeta::CommonShape`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CommonShapeMeta {
    pub kind: CommonShapeKind,
    /// Parâmetros do glifo (normalizados na caixa, semântica por tipo).
    pub glyph: [f64; 2],
    /// Caixa local (`0..width × 0..height`) + referencial.
    pub rect: RectangleMeta,
}

impl CommonShapeMeta {
    /// Forma comum preenchendo a caixa alinhada `a..b` com o glifo padrão.
    pub fn in_box(a: Point2, b: Point2, kind: CommonShapeKind) -> Result<Self> {
        let min = Point2::new(a.x.min(b.x), a.y.min(b.y));
        let rect = RectangleMeta::axis_aligned(min.x, min.y, (b.x - a.x).abs(), (b.y - a.y).abs())?;
        Ok(Self {
            kind,
            glyph: kind.default_glyph(),
            rect,
        })
    }

    /// Mesma caixa com outro tipo (o glifo volta ao padrão do novo tipo).
    pub fn with_kind(mut self, kind: CommonShapeKind) -> Self {
        if kind != self.kind {
            self.kind = kind;
            self.glyph = kind.default_glyph();
        }
        self
    }

    pub fn with_glyph(mut self, glyph: [f64; 2]) -> Self {
        self.glyph = self.kind.clamp_glyph(glyph);
        self
    }

    fn local_fit(&self) -> Result<(Path2D, Point2, Transform2D)> {
        let (unit, glyph) = common_unit_geometry(self.kind, self.glyph)?;
        let fit = fit_transform(
            &unit,
            Point2::new(0.0, 0.0),
            Point2::new(self.rect.width, self.rect.height),
        )?;
        Ok((unit, glyph, fit))
    }

    pub fn build_path(&self) -> Result<Path2D> {
        let (mut unit, _, fit) = self.local_fit()?;
        unit.transform(&fit.then(self.rect.frame));
        Ok(unit)
    }

    /// Posição do glifo no mundo.
    pub fn glyph_world(&self) -> Option<Point2> {
        let (_, g, fit) = self.local_fit().ok()?;
        Some(self.rect.frame.apply(fit.apply(g)))
    }

    /// Glifo correspondente a um ponto do mundo (arrasto da alça).
    pub fn glyph_from_world(&self, world: Point2) -> Option<[f64; 2]> {
        let (_, _, fit) = self.local_fit().ok()?;
        let local = self.rect.frame.inverse()?.apply(world);
        let unit = fit.inverse()?.apply(local);
        let g = match self.kind {
            CommonShapeKind::HexBolt => {
                let inradius = 0.5 * (PI / 6.0).cos();
                [(unit.x - 0.5).hypot(unit.y - 0.5) / inradius, 0.5]
            }
            _ => [unit.x, unit.y],
        };
        Some(self.kind.clamp_glyph(g))
    }

    pub(crate) fn apply_transform(&mut self, t: &Transform2D) -> Option<f64> {
        self.rect.apply_transform(t)
    }
}

// ---------------------------------------------------------------------------
// Impacto paramétrico
// ---------------------------------------------------------------------------

/// Meta viva da ferramenta Impacto (`EntitySourceMeta::Impact`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ImpactMeta {
    pub rays: u32,
    /// Miolo vazio, em % do raio externo.
    pub inner_pct: f64,
    pub rect: RectangleMeta,
}

impl ImpactMeta {
    pub fn in_box(a: Point2, b: Point2, rays: u32, inner_pct: f64) -> Result<Self> {
        let min = Point2::new(a.x.min(b.x), a.y.min(b.y));
        let rect = RectangleMeta::axis_aligned(min.x, min.y, (b.x - a.x).abs(), (b.y - a.y).abs())?;
        Ok(Self {
            rays,
            inner_pct,
            rect,
        }
        .sanitized())
    }

    pub fn sanitized(mut self) -> Self {
        self.rays = self.rays.clamp(IMPACT_RAYS_MIN, IMPACT_RAYS_MAX);
        self.inner_pct = if self.inner_pct.is_finite() {
            self.inner_pct
                .clamp(IMPACT_INNER_MIN_PCT, IMPACT_INNER_MAX_PCT)
        } else {
            30.0
        };
        self
    }

    fn local_ray(&self, i: u32) -> (Point2, Point2) {
        let (cx, cy) = (self.rect.width * 0.5, self.rect.height * 0.5);
        let inner = self.inner_pct / 100.0;
        let ang = (i as f64 / self.rays as f64) * TAU;
        let (r0, r1) = if i.is_multiple_of(2) {
            (inner, 1.0)
        } else {
            (inner + (1.0 - inner) * 0.25, 0.82)
        };
        let at = |r: f64| Point2::new(cx + cx * r * ang.cos(), cy + cy * r * ang.sin());
        (at(r0), at(r1))
    }

    pub fn build_path(&self) -> Result<Path2D> {
        let s = self.sanitized();
        let subpaths = (0..s.rays)
            .map(|i| {
                let (a, b) = s.local_ray(i);
                SubPath {
                    nodes: vec![
                        BezierNode::corner(s.rect.frame.apply(a)),
                        BezierNode::corner(s.rect.frame.apply(b)),
                    ],
                    closed: false,
                }
            })
            .collect();
        Ok(Path2D { subpaths })
    }

    /// Alça do miolo: início do primeiro raio.
    pub fn glyph_world(&self) -> Point2 {
        self.rect.frame.apply(self.sanitized().local_ray(0).0)
    }

    /// Miolo (%) correspondente a um ponto do mundo (projeção no primeiro raio).
    pub fn inner_pct_from_world(&self, world: Point2) -> Option<f64> {
        let local = self.rect.frame.inverse()?.apply(world);
        let cx = self.rect.width * 0.5;
        let pct = ((local.x - cx) / cx.max(1e-9)) * 100.0;
        Some(pct.clamp(IMPACT_INNER_MIN_PCT, IMPACT_INNER_MAX_PCT))
    }

    pub(crate) fn apply_transform(&mut self, t: &Transform2D) -> Option<f64> {
        self.rect.apply_transform(t)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spiral_expansion_factor_changes_radial_growth() {
        // Symmetric spiral grows linearly; logarithmic grows slower inside and faster outside,
        // and a larger expansion factor makes that contrast stronger.
        let lin = spiral_radius_at_fraction(4, false, 50.0, 0.5);
        assert!((lin - 0.5).abs() < 1e-12);
        let low = spiral_radius_at_fraction(4, true, 1.0, 0.5);
        let high = spiral_radius_at_fraction(4, true, 100.0, 0.5);
        assert!(high < low && low < lin, "low={low} high={high}");
        assert!(
            (low - lin).abs() < 0.05,
            "expansion 1 is close to symmetric"
        );
        for e in [1.0, 50.0, 100.0] {
            assert!((spiral_radius_at_fraction(4, true, e, 1.0) - 1.0).abs() < 1e-12);
            assert!(spiral_radius_at_fraction(4, true, e, 0.0).abs() < 1e-12);
        }
        let a = Point2::new(10.0, 20.0);
        let b = Point2::new(70.0, 60.0);
        let p = create_spiral_in_box(a, b, 4, true, 80.0).expect("spiral");
        let bb = exact_bbox(&p).expect("bb");
        assert!((bb.min_x - 10.0).abs() < 1e-6 && (bb.max_x - 70.0).abs() < 1e-6);
        assert!((bb.min_y - 20.0).abs() < 1e-6 && (bb.max_y - 60.0).abs() < 1e-6);
        // Smooth Bézier (8 segments/turn), not a polyline.
        assert_eq!(p.subpaths[0].nodes.len(), 4 * SEGMENTS_PER_TURN + 1);
        assert!(p.subpaths[0].nodes[5].handle_out.is_some());
        let lin_path = create_spiral_in_box(a, b, 4, false, 80.0).expect("lin");
        assert_ne!(lin_path, p);
    }

    #[test]
    fn common_shapes_fit_box_and_glyph_round_trips() {
        let a = Point2::new(5.0, 5.0);
        let b = Point2::new(65.0, 45.0);
        for kind in CommonShapeKind::ALL {
            let meta = CommonShapeMeta::in_box(a, b, kind).expect("meta");
            let path = meta.build_path().expect("path");
            let bb = exact_bbox(&path).expect("bb");
            assert!(
                (bb.min_x - 5.0).abs() < 1e-6 && (bb.max_x - 65.0).abs() < 1e-6,
                "{kind:?}"
            );
            assert!(
                (bb.min_y - 5.0).abs() < 1e-6 && (bb.max_y - 45.0).abs() < 1e-6,
                "{kind:?}"
            );
            let gw = meta.glyph_world().expect("glyph");
            let back = meta.glyph_from_world(gw).expect("inverse");
            if kind != CommonShapeKind::Heart {
                assert!((back[0] - meta.glyph[0]).abs() < 1e-6, "{kind:?}");
                assert!((back[1] - meta.glyph[1]).abs() < 1e-6, "{kind:?}");
            }
        }
        // Dragging the arrow glyph thins the shaft; bounds are enforced.
        let arrow = CommonShapeMeta::in_box(a, b, CommonShapeKind::Arrow).expect("arrow");
        let thin = arrow.with_glyph([0.7, 0.45]);
        assert_eq!(thin.glyph, [0.7, 0.45]);
        assert_eq!(arrow.with_glyph([5.0, -1.0]).glyph, [0.95, 0.02]);
        assert_ne!(
            thin.build_path().expect("p"),
            arrow.build_path().expect("p")
        );
        // Kind change resets the glyph to the new kind's default.
        assert_eq!(arrow.with_kind(CommonShapeKind::Cross).glyph, [0.34, 0.34]);
        // Rotation keeps it editable.
        let mut rot = arrow;
        assert!(rot
            .apply_transform(&Transform2D::rotate_deg_around(30.0, Point2::new(0.0, 0.0)))
            .is_some());
        let g = rot.glyph_world().expect("rot glyph");
        let back = rot.glyph_from_world(g).expect("rot inverse");
        assert!((back[0] - 0.60).abs() < 1e-6 && (back[1] - 0.28).abs() < 1e-6);
    }

    #[test]
    fn impact_rays_and_inner_are_parametric_and_bounded() {
        let m = ImpactMeta::in_box(Point2::new(0.0, 0.0), Point2::new(100.0, 100.0), 24, 30.0)
            .expect("impact");
        let p = m.build_path().expect("path");
        assert_eq!(p.subpaths.len(), 24);
        let g = m.glyph_world();
        assert!((g.x - 65.0).abs() < 1e-9 && (g.y - 50.0).abs() < 1e-9);
        assert!(
            (m.inner_pct_from_world(Point2::new(70.0, 50.0))
                .expect("pct")
                - 40.0)
                .abs()
                < 1e-9
        );
        assert_eq!(
            m.inner_pct_from_world(Point2::new(200.0, 50.0)),
            Some(IMPACT_INNER_MAX_PCT)
        );
        let s = ImpactMeta {
            rays: 1,
            inner_pct: 99.0,
            rect: m.rect,
        }
        .sanitized();
        assert_eq!(
            (s.rays, s.inner_pct),
            (IMPACT_RAYS_MIN, IMPACT_INNER_MAX_PCT)
        );
    }
}
