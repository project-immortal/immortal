// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! `summary` subcommand implementation for `immortal-upk`.

use std::io::Write;
use std::path::Path;

use immortal_extract::UpkPackage;

use crate::reports::build_summary_report;

pub fn run_summary(path: &Path, json: bool, out: &mut dyn Write) -> Result<(), String> {
    let pkg = UpkPackage::open_file(path)
        .map_err(|e| format!("Failed to open UPK '{}': {e}", path.display()))?;
    let report = build_summary_report(path, pkg.summary(), pkg.is_xor_compressed());

    if json {
        let serialized = serde_json::to_string_pretty(&report)
            .map_err(|e| format!("JSON serialization error: {e}"))?;
        writeln!(out, "{serialized}").map_err(|e| e.to_string())?;
        return Ok(());
    }

    writeln!(out, "=== UPK Package Summary ===").map_err(|e| e.to_string())?;
    writeln!(out, "Path:         {}", report.path).map_err(|e| e.to_string())?;
    writeln!(
        out,
        "Magic:        {} (valid={})",
        report.tag, report.valid_magic
    )
    .map_err(|e| e.to_string())?;
    writeln!(
        out,
        "Versions:     file={}, licensee={}, engine={}, cooker={}",
        report.file_version, report.licensee_version, report.engine_version, report.cooker_version
    )
    .map_err(|e| e.to_string())?;
    writeln!(
        out,
        "Flags:        {} (cooked={}, compressed={})",
        report.package_flags_hex, report.is_cooked, report.is_compressed
    )
    .map_err(|e| e.to_string())?;
    writeln!(
        out,
        "Header Size:  {} bytes (folder='{}')",
        report.total_header_size, report.folder_name
    )
    .map_err(|e| e.to_string())?;
    writeln!(out, "GUID:         {}", report.guid).map_err(|e| e.to_string())?;
    writeln!(
        out,
        "Tables:       names={} (@0x{:X}), imports={} (@0x{:X}), exports={} (@0x{:X})",
        report.name_count,
        report.name_offset,
        report.import_count,
        report.import_offset,
        report.export_count,
        report.export_offset
    )
    .map_err(|e| e.to_string())?;
    if let Some(gen0) = report.generations.first() {
        writeln!(
            out,
            "Generations:  {} (gen[0]: exports={}, names={}, net_objects={})",
            report.generations.len(),
            gen0.export_count,
            gen0.name_count,
            gen0.net_object_count
        )
        .map_err(|e| e.to_string())?;
    } else {
        writeln!(out, "Generations:  0").map_err(|e| e.to_string())?;
    }
    writeln!(
        out,
        "Compression:  {} ({}) | chunks={} | compressed={} B -> uncompressed={} B",
        report.compression_codec,
        report.compression_flags_hex,
        report.compressed_chunk_count,
        report.total_compressed_bytes,
        report.total_uncompressed_bytes
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}
