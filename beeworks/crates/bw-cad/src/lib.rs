pub mod bspline;
pub mod corners;
pub mod document;
pub mod geometry;
pub mod nodes;
pub mod ops;
pub mod palette;
pub mod primitives;
pub mod sketch;
pub mod snap;
pub mod special;
pub mod text;

pub use bspline::{
    bspline_control_pts_to_path2d, BSplineCv, BSplineEnd, BSplineMeta, BSPLINE_MAX_CVS,
    BSPLINE_MIN_CLOSED_CVS, BSPLINE_MIN_OPEN_CVS,
};
pub use corners::{
    count_sharp_corners, linear_min_scale, path_length, round_sharp_corners,
    round_sharp_corners_with, sharp_corners, CornerOverride, CornerRounding, SharpCorner,
    SHARP_CORNER_MIN_DEFLECTION_DEG,
};
pub use document::{
    BedOrigin, CommandHistory, DitherAlgorithm, Document, Entity, Layer, RasterEntity,
    RasterPipeline,
};
pub use geometry::{
    BBox2, BezierNode, CadError, NodeType, Path2D, Point2, Result, SubPath, Transform2D,
};
pub use nodes::{
    align_nodes, auto_reduce_bezier_nodes, auto_reduce_polyline_to_cubic_beziers,
    backtrack_trim_polyline, break_subpath_at_node, close_subpath, create_common_shape,
    create_ellipse_3_points, create_ellipse_mode, create_grid_lines_no_duplicates,
    create_impact_lines, create_rect_3_points, create_spiral, create_star_or_polygon, delete_node,
    distribute_nodes, fillet_path_corners, fit_freehand_strokes_with_corners,
    insert_node_de_casteljau, join_end_nodes, move_node, move_node_handle, move_node_handle_mirror,
    move_nodes_batch, move_nodes_edited, point_in_polygon, rectangle_with_4_radii,
    rectangle_with_4_radii_styled, reverse_subpath, segment_to_curve, segment_to_line,
    set_node_type, set_segment_handles, set_start_node, simplify_polyline_rdp, CommonShapeKind,
    CornerStyle, EllipseMode, NodeAlignAxis, NodeMirrorAxis,
};
pub use ops::{
    align_entities, array_clone, array_clone_circular, auto_boundary, boolean_paths,
    break_apart_entity, combine_entities, distribute_entities, group_entities, offset_copies,
    offset_path, transform_entities, ungroup_entities, AlignOp, BooleanOpKind, DistributeOp,
};
pub use palette::{
    nearest_palette_pen, swatch_for_pen, tokens, PaletteSwatch, BEEWORKS_DEFAULT_PALETTE,
};
pub use primitives::{
    create_complex_star, max_sharpness, normalize_deg, polygon_unit_loops, star_inner_ratio,
    star_sharpness_from_inner_ratio, ArcHandle, EllipseArcDrag, EllipseMeta, EllipseProbe,
    EntitySourceMeta, PolygonKind, PolygonStarMeta, PrimitiveKind, RectangleMeta,
    ARC_MIN_SWEEP_DEG, ARC_SNAP_STEP_DEG, COMPLEX_STAR_MIN_POINTS, ELLIPSE_DEFAULT_END_DEG,
    ELLIPSE_DEFAULT_START_DEG, POLYGON_MAX_POINTS, POLYGON_MIN_POINTS, STAR_DEFAULT_SHARPNESS,
    STAR_MAX_SHARPNESS, STAR_MIN_SHARPNESS,
};
pub use sketch::{
    eval_sketch_expr, solve_sketch, DistanceAxis, ParametricSketch, SketchConstraint, SketchEntity,
    SketchPoint, SketchSolveReport, SketchStatus, SketchVariable,
};
pub use snap::{find_snap, SnapConfig, SnapHit, SnapKind};
pub use special::{
    create_spiral_in_box, exact_bbox, spiral_radius_at_fraction, CommonShapeMeta, ImpactMeta,
    IMPACT_INNER_MAX_PCT, IMPACT_INNER_MIN_PCT, IMPACT_RAYS_MAX, IMPACT_RAYS_MIN,
    SPIRAL_EXPANSION_MAX, SPIRAL_EXPANSION_MIN, SPIRAL_TURNS_MAX, SPIRAL_TURNS_MIN,
};
pub use text::{list_system_fonts, vectorize_text};

