//! Primitivas paramétricas vivas no estilo CorelDRAW (*clean-room*).
//!
//! Cobre `Retângulo` (`F6` / 3 pontos), `Elipse` (`F7` / 3 pontos) com **Arco / Setor**
//! (`CrazyArcPieEditingBehaviour`) e `Polígono` / `Estrela` / `Estrela Complexa` (`Y`).
//!
//! Cada primitiva vive num **espaço local canônico** e é posicionada no mundo por um
//! referencial afim (`frame`). A geometria Bézier da entidade é sempre derivada da meta
//! ([`EntitySourceMeta::build_path`]), mantendo o invariante `entity.path == build(meta)`
//! até a conversão explícita em curvas (`Ctrl+Q`) ou qualquer edição livre de nós.
//!
//! Convenções:
//! - Coordenadas em milímetros (`f64`), eixo Y para baixo (mesa `TopLeft`).
//! - Ângulos de elipse em graus, **anti-horário visual** (`0°` = 3 h, `90°` = 12 h), como no Corel.
//! - Polígonos começam com o primeiro vértice no topo.

use crate::bspline::BSplineMeta;
use crate::geometry::{
    BezierNode, CadError, NodeType, Path2D, Point2, Result, SubPath, Transform2D,
};
use crate::nodes::{rectangle_with_4_radii_styled, CornerStyle, EllipseMode};
use crate::special::{CommonShapeMeta, ImpactMeta};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::f64::consts::{PI, TAU};
use std::sync::{Arc, Mutex, OnceLock};

/// Número mínimo de lados/pontas de `Polígono` e `Estrela`.
pub const POLYGON_MIN_POINTS: u32 = 3;
/// Número máximo de lados/pontas aceito pela barra de propriedades.
pub const POLYGON_MAX_POINTS: u32 = 200;
/// `Estrela Complexa` exige no mínimo 5 pontas (`{5/2}` é o primeiro polígono estrelado).
pub const COMPLEX_STAR_MIN_POINTS: u32 = 5;
/// Nitidez mínima de `Estrela` / `Estrela Complexa`.
pub const STAR_MIN_SHARPNESS: u32 = 1;
/// Nitidez máxima da `Estrela` simples (em %).
pub const STAR_MAX_SHARPNESS: u32 = 99;
/// Nitidez padrão da `Estrela` simples.
pub const STAR_DEFAULT_SHARPNESS: u32 = 53;
/// Ângulo inicial padrão ao entrar em Arco/Setor.
pub const ELLIPSE_DEFAULT_START_DEG: f64 = 0.0;
/// Ângulo final padrão ao entrar em Arco/Setor.
pub const ELLIPSE_DEFAULT_END_DEG: f64 = 270.0;
/// Menor abertura angular permitida para Arco/Setor (evita arcos de comprimento nulo).
pub const ARC_MIN_SWEEP_DEG: f64 = 0.5;
/// Passo da trava angular (`Ctrl`) nas alças de arco.
pub const ARC_SNAP_STEP_DEG: f64 = 15.0;

const FRAME_EPS: f64 = 1e-9;
const ORTHO_EPS: f64 = 1e-7;
const MIN_PRIMITIVE_SIZE_MM: f64 = 1e-4;
const POLYGON_CACHE_CAPACITY: usize = 128;

/// Família de primitiva paramétrica (usada para seleção por tipo e rótulos de UI).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PrimitiveKind {
    Rectangle,
    Ellipse,
    Polygon,
    BSpline,
    CommonShape,
    Impact,
}

/// Tipo ativo da ferramenta `Polígono` (`EPolygonType` no Corel).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum PolygonKind {
    #[default]
    Polygon,
    Star,
    ComplexStar,
}

impl PolygonKind {
    /// Rótulo em português para barras e listas.
    pub fn label(self) -> &'static str {
        match self {
            Self::Polygon => "Polígono",
            Self::Star => "Estrela",
            Self::ComplexStar => "Estrela Complexa",
        }
    }

    /// Menor número de lados/pontas aceito para o tipo.
    pub fn min_points(self) -> u32 {
        match self {
            Self::ComplexStar => COMPLEX_STAR_MIN_POINTS,
            _ => POLYGON_MIN_POINTS,
        }
    }

    /// Indica se a nitidez participa da geometria.
    pub fn uses_sharpness(self) -> bool {
        !matches!(self, Self::Polygon)
    }
}

/// Nitidez máxima para o tipo e número de pontas (`UpdateMaxSharpness`):
/// - `Polígono`: `0` (desabilitada);
/// - `Estrela`: `99`;
/// - `Estrela Complexa {n/k}`: `k = nitidez + 1`, com `k <= floor((n - 1) / 2)`.
pub fn max_sharpness(kind: PolygonKind, points: u32) -> u32 {
    match kind {
        PolygonKind::Polygon => 0,
        PolygonKind::Star => STAR_MAX_SHARPNESS,
        PolygonKind::ComplexStar => (points.saturating_sub(1) / 2).saturating_sub(1).max(1),
    }
}

/// Mapeia a nitidez da `Estrela` (`1..=99`) para a razão raio interno / raio externo.
/// Nitidez `0` coincide com o polígono (vértice interno sobre a aresta); `100` colapsa no centro.
pub fn star_inner_ratio(points: u32, sharpness: u32) -> f64 {
    let n = points.max(POLYGON_MIN_POINTS) as f64;
    let s = sharpness.clamp(STAR_MIN_SHARPNESS, STAR_MAX_SHARPNESS) as f64;
    (PI / n).cos() * (1.0 - s / 100.0)
}

/// Inverso aproximado de [`star_inner_ratio`] (compatibilidade com APIs antigas por razão interna).
pub fn star_sharpness_from_inner_ratio(points: u32, inner_ratio: f64) -> u32 {
    let n = points.max(POLYGON_MIN_POINTS) as f64;
    let base = (PI / n).cos();
    if !inner_ratio.is_finite() || base <= FRAME_EPS {
        return STAR_DEFAULT_SHARPNESS;
    }
    let s = ((1.0 - inner_ratio / base) * 100.0).round();
    (s.max(0.0) as u32).clamp(STAR_MIN_SHARPNESS, STAR_MAX_SHARPNESS)
}

/// Remove a escala ortogonal do referencial, devolvendo `(frame_sem_escala, su, sv)`.
/// Quando o referencial está cisalhado, devolve-o intacto com fatores `1.0`.
/// `None` indica referencial degenerado (escala nula ou não finita).
fn split_axis_scale(frame: Transform2D) -> Option<(Transform2D, f64, f64)> {
    let [a, b, c, d, tx, ty] = frame.m;
    if !frame.m.iter().all(|v| v.is_finite()) {
        return None;
    }
    let su = a.hypot(b);
    let sv = c.hypot(d);
    if su < FRAME_EPS || sv < FRAME_EPS || frame.determinant().abs() < FRAME_EPS {
        return None;
    }
    let cos = (a * c + b * d) / (su * sv);
    if cos.abs() > ORTHO_EPS {
        return Some((frame, 1.0, 1.0));
    }
    // Rotações puras acumulam ruído de arredondamento (`0.999…`): fixa em 1 para que
    // dimensões e raios não derivem a cada giro.
    let snap_unit = |s: f64| if (s - 1.0).abs() <= 1e-12 { 1.0 } else { s };
    let (su, sv) = (snap_unit(su), snap_unit(sv));
    Some((
        Transform2D {
            m: [a / su, b / su, c / sv, d / sv, tx, ty],
        },
        su,
        sv,
    ))
}

