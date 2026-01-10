use async_trait::async_trait;
use std::time::Duration;
use tracing::debug;

use crate::error::Result;
use crate::packet::{Packet, PacketParser};

#[cfg(feature = "serial")]
pub mod serial;

#[cfg(feature = "bluetooth")]
pub mod bluetooth;

#[cfg(feature = "serial")]
pub use serial::SerialTransport;

#[cfg(feature = "bluetooth")]
pub use bluetooth::{BluetoothDeviceInfo, BluetoothTransport};

pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(5);

#[async_trait]
pub trait Transport: Send + Sync {
    async fn send(&mut self, data: &[u8]) -> Result<()>;
    async fn receive(&mut self, timeout: Duration) -> Result<Vec<u8>>;
    async fn close(&mut self) -> Result<()>;
}

#[async_trait]
impl Transport for Box<dyn Transport> {
    async fn send(&mut self, data: &[u8]) -> Result<()> {
        (**self).send(data).await
    }

    async fn receive(&mut self, timeout: Duration) -> Result<Vec<u8>> {
        (**self).receive(timeout).await
    }

    async fn close(&mut self) -> Result<()> {
        (**self).close().await
    }
}

pub struct PacketTransport<T: Transport> {
    transport: T,
    parser: PacketParser,
}

impl<T: Transport> PacketTransport<T> {
    pub fn new(transport: T) -> Self {
        Self {
            transport,
            parser: PacketParser::new(),
        }
    }

    pub async fn send_raw(&mut self, data: &[u8]) -> Result<()> {
        debug!(">>> Sending raw {} bytes: {:02x?}", data.len(), data);
        self.transport.send(data).await
    }

    pub async fn send_packet(&mut self, packet: &Packet) -> Result<()> {
        let data = packet.encode();
        debug!(">>> Sending packet: cmd={:#04x}, data_len={}, data={:02x?}",
               packet.command, packet.data.len(), &packet.data);
        self.transport.send(&data).await
    }

    pub async fn send_packet_with_prefix(&mut self, packet: &Packet) -> Result<()> {
        let data = packet.encode_with_prefix(true);
        debug!(">>> Sending packet with prefix: cmd={:#04x}, data_len={}, data={:02x?}",
               packet.command, packet.data.len(), &packet.data);
        self.transport.send(&data).await
    }

    pub async fn receive_packet(&mut self, timeout: Duration) -> Result<Packet> {
        loop {
            if let Some(result) = self.parser.try_parse() {
                let packet = result?;
                debug!("<<< Received packet: cmd={:#04x}, data_len={}, data={:02x?}",
                       packet.command, packet.data.len(), &packet.data);
                return Ok(packet);
            }

            let data = self.transport.receive(timeout).await?;
            debug!("<<< Received raw {} bytes: {:02x?}", data.len(), data);
            self.parser.feed(&data);
        }
    }

    pub async fn send_and_receive(&mut self, packet: &Packet, timeout: Duration) -> Result<Packet> {
        self.send_packet(packet).await?;
        self.receive_packet(timeout).await
    }

    pub async fn close(&mut self) -> Result<()> {
        self.transport.close().await
    }

    pub fn into_inner(self) -> T {
        self.transport
    }
}
