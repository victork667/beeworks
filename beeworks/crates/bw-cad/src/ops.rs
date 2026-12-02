use crate::document::Document;
use crate::geometry::{BezierNode, CadError, Path2D, Point2, Result, SubPath, Transform2D};
use cavalier_contours::polyline::{
    BooleanOp, PlineCreation, PlineSource, PlineSourceMut, PlineVertex, Polyline,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlignOp {
    CenterOnBed,
    CenterHorizontal,
    CenterVertical,
    Left,
    Right,
    Top,
    Bottom,
}

pub fn transform_entities(doc: &mut Document, ids: &[u64], t: &Transform2D) -> Result<()> {
    if ids.is_empty() {
        return Err(CadError::EmptySelection);
    }
    for &id in ids {
        if let Some(ent) = doc.entity_mut(id) {
            if !ent.locked {
                ent.path.transform(t);
            }
        } else if let Some(r) = doc.rasters.iter_mut().find(|r| r.id == id) {
            r.pos_mm = t.apply(r.pos_mm);
        }
    }
    Ok(())
}

pub fn align_entities(doc: &mut Document, ids: &[u64], op: AlignOp) -> Result<()> {
    let sel_bb = doc.selection_bbox(ids).ok_or(CadError::EmptySelection)?;

    if matches!(op, AlignOp::CenterOnBed) {
        let bed_center = Point2::new(doc.bed_width_mm * 0.5, doc.bed_height_mm * 0.5);
        let sel_center = sel_bb.center();
        let dx = bed_center.x - sel_center.x;
        let dy = bed_center.y - sel_center.y;
        return transform_entities(doc, ids, &Transform2D::translate(dx, dy));
    }

    for &id in ids {
        let Some(ent_bb) = doc.selection_bbox(&[id]) else {
            continue;
        };
        let (dx, dy) = match op {
            AlignOp::CenterHorizontal => (sel_bb.center().x - ent_bb.center().x, 0.0),
            AlignOp::CenterVertical => (0.0, sel_bb.center().y - ent_bb.center().y),
            AlignOp::Left => (sel_bb.min_x - ent_bb.min_x, 0.0),
            AlignOp::Right => (sel_bb.max_x - ent_bb.max_x, 0.0),
            AlignOp::Top => (0.0, sel_bb.min_y - ent_bb.min_y),
            AlignOp::Bottom => (0.0, sel_bb.max_y - ent_bb.max_y),
            AlignOp::CenterOnBed => unreachable!(),
        };
        if dx.abs() > 1e-12 || dy.abs() > 1e-12 {
            transform_entities(doc, &[id], &Transform2D::translate(dx, dy))?;
        }
    }
    Ok(())
}

pub fn group_entities(doc: &mut Document, ids: &[u64]) -> Result<u64> {
    if ids.is_empty() {
        return Err(CadError::EmptySelection);
    }
    let gid = doc.alloc_group_id();
    let mut matched = 0usize;
    for &id in ids {
        if let Some(ent) = doc.entity_mut(id) {
            ent.group_id = Some(gid);
            matched += 1;
        }
    }
    if matched == 0 {
        return Err(CadError::EmptySelection);
    }
    Ok(gid)
}

pub fn ungroup_entities(doc: &mut Document, ids: &[u64]) {
    for &id in ids {
        if let Some(ent) = doc.entity_mut(id) {
            ent.group_id = None;
        }
    }
}

pub fn combine_entities(doc: &mut Document, ids: &[u64]) -> Result<u64> {
    if ids.len() < 2 {
        return Err(CadError::InvalidGeometry(
            "combine requires at least 2 entities".to_string(),
        ));
    }
    let first_id = ids[0];
    let first = doc.entity(first_id).ok_or(CadError::EmptySelection)?.clone();
    let mut merged_subpaths = first.path.subpaths;
    for &id in &ids[1..] {
        if let Some(ent) = doc.entity(id) {
            merged_subpaths.extend(ent.path.subpaths.clone());
        }
    }
    for &id in ids {
        doc.remove_entity(id);
    }
    Ok(doc.add_entity(
        first.layer_id,
        Path2D {
            subpaths: merged_subpaths,
        },
        first.name,
    ))
}

pub fn break_apart_entity(doc: &mut Document, id: u64) -> Result<Vec<u64>> {
    let ent = doc.entity(id).ok_or(CadError::EmptySelection)?.clone();
    if ent.path.subpaths.len() <= 1 {
        return Ok(vec![id]);
    }
    doc.remove_entity(id);
    let mut created = Vec::with_capacity(ent.path.subpaths.len());
    for sp in ent.path.subpaths {
        let new_id = doc.add_entity(
            ent.layer_id,
            Path2D { subpaths: vec![sp] },
            ent.name.clone(),
        );
        created.push(new_id);
    }
    Ok(created)
}

#[allow(clippy::too_many_arguments)]
pub fn array_clone(
    doc: &mut Document,
    ids: &[u64],
    count_x: usize,
    count_y: usize,
    offset_x_mm: f64,
    offset_y_mm: f64,
    dislocation_x_mm: f64,
    dislocation_y_mm: f64,
) -> Result<Vec<u64>> {
    if ids.is_empty() {
        return Err(CadError::EmptySelection);
    }
    if count_x == 0 || count_y == 0 {
        return Err(CadError::InvalidGeometry(
            "array counts must be >= 1".to_string(),
        ));
    }
    let bb = doc.selection_bbox(ids).ok_or(CadError::EmptySelection)?;
    let step_x = bb.width() + offset_x_mm;
    let step_y = bb.height() + offset_y_mm;
    let originals: Vec<_> = ids
        .iter()
        .filter_map(|&id| doc.entity(id).cloned())
        .collect();

    let mut created = Vec::new();
    for iy in 0..count_y {
        for ix in 0..count_x {
            if ix == 0 && iy == 0 {
                continue;
            }
            let dx = ix as f64 * step_x + (iy as f64) * dislocation_x_mm;
            let dy = iy as f64 * step_y + (ix as f64) * dislocation_y_mm;
            let t = Transform2D::translate(dx, dy);
            for orig in &originals {
                let mut cloned_path = orig.path.clone();
                cloned_path.transform(&t);
                let new_id = doc.add_entity(orig.layer_id, cloned_path, orig.name.clone());
                created.push(new_id);
            }
        }
    }
    Ok(created)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BooleanOpKind {
    Weld,
    Trim,
    Intersect,
    Xor,
}

fn path_to_closed_plines(path: &Path2D, tolerance_mm: f64) -> Result<Vec<Polyline<f64>>> {
    let mut plines = Vec::new();
    for sp in &path.subpaths {
        if !sp.closed {
            return Err(CadError::InvalidGeometry(
                "boolean and kerf operations require closed contours".to_string(),
            ));
        }
        let mut pts = sp.flatten(tolerance_mm);
        if pts.len() >= 2 && pts.first().unwrap().distance_to(*pts.last().unwrap()) < 1e-6 {
            pts.pop();
        }
        if pts.len() < 3 {
            continue;
        }
        let mut pline = Polyline::with_capacity(pts.len(), true);
        for p in pts {
            pline.add(p.x, p.y, 0.0);
        }
        pline.remove_repeat_pos(1e-7);
        if pline.vertex_count() >= 3 {
            plines.push(pline);
        }
    }
    if plines.is_empty() {
        return Err(CadError::InvalidGeometry(
            "no valid closed contours found".to_string(),
        ));
    }
    Ok(plines)
}

fn plines_to_path(plines: &[Polyline<f64>]) -> Path2D {
    let mut subpaths = Vec::with_capacity(plines.len());
    for pl in plines {
        let mut nodes = Vec::with_capacity(pl.vertex_count());
        for v in pl.iter_vertexes() {
            nodes.push(BezierNode::corner(Point2::new(v.x, v.y)));
        }
        if nodes.len() >= 3 {
            subpaths.push(SubPath {
                nodes,
                closed: pl.is_closed(),
            });
        }
    }
    Path2D { subpaths }
}

fn ensure_ccw(mut pl: Polyline<f64>) -> Polyline<f64> {
    if pl.area() < 0.0 {
        pl.invert_direction_mut();
    }
    pl
}

pub fn boolean_paths(
    a: &Path2D,
    b: &Path2D,
    op: BooleanOpKind,
    tolerance_mm: f64,
) -> Result<Path2D> {
    let pa = ensure_ccw(
        path_to_closed_plines(a, tolerance_mm)?
            .into_iter()
            .next()
            .ok_or_else(|| CadError::InvalidGeometry("empty path A".to_string()))?,
    );
    let pb = ensure_ccw(
        path_to_closed_plines(b, tolerance_mm)?
            .into_iter()
            .next()
            .ok_or_else(|| CadError::InvalidGeometry("empty path B".to_string()))?,
    );

    let cav_op = match op {
        BooleanOpKind::Weld => BooleanOp::Or,
        BooleanOpKind::Trim => BooleanOp::Not,
        BooleanOpKind::Intersect => BooleanOp::And,
        BooleanOpKind::Xor => BooleanOp::Xor,
    };

    let res = pa.boolean(&pb, cav_op);
    let mut out_plines: Vec<Polyline<f64>> = res.pos_plines.into_iter().map(|p| p.pline).collect();
    out_plines.extend(res.neg_plines.into_iter().map(|p| p.pline));
    Ok(plines_to_path(&out_plines))
}

pub fn offset_path(path: &Path2D, delta_mm: f64, tolerance_mm: f64) -> Result<Path2D> {
    if !delta_mm.is_finite() {
        return Err(CadError::InvalidGeometry(
            "offset delta_mm must be finite".to_string(),
        ));
    }
    if delta_mm.abs() <= 1e-9 {
        return Ok(path.clone());
    }
    let plines = path_to_closed_plines(path, tolerance_mm)?;
    let mut all_out = Vec::new();
    for pl in plines {
        let ccw = ensure_ccw(pl);
        let offset_res = ccw.parallel_offset(-delta_mm);
        all_out.extend(offset_res);
    }
    let _ = PlineVertex::new(0.0, 0.0, 0.0);
    Ok(plines_to_path(&all_out))
}
