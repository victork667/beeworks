use crate::geometry::{BezierNode, CadError, NodeType, Path2D, Point2, Result, SubPath};
use serde::{Deserialize, Serialize};
use std::f64::consts::TAU;

const KAPPA: f64 = 0.552_284_749_830_793_6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EllipseMode {
    Full,
    Pie,
    Arc,
}

fn check_node(path: &Path2D, sp_idx: usize, node_idx: usize) -> Result<()> {
    let sp = path
        .subpaths
        .get(sp_idx)
        .ok_or_else(|| CadError::InvalidGeometry("subpath index out of bounds".into()))?;
    if node_idx >= sp.nodes.len() {
        return Err(CadError::InvalidGeometry("node index out of bounds".into()));
    }
    Ok(())
}

/// Moves a single Bézier node and its attached control handles by `(dx, dy)`.
pub fn move_node(
    path: &mut Path2D,
    sp_idx: usize,
    node_idx: usize,
    dx: f64,
    dy: f64,
) -> Result<()> {
    check_node(path, sp_idx, node_idx)?;
    let n = &mut path.subpaths[sp_idx].nodes[node_idx];
    n.pos.x += dx;
    n.pos.y += dy;
    if let Some(h) = &mut n.handle_in {
        h.x += dx;
        h.y += dy;
    }
    if let Some(h) = &mut n.handle_out {
        h.x += dx;
        h.y += dy;
    }
    Ok(())
}

/// Moves either `handle_out` or `handle_in`, enforcing `Smooth` / `Symmetrical` continuity.
pub fn move_node_handle(
    path: &mut Path2D,
    sp_idx: usize,
    node_idx: usize,
    is_out: bool,
    new_pos: Point2,
) -> Result<()> {
    check_node(path, sp_idx, node_idx)?;
    let n = &mut path.subpaths[sp_idx].nodes[node_idx];
    if is_out {
        n.set_handle_out(Some(new_pos));
    } else {
        n.set_handle_in(Some(new_pos));
    }
    Ok(())
}

/// Changes `NodeType` and re-aligns handles immediately if `Smooth` or `Symmetrical`.
pub fn set_node_type(
    path: &mut Path2D,
    sp_idx: usize,
    node_idx: usize,
    node_type: NodeType,
) -> Result<()> {
    check_node(path, sp_idx, node_idx)?;
    let n = &mut path.subpaths[sp_idx].nodes[node_idx];
    n.node_type = node_type;
    if let Some(h_out) = n.handle_out {
        n.set_handle_out(Some(h_out));
    } else if let Some(h_in) = n.handle_in {
        n.set_handle_in(Some(h_in));
    }
    Ok(())
}

/// Inserts a new node on segment `seg_idx` at `t in (0, 1)` using exact De Casteljau split.
pub fn insert_node_de_casteljau(
    path: &mut Path2D,
    sp_idx: usize,
    seg_idx: usize,
    t: f64,
) -> Result<usize> {
    let sp = path
        .subpaths
        .get_mut(sp_idx)
        .ok_or_else(|| CadError::InvalidGeometry("subpath index out of bounds".into()))?;
    let n = sp.nodes.len();
    let max_seg = if sp.closed { n } else { n.saturating_sub(1) };
    if n < 2 || seg_idx >= max_seg {
        return Err(CadError::InvalidGeometry("segment index out of bounds".into()));
    }
    let t = t.clamp(0.05, 0.95);
    let next_idx = (seg_idx + 1) % n;
    let a = sp.nodes[seg_idx];
    let b = sp.nodes[next_idx];

    let new_node = match (a.handle_out, b.handle_in) {
        (None, None) => BezierNode::corner(a.pos.lerp(b.pos, t)),
        (h_out_opt, h_in_opt) => {
            let p0 = a.pos;
            let p1 = h_out_opt.unwrap_or(a.pos);
            let p2 = h_in_opt.unwrap_or(b.pos);
            let p3 = b.pos;

            let p01 = p0.lerp(p1, t);
            let p12 = p1.lerp(p2, t);
            let p23 = p2.lerp(p3, t);
            let p012 = p01.lerp(p12, t);
            let p123 = p12.lerp(p23, t);
            let p0123 = p012.lerp(p123, t);

            sp.nodes[seg_idx].handle_out = Some(p01);
            sp.nodes[next_idx].handle_in = Some(p23);

            BezierNode {
                pos: p0123,
                handle_in: Some(p012),
                handle_out: Some(p123),
                node_type: NodeType::Smooth,
            }
        }
    };

    let insert_pos = seg_idx + 1;
    sp.nodes.insert(insert_pos, new_node);
    Ok(insert_pos)
}

