use thiserror::Error;

#[derive(Debug, Error)]
pub enum ImportError {
    #[error("unsupported file format: {0}")]
    UnsupportedFormat(String),

    #[error("failed to parse file: {0}")]
    ParseError(String),

    #[error(
        "external converter '{tool}' not found (required for {formats}). Install via: {install_hint}"
    )]
    ExternalToolMissing {
        tool: &'static str,
        formats: &'static str,
        install_hint: &'static str,
    },

    #[error("external converter '{tool}' failed: {message}")]
    ExternalToolFailed { tool: &'static str, message: String },

    #[error("CAD error: {0}")]
    Cad(#[from] bw_cad::CadError),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, ImportError>;
