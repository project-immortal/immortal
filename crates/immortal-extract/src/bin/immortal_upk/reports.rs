// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! JSON report schemas and formatting helpers for `immortal-upk`.

use std::fmt::Write as _;
use std::path::Path;

use immortal_extract::{
    FieldNetCacheEntry, GenerationInfo, PackageParseStats, PackageSummary, COMPRESS_LZMA,
    COMPRESS_LZO, COMPRESS_XOR_MASK, COMPRESS_ZLIB,
};
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct SummaryReport {
    pub path: String,
    pub tag: String,
    pub valid_magic: bool,
    pub file_version: u16,
    pub licensee_version: u16,
    pub engine_version: u32,
    pub cooker_version: u32,
    pub total_header_size: u32,
    pub folder_name: String,
    pub package_flags: u32,
    pub package_flags_hex: String,
    pub is_cooked: bool,
    pub is_compressed: bool,
    pub name_count: u32,
    pub name_offset: u32,
    pub import_count: u32,
    pub import_offset: u32,
    pub export_count: u32,
    pub export_offset: u32,
    pub guid: String,
    pub generations: Vec<GenerationInfo>,
    pub compression_flags: u32,
    pub compression_flags_hex: String,
    pub compression_codec: String,
    pub is_xor_compressed: bool,
    pub compressed_chunk_count: usize,
    pub total_compressed_bytes: u64,
    pub total_uncompressed_bytes: u64,
}

#[derive(Debug, Serialize)]
pub struct ExportRow {
    pub index: usize,
    pub class_name: String,
    pub object_name: String,
    pub full_path: String,
    pub serial_offset: i32,
    pub serial_size: i32,
    pub object_flags: u64,
    pub object_flags_hex: String,
}

#[derive(Debug, Serialize)]
pub struct ExportsReport {
    pub path: String,
    pub total_exports: usize,
    pub matched_count: usize,
    pub returned_count: usize,
    pub limit: usize,
    pub truncated: bool,
    pub exports: Vec<ExportRow>,
}

#[derive(Debug, Serialize)]
pub struct PropertyRow {
    pub name: String,
    pub prop_type: String,
    pub size: u32,
    pub array_index: u32,
    pub value: String,
}

#[derive(Debug, Serialize)]
pub struct ExportPropsRow {
    pub index: usize,
    pub class_name: String,
    pub object_name: String,
    pub full_path: String,
    pub serial_offset: i32,
    pub serial_size: i32,
    pub object_flags_hex: String,
    pub net_index: i32,
    pub template_owner_class: Option<i32>,
    pub bytes_consumed: usize,
    pub total_properties: usize,
    pub returned_properties: usize,
    pub truncated: bool,
    pub properties: Vec<PropertyRow>,
}

#[derive(Debug, Serialize)]
pub struct PropsReport {
    pub path: String,
    pub selector: String,
    pub matched_exports: usize,
    pub returned_exports: usize,
    pub exports_truncated: bool,
    pub limit: usize,
    pub exports: Vec<ExportPropsRow>,
}

#[derive(Debug, Serialize)]
pub struct NetCacheClassRow {
    pub class_name: String,
    pub super_class: Option<String>,
    pub package_name: String,
    pub fields_base: u32,
    pub max_index: u32,
    pub total_own_fields: usize,
    pub returned_fields: usize,
    pub own_fields: Vec<FieldNetCacheEntry>,
}

#[derive(Debug, Serialize)]
pub struct NetCacheReport {
    pub path: String,
    pub stats: PackageParseStats,
    pub matched_classes: usize,
    pub total_replicated_fields: usize,
    pub returned_fields: usize,
    pub limit: usize,
    pub truncated: bool,
    pub classes: Vec<NetCacheClassRow>,
}

pub fn describe_compression(flags: u32) -> String {
    if flags == 0 {
        return "None".to_string();
    }
    let mut parts = Vec::new();
    let base = flags & !COMPRESS_XOR_MASK;
    if (base & COMPRESS_ZLIB) != 0 {
        parts.push("ZLIB");
    }
    if (base & COMPRESS_LZO) != 0 {
        parts.push("LZO");
    }
    if (base & COMPRESS_LZMA) != 0 {
        parts.push("LZMA");
    }
    let known_mask = COMPRESS_ZLIB | COMPRESS_LZO | COMPRESS_LZMA | COMPRESS_XOR_MASK;
    if (flags & COMPRESS_XOR_MASK) != 0 {
        parts.push("XOR(0x2A)");
    }
    if (flags & !known_mask) != 0 || parts.is_empty() {
        return format!("Unknown(0x{flags:X})");
    }
    parts.join("+")
}

pub fn format_guid(guid: &[u8; 16]) -> String {
    let mut out = String::with_capacity(32);
    for b in guid {
        let _ = write!(out, "{b:02X}");
    }
    out
}

pub fn format_hex_preview(bytes: &[u8], max_bytes: usize) -> String {
    let shown = bytes.len().min(max_bytes);
    let mut hex = String::with_capacity(shown * 2 + 4);
    for b in &bytes[..shown] {
        let _ = write!(hex, "{b:02x}");
    }
    if bytes.len() > max_bytes {
        hex.push_str("...");
    }
    hex
}

pub fn build_summary_report(path: &Path, summary: &PackageSummary, is_xor: bool) -> SummaryReport {
    let total_compressed_bytes: u64 = summary
        .compressed_chunks
        .iter()
        .map(|c| c.compressed_size as u64)
        .sum();
    let total_uncompressed_bytes: u64 = summary
        .compressed_chunks
        .iter()
        .map(|c| c.uncompressed_size as u64)
        .sum();

    SummaryReport {
        path: path.display().to_string(),
        tag: format!("0x{:08X}", summary.tag),
        valid_magic: summary.has_valid_magic(),
        file_version: summary.file_version,
        licensee_version: summary.licensee_version,
        engine_version: summary.engine_version,
        cooker_version: summary.cooker_version,
        total_header_size: summary.total_header_size,
        folder_name: summary.folder_name.clone(),
        package_flags: summary.package_flags,
        package_flags_hex: format!("0x{:08X}", summary.package_flags),
        is_cooked: summary.is_cooked(),
        is_compressed: summary.is_compressed(),
        name_count: summary.name_count,
        name_offset: summary.name_offset,
        import_count: summary.import_count,
        import_offset: summary.import_offset,
        export_count: summary.export_count,
        export_offset: summary.export_offset,
        guid: format_guid(&summary.guid),
        generations: summary.generations.clone(),
        compression_flags: summary.compression_flags,
        compression_flags_hex: format!("0x{:X}", summary.compression_flags),
        compression_codec: describe_compression(summary.compression_flags),
        is_xor_compressed: is_xor,
        compressed_chunk_count: summary.compressed_chunks.len(),
        total_compressed_bytes,
        total_uncompressed_bytes,
    }
}