/// Removes `node_idx` from subpath if remaining node count stays valid (`>= 3` closed, `>= 2` open).
pub fn delete_node(path: &mut Path2D, sp_idx: usize, node_idx: usize) -> Result<()> {
    check_node(path, sp_idx, node_idx)?;
    let sp = &mut path.subpaths[sp_idx];
    let min_keep = if sp.closed { 3 } else { 2 };
    if sp.nodes.len() <= min_keep {
        return Err(CadError::InvalidGeometry(format!(
            "cannot remove node: subpath requires at least {min_keep} nodes"
        )));
    }
    sp.nodes.remove(node_idx);
    Ok(())
}

/// Converts segment `seg_idx` into a straight line segment (`handle_out = None`, `next.handle_in = None`).
pub fn segment_to_line(path: &mut Path2D, sp_idx: usize, seg_idx: usize) -> Result<()> {
    let sp = path
        .subpaths
        .get_mut(sp_idx)
        .ok_or_else(|| CadError::InvalidGeometry("subpath index out of bounds".into()))?;
    let n = sp.nodes.len();
    let max_seg = if sp.closed { n } else { n.saturating_sub(1) };
    if seg_idx >= max_seg {
        return Err(CadError::InvalidGeometry("segment index out of bounds".into()));
    }
    let next_idx = (seg_idx + 1) % n;
    sp.nodes[seg_idx].handle_out = None;
    sp.nodes[next_idx].handle_in = None;
    Ok(())
}

/// Converts a straight segment `seg_idx` into a cubic Bézier curve with 1/3-2/3 handles.
pub fn segment_to_curve(path: &mut Path2D, sp_idx: usize, seg_idx: usize) -> Result<()> {
    let sp = path
        .subpaths
        .get_mut(sp_idx)
        .ok_or_else(|| CadError::InvalidGeometry("subpath index out of bounds".into()))?;
    let n = sp.nodes.len();
    let max_seg = if sp.closed { n } else { n.saturating_sub(1) };
    if seg_idx >= max_seg {
        return Err(CadError::InvalidGeometry("segment index out of bounds".into()));
    }
    let next_idx = (seg_idx + 1) % n;
    let a = sp.nodes[seg_idx].pos;
    let b = sp.nodes[next_idx].pos;
    if sp.nodes[seg_idx].handle_out.is_none() {
        sp.nodes[seg_idx].handle_out = Some(a.lerp(b, 1.0 / 3.0));
    }
    if sp.nodes[next_idx].handle_in.is_none() {
        sp.nodes[next_idx].handle_in = Some(a.lerp(b, 2.0 / 3.0));
    }
    Ok(())
}

/// Updates `handle_out` of `seg_idx` and `handle_in` of the next node directly (CorelDRAW F10 direct curve drag).
pub fn set_segment_handles(
    path: &mut Path2D,
    sp_idx: usize,
    seg_idx: usize,
    handle_out: Point2,
    handle_in: Point2,
) -> Result<()> {
    let sp = path
        .subpaths
        .get_mut(sp_idx)
        .ok_or_else(|| CadError::InvalidGeometry("subpath index out of bounds".into()))?;
    let n = sp.nodes.len();
    let max_seg = if sp.closed { n } else { n.saturating_sub(1) };
    if seg_idx >= max_seg || n < 2 {
        return Err(CadError::InvalidGeometry("segment index out of bounds".into()));
    }
    let next_idx = (seg_idx + 1) % n;
    sp.nodes[seg_idx].handle_out = Some(handle_out);
    sp.nodes[next_idx].handle_in = Some(handle_in);
    Ok(())
}

pub fn close_subpath(path: &mut Path2D, sp_idx: usize) -> Result<()> {
    let sp = path
        .subpaths
        .get_mut(sp_idx)
        .ok_or_else(|| CadError::InvalidGeometry("subpath index out of bounds".into()))?;
    if sp.nodes.len() < 3 {
        return Err(CadError::InvalidGeometry(
            "closing a curve requires at least 3 nodes".into(),
        ));
    }
    sp.closed = true;
    Ok(())
}

