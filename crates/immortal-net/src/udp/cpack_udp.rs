// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! # CPackUdp Wire Protocol & UDP Datagram Framing
//! Cleanroom UDP transport framing, session handshake validation, SHA-256 HMAC integrity,
//! and MTU discovery for Paladins game server on port 7777 (evidence `ev_017e402e...`).

use crate::error::NetError;
use crate::udp::crypto::hmac_sha256;
use byteorder::{ByteOrder, LittleEndian};
use std::time::{SystemTime, UNIX_EPOCH};

pub const DEFAULT_GAME_PORT: u16 = 7777;
pub const NEGOTIATED_MTU: usize = 1414;
pub const HELLO_MIN_LEN: usize = 570; // 0x23a
pub const HELLO_PAYLOAD_OFFSET: usize = 0x5a; // 90
pub const HELLO_PAYLOAD_LEN: usize = 524; // 0x20c
pub const HELLO_HMAC_OFFSET: usize = 0x26a; // 618
pub const HELLO_FULL_LEN: usize = 0x28a; // 650 (0x26a + 32)
pub const DEFAULT_HMAC_KEY: &[u8] = b"ProjectImmortal_CPackUdp_Key\0";

pub const CPACK_OP_HELLO_SEND: u8 = 0x00;
pub const CPACK_OP_HELLO_REPLY: u8 = 0x01;
pub const CPACK_OP_PING_SEND: u8 = 0x02;
pub const CPACK_OP_PING_RECV: u8 = 0x03;
pub const CPACK_OP_BUNCH: u8 = 0x04;

/// HelloSend datagram sent by client to port 7777 during connection initialization.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HelloSend {
    pub connection_id: u32,
    pub payload: Vec<u8>,
    pub hmac: [u8; 32],
    pub raw: Vec<u8>,
}

impl HelloSend {
    /// Validates minimum length 570 bytes (`0x23a`), asserts `+0x5a == 0`,
    /// and parses the 524-byte payload and 32-byte HMAC.
    pub fn parse(data: &[u8]) -> Result<Self, NetError> {
        if data.len() < HELLO_MIN_LEN {
            return Err(NetError::PacketTooSmall {
                expected: HELLO_MIN_LEN,
                actual: data.len(),
            });
        }

        if data[HELLO_PAYLOAD_OFFSET] != 0 {
            return Err(NetError::InvalidUdpPacket(format!(
                "HelloSend check failed: byte at offset +0x{:02x} must be 0, found {}",
                HELLO_PAYLOAD_OFFSET, data[HELLO_PAYLOAD_OFFSET]
            )));
        }

        let connection_id = LittleEndian::read_u32(&data[0..4]);

        let (payload, hmac) = if data.len() >= HELLO_FULL_LEN {
            let p = data[HELLO_PAYLOAD_OFFSET..HELLO_PAYLOAD_OFFSET + HELLO_PAYLOAD_LEN].to_vec();
            let mut h = [0u8; 32];
            h.copy_from_slice(&data[HELLO_HMAC_OFFSET..HELLO_HMAC_OFFSET + 32]);
            (p, h)
        } else {
            let p_len = (data.len() - HELLO_PAYLOAD_OFFSET).min(HELLO_PAYLOAD_LEN);
            let p = data[HELLO_PAYLOAD_OFFSET..HELLO_PAYLOAD_OFFSET + p_len].to_vec();
            (p, [0u8; 32])
        };

        Ok(Self {
            connection_id,
            payload,
            hmac,
            raw: data.to_vec(),
        })
    }

    /// Verifies the SHA-256 HMAC over the 524 bytes from +0x5a against the hash at +0x26a.
    pub fn validate_hmac(&self, key: &[u8]) -> bool {
        if self.raw.len() < HELLO_FULL_LEN {
            return false;
        }
        let data_slice = &self.raw[HELLO_PAYLOAD_OFFSET..HELLO_PAYLOAD_OFFSET + HELLO_PAYLOAD_LEN];
        let computed = hmac_sha256(key, data_slice);
        computed == self.hmac
    }

    /// Builds a valid HelloSend datagram with the specified key, payload, and optional padding.
    pub fn build(
        key: &[u8],
        connection_id: u32,
        payload_524: Option<&[u8]>,
        pad_to: usize,
    ) -> Vec<u8> {
        let target_len = pad_to.max(HELLO_FULL_LEN);
        let mut buf = vec![0u8; target_len];

        LittleEndian::write_u32(&mut buf[0..4], connection_id);
        buf[HELLO_PAYLOAD_OFFSET] = 0;

        if let Some(src) = payload_524 {
            let copy_len = src.len().min(HELLO_PAYLOAD_LEN);
            buf[HELLO_PAYLOAD_OFFSET..HELLO_PAYLOAD_OFFSET + copy_len]
                .copy_from_slice(&src[..copy_len]);
        }

        let hmac = hmac_sha256(
            key,
            &buf[HELLO_PAYLOAD_OFFSET..HELLO_PAYLOAD_OFFSET + HELLO_PAYLOAD_LEN],
        );
        buf[HELLO_HMAC_OFFSET..HELLO_HMAC_OFFSET + 32].copy_from_slice(&hmac);
        buf
    }
}

