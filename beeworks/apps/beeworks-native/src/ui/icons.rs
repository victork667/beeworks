use crate::theme::BeePalette;
use crate::ui_state::ToolKind;
use eframe::egui::{self, Color32, Pos2, Rect, Stroke, Vec2};
use std::f32::consts::TAU;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StdIcon {
    NewDoc,
    OpenProject,
    SaveProject,
    Import,
    Export,
    Undo,
    Redo,
    Copy,
    Paste,
    Duplicate,
    FitBed,
    ZoomSelection,
    RulerToggle,
    GridToggle,
    GuideToggle,
    DimToggle,
    BedSize,
    NudgeArrows,
    Sun,
    Moon,
    LockClosed,
    LockOpen,
    EyeOpen,
    EyeClosed,
    RotateApply,
    MirrorH,
    MirrorV,
    CornerLock,
    CornerSplit,
    Group,
    Ungroup,
    Combine,
    BreakApart,
    ToCurves,
    CenterOnBed,
    Constraint,
    BoolWeld,
    BoolTrim,
    KerfExpand,
    KerfContract,
    ConstructionToggle,
    VarsFx,
    HomeIcon,
    DownloadArrow,
    PlayArrow,
    PauseBars,
    NodeAdd,
    NodeDel,
    NodeCusp,
    NodeSmooth,
    NodeSymmetrical,
    SegLine,
    SegCurve,
    PathClose,
    PathBreak,
    PathReverse,
    PathStartNode,
    AlignNodesH,
    AlignNodesV,
    DistributeH,
    DistributeV,
    AutoReduce,
    ElasticMode,
    CornerFillet,
    CornerChamfer,
    CornerScallop,
    DockExpand,
    DockCollapse,
    TabLaser,
    TabObjects,
    TabAlign,
    PinFilled,
    PinOutline,
}

pub fn draw_bee_hex(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    stroke_col: Color32,
    width: f32,
) {
    let mut pts = Vec::with_capacity(7);
    for i in 0..6 {
        let ang = (i as f32) * (TAU / 6.0) - std::f32::consts::FRAC_PI_6;
        pts.push(Pos2::new(
            center.x + radius * ang.cos(),
            center.y + radius * ang.sin(),
        ));
    }
    pts.push(pts[0]);
    painter.add(egui::Shape::line(pts, Stroke::new(width, stroke_col)));
}

pub fn draw_honeycomb_watermark(painter: &egui::Painter, rect: Rect, pal: &BeePalette) {
    if rect.height() < 60.0 || rect.width() < 60.0 {
        return;
    }
    let col = pal.gold_primary.gamma_multiply(if pal.dark { 0.08 } else { 0.12 });
    let base = Pos2::new(rect.max.x - 36.0, rect.max.y - 32.0);
    let r = 13.0;
    let offsets = [
        Vec2::new(0.0, 0.0),
        Vec2::new(-22.5, -13.0),
        Vec2::new(-22.5, 13.0),
        Vec2::new(0.0, -26.0),
    ];
    for off in offsets {
        draw_bee_hex(painter, base + off, r, col, 1.1);
    }
}

pub fn draw_origin_reticle(painter: &egui::Painter, pos: Pos2, pal: &BeePalette) {
    let r = 5.5;
    let col = if pal.dark { pal.gold_primary } else { pal.gold_pressed };
    painter.circle_stroke(pos, r, Stroke::new(1.3, col));
    painter.line_segment(
        [Pos2::new(pos.x - r - 3.0, pos.y), Pos2::new(pos.x + r + 3.0, pos.y)],
        Stroke::new(1.1, col),
    );
    painter.line_segment(
        [Pos2::new(pos.x, pos.y - r - 3.0), Pos2::new(pos.x, pos.y + r + 3.0)],
        Stroke::new(1.1, col),
    );
    painter.circle_filled(pos, 1.6, col);
}

