use crate::serial::{discover_ftdi_ports, DiscoveredUsbDevice, SerialConfig};
use crate::transport::LaserTransport;
use crate::udp::UdpConfig;
use bw_protocol::{
    chunk_payload, decode_register_replies, encode_download_header_envelope, lookup_register,
    registers_in_group, AccessMode, DecodedCardIdentity, DeviceCommand, FramingMode, LaserError,
    LiveTelemetry, RegisterGroup, RegisterReply, RegisterSnapshot, RegisterSnapshotEntry, Result,
    TransportPacket, WireProfile, DEFAULT_CHUNK_SIZE, MAX_UDP_RX_BUFFER,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Transport configuration variant for a registered laser controller.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConnectionEndpoint {
    Usb(SerialConfig),
    Udp(UdpConfig),
}

/// Persisted/registered device profile mirroring LaserSoft's Device Manager.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceProfile {
    pub id: String,
    pub name: String,
    pub endpoint: ConnectionEndpoint,
    pub wire_profile: WireProfile,
}

/// Manages known laser controllers, enforcing LaserSoft's duplicate-IP validation (`STR_MSG_NET_EXIST`).
#[derive(Debug, Default)]
pub struct DeviceManager {
    devices: Vec<DeviceProfile>,
    active_id: Option<String>,
}

impl DeviceManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_device(&mut self, profile: DeviceProfile) -> Result<()> {
        if self.devices.iter().any(|d| d.id == profile.id) {
            return Err(LaserError::DuplicateDeviceAddress(profile.id));
        }
        if let ConnectionEndpoint::Udp(new_udp) = &profile.endpoint {
            for existing in &self.devices {
                if let ConnectionEndpoint::Udp(ex_udp) = &existing.endpoint {
                    if ex_udp.device_ip == new_udp.device_ip {
                        return Err(LaserError::DuplicateDeviceAddress(
                            new_udp.device_ip.to_string(),
                        ));
                    }
                }
            }
        }
        if self.active_id.is_none() {
            self.active_id = Some(profile.id.clone());
        }
        self.devices.push(profile);
        Ok(())
    }

    pub fn remove_device(&mut self, id: &str) -> bool {
        let before = self.devices.len();
        self.devices.retain(|d| d.id != id);
        if self.active_id.as_deref() == Some(id) {
            self.active_id = self.devices.first().map(|d| d.id.clone());
        }
        self.devices.len() < before
    }

    pub fn list_devices(&self) -> &[DeviceProfile] {
        &self.devices
    }

    pub fn select_active(&mut self, id: &str) -> Result<()> {
        if self.devices.iter().any(|d| d.id == id) {
            self.active_id = Some(id.to_string());
            Ok(())
        } else {
            Err(LaserError::NoDevice)
        }
    }

    pub fn active_device(&self) -> Option<&DeviceProfile> {
        let active = self.active_id.as_deref()?;
        self.devices.iter().find(|d| d.id == active)
    }

    pub fn scan_usb(&self) -> Result<Vec<DiscoveredUsbDevice>> {
        discover_ftdi_ports()
    }
}

/// Progress snapshot reported during chunked document upload to controller memory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransferProgress {
    pub bytes_sent: usize,
    pub total_bytes: usize,
    pub chunks_sent: usize,
    pub total_chunks: usize,
}

/// Active session wrapping a concrete `LaserTransport` and `WireProfile`.
pub struct LaserSession<T: LaserTransport> {
    transport: T,
    wire_profile: WireProfile,
}

impl<T: LaserTransport> LaserSession<T> {
    pub fn new(transport: T, wire_profile: WireProfile) -> Self {
        Self {
            transport,
            wire_profile,
        }
    }

    pub fn connect(&mut self) -> Result<()> {
        self.transport.connect()
    }

    pub fn disconnect(&mut self) -> Result<()> {
        self.transport.disconnect()
    }

    pub fn is_connected(&self) -> bool {
        self.transport.is_connected()
    }

    pub fn endpoint_label(&self) -> String {
        self.transport.endpoint_label()
    }

    pub fn wire_profile(&self) -> WireProfile {
        self.wire_profile
    }

    pub fn transport_mut(&mut self) -> &mut T {
        &mut self.transport
    }

    fn frame_tx(&self, raw_payload: &[u8]) -> Vec<u8> {
        match self.transport.framing_mode() {
            FramingMode::RawStream => self.wire_profile.encode_payload(raw_payload),
            FramingMode::Checksum16Header => {
                TransportPacket::from_payload(raw_payload.to_vec()).to_wire_bytes(self.wire_profile)
            }
        }
    }

