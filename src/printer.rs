use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::Mutex;
use tokio::task::JoinHandle;
use tracing::{debug, info, warn};

use crate::command::{
    AutoShutdownTime, ConnectResult, HeartbeatType, LabelType, PrinterInfoType, RequestCommand,
    ResponseCommand,
};
use crate::error::{Error, Result};
use crate::image::PrintImage;
use crate::packet::Packet;
use crate::transport::{PacketTransport, Transport, DEFAULT_TIMEOUT};

const PRINT_STATUS_POLL_INTERVAL: Duration = Duration::from_millis(100);

#[derive(Debug, Clone, Default)]
pub struct PrinterInfo {
    pub density: Option<u8>,
    pub speed: Option<u8>,
    pub label_type: Option<LabelType>,
    pub battery_level: Option<u8>,
    pub serial_number: Option<String>,
    pub software_version: Option<String>,
    pub hardware_version: Option<String>,
    pub bluetooth_address: Option<String>,
    pub auto_shutdown: Option<AutoShutdownTime>,
}

#[derive(Debug, Clone)]
pub struct HeartbeatResponse {
    pub heartbeat_type: HeartbeatType,
    pub closing_state: Option<u8>,
    pub power_level: Option<u8>,
    pub paper_state: Option<u8>,
    pub rfid_read_state: Option<u8>,
}

#[derive(Debug, Clone, Default)]
pub struct PrintOptions {
    pub density: Option<u8>,
    pub label_type: Option<LabelType>,
    pub quantity: Option<u16>,
}

pub struct Printer<T: Transport> {
    transport: Arc<Mutex<PacketTransport<T>>>,
    timeout: Duration,
    heartbeat_task: Option<JoinHandle<()>>,
    heartbeat_cancel: Arc<AtomicBool>,
}

