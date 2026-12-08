// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Unreal Engine 3 LSB-first `FBitWriter`.

use crate::error::NetError;

/// LSB-first bit writer matching UE3 `FBitWriter`.
#[derive(Debug, Clone, Default)]
pub struct BitWriter {
    data: Vec<u8>,
    num_bits: usize,
}

impl BitWriter {
    /// Creates an empty `BitWriter`.
    pub fn new() -> Self {
        Self {
            data: Vec::new(),
            num_bits: 0,
        }
    }

    /// Creates a `BitWriter` pre-allocated for at least `bits` bits.
    pub fn with_capacity_bits(bits: usize) -> Self {
        Self {
            data: Vec::with_capacity(bits.div_ceil(8)),
            num_bits: 0,
        }
    }

    /// Returns the total number of written bits.
    #[inline]
    pub fn num_bits(&self) -> usize {
        self.num_bits
    }

    /// Returns the written bytes (trailing unused bits in the final byte are zero).
    #[inline]
    pub fn as_bytes(&self) -> &[u8] {
        &self.data
    }

    /// Consumes the writer and returns the written byte vector.
    #[inline]
    pub fn into_bytes(self) -> Vec<u8> {
        self.data
    }

    /// Appends a single LSB-first bit.
    pub fn write_bit(&mut self, bit: bool) {
        let byte_idx = self.num_bits >> 3;
        if byte_idx >= self.data.len() {
            self.data.push(0);
        }
        if bit {
            self.data[byte_idx] |= 1u8 << (self.num_bits & 7);
        }
        self.num_bits += 1;
    }

    /// Writes a variable-width unsigned integer in `[0, value_max)` using UE3
    /// `FBitWriter::WriteIntWrapped` (`while written + mask < value_max`) with `u64`
    /// arithmetic. Rejects `value_max == 0` or `value >= value_max`.
    pub fn write_int(&mut self, value: u32, value_max: u32) -> Result<(), NetError> {
        if value_max == 0 || value >= value_max {
            return Err(NetError::BunchError(format!(
                "BitWriter::write_int value {} out of bounds for value_max {}",
                value, value_max
            )));
        }
        let max_u64 = u64::from(value_max);
        let val_u64 = u64::from(value);
        let mut written: u64 = 0;
        let mut mask: u64 = 1;
        if max_u64 > 1 {
            while written.saturating_add(mask) < max_u64 {
                if mask >= (1u64 << 32) {
                    break;
                }
                if (val_u64 & mask) != 0 {
                    self.write_bit(true);
                    written |= mask;
                } else {
                    self.write_bit(false);
                }
                mask <<= 1;
            }
        }
        Ok(())
    }

    /// Writes `count` raw LSB-first bits from `src`.
    pub fn write_bits(&mut self, src: &[u8], count: usize) -> Result<(), NetError> {
        let avail_bits = src.len().saturating_mul(8);
        if count > avail_bits {
            return Err(NetError::BunchError(format!(
                "BitWriter::write_bits requested {} bits from {}-bit source",
                count, avail_bits
            )));
        }
        for i in 0..count {
            let bit = ((src[i >> 3] >> (i & 7)) & 1) != 0;
            self.write_bit(bit);
        }
        Ok(())
    }

    /// Writes all bytes of `src` LSB-first.
    pub fn write_bytes(&mut self, src: &[u8]) {
        if (self.num_bits & 7) == 0 {
            self.data.extend_from_slice(src);
            self.num_bits += src.len() * 8;
        } else {
            for &byte in src {
                for bit_idx in 0..8 {
                    self.write_bit(((byte >> bit_idx) & 1) != 0);
                }
            }
        }
    }

    /// Writes an 8-bit unsigned integer.
    pub fn write_u8(&mut self, val: u8) {
        self.write_bytes(&[val]);
    }

    /// Writes a 16-bit little-endian unsigned integer.
    pub fn write_u16(&mut self, val: u16) {
        self.write_bytes(&val.to_le_bytes());
    }

    /// Writes a 32-bit little-endian unsigned integer.
    pub fn write_u32(&mut self, val: u32) {
        self.write_bytes(&val.to_le_bytes());
    }

