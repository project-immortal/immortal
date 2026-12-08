// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Unit tests for UE3 bitstream primitives and `appStrCrc`.

use super::*;

#[test]
fn test_serialize_int_4608_boundaries() {
    let cases = [
        (0u32, 13usize),
        (40, 13),
        (511, 13),
        (512, 12),
        (1168, 12),
        (4095, 12),
        (4096, 13),
        (4607, 13),
    ];

    for (val, expected_bits) in cases {
        let mut w = BitWriter::new();
        w.write_int(val, 4608).unwrap();
        assert_eq!(
            w.num_bits(),
            expected_bits,
            "Unexpected SerializeInt(4608) width for value {}",
            val
        );
        let bytes = w.finish_with_stop_bit();
        let bit_len = strip_stop_bit(&bytes).unwrap();
        assert_eq!(bit_len, expected_bits);

        let mut r = BitReader::new(&bytes, bit_len).unwrap();
        let decoded = r.read_int(4608).unwrap();
        assert_eq!(decoded, val);
        assert!(r.at_end());
    }

    let mut w = BitWriter::new();
    assert!(w.write_int(4608, 4608).is_err());
    assert!(w.write_int(0, 0).is_err());
}

#[test]
fn test_serialize_int_power_of_two_limits() {
    let limits = [
        (0x4000u32, 14usize, 0x3FFF),
        (0x800, 11, 0x7FF),
        (0x400, 10, 0x3FF),
        (8, 3, 7),
    ];
    for (limit, expected_bits, sample_val) in limits {
        let mut w = BitWriter::new();
        w.write_int(sample_val, limit).unwrap();
        assert_eq!(w.num_bits(), expected_bits);
        let bytes = w.into_bytes();
        let mut r = BitReader::new(&bytes, expected_bits).unwrap();
        assert_eq!(r.read_int(limit).unwrap(), sample_val);
        assert!(r.at_end());
    }
}

#[test]
fn test_stop_bit_all_residues_and_zero_rejection() {
    for bit_count in 0..16 {
        let mut w = BitWriter::new();
        for i in 0..bit_count {
            w.write_bit((i & 1) == 1);
        }
        let wire = w.finish_with_stop_bit();
        let stripped = strip_stop_bit(&wire).unwrap();
        assert_eq!(stripped, bit_count);
        let mut r = BitReader::new(&wire, stripped).unwrap();
        for i in 0..bit_count {
            assert_eq!(r.read_bit().unwrap(), (i & 1) == 1);
        }
        assert!(r.at_end());
    }

    assert!(strip_stop_bit(&[]).is_err());
    assert!(strip_stop_bit(&[0x00]).is_err());
    assert!(strip_stop_bit(&[0xFF, 0x00]).is_err());
}

#[test]
fn test_fstring_empty_ascii_utf16_and_error_bounds() {
    let mut w = BitWriter::new();
    w.write_fstring("");
    assert_eq!(w.num_bits(), 32);
    let empty_bytes = w.into_bytes();
    assert_eq!(empty_bytes, vec![0, 0, 0, 0]);
    let mut r = BitReader::new(&empty_bytes, 32).unwrap();
    assert_eq!(r.read_fstring().unwrap(), "");

    let mut w = BitWriter::new();
    w.write_fstring("Shootingrange_P");
    let ascii_bits = w.num_bits();
    let ascii_bytes = w.into_bytes();
    let mut r = BitReader::new(&ascii_bytes, ascii_bits).unwrap();
    assert_eq!(r.read_fstring().unwrap(), "Shootingrange_P");

    let mut w = BitWriter::new();
    w.write_fstring("Paladins™");
    let u16_bits = w.num_bits();
    let u16_bytes = w.into_bytes();
    let mut r = BitReader::new(&u16_bytes, u16_bits).unwrap();
    assert_eq!(r.read_fstring().unwrap(), "Paladins™");

    let min_bytes = i32::MIN.to_le_bytes();
    let mut r = BitReader::new(&min_bytes, 32).unwrap();
    assert!(matches!(
        r.read_fstring(),
        Err(NetError::InvalidUdpPacket(_))
    ));

    let over_pos = ((MAX_FSTRING_LEN as i32) + 1).to_le_bytes();
    let mut r = BitReader::new(&over_pos, 32).unwrap();
    assert!(matches!(
        r.read_fstring(),
        Err(NetError::PayloadTooLarge { .. })
    ));

    let over_neg = (-((MAX_FSTRING_LEN as i32) + 1)).to_le_bytes();
    let mut r = BitReader::new(&over_neg, 32).unwrap();
    assert!(matches!(
        r.read_fstring(),
        Err(NetError::PayloadTooLarge { .. })
    ));
}

