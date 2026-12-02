use crate::toolpath::{simulate_toolpath, MoveKind, SimulationStats, ToolpathProgram};
use bw_cad::{BBox2, Layer};
use bw_protocol::{
    encode_i32_um, encode_power_pct, encode_u32_5byte, FramingMode, LaserError, TransportPacket,
    WireProfile, DEFAULT_CHUNK_SIZE,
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

    let mut raw = Vec::with_capacity(64 + program.segments.len() * 14);
    // Job start marker.
    raw.extend_from_slice(&[0xC0, 0x01]);

    let origin = program.job_origin.unwrap_or_else(|| bw_cad::Point2::new(0.0, 0.0));

    // Envelope framing bounding box relativized to `job_origin` (covers all visible entities, including Saída = OFF).
    if let Some(bb) = program.work_bbox {
        let min_x = mm_to_um_i32(bb.min_x - origin.x)?;
        let min_y = mm_to_um_i32(bb.min_y - origin.y)?;
        let max_x = mm_to_um_i32(bb.max_x - origin.x)?;
        let max_y = mm_to_um_i32(bb.max_y - origin.y)?;
        raw.extend_from_slice(&[0xE7, 0x03]);
        raw.extend_from_slice(&encode_i32_um(min_x));
        raw.extend_from_slice(&encode_i32_um(min_y));
        raw.extend_from_slice(&[0xE7, 0x07]);
        raw.extend_from_slice(&encode_i32_um(max_x));
        raw.extend_from_slice(&encode_i32_um(max_y));
    }

    // Layer speed/power preamble for active layers (omitted for area-only framing jobs).
    if has_active_work {
        for layer in layers.iter().filter(|l| l.params.is_output) {
            layer.params.validate(false)?;
            raw.push(0xC6);
            raw.push(layer.params.pen_index & 0x7F);
            let speed_um_s = (layer.params.speed_mms * 1000.0).round().max(1.0) as u32;
            raw.extend_from_slice(&encode_u32_5byte(speed_um_s));
            raw.extend_from_slice(&encode_power_pct(layer.params.laser1_work_power_pct)?);
            raw.extend_from_slice(&encode_power_pct(layer.params.laser1_corner_power_pct)?);
        }
    }

    let mut cur_speed_um_s: Option<u32> = None;
    let mut cur_power_x10: Option<u16> = None;
    let mut cur_pos: Option<(i32, i32)> = None;

    for seg in &program.segments {
        let sx = mm_to_um_i32(seg.start.x - origin.x)?;
        let sy = mm_to_um_i32(seg.start.y - origin.y)?;
        let ex = mm_to_um_i32(seg.end.x - origin.x)?;
        let ey = mm_to_um_i32(seg.end.y - origin.y)?;

        if cur_pos != Some((sx, sy)) {
            raw.push(0x88);
            raw.extend_from_slice(&encode_i32_um(sx));
            raw.extend_from_slice(&encode_i32_um(sy));
            cur_pos = Some((sx, sy));
        }

        if seg.kind == MoveKind::Rapid {
            if cur_pos != Some((ex, ey)) {
                raw.push(0x88);
                raw.extend_from_slice(&encode_i32_um(ex));
                raw.extend_from_slice(&encode_i32_um(ey));
                cur_pos = Some((ex, ey));
            }
            continue;
        }

        let target_speed = (seg.speed_mms.max(0.1) * 1000.0).round() as u32;
        if cur_speed_um_s != Some(target_speed) {
            raw.push(0xC9);
            raw.extend_from_slice(&encode_u32_5byte(target_speed));
            cur_speed_um_s = Some(target_speed);
        }

        let target_power_x10 = (seg.power_pct.clamp(0.0, 100.0) * 10.0).round() as u16;
        if cur_power_x10 != Some(target_power_x10) {
            raw.push(0xC7);
            raw.extend_from_slice(&encode_power_pct(seg.power_pct.clamp(0.0, 100.0))?);
            cur_power_x10 = Some(target_power_x10);
        }

        raw.push(0xA8);
        raw.extend_from_slice(&encode_i32_um(ex));
        raw.extend_from_slice(&encode_i32_um(ey));
        cur_pos = Some((ex, ey));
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