fn transform_path(mut path: Path2D, frame: &Transform2D) -> Path2D {
    path.transform(frame);
    path
}

fn check_size(value: f64, what: &str) -> Result<()> {
    if !value.is_finite() || value < MIN_PRIMITIVE_SIZE_MM {
        return Err(CadError::InvalidGeometry(format!(
            "{what} deve ser positivo e finito"
        )));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Retângulo
// ---------------------------------------------------------------------------

/// Retângulo paramétrico: caixa local `(0,0)..(width,height)` posicionada por `frame`.
/// Os raios de canto continuam em [`crate::Entity::corner_radii`] / `corner_style`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct RectangleMeta {
    pub width: f64,
    pub height: f64,
    pub frame: Transform2D,
}

impl RectangleMeta {
    /// Retângulo alinhado aos eixos com canto superior esquerdo em `(x, y)`.
    pub fn axis_aligned(x: f64, y: f64, width: f64, height: f64) -> Result<Self> {
        check_size(width, "largura do retângulo")?;
        check_size(height, "altura do retângulo")?;
        if !x.is_finite() || !y.is_finite() {
            return Err(CadError::InvalidGeometry(
                "posição do retângulo deve ser finita".into(),
            ));
        }
        Ok(Self {
            width,
            height,
            frame: Transform2D::translate(x, y),
        })
    }

    /// Retângulo de 3 pontos: `p1 -> p2` define base e inclinação, `p3` a altura perpendicular.
    pub fn from_three_points(p1: Point2, p2: Point2, p3: Point2) -> Result<Self> {
        let dx = p2.x - p1.x;
        let dy = p2.y - p1.y;
        let len = dx.hypot(dy);
        if !len.is_finite() || len < 0.2 {
            return Err(CadError::InvalidGeometry(
                "a base do retângulo de 3 pontos requer distância >= 0.2 mm".into(),
            ));
        }
        let u = Point2::new(dx / len, dy / len);
        let n = Point2::new(-u.y, u.x);
        let h = (p3.x - p1.x) * n.x + (p3.y - p1.y) * n.y;
        if !h.is_finite() || h.abs() < 0.2 {
            return Err(CadError::InvalidGeometry(
                "a altura do retângulo de 3 pontos deve ser >= 0.2 mm".into(),
            ));
        }
        let v = if h >= 0.0 { n } else { Point2::new(-n.x, -n.y) };
        Ok(Self {
            width: len,
            height: h.abs(),
            frame: Transform2D::from_basis(p1, u, v),
        })
    }

    /// Maior raio de canto possível (`min(w, h) / 2`).
    pub fn max_corner_radius(&self) -> f64 {
        self.width.min(self.height) * 0.5
    }

    /// Cantos locais `[TL, TR, BR, BL]` levados ao mundo.
    pub fn world_corners(&self) -> [Point2; 4] {
        [
            Point2::new(0.0, 0.0),
            Point2::new(self.width, 0.0),
            Point2::new(self.width, self.height),
            Point2::new(0.0, self.height),
        ]
        .map(|p| self.frame.apply(p))
    }

    /// Converte um ponto do mundo para o espaço local do retângulo.
    pub fn world_to_local(&self, world: Point2) -> Option<Point2> {
        self.frame.inverse().map(|inv| inv.apply(world))
    }

    /// Gera os nós Bézier com raios `[TL, TR, BR, BL]` limitados a `max_corner_radius`.
    pub fn build_path(&self, radii: Option<[f64; 4]>, style: CornerStyle) -> Result<Path2D> {
        check_size(self.width, "largura do retângulo")?;
        check_size(self.height, "altura do retângulo")?;
        let max_r = self.max_corner_radius();
        let radii = radii.unwrap_or([0.0; 4]).map(|r| {
            if r.is_finite() {
                r.clamp(0.0, max_r)
            } else {
                0.0
            }
        });
        let local = rectangle_with_4_radii_styled(0.0, 0.0, self.width, self.height, radii, style)?;
        Ok(transform_path(local, &self.frame))
    }

    /// Aplica uma transformação afim e dobra a escala ortogonal em largura/altura.
    /// Retorna o fator de escala dos raios de canto, ou `None` se degenerou.
    pub(crate) fn apply_transform(&mut self, t: &Transform2D) -> Option<f64> {
        let (frame, su, sv) = split_axis_scale(self.frame.then(*t))?;
        self.frame = frame;
        self.width *= su;
        self.height *= sv;
        if self.width < MIN_PRIMITIVE_SIZE_MM || self.height < MIN_PRIMITIVE_SIZE_MM {
            return None;
        }
        Some(su.min(sv))
    }
}

// ---------------------------------------------------------------------------
// Elipse / Arco / Setor
// ---------------------------------------------------------------------------

/// Elipse paramétrica centrada na origem local com semi-eixos `rx`, `ry`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct EllipseMeta {
    pub rx: f64,
    pub ry: f64,
    pub mode: EllipseMode,
    /// Ângulo inicial (graus, anti-horário visual, normalizado em `[0, 360)`).
    pub start_deg: f64,
    /// Ângulo final (graus, anti-horário visual, normalizado em `[0, 360)`).
    pub end_deg: f64,
    pub frame: Transform2D,
}

/// Posição de um ponto do mundo relativa à elipse (ângulo paramétrico + raio normalizado).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EllipseProbe {
    /// Ângulo paramétrico em `[0, 360)` graus (anti-horário visual).
    pub angle_deg: f64,
    /// Raio normalizado: `< 1` dentro da elipse, `> 1` fora.
    pub rho: f64,
}

impl EllipseProbe {
    /// Dentro do contorno → Setor (`Pie`); fora → Arco aberto.
    pub fn mode(self) -> EllipseMode {
        if self.rho < 1.0 {
            EllipseMode::Pie
        } else {
            EllipseMode::Arc
        }
    }
}

/// Normaliza um ângulo em graus para `[0, 360)`.
pub fn normalize_deg(deg: f64) -> f64 {
    let n = deg.rem_euclid(360.0);
    if n >= 360.0 - 1e-12 {
        0.0
    } else {
        n
    }
}

fn wrap_deg_180(deg: f64) -> f64 {
    let w = (deg + 180.0).rem_euclid(360.0) - 180.0;
    if w <= -180.0 {
        w + 360.0
    } else {
        w
    }
}

fn snap_deg(deg: f64) -> f64 {
    (deg / ARC_SNAP_STEP_DEG).round() * ARC_SNAP_STEP_DEG
}

#[inline]
fn ellipse_local_point(rx: f64, ry: f64, theta: f64) -> Point2 {
    Point2::new(rx * theta.cos(), -ry * theta.sin())
}

#[inline]
fn ellipse_local_tangent(rx: f64, ry: f64, theta: f64) -> Point2 {
    Point2::new(-rx * theta.sin(), -ry * theta.cos())
}

