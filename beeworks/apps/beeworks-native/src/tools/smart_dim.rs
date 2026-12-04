//! Ferramenta Cota Inteligente (`SmartDim`, atalho `D`) fiel ao fluxo CAD/Corel do BeeWorks.
//!
//! Suporta detecção inteligente de:
//! - Centros e circunferências de círculos (`Ø` ou `R` com `Shift`)
//! - 4 cantos e 4 bordas de retângulos alinhados (`Largura` / `Altura` / distância entre bordas)
//! - Vértices e arestas/segmentos individuais de caminhos Bezier e polilinhas
//! - Dois fluxos: clique-clique (`Idle -> SmartDimPickedOne -> SmartDimPickedTwo -> Commit`)
//!   e clique-arrasta em objetos/arestas únicas (`Largura`, `Altura`, `Diâmetro`, `Aresta`).

use super::{draw_live_hud, ToolInputCtx};
use crate::theme::{self, BeePalette};
use crate::ui_state::{
    CanvasCamera, CanvasInteraction, DimDraftTarget, DimEdgeOrient, ToastLevel, ToolKind, UiState,
};
use bw_app::{AppState, CanvasDimKind, CanvasDimension, DimAnchor, DimAnchorKind, UpsertCanvasDimReq};
use bw_cad::{Document, Entity, Point2};
use eframe::egui::{self, CursorIcon, Pos2, Rect, Stroke, Vec2};

/// Resultado inferido para prévia e criação de uma cota paramétrica.
#[derive(Debug, Clone)]
pub struct InferredDim {
    pub kind: CanvasDimKind,
    pub a: DimAnchor,
    pub b: Option<DimAnchor>,
    pub value_mm: f64,
    pub offset_pt: Point2,
}

fn point_to_seg_dist(p: Point2, a: Point2, b: Point2) -> f64 {
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let len_sq = dx * dx + dy * dy;
    if len_sq <= 1e-12 {
        return p.distance_to(a);
    }
    let t = (((p.x - a.x) * dx + (p.y - a.y) * dy) / len_sq).clamp(0.0, 1.0);
    let proj = Point2::new(a.x + t * dx, a.y + t * dy);
    p.distance_to(proj)
}

fn is_circular_entity(ent: &Entity) -> bool {
    let Some(sp) = ent.path.subpaths.first() else {
        return false;
    };
    if ent.path.subpaths.len() != 1 || !sp.closed || sp.nodes.len() != 4 {
        return false;
    }
    let Some(bb) = ent.path.bbox(0.05) else {
        return false;
    };
    let w = bb.width();
    let h = bb.height();
    if w <= 1e-3 || h <= 1e-3 || (w - h).abs() > w.max(h) * 0.08 {
        return false;
    }
    sp.nodes
        .iter()
        .all(|n| n.handle_in.is_some() && n.handle_out.is_some())
}

fn is_axis_aligned_rect(ent: &Entity) -> bool {
    let Some(sp) = ent.path.subpaths.first() else {
        return false;
    };
    if ent.path.subpaths.len() != 1 || !sp.closed {
        return false;
    }
    let Some(bb) = ent.path.bbox(0.05) else {
        return false;
    };
    let n = sp.nodes.len();
    if n == 4 {
        return sp.nodes.iter().all(|node| {
            let on_x = (node.pos.x - bb.min_x).abs() < 0.05 || (node.pos.x - bb.max_x).abs() < 0.05;
            let on_y = (node.pos.y - bb.min_y).abs() < 0.05 || (node.pos.y - bb.max_y).abs() < 0.05;
            on_x && on_y && node.handle_in.is_none() && node.handle_out.is_none()
        });
    }
    ent.corner_radii.is_some() && (4..=8).contains(&n)
}

