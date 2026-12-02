use crate::transport::{Direction, LaserTransport, WireTap, WireTapEvent, DEFAULT_TIMEOUT_MS};
use bw_protocol::{FramingMode, LaserError, Result, MAX_UDP_RX_BUFFER};
use serde::{Deserialize, Serialize};
use std::io::ErrorKind;
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, UdpSocket};
use std::time::Duration;

/// Default controller UDP port used as initial preset (configurable per controller model).
pub const DEFAULT_DEVICE_UDP_PORT: u16 = 50_200;
/// Default local bind UDP port used as initial preset (configurable per controller model).
pub const DEFAULT_LOCAL_UDP_PORT: u16 = 40_200;

/// Configuration for UDP IPv4 communication mirroring `Network.dll`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UdpConfig {
    pub device_ip: Ipv4Addr,
    pub device_port: u16,
    pub local_ip: Ipv4Addr,
    pub local_port: u16,
    pub timeout: Duration,
    pub max_retries: u8,
}

impl UdpConfig {
    /// Validates LaserSoft's networking rule: `device_ip` cannot equal `local_ip` (`STR_MSG_NET_LOCAL_SMAE`)
    /// and ports must be non-zero.
    pub fn new(
        device_ip: Ipv4Addr,
        device_port: u16,
        local_ip: Ipv4Addr,
        local_port: u16,
        timeout: Duration,
        max_retries: u8,
    ) -> Result<Self> {
        if device_ip == local_ip {
            return Err(LaserError::LocalIpCollision(device_ip.to_string()));
        }
        if device_port == 0 || local_port == 0 {
            return Err(LaserError::InvalidParameter(
                "UDP device_port and local_port must be > 0".to_string(),
            ));
        }
        Ok(Self {
            device_ip,
            device_port,
            local_ip,
            local_port,
            timeout,
            max_retries,
        })
    }

    /// Preset using `50200`/`40200` ports and LaserSoft's verified 5000 ms timeout.
    pub fn lasersoft_default(device_ip: Ipv4Addr, local_ip: Ipv4Addr) -> Result<Self> {
        Self::new(
            device_ip,
            DEFAULT_DEVICE_UDP_PORT,
            local_ip,
            DEFAULT_LOCAL_UDP_PORT,
            Duration::from_millis(DEFAULT_TIMEOUT_MS),
            2,
        )
    }

    /// Internal/diagnostic constructor allowing loopback tests on `127.0.0.1` with ephemeral ports (`0`).
    pub fn new_for_loopback(device_port: u16, local_port: u16, timeout: Duration) -> Self {
        Self {
            device_ip: Ipv4Addr::LOCALHOST,
            device_port,
            local_ip: Ipv4Addr::LOCALHOST,
            local_port,
            timeout,
            max_retries: 0,
        }
    }
}

/// UDP IPv4 transport backed by `std::net::UdpSocket` (zero async runtime overhead).
pub struct UdpNetworkTransport {
    config: UdpConfig,
    socket: Option<UdpSocket>,
    bound_addr: Option<SocketAddr>,
    wire_tap: Option<WireTap>,
}

impl UdpNetworkTransport {
    pub fn new(config: UdpConfig) -> Self {
        Self {
            config,
            socket: None,
            bound_addr: None,
            wire_tap: None,
        }
    }

    pub fn with_wire_tap(mut self, tap: WireTap) -> Self {
        self.wire_tap = Some(tap);
        self
    }

    pub fn local_addr(&self) -> Option<SocketAddr> {
        self.bound_addr
    }
}

impl LaserTransport for UdpNetworkTransport {
    fn connect(&mut self) -> Result<()> {
        let bind_addr = SocketAddrV4::new(self.config.local_ip, self.config.local_port);
        let socket = UdpSocket::bind(bind_addr).map_err(|e| match e.kind() {
            ErrorKind::AddrInUse | ErrorKind::PermissionDenied => {
                LaserError::PortOccupied(bind_addr.to_string())
            }
            _ => LaserError::Io(e),
        })?;
        socket.set_read_timeout(Some(self.config.timeout))?;
        socket.set_write_timeout(Some(self.config.timeout))?;
        self.bound_addr = socket.local_addr().ok();
        tracing::debug!(
            device = %self.config.device_ip,
            device_port = self.config.device_port,
            local = ?self.bound_addr,
            "UDP transport bound"
        );
        self.socket = Some(socket);
        Ok(())
    }

