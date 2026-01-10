use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use btleplug::api::{
    Central, CentralEvent, CharPropFlags, Characteristic, Manager as _, Peripheral as _,
    ScanFilter, WriteType,
};
use btleplug::platform::{Adapter, Manager, Peripheral};
use futures::stream::StreamExt;
use tokio::sync::Mutex;
use tracing::{debug, info};
use uuid::Uuid;

use crate::error::{Error, Result};

use super::Transport;

const SCAN_TIMEOUT: Duration = Duration::from_secs(10);
const KNOWN_PREFIXES: &[&str] = &["D11", "D110", "B1", "B18", "B21", "B21_Pro", "NIIMBOT"];

pub struct BluetoothTransport {
    peripheral: Peripheral,
    write_char: Characteristic,
    notify_char: Characteristic,
    buffer: Arc<Mutex<Vec<u8>>>,
}

impl BluetoothTransport {
    pub async fn scan_and_connect(name_filter: Option<&str>) -> Result<Self> {
        let manager = Manager::new()
            .await
            .map_err(|e| Error::Bluetooth(e.to_string()))?;

        let adapters = manager
            .adapters()
            .await
            .map_err(|e| Error::Bluetooth(e.to_string()))?;

        let adapter = adapters
            .into_iter()
            .next()
            .ok_or_else(|| Error::Bluetooth("no bluetooth adapter found".to_string()))?;

        let peripheral = Self::find_printer(&adapter, name_filter).await?;
        Self::connect_to_peripheral(peripheral).await
    }

    pub async fn connect_by_address(address: &str) -> Result<Self> {
        let manager = Manager::new()
            .await
            .map_err(|e| Error::Bluetooth(e.to_string()))?;

        let adapters = manager
            .adapters()
            .await
            .map_err(|e| Error::Bluetooth(e.to_string()))?;

        let adapter = adapters
            .into_iter()
            .next()
            .ok_or_else(|| Error::Bluetooth("no bluetooth adapter found".to_string()))?;

        adapter
            .start_scan(ScanFilter::default())
            .await
            .map_err(|e| Error::Bluetooth(e.to_string()))?;

        tokio::time::sleep(Duration::from_secs(3)).await;

        let peripherals = adapter
            .peripherals()
            .await
            .map_err(|e| Error::Bluetooth(e.to_string()))?;

        let peripheral = peripherals
            .into_iter()
            .find(|p| p.address().to_string().to_lowercase() == address.to_lowercase())
            .ok_or_else(|| {
                Error::Bluetooth(format!("device with address {} not found", address))
            })?;

        adapter
            .stop_scan()
            .await
            .map_err(|e| Error::Bluetooth(e.to_string()))?;

        Self::connect_to_peripheral(peripheral).await
    }

    async fn find_printer(adapter: &Adapter, name_filter: Option<&str>) -> Result<Peripheral> {
        let mut events = adapter
            .events()
            .await
            .map_err(|e| Error::Bluetooth(e.to_string()))?;

        adapter
            .start_scan(ScanFilter::default())
            .await
            .map_err(|e| Error::Bluetooth(e.to_string()))?;

        let deadline = tokio::time::Instant::now() + SCAN_TIMEOUT;

        while tokio::time::Instant::now() < deadline {
            let timeout_result = tokio::time::timeout(
                deadline - tokio::time::Instant::now(),
                events.next(),
            )
            .await;

            match timeout_result {
                Ok(Some(CentralEvent::DeviceDiscovered(id))) => {
                    let peripherals = adapter
                        .peripherals()
                        .await
                        .map_err(|e| Error::Bluetooth(e.to_string()))?;

                    if let Some(peripheral) = peripherals.into_iter().find(|p| p.id() == id) {
                        if let Ok(Some(props)) = peripheral.properties().await {
                            if let Some(name) = props.local_name {
                                let matches = match name_filter {
                                    Some(filter) => name.contains(filter),
                                    None => KNOWN_PREFIXES.iter().any(|p| name.starts_with(p)),
                                };

                                if matches {
                                    info!("Found printer: {}", name);
                                    adapter
                                        .stop_scan()
                                        .await
                                        .map_err(|e| Error::Bluetooth(e.to_string()))?;
                                    return Ok(peripheral);
                                }
                            }
                        }
                    }
                }
                Ok(_) => continue,
                Err(_) => break,
            }
        }

        adapter
            .stop_scan()
            .await
            .map_err(|e| Error::Bluetooth(e.to_string()))?;

        Err(Error::Bluetooth("no NIIMBOT printer found".to_string()))
    }