/// Detecta o alvo geométrico mais relevante sob `world_mm` para criação de cotas.
pub fn hit_test_dim_target(
    entities: &[Entity],
    world_mm: Point2,
    px_per_mm: f32,
) -> Option<DimDraftTarget> {
    let scale = (px_per_mm as f64).max(0.15);
    let tol_edge = (10.0 / scale).max(3.5);
    let tol_pt = (8.5 / scale).max(3.0);

    // 1. Pontos exatos: centros de círculo, cantos de retângulo e vértices.
    for ent in entities.iter().rev() {
        if !ent.visible {
            continue;
        }
        let Some(bb) = ent.path.bbox(0.05) else {
            continue;
        };
        if is_circular_entity(ent) {
            let c = bb.center();
            let r = bb.width().max(bb.height()) * 0.5;
            if world_mm.distance_to(c) <= tol_pt {
                return Some(DimDraftTarget {
                    anchor: DimAnchor {
                        entity_id: Some(ent.id),
                        kind: DimAnchorKind::EntityCircle,
                        subpath_idx: None,
                        node_idx: None,
                        fallback_pt: c,
                    },
                    second_anchor: None,
                    entity_id: ent.id,
                    label: format!("Centro · Ø {:.1} mm", r * 2.0),
                    highlight_pts: vec![c],
                    is_point_only: false,
                    is_circle: true,
                    circle_radius: r,
                    object_dim_kind: Some(CanvasDimKind::Diameter),
                    edge_orient: None,
                });
            }
        } else if is_axis_aligned_rect(ent) {
            let corners = [
                (DimAnchorKind::CornerTopLeft, Point2::new(bb.min_x, bb.min_y)),
                (DimAnchorKind::CornerTopRight, Point2::new(bb.max_x, bb.min_y)),
                (DimAnchorKind::CornerBottomRight, Point2::new(bb.max_x, bb.max_y)),
                (DimAnchorKind::CornerBottomLeft, Point2::new(bb.min_x, bb.max_y)),
            ];
            for (kind, pt) in corners {
                if world_mm.distance_to(pt) <= tol_pt {
                    return Some(DimDraftTarget {
                        anchor: DimAnchor {
                            entity_id: Some(ent.id),
                            kind,
                            subpath_idx: None,
                            node_idx: None,
                            fallback_pt: pt,
                        },
                        second_anchor: None,
                        entity_id: ent.id,
                        label: "Canto".to_string(),
                        highlight_pts: vec![pt],
                        is_point_only: true,
                        is_circle: false,
                        circle_radius: 0.0,
                        object_dim_kind: None,
                        edge_orient: None,
                    });
                }
            }
        } else {
            for (si, sp) in ent.path.subpaths.iter().enumerate() {
                for (ni, node) in sp.nodes.iter().enumerate() {
                    if world_mm.distance_to(node.pos) <= tol_pt {
                        return Some(DimDraftTarget {
                            anchor: DimAnchor {
                                entity_id: Some(ent.id),
                                kind: DimAnchorKind::EntityVertex,
                                subpath_idx: Some(si),
                                node_idx: Some(ni),
                                fallback_pt: node.pos,
                            },
                            second_anchor: None,
                            entity_id: ent.id,
                            label: "Vértice".to_string(),
                            highlight_pts: vec![node.pos],
                            is_point_only: true,
                            is_circle: false,
                            circle_radius: 0.0,
                            object_dim_kind: None,
                            edge_orient: None,
                        });
                    }
                }
            }
        }
    }

    // 2. Circunferência de círculos / furos.
    for ent in entities.iter().rev() {
        if !ent.visible || !is_circular_entity(ent) {
            continue;
        }
        let Some(bb) = ent.path.bbox(0.05) else {
            continue;
        };
        let c = bb.center();
        let r = bb.width().max(bb.height()) * 0.5;
        if (world_mm.distance_to(c) - r).abs() <= tol_edge {
            return Some(DimDraftTarget {
                anchor: DimAnchor {
                    entity_id: Some(ent.id),
                    kind: DimAnchorKind::EntityCircle,
                    subpath_idx: None,
                    node_idx: None,
                    fallback_pt: c,
                },
                second_anchor: None,
                entity_id: ent.id,
                label: format!("Ø {:.1} mm", r * 2.0),
                highlight_pts: vec![c],
                is_point_only: false,
                is_circle: true,
                circle_radius: r,
                object_dim_kind: Some(CanvasDimKind::Diameter),
                edge_orient: None,
            });
        }
    }

    // 3. Bordas de retângulos alinhados.
    for ent in entities.iter().rev() {
        if !ent.visible || !is_axis_aligned_rect(ent) {
            continue;
        }
        let Some(bb) = ent.path.bbox(0.05) else {
            continue;
        };
        let edges = [
            (
                DimAnchorKind::EdgeTop,
                Point2::new(bb.min_x, bb.min_y),
                Point2::new(bb.max_x, bb.min_y),
                DimEdgeOrient::Horizontal,
                CanvasDimKind::ObjectWidth,
                format!("Largura {:.1} mm", bb.width()),
            ),
            (
                DimAnchorKind::EdgeBottom,
                Point2::new(bb.min_x, bb.max_y),
                Point2::new(bb.max_x, bb.max_y),
                DimEdgeOrient::Horizontal,
                CanvasDimKind::ObjectWidth,
                format!("Largura {:.1} mm", bb.width()),
            ),
            (
                DimAnchorKind::EdgeLeft,
                Point2::new(bb.min_x, bb.min_y),
                Point2::new(bb.min_x, bb.max_y),
                DimEdgeOrient::Vertical,
                CanvasDimKind::ObjectHeight,
                format!("Altura {:.1} mm", bb.height()),
            ),
            (
                DimAnchorKind::EdgeRight,
                Point2::new(bb.max_x, bb.min_y),
                Point2::new(bb.max_x, bb.max_y),
                DimEdgeOrient::Vertical,
                CanvasDimKind::ObjectHeight,
                format!("Altura {:.1} mm", bb.height()),
            ),
        ];
        let mut best: Option<(usize, f64)> = None;
        for (idx, (_, p1, p2, _, _, _)) in edges.iter().enumerate() {
            let d = point_to_seg_dist(world_mm, *p1, *p2);
            if d <= tol_edge && best.map(|(_, bd)| d < bd).unwrap_or(true) {
                best = Some((idx, d));
            }
        }
        if let Some((idx, _)) = best {
            let (kind, p1, p2, orient, obj_kind, label) = &edges[idx];
            let mid = Point2::new((p1.x + p2.x) * 0.5, (p1.y + p2.y) * 0.5);
            return Some(DimDraftTarget {
                anchor: DimAnchor {
                    entity_id: Some(ent.id),
                    kind: *kind,
                    subpath_idx: None,
                    node_idx: None,
                    fallback_pt: mid,
                },
                second_anchor: None,
                entity_id: ent.id,
                label: label.clone(),
                highlight_pts: vec![*p1, *p2],
                is_point_only: false,
                is_circle: false,
                circle_radius: 0.0,
                object_dim_kind: Some(*obj_kind),
                edge_orient: Some(*orient),
            });
        }
    }

    // 4. Segmentos de linhas, polígonos, estrelas e caminhos Bezier.
    for ent in entities.iter().rev() {
        if !ent.visible {
            continue;
        }
        for (si, sp) in ent.path.subpaths.iter().enumerate() {
            let n = sp.nodes.len();
            let seg_count = if sp.closed { n } else { n.saturating_sub(1) };
            for ni in 0..seg_count {
                let a_pt = sp.nodes[ni].pos;
                let b_idx = (ni + 1) % n;
                let b_pt = sp.nodes[b_idx].pos;
                if point_to_seg_dist(world_mm, a_pt, b_pt) <= tol_edge {
                    let dx = (b_pt.x - a_pt.x).abs();
                    let dy = (b_pt.y - a_pt.y).abs();
                    let orient = if dy <= dx * 0.12 {
                        DimEdgeOrient::Horizontal
                    } else if dx <= dy * 0.12 {
                        DimEdgeOrient::Vertical
                    } else {
                        DimEdgeOrient::Diagonal
                    };
                    return Some(DimDraftTarget {
                        anchor: DimAnchor {
                            entity_id: Some(ent.id),
                            kind: DimAnchorKind::EntityVertex,
                            subpath_idx: Some(si),
                            node_idx: Some(ni),
                            fallback_pt: a_pt,
                        },
                        second_anchor: Some(DimAnchor {
                            entity_id: Some(ent.id),
                            kind: DimAnchorKind::EntityVertex,
                            subpath_idx: Some(si),
                            node_idx: Some(b_idx),
                            fallback_pt: b_pt,
                        }),
                        entity_id: ent.id,
                        label: format!("Aresta {:.1} mm", a_pt.distance_to(b_pt)),
                        highlight_pts: vec![a_pt, b_pt],
                        is_point_only: false,
                        is_circle: false,
                        circle_radius: 0.0,
                        object_dim_kind: Some(CanvasDimKind::EdgeLength),
                        edge_orient: Some(orient),
                    });
                }
            }
        }
    }

    None
}

