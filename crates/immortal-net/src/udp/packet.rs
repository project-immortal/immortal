// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! UE3 `UNetConnection` bit-packed packet and bunch codec (`Ue3Packet` / `Bunch`).

use crate::bitstream::{strip_stop_bit, BitReader, BitWriter};
use crate::error::NetError;
use crate::udp::cpack_udp::CPACK_OP_BUNCH;
use crate::udp::pcom_prefix::{PcomPrefix, PCOM_PREFIX_LEN, SUBFLAG_UNSEQUENCED};

/// Type alias aligning with UE3 `FInBunch` bit-packed bunch structure.
pub type FInBunch = Bunch;

/// `MAX_PACKETID` = `0x4000` (16384 -> 14-bit `SerializeInt`).
pub const MAX_PACKETID: u32 = 0x4000;

/// `MAX_CHANNELS` = `0x800` (2048 -> 11-bit `SerializeInt`).
pub const MAX_CHANNELS: u32 = 0x800;

/// `MAX_CHSEQUENCE` = `0x400` (1024 -> 10-bit `SerializeInt`, 1-based reliable sequence).
pub const MAX_CHSEQUENCE: u32 = 0x400;

/// `CHTYPE_MAX` = `8` (3-bit `SerializeInt`).
pub const CHTYPE_MAX: u32 = 8;

/// Standard UDP `MaxPacket` = `0x240` (`576` bytes; `UTcpipConnection::InitConnection`).
pub const DEFAULT_MAX_PACKET: usize = 0x240;

/// Standard UDP `MaxPacket * 8` = `4608` bits (`13` bits for `< 512`, `12` bits for `512..=4095`).
pub const DEFAULT_MAX_PACKET_BITS: usize = DEFAULT_MAX_PACKET * 8;

/// Extended UDP (`?exudp>=1`) `MaxPacket * 8` = `0x1F0 * 8` = `3968` bits (`496` bytes).
pub const EXUDP_MAX_PACKET_BITS: usize = 0x1F0 * 8;

/// Dedicated server / Ethernet standard MTU `1440 * 8` = `11520` bits (`1440` bytes).
pub const MAX_ALLOWED_PACKET_BITS: usize = 1440 * 8;

// Engine Channel Index Assignments (`UNetConnection::CreateChannel`)
pub const CONTROL_CHANNEL_INDEX: u32 = 0;
pub const MARSHAL_CHANNEL_INDEX: u32 = 1;
pub const VOICE_CHANNEL_INDEX: u32 = 2;
pub const ACTOR_CHANNEL_INDEX: u32 = 3;

/// UE3 Channel Type Indexing (`UChannel::ChannelClasses[8]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Ue3ChannelType {
    None = 0,
    Control = 1,
    Actor = 2,
    File = 3,
    Voice = 4,
    Marshal = 5,
}

impl Ue3ChannelType {
    pub fn from_u8(val: u8) -> Result<Self, NetError> {
        match val {
            0 => Ok(Self::None),
            1 => Ok(Self::Control),
            2 => Ok(Self::Actor),
            3 => Ok(Self::File),
            4 => Ok(Self::Voice),
            5 => Ok(Self::Marshal),
            other => Err(NetError::InvalidUdpPacket(format!(
                "Invalid UE3 channel type 0x{:02x}",
                other
            ))),
        }
    }
}

/// Bit-packed header flags for UE3 bunch transmission.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BunchFlags {
    pub b_open: bool,
    pub b_close: bool,
    pub b_reliable: bool,
    pub b_partial: bool,
}

impl BunchFlags {
    /// Returns `true` when `b_open || b_close` (the UE3 `bControl` header flag).
    #[inline]
    pub fn is_control(&self) -> bool {
        self.b_open || self.b_close
    }

    pub fn to_byte(&self) -> u8 {
        let mut b = 0u8;
        if self.b_open {
            b |= 0x01;
        }
        if self.b_close {
            b |= 0x02;
        }
        if self.b_reliable {
            b |= 0x04;
        }
        if self.b_partial {
            b |= 0x08;
        }
        b
    }