#[cfg(test)]
mod tests {
    use super::*;
    use bw_protocol::{LaserError, WorkMode};

    #[test]
    fn palette_strictly_obeys_zero_red_rule() {
        assert_eq!(BEEWORKS_DEFAULT_PALETTE.len(), 16);
        for sw in BEEWORKS_DEFAULT_PALETTE {
            let (r, g, b) = sw.rgb;
            let is_red = r > 170 && g < 80 && b < 80;
            assert!(
                !is_red,
                "swatch {} ({}) violates zero-red rule",
                sw.name, sw.hex
            );
        }
        assert_eq!(nearest_palette_pen((255, 0, 0)), 0);
        assert_eq!(nearest_palette_pen((56, 189, 248)), 1);
    }

    #[test]
    fn primitives_and_node_constraints_work() {
        let rect = Path2D::rectangle(10.0, 20.0, 100.0, 50.0, 5.0).unwrap();
        assert!(rect.is_all_closed());
        let bb = rect.bbox(0.02).unwrap();
        assert!((bb.width() - 100.0).abs() < 0.05);
        assert!((bb.height() - 50.0).abs() < 0.05);

        assert!(Path2D::rectangle(0.0, 0.0, 20.0, 10.0, 6.0).is_err());

        let circle = Path2D::ellipse(50.0, 50.0, 25.0, 25.0).unwrap();
        let cbb = circle.bbox(0.01).unwrap();
        assert!((cbb.width() - 50.0).abs() < 0.05);
        assert!((cbb.height() - 50.0).abs() < 0.05);

        let mut node = BezierNode {
            pos: Point2::new(10.0, 10.0),
            handle_in: None,
            handle_out: None,
            node_type: NodeType::Symmetrical,
        };
        node.set_handle_out(Some(Point2::new(20.0, 10.0)));
        assert_eq!(node.handle_in, Some(Point2::new(0.0, 10.0)));
    }

    #[test]
    fn corel_align_shortcuts_and_history_undo_redo() {
        let mut doc = Document::new("Teste", 1000.0, 600.0);
        let mut hist = CommandHistory::default();

        let id1 = doc.add_entity(
            0,
            Path2D::rectangle(0.0, 0.0, 100.0, 40.0, 0.0).unwrap(),
            None,
        );
        let id2 = doc.add_entity(
            0,
            Path2D::rectangle(20.0, 10.0, 50.0, 20.0, 0.0).unwrap(),
            None,
        );

        hist.checkpoint(&doc);
        align_entities(&mut doc, &[id1, id2], AlignOp::CenterOnBed).unwrap();
        let bb = doc.selection_bbox(&[id1, id2]).unwrap();
        assert!((bb.center().x - 500.0).abs() < 1e-6);
        assert!((bb.center().y - 300.0).abs() < 1e-6);

        align_entities(&mut doc, &[id1, id2], AlignOp::Left).unwrap();
        let bb1 = doc.selection_bbox(&[id1]).unwrap();
        let bb2 = doc.selection_bbox(&[id2]).unwrap();
        assert!((bb1.min_x - bb2.min_x).abs() < 1e-6);

        assert!(hist.undo(&mut doc));
        let orig_bb = doc.selection_bbox(&[id1]).unwrap();
        assert!((orig_bb.min_x - 0.0).abs() < 1e-6);
        assert!(hist.redo(&mut doc));
    }