#[test]
fn test_ue3_handshake_crc_signed_i32_positive_and_negative() {
    let cases: &[(u32, &str)] = &[
        (0x1234_5678, "895fcf626f55798667e4e94cb7a636af 305419896"),
        (0xDEAD_BEEF, "895fcf626f55798667e4e94cb7a636af -559038737"),
        (0xFFFF_FFFF, "895fcf626f55798667e4e94cb7a636af -1"),
        (0x8000_0000, "895fcf626f55798667e4e94cb7a636af -2147483648"),
    ];

    for &(challenge, expected_text) in cases {
        assert_eq!(
            ue3_handshake_crc(challenge),
            ue3_str_crc(expected_text),
            "CRC mismatch for challenge 0x{:08x}",
            challenge
        );
    }

    let unsigned_deadbeef = format!("{} {}", HANDSHAKE_CRC_SALT, 0xDEAD_BEEFu32);
    assert_ne!(
        ue3_handshake_crc(0xDEAD_BEEF),
        ue3_str_crc(&unsigned_deadbeef)
    );
}

#[test]
fn test_serialize_int_20_boundaries() {
    for val in 0u32..20 {
        let expected_bits = if (val & 0xF) < 4 { 5 } else { 4 };
        let mut w = BitWriter::new();
        w.write_int(val, 20).unwrap();
        assert_eq!(
            w.num_bits(),
            expected_bits,
            "Unexpected SerializeInt(20) bit width for {}",
            val
        );
        let bytes = w.finish_with_stop_bit();
        let stripped = strip_stop_bit(&bytes).unwrap();
        assert_eq!(stripped, expected_bits);
        let mut r = BitReader::new(&bytes, stripped).unwrap();
        assert_eq!(r.read_int(20).unwrap(), val);
        assert!(r.at_end());
    }

    let mut w = BitWriter::new();
    assert!(w.write_int(20, 20).is_err());
}

#[test]
fn test_compressed_vector_roundtrip_and_oracle_vectors() {
    let cases: &[([f32; 3], usize)] = &[
        ([0.0, 0.0, 0.0], 11),
        ([-2.0, 1.0, 0.0], 11),
        ([2.0, 0.0, 0.0], 14),
        ([-224.0, 0.0, 203.0], 31),
        ([1890.0, 239.0, 259.0], 40),
        ([-1_048_576.0, 1_048_575.0, 0.0], 68),
    ];

    for &(vec, expected_bits) in cases {
        let mut w = BitWriter::new();
        w.write_compressed_vector(vec).unwrap();
        assert_eq!(
            w.num_bits(),
            expected_bits,
            "Bit width mismatch for CompressedVector {:?}",
            vec
        );
        let bits = w.num_bits();
        let bytes = w.into_bytes();
        let mut r = BitReader::new(&bytes, bits).unwrap();
        let decoded = r.read_compressed_vector().unwrap();
        assert_eq!(decoded, vec);
        assert!(r.at_end());
    }

    let mut w = BitWriter::new();
    assert!(w.write_compressed_vector([1_048_576.0, 0.0, 0.0]).is_err());
    assert!(w.write_compressed_vector([f32::NAN, 0.0, 0.0]).is_err());
}

#[test]
fn test_compressed_rotator_roundtrip() {
    let cases: &[([i32; 3], usize)] = &[
        ([0, 0, 0], 3),
        ([0, 64512, 0], 11),
        ([256, 65280, 16384], 27),
    ];

    for &(rot, expected_bits) in cases {
        let mut w = BitWriter::new();
        w.write_compressed_rotator(rot);
        assert_eq!(w.num_bits(), expected_bits);
        let bits = w.num_bits();
        let bytes = w.into_bytes();
        let mut r = BitReader::new(&bytes, bits).unwrap();
        assert_eq!(r.read_compressed_rotator().unwrap(), rot);
        assert!(r.at_end());
    }

    let mut w = BitWriter::new();
    w.write_compressed_rotator([257, 64513, 127]);
    assert_eq!(w.num_bits(), 19);
    let bytes = w.into_bytes();
    let mut r = BitReader::new(&bytes, 19).unwrap();
    assert_eq!(r.read_compressed_rotator().unwrap(), [256, 64512, 0]);
    assert!(r.at_end());
}
