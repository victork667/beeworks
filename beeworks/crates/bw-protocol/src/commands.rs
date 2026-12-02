use crate::encoding::{
    decode_u14, decode_u32_5byte, encode_i32_um, encode_power_pct, encode_u14, encode_u32_5byte,
};
use crate::error::{LaserError, Result};
use crate::registers::{encode_write_register, encode_write_registers};
use serde::{Deserialize, Serialize};

/// Register maps extracted from `ParamMgr.dll`.
pub mod regs {
    /// `ParamMgr_GetDeviceStatus` registers.
    pub const STATUS_REGS: &[u16] = &[0x0200, 0x0201, 0x0202, 0x0203, 0x0204];

    /// `ReadCode_CardInfo` registers.
    pub const CARD_INFO_REGS: &[u16] = &[
        0x01E5, 0x01BA, 0x01BB, 0x0183, 0x0184, 0x0185, 0x0186, 0x01E1, 0x01E2, 0x01C0, 0x01C1,
        0x0189, 0x0187, 0x0188, 0x0181, 0x017F,
    ];

    /// `ReadCode_CardState` registers.
    pub const CARD_STATE_REGS: &[u16] = &[
        0x028C, 0x028D, 0x0281, 0x0280, 0x028B, 0x0282, 0x0283, 0x0284, 0x0285, 0x0288, 0x0287,
        0x0286, 0x028A, 0x01E1, 0x01E2,
    ];
}

/// Decoded 9-byte controller register reply (`DA 01 <reg_hi7> <reg_lo7> <5-byte u32>`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegisterReply {
    pub register: u16,
    pub raw_u32: u32,
    pub raw_bytes: [u8; 5],
}

/// Encodes a single `0xDA 0x00 <reg_hi7> <reg_lo7>` register read command.
pub fn encode_read_register(reg: u16) -> Result<[u8; 4]> {
    let [hi, lo] = encode_u14(reg)?;
    Ok([0xDA, 0x00, hi, lo])
}

/// Encodes a sequence of register read commands into a single buffer.
pub fn encode_read_registers(regs: &[u16]) -> Result<Vec<u8>> {
    let mut out = Vec::with_capacity(regs.len() * 4);
    for &reg in regs {
        out.extend_from_slice(&encode_read_register(reg)?);
    }
    Ok(out)
}

/// Scans decoded protocol bytes for 9-byte `0xDA 0x01` register reply frames.
pub fn decode_register_replies(decoded: &[u8]) -> Result<Vec<RegisterReply>> {
    let mut out = Vec::new();
    let mut i = 0usize;
    while i + 9 <= decoded.len() {
        if decoded[i] == 0xDA && decoded[i + 1] == 0x01 {
            let reg = decode_u14([decoded[i + 2], decoded[i + 3]])?;
            let raw_bytes: [u8; 5] = [
                decoded[i + 4],
                decoded[i + 5],
                decoded[i + 6],
                decoded[i + 7],
                decoded[i + 8],
            ];
            let raw_u32 = decode_u32_5byte(raw_bytes)?;
            out.push(RegisterReply {
                register: reg,
                raw_u32,
                raw_bytes,
            });
            i += 9;
        } else {
            i += 1;
        }
    }
    if out.is_empty() && !decoded.is_empty() {
        return Err(LaserError::Transmission(format!(
            "no valid DA 01 register reply found in {} decoded bytes",
            decoded.len()
        )));
    }
    Ok(out)
}

/// Hardware metadata reported by `ReadCode_CardInfo` (`APP_DLG_DEVICE_INFO`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardInfo {
    pub motherboard_model: String,
    pub serial_number: String,
    pub machine_number: String,
    pub firmware_version: String,
}

/// Real-time execution state reported by the controller.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WorkState {
    Idle,
    Running,
    Paused,
    Homing,
    Alarm,
    Unknown(u8),
}