/// Joins endpoint nodes of an open subpath if within `tol_mm` (or marks closed).
pub fn join_end_nodes(path: &mut Path2D, sp_idx: usize, tol_mm: f64) -> Result<()> {
    let sp = path
        .subpaths
        .get_mut(sp_idx)
        .ok_or_else(|| CadError::InvalidGeometry("subpath index out of bounds".into()))?;
    if sp.nodes.len() < 2 {
        return Err(CadError::InvalidGeometry("too few nodes".into()));
    }
    let first = sp.nodes[0].pos;
    let last_idx = sp.nodes.len() - 1;
    if first.distance_to(sp.nodes[last_idx].pos) <= tol_mm && sp.nodes.len() >= 3 {
        let last_in = sp.nodes[last_idx].handle_in;
        sp.nodes[0].handle_in = last_in;
        sp.nodes.pop();
        sp.closed = true;
    } else if sp.nodes.len() >= 3 {
        sp.closed = true;
    }
    Ok(())
}

/// Breaks a closed curve at `node_idx` into an open curve, or splits an open curve at `node_idx`.
pub fn break_subpath_at_node(path: &mut Path2D, sp_idx: usize, node_idx: usize) -> Result<()> {
    check_node(path, sp_idx, node_idx)?;
    let sp = &mut path.subpaths[sp_idx];
    if sp.closed {
        sp.nodes.rotate_left(node_idx);
        let first = sp.nodes[0];
        sp.nodes.push(first);
        sp.closed = false;
        return Ok(());
    }
    if node_idx == 0 || node_idx + 1 >= sp.nodes.len() {
        return Err(CadError::InvalidGeometry(
            "cannot break open curve at an endpoint".into(),
        ));
    }
    let right_nodes = sp.nodes.split_off(node_idx);
    let split_pt = right_nodes[0];
    sp.nodes.push(split_pt);
    let mut new_right = right_nodes;
    if !new_right.is_empty() {
        new_right[0].handle_in = None;
    }
    path.subpaths.insert(
        sp_idx + 1,
        SubPath {
            nodes: new_right,
            closed: false,
        },
    );
    Ok(())
}

pub fn reverse_subpath(path: &mut Path2D, sp_idx: usize) -> Result<()> {
    let sp = path
        .subpaths
        .get_mut(sp_idx)
        .ok_or_else(|| CadError::InvalidGeometry("subpath index out of bounds".into()))?;
    sp.reverse();
    Ok(())
}

/// Rotates closed subpath vertices so `node_idx` becomes index 0 (the laser pierce point).
pub fn set_start_node(path: &mut Path2D, sp_idx: usize, node_idx: usize) -> Result<()> {
    check_node(path, sp_idx, node_idx)?;
    let sp = &mut path.subpaths[sp_idx];
    if !sp.closed {
        return Err(CadError::InvalidGeometry(
            "only closed subpaths can rotate their start node".into(),
        ));
    }
    sp.nodes.rotate_left(node_idx);
    Ok(())
}

fn perp_dist(p: Point2, a: Point2, b: Point2) -> f64 {
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let len = (dx * dx + dy * dy).sqrt();
    if len <= 1e-9 {
        return p.distance_to(a);
    }
    ((p.x - a.x) * dy - (p.y - a.y) * dx).abs() / len
}

/// Ramer-Douglas-Peucker polyline simplification for freehand sketches (`F5`).
pub fn simplify_polyline_rdp(pts: &[Point2], tol_mm: f64) -> Vec<Point2> {
    if pts.len() < 3 {
        return pts.to_vec();
    }
    let first = pts[0];
    let last = pts[pts.len() - 1];
    let mut max_d = 0.0;
    let mut max_idx = 0usize;
    for (i, &p) in pts.iter().enumerate().take(pts.len() - 1).skip(1) {
        let d = perp_dist(p, first, last);
        if d > max_d {
            max_d = d;
            max_idx = i;
        }
    }
    if max_d > tol_mm {
        let mut left = simplify_polyline_rdp(&pts[..=max_idx], tol_mm);
        let right = simplify_polyline_rdp(&pts[max_idx..], tol_mm);
        left.pop();
        left.extend(right);
        left
    } else {
        vec![first, last]
    }
}

