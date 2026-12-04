//! Arredondamento de **cantos vivos** de qualquer `Path2D` (equivalente *clean-room* ao docker
//! *Fillet/Scallop/Chamfer* do CorelDRAW).
//!
//! - Funciona em cantos entre **retas e curvas**: cada segmento adjacente é aparado ao longo do
//!   próprio comprimento (de Casteljau) e o canto recebe um trecho de ligação.
//! - **Fillet:** arco tangente às duas direções; o valor é o **raio** (`recuo = r / tan(θ/2)`),
//!   exatamente circular entre retas.
//! - **Scallop:** arco côncavo centrado no canto original; o valor é o raio (= recuo).
//! - **Chamfer:** corte reto; o valor é o recuo ao longo de cada lado.
//! - O recuo nunca passa da metade de um segmento, então cantos vizinhos não se cruzam.
//!
//! Em 90° os três estilos coincidem com [`crate::rectangle_with_4_radii_styled`].

use crate::geometry::{BezierNode, NodeType, Path2D, Point2, SubPath, Transform2D};
use crate::nodes::CornerStyle;
use serde::{Deserialize, Serialize};

/// Desvio mínimo de tangente (graus) para um nó ser considerado canto vivo.
pub const SHARP_CORNER_MIN_DEFLECTION_DEG: f64 = 2.0;
/// Desvio máximo (graus): retornos quase completos (espinhos de 180°) não são arredondados.
const SHARP_CORNER_MAX_DEFLECTION_DEG: f64 = 176.0;
/// Fração máxima de cada segmento consumida pelo recuo de um canto.
const MAX_SETBACK_FRACTION: f64 = 0.5;
const EPS: f64 = 1e-9;
const KAPPA_DIV: f64 = 4.0 / 3.0;

/// Arredondamento vivo aplicado sobre a geometria de origem de uma entidade.
///
/// `base = None` quando a origem é a meta paramétrica (polígono, setor, forma comum...);
/// `Some(path)` guarda a curva original de cantos vivos para objetos livres. O estilo é o
/// `corner_style` da entidade. O arredondamento é "assado" em `Ctrl+Q` ou edição de nós.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CornerRounding {
    /// Raio padrão de todos os cantos vivos.
    pub radius: f64,
    #[serde(default)]
    pub base: Option<Path2D>,
    /// Raios individuais (`Ctrl` + bolinha na `F10`) que substituem o padrão em cantos
    /// específicos da geometria de origem. Nunca repete o valor do padrão.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub overrides: Vec<CornerOverride>,
}

/// Raio individual de um canto `(subpath, nó)` da geometria de origem.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CornerOverride {
    pub subpath: usize,
    pub node: usize,
    pub radius: f64,
}

impl CornerRounding {
    /// Raio efetivo do canto `(subpath, nó)` (individual ou o padrão).
    pub fn radius_at(&self, subpath: usize, node: usize) -> f64 {
        self.overrides
            .iter()
            .find(|o| o.subpath == subpath && o.node == node)
            .map_or(self.radius, |o| o.radius)
    }

    /// `true` se todos os cantos usam o mesmo raio (sem individuais).
    pub fn is_uniform(&self) -> bool {
        self.overrides.is_empty()
    }

    /// `true` se algum canto tem raio positivo.
    pub fn is_active(&self) -> bool {
        self.radius > 0.0 || self.overrides.iter().any(|o| o.radius > 0.0)
    }

    /// Escala todos os raios (padrão e individuais).
    pub fn scale_radii(&mut self, k: f64) {
        self.radius *= k;
        for o in &mut self.overrides {
            o.radius *= k;
        }
    }

    /// Normaliza: raios finitos `>= 0`, um individual por canto, sem repetir o padrão.
    pub fn normalized(mut self) -> Self {
        self.radius = if self.radius.is_finite() { self.radius.max(0.0) } else { 0.0 };
        let mut out: Vec<CornerOverride> = Vec::with_capacity(self.overrides.len());
        for o in self.overrides {
            let r = if o.radius.is_finite() { o.radius.max(0.0) } else { 0.0 };
            out.retain(|x| !(x.subpath == o.subpath && x.node == o.node));
            if (r - self.radius).abs() > 1e-9 {
                out.push(CornerOverride { radius: r, ..o });
            }
        }
        out.sort_by_key(|o| (o.subpath, o.node));
        self.overrides = out;
        self
    }
}

/// Menor fator de escala linear de `t` (rotações = 1): usado para escalar raios de canto.
pub fn linear_min_scale(t: &Transform2D) -> f64 {
    let [a, b, c, d, _, _] = t.m;
    let su = a.hypot(b);
    let sv = c.hypot(d);
    let s = su.min(sv);
    if (s - 1.0).abs() <= 1e-12 {
        1.0
    } else {
        s
    }
}