impl EllipseMeta {
    /// Elipse completa alinhada aos eixos (ângulos padrão `0°..270°` guardados para Arco/Setor).
    pub fn axis_aligned(cx: f64, cy: f64, rx: f64, ry: f64) -> Result<Self> {
        check_size(rx, "raio horizontal da elipse")?;
        check_size(ry, "raio vertical da elipse")?;
        if !cx.is_finite() || !cy.is_finite() {
            return Err(CadError::InvalidGeometry(
                "centro da elipse deve ser finito".into(),
            ));
        }
        Ok(Self {
            rx,
            ry,
            mode: EllipseMode::Full,
            start_deg: ELLIPSE_DEFAULT_START_DEG,
            end_deg: ELLIPSE_DEFAULT_END_DEG,
            frame: Transform2D::translate(cx, cy),
        })
    }

    /// Elipse de 3 pontos: `p1 -> p2` é o eixo (diâmetro) inclinado; `p3` define o semi-eixo perpendicular.
    pub fn from_three_points(p1: Point2, p2: Point2, p3: Point2) -> Result<Self> {
        let dx = p2.x - p1.x;
        let dy = p2.y - p1.y;
        let len = dx.hypot(dy);
        if !len.is_finite() || len < 0.2 {
            return Err(CadError::InvalidGeometry(
                "o eixo da elipse de 3 pontos requer distância >= 0.2 mm".into(),
            ));
        }
        let c = p1.midpoint(p2);
        let u = Point2::new(dx / len, dy / len);
        let n = Point2::new(-u.y, u.x);
        let ry = ((p3.x - c.x) * n.x + (p3.y - c.y) * n.y).abs();
        if !ry.is_finite() || ry < 0.1 {
            return Err(CadError::InvalidGeometry(
                "a altura da elipse de 3 pontos deve ser >= 0.1 mm".into(),
            ));
        }
        Ok(Self {
            rx: len * 0.5,
            ry,
            mode: EllipseMode::Full,
            start_deg: ELLIPSE_DEFAULT_START_DEG,
            end_deg: ELLIPSE_DEFAULT_END_DEG,
            frame: Transform2D::from_basis(c, u, n),
        })
    }

    /// Define tipo e ângulos validando limites (`0 <= ângulo < 360`, abertura mínima).
    pub fn with_arc(mut self, mode: EllipseMode, start_deg: f64, end_deg: f64) -> Result<Self> {
        if !start_deg.is_finite() || !end_deg.is_finite() {
            return Err(CadError::InvalidGeometry(
                "ângulos da elipse devem ser finitos".into(),
            ));
        }
        self.mode = mode;
        self.start_deg = normalize_deg(start_deg);
        self.end_deg = normalize_deg(end_deg);
        if mode != EllipseMode::Full && self.raw_sweep_deg() < ARC_MIN_SWEEP_DEG {
            self.end_deg = normalize_deg(self.start_deg + ARC_MIN_SWEEP_DEG);
        }
        Ok(self)
    }

    fn raw_sweep_deg(&self) -> f64 {
        (self.end_deg - self.start_deg).rem_euclid(360.0)
    }

    /// Abertura angular anti-horária de `start` até `end` em `(0, 360]`.
    pub fn sweep_deg(&self) -> f64 {
        let s = self.raw_sweep_deg();
        if s < 1e-9 {
            360.0
        } else {
            s
        }
    }

    /// `true` quando a geometria resultante é a elipse fechada completa.
    pub fn is_full_geometry(&self) -> bool {
        self.mode == EllipseMode::Full || self.sweep_deg() >= 360.0 - 1e-9
    }

    /// Centro no mundo.
    pub fn center_world(&self) -> Point2 {
        self.frame.apply(Point2::new(0.0, 0.0))
    }

    /// Ponto do contorno no ângulo `deg` levado ao mundo.
    pub fn point_at_deg(&self, deg: f64) -> Point2 {
        self.frame
            .apply(ellipse_local_point(self.rx, self.ry, deg.to_radians()))
    }

    /// Alças azuis `(início, fim)` no mundo; na elipse completa ambas coincidem no início.
    pub fn arc_handles_world(&self) -> (Point2, Point2) {
        if self.is_full_geometry() {
            let p = self.point_at_deg(self.start_deg);
            (p, p)
        } else {
            (
                self.point_at_deg(self.start_deg),
                self.point_at_deg(self.end_deg),
            )
        }
    }

    /// Ângulo paramétrico e raio normalizado de `world` relativo à elipse.
    pub fn probe(&self, world: Point2) -> Option<EllipseProbe> {
        let local = self.frame.inverse()?.apply(world);
        let nx = local.x / self.rx;
        let ny = -local.y / self.ry;
        let rho = nx.hypot(ny);
        if !rho.is_finite() {
            return None;
        }
        let angle_deg = if rho < 1e-12 {
            self.start_deg
        } else {
            normalize_deg(ny.atan2(nx).to_degrees())
        };
        Some(EllipseProbe { angle_deg, rho })
    }

    /// Gera elipse completa (4 nós), Arco aberto ou Setor fechado pelo centro.
    pub fn build_path(&self) -> Result<Path2D> {
        check_size(self.rx, "raio horizontal da elipse")?;
        check_size(self.ry, "raio vertical da elipse")?;
        if !self.start_deg.is_finite() || !self.end_deg.is_finite() {
            return Err(CadError::InvalidGeometry(
                "ângulos da elipse devem ser finitos".into(),
            ));
        }
        if self.is_full_geometry() {
            return Ok(transform_path(
                Path2D::ellipse(0.0, 0.0, self.rx, self.ry)?,
                &self.frame,
            ));
        }
        let sweep = self.sweep_deg().to_radians();
        let start = self.start_deg.to_radians();
        let seg_count = ((sweep / std::f64::consts::FRAC_PI_2).ceil() as usize).clamp(1, 4);
        let d_ang = sweep / seg_count as f64;
        let alpha = (4.0 / 3.0) * (d_ang / 4.0).tan();

        let mut nodes = Vec::with_capacity(seg_count + 2);
        for i in 0..=seg_count {
            let theta = start + d_ang * i as f64;
            let pos = ellipse_local_point(self.rx, self.ry, theta);
            let tan = ellipse_local_tangent(self.rx, self.ry, theta);
            let handle_in =
                (i > 0).then(|| Point2::new(pos.x - alpha * tan.x, pos.y - alpha * tan.y));
            let handle_out =
                (i < seg_count).then(|| Point2::new(pos.x + alpha * tan.x, pos.y + alpha * tan.y));
            nodes.push(BezierNode {
                pos,
                handle_in,
                handle_out,
                node_type: if i == 0 || i == seg_count {
                    NodeType::Cusp
                } else {
                    NodeType::Smooth
                },
            });
        }
        let closed = self.mode == EllipseMode::Pie;
        if closed {
            nodes.push(BezierNode::corner(Point2::new(0.0, 0.0)));
        }
        Ok(transform_path(
            Path2D {
                subpaths: vec![SubPath { nodes, closed }],
            },
            &self.frame,
        ))
    }

    fn apply_transform(&mut self, t: &Transform2D) -> Option<f64> {
        let (frame, su, sv) = split_axis_scale(self.frame.then(*t))?;
        self.frame = frame;
        self.rx *= su;
        self.ry *= sv;
        if self.rx < MIN_PRIMITIVE_SIZE_MM || self.ry < MIN_PRIMITIVE_SIZE_MM {
            return None;
        }
        Some(1.0)
    }
}

