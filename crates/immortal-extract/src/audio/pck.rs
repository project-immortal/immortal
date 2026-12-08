// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Wwise audio package (`.pck` / `AKPK`) and SoundBank (`BKHD`) parser and writer.

use byteorder::{LittleEndian, ReadBytesExt, WriteBytesExt};
use std::io::{Read, Seek, SeekFrom, Write};

use crate::error::ExtractError;

/// Wwise Package magic `0x41 0x4B 0x50 0x4B` (`"AKPK"`).
pub const AKPK_MAGIC: u32 = 0x4B504B41;

/// Wwise SoundBank chunk magic `0x42 0x4B 0x48 0x44` (`"BKHD"`).
pub const BKHD_MAGIC: u32 = 0x44484B42;

/// Describes an audio or soundbank file entry inside an AKPK archive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PckEntry {
    /// Numeric file ID (e.g. 12345678).
    pub id: u32,
    /// Block alignment (typically 1 or 2048).
    pub block_size: u32,
    /// Exact file payload size in bytes.
    pub file_size: u32,
    /// Absolute byte offset in the `.pck` file.
    pub file_offset: u64,
    /// Language code ID (0 = SFX / language agnostic).
    pub language_id: u32,
    /// True if entry is an embedded SoundBank (`.bnk`), false if stream (`.wem`).
    pub is_soundbank: bool,
}

/// Parsed Wwise AKPK audio package.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PckArchive {
    pub header_size: u32,
    pub version: u32,
    pub soundbanks: Vec<PckEntry>,
    pub streams: Vec<PckEntry>,
}

fn read_pck_entries<R: Read>(
    reader: &mut R,
    header_size: u32,
    is_soundbank: bool,
) -> Result<Vec<PckEntry>, ExtractError> {
    let count = reader.read_u32::<LittleEndian>()?;
    let mut entries = Vec::with_capacity(count as usize);
    for _ in 0..count {
        let id = reader.read_u32::<LittleEndian>()?;
        let block_size = reader.read_u32::<LittleEndian>()?;
        let file_size = reader.read_u32::<LittleEndian>()?;
        let file_offset_raw = reader.read_u32::<LittleEndian>()?;
        let language_id = reader.read_u32::<LittleEndian>()?;

        let file_offset = if block_size > 1
            && (file_offset_raw < (header_size / block_size.max(1))
                || ((file_offset_raw as u64) < 100_000 && header_size > 100_000))
        {
            (file_offset_raw as u64) * (block_size as u64)
        } else {
            file_offset_raw as u64
        };

        entries.push(PckEntry {
            id,
            block_size,
            file_size,
            file_offset,
            language_id,
            is_soundbank,
        });
    }
    Ok(entries)
}

fn write_pck_entry_placeholders<W: Write>(
    writer: &mut W,
    entries: &[(u32, &[u8])],
) -> Result<(), ExtractError> {
    writer.write_u32::<LittleEndian>(entries.len() as u32)?;
    for (id, data) in entries {
        writer.write_u32::<LittleEndian>(*id)?;
        writer.write_u32::<LittleEndian>(1)?; // block_size = 1
        writer.write_u32::<LittleEndian>(data.len() as u32)?;
        writer.write_u32::<LittleEndian>(0)?; // placeholder offset
        writer.write_u32::<LittleEndian>(0)?; // language_id = 0
    }
    Ok(())
}

