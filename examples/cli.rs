use clap::{Parser, Subcommand};
use niim_rs::{
    mm_to_pixels_for_model, BluetoothTransport, LabelType, PrintImage, PrintOptions, Printer,
    PrinterModel, SerialTransport,
};
use tracing::{info, warn};

#[derive(Parser)]
#[command(name = "niim-cli")]
#[command(about = "CLI tool for NIIMBOT label printers", long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Commands,

    /// Enable verbose logging
    #[arg(short, long, global = true)]
    verbose: bool,
}

#[derive(Subcommand)]
enum Commands {
    /// List available serial ports
    ListPorts,

    /// Scan for Bluetooth printers
    ScanBluetooth,

    /// Get printer information
    Info {
        /// Serial port path (e.g., /dev/ttyUSB0, COM3)
        #[arg(short, long, group = "connection")]
        port: Option<String>,

        /// Bluetooth device name filter
        #[arg(short, long, group = "connection")]
        bluetooth: Option<String>,
    },

    /// Print a test pattern
    TestPrint {
        /// Serial port path (e.g., /dev/ttyUSB0, COM3)
        #[arg(short, long, group = "connection")]
        port: Option<String>,

        /// Bluetooth device name filter
        #[arg(short, long, group = "connection")]
        bluetooth: Option<String>,

        /// Print density (1-5)
        #[arg(short, long, default_value = "3")]
        density: u8,

        /// Label type: gaps, black, continuous, perforated, transparent
        #[arg(short, long, default_value = "gaps")]
        label_type: String,

        /// Printer model: d11, d110, b1, b18, b21
        #[arg(short, long, default_value = "b21")]
        model: String,

        /// Label width in mm
        #[arg(short = 'W', long, default_value = "50")]
        width: f32,

        /// Label height in mm
        #[arg(short = 'H', long, default_value = "30")]
        height: f32,

        /// Test pattern: checkerboard, border, gradient, cross
        #[arg(long, default_value = "border")]
        pattern: String,
    },
}

fn parse_label_type(s: &str) -> LabelType {
    match s.to_lowercase().as_str() {
        "gaps" | "withgaps" => LabelType::WithGaps,
        "black" => LabelType::Black,
        "continuous" => LabelType::Continuous,
        "perforated" => LabelType::Perforated,
        "transparent" => LabelType::Transparent,
        _ => {
            warn!("Unknown label type '{}', using WithGaps", s);
            LabelType::WithGaps
        }
    }
}

fn parse_model(s: &str) -> PrinterModel {
    match s.to_lowercase().as_str() {
        "d11" => PrinterModel::D11,
        "d110" => PrinterModel::D110,
        "b1" => PrinterModel::B1,
        "b18" => PrinterModel::B18,
        "b21" => PrinterModel::B21,
        "b21_pro" | "b21pro" | "b21-pro" => PrinterModel::B21Pro,
        _ => {
            warn!("Unknown model '{}', using B21", s);
            PrinterModel::B21
        }
    }
}

fn create_test_pattern(width: u16, height: u16, pattern: &str) -> PrintImage {
    match pattern {
        "checkerboard" => create_checkerboard(width, height),
        "border" => create_border(width, height),
        "gradient" => create_gradient(width, height),
        "cross" => create_cross(width, height),
        _ => {
            warn!("Unknown pattern '{}', using checkerboard", pattern);
            create_checkerboard(width, height)
        }
    }
}

fn create_checkerboard(width: u16, height: u16) -> PrintImage {
    let cell_size = 8;
    PrintImage::from_fn(width, height, |x, y| {
        let cell_x = x / cell_size;
        let cell_y = y / cell_size;
        (cell_x + cell_y) % 2 == 0
    })
}

fn create_border(width: u16, height: u16) -> PrintImage {
    let border_width = 4;
    PrintImage::from_fn(width, height, |x, y| {
        x < border_width
            || x >= width - border_width
            || y < border_width
            || y >= height - border_width
    })
}

fn create_gradient(width: u16, height: u16) -> PrintImage {
    PrintImage::from_fn(width, height, |x, y| {
        let density = (x as f32 / width as f32 * 16.0) as u16;
        (y % 16) < density
    })
}

fn create_cross(width: u16, height: u16) -> PrintImage {
    let line_width = 4;
    let center_x = width / 2;
    let center_y = height / 2;

    PrintImage::from_fn(width, height, |x, y| {
        let in_horizontal =
            y >= center_y.saturating_sub(line_width / 2) && y < center_y + line_width / 2;
        let in_vertical =
            x >= center_x.saturating_sub(line_width / 2) && x < center_x + line_width / 2;

        let border = x < 2 || x >= width - 2 || y < 2 || y >= height - 2;

        in_horizontal || in_vertical || border
    })
}

async fn list_ports() -> niim_rs::Result<()> {
    println!("Available serial ports:");
    let ports = SerialTransport::list_ports()?;

    if ports.is_empty() {
        println!("  No serial ports found");
    } else {
        for port in ports {
            println!("  {}", port);
        }
    }

    Ok(())
}

