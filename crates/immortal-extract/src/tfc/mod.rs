// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Texture File Cache (`.tfc`) reader, UE3 `FTexture2DMipMap` bulk data parser,
//! and DirectDraw Surface (`.dds`) exporter.

pub mod bulk_data;
pub mod dds;

pub use bulk_data::{
    decompress_bulk_payload, write_tfc_chunk, FByteBulkData, FTexture2DMipMap, TfcResolver,
    BULKDATA_COMPRESSED_LZMA, BULKDATA_COMPRESSED_LZO, BULKDATA_COMPRESSED_ZLIB,
    BULKDATA_STORE_IN_SEPARATE_FILE, BULKDATA_UNUSED,
};
pub use dds::{
    build_dds_header, export_dds, export_dds_with_mips, TextureFormat,
    D3D10_RESOURCE_DIMENSION_TEXTURE2D, DDPF_ALPHAPIXELS, DDPF_FOURCC, DDPF_LUMINANCE, DDPF_RGB,
    DDSCAPS_COMPLEX, DDSCAPS_MIPMAP, DDSCAPS_TEXTURE, DDSD_CAPS, DDSD_HEIGHT, DDSD_LINEARSIZE,
    DDSD_MIPMAPCOUNT, DDSD_PITCH, DDSD_PIXELFORMAT, DDSD_WIDTH, DDS_HEADER_SIZE, DDS_MAGIC,
    DDS_PIXELFORMAT_SIZE, DXGI_FORMAT_BC7_UNORM, FOURCC_DX10, FOURCC_DXT1, FOURCC_DXT3,
    FOURCC_DXT5,
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::ExtractError;
    use crate::{COMPRESS_LZO, COMPRESS_ZLIB, UPK_MAGIC};
    use std::io::{Cursor, Seek, SeekFrom};

    #[test]
    fn test_bulk_data_flags() {
        let bulk = FByteBulkData {
            bulk_data_flags: BULKDATA_STORE_IN_SEPARATE_FILE | BULKDATA_COMPRESSED_LZO,
            element_count: 1024,
            size_on_disk: 512,
            offset_in_file: 2048,
        };
        assert!(bulk.is_separate_file());
        assert!(bulk.is_compressed());

        let mut buf = Vec::new();
        bulk.write(&mut buf).unwrap();
        assert_eq!(buf.len(), 20);

        let mut cursor = Cursor::new(buf);
        let decoded = FByteBulkData::read(&mut cursor).unwrap();
        assert_eq!(decoded, bulk);
    }

    #[test]
    fn test_dds_header_dxt1() {
        let header = build_dds_header(256, 128, TextureFormat::Dxt1, 1);
        assert_eq!(header.len(), 128);
        assert_eq!(&header[0..4], b"DDS ");
        let four_cc = u32::from_le_bytes([header[84], header[85], header[86], header[87]]);
        assert_eq!(four_cc, FOURCC_DXT1);

        let width = u32::from_le_bytes([header[16], header[17], header[18], header[19]]);
        let height = u32::from_le_bytes([header[12], header[13], header[14], header[15]]);
        assert_eq!(width, 256);
        assert_eq!(height, 128);
    }

    #[test]
    fn test_dds_header_dxt5_dxt3_and_bc7() {
        let dxt3_hdr = build_dds_header(256, 256, TextureFormat::Dxt3, 1);
        assert_eq!(dxt3_hdr.len(), 128);
        let four_cc_dxt3 =
            u32::from_le_bytes([dxt3_hdr[84], dxt3_hdr[85], dxt3_hdr[86], dxt3_hdr[87]]);
        assert_eq!(four_cc_dxt3, FOURCC_DXT3);

        let dxt5_hdr = build_dds_header(512, 512, TextureFormat::Dxt5, 1);
        assert_eq!(dxt5_hdr.len(), 128);
        let four_cc_dxt5 =
            u32::from_le_bytes([dxt5_hdr[84], dxt5_hdr[85], dxt5_hdr[86], dxt5_hdr[87]]);
        assert_eq!(four_cc_dxt5, FOURCC_DXT5);

        let bc7_hdr = build_dds_header(1024, 1024, TextureFormat::Bc7, 1);
        assert_eq!(bc7_hdr.len(), 148);
        let four_cc_dx10 = u32::from_le_bytes([bc7_hdr[84], bc7_hdr[85], bc7_hdr[86], bc7_hdr[87]]);
        assert_eq!(four_cc_dx10, FOURCC_DX10);
        let dxgi_format =
            u32::from_le_bytes([bc7_hdr[128], bc7_hdr[129], bc7_hdr[130], bc7_hdr[131]]);
        assert_eq!(dxgi_format, DXGI_FORMAT_BC7_UNORM);
        let res_dim = u32::from_le_bytes([bc7_hdr[132], bc7_hdr[133], bc7_hdr[134], bc7_hdr[135]]);
        assert_eq!(res_dim, D3D10_RESOURCE_DIMENSION_TEXTURE2D);
        let array_size =
            u32::from_le_bytes([bc7_hdr[140], bc7_hdr[141], bc7_hdr[142], bc7_hdr[143]]);
        assert_eq!(array_size, 1);
    }

    #[test]
    fn test_dds_export_g8() {
        let raw_pixels = vec![0x80u8; 32 * 32];
        let dds = export_dds(32, 32, TextureFormat::G8, &raw_pixels);
        assert_eq!(dds.len(), 128 + raw_pixels.len());
        assert_eq!(&dds[0..4], b"DDS ");
        let pf_flags = u32::from_le_bytes([dds[80], dds[81], dds[82], dds[83]]);
        assert_eq!(pf_flags, DDPF_LUMINANCE);
        let bpp = u32::from_le_bytes([dds[88], dds[89], dds[90], dds[91]]);
        assert_eq!(bpp, 8);
    }

    #[test]
    fn test_dds_export_rgba8() {
        let raw_pixels = vec![255u8; 64 * 64 * 4];
        let dds = export_dds(64, 64, TextureFormat::Rgba8, &raw_pixels);
        assert_eq!(dds.len(), 128 + raw_pixels.len());
        assert_eq!(&dds[0..4], b"DDS ");
    }

    #[test]
    fn test_tfc_chunk_roundtrip_uncompressed() {
        let original_data = vec![0x42u8; 4096];
        let mut tfc_stream = Cursor::new(Vec::new());
        let (offset, size_on_disk) =
            write_tfc_chunk(&mut tfc_stream, &original_data, None).unwrap();
        assert_eq!(offset, 0);
        assert_eq!(size_on_disk, 4096);

        let mip = FTexture2DMipMap {
            bulk_data: FByteBulkData {
                bulk_data_flags: BULKDATA_STORE_IN_SEPARATE_FILE,
                element_count: 4096,
                size_on_disk,
                offset_in_file: offset as i64,
            },
            size_x: 64,
            size_y: 64,
            inline_data: None,
        };

        let resolver = TfcResolver::new(".");
        let extracted = resolver
            .extract_mip_from_reader(&mut tfc_stream, &mip)
            .unwrap();
        assert_eq!(extracted, original_data);
    }

    #[test]
    fn test_tfc_chunk_roundtrip_lzo_compressed() {
        let original_data = vec![0xABu8; 65536];
        let mut tfc_stream = Cursor::new(Vec::new());
        let (offset, size_on_disk) =
            write_tfc_chunk(&mut tfc_stream, &original_data, Some(COMPRESS_LZO)).unwrap();

        let mip = FTexture2DMipMap {
            bulk_data: FByteBulkData {
                bulk_data_flags: BULKDATA_STORE_IN_SEPARATE_FILE | BULKDATA_COMPRESSED_LZO,
                element_count: 65536,
                size_on_disk,
                offset_in_file: offset as i64,
            },
            size_x: 256,
            size_y: 256,
            inline_data: None,
        };

        let resolver = TfcResolver::new(".");
        let extracted = resolver
            .extract_mip_from_reader(&mut tfc_stream, &mip)
            .unwrap();
        assert_eq!(extracted, original_data);
    }

    #[test]
    fn test_tfc_chunk_roundtrip_zlib_compressed() {
        let original_data =
            b"Cleanroom Paladins Texture Cache test with ZLIB compression".repeat(100);
        let mut tfc_stream = Cursor::new(Vec::new());
        let (offset, size_on_disk) =
            write_tfc_chunk(&mut tfc_stream, &original_data, Some(COMPRESS_ZLIB)).unwrap();

        let mip = FTexture2DMipMap {
            bulk_data: FByteBulkData {
                bulk_data_flags: BULKDATA_STORE_IN_SEPARATE_FILE | BULKDATA_COMPRESSED_ZLIB,
                element_count: original_data.len() as u32,
                size_on_disk,
                offset_in_file: offset as i64,
            },
            size_x: 128,
            size_y: 128,
            inline_data: None,
        };

        let resolver = TfcResolver::new(".");
        let extracted = resolver
            .extract_mip_from_reader(&mut tfc_stream, &mip)
            .unwrap();
        assert_eq!(extracted, original_data);
    }

    #[test]
    fn test_internal_bulk_data_roundtrip() {
        let payload = vec![0x77u8; 256];
        let mip = FTexture2DMipMap {
            bulk_data: FByteBulkData {
                bulk_data_flags: 0,
                element_count: 256,
                size_on_disk: 256,
                offset_in_file: 0,
            },
            size_x: 16,
            size_y: 16,
            inline_data: Some(payload.clone()),
        };

        let mut stream = Cursor::new(Vec::new());
        mip.write(&mut stream).unwrap();

        stream.seek(SeekFrom::Start(0)).unwrap();
        let read_mip = FTexture2DMipMap::read(&mut stream, true).unwrap();
        assert_eq!(read_mip.size_x, 16);
        assert_eq!(read_mip.size_y, 16);
        assert_eq!(read_mip.inline_data, Some(payload));
    }

    #[test]
    fn test_negative_bulk_data_offset() {
        let mip = FTexture2DMipMap {
            bulk_data: FByteBulkData {
                bulk_data_flags: BULKDATA_STORE_IN_SEPARATE_FILE,
                element_count: 100,
                size_on_disk: 100,
                offset_in_file: -1,
            },
            size_x: 10,
            size_y: 10,
            inline_data: None,
        };

        let resolver = TfcResolver::new(".");
        let mut stream = Cursor::new(vec![0u8; 100]);
        let err = resolver
            .extract_mip_from_reader(&mut stream, &mip)
            .unwrap_err();
        match err {
            ExtractError::InvalidBulkData { reason } => {
                assert!(reason.contains("Negative bulk data offset"));
            }
            other => panic!("Expected InvalidBulkData, got: {other:?}"),
        }
    }

    #[test]
    fn test_truncated_compressed_bulk_payload() {
        let mut payload = Vec::new();
        payload.extend_from_slice(&UPK_MAGIC.to_le_bytes());
        payload.extend_from_slice(&131072u32.to_le_bytes());
        payload.extend_from_slice(&500u32.to_le_bytes());
        payload.extend_from_slice(&1000u32.to_le_bytes());
        payload.extend_from_slice(&500u32.to_le_bytes());
        payload.extend_from_slice(&1000u32.to_le_bytes());
        payload.extend_from_slice(&[0u8; 10]);

        let err = decompress_bulk_payload(&payload, 1000, 0).unwrap_err();
        match err {
            ExtractError::CorruptChunk { reason } => {
                assert!(reason.contains("truncated"));
            }
            other => panic!("Expected CorruptChunk, got: {other:?}"),
        }
    }
}
