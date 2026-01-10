# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project Overview

niim-rs is a Rust library for communicating with NIIMBOT label printers. It supports both Serial (USB) and Bluetooth connections via an async API built on tokio.

## Build Commands

```bash
cargo build                        # Build the library
cargo test                         # Run all tests
cargo test test_name               # Run a specific test
cargo test -- --nocapture          # Run tests with output visible
cargo clippy                       # Run linter
cargo fmt                          # Format code

# Run the CLI example
cargo run --example niim-cli -- --help
cargo run --example niim-cli -- scan-bluetooth
cargo run --example niim-cli -- info --bluetooth B21
cargo run --example niim-cli -- test-print --bluetooth B21 --pattern checkerboard
```

## Architecture

The library has a layered architecture:

**Transport Layer** (`transport/`): Handles raw byte I/O over Serial or Bluetooth. The `Transport` trait defines `send`, `receive`, and `close` methods. `PacketTransport` wraps any `Transport` and adds packet framing/parsing.

**Packet Layer** (`packet.rs`): Encodes/decodes the NIIMBOT packet format. All packets have header `0x55 0x55`, a command byte, length, data, XOR checksum, and footer `0xAA 0xAA`.

**Command Layer** (`command.rs`): Defines `RequestCommand` and `ResponseCommand` enums mapping to protocol command codes. Also includes enums like `LabelType`, `HeartbeatType`, `PrinterInfoType`.

**Image Layer** (`image.rs`): `PrintImage` is a 1-bit bitmap that converts to row packets. Uses three packet types: `PrintBitmapRow` (0x85) for normal rows, `PrintBitmapRowIndexed` (0x83) for sparse rows (<6 black pixels), and `PrintEmptyRow` (0x84) for empty rows.

**Printer Layer** (`printer.rs`): High-level API. `Printer::connect()` establishes connection, then provides methods for `print_image()`, `get_printer_info()`, `heartbeat()`, etc.

## Two Print Workflows

Standard workflow (D11, B21, B1, B18): `Connect → SetDensity → SetLabelType → PrintStart → PageStart → SetPageSize(4 bytes) → [row packets] → PageEnd → poll PrintStatus → PrintEnd`

B21_Pro workflow (D110MV4): Uses 9-byte PrintStart and 13-byte SetPageSize, skips PageStart entirely. Requires workarounds: send dummy PrintStatus after PrintStart (printer ignores first packet), send Heartbeat after PrintEnd (printer drops first packet). See `printer.rs:print_image_b21_pro()`.

## Protocol Details

Packet structure: `[0x55, 0x55, CMD, DATA_LEN, DATA..., CHECKSUM, 0xAA, 0xAA]`

Checksum: XOR of CMD, DATA_LEN, and all DATA bytes.

Connect command (0xC1) requires a 0x03 prefix byte before the standard packet header.

Row packet format: `[row_index(2 bytes BE), pixel_counts(3 bytes), repeat(1 byte), bitmap_data...]`

## Printer Models

| Model   | DPI | Max Width | Workflow |
|---------|-----|-----------|----------|
| D11     | 203 | 96px      | Standard |
| D110/B1/B18/B21 | 203 | 384px | Standard |
| B21_Pro | 300 | 591px     | D110MV4  |

DPI conversion: 203 DPI = 8 pixels/mm, 300 DPI = 11.81 pixels/mm

## Feature Flags

- `serial` (default): Enable Serial/USB transport via tokio-serial
- `bluetooth` (default): Enable Bluetooth transport via btleplug