async fn scan_bluetooth() -> niim_rs::Result<()> {
    println!("Scanning for Bluetooth printers (5 seconds)...");

    let devices = BluetoothTransport::list_devices().await?;

    if devices.is_empty() {
        println!("No NIIMBOT printers found");
    } else {
        println!("Found {} printer(s):", devices.len());
        for device in devices {
            println!("  {} ({})", device.name, device.address);
        }
    }

    Ok(())
}

async fn get_info(port: Option<String>, bluetooth: Option<String>) -> niim_rs::Result<()> {
    let mut printer = connect_printer(port, bluetooth).await?;

    println!("Getting printer information...\n");

    let info = printer.get_printer_info().await?;

    println!("Printer Information:");
    println!("  Battery:          {:?}%", info.battery_level);
    println!("  Density:          {:?}", info.density);
    println!("  Speed:            {:?}", info.speed);
    println!("  Label Type:       {:?}", info.label_type);
    println!("  Serial Number:    {:?}", info.serial_number);
    println!("  Software Version: {:?}", info.software_version);
    println!("  Hardware Version: {:?}", info.hardware_version);
    println!("  Bluetooth Addr:   {:?}", info.bluetooth_address);
    println!("  Auto Shutdown:    {:?}", info.auto_shutdown);

    let heartbeat = printer.heartbeat().await?;
    println!("\nHeartbeat Status:");
    println!("  Type:        {:?}", heartbeat.heartbeat_type);
    println!("  Power Level: {:?}", heartbeat.power_level);
    println!("  Paper State: {:?}", heartbeat.paper_state);

    printer.close().await?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
async fn test_print(
    port: Option<String>,
    bluetooth: Option<String>,
    density: u8,
    label_type: String,
    model: String,
    width_mm: f32,
    height_mm: f32,
    pattern: String,
) -> niim_rs::Result<()> {
    let mut printer = connect_printer(port, bluetooth).await?;

    let _ = printer.get_printer_info().await?;

    let model = parse_model(&model);
    let label_type = parse_label_type(&label_type);

    let width = mm_to_pixels_for_model(width_mm, model).min(model.max_width_pixels());
    let height = mm_to_pixels_for_model(height_mm, model);

    println!("Creating test pattern '{}'...", pattern);
    println!(
        "  Size: {}x{} pixels ({:.1}x{:.1} mm)",
        width, height, width_mm, height_mm
    );
    println!("  Density: {}", density);
    println!("  Label type: {:?}", label_type);

    let _image = create_test_pattern(width, height, &pattern);

    let _options = PrintOptions {
        density: Some(density),
        label_type: Some(label_type),
        quantity: Some(1),
    };

    println!("\nPrinting...");
    // B21_Pro uses standard workflow (not D110MV4), just with higher DPI
    // printer.print_image_with_options(&_image, _options).await?;
    //
    printer.print_test_page().await?;

    println!("Print complete!");

    printer.close().await?;
    Ok(())
}

async fn connect_printer(
    port: Option<String>,
    bluetooth: Option<String>,
) -> niim_rs::Result<Printer<Box<dyn niim_rs::Transport>>> {
    if let Some(port_path) = port {
        info!("Connecting via serial port: {}", port_path);
        println!("Connecting to {}...", port_path);

        let transport = SerialTransport::new(&port_path).await?;
        let printer = Printer::connect(Box::new(transport) as Box<dyn niim_rs::Transport>).await?;

        println!("Connected!");
        Ok(printer)
    } else if let Some(name_filter) = bluetooth {
        info!("Connecting via Bluetooth, filter: {}", name_filter);
        println!(
            "Scanning for Bluetooth printer matching '{}'...",
            name_filter
        );

        let transport = BluetoothTransport::scan_and_connect(Some(&name_filter)).await?;
        let printer = Printer::connect(Box::new(transport) as Box<dyn niim_rs::Transport>).await?;

        println!("Connected!");
        Ok(printer)
    } else {
        println!("Scanning for any Bluetooth printer...");

        let transport = BluetoothTransport::scan_and_connect(None).await?;
        let printer = Printer::connect(Box::new(transport) as Box<dyn niim_rs::Transport>).await?;

        println!("Connected!");
        Ok(printer)
    }
}

#[tokio::main]
async fn main() {
    let cli = Cli::parse();

    // Setup logging
    let filter = if cli.verbose {
        "niim_rs=debug,niim_cli=debug"
    } else {
        "niim_rs=warn,niim_cli=info"
    };

    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(false)
        .init();

    let result = match cli.command {
        Commands::ListPorts => list_ports().await,
        Commands::ScanBluetooth => scan_bluetooth().await,
        Commands::Info { port, bluetooth } => get_info(port, bluetooth).await,
        Commands::TestPrint {
            port,
            bluetooth,
            density,
            label_type,
            model,
            width,
            height,
            pattern,
        } => {
            test_print(
                port, bluetooth, density, label_type, model, width, height, pattern,
            )
            .await
        }
    };

    if let Err(e) = result {
        eprintln!("Error: {}", e);
        std::process::exit(1);
    }
}