    fn unframe_rx(&self, wire_rx: &[u8]) -> Result<Vec<u8>> {
        match self.transport.framing_mode() {
            FramingMode::RawStream => Ok(self.wire_profile.decode_payload(wire_rx)),
            FramingMode::Checksum16Header => {
                if wire_rx.len() >= 2 {
                    Ok(TransportPacket::from_wire_bytes(wire_rx, self.wire_profile)?.payload)
                } else {
                    Ok(self.wire_profile.decode_payload(wire_rx))
                }
            }
        }
    }

    /// Encodes `command_bytes` according to transport framing and returns the raw wire response bytes.
    pub fn probe_raw(&mut self, command_bytes: &[u8]) -> Result<Vec<u8>> {
        if !self.transport.is_connected() {
            return Err(LaserError::NotConnected);
        }
        let wire_tx = self.frame_tx(command_bytes);
        let mut rx_buf = vec![0u8; MAX_UDP_RX_BUFFER];
        let n = self.transport.exchange(&wire_tx, &mut rx_buf)?;
        rx_buf.truncate(n);
        Ok(rx_buf)
    }

    /// Encodes and dispatches a structured `DeviceCommand`, returning decoded protocol payload bytes.
    pub fn send_command(&mut self, cmd: &DeviceCommand) -> Result<Vec<u8>> {
        let raw_cmd = cmd.encode_command()?;
        if self.transport.framing_mode() == FramingMode::RawStream && !cmd.expects_usb_rx_reply() {
            if !self.transport.is_connected() {
                return Err(LaserError::NotConnected);
            }
            let _ = self.transport.purge();
            let wire_tx = self.frame_tx(&raw_cmd);
            self.transport.send_raw(&wire_tx)?;
            return Ok(Vec::new());
        }
        let rx = self.probe_raw(&raw_cmd)?;
        self.unframe_rx(&rx)
    }

    /// Reads a single 14-bit register from the controller and decodes its `DA 01` reply.
    pub fn read_register(&mut self, reg: u16) -> Result<RegisterReply> {
        let decoded = self.send_command(&DeviceCommand::ReadRegister(reg))?;
        let mut replies = decode_register_replies(&decoded)?;
        replies.pop().ok_or_else(|| {
            LaserError::Transmission(format!("empty register reply for 0x{reg:04X}"))
        })
    }

    /// Reads each register sequentially, tolerating individual timeouts on unsupported registers.
    pub fn read_registers_one_by_one(&mut self, regs: &[u16]) -> Vec<(u16, Result<RegisterReply>)> {
        regs.iter()
            .map(|&reg| (reg, self.read_register(reg)))
            .collect()
    }

    /// Reads all identity/lock registers and returns decoded `DecodedCardIdentity`.
    pub fn read_card_identity(&mut self) -> DecodedCardIdentity {
        let regs = registers_in_group(RegisterGroup::CardIdentity);
        let replies: Vec<RegisterReply> = self
            .read_registers_one_by_one(&regs)
            .into_iter()
            .filter_map(|(_, res)| res.ok())
            .collect();
        DecodedCardIdentity::from_replies(&replies)
    }

    /// Reads status, live head/origin positions, and work-area bounds scaled to millimeters.
    pub fn read_live_telemetry(&mut self) -> LiveTelemetry {
        let mut regs = registers_in_group(RegisterGroup::Status);
        regs.extend(registers_in_group(RegisterGroup::Telemetry));
        regs.push(0x0026);
        regs.push(0x0036);
        let replies: Vec<RegisterReply> = self
            .read_registers_one_by_one(&regs)
            .into_iter()
            .filter_map(|(_, res)| res.ok())
            .collect();
        LiveTelemetry::from_replies(&replies)
    }

    /// Captures a read-only `RegisterSnapshot` across the requested `RegisterGroup`s.
    pub fn capture_snapshot(&mut self, groups: &[RegisterGroup]) -> RegisterSnapshot {
        let mut unique_regs = BTreeSet::new();
        for &g in groups {
            for r in registers_in_group(g) {
                unique_regs.insert(r);
            }
        }

        let mut entries = Vec::with_capacity(unique_regs.len());
        for reg_id in unique_regs {
            let meta = lookup_register(reg_id);
            let name = meta.map(|m| m.name).unwrap_or("unknown").to_string();
            let group = meta
                .map(|m| m.group.as_str())
                .unwrap_or("Unknown")
                .to_string();
            match self.read_register(reg_id) {
                Ok(reply) => entries.push(RegisterSnapshotEntry {
                    register: reg_id,
                    name,
                    group,
                    raw_u32: Some(reply.raw_u32),
                    error: None,
                }),
                Err(err) => entries.push(RegisterSnapshotEntry {
                    register: reg_id,
                    name,
                    group,
                    raw_u32: None,
                    error: Some(err.to_string()),
                }),
            }
        }

        let captured_at_unix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);

