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

/// Visual/geometric style applied when rounding rectangle corners.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum CornerStyle {
    #[default]
    Fillet,
    Chamfer,
    Scallop,
}

/// Axis along which selected Bézier nodes are aligned or distributed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NodeAlignAxis {
    /// Align along a horizontal line (equalize Y) or distribute along X.
    Horizontal,
    /// Align along a vertical column (equalize X) or distribute along Y.
    Vertical,
}

/// Mirror symmetry axis when dragging or nudging nodes in Shape Tool (`F10`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum NodeMirrorAxis {
    #[default]
    None,
    Horizontal,
    Vertical,
    Both,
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
fn push_styled_rect_corner(
    nodes: &mut Vec<BezierNode>,
    corner: Point2,
    t_in: Point2,
    t_out: Point2,
    radius: f64,
    style: CornerStyle,
) {
    if radius <= 1e-9 {
        nodes.push(BezierNode::corner(corner));
        return;
    }
    let p_start = Point2::new(corner.x + t_in.x * radius, corner.y + t_in.y * radius);
    let p_end = Point2::new(corner.x + t_out.x * radius, corner.y + t_out.y * radius);
    let k = radius * KAPPA;

    match style {
        CornerStyle::Fillet => {
            nodes.push(BezierNode {
                pos: p_start,
                handle_in: None,
                handle_out: Some(Point2::new(p_start.x - t_in.x * k, p_start.y - t_in.y * k)),
                node_type: NodeType::Smooth,
            });
            nodes.push(BezierNode {
                pos: p_end,
                handle_in: Some(Point2::new(p_end.x - t_out.x * k, p_end.y - t_out.y * k)),
                handle_out: None,
                node_type: NodeType::Smooth,
            });
        }
        CornerStyle::Chamfer => {
            nodes.push(BezierNode::corner(p_start));
            nodes.push(BezierNode::corner(p_end));
        }
        CornerStyle::Scallop => {
            // Circle centered at the sharp corner, curving inward into the rectangle.
            nodes.push(BezierNode {
                pos: p_start,
                handle_in: None,
                handle_out: Some(Point2::new(p_start.x + t_out.x * k, p_start.y + t_out.y * k)),
                node_type: NodeType::Cusp,
            });
            nodes.push(BezierNode {
                pos: p_end,
                handle_in: Some(Point2::new(p_end.x + t_in.x * k, p_end.y + t_in.y * k)),
                handle_out: None,
                node_type: NodeType::Cusp,
            });
        }
    }
}

/// Creates a rectangle with independent per-corner radii `[top_left, top_right, bottom_right, bottom_left]`
/// using the specified corner style (`Fillet`, `Chamfer`, or `Scallop`).
pub fn rectangle_with_4_radii_styled(
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    radii: [f64; 4],
    style: CornerStyle,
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

    // Top-left -> Top-right -> Bottom-right -> Bottom-left (clockwise in Y-down)
    push_styled_rect_corner(
        &mut nodes,
        Point2::new(x, y),
        Point2::new(0.0, 1.0),
        Point2::new(1.0, 0.0),
        r_tl,
        style,
    );
    push_styled_rect_corner(
        &mut nodes,
        Point2::new(x + w, y),
        Point2::new(-1.0, 0.0),
        Point2::new(0.0, 1.0),
        r_tr,
        style,
    );
    push_styled_rect_corner(
        &mut nodes,
        Point2::new(x + w, y + h),
        Point2::new(0.0, -1.0),
        Point2::new(-1.0, 0.0),
        r_br,
        style,
    );
    push_styled_rect_corner(
        &mut nodes,
        Point2::new(x, y + h),
        Point2::new(1.0, 0.0),
        Point2::new(0.0, -1.0),
        r_bl,
        style,
    );

    Ok(Path2D {
        subpaths: vec![SubPath {
            nodes,
            closed: true,
        }],
    })
}