    pub fn from_byte(b: u8) -> Self {
        Self {
            b_open: (b & 0x01) != 0,
            b_close: (b & 0x02) != 0,
            b_reliable: (b & 0x04) != 0,
            b_partial: (b & 0x08) != 0,
        }
    }
}

/// Unreal Engine 3 Bunch Header.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BunchHeader {
    pub ch_index: u32,
    pub ch_type: Ue3ChannelType,
    pub flags: BunchFlags,
    pub ch_sequence: u32,
}

/// Unreal Engine 3 `FInBunch` / `FOutBunch` bit-packed payload unit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bunch {
    pub header: BunchHeader,
    pub num_bits: usize,
    pub data: Vec<u8>,
}

impl Bunch {
    /// Creates a byte-aligned `Bunch` with `num_bits = data.len() * 8`.
    pub fn new(header: BunchHeader, data: Vec<u8>) -> Self {
        let num_bits = data.len() * 8;
        Self {
            header,
            num_bits,
            data,
        }
    }

    /// Creates a `Bunch` with an explicit bit length `num_bits`.
    pub fn with_bits(header: BunchHeader, num_bits: usize, data: Vec<u8>) -> Self {
        Self {
            header,
            num_bits,
            data,
        }
    }

    /// Creates a Channel 0 reliable control bunch (`b_open = false, b_close = false, b_reliable = true`).
    pub fn control(ch_sequence: u32, data: Vec<u8>) -> Self {
        let num_bits = data.len() * 8;
        Self::control_with_bits(ch_sequence, num_bits, data)
    }

    /// Creates a Channel 0 reliable control bunch with an explicit bit length `num_bits`.
    pub fn control_with_bits(ch_sequence: u32, num_bits: usize, data: Vec<u8>) -> Self {
        Self {
            header: BunchHeader {
                ch_index: CONTROL_CHANNEL_INDEX,
                ch_type: Ue3ChannelType::Control,
                flags: BunchFlags {
                    b_open: false,
                    b_close: false,
                    b_reliable: true,
                    b_partial: false,
                },
                ch_sequence,
            },
            num_bits,
            data,
        }
    }

    /// Creates a Channel 0 opening reliable control bunch (`b_open = true, b_reliable = true`).
    pub fn control_open(ch_sequence: u32, data: Vec<u8>) -> Self {
        let num_bits = data.len() * 8;
        Self {
            header: BunchHeader {
                ch_index: CONTROL_CHANNEL_INDEX,
                ch_type: Ue3ChannelType::Control,
                flags: BunchFlags {
                    b_open: true,
                    b_close: false,
                    b_reliable: true,
                    b_partial: false,
                },
                ch_sequence,
            },
            num_bits,
            data,
        }
    }

    /// Creates an Actor Channel (`ACTOR_CHANNEL_INDEX = 3`) reliable bunch.
    pub fn actor(ch_sequence: u32, b_open: bool, data: Vec<u8>) -> Self {
        let num_bits = data.len() * 8;
        Self {
            header: BunchHeader {
                ch_index: ACTOR_CHANNEL_INDEX,
                ch_type: Ue3ChannelType::Actor,
                flags: BunchFlags {
                    b_open,
                    b_close: false,
                    b_reliable: true,
                    b_partial: false,
                },
                ch_sequence,
            },
            num_bits,
            data,
        }
    }