/// Resolve um `DimAnchor` em coordenadas atuais do documento (espelha `bw-app::resolve_dim_anchor`).
pub fn resolve_dim_anchor_pt(doc: &Document, anchor: &DimAnchor) -> Point2 {
    let Some(eid) = anchor.entity_id else {
        return anchor.fallback_pt;
    };
    let Some(ent) = doc.entity(eid) else {
        return anchor.fallback_pt;
    };
    let bb = ent.path.bbox(0.01);
    match anchor.kind {
        DimAnchorKind::EntityCenter | DimAnchorKind::EntityCircle => {
            bb.map(|b| b.center()).unwrap_or(anchor.fallback_pt)
        }
        DimAnchorKind::EdgeLeft => bb
            .map(|b| Point2::new(b.min_x, (b.min_y + b.max_y) * 0.5))
            .unwrap_or(anchor.fallback_pt),
        DimAnchorKind::EdgeRight => bb
            .map(|b| Point2::new(b.max_x, (b.min_y + b.max_y) * 0.5))
            .unwrap_or(anchor.fallback_pt),
        DimAnchorKind::EdgeTop => bb
            .map(|b| Point2::new((b.min_x + b.max_x) * 0.5, b.min_y))
            .unwrap_or(anchor.fallback_pt),
        DimAnchorKind::EdgeBottom => bb
            .map(|b| Point2::new((b.min_x + b.max_x) * 0.5, b.max_y))
            .unwrap_or(anchor.fallback_pt),
        DimAnchorKind::CornerTopLeft => bb
            .map(|b| Point2::new(b.min_x, b.min_y))
            .unwrap_or(anchor.fallback_pt),
        DimAnchorKind::CornerTopRight => bb
            .map(|b| Point2::new(b.max_x, b.min_y))
            .unwrap_or(anchor.fallback_pt),
        DimAnchorKind::CornerBottomRight => bb
            .map(|b| Point2::new(b.max_x, b.max_y))
            .unwrap_or(anchor.fallback_pt),
        DimAnchorKind::CornerBottomLeft => bb
            .map(|b| Point2::new(b.min_x, b.max_y))
            .unwrap_or(anchor.fallback_pt),
        DimAnchorKind::EntityVertex => {
            if let (Some(si), Some(ni)) = (anchor.subpath_idx, anchor.node_idx) {
                if let Some(pos) = ent
                    .path
                    .subpaths
                    .get(si)
                    .and_then(|sp| sp.nodes.get(ni))
                    .map(|n| n.pos)
                {
                    return pos;
                }
            }
            anchor.fallback_pt
        }
        DimAnchorKind::EntityMidpoint => {
            if let (Some(si), Some(ni)) = (anchor.subpath_idx, anchor.node_idx) {
                if let Some(sp) = ent.path.subpaths.get(si) {
                    if !sp.nodes.is_empty() {
                        let a = sp.nodes[ni % sp.nodes.len()].pos;
                        let next_i = if sp.closed {
                            (ni + 1) % sp.nodes.len()
                        } else {
                            (ni + 1).min(sp.nodes.len().saturating_sub(1))
                        };
                        let b = sp.nodes[next_i].pos;
                        return Point2::new((a.x + b.x) * 0.5, (a.y + b.y) * 0.5);
                    }
                }
            }
            anchor.fallback_pt
        }
        DimAnchorKind::BedPoint => anchor.fallback_pt,
    }
}

