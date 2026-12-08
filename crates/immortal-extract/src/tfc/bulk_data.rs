// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! UE3 `FByteBulkData` / `FTexture2DMipMap` bulk data reader/writer and `.tfc` resolver.

use byteorder::{LittleEndian, ReadBytesExt, WriteBytesExt};
use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom, Write};
use std::path::PathBuf;

use crate::chunk::{
    compress_lzo, compress_zlib, decompress_lzo, decompress_zlib, FCompressedChunkBlock,
    FCompressedChunkHeader, COMPRESS_ZLIB,
};
use crate::error::ExtractError;
use crate::UPK_MAGIC;

/// Bulk data flags in Unreal Engine 3.
pub const BULKDATA_STORE_IN_SEPARATE_FILE: u32 = 0x0040;
pub const BULKDATA_COMPRESSED_ZLIB: u32 = 0x0002;
pub const BULKDATA_COMPRESSED_LZO: u32 = 0x0010;
pub const BULKDATA_COMPRESSED_LZMA: u32 = 0x0008;
pub const BULKDATA_UNUSED: u32 = 0x0020;

/// UE3 `FByteBulkData` header describing payload storage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FByteBulkData {
    pub bulk_data_flags: u32,
    pub element_count: u32,
    pub size_on_disk: u32,
    pub offset_in_file: i64,
}

impl FByteBulkData {
    /// Reads `FByteBulkData` descriptor from a binary stream.
    pub fn read<R: Read>(reader: &mut R) -> Result<Self, ExtractError> {
        let bulk_data_flags = reader.read_u32::<LittleEndian>()?;
        let element_count = reader.read_u32::<LittleEndian>()?;
        let size_on_disk = reader.read_u32::<LittleEndian>()?;
        let offset_in_file = reader.read_i64::<LittleEndian>()?;

        Ok(Self {
            bulk_data_flags,
            element_count,
            size_on_disk,
            offset_in_file,
        })
    }

    /// Writes `FByteBulkData` descriptor to a binary stream.
    pub fn write<W: Write>(&self, writer: &mut W) -> Result<(), ExtractError> {
        writer.write_u32::<LittleEndian>(self.bulk_data_flags)?;
        writer.write_u32::<LittleEndian>(self.element_count)?;
        writer.write_u32::<LittleEndian>(self.size_on_disk)?;
        writer.write_i64::<LittleEndian>(self.offset_in_file)?;
        Ok(())
    }

    /// Returns true if bulk data is stored in an external `.tfc` file.
    pub fn is_separate_file(&self) -> bool {
        (self.bulk_data_flags & BULKDATA_STORE_IN_SEPARATE_FILE) != 0
    }

    /// Returns true if bulk data is compressed with LZO or ZLIB.
    pub fn is_compressed(&self) -> bool {
        (self.bulk_data_flags
            & (BULKDATA_COMPRESSED_LZO | BULKDATA_COMPRESSED_ZLIB | BULKDATA_COMPRESSED_LZMA))
            != 0
    }
}

/// UE3 `FTexture2DMipMap` containing bulk data descriptor and dimensions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FTexture2DMipMap {
    pub bulk_data: FByteBulkData,
    pub size_x: u32,
    pub size_y: u32,
    pub inline_data: Option<Vec<u8>>,
}

impl FTexture2DMipMap {
    /// Reads an `FTexture2DMipMap` from a stream.
    /// If bulk data is internal (not stored in separate file) and size > 0,
    /// and `read_inline` is true, attempts to read the inline bulk payload.
    pub fn read<R: Read + Seek>(reader: &mut R, read_inline: bool) -> Result<Self, ExtractError> {
        let bulk_data = FByteBulkData::read(reader)?;
        let size_x = reader.read_u32::<LittleEndian>()?;
        let size_y = reader.read_u32::<LittleEndian>()?;

        let mut inline_data = None;
        if read_inline && !bulk_data.is_separate_file() && bulk_data.size_on_disk > 0 {
            let start_pos = reader.stream_position()?;
            if bulk_data.offset_in_file > 0 && bulk_data.offset_in_file as u64 != start_pos {
                reader.seek(SeekFrom::Start(bulk_data.offset_in_file as u64))?;
            }
            let mut buf = vec![0u8; bulk_data.size_on_disk as usize];
            reader.read_exact(&mut buf)?;

            let decompressed =
                decompress_bulk_payload(&buf, bulk_data.element_count, bulk_data.bulk_data_flags)?;
            inline_data = Some(decompressed);

            if bulk_data.offset_in_file > 0 && bulk_data.offset_in_file as u64 != start_pos {
                reader.seek(SeekFrom::Start(start_pos))?;
            }
        }

        Ok(Self {
            bulk_data,
            size_x,
            size_y,
            inline_data,
        })
    }

