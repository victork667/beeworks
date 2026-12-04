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

fn snap_px(v: f32) -> f32 {
    v.round() + 0.5
}

fn eval_cubic_ui(p0: Pos2, p1: Pos2, p2: Pos2, p3: Pos2, t: f32) -> Pos2 {
    let u = 1.0 - t;
    let b0 = u * u * u;
    let b1 = 3.0 * u * u * t;
    let b2 = 3.0 * u * t * t;
    let b3 = t * t * t;
    Pos2::new(
        b0 * p0.x + b1 * p1.x + b2 * p2.x + b3 * p3.x,
        b0 * p0.y + b1 * p1.y + b2 * p2.y + b3 * p3.y,
    )
}

pub fn draw_tool_icon(
    painter: &egui::Painter,
    rect: Rect,
    tool: ToolKind,
    col: Color32,
    has_flyout: bool,
    pal: &BeePalette,
) {
    let c = Pos2::new(rect.center().x.round(), rect.center().y.round());
    let s = (rect.width().min(rect.height()) * 0.32).round();
    let st = Stroke::new(1.5, col);
    let accent_gold = if pal.dark { pal.gold_primary } else { pal.gold_pressed };

    match tool {
        ToolKind::Select => {
            let pts = vec![
                Pos2::new(c.x - s * 0.42, c.y - s * 0.78),
                Pos2::new(c.x - s * 0.42, c.y + s * 0.62),
                Pos2::new(c.x - s * 0.04, c.y + s * 0.28),
                Pos2::new(c.x + s * 0.28, c.y + s * 0.80),
                Pos2::new(c.x + s * 0.50, c.y + s * 0.68),
                Pos2::new(c.x + s * 0.18, c.y + s * 0.16),
                Pos2::new(c.x + s * 0.62, c.y + s * 0.14),
                Pos2::new(c.x - s * 0.42, c.y - s * 0.78),
            ];
            painter.add(egui::Shape::line(pts, Stroke::new(1.45, col)));
        }
        ToolKind::NodeEdit => {
            // Smooth cubic curve passing through a clean node + detached compact pointer arrow
            let p0 = Pos2::new(c.x - s * 0.72, c.y + s * 0.45);
            let c1 = Pos2::new(c.x - s * 0.35, c.y - s * 0.55);
            let c2 = Pos2::new(c.x + s * 0.25, c.y - s * 0.62);
            let p3 = Pos2::new(c.x + s * 0.68, c.y - s * 0.42);
            let mut curve = Vec::with_capacity(13);
            for i in 0..=12 {
                curve.push(eval_cubic_ui(p0, c1, c2, p3, i as f32 / 12.0));
            }
            painter.add(egui::Shape::line(curve, st));

            // Center control node on curve
            let node_pt = eval_cubic_ui(p0, c1, c2, p3, 0.35);
            let nr = Rect::from_center_size(node_pt, Vec2::splat(4.5));
            painter.rect_filled(nr, 0.5, pal.bg_canvas_bed);
            painter.rect_stroke(nr, 0.5, Stroke::new(1.3, col), egui::StrokeKind::Outside);

            // Clean pointer arrow at bottom-right
            let tri = vec![
                Pos2::new(c.x + s * 0.08, c.y - s * 0.04),
                Pos2::new(c.x + s * 0.12, c.y + s * 0.72),
                Pos2::new(c.x + s * 0.34, c.y + s * 0.50),
                Pos2::new(c.x + s * 0.68, c.y + s * 0.42),
            ];
            painter.add(egui::Shape::convex_polygon(tri, accent_gold, Stroke::NONE));
        }
        ToolKind::Zoom => {
            let r = s * 0.50;
            let cc = Pos2::new(c.x - s * 0.16, c.y - s * 0.16);
            painter.circle_stroke(cc, r, st);
            let k = r * std::f32::consts::FRAC_1_SQRT_2;
            painter.line_segment(
                [
                    Pos2::new(cc.x + k, cc.y + k),
                    Pos2::new(c.x + s * 0.72, c.y + s * 0.72),
                ],
                Stroke::new(2.0, col),
            );
        }
        ToolKind::Pan => {
            // Clean continuous ergonomic hand silhouette (no detached blocks)
            let pts = vec![
                Pos2::new(c.x - s * 0.42, c.y + s * 0.65),
                Pos2::new(c.x - s * 0.55, c.y + s * 0.22),
                Pos2::new(c.x - s * 0.72, c.y + s * 0.02),
                Pos2::new(c.x - s * 0.55, c.y - s * 0.12),
                Pos2::new(c.x - s * 0.38, c.y + s * 0.06),
                Pos2::new(c.x - s * 0.36, c.y - s * 0.52),
                Pos2::new(c.x - s * 0.20, c.y - s * 0.58),
                Pos2::new(c.x - s * 0.14, c.y - s * 0.10),
                Pos2::new(c.x - s * 0.08, c.y - s * 0.74),
                Pos2::new(c.x + s * 0.10, c.y - s * 0.74),
                Pos2::new(c.x + s * 0.14, c.y - s * 0.10),
                Pos2::new(c.x + s * 0.24, c.y - s * 0.62),
                Pos2::new(c.x + s * 0.40, c.y - s * 0.56),
                Pos2::new(c.x + s * 0.40, c.y - s * 0.06),
                Pos2::new(c.x + s * 0.52, c.y - s * 0.38),
                Pos2::new(c.x + s * 0.66, c.y - s * 0.28),
                Pos2::new(c.x + s * 0.56, c.y + s * 0.40),
                Pos2::new(c.x + s * 0.38, c.y + s * 0.65),
                Pos2::new(c.x - s * 0.42, c.y + s * 0.65),
            ];
            painter.add(egui::Shape::line(pts, Stroke::new(1.35, col)));
        }
        ToolKind::Bezier => {
            // Classic Fountain Pen / Bezier Nib pointing top-left + central slit + tangent curve
            let tip = Pos2::new(c.x - s * 0.62, c.y - s * 0.62);
            let left_wing = Pos2::new(c.x - s * 0.26, c.y + s * 0.22);
            let base_a = Pos2::new(c.x + s * 0.02, c.y + s * 0.32);
            let base_b = Pos2::new(c.x + s * 0.32, c.y + s * 0.02);
            let right_wing = Pos2::new(c.x + s * 0.22, c.y - s * 0.26);

            let nib = vec![tip, left_wing, base_a, base_b, right_wing, tip];
            painter.add(egui::Shape::line(nib, st));

            // Cuff/collar at bottom-right
            let cuff = vec![
                base_a,
                Pos2::new(c.x + s * 0.32, c.y + s * 0.62),
                Pos2::new(c.x + s * 0.62, c.y + s * 0.32),
                base_b,
            ];
            painter.add(egui::Shape::line(cuff, st));

            // Nib slit + breather hole in gold
            let hole = Pos2::new(c.x - s * 0.12, c.y - s * 0.12);
            painter.line_segment([tip, hole], Stroke::new(1.2, accent_gold));
            painter.circle_filled(hole, 2.0, accent_gold);
        }
        ToolKind::Pen => {
            // Pen nib + live preview guide curve & anchor node in cyan (#38BDF8)
            let tip = Pos2::new(c.x - s * 0.18, c.y - s * 0.18);
            let p_prev = Pos2::new(c.x - s * 0.72, c.y + s * 0.45);
            let mut curve = Vec::with_capacity(9);
            for i in 0..=8 {
                let t = i as f32 / 8.0;
                curve.push(eval_cubic_ui(
                    p_prev,
                    Pos2::new(c.x - s * 0.68, c.y - s * 0.25),
                    Pos2::new(c.x - s * 0.38, c.y - s * 0.22),
                    tip,
                    t,
                ));
            }
            painter.add(egui::Shape::line(curve, Stroke::new(1.3, pal.state_preview)));
            painter.circle_filled(p_prev, 2.0, pal.state_preview);

            let nib = vec![
                tip,
                Pos2::new(c.x + s * 0.08, c.y + s * 0.50),
                Pos2::new(c.x + s * 0.48, c.y + s * 0.50),
                Pos2::new(c.x + s * 0.58, c.y + s * 0.16),
                tip,
            ];
            painter.add(egui::Shape::line(nib, st));
            let hole = Pos2::new(c.x + s * 0.18, c.y + s * 0.14);
            painter.line_segment([tip, hole], Stroke::new(1.1, accent_gold));
            painter.circle_filled(tip, 2.1, accent_gold);
        }
        ToolKind::BSpline => {
            // Dashed cyan control polygon (#38BDF8) + 4 CVs + smooth curve tangent to it.
            let cv = [
                Pos2::new(c.x - s * 0.80, c.y + s * 0.62),
                Pos2::new(c.x - s * 0.40, c.y - s * 0.78),
                Pos2::new(c.x + s * 0.40, c.y + s * 0.78),
                Pos2::new(c.x + s * 0.80, c.y - s * 0.62),
            ];
            for w in cv.windows(2) {
                let (a, b) = (w[0], w[1]);
                for k in 0..4 {
                    let t0 = k as f32 / 4.0;
                    let t1 = t0 + 0.125;
                    painter.line_segment(
                        [a + (b - a) * t0, a + (b - a) * t1],
                        Stroke::new(1.0, pal.state_preview),
                    );
                }
            }
            // Clamped cubic over the 4 CVs = the Bézier with those control points.
            let mut curve = Vec::with_capacity(17);
            for i in 0..=16 {
                curve.push(eval_cubic_ui(cv[0], cv[1], cv[2], cv[3], i as f32 / 16.0));
            }
            painter.add(egui::Shape::line(curve, st));
            for p in cv {
                let r = Rect::from_center_size(p, Vec2::splat(3.6));
                painter.rect_filled(r, 0.5, accent_gold);
            }
        }
        ToolKind::Freehand => {
            // Fluid S-curve via Bezier
            let p0 = Pos2::new(c.x - s * 0.72, c.y + s * 0.48);
            let c1 = Pos2::new(c.x - s * 0.40, c.y - s * 0.78);
            let c2 = Pos2::new(c.x + s * 0.32, c.y + s * 0.78);
            let p3 = Pos2::new(c.x + s * 0.72, c.y - s * 0.42);
            let mut pts = Vec::with_capacity(19);
            for i in 0..=18 {
                pts.push(eval_cubic_ui(p0, c1, c2, p3, i as f32 / 18.0));
            }
            painter.add(egui::Shape::line(pts, st));
            painter.circle_filled(p3, 2.0, accent_gold);
        }
        ToolKind::Line => {
            let a = Pos2::new(c.x - s * 0.58, c.y + s * 0.58);
            let b = Pos2::new(c.x + s * 0.58, c.y - s * 0.58);
            painter.line_segment([a, b], st);
            for p in [a, b] {
                let nr = Rect::from_center_size(p, Vec2::splat(4.0));
                painter.rect_filled(nr, 0.5, pal.bg_canvas_bed);
                painter.rect_stroke(nr, 0.5, Stroke::new(1.25, col), egui::StrokeKind::Outside);
            }
        }
        ToolKind::Rect | ToolKind::Rect3Pt => {
            let r = Rect::from_min_max(
                Pos2::new(snap_px(c.x - s * 0.72), snap_px(c.y - s * 0.56)),
                Pos2::new(snap_px(c.x + s * 0.72), snap_px(c.y + s * 0.56)),
            );
            painter.rect_stroke(r, 1.5, st, egui::StrokeKind::Middle);
            if tool == ToolKind::Rect3Pt {
                painter.circle_filled(r.left_bottom(), 2.1, accent_gold);
                painter.circle_filled(r.right_top(), 2.1, pal.state_preview);
            }
        }
        ToolKind::Ellipse | ToolKind::Ellipse3Pt => {
            painter.circle_stroke(c, s * 0.70, st);
            if tool == ToolKind::Ellipse3Pt {
                painter.circle_filled(Pos2::new(c.x - s * 0.62, c.y + s * 0.30), 2.1, accent_gold);
                painter.circle_filled(Pos2::new(c.x + s * 0.62, c.y - s * 0.30), 2.1, pal.state_preview);
            }
        }
        ToolKind::Polygon
        | ToolKind::CommonShape
        | ToolKind::GraphPaper
        | ToolKind::Impact => {
            draw_bee_hex(painter, c, s * 0.70, col, 1.5);
        }
        ToolKind::Star => {
            let mut pts = Vec::with_capacity(11);
            for i in 0..10 {
                let r = if i % 2 == 0 { s * 0.78 } else { s * 0.34 };
                let a = (i as f32) * TAU / 10.0 - std::f32::consts::FRAC_PI_2;
                pts.push(Pos2::new(c.x + r * a.cos(), c.y + r * a.sin()));
            }
            pts.push(pts[0]);
            painter.add(egui::Shape::line(pts, st));
        }
        ToolKind::Spiral => {
            let mut pts = Vec::with_capacity(36);
            for step in 0..36 {
                let t = step as f32 / 35.0;
                let ang = t * TAU * 2.25;
                let r = t * s * 0.76;
                pts.push(Pos2::new(c.x + r * ang.cos(), c.y + r * ang.sin()));
            }
            painter.add(egui::Shape::line(pts, st));
        }
        ToolKind::Text => {
            // Crisp geometric vector 'A' matching exact stroke weight of toolbar icons
            let top = Pos2::new(c.x, c.y - s * 0.68);
            let bl = Pos2::new(c.x - s * 0.56, c.y + s * 0.66);
            let br = Pos2::new(c.x + s * 0.56, c.y + s * 0.66);
            let bar_y = snap_px(c.y + s * 0.22);
            painter.line_segment([bl, top], Stroke::new(1.6, col));
            painter.line_segment([top, br], Stroke::new(1.6, col));
            painter.line_segment(
                [Pos2::new(c.x - s * 0.34, bar_y), Pos2::new(c.x + s * 0.34, bar_y)],
                Stroke::new(1.5, col),
            );
            // Crisp anchor serifs
            for bx in [bl.x, br.x] {
                painter.line_segment(
                    [Pos2::new(bx - s * 0.14, snap_px(bl.y)), Pos2::new(bx + s * 0.14, snap_px(bl.y))],
                    Stroke::new(1.3, accent_gold),
                );
            }
        }
        ToolKind::TableGrid => {
            let r = Rect::from_min_max(
                Pos2::new(snap_px(c.x - s * 0.72), snap_px(c.y - s * 0.58)),
                Pos2::new(snap_px(c.x + s * 0.72), snap_px(c.y + s * 0.58)),
            );
            painter.rect_stroke(r, 1.0, st, egui::StrokeKind::Middle);
            let hy = snap_px(c.y - s * 0.12);
            let vx = snap_px(c.x);
            painter.line_segment([Pos2::new(r.min.x, hy), Pos2::new(r.max.x, hy)], Stroke::new(1.2, accent_gold));
            painter.line_segment([Pos2::new(vx, r.min.y), Pos2::new(vx, r.max.y)], st);
        }
        ToolKind::SmartDim => {
            let xl = snap_px(c.x - s * 0.68);
            let xr = snap_px(c.x + s * 0.68);
            let ym = snap_px(c.y);
            painter.line_segment([Pos2::new(xl, c.y - s * 0.55), Pos2::new(xl, c.y + s * 0.55)], st);
            painter.line_segment([Pos2::new(xr, c.y - s * 0.55), Pos2::new(xr, c.y + s * 0.55)], st);
            painter.line_segment([Pos2::new(xl + 2.0, ym), Pos2::new(xr - 2.0, ym)], Stroke::new(1.5, accent_gold));
            // Arrowheads
            painter.line_segment([Pos2::new(xl + s * 0.28, ym - s * 0.20), Pos2::new(xl + 1.0, ym)], Stroke::new(1.3, accent_gold));
            painter.line_segment([Pos2::new(xl + s * 0.28, ym + s * 0.20), Pos2::new(xl + 1.0, ym)], Stroke::new(1.3, accent_gold));
            painter.line_segment([Pos2::new(xr - s * 0.28, ym - s * 0.20), Pos2::new(xr - 1.0, ym)], Stroke::new(1.3, accent_gold));
            painter.line_segment([Pos2::new(xr - s * 0.28, ym + s * 0.20), Pos2::new(xr - 1.0, ym)], Stroke::new(1.3, accent_gold));
        }
        ToolKind::Measure => {
            // Crisp pixel-snapped horizontal ruler with sharp vertical scale ticks (no jagged diagonals)
            let r = Rect::from_min_max(
                Pos2::new(snap_px(c.x - s * 0.78), snap_px(c.y - s * 0.34)),
                Pos2::new(snap_px(c.x + s * 0.78), snap_px(c.y + s * 0.34)),
            );
            painter.rect_stroke(r, 1.0, st, egui::StrokeKind::Middle);
            for (idx, frac) in [0.20_f32, 0.40, 0.60, 0.80].iter().enumerate() {
                let tx = snap_px(r.min.x + r.width() * frac);
                let tick_h = if idx % 2 == 1 { r.height() * 0.58 } else { r.height() * 0.40 };
                painter.line_segment(
                    [Pos2::new(tx, r.min.y), Pos2::new(tx, r.min.y + tick_h)],
                    Stroke::new(1.3, pal.state_ready),
                );
            }
        }
        ToolKind::Simulate => {
            painter.circle_stroke(c, s * 0.56, st);
            let cx = snap_px(c.x);
            let cy = snap_px(c.y);
            painter.line_segment([Pos2::new(cx, c.y - s * 0.80), Pos2::new(cx, c.y + s * 0.80)], st);
            painter.line_segment([Pos2::new(c.x - s * 0.80, cy), Pos2::new(c.x + s * 0.80, cy)], st);
            painter.circle_filled(Pos2::new(cx, cy), 1.8, accent_gold);
        }
    }

    if has_flyout {
        let br = rect.right_bottom();
        let tri = vec![
            Pos2::new(br.x - 2.5, br.y - 2.5),
            Pos2::new(br.x - 6.8, br.y - 2.5),
            Pos2::new(br.x - 2.5, br.y - 6.8),
        ];
        painter.add(egui::Shape::convex_polygon(tri, pal.ink_muted, Stroke::NONE));
    }
}