/// Creates a regular polygon (`is_star == false`) or Corel-style star (`is_star == true`).
pub fn create_star_or_polygon(
    cx: f64,
    cy: f64,
    outer_r: f64,
    inner_ratio: f64,
    sides: usize,
    is_star: bool,
) -> Result<Path2D> {
    if sides < 3 || !outer_r.is_finite() || outer_r <= 0.0 {
        return Err(CadError::InvalidGeometry(
            "polygon/star requires sides >= 3 and outer_r > 0".into(),
        ));
    }
    if !is_star {
        return Path2D::regular_polygon(cx, cy, outer_r, sides);
    }
    let ratio = inner_ratio.clamp(0.1, 0.95);
    let inner_r = outer_r * ratio;
    let total = sides * 2;
    let mut pts = Vec::with_capacity(total);
    for i in 0..total {
        let ang = (i as f64) * (TAU / total as f64) - TAU * 0.25;
        let r = if i % 2 == 0 { outer_r } else { inner_r };
        pts.push(Point2::new(cx + r * ang.cos(), cy + r * ang.sin()));
    }
    Path2D::polyline(&pts, true)
}

/// Creates a full ellipse, closed pie sector, or open arc between `start_deg` and `end_deg` using exact cubic Bézier arcs.
pub fn create_ellipse_mode(
    cx: f64,
    cy: f64,
    rx: f64,
    ry: f64,
    start_deg: f64,
    end_deg: f64,
    mode: EllipseMode,
) -> Result<Path2D> {
    if rx <= 0.0 || ry <= 0.0 || !rx.is_finite() || !ry.is_finite() {
        return Err(CadError::InvalidGeometry(
            "ellipse radii must be positive".into(),
        ));
    }
    if !start_deg.is_finite() || !end_deg.is_finite() {
        return Err(CadError::InvalidGeometry(
            "ellipse angles must be finite".into(),
        ));
    }
    if mode == EllipseMode::Full {
        return Path2D::ellipse(cx, cy, rx, ry);
    }
    let mut sweep = (end_deg - start_deg).to_radians();
    if sweep.abs() < 1e-6 {
        sweep = TAU;
    }
    let s = start_deg.to_radians();
    let seg_count = ((sweep.abs() / std::f64::consts::FRAC_PI_2).ceil() as usize).clamp(1, 16);
    let d_ang = sweep / (seg_count as f64);
    let alpha = (4.0 / 3.0) * (d_ang / 4.0).tan();

    let mut nodes: Vec<BezierNode> = Vec::with_capacity(seg_count + 2);
    for i in 0..=seg_count {
        let a = s + d_ang * (i as f64);
        let cos_a = a.cos();
        let sin_a = a.sin();
        let pos = Point2::new(cx + rx * cos_a, cy + ry * sin_a);
        let tx = -rx * sin_a;
        let ty = ry * cos_a;
        let handle_in = if i > 0 {
            Some(Point2::new(pos.x - alpha * tx, pos.y - alpha * ty))
        } else {
            None
        };
        let handle_out = if i < seg_count {
            Some(Point2::new(pos.x + alpha * tx, pos.y + alpha * ty))
        } else {
            None
        };
        let node_type = if i == 0 || i == seg_count {
            NodeType::Cusp
        } else {
            NodeType::Smooth
        };
        nodes.push(BezierNode {
            pos,
            handle_in,
            handle_out,
            node_type,
        });
    }
    let closed = mode == EllipseMode::Pie;
    if closed {
        nodes.push(BezierNode::corner(Point2::new(cx, cy)));
    }
    Ok(Path2D {
        subpaths: vec![SubPath { nodes, closed }],
    })
}