    /// Writes an `FTexture2DMipMap` descriptor and optional inline data.
    pub fn write<W: Write + Seek>(&self, writer: &mut W) -> Result<(), ExtractError> {
        let mut bulk = self.bulk_data.clone();
        if let Some(ref data) = self.inline_data {
            if !bulk.is_separate_file() {
                bulk.size_on_disk = data.len() as u32;
                bulk.element_count = data.len() as u32;
                let current_pos = writer.stream_position()?;
                bulk.offset_in_file = (current_pos + 20 + 8) as i64;
            }
        }

        bulk.write(writer)?;
        writer.write_u32::<LittleEndian>(self.size_x)?;
        writer.write_u32::<LittleEndian>(self.size_y)?;

        if let Some(ref data) = self.inline_data {
            if !self.bulk_data.is_separate_file() {
                writer.write_all(data)?;
            }
        }

        Ok(())
    }
}

/// Decompresses raw bulk data payload buffer if compressed, or returns payload as is.
pub fn decompress_bulk_payload(
    payload: &[u8],
    expected_uncompressed_size: u32,
    flags: u32,
) -> Result<Vec<u8>, ExtractError> {
    if payload.len() < 16 {
        return Ok(payload.to_vec());
    }

    let magic = u32::from_le_bytes([payload[0], payload[1], payload[2], payload[3]]);
    if magic == UPK_MAGIC {
        let block_size = u32::from_le_bytes([payload[4], payload[5], payload[6], payload[7]]);
        let _comp_size = u32::from_le_bytes([payload[8], payload[9], payload[10], payload[11]]);
        let uncomp_size = u32::from_le_bytes([payload[12], payload[13], payload[14], payload[15]]);

        if block_size == 0 {
            return Err(ExtractError::CorruptChunk {
                reason: "Block size is 0 in chunk header".to_string(),
            });
        }

        let num_blocks = uncomp_size.div_ceil(block_size);
        let block_table_size = (num_blocks as usize) * 8;
        if payload.len() < 16 + block_table_size {
            return Err(ExtractError::CorruptChunk {
                reason: format!(
                    "Payload truncated before block table (need {}, got {})",
                    16 + block_table_size,
                    payload.len()
                ),
            });
        }

        let mut blocks = Vec::with_capacity(num_blocks as usize);
        let mut cursor = 16;
        for _ in 0..num_blocks {
            let b_comp = u32::from_le_bytes([
                payload[cursor],
                payload[cursor + 1],
                payload[cursor + 2],
                payload[cursor + 3],
            ]);
            let b_uncomp = u32::from_le_bytes([
                payload[cursor + 4],
                payload[cursor + 5],
                payload[cursor + 6],
                payload[cursor + 7],
            ]);
            blocks.push(FCompressedChunkBlock {
                compressed_size: b_comp,
                uncompressed_size: b_uncomp,
            });
            cursor += 8;
        }

        let mut out = Vec::with_capacity(uncomp_size as usize);
        let use_zlib = (flags & BULKDATA_COMPRESSED_ZLIB) != 0;

        for block in blocks {
            let block_end = cursor + block.compressed_size as usize;
            if block_end > payload.len() {
                return Err(ExtractError::CorruptChunk {
                    reason: format!(
                        "Compressed block payload truncated (need {block_end} bytes, available {})",
                        payload.len()
                    ),
                });
            }
            let block_bytes = &payload[cursor..block_end];
            cursor = block_end;

            let decompressed_block = if block.compressed_size >= block.uncompressed_size {
                block_bytes.to_vec()
            } else if use_zlib {
                decompress_zlib(block_bytes, block.uncompressed_size as usize)?
            } else {
                match decompress_lzo(block_bytes, block.uncompressed_size as usize) {
                    Ok(b) => b,
                    Err(_) => decompress_zlib(block_bytes, block.uncompressed_size as usize)?,
                }
            };
            out.extend_from_slice(&decompressed_block);
        }

        return Ok(out);
    }

    if (flags & BULKDATA_COMPRESSED_ZLIB) != 0 {
        return decompress_zlib(payload, expected_uncompressed_size as usize);
    }
    if (flags & BULKDATA_COMPRESSED_LZO) != 0 {
        return decompress_lzo(payload, expected_uncompressed_size as usize);
    }

    Ok(payload.to_vec())
}

/// Resolves external Texture File Cache (`.tfc`) paths and reads texture mips.
#[derive(Debug, Clone)]
pub struct TfcResolver {
    pub base_path: PathBuf,
}

impl TfcResolver {
    /// Creates a resolver with the specified base game path.
    pub fn new(base_path: impl Into<PathBuf>) -> Self {
        Self {
            base_path: base_path.into(),
        }
    }

