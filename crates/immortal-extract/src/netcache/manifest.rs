// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! `UPackageMapLevel` cumulative object-index manifest and package parse telemetry.

use std::collections::{HashMap, HashSet};
use std::io::Cursor;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::ExtractError;
use crate::export::{ExportTable, ObjectExport};
use crate::import::ImportTable;
use crate::index::PackageIndex;
use crate::name::NameTable;
use crate::package::UpkPackage;
use crate::summary::PackageSummary;

use super::flags::{MAX_FIELD_CHAIN_DEPTH, MAX_PACKAGE_MANIFEST_ENTRIES};
use super::reflection::UPropertyExport;

/// Entry in an ordered `UPackageMapLevel` manifest (`FPackageInfo`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackageMapEntry {
    pub package_name: String,
    pub guid: [u8; 16],
    pub object_base: u32,
    pub object_count: u32,
    pub local_generation: u32,
    pub remote_generation: u32,
    pub package_flags: u32,
}

/// Cumulative `UPackageMapLevel` manifest computing `ObjectBase + ObjectCount` across ordered `.upk` packages.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct PackageMapManifest {
    pub entries: Vec<PackageMapEntry>,
    pub total_objects: u32,
}

impl PackageMapManifest {
    /// Builds a `PackageMapManifest` from ordered `(package_name, &PackageSummary)` pairs
    /// using `Generations[0].net_object_count` as each package's `ObjectCount`.
    pub fn from_summaries<'a, I>(summaries: I) -> Result<Self, ExtractError>
    where
        I: IntoIterator<Item = (&'a str, &'a PackageSummary)>,
    {
        let mut entries = Vec::new();
        let mut running_base: u32 = 0;

        for (package_name, summary) in summaries {
            if entries.len() >= MAX_PACKAGE_MANIFEST_ENTRIES {
                return Err(ExtractError::CorruptChunk {
                    reason: format!(
                        "PackageMapManifest exceeded maximum {MAX_PACKAGE_MANIFEST_ENTRIES} entries"
                    ),
                });
            }

            let raw_net_count = summary
                .generations
                .first()
                .map(|g| g.net_object_count)
                .unwrap_or(0);
            if raw_net_count < 0 {
                return Err(ExtractError::CorruptChunk {
                    reason: format!(
                        "Package '{package_name}' has negative Generations[0].net_object_count: {raw_net_count}"
                    ),
                });
            }

            let object_count = raw_net_count as u32;
            let object_base = running_base;
            running_base = running_base.checked_add(object_count).ok_or_else(|| {
                ExtractError::CorruptChunk {
                    reason: format!(
                        "PackageMapManifest ObjectBase overflow at package '{package_name}'"
                    ),
                }
            })?;

            entries.push(PackageMapEntry {
                package_name: package_name.to_string(),
                guid: summary.guid,
                object_base,
                object_count,
                local_generation: 1,
                remote_generation: 1,
                package_flags: summary.package_flags,
            });
        }

        Ok(Self {
            entries,
            total_objects: running_base,
        })
    }

    /// Builds a `PackageMapManifest` by reading headers from an ordered list of `.upk` paths.
    pub fn from_package_paths<P: AsRef<Path>>(paths: &[P]) -> Result<Self, ExtractError> {
        let mut parsed = Vec::with_capacity(paths.len().min(MAX_PACKAGE_MANIFEST_ENTRIES));
        for path in paths {
            let p = path.as_ref();
            let stem = p
                .file_stem()
                .and_then(|s| s.to_str())
                .ok_or_else(|| ExtractError::InvalidString {
                    reason: format!("Invalid package filename: {}", p.display()),
                })?
                .to_string();
            let pkg = UpkPackage::open_file(p)?;
            parsed.push((stem, pkg.summary().clone()));
        }

        Self::from_summaries(
            parsed
                .iter()
                .map(|(name, summary)| (name.as_str(), summary)),
        )
    }

