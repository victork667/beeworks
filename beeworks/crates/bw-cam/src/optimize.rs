use crate::check::polyline_length;
use crate::lead::{generate_lead_in, generate_lead_out, LeadConfig, LeadType};
use crate::toolpath::{MoveKind, ToolpathProgram, ToolpathSegment};
use bw_cad::{offset_path, BBox2, Document, Layer, Path2D, Point2};
use bw_protocol::{EngraveDirection, WorkMode};
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum SortAlgorithm {
    None,
    NearestNeighbor,
    #[default]
    TwoOpt,
    ByLayer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JobOriginMode {
    #[default]
    TopLeftOfJob,
    TopCenterOfJob,
    TopRightOfJob,
    MidLeftOfJob,
    CenterOfJob,
    MidRightOfJob,
    BottomLeftOfJob,
    BottomCenterOfJob,
    BottomRightOfJob,
    AbsoluteBed,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct OptimizeConfig {
    pub flatten_tolerance_mm: f64,
    pub inside_first: bool,
    pub algorithm: SortAlgorithm,
    pub auto_start_point: bool,
    pub lead_kind: LeadType,
    pub lead_in_mm: f64,
    pub lead_out_mm: f64,
    pub lead_angle_deg: f64,
    pub kerf_mm: f64,
    pub start_origin: Point2,
    #[serde(default)]
    pub origin_mode: JobOriginMode,
}

impl Default for OptimizeConfig {
    fn default() -> Self {
        Self {
            flatten_tolerance_mm: 0.03,
            inside_first: true,
            algorithm: SortAlgorithm::TwoOpt,
            auto_start_point: true,
            lead_kind: LeadType::None,
            lead_in_mm: 2.0,
            lead_out_mm: 1.5,
            lead_angle_deg: 45.0,
            kerf_mm: 0.0,
            start_origin: Point2::new(0.0, 0.0),
            origin_mode: JobOriginMode::TopLeftOfJob,
        }
    }
}

pub fn compute_job_origin(bb: Option<BBox2>, mode: JobOriginMode, fallback: Point2) -> Point2 {
    if mode == JobOriginMode::AbsoluteBed {
        return fallback;
    }
    let Some(b) = bb else {
        return fallback;
    };
    let cx = (b.min_x + b.max_x) * 0.5;
    let cy = (b.min_y + b.max_y) * 0.5;
    match mode {
        JobOriginMode::TopLeftOfJob => Point2::new(b.min_x, b.min_y),
        JobOriginMode::TopCenterOfJob => Point2::new(cx, b.min_y),
        JobOriginMode::TopRightOfJob => Point2::new(b.max_x, b.min_y),
        JobOriginMode::MidLeftOfJob => Point2::new(b.min_x, cy),
        JobOriginMode::CenterOfJob => Point2::new(cx, cy),
        JobOriginMode::MidRightOfJob => Point2::new(b.max_x, cy),
        JobOriginMode::BottomLeftOfJob => Point2::new(b.min_x, b.max_y),
        JobOriginMode::BottomCenterOfJob => Point2::new(cx, b.max_y),
        JobOriginMode::BottomRightOfJob => Point2::new(b.max_x, b.max_y),
        JobOriginMode::AbsoluteBed => fallback,
    }
}

/// Ray-casting even-odd point-in-polygon check.
pub fn point_in_polygon(p: Point2, poly: &[Point2]) -> bool {
    if poly.len() < 3 {
        return false;
    }
    let mut inside = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let a = poly[i];
        let b = poly[j];
        let crosses_y = (a.y > p.y) != (b.y > p.y);
        if crosses_y {
            let x_intersect = (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x;
            if p.x < x_intersect {
                inside = !inside;
            }
        }
        j = i;
    }
    inside
}

/// Generates clipped even-odd scanline pairs `(start, end)` for vector filling / engraving.
pub fn generate_engrave_scanlines(
    contours: &[&[Point2]],
    scan_gap_mm: f64,
    direction: EngraveDirection,
) -> Vec<(Point2, Point2)> {
    let gap = scan_gap_mm.max(0.02);
    let mut all_pts = Vec::new();
    for c in contours {
        all_pts.extend_from_slice(c);
    }
    let Some(bbox) = BBox2::from_points(&all_pts) else {
        return Vec::new();
    };

    let horizontal = matches!(
        direction,
        EngraveDirection::XSwing | EngraveDirection::XUnilateralism
    );
    let swing = matches!(
        direction,
        EngraveDirection::XSwing | EngraveDirection::YSwing
    );

    let (primary_min, primary_max) = if horizontal {
        (bbox.min_y, bbox.max_y)
    } else {
        (bbox.min_x, bbox.max_x)
    };

    let mut result = Vec::new();
    let mut row_idx = 0usize;
    let mut coord = primary_min + gap * 0.5;

    while coord <= primary_max - 1e-6 {
        let mut intersections: Vec<f64> = Vec::new();
        for poly in contours {
            if poly.len() < 3 {
                continue;
            }
            for i in 0..poly.len() {
                let p1 = poly[i];
                let p2 = poly[(i + 1) % poly.len()];
                let (u1, v1, u2, v2) = if horizontal {
                    (p1.y, p1.x, p2.y, p2.x)
                } else {
                    (p1.x, p1.y, p2.x, p2.y)
                };
                if (u1 > coord) != (u2 > coord) {
                    let t = (coord - u1) / (u2 - u1);
                    intersections.push(v1 + t * (v2 - v1));
                }
            }
        }

        intersections.sort_by(|a, b| a.total_cmp(b));
        let reverse_row = swing && (row_idx % 2 == 1);

        let mut spans: Vec<(Point2, Point2)> = intersections
            .as_chunks::<2>()
            .0
            .iter()
            .filter_map(|pair| {
                let s = pair[0];
                let e = pair[1];
                if (e - s).abs() <= 1e-4 {
                    return None;
                }
                let (a, b) = if horizontal {
                    (Point2::new(s, coord), Point2::new(e, coord))
                } else {
                    (Point2::new(coord, s), Point2::new(coord, e))
                };
                if reverse_row {
                    Some((b, a))
                } else {
                    Some((a, b))
                }
            })
            .collect();

        if reverse_row {
            spans.reverse();
        }
        result.extend(spans);

        coord += gap;
        row_idx += 1;
    }

    result
}

#[derive(Clone)]
struct ContourWorkItem {
    entity_id: u64,
    layer_id: u32,
    layer_order: usize,
    layer_snapshot: Layer,
    pts: Vec<Point2>,
    closed: bool,
    bbox: BBox2,
    nesting_depth: usize,
}

impl ContourWorkItem {
    fn start_point(&self) -> Point2 {
        self.pts[0]
    }

    fn end_point(&self) -> Point2 {
        if self.closed {
            self.pts[0]
        } else {
            self.pts[self.pts.len() - 1]
        }
    }

    fn centroid(&self) -> Point2 {
        if self.pts.is_empty() {
            return Point2::default();
        }
        let n = self.pts.len() as f64;
        let sx: f64 = self.pts.iter().map(|p| p.x).sum();
        let sy: f64 = self.pts.iter().map(|p| p.y).sum();
        Point2::new(sx / n, sy / n)
    }
}

fn polygon_to_closed_path(pts: &[Point2]) -> Option<Path2D> {
    Path2D::polyline(pts, true).ok()
}

fn strip_duplicate_closing_point(mut pts: Vec<Point2>, closed: bool) -> Vec<Point2> {
    if closed && pts.len() >= 2 && pts[0].distance_to(*pts.last().unwrap_or(&pts[0])) < 1e-6 {
        pts.pop();
    }
    pts
}

/// Coalesces overly dense collinear/smooth curve micro-chords (`< 0.8 mm`) while keeping sharp corners
/// intact so the motion controller maintains constant cutting speed around curves.
fn coalesce_smooth_micro_chords(pts: Vec<Point2>, closed: bool, tol_mm: f64) -> Vec<Point2> {
    if pts.len() <= 3 {
        return pts;
    }
    let eps = tol_mm.max(0.02);
    let mut out = Vec::with_capacity(pts.len());
    out.push(pts[0]);

    for i in 1..pts.len() {
        let is_last = !closed && i == pts.len() - 1;
        if is_last {
            out.push(pts[i]);
            break;
        }
        let anchor = *out.last().unwrap();
        let cur = pts[i];
        let next = pts[(i + 1) % pts.len()];

        let vx1 = cur.x - anchor.x;
        let vy1 = cur.y - anchor.y;
        let vx2 = next.x - cur.x;
        let vy2 = next.y - cur.y;
        let len1 = (vx1 * vx1 + vy1 * vy1).sqrt();
        let len2 = (vx2 * vx2 + vy2 * vy2).sqrt();
        let span_len = anchor.distance_to(next);

        if len1 < 1e-6 {
            continue;
        }
        if len2 > 1e-6 && len1 < 0.8 && span_len < 1.2 {
            let dot = (vx1 * vx2 + vy1 * vy2) / (len1 * len2);
            if dot > 0.90 && span_len > 1e-6 {
                let perp = ((next.x - anchor.x) * (anchor.y - cur.y)
                    - (anchor.x - cur.x) * (next.y - anchor.y))
                    .abs()
                    / span_len;
                if perp <= eps {
                    continue;
                }
            }
        }
        out.push(cur);
    }

    out
}

fn bbox_contains(outer: BBox2, inner: BBox2) -> bool {
    outer.min_x <= inner.min_x + 1e-4
        && outer.min_y <= inner.min_y + 1e-4
        && outer.max_x >= inner.max_x - 1e-4
        && outer.max_y >= inner.max_y - 1e-4
}

fn compute_nesting_depths(items: &mut [ContourWorkItem]) {
    let n = items.len();
    for i in 0..n {
        if !items[i].closed || items[i].pts.len() < 3 {
            items[i].nesting_depth = 0;
            continue;
        }
        let probe = items[i].pts[0];
        let mut depth = 0usize;
        for (j, other) in items.iter().enumerate() {
            if i == j || !other.closed || other.pts.len() < 3 {
                continue;
            }
            if bbox_contains(other.bbox, items[i].bbox) && point_in_polygon(probe, &other.pts) {
                depth += 1;
            }
        }
        items[i].nesting_depth = depth;
    }
}

fn apply_kerf_to_closed_items(items: &mut [ContourWorkItem], cfg: &OptimizeConfig) {
    if cfg.kerf_mm.abs() <= 1e-6 {
        return;
    }
    let half_kerf = cfg.kerf_mm * 0.5;
    for item in items.iter_mut() {
        if !item.closed || item.pts.len() < 3 {
            continue;
        }
        let mode = item.layer_snapshot.params.work_mode;
        if !matches!(
            mode,
            WorkMode::Cut | WorkMode::EngraveThenCut | WorkMode::Hole
        ) {
            continue;
        }
        // Holes shrink inward (-half_kerf); outer contours expand outward (+half_kerf).
        let is_hole = item.nesting_depth % 2 == 1;
        let delta = if is_hole { -half_kerf } else { half_kerf };
        let Some(path) = polygon_to_closed_path(&item.pts) else {
            continue;
        };
        if let Ok(offsetted) = offset_path(&path, delta, cfg.flatten_tolerance_mm) {
            let flat = offsetted.flatten(cfg.flatten_tolerance_mm);
            if let Some((best_pts, best_closed)) = flat
                .into_iter()
                .max_by(|(a, ca), (b, cb)| {
                    polyline_length(a, *ca).total_cmp(&polyline_length(b, *cb))
                })
            {
                let cleaned = strip_duplicate_closing_point(best_pts, best_closed);
                if cleaned.len() >= 3 {
                    if let Some(bb) = BBox2::from_points(&cleaned) {
                        item.pts = cleaned;
                        item.bbox = bb;
                    }
                }
            }
        }
    }
}

/// Picks the vertex on `pts` closest to `from` and rotates closed contours to start there.
pub fn auto_start_point(item_pts: &mut [Point2], closed: bool, from: Point2) {
    if !closed || item_pts.len() < 3 {
        return;
    }
    if let Some((best_idx, _)) = item_pts
        .iter()
        .enumerate()
        .min_by(|(_, a), (_, b)| a.distance_to(from).total_cmp(&b.distance_to(from)))
    {
        item_pts.rotate_left(best_idx);
    }
}

fn nearest_neighbor_indices(items: &mut [ContourWorkItem], start_pos: Point2, auto_start: bool) -> Vec<usize> {
    let n = items.len();
    let mut used = vec![false; n];
    let mut order = Vec::with_capacity(n);
    let mut cur = start_pos;

    for _ in 0..n {
        let mut best_i = 0usize;
        let mut best_dist = f64::INFINITY;
        for (i, item) in items.iter().enumerate() {
            if used[i] {
                continue;
            }
            let d = if auto_start && item.closed {
                item.pts
                    .iter()
                    .map(|p| cur.distance_to(*p))
                    .fold(f64::INFINITY, f64::min)
            } else {
                cur.distance_to(item.start_point())
            };
            if d < best_dist {
                best_dist = d;
                best_i = i;
            }
        }
        used[best_i] = true;
        if auto_start && items[best_i].closed {
            auto_start_point(&mut items[best_i].pts, true, cur);
        }
        cur = items[best_i].end_point();
        order.push(best_i);
    }

    order
}

fn partition_travel_cost(items: &[ContourWorkItem], order: &[usize], start_pos: Point2) -> f64 {
    let mut cost = 0.0;
    let mut cur = start_pos;
    for &idx in order {
        cost += cur.distance_to(items[idx].start_point());
        cur = items[idx].end_point();
    }
    cost
}

fn two_opt_refine(items: &[ContourWorkItem], order: &mut [usize], start_pos: Point2) {
    let n = order.len();
    if n < 3 {
        return;
    }
    let mut best_cost = partition_travel_cost(items, order, start_pos);
    let mut improved = true;
    let mut guard = 0usize;

    while improved && guard < 64 {
        improved = false;
        guard += 1;
        for i in 0..(n - 1) {
            for j in (i + 1)..n {
                order[i..=j].reverse();
                let cand_cost = partition_travel_cost(items, order, start_pos);
                if cand_cost + 1e-6 < best_cost {
                    best_cost = cand_cost;
                    improved = true;
                } else {
                    order[i..=j].reverse();
                }
            }
        }
    }
}

fn emit_cut_contour(
    item: &ContourWorkItem,
    cfg: &OptimizeConfig,
    cur_pos: &mut Point2,
    rapid_speed_mms: f64,
    segments: &mut Vec<ToolpathSegment>,
) {
    let params = &item.layer_snapshot.params;
    let speed = params.speed_mms.max(0.1);
    let power = if params.use_laser1 {
        params.laser1_work_power_pct
    } else {
        params.laser2_work_power_pct
    };

    let lead_cfg = LeadConfig {
        kind: cfg.lead_kind,
        lead_in_mm: cfg.lead_in_mm,
        lead_out_mm: cfg.lead_out_mm,
        angle_deg: cfg.lead_angle_deg,
        is_hole: item.nesting_depth % 2 == 1,
    };

    let lead_in = if item.closed {
        generate_lead_in(&item.pts, 0, &lead_cfg)
    } else {
        Vec::new()
    };

    let rapid_target = lead_in.first().copied().unwrap_or_else(|| item.start_point());
    if cur_pos.distance_to(rapid_target) > 1e-5 {
        segments.push(ToolpathSegment {
            kind: MoveKind::Rapid,
            layer_id: item.layer_id,
            entity_id: Some(item.entity_id),
            start: *cur_pos,
            end: rapid_target,
            speed_mms: rapid_speed_mms,
            power_pct: 0.0,
            nesting_depth: item.nesting_depth,
        });
        *cur_pos = rapid_target;
    }

    for pair in lead_in.windows(2) {
        if pair[0].distance_to(pair[1]) > 1e-6 {
            segments.push(ToolpathSegment {
                kind: MoveKind::LeadIn,
                layer_id: item.layer_id,
                entity_id: Some(item.entity_id),
                start: pair[0],
                end: pair[1],
                speed_mms: speed,
                power_pct: power,
                nesting_depth: item.nesting_depth,
            });
            *cur_pos = pair[1];
        }
    }

    let n = item.pts.len();
    let seg_count = if item.closed { n } else { n.saturating_sub(1) };
    for i in 0..seg_count {
        let a = item.pts[i];
        let b = item.pts[(i + 1) % n];
        if a.distance_to(b) > 1e-6 {
            segments.push(ToolpathSegment {
                kind: MoveKind::Cut,
                layer_id: item.layer_id,
                entity_id: Some(item.entity_id),
                start: a,
                end: b,
                speed_mms: speed,
                power_pct: power,
                nesting_depth: item.nesting_depth,
            });
            *cur_pos = b;
        }
    }

    // Optional overlap on closed loops to avoid tiny uncut seam.
    if item.closed && params.overlap_mm > 1e-4 && item.pts.len() >= 2 {
        let mut remaining = params.overlap_mm;
        for i in 0..n {
            if remaining <= 1e-5 {
                break;
            }
            let a = item.pts[i];
            let b = item.pts[(i + 1) % n];
            let seg_len = a.distance_to(b);
            if seg_len <= 1e-6 {
                continue;
            }
            let end_pt = if remaining >= seg_len {
                remaining -= seg_len;
                b
            } else {
                let t = remaining / seg_len;
                remaining = 0.0;
                a.lerp(b, t)
            };
            segments.push(ToolpathSegment {
                kind: MoveKind::Cut,
                layer_id: item.layer_id,
                entity_id: Some(item.entity_id),
                start: *cur_pos,
                end: end_pt,
                speed_mms: speed,
                power_pct: power,
                nesting_depth: item.nesting_depth,
            });
            *cur_pos = end_pt;
        }
    }

    if item.closed && params.overlap_mm <= 1e-4 {
        let lead_out = generate_lead_out(&item.pts, 0, &lead_cfg);
        for pair in lead_out.windows(2) {
            if pair[0].distance_to(pair[1]) > 1e-6 {
                segments.push(ToolpathSegment {
                    kind: MoveKind::LeadOut,
                    layer_id: item.layer_id,
                    entity_id: Some(item.entity_id),
                    start: pair[0],
                    end: pair[1],
                    speed_mms: speed,
                    power_pct: power,
                    nesting_depth: item.nesting_depth,
                });
                *cur_pos = pair[1];
            }
        }
    }
}

/// Optimizes and converts all active layers of a `Document` into a `ToolpathProgram`.
pub fn generate_toolpath(doc: &Document, cfg: &OptimizeConfig) -> ToolpathProgram {
    let mut items: Vec<ContourWorkItem> = Vec::new();

    for entity in &doc.entities {
        if !entity.visible || entity.is_construction {
            continue;
        }
        let Some((layer_order, layer)) = doc
            .layers
            .iter()
            .enumerate()
            .find(|(_, l)| l.id == entity.layer_id)
        else {
            continue;
        };
        if !layer.params.is_output {
            continue;
        }

        let flat = entity.path.flatten(cfg.flatten_tolerance_mm);
        for (raw_pts, closed) in flat {
            let stripped = strip_duplicate_closing_point(raw_pts, closed);
            let pts = coalesce_smooth_micro_chords(stripped, closed, cfg.flatten_tolerance_mm);
            if pts.len() < 2 || polyline_length(&pts, closed) < 1e-4 {
                continue;
            }
            let Some(bbox) = BBox2::from_points(&pts) else {
                continue;
            };
            items.push(ContourWorkItem {
                entity_id: entity.id,
                layer_id: layer.id,
                layer_order,
                layer_snapshot: layer.clone(),
                pts,
                closed,
                bbox,
                nesting_depth: 0,
            });
        }
    }

    compute_nesting_depths(&mut items);
    apply_kerf_to_closed_items(&mut items, cfg);

    // Group items by layer first to handle Engrave fill vs vector Cut/Hole cleanly.
    let mut by_layer: BTreeMap<usize, Vec<ContourWorkItem>> = BTreeMap::new();
    for item in items {
        by_layer.entry(item.layer_order).or_default().push(item);
    }

    let visible_ids: Vec<u64> = doc
        .entities
        .iter()
        .filter(|e| e.visible && !e.is_construction)
        .map(|e| e.id)
        .chain(doc.rasters.iter().map(|r| r.id))
        .collect();
    let work_bbox = doc.selection_bbox(&visible_ids);
    let output_ids: Vec<u64> = doc
        .entities
        .iter()
        .filter(|e| {
            e.visible
                && !e.is_construction
                && doc
                    .layers
                    .iter()
                    .find(|l| l.id == e.layer_id)
                    .is_some_and(|l| l.params.is_output)
        })
        .map(|e| e.id)
        .chain(
            doc.rasters
                .iter()
                .filter(|r| {
                    doc.layers
                        .iter()
                        .find(|l| l.id == r.layer_id)
                        .is_some_and(|l| l.params.is_output)
                })
                .map(|r| r.id),
        )
        .collect();
    let output_bbox = doc.selection_bbox(&output_ids);
    let job_origin = compute_job_origin(output_bbox.or(work_bbox), cfg.origin_mode, cfg.start_origin);

    let mut program = ToolpathProgram {
        name: doc.name.clone(),
        work_bbox,
        job_origin: Some(job_origin),
        ..Default::default()
    };
    let mut cur_pos = job_origin;
    let rapid_speed = program.rapid_speed_mms;

    for (_layer_order, mut layer_items) in by_layer {
        let Some(first_layer) = layer_items.first().map(|it| it.layer_snapshot.clone()) else {
            continue;
        };
        let params = &first_layer.params;

        if matches!(
            params.work_mode,
            WorkMode::Engrave | WorkMode::EngraveThenCut
        ) {
            let polys: Vec<&[Point2]> = layer_items
                .iter()
                .filter(|it| it.closed && it.pts.len() >= 3)
                .map(|it| it.pts.as_slice())
                .collect();
            let scanlines =
                generate_engrave_scanlines(&polys, params.scan_gap_mm, params.engrave_direction);
            let power = if params.use_laser1 {
                params.laser1_work_power_pct
            } else {
                params.laser2_work_power_pct
            };
            for (s, e) in scanlines {
                if cur_pos.distance_to(s) > 1e-5 {
                    program.segments.push(ToolpathSegment {
                        kind: MoveKind::Rapid,
                        layer_id: first_layer.id,
                        entity_id: None,
                        start: cur_pos,
                        end: s,
                        speed_mms: rapid_speed,
                        power_pct: 0.0,
                        nesting_depth: 0,
                    });
                }
                program.segments.push(ToolpathSegment {
                    kind: MoveKind::Engrave,
                    layer_id: first_layer.id,
                    entity_id: None,
                    start: s,
                    end: e,
                    speed_mms: params.speed_mms.max(0.1),
                    power_pct: power,
                    nesting_depth: 0,
                });
                cur_pos = e;
            }
            if params.work_mode == WorkMode::Engrave {
                continue;
            }
        }

        if params.work_mode == WorkMode::CenterHole {
            for item in &layer_items {
                let c = item.centroid();
                if cur_pos.distance_to(c) > 1e-5 {
                    program.segments.push(ToolpathSegment {
                        kind: MoveKind::Rapid,
                        layer_id: item.layer_id,
                        entity_id: Some(item.entity_id),
                        start: cur_pos,
                        end: c,
                        speed_mms: rapid_speed,
                        power_pct: 0.0,
                        nesting_depth: item.nesting_depth,
                    });
                }
                let p_end = Point2::new(c.x + 0.05, c.y);
                let power = if params.use_laser1 {
                    params.laser1_work_power_pct
                } else {
                    params.laser2_work_power_pct
                };
                program.segments.push(ToolpathSegment {
                    kind: MoveKind::Cut,
                    layer_id: item.layer_id,
                    entity_id: Some(item.entity_id),
                    start: c,
                    end: p_end,
                    speed_mms: params.speed_mms.max(0.1),
                    power_pct: power,
                    nesting_depth: item.nesting_depth,
                });
                cur_pos = p_end;
            }
            continue;
        }

        // Partition strictly by Reverse(nesting_depth) when inside_first is enabled so 2-Opt
        // NEVER reorders an outer perimeter ahead of an inner hole.
        let mut by_depth: BTreeMap<Reverse<usize>, Vec<ContourWorkItem>> = BTreeMap::new();
        for item in layer_items.drain(..) {
            let key = if cfg.inside_first {
                Reverse(item.nesting_depth)
            } else {
                Reverse(0)
            };
            by_depth.entry(key).or_default().push(item);
        }

        for (_depth_key, mut part) in by_depth {
            let mut order: Vec<usize> = match cfg.algorithm {
                SortAlgorithm::None | SortAlgorithm::ByLayer => (0..part.len()).collect(),
                SortAlgorithm::NearestNeighbor => {
                    nearest_neighbor_indices(&mut part, cur_pos, cfg.auto_start_point)
                }
                SortAlgorithm::TwoOpt => {
                    let mut nn = nearest_neighbor_indices(&mut part, cur_pos, cfg.auto_start_point);
                    two_opt_refine(&part, &mut nn, cur_pos);
                    // Re-align start vertex on closed loops after 2-opt reordering.
                    if cfg.auto_start_point {
                        let mut sim_pos = cur_pos;
                        for &idx in &nn {
                            let is_closed = part[idx].closed;
                            auto_start_point(&mut part[idx].pts, is_closed, sim_pos);
                            sim_pos = part[idx].end_point();
                        }
                    }
                    nn
                }
            };

            for idx in order.drain(..) {
                emit_cut_contour(
                    &part[idx],
                    cfg,
                    &mut cur_pos,
                    rapid_speed,
                    &mut program.segments,
                );
            }
        }
    }

    program
}

/// Exposes contour rotation helper for callers that want deterministic seam selection.
pub fn rotate_contour_start(item_pts: &mut [Point2], start_idx: usize) {
    if !item_pts.is_empty() {
        let idx = start_idx % item_pts.len();
        item_pts.rotate_left(idx);
    }
}
