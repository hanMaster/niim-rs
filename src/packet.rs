use crate::command::RequestCommand;
use crate::error::{Error, Result};

const HEADER: [u8; 2] = [0x55, 0x55];
const TAIL: [u8; 2] = [0xAA, 0xAA];
const MIN_PACKET_SIZE: usize = 7; // header(2) + cmd(1) + len(1) + checksum(1) + tail(2)

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Packet {
    pub command: u8,
    pub data: Vec<u8>,
}

impl Packet {
    pub fn new(command: u8, data: Vec<u8>) -> Self {
        Self { command, data }
    }

    pub fn from_command(cmd: RequestCommand, data: Vec<u8>) -> Self {
        Self::new(cmd as u8, data)
    }

    pub fn simple(cmd: RequestCommand) -> Self {
        Self::from_command(cmd, vec![1])
    }

    fn calculate_checksum(command: u8, data: &[u8]) -> u8 {
        let mut checksum = command ^ (data.len() as u8);
        for byte in data {
            checksum ^= byte;
        }
        checksum
    }

    pub fn encode(&self) -> Vec<u8> {
        self.encode_with_prefix(false)
    }

    pub fn encode_with_prefix(&self, add_prefix: bool) -> Vec<u8> {
        let checksum = Self::calculate_checksum(self.command, &self.data);
        let mut result = Vec::with_capacity(MIN_PACKET_SIZE + self.data.len() + if add_prefix { 1 } else { 0 });

        if add_prefix {
            result.push(0x03);
        }

        result.extend_from_slice(&HEADER);
        result.push(self.command);
        result.push(self.data.len() as u8);
        result.extend_from_slice(&self.data);
        result.push(checksum);
        result.extend_from_slice(&TAIL);

        result
    }

    pub fn encode_connect(&self) -> Vec<u8> {
        self.encode_with_prefix(true)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self> {
        if bytes.len() < MIN_PACKET_SIZE {
            return Err(Error::InvalidPacket(format!(
                "packet too short: {} bytes, minimum {}",
                bytes.len(),
                MIN_PACKET_SIZE
            )));
        }

        let start = bytes
            .windows(2)
            .position(|w| w == HEADER)
            .ok_or_else(|| Error::InvalidPacket("header not found".to_string()))?;

        let bytes = &bytes[start..];
        if bytes.len() < MIN_PACKET_SIZE {
            return Err(Error::InvalidPacket("packet too short after header".to_string()));
        }

        let command = bytes[2];
        let data_len = bytes[3] as usize;

        let expected_len = MIN_PACKET_SIZE + data_len;
        if bytes.len() < expected_len {
            return Err(Error::InvalidPacket(format!(
                "incomplete packet: have {} bytes, need {}",
                bytes.len(),
                expected_len
            )));
        }

        let data = bytes[4..4 + data_len].to_vec();
        let received_checksum = bytes[4 + data_len];
        let expected_checksum = Self::calculate_checksum(command, &data);

        if received_checksum != expected_checksum {
            return Err(Error::Checksum {
                expected: expected_checksum,
                actual: received_checksum,
            });
        }

        let tail_start = 4 + data_len + 1;
        if bytes[tail_start..tail_start + 2] != TAIL {
            return Err(Error::InvalidPacket("invalid tail".to_string()));
        }

        Ok(Self { command, data })
    }

    pub fn total_length(data_len: usize) -> usize {
        MIN_PACKET_SIZE + data_len
    }
}

pub struct PacketParser {
    buffer: Vec<u8>,
}

impl PacketParser {
    pub fn new() -> Self {
        Self { buffer: Vec::new() }
    }

    pub fn feed(&mut self, data: &[u8]) {
        self.buffer.extend_from_slice(data);
    }

    pub fn try_parse(&mut self) -> Option<Result<Packet>> {
        if let Some(start) = self.buffer.windows(2).position(|w| w == HEADER) {
            if start > 0 {
                self.buffer.drain(..start);
            }

            if self.buffer.len() < MIN_PACKET_SIZE {
                return None;
            }

            let data_len = self.buffer[3] as usize;
            let packet_len = Packet::total_length(data_len);

            if self.buffer.len() < packet_len {
                return None;
            }

            let packet_bytes: Vec<u8> = self.buffer.drain(..packet_len).collect();
            Some(Packet::decode(&packet_bytes))
        } else {
            self.buffer.clear();
            None
        }
    }

    pub fn clear(&mut self) {
        self.buffer.clear();
    }
}

impl Default for PacketParser {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_encode_simple_packet() {
        let packet = Packet::new(0x40, vec![1]);
        let encoded = packet.encode();

        assert_eq!(encoded[0..2], HEADER);
        assert_eq!(encoded[2], 0x40); // command
        assert_eq!(encoded[3], 1);    // data length
        assert_eq!(encoded[4], 1);    // data
        // checksum: 0x40 ^ 1 ^ 1 = 0x40
        assert_eq!(encoded[5], 0x40);
        assert_eq!(encoded[6..8], TAIL);
    }

    #[test]
    fn test_encode_with_prefix() {
        let packet = Packet::new(0xc1, vec![1]);
        let encoded = packet.encode_with_prefix(true);

        assert_eq!(encoded[0], 0x03); // prefix
        assert_eq!(encoded[1..3], HEADER);
        assert_eq!(encoded[3], 0xc1); // command
    }

    #[test]
    fn test_decode_packet() {
        let packet = Packet::new(0x40, vec![1, 2, 3]);
        let encoded = packet.encode();
        let decoded = Packet::decode(&encoded).unwrap();

        assert_eq!(decoded.command, 0x40);
        assert_eq!(decoded.data, vec![1, 2, 3]);
    }

    #[test]
    fn test_decode_with_leading_garbage() {
        let packet = Packet::new(0x40, vec![1]);
        let encoded = packet.encode();

        let mut with_garbage = vec![0x00, 0xFF, 0x12];
        with_garbage.extend_from_slice(&encoded);

        let decoded = Packet::decode(&with_garbage).unwrap();
        assert_eq!(decoded.command, 0x40);
        assert_eq!(decoded.data, vec![1]);
    }

    #[test]
    fn test_checksum_calculation() {
        // command ^ len ^ data[0] ^ data[1] ...
        let checksum = Packet::calculate_checksum(0x40, &[1]);
        assert_eq!(checksum, 0x40 ^ 1 ^ 1);
    }

    #[test]
    fn test_packet_parser() {
        let mut parser = PacketParser::new();

        let packet = Packet::new(0x40, vec![1]);
        let encoded = packet.encode();

        // Feed partial data
        parser.feed(&encoded[..4]);
        assert!(parser.try_parse().is_none());

        // Feed remaining data
        parser.feed(&encoded[4..]);
        let result = parser.try_parse().unwrap().unwrap();
        assert_eq!(result.command, 0x40);
    }
}
