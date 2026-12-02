use bw_protocol::{FramingMode, LaserError, Result};
use std::collections::VecDeque;
use std::sync::Arc;
use std::time::Duration;

/// Default I/O timeout observed in `Comm.dll` (`SetCommTimeouts`) and `Network.dll` (`SO_RCVTIMEO`).
pub const DEFAULT_TIMEOUT_MS: u64 = 5_000;

/// Serial baud rate verified in `Comm.dll` and `CommDl.dll`.
pub const FTDI_BAUD_RATE: u32 = 921_600;

/// FTDI USB Vendor ID from `ftdibus.inf` / `ftdiport.inf`.
pub const FTDI_VID: u16 = 0x0403;

/// FTDI USB Product IDs supported by the bundled CDM 2.08.30 driver.
pub const FTDI_PIDS: &[u16] = &[0x6001, 0x6010, 0x6011, 0x6014, 0x6015];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Tx,
    Rx,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WireTapEvent {
    pub direction: Direction,
    pub bytes: Vec<u8>,
}

/// Optional callback invoked on every TX/RX frame for live protocol diagnostics.
pub type WireTap = Arc<dyn Fn(&WireTapEvent) + Send + Sync>;

/// Transport abstraction mirroring LaserSoft's `Comm.dll` / `Network.dll` boundary.
pub trait LaserTransport: Send {
    fn connect(&mut self) -> Result<()>;
    fn disconnect(&mut self) -> Result<()>;
    fn is_connected(&self) -> bool;
    fn endpoint_label(&self) -> String;
    fn framing_mode(&self) -> FramingMode {
        FramingMode::Checksum16Header
    }
    fn set_timeout(&mut self, timeout: Duration) -> Result<()>;
    fn send_raw(&mut self, data: &[u8]) -> Result<usize>;
    fn recv_raw(&mut self, buf: &mut [u8]) -> Result<usize>;
    fn purge(&mut self) -> Result<()>;

    /// Purges stale buffers, sends `tx`, and reads the controller reply into `rx_buf`.
    fn exchange(&mut self, tx: &[u8], rx_buf: &mut [u8]) -> Result<usize> {
        self.purge()?;
        self.send_raw(tx)?;
        self.recv_raw(rx_buf)
    }
}

/// Deterministic in-memory transport for unit/integration testing without physical hardware.
#[derive(Debug)]
pub struct MockTransport {
    connected: bool,
    label: String,
    timeout: Duration,
    framing: FramingMode,
    pub sent_frames: Vec<Vec<u8>>,
    rx_queue: VecDeque<std::result::Result<Vec<u8>, MockErrorKind>>,
    connect_error: Option<MockErrorKind>,
}

impl Default for MockTransport {
    fn default() -> Self {
        Self {
            connected: false,
            label: "MOCK".to_string(),
            timeout: Duration::from_millis(DEFAULT_TIMEOUT_MS),
            framing: FramingMode::Checksum16Header,
            sent_frames: Vec::new(),
            rx_queue: VecDeque::new(),
            connect_error: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MockErrorKind {
    Timeout,
    DeviceBusy,
    PortOccupied,
}

impl MockErrorKind {
    fn into_error(self, label: &str) -> LaserError {
        match self {
            MockErrorKind::Timeout => LaserError::Timeout,
            MockErrorKind::DeviceBusy => LaserError::DeviceBusy,
            MockErrorKind::PortOccupied => LaserError::PortOccupied(label.to_string()),
        }
    }
}

impl MockTransport {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            ..Self::default()
        }
    }

    pub fn with_framing(mut self, framing: FramingMode) -> Self {
        self.framing = framing;
        self
    }

    pub fn push_rx_ok(&mut self, bytes: Vec<u8>) {
        self.rx_queue.push_back(Ok(bytes));
    }

    pub fn push_rx_err(&mut self, err: MockErrorKind) {
        self.rx_queue.push_back(Err(err));
    }

    pub fn fail_connect_with(&mut self, err: MockErrorKind) {
        self.connect_error = Some(err);
    }
}

impl LaserTransport for MockTransport {
    fn connect(&mut self) -> Result<()> {
        if let Some(err) = self.connect_error {
            return Err(err.into_error(&self.label));
        }
        self.connected = true;
        Ok(())
    }

    fn disconnect(&mut self) -> Result<()> {
        self.connected = false;
        Ok(())
    }

    fn is_connected(&self) -> bool {
        self.connected
    }

    fn endpoint_label(&self) -> String {
        self.label.clone()
    }

    fn framing_mode(&self) -> FramingMode {
        self.framing
    }

    fn set_timeout(&mut self, timeout: Duration) -> Result<()> {
        self.timeout = timeout;
        Ok(())
    }

    fn send_raw(&mut self, data: &[u8]) -> Result<usize> {
        if !self.connected {
            return Err(LaserError::NotConnected);
        }
        self.sent_frames.push(data.to_vec());
        Ok(data.len())
    }

    fn recv_raw(&mut self, buf: &mut [u8]) -> Result<usize> {
        if !self.connected {
            return Err(LaserError::NotConnected);
        }
        match self.rx_queue.pop_front() {
            Some(Ok(bytes)) => {
                let n = bytes.len().min(buf.len());
                buf[..n].copy_from_slice(&bytes[..n]);
                Ok(n)
            }
            Some(Err(err)) => Err(err.into_error(&self.label)),
            None => Err(LaserError::Timeout),
        }
    }

    fn purge(&mut self) -> Result<()> {
        if !self.connected {
            return Err(LaserError::NotConnected);
        }
        Ok(())
    }
}
