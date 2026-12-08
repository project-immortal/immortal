// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Unreal Engine 3 LSB-first `FBitReader`.

use crate::bitstream::MAX_FSTRING_LEN;
use crate::error::NetError;

/// LSB-first bit reader matching UE3 `FBitReader`.
#[derive(Debug, Clone)]
pub struct BitReader<'a> {
    data: &'a [u8],
    num_bits: usize,
    pos: usize,
}

impl<'a> BitReader<'a> {
    /// Creates a new `BitReader` over `data` spanning `num_bits` valid LSB-first bits.
    pub fn new(data: &'a [u8], num_bits: usize) -> Result<Self, NetError> {
        let capacity_bits = data.len().saturating_mul(8);
        if num_bits > capacity_bits {
            return Err(NetError::BunchError(format!(
                "BitReader num_bits ({}) exceeds buffer capacity ({} bits)",
                num_bits, capacity_bits
            )));
        }
        Ok(Self {
            data,
            num_bits,
            pos: 0,
        })
    }

    /// Returns `true` when all bits have been consumed.
    #[inline]
    pub fn at_end(&self) -> bool {
        self.pos >= self.num_bits
    }

    /// Returns the number of unread bits remaining.
    #[inline]
    pub fn bits_left(&self) -> usize {
        self.num_bits.saturating_sub(self.pos)
    }

    /// Returns the current bit cursor position.
    #[inline]
    pub fn position(&self) -> usize {
        self.pos
    }

    /// Reads a single LSB-first bit.
    pub fn read_bit(&mut self) -> Result<bool, NetError> {
        if self.pos >= self.num_bits {
            return Err(NetError::BunchError(format!(
                "BitReader underflow at bit {} (total {} bits)",
                self.pos, self.num_bits
            )));
        }
        let byte = self.data[self.pos >> 3];
        let bit = ((byte >> (self.pos & 7)) & 1) != 0;
        self.pos += 1;
        Ok(bit)
    }

    /// Reads a variable-width unsigned integer in `[0, value_max)` using UE3
    /// `FBitReader::SerializeInt` (`while value + mask < value_max`) with `u64`
    /// arithmetic to prevent shift/addition overflow.
    pub fn read_int(&mut self, value_max: u32) -> Result<u32, NetError> {
        if value_max == 0 {
            return Err(NetError::BunchError(
                "BitReader::read_int called with value_max == 0".to_string(),
            ));
        }
        let max_u64 = u64::from(value_max);
        let mut value: u64 = 0;
        let mut mask: u64 = 1;
        if max_u64 > 1 {
            while value.saturating_add(mask) < max_u64 {
                if mask >= (1u64 << 32) {
                    break;
                }
                if self.read_bit()? {
                    value |= mask;
                }
                mask <<= 1;
            }
        }
        Ok(value as u32)
    }

    /// Reads `count` raw bits into a byte-aligned LSB-first buffer (`ceil(count / 8)` bytes).
    pub fn read_bits(&mut self, count: usize) -> Result<Vec<u8>, NetError> {
        if count > self.bits_left() {
            return Err(NetError::BunchError(format!(
                "BitReader payload underflow: requested {} bits at bit {}, only {} bits left",
                count,
                self.pos,
                self.bits_left()
            )));
        }
        let byte_len = count.div_ceil(8);
        let mut out = vec![0u8; byte_len];
        for i in 0..count {
            if self.read_bit()? {
                out[i >> 3] |= 1u8 << (i & 7);
            }
        }
        Ok(out)
    }

    /// Reads `count` raw bytes (`count * 8` bits) from the bitstream.
    pub fn read_bytes(&mut self, count: usize) -> Result<Vec<u8>, NetError> {
        let bit_count = count.checked_mul(8).ok_or_else(|| {
            NetError::BunchError(format!("BitReader::read_bytes bit overflow for {}", count))
        })?;
        self.read_bits(bit_count)
    }

    /// Reads an 8-bit unsigned integer.
    pub fn read_u8(&mut self) -> Result<u8, NetError> {
        let bytes = self.read_bytes(1)?;
        Ok(bytes[0])
    }

    /// Reads a 16-bit little-endian unsigned integer.
    pub fn read_u16(&mut self) -> Result<u16, NetError> {
        let bytes = self.read_bytes(2)?;
        Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
    }