    #[test]
    fn path_hit_test_and_nearest_segment_accuracy() {
        let mut compound = Path2D::rectangle(0.0, 0.0, 100.0, 100.0, 0.0).unwrap();
        let hole = Path2D::ellipse(50.0, 50.0, 20.0, 20.0).unwrap();
        compound.subpaths.push(hole.subpaths[0].clone());

        // Center of concentric hole should NOT hit solid interior of compound ring
        assert!(compound.hit_test(Point2::new(50.0, 50.0), 1.5).is_none());
        // Ring body hits interior
        assert_eq!(
            compound.hit_test(Point2::new(15.0, 50.0), 1.5).map(|x| x.0),
            Some(false)
        );
        // Outer edge within tolerance hits edge
        assert_eq!(
            compound.hit_test(Point2::new(0.8, 50.0), 1.5).map(|x| x.0),
            Some(true)
        );

        // Segment nearest parameter on Bezier quadrant (~t=0.5 around 45 deg)
        let circle = Path2D::ellipse(0.0, 0.0, 10.0, 10.0).unwrap();
        let angle45 = Point2::new(7.071, 7.071);
        let (_, _, dist, _, t) = circle.nearest_segment(angle45).unwrap();
        assert!(dist < 0.05);
        assert!((t - 0.5).abs() < 0.05);
    }

    #[test]
    fn boolean_weld_trim_and_kerf_offset() {
        let a = Path2D::rectangle(0.0, 0.0, 100.0, 100.0, 0.0).unwrap();
        let b = Path2D::rectangle(50.0, 0.0, 100.0, 100.0, 0.0).unwrap();

        let welded = boolean_paths(&a, &b, BooleanOpKind::Weld, 0.02).unwrap();
        let wbb = welded.bbox(0.02).unwrap();
        assert!((wbb.width() - 150.0).abs() < 0.05);
        assert!((wbb.height() - 100.0).abs() < 0.05);

        let trimmed = boolean_paths(&a, &b, BooleanOpKind::Trim, 0.02).unwrap();
        let tbb = trimmed.bbox(0.02).unwrap();
        assert!((tbb.width() - 50.0).abs() < 0.05);

        let expanded = offset_path(&a, 2.0, 0.02).unwrap();
        let ebb = expanded.bbox(0.02).unwrap();
        assert!((ebb.width() - 104.0).abs() < 0.1);

        let shrunk = offset_path(&a, -2.0, 0.02).unwrap();
        let sbb = shrunk.bbox(0.02).unwrap();
        assert!((sbb.width() - 96.0).abs() < 0.1);
    }

    #[test]
    fn magnetic_snap_and_cam_layer_validation() {
        let mut doc = Document::new("SnapTest", 900.0, 600.0);
        doc.add_entity(
            0,
            Path2D::rectangle(100.0, 100.0, 80.0, 40.0, 0.0).unwrap(),
            None,
        );

        let hit = find_snap(Point2::new(101.0, 100.5), &doc, &[], &SnapConfig::default()).unwrap();
        assert_eq!(hit.kind, SnapKind::Node);
        assert_eq!(hit.point, Point2::new(100.0, 100.0));

        doc.add_entity(
            1,
            Path2D::line(Point2::new(0.0, 0.0), Point2::new(50.0, 0.0)),
            None,
        );
        let errs = doc.validate_layers();
        assert_eq!(errs.len(), 1);
        assert_eq!(errs[0].0, 1);
        assert!(matches!(errs[0].1, LaserError::UnclosedShapeInEngrave));

        doc.layers[1].params.work_mode = WorkMode::Cut;
        assert!(doc.validate_layers().is_empty());
    }

    #[test]
    fn snap_edge_hits_nearest_point_on_line_and_cubic_bezier() {
        let mut doc = Document::new("EdgeSnap", 900.0, 600.0);
        doc.add_entity(
            0,
            Path2D::rectangle(100.0, 100.0, 100.0, 40.0, 0.0).unwrap(),
            None,
        );
        // Point near top segment away from corners (x=100,200) and midpoint (x=150)
        let cfg = SnapConfig {
            radius_mm: 3.0,
            enable_grid: false,
            ..Default::default()
        };
        let hit = find_snap(Point2::new(125.0, 101.0), &doc, &[], &cfg).unwrap();
        assert_eq!(hit.kind, SnapKind::Edge);
        assert!((hit.point.x - 125.0).abs() < 1e-4);
        assert!((hit.point.y - 100.0).abs() < 1e-4);

        // Near corner node (100, 100) within strong lock radius (<= 0.75 * 3.0 = 2.25 mm), Node wins over Edge
        let corner_hit = find_snap(Point2::new(100.5, 100.1), &doc, &[], &cfg).unwrap();
        assert_eq!(corner_hit.kind, SnapKind::Node);
        assert_eq!(corner_hit.point, Point2::new(100.0, 100.0));
    }