/// Infere automaticamente o tipo e valor da cota para 1 ou 2 alvos capturados.
pub fn infer_draft_dim(
    doc: &Document,
    target_a: &DimDraftTarget,
    target_b: Option<&DimDraftTarget>,
    cursor_mm: Point2,
    shift_key: bool,
) -> InferredDim {
    let Some(tb) = target_b else {
        if target_a.is_circle && target_a.circle_radius > 0.0 {
            let kind = if shift_key {
                CanvasDimKind::Radius
            } else {
                CanvasDimKind::Diameter
            };
            let val = if kind == CanvasDimKind::Radius {
                target_a.circle_radius
            } else {
                target_a.circle_radius * 2.0
            };
            return InferredDim {
                kind,
                a: target_a.anchor.clone(),
                b: None,
                value_mm: val,
                offset_pt: cursor_mm,
            };
        }

        if let Some(obj_kind @ (CanvasDimKind::ObjectWidth | CanvasDimKind::ObjectHeight)) =
            target_a.object_dim_kind
        {
            let bb = doc
                .entity(target_a.entity_id)
                .and_then(|e| e.path.bbox(0.05));
            let val = match (obj_kind, bb) {
                (CanvasDimKind::ObjectHeight, Some(b)) => b.height(),
                (CanvasDimKind::ObjectWidth, Some(b)) => b.width(),
                _ => 10.0,
            };
            return InferredDim {
                kind: obj_kind,
                a: target_a.anchor.clone(),
                b: None,
                value_mm: val,
                offset_pt: cursor_mm,
            };
        }

        let pa = resolve_dim_anchor_pt(doc, &target_a.anchor);
        let pb = target_a
            .second_anchor
            .as_ref()
            .map(|b| resolve_dim_anchor_pt(doc, b))
            .unwrap_or(pa);
        return InferredDim {
            kind: CanvasDimKind::EdgeLength,
            a: target_a.anchor.clone(),
            b: target_a.second_anchor.clone(),
            value_mm: pa.distance_to(pb),
            offset_pt: cursor_mm,
        };
    };

    // Dois alvos no mesmo retângulo (bordas opostas viram Largura/Altura).
    if target_a.entity_id == tb.entity_id {
        let same_lr = matches!(
            (target_a.anchor.kind, tb.anchor.kind),
            (DimAnchorKind::EdgeLeft, DimAnchorKind::EdgeRight)
                | (DimAnchorKind::EdgeRight, DimAnchorKind::EdgeLeft)
        );
        if same_lr {
            let w = doc
                .entity(target_a.entity_id)
                .and_then(|e| e.path.bbox(0.05))
                .map(|b| b.width())
                .unwrap_or(10.0);
            return InferredDim {
                kind: CanvasDimKind::ObjectWidth,
                a: target_a.anchor.clone(),
                b: None,
                value_mm: w,
                offset_pt: cursor_mm,
            };
        }
        let same_tb = matches!(
            (target_a.anchor.kind, tb.anchor.kind),
            (DimAnchorKind::EdgeTop, DimAnchorKind::EdgeBottom)
                | (DimAnchorKind::EdgeBottom, DimAnchorKind::EdgeTop)
        );
        if same_tb {
            let h = doc
                .entity(target_a.entity_id)
                .and_then(|e| e.path.bbox(0.05))
                .map(|b| b.height())
                .unwrap_or(10.0);
            return InferredDim {
                kind: CanvasDimKind::ObjectHeight,
                a: target_a.anchor.clone(),
                b: None,
                value_mm: h,
                offset_pt: cursor_mm,
            };
        }
    }

    let pa = resolve_dim_anchor_pt(doc, &target_a.anchor);
    let pb = resolve_dim_anchor_pt(doc, &tb.anchor);
    let min_x = pa.x.min(pb.x);
    let max_x = pa.x.max(pb.x);
    let min_y = pa.y.min(pb.y);
    let max_y = pa.y.max(pb.y);
    let dx = (pb.x - pa.x).abs();
    let dy = (pb.y - pa.y).abs();

    let kind = if shift_key {
        CanvasDimKind::DistanceAligned
    } else if (target_a.edge_orient == Some(DimEdgeOrient::Vertical)
        || tb.edge_orient == Some(DimEdgeOrient::Vertical))
        && target_a.edge_orient != Some(DimEdgeOrient::Horizontal)
        && tb.edge_orient != Some(DimEdgeOrient::Horizontal)
        && dx > 0.1
    {
        CanvasDimKind::DistanceX
    } else if (target_a.edge_orient == Some(DimEdgeOrient::Horizontal)
        || tb.edge_orient == Some(DimEdgeOrient::Horizontal))
        && target_a.edge_orient != Some(DimEdgeOrient::Vertical)
        && tb.edge_orient != Some(DimEdgeOrient::Vertical)
        && dy > 0.1
    {
        CanvasDimKind::DistanceY
    } else if (cursor_mm.y < min_y - 2.0 || cursor_mm.y > max_y + 2.0)
        && cursor_mm.x >= min_x - 18.0
        && cursor_mm.x <= max_x + 18.0
        && dx > 0.1
    {
        CanvasDimKind::DistanceX
    } else if (cursor_mm.x < min_x - 2.0 || cursor_mm.x > max_x + 2.0)
        && cursor_mm.y >= min_y - 18.0
        && cursor_mm.y <= max_y + 18.0
        && dy > 0.1
    {
        CanvasDimKind::DistanceY
    } else if dx >= dy * 1.4 && dx > 0.1 {
        CanvasDimKind::DistanceX
    } else if dy >= dx * 1.4 && dy > 0.1 {
        CanvasDimKind::DistanceY
    } else {
        CanvasDimKind::DistanceAligned
    };

    let value_mm = match kind {
        CanvasDimKind::DistanceX => dx,
        CanvasDimKind::DistanceY => dy,
        _ => dx.hypot(dy),
    };

    InferredDim {
        kind,
        a: target_a.anchor.clone(),
        b: Some(tb.anchor.clone()),
        value_mm,
        offset_pt: cursor_mm,
    }
}

fn commit_inferred_dim(app: &mut AppState, ui_state: &mut UiState, inferred: InferredDim) {
    let expr = format!("{:.2} mm", inferred.value_mm.max(0.01));
    match app.upsert_canvas_dimension(UpsertCanvasDimReq {
        id: None,
        kind: inferred.kind,
        a: inferred.a,
        b: inferred.b,
        target_expr: expr,
        offset_pt: inferred.offset_pt,
        reference_only: Some(true),
    }) {
        Ok(_) => {
            ui_state.camera.show_dimensions = true;
            ui_state.selected_dim_id = app.active_tab().dimensions.last().map(|d| d.id);
        }
        Err(e) => ui_state.notify(ToastLevel::Warn, e),
    }
}