/// Creates a rectangle with independent fillet radii `[top_left, top_right, bottom_right, bottom_left]`.
pub fn rectangle_with_4_radii(
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    radii: [f64; 4],
) -> Result<Path2D> {
    rectangle_with_4_radii_styled(x, y, w, h, radii, CornerStyle::Fillet)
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

fn dedup_valid_nodes(path: &Path2D, nodes: &[(usize, usize)]) -> Result<Vec<(usize, usize)>> {
    let mut out = Vec::with_capacity(nodes.len());
    for &(sp_idx, node_idx) in nodes {
        check_node(path, sp_idx, node_idx)?;
        if !out.contains(&(sp_idx, node_idx)) {
            out.push((sp_idx, node_idx));
        }
    }
    Ok(out)
}

/// Aligns selected Bézier nodes to their shared center along `axis`
/// (`Horizontal` equalizes Y; `Vertical` equalizes X), translating handles rigidly.
pub fn align_nodes(
    path: &mut Path2D,
    nodes: &[(usize, usize)],
    axis: NodeAlignAxis,
) -> Result<()> {
    let unique = dedup_valid_nodes(path, nodes)?;
    if unique.len() < 2 {
        return Ok(());
    }
    let mut min_v = f64::INFINITY;
    let mut max_v = f64::NEG_INFINITY;
    for &(sp_idx, node_idx) in &unique {
        let pos = path.subpaths[sp_idx].nodes[node_idx].pos;
        let v = match axis {
            NodeAlignAxis::Horizontal => pos.y,
            NodeAlignAxis::Vertical => pos.x,
        };
        min_v = min_v.min(v);
        max_v = max_v.max(v);
    }
    let target = (min_v + max_v) * 0.5;
    for &(sp_idx, node_idx) in &unique {
        let pos = path.subpaths[sp_idx].nodes[node_idx].pos;
        match axis {
            NodeAlignAxis::Horizontal => move_node(path, sp_idx, node_idx, 0.0, target - pos.y)?,
            NodeAlignAxis::Vertical => move_node(path, sp_idx, node_idx, target - pos.x, 0.0)?,
        }
    }
    Ok(())
}

/// Distributes 3+ selected Bézier nodes evenly between their extreme coordinates along `axis`.
pub fn distribute_nodes(
    path: &mut Path2D,
    nodes: &[(usize, usize)],
    axis: NodeAlignAxis,
) -> Result<()> {
    let unique = dedup_valid_nodes(path, nodes)?;
    if unique.len() < 3 {
        return Ok(());
    }
    let mut keyed: Vec<((usize, usize), f64)> = unique
        .into_iter()
        .map(|(sp_idx, node_idx)| {
            let pos = path.subpaths[sp_idx].nodes[node_idx].pos;
            let coord = match axis {
                NodeAlignAxis::Horizontal => pos.x,
                NodeAlignAxis::Vertical => pos.y,
            };
            ((sp_idx, node_idx), coord)
        })
        .collect();
    keyed.sort_by(|a, b| a.1.total_cmp(&b.1));
    let min_v = keyed[0].1;
    let max_v = keyed[keyed.len() - 1].1;
    let span = max_v - min_v;
    if span <= 1e-9 {
        return Ok(());
    }
    let denom = (keyed.len() - 1) as f64;
    for (rank, ((sp_idx, node_idx), cur_v)) in keyed.into_iter().enumerate() {
        let target = min_v + span * (rank as f64 / denom);
        let delta = target - cur_v;
        match axis {
            NodeAlignAxis::Horizontal => move_node(path, sp_idx, node_idx, delta, 0.0)?,
            NodeAlignAxis::Vertical => move_node(path, sp_idx, node_idx, 0.0, delta)?,
        }
    }
    Ok(())
}

fn eval_cubic_bezier(p0: Point2, p1: Point2, p2: Point2, p3: Point2, t: f64) -> Point2 {
    let u = 1.0 - t;
    let u2 = u * u;
    let t2 = t * t;
    let b0 = u2 * u;
    let b1 = 3.0 * u2 * t;
    let b2 = 3.0 * u * t2;
    let b3 = t2 * t;
    Point2::new(
        b0 * p0.x + b1 * p1.x + b2 * p2.x + b3 * p3.x,
        b0 * p0.y + b1 * p1.y + b2 * p2.y + b3 * p3.y,
    )
}

fn point_to_segment_distance(p: Point2, a: Point2, b: Point2) -> f64 {
    let vx = b.x - a.x;
    let vy = b.y - a.y;
    let len_sq = vx * vx + vy * vy;
    if len_sq <= 1e-12 {
        return p.distance_to(a);
    }
    let t = (((p.x - a.x) * vx + (p.y - a.y) * vy) / len_sq).clamp(0.0, 1.0);
    let proj = Point2::new(a.x + t * vx, a.y + t * vy);
    p.distance_to(proj)
}

fn eval_node_removal_candidate(
    a: &BezierNode,
    b: &BezierNode,
    c: &BezierNode,
    tol_mm: f64,
) -> Option<(f64, Option<Point2>, Option<Point2>)> {
    let all_linear = a.handle_out.is_none()
        && b.handle_in.is_none()
        && b.handle_out.is_none()
        && c.handle_in.is_none();
    if all_linear {
        let err = point_to_segment_distance(b.pos, a.pos, c.pos);
        return (err <= tol_mm).then_some((err, None, None));
    }

    // Preserve sharp geometric corners unless collinear within tolerance.
    let in_ctrl = b.handle_in.unwrap_or_else(|| b.pos.lerp(a.pos, 1.0 / 3.0));
    let out_ctrl = b.handle_out.unwrap_or_else(|| b.pos.lerp(c.pos, 1.0 / 3.0));
    let tin = Point2::new(b.pos.x - in_ctrl.x, b.pos.y - in_ctrl.y);
    let tout = Point2::new(out_ctrl.x - b.pos.x, out_ctrl.y - b.pos.y);
    let lin = (tin.x * tin.x + tin.y * tin.y).sqrt();
    let lout = (tout.x * tout.x + tout.y * tout.y).sqrt();
    if lin > 1e-6 && lout > 1e-6 {
        let cos_ang = (tin.x * tout.x + tin.y * tout.y) / (lin * lout);
        let chord_dev = point_to_segment_distance(b.pos, a.pos, c.pos);
        if cos_ang < 0.90 && chord_dev > tol_mm * 0.5 {
            return None;
        }
    }

    let d1 = a.pos.distance_to(b.pos);
    let d2 = b.pos.distance_to(c.pos);
    let total = d1 + d2;
    if total < 1e-6 {
        return Some((0.0, None, None));
    }
    let u = (d1 / total).clamp(0.15, 0.85);
    let a1 = a.handle_out.unwrap_or_else(|| a.pos.lerp(b.pos, 1.0 / 3.0));
    let b1 = b.handle_in.unwrap_or_else(|| b.pos.lerp(a.pos, 1.0 / 3.0));
    let b2 = b.handle_out.unwrap_or_else(|| b.pos.lerp(c.pos, 1.0 / 3.0));
    let c2 = c.handle_in.unwrap_or_else(|| c.pos.lerp(b.pos, 1.0 / 3.0));

    let cand_out = Point2::new(
        a.pos.x + (a1.x - a.pos.x) / u,
        a.pos.y + (a1.y - a.pos.y) / u,
    );
    let cand_in = Point2::new(
        c.pos.x + (c2.x - c.pos.x) / (1.0 - u),
        c.pos.y + (c2.y - c.pos.y) / (1.0 - u),
    );
    let chord = a.pos.distance_to(c.pos).max(1.0);
    if !cand_out.x.is_finite()
        || !cand_out.y.is_finite()
        || !cand_in.x.is_finite()
        || !cand_in.y.is_finite()
        || cand_out.distance_to(a.pos) > chord * 3.0
        || cand_in.distance_to(c.pos) > chord * 3.0
    {
        return None;
    }

    const MERGED_SAMPLES: usize = 20;
    let mut merged_pts = [Point2::new(0.0, 0.0); MERGED_SAMPLES + 1];
    for (idx, slot) in merged_pts.iter_mut().enumerate() {
        let tm = idx as f64 / MERGED_SAMPLES as f64;
        *slot = eval_cubic_bezier(a.pos, cand_out, cand_in, c.pos, tm);
    }

    let mut max_err = 0.0_f64;
    for seg_i in 0..2 {
        for k in 1..=8 {
            let t = k as f64 / 9.0;
            let sample = if seg_i == 0 {
                eval_cubic_bezier(a.pos, a1, b1, b.pos, t)
            } else {
                eval_cubic_bezier(b.pos, b2, c2, c.pos, t)
            };
            let mut best = f64::INFINITY;
            for w in merged_pts.windows(2) {
                best = best.min(point_to_segment_distance(sample, w[0], w[1]));
            }
            max_err = max_err.max(best);
            if max_err > tol_mm {
                return None;
            }
        }
    }

    Some((max_err, Some(cand_out), Some(cand_in)))
}

/// Automatically reduces redundant nodes along straight and curved Bézier segments within `tol_mm`.
/// If `scope_nodes` is `Some(list)` and non-empty, only listed nodes are candidates for removal.
/// Returns the number of nodes removed.
pub fn auto_reduce_bezier_nodes(
    path: &mut Path2D,
    scope_nodes: Option<&[(usize, usize)]>,
    tol_mm: f64,
) -> Result<usize> {
    let tol = if tol_mm.is_finite() {
        tol_mm.max(1e-4)
    } else {
        return Err(CadError::InvalidGeometry("tolerance must be finite".into()));
    };
    let mut removed_total = 0usize;

    for (sp_idx, sp) in path.subpaths.iter_mut().enumerate() {
        let n_init = sp.nodes.len();
        if n_init <= 2 {
            continue;
        }
        let mut eligible = vec![false; n_init];
        match scope_nodes {
            Some(list) if !list.is_empty() => {
                for &(s, i) in list {
                    if s == sp_idx && i < n_init {
                        eligible[i] = true;
                    }
                }
            }
            _ => eligible.fill(true),
        }

        loop {
            let n = sp.nodes.len();
            let min_keep = if sp.closed { 3 } else { 2 };
            if n <= min_keep {
                break;
            }
            let start = if sp.closed { 0 } else { 1 };
            let end = if sp.closed { n } else { n - 1 };

            let mut best: Option<(usize, f64, Option<Point2>, Option<Point2>)> = None;
            for cur in start..end {
                if !eligible[cur] {
                    continue;
                }
                let prev = if cur == 0 { n - 1 } else { cur - 1 };
                let next = (cur + 1) % n;
                if prev == cur || next == cur || prev == next {
                    continue;
                }
                if let Some((err, new_out, new_in)) =
                    eval_node_removal_candidate(&sp.nodes[prev], &sp.nodes[cur], &sp.nodes[next], tol)
                {
                    if best.map(|b| err < b.1).unwrap_or(true) {
                        best = Some((cur, err, new_out, new_in));
                    }
                }
            }

            let Some((cur, _, new_out, new_in)) = best else {
                break;
            };
            let prev = if cur == 0 { n - 1 } else { cur - 1 };
            let next = (cur + 1) % n;
            sp.nodes[prev].handle_out = new_out;
            sp.nodes[next].handle_in = new_in;
            if new_out.is_some() && sp.nodes[prev].node_type == NodeType::Symmetrical {
                sp.nodes[prev].node_type = NodeType::Cusp;
            }
            if new_in.is_some() && sp.nodes[next].node_type == NodeType::Symmetrical {
                sp.nodes[next].node_type = NodeType::Cusp;
            }
            sp.nodes.remove(cur);
            eligible.remove(cur);
            removed_total += 1;
        }
    }
    Ok(removed_total)
}

fn mirror_deltas_for(axis: NodeMirrorAxis, dx: f64, dy: f64) -> Vec<(f64, f64)> {
    match axis {
        NodeMirrorAxis::None => Vec::new(),
        NodeMirrorAxis::Horizontal => vec![(-dx, dy)],
        NodeMirrorAxis::Vertical => vec![(dx, -dy)],
        NodeMirrorAxis::Both => vec![(-dx, dy), (dx, -dy), (-dx, -dy)],
    }
}

fn mirror_target_point(center: Point2, p: Point2, mx: f64, my: f64) -> Point2 {
    let tx = if mx < 0.0 {
        2.0 * center.x - p.x
    } else {
        p.x
    };
    let ty = if my < 0.0 {
        2.0 * center.y - p.y
    } else {
        p.y
    };
    Point2::new(tx, ty)
}

/// Moves `nodes` by `(dx, dy)` supporting symmetric mirror pairing (`NodeMirrorAxis`)
/// and proportional falloff (`elastic`) across neighboring subpath nodes.
pub fn move_nodes_edited(
    path: &mut Path2D,
    nodes: &[(usize, usize)],
    dx: f64,
    dy: f64,
    mirror: NodeMirrorAxis,
    elastic: bool,
) -> Result<()> {
    let unique = dedup_valid_nodes(path, nodes)?;
    if unique.is_empty() || (dx.abs() < 1e-12 && dy.abs() < 1e-12) {
        return Ok(());
    }

    let orig_positions: Vec<((usize, usize), Point2)> = unique
        .iter()
        .map(|&(sp, ni)| ((sp, ni), path.subpaths[sp].nodes[ni].pos))
        .collect();
    let bb = path.bbox(0.1);
    let center = bb.map(|b| b.center()).unwrap_or(Point2::new(0.0, 0.0));
    let sym_tol = bb
        .map(|b| (b.width().max(b.height()) * 0.05).clamp(1.0, 12.0))
        .unwrap_or(2.0);

    let mut moved: Vec<(usize, usize)> = Vec::with_capacity(unique.len() * 2);
    for &(sp_idx, node_idx) in &unique {
        move_node(path, sp_idx, node_idx, dx, dy)?;
        moved.push((sp_idx, node_idx));
    }

    if mirror != NodeMirrorAxis::None {
        for &((_, _), orig_pos) in &orig_positions {
            let axes = match mirror {
                NodeMirrorAxis::None => Vec::new(),
                NodeMirrorAxis::Horizontal => vec![(-1.0, 1.0)],
                NodeMirrorAxis::Vertical => vec![(1.0, -1.0)],
                NodeMirrorAxis::Both => vec![(-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)],
            };
            for (sx, sy) in axes {
                let target = mirror_target_point(center, orig_pos, sx, sy);
                let mut best: Option<(usize, usize, f64)> = None;
                for (sp_i, sp) in path.subpaths.iter().enumerate() {
                    for (n_i, n) in sp.nodes.iter().enumerate() {
                        if moved.contains(&(sp_i, n_i)) {
                            continue;
                        }
                        let dist = n.pos.distance_to(target);
                        if dist <= sym_tol && best.map(|b| dist < b.2).unwrap_or(true) {
                            best = Some((sp_i, n_i, dist));
                        }
                    }
                }
                if let Some((msp, mn, _)) = best {
                    let mdx = dx * sx;
                    let mdy = dy * sy;
                    move_node(path, msp, mn, mdx, mdy)?;
                    moved.push((msp, mn));
                }
            }
        }
    }

    if elastic {
        let mut active_subpaths: Vec<usize> = unique.iter().map(|&(sp, _)| sp).collect();
        active_subpaths.sort_unstable();
        active_subpaths.dedup();
        for sp_idx in active_subpaths {
            let sp_nodes_count = path.subpaths[sp_idx].nodes.len();
            if sp_nodes_count < 3 {
                continue;
            }
            let sp_primaries: Vec<Point2> = orig_positions
                .iter()
                .filter(|&&((s, _), _)| s == sp_idx)
                .map(|&(_, p)| p)
                .collect();
            let max_dist = path.subpaths[sp_idx]
                .nodes
                .iter()
                .filter_map(|n| {
                    sp_primaries
                        .iter()
                        .map(|p| n.pos.distance_to(*p))
                        .min_by(|a, b| a.total_cmp(b))
                })
                .fold(0.0_f64, f64::max);
            let radius = (max_dist * 0.85).max(1.0);
            let mut offsets: Vec<(usize, f64, f64)> = Vec::new();
            for (n_i, node) in path.subpaths[sp_idx].nodes.iter().enumerate() {
                if moved.contains(&(sp_idx, n_i)) {
                    continue;
                }
                let p = node.pos;
                let nearest = sp_primaries
                    .iter()
                    .map(|q| p.distance_to(*q))
                    .min_by(|a, b| a.total_cmp(b))
                    .unwrap_or(radius);
                let t = (1.0 - (nearest / radius)).clamp(0.0, 1.0);
                let w = t * t * (3.0 - 2.0 * t);
                if w > 1e-4 {
                    offsets.push((n_i, dx * w, dy * w));
                }
            }
            for (n_i, ex, ey) in offsets {
                move_node(path, sp_idx, n_i, ex, ey)?;
            }
        }
    }

    let _ = mirror_deltas_for;
    Ok(())
}

/// Moves a Bézier control handle while mirroring symmetric handles if `mirror != NodeMirrorAxis::None`.
pub fn move_node_handle_mirror(
    path: &mut Path2D,
    sp_idx: usize,
    node_idx: usize,
    is_out: bool,
    new_pos: Point2,
    mirror: NodeMirrorAxis,
) -> Result<()> {
    check_node(path, sp_idx, node_idx)?;
    let node_pos = path.subpaths[sp_idx].nodes[node_idx].pos;
    let old_h = if is_out {
        path.subpaths[sp_idx].nodes[node_idx].handle_out
    } else {
        path.subpaths[sp_idx].nodes[node_idx].handle_in
    }
    .unwrap_or(node_pos);
    let bb = path.bbox(0.1);
    let center = bb.map(|b| b.center()).unwrap_or(Point2::new(0.0, 0.0));
    let sym_tol = bb
        .map(|b| (b.width().max(b.height()) * 0.05).clamp(1.0, 12.0))
        .unwrap_or(2.0);
    let old_rel = Point2::new(old_h.x - node_pos.x, old_h.y - node_pos.y);
    let hdx = new_pos.x - old_h.x;
    let hdy = new_pos.y - old_h.y;

    move_node_handle(path, sp_idx, node_idx, is_out, new_pos)?;

    let axes = match mirror {
        NodeMirrorAxis::None => return Ok(()),
        NodeMirrorAxis::Horizontal => vec![(-1.0, 1.0)],
        NodeMirrorAxis::Vertical => vec![(1.0, -1.0)],
        NodeMirrorAxis::Both => vec![(-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)],
    };
    let mut visited = vec![(sp_idx, node_idx)];
    for (sx, sy) in axes {
        let target = mirror_target_point(center, node_pos, sx, sy);
        let mut best: Option<(usize, usize, f64)> = None;
        for (si, sp) in path.subpaths.iter().enumerate() {
            for (ni, n) in sp.nodes.iter().enumerate() {
                if visited.contains(&(si, ni)) {
                    continue;
                }
                let d = n.pos.distance_to(target);
                if d <= sym_tol && best.map(|b| d < b.2).unwrap_or(true) {
                    best = Some((si, ni, d));
                }
            }
        }
        if let Some((msi, mni, _)) = best {
            visited.push((msi, mni));
            let mnode = path.subpaths[msi].nodes[mni];
            let target_rel = Point2::new(old_rel.x * sx, old_rel.y * sy);
            let pair_is_out = match (mnode.handle_out, mnode.handle_in) {
                (Some(ho), Some(hi)) => {
                    let ro = Point2::new(ho.x - mnode.pos.x, ho.y - mnode.pos.y);
                    let ri = Point2::new(hi.x - mnode.pos.x, hi.y - mnode.pos.y);
                    ro.distance_to(target_rel) <= ri.distance_to(target_rel)
                }
                (Some(_), None) => true,
                (None, Some(_)) => false,
                (None, None) => !is_out,
            };
            let cur_mh = if pair_is_out {
                mnode.handle_out
            } else {
                mnode.handle_in
            }
            .unwrap_or(mnode.pos);
            let mirrored_pos = Point2::new(cur_mh.x + hdx * sx, cur_mh.y + hdy * sy);
            move_node_handle(path, msi, mni, pair_is_out, mirrored_pos)?;
        }
    }
    Ok(())
}

/// Even-odd point-in-polygon check for freehand lasso node selection (`Alt + drag`).
pub fn point_in_polygon(pt: Point2, poly: &[Point2]) -> bool {
    if poly.len() < 3 {
        return false;
    }
    let mut inside = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let pi = poly[i];
        let pj = poly[j];
        let intersects = ((pi.y > pt.y) != (pj.y > pt.y))
            && (pt.x < (pj.x - pi.x) * (pt.y - pi.y) / ((pj.y - pi.y) + 1e-18) + pi.x);
        if intersects {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// Fits tangent cubic Bézier handles along a simplified polyline while preserving sharp corners.
fn fit_smooth_subpath_from_points(
    raw_points: &[Point2],
    closed: bool,
    smooth_tol_mm: f64,
) -> Result<SubPath> {
    if raw_points.len() < 2 {
        return Err(CadError::InvalidGeometry(
            "polyline needs at least 2 points".into(),
        ));
    }
    let tol = if smooth_tol_mm.is_finite() {
        smooth_tol_mm.clamp(0.02, 10.0)
    } else {
        return Err(CadError::InvalidGeometry(
            "smooth tolerance must be finite".into(),
        ));
    };

    let mut simp = simplify_polyline_rdp(raw_points, tol);
    if simp.len() < 2 {
        simp = vec![raw_points[0], raw_points[raw_points.len() - 1]];
    }
    if closed && simp.len() >= 3 && simp[0].distance_to(simp[simp.len() - 1]) <= tol.max(0.5) {
        simp.pop();
    }

    let n = simp.len();
    let mut nodes: Vec<BezierNode> = simp.iter().copied().map(BezierNode::corner).collect();
    if n < 3 || tol <= 0.10 {
        return Ok(SubPath { nodes, closed });
    }

    // Estimate smooth Catmull-Rom-style cubic handles on non-sharp vertices
    for i in 0..n {
        if !closed && (i == 0 || i + 1 == n) {
            continue;
        }
        let prev = simp[(i + n - 1) % n];
        let cur = simp[i];
        let next = simp[(i + 1) % n];
        let v_in = Point2::new(cur.x - prev.x, cur.y - prev.y);
        let v_out = Point2::new(next.x - cur.x, next.y - cur.y);
        let len_in = (v_in.x * v_in.x + v_in.y * v_in.y).sqrt();
        let len_out = (v_out.x * v_out.x + v_out.y * v_out.y).sqrt();
        if len_in < 1e-5 || len_out < 1e-5 {
            continue;
        }
        let cos_ang = (v_in.x * v_out.x + v_in.y * v_out.y) / (len_in * len_out);
        if cos_ang < 0.55 {
            // Sharp corner (>= ~56 deg turn): preserve crisp cusp
            continue;
        }
        let tx = v_in.x / len_in + v_out.x / len_out;
        let ty = v_in.y / len_in + v_out.y / len_out;
        let t_len = (tx * tx + ty * ty).sqrt();
        if t_len < 1e-6 {
            continue;
        }
        let ux = tx / t_len;
        let uy = ty / t_len;
        let h_in_len = (len_in / 3.2).min(len_in * 0.45);
        let h_out_len = (len_out / 3.2).min(len_out * 0.45);
        nodes[i].handle_in = Some(Point2::new(cur.x - ux * h_in_len, cur.y - uy * h_in_len));
        nodes[i].handle_out = Some(Point2::new(cur.x + ux * h_out_len, cur.y + uy * h_out_len));
        nodes[i].node_type = NodeType::Smooth;
    }

    // Clamp endpoint tangents smoothly when open
    if !closed && n >= 3 {
        if let Some(h1_in) = nodes[1].handle_in {
            let d = nodes[0].pos.distance_to(nodes[1].pos);
            let dir = Point2::new(h1_in.x - nodes[0].pos.x, h1_in.y - nodes[0].pos.y);
            let dl = (dir.x * dir.x + dir.y * dir.y).sqrt();
            if dl > 1e-6 && d > 1e-6 {
                let h0 = (d / 3.2).min(dl);
                nodes[0].handle_out = Some(Point2::new(
                    nodes[0].pos.x + (dir.x / dl) * h0,
                    nodes[0].pos.y + (dir.y / dl) * h0,
                ));
            }
        }
        if let Some(h_prev_out) = nodes[n - 2].handle_out {
            let d = nodes[n - 2].pos.distance_to(nodes[n - 1].pos);
            let dir = Point2::new(h_prev_out.x - nodes[n - 1].pos.x, h_prev_out.y - nodes[n - 1].pos.y);
            let dl = (dir.x * dir.x + dir.y * dir.y).sqrt();
            if dl > 1e-6 && d > 1e-6 {
                let hn = (d / 3.2).min(dl);
                nodes[n - 1].handle_in = Some(Point2::new(
                    nodes[n - 1].pos.x + (dir.x / dl) * hn,
                    nodes[n - 1].pos.y + (dir.y / dl) * hn,
                ));
            }
        }
    }

    Ok(SubPath { nodes, closed })
}

/// Converts a noisy freehand polyline into clean cubic Bézier nodes within `smooth_tol_mm`.
pub fn auto_reduce_polyline_to_cubic_beziers(
    points: &[Point2],
    closed: bool,
    smooth_tol_mm: f64,
) -> Result<Path2D> {
    let sp = fit_smooth_subpath_from_points(points, closed, smooth_tol_mm)?;
    Ok(Path2D {
        subpaths: vec![sp],
    })
}

/// Combines freehand curve segments and explicit straight segments (from `Tab` toggle) into one `Path2D`.
pub fn fit_freehand_strokes_with_corners(
    segments: &[(Vec<Point2>, bool)],
    closed: bool,
    smooth_tol_mm: f64,
) -> Result<Path2D> {
    let mut combined: Vec<BezierNode> = Vec::new();
    for (pts, is_straight) in segments {
        if pts.len() < 2 {
            continue;
        }
        let seg_nodes: Vec<BezierNode> = if *is_straight {
            pts.iter().copied().map(BezierNode::corner).collect()
        } else {
            fit_smooth_subpath_from_points(pts, false, smooth_tol_mm)?.nodes
        };
        if combined.is_empty() {
            combined.extend(seg_nodes);
        } else {
            let first = seg_nodes[0];
            if let Some(last) = combined.last_mut() {
                if last.pos.distance_to(first.pos) <= 0.1 {
                    last.handle_out = first.handle_out;
                    last.node_type = NodeType::Cusp;
                    combined.extend(seg_nodes.into_iter().skip(1));
                    continue;
                }
            }
            combined.extend(seg_nodes);
        }
    }
    if combined.len() < 2 {
        return Err(CadError::InvalidGeometry(
            "freehand strokes need at least 2 points".into(),
        ));
    }
    if closed
        && combined.len() >= 3
        && combined[0]
            .pos
            .distance_to(combined[combined.len() - 1].pos)
            <= smooth_tol_mm.max(1.0)
    {
        combined.pop();
    }
    Ok(Path2D {
        subpaths: vec![SubPath {
            nodes: combined,
            closed,
        }],
    })
}

/// Trims trailing points when the user drags backward along a freehand stroke (`Shift` backtrack erase).
/// Scans recent trailing points within `tol_mm` so both smooth drag-back and fast jumps erase cleanly,
/// always preserving at least the initial anchor point (`points.len() >= 1`).
pub fn backtrack_trim_polyline(points: &mut Vec<Point2>, cursor: Point2, tol_mm: f64) -> usize {
    if points.len() < 2 {
        return 0;
    }
    let tol = tol_mm.max(0.25);
    let last_idx = points.len() - 1;
    let d_last = cursor.distance_to(points[last_idx]);
    let scan_start = points.len().saturating_sub(32);

    let mut cut_idx: Option<(usize, f64)> = None;
    for i in (scan_start..last_idx).rev() {
        let d = point_to_segment_distance(cursor, points[i], points[i + 1]);
        let d_pt = cursor.distance_to(points[i]);
        let dist = d.min(d_pt);
        if dist <= tol && d_pt + 1e-4 < d_last && cut_idx.map(|c| dist < c.1).unwrap_or(true) {
            cut_idx = Some((i, dist));
        }
    }

    if let Some((idx, _)) = cut_idx {
        let keep = (idx + 1).max(1).min(points.len());
        let removed = points.len().saturating_sub(keep);
        points.truncate(keep);
        removed
    } else {
        0
    }
}

#[cfg(test)]
mod phase02_tests {
    use super::*;

    #[test]
    fn corner_styles_fillet_chamfer_scallop_produce_valid_closed_loops() {
        for style in [CornerStyle::Fillet, CornerStyle::Chamfer, CornerStyle::Scallop] {
            let p = rectangle_with_4_radii_styled(0.0, 0.0, 60.0, 40.0, [8.0, 4.0, 10.0, 0.0], style)
                .expect("styled rect");
            assert_eq!(p.subpaths.len(), 1);
            assert!(p.subpaths[0].closed);
            // 3 rounded corners -> 2 nodes each, 1 sharp corner -> 1 node = 7 nodes
            assert_eq!(p.subpaths[0].nodes.len(), 7);
            let bb = p.bbox(0.05).expect("bbox");
            assert!((bb.width() - 60.0).abs() < 1e-4);
            assert!((bb.height() - 40.0).abs() < 1e-4);
        }
        // Scallop arcs curve inward relative to the outer bounding corner (diagonal < corner distance)
        let scallop = rectangle_with_4_radii_styled(
            0.0,
            0.0,
            40.0,
            40.0,
            [10.0, 0.0, 0.0, 0.0],
            CornerStyle::Scallop,
        )
        .expect("scallop");
        let n0 = &scallop.subpaths[0].nodes[0];
        let n1 = &scallop.subpaths[0].nodes[1];
        let mid = eval_cubic_bezier(
            n0.pos,
            n0.handle_out.expect("h_out"),
            n1.handle_in.expect("h_in"),
            n1.pos,
            0.5,
        );
        // Circle of radius 10 centered at (0,0) has midpoint ~(7.071, 7.071) strictly inside corner
        assert!(mid.x > 6.5 && mid.x < 7.5);
        assert!(mid.y > 6.5 && mid.y < 7.5);
    }

    #[test]
    fn node_align_distribute_and_auto_reduce_preserve_shape() {
        let mut p = Path2D {
            subpaths: vec![SubPath {
                nodes: vec![
                    BezierNode::corner(Point2::new(0.0, 0.0)),
                    BezierNode::corner(Point2::new(10.0, 0.02)),
                    BezierNode::corner(Point2::new(25.0, -0.01)),
                    BezierNode::corner(Point2::new(30.0, 0.0)),
                ],
                closed: false,
            }],
        };

        // Align 4 nodes along X -> all aligned nodes end up on exact same X (15.0)
        let mut p_align = p.clone();
        align_nodes(
            &mut p_align,
            &[(0, 0), (0, 1), (0, 2), (0, 3)],
            NodeAlignAxis::Vertical,
        )
        .expect("align vertical");
        for n in &p_align.subpaths[0].nodes {
            assert!((n.pos.x - 15.0).abs() < 1e-9);
        }

        // Distribute 4 nodes along X -> 0, 10, 20, 30
        let mut p_dist = p.clone();
        distribute_nodes(
            &mut p_dist,
            &[(0, 0), (0, 1), (0, 2), (0, 3)],
            NodeAlignAxis::Horizontal,
        )
        .expect("distribute horizontal");
        assert!((p_dist.subpaths[0].nodes[1].pos.x - 10.0).abs() < 1e-6);
        assert!((p_dist.subpaths[0].nodes[2].pos.x - 20.0).abs() < 1e-6);

        // AutoReduce within 0.05 mm reduces collinear interior points cleanly preserving endpoints
        let removed = auto_reduce_bezier_nodes(&mut p, None, 0.05).expect("auto reduce");
        assert_eq!(removed, 2);
        assert_eq!(p.subpaths[0].nodes.len(), 2);
        assert_eq!(p.subpaths[0].nodes[0].pos, Point2::new(0.0, 0.0));
        assert_eq!(p.subpaths[0].nodes[1].pos, Point2::new(30.0, 0.0));
    }

    #[test]
    fn node_mirror_moves_paired_opposite_nodes() {
        let mut sym_rect = Path2D::rectangle(0.0, 0.0, 40.0, 20.0, 0.0).expect("rect");
        // Move top-left node (0,0) -> (5, 0); paired top-right (0,1) should mirror to (35, 0)
        move_nodes_edited(&mut sym_rect, &[(0, 0)], 5.0, 2.0, NodeMirrorAxis::Horizontal, false)
            .expect("mirror edit");
        assert!((sym_rect.subpaths[0].nodes[0].pos.x - 5.0).abs() < 1e-6);
        assert!((sym_rect.subpaths[0].nodes[0].pos.y - 2.0).abs() < 1e-6);
        assert!((sym_rect.subpaths[0].nodes[1].pos.x - 35.0).abs() < 1e-6);
        assert!((sym_rect.subpaths[0].nodes[1].pos.y - 2.0).abs() < 1e-6);
    }

    #[test]
    fn point_in_polygon_and_elastic_drag_work_cleanly() {
        let poly = vec![
            Point2::new(0.0, 0.0),
            Point2::new(10.0, 0.0),
            Point2::new(10.0, 10.0),
            Point2::new(0.0, 10.0),
        ];
        assert!(point_in_polygon(Point2::new(5.0, 5.0), &poly));
        assert!(!point_in_polygon(Point2::new(15.0, 5.0), &poly));

        let mut wave = Path2D {
            subpaths: vec![SubPath {
                nodes: vec![
                    BezierNode::corner(Point2::new(0.0, 0.0)),
                    BezierNode::corner(Point2::new(5.0, 0.0)),
                    BezierNode::corner(Point2::new(10.0, 0.0)),
                    BezierNode::corner(Point2::new(40.0, 0.0)),
                ],
                closed: false,
            }],
        };
        move_nodes_edited(&mut wave, &[(0, 0)], 0.0, 10.0, NodeMirrorAxis::None, true)
            .expect("elastic drag");
        assert!((wave.subpaths[0].nodes[0].pos.y - 10.0).abs() < 1e-6);
        assert!(wave.subpaths[0].nodes[1].pos.y > wave.subpaths[0].nodes[2].pos.y);
        assert!(wave.subpaths[0].nodes[2].pos.y > 0.0);
        assert!(wave.subpaths[0].nodes[3].pos.y.abs() < 1e-6);
    }

    #[test]
    fn freehand_auto_reduce_reduces_node_count_within_tolerance() {
        // Noisy sine wave of 120 points -> should become clean Bézier with far fewer nodes
        let mut pts = Vec::with_capacity(120);
        for i in 0..120 {
            let x = i as f64 * 0.5;
            let jitter = if i % 2 == 0 { 0.04 } else { -0.04 };
            let y = (x * 0.12).sin() * 8.0 + jitter;
            pts.push(Point2::new(x, y));
        }
        let path = auto_reduce_polyline_to_cubic_beziers(&pts, false, 0.35).expect("reduce");
        let n_out = path.subpaths[0].nodes.len();
        assert!((3..30).contains(&n_out), "expected <30 nodes, got {n_out}");
        assert!(path.subpaths[0]
            .nodes
            .iter()
            .any(|n| n.handle_out.is_some() || n.handle_in.is_some()));
    }

    #[test]
    fn freehand_backtrack_trims_trailing_points() {
        let mut pts = vec![
            Point2::new(0.0, 0.0),
            Point2::new(10.0, 0.0),
            Point2::new(20.0, 0.0),
            Point2::new(30.0, 0.0),
            Point2::new(40.0, 0.0),
        ];
        // Dragging backward near (19.5, 0.2) trims trailing points back to (10, 0)/(20, 0)
        let trimmed = backtrack_trim_polyline(&mut pts, Point2::new(18.0, 0.1), 2.5);
        assert!(trimmed >= 2, "expected >= 2 points trimmed, got {trimmed}");
        assert!(!pts.is_empty());
    }

    #[test]
    fn freehand_with_straight_segments_and_closed_contour() {
        let segs = vec![
            (
                vec![
                    Point2::new(0.0, 0.0),
                    Point2::new(10.0, 4.0),
                    Point2::new(20.0, 0.0),
                ],
                false,
            ),
            (
                vec![Point2::new(20.0, 0.0), Point2::new(20.0, 20.0)],
                true,
            ),
            (
                vec![Point2::new(20.0, 20.0), Point2::new(0.0, 0.0)],
                true,
            ),
        ];
        let p = fit_freehand_strokes_with_corners(&segs, true, 0.25).expect("mixed strokes");
        assert!(p.subpaths[0].closed);
        assert_eq!(p.subpaths[0].nodes.len(), 4);
    }
}
