use std::path::Path;
use std::time::Duration;

use async_trait::async_trait;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio_serial::{SerialPortBuilderExt, SerialStream};

use crate::error::{Error, Result};

use super::Transport;

const BAUD_RATE: u32 = 115200;
const READ_BUFFER_SIZE: usize = 1024;

pub struct SerialTransport {
    port: SerialStream,
}

impl SerialTransport {
    pub async fn new<P: AsRef<Path>>(path: P) -> Result<Self> {
        let path_str = path
            .as_ref()
            .to_str()
            .ok_or_else(|| Error::Serial("invalid path".to_string()))?;

        let port = tokio_serial::new(path_str, BAUD_RATE)
            .open_native_async()
            .map_err(|e| Error::Serial(e.to_string()))?;

        Ok(Self { port })
    }

    pub fn list_ports() -> Result<Vec<String>> {
        let ports = tokio_serial::available_ports()
            .map_err(|e| Error::Serial(e.to_string()))?;

        Ok(ports.into_iter().map(|p| p.port_name).collect())
    }
}

#[async_trait]
impl Transport for SerialTransport {
    async fn send(&mut self, data: &[u8]) -> Result<()> {
        self.port.write_all(data).await?;
        self.port.flush().await?;
        Ok(())
    }

    async fn receive(&mut self, timeout: Duration) -> Result<Vec<u8>> {
        let mut buffer = vec![0u8; READ_BUFFER_SIZE];

        let n = tokio::time::timeout(timeout, self.port.read(&mut buffer))
            .await
            .map_err(|_| Error::Timeout)?
            .map_err(Error::Io)?;

        buffer.truncate(n);
        Ok(buffer)
    }

    async fn close(&mut self) -> Result<()> {
        Ok(())
    }
}
