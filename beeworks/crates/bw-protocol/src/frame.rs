use crate::encoding::WireProfile;
use crate::error::{LaserError, Result};

/// Maximum payload bytes per chunk observed in `ParamDl.dll` / `Network.dll`.
pub const DEFAULT_CHUNK_SIZE: usize = 1024;

/// Maximum UDP receive buffer size observed in `Network.dll`.
pub const MAX_UDP_RX_BUFFER: usize = 8192;

/// Transport framing envelope mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FramingMode {
    /// USB Serial (`Comm.dll`): raw wire-encoded command/response stream without 2-byte checksum prefix.
    RawStream,
    /// Ethernet UDP (`Network.dll`): 2-byte big-endian `checksum16` header + wire-encoded payload.
    Checksum16Header,
}

/// Computes a 16-bit additive checksum over the payload bytes.
#[inline]
pub fn checksum16(data: &[u8]) -> u16 {
    data.iter().fold(0u16, |acc, &b| acc.wrapping_add(b as u16))
}

/// Framed packet containing a 16-bit big-endian checksum header and payload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransportPacket {
    pub checksum: u16,
    pub payload: Vec<u8>,
}

impl TransportPacket {
    /// Builds a packet from raw payload bytes, computing the checksum on the raw payload.
    pub fn from_payload(payload: Vec<u8>) -> Self {
        let checksum = checksum16(&payload);
        Self { checksum, payload }
    }

    /// Serializes the packet to `[checksum_hi, checksum_lo, ...encoded_payload]`.
    pub fn to_wire_bytes(&self, profile: WireProfile) -> Vec<u8> {
        let encoded = profile.encode_payload(&self.payload);
        let csum = checksum16(&encoded);
        let mut out = Vec::with_capacity(2 + encoded.len());
        out.extend_from_slice(&csum.to_be_bytes());
        out.extend_from_slice(&encoded);
        out
    }

    /// Parses and validates a wire packet `[checksum_hi, checksum_lo, ...encoded_payload]`.
    pub fn from_wire_bytes(raw: &[u8], profile: WireProfile) -> Result<Self> {
        if raw.len() < 2 {
            return Err(LaserError::Transmission(format!(
                "packet too short ({} bytes, expected >= 2)",
                raw.len()
            )));
        }
        let expected = u16::from_be_bytes([raw[0], raw[1]]);
        let encoded = &raw[2..];
        let actual = checksum16(encoded);
        if expected != actual {
            return Err(LaserError::ChecksumMismatch { expected, actual });
        }
        let payload = profile.decode_payload(encoded);
        Ok(Self {
            checksum: actual,
            payload,
        })
    }
}

/// Short controller acknowledgment codes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AckCode {
    Ok,
    ChecksumError,
    Busy,
    Unknown(u8),
}

impl AckCode {
    /// Parses a single-byte controller acknowledgment using the active wire profile.
    pub fn from_wire_byte(b: u8, profile: WireProfile) -> Self {
        let raw = profile.decode_byte(b);
        match raw {
            0xC6 => AckCode::Ok,
            0x46 => AckCode::ChecksumError,
            0xC7 => AckCode::Busy,
            other => AckCode::Unknown(other),
        }
    }
}

/// Splits a compiled job payload into chunks of at most `chunk_size` bytes.
pub fn chunk_payload(data: &[u8], chunk_size: usize) -> Vec<Vec<u8>> {
    let effective = chunk_size.max(1);
    data.chunks(effective).map(|c| c.to_vec()).collect()
}
