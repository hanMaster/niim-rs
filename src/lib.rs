//! # niim-rs
//!
//! Rust library for communicating with NIIMBOT label printers.
//!
//! ## Features
//!
//! - Support for Serial (USB) and Bluetooth connections
//! - Async API using tokio
//! - High-level `Printer` API for easy printing
//! - Low-level packet/command access for advanced usage
//!
//! ## Example
//!
//! ```no_run
//! use niim_rs::{Printer, PrintImage, SerialTransport};
//!
//! #[tokio::main]
//! async fn main() -> niim_rs::Result<()> {
//!     // Connect via Serial
//!     let transport = SerialTransport::new("/dev/ttyUSB0").await?;
//!     let mut printer = Printer::connect(transport).await?;
//!
//!     // Get printer info
//!     let info = printer.get_printer_info().await?;
//!     println!("Battery: {:?}%", info.battery_level);
//!
//!     // Create and print an image
//!     let image = PrintImage::new(96, 96);
//!     printer.print_image(&image).await?;
//!
//!     printer.close().await?;
//!     Ok(())
//! }
//! ```

pub mod command;
pub mod error;
pub mod image;
pub mod packet;
pub mod printer;
pub mod transport;

pub use command::{
    AutoShutdownTime, ConnectResult, HeartbeatType, LabelType, PrinterInfoType, RequestCommand,
    ResponseCommand,
};
pub use error::{Error, Result};
pub use image::{
    mm_to_pixels, mm_to_pixels_for_model, pixels_to_mm, pixels_to_mm_for_model, PrintImage,
    PrinterModel, PIXELS_PER_MM_203, PIXELS_PER_MM_300,
};
pub use packet::{Packet, PacketParser};
pub use printer::{HeartbeatResponse, PrintOptions, PrintStatus, Printer, PrinterInfo};
pub use transport::{PacketTransport, Transport, DEFAULT_TIMEOUT};

#[cfg(feature = "serial")]
pub use transport::SerialTransport;

#[cfg(feature = "bluetooth")]
pub use transport::{BluetoothDeviceInfo, BluetoothTransport};
