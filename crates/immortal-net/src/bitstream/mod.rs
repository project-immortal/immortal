// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! # Unreal Engine 3 LSB-First Bitstream Primitives & `appStrCrc`
//! Cleanroom implementation of Unreal Engine 3 bit-level reading/writing
//! (`FBitReader` / `FBitWriter` LSB-first bit packing, variable-width
//! `SerializeInt` / `WriteIntWrapped`, trailing stop-bit framing, `FString`
//! encoding, and UTF-16LE MSB-first CRC32 `appStrCrc`).

pub mod crc;
pub mod reader;
pub mod writer;

#[cfg(test)]
mod tests;

pub use crc::{ue3_handshake_crc, ue3_str_crc, HANDSHAKE_CRC_SALT, UE3_CRC32_POLY};
pub use reader::BitReader;
pub use writer::BitWriter;

use crate::error::NetError;

/// Maximum permitted `FString` character/byte length for bounded decoding (`PSL-INV-011`).
pub const MAX_FSTRING_LEN: usize = 4096;

/// Strips the UE3 trailing stop bit (`UNetConnection::ReceivedRawPacket` framing)
/// and returns the exact number of payload data bits preceding the highest set bit
/// in the final byte. Rejects empty slices and slices ending in `0x00`.
pub fn strip_stop_bit(ue3_bytes: &[u8]) -> Result<usize, NetError> {
    let Some(&last_byte) = ue3_bytes.last() else {
        return Err(NetError::InvalidUdpPacket(
            "Empty UE3 bitstream payload".to_string(),
        ));
    };
    if last_byte == 0 {
        return Err(NetError::InvalidUdpPacket(
            "Invalid trailing byte 0x00 (missing UE3 stop bit)".to_string(),
        ));
    }
    let total_raw_bits = ue3_bytes.len().checked_mul(8).ok_or_else(|| {
        NetError::BunchError("UE3 payload bit length arithmetic overflow".to_string())
    })?;
    Ok(total_raw_bits - 1 - last_byte.leading_zeros() as usize)
}
