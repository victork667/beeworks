use crate::options::{ImportOptions, ImportReport};
use bw_cad::{align_entities, AlignOp, Document, Entity, Path2D, Point2, SubPath};
use std::collections::HashSet;

fn close_open_subpaths(doc: &mut Document, tol: f64) -> usize {
    if tol <= 0.0 {
        return 0;
    }
    let mut closed_count = 0usize;
    for ent in &mut doc.entities {
        for sp in &mut ent.path.subpaths {
            if !sp.closed && sp.nodes.len() >= 3 {
                let first = sp.nodes.first().unwrap().pos;
                let last = sp.nodes.last().unwrap().pos;
                if first.distance_to(last) <= tol {
                    let removed = sp.nodes.pop().unwrap();
                    if removed.handle_in.is_some() {
                        sp.nodes[0].handle_in = removed.handle_in;
                    }
                    sp.closed = true;
                    closed_count += 1;
                }
            }
        }
    }
    closed_count
}

fn merge_connected_lines(doc: &mut Document, tol: f64) -> usize {
    if tol <= 0.0 {
        return 0;
    }
    let mut merged_count = 0usize;
    let mut by_layer: Vec<(u32, Vec<Entity>)> = Vec::new();
    for ent in doc.entities.drain(..) {
        if let Some((_, list)) = by_layer.iter_mut().find(|(lid, _)| *lid == ent.layer_id) {
            list.push(ent);
        } else {
            by_layer.push((ent.layer_id, vec![ent]));
        }
    }

    for (layer_id, ents) in by_layer {
        let mut open_chains: Vec<(Option<String>, SubPath)> = Vec::new();
        for ent in ents {
            if ent.path.subpaths.len() == 1 && !ent.path.subpaths[0].closed && ent.path.subpaths[0].nodes.len() >= 2 {
                let mut sp = ent.path.subpaths.into_iter().next().unwrap();
                let mut attached = false;
                for (_, chain) in &mut open_chains {
                    if chain.closed {
                        continue;
                    }
                    let c_start = chain.nodes.first().unwrap().pos;
                    let c_end = chain.nodes.last().unwrap().pos;
                    let s_start = sp.nodes.first().unwrap().pos;
                    let s_end = sp.nodes.last().unwrap().pos;

                    if c_end.distance_to(s_start) <= tol {
                        chain.nodes.extend(sp.nodes.drain(1..));
                        attached = true;
                    } else if c_end.distance_to(s_end) <= tol {
                        sp.reverse();
                        chain.nodes.extend(sp.nodes.drain(1..));
                        attached = true;
                    } else if c_start.distance_to(s_end) <= tol {
                        let tail = std::mem::take(&mut chain.nodes);
                        chain.nodes = std::mem::take(&mut sp.nodes);
                        chain.nodes.extend(tail.into_iter().skip(1));
                        attached = true;
                    } else if c_start.distance_to(s_start) <= tol {
                        sp.reverse();
                        let tail = std::mem::take(&mut chain.nodes);
                        chain.nodes = std::mem::take(&mut sp.nodes);
                        chain.nodes.extend(tail.into_iter().skip(1));
                        attached = true;
                    }

                    if attached {
                        merged_count += 1;
                        if chain.nodes.len() >= 3
                            && chain.nodes.first().unwrap().pos.distance_to(chain.nodes.last().unwrap().pos) <= tol
                        {
                            chain.nodes.pop();
                            chain.closed = true;
                        }
                        break;
                    }
                }
                if !attached {
                    open_chains.push((ent.name, sp));
                }
            } else {
                doc.entities.push(ent);
            }
        }

        for (name, sp) in open_chains {
            doc.add_entity(layer_id, Path2D { subpaths: vec![sp] }, name);
        }
    }

    merged_count
}

fn quantize_pt(p: Point2, tol: f64) -> (i64, i64) {
    let inv = 1.0 / tol.max(1e-5);
    ((p.x * inv).round() as i64, (p.y * inv).round() as i64)
}

type SegmentKey = (u32, (i64, i64), (i64, i64));

fn dedup_overlapping_lines(doc: &mut Document, tol: f64) -> usize {
    if tol <= 0.0 {
        return 0;
    }
    let mut seen: HashSet<SegmentKey> = HashSet::new();
    let mut removed = 0usize;
    let mut kept = Vec::with_capacity(doc.entities.len());

    for ent in doc.entities.drain(..) {
        if ent.path.subpaths.len() == 1
            && !ent.path.subpaths[0].closed
            && ent.path.subpaths[0].nodes.len() == 2
            && ent.path.subpaths[0].nodes[0].handle_out.is_none()
            && ent.path.subpaths[0].nodes[1].handle_in.is_none()
        {
            let q1 = quantize_pt(ent.path.subpaths[0].nodes[0].pos, tol);
            let q2 = quantize_pt(ent.path.subpaths[0].nodes[1].pos, tol);
            let key = if q1 <= q2 {
                (ent.layer_id, q1, q2)
            } else {
                (ent.layer_id, q2, q1)
            };
            if !seen.insert(key) {
                removed += 1;
                continue;
            }
        }
        kept.push(ent);
    }
    doc.entities = kept;
    removed
}

/// Applies LaserSoft import hygiene: merge connected open lines, close near-closed shapes,
/// remove overlapping duplicate lines, and optionally center on the laser bed.
pub fn apply_preprocess(doc: &mut Document, opts: &ImportOptions, report: &mut ImportReport) {
    report.removed_duplicates = dedup_overlapping_lines(doc, opts.dedup_tolerance_mm);
    report.merged_segments = merge_connected_lines(doc, opts.merge_connected_tolerance_mm);
    report.closed_shapes = close_open_subpaths(doc, opts.auto_close_tolerance_mm);

    if opts.center_on_bed {
        let all_ids: Vec<u64> = doc
            .entities
            .iter()
            .map(|e| e.id)
            .chain(doc.rasters.iter().map(|r| r.id))
            .collect();
        if !all_ids.is_empty() {
            let _ = align_entities(doc, &all_ids, AlignOp::CenterOnBed);
        }
    }

    report.entity_count = doc.entities.len();
    report.raster_count = doc.rasters.len();
    report.layer_count = doc.layers.len();
}