    #[test]
    fn skew_around_transforms_around_pivot() {
        let pivot = Point2::new(50.0, 50.0);
        let xf = Transform2D::skew_around(std::f64::consts::FRAC_PI_4, 0.0, pivot);
        let top_right = xf.apply(Point2::new(100.0, 60.0));
        assert!((top_right.x - 110.0).abs() < 1e-6);
        assert!((top_right.y - 60.0).abs() < 1e-6);
        let stays = xf.apply(pivot);
        assert!((stays.x - pivot.x).abs() < 1e-6);
        assert!((stays.y - pivot.y).abs() < 1e-6);
    }

    #[test]
    fn de_casteljau_split_preserves_curve_geometry() {
        let mut path = Path2D {
            subpaths: vec![SubPath {
                nodes: vec![
                    BezierNode {
                        pos: Point2::new(0.0, 0.0),
                        handle_in: None,
                        handle_out: Some(Point2::new(20.0, 40.0)),
                        node_type: NodeType::Cusp,
                    },
                    BezierNode {
                        pos: Point2::new(80.0, 0.0),
                        handle_in: Some(Point2::new(60.0, 40.0)),
                        handle_out: None,
                        node_type: NodeType::Cusp,
                    },
                ],
                closed: false,
            }],
        };
        let orig_bb = path.bbox(0.01).unwrap();
        let inserted = insert_node_de_casteljau(&mut path, 0, 0, 0.5).unwrap();
        assert_eq!(inserted, 1);
        assert_eq!(path.subpaths[0].nodes.len(), 3);
        let split_bb = path.bbox(0.01).unwrap();
        assert!((orig_bb.width() - split_bb.width()).abs() < 0.05);
        assert!((orig_bb.height() - split_bb.height()).abs() < 0.05);
    }

    #[test]
    fn node_continuity_constraints_enforced() {
        let mut path = Path2D {
            subpaths: vec![SubPath {
                nodes: vec![
                    BezierNode::corner(Point2::new(0.0, 0.0)),
                    BezierNode {
                        pos: Point2::new(50.0, 50.0),
                        handle_in: Some(Point2::new(35.0, 50.0)),
                        handle_out: Some(Point2::new(65.0, 50.0)),
                        node_type: NodeType::Symmetrical,
                    },
                    BezierNode::corner(Point2::new(100.0, 0.0)),
                ],
                closed: false,
            }],
        };
        move_node_handle(&mut path, 0, 1, true, Point2::new(70.0, 70.0)).unwrap();
        let n = path.subpaths[0].nodes[1];
        assert!((n.handle_in.unwrap().x - 30.0).abs() < 1e-6);
        assert!((n.handle_in.unwrap().y - 30.0).abs() < 1e-6);

        set_node_type(&mut path, 0, 1, NodeType::Smooth).unwrap();
        move_node_handle(&mut path, 0, 1, true, Point2::new(80.0, 50.0)).unwrap();
        let n2 = path.subpaths[0].nodes[1];
        assert!(n2.handle_in.unwrap().x < 50.0);
        assert!((n2.handle_in.unwrap().y - 50.0).abs() < 1e-6);
    }

    #[test]
    fn node_topology_join_break_reverse_and_start_rotation() {
        let mut rect = Path2D::rectangle(10.0, 10.0, 40.0, 20.0, 0.0).unwrap();
        let second = rect.subpaths[0].nodes[1].pos;
        set_start_node(&mut rect, 0, 1).unwrap();
        assert_eq!(rect.subpaths[0].nodes[0].pos, second);

        reverse_subpath(&mut rect, 0).unwrap();
        break_subpath_at_node(&mut rect, 0, 0).unwrap();
        assert!(!rect.subpaths[0].closed);
        assert_eq!(rect.subpaths[0].nodes.len(), 5);

        join_end_nodes(&mut rect, 0, 0.1).unwrap();
        assert!(rect.subpaths[0].closed);
        assert_eq!(rect.subpaths[0].nodes.len(), 4);
    }