impl PckArchive {
    /// Reads and parses an AKPK package header and file tables.
    pub fn read<R: Read + Seek>(reader: &mut R) -> Result<Self, ExtractError> {
        let magic = reader.read_u32::<LittleEndian>()?;
        if magic != AKPK_MAGIC {
            return Err(ExtractError::InvalidMagic {
                expected: AKPK_MAGIC,
                found: magic,
            });
        }

        let header_size = reader.read_u32::<LittleEndian>()?;
        let version = reader.read_u32::<LittleEndian>()?;

        // Detect if archive uses standard Wwise multi-table header (lang, bank, stream, ext sizes)
        let pos_before_tables = reader.stream_position()?;
        let first_val = reader.read_u32::<LittleEndian>()?;

        let is_wwise_multi_table = if let (Ok(bank_sz), Ok(stream_sz), Ok(ext_sz)) = (
            reader.read_u32::<LittleEndian>(),
            reader.read_u32::<LittleEndian>(),
            reader.read_u32::<LittleEndian>(),
        ) {
            let total = 28u64
                + (first_val as u64)
                + (bank_sz as u64)
                + (stream_sz as u64)
                + (ext_sz as u64);
            total == (header_size as u64 + 8)
        } else {
            false
        };

        if is_wwise_multi_table {
            if first_val > 0 {
                let mut lang_buf = vec![0u8; first_val as usize];
                reader.read_exact(&mut lang_buf)?;
            }
        } else {
            reader.seek(SeekFrom::Start(pos_before_tables))?;
            let lang_table_size = reader.read_u32::<LittleEndian>()?;
            let mut lang_bytes_read = 0;
            while lang_bytes_read < lang_table_size {
                let _offset = reader.read_u32::<LittleEndian>()?;
                let _id = reader.read_u32::<LittleEndian>()?;
                lang_bytes_read += 8;
            }
        }

        let soundbanks = read_pck_entries(reader, header_size, true)?;
        let streams = read_pck_entries(reader, header_size, false)?;

        Ok(Self {
            header_size,
            version,
            soundbanks,
            streams,
        })
    }

    /// Finds a soundbank entry by its ID.
    pub fn get_soundbank(&self, id: u32) -> Option<&PckEntry> {
        self.soundbanks.iter().find(|e| e.id == id)
    }

    /// Finds a stream entry (.wem) by its ID.
    pub fn get_stream(&self, id: u32) -> Option<&PckEntry> {
        self.streams.iter().find(|e| e.id == id)
    }

    /// Finds an entry by name or numeric string (e.g. "12345", "12345.wem", "12345.bnk").
    pub fn find_entry(&self, identifier: &str) -> Option<&PckEntry> {
        let clean = identifier
            .trim_end_matches(".wem")
            .trim_end_matches(".bnk")
            .trim_end_matches(".wav");

        if let Ok(id) = clean.parse::<u32>() {
            if let Some(entry) = self.get_stream(id) {
                return Some(entry);
            }
            if let Some(entry) = self.get_soundbank(id) {
                return Some(entry);
            }
        }
        None
    }

    /// Extracts the raw binary payload of an entry from the package reader.
    pub fn extract_entry<R: Read + Seek>(
        &self,
        reader: &mut R,
        entry: &PckEntry,
    ) -> Result<Vec<u8>, ExtractError> {
        reader.seek(SeekFrom::Start(entry.file_offset))?;
        let mut buffer = vec![0u8; entry.file_size as usize];
        reader.read_exact(&mut buffer)?;
        Ok(buffer)
    }

    /// Writes a synthetic AKPK archive to a stream for testing and fixture creation.
    pub fn write<W: Write + Seek>(
        writer: &mut W,
        version: u32,
        soundbanks: &[(u32, &[u8])],
        streams: &[(u32, &[u8])],
    ) -> Result<(), ExtractError> {
        writer.write_u32::<LittleEndian>(AKPK_MAGIC)?;

        let header_start_pos = writer.stream_position()?;
        writer.write_u32::<LittleEndian>(0)?; // placeholder header_size
        writer.write_u32::<LittleEndian>(version)?;
        writer.write_u32::<LittleEndian>(0)?; // lang_table_size = 0

        write_pck_entry_placeholders(writer, soundbanks)?;
        write_pck_entry_placeholders(writer, streams)?;

        let header_end_pos = writer.stream_position()?;
        let total_header_size = (header_end_pos - 8) as u32;

        let mut bank_offsets = Vec::with_capacity(soundbanks.len());
        for (_, data) in soundbanks {
            bank_offsets.push(writer.stream_position()? as u32);
            writer.write_all(data)?;
        }

        let mut stream_offsets = Vec::with_capacity(streams.len());
        for (_, data) in streams {
            stream_offsets.push(writer.stream_position()? as u32);
            writer.write_all(data)?;
        }

        writer.seek(SeekFrom::Start(header_start_pos))?;
        writer.write_u32::<LittleEndian>(total_header_size)?;

        writer.seek(SeekFrom::Start(header_start_pos + 16))?;
        for &offset in &bank_offsets {
            writer.seek(SeekFrom::Current(12))?;
            writer.write_u32::<LittleEndian>(offset)?;
            writer.seek(SeekFrom::Current(4))?;
        }

        writer.seek(SeekFrom::Current(4))?;
        for &offset in &stream_offsets {
            writer.seek(SeekFrom::Current(12))?;
            writer.write_u32::<LittleEndian>(offset)?;
            writer.seek(SeekFrom::Current(4))?;
        }

        writer.seek(SeekFrom::End(0))?;
        Ok(())
    }
}

