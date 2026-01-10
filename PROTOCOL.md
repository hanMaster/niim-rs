# NIIMBOT Printer Protocol Documentation

## Overview

NIIMBOT label printers communicate using a binary packet-based protocol over Bluetooth LE or Serial (USB) connections.

## Packet Structure

```
┌─────────┬─────────┬─────────┬──────────┬─────────────┬──────────┬─────────┬─────────┐
│ Header  │ Header  │ Command │ Data Len │    Data     │ Checksum │ Footer  │ Footer  │
│  0x55   │  0x55   │  (1B)   │   (1B)   │  (0-255B)   │   (1B)   │  0xAA   │  0xAA   │
└─────────┴─────────┴─────────┴──────────┴─────────────┴──────────┴─────────┴─────────┘
```

### Fields

| Field    | Size    | Description                                      |
|----------|---------|--------------------------------------------------|
| Header   | 2 bytes | Always `0x55 0x55`                               |
| Command  | 1 byte  | Command code (see Command Reference)             |
| Data Len | 1 byte  | Length of data payload (0-255)                   |
| Data     | N bytes | Command-specific payload                         |
| Checksum | 1 byte  | XOR of all bytes from Command to last Data byte  |
| Footer   | 2 bytes | Always `0xAA 0xAA`                               |

### Checksum Calculation

```rust
fn calculate_checksum(command: u8, data: &[u8]) -> u8 {
    let mut checksum = command ^ (data.len() as u8);
    for byte in data {
        checksum ^= byte;
    }
    checksum
}
```

### Special Case: Connect Command

The Connect command (0xC1) requires a special prefix byte `0x03` before the standard packet:

```
┌────────┬─────────┬─────────┬─────────┬──────────┬──────┬──────────┬─────────┬─────────┐
│ Prefix │ Header  │ Header  │ Command │ Data Len │ Data │ Checksum │ Footer  │ Footer  │
│  0x03  │  0x55   │  0x55   │  0xC1   │   0x01   │ 0x01 │   0xC1   │  0xAA   │  0xAA   │
└────────┴─────────┴─────────┴─────────┴──────────┴──────┴──────────┴─────────┴─────────┘
```

---

## Bluetooth LE Characteristics

NIIMBOT printers expose the following BLE service and characteristics:

| Service UUID | Description           |
|--------------|-----------------------|
| 0000FF00-... | NIIMBOT Print Service |

| Characteristic UUID | Properties              | Usage                    |
|---------------------|-------------------------|--------------------------|
| 0000FF01-...        | NOTIFY                  | Receive responses        |
| 0000FF02-...        | WRITE_WITHOUT_RESPONSE  | Send commands            |

Some newer models (B21_Pro) may also have:
- `0000FF81-...` (NOTIFY)
- `0000FF82-...` (WRITE)

---

## Command Reference

### Request Commands (Host → Printer)

| Code | Name                 | Data Format                              | Response    |
|------|----------------------|------------------------------------------|-------------|
| 0x01 | PrintStart           | See PrintStart section                   | 0x02        |
| 0x03 | PageStart            | Empty (entire packet prefixed with 0x03) | 0x04        |
| 0x13 | SetPageSize          | See SetPageSize section                  | 0x14        |
| 0x1A | PrinterInfo          | `[info_type]`                            | 0x1B/0x1C   |
| 0x20 | PrintClear           | Empty                                    | 0x30        |
| 0x21 | SetDensity           | `[density]` (1-5)                        | 0x31        |
| 0x23 | SetLabelType         | `[label_type]`                           | 0x33        |
| 0x40 | Calibrate            | Empty                                    | 0x44/0x45   |
| 0x58 | SetAutoShutdown      | `[time_code]`                            | 0x59        |
| 0x83 | PrintBitmapRowIndexed| See Row Packets section                  | None        |
| 0x84 | PrintEmptyRow        | See Row Packets section                  | None        |
| 0x85 | PrintBitmapRow       | See Row Packets section                  | None        |
| 0xA3 | PrintStatus          | Empty                                    | 0xA4        |
| 0xC1 | Connect              | `[0x01]` (with 0x03 prefix)              | 0xC2        |
| 0xDC | Heartbeat            | Empty                                    | 0xDD/0xDE/0xDF |
| 0xE3 | PageEnd              | Empty                                    | 0xE4        |
| 0xF3 | PrintEnd             | Empty                                    | 0xF4        |

### Response Commands (Printer → Host)