/// Server reply acknowledging HelloSend and assigning a session ID.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HelloRecvReply {
    pub session_id: u32,
    pub negotiated_mtu: u16,
    pub server_nonce: u32,
}

impl HelloRecvReply {
    pub fn new(session_id: u32, server_nonce: u32) -> Self {
        Self {
            session_id,
            negotiated_mtu: NEGOTIATED_MTU as u16,
            server_nonce,
        }
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut buf = vec![0u8; 16];
        buf[0] = CPACK_OP_HELLO_REPLY;
        LittleEndian::write_u32(&mut buf[1..5], self.session_id);
        LittleEndian::write_u16(&mut buf[5..7], self.negotiated_mtu);
        LittleEndian::write_u32(&mut buf[7..11], self.server_nonce);
        buf
    }

    pub fn decode(data: &[u8]) -> Result<Self, NetError> {
        if data.len() < 11 {
            return Err(NetError::PacketTooSmall {
                expected: 11,
                actual: data.len(),
            });
        }
        if data[0] != CPACK_OP_HELLO_REPLY {
            return Err(NetError::InvalidUdpPacket(format!(
                "Expected HelloRecvReply opcode 0x01, found 0x{:02x}",
                data[0]
            )));
        }
        let session_id = LittleEndian::read_u32(&data[1..5]);
        let negotiated_mtu = LittleEndian::read_u16(&data[5..7]);
        let server_nonce = LittleEndian::read_u32(&data[7..11]);

        Ok(Self {
            session_id,
            negotiated_mtu,
            server_nonce,
        })
    }
}

/// PingSend packet sent by client for MTU discovery and keepalive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PingSend {
    pub sequence: u32,
    pub timestamp: u64,
    pub padding: Vec<u8>,
}

impl PingSend {
    pub fn new(sequence: u32, timestamp: u64, pad_to_mtu: bool) -> Self {
        let header_len = 1 + 4 + 8;
        let pad_len = if pad_to_mtu && NEGOTIATED_MTU > header_len {
            NEGOTIATED_MTU - header_len
        } else {
            0
        };
        Self {
            sequence,
            timestamp,
            padding: vec![0xAA; pad_len],
        }
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut buf = Vec::with_capacity(13 + self.padding.len());
        buf.push(CPACK_OP_PING_SEND);
        let mut num_buf = [0u8; 8];
        LittleEndian::write_u32(&mut num_buf[0..4], self.sequence);
        buf.extend_from_slice(&num_buf[0..4]);
        LittleEndian::write_u64(&mut num_buf, self.timestamp);
        buf.extend_from_slice(&num_buf);
        buf.extend_from_slice(&self.padding);
        buf
    }

    pub fn decode(data: &[u8]) -> Result<Self, NetError> {
        if data.len() < 13 {
            return Err(NetError::PacketTooSmall {
                expected: 13,
                actual: data.len(),
            });
        }
        if data[0] != CPACK_OP_PING_SEND {
            return Err(NetError::InvalidUdpPacket(format!(
                "Expected PingSend opcode 0x02, found 0x{:02x}",
                data[0]
            )));
        }
        let sequence = LittleEndian::read_u32(&data[1..5]);
        let timestamp = LittleEndian::read_u64(&data[5..13]);
        let padding = data[13..].to_vec();

        Ok(Self {
            sequence,
            timestamp,
            padding,
        })
    }
}

/// PingRecv packet sent by server in response to PingSend.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PingRecv {
    pub sequence: u32,
    pub client_timestamp: u64,
    pub server_timestamp: u64,
    pub negotiated_mtu: u16,
}

impl PingRecv {
    pub fn new(sequence: u32, client_timestamp: u64, server_timestamp: u64) -> Self {
        Self {
            sequence,
            client_timestamp,
            server_timestamp,
            negotiated_mtu: NEGOTIATED_MTU as u16,
        }
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut buf = vec![0u8; 23];
        buf[0] = CPACK_OP_PING_RECV;
        LittleEndian::write_u32(&mut buf[1..5], self.sequence);
        LittleEndian::write_u64(&mut buf[5..13], self.client_timestamp);
        LittleEndian::write_u64(&mut buf[13..21], self.server_timestamp);
        LittleEndian::write_u16(&mut buf[21..23], self.negotiated_mtu);
        buf
    }

    pub fn decode(data: &[u8]) -> Result<Self, NetError> {
        if data.len() < 23 {
            return Err(NetError::PacketTooSmall {
                expected: 23,
                actual: data.len(),
            });
        }
        if data[0] != CPACK_OP_PING_RECV {
            return Err(NetError::InvalidUdpPacket(format!(
                "Expected PingRecv opcode 0x03, found 0x{:02x}",
                data[0]
            )));
        }
        let sequence = LittleEndian::read_u32(&data[1..5]);
        let client_timestamp = LittleEndian::read_u64(&data[5..13]);
        let server_timestamp = LittleEndian::read_u64(&data[13..21]);
        let negotiated_mtu = LittleEndian::read_u16(&data[21..23]);

        Ok(Self {
            sequence,
            client_timestamp,
            server_timestamp,
            negotiated_mtu,
        })
    }
}