pub fn draw_std_icon(
    painter: &egui::Painter,
    rect: Rect,
    icon: StdIcon,
    col: Color32,
    pal: &BeePalette,
) {
    let c = rect.center();
    let s = rect.width().min(rect.height()) * 0.38;
    let st = Stroke::new(1.35, col);
    let accent_gold = if pal.dark { pal.gold_primary } else { pal.gold_pressed };

    match icon {
        StdIcon::NewDoc => {
            let doc = Rect::from_center_size(c, Vec2::new(s * 1.35, s * 1.7));
            painter.rect_stroke(doc, 1.0, st, egui::StrokeKind::Middle);
            painter.line_segment(
                [Pos2::new(c.x - s * 0.35, c.y), Pos2::new(c.x + s * 0.35, c.y)],
                Stroke::new(1.3, accent_gold),
            );
            painter.line_segment(
                [Pos2::new(c.x, c.y - s * 0.35), Pos2::new(c.x, c.y + s * 0.35)],
                Stroke::new(1.3, accent_gold),
            );
        }
        StdIcon::OpenProject => {
            let folder = Rect::from_center_size(
                Pos2::new(c.x, c.y + s * 0.1),
                Vec2::new(s * 1.7, s * 1.2),
            );
            painter.rect_stroke(folder, 1.0, st, egui::StrokeKind::Middle);
            painter.line_segment(
                [
                    Pos2::new(folder.min.x, folder.min.y),
                    Pos2::new(folder.min.x + s * 0.65, folder.min.y - s * 0.3),
                ],
                st,
            );
            painter.line_segment(
                [
                    Pos2::new(folder.min.x + s * 0.65, folder.min.y - s * 0.3),
                    Pos2::new(folder.center().x + s * 0.1, folder.min.y),
                ],
                st,
            );
        }
        StdIcon::SaveProject => {
            let box_r = Rect::from_center_size(c, Vec2::splat(s * 1.6));
            painter.rect_stroke(box_r, 1.0, st, egui::StrokeKind::Middle);
            let inner = Rect::from_min_max(
                Pos2::new(box_r.min.x + 2.5, box_r.min.y + 1.0),
                Pos2::new(box_r.max.x - 2.5, box_r.center().y),
            );
            painter.rect_stroke(
                inner,
                0.5,
                Stroke::new(1.0, accent_gold),
                egui::StrokeKind::Middle,
            );
        }
        StdIcon::Import => {
            let box_r = Rect::from_center_size(c, Vec2::splat(s * 1.55));
            painter.line_segment([box_r.left_bottom(), box_r.right_bottom()], st);
            painter.line_segment([box_r.left_top(), box_r.left_bottom()], st);
            painter.line_segment([box_r.right_top(), box_r.right_bottom()], st);
            painter.line_segment(
                [Pos2::new(c.x, box_r.min.y - 1.0), Pos2::new(c.x, c.y + s * 0.3)],
                Stroke::new(1.4, accent_gold),
            );
            painter.line_segment(
                [Pos2::new(c.x - s * 0.35, c.y - s * 0.05), Pos2::new(c.x, c.y + s * 0.35)],
                Stroke::new(1.4, accent_gold),
            );
            painter.line_segment(
                [Pos2::new(c.x + s * 0.35, c.y - s * 0.05), Pos2::new(c.x, c.y + s * 0.35)],
                Stroke::new(1.4, accent_gold),
            );
        }
        StdIcon::Export => {
            let box_r = Rect::from_center_size(c, Vec2::splat(s * 1.55));
            painter.line_segment([box_r.left_bottom(), box_r.right_bottom()], st);
            painter.line_segment([box_r.left_top(), box_r.left_bottom()], st);
            painter.line_segment([box_r.right_top(), box_r.right_bottom()], st);
            painter.line_segment(
                [Pos2::new(c.x, c.y + s * 0.3), Pos2::new(c.x, box_r.min.y - 1.0)],
                Stroke::new(1.4, pal.state_preview),
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - s * 0.35, box_r.min.y + s * 0.3),
                    Pos2::new(c.x, box_r.min.y - 1.0),
                ],
                Stroke::new(1.4, pal.state_preview),
            );
            painter.line_segment(
                [
                    Pos2::new(c.x + s * 0.35, box_r.min.y + s * 0.3),
                    Pos2::new(c.x, box_r.min.y - 1.0),
                ],
                Stroke::new(1.4, pal.state_preview),
            );
        }
        StdIcon::Undo => {
            let pts = vec![
                Pos2::new(c.x - s * 0.65, c.y - s * 0.15),
                Pos2::new(c.x + s * 0.35, c.y - s * 0.15),
                Pos2::new(c.x + s * 0.65, c.y + s * 0.15),
                Pos2::new(c.x + s * 0.35, c.y + s * 0.5),
                Pos2::new(c.x - s * 0.3, c.y + s * 0.5),
            ];
            painter.add(egui::Shape::line(pts, st));
            painter.line_segment(
                [
                    Pos2::new(c.x - s * 0.25, c.y - s * 0.55),
                    Pos2::new(c.x - s * 0.65, c.y - s * 0.15),
                ],
                st,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - s * 0.25, c.y + s * 0.25),
                    Pos2::new(c.x - s * 0.65, c.y - s * 0.15),
                ],
                st,
            );
        }
        StdIcon::Redo => {
            let pts = vec![
                Pos2::new(c.x + s * 0.65, c.y - s * 0.15),
                Pos2::new(c.x - s * 0.35, c.y - s * 0.15),
                Pos2::new(c.x - s * 0.65, c.y + s * 0.15),
                Pos2::new(c.x - s * 0.35, c.y + s * 0.5),
                Pos2::new(c.x + s * 0.3, c.y + s * 0.5),
            ];
            painter.add(egui::Shape::line(pts, st));
            painter.line_segment(
                [
                    Pos2::new(c.x + s * 0.25, c.y - s * 0.55),
                    Pos2::new(c.x + s * 0.65, c.y - s * 0.15),
                ],
                st,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x + s * 0.25, c.y + s * 0.25),
                    Pos2::new(c.x + s * 0.65, c.y - s * 0.15),
                ],
                st,
            );
        }
        StdIcon::Copy => {
            let r1 = Rect::from_min_size(
                Pos2::new(c.x - s * 0.7, c.y - s * 0.7),
                Vec2::splat(s * 1.05),
            );
            let r2 = Rect::from_min_size(
                Pos2::new(c.x - s * 0.2, c.y - s * 0.2),
                Vec2::splat(s * 1.05),
            );
            painter.rect_stroke(r1, 1.0, st, egui::StrokeKind::Middle);
            painter.rect_stroke(r2, 1.0, st, egui::StrokeKind::Middle);
        }
        StdIcon::Paste => {
            let r1 = Rect::from_center_size(
                Pos2::new(c.x, c.y + s * 0.1),
                Vec2::new(s * 1.25, s * 1.45),
            );
            painter.rect_stroke(r1, 1.0, st, egui::StrokeKind::Middle);
            painter.line_segment(
                [
                    Pos2::new(c.x - s * 0.35, r1.min.y),
                    Pos2::new(c.x + s * 0.35, r1.min.y),
                ],
                Stroke::new(2.0, accent_gold),
            );
        }
        StdIcon::Duplicate => {
            let r1 = Rect::from_min_size(
                Pos2::new(c.x - s * 0.75, c.y - s * 0.75),
                Vec2::splat(s),
            );
            let r2 = Rect::from_min_size(
                Pos2::new(c.x - s * 0.15, c.y - s * 0.15),
                Vec2::splat(s),
            );
            painter.rect_stroke(r1, 1.0, st, egui::StrokeKind::Middle);
            painter.rect_stroke(
                r2,
                1.0,
                Stroke::new(1.3, accent_gold),
                egui::StrokeKind::Middle,
            );
        }
        StdIcon::FitBed => {
            let r = Rect::from_center_size(c, Vec2::splat(s * 1.55));
            let k = s * 0.45;
            for (corner, dx, dy) in [
                (r.left_top(), k, k),
                (r.right_top(), -k, k),
                (r.left_bottom(), k, -k),
                (r.right_bottom(), -k, -k),
            ] {
                painter.line_segment([corner, Pos2::new(corner.x + dx, corner.y)], st);
                painter.line_segment([corner, Pos2::new(corner.x, corner.y + dy)], st);
            }
            painter.circle_filled(c, 1.5, accent_gold);
        }
        StdIcon::ZoomSelection => {
            let r = Rect::from_center_size(c, Vec2::splat(s * 1.35));
            painter.rect_stroke(r, 1.0, st, egui::StrokeKind::Middle);
            let ir = Rect::from_center_size(c, Vec2::splat(s * 0.65));
            painter.rect_filled(ir, 0.5, accent_gold);
        }
        StdIcon::RulerToggle => {
            let r = Rect::from_center_size(c, Vec2::new(s * 1.6, s * 1.0));
            painter.rect_stroke(r, 1.0, st, egui::StrokeKind::Middle);
            for dx in [-0.45_f32, 0.0, 0.45] {
                painter.line_segment(
                    [
                        Pos2::new(c.x + s * dx, r.max.y),
                        Pos2::new(c.x + s * dx, r.max.y - s * 0.42),
                    ],
                    st,
                );
            }
        }
        StdIcon::GridToggle => {
            let r = Rect::from_center_size(c, Vec2::splat(s * 1.45));
            painter.rect_stroke(r, 1.0, st, egui::StrokeKind::Middle);
            painter.line_segment([Pos2::new(c.x, r.min.y), Pos2::new(c.x, r.max.y)], st);
            painter.line_segment([Pos2::new(r.min.x, c.y), Pos2::new(r.max.x, c.y)], st);
        }
        StdIcon::GuideToggle => {
            let st_g = Stroke::new(1.25, pal.state_preview);
            painter.line_segment(
                [Pos2::new(c.x - s * 0.75, c.y - s * 0.25), Pos2::new(c.x + s * 0.75, c.y - s * 0.25)],
                st_g,
            );
            painter.line_segment(
                [Pos2::new(c.x - s * 0.25, c.y - s * 0.75), Pos2::new(c.x - s * 0.25, c.y + s * 0.75)],
                st_g,
            );
            painter.circle_filled(Pos2::new(c.x - s * 0.25, c.y - s * 0.25), 1.8, col);
        }
        StdIcon::DimToggle => {
            painter.line_segment(
                [Pos2::new(c.x - s * 0.7, c.y - s * 0.45), Pos2::new(c.x - s * 0.7, c.y + s * 0.45)],
                st,
            );
            painter.line_segment(
                [Pos2::new(c.x + s * 0.7, c.y - s * 0.45), Pos2::new(c.x + s * 0.7, c.y + s * 0.45)],
                st,
            );
            painter.line_segment(
                [Pos2::new(c.x - s * 0.65, c.y), Pos2::new(c.x + s * 0.65, c.y)],
                Stroke::new(1.4, accent_gold),
            );
        }
        StdIcon::BedSize => {
            let r = Rect::from_center_size(c, Vec2::new(s * 1.55, s * 1.15));
            painter.rect_stroke(r, 1.0, st, egui::StrokeKind::Middle);
            painter.line_segment([r.left_top(), r.right_bottom()], Stroke::new(1.0, accent_gold));
        }
        StdIcon::NudgeArrows => {
            painter.line_segment(
                [Pos2::new(c.x - s * 0.7, c.y), Pos2::new(c.x + s * 0.7, c.y)],
                st,
            );
            painter.line_segment(
                [Pos2::new(c.x, c.y - s * 0.7), Pos2::new(c.x, c.y + s * 0.7)],
                st,
            );
            painter.circle_filled(c, 1.7, accent_gold);
        }
        StdIcon::Sun => {
            painter.circle_stroke(c, s * 0.44, Stroke::new(1.35, accent_gold));
            for i in 0..8 {
                let a = (i as f32) * (TAU / 8.0);
                let p0 = Pos2::new(c.x + s * 0.62 * a.cos(), c.y + s * 0.62 * a.sin());
                let p1 = Pos2::new(c.x + s * 0.85 * a.cos(), c.y + s * 0.85 * a.sin());
                painter.line_segment([p0, p1], Stroke::new(1.2, accent_gold));
            }
        }
        StdIcon::Moon => {
            painter.circle_stroke(Pos2::new(c.x - s * 0.08, c.y), s * 0.58, st);
            painter.circle_filled(Pos2::new(c.x + s * 0.25, c.y - s * 0.15), s * 0.42, pal.bg_graphite);
        }
        StdIcon::LockClosed | StdIcon::LockOpen => {
            let body = Rect::from_center_size(
                Pos2::new(c.x, c.y + s * 0.25),
                Vec2::new(s * 1.15, s * 0.9),
            );
            painter.rect_stroke(body, 1.5, st, egui::StrokeKind::Middle);
            painter.circle_filled(body.center(), 1.3, accent_gold);
            let shackle_dx = if matches!(icon, StdIcon::LockOpen) {
                s * 0.42
            } else {
                0.0
            };
            let arc_pts: Vec<Pos2> = (0..=10)
                .map(|i| {
                    let t = (i as f32) / 10.0;
                    let ang = std::f32::consts::PI * (1.0 - t);
                    Pos2::new(
                        c.x + shackle_dx + (s * 0.36) * ang.cos(),
                        body.min.y - (s * 0.44) * ang.sin(),
                    )
                })
                .collect();
            painter.add(egui::Shape::line(arc_pts, st));
        }
        StdIcon::EyeOpen | StdIcon::EyeClosed => {
            let pts_top = vec![
                Pos2::new(c.x - s * 0.78, c.y),
                Pos2::new(c.x - s * 0.35, c.y - s * 0.42),
                Pos2::new(c.x + s * 0.35, c.y - s * 0.42),
                Pos2::new(c.x + s * 0.78, c.y),
            ];
            let pts_bot = vec![
                Pos2::new(c.x - s * 0.78, c.y),
                Pos2::new(c.x - s * 0.35, c.y + s * 0.42),
                Pos2::new(c.x + s * 0.35, c.y + s * 0.42),
                Pos2::new(c.x + s * 0.78, c.y),
            ];
            painter.add(egui::Shape::line(pts_top, st));
            painter.add(egui::Shape::line(pts_bot, st));
            if matches!(icon, StdIcon::EyeOpen) {
                painter.circle_filled(c, s * 0.24, pal.state_preview);
            } else {
                painter.line_segment(
                    [
                        Pos2::new(c.x - s * 0.65, c.y + s * 0.52),
                        Pos2::new(c.x + s * 0.65, c.y - s * 0.52),
                    ],
                    Stroke::new(1.3, col),
                );
            }
        }
        StdIcon::RotateApply => {
            let pts: Vec<Pos2> = (0..=14)
                .map(|i| {
                    let a = -0.35 + (i as f32 / 14.0) * (TAU * 0.76);
                    Pos2::new(c.x + s * 0.62 * a.cos(), c.y + s * 0.62 * a.sin())
                })
                .collect();
            painter.add(egui::Shape::line(pts.clone(), st));
            if let Some(&tip) = pts.last() {
                painter.circle_filled(tip, 1.9, accent_gold);
            }
        }
        StdIcon::MirrorH => {
            // Eixo vertical tracejado + 2 triângulos espelhados (CorelDRAW style)
            painter.line_segment(
                [Pos2::new(c.x, c.y - s * 0.78), Pos2::new(c.x, c.y + s * 0.78)],
                Stroke::new(1.1, pal.ink_muted),
            );
            let left_tri = vec![
                Pos2::new(c.x - s * 0.18, c.y - s * 0.48),
                Pos2::new(c.x - s * 0.78, c.y + s * 0.48),
                Pos2::new(c.x - s * 0.18, c.y + s * 0.48),
            ];
            painter.add(egui::Shape::convex_polygon(left_tri, col, Stroke::NONE));
            let mut right_tri = vec![
                Pos2::new(c.x + s * 0.18, c.y - s * 0.48),
                Pos2::new(c.x + s * 0.78, c.y + s * 0.48),
                Pos2::new(c.x + s * 0.18, c.y + s * 0.48),
            ];
            right_tri.push(right_tri[0]);
            painter.add(egui::Shape::line(right_tri, Stroke::new(1.3, accent_gold)));
        }
        StdIcon::MirrorV => {
            // Eixo horizontal + 2 triângulos espelhados verticalmente
            painter.line_segment(
                [Pos2::new(c.x - s * 0.78, c.y), Pos2::new(c.x + s * 0.78, c.y)],
                Stroke::new(1.1, pal.ink_muted),
            );
            let top_tri = vec![
                Pos2::new(c.x - s * 0.48, c.y - s * 0.18),
                Pos2::new(c.x + s * 0.48, c.y - s * 0.18),
                Pos2::new(c.x - s * 0.48, c.y - s * 0.74),
            ];
            painter.add(egui::Shape::convex_polygon(top_tri, col, Stroke::NONE));
            let mut bot_tri = vec![
                Pos2::new(c.x - s * 0.48, c.y + s * 0.18),
                Pos2::new(c.x + s * 0.48, c.y + s * 0.18),
                Pos2::new(c.x - s * 0.48, c.y + s * 0.74),
            ];
            bot_tri.push(bot_tri[0]);
            painter.add(egui::Shape::line(bot_tri, Stroke::new(1.3, accent_gold)));
        }
        StdIcon::CornerLock => {
            let r = Rect::from_center_size(c, Vec2::splat(s * 1.4));
            painter.rect_stroke(r, 3.2, st, egui::StrokeKind::Middle);
            painter.circle_filled(c, 1.5, accent_gold);
        }
        StdIcon::CornerSplit => {
            let d = s * 0.55;
            for (dx, dy) in [(-d, -d), (d, -d), (-d, d), (d, d)] {
                painter.rect_filled(
                    Rect::from_center_size(Pos2::new(c.x + dx, c.y + dy), Vec2::splat(2.8)),
                    0.8,
                    col,
                );
            }
        }
        StdIcon::Group => {
            let r1 = Rect::from_min_size(Pos2::new(c.x - s * 0.58, c.y - s * 0.58), Vec2::splat(s * 0.72));
            let r2 = Rect::from_min_size(Pos2::new(c.x - s * 0.12, c.y - s * 0.12), Vec2::splat(s * 0.72));
            painter.rect_stroke(r1, 0.5, st, egui::StrokeKind::Middle);
            painter.rect_stroke(r2, 0.5, st, egui::StrokeKind::Middle);
            let outer = Rect::from_center_size(c, Vec2::splat(s * 1.56));
            for p in [
                outer.left_top(),
                outer.right_top(),
                outer.left_bottom(),
                outer.right_bottom(),
            ] {
                painter.rect_filled(Rect::from_center_size(p, Vec2::splat(2.8)), 0.0, accent_gold);
            }
        }
        StdIcon::Ungroup => {
            let r1 = Rect::from_min_size(Pos2::new(c.x - s * 0.72, c.y - s * 0.72), Vec2::splat(s * 0.68));
            let r2 = Rect::from_min_size(Pos2::new(c.x + s * 0.06, c.y + s * 0.06), Vec2::splat(s * 0.68));
            painter.rect_stroke(r1, 0.5, st, egui::StrokeKind::Middle);
            painter.rect_stroke(r2, 0.5, Stroke::new(1.3, accent_gold), egui::StrokeKind::Middle);
        }
        StdIcon::Combine => {
            painter.circle_stroke(Pos2::new(c.x - s * 0.25, c.y), s * 0.48, st);
            painter.circle_stroke(Pos2::new(c.x + s * 0.25, c.y), s * 0.48, Stroke::new(1.3, accent_gold));
        }
        StdIcon::BreakApart => {
            let r1 = Rect::from_min_size(Pos2::new(c.x - s * 0.7, c.y - s * 0.55), Vec2::splat(s * 0.62));
            let r2 = Rect::from_min_size(Pos2::new(c.x + s * 0.12, c.y - s * 0.08), Vec2::splat(s * 0.62));
            painter.rect_stroke(r1, 0.5, st, egui::StrokeKind::Middle);
            painter.rect_stroke(r2, 0.5, Stroke::new(1.3, pal.state_preview), egui::StrokeKind::Middle);
            painter.line_segment(
                [Pos2::new(c.x - s * 0.08, c.y + s * 0.35), Pos2::new(c.x + s * 0.15, c.y - s * 0.55)],
                Stroke::new(1.1, accent_gold),
            );
        }
        StdIcon::ToCurves => {
            let a = Pos2::new(c.x - s * 0.65, c.y + s * 0.52);
            let m = Pos2::new(c.x, c.y - s * 0.55);
            let b = Pos2::new(c.x + s * 0.65, c.y + s * 0.32);
            painter.add(egui::Shape::line(vec![a, m, b], st));
            painter.line_segment(
                [Pos2::new(m.x - s * 0.48, m.y), Pos2::new(m.x + s * 0.48, m.y)],
                Stroke::new(1.1, pal.state_preview),
            );
            painter.rect_filled(Rect::from_center_size(a, Vec2::splat(3.0)), 0.0, col);
            painter.rect_filled(Rect::from_center_size(b, Vec2::splat(3.0)), 0.0, col);
            painter.circle_filled(m, 2.0, accent_gold);
        }
        StdIcon::CenterOnBed => {
            let outer = Rect::from_center_size(c, Vec2::new(s * 1.55, s * 1.2));
            painter.rect_stroke(outer, 0.5, st, egui::StrokeKind::Middle);
            let inner = Rect::from_center_size(c, Vec2::splat(s * 0.55));
            painter.rect_filled(inner, 0.5, accent_gold);
            painter.line_segment(
                [Pos2::new(c.x - s * 0.7, c.y), Pos2::new(c.x + s * 0.7, c.y)],
                Stroke::new(0.9, col.gamma_multiply(0.6)),
            );
            painter.line_segment(
                [Pos2::new(c.x, c.y - s * 0.55), Pos2::new(c.x, c.y + s * 0.55)],
                Stroke::new(0.9, col.gamma_multiply(0.6)),
            );
        }
        StdIcon::Constraint => {
            painter.circle_stroke(c, s * 0.62, st);
            painter.circle_stroke(c, s * 0.26, Stroke::new(1.3, pal.state_preview));
        }
        StdIcon::BoolWeld => {
            let pts = vec![
                Pos2::new(c.x - s * 0.7, c.y - s * 0.55),
                Pos2::new(c.x + s * 0.15, c.y - s * 0.55),
                Pos2::new(c.x + s * 0.15, c.y - s * 0.15),
                Pos2::new(c.x + s * 0.7, c.y - s * 0.15),
                Pos2::new(c.x + s * 0.7, c.y + s * 0.55),
                Pos2::new(c.x - s * 0.15, c.y + s * 0.55),
                Pos2::new(c.x - s * 0.15, c.y + s * 0.15),
                Pos2::new(c.x - s * 0.7, c.y + s * 0.15),
                Pos2::new(c.x - s * 0.7, c.y - s * 0.55),
            ];
            painter.add(egui::Shape::line(pts, Stroke::new(1.4, accent_gold)));
        }
        StdIcon::BoolTrim => {
            let r1 = Rect::from_min_size(Pos2::new(c.x - s * 0.68, c.y - s * 0.58), Vec2::splat(s * 0.85));
            let r2 = Rect::from_min_size(Pos2::new(c.x - s * 0.18, c.y - s * 0.12), Vec2::splat(s * 0.85));
            painter.rect_stroke(r1, 0.5, st, egui::StrokeKind::Middle);
            painter.rect_filled(r2, 0.5, pal.state_preview.gamma_multiply(0.35));
            painter.rect_stroke(r2, 0.5, Stroke::new(1.2, pal.state_preview), egui::StrokeKind::Middle);
        }
        StdIcon::KerfExpand => {
            let inner = Rect::from_center_size(c, Vec2::splat(s * 0.7));
            let outer = Rect::from_center_size(c, Vec2::splat(s * 1.48));
            painter.rect_stroke(inner, 0.5, st, egui::StrokeKind::Middle);
            painter.rect_stroke(
                outer,
                0.5,
                Stroke::new(1.3, accent_gold),
                egui::StrokeKind::Middle,
            );
        }
        StdIcon::KerfContract => {
            let outer = Rect::from_center_size(c, Vec2::splat(s * 1.48));
            let inner = Rect::from_center_size(c, Vec2::splat(s * 0.7));
            painter.rect_stroke(outer, 0.5, st, egui::StrokeKind::Middle);
            painter.rect_stroke(
                inner,
                0.5,
                Stroke::new(1.3, pal.state_preview),
                egui::StrokeKind::Middle,
            );
        }
        StdIcon::ConstructionToggle => {
            let r = Rect::from_center_size(c, Vec2::splat(s * 1.35));
            let pts = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
            painter.add(egui::Shape::dashed_line(
                &pts,
                Stroke::new(1.3, pal.state_preview),
                2.5,
                2.0,
            ));
            painter.line_segment([r.left_top(), r.right_bottom()], Stroke::new(1.0, pal.state_preview));
        }
        StdIcon::VarsFx => {
            painter.text(
                c,
                egui::Align2::CENTER_CENTER,
                "fx",
                egui::FontId::monospace(11.5),
                col,
            );
        }
        StdIcon::HomeIcon => {
            let roof = vec![
                Pos2::new(c.x - s * 0.75, c.y),
                Pos2::new(c.x, c.y - s * 0.65),
                Pos2::new(c.x + s * 0.75, c.y),
            ];
            painter.add(egui::Shape::line(roof, st));
            let base = Rect::from_min_max(
                Pos2::new(c.x - s * 0.52, c.y - s * 0.05),
                Pos2::new(c.x + s * 0.52, c.y + s * 0.62),
            );
            painter.rect_stroke(base, 0.5, st, egui::StrokeKind::Middle);
        }
        StdIcon::DownloadArrow => {
            painter.line_segment(
                [Pos2::new(c.x, c.y - s * 0.65), Pos2::new(c.x, c.y + s * 0.42)],
                st,
            );
            painter.line_segment(
                [Pos2::new(c.x - s * 0.35, c.y + s * 0.05), Pos2::new(c.x, c.y + s * 0.45)],
                st,
            );
            painter.line_segment(
                [Pos2::new(c.x + s * 0.35, c.y + s * 0.05), Pos2::new(c.x, c.y + s * 0.45)],
                st,
            );
            painter.line_segment(
                [Pos2::new(c.x - s * 0.55, c.y + s * 0.7), Pos2::new(c.x + s * 0.55, c.y + s * 0.7)],
                st,
            );
        }
        StdIcon::PlayArrow => {
            let tri = vec![
                Pos2::new(c.x - s * 0.4, c.y - s * 0.55),
                Pos2::new(c.x + s * 0.6, c.y),
                Pos2::new(c.x - s * 0.4, c.y + s * 0.55),
            ];
            painter.add(egui::Shape::convex_polygon(tri, col, Stroke::NONE));
        }
        StdIcon::PauseBars => {
            painter.rect_filled(
                Rect::from_center_size(Pos2::new(c.x - s * 0.28, c.y), Vec2::new(s * 0.28, s * 1.1)),
                0.5,
                col,
            );
            painter.rect_filled(
                Rect::from_center_size(Pos2::new(c.x + s * 0.28, c.y), Vec2::new(s * 0.28, s * 1.1)),
                0.5,
                col,
            );
        }
        StdIcon::NodeAdd => {
            let p0 = Pos2::new(c.x - s * 0.72, c.y + s * 0.35);
            let pm = Pos2::new(c.x - s * 0.1, c.y - s * 0.2);
            let p1 = Pos2::new(c.x + s * 0.55, c.y - s * 0.45);
            painter.add(egui::Shape::line(vec![p0, pm, p1], st));
            painter.rect_filled(Rect::from_center_size(pm, Vec2::splat(3.6)), 0.5, accent_gold);
            let pc = Pos2::new(c.x + s * 0.45, c.y + s * 0.42);
            painter.line_segment(
                [Pos2::new(pc.x - s * 0.28, pc.y), Pos2::new(pc.x + s * 0.28, pc.y)],
                Stroke::new(1.4, pal.state_ready),
            );
            painter.line_segment(
                [Pos2::new(pc.x, pc.y - s * 0.28), Pos2::new(pc.x, pc.y + s * 0.28)],
                Stroke::new(1.4, pal.state_ready),
            );
        }
        StdIcon::NodeDel => {
            let p0 = Pos2::new(c.x - s * 0.72, c.y + s * 0.35);
            let pm = Pos2::new(c.x - s * 0.1, c.y - s * 0.2);
            let p1 = Pos2::new(c.x + s * 0.55, c.y - s * 0.45);
            painter.add(egui::Shape::line(vec![p0, pm, p1], st));
            painter.rect_filled(Rect::from_center_size(pm, Vec2::splat(3.6)), 0.5, pal.ink_muted);
            let pc = Pos2::new(c.x + s * 0.45, c.y + s * 0.42);
            painter.line_segment(
                [Pos2::new(pc.x - s * 0.3, pc.y), Pos2::new(pc.x + s * 0.3, pc.y)],
                Stroke::new(1.5, accent_gold),
            );
        }
        StdIcon::NodeCusp => {
            let a = Pos2::new(c.x - s * 0.65, c.y + s * 0.55);
            let apex = Pos2::new(c.x, c.y - s * 0.42);
            let b = Pos2::new(c.x + s * 0.65, c.y + s * 0.55);
            painter.add(egui::Shape::line(vec![a, apex, b], st));
            painter.rect_filled(Rect::from_center_size(apex, Vec2::splat(4.0)), 0.0, accent_gold);
        }
        StdIcon::NodeSmooth => {
            let apex = Pos2::new(c.x, c.y - s * 0.05);
            let mut arc = Vec::with_capacity(9);
            for i in 0..=8 {
                let t = i as f32 / 8.0;
                let x = c.x - s * 0.68 + t * s * 1.36;
                let y = c.y - s * 0.05 + (t - 0.5).powi(2) * s * 2.1;
                arc.push(Pos2::new(x, y));
            }
            painter.add(egui::Shape::line(arc, st));
            painter.line_segment(
                [Pos2::new(apex.x - s * 0.55, apex.y - s * 0.38), Pos2::new(apex.x + s * 0.35, apex.y - s * 0.38)],
                Stroke::new(1.1, pal.state_preview),
            );
            painter.circle_filled(Pos2::new(apex.x, apex.y - s * 0.08), 2.4, accent_gold);
        }
        StdIcon::NodeSymmetrical => {
            let apex = Pos2::new(c.x, c.y - s * 0.08);
            let mut arc = Vec::with_capacity(9);
            for i in 0..=8 {
                let t = i as f32 / 8.0;
                let x = c.x - s * 0.68 + t * s * 1.36;
                let y = c.y - s * 0.08 + (t - 0.5).powi(2) * s * 2.2;
                arc.push(Pos2::new(x, y));
            }
            painter.add(egui::Shape::line(arc, st));
            painter.line_segment(
                [Pos2::new(apex.x - s * 0.55, apex.y - s * 0.36), Pos2::new(apex.x + s * 0.55, apex.y - s * 0.36)],
                Stroke::new(1.1, pal.state_ready),
            );
            painter.circle_filled(Pos2::new(apex.x - s * 0.55, apex.y - s * 0.36), 1.8, pal.state_ready);
            painter.circle_filled(Pos2::new(apex.x + s * 0.55, apex.y - s * 0.36), 1.8, pal.state_ready);
            painter.circle_filled(Pos2::new(apex.x, apex.y - s * 0.08), 2.4, accent_gold);
        }
        StdIcon::SegLine => {
            let a = Pos2::new(c.x - s * 0.62, c.y + s * 0.55);
            let b = Pos2::new(c.x + s * 0.62, c.y - s * 0.55);
            painter.line_segment([a, b], st);
            painter.rect_filled(Rect::from_center_size(a, Vec2::splat(3.4)), 0.0, col);
            painter.rect_filled(Rect::from_center_size(b, Vec2::splat(3.4)), 0.0, col);
        }
        StdIcon::SegCurve => {
            let a = Pos2::new(c.x - s * 0.62, c.y + s * 0.55);
            let b = Pos2::new(c.x + s * 0.62, c.y - s * 0.55);
            let mut pts = Vec::with_capacity(11);
            for i in 0..=10 {
                let t = i as f32 / 10.0;
                let u = 1.0 - t;
                let c1 = Pos2::new(c.x - s * 0.55, c.y - s * 0.45);
                let c2 = Pos2::new(c.x + s * 0.55, c.y + s * 0.45);
                let x = u.powi(3) * a.x + 3.0 * u * u * t * c1.x + 3.0 * u * t * t * c2.x + t.powi(3) * b.x;
                let y = u.powi(3) * a.y + 3.0 * u * u * t * c1.y + 3.0 * u * t * t * c2.y + t.powi(3) * b.y;
                pts.push(Pos2::new(x, y));
            }
            painter.add(egui::Shape::line(pts, Stroke::new(1.3, pal.state_preview)));
            painter.rect_filled(Rect::from_center_size(a, Vec2::splat(3.2)), 0.0, col);
            painter.rect_filled(Rect::from_center_size(b, Vec2::splat(3.2)), 0.0, col);
        }
        StdIcon::PathClose => {
            let a = Pos2::new(c.x - s * 0.55, c.y + s * 0.45);
            let t = Pos2::new(c.x, c.y - s * 0.62);
            let b = Pos2::new(c.x + s * 0.55, c.y + s * 0.45);
            painter.add(egui::Shape::line(vec![a, t, b], st));
            painter.line_segment([a, b], Stroke::new(1.5, pal.state_ready));
            painter.rect_filled(Rect::from_center_size(a, Vec2::splat(3.2)), 0.0, accent_gold);
            painter.rect_filled(Rect::from_center_size(b, Vec2::splat(3.2)), 0.0, accent_gold);
        }
        StdIcon::PathBreak => {
            let l1 = Pos2::new(c.x - s * 0.7, c.y + s * 0.3);
            let l2 = Pos2::new(c.x - s * 0.16, c.y - s * 0.25);
            let r1 = Pos2::new(c.x + s * 0.16, c.y + s * 0.25);
            let r2 = Pos2::new(c.x + s * 0.7, c.y - s * 0.3);
            painter.line_segment([l1, l2], st);
            painter.line_segment([r1, r2], st);
            painter.rect_filled(Rect::from_center_size(l2, Vec2::splat(3.4)), 0.0, accent_gold);
            painter.rect_filled(Rect::from_center_size(r1, Vec2::splat(3.4)), 0.0, pal.state_preview);
        }
        StdIcon::PathReverse => {
            painter.line_segment(
                [Pos2::new(c.x - s * 0.62, c.y - s * 0.25), Pos2::new(c.x + s * 0.55, c.y - s * 0.25)],
                Stroke::new(1.3, pal.state_preview),
            );
            painter.line_segment(
                [Pos2::new(c.x + s * 0.25, c.y - s * 0.52), Pos2::new(c.x + s * 0.58, c.y - s * 0.25)],
                Stroke::new(1.3, pal.state_preview),
            );
            painter.line_segment(
                [Pos2::new(c.x - s * 0.55, c.y + s * 0.28), Pos2::new(c.x + s * 0.62, c.y + s * 0.28)],
                Stroke::new(1.3, accent_gold),
            );
            painter.line_segment(
                [Pos2::new(c.x - s * 0.25, c.y + s * 0.55), Pos2::new(c.x - s * 0.58, c.y + s * 0.28)],
                Stroke::new(1.3, accent_gold),
            );
        }
        StdIcon::PathStartNode => {
            let p0 = Pos2::new(c.x - s * 0.55, c.y + s * 0.45);
            let p1 = Pos2::new(c.x + s * 0.65, c.y - s * 0.35);
            painter.line_segment([p0, p1], st);
            let diamond = vec![
                Pos2::new(p0.x, p0.y - 3.6),
                Pos2::new(p0.x + 3.6, p0.y),
                Pos2::new(p0.x, p0.y + 3.6),
                Pos2::new(p0.x - 3.6, p0.y),
            ];
            painter.add(egui::Shape::convex_polygon(diamond, pal.state_ready, Stroke::NONE));
            painter.circle_stroke(p0, 5.2, Stroke::new(1.1, pal.state_ready));
        }
        StdIcon::AlignNodesH => {
            painter.line_segment(
                [Pos2::new(c.x - s * 0.78, c.y), Pos2::new(c.x + s * 0.78, c.y)],
                Stroke::new(1.1, pal.state_preview),
            );
            for dx in [-0.45, 0.45] {
                let p = Pos2::new(c.x + s * dx, c.y);
                painter.rect_filled(Rect::from_center_size(p, Vec2::splat(4.0)), 0.0, accent_gold);
            }
        }
        StdIcon::AlignNodesV => {
            painter.line_segment(
                [Pos2::new(c.x, c.y - s * 0.78), Pos2::new(c.x, c.y + s * 0.78)],
                Stroke::new(1.1, pal.state_preview),
            );
            for dy in [-0.45, 0.45] {
                let p = Pos2::new(c.x, c.y + s * dy);
                painter.rect_filled(Rect::from_center_size(p, Vec2::splat(4.0)), 0.0, accent_gold);
            }
        }
        StdIcon::DistributeH => {
            for (dx, cfill) in [(-0.56, col), (0.0, accent_gold), (0.56, col)] {
                painter.line_segment(
                    [Pos2::new(c.x + s * dx, c.y - s * 0.65), Pos2::new(c.x + s * dx, c.y + s * 0.65)],
                    Stroke::new(1.0, pal.state_preview.gamma_multiply(0.75)),
                );
                painter.rect_filled(
                    Rect::from_center_size(Pos2::new(c.x + s * dx, c.y), Vec2::splat(3.5)),
                    0.0,
                    cfill,
                );
            }
        }
        StdIcon::DistributeV => {
            for (dy, cfill) in [(-0.56, col), (0.0, accent_gold), (0.56, col)] {
                painter.line_segment(
                    [Pos2::new(c.x - s * 0.65, c.y + s * dy), Pos2::new(c.x + s * 0.65, c.y + s * dy)],
                    Stroke::new(1.0, pal.state_preview.gamma_multiply(0.75)),
                );
                painter.rect_filled(
                    Rect::from_center_size(Pos2::new(c.x, c.y + s * dy), Vec2::splat(3.5)),
                    0.0,
                    cfill,
                );
            }
        }
        StdIcon::AutoReduce => {
            let pts = vec![
                Pos2::new(c.x - s * 0.7, c.y + s * 0.45),
                Pos2::new(c.x, c.y - s * 0.45),
                Pos2::new(c.x + s * 0.7, c.y + s * 0.1),
            ];
            painter.add(egui::Shape::line(pts, st));
            painter.rect_filled(Rect::from_center_size(Pos2::new(c.x - s * 0.7, c.y + s * 0.45), Vec2::splat(3.2)), 0.0, accent_gold);
            painter.rect_filled(Rect::from_center_size(Pos2::new(c.x + s * 0.7, c.y + s * 0.1), Vec2::splat(3.2)), 0.0, accent_gold);
            painter.circle_stroke(Pos2::new(c.x, c.y - s * 0.45), 2.4, Stroke::new(1.1, pal.state_preview));
        }
        StdIcon::ElasticMode => {
            let mut pts = Vec::with_capacity(11);
            for i in 0..=10 {
                let t = i as f32 / 10.0;
                let x = c.x - s * 0.7 + t * s * 1.4;
                let y = c.y + s * 0.35 - (t * std::f32::consts::PI).sin() * s * 0.78;
                pts.push(Pos2::new(x, y));
            }
            painter.add(egui::Shape::line(pts, Stroke::new(1.4, pal.state_preview)));
            painter.rect_filled(Rect::from_center_size(Pos2::new(c.x, c.y - s * 0.43), Vec2::splat(3.8)), 0.0, accent_gold);
        }
        StdIcon::CornerFillet => {
            let p_l = Pos2::new(c.x - s * 0.65, c.y + s * 0.62);
            let p_a = Pos2::new(c.x - s * 0.65, c.y + s * 0.05);
            let p_b = Pos2::new(c.x + s * 0.05, c.y - s * 0.62);
            let p_r = Pos2::new(c.x + s * 0.65, c.y - s * 0.62);
            let mut pts = vec![p_l, p_a];
            for i in 1..5 {
                let ang = std::f32::consts::PI + (i as f32 / 5.0) * std::f32::consts::FRAC_PI_2;
                let cx = c.x + s * 0.05;
                let cy = c.y + s * 0.05;
                pts.push(Pos2::new(cx + s * 0.68 * ang.cos(), cy + s * 0.68 * ang.sin()));
            }
            pts.push(p_b);
            pts.push(p_r);
            painter.add(egui::Shape::line(pts, st));
        }
        StdIcon::CornerChamfer => {
            let pts = vec![
                Pos2::new(c.x - s * 0.65, c.y + s * 0.62),
                Pos2::new(c.x - s * 0.65, c.y - s * 0.05),
                Pos2::new(c.x - s * 0.05, c.y - s * 0.62),
                Pos2::new(c.x + s * 0.65, c.y - s * 0.62),
            ];
            painter.add(egui::Shape::line(pts, st));
        }
        StdIcon::CornerScallop => {
            let p_l = Pos2::new(c.x - s * 0.65, c.y + s * 0.62);
            let p_a = Pos2::new(c.x - s * 0.65, c.y + s * 0.05);
            let p_b = Pos2::new(c.x + s * 0.05, c.y - s * 0.62);
            let p_r = Pos2::new(c.x + s * 0.65, c.y - s * 0.62);
            let mut pts = vec![p_l, p_a];
            let corner_x = c.x - s * 0.65;
            let corner_y = c.y - s * 0.62;
            for i in 1..5 {
                let ang = std::f32::consts::FRAC_PI_2 * (1.0 - i as f32 / 5.0);
                pts.push(Pos2::new(
                    corner_x + s * 0.68 * ang.cos(),
                    corner_y + s * 0.68 * ang.sin(),
                ));
            }
            pts.push(p_b);
            pts.push(p_r);
            painter.add(egui::Shape::line(pts, st));
        }
        StdIcon::DockExpand => {
            painter.line_segment(
                [Pos2::new(c.x - s * 0.55, c.y - s * 0.62), Pos2::new(c.x - s * 0.55, c.y + s * 0.62)],
                st,
            );
            painter.line_segment(
                [Pos2::new(c.x + s * 0.35, c.y - s * 0.5), Pos2::new(c.x - s * 0.15, c.y)],
                Stroke::new(1.5, accent_gold),
            );
            painter.line_segment(
                [Pos2::new(c.x + s * 0.35, c.y + s * 0.5), Pos2::new(c.x - s * 0.15, c.y)],
                Stroke::new(1.5, accent_gold),
            );
        }
        StdIcon::DockCollapse => {
            painter.line_segment(
                [Pos2::new(c.x + s * 0.55, c.y - s * 0.62), Pos2::new(c.x + s * 0.55, c.y + s * 0.62)],
                st,
            );
            painter.line_segment(
                [Pos2::new(c.x - s * 0.35, c.y - s * 0.5), Pos2::new(c.x + s * 0.15, c.y)],
                st,
            );
            painter.line_segment(
                [Pos2::new(c.x - s * 0.35, c.y + s * 0.5), Pos2::new(c.x + s * 0.15, c.y)],
                st,
            );
        }
        StdIcon::TabLaser => {
            painter.circle_stroke(c, s * 0.48, st);
            painter.circle_filled(c, 1.8, accent_gold);
            painter.line_segment([Pos2::new(c.x - s * 0.72, c.y), Pos2::new(c.x - s * 0.28, c.y)], st);
            painter.line_segment([Pos2::new(c.x + s * 0.28, c.y), Pos2::new(c.x + s * 0.72, c.y)], st);
            painter.line_segment([Pos2::new(c.x, c.y - s * 0.72), Pos2::new(c.x, c.y - s * 0.28)], st);
            painter.line_segment([Pos2::new(c.x, c.y + s * 0.28), Pos2::new(c.x, c.y + s * 0.72)], st);
        }
        StdIcon::TabObjects => {
            let top = vec![
                Pos2::new(c.x, c.y - s * 0.65),
                Pos2::new(c.x + s * 0.68, c.y - s * 0.25),
                Pos2::new(c.x, c.y + s * 0.15),
                Pos2::new(c.x - s * 0.68, c.y - s * 0.25),
                Pos2::new(c.x, c.y - s * 0.65),
            ];
            painter.add(egui::Shape::line(top, Stroke::new(1.3, accent_gold)));
            let bot = vec![
                Pos2::new(c.x - s * 0.68, c.y + s * 0.2),
                Pos2::new(c.x, c.y + s * 0.6),
                Pos2::new(c.x + s * 0.68, c.y + s * 0.2),
            ];
            painter.add(egui::Shape::line(bot, st));
        }
        StdIcon::TabAlign => {
            painter.line_segment(
                [Pos2::new(c.x - s * 0.62, c.y - s * 0.65), Pos2::new(c.x - s * 0.62, c.y + s * 0.65)],
                Stroke::new(1.3, pal.state_preview),
            );
            painter.rect_stroke(
                Rect::from_min_max(Pos2::new(c.x - s * 0.35, c.y - s * 0.48), Pos2::new(c.x + s * 0.65, c.y - s * 0.08)),
                1.0,
                st,
                egui::StrokeKind::Middle,
            );
            painter.rect_filled(
                Rect::from_min_max(Pos2::new(c.x - s * 0.35, c.y + s * 0.14), Pos2::new(c.x + s * 0.35, c.y + s * 0.54)),
                1.0,
                accent_gold,
            );
        }
        StdIcon::PinFilled | StdIcon::PinOutline => {
            let head = vec![
                Pos2::new(c.x - s * 0.42, c.y - s * 0.55),
                Pos2::new(c.x + s * 0.42, c.y - s * 0.55),
                Pos2::new(c.x + s * 0.28, c.y - s * 0.05),
                Pos2::new(c.x + s * 0.52, c.y + s * 0.2),
                Pos2::new(c.x - s * 0.52, c.y + s * 0.2),
                Pos2::new(c.x - s * 0.28, c.y - s * 0.05),
                Pos2::new(c.x - s * 0.42, c.y - s * 0.55),
            ];
            if matches!(icon, StdIcon::PinFilled) {
                painter.add(egui::Shape::convex_polygon(head, accent_gold, Stroke::NONE));
            } else {
                painter.add(egui::Shape::line(head, st));
            }
            painter.line_segment(
                [Pos2::new(c.x, c.y + s * 0.2), Pos2::new(c.x, c.y + s * 0.7)],
                st,
            );
        }
    }
}