/// Creates a rectangle with 4 independent corner radii (`[top_left, top_right, bottom_right, bottom_left]`).
pub fn rectangle_with_4_radii(
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    radii: [f64; 4],
) -> Result<Path2D> {
    if !w.is_finite() || !h.is_finite() || w <= 0.0 || h <= 0.0 {
        return Err(CadError::InvalidGeometry(
            "rectangle width and height must be positive".into(),
        ));
    }
    let max_r = w.min(h) * 0.5;
    let [r_tl, r_tr, r_br, r_bl] = radii.map(|r| r.clamp(0.0, max_r));
    if r_tl <= 1e-9 && r_tr <= 1e-9 && r_br <= 1e-9 && r_bl <= 1e-9 {
        return Path2D::rectangle(x, y, w, h, 0.0);
    }
    let mut nodes = Vec::with_capacity(8);

    // Top-left corner
    if r_tl > 1e-9 {
        let k = r_tl * KAPPA;
        nodes.push(BezierNode {
            pos: Point2::new(x, y + r_tl),
            handle_in: None,
            handle_out: Some(Point2::new(x, y + r_tl - k)),
            node_type: NodeType::Smooth,
        });
        nodes.push(BezierNode {
            pos: Point2::new(x + r_tl, y),
            handle_in: Some(Point2::new(x + r_tl - k, y)),
            handle_out: None,
            node_type: NodeType::Smooth,
        });
    } else {
        nodes.push(BezierNode::corner(Point2::new(x, y)));
    }

    // Top-right corner
    if r_tr > 1e-9 {
        let k = r_tr * KAPPA;
        nodes.push(BezierNode {
            pos: Point2::new(x + w - r_tr, y),
            handle_in: None,
            handle_out: Some(Point2::new(x + w - r_tr + k, y)),
            node_type: NodeType::Smooth,
        });
        nodes.push(BezierNode {
            pos: Point2::new(x + w, y + r_tr),
            handle_in: Some(Point2::new(x + w, y + r_tr - k)),
            handle_out: None,
            node_type: NodeType::Smooth,
        });
    } else {
        nodes.push(BezierNode::corner(Point2::new(x + w, y)));
    }

    // Bottom-right corner
    if r_br > 1e-9 {
        let k = r_br * KAPPA;
        nodes.push(BezierNode {
            pos: Point2::new(x + w, y + h - r_br),
            handle_in: None,
            handle_out: Some(Point2::new(x + w, y + h - r_br + k)),
            node_type: NodeType::Smooth,
        });
        nodes.push(BezierNode {
            pos: Point2::new(x + w - r_br, y + h),
            handle_in: Some(Point2::new(x + w - r_br + k, y + h)),
            handle_out: None,
            node_type: NodeType::Smooth,
        });
    } else {
        nodes.push(BezierNode::corner(Point2::new(x + w, y + h)));
    }

    // Bottom-left corner
    if r_bl > 1e-9 {
        let k = r_bl * KAPPA;
        nodes.push(BezierNode {
            pos: Point2::new(x + r_bl, y + h),
            handle_in: None,
            handle_out: Some(Point2::new(x + r_bl - k, y + h)),
            node_type: NodeType::Smooth,
        });
        nodes.push(BezierNode {
            pos: Point2::new(x, y + h - r_bl),
            handle_in: Some(Point2::new(x, y + h - r_bl + k)),
            handle_out: None,
            node_type: NodeType::Smooth,
        });
    } else {
        nodes.push(BezierNode::corner(Point2::new(x, y + h)));
    }

    Ok(Path2D {
        subpaths: vec![SubPath { nodes, closed: true }],
    })
}

/// Moves multiple Bézier nodes `(subpath_idx, node_idx)` together by `(dx, dy)`.
pub fn move_nodes_batch(
    path: &mut Path2D,
    nodes: &[(usize, usize)],
    dx: f64,
    dy: f64,
) -> Result<()> {
    for &(sp_idx, node_idx) in nodes {
        move_node(path, sp_idx, node_idx, dx, dy)?;
    }
    Ok(())
}

