use crate::command::RequestCommand;
use crate::packet::Packet;

pub const PIXELS_PER_MM_203: f32 = 8.0; // 203 DPI
pub const PIXELS_PER_MM_300: f32 = 11.81; // 300 DPI

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrinterModel {
    D11,
    D110,
    B1,
    B18,
    B21,
    B21Pro,
}

impl PrinterModel {
    pub fn max_width_pixels(&self) -> u16 {
        match self {
            Self::D11 => 96,
            Self::D110 | Self::B1 | Self::B18 | Self::B21 => 384,
            Self::B21Pro => 591,
        }
    }

    pub fn dpi(&self) -> u32 {
        match self {
            Self::B21Pro => 300,
            _ => 203,
        }
    }

    pub fn pixels_per_mm(&self) -> f32 {
        match self {
            Self::B21Pro => PIXELS_PER_MM_300,
            _ => PIXELS_PER_MM_203,
        }
    }

    pub fn max_width_mm(&self) -> f32 {
        self.max_width_pixels() as f32 / self.pixels_per_mm()
    }
}

#[derive(Debug, Clone)]
pub struct PrintImage {
    width: u16,
    height: u16,
    data: Vec<u8>,
}

impl PrintImage {
    pub fn new(width: u16, height: u16) -> Self {
        let bytes_per_row = (width as usize).div_ceil(8);
        let data = vec![0u8; bytes_per_row * height as usize];
        Self { width, height, data }
    }

    pub fn from_raw(width: u16, height: u16, data: Vec<u8>) -> Self {
        Self { width, height, data }
    }

    pub fn from_fn<F>(width: u16, height: u16, mut f: F) -> Self
    where
        F: FnMut(u16, u16) -> bool,
    {
        let mut image = Self::new(width, height);
        for y in 0..height {
            for x in 0..width {
                if f(x, y) {
                    image.set_pixel(x, y, true);
                }
            }
        }
        image
    }

    pub fn width(&self) -> u16 {
        self.width
    }

    pub fn height(&self) -> u16 {
        self.height
    }

    pub fn bytes_per_row(&self) -> usize {
        (self.width as usize).div_ceil(8)
    }

    pub fn get_pixel(&self, x: u16, y: u16) -> bool {
        if x >= self.width || y >= self.height {
            return false;
        }

        let byte_index = (y as usize * self.bytes_per_row()) + (x as usize / 8);
        let bit_index = 7 - (x % 8);
        (self.data[byte_index] >> bit_index) & 1 == 1
    }

    pub fn set_pixel(&mut self, x: u16, y: u16, value: bool) {
        if x >= self.width || y >= self.height {
            return;
        }

        let byte_index = (y as usize * self.bytes_per_row()) + (x as usize / 8);
        let bit_index = 7 - (x % 8);

        if value {
            self.data[byte_index] |= 1 << bit_index;
        } else {
            self.data[byte_index] &= !(1 << bit_index);
        }
    }

    pub fn get_row(&self, y: u16) -> &[u8] {
        let start = y as usize * self.bytes_per_row();
        let end = start + self.bytes_per_row();
        &self.data[start..end]
    }

    pub fn is_row_empty(&self, y: u16) -> bool {
        self.get_row(y).iter().all(|&b| b == 0)
    }

    pub fn count_black_pixels_in_row(&self, y: u16) -> u32 {
        self.get_row(y).iter().map(|b| b.count_ones()).sum()
    }

    pub fn rotate_90(&self) -> Self {
        let new_width = self.height;
        let new_height = self.width;
        Self::from_fn(new_width, new_height, |x, y| {
            self.get_pixel(y, new_width - 1 - x)
        })
    }

    pub fn rotate_180(&self) -> Self {
        Self::from_fn(self.width, self.height, |x, y| {
            self.get_pixel(self.width - 1 - x, self.height - 1 - y)
        })
    }

    pub fn rotate_270(&self) -> Self {
        let new_width = self.height;
        let new_height = self.width;
        Self::from_fn(new_width, new_height, |x, y| {
            self.get_pixel(new_height - 1 - y, x)
        })
    }

    pub fn to_row_packets(&self) -> Vec<Packet> {
        let mut packets = Vec::new();

        for y in 0..self.height {
            if self.is_row_empty(y) {
                packets.push(self.empty_row_packet(y));
            } else {
                let black_count = self.count_black_pixels_in_row(y);
                if black_count < 6 {
                    packets.push(self.indexed_row_packet(y));
                } else {
                    packets.push(self.bitmap_row_packet(y));
                }
            }
        }

        packets
    }

