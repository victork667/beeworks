pub mod document;
pub mod geometry;
pub mod nodes;
pub mod ops;
pub mod palette;
pub mod snap;
pub mod text;

pub use document::{
    BedOrigin, CommandHistory, DitherAlgorithm, Document, Entity, Layer, RasterEntity,
    RasterPipeline,
};
pub use geometry::{
    BBox2, BezierNode, CadError, NodeType, Path2D, Point2, Result, SubPath, Transform2D,
};
pub use nodes::{
    break_subpath_at_node, close_subpath, create_ellipse_mode, create_star_or_polygon,
    delete_node, insert_node_de_casteljau, join_end_nodes, move_node, move_node_handle,
    rectangle_with_4_radii, reverse_subpath, segment_to_curve, segment_to_line, set_node_type,
    set_segment_handles, set_start_node, simplify_polyline_rdp, EllipseMode,
};
pub use ops::{
    align_entities, array_clone, boolean_paths, break_apart_entity, combine_entities,
    group_entities, offset_path, transform_entities, ungroup_entities, AlignOp, BooleanOpKind,
};
pub use palette::{
    nearest_palette_pen, swatch_for_pen, tokens, PaletteSwatch, BEEWORKS_DEFAULT_PALETTE,
};
pub use snap::{find_snap, SnapConfig, SnapHit, SnapKind};
pub use text::vectorize_text;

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

        let arc = create_ellipse_mode(50.0, 50.0, 20.0, 20.0, 0.0, 180.0, EllipseMode::Arc).unwrap();
        assert!(!arc.is_all_closed());

        let r4 = rectangle_with_4_radii(0.0, 0.0, 100.0, 60.0, [10.0, 0.0, 20.0, 0.0]).unwrap();
        let bb = r4.bbox(0.02).unwrap();
        assert!((bb.width() - 100.0).abs() < 0.1);
        assert!((bb.height() - 60.0).abs() < 0.1);
    }

    #[test]
    fn vector_text_produces_valid_paths_offline() {
        let path = vectorize_text("BEE 01", "BeeWorks Vetorial", 20.0, Point2::new(10.0, 10.0), 0.0)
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
            assert!(radial_err < 0.05, "radial deviation too large: {radial_err}");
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
}