    /// Writes the bit-packed UE3 bunch header and payload bits into `writer`.
    pub fn encode_bits(
        &self,
        writer: &mut BitWriter,
        max_packet_bits: usize,
    ) -> Result<(), NetError> {
        if max_packet_bits == 0 || max_packet_bits > u32::MAX as usize {
            return Err(NetError::BunchError(format!(
                "Invalid max_packet_bits {}",
                max_packet_bits
            )));
        }
        if self.num_bits >= max_packet_bits {
            return Err(NetError::PayloadTooLarge {
                length: self.num_bits,
                max: max_packet_bits.saturating_sub(1),
            });
        }
        let b_control = self.header.flags.is_control();
        writer.write_bit(b_control);
        if b_control {
            writer.write_bit(self.header.flags.b_open);
            writer.write_bit(self.header.flags.b_close);
        }
        writer.write_bit(self.header.flags.b_reliable);
        writer.write_int(self.header.ch_index, MAX_CHANNELS)?;
        if self.header.flags.b_reliable {
            writer.write_int(self.header.ch_sequence, MAX_CHSEQUENCE)?;
        }
        if self.header.flags.b_reliable || self.header.flags.b_open {
            writer.write_int(self.header.ch_type as u32, CHTYPE_MAX)?;
        }
        writer.write_int(self.num_bits as u32, max_packet_bits as u32)?;
        writer.write_bits(&self.data, self.num_bits)?;
        Ok(())
    }

    /// Reads a bit-packed UE3 bunch header and payload from `reader`.
    pub fn decode_bits(
        reader: &mut BitReader<'_>,
        max_packet_bits: usize,
    ) -> Result<Self, NetError> {
        if max_packet_bits == 0 || max_packet_bits > u32::MAX as usize {
            return Err(NetError::BunchError(format!(
                "Invalid max_packet_bits {}",
                max_packet_bits
            )));
        }
        let b_control = reader.read_bit()?;
        let (b_open, b_close) = if b_control {
            (reader.read_bit()?, reader.read_bit()?)
        } else {
            (false, false)
        };
        let b_reliable = reader.read_bit()?;
        let ch_index = reader.read_int(MAX_CHANNELS)?;
        let ch_sequence = if b_reliable {
            reader.read_int(MAX_CHSEQUENCE)?
        } else {
            0
        };
        let ch_type = if b_reliable || b_open {
            Ue3ChannelType::from_u8(reader.read_int(CHTYPE_MAX)? as u8)?
        } else {
            Ue3ChannelType::None
        };
        let num_bits = reader.read_int(max_packet_bits as u32)? as usize;
        let data = reader.read_bits(num_bits)?;

        Ok(Self {
            header: BunchHeader {
                ch_index,
                ch_type,
                flags: BunchFlags {
                    b_open,
                    b_close,
                    b_reliable,
                    b_partial: false,
                },
                ch_sequence,
            },
            num_bits,
            data,
        })
    }

    /// Serializes this bunch into a standalone UE3 bit-packed byte stream terminated with a stop bit.
    pub fn encode(&self) -> Result<Vec<u8>, NetError> {
        let mut writer = BitWriter::with_capacity_bits(48 + self.num_bits);
        self.encode_bits(&mut writer, DEFAULT_MAX_PACKET_BITS)?;
        Ok(writer.finish_with_stop_bit())
    }

    /// Deserializes a standalone stop-bit-terminated bit-packed bunch.
    pub fn decode(data: &[u8]) -> Result<Self, NetError> {
        let total_bits = strip_stop_bit(data)?;
        let mut reader = BitReader::new(data, total_bits)?;
        Self::decode_bits(&mut reader, DEFAULT_MAX_PACKET_BITS)
    }

    /// Serializes bunch prefixed with `CPACK_OP_BUNCH (0x04)` for legacy CPackUdp transport.
    pub fn encode_cpack_udp(&self) -> Result<Vec<u8>, NetError> {
        let encoded = self.encode()?;
        let mut buf = Vec::with_capacity(1 + encoded.len());
        buf.push(CPACK_OP_BUNCH);
        buf.extend_from_slice(&encoded);
        Ok(buf)
    }

    /// Deserializes bunch from wire bytes that may optionally include the `CPACK_OP_BUNCH (0x04)` prefix.
    pub fn decode_cpack_udp(data: &[u8]) -> Result<Self, NetError> {
        if !data.is_empty() && data[0] == CPACK_OP_BUNCH {
            Self::decode(&data[1..])
        } else {
            Self::decode(data)
        }
    }
}