    #[test]
    fn rdp_polyline_simplification_reduces_noise() {
        let noisy = vec![
            Point2::new(0.0, 0.0),
            Point2::new(10.0, 0.05),
            Point2::new(20.0, -0.04),
            Point2::new(30.0, 0.02),
            Point2::new(40.0, 0.0),
            Point2::new(40.0, 30.0),
        ];
        let simplified = simplify_polyline_rdp(&noisy, 0.2);
        assert_eq!(simplified.len(), 3);
        assert_eq!(simplified[0], Point2::new(0.0, 0.0));
        assert_eq!(simplified[1], Point2::new(40.0, 0.0));
        assert_eq!(simplified[2], Point2::new(40.0, 30.0));
    }

    #[test]
    fn star_arc_and_four_corner_rect_generate_valid_geometry() {
        let star = create_star_or_polygon(50.0, 50.0, 30.0, 0.45, 5, true).unwrap();
        assert_eq!(star.subpaths[0].nodes.len(), 10);
        assert!(star.is_all_closed());

        let arc =
            create_ellipse_mode(50.0, 50.0, 20.0, 20.0, 0.0, 180.0, EllipseMode::Arc).unwrap();
        assert!(!arc.is_all_closed());

        let r4 = rectangle_with_4_radii(0.0, 0.0, 100.0, 60.0, [10.0, 0.0, 20.0, 0.0]).unwrap();
        let bb = r4.bbox(0.02).unwrap();
        assert!((bb.width() - 100.0).abs() < 0.1);
        assert!((bb.height() - 60.0).abs() < 0.1);
    }

    #[test]
    fn vector_text_produces_valid_paths_offline() {
        let path = vectorize_text(
            "BEE 01",
            "BeeWorks Vetorial",
            20.0,
            Point2::new(10.0, 10.0),
            0.0,
        )
        .unwrap();
        assert!(!path.subpaths.is_empty());
        assert!(path.is_all_closed());
        let bb = path.bbox(0.05).unwrap();
        assert!((bb.height() - 20.0).abs() < 1.0);
        assert!(bb.width() > 30.0);
    }

    #[test]
    fn set_segment_handles_converts_and_splits_cleanly() {
        let mut rect = Path2D::rectangle(0.0, 0.0, 100.0, 40.0, 0.0).unwrap();
        let h_out = Point2::new(25.0, -30.0);
        let h_in = Point2::new(75.0, -30.0);
        set_segment_handles(&mut rect, 0, 0, h_out, h_in).unwrap();
        assert_eq!(rect.subpaths[0].nodes[0].handle_out, Some(h_out));
        assert_eq!(rect.subpaths[0].nodes[1].handle_in, Some(h_in));
        let inserted = insert_node_de_casteljau(&mut rect, 0, 0, 0.5).unwrap();
        assert_eq!(inserted, 1);
        assert_eq!(rect.subpaths[0].nodes.len(), 5);
        assert!(rect.subpaths[0].nodes[1].pos.y < -10.0);
    }