    fn bitmap_row_packet(&self, y: u16) -> Packet {
        let row_data = self.get_row(y);
        let black_count = self.count_black_pixels_in_row(y) as u16;

        // Format: [row_index(2), pixel_counts(3), repeat(1), pixel_data...]
        // Pixel counts in "total" mode: [0, lowByte, highByte] (little-endian with 0 prefix)
        let mut data = Vec::with_capacity(6 + row_data.len());
        data.extend_from_slice(&y.to_be_bytes()); // row index (big-endian)
        data.push(0); // total mode indicator
        data.push((black_count & 0xff) as u8); // low byte
        data.push(((black_count >> 8) & 0xff) as u8); // high byte
        data.push(1); // repeat count
        data.extend_from_slice(row_data);

        Packet::from_command(RequestCommand::PrintBitmapRow, data)
    }

    fn indexed_row_packet(&self, y: u16) -> Packet {
        let mut indices = Vec::new();

        for x in 0..self.width {
            if self.get_pixel(x, y) {
                indices.push(x);
            }
        }

        let black_count = indices.len() as u16;

        // Format: [row_index(2), pixel_counts(3), repeat(1), indexed_pixels...]
        // Pixel counts in "total" mode: [0, lowByte, highByte] (little-endian with 0 prefix)
        let mut data = Vec::with_capacity(6 + indices.len() * 2);
        data.extend_from_slice(&y.to_be_bytes()); // row index (big-endian)
        data.push(0); // total mode indicator
        data.push((black_count & 0xff) as u8); // low byte
        data.push(((black_count >> 8) & 0xff) as u8); // high byte
        data.push(1); // repeat count

        for idx in indices {
            data.extend_from_slice(&idx.to_be_bytes());
        }

        Packet::from_command(RequestCommand::PrintBitmapRowIndexed, data)
    }

    fn empty_row_packet(&self, y: u16) -> Packet {
        // Format: [row_index(2), repeat(1)]
        let mut data = Vec::with_capacity(3);
        data.extend_from_slice(&y.to_be_bytes()); // row index (big-endian)
        data.push(1); // repeat count

        Packet::from_command(RequestCommand::PrintEmptyRow, data)
    }
}

/// Convert mm to pixels using 203 DPI (default for most models)
pub fn mm_to_pixels(mm: f32) -> u16 {
    (mm * PIXELS_PER_MM_203).round() as u16
}

/// Convert mm to pixels for a specific printer model
pub fn mm_to_pixels_for_model(mm: f32, model: PrinterModel) -> u16 {
    (mm * model.pixels_per_mm()).round() as u16
}

/// Convert pixels to mm using 203 DPI (default for most models)
pub fn pixels_to_mm(pixels: u16) -> f32 {
    pixels as f32 / PIXELS_PER_MM_203
}

/// Convert pixels to mm for a specific printer model
pub fn pixels_to_mm_for_model(pixels: u16, model: PrinterModel) -> f32 {
    pixels as f32 / model.pixels_per_mm()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pixel_operations() {
        let mut image = PrintImage::new(16, 16);

        assert!(!image.get_pixel(0, 0));
        image.set_pixel(0, 0, true);
        assert!(image.get_pixel(0, 0));

        image.set_pixel(7, 0, true);
        assert!(image.get_pixel(7, 0));

        image.set_pixel(8, 0, true);
        assert!(image.get_pixel(8, 0));
    }

    #[test]
    fn test_empty_row() {
        let image = PrintImage::new(96, 10);
        assert!(image.is_row_empty(0));
    }

    #[test]
    fn test_black_pixel_count() {
        let mut image = PrintImage::new(16, 1);
        image.set_pixel(0, 0, true);
        image.set_pixel(1, 0, true);
        image.set_pixel(8, 0, true);

        assert_eq!(image.count_black_pixels_in_row(0), 3);
    }

    #[test]
    fn test_rotation() {
        let mut image = PrintImage::new(4, 2);
        image.set_pixel(0, 0, true);
        image.set_pixel(3, 1, true);

        let rotated = image.rotate_90();
        assert_eq!(rotated.width(), 2);
        assert_eq!(rotated.height(), 4);
        assert!(rotated.get_pixel(1, 0));
        assert!(rotated.get_pixel(0, 3));
    }

    #[test]
    fn test_mm_conversion() {
        assert_eq!(mm_to_pixels(12.0), 96);
        assert_eq!(mm_to_pixels(48.0), 384);
    }
}