/// Rounds sharp straight-line corners across any `Path2D` (closed or open) into smooth cubic Bézier arcs.
/// When `only_nodes` is `Some`, only those `(subpath_idx, node_idx)` corners are rounded.
pub fn fillet_path_corners(
    path: &Path2D,
    radius_mm: f64,
    only_nodes: Option<&[(usize, usize)]>,
) -> Path2D {
    if !radius_mm.is_finite() || radius_mm <= 1e-4 {
        return path.clone();
    }
    let mut out_subpaths = Vec::with_capacity(path.subpaths.len());
    for (sp_idx, sp) in path.subpaths.iter().enumerate() {
        let n = sp.nodes.len();
        if n < 3 {
            out_subpaths.push(sp.clone());
            continue;
        }
        let mut new_nodes: Vec<BezierNode> = Vec::with_capacity(n * 2);
        for i in 0..n {
            let curr = &sp.nodes[i];
            let eligible_index = sp.closed || (i > 0 && i + 1 < n);
            let in_filter = match only_nodes {
                Some(filter) => filter.contains(&(sp_idx, i)),
                None => true,
            };
            if !eligible_index || !in_filter || curr.handle_in.is_some() || curr.handle_out.is_some() {
                new_nodes.push(*curr);
                continue;
            }
            let prev = &sp.nodes[(i + n - 1) % n];
            let next = &sp.nodes[(i + 1) % n];
            if prev.handle_out.is_some() || next.handle_in.is_some() {
                new_nodes.push(*curr);
                continue;
            }
            let vpx = prev.pos.x - curr.pos.x;
            let vpy = prev.pos.y - curr.pos.y;
            let vnx = next.pos.x - curr.pos.x;
            let vny = next.pos.y - curr.pos.y;
            let len_p = vpx.hypot(vpy);
            let len_n = vnx.hypot(vny);
            if len_p < 1e-5 || len_n < 1e-5 {
                new_nodes.push(*curr);
                continue;
            }
            let upx = vpx / len_p;
            let upy = vpy / len_p;
            let unx = vnx / len_n;
            let uny = vny / len_n;
            let dot = (upx * unx + upy * uny).clamp(-1.0, 1.0);
            let theta = dot.acos();
            if theta < 0.05 || theta > std::f64::consts::PI - 0.05 {
                new_nodes.push(*curr);
                continue;
            }
            let tan_half = (theta * 0.5).tan();
            if tan_half <= 1e-6 {
                new_nodes.push(*curr);
                continue;
            }
            let d = (radius_mm / tan_half).min(len_p.min(len_n) * 0.45);
            if d <= 1e-5 {
                new_nodes.push(*curr);
                continue;
            }
            let r_eff = d * tan_half;
            let sweep = std::f64::consts::PI - theta;
            let k = (4.0 / 3.0) * (sweep * 0.25).tan() * r_eff;
            let t1 = Point2::new(curr.pos.x + upx * d, curr.pos.y + upy * d);
            let t2 = Point2::new(curr.pos.x + unx * d, curr.pos.y + uny * d);
            new_nodes.push(BezierNode {
                pos: t1,
                handle_in: None,
                handle_out: Some(Point2::new(t1.x - upx * k, t1.y - upy * k)),
                node_type: NodeType::Smooth,
            });
            new_nodes.push(BezierNode {
                pos: t2,
                handle_in: Some(Point2::new(t2.x - unx * k, t2.y - uny * k)),
                handle_out: None,
                node_type: NodeType::Smooth,
            });
        }
        out_subpaths.push(SubPath {
            nodes: new_nodes,
            closed: sp.closed,
        });
    }
    Path2D {
        subpaths: out_subpaths,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CommonShapeKind {
    #[default]
    Arrow,
    Heart,
    Badge,
    Cross,
    HexBolt,
    Banner,
}

/// Creates an oriented 3-point rectangle (`p1 -> p2` defines base width/angle, `p3` defines perpendicular height).
pub fn create_rect_3_points(p1: Point2, p2: Point2, p3: Point2) -> Result<Path2D> {
    let dx = p2.x - p1.x;
    let dy = p2.y - p1.y;
    let len = dx.hypot(dy);
    if !len.is_finite() || len < 0.2 {
        return Err(CadError::InvalidGeometry(
            "3-point rectangle base requires distance >= 0.2 mm".into(),
        ));
    }
    let ux = dx / len;
    let uy = dy / len;
    let nx = -uy;
    let ny = ux;
    let h = (p3.x - p1.x) * nx + (p3.y - p1.y) * ny;
    if !h.is_finite() || h.abs() < 0.2 {
        return Err(CadError::InvalidGeometry(
            "3-point rectangle height must be >= 0.2 mm".into(),
        ));
    }
    let p4 = Point2::new(p1.x + nx * h, p1.y + ny * h);
    let p3_rect = Point2::new(p2.x + nx * h, p2.y + ny * h);
    Path2D::polyline(&[p1, p2, p3_rect, p4], true)
}

/// Creates an oriented 3-point ellipse (`p1 -> p2` defines major axis, `p3` defines perpendicular radius).
pub fn create_ellipse_3_points(p1: Point2, p2: Point2, p3: Point2) -> Result<Path2D> {
    let dx = p2.x - p1.x;
    let dy = p2.y - p1.y;
    let len = dx.hypot(dy);
    if !len.is_finite() || len < 0.2 {
        return Err(CadError::InvalidGeometry(
            "3-point ellipse axis requires distance >= 0.2 mm".into(),
        ));
    }
    let cx = (p1.x + p2.x) * 0.5;
    let cy = (p1.y + p2.y) * 0.5;
    let rx = len * 0.5;
    let ux = dx / len;
    let uy = dy / len;
    let nx = -uy;
    let ny = ux;
    let ry = ((p3.x - cx) * nx + (p3.y - cy) * ny).abs().max(0.2);
    let angle = dy.atan2(dx);
    let mut path = Path2D::ellipse(0.0, 0.0, rx, ry)?;
    let cos_a = angle.cos();
    let sin_a = angle.sin();
    let map_pt = |pt: Point2| Point2::new(cx + pt.x * cos_a - pt.y * sin_a, cy + pt.x * sin_a + pt.y * cos_a);
    for sp in &mut path.subpaths {
        for n in &mut sp.nodes {
            n.pos = map_pt(n.pos);
            n.handle_in = n.handle_in.map(map_pt);
            n.handle_out = n.handle_out.map(map_pt);
        }
    }
    Ok(path)
}

/// Creates a continuous Corel-style spiral (`logarithmic = false` for Archimedian, `true` for expanding growth).
pub fn create_spiral(
    cx: f64,
    cy: f64,
    max_radius_mm: f64,
    turns: usize,
    logarithmic: bool,
) -> Result<Path2D> {
    if !max_radius_mm.is_finite() || max_radius_mm < 1.0 {
        return Err(CadError::InvalidGeometry(
            "spiral radius must be >= 1.0 mm".into(),
        ));
    }
    let t_count = turns.clamp(1, 30);
    let steps_per_turn = 36usize;
    let total_steps = t_count * steps_per_turn;
    let mut pts = Vec::with_capacity(total_steps + 1);
    for i in 0..=total_steps {
        let frac = i as f64 / total_steps as f64;
        let ang = frac * (t_count as f64) * TAU;
        let r = if logarithmic {
            let growth = (1.0_f64 + 8.0 * frac).ln() / (9.0_f64).ln();
            max_radius_mm * growth
        } else {
            max_radius_mm * frac
        };
        pts.push(Point2::new(cx + r * ang.cos(), cy + r * ang.sin()));
    }
    Path2D::polyline(&pts, false)
}

/// Creates common Corel-style preset vector shapes inside `(x, y, w, h)`.
pub fn create_common_shape(
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    kind: CommonShapeKind,
) -> Result<Path2D> {
    if !w.is_finite() || !h.is_finite() || w < 1.0 || h < 1.0 {
        return Err(CadError::InvalidGeometry(
            "common shape width and height must be >= 1.0 mm".into(),
        ));
    }
    let pts: Vec<Point2> = match kind {
        CommonShapeKind::Arrow => vec![
            Point2::new(x, y + h * 0.28),
            Point2::new(x + w * 0.60, y + h * 0.28),
            Point2::new(x + w * 0.60, y),
            Point2::new(x + w, y + h * 0.50),
            Point2::new(x + w * 0.60, y + h),
            Point2::new(x + w * 0.60, y + h * 0.72),
            Point2::new(x, y + h * 0.72),
        ],
        CommonShapeKind::Cross => {
            let ax = w * 0.34;
            let bx = w * 0.66;
            let ay = h * 0.34;
            let by = h * 0.66;
            vec![
                Point2::new(x + ax, y),
                Point2::new(x + bx, y),
                Point2::new(x + bx, y + ay),
                Point2::new(x + w, y + ay),
                Point2::new(x + w, y + by),
                Point2::new(x + bx, y + by),
                Point2::new(x + bx, y + h),
                Point2::new(x + ax, y + h),
                Point2::new(x + ax, y + by),
                Point2::new(x, y + by),
                Point2::new(x, y + ay),
                Point2::new(x + ax, y + ay),
            ]
        }
        CommonShapeKind::Badge => vec![
            Point2::new(x + w * 0.15, y),
            Point2::new(x + w * 0.85, y),
            Point2::new(x + w, y + h * 0.22),
            Point2::new(x + w, y + h * 0.70),
            Point2::new(x + w * 0.50, y + h),
            Point2::new(x, y + h * 0.70),
            Point2::new(x, y + h * 0.22),
        ],
        CommonShapeKind::HexBolt => {
            let outer = Path2D::regular_polygon(x + w * 0.5, y + h * 0.5, w.min(h) * 0.5, 6)?;
            let inner = Path2D::ellipse(x + w * 0.5, y + h * 0.5, w.min(h) * 0.22, w.min(h) * 0.22)?;
            return Ok(Path2D {
                subpaths: outer.subpaths.into_iter().chain(inner.subpaths).collect(),
            });
        }
        CommonShapeKind::Banner => vec![
            Point2::new(x, y),
            Point2::new(x + w, y),
            Point2::new(x + w * 0.88, y + h * 0.50),
            Point2::new(x + w, y + h),
            Point2::new(x, y + h),
            Point2::new(x + w * 0.12, y + h * 0.50),
        ],
        CommonShapeKind::Heart => {
            let steps = 40usize;
            let cx = x + w * 0.5;
            let cy = y + h * 0.45;
            let mut hpts = Vec::with_capacity(steps);
            for i in 0..steps {
                let t = (i as f64 / steps as f64) * TAU;
                let hx = 16.0 * t.sin().powi(3);
                let hy = 13.0 * t.cos()
                    - 5.0 * (2.0 * t).cos()
                    - 2.0 * (3.0 * t).cos()
                    - (4.0 * t).cos();
                hpts.push(Point2::new(
                    cx + (hx / 32.0) * w,
                    cy - (hy / 30.0) * h,
                ));
            }
            hpts
        }
    };
    Path2D::polyline(&pts, true)
}

/// Builds a non-duplicated laser grid (shared by Graph Paper and Table tools: outer border + interior cuts only).
pub fn create_grid_lines_no_duplicates(
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    cols: usize,
    rows: usize,
) -> Result<Path2D> {
    if !w.is_finite() || !h.is_finite() || w < 1.0 || h < 1.0 {
        return Err(CadError::InvalidGeometry(
            "grid/table width and height must be >= 1.0 mm".into(),
        ));
    }
    let c = cols.clamp(1, 60);
    let r = rows.clamp(1, 60);
    let mut subpaths = Vec::with_capacity(1 + c + r);

    // Outer closed frame
    let frame = Path2D::rectangle(x, y, w, h, 0.0)?;
    subpaths.extend(frame.subpaths);

    // Single internal vertical dividers (no duplicate edges!)
    for i in 1..c {
        let vx = x + (w * i as f64) / c as f64;
        subpaths.push(SubPath {
            nodes: vec![
                BezierNode::corner(Point2::new(vx, y)),
                BezierNode::corner(Point2::new(vx, y + h)),
            ],
            closed: false,
        });
    }
    // Single internal horizontal dividers
    for j in 1..r {
        let hy = y + (h * j as f64) / r as f64;
        subpaths.push(SubPath {
            nodes: vec![
                BezierNode::corner(Point2::new(x, hy)),
                BezierNode::corner(Point2::new(x + w, hy)),
            ],
            closed: false,
        });
    }
    Ok(Path2D { subpaths })
}

/// Creates a radial Impact burst tool geometry (alternating ray lengths around `(cx, cy)`).
pub fn create_impact_lines(
    cx: f64,
    cy: f64,
    outer_r: f64,
    inner_r: f64,
    rays: usize,
) -> Result<Path2D> {
    if !outer_r.is_finite() || outer_r < 2.0 {
        return Err(CadError::InvalidGeometry(
            "impact outer radius must be >= 2.0 mm".into(),
        ));
    }
    let count = rays.clamp(4, 180);
    let inner = inner_r.clamp(0.5, outer_r * 0.85);
    let mut subpaths = Vec::with_capacity(count);
    for i in 0..count {
        let ang = (i as f64 / count as f64) * TAU;
        let r0 = if i % 2 == 0 {
            inner
        } else {
            inner + (outer_r - inner) * 0.25
        };
        let r1 = if i % 2 == 0 {
            outer_r
        } else {
            outer_r * 0.82
        };
        subpaths.push(SubPath {
            nodes: vec![
                BezierNode::corner(Point2::new(cx + r0 * ang.cos(), cy + r0 * ang.sin())),
                BezierNode::corner(Point2::new(cx + r1 * ang.cos(), cy + r1 * ang.sin())),
            ],
            closed: false,
        });
    }
    Ok(Path2D { subpaths })
}