    /// Resolves external `.tfc` path from `ChaosGame/CookedPCConsole/<TFCName>.tfc`.
    pub fn resolve_tfc_path(&self, tfc_name: &str) -> PathBuf {
        let clean_name = if tfc_name.to_lowercase().ends_with(".tfc") {
            tfc_name.to_string()
        } else {
            format!("{tfc_name}.tfc")
        };

        let candidate1 = self
            .base_path
            .join("ChaosGame")
            .join("CookedPCConsole")
            .join(&clean_name);
        if candidate1.exists() {
            return candidate1;
        }

        let candidate2 = self.base_path.join("CookedPCConsole").join(&clean_name);
        if candidate2.exists() {
            return candidate2;
        }

        let candidate3 = self.base_path.join(&clean_name);
        if candidate3.exists() {
            return candidate3;
        }

        candidate1
    }

    /// Extracts mip data from an external `.tfc` container or from reader.
    pub fn extract_mip_from_reader<R: Read + Seek>(
        &self,
        reader: &mut R,
        mip: &FTexture2DMipMap,
    ) -> Result<Vec<u8>, ExtractError> {
        if let Some(ref data) = mip.inline_data {
            return Ok(data.clone());
        }

        if mip.bulk_data.size_on_disk == 0 {
            return Ok(Vec::new());
        }

        if mip.bulk_data.offset_in_file < 0 {
            return Err(ExtractError::InvalidBulkData {
                reason: format!(
                    "Negative bulk data offset in file: {}",
                    mip.bulk_data.offset_in_file
                ),
            });
        }

        reader.seek(SeekFrom::Start(mip.bulk_data.offset_in_file as u64))?;
        let mut raw = vec![0u8; mip.bulk_data.size_on_disk as usize];
        reader.read_exact(&mut raw)?;

        decompress_bulk_payload(
            &raw,
            mip.bulk_data.element_count,
            mip.bulk_data.bulk_data_flags,
        )
    }

    /// Extracts mip data from the named `.tfc` container on disk.
    pub fn extract_mip_from_tfc(
        &self,
        tfc_name: &str,
        mip: &FTexture2DMipMap,
    ) -> Result<Vec<u8>, ExtractError> {
        let path = self.resolve_tfc_path(tfc_name);
        if !path.exists() {
            return Err(ExtractError::TfcNotFound {
                tfc_name: tfc_name.to_string(),
                path: path.display().to_string(),
            });
        }

        let file = File::open(&path)?;
        let mut reader = BufReader::new(file);
        self.extract_mip_from_reader(&mut reader, mip)
    }
}

/// Helper function to write a compressed or uncompressed chunk into a TFC container stream.
/// Returns `(offset, size_on_disk)`.
pub fn write_tfc_chunk<W: Write + Seek>(
    writer: &mut W,
    data: &[u8],
    compression: Option<u32>,
) -> Result<(u64, u32), ExtractError> {
    let offset = writer.stream_position()?;

    if let Some(comp_flag) = compression {
        let block_size = 131072u32;
        let uncompressed_size = data.len() as u32;

        let num_blocks = uncompressed_size.div_ceil(block_size);
        let mut compressed_blocks = Vec::with_capacity(num_blocks as usize);
        let mut block_descriptors = Vec::with_capacity(num_blocks as usize);

        let mut offset_in_data = 0;
        for _ in 0..num_blocks {
            let block_uncomp = ((data.len() - offset_in_data) as u32).min(block_size);
            let slice = &data[offset_in_data..offset_in_data + block_uncomp as usize];
            offset_in_data += block_uncomp as usize;

            let comp = if comp_flag == COMPRESS_ZLIB {
                compress_zlib(slice)?
            } else {
                compress_lzo(slice)?
            };

            block_descriptors.push(FCompressedChunkBlock {
                compressed_size: comp.len() as u32,
                uncompressed_size: block_uncomp,
            });
            compressed_blocks.push(comp);
        }

        let total_payload_comp: u32 = compressed_blocks.iter().map(|b| b.len() as u32).sum();
        let chunk_header = FCompressedChunkHeader {
            magic: UPK_MAGIC,
            block_size,
            compressed_size: total_payload_comp,
            uncompressed_size,
        };

        chunk_header.write(writer)?;
        for desc in &block_descriptors {
            desc.write(writer)?;
        }
        for block in &compressed_blocks {
            writer.write_all(block)?;
        }

        let end_pos = writer.stream_position()?;
        let size_on_disk = (end_pos - offset) as u32;
        Ok((offset, size_on_disk))
    } else {
        writer.write_all(data)?;
        let size_on_disk = data.len() as u32;
        Ok((offset, size_on_disk))
    }
}