/// Live telemetry and accumulated counters from `ReadCode_CardState`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CardState {
    pub work_state: WorkState,
    pub head_x_mm: f64,
    pub head_y_mm: f64,
    pub accumulated_work_sec: u64,
    pub accumulated_laser_sec: u64,
    pub last_work_sec: u32,
    pub total_travel_x_m: f64,
    pub total_travel_y_m: f64,
    pub work_counts: u64,
    pub completed_counts: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AxisCode {
    X,
    Y,
    Z,
    U,
}

impl AxisCode {
    #[inline]
    pub fn as_byte(self) -> u8 {
        match self {
            AxisCode::X => 0x00,
            AxisCode::Y => 0x01,
            AxisCode::Z => 0x02,
            AxisCode::U => 0x03,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DatumDirection {
    Negative,
    Positive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PulseEdge {
    Falling,
    Rising,
}

/// Axis calibration model matching `APP_DLG_AXIS_INFO`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AxisCalibration {
    pub axis: AxisCode,
    pub pulse_unit_um: f64,
    pub range_mm: f64,
    pub max_start_speed_mms: f64,
    pub max_acc_mms2: f64,
    pub max_speed_mms: f64,
    pub key_move_speed_mms: f64,
    pub datum_direction: DatumDirection,
    pub key_direction: DatumDirection,
    pub limit_offset_mm: f64,
    pub reset_enabled: bool,
    pub pulse_edge: PulseEdge,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TubeType {
    GlassTube,
    RfNoPreignition,
    RfPreignition,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MotorControlMode {
    PwmAndDir,
    DoublePwm,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SignalPolarity {
    ActiveLow,
    ActiveHigh,
}

/// Factory configuration model matching `APP_DLG_SYSTEM_SETTING_FACTORY`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FactoryConfig {
    pub tube_type: TubeType,
    pub laser_freq_hz: u32,
    pub laser_max_power_pct: f32,
    pub limit_signal_polarity: SignalPolarity,
    pub motor_control_mode: MotorControlMode,
    pub io_cover_protect: bool,
    pub io_exhaust_fan: bool,
    pub io_water_protect: bool,
    pub axes: Vec<AxisCalibration>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WorkMode {
    Cut,
    Engrave,
    Hole,
    CenterHole,
    EngraveThenCut,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EngraveDirection {
    XSwing,
    XUnilateralism,
    YSwing,
    YUnilateralism,
}

/// Per-layer CAM parameters matching `APP_DLG_LAYER_PARAM`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LayerParams {
    pub pen_index: u8,
    pub work_mode: WorkMode,
    pub is_output: bool,
    pub air_blow: bool,
    pub use_laser1: bool,
    pub use_laser2: bool,
    pub speed_mms: f64,
    pub laser1_work_power_pct: f32,
    pub laser1_corner_power_pct: f32,
    pub laser2_work_power_pct: f32,
    pub laser2_corner_power_pct: f32,
    pub overlap_mm: f64,
    pub laser_on_delay_ms: f64,
    pub laser_off_delay_ms: f64,
    pub scan_gap_mm: f64,
    pub engrave_direction: EngraveDirection,
}

impl LayerParams {
    /// Validates LaserSoft business rules before compilation or dispatch.
    pub fn validate(&self, has_open_shapes: bool) -> Result<()> {
        if matches!(self.work_mode, WorkMode::Engrave) && has_open_shapes {
            return Err(LaserError::UnclosedShapeInEngrave);
        }
        if self.speed_mms <= 0.0 || !self.speed_mms.is_finite() {
            return Err(LaserError::InvalidParameter(
                "speed_mms must be a finite positive number".to_string(),
            ));
        }
        for (name, val) in [
            ("laser1_work_power_pct", self.laser1_work_power_pct),
            ("laser1_corner_power_pct", self.laser1_corner_power_pct),
            ("laser2_work_power_pct", self.laser2_work_power_pct),
            ("laser2_corner_power_pct", self.laser2_corner_power_pct),
        ] {
            if !(0.0..=100.0).contains(&val) || val.is_nan() {
                return Err(LaserError::InvalidParameter(format!(
                    "{name} ({val}) must be within 0.0..=100.0"
                )));
            }
        }
        if self.laser1_corner_power_pct > self.laser1_work_power_pct {
            return Err(LaserError::InvalidParameter(
                "laser1_corner_power_pct cannot exceed laser1_work_power_pct".to_string(),
            ));
        }
        if self.laser2_corner_power_pct > self.laser2_work_power_pct {
            return Err(LaserError::InvalidParameter(
                "laser2_corner_power_pct cannot exceed laser2_work_power_pct".to_string(),
            ));
        }
        if matches!(
            self.work_mode,
            WorkMode::Engrave | WorkMode::EngraveThenCut
        ) && (self.scan_gap_mm <= 0.0 || !self.scan_gap_mm.is_finite())
        {
            return Err(LaserError::InvalidParameter(
                "scan_gap_mm must be positive for engraving modes".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DocumentOp {
    Start,
    Delete,
    DeleteAll,
    Format,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum RealtimeCommand {
    Jog {
        axis: AxisCode,
        delta_mm: f64,
        speed_mms: f64,
    },
    Datum,
    /// Starts execution of the currently loaded/active job (`LaserSoft.exe` button 1023: `0xD8 0x43`).
    StartWork,
    RunBox,
    ClipBox,
    PauseContinue,
    Stop,
    Focus,
    AirBlow(bool),
    Pulse {
        power_pct: f32,
        duration_ms: u32,
    },
    /// Raw `0xD8 <subcommand>` realtime command extracted from `LaserSoft.exe` (`0x40..0x75`).
    RawD8 {
        subcommand: u8,
    },
}

/// High-level controller commands encoded into 7-bit big-endian command sequences.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum DeviceCommand {
    /// Read a single 14-bit controller register (`0xDA 0x00 <hi7> <lo7>`).
    ReadRegister(u16),
    /// Read multiple 14-bit controller registers in sequence.
    ReadRegisters(Vec<u16>),
    /// Write a single 14-bit controller register (`0xDA 0x01 <hi7> <lo7> <5-byte u32>`).
    WriteRegister { register: u16, value: u32 },
    /// Write multiple 14-bit controller registers in sequence.
    WriteRegisters(Vec<(u16, u32)>),
    /// Query primary card info register `0x01E5` (`ReadCode_CardInfo`).
    ReadCardInfo,
    /// Query status register `0x0200` (`ParamMgr_GetDeviceStatus` — live-verified on COM5).
    GetDeviceStatus,
    /// List document count stored in controller internal memory (`ParamMgr_ReadDoc` reg `0x0205`).
    ListDocuments,
    /// Execute a document memory management operation (`ParamMgr_OptDoc`).
    DocumentControl {
        op: DocumentOp,
        filename: Option<String>,
    },
    /// Real-time motion / auxiliary control command.
    Realtime(RealtimeCommand),
}

fn validate_doc_name(filename: &Option<String>) -> Result<Option<u16>> {
    let Some(name) = filename else {
        return Ok(None);
    };
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(LaserError::InvalidParameter(
            "document filename cannot be empty".to_string(),
        ));
    }
    if trimmed.len() > 32 {
        return Err(LaserError::FilenameTooLong {
            max: 32,
            actual: trimmed.len(),
        });
    }
    Ok(trimmed.parse::<u16>().ok().filter(|&idx| idx > 0))
}

/// Builds Phase 1 of `ParamDl_DownDoc` (`0xE8 0x02 + 30-byte header + 160x160 1bpp preview + 0xE7 0x01 + name + 0x00 0x00`).
pub fn encode_download_header_envelope(
    filename: &str,
    preview_width_mm: f64,
    preview_height_mm: f64,
) -> Result<Vec<u8>> {
    let trimmed = filename.trim();
    if trimmed.is_empty() {
        return Err(LaserError::InvalidParameter(
            "document filename cannot be empty".to_string(),
        ));
    }
    if trimmed.len() > 32 {
        return Err(LaserError::FilenameTooLong {
            max: 32,
            actual: trimmed.len(),
        });
    }

    const PREVIEW_W: u32 = 160;
    const PREVIEW_H: u32 = 160;
    const BITMAP_BYTES: usize = (PREVIEW_W as usize * PREVIEW_H as usize) / 8;
    const HEADER_BYTES: usize = 30;
    const TOTAL_PREVIEW_LEN: u32 = (HEADER_BYTES + BITMAP_BYTES) as u32;

    let mut out = Vec::with_capacity(2 + HEADER_BYTES + BITMAP_BYTES + 2 + trimmed.len() + 2);
    out.extend_from_slice(&[0xE8, 0x02]);

    // Preview metadata matching `LaserSoft.exe` (0x004F5248..0x004F5285).
    let w_um = if preview_width_mm.is_finite() && preview_width_mm > 0.0 {
        (preview_width_mm * 1000.0).round() as u32
    } else {
        PREVIEW_W
    };
    let h_um = if preview_height_mm.is_finite() && preview_height_mm > 0.0 {
        (preview_height_mm * 1000.0).round() as u32
    } else {
        PREVIEW_H
    };
    out.extend_from_slice(&w_um.to_le_bytes());
    out.extend_from_slice(&h_um.to_le_bytes());
    out.push(0x06);
    out.extend_from_slice(&[0u8; 8]);
    out.extend_from_slice(&TOTAL_PREVIEW_LEN.to_le_bytes());
    out.extend_from_slice(&(PREVIEW_W as u16).to_le_bytes());
    out.extend_from_slice(&(PREVIEW_H as u16).to_le_bytes());
    out.extend_from_slice(&[0u8; 5]);

    // 1bpp 160x160 monochrome frame silhouette for controller LCD preview.
    let mut bitmap = vec![0u8; BITMAP_BYTES];
    let stride = (PREVIEW_W / 8) as usize;
    for y in 4..(PREVIEW_H as usize - 4) {
        if y == 4 || y == PREVIEW_H as usize - 5 {
            for byte in &mut bitmap[y * stride..(y + 1) * stride] {
                *byte = 0xFF;
            }
        } else {
            bitmap[y * stride] = 0x80;
            bitmap[y * stride + stride - 1] = 0x01;
        }
    }
    out.extend_from_slice(&bitmap);

    out.extend_from_slice(&[0xE7, 0x01]);
    out.extend_from_slice(trimmed.as_bytes());
    out.extend_from_slice(&[0x00, 0x00]);
    Ok(out)
}

impl DeviceCommand {
    /// Returns whether USB Serial (`RawStream`) expects a controller RX reply after sending this command.
    ///
    /// Verified from `ParamMgr.dll`: `ParamMgr_OptDoc` (`0xE8`) and `ParamMgr_WriteData` (`0xD8`/`0xDD`)
    /// only call `Com_WaitForSendingData` on USB and do not read any RX reply bytes.
    pub fn expects_usb_rx_reply(&self) -> bool {
        !matches!(
            self,
            DeviceCommand::DocumentControl { .. } | DeviceCommand::Realtime(_)
        )
    }

    /// Encodes the command into raw 7-bit protocol bytes (before wire profile encoding).
    pub fn encode_command(&self) -> Result<Vec<u8>> {
        match self {
            DeviceCommand::ReadRegister(reg) => Ok(encode_read_register(*reg)?.to_vec()),
            DeviceCommand::ReadRegisters(regs) => encode_read_registers(regs),
            DeviceCommand::WriteRegister { register, value } => {
                Ok(encode_write_register(*register, *value)?.to_vec())
            }
            DeviceCommand::WriteRegisters(entries) => encode_write_registers(entries),
            DeviceCommand::ReadCardInfo => Ok(encode_read_register(0x01E5)?.to_vec()),
            DeviceCommand::GetDeviceStatus => Ok(encode_read_register(0x0200)?.to_vec()),
            DeviceCommand::ListDocuments => Ok(encode_read_register(0x0205)?.to_vec()),
            DeviceCommand::DocumentControl { op, filename } => {
                let slot = validate_doc_name(filename)?;
                match op {
                    // `ParamMgr_OptDoc` op=1 (`0xE8 0x00 hi7 lo7 hi7 lo7`) runs slot `idx`;
                    // if no numeric slot is given, triggers current job start (`0xD8 0x43`).
                    DocumentOp::Start => {
                        if let Some(idx) = slot {
                            let [hi, lo] = encode_u14(idx)?;
                            Ok(vec![0xE8, 0x00, hi, lo, hi, lo])
                        } else {
                            Ok(vec![0xD8, 0x43])
                        }
                    }
                    // `ParamMgr_OptDoc` op=2 (`0xE8 0x03 hi7 lo7`) deletes selected slot `idx`.
                    DocumentOp::Delete => {
                        let idx = slot.unwrap_or(1);
                        let [hi, lo] = encode_u14(idx)?;
                        Ok(vec![0xE8, 0x03, hi, lo])
                    }
                    // `ParamMgr_OptDoc` op=0 (`0xE8 0x00 00 00 00 00`) clears/formats memory.
                    DocumentOp::DeleteAll | DocumentOp::Format => {
                        Ok(vec![0xE8, 0x00, 0x00, 0x00, 0x00, 0x00])
                    }
                }
            }
            DeviceCommand::Realtime(rt) => match rt {
                RealtimeCommand::Jog {
                    axis,
                    delta_mm,
                    speed_mms,
                } => {
                    if *speed_mms <= 0.0 || !speed_mms.is_finite() || !delta_mm.is_finite() {
                        return Err(LaserError::InvalidParameter(
                            "jog speed and delta must be finite and speed > 0".to_string(),
                        ));
                    }
                    let mut buf = Vec::with_capacity(14);
                    buf.push(0xD9);
                    buf.push(axis.as_byte());
                    let delta_um = (delta_mm * 1000.0).round() as i32;
                    let speed_um_s = (speed_mms * 1000.0).round() as u32;
                    buf.extend_from_slice(&encode_i32_um(delta_um));
                    buf.extend_from_slice(&encode_u32_5byte(speed_um_s));
                    Ok(buf)
                }
                RealtimeCommand::Datum => Ok(vec![0xD8, 0x5E]),
                RealtimeCommand::StartWork => Ok(vec![0xD8, 0x43]),
                RealtimeCommand::RunBox => Ok(vec![0xD8, 0x40]),
                RealtimeCommand::ClipBox => Ok(vec![0xD8, 0x41]),
                RealtimeCommand::PauseContinue => Ok(vec![0xD8, 0x44]),
                RealtimeCommand::Stop => Ok(vec![0xD8, 0x44, 0xD8, 0x45]),
                RealtimeCommand::Focus => Ok(vec![0xD9, 0x20]),
                RealtimeCommand::AirBlow(enabled) => {
                    Ok(vec![0xD8, if *enabled { 0x14 } else { 0x15 }])
                }
                RealtimeCommand::Pulse {
                    power_pct,
                    duration_ms,
                } => {
                    let mut buf = Vec::with_capacity(9);
                    buf.push(0xD8);
                    buf.push(0x16);
                    buf.extend_from_slice(&encode_power_pct(*power_pct)?);
                    let dur = (*duration_ms).min(0x3FFF) as u16;
                    buf.extend_from_slice(&encode_u14(dur)?);
                    Ok(buf)
                }
                RealtimeCommand::RawD8 { subcommand } => Ok(vec![0xD8, *subcommand]),
            },
        }
    }
}