/// Segmento cúbico (ou reta quando `line`).
#[derive(Debug, Clone, Copy)]
struct Seg {
    p: [Point2; 4],
    line: bool,
}

fn lerp(a: Point2, b: Point2, t: f64) -> Point2 {
    Point2::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t)
}

fn sub(a: Point2, b: Point2) -> Point2 {
    Point2::new(a.x - b.x, a.y - b.y)
}

fn add_scaled(a: Point2, d: Point2, s: f64) -> Point2 {
    Point2::new(a.x + d.x * s, a.y + d.y * s)
}

fn norm(v: Point2) -> Option<Point2> {
    let l = v.x.hypot(v.y);
    (l > EPS && l.is_finite()).then(|| Point2::new(v.x / l, v.y / l))
}

fn dot(a: Point2, b: Point2) -> f64 {
    a.x * b.x + a.y * b.y
}

impl Seg {
    fn from_nodes(a: &BezierNode, b: &BezierNode) -> Self {
        let h_out = a.handle_out.filter(|h| h.distance_to(a.pos) > EPS);
        let h_in = b.handle_in.filter(|h| h.distance_to(b.pos) > EPS);
        match (h_out, h_in) {
            (None, None) => Self {
                p: [
                    a.pos,
                    lerp(a.pos, b.pos, 1.0 / 3.0),
                    lerp(a.pos, b.pos, 2.0 / 3.0),
                    b.pos,
                ],
                line: true,
            },
            _ => Self {
                p: [a.pos, h_out.unwrap_or(a.pos), h_in.unwrap_or(b.pos), b.pos],
                line: false,
            },
        }
    }

    fn eval(&self, t: f64) -> Point2 {
        let [p0, p1, p2, p3] = self.p;
        let a = lerp(p0, p1, t);
        let b = lerp(p1, p2, t);
        let c = lerp(p2, p3, t);
        lerp(lerp(a, b, t), lerp(b, c, t), t)
    }

    /// Direção de saída no início (unitária), robusta a alças nulas.
    fn start_dir(&self) -> Option<Point2> {
        let [p0, p1, p2, p3] = self.p;
        norm(sub(p1, p0))
            .or_else(|| norm(sub(p2, p0)))
            .or_else(|| norm(sub(p3, p0)))
    }

    /// Direção de chegada no fim (unitária, sentido do percurso).
    fn end_dir(&self) -> Option<Point2> {
        let [p0, p1, p2, p3] = self.p;
        norm(sub(p3, p2))
            .or_else(|| norm(sub(p3, p1)))
            .or_else(|| norm(sub(p3, p0)))
    }

    /// Direção do percurso no parâmetro `t`.
    fn dir_at(&self, t: f64) -> Option<Point2> {
        if self.line {
            return norm(sub(self.p[3], self.p[0]));
        }
        let [p0, p1, p2, p3] = self.p;
        let u = 1.0 - t;
        let d = Point2::new(
            3.0 * u * u * (p1.x - p0.x) + 6.0 * u * t * (p2.x - p1.x) + 3.0 * t * t * (p3.x - p2.x),
            3.0 * u * u * (p1.y - p0.y) + 6.0 * u * t * (p2.y - p1.y) + 3.0 * t * t * (p3.y - p2.y),
        );
        norm(d).or_else(|| {
            if t < 0.5 {
                self.start_dir()
            } else {
                self.end_dir()
            }
        })
    }

    /// Tabela (t, comprimento acumulado) para converter distância em parâmetro.
    fn length_table(&self) -> Vec<(f64, f64)> {
        if self.line {
            return vec![(0.0, 0.0), (1.0, self.p[0].distance_to(self.p[3]))];
        }
        const N: usize = 48;
        let mut out = Vec::with_capacity(N + 1);
        let mut acc = 0.0;
        let mut prev = self.p[0];
        out.push((0.0, 0.0));
        for i in 1..=N {
            let t = i as f64 / N as f64;
            let q = self.eval(t);
            acc += prev.distance_to(q);
            prev = q;
            out.push((t, acc));
        }
        out
    }

    fn length(&self) -> f64 {
        self.length_table().last().map(|v| v.1).unwrap_or(0.0)
    }

    /// Parâmetro `t` a uma distância `d` (ao longo da curva) do início.
    fn t_at_distance(&self, table: &[(f64, f64)], d: f64) -> f64 {
        let total = table.last().map(|v| v.1).unwrap_or(0.0);
        if total <= EPS {
            return 0.0;
        }
        let d = d.clamp(0.0, total);
        for w in table.windows(2) {
            let (t0, l0) = w[0];
            let (t1, l1) = w[1];
            if d <= l1 {
                let span = (l1 - l0).max(EPS);
                return t0 + (t1 - t0) * ((d - l0) / span);
            }
        }
        1.0
    }