/// Qual alça azul de arco está sendo arrastada.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArcHandle {
    Start,
    End,
}

/// Estado puro do arrasto da alça azul (`CrazyArcPieEditingBehaviour`).
///
/// O ângulo é acumulado quadro a quadro (sem saltos em `0°/360°`). Na elipse completa,
/// o sentido do arrasto decide a alça: horário move o **fim**, anti-horário move o **início**,
/// de modo que o trecho percorrido pelo cursor é sempre o que se abre.
#[derive(Debug, Clone, PartialEq)]
pub struct EllipseArcDrag {
    pub origin: EllipseMeta,
    /// `None` na elipse completa (decidido pelo sentido acumulado).
    pub handle: Option<ArcHandle>,
    last_deg: f64,
    accum_deg: f64,
}

impl EllipseArcDrag {
    /// Inicia o arrasto da alça `handle` da elipse `meta`.
    pub fn begin(meta: &EllipseMeta, handle: ArcHandle) -> Self {
        let full = meta.is_full_geometry();
        let last_deg = if full || handle == ArcHandle::Start {
            meta.start_deg
        } else {
            meta.end_deg
        };
        Self {
            origin: *meta,
            handle: (!full).then_some(handle),
            last_deg,
            accum_deg: 0.0,
        }
    }

    /// Rotação acumulada desde o início do arrasto (graus, anti-horário positivo).
    pub fn accumulated_deg(&self) -> f64 {
        self.accum_deg
    }

    /// Atualiza com a posição do cursor; `snap_15` trava em múltiplos de `15°` (`Ctrl`).
    /// Dentro da elipse gera Setor, fora gera Arco.
    pub fn update(&mut self, world: Point2, snap_15: bool) -> Option<EllipseMeta> {
        let probe = self.origin.probe(world)?;
        let delta = wrap_deg_180(probe.angle_deg - self.last_deg);
        self.last_deg = probe.angle_deg;
        self.accum_deg = (self.accum_deg + delta).clamp(-360.0, 360.0);

        let full = self.origin.is_full_geometry();
        let orig_sweep = if full { 360.0 } else { self.origin.sweep_deg() };
        let handle = match self.handle {
            Some(h) => h,
            None if self.accum_deg < 0.0 => ArcHandle::End,
            None if self.accum_deg > 0.0 => ArcHandle::Start,
            None => return Some(self.origin),
        };
        let s0 = self.origin.start_deg;
        let e0 = s0 + orig_sweep;
        let max_sweep = 360.0 - ARC_MIN_SWEEP_DEG;
        let (start, end) = match handle {
            ArcHandle::End => {
                let mut target = e0 + self.accum_deg;
                if snap_15 {
                    target = snap_deg(target);
                }
                let sweep = (target - s0).clamp(ARC_MIN_SWEEP_DEG, max_sweep);
                (s0, s0 + sweep)
            }
            ArcHandle::Start => {
                let mut target = s0 + self.accum_deg;
                if snap_15 {
                    target = snap_deg(target);
                }
                let sweep = (e0 - target).clamp(ARC_MIN_SWEEP_DEG, max_sweep);
                (e0 - sweep, e0)
            }
        };
        let mut next = self.origin;
        next.mode = probe.mode();
        next.start_deg = normalize_deg(start);
        next.end_deg = normalize_deg(end);
        Some(next)
    }
}

// ---------------------------------------------------------------------------
// Polígono / Estrela / Estrela Complexa
// ---------------------------------------------------------------------------

/// Polígono / Estrela / Estrela Complexa centrado na origem local com raio externo `radius`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PolygonStarMeta {
    pub kind: PolygonKind,
    /// Lados (Polígono) ou pontas (Estrelas).
    pub points: u32,
    /// Nitidez: `%` na Estrela, passo-1 na Estrela Complexa, ignorada no Polígono.
    pub sharpness: u32,
    pub radius: f64,
    pub frame: Transform2D,
}

impl PolygonStarMeta {
    /// Cria a meta centrada em `(cx, cy)` já saneando lados e nitidez para o tipo.
    pub fn new(
        cx: f64,
        cy: f64,
        radius: f64,
        kind: PolygonKind,
        points: u32,
        sharpness: u32,
    ) -> Result<Self> {
        check_size(radius, "raio do polígono")?;
        if !cx.is_finite() || !cy.is_finite() {
            return Err(CadError::InvalidGeometry(
                "centro do polígono deve ser finito".into(),
            ));
        }
        Ok(Self {
            kind,
            points,
            sharpness,
            radius,
            frame: Transform2D::translate(cx, cy),
        }
        .sanitized())
    }

    /// Polígono/estrela cuja **caixa delimitadora** coincide com `a..b` (arrasto canto a canto).
    /// O polígono é esticado pelo referencial até preencher exatamente a caixa; use
    /// [`Self::regular_in_box`] para manter a forma regular (`Ctrl`).
    pub fn fitted_to_box(
        a: Point2,
        b: Point2,
        kind: PolygonKind,
        points: u32,
        sharpness: u32,
    ) -> Result<Self> {
        let w = (b.x - a.x).abs();
        let h = (b.y - a.y).abs();
        check_size(w, "largura do polígono")?;
        check_size(h, "altura do polígono")?;
        let unit = Self {
            kind,
            points,
            sharpness,
            radius: 1.0,
            frame: Transform2D::identity(),
        }
        .sanitized();
        let loops = polygon_unit_loops(unit.kind, unit.points, unit.sharpness)?;
        let all: Vec<Point2> = loops.iter().flatten().copied().collect();
        let bb = crate::geometry::BBox2::from_points(&all)
            .ok_or_else(|| CadError::InvalidGeometry("polígono sem vértices".into()))?;
        let (uw, uh) = (bb.width().max(FRAME_EPS), bb.height().max(FRAME_EPS));
        let min = Point2::new(a.x.min(b.x), a.y.min(b.y));
        let fit = Transform2D::translate(-bb.min_x, -bb.min_y)
            .then(Transform2D::scale_around(
                w / uw,
                h / uh,
                Point2::new(0.0, 0.0),
            ))
            .then(Transform2D::translate(min.x, min.y));
        let mut meta = unit;
        meta.apply_transform(&fit)
            .ok_or_else(|| CadError::InvalidGeometry("caixa do polígono degenerada".into()))?;
        Ok(meta)
    }

    /// Polígono/estrela **regular** (escala uniforme) o maior possível dentro da caixa `a..b`,
    /// centrado nela — arrasto com `Ctrl`.
    pub fn regular_in_box(
        a: Point2,
        b: Point2,
        kind: PolygonKind,
        points: u32,
        sharpness: u32,
    ) -> Result<Self> {
        let w = (b.x - a.x).abs();
        let h = (b.y - a.y).abs();
        check_size(w, "largura do polígono")?;
        check_size(h, "altura do polígono")?;
        let unit = Self {
            kind,
            points,
            sharpness,
            radius: 1.0,
            frame: Transform2D::identity(),
        }
        .sanitized();
        let loops = polygon_unit_loops(unit.kind, unit.points, unit.sharpness)?;
        let all: Vec<Point2> = loops.iter().flatten().copied().collect();
        let bb = crate::geometry::BBox2::from_points(&all)
            .ok_or_else(|| CadError::InvalidGeometry("polígono sem vértices".into()))?;
        let (uw, uh) = (bb.width().max(FRAME_EPS), bb.height().max(FRAME_EPS));
        let s = (w / uw).min(h / uh);
        check_size(s, "escala do polígono")?;
        let box_c = Point2::new((a.x + b.x) * 0.5, (a.y + b.y) * 0.5);
        let unit_c = bb.center();
        Self::new(
            box_c.x - unit_c.x * s,
            box_c.y - unit_c.y * s,
            s,
            unit.kind,
            unit.points,
            unit.sharpness,
        )
    }

