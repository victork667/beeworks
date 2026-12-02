use crate::commands::{AxisCalibration, AxisCode, FactoryConfig, RegisterReply};
use crate::error::{LaserError, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::collections::HashSet;

/// Extracts printable ASCII bytes in big-endian order while skipping NUL padding bytes.
/// Handles both `0x00003639 -> "69"` and `0x30300000 -> "00"`.
fn extract_be_ascii(val: u32) -> String {
    val.to_be_bytes()
        .into_iter()
        .filter(|&b| b != 0 && (b.is_ascii_graphic() || b == b' '))
        .map(|b| b as char)
        .collect()
}

fn combine_ascii_pair(map: &HashMap<u16, u32>, reg_hi: u16, reg_lo: u16) -> String {
    let mut s = String::new();
    if let Some(&v) = map.get(&reg_hi) {
        s.push_str(&extract_be_ascii(v));
    }
    if let Some(&v) = map.get(&reg_lo) {
        s.push_str(&extract_be_ascii(v));
    }
    s
}

/// Decoded controller identity and licensing metadata matching `ReadCode_CardInfo` in `ParamMgr.dll`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DecodedCardIdentity {
    pub status_mode: Option<i32>,
    pub board_revision_offset: Option<i32>,
    pub board_tag: String,
    pub machine_key: String,
    pub secondary_code: String,
    pub tertiary_code: String,
    pub extended_tag: String,
    pub lock_periods: Option<u32>,
    pub date_code_a: Option<u32>,
    pub date_code_b: Option<u32>,
    pub date_code_c: Option<u32>,
}

impl DecodedCardIdentity {
    /// Decodes a set of register replies into structured identity fields.
    pub fn from_replies(replies: &[RegisterReply]) -> Self {
        let map: HashMap<u16, u32> = replies.iter().map(|r| (r.register, r.raw_u32)).collect();

        let status_mode = map.get(&0x0307).map(|&v| v as i32 - 2000);
        let board_revision_offset = map.get(&0x01E5).map(|&v| v as i32 - 575);
        let board_tag = combine_ascii_pair(&map, 0x01BA, 0x01BB);
        let machine_key = combine_ascii_pair(&map, 0x0183, 0x0184);
        let secondary_code = combine_ascii_pair(&map, 0x0185, 0x0186);
        let tertiary_code = combine_ascii_pair(&map, 0x0187, 0x0188);
        let extended_tag = combine_ascii_pair(&map, 0x01E1, 0x01E2);
        let lock_periods = map.get(&0x0189).map(|&v| v.min(10));

        Self {
            status_mode,
            board_revision_offset,
            board_tag,
            machine_key,
            secondary_code,
            tertiary_code,
            extended_tag,
            lock_periods,
            date_code_a: map.get(&0x01C0).copied(),
            date_code_b: map.get(&0x01C1).copied(),
            date_code_c: map.get(&0x0181).copied(),
        }
    }
}

/// Real-time positional and status telemetry scaled to millimeters (`µm / 1000.0`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LiveTelemetry {
    pub status_flags: Option<u32>,
    pub head_x_mm: Option<f64>,
    pub head_y_mm: Option<f64>,
    pub origin_x_mm: Option<f64>,
    pub origin_y_mm: Option<f64>,
    pub work_area_x_mm: Option<f64>,
    pub work_area_y_mm: Option<f64>,
    pub raw_status_0202: Option<u32>,
    pub raw_status_0203: Option<u32>,
    pub raw_status_0204: Option<u32>,
    pub raw_0208: Option<u32>,
    pub raw_0211: Option<u32>,
}

impl LiveTelemetry {
    /// Decodes a set of register replies into millimeter-scaled live telemetry.
    pub fn from_replies(replies: &[RegisterReply]) -> Self {
        let map: HashMap<u16, u32> = replies.iter().map(|r| (r.register, r.raw_u32)).collect();
        let um_i32_to_mm = |reg: u16| map.get(&reg).map(|&v| (v as i32) as f64 / 1000.0);
        let um_u32_to_mm = |reg: u16| map.get(&reg).map(|&v| v as f64 / 1000.0);

        Self {
            status_flags: map.get(&0x0200).copied(),
            head_x_mm: um_i32_to_mm(0x0223),
            head_y_mm: um_i32_to_mm(0x0233),
            origin_x_mm: um_i32_to_mm(0x0221),
            origin_y_mm: um_i32_to_mm(0x0231),
            work_area_x_mm: um_u32_to_mm(0x0026),
            work_area_y_mm: um_u32_to_mm(0x0036),
            raw_status_0202: map.get(&0x0202).copied(),
            raw_status_0203: map.get(&0x0203).copied(),
            raw_status_0204: map.get(&0x0204).copied(),
            raw_0208: map.get(&0x0208).copied(),
            raw_0211: map.get(&0x0211).copied(),
        }
    }
}

/// Speed-dependent backlash compensation entry (`APP_DLG_R_LEN`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BacklashEntry {
    pub speed_mms: f64,
    pub backlash_mm: f64,
}

/// Small circle diameter speed limit entry (`APP_DLG_LIMIT_SPEED`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SmallCircleSpeedLimit {
    pub max_diameter_mm: f64,
    pub max_speed_mms: f64,
}