    /// Trecho `[t0, t1]` (de Casteljau).
    fn sub_segment(&self, t0: f64, t1: f64) -> Self {
        if self.line {
            let a = lerp(self.p[0], self.p[3], t0);
            let b = lerp(self.p[0], self.p[3], t1);
            return Self {
                p: [a, lerp(a, b, 1.0 / 3.0), lerp(a, b, 2.0 / 3.0), b],
                line: true,
            };
        }
        let right = split(self.p, t0).1;
        let span = 1.0 - t0;
        let local = if span <= EPS {
            0.0
        } else {
            ((t1 - t0) / span).clamp(0.0, 1.0)
        };
        Self {
            p: split(right, local).0,
            line: false,
        }
    }
}

fn split(p: [Point2; 4], t: f64) -> ([Point2; 4], [Point2; 4]) {
    let a = lerp(p[0], p[1], t);
    let b = lerp(p[1], p[2], t);
    let c = lerp(p[2], p[3], t);
    let d = lerp(a, b, t);
    let e = lerp(b, c, t);
    let f = lerp(d, e, t);
    ([p[0], a, d, f], [f, e, c, p[3]])
}

/// Peça da cadeia de saída. `join_type` é o tipo do nó no **fim** da peça.
#[derive(Debug, Clone, Copy)]
struct Piece {
    seg: Seg,
    end_type: NodeType,
}

/// `true` se o nó `i` do subpath é um canto vivo elegível.
fn corner_deflection(segs: &[Seg], i_prev: usize, i_next: usize) -> Option<f64> {
    let tin = segs[i_prev].end_dir()?;
    let tout = segs[i_next].start_dir()?;
    let defl = dot(tin, tout).clamp(-1.0, 1.0).acos();
    let min = SHARP_CORNER_MIN_DEFLECTION_DEG.to_radians();
    let max = SHARP_CORNER_MAX_DEFLECTION_DEG.to_radians();
    (defl >= min && defl <= max).then_some(defl)
}

/// Conta os cantos vivos de um caminho (útil para habilitar a UI de arredondamento).
pub fn count_sharp_corners(path: &Path2D) -> usize {
    let mut n_corners = 0;
    for sp in &path.subpaths {
        let n = sp.nodes.len();
        let seg_count = if sp.closed { n } else { n.saturating_sub(1) };
        if seg_count < 2 && !(sp.closed && n >= 2) {
            continue;
        }
        let segs: Vec<Seg> = (0..seg_count)
            .map(|i| Seg::from_nodes(&sp.nodes[i], &sp.nodes[(i + 1) % n]))
            .collect();
        for i in 0..n {
            let (prev, next) = if sp.closed {
                ((i + seg_count - 1) % seg_count, i % seg_count)
            } else if i == 0 || i + 1 >= n {
                continue;
            } else {
                (i - 1, i)
            };
            if corner_deflection(&segs, prev, next).is_some() {
                n_corners += 1;
            }
        }
    }
    n_corners
}

/// Recuo (distância do vértice ao início do arco, medida em cada lado) para `radius`.
///
/// Filete: `r / tan(θ/2)` (tangente ao arco). Concha/Chanfro: `r`. Limitado a `limit`.
fn corner_setback(radius: f64, style: CornerStyle, half_angle: f64, limit: f64) -> f64 {
    let wanted = match style {
        CornerStyle::Fillet => radius / half_angle.tan().max(1e-6),
        CornerStyle::Scallop | CornerStyle::Chamfer => radius,
    };
    wanted.min(limit).max(0.0)
}

/// Canto vivo elegível ao arredondamento, com a geometria da alça de arraste ("bolinha").
///
/// A alça fica na **bissetriz** do canto, no ponto cuja projeção em cada lado cai exatamente
/// no início do arco (para o Filete é o centro do arco, como a alça do retângulo).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SharpCorner {
    /// Índice do subpath.
    pub subpath: usize,
    /// Índice do nó (vértice) no subpath.
    pub node: usize,
    /// Posição do vértice vivo.
    pub pos: Point2,
    /// Bissetriz unitária, apontando para o lado do centro do arco.
    pub bisector: Point2,
    /// Metade do ângulo interno do canto (rad, em `(0, π/2)`).
    pub half_angle: f64,
    /// Recuo máximo permitido (fração do menor lado adjacente).
    pub max_setback: f64,
}

impl SharpCorner {
    /// Recuo efetivo do arco para `radius` (já limitado pelos lados adjacentes).
    pub fn setback_for(&self, radius: f64, style: CornerStyle) -> f64 {
        if !radius.is_finite() || radius <= 0.0 {
            return 0.0;
        }
        corner_setback(radius, style, self.half_angle, self.max_setback)
    }

    /// Maior raio que ainda altera este canto (acima dele o recuo satura).
    pub fn max_radius(&self, style: CornerStyle) -> f64 {
        match style {
            CornerStyle::Fillet => self.max_setback * self.half_angle.tan(),
            CornerStyle::Scallop | CornerStyle::Chamfer => self.max_setback,
        }
    }

