use thiserror::Error;

#[derive(Error, Debug)]
pub enum Error {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Protocol error: {0}")]
    Protocol(String),

    #[error("Checksum mismatch: expected {expected:#04x}, got {actual:#04x}")]
    Checksum { expected: u8, actual: u8 },

    #[error("Timeout waiting for response")]
    Timeout,

    #[error("Command not supported: {0:#04x}")]
    NotSupported(u8),

    #[error("Invalid packet: {0}")]
    InvalidPacket(String),

    #[error("Connection failed: {0}")]
    ConnectionFailed(String),

    #[error("Printer error: {0}")]
    PrinterError(String),

    #[error("Bluetooth error: {0}")]
    Bluetooth(String),

    #[error("Serial error: {0}")]
    Serial(String),
}

pub type Result<T> = std::result::Result<T, Error>;