fn is_distinct_target(
    doc: &Document,
    a: &DimDraftTarget,
    b: &DimDraftTarget,
    px_per_mm: f32,
) -> bool {
    let pa = resolve_dim_anchor_pt(doc, &a.anchor);
    let pb = resolve_dim_anchor_pt(doc, &b.anchor);
    let min_sep = (8.0 / (px_per_mm as f64).max(0.15)).max(3.0);
    a.entity_id != b.entity_id || a.anchor.kind != b.anchor.kind || pa.distance_to(pb) > min_sep
}

/// Atualiza estado ao mover o ponteiro durante `SmartDim`.
pub fn handle_hover_move(
    app: &AppState,
    ui_state: &mut UiState,
    raw_world: Point2,
    shift_down: bool,
) {
    let _ = app;
    match &mut ui_state.interaction {
        CanvasInteraction::SmartDimPickedOne {
            cur_world,
            shift_down: sh,
            ..
        }
        | CanvasInteraction::SmartDimPickedTwo {
            cur_world,
            shift_down: sh,
            ..
        } => {
            *cur_world = raw_world;
            *sh = shift_down;
        }
        _ => {}
    }
}

/// Inicia arrasto no modo `SmartDim`: se clicar sobre alvo geométrico único (aresta/círculo/borda),
/// entra em `SmartDimPickedOne` para permitir criar com 1 único arrasto também.
pub fn start_drag(ctx: &mut ToolInputCtx<'_>, raw_world: Point2) {
    if !matches!(ctx.ui_state.interaction, CanvasInteraction::Idle) {
        return;
    }
    let hit = hit_test_dim_target(
        &ctx.app.active_tab().doc.entities,
        raw_world,
        ctx.ui_state.camera.px_per_mm,
    );
    if let Some(target_a) = hit {
        ctx.ui_state.interaction = CanvasInteraction::SmartDimPickedOne {
            target_a: Box::new(target_a),
            cur_world: raw_world,
            shift_down: ctx.shift_down,
        };
    }
}

/// Atualiza prévia durante arrasto no modo `SmartDim`.
pub fn dragged(ctx: &mut ToolInputCtx<'_>, raw_world: Point2) {
    if let CanvasInteraction::SmartDimPickedOne {
        cur_world,
        shift_down,
        ..
    } = &mut ctx.ui_state.interaction
    {
        *cur_world = raw_world;
        *shift_down = ctx.shift_down;
    }
}

/// Ao soltar um arrasto iniciado em `SmartDim`: se moveu para fora de um alvo medível (borda/círculo/aresta),
/// confirma imediatamente a cota onde o usuário soltou (estilo CorelDRAW clássico!).
pub fn finish_drag(ctx: &mut ToolInputCtx<'_>, end_pos: Option<Pos2>) {
    let CanvasInteraction::SmartDimPickedOne {
        target_a,
        cur_world,
        shift_down,
    } = ctx.ui_state.interaction.clone()
    else {
        return;
    };

    let pa = resolve_dim_anchor_pt(&ctx.app.active_tab().doc, &target_a.anchor);
    let end_world = end_pos
        .map(|p| ctx.ui_state.camera.screen_to_world(p, ctx.viewport))
        .unwrap_or(cur_world);
    let min_drag_mm = (10.0 / (ctx.ui_state.camera.px_per_mm as f64).max(0.15)).max(2.5);

    if !target_a.is_point_only && end_world.distance_to(pa) >= min_drag_mm {
        let inferred = infer_draft_dim(
            &ctx.app.active_tab().doc,
            &target_a,
            None,
            end_world,
            shift_down || ctx.shift_down,
        );
        ctx.ui_state.interaction = CanvasInteraction::Idle;
        commit_inferred_dim(ctx.app, ctx.ui_state, inferred);
    }
}

/// Fluxo principal por cliques da `Cota Inteligente` (idêntico ao `VectorCanvas.tsx`).
pub fn clicked(ctx: &mut ToolInputCtx<'_>, raw_world: Point2) {
    let hit = hit_test_dim_target(
        &ctx.app.active_tab().doc.entities,
        raw_world,
        ctx.ui_state.camera.px_per_mm,
    );

    match ctx.ui_state.interaction.clone() {
        CanvasInteraction::Idle => {
            if let Some(target_a) = hit {
                ctx.ui_state.selected_dim_id = None;
                ctx.ui_state.interaction = CanvasInteraction::SmartDimPickedOne {
                    target_a: Box::new(target_a),
                    cur_world: raw_world,
                    shift_down: ctx.shift_down,
                };
            }
        }
        CanvasInteraction::SmartDimPickedOne { target_a, .. } => {
            if let Some(target_b) = hit {
                if is_distinct_target(
                    &ctx.app.active_tab().doc,
                    &target_a,
                    &target_b,
                    ctx.ui_state.camera.px_per_mm,
                ) {
                    ctx.ui_state.interaction = CanvasInteraction::SmartDimPickedTwo {
                        target_a,
                        target_b: Box::new(target_b),
                        cur_world: raw_world,
                        shift_down: ctx.shift_down,
                    };
                    return;
                }
            }
            if target_a.is_point_only {
                return;
            }
            let inferred = infer_draft_dim(
                &ctx.app.active_tab().doc,
                &target_a,
                None,
                raw_world,
                ctx.shift_down,
            );
            ctx.ui_state.interaction = CanvasInteraction::Idle;
            commit_inferred_dim(ctx.app, ctx.ui_state, inferred);
        }
        CanvasInteraction::SmartDimPickedTwo {
            target_a, target_b, ..
        } => {
            let inferred = infer_draft_dim(
                &ctx.app.active_tab().doc,
                &target_a,
                Some(&target_b),
                raw_world,
                ctx.shift_down,
            );
            ctx.ui_state.interaction = CanvasInteraction::Idle;
            commit_inferred_dim(ctx.app, ctx.ui_state, inferred);
        }
        _ => {}
    }
}