fn ensure_positive_finite(name: &str, val: f64) -> Result<()> {
    if !val.is_finite() || val <= 0.0 {
        return Err(LaserError::InvalidParameter(format!(
            "{name} ({val}) must be a finite positive number"
        )));
    }
    Ok(())
}

/// LaserSoft pulse equivalent calibration formula (`APP_DLG_CAL_PLUSE`):
/// `new_pulse_um = current_pulse_um * (measured_length_mm / expected_length_mm)`.
pub fn calc_pulse_unit_um(
    current_pulse_um: f64,
    expected_length_mm: f64,
    measured_length_mm: f64,
) -> Result<f64> {
    ensure_positive_finite("current_pulse_um", current_pulse_um)?;
    ensure_positive_finite("expected_length_mm", expected_length_mm)?;
    ensure_positive_finite("measured_length_mm", measured_length_mm)?;
    Ok(current_pulse_um * (measured_length_mm / expected_length_mm))
}

/// LaserSoft rotary pulses-per-round formula (`APP_DLG_CAL_ROUND`):
/// `pulses_per_round = driver_microsteps * (driven_gear_teeth / motor_gear_teeth)`.
pub fn calc_rotary_pulses_per_round(
    driver_microsteps: u32,
    driven_gear_teeth: f64,
    motor_gear_teeth: f64,
) -> Result<f64> {
    if driver_microsteps == 0 {
        return Err(LaserError::InvalidParameter(
            "driver_microsteps must be > 0".to_string(),
        ));
    }
    ensure_positive_finite("driven_gear_teeth", driven_gear_teeth)?;
    ensure_positive_finite("motor_gear_teeth", motor_gear_teeth)?;
    Ok(driver_microsteps as f64 * (driven_gear_teeth / motor_gear_teeth))
}

/// LaserSoft rotary pulse unit (`µm/pulse`) from circumference (`APP_DLG_DIAMETER`):
/// `pulse_unit_um = (PI * workpiece_diameter_mm * 1000.0) / pulses_per_round`.
pub fn calc_rotary_pulse_unit_um(
    pulses_per_round: f64,
    workpiece_diameter_mm: f64,
) -> Result<f64> {
    ensure_positive_finite("pulses_per_round", pulses_per_round)?;
    ensure_positive_finite("workpiece_diameter_mm", workpiece_diameter_mm)?;
    Ok((std::f64::consts::PI * workpiece_diameter_mm * 1000.0) / pulses_per_round)
}

/// Validates axis calibration bounds matching `APP_DLG_AXIS_INFO`.
pub fn validate_axis_calibration(axis: &AxisCalibration) -> Result<()> {
    ensure_positive_finite("pulse_unit_um", axis.pulse_unit_um)?;
    ensure_positive_finite("range_mm", axis.range_mm)?;
    ensure_positive_finite("max_start_speed_mms", axis.max_start_speed_mms)?;
    ensure_positive_finite("max_speed_mms", axis.max_speed_mms)?;
    ensure_positive_finite("max_acc_mms2", axis.max_acc_mms2)?;
    ensure_positive_finite("key_move_speed_mms", axis.key_move_speed_mms)?;
    if !axis.limit_offset_mm.is_finite() {
        return Err(LaserError::InvalidParameter(
            "limit_offset_mm must be finite".to_string(),
        ));
    }
    if axis.max_speed_mms < axis.max_start_speed_mms {
        return Err(LaserError::InvalidParameter(format!(
            "axis {:?}: max_speed_mms ({}) cannot be less than max_start_speed_mms ({})",
            axis.axis, axis.max_speed_mms, axis.max_start_speed_mms
        )));
    }
    if axis.key_move_speed_mms > axis.max_speed_mms {
        return Err(LaserError::InvalidParameter(format!(
            "axis {:?}: key_move_speed_mms ({}) cannot exceed max_speed_mms ({})",
            axis.axis, axis.key_move_speed_mms, axis.max_speed_mms
        )));
    }
    Ok(())
}

/// Validates factory laser/IO/axis configuration matching `APP_DLG_SYSTEM_SETTING_FACTORY`.
pub fn validate_factory_config(cfg: &FactoryConfig) -> Result<()> {
    if !(1_000..=100_000).contains(&cfg.laser_freq_hz) {
        return Err(LaserError::InvalidParameter(format!(
            "laser_freq_hz ({}) must be within 1000..=100000 Hz",
            cfg.laser_freq_hz
        )));
    }
    if !(0.0..=100.0).contains(&cfg.laser_max_power_pct) || cfg.laser_max_power_pct.is_nan() {
        return Err(LaserError::InvalidParameter(format!(
            "laser_max_power_pct ({}) must be within 0.0..=100.0",
            cfg.laser_max_power_pct
        )));
    }
    let mut seen: HashSet<u8> = HashSet::new();
    for axis in &cfg.axes {
        let key = match axis.axis {
            AxisCode::X => 0,
            AxisCode::Y => 1,
            AxisCode::Z => 2,
            AxisCode::U => 3,
        };
        if !seen.insert(key) {
            return Err(LaserError::InvalidParameter(format!(
                "duplicate axis configuration for {:?}",
                axis.axis
            )));
        }
        validate_axis_calibration(axis)?;
    }
    Ok(())
}