/// Cleanroom representation of a full UE3 `PComNetConn` UDP 7777 datagram.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ue3Packet {
    pub pcom_prefix: PcomPrefix,
    pub packet_id: u16,
    pub acks: Vec<u16>,
    pub bunches: Vec<Bunch>,
}

impl Ue3Packet {
    /// Creates a new `Ue3Packet` with the given 6-byte outer prefix and 14-bit `packet_id`.
    pub fn new(pcom_prefix: [u8; PCOM_PREFIX_LEN], packet_id: u16) -> Self {
        Self::new_with_prefix(PcomPrefix::from(pcom_prefix), packet_id)
    }

    /// Creates a new `Ue3Packet` with a dynamic `PcomPrefix` and 14-bit `packet_id`.
    pub fn new_with_prefix(pcom_prefix: PcomPrefix, packet_id: u16) -> Self {
        Self {
            pcom_prefix,
            packet_id,
            acks: Vec::new(),
            bunches: Vec::new(),
        }
    }

    /// Encodes the packet using `DEFAULT_MAX_PACKET_BITS` (`4608` bits = `576` bytes).
    pub fn encode(&self) -> Result<Vec<u8>, NetError> {
        self.encode_with_max_bits(DEFAULT_MAX_PACKET_BITS)
    }

    /// Encodes the packet into a full PCom wire datagram with its transport prefix.
    pub fn encode_pcom(&self, max_packet_bits: usize) -> Result<Vec<u8>, NetError> {
        self.encode_with_max_bits(max_packet_bits)
    }

    /// Encodes the packet with an explicit `max_packet_bits` (`4608` standard UDP or `3968` `?exudp>=1`).
    pub fn encode_with_max_bits(&self, max_packet_bits: usize) -> Result<Vec<u8>, NetError> {
        if max_packet_bits == 0 || max_packet_bits > MAX_ALLOWED_PACKET_BITS {
            return Err(NetError::BunchError(format!(
                "max_packet_bits {} out of bounds (1..={})",
                max_packet_bits, MAX_ALLOWED_PACKET_BITS
            )));
        }
        let mut writer = BitWriter::with_capacity_bits(64);
        writer.write_int(u32::from(self.packet_id), MAX_PACKETID)?;

        for &ack_id in &self.acks {
            writer.write_bit(true);
            writer.write_int(u32::from(ack_id), MAX_PACKETID)?;
        }

        for bunch in &self.bunches {
            writer.write_bit(false);
            bunch.encode_bits(&mut writer, max_packet_bits)?;
        }

        if writer.num_bits() >= max_packet_bits {
            return Err(NetError::PayloadTooLarge {
                length: writer.num_bits() + 1,
                max: max_packet_bits,
            });
        }

        let ue3_bytes = writer.finish_with_stop_bit();
        let prefix_bytes = self.pcom_prefix.to_bytes();
        let mut out = Vec::with_capacity(prefix_bytes.len() + ue3_bytes.len());
        out.extend_from_slice(&prefix_bytes);
        out.extend_from_slice(&ue3_bytes);
        Ok(out)
    }

    /// Decodes a `PComNetConn` UDP datagram using `DEFAULT_MAX_PACKET_BITS` (`4608` bits).
    pub fn decode(datagram: &[u8]) -> Result<Self, NetError> {
        Self::decode_with_max_bits(datagram, DEFAULT_MAX_PACKET_BITS)
    }

