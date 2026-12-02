use crate::error::{LaserError, Result};
use serde::{Deserialize, Serialize};

/// Byte-level wire encoding profile for controller transport frames.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum WireProfile {
    /// Live-verified on hardware via COM5 (`Comm.dll` fo=0x1220):
    /// `encode(b) = (swap_bit3_bit4(b) ^ 0x34).wrapping_add(2)`
    /// `decode(b) = swap_bit3_bit4(b.wrapping_sub(2) ^ 0x34)`
    #[default]
    PhSoft34,
    /// Alternate `Comm.dll` variant (`fo=0x11e0`):
    /// `encode(b) = (swap_bit0_bit7(b) ^ 0x38).wrapping_add(2)`
    /// `decode(b) = swap_bit0_bit7(b.wrapping_sub(2) ^ 0x38)`
    PhSoft38,
    /// Raw 7-bit payload without byte swizzling.
    PhSoftRaw,
    /// Ruida/RDLC byte swizzle using magic 0x88:
    /// `encode(b) = swap_bit0_bit7(b.wrapping_sub(1) ^ 0x88)`
    /// `decode(b) = (swap_bit0_bit7(b) ^ 0x88).wrapping_add(1)`
    RuidaSwizzle0x88,
}

#[inline]
pub fn swap_bit3_bit4(b: u8) -> u8 {
    (b & 0xE7) | ((b & 0x08) << 1) | ((b & 0x10) >> 1)
}

#[inline]
pub fn swap_bit0_bit7(b: u8) -> u8 {
    (b & 0x7E) | ((b & 0x01) << 7) | ((b & 0x80) >> 7)
}

impl WireProfile {
    /// Encodes a single raw byte according to the active wire profile.
    #[inline]
    pub fn encode_byte(self, b: u8) -> u8 {
        match self {
            WireProfile::PhSoft34 => (swap_bit3_bit4(b) ^ 0x34).wrapping_add(2),
            WireProfile::PhSoft38 => (swap_bit0_bit7(b) ^ 0x38).wrapping_add(2),
            WireProfile::PhSoftRaw => b,
            WireProfile::RuidaSwizzle0x88 => swap_bit0_bit7(b.wrapping_sub(1) ^ 0x88),
        }
    }

    /// Decodes a single wire byte back into raw protocol space.
    #[inline]
    pub fn decode_byte(self, b: u8) -> u8 {
        match self {
            WireProfile::PhSoft34 => swap_bit3_bit4(b.wrapping_sub(2) ^ 0x34),
            WireProfile::PhSoft38 => swap_bit0_bit7(b.wrapping_sub(2) ^ 0x38),
            WireProfile::PhSoftRaw => b,
            WireProfile::RuidaSwizzle0x88 => (swap_bit0_bit7(b) ^ 0x88).wrapping_add(1),
        }
    }

    /// Encodes a full payload slice into wire representation.
    pub fn encode_payload(self, raw: &[u8]) -> Vec<u8> {
        match self {
            WireProfile::PhSoftRaw => raw.to_vec(),
            _ => raw.iter().map(|&b| self.encode_byte(b)).collect(),
        }
    }

    /// Decodes a wire payload slice back into raw protocol bytes.
    pub fn decode_payload(self, wire: &[u8]) -> Vec<u8> {
        match self {
            WireProfile::PhSoftRaw => wire.to_vec(),
            _ => wire.iter().map(|&b| self.decode_byte(b)).collect(),
        }
    }
}

/// Encodes a 14-bit unsigned integer (`0..=0x3FFF`) into 2 big-endian 7-bit bytes (MSB = 0).
#[inline]
pub fn encode_u14(val: u16) -> Result<[u8; 2]> {
    if val > 0x3FFF {
        return Err(LaserError::InvalidParameter(format!(
            "u14 value {val} exceeds 0x3FFF"
        )));
    }
    Ok([((val >> 7) & 0x7F) as u8, (val & 0x7F) as u8])
}

/// Decodes 2 big-endian 7-bit bytes (validating MSB = 0 on both bytes) into a 14-bit integer.
#[inline]
pub fn decode_u14(bytes: [u8; 2]) -> Result<u16> {
    if (bytes[0] & 0x80) != 0 || (bytes[1] & 0x80) != 0 {
        return Err(LaserError::Transmission(
            "invalid 7-bit u14 byte: MSB bit is set".to_string(),
        ));
    }
    Ok(((bytes[0] as u16) << 7) | (bytes[1] as u16))
}

/// Encodes a 32-bit unsigned integer into 5 big-endian 7-bit bytes matching `ParamMgr.dll`.
#[inline]
pub fn encode_u32_5byte(val: u32) -> [u8; 5] {
    [
        ((val >> 28) & 0x0F) as u8,
        ((val >> 21) & 0x7F) as u8,
        ((val >> 14) & 0x7F) as u8,
        ((val >> 7) & 0x7F) as u8,
        (val & 0x7F) as u8,
    ]
}

/// Decodes 5 big-endian 7-bit bytes into a `u32`, rejecting bytes with MSB = 1.
#[inline]
pub fn decode_u32_5byte(bytes: [u8; 5]) -> Result<u32> {
    for (idx, &b) in bytes.iter().enumerate() {
        if (b & 0x80) != 0 {
            return Err(LaserError::Transmission(format!(
                "invalid 7-bit u32 byte at index {idx}: 0x{b:02X}"
            )));
        }
    }
    if bytes[0] > 0x0F {
        return Err(LaserError::Transmission(format!(
            "u32 top nibble overflow: 0x{:02X}",
            bytes[0]
        )));
    }
    Ok(((bytes[0] as u32) << 28)
        | ((bytes[1] as u32) << 21)
        | ((bytes[2] as u32) << 14)
        | ((bytes[3] as u32) << 7)
        | (bytes[4] as u32))
}

/// Encodes signed micrometers (`i32`) as 5 big-endian 7-bit bytes (two's complement bit pattern).
#[inline]
pub fn encode_i32_um(microns: i32) -> [u8; 5] {
    encode_u32_5byte(microns as u32)
}

/// Decodes 5 big-endian 7-bit bytes as signed micrometers (`i32`).
#[inline]
pub fn decode_i32_um(bytes: [u8; 5]) -> Result<i32> {
    Ok(decode_u32_5byte(bytes)? as i32)
}

/// Encodes laser power percentage (`0.0..=100.0`) into 14-bit (`0..=16383`) 7-bit big-endian bytes.
pub fn encode_power_pct(pct: f32) -> Result<[u8; 2]> {
    if !(0.0..=100.0).contains(&pct) || pct.is_nan() {
        return Err(LaserError::InvalidParameter(format!(
            "power percentage {pct} must be within 0.0..=100.0"
        )));
    }
    let scaled = ((pct / 100.0) * 16383.0).round() as u16;
    encode_u14(scaled)
}