| Code | Name                 | Data Format                              |
|------|----------------------|------------------------------------------|
| 0x02 | PrintStart           | `[status]`                               |
| 0x04 | PageStart            | `[status]`                               |
| 0x14 | SetPageSize          | `[status, ...]`                          |
| 0x1B | PrinterInfo (OK)     | `[info_type, data...]`                   |
| 0x1C | PrinterInfo (Error)  | `[info_type]`                            |
| 0x31 | SetDensity           | `[status]`                               |
| 0x33 | SetLabelType         | `[status]`                               |
| 0xA4 | PrintStatus          | `[page_hi, page_lo, progress, total, ...]` |
| 0xC2 | Connect              | `[result]` (1=success, 2=busy, 0=failed) |
| 0xDD | Heartbeat (Closing)  | `[type, closing_state, ...]`             |
| 0xDE | Heartbeat (Normal)   | `[type, power, paper_state, rfid_state]` |
| 0xDF | Heartbeat (NoRfid)   | `[type, power, paper_state]`             |

---

## Detailed Command Formats

### PrintStart (0x01)

**Standard Format (2 bytes):**
```
[total_pages_hi, total_pages_lo]
```

**Extended Format (9 bytes) - for B21_Pro and newer models:**
```
┌────────────────┬─────────┬─────────┬─────────┬─────────┬────────────┬─────────┬──────┐
│ Total Pages    │ Padding │ Padding │ Padding │ Padding │ Page Color │ Quality │ Flag │
│    (2 bytes)   │   0x00  │   0x00  │   0x00  │   0x00  │    0x00    │   0x00  │ 0x00 │
└────────────────┴─────────┴─────────┴─────────┴─────────┴────────────┴─────────┴──────┘
```

### SetPageSize (0x13)

**Standard Format (4 bytes):**
```
┌────────────────┬───────────────┐
│ Height (rows)  │ Width (cols)  │
│   (2 bytes)    │   (2 bytes)   │
└────────────────┴───────────────┘
```
Note: Height first, then width (row-major order).

**Extended Format (13 bytes) - for B21_Pro and newer models:**
```
┌────────┬───────┬────────┬────────────┬──────────┬──────────┬─────────┬────────────┐
│ Height │ Width │ Copies │ Cut Height │ Cut Type │ Reserved │ SendAll │ Part Height│
│ (2B)   │ (2B)  │  (2B)  │    (2B)    │   (1B)   │   (1B)   │  (1B)   │    (2B)    │
└────────┴───────┴────────┴────────────┴──────────┴──────────┴─────────┴────────────┘
```

### PrintBitmapRow (0x85)

```
┌──────────────┬──────────────────────┬────────┬──────────────┐
│ Row Index    │ Pixel Count (3B)     │ Repeat │ Bitmap Data  │
│  (2 bytes)   │ [mode, lo, hi]       │  (1B)  │   (N bytes)  │
└──────────────┴──────────────────────┴────────┴──────────────┘
```

**Pixel Count Encoding:**
- Mode 0 (Total): `[0x00, count_lo, count_hi]` - total black pixel count
- Mode 1 (Split): `[low_count, high_count, 0x00]` - split by printhead half

**Bitmap Data:**
- 1 bit per pixel, MSB first
- Black pixel = 1, White pixel = 0
- Padded to full bytes

### PrintBitmapRowIndexed (0x83)

Used when black pixel count < 6 (optimization for sparse rows):

```
┌──────────────┬──────────────────────┬────────┬─────────────────────┐
│ Row Index    │ Pixel Count (3B)     │ Repeat │ Pixel Indices       │
│  (2 bytes)   │ [mode, lo, hi]       │  (1B)  │ (2 bytes each)      │
└──────────────┴──────────────────────┴────────┴─────────────────────┘
```

Each pixel index is a 2-byte big-endian value representing the X position of a black pixel.

### PrintEmptyRow (0x84)

```
┌──────────────┬────────┐
│ Row Index    │ Repeat │
│  (2 bytes)   │  (1B)  │
└──────────────┴────────┘
```

---

## Printer Info Types (0x1A)

| Code | Type              | Response Format                    |
|------|-------------------|------------------------------------|
| 0x01 | Density           | `[density]` (1-5)                  |
| 0x02 | Speed             | `[speed]`                          |
| 0x03 | LabelType         | `[label_type]`                     |
| 0x04 | Language          | `[language_code]`                  |
| 0x05 | AutoShutdown      | `[time_code]`                      |
| 0x06 | DeviceSerial      | ASCII string                       |
| 0x07 | SoftwareVersion   | `[major, minor, patch]`            |
| 0x08 | BatteryLevel      | `[percentage]` (0-100)             |
| 0x09 | DeviceType        | `[type_code]`                      |
| 0x0A | HardwareVersion   | `[major, minor, patch]`            |
| 0x0C | BluetoothAddress  | MAC address bytes                  |

---

## Label Types