fn draw_arrow_head(painter: &egui::Painter, tip: Pos2, angle: f32, size: f32, col: egui::Color32) {
    let dir = Vec2::new(angle.cos(), angle.sin());
    let perp = Vec2::new(-angle.sin(), angle.cos());
    let base = tip - dir * size;
    let p1 = base + perp * (size * 0.42);
    let p2 = base - perp * (size * 0.42);
    painter.add(egui::Shape::convex_polygon(
        vec![tip, p1, p2],
        col,
        Stroke::NONE,
    ));
}

/// Desenha uma cota técnica completa no canvas (linhas de chamada, setas e pill de medida).
#[allow(clippy::too_many_arguments)]
pub fn draw_technical_dimension(
    painter: &egui::Painter,
    viewport: Rect,
    camera: &CanvasCamera,
    doc: &Document,
    kind: CanvasDimKind,
    a: &DimAnchor,
    b: Option<&DimAnchor>,
    offset_pt: Point2,
    value_mm: f64,
    unit_factor: f64,
    unit_label: &str,
    reference_only: bool,
    selected: bool,
    hovered: bool,
    preview: bool,
    pal: &BeePalette,
) {
    let pa_w = resolve_dim_anchor_pt(doc, a);
    let pb_w = b.map(|bb| resolve_dim_anchor_pt(doc, bb)).unwrap_or(pa_w);

    let (mut p1_w, mut p2_w) = (pa_w, pb_w);
    if let Some(eid) = a.entity_id {
        if let Some(ent) = doc.entity(eid) {
            if let Some(bb) = ent.path.bbox(0.01) {
                match kind {
                    CanvasDimKind::ObjectWidth => {
                        let y_ref = if (offset_pt.y - bb.min_y).abs() <= (offset_pt.y - bb.max_y).abs() {
                            bb.min_y
                        } else {
                            bb.max_y
                        };
                        p1_w = Point2::new(bb.min_x, y_ref);
                        p2_w = Point2::new(bb.max_x, y_ref);
                    }
                    CanvasDimKind::ObjectHeight => {
                        let x_ref = if (offset_pt.x - bb.min_x).abs() <= (offset_pt.x - bb.max_x).abs() {
                            bb.min_x
                        } else {
                            bb.max_x
                        };
                        p1_w = Point2::new(x_ref, bb.min_y);
                        p2_w = Point2::new(x_ref, bb.max_y);
                    }
                    CanvasDimKind::Diameter | CanvasDimKind::Radius => {
                        let c = bb.center();
                        let r = bb.width().max(bb.height()) * 0.5;
                        let ang = (offset_pt.y - c.y).atan2(offset_pt.x - c.x);
                        let rim_a = Point2::new(c.x + ang.cos() * r, c.y + ang.sin() * r);
                        let rim_b = if kind == CanvasDimKind::Radius {
                            c
                        } else {
                            Point2::new(c.x - ang.cos() * r, c.y - ang.sin() * r)
                        };
                        p1_w = rim_b;
                        p2_w = rim_a;
                    }
                    _ => {}
                }
            }
        }
    }

    let (d1_w, d2_w) = match kind {
        CanvasDimKind::DistanceX | CanvasDimKind::ObjectWidth => (
            Point2::new(p1_w.x, offset_pt.y),
            Point2::new(p2_w.x, offset_pt.y),
        ),
        CanvasDimKind::DistanceY | CanvasDimKind::ObjectHeight => (
            Point2::new(offset_pt.x, p1_w.y),
            Point2::new(offset_pt.x, p2_w.y),
        ),
        CanvasDimKind::DistanceAligned | CanvasDimKind::EdgeLength => {
            let ux = p2_w.x - p1_w.x;
            let uy = p2_w.y - p1_w.y;
            let len = ux.hypot(uy);
            if len > 1e-4 {
                let nx = -uy / len;
                let ny = ux / len;
                let d = (offset_pt.x - p1_w.x) * nx + (offset_pt.y - p1_w.y) * ny;
                (
                    Point2::new(p1_w.x + nx * d, p1_w.y + ny * d),
                    Point2::new(p2_w.x + nx * d, p2_w.y + ny * d),
                )
            } else {
                (offset_pt, offset_pt)
            }
        }
        CanvasDimKind::Diameter | CanvasDimKind::Radius => (p1_w, p2_w),
    };

    let s1 = camera.world_to_screen(p1_w, viewport);
    let s2 = camera.world_to_screen(p2_w, viewport);
    let ds1 = camera.world_to_screen(d1_w, viewport);
    let ds2 = camera.world_to_screen(d2_w, viewport);
    let pill_c = camera.world_to_screen(offset_pt, viewport);

    let main_col = if preview {
        pal.state_ready
    } else if selected {
        pal.gold_hover
    } else if hovered {
        pal.gold_primary
    } else if reference_only {
        pal.state_ready
    } else {
        pal.state_preview
    };
    let ext_col = main_col.gamma_multiply(0.55);

    if !matches!(kind, CanvasDimKind::Diameter | CanvasDimKind::Radius) {
        painter.add(egui::Shape::dashed_line(
            &[s1, ds1],
            Stroke::new(1.0, ext_col),
            3.0,
            2.5,
        ));
        painter.add(egui::Shape::dashed_line(
            &[s2, ds2],
            Stroke::new(1.0, ext_col),
            3.0,
            2.5,
        ));
    } else {
        let mid_s = Pos2::new((ds1.x + ds2.x) * 0.5, (ds1.y + ds2.y) * 0.5);
        painter.add(egui::Shape::dashed_line(
            &[mid_s, pill_c],
            Stroke::new(1.0, ext_col),
            3.0,
            2.5,
        ));
    }

    painter.line_segment([ds1, ds2], Stroke::new(if selected { 1.7 } else { 1.3 }, main_col));
    let span = ds1.distance(ds2);
    if span > 10.0 {
        let ang = (ds2.y - ds1.y).atan2(ds2.x - ds1.x);
        draw_arrow_head(painter, ds2, ang, 6.5, main_col);
        if kind != CanvasDimKind::Radius {
            draw_arrow_head(painter, ds1, ang + std::f32::consts::PI, 6.5, main_col);
        }
    }

    let prefix = match kind {
        CanvasDimKind::Diameter => "Ø ",
        CanvasDimKind::Radius => "R ",
        _ => "",
    };
    let ref_mark = if reference_only { " (Ref)" } else { "" };
    let label = format!("{prefix}{:.2} {unit_label}{ref_mark}", value_mm * unit_factor);
    let pill_pos = if matches!(kind, CanvasDimKind::Diameter | CanvasDimKind::Radius) {
        pill_c
    } else {
        let mid = Pos2::new((ds1.x + ds2.x) * 0.5, (ds1.y + ds2.y) * 0.5);
        if pill_c.distance(mid) > 36.0 {
            pill_c
        } else {
            mid
        }
    };
    let pill_rect = Rect::from_center_size(
        pill_pos,
        Vec2::new((label.len() as f32) * 6.2 + 12.0, 18.0),
    );
    painter.rect_filled(pill_rect, 4.0, pal.bg_surface);
    painter.rect_stroke(
        pill_rect,
        4.0,
        Stroke::new(if selected { 1.8 } else { 1.0 }, main_col),
        egui::StrokeKind::Inside,
    );
    painter.text(
        pill_pos,
        egui::Align2::CENTER_CENTER,
        label,
        egui::FontId::monospace(10.0),
        if selected { pal.ink_primary } else { main_col },
    );
}