    /// Distância da alça ao vértice, ao longo da bissetriz, para um recuo `setback`.
    fn handle_distance(&self, setback: f64) -> f64 {
        setback / self.half_angle.cos().max(1e-6)
    }

    /// Posição da alça para `radius`, deslocada `offset` além do ponto geométrico na bissetriz
    /// (mantém a alça fora do nó do vértice e faz ela seguir o cursor 1:1 no arrasto).
    pub fn handle_point(&self, radius: f64, style: CornerStyle, offset: f64) -> Point2 {
        let d = self.handle_distance(self.setback_for(radius, style)) + offset.max(0.0);
        add_scaled(self.pos, self.bisector, d)
    }

    /// Raio cuja alça (com o mesmo `offset`) projeta-se em `p` sobre a bissetriz
    /// (inverso exato de [`Self::handle_point`] até o limite dos lados).
    pub fn radius_from_point(&self, p: Point2, style: CornerStyle, offset: f64) -> f64 {
        let along = dot(sub(p, self.pos), self.bisector) - offset.max(0.0);
        let setback = (along * self.half_angle.cos()).clamp(0.0, self.max_setback);
        match style {
            CornerStyle::Fillet => setback * self.half_angle.tan(),
            CornerStyle::Scallop | CornerStyle::Chamfer => setback,
        }
    }
}

/// Cantos vivos de `path` (mesma regra de [`round_sharp_corners`] e [`count_sharp_corners`]).
pub fn sharp_corners(path: &Path2D) -> Vec<SharpCorner> {
    let mut out = Vec::new();
    for (sp_idx, sp) in path.subpaths.iter().enumerate() {
        let n = sp.nodes.len();
        let seg_count = if sp.closed { n } else { n.saturating_sub(1) };
        if n < 2 || seg_count < 2 {
            continue;
        }
        let segs: Vec<Seg> = (0..seg_count)
            .map(|i| Seg::from_nodes(&sp.nodes[i], &sp.nodes[(i + 1) % n]))
            .collect();
        let lens: Vec<f64> = segs.iter().map(Seg::length).collect();
        for i in 0..n {
            let (prev, next) = if sp.closed {
                ((i + seg_count - 1) % seg_count, i % seg_count)
            } else if i == 0 || i + 1 >= n {
                continue;
            } else {
                (i - 1, i)
            };
            let Some(defl) = corner_deflection(&segs, prev, next) else {
                continue;
            };
            let (Some(tin), Some(tout)) = (segs[prev].end_dir(), segs[next].start_dir()) else {
                continue;
            };
            // Direções que saem do vértice para os dois lados; a soma aponta para o centro.
            let to_prev = Point2::new(-tin.x, -tin.y);
            let Some(bisector) = norm(Point2::new(to_prev.x + tout.x, to_prev.y + tout.y)) else {
                continue;
            };
            out.push(SharpCorner {
                subpath: sp_idx,
                node: i,
                pos: sp.nodes[i].pos,
                bisector,
                half_angle: (std::f64::consts::PI - defl) * 0.5,
                max_setback: MAX_SETBACK_FRACTION * lens[prev].min(lens[next]),
            });
        }
    }
    out
}

/// Arredonda os cantos vivos de `path` com `radius` e `style`.
///
/// `only_nodes = Some(..)` limita aos nós `(subpath, nó)` indicados. Nós suaves, extremidades
/// de caminhos abertos e espinhos de quase 180° ficam intactos. `radius <= 0` devolve o caminho.
pub fn round_sharp_corners(
    path: &Path2D,
    radius: f64,
    style: CornerStyle,
    only_nodes: Option<&[(usize, usize)]>,
) -> Path2D {
    if !radius.is_finite() || radius <= 1e-6 {
        return path.clone();
    }
    round_sharp_corners_with(path, style, |sp_idx, node| match only_nodes {
        Some(filter) if !filter.contains(&(sp_idx, node)) => 0.0,
        _ => radius,
    })
}

/// Arredonda cada canto vivo com o raio dado por `radius_at(subpath, nó)` (`<= 0` mantém o
/// canto). Base do arredondamento com raios individuais por canto.
pub fn round_sharp_corners_with(
    path: &Path2D,
    style: CornerStyle,
    radius_at: impl Fn(usize, usize) -> f64,
) -> Path2D {
    let subpaths = path
        .subpaths
        .iter()
        .enumerate()
        .map(|(sp_idx, sp)| round_subpath(sp, sp_idx, style, &radius_at))
        .collect();
    Path2D { subpaths }
}