    #[test]
    fn curves_flatten_smoothly_for_laser_cutting() {
        let circle = Path2D::ellipse(100.0, 100.0, 50.0, 50.0).expect("valid circle");
        assert_eq!(circle.subpaths[0].nodes.len(), 4);
        let flat = circle.flatten(0.01);
        assert!(flat[0].0.len() >= 120);
        for pt in &flat[0].0 {
            let radial_err = ((pt.x - 100.0).hypot(pt.y - 100.0) - 50.0).abs();
            assert!(
                radial_err < 0.05,
                "radial deviation too large: {radial_err}"
            );
        }

        let arc = create_ellipse_mode(0.0, 0.0, 40.0, 40.0, 0.0, 270.0, EllipseMode::Arc)
            .expect("valid cubic arc");
        assert_eq!(arc.subpaths[0].nodes.len(), 4);
        assert!(!arc.subpaths[0].closed);
        assert!(arc.subpaths[0].nodes[0].handle_out.is_some());
        let arc_flat = arc.flatten(0.01);
        assert!(arc_flat[0].0.len() >= 90);

        let pie = create_ellipse_mode(0.0, 0.0, 30.0, 20.0, 0.0, 90.0, EllipseMode::Pie)
            .expect("valid cubic pie");
        assert!(pie.subpaths[0].closed);
        assert_eq!(pie.subpaths[0].nodes.len(), 3);
        assert!(pie.subpaths[0].nodes[0].handle_out.is_some());

        assert!(create_ellipse_mode(0.0, 0.0, 0.0, 20.0, 0.0, 90.0, EllipseMode::Arc).is_err());
    }

    #[test]
    fn fillet_path_corners_rounds_polygons_and_selected_nodes() {
        let hex = Path2D::regular_polygon(100.0, 100.0, 50.0, 6).unwrap();
        let rounded_all = fillet_path_corners(&hex, 8.0, None);
        assert_eq!(rounded_all.subpaths[0].nodes.len(), 12);
        assert!(rounded_all.subpaths[0].nodes[0].handle_out.is_some());

        let rounded_one = fillet_path_corners(&hex, 8.0, Some(&[(0, 0)]));
        assert_eq!(rounded_one.subpaths[0].nodes.len(), 7);
    }

    #[test]
    fn solver_converges_rectangle_with_constraints_and_dimensions() {
        let mut sk = ParametricSketch::new(1, "Rect");
        let p0 = sk.add_point(0.0, 0.0, true);
        let p1 = sk.add_point(95.0, 4.0, false);
        let p2 = sk.add_point(102.0, 52.0, false);
        let p3 = sk.add_point(-3.0, 57.0, false);
        let l0 = sk.add_line(p0, p1, false);
        let l1 = sk.add_line(p1, p2, false);
        let l2 = sk.add_line(p2, p3, false);
        let l3 = sk.add_line(p3, p0, false);
        sk.constraints
            .push(SketchConstraint::Horizontal { line_id: l0 });
        sk.constraints
            .push(SketchConstraint::Vertical { line_id: l1 });
        sk.constraints
            .push(SketchConstraint::Horizontal { line_id: l2 });
        sk.constraints
            .push(SketchConstraint::Vertical { line_id: l3 });
        let d_w = sk.alloc_id();
        sk.constraints.push(SketchConstraint::DistanceXY {
            id: d_w,
            p1: p0,
            p2: p1,
            axis: DistanceAxis::X,
            target_expr: "120".into(),
            value_mm: 120.0,
            reference_only: false,
        });
        let d_h = sk.alloc_id();
        sk.constraints.push(SketchConstraint::DistanceXY {
            id: d_h,
            p1,
            p2,
            axis: DistanceAxis::Y,
            target_expr: "60".into(),
            value_mm: 60.0,
            reference_only: false,
        });

        let report = solve_sketch(&mut sk);
        assert_eq!(report.status, SketchStatus::FullyConstrained);
        assert_eq!(report.dof, 0);
        assert!(report.max_residual < 1e-6);
        assert!((sk.points[1].x - 120.0).abs() < 1e-5);
        assert!((sk.points[1].y - 0.0).abs() < 1e-5);
        assert!((sk.points[2].x - 120.0).abs() < 1e-5);
        assert!((sk.points[2].y - 60.0).abs() < 1e-5);
        assert!((sk.points[3].x - 0.0).abs() < 1e-5);
        assert!((sk.points[3].y - 60.0).abs() < 1e-5);
    }