        RegisterSnapshot {
            captured_at_unix,
            endpoint: self.endpoint_label(),
            wire_profile: self.wire_profile,
            entries,
        }
    }

    /// Writes a register and immediately reads it back to verify persistence on the controller.
    /// Rejects writes to registers marked `AccessMode::ReadOnly` in `REGISTER_CATALOG`.
    pub fn write_register_verified(&mut self, reg: u16, value: u32) -> Result<RegisterReply> {
        if let Some(def) = lookup_register(reg) {
            if def.access == AccessMode::ReadOnly {
                return Err(LaserError::InvalidParameter(format!(
                    "cannot write read-only register 0x{reg:04X} ({})",
                    def.name
                )));
            }
        }
        let cmd = DeviceCommand::WriteRegister {
            register: reg,
            value,
        };
        let _ack = self.send_command(&cmd)?;
        let readback = self.read_register(reg)?;
        if readback.raw_u32 != value {
            return Err(LaserError::Transmission(format!(
                "write verification failed for 0x{reg:04X}: wrote 0x{value:08X}, read back 0x{:08X}",
                readback.raw_u32
            )));
        }
        Ok(readback)
    }

    fn stream_phases<F>(
        &mut self,
        phases: &[&[u8]],
        cancel: &AtomicBool,
        mut on_progress: F,
    ) -> Result<()>
    where
        F: FnMut(TransferProgress),
    {
        if !self.transport.is_connected() {
            return Err(LaserError::NotConnected);
        }
        let raw_usb_tx_only = self.transport.framing_mode() == FramingMode::RawStream;
        if raw_usb_tx_only {
            let _ = self.transport.purge();
        }

        let phase_chunks: Vec<Vec<Vec<u8>>> = phases
            .iter()
            .map(|p| chunk_payload(p, DEFAULT_CHUNK_SIZE))
            .collect();
        let total_chunks: usize = phase_chunks.iter().map(|c| c.len()).sum();
        let total_bytes: usize = phases.iter().map(|p| p.len()).sum();
        let mut bytes_sent = 0usize;
        let mut chunks_sent = 0usize;
        let mut rx_buf = [0u8; 64];

        for (phase_idx, chunks) in phase_chunks.iter().enumerate() {
            if phase_idx > 0 {
                thread::sleep(Duration::from_millis(10));
            }
            for (idx, chunk) in chunks.iter().enumerate() {
                if cancel.load(Ordering::Relaxed) {
                    return Err(LaserError::Transmission(
                        "document upload cancelled by operator".to_string(),
                    ));
                }
                let chunk_len = chunk.len();
                let wire_tx = self.frame_tx(chunk);
                if raw_usb_tx_only {
                    self.transport.send_raw(&wire_tx)?;
                    if idx + 1 < chunks.len() {
                        thread::sleep(Duration::from_millis(2));
                    }
                } else {
                    let _rx_len = self.transport.exchange(&wire_tx, &mut rx_buf)?;
                }
                bytes_sent += chunk_len;
                chunks_sent += 1;
                on_progress(TransferProgress {
                    bytes_sent,
                    total_bytes,
                    chunks_sent,
                    total_chunks,
                });
            }
        }
        Ok(())
    }

    /// Transfers a compiled job payload in 1024-byte framed chunks with cancellation and progress callbacks.
    pub fn download_document<F>(
        &mut self,
        filename: &str,
        payload: &[u8],
        cancel: &AtomicBool,
        on_progress: F,
    ) -> Result<()>
    where
        F: FnMut(TransferProgress),
    {
        if !self.transport.is_connected() {
            return Err(LaserError::NotConnected);
        }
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
        if payload.is_empty() {
            return Err(LaserError::InvalidParameter(
                "document payload cannot be empty".to_string(),
            ));
        }

        self.stream_phases(&[payload], cancel, on_progress)
    }

    /// Transfers a complete two-phase laser job (`ParamDl_DownDoc`: Phase 1 `0xE8 0x02 + preview + 0xE7 0x01 + name`, Phase 2 work stream).
    pub fn download_job_with_header<F>(
        &mut self,
        filename: &str,
        work_payload: &[u8],
        preview_width_mm: f64,
        preview_height_mm: f64,
        cancel: &AtomicBool,
        on_progress: F,
    ) -> Result<()>
    where
        F: FnMut(TransferProgress),
    {
        if !self.transport.is_connected() {
            return Err(LaserError::NotConnected);
        }
        if work_payload.is_empty() {
            return Err(LaserError::InvalidParameter(
                "document payload cannot be empty".to_string(),
            ));
        }
        let phase1 =
            encode_download_header_envelope(filename, preview_width_mm, preview_height_mm)?;

        self.stream_phases(&[&phase1, work_payload], cancel, on_progress)
    }
}