fn round_subpath(
    sp: &SubPath,
    sp_idx: usize,
    style: CornerStyle,
    radius_at: &dyn Fn(usize, usize) -> f64,
) -> SubPath {
    let n = sp.nodes.len();
    let seg_count = if sp.closed { n } else { n.saturating_sub(1) };
    if n < 2 || seg_count < 2 {
        return sp.clone();
    }
    let segs: Vec<Seg> = (0..seg_count)
        .map(|i| Seg::from_nodes(&sp.nodes[i], &sp.nodes[(i + 1) % n]))
        .collect();
    let tables: Vec<Vec<(f64, f64)>> = segs.iter().map(Seg::length_table).collect();
    let lens: Vec<f64> = tables
        .iter()
        .map(|t| t.last().map(|v| v.1).unwrap_or(0.0))
        .collect();

    // Recuo de cada nó (0 = canto mantido).
    let mut setback = vec![0.0_f64; n];
    for (i, sb) in setback.iter_mut().enumerate() {
        let radius = radius_at(sp_idx, i);
        if !radius.is_finite() || radius <= 1e-6 {
            continue;
        }
        let (prev, next) = if sp.closed {
            ((i + seg_count - 1) % seg_count, i % seg_count)
        } else if i == 0 || i + 1 >= n {
            continue;
        } else {
            (i - 1, i)
        };
        let Some(defl) = corner_deflection(&segs, prev, next) else {
            continue;
        };
        let half = (std::f64::consts::PI - defl) * 0.5;
        let limit = MAX_SETBACK_FRACTION * lens[prev].min(lens[next]);
        let d = corner_setback(radius, style, half, limit);
        if d > 1e-6 {
            *sb = d;
        }
    }
    if setback.iter().all(|d| *d <= 0.0) {
        return sp.clone();
    }

    // Trecho mantido de cada segmento.
    let kept: Vec<Seg> = (0..seg_count)
        .map(|s| {
            let start_node = s;
            let end_node = (s + 1) % n;
            let t0 = segs[s].t_at_distance(&tables[s], setback[start_node]);
            let t1 = segs[s].t_at_distance(&tables[s], lens[s] - setback[end_node]);
            if t1 <= t0 + 1e-9 {
                let p = segs[s].eval(t0);
                Seg {
                    p: [p, p, p, p],
                    line: true,
                }
            } else {
                segs[s].sub_segment(t0, t1)
            }
        })
        .collect();

    // Cadeia de peças: kept[0], canto 1, kept[1], ..., (fechado: canto 0 no fim).
    let mut pieces: Vec<Piece> = Vec::with_capacity(seg_count * 2);
    for s in 0..seg_count {
        let end_node = (s + 1) % n;
        let corner_here = setback[end_node] > 0.0 && (sp.closed || end_node + 1 < n);
        let kseg = kept[s];
        let is_zero = kseg.p[0].distance_to(kseg.p[3]) <= 1e-9 && kseg.line;
        if !is_zero {
            let end_type = if corner_here {
                match style {
                    CornerStyle::Fillet => NodeType::Smooth,
                    _ => NodeType::Cusp,
                }
            } else if end_node < n {
                sp.nodes[end_node].node_type
            } else {
                NodeType::Cusp
            };
            pieces.push(Piece {
                seg: kseg,
                end_type,
            });
        }
        if corner_here {
            let next_s = (s + 1) % seg_count;
            let e = segs[s].eval(segs[s].t_at_distance(&tables[s], lens[s] - setback[end_node]));
            let st =
                segs[next_s].eval(segs[next_s].t_at_distance(&tables[next_s], setback[end_node]));
            let t_e =
                segs[s].dir_at(segs[s].t_at_distance(&tables[s], lens[s] - setback[end_node]));
            let t_s =
                segs[next_s].dir_at(segs[next_s].t_at_distance(&tables[next_s], setback[end_node]));
            let corner = sp.nodes[end_node].pos;
            let blend = corner_blend(e, st, t_e, t_s, corner, style);
            pieces.push(Piece {
                seg: blend,
                end_type: match style {
                    CornerStyle::Fillet => NodeType::Smooth,
                    _ => NodeType::Cusp,
                },
            });
        }
    }
    if pieces.is_empty() {
        return sp.clone();
    }
    // Fechado com canto no nó 0: a cadeia começa nesse arco (o início continua junto do nó 0).
    if sp.closed && setback[0] > 0.0 {
        pieces.rotate_right(1);
    }

    // Peças -> nós Bézier.
    let first = pieces[0].seg.p[0];
    let start_type = if sp.closed {
        pieces.last().map(|p| p.end_type).unwrap_or(NodeType::Cusp)
    } else {
        sp.nodes[0].node_type
    };
    let mut nodes = vec![BezierNode {
        pos: first,
        handle_in: None,
        handle_out: None,
        node_type: start_type,
    }];
    let last_idx = pieces.len() - 1;
    for (k, piece) in pieces.iter().enumerate() {
        let [_, p1, p2, p3] = piece.seg.p;
        if !piece.seg.line {
            if let Some(prev) = nodes.last_mut() {
                prev.handle_out = Some(p1);
            }
        }
        if sp.closed && k == last_idx {
            // Fecha no primeiro nó: a alça de entrada vai para ele.
            if !piece.seg.line {
                nodes[0].handle_in = Some(p2);
            }
            break;
        }
        nodes.push(BezierNode {
            pos: p3,
            handle_in: (!piece.seg.line).then_some(p2),
            handle_out: None,
            node_type: piece.end_type,
        });
    }
    SubPath {
        nodes,
        closed: sp.closed,
    }
}

