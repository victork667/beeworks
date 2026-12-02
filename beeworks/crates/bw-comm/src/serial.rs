use crate::transport::{
    Direction, LaserTransport, WireTap, WireTapEvent, DEFAULT_TIMEOUT_MS, FTDI_BAUD_RATE,
    FTDI_PIDS, FTDI_VID,
};
use bw_protocol::{FramingMode, LaserError, Result};
use serde::{Deserialize, Serialize};
use serialport::{ClearBuffer, DataBits, FlowControl, Parity, SerialPort, SerialPortType, StopBits};
use std::io::{ErrorKind, Read, Write};
use std::time::Duration;

const INTER_BYTE_DRAIN_TIMEOUT: Duration = Duration::from_millis(25);

/// Metadata for a discovered USB/Serial port.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscoveredUsbDevice {
    pub port_name: String,
    pub vid: u16,
    pub pid: u16,
    pub serial_number: Option<String>,
    pub product: Option<String>,
    pub is_ftdi: bool,
}

/// Checks whether a USB VID/PID pair matches the FTDI chips bundled with LaserSoft.
#[inline]
pub fn is_supported_ftdi(vid: u16, pid: u16) -> bool {
    vid == FTDI_VID && FTDI_PIDS.contains(&pid)
}

/// Lists all available serial ports along with USB metadata when present.
pub fn list_all_serial_ports() -> Result<Vec<DiscoveredUsbDevice>> {
    let ports = serialport::available_ports()
        .map_err(|e| LaserError::Transmission(format!("failed to enumerate serial ports: {e}")))?;

    let mut out = Vec::with_capacity(ports.len());
    for port in ports {
        match port.port_type {
            SerialPortType::UsbPort(info) => {
                let is_ftdi = is_supported_ftdi(info.vid, info.pid);
                out.push(DiscoveredUsbDevice {
                    port_name: port.port_name,
                    vid: info.vid,
                    pid: info.pid,
                    serial_number: info.serial_number,
                    product: info.product,
                    is_ftdi,
                });
            }
            _ => {
                out.push(DiscoveredUsbDevice {
                    port_name: port.port_name,
                    vid: 0,
                    pid: 0,
                    serial_number: None,
                    product: None,
                    is_ftdi: false,
                });
            }
        }
    }
    Ok(out)
}

/// Lists only FTDI-compatible USB serial ports (`VID_0403`).
pub fn discover_ftdi_ports() -> Result<Vec<DiscoveredUsbDevice>> {
    Ok(list_all_serial_ports()?
        .into_iter()
        .filter(|d| d.is_ftdi)
        .collect())
}

/// Configuration for FTDI VCP serial communication matching `Comm.dll`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SerialConfig {
    pub port_name: String,
    pub baud_rate: u32,
    pub timeout: Duration,
    pub dtr: bool,
    pub rts: bool,
}

impl SerialConfig {
    /// Returns LaserSoft's verified serial settings (`921600 8N1`, DTR=true, RTS=true, 5000ms).
    pub fn lasersoft_default(port_name: impl Into<String>) -> Self {
        Self {
            port_name: port_name.into(),
            baud_rate: FTDI_BAUD_RATE,
            timeout: Duration::from_millis(DEFAULT_TIMEOUT_MS),
            dtr: true,
            rts: true,
        }
    }
}

/// Serial VCP transport backed by `serialport` with optional wire-tap tracing.
pub struct FtdiSerialTransport {
    config: SerialConfig,
    port: Option<Box<dyn SerialPort>>,
    wire_tap: Option<WireTap>,
}

impl FtdiSerialTransport {
    pub fn new(config: SerialConfig) -> Self {
        Self {
            config,
            port: None,
            wire_tap: None,
        }
    }

    pub fn with_wire_tap(mut self, tap: WireTap) -> Self {
        self.wire_tap = Some(tap);
        self
    }