/// Parsed SoundBank Header (`BKHD`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoundBankHeader {
    pub generator_version: u32,
    pub soundbank_id: u32,
}

/// Parses a Wwise SoundBank (`BKHD`) chunk header.
pub fn parse_bkhd(data: &[u8]) -> Result<SoundBankHeader, ExtractError> {
    if data.len() < 16 {
        return Err(ExtractError::InvalidAudio {
            reason: format!(
                "SoundBank data too short for BKHD header (got {} bytes)",
                data.len()
            ),
        });
    }

    let magic = u32::from_le_bytes([data[0], data[1], data[2], data[3]]);
    if magic != BKHD_MAGIC {
        return Err(ExtractError::InvalidMagic {
            expected: BKHD_MAGIC,
            found: magic,
        });
    }

    let _chunk_size = u32::from_le_bytes([data[4], data[5], data[6], data[7]]);
    let generator_version = u32::from_le_bytes([data[8], data[9], data[10], data[11]]);
    let soundbank_id = u32::from_le_bytes([data[12], data[13], data[14], data[15]]);

    Ok(SoundBankHeader {
        generator_version,
        soundbank_id,
    })
}

/// Creates a synthetic `BKHD` chunk buffer for testing.
pub fn create_bkhd(generator_version: u32, soundbank_id: u32, extra_payload: &[u8]) -> Vec<u8> {
    let chunk_size = 8 + extra_payload.len() as u32;
    let mut out = Vec::with_capacity(8 + chunk_size as usize);
    out.extend_from_slice(&BKHD_MAGIC.to_le_bytes());
    out.extend_from_slice(&chunk_size.to_le_bytes());
    out.extend_from_slice(&generator_version.to_le_bytes());
    out.extend_from_slice(&soundbank_id.to_le_bytes());
    out.extend_from_slice(extra_payload);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn test_pck_read_resolves_block_aligned_offset_when_block_size_gt_one() {
        let block_size: u32 = 2048;
        let block_index: u32 = 1;
        let header_size: u32 = 4096;
        let wem_payload = b"RIFF\x24\x00\x00\x00WAVEfmt \x10\x00\x00\x00\x01\x00\x01\x00";

        let mut raw = Vec::new();
        raw.write_u32::<LittleEndian>(AKPK_MAGIC).unwrap();
        raw.write_u32::<LittleEndian>(header_size).unwrap();
        raw.write_u32::<LittleEndian>(1).unwrap();
        raw.write_u32::<LittleEndian>(0).unwrap();
        raw.write_u32::<LittleEndian>(0).unwrap();
        raw.write_u32::<LittleEndian>(1).unwrap();
        raw.write_u32::<LittleEndian>(9001).unwrap();
        raw.write_u32::<LittleEndian>(block_size).unwrap();
        raw.write_u32::<LittleEndian>(wem_payload.len() as u32)
            .unwrap();
        raw.write_u32::<LittleEndian>(block_index).unwrap();
        raw.write_u32::<LittleEndian>(0).unwrap();

        let target_offset = (block_index as usize) * (block_size as usize);
        assert!(raw.len() < target_offset);
        raw.resize(target_offset, 0xAA);
        raw.extend_from_slice(wem_payload);

        let mut cursor = Cursor::new(raw);
        let archive = PckArchive::read(&mut cursor).unwrap();
        let entry = archive.get_stream(9001).expect("stream 9001 present");
        assert_eq!(entry.block_size, 2048);
        assert_eq!(entry.file_offset, target_offset as u64);

        let extracted = archive.extract_entry(&mut cursor, entry).unwrap();
        assert_eq!(extracted.as_slice(), wem_payload);
    }
}