/// Calcula o retângulo em tela da pill de uma cota existente para hit-test preciso e seleção.
pub fn dim_pill_rect(
    dim: &CanvasDimension,
    viewport: Rect,
    camera: &CanvasCamera,
    doc: &Document,
    unit_factor: f64,
    unit_label: &str,
) -> Rect {
    let prefix = match dim.kind {
        CanvasDimKind::Diameter => "Ø ",
        CanvasDimKind::Radius => "R ",
        _ => "",
    };
    let ref_mark = if dim.reference_only { " (Ref)" } else { "" };
    let label = format!("{prefix}{:.2} {unit_label}{ref_mark}", dim.value_mm * unit_factor);

    let pa_w = resolve_dim_anchor_pt(doc, &dim.a);
    let pb_w = dim
        .b
        .as_ref()
        .map(|b| resolve_dim_anchor_pt(doc, b))
        .unwrap_or(pa_w);

    let pill_pos = if matches!(dim.kind, CanvasDimKind::Diameter | CanvasDimKind::Radius) {
        camera.world_to_screen(dim.offset_pt, viewport)
    } else {
        let (p1, p2) = match dim.kind {
            CanvasDimKind::ObjectWidth | CanvasDimKind::DistanceX => (
                Point2::new(pa_w.x, dim.offset_pt.y),
                Point2::new(pb_w.x, dim.offset_pt.y),
            ),
            CanvasDimKind::ObjectHeight | CanvasDimKind::DistanceY => (
                Point2::new(dim.offset_pt.x, pa_w.y),
                Point2::new(dim.offset_pt.x, pb_w.y),
            ),
            _ => (dim.offset_pt, dim.offset_pt),
        };
        let ds1 = camera.world_to_screen(p1, viewport);
        let ds2 = camera.world_to_screen(p2, viewport);
        let pill_c = camera.world_to_screen(dim.offset_pt, viewport);
        let mid = Pos2::new((ds1.x + ds2.x) * 0.5, (ds1.y + ds2.y) * 0.5);
        if matches!(dim.kind, CanvasDimKind::DistanceAligned | CanvasDimKind::EdgeLength)
            || pill_c.distance(mid) > 36.0
        {
            pill_c
        } else {
            mid
        }
    };

    Rect::from_center_size(
        pill_pos,
        Vec2::new((label.len() as f32) * 6.2 + 16.0, 20.0),
    )
}