    fn map_open_error(&self, err: serialport::Error) -> LaserError {
        match err.kind() {
            serialport::ErrorKind::Io(ErrorKind::PermissionDenied) => {
                LaserError::PortOccupied(self.config.port_name.clone())
            }
            serialport::ErrorKind::NoDevice | serialport::ErrorKind::Io(ErrorKind::NotFound) => {
                LaserError::NoDevice
            }
            _ => {
                let msg = err.to_string();
                let lower = msg.to_ascii_lowercase();
                if lower.contains("access is denied") || lower.contains("busy") {
                    LaserError::PortOccupied(self.config.port_name.clone())
                } else {
                    LaserError::Transmission(msg)
                }
            }
        }
    }
}

impl LaserTransport for FtdiSerialTransport {
    fn connect(&mut self) -> Result<()> {
        let mut port = serialport::new(&self.config.port_name, self.config.baud_rate)
            .data_bits(DataBits::Eight)
            .parity(Parity::None)
            .stop_bits(StopBits::One)
            .flow_control(FlowControl::None)
            .timeout(self.config.timeout)
            .open()
            .map_err(|e| self.map_open_error(e))?;

        let _ = port.write_data_terminal_ready(self.config.dtr);
        let _ = port.write_request_to_send(self.config.rts);
        std::thread::sleep(Duration::from_millis(10));
        let _ = port.clear(ClearBuffer::All);
        tracing::debug!(
            port = %self.config.port_name,
            baud = self.config.baud_rate,
            "FTDI serial connected"
        );

        self.port = Some(port);
        Ok(())
    }

    fn disconnect(&mut self) -> Result<()> {
        self.port = None;
        Ok(())
    }

    fn is_connected(&self) -> bool {
        self.port.is_some()
    }

    fn endpoint_label(&self) -> String {
        format!("USB:{}@{}", self.config.port_name, self.config.baud_rate)
    }

    fn framing_mode(&self) -> FramingMode {
        FramingMode::RawStream
    }

    fn set_timeout(&mut self, timeout: Duration) -> Result<()> {
        self.config.timeout = timeout;
        if let Some(port) = &mut self.port {
            port.set_timeout(timeout)
                .map_err(|e| LaserError::Transmission(e.to_string()))?;
        }
        Ok(())
    }

    fn send_raw(&mut self, data: &[u8]) -> Result<usize> {
        let port = self.port.as_mut().ok_or(LaserError::NotConnected)?;
        port.write_all(data).map_err(|e| match e.kind() {
            ErrorKind::TimedOut => LaserError::Timeout,
            _ => LaserError::Io(e),
        })?;
        port.flush().map_err(LaserError::Io)?;
        if let Some(tap) = &self.wire_tap {
            tap(&WireTapEvent {
                direction: Direction::Tx,
                bytes: data.to_vec(),
            });
        }
        Ok(data.len())
    }

    fn recv_raw(&mut self, buf: &mut [u8]) -> Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        let port = self.port.as_mut().ok_or(LaserError::NotConnected)?;

        // Wait up to full configured timeout for the first byte/chunk.
        let mut total = match port.read(buf) {
            Ok(0) => return Err(LaserError::Timeout),
            Ok(n) => n,
            Err(e) if e.kind() == ErrorKind::TimedOut => return Err(LaserError::Timeout),
            Err(e) => return Err(LaserError::Io(e)),
        };

        // Drain any remaining bytes belonging to the same FTDI USB response packet.
        if total < buf.len() {
            let drain_timeout = INTER_BYTE_DRAIN_TIMEOUT.min(self.config.timeout);
            let _ = port.set_timeout(drain_timeout);
            let drain_res = loop {
                if total >= buf.len() {
                    break Ok(());
                }
                match port.read(&mut buf[total..]) {
                    Ok(0) => break Ok(()),
                    Ok(n) => total += n,
                    Err(e) if e.kind() == ErrorKind::TimedOut => break Ok(()),
                    Err(e) => break Err(LaserError::Io(e)),
                }
            };
            let _ = port.set_timeout(self.config.timeout);
            drain_res?;
        }

        if let Some(tap) = &self.wire_tap {
            tap(&WireTapEvent {
                direction: Direction::Rx,
                bytes: buf[..total].to_vec(),
            });
        }
        Ok(total)
    }

    fn purge(&mut self) -> Result<()> {
        let port = self.port.as_mut().ok_or(LaserError::NotConnected)?;
        port.clear(ClearBuffer::All)
            .map_err(|e| LaserError::Transmission(e.to_string()))
    }
}