    /// Limita lados ao intervalo do tipo e a nitidez a `1..=max_sharpness` (`UpdateMaxSharpness`).
    pub fn sanitized(mut self) -> Self {
        self.points = self
            .points
            .clamp(self.kind.min_points(), POLYGON_MAX_POINTS);
        if self.kind.uses_sharpness() {
            let max = max_sharpness(self.kind, self.points);
            self.sharpness = self.sharpness.clamp(STAR_MIN_SHARPNESS, max);
        }
        self
    }

    /// Centro no mundo.
    pub fn center_world(&self) -> Point2 {
        self.frame.apply(Point2::new(0.0, 0.0))
    }

    /// Gera a geometria (usa o cache de laços unitários).
    pub fn build_path(&self) -> Result<Path2D> {
        check_size(self.radius, "raio do polígono")?;
        let loops = polygon_unit_loops(self.kind, self.points, self.sharpness)?;
        let mut subpaths = Vec::with_capacity(loops.len());
        for lp in loops.iter() {
            let pts: Vec<Point2> = lp
                .iter()
                .map(|p| {
                    self.frame
                        .apply(Point2::new(p.x * self.radius, p.y * self.radius))
                })
                .collect();
            subpaths.extend(Path2D::polyline(&pts, true)?.subpaths);
        }
        Ok(Path2D { subpaths })
    }

    fn apply_transform(&mut self, t: &Transform2D) -> Option<f64> {
        let composed = self.frame.then(*t);
        let (frame, su, sv) = split_axis_scale(composed)?;
        if (su - sv).abs() <= 1e-9 * su.max(sv) {
            self.frame = frame;
            self.radius *= su;
        } else {
            // Escala não uniforme: o polígono continua paramétrico, deformado pelo referencial.
            self.frame = composed;
        }
        if self.radius < MIN_PRIMITIVE_SIZE_MM {
            return None;
        }
        Some(1.0)
    }
}

fn gcd(mut a: u32, mut b: u32) -> u32 {
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a
}

/// Laços fechados de vértices em raio unitário (compartilhados pelo cache).
pub type UnitLoops = Arc<Vec<Vec<Point2>>>;
type PolygonCacheKey = (PolygonKind, u32, u32);
type PolygonCache = Mutex<HashMap<PolygonCacheKey, UnitLoops>>;

fn polygon_cache() -> &'static PolygonCache {
    static CACHE: OnceLock<PolygonCache> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Vértices unitários (raio 1) do polígono/estrela, cacheados por `(tipo, pontas, nitidez)`
/// (`GetPolygonCache` / `GetStarCache` / `GetComplexStarCache`) para prévias a 60 FPS.
pub fn polygon_unit_loops(kind: PolygonKind, points: u32, sharpness: u32) -> Result<UnitLoops> {
    if !(kind.min_points()..=POLYGON_MAX_POINTS).contains(&points) {
        return Err(CadError::InvalidGeometry(format!(
            "{} requer entre {} e {} pontas (recebido {points})",
            kind.label(),
            kind.min_points(),
            POLYGON_MAX_POINTS
        )));
    }
    let sharp = if kind.uses_sharpness() {
        let max = max_sharpness(kind, points);
        if !(STAR_MIN_SHARPNESS..=max).contains(&sharpness) {
            return Err(CadError::InvalidGeometry(format!(
                "nitidez de {} deve estar entre {STAR_MIN_SHARPNESS} e {max} (recebido {sharpness})",
                kind.label()
            )));
        }
        sharpness
    } else {
        0
    };
    let key = (kind, points, sharp);
    {
        let cache = polygon_cache().lock().unwrap_or_else(|e| e.into_inner());
        if let Some(hit) = cache.get(&key) {
            return Ok(Arc::clone(hit));
        }
    }
    let loops: UnitLoops = Arc::new(compute_unit_loops(kind, points, sharp));
    let mut cache = polygon_cache().lock().unwrap_or_else(|e| e.into_inner());
    if cache.len() >= POLYGON_CACHE_CAPACITY {
        cache.clear();
    }
    cache.insert(key, Arc::clone(&loops));
    Ok(loops)
}

fn unit_vertex(i: u32, count: u32) -> Point2 {
    let ang = (i as f64) * (TAU / count as f64) - std::f64::consts::FRAC_PI_2;
    Point2::new(ang.cos(), ang.sin())
}

fn compute_unit_loops(kind: PolygonKind, points: u32, sharpness: u32) -> Vec<Vec<Point2>> {
    match kind {
        PolygonKind::Polygon => vec![(0..points).map(|i| unit_vertex(i, points)).collect()],
        PolygonKind::Star => {
            let inner = star_inner_ratio(points, sharpness);
            let total = points * 2;
            vec![(0..total)
                .map(|i| {
                    let v = unit_vertex(i, total);
                    if i % 2 == 0 {
                        v
                    } else {
                        Point2::new(v.x * inner, v.y * inner)
                    }
                })
                .collect()]
        }
        PolygonKind::ComplexStar => {
            // Polígono estrelado {n/k}: liga cada vértice ao k-ésimo seguinte. Quando
            // gcd(n, k) > 1 surgem `g` laços fechados disjuntos (ex.: hexagrama {6/2}).
            let k = sharpness + 1;
            let g = gcd(points, k);
            let per_loop = points / g;
            (0..g)
                .map(|start| {
                    (0..per_loop)
                        .map(|m| unit_vertex((start + m * k) % points, points))
                        .collect()
                })
                .collect()
        }
    }
}

/// Cria uma `Estrela Complexa` `{n/(nitidez+1)}` validando `n >= 5` e a nitidez máxima do tipo.
pub fn create_complex_star(
    cx: f64,
    cy: f64,
    outer_r: f64,
    points: u32,
    sharpness: u32,
) -> Result<Path2D> {
    if points < COMPLEX_STAR_MIN_POINTS {
        return Err(CadError::InvalidGeometry(format!(
            "estrela complexa requer no mínimo {COMPLEX_STAR_MIN_POINTS} pontas"
        )));
    }
    check_size(outer_r, "raio da estrela complexa")?;
    PolygonStarMeta {
        kind: PolygonKind::ComplexStar,
        points,
        sharpness,
        radius: outer_r,
        frame: Transform2D::translate(cx, cy),
    }
    .build_path()
}

// ---------------------------------------------------------------------------
// Meta unificada da entidade
// ---------------------------------------------------------------------------

/// Origem paramétrica de uma entidade (removida em `Ctrl+Q` ou edição livre de nós).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum EntitySourceMeta {
    Rectangle(RectangleMeta),
    EllipseArc(EllipseMeta),
    PolygonStar(PolygonStarMeta),
    BSpline(BSplineMeta),
    CommonShape(CommonShapeMeta),
    Impact(ImpactMeta),
}

