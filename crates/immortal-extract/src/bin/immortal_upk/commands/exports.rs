// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! `exports` subcommand implementation for `immortal-upk`.

use std::io::Write;
use std::path::Path;

use immortal_extract::{PackageIndex, UpkPackage};

use crate::reports::{ExportRow, ExportsReport};

pub fn run_exports(
    path: &Path,
    filter: Option<&str>,
    class_filter: Option<&str>,
    limit: usize,
    json: bool,
    out: &mut dyn Write,
) -> Result<(), String> {
    let mut pkg = UpkPackage::open_file(path)
        .map_err(|e| format!("Failed to open UPK '{}': {e}", path.display()))?;
    let (name_table, import_table, export_table) = pkg
        .read_tables()
        .map_err(|e| format!("Failed to read UPK tables '{}': {e}", path.display()))?;

    let filter_lower = filter.map(str::to_ascii_lowercase);
    let class_lower = class_filter.map(str::to_ascii_lowercase);

    let total_exports = export_table.len();
    let mut matched_count = 0usize;
    let mut rows = Vec::new();

    for (idx, exp) in export_table.entries().iter().enumerate() {
        let class_name = exp
            .resolve_class_name(&name_table, &import_table, &export_table)
            .unwrap_or_else(|| "Unknown".to_string());
        if let Some(ref cls_needle) = class_lower {
            if !class_name.to_ascii_lowercase().contains(cls_needle) {
                continue;
            }
        }

        let object_name = exp
            .resolve_object_name(&name_table)
            .unwrap_or_else(|| format!("Export_{}", idx + 1));
        let full_path = pkg.resolve_full_path(
            &name_table,
            &import_table,
            &export_table,
            PackageIndex::from_export_index(idx),
        );

        if let Some(ref name_needle) = filter_lower {
            let matches_path = full_path.to_ascii_lowercase().contains(name_needle);
            let matches_name = object_name.to_ascii_lowercase().contains(name_needle);
            if !matches_path && !matches_name {
                continue;
            }
        }

        matched_count += 1;
        if rows.len() < limit {
            rows.push(ExportRow {
                index: idx + 1,
                class_name,
                object_name,
                full_path,
                serial_offset: exp.serial_offset,
                serial_size: exp.serial_size,
                object_flags: exp.object_flags,
                object_flags_hex: format!("0x{:016X}", exp.object_flags),
            });
        }
    }

    let report = ExportsReport {
        path: path.display().to_string(),
        total_exports,
        matched_count,
        returned_count: rows.len(),
        limit,
        truncated: matched_count > rows.len(),
        exports: rows,
    };

    if json {
        let serialized = serde_json::to_string_pretty(&report)
            .map_err(|e| format!("JSON serialization error: {e}"))?;
        writeln!(out, "{serialized}").map_err(|e| e.to_string())?;
        return Ok(());
    }

    writeln!(
        out,
        "Exports in {} (total={}, matched={}, showing={}{})",
        report.path,
        report.total_exports,
        report.matched_count,
        report.returned_count,
        if report.truncated { ", truncated" } else { "" }
    )
    .map_err(|e| e.to_string())?;

    if report.exports.is_empty() {
        writeln!(out, "  (no matching exports)").map_err(|e| e.to_string())?;
        return Ok(());
    }

    writeln!(
        out,
        "{:>7}  {:<28}  {:>10}  {:>9}  {:<18}  Path",
        "Index", "Class", "Offset", "Size", "ObjectFlags"
    )
    .map_err(|e| e.to_string())?;
    for row in &report.exports {
        writeln!(
            out,
            "{:>7}  {:<28}  0x{:08X}  {:>9}  {:<18}  {}",
            row.index,
            row.class_name,
            row.serial_offset.max(0) as u32,
            row.serial_size,
            row.object_flags_hex,
            row.full_path
        )
        .map_err(|e| e.to_string())?;
    }
    Ok(())
}