    /// Writes a 32-bit little-endian signed integer.
    pub fn write_i32(&mut self, val: i32) {
        self.write_bytes(&val.to_le_bytes());
    }

    /// Writes a 64-bit little-endian unsigned integer.
    pub fn write_u64(&mut self, val: u64) {
        self.write_bytes(&val.to_le_bytes());
    }

    /// Writes a 32-bit little-endian IEEE-754 float (preserving exact bit representation).
    pub fn write_f32(&mut self, val: f32) {
        self.write_bytes(&val.to_bits().to_le_bytes());
    }

    /// Writes a UE3 `SerializeCompressedVector`:
    /// rounds finite components to `i64`, selects minimal `BitsMinus1` in `0..20`
    /// where `-(1 << (BitsMinus1 + 1)) <= c < (1 << (BitsMinus1 + 1))`, writes
    /// `BitsMinus1` via `write_int(bits_minus1, 20)`, and encodes X/Y/Z with `Bias` & `Max`.
    pub fn write_compressed_vector(&mut self, value: [f32; 3]) -> Result<(), NetError> {
        for &c in &value {
            if !c.is_finite() {
                return Err(NetError::BunchError(
                    "BitWriter::write_compressed_vector received non-finite component".to_string(),
                ));
            }
        }
        let ix = value[0].round() as i64;
        let iy = value[1].round() as i64;
        let iz = value[2].round() as i64;

        let mut bits_minus1: u32 = 0;
        while bits_minus1 < 20 {
            let bias = 1i64 << (bits_minus1 + 1);
            if ix >= -bias && ix < bias && iy >= -bias && iy < bias && iz >= -bias && iz < bias {
                break;
            }
            bits_minus1 += 1;
        }
        if bits_minus1 >= 20 {
            return Err(NetError::BunchError(format!(
                "BitWriter::write_compressed_vector ({}, {}, {}) exceeds 20-bit signed range",
                ix, iy, iz
            )));
        }

        self.write_int(bits_minus1, 20)?;
        let bias = 1i64 << (bits_minus1 + 1);
        let max_val = 1u32 << (bits_minus1 + 2);
        self.write_int((ix + bias) as u32, max_val)?;
        self.write_int((iy + bias) as u32, max_val)?;
        self.write_int((iz + bias) as u32, max_val)?;
        Ok(())
    }

    /// Writes a UE3 `SerializeCompressedRotator` in `(Pitch, Yaw, Roll)` order:
    /// per component, `1b bNonZero` + optional `u8` (`(c >> 8) & 0xFF`).
    pub fn write_compressed_rotator(&mut self, value: [i32; 3]) {
        for &c in &value {
            let byte = ((c >> 8) & 0xFF) as u8;
            if byte != 0 {
                self.write_bit(true);
                self.write_u8(byte);
            } else {
                self.write_bit(false);
            }
        }
    }

    /// Writes a UE3 `FString`:
    /// - Empty string writes `i32(0)` with 0 trailing bytes.
    /// - Pure ASCII writes positive `i32(len + 1)`, ASCII bytes, and `0x00`.
    /// - Non-ASCII Unicode writes negative `-(utf16_len + 1)`, UTF-16LE code units, and `0x0000`.
    pub fn write_fstring(&mut self, text: &str) {
        if text.is_empty() {
            self.write_i32(0);
            return;
        }
        if text.is_ascii() {
            let bytes = text.as_bytes();
            self.write_i32((bytes.len() + 1) as i32);
            self.write_bytes(bytes);
            self.write_u8(0);
        } else {
            let mut units: Vec<u16> = text.encode_utf16().collect();
            units.push(0);
            self.write_i32(-(units.len() as i32));
            for unit in units {
                self.write_u16(unit);
            }
        }
    }

    /// Appends the UE3 trailing `1` stop bit and zero-pads to the next byte boundary
    /// (`UNetConnection::FlushNet`).
    pub fn finish_with_stop_bit(mut self) -> Vec<u8> {
        self.write_bit(true);
        while (self.num_bits & 7) != 0 {
            self.write_bit(false);
        }
        self.data
    }
}