impl EntitySourceMeta {
    /// Família da primitiva.
    pub fn kind(&self) -> PrimitiveKind {
        match self {
            Self::Rectangle(_) => PrimitiveKind::Rectangle,
            Self::EllipseArc(_) => PrimitiveKind::Ellipse,
            Self::PolygonStar(_) => PrimitiveKind::Polygon,
            Self::BSpline(_) => PrimitiveKind::BSpline,
            Self::CommonShape(_) => PrimitiveKind::CommonShape,
            Self::Impact(_) => PrimitiveKind::Impact,
        }
    }

    /// Referencial local→mundo (a B-Spline guarda CVs já no mundo: identidade).
    pub fn frame(&self) -> Transform2D {
        match self {
            Self::Rectangle(m) => m.frame,
            Self::EllipseArc(m) => m.frame,
            Self::PolygonStar(m) => m.frame,
            Self::BSpline(_) => Transform2D::identity(),
            Self::CommonShape(m) => m.rect.frame,
            Self::Impact(m) => m.rect.frame,
        }
    }

    /// Regenera a geometria Bézier a partir da meta (`corner_radii`/`style` só afetam retângulos).
    pub fn build_path(&self, corner_radii: Option<[f64; 4]>, style: CornerStyle) -> Result<Path2D> {
        match self {
            Self::Rectangle(m) => m.build_path(corner_radii, style),
            Self::EllipseArc(m) => m.build_path(),
            Self::PolygonStar(m) => m.build_path(),
            Self::BSpline(m) => m.build_path(),
            Self::CommonShape(m) => m.build_path(),
            Self::Impact(m) => m.build_path(),
        }
    }

    /// Compõe a transformação no referencial, dobrando escalas ortogonais nas dimensões.
    /// Retorna o fator de escala dos raios de canto, ou `None` quando a forma degenerou
    /// (o chamador deve então converter a entidade em curvas).
    pub fn apply_transform(&mut self, t: &Transform2D) -> Option<f64> {
        match self {
            Self::Rectangle(m) => m.apply_transform(t),
            Self::EllipseArc(m) => m.apply_transform(t),
            Self::PolygonStar(m) => m.apply_transform(t),
            Self::BSpline(m) => m.apply_transform(t),
            Self::CommonShape(m) => m.apply_transform(t),
            Self::Impact(m) => m.apply_transform(t),
        }
    }

    /// Acesso tipado à meta de elipse.
    pub fn as_ellipse(&self) -> Option<&EllipseMeta> {
        match self {
            Self::EllipseArc(m) => Some(m),
            _ => None,
        }
    }

    /// Acesso tipado à meta de polígono/estrela.
    pub fn as_polygon(&self) -> Option<&PolygonStarMeta> {
        match self {
            Self::PolygonStar(m) => Some(m),
            _ => None,
        }
    }

    /// Acesso tipado à meta de retângulo.
    pub fn as_rectangle(&self) -> Option<&RectangleMeta> {
        match self {
            Self::Rectangle(m) => Some(m),
            _ => None,
        }
    }

    /// Acesso tipado à meta de B-Spline.
    pub fn as_bspline(&self) -> Option<&BSplineMeta> {
        match self {
            Self::BSpline(m) => Some(m),
            _ => None,
        }
    }

    /// Acesso tipado à meta de Forma Comum.
    pub fn as_common_shape(&self) -> Option<&CommonShapeMeta> {
        match self {
            Self::CommonShape(m) => Some(m),
            _ => None,
        }
    }