pub fn draw_tool_icon(
    painter: &egui::Painter,
    rect: Rect,
    tool: ToolKind,
    col: Color32,
    has_flyout: bool,
    pal: &BeePalette,
) {
    let c = rect.center();
    let s = rect.width().min(rect.height()) * 0.34;
    let st = Stroke::new(1.4, col);
    let accent_gold = if pal.dark { pal.gold_primary } else { pal.gold_pressed };

    match tool {
        ToolKind::Select => {
            let pts = vec![
                Pos2::new(c.x - s * 0.45, c.y - s * 0.8),
                Pos2::new(c.x - s * 0.45, c.y + s * 0.65),
                Pos2::new(c.x - s * 0.05, c.y + s * 0.25),
                Pos2::new(c.x + s * 0.4, c.y + s * 0.8),
                Pos2::new(c.x + s * 0.6, c.y + s * 0.65),
                Pos2::new(c.x + s * 0.15, c.y + s * 0.1),
                Pos2::new(c.x + s * 0.65, c.y + s * 0.1),
                Pos2::new(c.x - s * 0.45, c.y - s * 0.8),
            ];
            painter.add(egui::Shape::line(pts, st));
        }
        ToolKind::NodeEdit => {
            let pts = vec![
                Pos2::new(c.x - s * 0.65, c.y + s * 0.55),
                Pos2::new(c.x - s * 0.2, c.y - s * 0.25),
                Pos2::new(c.x + s * 0.6, c.y - s * 0.55),
            ];
            painter.add(egui::Shape::line(pts, st));
            painter.rect_filled(
                Rect::from_center_size(Pos2::new(c.x - s * 0.65, c.y + s * 0.55), Vec2::splat(3.5)),
                0.0,
                col,
            );
            // Gold triangular node-pointer
            let tri = vec![
                Pos2::new(c.x + s * 0.1, c.y - s * 0.1),
                Pos2::new(c.x + s * 0.72, c.y + s * 0.32),
                Pos2::new(c.x + s * 0.2, c.y + s * 0.65),
                Pos2::new(c.x + s * 0.1, c.y - s * 0.1),
            ];
            painter.add(egui::Shape::line(tri, Stroke::new(1.3, accent_gold)));
        }
        ToolKind::Zoom => {
            let cc = Pos2::new(c.x - s * 0.15, c.y - s * 0.15);
            painter.circle_stroke(cc, s * 0.52, st);
            painter.line_segment(
                [
                    Pos2::new(cc.x + s * 0.36, cc.y + s * 0.36),
                    Pos2::new(c.x + s * 0.78, c.y + s * 0.78),
                ],
                Stroke::new(1.6, col),
            );
        }
        ToolKind::Pan => {
            // Silhouette hand matching Desktop ICONS.pan
            let palm = Rect::from_center_size(
                Pos2::new(c.x, c.y + s * 0.22),
                Vec2::new(s * 0.95, s * 0.9),
            );
            painter.rect_stroke(palm, 2.5, st, egui::StrokeKind::Middle);
            for (fx, fh) in [(-0.36, -0.58), (-0.12, -0.78), (0.12, -0.72), (0.36, -0.52)] {
                painter.line_segment(
                    [
                        Pos2::new(c.x + s * fx, c.y - s * 0.1),
                        Pos2::new(c.x + s * fx, c.y + s * fh),
                    ],
                    st,
                );
            }
            painter.line_segment(
                [
                    Pos2::new(c.x - s * 0.45, c.y + s * 0.35),
                    Pos2::new(c.x - s * 0.72, c.y - s * 0.05),
                ],
                st,
            );
        }
        ToolKind::Bezier => {
            let pts = vec![
                Pos2::new(c.x - s * 0.7, c.y + s * 0.55),
                Pos2::new(c.x - s * 0.2, c.y - s * 0.25),
                Pos2::new(c.x + s * 0.65, c.y - s * 0.45),
            ];
            painter.add(egui::Shape::line(pts, st));
            painter.line_segment(
                [
                    Pos2::new(c.x - s * 0.35, c.y - s * 0.25),
                    Pos2::new(c.x + s * 0.35, c.y - s * 0.7),
                ],
                Stroke::new(1.2, pal.state_preview),
            );
            painter.circle_filled(Pos2::new(c.x + s * 0.35, c.y - s * 0.7), 1.9, accent_gold);
        }
        ToolKind::Freehand => {
            let pts = vec![
                Pos2::new(c.x - s * 0.75, c.y + s * 0.45),
                Pos2::new(c.x - s * 0.35, c.y - s * 0.15),
                Pos2::new(c.x + s * 0.0, c.y + s * 0.35),
                Pos2::new(c.x + s * 0.35, c.y - s * 0.45),
                Pos2::new(c.x + s * 0.75, c.y + s * 0.1),
            ];
            painter.add(egui::Shape::line(pts, st));
        }
        ToolKind::Line => {
            let a = Pos2::new(c.x - s * 0.65, c.y + s * 0.65);
            let b = Pos2::new(c.x + s * 0.65, c.y - s * 0.65);
            painter.line_segment([a, b], st);
            painter.rect_filled(Rect::from_center_size(a, Vec2::splat(3.2)), 0.0, col);
            painter.rect_filled(Rect::from_center_size(b, Vec2::splat(3.2)), 0.0, col);
        }
        ToolKind::Rect | ToolKind::Rect3Pt => {
            let r = Rect::from_center_size(c, Vec2::new(s * 1.45, s * 1.15));
            painter.rect_stroke(r, 1.0, st, egui::StrokeKind::Middle);
            if tool == ToolKind::Rect3Pt {
                painter.circle_filled(r.left_bottom(), 1.8, accent_gold);
                painter.circle_filled(r.right_top(), 1.8, pal.state_preview);
            }
        }
        ToolKind::Ellipse | ToolKind::Ellipse3Pt => {
            painter.circle_stroke(c, s * 0.7, st);
            if tool == ToolKind::Ellipse3Pt {
                painter.circle_filled(Pos2::new(c.x - s * 0.6, c.y + s * 0.3), 1.8, accent_gold);
                painter.circle_filled(Pos2::new(c.x + s * 0.6, c.y - s * 0.3), 1.8, accent_gold);
            }
        }
        ToolKind::Polygon
        | ToolKind::CommonShape
        | ToolKind::GraphPaper
        | ToolKind::Impact => {
            draw_bee_hex(painter, c, s * 0.72, col, 1.4);
        }
        ToolKind::Star => {
            let mut pts = Vec::with_capacity(11);
            for i in 0..10 {
                let r = if i % 2 == 0 { s * 0.8 } else { s * 0.36 };
                let a = (i as f32) * TAU / 10.0 - std::f32::consts::FRAC_PI_2;
                pts.push(Pos2::new(c.x + r * a.cos(), c.y + r * a.sin()));
            }
            pts.push(pts[0]);
            painter.add(egui::Shape::line(pts, st));
        }
        ToolKind::Spiral => {
            let mut pts = Vec::new();
            for step in 0..28 {
                let t = step as f32 / 27.0;
                let ang = t * TAU * 2.2;
                let r = t * s * 0.78;
                pts.push(Pos2::new(c.x + r * ang.cos(), c.y + r * ang.sin()));
            }
            painter.add(egui::Shape::line(pts, st));
        }
        ToolKind::Text => {
            painter.text(
                c,
                egui::Align2::CENTER_CENTER,
                "A",
                egui::FontId::proportional(15.0),
                col,
            );
        }
        ToolKind::TableGrid => {
            let r = Rect::from_center_size(c, Vec2::new(s * 1.45, s * 1.2));
            painter.rect_stroke(r, 0.5, st, egui::StrokeKind::Middle);
            painter.line_segment(
                [Pos2::new(r.min.x, c.y - s * 0.15), Pos2::new(r.max.x, c.y - s * 0.15)],
                Stroke::new(1.1, accent_gold),
            );
            painter.line_segment(
                [Pos2::new(c.x, r.min.y), Pos2::new(c.x, r.max.y)],
                st,
            );
        }
        ToolKind::SmartDim => {
            let y = c.y;
            painter.line_segment(
                [Pos2::new(c.x - s * 0.7, y - s * 0.5), Pos2::new(c.x - s * 0.7, y + s * 0.5)],
                st,
            );
            painter.line_segment(
                [Pos2::new(c.x + s * 0.7, y - s * 0.5), Pos2::new(c.x + s * 0.7, y + s * 0.5)],
                st,
            );
            painter.line_segment(
                [Pos2::new(c.x - s * 0.65, y), Pos2::new(c.x + s * 0.65, y)],
                Stroke::new(1.5, accent_gold),
            );
        }
        ToolKind::Measure => {
            // Diagonal ruler + teal tick marks matching Desktop ICONS.measure
            let p1 = Pos2::new(c.x - s * 0.72, c.y + s * 0.52);
            let p2 = Pos2::new(c.x + s * 0.52, c.y - s * 0.72);
            let p3 = Pos2::new(c.x + s * 0.76, c.y - s * 0.48);
            let p4 = Pos2::new(c.x - s * 0.48, c.y + s * 0.76);
            painter.add(egui::Shape::line(vec![p1, p2, p3, p4, p1], st));
            for frac in [0.28, 0.52, 0.76] {
                let q = Pos2::new(p1.x + (p2.x - p1.x) * frac, p1.y + (p2.y - p1.y) * frac);
                painter.line_segment(
                    [q, Pos2::new(q.x + s * 0.2, q.y + s * 0.2)],
                    Stroke::new(1.3, pal.state_ready),
                );
            }
        }
        ToolKind::Simulate => {
            painter.circle_stroke(c, s * 0.62, st);
            painter.line_segment(
                [Pos2::new(c.x, c.y - s * 0.85), Pos2::new(c.x, c.y + s * 0.85)],
                st,
            );
            painter.line_segment(
                [Pos2::new(c.x - s * 0.85, c.y), Pos2::new(c.x + s * 0.85, c.y)],
                st,
            );
        }
    }

    if has_flyout {
        let br = rect.right_bottom();
        let tri = vec![
            Pos2::new(br.x - 2.0, br.y - 2.0),
            Pos2::new(br.x - 6.5, br.y - 2.0),
            Pos2::new(br.x - 2.0, br.y - 6.5),
        ];
        painter.add(egui::Shape::convex_polygon(tri, pal.ink_muted, Stroke::NONE));
    }
}