    async fn connect_to_peripheral(peripheral: Peripheral) -> Result<Self> {
        info!("Connecting to peripheral...");

        peripheral
            .connect()
            .await
            .map_err(|e| Error::Bluetooth(e.to_string()))?;

        info!("Discovering services...");

        peripheral
            .discover_services()
            .await
            .map_err(|e| Error::Bluetooth(e.to_string()))?;

        let characteristics = peripheral.characteristics();

        debug!("Found {} characteristics", characteristics.len());
        for c in &characteristics {
            debug!(
                "  UUID: {}, properties: {:?}",
                c.uuid, c.properties
            );
        }

        // NIIMBOT printers typically use:
        // - 0000ff02 for writing
        // - 0000ff01 for notifications
        // Or service 0000ff00 with similar pattern

        // Standard characteristic UUIDs
        let ff01 = Uuid::from_u128(0x0000ff01_0000_1000_8000_00805f9b34fb);
        let ff02 = Uuid::from_u128(0x0000ff02_0000_1000_8000_00805f9b34fb);

        let (notify_char, write_char) = if let (Some(notify), Some(write)) = (
            characteristics.iter().find(|c| c.uuid == ff01),
            characteristics.iter().find(|c| c.uuid == ff02),
        ) {
            info!("Using ff01/ff02 characteristic pair");
            (notify.clone(), write.clone())
        } else {
            // Fallback: find any suitable characteristics
            let notify_char = characteristics
                .iter()
                .find(|c| c.properties.contains(CharPropFlags::NOTIFY))
                .cloned()
                .ok_or_else(|| Error::Bluetooth("no NOTIFY characteristic found".to_string()))?;

            let write_char = characteristics
                .iter()
                .find(|c| c.properties.contains(CharPropFlags::WRITE_WITHOUT_RESPONSE))
                .cloned()
                .ok_or_else(|| {
                    Error::Bluetooth("no WRITE_WITHOUT_RESPONSE characteristic found".to_string())
                })?;

            (notify_char, write_char)
        };

        info!(
            "Using notify: {} (service: {})",
            notify_char.uuid, notify_char.service_uuid
        );
        info!(
            "Using write: {} (service: {})",
            write_char.uuid, write_char.service_uuid
        );

        let buffer = Arc::new(Mutex::new(Vec::new()));
        let buffer_clone = Arc::clone(&buffer);

        peripheral
            .subscribe(&notify_char)
            .await
            .map_err(|e| Error::Bluetooth(e.to_string()))?;

        info!("Subscribed to notifications");

        let peripheral_clone = peripheral.clone();
        tokio::spawn(async move {
            let mut notification_stream = match peripheral_clone.notifications().await {
                Ok(stream) => stream,
                Err(_) => return,
            };

            while let Some(data) = notification_stream.next().await {
                debug!("Received {} bytes", data.value.len());
                let mut buf = buffer_clone.lock().await;
                buf.extend_from_slice(&data.value);
            }
        });

        Ok(Self {
            peripheral,
            write_char,
            notify_char,
            buffer,
        })
    }

    pub async fn list_devices() -> Result<Vec<BluetoothDeviceInfo>> {
        let manager = Manager::new()
            .await
            .map_err(|e| Error::Bluetooth(e.to_string()))?;

        let adapters = manager
            .adapters()
            .await
            .map_err(|e| Error::Bluetooth(e.to_string()))?;

        let adapter = adapters
            .into_iter()
            .next()
            .ok_or_else(|| Error::Bluetooth("no bluetooth adapter found".to_string()))?;

        adapter
            .start_scan(ScanFilter::default())
            .await
            .map_err(|e| Error::Bluetooth(e.to_string()))?;

        tokio::time::sleep(Duration::from_secs(5)).await;

        let peripherals = adapter
            .peripherals()
            .await
            .map_err(|e| Error::Bluetooth(e.to_string()))?;

        let mut devices = Vec::new();

        for peripheral in peripherals {
            if let Ok(Some(props)) = peripheral.properties().await {
                if let Some(name) = props.local_name {
                    if KNOWN_PREFIXES.iter().any(|p| name.starts_with(p)) {
                        devices.push(BluetoothDeviceInfo {
                            name,
                            address: peripheral.address().to_string(),
                        });
                    }
                }
            }
        }

        adapter
            .stop_scan()
            .await
            .map_err(|e| Error::Bluetooth(e.to_string()))?;

        Ok(devices)
    }
}

#[derive(Debug, Clone)]
pub struct BluetoothDeviceInfo {
    pub name: String,
    pub address: String,
}

#[async_trait]
impl Transport for BluetoothTransport {
    async fn send(&mut self, data: &[u8]) -> Result<()> {
        debug!("Sending {} bytes", data.len());
        self.peripheral
            .write(&self.write_char, data, WriteType::WithoutResponse)
            .await
            .map_err(|e| Error::Bluetooth(e.to_string()))?;
        Ok(())
    }

    async fn receive(&mut self, timeout: Duration) -> Result<Vec<u8>> {
        let deadline = tokio::time::Instant::now() + timeout;

        loop {
            {
                let mut buf = self.buffer.lock().await;
                if !buf.is_empty() {
                    let data = std::mem::take(&mut *buf);
                    return Ok(data);
                }
            }

            if tokio::time::Instant::now() >= deadline {
                return Err(Error::Timeout);
            }

            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }

    async fn close(&mut self) -> Result<()> {
        self.peripheral
            .unsubscribe(&self.notify_char)
            .await
            .map_err(|e| Error::Bluetooth(e.to_string()))?;

        self.peripheral
            .disconnect()
            .await
            .map_err(|e| Error::Bluetooth(e.to_string()))?;

        Ok(())
    }
}
