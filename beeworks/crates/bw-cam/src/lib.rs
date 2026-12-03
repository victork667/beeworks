pub mod check;
pub mod compiler;
pub mod lead;
pub mod optimize;
pub mod toolpath;

pub use check::{
    auto_fix_minimal_entities, check_document, polyline_length, CheckConfig, GeometryIssue,
    IssueKind, IssueSeverity,
};
pub use compiler::{compile_to_phsoft, CamError, CompiledJob, Result};
pub use lead::{
    generate_lead_in, generate_lead_out, signed_polygon_area, LeadConfig, LeadType,
};
pub use optimize::{
    auto_start_point, compute_job_origin, generate_engrave_scanlines, generate_toolpath,
    point_in_polygon, rotate_contour_start, JobOriginMode, OptimizeConfig, SortAlgorithm,
};
pub use toolpath::{
    estimate_job_cost, simulate_toolpath, CostEstimate, MoveKind, SimulationStats, ToolpathProgram,
    ToolpathSegment,
};

use bw_cad::Document;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CamPlan {
    pub issues: Vec<GeometryIssue>,
    pub blocking_error_count: usize,
    pub toolpath: ToolpathProgram,
    pub stats: SimulationStats,
    pub cost: CostEstimate,
}

/// Runs full pre-flight geometry checks, path optimization, time simulation, and quoting.
pub fn build_cam_plan(
    doc: &Document,
    check_cfg: &CheckConfig,
    opt_cfg: &OptimizeConfig,
    machine_hourly_rate: f64,
    material_cost_per_m2: f64,
) -> CamPlan {
    let issues = check_document(doc, check_cfg);
    let blocking_error_count = issues
        .iter()
        .filter(|i| i.severity == IssueSeverity::Error)
        .count();
    let toolpath = generate_toolpath(doc, opt_cfg);
    let mut stats = simulate_toolpath(&toolpath);
    if opt_cfg.algorithm != SortAlgorithm::None {
        let baseline_cfg = OptimizeConfig {
            algorithm: SortAlgorithm::None,
            auto_start_point: false,
            ..*opt_cfg
        };
        let baseline_tp = generate_toolpath(doc, &baseline_cfg);
        let baseline_stats = simulate_toolpath(&baseline_tp);
        if baseline_stats.total_rapid_mm > 1e-6 {
            stats.two_opt_savings_pct = (((baseline_stats.total_rapid_mm - stats.total_rapid_mm)
                / baseline_stats.total_rapid_mm)
                * 100.0)
                .clamp(0.0, 100.0);
        }
    }
    let bbox_area_mm2 = doc
        .all_bbox()
        .map(|bb| bb.width() * bb.height())
        .unwrap_or(0.0);
    let cost = estimate_job_cost(
        &stats,
        machine_hourly_rate,
        bbox_area_mm2,
        material_cost_per_m2,
    );
    CamPlan {
        issues,
        blocking_error_count,
        toolpath,
        stats,
        cost,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bw_cad::{Document, Path2D, Point2};
    use bw_protocol::{EngraveDirection, FramingMode, WireProfile, WorkMode, DEFAULT_CHUNK_SIZE};

    fn rect_path(x0: f64, y0: f64, x1: f64, y1: f64) -> Path2D {
        Path2D::rectangle(x0, y0, x1 - x0, y1 - y0, 0.0).expect("valid rectangle")
    }

    #[test]
    fn defect_detector_catches_and_autofixes_issues() {
        let mut doc = Document::new("defects", 600.0, 400.0);
        let cut_layer = doc.ensure_layer_for_pen(0);
        let engrave_layer = doc.ensure_layer_for_pen(1);

        // Empty path
        let empty_id = doc.add_entity(cut_layer, Path2D::default(), Some("empty".into()));
        // Micro segment < 0.05mm
        let micro_id = doc.add_entity(
            cut_layer,
            Path2D::line(Point2::new(10.0, 10.0), Point2::new(10.01, 10.0)),
            Some("micro".into()),
        );
        // Duplicate contour on cut_layer
        let r1 = doc.add_entity(cut_layer, rect_path(20.0, 20.0, 50.0, 50.0), None);
        let r2 = doc.add_entity(cut_layer, rect_path(20.0, 20.0, 50.0, 50.0), None);
        // Out of bed
        let oob = doc.add_entity(cut_layer, rect_path(590.0, 20.0, 620.0, 40.0), None);
        // Open contour on Engrave layer
        let open_eng = doc.add_entity(
            engrave_layer,
            Path2D::line(Point2::new(100.0, 100.0), Point2::new(150.0, 100.0)),
            None,
        );
        // Self-intersecting bowtie
        let bowtie = Path2D::polyline(
            &[
                Point2::new(200.0, 200.0),
                Point2::new(220.0, 220.0),
                Point2::new(220.0, 200.0),
                Point2::new(200.0, 220.0),
            ],
            true,
        )
        .expect("valid bowtie");
        let bowtie_id = doc.add_entity(cut_layer, bowtie, None);

        let cfg = CheckConfig::default();
        let issues = check_document(&doc, &cfg);
        assert!(issues.iter().any(|i| i.entity_id == empty_id && i.kind == IssueKind::EmptyPath));
        assert!(issues.iter().any(|i| i.entity_id == micro_id && i.kind == IssueKind::ZeroLengthContour));
        assert!(issues.iter().any(|i| i.entity_id == r2 && i.kind == IssueKind::NearDuplicateContour));
        assert!(issues.iter().any(|i| i.entity_id == oob && i.kind == IssueKind::OutOfBed));
        assert!(issues.iter().any(|i| i.entity_id == open_eng && i.kind == IssueKind::OpenContourInEngrave));
        assert!(issues.iter().any(|i| i.entity_id == bowtie_id && i.kind == IssueKind::SelfIntersecting));
        assert_ne!(r1, r2);

        let removed = auto_fix_minimal_entities(&mut doc, &cfg);
        assert_eq!(removed, 3); // empty + micro + duplicate r2
    }

    #[test]
    fn inside_first_cuts_hole_before_outer_even_with_two_opt() {
        let mut doc = Document::new("nesting", 600.0, 400.0);
        let cut_layer = doc.ensure_layer_for_pen(0);
        // Insert OUTER first, then HOLE second.
        let outer_id = doc.add_entity(
            cut_layer,
            rect_path(50.0, 50.0, 150.0, 150.0),
            Some("outer".into()),
        );
        let hole_id = doc.add_entity(
            cut_layer,
            rect_path(80.0, 80.0, 120.0, 120.0),
            Some("hole".into()),
        );

        let prog = generate_toolpath(
            &doc,
            &OptimizeConfig {
                inside_first: true,
                algorithm: SortAlgorithm::TwoOpt,
                ..Default::default()
            },
        );
        let cut_order: Vec<u64> = prog
            .segments
            .iter()
            .filter(|s| s.kind == MoveKind::Cut)
            .filter_map(|s| s.entity_id)
            .collect();
        let first_hole = cut_order.iter().position(|&id| id == hole_id).unwrap();
        let first_outer = cut_order.iter().position(|&id| id == outer_id).unwrap();
        assert!(
            first_hole < first_outer,
            "hole must be cut before outer contour"
        );
    }

    #[test]
    fn two_opt_reduces_rapid_travel_compared_to_unsorted() {
        let mut doc = Document::new("scatter", 600.0, 400.0);
        let cut_layer = doc.ensure_layer_for_pen(0);
        // Deliberately zig-zagging insertion order across bed:
        let coords = [
            (250.0, 250.0),
            (10.0, 10.0),
            (240.0, 240.0),
            (20.0, 20.0),
            (230.0, 230.0),
            (30.0, 30.0),
        ];
        for (x, y) in coords {
            doc.add_entity(cut_layer, rect_path(x, y, x + 5.0, y + 5.0), None);
        }

        let unsorted = generate_toolpath(
            &doc,
            &OptimizeConfig {
                algorithm: SortAlgorithm::None,
                auto_start_point: false,
                ..Default::default()
            },
        );
        let optimized = generate_toolpath(
            &doc,
            &OptimizeConfig {
                algorithm: SortAlgorithm::TwoOpt,
                auto_start_point: true,
                ..Default::default()
            },
        );
        let stats_unsorted = simulate_toolpath(&unsorted);
        let stats_opt = simulate_toolpath(&optimized);
        assert!(
            stats_opt.total_rapid_mm < stats_unsorted.total_rapid_mm * 0.5,
            "expected substantial rapid reduction: opt={} vs unsorted={}",
            stats_opt.total_rapid_mm,
            stats_unsorted.total_rapid_mm
        );
    }

    #[test]
    fn engrave_scanlines_respect_islands_and_directions() {
        let outer = vec![
            Point2::new(0.0, 0.0),
            Point2::new(40.0, 0.0),
            Point2::new(40.0, 40.0),
            Point2::new(0.0, 40.0),
        ];
        let hole = vec![
            Point2::new(15.0, 15.0),
            Point2::new(25.0, 15.0),
            Point2::new(25.0, 25.0),
            Point2::new(15.0, 25.0),
        ];
        let polys: Vec<&[Point2]> = vec![&outer, &hole];
        let lines = generate_engrave_scanlines(&polys, 2.0, EngraveDirection::XSwing);
        // Middle scanlines (y around 20) split into 2 segments avoiding x=15..25.
        let mid_lines: Vec<_> = lines
            .iter()
            .filter(|(a, _)| (a.y - 19.0).abs() < 2.1)
            .collect();
        assert!(
            mid_lines.len() >= 2,
            "hole should split scanlines around y=20"
        );
        for (a, b) in &mid_lines {
            let min_x = a.x.min(b.x);
            let max_x = a.x.max(b.x);
            assert!(max_x <= 15.1 || min_x >= 24.9);
        }

        let vert = generate_engrave_scanlines(&[&outer], 5.0, EngraveDirection::YUnilateralism);
        assert!(!vert.is_empty());
        for (a, b) in vert {
            assert!((a.x - b.x).abs() < 1e-9);
            assert!(b.y > a.y);
        }
    }

    #[test]
    fn lead_in_points_into_scrap_side_for_hole_and_outer() {
        let square = vec![
            Point2::new(0.0, 0.0),
            Point2::new(20.0, 0.0),
            Point2::new(20.0, 20.0),
            Point2::new(0.0, 20.0),
        ];
        let hole_lead = generate_lead_in(
            &square,
            0,
            &LeadConfig {
                kind: LeadType::Line,
                lead_in_mm: 2.0,
                lead_out_mm: 2.0,
                angle_deg: 45.0,
                is_hole: true,
            },
        );
        assert!(hole_lead.len() >= 2);
        // Wait: vertex 0 corner at (0,0) has bisector pointing inside (+x, +y).
        let mid_square = vec![
            Point2::new(10.0, 0.0),
            Point2::new(20.0, 0.0),
            Point2::new(20.0, 20.0),
            Point2::new(0.0, 20.0),
            Point2::new(0.0, 0.0),
        ];
        let hole_edge_lead = generate_lead_in(
            &mid_square,
            0,
            &LeadConfig {
                kind: LeadType::Arc90,
                lead_in_mm: 2.0,
                lead_out_mm: 2.0,
                angle_deg: 45.0,
                is_hole: true,
            },
        );
        assert!(
            point_in_polygon(hole_edge_lead[0], &mid_square),
            "hole lead-in must start inside the hole"
        );

        let outer_edge_lead = generate_lead_in(
            &mid_square,
            0,
            &LeadConfig {
                kind: LeadType::Arc90,
                lead_in_mm: 2.0,
                lead_out_mm: 2.0,
                angle_deg: 45.0,
                is_hole: false,
            },
        );
        assert!(
            !point_in_polygon(outer_edge_lead[0], &mid_square),
            "outer contour lead-in must start outside the part"
        );
    }

    #[test]
    fn kerf_compensation_expands_outer_and_shrinks_hole() {
        let mut doc = Document::new("kerf", 600.0, 400.0);
        let cut_layer = doc.ensure_layer_for_pen(0);
        doc.add_entity(cut_layer, rect_path(10.0, 10.0, 60.0, 60.0), None);
        doc.add_entity(cut_layer, rect_path(25.0, 25.0, 45.0, 45.0), None);

        let prog = generate_toolpath(
            &doc,
            &OptimizeConfig {
                kerf_mm: 0.4,
                inside_first: true,
                ..Default::default()
            },
        );
        let mut outer_xs = Vec::new();
        let mut hole_xs = Vec::new();
        for seg in prog.segments.iter().filter(|s| s.kind == MoveKind::Cut) {
            if seg.nesting_depth == 0 {
                outer_xs.push(seg.start.x);
                outer_xs.push(seg.end.x);
            } else {
                hole_xs.push(seg.start.x);
                hole_xs.push(seg.end.x);
            }
        }
        let outer_span =
            outer_xs.iter().copied().fold(f64::NEG_INFINITY, f64::max)
                - outer_xs.iter().copied().fold(f64::INFINITY, f64::min);
        let hole_span =
            hole_xs.iter().copied().fold(f64::NEG_INFINITY, f64::max)
                - hole_xs.iter().copied().fold(f64::INFINITY, f64::min);
        assert!((outer_span - 50.4).abs() < 0.05, "outer_span={outer_span}");
        assert!((hole_span - 19.6).abs() < 0.05, "hole_span={hole_span}");
    }

    #[test]
    fn builds_plan_and_compiles_phsoft34_within_chunk_limit() {
        let mut doc = Document::new("job_ok", 600.0, 400.0);
        let cut_layer = doc.ensure_layer_for_pen(0);
        let engrave_layer = doc.ensure_layer_for_pen(1);
        if let Some(l) = doc.layers.iter_mut().find(|l| l.id == engrave_layer) {
            l.params.work_mode = WorkMode::Engrave;
            l.params.scan_gap_mm = 0.5;
        }
        doc.add_entity(cut_layer, rect_path(10.0, 10.0, 50.0, 50.0), None);
        doc.add_entity(engrave_layer, rect_path(20.0, 20.0, 40.0, 30.0), None);

        let plan = build_cam_plan(
            &doc,
            &CheckConfig::default(),
            &OptimizeConfig {
                lead_kind: LeadType::Line,
                lead_in_mm: 2.0,
                lead_out_mm: 1.5,
                ..Default::default()
            },
            120.0,
            45.0,
        );
        assert_eq!(plan.blocking_error_count, 0);
        assert!(plan.stats.total_cut_mm > 159.0);
        assert!(plan.stats.total_engrave_mm > 0.0);
        assert!(plan.cost.total_cost > 0.0);

        let compiled = compile_to_phsoft(
            &plan.toolpath,
            &doc.layers,
            WireProfile::PhSoft34,
            FramingMode::Checksum16Header,
        )
        .expect("should compile");
        assert!(!compiled.packets.is_empty());
        for pkt in &compiled.packets {
            assert!(pkt.len() <= DEFAULT_CHUNK_SIZE);
        }

        // Empty toolpath rejects compilation cleanly.
        let empty = ToolpathProgram::default();
        assert!(matches!(
            compile_to_phsoft(&empty, &[], WireProfile::PhSoft34, FramingMode::RawStream),
            Err(CamError::EmptyToolpath)
        ));
    }

    #[test]
    fn disabled_output_layer_sends_area_without_cutting() {
        let mut doc = Document::new("area_only", 600.0, 400.0);
        let l0 = doc.ensure_layer_for_pen(0);
        for l in &mut doc.layers {
            l.params.is_output = false;
        }
        doc.add_entity(l0, rect_path(10.0, 20.0, 100.0, 80.0), None);

        let plan = build_cam_plan(&doc, &CheckConfig::default(), &OptimizeConfig::default(), 120.0, 45.0);
        assert_eq!(plan.blocking_error_count, 0);
        assert!(plan.toolpath.segments.is_empty());
        let bbox = plan.toolpath.work_bbox.expect("area envelope present even with output off");
        assert!((bbox.min_x - 10.0).abs() < 0.2);
        assert!((bbox.max_x - 100.0).abs() < 0.2);
        assert!((bbox.min_y - 20.0).abs() < 0.2);
        assert!((bbox.max_y - 80.0).abs() < 0.2);

        let compiled = compile_to_phsoft(
            &plan.toolpath,
            &doc.layers,
            WireProfile::PhSoft34,
            FramingMode::Checksum16Header,
        )
        .expect("framing-only job compiles cleanly");
        assert!(compiled.raw_bytes.windows(2).any(|w| w == [0xE7, 0x03]));
        assert!(compiled.raw_bytes.windows(2).any(|w| w == [0xE7, 0x07]));
        assert!(!compiled.raw_bytes.contains(&0xA8));
        assert!(!compiled.raw_bytes.contains(&0xC6));

        // Mixed output: disabled outer reference expands work_bbox while only enabled layer cuts.
        let l1 = doc.ensure_layer_for_pen(1);
        if let Some(l) = doc.layers.iter_mut().find(|l| l.id == l1) {
            l.params.is_output = true;
            l.params.work_mode = WorkMode::Cut;
        }
        doc.add_entity(
            l1,
            bw_cad::Path2D::ellipse(60.0, 60.0, 15.0, 15.0).unwrap(),
            None,
        );
        let mixed_plan =
            build_cam_plan(&doc, &CheckConfig::default(), &OptimizeConfig::default(), 120.0, 45.0);
        let mixed_bb = mixed_plan.toolpath.work_bbox.expect("mixed work_bbox present");
        assert!((mixed_bb.min_x - 10.0).abs() < 0.2);
        assert!((mixed_bb.max_x - 100.0).abs() < 0.2);
        assert!(mixed_plan
            .toolpath
            .segments
            .iter()
            .all(|s| s.layer_id == l1));
    }

    #[test]
    fn construction_geometry_is_excluded_from_cam_toolpath() {
        let mut doc = Document::new("sketch_construction", 600.0, 400.0);
        let cut_layer = doc.ensure_layer_for_pen(0);
        let engrave_layer = doc.ensure_layer_for_pen(1);
        if let Some(l) = doc.layers.iter_mut().find(|l| l.id == engrave_layer) {
            l.params.work_mode = WorkMode::Engrave;
        }

        // Open construction line on Engrave layer must NEVER trigger OpenContourInEngrave or enter CAM toolpath.
        let constr_id = doc.add_entity(
            engrave_layer,
            Path2D::line(Point2::new(50.0, 100.0), Point2::new(250.0, 100.0)),
            Some("Eixo Simetria".into()),
        );
        if let Some(e) = doc.entity_mut(constr_id) {
            e.is_construction = true;
        }
        let real_id = doc.add_entity(
            cut_layer,
            rect_path(20.0, 20.0, 120.0, 80.0),
            Some("Peca".into()),
        );

        let plan = build_cam_plan(
            &doc,
            &CheckConfig::default(),
            &OptimizeConfig::default(),
            120.0,
            45.0,
        );
        assert_eq!(plan.blocking_error_count, 0);
        assert!(plan.issues.iter().all(|i| i.entity_id != constr_id));
        assert!(plan
            .toolpath
            .segments
            .iter()
            .all(|s| s.entity_id != Some(constr_id)));
        assert!(plan
            .toolpath
            .segments
            .iter()
            .any(|s| s.entity_id == Some(real_id)));
    }

    #[test]
    fn two_opt_savings_metric_is_non_negative() {
        let mut doc = Document::new("savings", 600.0, 400.0);
        let cut_layer = doc.ensure_layer_for_pen(0);
        let coords = [
            (260.0, 260.0),
            (15.0, 15.0),
            (250.0, 250.0),
            (25.0, 25.0),
            (240.0, 240.0),
            (35.0, 35.0),
        ];
        for (x, y) in coords {
            doc.add_entity(cut_layer, rect_path(x, y, x + 5.0, y + 5.0), None);
        }
        let plan_none = build_cam_plan(
            &doc,
            &CheckConfig::default(),
            &OptimizeConfig {
                algorithm: SortAlgorithm::None,
                auto_start_point: false,
                ..Default::default()
            },
            100.0,
            40.0,
        );
        assert_eq!(plan_none.stats.two_opt_savings_pct, 0.0);

        let plan_two_opt = build_cam_plan(
            &doc,
            &CheckConfig::default(),
            &OptimizeConfig {
                algorithm: SortAlgorithm::TwoOpt,
                auto_start_point: true,
                ..Default::default()
            },
            100.0,
            40.0,
        );
        assert!(
            plan_two_opt.stats.two_opt_savings_pct > 25.0,
            "expected > 25% savings, got {}",
            plan_two_opt.stats.two_opt_savings_pct
        );
    }

    #[test]
    fn job_origin_top_left_relativizes_toolpath_and_phsoft34() {
        let mut doc = Document::new("origin_rel", 600.0, 400.0);
        let cut_layer = doc.ensure_layer_for_pen(0);
        doc.add_entity(cut_layer, rect_path(100.0, 50.0, 200.0, 120.0), None);

        let plan = build_cam_plan(
            &doc,
            &CheckConfig::default(),
            &OptimizeConfig::default(),
            100.0,
            40.0,
        );
        let orig = plan.toolpath.job_origin.expect("job_origin must be set");
        assert!((orig.x - 100.0).abs() < 1e-6);
        assert!((orig.y - 50.0).abs() < 1e-6);
        let first = &plan.toolpath.segments[0];
        assert!((first.start.x - 100.0).abs() < 1e-6);
        assert!((first.start.y - 50.0).abs() < 1e-6);

        let compiled = compile_to_phsoft(
            &plan.toolpath,
            &doc.layers,
            WireProfile::PhSoft34,
            FramingMode::RawStream,
        )
        .unwrap();
        // Relativized bbox min is (0, 0) um -> 0xE7 0x03 + 5 zero bytes + 5 zero bytes
        let idx_min = compiled.raw_bytes.windows(2).position(|w| w == [0xE7, 0x03]).unwrap();
        assert_eq!(&compiled.raw_bytes[idx_min + 2..idx_min + 12], &[0u8; 10]);
        let idx_max = compiled.raw_bytes.windows(2).position(|w| w == [0xE7, 0x07]).unwrap();
        let max_x_um = bw_protocol::decode_i32_um([
            compiled.raw_bytes[idx_max + 2],
            compiled.raw_bytes[idx_max + 3],
            compiled.raw_bytes[idx_max + 4],
            compiled.raw_bytes[idx_max + 5],
            compiled.raw_bytes[idx_max + 6],
        ])
        .unwrap();
        let max_y_um = bw_protocol::decode_i32_um([
            compiled.raw_bytes[idx_max + 7],
            compiled.raw_bytes[idx_max + 8],
            compiled.raw_bytes[idx_max + 9],
            compiled.raw_bytes[idx_max + 10],
            compiled.raw_bytes[idx_max + 11],
        ])
        .unwrap();
        assert_eq!(max_x_um, 100_000);
        assert_eq!(max_y_um, 70_000);
    }

    #[test]
    fn phsoft34_matches_workprocess_box_header_laser1_enable_and_moves() {
        let mut doc = Document::new("workprocess_cut", 600.0, 400.0);
        let cut_layer = doc.ensure_layer_for_pen(0);
        if let Some(l) = doc.layers.iter_mut().find(|l| l.id == cut_layer) {
            l.params.work_mode = WorkMode::Cut;
            l.params.use_laser1 = true;
            l.params.laser1_work_power_pct = 100.0;
            l.params.laser1_corner_power_pct = 50.0;
            l.params.speed_mms = 20.0;
        }
        // Small 5x4 mm rectangle triggers compact 2-byte relative opcodes (0xAA / 0xAB).
        doc.add_entity(cut_layer, rect_path(10.0, 20.0, 15.0, 24.0), None);

        let plan = build_cam_plan(
            &doc,
            &CheckConfig::default(),
            &OptimizeConfig::default(),
            100.0,
            40.0,
        );
        assert_eq!(plan.blocking_error_count, 0);
        let compiled = compile_to_phsoft(
            &plan.toolpath,
            &doc.layers,
            WireProfile::PhSoft34,
            FramingMode::RawStream,
        )
        .unwrap();
        let raw = &compiled.raw_bytes;

        // No legacy invalid [0xC0, 0x01] header; begins with LC-980S WorkProcess anchor + init.
        assert!(!raw.starts_with(&[0xC0, 0x01]));
        assert!(raw.starts_with(&[0xD8, 0x12, 0xD8, 0x00]));
        assert!(raw.windows(2).any(|w| w == [0xE7, 0x04]));
        assert!(raw.ends_with(&[0xE7, 0x00, 0xD7]));

        // Laser 1/2 enable + Cut mode (0x00) + pen offset 0x40 + 0xC9 0x02 speed + 0xC6 0x01/0x02;
        // matches `laser02.ud` (no E7 17 before layer 0) and skips per-segment 0xC7..0xCD.
        assert!(!raw.windows(2).any(|w| w == [0xE7, 0x17]));
        assert!(raw.windows(3).any(|w| w == [0xCA, 0x01, 0x00]));
        assert!(raw.windows(3).any(|w| w == [0xCA, 0x01, 0x14]));
        assert!(raw.windows(3).any(|w| w == [0xCA, 0x01, 0x16]));
        assert!(raw.windows(3).any(|w| w == [0xCA, 0x02, 0x40]));
        assert!(raw.windows(2).any(|w| w == [0xC9, 0x02]));
        assert!(raw.windows(4).any(|w| w == [0xC6, 0x02, 0x7F, 0x7F]));
        assert!(!raw.contains(&0xC7));
        assert!(!raw.contains(&0xC8));
        assert!(!raw.contains(&0xCC));
        assert!(!raw.contains(&0xCD));

        // Decode E7 04 dimensions (5000 x 4000 um).
        let idx_box = raw.windows(2).position(|w| w == [0xE7, 0x04]).unwrap();
        assert_eq!(&raw[idx_box + 2..idx_box + 6], &[0x00, 0x01, 0x00, 0x01]);
        let box_w = bw_protocol::decode_i32_um(raw[idx_box + 6..idx_box + 11].try_into().unwrap()).unwrap();
        let box_h = bw_protocol::decode_i32_um(raw[idx_box + 11..idx_box + 16].try_into().unwrap()).unwrap();
        assert_eq!(box_w, 5_000);
        assert_eq!(box_h, 4_000);

        // Expect compact relative cut opcodes for X (0xAA) and Y (0xAB) on 5x4 mm rectangle.
        assert!(raw.contains(&0xAA));
        assert!(raw.contains(&0xAB));
    }

    #[test]
    fn rounded_rectangle_keeps_uniform_speed_and_cuts_x_curves_and_y() {
        let mut doc = Document::new("rounded_cut", 600.0, 400.0);
        let cut_layer = doc.ensure_layer_for_pen(0);
        if let Some(l) = doc.layers.iter_mut().find(|l| l.id == cut_layer) {
            l.params.work_mode = WorkMode::Cut;
            l.params.speed_mms = 25.0;
            l.params.laser1_work_power_pct = 100.0;
            l.params.laser1_corner_power_pct = 100.0;
        }
        doc.add_entity(
            cut_layer,
            Path2D::rectangle(50.0, 40.0, 60.0, 40.0, 8.0).unwrap(),
            None,
        );

        let plan = build_cam_plan(
            &doc,
            &CheckConfig::default(),
            &OptimizeConfig::default(),
            100.0,
            40.0,
        );
        assert_eq!(plan.blocking_error_count, 0);
        // Every Cut move keeps identical speed (no slow-down overrides per segment).
        assert!(plan
            .toolpath
            .segments
            .iter()
            .filter(|s| s.kind == MoveKind::Cut)
            .all(|s| (s.speed_mms - 25.0).abs() < 1e-6));

        let compiled = compile_to_phsoft(
            &plan.toolpath,
            &doc.layers,
            WireProfile::PhSoft34,
            FramingMode::RawStream,
        )
        .unwrap();
        let raw = &compiled.raw_bytes;
        // Only one 0xC9 0x02 speed command for the entire cut (in layer preamble).
        let speed_cmd_count = raw.windows(2).filter(|w| *w == [0xC9, 0x02]).count();
        assert_eq!(speed_cmd_count, 1);
        // Must emit both long straight cut moves (0xA8 for X and Y edges) and curve chords (0xA9).
        assert!(raw.contains(&0xA8));
        assert!(raw.contains(&0xA9));
    }

    #[test]
    fn phsoft34_matches_lc980s_laser02_engrave_and_cut_preambles() {
        let mut doc = Document::new("lc980s_parity", 800.0, 600.0);
        let engrave_layer = doc.ensure_layer_for_pen(0);
        let cut_layer = doc.ensure_layer_for_pen(1);

        if let Some(l) = doc.layers.iter_mut().find(|l| l.id == engrave_layer) {
            l.params.work_mode = WorkMode::Engrave;
            l.params.speed_mms = 500.0;
            l.params.laser1_work_power_pct = 10.0;
            l.params.laser1_corner_power_pct = 10.0;
            l.params.air_blow = false;
        }
        if let Some(l) = doc.layers.iter_mut().find(|l| l.id == cut_layer) {
            l.params.work_mode = WorkMode::Cut;
            l.params.speed_mms = 25.0;
            l.params.laser1_work_power_pct = 100.0;
            l.params.laser1_corner_power_pct = 100.0;
            l.params.air_blow = false;
        }

        doc.add_entity(engrave_layer, rect_path(166.9, 57.8, 222.8, 117.8), None);
        doc.add_entity(cut_layer, rect_path(0.0, 0.0, 348.7, 175.3), None);

        let plan = build_cam_plan(
            &doc,
            &CheckConfig::default(),
            &OptimizeConfig::default(),
            0.0,
            0.0,
        );
        assert_eq!(plan.blocking_error_count, 0);
        let compiled = compile_to_phsoft(
            &plan.toolpath,
            &doc.layers,
            WireProfile::PhSoft34,
            FramingMode::RawStream,
        )
        .unwrap();
        let raw = &compiled.raw_bytes;

        // Exact header E7 12..14 = 1, E7 15..16 = 0, followed by E7 18 and 00 00 then layer 0 Engrave.
        let expected_layer0_prefix = [
            0x00, 0x00, 0xCA, 0x01, 0x01, 0xCA, 0x01, 0x14, 0xCA, 0x01, 0x16, 0xCA, 0x02, 0x40,
            0xCA, 0x01, 0x10, 0xCA, 0x01, 0x12,
        ];
        assert!(raw
            .windows(expected_layer0_prefix.len())
            .any(|w| w == expected_layer0_prefix));

        // Layer transition emits E7 00 followed directly by Cut mode (0x00) with pen 0x41.
        let expected_layer1_prefix = [
            0xE7, 0x00, 0xCA, 0x01, 0x00, 0xCA, 0x01, 0x14, 0xCA, 0x01, 0x16, 0xCA, 0x02, 0x41,
            0xCA, 0x01, 0x10, 0xCA, 0x01, 0x12,
        ];
        assert!(raw
            .windows(expected_layer1_prefix.len())
            .any(|w| w == expected_layer1_prefix));
    }
}
