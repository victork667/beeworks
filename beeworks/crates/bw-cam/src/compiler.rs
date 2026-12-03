use crate::toolpath::{simulate_toolpath, MoveKind, SimulationStats, ToolpathProgram};
use bw_cad::{BBox2, Layer, Point2};
use bw_protocol::{
    encode_i32_um, encode_power_pct, encode_u14, encode_u32_5byte, FramingMode, LaserError,
    LayerParams, TransportPacket, WireProfile, WorkMode, DEFAULT_CHUNK_SIZE,
};
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum CamError {
    #[error("empty toolpath: no cut or engrave segments enabled for output")]
    EmptyToolpath,

    #[error("blocking geometry issues ({0}) prevent compilation")]
    BlockingGeometryIssues(usize),

    #[error("coordinate {0:.3} mm exceeds controller i32 micrometer range")]
    CoordinateOverflow(f64),

    #[error("protocol encoding error: {0}")]
    Protocol(#[from] LaserError),
}

pub type Result<T> = std::result::Result<T, CamError>;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CompiledJob {
    pub profile: WireProfile,
    pub raw_bytes: Vec<u8>,
    pub packets: Vec<Vec<u8>>,
    pub stats: SimulationStats,
    pub work_bbox: Option<BBox2>,
}

fn mm_to_um_i32(val_mm: f64) -> Result<i32> {
    if !val_mm.is_finite() {
        return Err(CamError::CoordinateOverflow(val_mm));
    }
    let um = (val_mm * 1000.0).round();
    if um < (i32::MIN as f64) || um > (i32::MAX as f64) {
        return Err(CamError::CoordinateOverflow(val_mm));
    }
    Ok(um as i32)
}

#[inline]
fn encode_i14(val: i32) -> [u8; 2] {
    [((val >> 7) & 0x7F) as u8, (val & 0x7F) as u8]
}

#[inline]
fn power_pct_to_u14(pct: f32) -> Result<(u16, [u8; 2])> {
    let clamped = pct.clamp(0.0, 100.0);
    let bytes = encode_power_pct(clamped)?;
    let val = (((bytes[0] as u16) << 7) | (bytes[1] as u16)) & 0x3FFF;
    Ok((val, bytes))
}

fn emit_job_header(raw: &mut Vec<u8>, origin: Point2, bbox: Option<BBox2>) -> Result<()> {
    // Anchor corner = 0x12 + init marker 0x00 (`D8 12 D8 00`), matching real `LC-980S` `laser02.ud`.
    raw.extend_from_slice(&[0xD8, 0x12, 0xD8, 0x00]);
    raw.extend_from_slice(&[0xE7, 0x06]);
    raw.extend_from_slice(&encode_i32_um(0));
    raw.extend_from_slice(&encode_i32_um(0));
    raw.extend_from_slice(&[0xE7, 0x10]);
    raw.extend_from_slice(&encode_i32_um(0));

    if let Some(bb) = bbox {
        let min_x = mm_to_um_i32(bb.min_x - origin.x)?;
        let min_y = mm_to_um_i32(bb.min_y - origin.y)?;
        let max_x = mm_to_um_i32(bb.max_x - origin.x)?;
        let max_y = mm_to_um_i32(bb.max_y - origin.y)?;
        let width_um = max_x.saturating_sub(min_x).max(0);
        let height_um = max_y.saturating_sub(min_y).max(0);

        raw.extend_from_slice(&[0xE7, 0x09]);
        raw.extend_from_slice(&encode_i32_um(mm_to_um_i32(origin.x)?));
        raw.extend_from_slice(&encode_i32_um(mm_to_um_i32(origin.y)?));
        raw.extend_from_slice(&[0xE7, 0x03]);
        raw.extend_from_slice(&encode_i32_um(min_x));
        raw.extend_from_slice(&encode_i32_um(min_y));
        raw.extend_from_slice(&[0xE7, 0x07]);
        raw.extend_from_slice(&encode_i32_um(max_x));
        raw.extend_from_slice(&encode_i32_um(max_y));
        raw.extend_from_slice(&[0xE7, 0x11]);
        raw.extend_from_slice(&encode_i32_um(0));
        raw.extend_from_slice(&[0xE7, 0x04]);
        raw.extend_from_slice(&encode_u14(1)?);
        raw.extend_from_slice(&encode_u14(1)?);
        raw.extend_from_slice(&encode_i32_um(width_um));
        raw.extend_from_slice(&encode_i32_um(height_um));
        for (tag, val) in [(0x12u8, 1), (0x13, 1), (0x14, 1), (0x15, 0), (0x16, 0)] {
            raw.extend_from_slice(&[0xE7, tag]);
            raw.extend_from_slice(&encode_i32_um(val));
        }
        raw.extend_from_slice(&[0xE7, 0x18]);
        raw.extend_from_slice(&encode_i32_um(0));
        raw.extend_from_slice(&encode_i32_um(0));
        raw.extend_from_slice(&[0x00, 0x00]);
    }

    Ok(())
}

fn emit_layer_preamble(raw: &mut Vec<u8>, params: &LayerParams) -> Result<()> {
    params.validate(false)?;

    let mode_byte = match params.work_mode {
        WorkMode::Cut => 0x00,
        WorkMode::Engrave | WorkMode::EngraveThenCut => 0x01,
        WorkMode::Hole => 0x02,
        WorkMode::CenterHole => 0x04,
    };
    raw.extend_from_slice(&[0xCA, 0x01, mode_byte]);
    raw.extend_from_slice(&[0xCA, 0x01, if params.use_laser1 { 0x14 } else { 0x15 }]);
    let laser2_enable_byte = if params.use_laser2 || params.laser2_work_power_pct < 0.01 {
        0x16
    } else {
        0x17
    };
    raw.extend_from_slice(&[0xCA, 0x01, laser2_enable_byte]);
    raw.extend_from_slice(&[0xCA, 0x02, ((params.pen_index as u16 + 0x40) % 0x7F) as u8]);
    raw.extend_from_slice(&[0xCA, 0x01, 0x10]);
    raw.extend_from_slice(&[0xCA, 0x01, if params.air_blow { 0x13 } else { 0x12 }]);

    let speed_um_s = (params.speed_mms * 1000.0).round().max(1.0) as u32;
    raw.extend_from_slice(&[0xC9, 0x02]);
    raw.extend_from_slice(&encode_u32_5byte(speed_um_s));

    if !params.use_laser1 || params.laser1_work_power_pct < 0.01 {
        raw.extend_from_slice(&[0xC6, 0x00, 0x00, 0x00]);
    } else {
        raw.extend_from_slice(&[0xC6, 0x01]);
        raw.extend_from_slice(&encode_power_pct(params.laser1_corner_power_pct)?);
        raw.extend_from_slice(&[0xC6, 0x02]);
        raw.extend_from_slice(&encode_power_pct(params.laser1_work_power_pct)?);
    }

    if !params.use_laser2 || params.laser2_work_power_pct < 0.01 {
        raw.extend_from_slice(&[0xC5, 0x00, 0x00, 0x00]);
    } else {
        raw.extend_from_slice(&[0xC5, 0x01]);
        raw.extend_from_slice(&encode_power_pct(params.laser2_corner_power_pct)?);
        raw.extend_from_slice(&[0xC5, 0x02]);
        raw.extend_from_slice(&encode_power_pct(params.laser2_work_power_pct)?);
    }

    let on_delay_us = (params.laser_on_delay_ms * 1000.0).round().max(0.0) as i32;
    let off_delay_us = (params.laser_off_delay_ms * 1000.0).round().max(0.0) as i32;
    raw.extend_from_slice(&[0xC6, 0x12]);
    raw.extend_from_slice(&encode_i32_um(on_delay_us));
    raw.extend_from_slice(&[0xC6, 0x13]);
    raw.extend_from_slice(&encode_i32_um(off_delay_us));

    Ok(())
}

fn emit_motion(
    raw: &mut Vec<u8>,
    is_cut: bool,
    target_x_um: i32,
    target_y_um: i32,
    cur_pos: &mut Option<(i32, i32)>,
) {
    let base_op = if is_cut { 0xA8u8 } else { 0x88u8 };
    if let Some((px, py)) = *cur_pos {
        let dx = target_x_um.saturating_sub(px);
        let dy = target_y_um.saturating_sub(py);
        if dx == 0 && dy == 0 {
            return;
        }
        if dx.abs() <= 0x1FFF && dy.abs() <= 0x1FFF {
            if dy == 0 {
                raw.push(base_op | 0x02);
                raw.extend_from_slice(&encode_i14(dx));
            } else if dx == 0 {
                raw.push(base_op | 0x03);
                raw.extend_from_slice(&encode_i14(dy));
            } else {
                raw.push(base_op | 0x01);
                raw.extend_from_slice(&encode_i14(dx));
                raw.extend_from_slice(&encode_i14(dy));
            }
            *cur_pos = Some((target_x_um, target_y_um));
            return;
        }
    }

    raw.push(base_op);
    raw.extend_from_slice(&encode_i32_um(target_x_um));
    raw.extend_from_slice(&encode_i32_um(target_y_um));
    *cur_pos = Some((target_x_um, target_y_um));
}

/// Compiles a `ToolpathProgram` into 7-bit `PhSoft` protocol payloads and wire packets (<= 1024 B/chunk).
pub fn compile_to_phsoft(
    program: &ToolpathProgram,
    layers: &[Layer],
    profile: WireProfile,
    framing: FramingMode,
) -> Result<CompiledJob> {
    let has_active_work = program
        .segments
        .iter()
        .any(|s| s.kind != MoveKind::Rapid && s.length_mm() > 1e-6);
    if !has_active_work && program.work_bbox.is_none() {
        return Err(CamError::EmptyToolpath);
    }

    let mut raw = Vec::with_capacity(128 + program.segments.len() * 14);
    let origin = program.job_origin.unwrap_or_else(|| Point2::new(0.0, 0.0));
    let header_bbox = program.work_bbox.or_else(|| {
        let pts: Vec<Point2> = program.segments.iter().flat_map(|s| [s.start, s.end]).collect();
        BBox2::from_points(&pts)
    });

    emit_job_header(&mut raw, origin, header_bbox)?;

    if has_active_work {
        let mut cur_layer_id: Option<u32> = None;
        let mut cur_speed_um_s: Option<u32> = None;
        let mut cur_power_pair: Option<(u16, u16)> = None;
        let mut cur_pos: Option<(i32, i32)> = None;

        for seg in &program.segments {
            let layer_params = layers.iter().find(|l| l.id == seg.layer_id).map(|l| &l.params);

            if cur_layer_id != Some(seg.layer_id) {
                if cur_layer_id.is_some() {
                    raw.extend_from_slice(&[0xE7, 0x00]);
                }
                if let Some(params) = layer_params {
                    emit_layer_preamble(&mut raw, params)?;
                    let layer_speed = (params.speed_mms * 1000.0).round().max(1.0) as u32;
                    cur_speed_um_s = Some(layer_speed);
                } else {
                    let fallback = LayerParams {
                        pen_index: seg.layer_id as u8,
                        work_mode: if seg.kind == MoveKind::Engrave {
                            WorkMode::Engrave
                        } else {
                            WorkMode::Cut
                        },
                        is_output: true,
                        air_blow: true,
                        use_laser1: true,
                        use_laser2: false,
                        speed_mms: seg.speed_mms.max(0.1),
                        laser1_work_power_pct: seg.power_pct.clamp(0.0, 100.0),
                        laser1_corner_power_pct: seg.power_pct.clamp(0.0, 100.0),
                        laser2_work_power_pct: 0.0,
                        laser2_corner_power_pct: 0.0,
                        overlap_mm: 0.0,
                        laser_on_delay_ms: 0.0,
                        laser_off_delay_ms: 0.0,
                        scan_gap_mm: 0.1,
                        engrave_direction: bw_protocol::EngraveDirection::XSwing,
                    };
                    emit_layer_preamble(&mut raw, &fallback)?;
                    cur_speed_um_s = Some((fallback.speed_mms * 1000.0).round().max(1.0) as u32);
                }
                cur_layer_id = Some(seg.layer_id);
                cur_power_pair = None;
            }

            let sx = mm_to_um_i32(seg.start.x - origin.x)?;
            let sy = mm_to_um_i32(seg.start.y - origin.y)?;
            let ex = mm_to_um_i32(seg.end.x - origin.x)?;
            let ey = mm_to_um_i32(seg.end.y - origin.y)?;

            if cur_pos != Some((sx, sy)) {
                emit_motion(&mut raw, false, sx, sy, &mut cur_pos);
            }

            if seg.kind == MoveKind::Rapid {
                emit_motion(&mut raw, false, ex, ey, &mut cur_pos);
                continue;
            }

            if cur_pos == Some((ex, ey)) {
                continue;
            }

            let target_speed = (seg.speed_mms.max(0.1) * 1000.0).round() as u32;
            if cur_speed_um_s != Some(target_speed) {
                raw.extend_from_slice(&[0xC9, 0x02]);
                raw.extend_from_slice(&encode_u32_5byte(target_speed));
                cur_speed_um_s = Some(target_speed);
            }

            // `WorkProcess.dll::0x10003c75` skips per-segment 0xC7..0xCD for vector Cut/Lead moves
            // (using layer preamble 0xC6 0x01/0x02) and only emits them when Engrave power varies.
            if seg.kind == MoveKind::Engrave {
                let work_pct = seg.power_pct.clamp(0.0, 100.0);
                let layer_work = layer_params
                    .map(|p| p.laser1_work_power_pct.clamp(0.0, 100.0))
                    .unwrap_or(work_pct);
                if (work_pct - layer_work).abs() > 0.1 || cur_power_pair.is_some() {
                    let corner_pct = layer_params
                        .map(|p| p.laser1_corner_power_pct.min(work_pct))
                        .unwrap_or(work_pct);
                    let (min_p, min_bytes) = power_pct_to_u14(corner_pct)?;
                    let (max_p, max_bytes) = power_pct_to_u14(work_pct)?;
                    if cur_power_pair != Some((min_p, max_p)) {
                        raw.push(0xC7);
                        raw.extend_from_slice(&min_bytes);
                        raw.push(0xC8);
                        raw.extend_from_slice(&max_bytes);
                        raw.push(0xCC);
                        raw.extend_from_slice(&min_bytes);
                        raw.push(0xCD);
                        raw.extend_from_slice(&max_bytes);
                        cur_power_pair = Some((min_p, max_p));
                    }
                }
            }

            emit_motion(&mut raw, true, ex, ey, &mut cur_pos);
        }
    }

    // End of job marker matching `WorkProcess.dll` (`0xE7 0x00` followed by `0xD7`).
    raw.extend_from_slice(&[0xE7, 0x00, 0xD7]);

    let chunk_cap = match framing {
        FramingMode::RawStream => DEFAULT_CHUNK_SIZE,
        FramingMode::Checksum16Header => DEFAULT_CHUNK_SIZE.saturating_sub(2),
    };

    let packets = raw
        .chunks(chunk_cap)
        .map(|chunk| match framing {
            FramingMode::RawStream => profile.encode_payload(chunk),
            FramingMode::Checksum16Header => {
                TransportPacket::from_payload(chunk.to_vec()).to_wire_bytes(profile)
            }
        })
        .collect();

    Ok(CompiledJob {
        profile,
        raw_bytes: raw,
        packets,
        stats: simulate_toolpath(program),
        work_bbox: program.work_bbox,
    })
}