/// Trecho que liga `e` (fim do lado anterior) a `s` (início do lado seguinte).
fn corner_blend(
    e: Point2,
    s: Point2,
    t_e: Option<Point2>,
    t_s: Option<Point2>,
    corner: Point2,
    style: CornerStyle,
) -> Seg {
    let straight = || Seg {
        p: [e, lerp(e, s, 1.0 / 3.0), lerp(e, s, 2.0 / 3.0), s],
        line: true,
    };
    let chord = e.distance_to(s);
    if chord <= 1e-9 {
        return straight();
    }
    match style {
        CornerStyle::Chamfer => straight(),
        CornerStyle::Fillet => {
            let (Some(te), Some(ts)) = (t_e, t_s) else {
                return straight();
            };
            let sweep = dot(te, ts).clamp(-1.0, 1.0).acos();
            if sweep < 1e-4 {
                return straight();
            }
            let r = chord / (2.0 * (sweep * 0.5).sin());
            let k = KAPPA_DIV * (sweep * 0.25).tan() * r;
            Seg {
                p: [e, add_scaled(e, te, k), add_scaled(s, ts, -k), s],
                line: false,
            }
        }
        CornerStyle::Scallop => {
            let (Some(ue), Some(us)) = (norm(sub(e, corner)), norm(sub(s, corner))) else {
                return straight();
            };
            let r = 0.5 * (e.distance_to(corner) + s.distance_to(corner));
            let sweep = dot(ue, us).clamp(-1.0, 1.0).acos();
            if sweep < 1e-4 {
                return straight();
            }
            // Tangentes do círculo centrado no canto, viradas uma para a outra.
            let te = norm(sub(us, Point2::new(ue.x * dot(us, ue), ue.y * dot(us, ue))));
            let ts = norm(sub(ue, Point2::new(us.x * dot(ue, us), us.y * dot(ue, us))));
            let (Some(te), Some(ts)) = (te, ts) else {
                return straight();
            };
            let k = KAPPA_DIV * (sweep * 0.25).tan() * r;
            Seg {
                p: [e, add_scaled(e, te, k), add_scaled(s, ts, k), s],
                line: false,
            }
        }
    }
}