/// Renderiza prévia transitória e highlight de hover da `Cota Inteligente`.
pub fn draw_overlay(
    ui: &egui::Ui,
    painter: &egui::Painter,
    viewport: Rect,
    app: &AppState,
    ui_state: &UiState,
    f: f64,
    u: &str,
) {
    let doc = &app.active_tab().doc;
    let pal = theme::from_ui(ui);
    let shift_down = ui.input(|i| i.modifiers.shift);

    // Destaque do alvo sob hover antes do 1º clique ou durante escolha do 2º alvo
    if ui_state.active_tool == ToolKind::SmartDim {
        if let Some(hover_pos) = ui.input(|i| i.pointer.hover_pos()) {
            if viewport.contains(hover_pos) {
                let w = ui_state.camera.screen_to_world(hover_pos, viewport);
                if let Some(target) = hit_test_dim_target(&doc.entities, w, ui_state.camera.px_per_mm)
                {
                    for pt in &target.highlight_pts {
                        let s = ui_state.camera.world_to_screen(*pt, viewport);
                        painter.circle_filled(s, 4.0, pal.state_ready);
                    }
                    if matches!(ui_state.interaction, CanvasInteraction::Idle) {
                        draw_live_hud(ui, painter, &target.label);
                    }
                }
            }
        }
    }

    match &ui_state.interaction {
        CanvasInteraction::SmartDimPickedOne {
            target_a,
            cur_world,
            shift_down: sh,
        } => {
            for pt in &target_a.highlight_pts {
                let s = ui_state.camera.world_to_screen(*pt, viewport);
                painter.circle_filled(s, 4.5, pal.gold_primary);
            }
            if target_a.is_point_only {
                let pa = resolve_dim_anchor_pt(doc, &target_a.anchor);
                let sa = ui_state.camera.world_to_screen(pa, viewport);
                let sc = ui_state.camera.world_to_screen(*cur_world, viewport);
                painter.add(egui::Shape::dashed_line(
                    &[sa, sc],
                    Stroke::new(1.2, pal.state_ready),
                    4.0,
                    3.0,
                ));
                draw_live_hud(ui, painter, "Clique no 2º ponto ou vértice");
            } else {
                let inf = infer_draft_dim(doc, target_a, None, *cur_world, *sh || shift_down);
                draw_technical_dimension(
                    painter,
                    viewport,
                    &ui_state.camera,
                    doc,
                    inf.kind,
                    &inf.a,
                    inf.b.as_ref(),
                    inf.offset_pt,
                    inf.value_mm,
                    f,
                    u,
                    true,
                    false,
                    false,
                    true,
                    &pal,
                );
                draw_live_hud(ui, painter, "Clique para fixar cota (ou 2º alvo)");
            }
        }
        CanvasInteraction::SmartDimPickedTwo {
            target_a,
            target_b,
            cur_world,
            shift_down: sh,
        } => {
            for pt in target_a.highlight_pts.iter().chain(&target_b.highlight_pts) {
                let s = ui_state.camera.world_to_screen(*pt, viewport);
                painter.circle_filled(s, 4.5, pal.state_ready);
            }
            let inf = infer_draft_dim(
                doc,
                target_a,
                Some(target_b),
                *cur_world,
                *sh || shift_down,
            );
            draw_technical_dimension(
                painter,
                viewport,
                &ui_state.camera,
                doc,
                inf.kind,
                &inf.a,
                inf.b.as_ref(),
                inf.offset_pt,
                inf.value_mm,
                f,
                u,
                true,
                false,
                false,
                true,
                &pal,
            );
            draw_live_hud(ui, painter, "Posicione a cota (Shift = alinhada)");
        }
        _ => {}
    }
}

pub fn cursor_icon() -> CursorIcon {
    CursorIcon::Crosshair
}

#[cfg(test)]
mod tests {
    use super::*;
    use bw_cad::{Document, Path2D};

    #[test]
    fn hit_test_and_infer_rect_edge_and_circle_diameter() {
        let mut doc = Document::new("DimTest", 500.0, 400.0);
        let rect_id = doc.add_entity(
            0,
            Path2D::rectangle(10.0, 20.0, 80.0, 40.0, 0.0).expect("rect"),
            None,
        );
        let circ_id = doc.add_entity(
            0,
            Path2D::ellipse(200.0, 100.0, 25.0, 25.0).expect("circle"),
            None,
        );

        let top_hit = hit_test_dim_target(&doc.entities, Point2::new(50.0, 20.0), 2.0)
            .expect("should hit top edge");
        assert_eq!(top_hit.entity_id, rect_id);
        let inf_w = infer_draft_dim(&doc, &top_hit, None, Point2::new(50.0, 5.0), false);
        assert_eq!(inf_w.kind, CanvasDimKind::ObjectWidth);
        assert!((inf_w.value_mm - 80.0).abs() < 1e-6);

        let rim_hit = hit_test_dim_target(&doc.entities, Point2::new(225.0, 100.0), 2.0)
            .expect("should hit circle rim");
        assert_eq!(rim_hit.entity_id, circ_id);
        let inf_d = infer_draft_dim(&doc, &rim_hit, None, Point2::new(235.0, 90.0), false);
        assert_eq!(inf_d.kind, CanvasDimKind::Diameter);
        assert!((inf_d.value_mm - 50.0).abs() < 0.2);

        let inf_r = infer_draft_dim(&doc, &rim_hit, None, Point2::new(235.0, 90.0), true);
        assert_eq!(inf_r.kind, CanvasDimKind::Radius);
        assert!((inf_r.value_mm - 25.0).abs() < 0.2);
    }

    #[test]
    fn infer_two_point_corner_distance() {
        let mut doc = Document::new("DimPts", 500.0, 400.0);
        doc.add_entity(
            0,
            Path2D::rectangle(0.0, 0.0, 100.0, 50.0, 0.0).expect("r1"),
            None,
        );
        let c1 = hit_test_dim_target(&doc.entities, Point2::new(0.0, 0.0), 2.0).expect("c1");
        let c2 = hit_test_dim_target(&doc.entities, Point2::new(100.0, 50.0), 2.0).expect("c2");
        assert!(c1.is_point_only);
        assert!(c2.is_point_only);

        let inf_x = infer_draft_dim(&doc, &c1, Some(&c2), Point2::new(50.0, -15.0), false);
        assert_eq!(inf_x.kind, CanvasDimKind::DistanceX);
        assert!((inf_x.value_mm - 100.0).abs() < 1e-6);

        let inf_a = infer_draft_dim(&doc, &c1, Some(&c2), Point2::new(50.0, -15.0), true);
        assert_eq!(inf_a.kind, CanvasDimKind::DistanceAligned);
        assert!((inf_a.value_mm - 100.0_f64.hypot(50.0)).abs() < 1e-6);
    }
}