    #[test]
    fn solver_detects_overconstrained_conflict_without_panic() {
        let mut sk = ParametricSketch::new(1, "Conflict");
        let p0 = sk.add_point(0.0, 0.0, true);
        let p1 = sk.add_point(50.0, 0.0, false);
        let d1 = sk.alloc_id();
        sk.constraints.push(SketchConstraint::DistanceXY {
            id: d1,
            p1: p0,
            p2: p1,
            axis: DistanceAxis::X,
            target_expr: "100".into(),
            value_mm: 100.0,
            reference_only: false,
        });
        let d2 = sk.alloc_id();
        sk.constraints.push(SketchConstraint::DistanceXY {
            id: d2,
            p1: p0,
            p2: p1,
            axis: DistanceAxis::X,
            target_expr: "140".into(),
            value_mm: 140.0,
            reference_only: false,
        });
        let report = solve_sketch(&mut sk);
        assert_eq!(report.status, SketchStatus::OverConstrained);
        assert!(report.max_residual > 1e-3);
    }

    #[test]
    fn variable_expression_updates_dependent_dimensions() {
        let mut sk = ParametricSketch::new(1, "Slot");
        sk.upsert_variable("espessura", 3.0, None);
        let p0 = sk.add_point(0.0, 0.0, true);
        let p1 = sk.add_point(2.85, 0.0, false);
        let l0 = sk.add_line(p0, p1, false);
        sk.constraints
            .push(SketchConstraint::Horizontal { line_id: l0 });
        let d0 = sk.alloc_id();
        sk.constraints.push(SketchConstraint::DistanceXY {
            id: d0,
            p1: p0,
            p2: p1,
            axis: DistanceAxis::X,
            target_expr: "espessura - 0.15".into(),
            value_mm: 2.85,
            reference_only: false,
        });
        let r1 = solve_sketch(&mut sk);
        assert_eq!(r1.status, SketchStatus::FullyConstrained);
        assert!((sk.points[1].x - 2.85).abs() < 1e-5);

        sk.upsert_variable("espessura", 6.0, None);
        let r2 = solve_sketch(&mut sk);
        assert_eq!(r2.status, SketchStatus::FullyConstrained);
        assert!((sk.points[1].x - 5.85).abs() < 1e-5);
    }

    #[test]
    fn concentric_and_equal_constraints_synchronize_holes() {
        let mut sk = ParametricSketch::new(1, "Holes");
        let c1_pt = sk.add_point(100.0, 100.0, true);
        let c2_pt = sk.add_point(115.0, 108.0, false);
        let c1 = sk.add_circle(c1_pt, 6.0, false);
        let c2 = sk.add_circle(c2_pt, 3.0, false);
        sk.constraints.push(SketchConstraint::Concentric { c1, c2 });
        sk.constraints
            .push(SketchConstraint::EqualRadius { c1, c2 });
        let d_r = sk.alloc_id();
        sk.constraints.push(SketchConstraint::RadiusOrDiameter {
            id: d_r,
            circle_id: c1,
            is_diameter: true,
            target_expr: "16".into(),
            value_mm: 16.0,
            reference_only: false,
        });

        let report = solve_sketch(&mut sk);
        assert_eq!(report.status, SketchStatus::FullyConstrained);
        assert!((sk.points[1].x - 100.0).abs() < 1e-5);
        assert!((sk.points[1].y - 100.0).abs() < 1e-5);
        if let SketchEntity::Circle { radius, .. } = sk.entities[1] {
            assert!((radius - 8.0).abs() < 1e-5);
        } else {
            panic!("expected circle");
        }
    }

