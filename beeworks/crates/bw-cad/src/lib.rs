pub mod document;
pub mod geometry;
pub mod ops;
pub mod palette;
pub mod snap;

pub use document::{
    BedOrigin, CommandHistory, DitherAlgorithm, Document, Entity, Layer, RasterEntity,
    RasterPipeline,
};
pub use geometry::{
    BBox2, BezierNode, CadError, NodeType, Path2D, Point2, Result, SubPath, Transform2D,
};
pub use ops::{
    align_entities, array_clone, boolean_paths, break_apart_entity, combine_entities,
    group_entities, offset_path, transform_entities, ungroup_entities, AlignOp, BooleanOpKind,
};
pub use palette::{
    nearest_palette_pen, swatch_for_pen, tokens, PaletteSwatch, BEEWORKS_DEFAULT_PALETTE,
};
pub use snap::{find_snap, SnapConfig, SnapHit, SnapKind};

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
}