    /// Decodes a `PComNetConn` UDP datagram with explicit `max_packet_bits` bounds enforcement.
    pub fn decode_with_max_bits(datagram: &[u8], max_packet_bits: usize) -> Result<Self, NetError> {
        if max_packet_bits == 0 || max_packet_bits > MAX_ALLOWED_PACKET_BITS {
            return Err(NetError::BunchError(format!(
                "max_packet_bits {} out of bounds (1..={})",
                max_packet_bits, MAX_ALLOWED_PACKET_BITS
            )));
        }

        let (pcom_prefix, ue3_bytes) = Self::split_prefix(datagram)?;

        let max_ue3_bytes = max_packet_bits.div_ceil(8);
        if ue3_bytes.len() > max_ue3_bytes {
            return Err(NetError::PayloadTooLarge {
                length: ue3_bytes.len(),
                max: max_ue3_bytes,
            });
        }

        let total_bits = strip_stop_bit(ue3_bytes)?;
        if total_bits >= max_packet_bits {
            return Err(NetError::PayloadTooLarge {
                length: total_bits + 1,
                max: max_packet_bits,
            });
        }

        let mut reader = BitReader::new(ue3_bytes, total_bits)?;
        let packet_id = reader.read_int(MAX_PACKETID)? as u16;
        let mut acks = Vec::new();
        let mut bunches = Vec::new();

        let max_records = max_packet_bits / 15 + 1;
        let mut record_count = 0usize;
        while !reader.at_end() {
            record_count += 1;
            if record_count > max_records {
                return Err(NetError::BunchError(format!(
                    "Packet record count exceeded bound {}",
                    max_records
                )));
            }
            if reader.read_bit()? {
                acks.push(reader.read_int(MAX_PACKETID)? as u16);
            } else {
                bunches.push(Bunch::decode_bits(&mut reader, max_packet_bits)?);
            }
        }

        Ok(Self {
            pcom_prefix,
            packet_id,
            acks,
            bunches,
        })
    }

    fn split_prefix(datagram: &[u8]) -> Result<(PcomPrefix, &[u8]), NetError> {
        if datagram.len() >= 10
            && (datagram.starts_with(&[0x01, 0x00, 0x00, 0x00])
                || datagram.starts_with(&[0x00, 0x00, 0x00, 0x00]))
            && (datagram[8..10] == [0x00, 0x01] || datagram[8..10] == [0x00, 0x10])
        {
            let magic = [datagram[0], datagram[1], datagram[2], datagram[3]];
            let seq = u32::from_le_bytes(datagram[4..8].try_into().unwrap());
            let subflag = u16::from_be_bytes(datagram[8..10].try_into().unwrap());

            if subflag == SUBFLAG_UNSEQUENCED {
                return Err(NetError::UnsequencedControlFrame {
                    magic,
                    subflags: subflag,
                    len: datagram.len(),
                });
            }

            if seq == 1 {
                if datagram.len() < 17 {
                    return Err(NetError::PacketTooSmall {
                        expected: 17,
                        actual: datagram.len(),
                    });
                }
                let mut token = [0u8; 6];
                token.copy_from_slice(&datagram[10..16]);
                Ok((
                    PcomPrefix::DedicatedSequenced {
                        sequence: seq,
                        subflag,
                        session_token: Some(token),
                    },
                    &datagram[16..],
                ))
            } else {
                if datagram.len() < 11 {
                    return Err(NetError::PacketTooSmall {
                        expected: 11,
                        actual: datagram.len(),
                    });
                }
                Ok((
                    PcomPrefix::DedicatedSequenced {
                        sequence: seq,
                        subflag,
                        session_token: None,
                    },
                    &datagram[10..],
                ))
            }
        } else if datagram.len() >= 7
            && (datagram[0] == 0x00 || (datagram.len() >= 6 && datagram[4..6] == [0x00, 0x01]))
        {
            let seq = u32::from_le_bytes(datagram[0..4].try_into().unwrap());
            let subflag = u16::from_be_bytes(datagram[4..6].try_into().unwrap());
            Ok((
                PcomPrefix::Standalone {
                    sequence: seq,
                    subflag,
                },
                &datagram[PCOM_PREFIX_LEN..],
            ))
        } else if datagram.len() > PCOM_PREFIX_LEN {
            Ok((
                PcomPrefix::Raw(datagram[..PCOM_PREFIX_LEN].to_vec()),
                &datagram[PCOM_PREFIX_LEN..],
            ))
        } else {
            Err(NetError::PacketTooSmall {
                expected: PCOM_PREFIX_LEN + 1,
                actual: datagram.len(),
            })
        }
    }
}