    fn disconnect(&mut self) -> Result<()> {
        self.socket = None;
        self.bound_addr = None;
        Ok(())
    }

    fn is_connected(&self) -> bool {
        self.socket.is_some()
    }

    fn endpoint_label(&self) -> String {
        format!(
            "UDP:{}:{} (local {}:{})",
            self.config.device_ip,
            self.config.device_port,
            self.config.local_ip,
            self.bound_addr
                .map(|a| a.port())
                .unwrap_or(self.config.local_port)
        )
    }

    fn framing_mode(&self) -> FramingMode {
        FramingMode::Checksum16Header
    }

    fn set_timeout(&mut self, timeout: Duration) -> Result<()> {
        self.config.timeout = timeout;
        if let Some(socket) = &self.socket {
            socket.set_read_timeout(Some(timeout))?;
            socket.set_write_timeout(Some(timeout))?;
        }
        Ok(())
    }

    fn send_raw(&mut self, data: &[u8]) -> Result<usize> {
        let socket = self.socket.as_ref().ok_or(LaserError::NotConnected)?;
        let target = SocketAddrV4::new(self.config.device_ip, self.config.device_port);
        let n = socket.send_to(data, target).map_err(|e| match e.kind() {
            ErrorKind::TimedOut | ErrorKind::WouldBlock => LaserError::Timeout,
            _ => LaserError::Io(e),
        })?;
        if let Some(tap) = &self.wire_tap {
            tap(&WireTapEvent {
                direction: Direction::Tx,
                bytes: data[..n].to_vec(),
            });
        }
        Ok(n)
    }

    fn recv_raw(&mut self, buf: &mut [u8]) -> Result<usize> {
        let socket = self.socket.as_ref().ok_or(LaserError::NotConnected)?;
        let capped_len = buf.len().min(MAX_UDP_RX_BUFFER);
        loop {
            match socket.recv_from(&mut buf[..capped_len]) {
                Ok((n, src)) => {
                    // Ignore spurious LAN broadcasts/packets from other hosts
                    if src.ip() != std::net::IpAddr::V4(self.config.device_ip) {
                        continue;
                    }
                    if let Some(tap) = &self.wire_tap {
                        tap(&WireTapEvent {
                            direction: Direction::Rx,
                            bytes: buf[..n].to_vec(),
                        });
                    }
                    return Ok(n);
                }
                Err(e) if matches!(e.kind(), ErrorKind::TimedOut | ErrorKind::WouldBlock) => {
                    return Err(LaserError::Timeout);
                }
                Err(e) => return Err(LaserError::Io(e)),
            }
        }
    }

    fn purge(&mut self) -> Result<()> {
        let socket = self.socket.as_ref().ok_or(LaserError::NotConnected)?;
        socket.set_nonblocking(true)?;
        let mut scratch = [0u8; 2048];
        while socket.recv_from(&mut scratch).is_ok() {}
        socket.set_nonblocking(false)?;
        socket.set_read_timeout(Some(self.config.timeout))?;
        Ok(())
    }

    fn exchange(&mut self, tx: &[u8], rx_buf: &mut [u8]) -> Result<usize> {
        let attempts = self.config.max_retries as usize + 1;
        let mut last_err = LaserError::Timeout;
        for _ in 0..attempts {
            self.purge()?;
            self.send_raw(tx)?;
            match self.recv_raw(rx_buf) {
                Ok(n) => return Ok(n),
                Err(LaserError::Timeout) => {
                    last_err = LaserError::Timeout;
                    continue;
                }
                Err(e) => return Err(e),
            }
        }
        Err(last_err)
    }
}