impl<T: Transport + 'static> Printer<T> {
    pub async fn connect(transport: T) -> Result<Self> {
        let transport = Arc::new(Mutex::new(PacketTransport::new(transport)));
        let heartbeat_cancel = Arc::new(AtomicBool::new(false));

        let mut printer = Self {
            transport: transport.clone(),
            timeout: DEFAULT_TIMEOUT,
            heartbeat_task: None,
            heartbeat_cancel: heartbeat_cancel.clone(),
        };

        printer.send_connect().await?;
        info!("Connected to printer");

        // Start background heartbeat task
        let transport_clone = transport.clone();
        let cancel_clone = heartbeat_cancel.clone();
        let timeout = printer.timeout;

        let heartbeat_task = tokio::spawn(async move {
            loop {
                // Check if we should stop
                if cancel_clone.load(Ordering::Relaxed) {
                    debug!("Heartbeat task stopping");
                    break;
                }

                // Send heartbeat
                let packet = Packet::from_command(RequestCommand::Heartbeat, vec![1]);
                let mut transport = transport_clone.lock().await;
                match transport.send_and_receive(&packet, timeout).await {
                    Ok(response) => {
                        debug!("Heartbeat sent: cmd={:#04x}", response.command);
                    }
                    Err(e) => {
                        warn!("Heartbeat failed: {:?}", e);
                    }
                }
                drop(transport); // Release lock before sleeping

                // Wait 2 seconds or until cancelled
                tokio::time::sleep(Duration::from_secs(2)).await;
            }
        });

        printer.heartbeat_task = Some(heartbeat_task);

        Ok(printer)
    }

    pub fn set_timeout(&mut self, timeout: Duration) {
        self.timeout = timeout;
    }

    async fn send_connect(&mut self) -> Result<()> {
        let packet = Packet::from_command(RequestCommand::Connect, vec![1]);
        let data = packet.encode_with_prefix(true);
        let mut transport = self.transport.lock().await;
        transport.send_raw(&data).await?;

        let response = transport.receive_packet(self.timeout).await?;

        debug!(
            "Connect response: cmd={:#04x}, data={:?}",
            response.command, response.data
        );

        if response.command != ResponseCommand::Connect as u8 {
            return Err(Error::Protocol(format!(
                "unexpected response to Connect: {:#04x}",
                response.command
            )));
        }

        if let Some(&result_byte) = response.data.first() {
            debug!("Connect result byte: {}", result_byte);
            match ConnectResult::from_u8(result_byte) {
                Some(ConnectResult::Success) => Ok(()),
                Some(ConnectResult::Busy) => {
                    Err(Error::ConnectionFailed("printer is busy".to_string()))
                }
                Some(ConnectResult::Failed) => {
                    Err(Error::ConnectionFailed("connection rejected".to_string()))
                }
                None => {
                    // Some printers return different success values
                    warn!("Unknown connect result: {}, assuming success", result_byte);
                    Ok(())
                }
            }
        } else {
            Err(Error::Protocol("empty Connect response".to_string()))
        }
    }

    pub async fn get_info(&mut self, info_type: PrinterInfoType) -> Result<Vec<u8>> {
        let packet = Packet::from_command(RequestCommand::PrinterInfo, vec![info_type as u8]);
        let mut transport = self.transport.lock().await;
        let response = transport.send_and_receive(&packet, self.timeout).await?;

        Ok(response.data)
    }

    pub async fn get_printer_info(&mut self) -> Result<PrinterInfo> {
        let mut info = PrinterInfo::default();

        if let Ok(data) = self.get_info(PrinterInfoType::Density).await {
            info.density = data.first().copied();
        }

        if let Ok(data) = self.get_info(PrinterInfoType::Speed).await {
            info.speed = data.first().copied();
        }

        if let Ok(data) = self.get_info(PrinterInfoType::LabelType).await {
            if let Some(&val) = data.first() {
                info.label_type = LabelType::from_u8(val);
            }
        }

        if let Ok(data) = self.get_info(PrinterInfoType::BatteryLevel).await {
            info.battery_level = data.first().copied();
        }

        if let Ok(data) = self.get_info(PrinterInfoType::SerialNumber).await {
            info.serial_number = Some(String::from_utf8_lossy(&data).to_string());
        }

        if let Ok(data) = self.get_info(PrinterInfoType::SoftwareVersion).await {
            info.software_version = Self::parse_version(&data);
        }

        if let Ok(data) = self.get_info(PrinterInfoType::HardwareVersion).await {
            info.hardware_version = Self::parse_version(&data);
        }

        if let Ok(data) = self.get_info(PrinterInfoType::BluetoothAddress).await {
            info.bluetooth_address = Some(
                data.iter()
                    .map(|b| format!("{:02X}", b))
                    .collect::<Vec<_>>()
                    .join(":"),
            );
        }

        if let Ok(data) = self.get_info(PrinterInfoType::AutoShutdownTime).await {
            if let Some(&val) = data.first() {
                info.auto_shutdown = AutoShutdownTime::from_u8(val);
            }
        }

        Ok(info)
    }

    fn parse_version(data: &[u8]) -> Option<String> {
        if data.len() >= 2 {
            Some(format!("{}.{}", data[0], data[1]))
        } else if data.len() == 1 {
            Some(format!("{}.0", data[0]))
        } else {
            None
        }
    }

    pub async fn get_battery(&mut self) -> Result<u8> {
        let data = self.get_info(PrinterInfoType::BatteryLevel).await?;
        data.first()
            .copied()
            .ok_or_else(|| Error::Protocol("empty battery response".to_string()))
    }

    pub async fn get_serial(&mut self) -> Result<String> {
        let data = self.get_info(PrinterInfoType::SerialNumber).await?;
        Ok(String::from_utf8_lossy(&data).to_string())
    }

    pub async fn set_density(&mut self, density: u8) -> Result<()> {
        let density = density.clamp(1, 5);
        let packet = Packet::from_command(RequestCommand::SetDensity, vec![density]);
        let mut transport = self.transport.lock().await;
        let response = transport.send_and_receive(&packet, self.timeout).await?;

        if response.command == ResponseCommand::SetDensity as u8 {
            debug!("Density set to {}", density);
            Ok(())
        } else {
            Err(Error::Protocol("failed to set density".to_string()))
        }
    }

    pub async fn set_label_type(&mut self, label_type: LabelType) -> Result<()> {
        let packet = Packet::from_command(RequestCommand::SetLabelType, vec![label_type as u8]);
        let mut transport = self.transport.lock().await;
        let response = transport.send_and_receive(&packet, self.timeout).await?;

        if response.command == ResponseCommand::SetLabelType as u8 {
            debug!("Label type set to {:?}", label_type);
            Ok(())
        } else {
            Err(Error::Protocol("failed to set label type".to_string()))
        }
    }

    pub async fn set_auto_shutdown(&mut self, time: AutoShutdownTime) -> Result<()> {
        let packet = Packet::from_command(RequestCommand::SetAutoShutdownTime, vec![time as u8]);
        let mut transport = self.transport.lock().await;
        let response = transport.send_and_receive(&packet, self.timeout).await?;

        if response.command == ResponseCommand::SetAutoShutdownTime as u8 {
            debug!("Auto shutdown time set to {:?}", time);
            Ok(())
        } else {
            Err(Error::Protocol(
                "failed to set auto shutdown time".to_string(),
            ))
        }
    }

    pub async fn heartbeat(&mut self) -> Result<HeartbeatResponse> {
        let packet = Packet::from_command(RequestCommand::Heartbeat, vec![1]);
        let mut transport = self.transport.lock().await;
        let response = transport.send_and_receive(&packet, self.timeout).await?;

        let heartbeat_type = match response.command {
            x if x == ResponseCommand::HeartbeatBasic as u8 => HeartbeatType::Basic,
            x if x == ResponseCommand::HeartbeatAdvanced1 as u8 => HeartbeatType::Advanced1,
            x if x == ResponseCommand::HeartbeatAdvanced2 as u8 => HeartbeatType::Advanced2,
            x if x == ResponseCommand::HeartbeatUnknown as u8 => HeartbeatType::Unknown,
            _ => {
                return Err(Error::Protocol(format!(
                    "unexpected heartbeat response: {:#04x}",
                    response.command
                )))
            }
        };

        let mut hr = HeartbeatResponse {
            heartbeat_type,
            closing_state: None,
            power_level: None,
            paper_state: None,
            rfid_read_state: None,
        };

        match response.data.len() {
            10 | 13 | 19 | 20 => {
                hr.closing_state = response.data.first().copied();
                hr.power_level = response.data.get(1).copied();
                hr.paper_state = response.data.get(2).copied();
                hr.rfid_read_state = response.data.get(3).copied();
            }
            _ => {
                warn!("unexpected heartbeat data length: {}", response.data.len());
            }
        }

        Ok(hr)
    }

    /// Clear the print buffer - useful to reset printer state
    pub async fn print_clear(&mut self) -> Result<()> {
        let packet = Packet::simple(RequestCommand::PrintClear);
        let mut transport = self.transport.lock().await;
        match transport
            .send_and_receive(&packet, Duration::from_millis(500))
            .await
        {
            Ok(response) => {
                debug!("Print buffer cleared: cmd={:#04x}", response.command);
            }
            Err(_) => {
                debug!("Print buffer cleared (no response)");
            }
        }
        Ok(())
    }

    pub async fn print_start(&mut self) -> Result<()> {
        let packet = Packet::simple(RequestCommand::PrintStart);
        let mut transport = self.transport.lock().await;
        let response = transport.send_and_receive(&packet, self.timeout).await?;

        if response.command == ResponseCommand::PrintStart as u8 {
            debug!("Print started");
            Ok(())
        } else {
            Err(Error::Protocol("failed to start print".to_string()))
        }
    }

    /// Print start with 9 bytes payload (for B21_Pro and similar newer models)
    /// Data: [totalPages(2), 0, 0, 0, 0, pageColor, quality, flag]
    pub async fn print_start_9b(&mut self, total_pages: u16) -> Result<()> {
        let mut data = Vec::with_capacity(9);
        data.extend_from_slice(&total_pages.to_be_bytes()); // total pages
        data.push(0); // padding
        data.push(0); // padding
        data.push(0); // padding
        data.push(0); // padding
        data.push(0); // page color
        data.push(1); // quality
        data.push(0); // flag

        let packet = Packet::from_command(RequestCommand::PrintStart, data);
        let mut transport = self.transport.lock().await;
        let response = transport.send_and_receive(&packet, self.timeout).await?;

        if response.command == ResponseCommand::PrintStart as u8 {
            debug!("Print started (9b mode)");
            Ok(())
        } else {
            Err(Error::Protocol("failed to start print".to_string()))
        }
    }

    pub async fn print_end(&mut self) -> Result<()> {
        let packet = Packet::simple(RequestCommand::PrintEnd);
        let mut transport = self.transport.lock().await;
        match transport
            .send_and_receive(&packet, Duration::from_secs(2))
            .await
        {
            Ok(response) => {
                if response.command == ResponseCommand::PrintEnd as u8 {
                    debug!("Print ended (with response)");
                } else {
                    debug!("Print end: got response {:#04x}", response.command);
                }
            }
            Err(_) => {
                debug!("Print ended (no response)");
            }
        }
        Ok(())
    }

    pub async fn page_start(&mut self) -> Result<()> {
        let packet = Packet::simple(RequestCommand::PageStart);
        // Some printers don't respond to page_start, so we try with timeout
        // and continue if it fails
        let mut transport = self.transport.lock().await;
        match transport
            .send_and_receive(&packet, Duration::from_millis(500))
            .await
        {
            Ok(response) => {
                if response.command == ResponseCommand::PageStart as u8 {
                    debug!("Page started (with response)");
                } else {
                    debug!("Page start: unexpected response {:#04x}", response.command);
                }
            }
            Err(_) => {
                debug!("Page started (no response expected)");
            }
        }
        Ok(())
    }

    pub async fn page_end(&mut self) -> Result<()> {
        let packet = Packet::simple(RequestCommand::PageEnd);
        let mut transport = self.transport.lock().await;
        match transport
            .send_and_receive(&packet, Duration::from_millis(500))
            .await
        {
            Ok(response) => {
                if response.command == ResponseCommand::PageEnd as u8 {
                    debug!("Page ended (with response)");
                } else {
                    debug!("Page end: unexpected response {:#04x}", response.command);
                }
            }
            Err(_) => {
                debug!("Page ended (no response expected)");
            }
        }
        Ok(())
    }

    pub async fn set_page_size(&mut self, width: u16, height: u16) -> Result<()> {
        // Protocol documentation says height first, but B21_Pro seems to expect width first
        let mut data = Vec::with_capacity(4);
        data.extend_from_slice(&height.to_be_bytes());
        data.extend_from_slice(&width.to_be_bytes());

        let packet = Packet::from_command(RequestCommand::SetPageSize, data);
        let mut transport = self.transport.lock().await;
        match transport
            .send_and_receive(&packet, Duration::from_millis(500))
            .await
        {
            Ok(response) => {
                if response.command == ResponseCommand::SetPageSize as u8 {
                    debug!("Page size set to {}x{} (with response)", width, height);
                } else {
                    debug!("Page size: unexpected response {:#04x}", response.command);
                }
            }
            Err(_) => {
                debug!(
                    "Page size set to {}x{} (no response expected)",
                    width, height
                );
            }
        }
        Ok(())
    }

    /// Set page size with 13 bytes payload (for B21_Pro and similar newer models)
    /// Data: [rows(2), cols(2), copies(2), cutHeight(2), cutType(1), 0, sendAll(1), partHeight(2)]
    pub async fn set_page_size_13b(
        &mut self,
        width: u16,
        height: u16,
        quantity: u16,
    ) -> Result<()> {
        let mut data = Vec::with_capacity(13);
        data.extend_from_slice(&height.to_be_bytes()); // rows
        data.extend_from_slice(&width.to_be_bytes()); // cols
        data.extend_from_slice(&quantity.to_be_bytes()); // copies
        data.extend_from_slice(&0u16.to_be_bytes()); // cut height
        data.push(0); // cut type
        data.push(0); // reserved
        data.push(0); // send all - MUST be 1 for B21_Pro to print (despite documentation showing 0)
        data.extend_from_slice(&0u16.to_be_bytes()); // part height

        let packet = Packet::from_command(RequestCommand::SetPageSize, data);
        let mut transport = self.transport.lock().await;
        match transport
            .send_and_receive(&packet, Duration::from_millis(500))
            .await
        {
            Ok(response) => {
                debug!(
                    "Page size 13b response: cmd={:#04x}, data={:?}",
                    response.command, response.data
                );
                if response.command == ResponseCommand::SetPageSize as u8 {
                    debug!(
                        "Page size set to {}x{} qty={} (13b with response)",
                        width, height, quantity
                    );
                } else {
                    debug!(
                        "Page size 13b: unexpected response {:#04x}",
                        response.command
                    );
                }
            }
            Err(_) => {
                debug!(
                    "Page size set to {}x{} qty={} (13b no response)",
                    width, height, quantity
                );
            }
        }
        Ok(())
    }

    /// Send print status request and try to consume any response
    /// Used as a workaround for B21_Pro which may not respond properly on first packet after PrintStart
    pub async fn send_dummy_status(&mut self) -> Result<()> {
        let packet = Packet::simple(RequestCommand::PrintStatus);
        let mut transport = self.transport.lock().await;
        transport.send_packet(&packet).await?;
        debug!("Sent dummy status packet");
        // Try to receive response with short timeout to clear buffer
        match transport
            .receive_packet(Duration::from_millis(200))
            .await
        {
            Ok(response) => {
                debug!(
                    "Dummy status got response: cmd={:#04x}, data={:?}",
                    response.command, response.data
                );
            }
            Err(_) => {
                debug!("Dummy status: no response (expected for B21_Pro)");
            }
        }
        Ok(())
    }

    pub async fn set_quantity(&mut self, quantity: u16) -> Result<()> {
        let mut data = Vec::with_capacity(2);
        data.extend_from_slice(&quantity.to_be_bytes());

        let packet = Packet::from_command(RequestCommand::PrintQuantity, data);
        let mut transport = self.transport.lock().await;
        let response = transport.send_and_receive(&packet, self.timeout).await?;

        if response.command == ResponseCommand::PrintQuantity as u8 {
            debug!("Quantity set to {}", quantity);
            Ok(())
        } else {
            Err(Error::Protocol("failed to set quantity".to_string()))
        }
    }

    pub async fn get_print_status(&mut self) -> Result<PrintStatus> {
        let packet = Packet::simple(RequestCommand::PrintStatus);
        let mut transport = self.transport.lock().await;
        let response = transport.send_and_receive(&packet, self.timeout).await?;

        if response.command == ResponseCommand::PrintStatus as u8 {
            debug!("PrintStatus raw data: {:02x?}", response.data);
            let page = if response.data.len() >= 2 {
                u16::from_be_bytes([response.data[0], response.data[1]])
            } else {
                0
            };

            let progress = response.data.get(2).copied().unwrap_or(0);
            let total = response.data.get(3).copied().unwrap_or(0);

            Ok(PrintStatus {
                page,
                progress,
                total,
            })
        } else {
            Err(Error::Protocol("failed to get print status".to_string()))
        }
    }

    async fn wait_for_print_complete(&mut self) -> Result<()> {
        loop {
            let status = self.get_print_status().await?;
            debug!("Print status: {:?}", status);

            if status.progress >= status.total && status.total > 0 {
                return Ok(());
            }

            tokio::time::sleep(PRINT_STATUS_POLL_INTERVAL).await;
        }
    }

    pub async fn print_image(&mut self, image: &PrintImage) -> Result<()> {
        self.print_image_with_options(image, PrintOptions::default())
            .await
    }

    pub async fn print_image_with_options(
        &mut self,
        image: &PrintImage,
        options: PrintOptions,
    ) -> Result<()> {
        // Clear any previous print state
        self.print_clear().await?;

        if let Some(density) = options.density {
            self.set_density(density).await?;
        }

        if let Some(label_type) = options.label_type {
            self.set_label_type(label_type).await?;
        }

        self.print_start_9b(1).await?;
        self.send_dummy_status().await?;

        // self.page_start().await?;
        self.set_page_size_13b(image.width() - 7, image.height(), 1)
            .await?;

        let packets = image.to_row_packets();
        info!("Sending {} row packets", packets.len());

        let mut transport = self.transport.lock().await;
        for (i, packet) in packets.iter().enumerate() {
            transport.send_packet(packet).await?;
            // Add small delay every 10 packets to allow printer to process
            if (i + 1) % 10 == 0 {
                drop(transport); // Release lock temporarily
                tokio::time::sleep(Duration::from_millis(10)).await;
                transport = self.transport.lock().await; // Re-acquire lock
            }
        }
        drop(transport); // Release lock

        self.page_end().await?;

        // Wait a bit for the printer to process
        tokio::time::sleep(Duration::from_millis(1000)).await;

        // Try to wait for print completion, but don't fail if it times out
        if let Err(e) =
            tokio::time::timeout(Duration::from_secs(30), self.wait_for_print_complete()).await
        {
            warn!("Print status polling timed out: {:?}, assuming complete", e);
        }

        self.print_end().await?;

        info!("Print complete");
        Ok(())
    }

    /// Print image using D110MV4 workflow (for B21_Pro and similar newer models)
    /// This workflow skips pageStart and uses special printStart9b and setPageSize13b
    pub async fn print_image_b21_pro(
        &mut self,
        image: &PrintImage,
        options: PrintOptions,
    ) -> Result<()> {
        let density = options.density.unwrap_or(3);
        let label_type = options.label_type.unwrap_or(LabelType::WithGaps);
        let quantity = options.quantity.unwrap_or(1);

        // Clear any previous print state
        self.print_clear().await?;

        // D110MV4 workflow: setDensity -> setLabelType -> printStart9b
        self.set_density(density).await?;
        self.set_label_type(label_type).await?;
        self.print_start_9b(1).await?; // 1 page

        // B21_Pro workaround: send dummy status after PrintStart
        // The printer doesn't respond on first packet after PrintStart via Bluetooth
        self.send_dummy_status().await?;

        // Use 13b page size (no pageStart in this workflow)
        self.set_page_size_13b(image.width(), image.height(), quantity)
            .await?;

        let packets = image.to_row_packets();
        info!("Sending {} row packets (B21_Pro mode)", packets.len());

        let mut transport = self.transport.lock().await;
        for (i, packet) in packets.iter().enumerate() {
            // Log first few packets for debugging
            if i < 3 {
                debug!(
                    "Row packet {}: cmd={:#04x}, data_len={}, first_bytes={:02x?}",
                    i,
                    packet.command,
                    packet.data.len(),
                    &packet.data[..packet.data.len().min(16)]
                );
            }
            transport.send_packet(packet).await?;
            // Add small delay every 10 packets to allow printer to process
            if (i + 1) % 10 == 0 {
                drop(transport); // Release lock temporarily
                tokio::time::sleep(Duration::from_millis(5)).await;
                transport = self.transport.lock().await; // Re-acquire lock
            }
        }
        drop(transport); // Release lock

        self.page_end().await?;

        // Wait for completion
        tokio::time::sleep(Duration::from_millis(500)).await;

        if let Err(e) =
            tokio::time::timeout(Duration::from_secs(30), self.wait_for_print_complete()).await
        {
            warn!("Print status polling timed out: {:?}", e);
        }

        self.print_end().await?;

        // B21_Pro workaround: send heartbeat after PrintEnd
        // The printer drops the first packet after PrintEnd
        let heartbeat_packet = Packet::simple(RequestCommand::Heartbeat);
        let mut transport = self.transport.lock().await;
        let _ = transport.send_packet(&heartbeat_packet).await;

        info!("Print complete (B21_Pro mode)");
        Ok(())
    }

    pub async fn cancel_print(&mut self) -> Result<()> {
        let packet = Packet::simple(RequestCommand::CancelPrint);
        let mut transport = self.transport.lock().await;
        let response = transport.send_and_receive(&packet, self.timeout).await?;

        if response.command == ResponseCommand::CancelPrint as u8 {
            info!("Print cancelled");
            Ok(())
        } else {
            Err(Error::Protocol("failed to cancel print".to_string()))
        }
    }

    pub async fn print_test_page(&mut self) -> Result<()> {
        let packet = Packet::simple(RequestCommand::PrintTestPage);
        let mut transport = self.transport.lock().await;
        let response = transport.send_and_receive(&packet, self.timeout).await?;

        if response.command == ResponseCommand::PrintTestPage as u8 {
            info!("Test page printed");
            Ok(())
        } else {
            Err(Error::Protocol("failed to print test page".to_string()))
        }
    }

    pub async fn close(&mut self) -> Result<()> {
        // Signal heartbeat task to stop
        self.heartbeat_cancel.store(true, Ordering::Relaxed);

        // Wait for heartbeat task to finish
        if let Some(task) = self.heartbeat_task.take() {
            let _ = task.await;
        }

        // Close the transport
        let mut transport = self.transport.lock().await;
        transport.close().await
    }
}

#[derive(Debug, Clone)]
pub struct PrintStatus {
    pub page: u16,
    pub progress: u8,
    pub total: u8,
}
