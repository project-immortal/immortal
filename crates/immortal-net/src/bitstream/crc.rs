// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Unreal Engine 3 `appStrCrc` and Paladins handshake CRC helpers.

/// Unreal Engine 3 CRC32 polynomial (MSB-first, non-reflected).
pub const UE3_CRC32_POLY: u32 = 0x04C1_1DB7;

/// Paladins handshake CRC salt formatted as `"<salt> %d"` with signed `i32` challenge.
pub const HANDSHAKE_CRC_SALT: &str = "895fcf626f55798667e4e94cb7a636af";

const fn build_ue3_crc_table() -> [u32; 256] {
    let mut table = [0u32; 256];
    let mut i = 0usize;
    while i < 256 {
        let mut c = (i as u32) << 24;
        let mut j = 0;
        while j < 8 {
            if (c & 0x8000_0000) != 0 {
                c = (c << 1) ^ UE3_CRC32_POLY;
            } else {
                c <<= 1;
            }
            j += 1;
        }
        table[i] = c;
        i += 1;
    }
    table
}

const UE3_CRC_TABLE: [u32; 256] = build_ue3_crc_table();

/// Computes UE3 `appStrCrc`: MSB-first CRC32 (`0x04C1_1DB7`, init `0xFFFF_FFFF`,
/// final bitwise NOT) over the UTF-16LE code units of `text` (low byte, then high byte).
pub fn ue3_str_crc(text: &str) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for unit in text.encode_utf16() {
        let lo = (unit & 0x00FF) as u8;
        let hi = ((unit >> 8) & 0x00FF) as u8;
        crc = UE3_CRC_TABLE[(((crc >> 24) as u8) ^ lo) as usize] ^ (crc << 8);
        crc = UE3_CRC_TABLE[(((crc >> 24) as u8) ^ hi) as usize] ^ (crc << 8);
    }
    !crc
}

/// Computes the expected `NMT_HandshakeResponse (0x1C)` CRC32 for a given `u32` challenge.
/// Formats the challenge as a signed 32-bit decimal (`%d`), matching client behavior.
pub fn ue3_handshake_crc(challenge: u32) -> u32 {
    let formatted = format!("{} {}", HANDSHAKE_CRC_SALT, challenge as i32);
    ue3_str_crc(&formatted)
}