/// High-level parsed CPackUdp transport packet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CPackUdpPacket {
    HelloSend(HelloSend),
    HelloRecvReply(HelloRecvReply),
    PingSend(PingSend),
    PingRecv(PingRecv),
    Bunch(Vec<u8>),
}

/// Parses an arbitrary incoming UDP datagram from the game port (7777).
pub fn parse_cpack_udp(data: &[u8]) -> Result<CPackUdpPacket, NetError> {
    if data.is_empty() {
        return Err(NetError::PacketTooSmall {
            expected: 1,
            actual: 0,
        });
    }

    match data[0] {
        CPACK_OP_BUNCH => Ok(CPackUdpPacket::Bunch(data[1..].to_vec())),
        CPACK_OP_PING_SEND => PingSend::decode(data).map(CPackUdpPacket::PingSend),
        CPACK_OP_PING_RECV => PingRecv::decode(data).map(CPackUdpPacket::PingRecv),
        CPACK_OP_HELLO_REPLY => HelloRecvReply::decode(data).map(CPackUdpPacket::HelloRecvReply),
        _ => {
            if data.len() >= HELLO_MIN_LEN && data[HELLO_PAYLOAD_OFFSET] == 0 {
                HelloSend::parse(data).map(CPackUdpPacket::HelloSend)
            } else {
                Ok(CPackUdpPacket::Bunch(data.to_vec()))
            }
        }
    }
}

/// Helper returning current timestamp in milliseconds.
pub fn current_time_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hello_send_minimum_length_rejection() {
        let short_data = vec![0u8; 569];
        assert!(matches!(
            HelloSend::parse(&short_data),
            Err(NetError::PacketTooSmall {
                expected: 570,
                actual: 569
            })
        ));
    }

    #[test]
    fn test_hello_send_offset_zero_check() {
        let mut data = vec![0u8; 570];
        data[HELLO_PAYLOAD_OFFSET] = 0xFF;
        assert!(matches!(
            HelloSend::parse(&data),
            Err(NetError::InvalidUdpPacket(_))
        ));
    }

    #[test]
    fn test_hello_send_hmac_validation_success_and_failure() {
        let key = DEFAULT_HMAC_KEY;
        let mut custom_payload = vec![0x42; HELLO_PAYLOAD_LEN];
        custom_payload[0] = 0;

        let packet_bytes = HelloSend::build(key, 12345, Some(&custom_payload), NEGOTIATED_MTU);
        assert_eq!(packet_bytes.len(), NEGOTIATED_MTU);

        let parsed = HelloSend::parse(&packet_bytes).expect("Failed to parse valid HelloSend");
        assert_eq!(parsed.connection_id, 12345);
        assert!(parsed.validate_hmac(key));
        assert!(!parsed.validate_hmac(b"wrong_secret_key"));
    }

    #[test]
    fn test_ping_send_and_recv_exchange() {
        let ping_send = PingSend::new(42, 10002000, true);
        assert_eq!(ping_send.padding.len(), NEGOTIATED_MTU - 13);
        let encoded_send = ping_send.encode();
        assert_eq!(encoded_send.len(), NEGOTIATED_MTU);

        let decoded_send = PingSend::decode(&encoded_send).expect("Failed to decode PingSend");
        assert_eq!(decoded_send.sequence, 42);
        assert_eq!(decoded_send.timestamp, 10002000);

        let ping_recv = PingRecv::new(decoded_send.sequence, decoded_send.timestamp, 10002050);
        let encoded_recv = ping_recv.encode();
        let decoded_recv = PingRecv::decode(&encoded_recv).expect("Failed to decode PingRecv");
        assert_eq!(decoded_recv.sequence, 42);
        assert_eq!(decoded_recv.client_timestamp, 10002000);
        assert_eq!(decoded_recv.server_timestamp, 10002050);
        assert_eq!(decoded_recv.negotiated_mtu, 1414);
    }

    #[test]
    fn test_parse_cpack_udp_dispatch() {
        let key = DEFAULT_HMAC_KEY;
        let hello_bytes = HelloSend::build(key, 999, None, 650);
        let parsed = parse_cpack_udp(&hello_bytes).expect("Failed to parse hello");
        assert!(matches!(parsed, CPackUdpPacket::HelloSend(_)));

        let ping_bytes = PingSend::new(1, 100, false).encode();
        let parsed_ping = parse_cpack_udp(&ping_bytes).expect("Failed to parse ping");
        assert!(matches!(parsed_ping, CPackUdpPacket::PingSend(_)));

        let mut bunch_packet = vec![CPACK_OP_BUNCH];
        bunch_packet.extend_from_slice(&[0x02, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00]);
        let parsed_bunch = parse_cpack_udp(&bunch_packet).expect("Failed to parse bunch");
        match parsed_bunch {
            CPackUdpPacket::Bunch(payload) => {
                assert_eq!(payload, &[0x02, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00]);
            }
            other => panic!("Expected Bunch packet, got {:?}", other),
        }
    }
}