/// Comprimento aproximado de um caminho (soma dos segmentos).
pub fn path_length(path: &Path2D) -> f64 {
    let mut total = 0.0;
    for sp in &path.subpaths {
        let n = sp.nodes.len();
        let seg_count = if sp.closed { n } else { n.saturating_sub(1) };
        for i in 0..seg_count {
            total += Seg::from_nodes(&sp.nodes[i], &sp.nodes[(i + 1) % n]).length();
        }
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nodes::rectangle_with_4_radii_styled;

    fn square(size: f64) -> Path2D {
        Path2D::polyline(
            &[
                Point2::new(0.0, 0.0),
                Point2::new(size, 0.0),
                Point2::new(size, size),
                Point2::new(0.0, size),
            ],
            true,
        )
        .expect("square")
    }

    fn hexagon(r: f64) -> Path2D {
        Path2D::regular_polygon(0.0, 0.0, r, 6).expect("hexagon")
    }

    fn max_dev(a: &Path2D, b: &Path2D) -> f64 {
        let fa = a.flatten(0.01);
        let fb = b.flatten(0.01);
        let pts_b: Vec<Point2> = fb.iter().flat_map(|(p, _)| p.clone()).collect();
        fa.iter()
            .flat_map(|(p, _)| p.clone())
            .map(|p| {
                pts_b
                    .iter()
                    .map(|q| p.distance_to(*q))
                    .fold(f64::INFINITY, f64::min)
            })
            .fold(0.0, f64::max)
    }

    #[test]
    fn sharp_corner_handle_sits_on_fillet_center_and_round_trips_radius() {
        let corners = sharp_corners(&square(10.0));
        assert_eq!(corners.len(), 4);
        let c0 = corners
            .iter()
            .find(|c| c.pos.distance_to(Point2::new(0.0, 0.0)) < 1e-9)
            .expect("canto na origem");
        assert!((c0.half_angle - std::f64::consts::FRAC_PI_4).abs() < 1e-9);
        // Bissetriz para dentro do quadrado.
        assert!(c0.bisector.x > 0.7 && c0.bisector.y > 0.7);

        // Filete: a alça é o centro do arco (r, r), exatamente como a alça do retângulo.
        let h = c0.handle_point(2.0, CornerStyle::Fillet, 0.0);
        assert!(h.distance_to(Point2::new(2.0, 2.0)) < 1e-9, "{h:?}");
        assert!((c0.radius_from_point(h, CornerStyle::Fillet, 0.0) - 2.0).abs() < 1e-9);
        assert!((c0.max_radius(CornerStyle::Fillet) - 5.0).abs() < 1e-9);
        // O arco gerado fica a `r` do centro em todos os pontos do canto.
        let rounded = round_sharp_corners(&square(10.0), 2.0, CornerStyle::Fillet, None);
        let near: Vec<Point2> = rounded
            .flatten(0.001)
            .iter()
            .flat_map(|(pts, _)| pts.clone())
            .filter(|p| p.x < 2.0 - 1e-6 && p.y < 2.0 - 1e-6)
            .collect();
        assert!(!near.is_empty());
        for p in near {
            assert!((p.distance_to(h) - 2.0).abs() < 0.01, "{p:?}");
        }

        // Concha/Chanfro: recuo = r; a alça projeta no início do corte em cada lado.
        for style in [CornerStyle::Scallop, CornerStyle::Chamfer] {
            let h = c0.handle_point(3.0, style, 0.0);
            assert!(h.distance_to(Point2::new(3.0, 3.0)) < 1e-9, "{style:?} {h:?}");
            assert!((c0.radius_from_point(h, style, 0.0) - 3.0).abs() < 1e-9);
        }
        // Afastamento: raio 0 fica a `offset` do vértice e o inverso compensa o mesmo afastamento.
        let h0 = c0.handle_point(0.0, CornerStyle::Fillet, 1.5);
        assert!((h0.distance_to(c0.pos) - 1.5).abs() < 1e-9);
        assert!(c0.radius_from_point(h0, CornerStyle::Fillet, 1.5).abs() < 1e-12);
        let h2 = c0.handle_point(2.0, CornerStyle::Fillet, 1.5);
        assert!((c0.radius_from_point(h2, CornerStyle::Fillet, 1.5) - 2.0).abs() < 1e-9);
        assert!(c0.radius_from_point(c0.pos, CornerStyle::Fillet, 0.0).abs() < 1e-12);
        // Além do limite dos lados o raio satura.
        let far = Point2::new(40.0, 40.0);
        assert!((c0.radius_from_point(far, CornerStyle::Fillet, 0.0) - 5.0).abs() < 1e-9);
    }

    #[test]
    fn sharp_corners_cover_polygons_and_concave_star_vertices() {
        let hex = sharp_corners(&hexagon(30.0));
        assert_eq!(hex.len(), 6);
        for c in &hex {
            // Vértice convexo: a bissetriz aponta para o centro do hexágono.
            let to_center = Point2::new(-c.pos.x, -c.pos.y);
            assert!(dot(c.bisector, to_center) > 0.0);
            assert!((c.half_angle - 60_f64.to_radians()).abs() < 1e-6);
        }
        let mut pts = Vec::new();
        for i in 0..12 {
            let a = std::f64::consts::PI * 2.0 * i as f64 / 12.0;
            let r = if i % 2 == 0 { 40.0 } else { 16.0 };
            pts.push(Point2::new(r * a.cos(), r * a.sin()));
        }
        let star = Path2D::polyline(&pts, true).expect("star");
        let corners = sharp_corners(&star);
        assert_eq!(corners.len(), 12);
        assert_eq!(corners.len(), count_sharp_corners(&star));
        for c in &corners {
            let to_center = Point2::new(-c.pos.x, -c.pos.y);
            let outer = c.pos.distance_to(Point2::new(0.0, 0.0)) > 30.0;
            // Pontas: centro do arco para dentro; vales (côncavos): para fora.
            assert_eq!(dot(c.bisector, to_center) > 0.0, outer, "{c:?}");
        }
        // Linha aberta: as extremidades nunca são cantos.
        let open = Path2D::polyline(
            &[
                Point2::new(0.0, 0.0),
                Point2::new(10.0, 0.0),
                Point2::new(10.0, 10.0),
            ],
            false,
        )
        .expect("open");
        let oc = sharp_corners(&open);
        assert_eq!(oc.len(), 1);
        assert_eq!(oc[0].node, 1);
    }

    #[test]
    fn rounding_square_matches_parametric_rectangle_for_every_style() {
        for style in [
            CornerStyle::Fillet,
            CornerStyle::Scallop,
            CornerStyle::Chamfer,
        ] {
            let rounded = round_sharp_corners(&square(40.0), 6.0, style, None);
            let reference =
                rectangle_with_4_radii_styled(0.0, 0.0, 40.0, 40.0, [6.0; 4], style).expect("ref");
            assert_eq!(rounded.subpaths[0].nodes.len(), 8, "{style:?}");
            assert!(max_dev(&rounded, &reference) < 0.05, "{style:?}");
        }
    }

    #[test]
    fn fillet_on_hexagon_is_tangent_circle_of_requested_radius() {
        let r = 5.0;
        let rounded = round_sharp_corners(&hexagon(30.0), r, CornerStyle::Fillet, None);
        assert_eq!(rounded.subpaths[0].nodes.len(), 12);
        // Each arc midpoint lies exactly `r` from its fillet center (on the corner bisector).
        let nodes = &rounded.subpaths[0].nodes;
        // Node 0's fillet comes first (nodes 0..1), then side 0, then node 1's fillet (2..3).
        let (a, b) = (nodes[2], nodes[3]);
        let seg = Seg::from_nodes(&a, &b);
        let mid = seg.eval(0.5);
        // Original corner = node 1 of the hexagon (nodes 1..2 of the result are its fillet).
        let corner = hexagon(30.0).subpaths[0].nodes[1].pos;
        let dir = norm(sub(Point2::new(0.0, 0.0), corner)).expect("dir");
        let interior = 120f64.to_radians();
        let center = add_scaled(corner, dir, r / (interior * 0.5).sin());
        assert!(
            (mid.distance_to(center) - r).abs() < 0.02,
            "{}",
            mid.distance_to(center)
        );
        assert!((a.pos.distance_to(center) - r).abs() < 1e-6);
        assert!((b.pos.distance_to(center) - r).abs() < 1e-6);
    }

    #[test]
    fn rounding_handles_corners_between_curves_and_keeps_smooth_nodes() {
        // Two arcs meeting at a sharp cusp (lens shape) plus a smooth closed circle.
        let lens = Path2D {
            subpaths: vec![SubPath {
                nodes: vec![
                    BezierNode {
                        pos: Point2::new(0.0, 0.0),
                        handle_in: Some(Point2::new(10.0, 12.0)),
                        handle_out: Some(Point2::new(10.0, -12.0)),
                        node_type: NodeType::Cusp,
                    },
                    BezierNode {
                        pos: Point2::new(40.0, 0.0),
                        handle_in: Some(Point2::new(30.0, -12.0)),
                        handle_out: Some(Point2::new(30.0, 12.0)),
                        node_type: NodeType::Cusp,
                    },
                ],
                closed: true,
            }],
        };
        assert_eq!(count_sharp_corners(&lens), 2);
        let rounded = round_sharp_corners(&lens, 3.0, CornerStyle::Fillet, None);
        assert_eq!(rounded.subpaths[0].nodes.len(), 4);
        assert_eq!(
            count_sharp_corners(&rounded),
            0,
            "fillet leaves no sharp corner"
        );
        let circle = Path2D::ellipse(0.0, 0.0, 10.0, 10.0).expect("circle");
        assert_eq!(count_sharp_corners(&circle), 0);
        assert_eq!(
            round_sharp_corners(&circle, 3.0, CornerStyle::Fillet, None),
            circle
        );
    }

    #[test]
    fn setback_is_limited_so_neighbor_corners_never_overlap_and_filter_works() {
        let tri = Path2D::polyline(
            &[
                Point2::new(0.0, 0.0),
                Point2::new(10.0, 0.0),
                Point2::new(5.0, 8.0),
            ],
            true,
        )
        .expect("tri");
        let rounded = round_sharp_corners(&tri, 500.0, CornerStyle::Fillet, None);
        // Setbacks are capped at half of each side: on the two equal sides the fillets meet
        // tangentially (side collapses), so 3 arcs + the remainder of the base = 4 nodes, no
        // sharp corner left and the geometry stays inside the original triangle bbox.
        assert_eq!(rounded.subpaths[0].nodes.len(), 4);
        assert_eq!(count_sharp_corners(&rounded), 0);
        let bb = rounded.bbox(0.01).expect("bb");
        assert!(bb.min_x >= -1e-6 && bb.max_x <= 10.0 + 1e-6 && bb.max_y <= 8.0 + 1e-6);
        let only_first = round_sharp_corners(&tri, 1.0, CornerStyle::Chamfer, Some(&[(0, 0)]));
        assert_eq!(only_first.subpaths[0].nodes.len(), 4);
        // Open path endpoints are never rounded.
        let open = Path2D::polyline(
            &[
                Point2::new(0.0, 0.0),
                Point2::new(10.0, 0.0),
                Point2::new(10.0, 10.0),
            ],
            false,
        )
        .expect("open");
        let r = round_sharp_corners(&open, 2.0, CornerStyle::Fillet, None);
        assert_eq!(r.subpaths[0].nodes.len(), 4);
        assert_eq!(r.subpaths[0].nodes[0].pos, Point2::new(0.0, 0.0));
        assert_eq!(r.subpaths[0].nodes[3].pos, Point2::new(10.0, 10.0));
        assert!((path_length(&open) - 20.0).abs() < 1e-9);
    }
}