    /// Looks up a package entry by package stem name.
    pub fn get(&self, package_name: &str) -> Option<&PackageMapEntry> {
        self.entries
            .iter()
            .find(|e| e.package_name.eq_ignore_ascii_case(package_name))
    }

    /// Computes `ObjectBase + NetIndex` for a `UObject` in the named package.
    pub fn resolve_global_index(&self, package_name: &str, net_index: i32) -> Option<u32> {
        if net_index < 0 {
            return None;
        }
        let entry = self.get(package_name)?;
        let ni = net_index as u32;
        if ni >= entry.object_count {
            return None;
        }
        Some(entry.object_base + ni)
    }

    /// Resolves a global `UPackageMapLevel` object index back to `(PackageMapEntry, local_net_index)`.
    pub fn resolve_net_index(&self, global_index: u32) -> Option<(&PackageMapEntry, u32)> {
        for entry in &self.entries {
            let end = entry.object_base.saturating_add(entry.object_count);
            if global_index >= entry.object_base && global_index < end {
                return Some((entry, global_index - entry.object_base));
            }
        }
        None
    }
}

/// Summary statistics for a single parsed `.upk` package.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackageParseStats {
    pub package_name: String,
    pub file_version: u16,
    pub licensee_version: u16,
    pub compression_flags: u32,
    pub net_object_count: i32,
    pub properties_parsed: usize,
    pub properties_failed: usize,
    pub net_properties: usize,
    pub functions_parsed: usize,
    pub functions_failed: usize,
    pub net_functions: usize,
    pub enums_parsed: usize,
    pub structs_parsed: usize,
    pub classes_parsed: usize,
}

pub(super) fn slice_export_bytes<'a>(
    virtual_stream: &'a [u8],
    export: &ObjectExport,
) -> Result<&'a [u8], ExtractError> {
    if export.serial_size <= 0 {
        return Ok(&[]);
    }
    if export.serial_offset < 0 {
        return Err(ExtractError::BufferOverflow {
            required: export.serial_size as usize,
            available: 0,
        });
    }
    let start = export.serial_offset as usize;
    let end = start.saturating_add(export.serial_size as usize);
    virtual_stream
        .get(start..end)
        .ok_or(ExtractError::BufferOverflow {
            required: end,
            available: virtual_stream.len(),
        })
}

pub(super) fn resolve_package_index_name(
    index: PackageIndex,
    name_table: &NameTable,
    import_table: &ImportTable,
    export_table: &ExportTable,
) -> Option<String> {
    if index.is_null() {
        return None;
    }
    if let Some(exp_idx) = index.to_export_index() {
        return export_table
            .get(exp_idx)
            .and_then(|e| e.object_name.resolve(name_table));
    }
    if let Some(imp_idx) = index.to_import_index() {
        return import_table
            .get(imp_idx)
            .and_then(|i| i.object_name.resolve(name_table));
    }
    None
}

pub(super) fn collect_children_properties(
    first_child: PackageIndex,
    parsed_props: &HashMap<i32, UPropertyExport>,
    virtual_stream: &[u8],
    export_table: &ExportTable,
    rpc_params_only: bool,
) -> Result<Vec<UPropertyExport>, ExtractError> {
    let mut out = Vec::new();
    let mut current = first_child;
    let mut visited = HashSet::new();

    while let Some(exp_idx) = current.to_export_index() {
        if visited.len() >= MAX_FIELD_CHAIN_DEPTH || !visited.insert(current.as_i32()) {
            break;
        }

        if let Some(prop) = parsed_props.get(&current.as_i32()) {
            if !rpc_params_only || prop.is_rpc_param() {
                out.push(prop.clone());
            }
            current = prop.next;
            continue;
        }

        let Some(export) = export_table.get(exp_idx) else {
            break;
        };
        let bytes = slice_export_bytes(virtual_stream, export)?;
        if bytes.len() < 16 {
            break;
        }
        let mut cursor = Cursor::new(&bytes[12..16]);
        current = PackageIndex::read(&mut cursor)?;
    }

    Ok(out)
}