    /// Reads a 32-bit little-endian unsigned integer.
    pub fn read_u32(&mut self) -> Result<u32, NetError> {
        let bytes = self.read_bytes(4)?;
        Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    /// Reads a 32-bit little-endian signed integer.
    pub fn read_i32(&mut self) -> Result<i32, NetError> {
        let bytes = self.read_bytes(4)?;
        Ok(i32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    /// Reads a 64-bit little-endian unsigned integer.
    pub fn read_u64(&mut self) -> Result<u64, NetError> {
        let bytes = self.read_bytes(8)?;
        Ok(u64::from_le_bytes([
            bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
        ]))
    }

    /// Reads a 32-bit little-endian IEEE-754 float.
    pub fn read_f32(&mut self) -> Result<f32, NetError> {
        let bytes = self.read_bytes(4)?;
        Ok(f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    /// Reads a UE3 `SerializeCompressedVector`:
    /// `BitsMinus1 = read_int(20)`, `Bias = 1 << (BitsMinus1 + 1)`,
    /// `Max = 1 << (BitsMinus1 + 2)`, followed by X/Y/Z as `read_int(Max) - Bias`.
    pub fn read_compressed_vector(&mut self) -> Result<[f32; 3], NetError> {
        let bits_minus1 = self.read_int(20)?;
        let bias = 1i64 << (bits_minus1 + 1);
        let max_val = 1u32 << (bits_minus1 + 2);
        let x = (i64::from(self.read_int(max_val)?) - bias) as f32;
        let y = (i64::from(self.read_int(max_val)?) - bias) as f32;
        let z = (i64::from(self.read_int(max_val)?) - bias) as f32;
        Ok([x, y, z])
    }

    /// Reads a UE3 `SerializeCompressedRotator` in `(Pitch, Yaw, Roll)` order:
    /// per component, `1b bNonZero` + optional `u8` shifted left by `8`.
    pub fn read_compressed_rotator(&mut self) -> Result<[i32; 3], NetError> {
        let mut out = [0i32; 3];
        for slot in &mut out {
            if self.read_bit()? {
                *slot = i32::from(self.read_u8()?) << 8;
            }
        }
        Ok(out)
    }

    /// Reads a UE3 `FString` (`i32` length prefix):
    /// - `0` -> empty string (0 trailing bytes)
    /// - `> 0` -> ASCII/UTF-8 bytes including trailing NUL (`<= MAX_FSTRING_LEN`)
    /// - `< 0` -> `-len` UTF-16LE code units including trailing NUL (`<= MAX_FSTRING_LEN`, `checked_neg()`)
    pub fn read_fstring(&mut self) -> Result<String, NetError> {
        let raw_len = self.read_i32()?;
        if raw_len == 0 {
            return Ok(String::new());
        }
        if raw_len > 0 {
            let len = raw_len as usize;
            if len > MAX_FSTRING_LEN {
                return Err(NetError::PayloadTooLarge {
                    length: len,
                    max: MAX_FSTRING_LEN,
                });
            }
            let mut buf = self.read_bytes(len)?;
            if buf.last() == Some(&0) {
                buf.pop();
            }
            String::from_utf8(buf).map_err(NetError::Utf8)
        } else {
            let positive_len = raw_len.checked_neg().ok_or_else(|| {
                NetError::InvalidUdpPacket(format!(
                    "Integer negation overflow on FString length {}",
                    raw_len
                ))
            })?;
            let len = positive_len as usize;
            if len > MAX_FSTRING_LEN {
                return Err(NetError::PayloadTooLarge {
                    length: len,
                    max: MAX_FSTRING_LEN,
                });
            }
            let byte_len = len.checked_mul(2).ok_or(NetError::PayloadTooLarge {
                length: len,
                max: MAX_FSTRING_LEN,
            })?;
            let raw = self.read_bytes(byte_len)?;
            let mut units = Vec::with_capacity(len);
            let (chunks, _) = raw.as_chunks::<2>();
            for &[lo, hi] in chunks {
                units.push(u16::from_le_bytes([lo, hi]));
            }
            if units.last() == Some(&0) {
                units.pop();
            }
            String::from_utf16(&units).map_err(NetError::Utf16)
        }
    }
}
