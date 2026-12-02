use bw_cad::{BBox2, Point2};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MoveKind {
    Rapid,
    Cut,
    Engrave,
    LeadIn,
    LeadOut,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolpathSegment {
    pub kind: MoveKind,
    pub layer_id: u32,
    pub entity_id: Option<u64>,
    pub start: Point2,
    pub end: Point2,
    pub speed_mms: f64,
    pub power_pct: f32,
    pub nesting_depth: usize,
}

impl ToolpathSegment {
    #[inline]
    pub fn length_mm(&self) -> f64 {
        self.start.distance_to(self.end)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolpathProgram {
    pub name: String,
    pub segments: Vec<ToolpathSegment>,
    pub rapid_speed_mms: f64,
    pub corner_overhead_s: f64,
    #[serde(default)]
    pub work_bbox: Option<BBox2>,
    #[serde(default)]
    pub job_origin: Option<Point2>,
}

impl Default for ToolpathProgram {
    fn default() -> Self {
        Self {
            name: "BeeWorksJob".to_string(),
            segments: Vec::new(),
            rapid_speed_mms: 300.0,
            corner_overhead_s: 0.008,
            work_bbox: None,
            job_origin: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct SimulationStats {
    pub total_cut_mm: f64,
    pub total_engrave_mm: f64,
    pub total_lead_mm: f64,
    pub total_rapid_mm: f64,
    pub estimated_cut_time_s: f64,
    pub estimated_engrave_time_s: f64,
    pub estimated_rapid_time_s: f64,
    pub estimated_total_time_s: f64,
    pub segment_count: usize,
    pub rapid_jump_count: usize,
    #[serde(default)]
    pub two_opt_savings_pct: f64,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct CostEstimate {
    pub machine_cost: f64,
    pub material_cost: f64,
    pub total_cost: f64,
}

fn dir_cos(a: &ToolpathSegment, b: &ToolpathSegment) -> f64 {
    let ax = a.end.x - a.start.x;
    let ay = a.end.y - a.start.y;
    let bx = b.end.x - b.start.x;
    let by = b.end.y - b.start.y;
    let la = (ax * ax + ay * ay).sqrt();
    let lb = (bx * bx + by * by).sqrt();
    if la <= 1e-9 || lb <= 1e-9 {
        return 1.0;
    }
    ((ax * bx + ay * by) / (la * lb)).clamp(-1.0, 1.0)
}

/// Simulates travel/cut distances and machine time using per-segment feeds and sharp-corner overhead.
pub fn simulate_toolpath(program: &ToolpathProgram) -> SimulationStats {
    let mut stats = SimulationStats {
        segment_count: program.segments.len(),
        ..Default::default()
    };

    let rapid_speed = program.rapid_speed_mms.max(1.0);
    let mut prev_active: Option<&ToolpathSegment> = None;

    for seg in &program.segments {
        let len = seg.length_mm();
        let speed = seg.speed_mms.max(0.1);
        match seg.kind {
            MoveKind::Rapid => {
                if len > 1e-6 {
                    stats.rapid_jump_count += 1;
                    stats.total_rapid_mm += len;
                    stats.estimated_rapid_time_s += len / rapid_speed;
                }
                prev_active = None;
            }
            MoveKind::Cut => {
                stats.total_cut_mm += len;
                stats.estimated_cut_time_s += len / speed;
                if let Some(prev) = prev_active {
                    if dir_cos(prev, seg) < 0.96 {
                        stats.estimated_cut_time_s += program.corner_overhead_s;
                    }
                }
                prev_active = Some(seg);
            }
            MoveKind::LeadIn | MoveKind::LeadOut => {
                stats.total_lead_mm += len;
                stats.estimated_cut_time_s += len / speed;
                prev_active = Some(seg);
            }
            MoveKind::Engrave => {
                stats.total_engrave_mm += len;
                stats.estimated_engrave_time_s += len / speed;
                if let Some(prev) = prev_active {
                    if dir_cos(prev, seg) < 0.96 {
                        stats.estimated_engrave_time_s += program.corner_overhead_s * 0.5;
                    }
                }
                prev_active = Some(seg);
            }
        }
    }

    stats.estimated_total_time_s =
        stats.estimated_cut_time_s + stats.estimated_engrave_time_s + stats.estimated_rapid_time_s;
    stats
}

/// Estimates machine time cost + material cost for laser quoting.
pub fn estimate_job_cost(
    stats: &SimulationStats,
    machine_hourly_rate: f64,
    material_area_mm2: f64,
    material_cost_per_m2: f64,
) -> CostEstimate {
    let hours = stats.estimated_total_time_s / 3600.0;
    let machine_cost = hours * machine_hourly_rate.max(0.0);
    let area_m2 = (material_area_mm2.max(0.0)) / 1_000_000.0;
    let material_cost = area_m2 * material_cost_per_m2.max(0.0);
    CostEstimate {
        machine_cost,
        material_cost,
        total_cost: machine_cost + material_cost,
    }
}