    #[test]
    fn entrega4_distribute_circular_array_offset_copies_and_boundary() {
        let mut doc = Document::new("Entrega4", 1000.0, 600.0);
        let a = doc.add_entity(
            0,
            Path2D::rectangle(0.0, 0.0, 40.0, 40.0, 0.0).unwrap(),
            Some("A".into()),
        );
        let b = doc.add_entity(
            0,
            Path2D::rectangle(60.0, 0.0, 40.0, 40.0, 0.0).unwrap(),
            Some("B".into()),
        );
        let c = doc.add_entity(
            0,
            Path2D::rectangle(200.0, 0.0, 40.0, 40.0, 0.0).unwrap(),
            Some("C".into()),
        );

        distribute_entities(&mut doc, &[a, b, c], DistributeOp::CentersH, false).unwrap();
        let bb_b = doc.selection_bbox(&[b]).unwrap();
        assert!((bb_b.center().x - 120.0).abs() < 1e-4);

        let circ = array_clone_circular(&mut doc, &[a], 4, 50.0, 360.0, false, None).unwrap();
        assert_eq!(circ.len(), 3);

        let offs = offset_copies(&mut doc, &[a], 2.0, 2, true).unwrap();
        assert_eq!(offs.len(), 2);
        let outer_off = doc.selection_bbox(&[offs[1]]).unwrap();
        assert!((outer_off.width() - 48.0).abs() < 0.2);

        let r1 = Path2D::rectangle(10.0, 10.0, 50.0, 50.0, 0.0).unwrap();
        let r2 = Path2D::rectangle(35.0, 10.0, 50.0, 50.0, 0.0).unwrap();
        let bnd = auto_boundary(&[r1.clone(), r2.clone()], 0.05).unwrap();
        let bnd_bb = bnd.bbox(0.05).unwrap();
        assert!((bnd_bb.width() - 75.0).abs() < 0.2);

        let front_minus_back =
            boolean_paths(&r1, &r2, BooleanOpKind::FrontMinusBack, 0.05).unwrap();
        assert!((front_minus_back.bbox(0.05).unwrap().min_x - 60.0).abs() < 0.2);
    }

    #[test]
    fn prune_empty_layers_removes_unused_and_preserves_presets() {
        let mut doc = Document::new("prune", 400.0, 300.0);
        let c0 = doc.ensure_layer_for_pen(0);
        let c1 = doc.ensure_layer_for_pen(1);
        if let Some(l1) = doc.layers.iter_mut().find(|l| l.id == c1) {
            l1.params.speed_mms = 420.0;
            l1.params.laser1_work_power_pct = 55.0;
        }
        doc.add_entity(
            c0,
            Path2D::rectangle(10.0, 10.0, 40.0, 30.0, 0.0).unwrap(),
            Some("Ouro".into()),
        );
        doc.prune_empty_layers();
        assert_eq!(doc.layers.len(), 1);
        assert_eq!(doc.layers[0].id, c0);

        let restored = doc.ensure_layer_for_pen(1);
        let layer1 = doc.layers.iter().find(|l| l.id == restored).unwrap();
        assert!((layer1.params.speed_mms - 420.0).abs() < 1e-6);
        assert!((layer1.params.laser1_work_power_pct - 55.0).abs() < 1e-6);
    }

    #[test]
    fn entrega7d_corel_flyout_shapes_and_system_fonts() {
        let r3 = create_rect_3_points(
            Point2::new(0.0, 0.0),
            Point2::new(100.0, 0.0),
            Point2::new(50.0, 40.0),
        )
        .unwrap();
        assert!(r3.is_all_closed());

        let e3 = create_ellipse_3_points(
            Point2::new(0.0, 0.0),
            Point2::new(80.0, 0.0),
            Point2::new(40.0, 20.0),
        )
        .unwrap();
        assert!(e3.is_all_closed());

        let sp = create_spiral(100.0, 100.0, 35.0, 4, false).unwrap();
        assert!(!sp.is_all_closed());
        assert!(sp.subpaths[0].nodes.len() > 50);

        let gp = create_grid_lines_no_duplicates(10.0, 10.0, 120.0, 80.0, 4, 3).unwrap();
        // 1 outer frame + 3 vertical dividers + 2 horizontal dividers = 6 subpaths (no duplicates)
        assert_eq!(gp.subpaths.len(), 6);

        let imp = create_impact_lines(50.0, 50.0, 40.0, 12.0, 24).unwrap();
        assert_eq!(imp.subpaths.len(), 24);

        let heart = create_common_shape(0.0, 0.0, 60.0, 55.0, CommonShapeKind::Heart).unwrap();
        assert!(heart.is_all_closed());

        let fonts = list_system_fonts();
        assert!(fonts.iter().any(|f| f.contains("Vetorial")));
    }
}