    /// Acesso tipado à meta de Impacto.
    pub fn as_impact(&self) -> Option<&ImpactMeta> {
        match self {
            Self::Impact(m) => Some(m),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(a: f64, b: f64, tol: f64) -> bool {
        (a - b).abs() <= tol
    }

    fn approx_pt(a: Point2, b: Point2, tol: f64) -> bool {
        a.distance_to(b) <= tol
    }

    #[test]
    fn transform_inverse_round_trips_affine_frames() {
        let t = Transform2D::rotate_deg_around(37.0, Point2::new(5.0, -2.0))
            .then(Transform2D::scale_around(2.0, 0.5, Point2::new(1.0, 1.0)))
            .then(Transform2D::translate(10.0, 4.0));
        let inv = t.inverse().expect("invertible");
        let p = Point2::new(12.5, -7.25);
        assert!(approx_pt(inv.apply(t.apply(p)), p, 1e-9));
        let singular = Transform2D::scale_around(0.0, 1.0, Point2::new(0.0, 0.0));
        assert!(singular.inverse().is_none());
    }

    #[test]
    fn rectangle_three_points_matches_oriented_corners_and_survives_rotation() {
        let meta = RectangleMeta::from_three_points(
            Point2::new(10.0, 10.0),
            Point2::new(40.0, 10.0),
            Point2::new(25.0, -5.0),
        )
        .expect("rect 3pt");
        assert!(approx(meta.width, 30.0, 1e-9));
        assert!(approx(meta.height, 15.0, 1e-9));
        let corners = meta.world_corners();
        assert!(approx_pt(corners[2], Point2::new(40.0, -5.0), 1e-9));

        let mut m = EntitySourceMeta::Rectangle(meta);
        let rot = Transform2D::rotate_deg_around(30.0, Point2::new(0.0, 0.0));
        let factor = m
            .apply_transform(&rot)
            .expect("rotation keeps the rectangle");
        assert!(approx(factor, 1.0, 1e-12));
        let rect = *m.as_rectangle().expect("rect");
        assert!(approx(rect.width, 30.0, 1e-9) && approx(rect.height, 15.0, 1e-9));
        // Corner radii rebuilt in the rotated local frame stay circular (equal handle lengths).
        let path = m
            .build_path(Some([5.0; 4]), CornerStyle::Fillet)
            .expect("path");
        assert_eq!(path.subpaths[0].nodes.len(), 8);

        // Degenerate (zero) scale is reported so the caller converts to curves.
        let mut deg = EntitySourceMeta::Rectangle(meta);
        assert!(deg
            .apply_transform(&Transform2D::scale_around(0.0, 1.0, Point2::new(0.0, 0.0)))
            .is_none());
        assert!(RectangleMeta::from_three_points(
            Point2::new(0.0, 0.0),
            Point2::new(0.05, 0.0),
            Point2::new(0.0, 5.0)
        )
        .is_err());
    }

    #[test]
    fn rectangle_axis_scale_is_folded_into_dimensions_and_radius_factor() {
        let mut m = EntitySourceMeta::Rectangle(
            RectangleMeta::axis_aligned(0.0, 0.0, 20.0, 10.0).expect("rect"),
        );
        let factor = m
            .apply_transform(&Transform2D::scale_around(2.0, 3.0, Point2::new(0.0, 0.0)))
            .expect("non-degenerate");
        assert!(approx(factor, 2.0, 1e-12));
        let r = m.as_rectangle().expect("rect");
        assert!(approx(r.width, 40.0, 1e-9) && approx(r.height, 30.0, 1e-9));
        assert!(approx(r.frame.m[0], 1.0, 1e-12) && approx(r.frame.m[3], 1.0, 1e-12));
    }

    #[test]
    fn ellipse_arc_and_pie_handle_preserve_center_and_radii() {
        let meta = EllipseMeta::axis_aligned(100.0, 50.0, 40.0, 20.0).expect("ellipse");
        assert_eq!(meta.mode, EllipseMode::Full);
        // Full ellipse shows one handle at the start angle (0° = 3 o'clock).
        let (hs, he) = meta.arc_handles_world();
        assert!(approx_pt(hs, Point2::new(140.0, 50.0), 1e-9));
        assert_eq!(hs, he);

        // Dragging clockwise OUTSIDE (towards 6 o'clock) opens an Arc moving the END handle.
        let mut drag = EllipseArcDrag::begin(&meta, ArcHandle::Start);
        let _ = drag.update(Point2::new(150.0, 60.0), false);
        let arc = drag.update(Point2::new(100.0, 95.0), false).expect("arc");
        assert_eq!(arc.mode, EllipseMode::Arc);
        assert!(approx(arc.start_deg, 0.0, 1e-9));
        assert!(approx(arc.end_deg, 270.0, 1e-6), "end = {}", arc.end_deg);
        assert!(approx_pt(arc.center_world(), meta.center_world(), 1e-12));
        assert!(approx(arc.rx, 40.0, 1e-12) && approx(arc.ry, 20.0, 1e-12));
        let arc_path = arc.build_path().expect("arc path");
        assert!(!arc_path.subpaths[0].closed);
        let first = arc_path.subpaths[0].nodes.first().expect("first").pos;
        let last = arc_path.subpaths[0].nodes.last().expect("last").pos;
        assert!(approx_pt(first, Point2::new(140.0, 50.0), 1e-9));
        assert!(approx_pt(last, Point2::new(100.0, 70.0), 1e-9));

        // Crossing INSIDE turns it into a closed Pie through the center, keeping center/radii.
        let pie = drag.update(Point2::new(100.0, 60.0), false).expect("pie");
        assert_eq!(pie.mode, EllipseMode::Pie);
        let pie_path = pie.build_path().expect("pie path");
        assert!(pie_path.subpaths[0].closed);
        let center_node = pie_path.subpaths[0].nodes.last().expect("center").pos;
        assert!(approx_pt(center_node, Point2::new(100.0, 50.0), 1e-9));
        // Every arc node lies exactly on the ellipse.
        for n in &pie_path.subpaths[0].nodes[..pie_path.subpaths[0].nodes.len() - 1] {
            let probe = meta.probe(n.pos).expect("probe");
            assert!(approx(probe.rho, 1.0, 1e-9));
        }

        // Ctrl snaps the dragged angle to 15° steps.
        let mut snap = EllipseArcDrag::begin(&meta, ArcHandle::Start);
        let _ = snap.update(meta.point_at_deg(-10.0), true);
        let snapped = snap.update(meta.point_at_deg(-40.0), true).expect("snap");
        assert!(
            approx(snapped.end_deg, 315.0, 1e-9),
            "end = {}",
            snapped.end_deg
        );
    }

    #[test]
    fn ellipse_counter_clockwise_drag_moves_start_and_arc_handles_are_independent() {
        let meta = EllipseMeta::axis_aligned(0.0, 0.0, 10.0, 10.0).expect("circle");
        let mut drag = EllipseArcDrag::begin(&meta, ArcHandle::Start);
        let _ = drag.update(meta.point_at_deg(20.0), false);
        let opened = drag.update(meta.point_at_deg(60.0), false).expect("opened");
        assert!(approx(opened.start_deg, 60.0, 1e-6));
        assert!(approx(opened.end_deg, 0.0, 1e-6));
        assert!(approx(opened.sweep_deg(), 300.0, 1e-6));

        // On an existing arc only the grabbed END handle moves.
        let arc = meta.with_arc(EllipseMode::Arc, 30.0, 120.0).expect("arc");
        let mut end_drag = EllipseArcDrag::begin(&arc, ArcHandle::End);
        let moved = end_drag
            .update(arc.point_at_deg(150.0), false)
            .expect("moved");
        assert!(approx(moved.start_deg, 30.0, 1e-9));
        assert!(approx(moved.end_deg, 150.0, 1e-6));
        // Sweep never collapses to zero (minimum aperture is preserved).
        let mut collapse = EllipseArcDrag::begin(&arc, ArcHandle::End);
        let _ = collapse.update(arc.point_at_deg(80.0), false);
        let _ = collapse.update(arc.point_at_deg(40.0), false);
        let tiny = collapse
            .update(arc.point_at_deg(10.0), false)
            .expect("tiny");
        assert!(approx(tiny.sweep_deg(), ARC_MIN_SWEEP_DEG, 1e-9));
    }

    #[test]
    fn ellipse_with_arc_validates_angles_and_full_sweep_is_closed() {
        let base = EllipseMeta::axis_aligned(0.0, 0.0, 5.0, 3.0).expect("ellipse");
        assert!(base.with_arc(EllipseMode::Arc, f64::NAN, 10.0).is_err());
        let wrapped = base.with_arc(EllipseMode::Pie, -90.0, 450.0).expect("wrap");
        assert!(approx(wrapped.start_deg, 270.0, 1e-9));
        assert!(approx(wrapped.end_deg, 90.0, 1e-9));
        // Equal angles in Arc mode keep a minimal aperture instead of a zero-length arc.
        let equal = base.with_arc(EllipseMode::Arc, 45.0, 45.0).expect("equal");
        assert!(approx(equal.sweep_deg(), ARC_MIN_SWEEP_DEG, 1e-9));
        assert!(!equal.build_path().expect("p").subpaths[0].closed);
        assert!(EllipseMeta::axis_aligned(0.0, 0.0, 0.0, 3.0).is_err());
    }

    #[test]
    fn ellipse_three_points_is_rotated_and_probe_is_frame_aware() {
        let meta = EllipseMeta::from_three_points(
            Point2::new(0.0, 0.0),
            Point2::new(20.0, 20.0),
            Point2::new(0.0, 20.0),
        )
        .expect("3pt");
        assert!(approx(meta.rx, 200.0_f64.sqrt(), 1e-9));
        let tip = meta.point_at_deg(0.0);
        assert!(approx_pt(tip, Point2::new(20.0, 20.0), 1e-9));
        let probe = meta.probe(Point2::new(20.0, 20.0)).expect("probe");
        assert!(approx(probe.rho, 1.0, 1e-9) && approx(probe.angle_deg, 0.0, 1e-9));
    }

    #[test]
    fn complex_star_enforces_min_5_points_and_sharpness_bounds() {
        assert!(create_complex_star(0.0, 0.0, 10.0, 4, 1).is_err());
        assert!(create_complex_star(0.0, 0.0, 10.0, 5, 0).is_err());
        assert_eq!(max_sharpness(PolygonKind::ComplexStar, 5), 1);
        assert!(create_complex_star(0.0, 0.0, 10.0, 5, 2).is_err());
        assert_eq!(max_sharpness(PolygonKind::ComplexStar, 9), 3);
        assert_eq!(max_sharpness(PolygonKind::Star, 9), 99);
        assert_eq!(max_sharpness(PolygonKind::Polygon, 9), 0);

        // Pentagram {5/2}: one closed self-crossing loop with 5 nodes on the circumcircle.
        let penta = create_complex_star(0.0, 0.0, 10.0, 5, 1).expect("pentagram");
        assert_eq!(penta.subpaths.len(), 1);
        assert_eq!(penta.subpaths[0].nodes.len(), 5);
        assert!(penta.subpaths[0].closed);
        for n in &penta.subpaths[0].nodes {
            assert!(approx(n.pos.x.hypot(n.pos.y), 10.0, 1e-9));
        }
        // Hexagram {6/2} = two disjoint closed triangles (no duplicated edges).
        let hexa = create_complex_star(0.0, 0.0, 10.0, 6, 1).expect("hexagram");
        assert_eq!(hexa.subpaths.len(), 2);
        assert!(hexa.subpaths.iter().all(|s| s.closed && s.nodes.len() == 3));
        // {9/4} reaches the max sharpness and visits all 9 vertices once.
        let nine = create_complex_star(0.0, 0.0, 10.0, 9, 3).expect("{9/4}");
        assert_eq!(nine.subpaths.len(), 1);
        assert_eq!(nine.subpaths[0].nodes.len(), 9);

        // Sanitizing clamps points and sharpness to the type limits.
        let s = PolygonStarMeta::new(0.0, 0.0, 10.0, PolygonKind::ComplexStar, 3, 50)
            .expect("sanitized");
        assert_eq!(s.points, 5);
        assert_eq!(s.sharpness, 1);
        let big = PolygonStarMeta::new(0.0, 0.0, 10.0, PolygonKind::Star, 900, 0).expect("big");
        assert_eq!(big.points, POLYGON_MAX_POINTS);
        assert_eq!(big.sharpness, STAR_MIN_SHARPNESS);
    }

    #[test]
    fn polygon_cache_returns_shared_loops_for_identical_parameters() {
        let a = polygon_unit_loops(PolygonKind::Star, 7, 40).expect("a");
        let b = polygon_unit_loops(PolygonKind::Star, 7, 40).expect("b");
        assert!(Arc::ptr_eq(&a, &b));
        assert_eq!(a[0].len(), 14);
        assert!(polygon_unit_loops(PolygonKind::Polygon, 2, 0).is_err());
        assert!(polygon_unit_loops(PolygonKind::Star, 5, 100).is_err());
    }

    #[test]
    fn star_sharpness_controls_inner_radius_monotonically() {
        let soft = star_inner_ratio(5, 10);
        let sharp = star_inner_ratio(5, 90);
        assert!(soft > sharp && sharp > 0.0);
        assert_eq!(star_sharpness_from_inner_ratio(5, soft), 10);
        let meta = PolygonStarMeta::new(0.0, 0.0, 20.0, PolygonKind::Star, 5, 50).expect("star");
        let path = meta.build_path().expect("path");
        assert_eq!(path.subpaths[0].nodes.len(), 10);
        let inner = path.subpaths[0].nodes[1].pos;
        assert!(approx(
            inner.x.hypot(inner.y),
            20.0 * star_inner_ratio(5, 50),
            1e-9
        ));
        // Top vertex first, like the Corel polygon tool.
        assert!(approx_pt(
            path.subpaths[0].nodes[0].pos,
            Point2::new(0.0, -20.0),
            1e-9
        ));
    }

    #[test]
    fn polygon_fitted_to_box_matches_drag_box_exactly() {
        let a = Point2::new(10.0, 20.0);
        let b = Point2::new(70.0, 50.0);
        let meta = PolygonStarMeta::fitted_to_box(a, b, PolygonKind::Star, 5, 50).expect("fit");
        let bb = meta.build_path().expect("p").bbox(0.001).expect("bb");
        assert!(approx(bb.min_x, 10.0, 1e-9) && approx(bb.max_x, 70.0, 1e-9));
        assert!(approx(bb.min_y, 20.0, 1e-9) && approx(bb.max_y, 50.0, 1e-9));
        // Square box (Ctrl) keeps a regular polygon: uniform scale folded into the radius.
        let sq = PolygonStarMeta::fitted_to_box(
            Point2::new(0.0, 0.0),
            Point2::new(40.0, 40.0),
            PolygonKind::Polygon,
            4,
            0,
        )
        .expect("square box");
        assert!(approx(sq.radius, 20.0, 1e-9));
        assert!(PolygonStarMeta::fitted_to_box(
            a,
            Point2::new(10.0, 80.0),
            PolygonKind::Polygon,
            5,
            0
        )
        .is_err());
    }

    #[test]
    fn polygon_uniform_scale_folds_radius_and_non_uniform_keeps_frame() {
        let mut uni = EntitySourceMeta::PolygonStar(
            PolygonStarMeta::new(10.0, 10.0, 5.0, PolygonKind::Polygon, 6, 0).expect("hex"),
        );
        uni.apply_transform(&Transform2D::scale_around(
            3.0,
            3.0,
            Point2::new(10.0, 10.0),
        ))
        .expect("scaled");
        let p = uni.as_polygon().expect("poly");
        assert!(approx(p.radius, 15.0, 1e-9));
        assert!(approx_pt(p.center_world(), Point2::new(10.0, 10.0), 1e-9));

        let mut squash = EntitySourceMeta::PolygonStar(
            PolygonStarMeta::new(0.0, 0.0, 5.0, PolygonKind::Polygon, 4, 0).expect("square"),
        );
        squash
            .apply_transform(&Transform2D::scale_around(2.0, 1.0, Point2::new(0.0, 0.0)))
            .expect("squash");
        let sq = squash.as_polygon().expect("poly");
        assert!(approx(sq.radius, 5.0, 1e-12));
        let path = squash.build_path(None, CornerStyle::Fillet).expect("path");
        let bb = path.bbox(0.01).expect("bb");
        assert!(approx(bb.width(), 20.0, 1e-9) && approx(bb.height(), 10.0, 1e-9));
    }

    #[test]
    fn polygon_regular_in_box_stays_regular_and_centered_inside_box() {
        let a = Point2::new(10.0, 10.0);
        let b = Point2::new(50.0, 50.0);
        let meta = PolygonStarMeta::regular_in_box(a, b, PolygonKind::Polygon, 5, 0)
            .expect("regular pentagon");
        // Regular: uniform frame (no residual non-uniform scale), all vertices on one circle.
        let c = meta.center_world();
        let path = meta.build_path().expect("path");
        let pts: Vec<Point2> = path.subpaths[0].nodes.iter().map(|n| n.pos).collect();
        let r0 = c.distance_to(pts[0]);
        for p in &pts {
            assert!((c.distance_to(*p) - r0).abs() < 1e-9);
        }
        let bb = path.bbox(0.01).expect("bbox");
        assert!(bb.min_x >= 10.0 - 1e-9 && bb.max_x <= 50.0 + 1e-9);
        assert!(bb.min_y >= 10.0 - 1e-9 && bb.max_y <= 50.0 + 1e-9);
        // Touches the box on the constraining axis and is centered on the other.
        let touches_w = (bb.width() - 40.0).abs() < 1e-6;
        let touches_h = (bb.height() - 40.0).abs() < 1e-6;
        assert!(touches_w || touches_h);
        assert!((bb.center().x - 30.0).abs() < 1e-6 && (bb.center().y - 30.0).abs() < 1e-6);
    }
}
