use thiserror::Error;

/// Canonical error types mapped from LaserSoft V7.22.20 controller and CAM validations.
#[derive(Debug, Error)]
pub enum LaserError {
    #[error("no compatible laser controller device found")]
    NoDevice,

    #[error("serial port '{0}' is occupied by another process")]
    PortOccupied(String),

    #[error("controller is busy executing a job")]
    DeviceBusy,

    #[error("communication timeout waiting for controller response")]
    Timeout,

    #[error("transmission error: {0}")]
    Transmission(String),

    #[error("checksum mismatch: expected 0x{expected:04X}, got 0x{actual:04X}")]
    ChecksumMismatch { expected: u16, actual: u16 },

    #[error("controller internal memory is full")]
    InsufficientMemory,

    #[error("duplicate device address '{0}' already registered")]
    DuplicateDeviceAddress(String),

    #[error("device IP '{0}' cannot match local interface IP")]
    LocalIpCollision(String),

    #[error("invalid parameter: {0}")]
    InvalidParameter(String),

    #[error("controller filename '{actual}' bytes exceeds limit of {max} bytes")]
    FilenameTooLong { max: usize, actual: usize },

    #[error("engrave layer cannot contain unclosed vector shapes")]
    UnclosedShapeInEngrave,

    #[error("controller session is not connected")]
    NotConnected,

    #[error("machine locked by commercial period {period}")]
    MachineLocked { period: u8 },

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, LaserError>;