| Code | Name        | Description                              |
|------|-------------|------------------------------------------|
| 0x01 | WithGaps    | Labels with gaps between them            |
| 0x02 | Black       | Black mark labels                        |
| 0x03 | Continuous  | Continuous roll (no gaps)                |
| 0x04 | Perforated  | Perforated labels                        |
| 0x05 | Transparent | Transparent labels                       |

---

## Heartbeat Types

| Code | Type    | Data Fields                                        |
|------|---------|----------------------------------------------------|
| 0x01 | Closing | `[closing_state, power_level, paper_state, rfid]`  |
| 0x02 | Normal  | `[power_level, paper_state, rfid_read_state]`      |
| 0x03 | NoRfid  | `[power_level, paper_state]`                       |

---

## Print Workflows

### Standard Workflow (D11, B21, B1, B18)

```
1. Connect (0xC1 with 0x03 prefix)
2. SetDensity (0x21)
3. SetLabelType (0x23)
4. PrintStart (0x01) - 2 bytes
5. PageStart (0x03)
6. SetPageSize (0x13) - 4 bytes
7. Send image rows (0x85/0x84/0x83)
8. PageEnd (0xE3)
9. Poll PrintStatus (0xA3) until complete
10. PrintEnd (0xF3)
```

### D110MV4 Workflow (B21_Pro and newer)

```
1. Connect (0xC1 with 0x03 prefix)
2. SetDensity (0x21)
3. SetLabelType (0x23)
4. PrintStart (0x01) - 9 bytes extended format
5. [Workaround] Send dummy PrintStatus (0xA3) - don't wait for response
6. SetPageSize (0x13) - 13 bytes extended format (NO PageStart!)
7. Send image rows (0x85/0x84/0x83)
8. PageEnd (0xE3)
9. Poll PrintStatus (0xA3) until complete
10. PrintEnd (0xF3)
11. [Workaround] Send Heartbeat (0xDC) - printer drops first packet after PrintEnd
```

**Important B21_Pro Workarounds:**
- After PrintStart, the printer doesn't respond to the first packet over Bluetooth
- Send a dummy PrintStatus packet (without waiting for response) before SetPageSize
- After PrintEnd, the printer drops the first packet
- Send a Heartbeat packet to "absorb" this behavior

---

## Printer Models

| Model   | DPI | Max Width (px) | Max Width (mm) | Print Task   |
|---------|-----|----------------|----------------|--------------|
| D11     | 203 | 96             | 12.0           | OldD11       |
| D110    | 203 | 384            | 48.0           | D110         |
| B1      | 203 | 384            | 48.0           | B1           |
| B18     | 203 | 384            | 48.0           | B1           |
| B21     | 203 | 384            | 48.0           | B21V1        |
| B21_Pro | 300 | 591            | 50.0           | D110MV4      |

### DPI Conversion

```rust
// 203 DPI
const PIXELS_PER_MM_203: f32 = 8.0;

// 300 DPI
const PIXELS_PER_MM_300: f32 = 11.81;

fn mm_to_pixels(mm: f32, dpi: u32) -> u16 {
    let pixels_per_mm = match dpi {
        300 => 11.81,
        _ => 8.0,
    };
    (mm * pixels_per_mm).round() as u16
}
```

---

## Print Status Response (0xA4)

```
┌─────────────┬──────────┬───────┬─────────────────┐
│ Page Number │ Progress │ Total │ Additional Data │
│  (2 bytes)  │  (1B)    │ (1B)  │    (varies)     │
└─────────────┴──────────┴───────┴─────────────────┘
```

- **Page Number**: Current page being printed (0-indexed)
- **Progress**: Percentage complete (0-100)
- **Total**: Total progress value

Print is complete when `progress >= total` and `total > 0`.

---

## Error Handling

Common error conditions:

| Condition        | Detection                                    |
|------------------|----------------------------------------------|
| Paper Out        | Heartbeat `paper_state != 0`                 |
| Lid Open         | Heartbeat `closing_state` in closing type    |
| Low Battery      | Heartbeat `power_level` low                  |
| Connection Lost  | Timeout on response                          |
| Print Failed     | PrintStatus shows no progress after timeout  |

---

## Check Line Packets

For transmission reliability, insert verification packets every 200 rows:

```
Command: 0x85 (PrintBitmapRow)
Data: [row_index_hi, row_index_lo, check_marker...]
```

This helps the printer verify data integrity during long print jobs.

---

## References

- [NiimBlue Web App](https://github.com/MultiMote/niimblue)
- [NiimBlueLib TypeScript Library](https://github.com/MultiMote/niimbluelib)
- [NiimPrint Python Library](https://github.com/AndBondStyle/niimprint)
- [Protocol Documentation](https://printers.niim.blue/interfacing/proto/)
