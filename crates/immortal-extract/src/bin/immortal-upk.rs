// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Reusable cleanroom Unreal Engine 3 `.upk` inspection CLI (`immortal-upk`).
//!
//! Built directly on `immortal_extract` (`UpkPackage`, `NetCacheRegistry`,
//! `read_object_properties`, `PackageSummary`) with zero external CLI dependencies.

use std::env;
use std::fmt::Write as _;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use immortal_extract::{
    read_object_properties, read_object_properties_with_flags, ClassNetCache, FPropertyTag,
    FieldNetCacheEntry, GenerationInfo, ImportTable, NameTable, NetCacheRegistry, NetFieldKind,
    PackageIndex, PackageParseStats, PackageSummary, PropertyValue, StructValue, UpkPackage,
    COMPRESS_LZMA, COMPRESS_LZO, COMPRESS_XOR_MASK, COMPRESS_ZLIB, CPF_REP_NOTIFY, FUNC_NET_CLIENT,
    FUNC_NET_SERVER, RF_HAS_STACK,
};
use serde::Serialize;

const DEFAULT_LIMIT: usize = 50;
const RAW_HEX_PREVIEW_BYTES: usize = 24;

#[derive(Debug, Clone, PartialEq, Eq)]
enum CliAction {
    Help,
    Run(Command),
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Command {
    Summary {
        path: PathBuf,
        json: bool,
    },
    Exports {
        path: PathBuf,
        filter: Option<String>,
        class_filter: Option<String>,
        limit: usize,
        json: bool,
    },
    Props {
        path: PathBuf,
        selector: String,
        limit: usize,
        json: bool,
    },
    NetCache {
        path: PathBuf,
        class_filter: Option<String>,
        limit: usize,
        json: bool,
    },
}

#[derive(Debug, Serialize)]
struct SummaryReport {
    path: String,
    tag: String,
    valid_magic: bool,
    file_version: u16,
    licensee_version: u16,
    engine_version: u32,
    cooker_version: u32,
    total_header_size: u32,
    folder_name: String,
    package_flags: u32,
    package_flags_hex: String,
    is_cooked: bool,
    is_compressed: bool,
    name_count: u32,
    name_offset: u32,
    import_count: u32,
    import_offset: u32,
    export_count: u32,
    export_offset: u32,
    guid: String,
    generations: Vec<GenerationInfo>,
    compression_flags: u32,
    compression_flags_hex: String,
    compression_codec: String,
    is_xor_compressed: bool,
    compressed_chunk_count: usize,
    total_compressed_bytes: u64,
    total_uncompressed_bytes: u64,
}

#[derive(Debug, Serialize)]
struct ExportRow {
    index: usize,
    class_name: String,
    object_name: String,
    full_path: String,
    serial_offset: i32,
    serial_size: i32,
    object_flags: u64,
    object_flags_hex: String,
}

#[derive(Debug, Serialize)]
struct ExportsReport {
    path: String,
    total_exports: usize,
    matched_count: usize,
    returned_count: usize,
    limit: usize,
    truncated: bool,
    exports: Vec<ExportRow>,
}

#[derive(Debug, Serialize)]
struct PropertyRow {
    name: String,
    prop_type: String,
    size: u32,
    array_index: u32,
    value: String,
}

#[derive(Debug, Serialize)]
struct ExportPropsRow {
    index: usize,
    class_name: String,
    object_name: String,
    full_path: String,
    serial_offset: i32,
    serial_size: i32,
    object_flags_hex: String,
    net_index: i32,
    template_owner_class: Option<i32>,
    bytes_consumed: usize,
    total_properties: usize,
    returned_properties: usize,
    truncated: bool,
    properties: Vec<PropertyRow>,
}

#[derive(Debug, Serialize)]
struct PropsReport {
    path: String,
    selector: String,
    matched_exports: usize,
    returned_exports: usize,
    exports_truncated: bool,
    limit: usize,
    exports: Vec<ExportPropsRow>,
}

#[derive(Debug, Serialize)]
struct NetCacheClassRow {
    class_name: String,
    super_class: Option<String>,
    package_name: String,
    fields_base: u32,
    max_index: u32,
    total_own_fields: usize,
    returned_fields: usize,
    own_fields: Vec<FieldNetCacheEntry>,
}

#[derive(Debug, Serialize)]
struct NetCacheReport {
    path: String,
    stats: PackageParseStats,
    matched_classes: usize,
    total_replicated_fields: usize,
    returned_fields: usize,
    limit: usize,
    truncated: bool,
    classes: Vec<NetCacheClassRow>,
}

fn usage() -> &'static str {
    "\
immortal-upk - Cleanroom Unreal Engine 3 (.upk) package inspector

USAGE:
  immortal-upk summary <pkg.upk> [--json]
  immortal-upk exports <pkg.upk> [--filter <substr>] [--class <substr>] [--limit N] [--json]
  immortal-upk props <pkg.upk> <export_filter_or_index> [--limit N] [--json]
  immortal-upk netcache <pkg.upk> [--class <substr>] [--limit N] [--json]

OPTIONS:
  --filter <substr>   Case-insensitive substring match on export path/name
  --class <substr>    Case-insensitive substring match on class name
  --limit <N>         Maximum items to emit (default: 50, must be >= 1)
  --json              Emit structured JSON output
  -h, --help          Show this help text"
}

fn parse_limit(val: &str) -> Result<usize, String> {
    let parsed: usize = val
        .parse()
        .map_err(|_| format!("Invalid --limit value '{val}': expected a positive integer"))?;
    if parsed == 0 {
        return Err("Invalid --limit value '0': must be >= 1".to_string());
    }
    Ok(parsed)
}

fn take_flag_value(args: &[String], idx: &mut usize, flag: &str) -> Result<String, String> {
    if let Some(rest) = args[*idx].strip_prefix(&format!("{flag}=")) {
        if rest.is_empty() {
            return Err(format!("Flag '{flag}' requires a non-empty value"));
        }
        return Ok(rest.to_string());
    }
    *idx += 1;
    if *idx >= args.len() {
        return Err(format!("Flag '{flag}' requires a value"));
    }
    Ok(args[*idx].clone())
}

fn parse_args(args: &[String]) -> Result<CliAction, String> {
    if args.is_empty() {
        return Err("Missing subcommand. Run with --help for usage.".to_string());
    }

    let sub = args[0].as_str();
    if sub == "-h" || sub == "--help" {
        return Ok(CliAction::Help);
    }

    let rest = &args[1..];
    if rest.iter().any(|a| a == "-h" || a == "--help") {
        return Ok(CliAction::Help);
    }

    match sub {
        "summary" => {
            let mut positional = Vec::new();
            let mut json = false;
            let mut i = 0;
            while i < rest.len() {
                let arg = rest[i].as_str();
                match arg {
                    "--json" => json = true,
                    s if s.starts_with('-') => {
                        return Err(format!("Unknown flag '{s}' for subcommand 'summary'"));
                    }
                    _ => positional.push(rest[i].clone()),
                }
                i += 1;
            }
            if positional.len() != 1 {
                return Err(format!(
                    "Subcommand 'summary' expects exactly 1 argument (<pkg.upk>), got {}",
                    positional.len()
                ));
            }
            Ok(CliAction::Run(Command::Summary {
                path: PathBuf::from(&positional[0]),
                json,
            }))
        }
        "exports" => {
            let mut positional = Vec::new();
            let mut filter = None;
            let mut class_filter = None;
            let mut limit = DEFAULT_LIMIT;
            let mut json = false;
            let mut i = 0;
            while i < rest.len() {
                let arg = rest[i].as_str();
                if arg == "--json" {
                    json = true;
                } else if arg == "--filter" || arg.starts_with("--filter=") {
                    filter = Some(take_flag_value(rest, &mut i, "--filter")?);
                } else if arg == "--class" || arg.starts_with("--class=") {
                    class_filter = Some(take_flag_value(rest, &mut i, "--class")?);
                } else if arg == "--limit" || arg.starts_with("--limit=") {
                    let raw = take_flag_value(rest, &mut i, "--limit")?;
                    limit = parse_limit(&raw)?;
                } else if arg.starts_with('-') {
                    return Err(format!("Unknown flag '{arg}' for subcommand 'exports'"));
                } else {
                    positional.push(rest[i].clone());
                }
                i += 1;
            }
            if positional.len() != 1 {
                return Err(format!(
                    "Subcommand 'exports' expects exactly 1 positional argument (<pkg.upk>), got {}",
                    positional.len()
                ));
            }
            Ok(CliAction::Run(Command::Exports {
                path: PathBuf::from(&positional[0]),
                filter,
                class_filter,
                limit,
                json,
            }))
        }
        "props" => {
            let mut positional = Vec::new();
            let mut limit = DEFAULT_LIMIT;
            let mut json = false;
            let mut i = 0;
            while i < rest.len() {
                let arg = rest[i].as_str();
                if arg == "--json" {
                    json = true;
                } else if arg == "--limit" || arg.starts_with("--limit=") {
                    let raw = take_flag_value(rest, &mut i, "--limit")?;
                    limit = parse_limit(&raw)?;
                } else if arg.starts_with('-') {
                    return Err(format!("Unknown flag '{arg}' for subcommand 'props'"));
                } else {
                    positional.push(rest[i].clone());
                }
                i += 1;
            }
            if positional.len() != 2 {
                return Err(format!(
                    "Subcommand 'props' expects 2 positional arguments (<pkg.upk> <export_filter_or_index>), got {}",
                    positional.len()
                ));
            }
            Ok(CliAction::Run(Command::Props {
                path: PathBuf::from(&positional[0]),
                selector: positional[1].clone(),
                limit,
                json,
            }))
        }
        "netcache" => {
            let mut positional = Vec::new();
            let mut class_filter = None;
            let mut limit = DEFAULT_LIMIT;
            let mut json = false;
            let mut i = 0;
            while i < rest.len() {
                let arg = rest[i].as_str();
                if arg == "--json" {
                    json = true;
                } else if arg == "--class" || arg.starts_with("--class=") {
                    class_filter = Some(take_flag_value(rest, &mut i, "--class")?);
                } else if arg == "--limit" || arg.starts_with("--limit=") {
                    let raw = take_flag_value(rest, &mut i, "--limit")?;
                    limit = parse_limit(&raw)?;
                } else if arg.starts_with('-') {
                    return Err(format!("Unknown flag '{arg}' for subcommand 'netcache'"));
                } else {
                    positional.push(rest[i].clone());
                }
                i += 1;
            }
            if positional.len() != 1 {
                return Err(format!(
                    "Subcommand 'netcache' expects exactly 1 positional argument (<pkg.upk>), got {}",
                    positional.len()
                ));
            }
            Ok(CliAction::Run(Command::NetCache {
                path: PathBuf::from(&positional[0]),
                class_filter,
                limit,
                json,
            }))
        }
        other => Err(format!(
            "Unknown subcommand '{other}'. Expected one of: summary, exports, props, netcache"
        )),
    }
}

fn describe_compression(flags: u32) -> String {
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

fn format_guid(guid: &[u8; 16]) -> String {
    let mut out = String::with_capacity(32);
    for b in guid {
        let _ = write!(out, "{b:02X}");
    }
    out
}

fn format_hex_preview(bytes: &[u8], max_bytes: usize) -> String {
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

fn build_summary_report(path: &Path, summary: &PackageSummary, is_xor: bool) -> SummaryReport {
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

fn run_summary(path: &Path, json: bool, out: &mut dyn Write) -> Result<(), String> {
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

fn run_exports(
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

fn format_struct_value(
    struct_name: &str,
    data: &StructValue,
    pkg: &UpkPackage<std::io::BufReader<std::fs::File>>,
    name_table: &NameTable,
    import_table: &ImportTable,
    export_table: &immortal_extract::ExportTable,
) -> String {
    match data {
        StructValue::Vector([x, y, z]) => format!("{struct_name}({x}, {y}, {z})"),
        StructValue::Plane([w, x, y, z]) => format!("{struct_name}(w={w}, x={x}, y={y}, z={z})"),
        StructValue::Matrix(rows) => format!("{struct_name}(row3={:?})", rows[3]),
        StructValue::Box { min, max, is_valid } => {
            format!("{struct_name}(min={min:?}, max={max:?}, valid={is_valid})")
        }
        StructValue::Tagged(sub_tags) => {
            let fields: Vec<String> = sub_tags
                .iter()
                .map(|t| {
                    let val = format_property_value(
                        &t.value,
                        pkg,
                        name_table,
                        import_table,
                        export_table,
                    );
                    if t.array_index > 0 {
                        format!("{}[{}]={val}", t.name, t.array_index)
                    } else {
                        format!("{}={val}", t.name)
                    }
                })
                .collect();
            format!("{struct_name}{{ {} }}", fields.join(", "))
        }
        StructValue::Raw(bytes) => format!(
            "{struct_name}(raw {}B: 0x{})",
            bytes.len(),
            format_hex_preview(bytes, RAW_HEX_PREVIEW_BYTES)
        ),
    }
}

fn format_property_value(
    value: &PropertyValue,
    pkg: &UpkPackage<std::io::BufReader<std::fs::File>>,
    name_table: &NameTable,
    import_table: &ImportTable,
    export_table: &immortal_extract::ExportTable,
) -> String {
    match value {
        PropertyValue::Int(v) => v.to_string(),
        PropertyValue::Float(v) => format!("{v}"),
        PropertyValue::Bool(v) => v.to_string(),
        PropertyValue::Byte(v) => format!("{v} (0x{v:02X})"),
        PropertyValue::Enum { enum_name, value } => {
            let resolved = value
                .resolve(name_table)
                .unwrap_or_else(|| format!("FName({}, {})", value.index, value.number));
            format!("{enum_name}::{resolved}")
        }
        PropertyValue::Name(fname, resolved) => match resolved {
            Some(s) => format!("'{s}'"),
            None => format!("FName({}, {})", fname.index, fname.number),
        },
        PropertyValue::Object(idx) => {
            if idx.is_null() {
                "None".to_string()
            } else {
                let resolved = pkg.resolve_full_path(name_table, import_table, export_table, *idx);
                format!("{idx} -> {resolved}")
            }
        }
        PropertyValue::Str(s) => format!("{s:?}"),
        PropertyValue::Struct { struct_name, data } => format_struct_value(
            struct_name,
            data,
            pkg,
            name_table,
            import_table,
            export_table,
        ),
        PropertyValue::Array {
            count,
            raw_elements,
        } => {
            if raw_elements.is_empty() {
                format!("Array(count={count}, 0B)")
            } else {
                format!(
                    "Array(count={count}, {}B: 0x{})",
                    raw_elements.len(),
                    format_hex_preview(raw_elements, RAW_HEX_PREVIEW_BYTES)
                )
            }
        }
        PropertyValue::Raw(bytes) => format!(
            "Raw({}B: 0x{})",
            bytes.len(),
            format_hex_preview(bytes, RAW_HEX_PREVIEW_BYTES)
        ),
    }
}

fn decode_export_properties(
    raw: &[u8],
    name_table: &NameTable,
    object_flags: u64,
    class_name: &str,
) -> Result<
    (
        immortal_extract::ObjectPropertyHeader,
        Vec<FPropertyTag>,
        usize,
    ),
    String,
> {
    let is_component_guess = class_name.to_ascii_lowercase().ends_with("component");
    let parse_attempt = |is_component: bool| {
        if (object_flags & RF_HAS_STACK) != 0 {
            read_object_properties_with_flags(raw, name_table, is_component, object_flags)
        } else {
            read_object_properties(raw, name_table, is_component)
        }
    };

    match parse_attempt(is_component_guess) {
        Ok(parsed) => Ok(parsed),
        Err(first_err) => match parse_attempt(!is_component_guess) {
            Ok(parsed) => Ok(parsed),
            Err(second_err) => Err(format!(
                "Failed to parse tagged properties (is_component={is_component_guess}: {first_err}; is_component={}: {second_err})",
                !is_component_guess
            )),
        },
    }
}

fn run_props(
    path: &Path,
    selector: &str,
    limit: usize,
    json: bool,
    out: &mut dyn Write,
) -> Result<(), String> {
    let mut pkg = UpkPackage::open_file(path)
        .map_err(|e| format!("Failed to open UPK '{}': {e}", path.display()))?;
    let (name_table, import_table, export_table) = pkg
        .read_tables()
        .map_err(|e| format!("Failed to read UPK tables '{}': {e}", path.display()))?;

    let matched_indices: Vec<usize> =
        if !selector.is_empty() && selector.chars().all(|c| c.is_ascii_digit()) {
            let one_based: usize = selector
                .parse()
                .map_err(|_| format!("Invalid export index '{selector}'"))?;
            if one_based == 0 || one_based > export_table.len() {
                return Err(format!(
                    "Export index {one_based} out of range (valid: 1..={})",
                    export_table.len()
                ));
            }
            vec![one_based - 1]
        } else {
            let needle_lower = selector.to_ascii_lowercase();
            let mut exact = Vec::new();
            let mut substr = Vec::new();

            for (idx, exp) in export_table.entries().iter().enumerate() {
                let object_name = exp
                    .resolve_object_name(&name_table)
                    .unwrap_or_else(|| format!("Export_{}", idx + 1));
                let full_path = pkg.resolve_full_path(
                    &name_table,
                    &import_table,
                    &export_table,
                    PackageIndex::from_export_index(idx),
                );
                let obj_low = object_name.to_ascii_lowercase();
                let path_low = full_path.to_ascii_lowercase();
                if obj_low == needle_lower || path_low == needle_lower {
                    exact.push(idx);
                } else if obj_low.contains(&needle_lower) || path_low.contains(&needle_lower) {
                    substr.push(idx);
                }
            }

            if !exact.is_empty() {
                exact
            } else {
                substr
            }
        };

    if matched_indices.is_empty() {
        return Err(format!(
            "No export matching '{}' found in '{}'",
            selector,
            path.display()
        ));
    }

    let matched_exports = matched_indices.len();
    let exports_truncated = matched_exports > limit;
    let selected_indices = &matched_indices[..matched_exports.min(limit)];

    let mut export_rows = Vec::with_capacity(selected_indices.len());
    for &idx in selected_indices {
        let exp = export_table
            .get(idx)
            .ok_or_else(|| format!("Internal error: missing export {idx}"))?;
        let class_name = exp
            .resolve_class_name(&name_table, &import_table, &export_table)
            .unwrap_or_else(|| "Unknown".to_string());
        let object_name = exp
            .resolve_object_name(&name_table)
            .unwrap_or_else(|| format!("Export_{}", idx + 1));
        let full_path = pkg.resolve_full_path(
            &name_table,
            &import_table,
            &export_table,
            PackageIndex::from_export_index(idx),
        );

        let raw = pkg
            .read_export_data(exp)
            .map_err(|e| format!("Failed to read export #{} ({full_path}): {e}", idx + 1))?;
        let (header, tags, consumed) =
            decode_export_properties(&raw, &name_table, exp.object_flags, &class_name)
                .map_err(|e| format!("Export #{} ({full_path}): {e}", idx + 1))?;

        let total_properties = tags.len();
        let properties: Vec<PropertyRow> = tags
            .iter()
            .take(limit)
            .map(|tag| PropertyRow {
                name: tag.name.clone(),
                prop_type: tag.prop_type.clone(),
                size: tag.size,
                array_index: tag.array_index,
                value: format_property_value(
                    &tag.value,
                    &pkg,
                    &name_table,
                    &import_table,
                    &export_table,
                ),
            })
            .collect();

        export_rows.push(ExportPropsRow {
            index: idx + 1,
            class_name,
            object_name,
            full_path,
            serial_offset: exp.serial_offset,
            serial_size: exp.serial_size,
            object_flags_hex: format!("0x{:016X}", exp.object_flags),
            net_index: header.net_index,
            template_owner_class: header.template_owner_class.map(|p| p.as_i32()),
            bytes_consumed: consumed,
            total_properties,
            returned_properties: properties.len(),
            truncated: total_properties > properties.len(),
            properties,
        });
    }

    let report = PropsReport {
        path: path.display().to_string(),
        selector: selector.to_string(),
        matched_exports,
        returned_exports: export_rows.len(),
        exports_truncated,
        limit,
        exports: export_rows,
    };

    if json {
        let serialized = serde_json::to_string_pretty(&report)
            .map_err(|e| format!("JSON serialization error: {e}"))?;
        writeln!(out, "{serialized}").map_err(|e| e.to_string())?;
        return Ok(());
    }

    writeln!(
        out,
        "Properties in {} for '{}' (matched_exports={}, showing={}{})",
        report.path,
        report.selector,
        report.matched_exports,
        report.returned_exports,
        if report.exports_truncated {
            ", exports truncated"
        } else {
            ""
        }
    )
    .map_err(|e| e.to_string())?;

    for exp_row in &report.exports {
        writeln!(
            out,
            "\n[Export #{}] {} ({}) | offset=0x{:08X} size={}B consumed={}B net_index={} flags={}",
            exp_row.index,
            exp_row.full_path,
            exp_row.class_name,
            exp_row.serial_offset.max(0) as u32,
            exp_row.serial_size,
            exp_row.bytes_consumed,
            exp_row.net_index,
            exp_row.object_flags_hex
        )
        .map_err(|e| e.to_string())?;
        writeln!(
            out,
            "  Properties: showing {}/{}{}",
            exp_row.returned_properties,
            exp_row.total_properties,
            if exp_row.truncated {
                " (truncated)"
            } else {
                ""
            }
        )
        .map_err(|e| e.to_string())?;

        for prop in &exp_row.properties {
            let name_col = if prop.array_index > 0 {
                format!("{}[{}]", prop.name, prop.array_index)
            } else {
                prop.name.clone()
            };
            writeln!(
                out,
                "  {:<32} {:<16} ({:>4}B) = {}",
                name_col, prop.prop_type, prop.size, prop.value
            )
            .map_err(|e| e.to_string())?;
        }
    }

    Ok(())
}

fn format_net_field_line(entry: &FieldNetCacheEntry) -> String {
    match &entry.kind {
        NetFieldKind::Property {
            property_class,
            array_dim,
            property_flags,
            rep_offset,
            tail_type_name,
        } => {
            let mut flags = Vec::new();
            if (property_flags & CPF_REP_NOTIFY) != 0 {
                flags.push("RepNotify");
            }
            let type_str = match tail_type_name {
                Some(t) => format!("{}<{t}>", property_class.as_str()),
                None => property_class.as_str().to_string(),
            };
            let dim_str = if *array_dim > 1 {
                format!("[{array_dim}]")
            } else {
                String::new()
            };
            let flag_str = if flags.is_empty() {
                String::new()
            } else {
                format!(" [{}]", flags.join(","))
            };
            format!(
                "  rep={:<4} net_idx={:<6} PROP {:<32} {}{} rep_off={}{}",
                entry.rep_index,
                entry.object_net_index,
                entry.field_name,
                type_str,
                dim_str,
                rep_offset,
                flag_str
            )
        }
        NetFieldKind::Function {
            function_flags,
            rep_offset,
            params,
        } => {
            let mut dir = Vec::new();
            if (function_flags & FUNC_NET_SERVER) != 0 {
                dir.push("Server");
            }
            if (function_flags & FUNC_NET_CLIENT) != 0 {
                dir.push("Client");
            }
            if dir.is_empty() {
                dir.push("Net");
            }
            let sig: Vec<String> = params
                .iter()
                .map(|p| match &p.tail_type_name {
                    Some(t) => format!("{}: {}<{t}>", p.name, p.property_class.as_str()),
                    None => format!("{}: {}", p.name, p.property_class.as_str()),
                })
                .collect();
            format!(
                "  rep={:<4} net_idx={:<6} RPC({}) {}({}) rep_off={}",
                entry.rep_index,
                entry.object_net_index,
                dir.join("|"),
                entry.field_name,
                sig.join(", "),
                rep_offset
            )
        }
    }
}

fn run_netcache(
    path: &Path,
    class_filter: Option<&str>,
    limit: usize,
    json: bool,
    out: &mut dyn Write,
) -> Result<(), String> {
    let mut registry = NetCacheRegistry::new();
    let stats = registry
        .load_package_file(path)
        .map_err(|e| format!("Failed to load NetCache from '{}': {e}", path.display()))?;

    let class_needle = class_filter.map(str::to_ascii_lowercase);
    let candidate_names: Vec<String> = registry
        .class_names()
        .into_iter()
        .filter(|name| match &class_needle {
            Some(needle) => name.to_ascii_lowercase().contains(needle),
            None => true,
        })
        .map(String::from)
        .collect();

    let mut matched_caches: Vec<ClassNetCache> = Vec::new();
    for class_name in candidate_names {
        let cache = registry
            .build_class_net_cache(&class_name)
            .map_err(|e| format!("Failed to build ClassNetCache for '{class_name}': {e}"))?;
        if class_needle.is_none() && cache.own_fields.is_empty() {
            continue;
        }
        matched_caches.push(cache);
    }

    let matched_classes = matched_caches.len();
    let total_replicated_fields: usize = matched_caches.iter().map(|c| c.own_fields.len()).sum();

    let mut remaining_budget = limit;
    let mut returned_fields = 0usize;
    let mut class_rows = Vec::new();
    let mut truncated = false;

    for cache in matched_caches {
        if remaining_budget == 0 {
            truncated = true;
            break;
        }

        if cache.own_fields.is_empty() {
            if class_rows.len() < limit {
                class_rows.push(NetCacheClassRow {
                    class_name: cache.class_name,
                    super_class: cache.super_class,
                    package_name: cache.package_name,
                    fields_base: cache.fields_base,
                    max_index: cache.max_index,
                    total_own_fields: 0,
                    returned_fields: 0,
                    own_fields: Vec::new(),
                });
            } else {
                truncated = true;
            }
            continue;
        }

        let total_own = cache.own_fields.len();
        let take = total_own.min(remaining_budget);
        if take < total_own {
            truncated = true;
        }
        remaining_budget -= take;
        returned_fields += take;

        class_rows.push(NetCacheClassRow {
            class_name: cache.class_name,
            super_class: cache.super_class,
            package_name: cache.package_name,
            fields_base: cache.fields_base,
            max_index: cache.max_index,
            total_own_fields: total_own,
            returned_fields: take,
            own_fields: cache.own_fields.into_iter().take(take).collect(),
        });
    }

    if returned_fields < total_replicated_fields {
        truncated = true;
    }

    let report = NetCacheReport {
        path: path.display().to_string(),
        stats,
        matched_classes,
        total_replicated_fields,
        returned_fields,
        limit,
        truncated,
        classes: class_rows,
    };

    if json {
        let serialized = serde_json::to_string_pretty(&report)
            .map_err(|e| format!("JSON serialization error: {e}"))?;
        writeln!(out, "{serialized}").map_err(|e| e.to_string())?;
        return Ok(());
    }

    writeln!(
        out,
        "NetCache in {} (classes_parsed={}, net_props={}, net_funcs={}, matched_classes={}, fields={}/{}{})",
        report.path,
        report.stats.classes_parsed,
        report.stats.net_properties,
        report.stats.net_functions,
        report.matched_classes,
        report.returned_fields,
        report.total_replicated_fields,
        if report.truncated { ", truncated" } else { "" }
    )
    .map_err(|e| e.to_string())?;

    if report.classes.is_empty() {
        writeln!(out, "  (no matching replicated classes)").map_err(|e| e.to_string())?;
        return Ok(());
    }

    for cls in &report.classes {
        let super_str = cls
            .super_class
            .as_deref()
            .map(|s| format!(" : {s}"))
            .unwrap_or_default();
        writeln!(
            out,
            "\nclass {}{} [fields_base={}, max_index={}, own_fields={}/{}]",
            cls.class_name,
            super_str,
            cls.fields_base,
            cls.max_index,
            cls.returned_fields,
            cls.total_own_fields
        )
        .map_err(|e| e.to_string())?;
        if cls.own_fields.is_empty() {
            writeln!(out, "  (no own replicated fields)").map_err(|e| e.to_string())?;
        } else {
            for field in &cls.own_fields {
                writeln!(out, "{}", format_net_field_line(field)).map_err(|e| e.to_string())?;
            }
        }
    }

    Ok(())
}

fn execute_command(cmd: &Command, out: &mut dyn Write) -> Result<(), String> {
    match cmd {
        Command::Summary { path, json } => run_summary(path, *json, out),
        Command::Exports {
            path,
            filter,
            class_filter,
            limit,
            json,
        } => run_exports(
            path,
            filter.as_deref(),
            class_filter.as_deref(),
            *limit,
            *json,
            out,
        ),
        Command::Props {
            path,
            selector,
            limit,
            json,
        } => run_props(path, selector, *limit, *json, out),
        Command::NetCache {
            path,
            class_filter,
            limit,
            json,
        } => run_netcache(path, class_filter.as_deref(), *limit, *json, out),
    }
}

fn run_cli(args: &[String], out: &mut dyn Write, err: &mut dyn Write) -> ExitCode {
    match parse_args(args) {
        Ok(CliAction::Help) => {
            let _ = writeln!(out, "{}", usage());
            ExitCode::SUCCESS
        }
        Ok(CliAction::Run(cmd)) => match execute_command(&cmd, out) {
            Ok(()) => ExitCode::SUCCESS,
            Err(msg) => {
                let _ = writeln!(err, "Error: {msg}");
                ExitCode::FAILURE
            }
        },
        Err(msg) => {
            let _ = writeln!(err, "Error: {msg}");
            ExitCode::FAILURE
        }
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let stdout = io::stdout();
    let stderr = io::stderr();
    let mut out_lock = stdout.lock();
    let mut err_lock = stderr.lock();
    run_cli(&args, &mut out_lock, &mut err_lock)
}

#[cfg(test)]
mod tests {
    use super::*;
    use byteorder::{LittleEndian, WriteBytesExt};
    use immortal_extract::{
        write_compressed_chunk, write_fstring, ExportTable, FCompressedChunk, FName, ImportTable,
        NameEntry, ObjectExport, ObjectImport, COMPRESS_LZO_XOR, CPF_NET, CPF_PARM, FUNC_NET,
        FUNC_NET_SERVER, PKG_COMPRESSED, PKG_COOKED, UPK_MAGIC,
    };
    use std::fs;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

    struct TempDir {
        path: PathBuf,
    }

    impl TempDir {
        fn new(prefix: &str) -> Self {
            let id = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
            let path = env::temp_dir().join(format!(
                "immortal_upk_test_{prefix}_{}_{}",
                std::process::id(),
                id
            ));
            fs::create_dir_all(&path).unwrap();
            Self { path }
        }

        fn path(&self) -> &Path {
            &self.path
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.path);
        }
    }

    fn s(items: &[&str]) -> Vec<String> {
        items.iter().map(|v| (*v).to_string()).collect()
    }

    fn write_fname(buf: &mut Vec<u8>, idx: i32) {
        buf.write_i32::<LittleEndian>(idx).unwrap();
        buf.write_i32::<LittleEndian>(0).unwrap();
    }

    /// Builds a valid compressed (LZO+XOR) synthetic UPK package containing:
    /// - Class `TestWeapon` (export #1) with replicated property `AmmoCount` (export #2)
    ///   and replicated server RPC `ServerFire` (export #3) taking parameter `Charge` (export #4)
    /// - Archetype `Default__TestWeapon` (export #5) with tagged properties (`AmmoCount`, `Damage`, `Label`).
    fn build_synthetic_upk_file(dest: &Path) {
        let names = NameTable::new(vec![
            NameEntry::new("None", 0),                // 0
            NameEntry::new("Core", 0),                // 1
            NameEntry::new("Class", 0),               // 2
            NameEntry::new("Object", 0),              // 3
            NameEntry::new("IntProperty", 0),         // 4
            NameEntry::new("FloatProperty", 0),       // 5
            NameEntry::new("StrProperty", 0),         // 6
            NameEntry::new("Function", 0),            // 7
            NameEntry::new("TestWeapon", 0),          // 8
            NameEntry::new("AmmoCount", 0),           // 9
            NameEntry::new("Damage", 0),              // 10
            NameEntry::new("Label", 0),               // 11
            NameEntry::new("ServerFire", 0),          // 12
            NameEntry::new("Charge", 0),              // 13
            NameEntry::new("Default__TestWeapon", 0), // 14
            NameEntry::new("Weapon", 0),              // 15
        ]);

        // Imports (negative PackageIndex):
        // -1: Core (Package)
        // -2: Object (Class in Core)
        // -3: IntProperty (Class in Core)
        // -4: FloatProperty (Class in Core)
        // -5: Function (Class in Core)
        let imports = ImportTable::new(vec![
            ObjectImport {
                class_package: FName::new(1, 0),
                class_name: FName::new(2, 0),
                outer_index: PackageIndex::NULL,
                object_name: FName::new(1, 0),
            },
            ObjectImport {
                class_package: FName::new(1, 0),
                class_name: FName::new(2, 0),
                outer_index: PackageIndex::from_import_index(0),
                object_name: FName::new(3, 0),
            },
            ObjectImport {
                class_package: FName::new(1, 0),
                class_name: FName::new(2, 0),
                outer_index: PackageIndex::from_import_index(0),
                object_name: FName::new(4, 0),
            },
            ObjectImport {
                class_package: FName::new(1, 0),
                class_name: FName::new(2, 0),
                outer_index: PackageIndex::from_import_index(0),
                object_name: FName::new(5, 0),
            },
            ObjectImport {
                class_package: FName::new(1, 0),
                class_name: FName::new(2, 0),
                outer_index: PackageIndex::from_import_index(0),
                object_name: FName::new(7, 0),
            },
        ]);

        // Export #1 (idx 0): UClass TestWeapon (super = Import Object (-2), children = Export #2)
        let mut class_bytes = Vec::new();
        class_bytes.write_i32::<LittleEndian>(10).unwrap(); // net_index
        PackageIndex::NULL.write(&mut class_bytes).unwrap(); // next
        PackageIndex::from_import_index(1)
            .write(&mut class_bytes)
            .unwrap(); // super_field
        PackageIndex::NULL.write(&mut class_bytes).unwrap(); // script_text
        PackageIndex::from_export_index(1)
            .write(&mut class_bytes)
            .unwrap(); // children = Export #2

        // Export #2 (idx 1): IntProperty AmmoCount (CPF_Net, rep_offset=4)
        let mut prop_bytes = Vec::new();
        prop_bytes.write_i32::<LittleEndian>(11).unwrap(); // net_index
        write_fname(&mut prop_bytes, 0); // sentinel None
        PackageIndex::from_export_index(2)
            .write(&mut prop_bytes)
            .unwrap(); // next = Export #3
        prop_bytes.write_u16::<LittleEndian>(1).unwrap(); // array_dim
        prop_bytes.write_u16::<LittleEndian>(0).unwrap(); // element_size_flags
        prop_bytes.write_u64::<LittleEndian>(CPF_NET).unwrap(); // property_flags
        write_fname(&mut prop_bytes, 15); // category "Weapon"
        PackageIndex::NULL.write(&mut prop_bytes).unwrap(); // array_size_enum
        prop_bytes.write_u16::<LittleEndian>(4).unwrap(); // rep_offset

        // Export #3 (idx 2): Function ServerFire (FUNC_Net | FUNC_NetServer, child = Export #4)
        let mut func_bytes = Vec::new();
        func_bytes.write_i32::<LittleEndian>(12).unwrap(); // net_index
        write_fname(&mut func_bytes, 0); // sentinel None
        PackageIndex::NULL.write(&mut func_bytes).unwrap(); // next
        PackageIndex::NULL.write(&mut func_bytes).unwrap(); // super_field
        PackageIndex::NULL.write(&mut func_bytes).unwrap(); // script_text
        PackageIndex::from_export_index(3)
            .write(&mut func_bytes)
            .unwrap(); // children = Export #4 (param Charge)
        PackageIndex::NULL.write(&mut func_bytes).unwrap(); // cpp_text
        func_bytes.write_i32::<LittleEndian>(0).unwrap(); // line
        func_bytes.write_i32::<LittleEndian>(0).unwrap(); // text_pos
        func_bytes.write_i32::<LittleEndian>(0).unwrap(); // script_bytecode_size
        func_bytes.write_i32::<LittleEndian>(0).unwrap(); // script_storage_size
        func_bytes.write_u16::<LittleEndian>(0).unwrap(); // i_native
        func_bytes.write_u8(0).unwrap(); // oper_precedence
        func_bytes
            .write_u32::<LittleEndian>(FUNC_NET | FUNC_NET_SERVER)
            .unwrap(); // function_flags
        func_bytes.write_u16::<LittleEndian>(8).unwrap(); // rep_offset
        write_fname(&mut func_bytes, 12); // friendly_name

        // Export #4 (idx 3): FloatProperty Charge (CPF_Parm, outer = Export #3)
        let mut param_bytes = Vec::new();
        param_bytes.write_i32::<LittleEndian>(13).unwrap(); // net_index
        write_fname(&mut param_bytes, 0); // sentinel None
        PackageIndex::NULL.write(&mut param_bytes).unwrap(); // next
        param_bytes.write_u16::<LittleEndian>(1).unwrap(); // array_dim
        param_bytes.write_u16::<LittleEndian>(0).unwrap(); // element_size_flags
        param_bytes.write_u64::<LittleEndian>(CPF_PARM).unwrap(); // property_flags
        write_fname(&mut param_bytes, 0); // category None
        PackageIndex::NULL.write(&mut param_bytes).unwrap(); // array_size_enum

        // Export #5 (idx 4): Default__TestWeapon (class = Export #1 TestWeapon)
        let mut default_bytes = Vec::new();
        default_bytes.write_i32::<LittleEndian>(14).unwrap(); // net_index
                                                              // Property 1: AmmoCount = 100 (IntProperty)
        write_fname(&mut default_bytes, 9);
        write_fname(&mut default_bytes, 4);
        default_bytes.write_u32::<LittleEndian>(4).unwrap();
        default_bytes.write_u32::<LittleEndian>(0).unwrap();
        default_bytes.write_i32::<LittleEndian>(100).unwrap();
        // Property 2: Damage = 35.5 (FloatProperty)
        write_fname(&mut default_bytes, 10);
        write_fname(&mut default_bytes, 5);
        default_bytes.write_u32::<LittleEndian>(4).unwrap();
        default_bytes.write_u32::<LittleEndian>(0).unwrap();
        default_bytes.write_f32::<LittleEndian>(35.5).unwrap();
        // Property 3: Label = "FlameLance" (StrProperty)
        let mut str_payload = Vec::new();
        write_fstring(&mut str_payload, "FlameLance", false).unwrap();
        write_fname(&mut default_bytes, 11);
        write_fname(&mut default_bytes, 6);
        default_bytes
            .write_u32::<LittleEndian>(str_payload.len() as u32)
            .unwrap();
        default_bytes.write_u32::<LittleEndian>(0).unwrap();
        default_bytes.extend_from_slice(&str_payload);
        // Terminator None
        write_fname(&mut default_bytes, 0);

        let payloads = [
            class_bytes,
            prop_bytes,
            func_bytes,
            param_bytes,
            default_bytes,
        ];

        let mut exports = vec![
            ObjectExport {
                class_index: PackageIndex::NULL,
                super_index: PackageIndex::from_import_index(1),
                outer_index: PackageIndex::NULL,
                object_name: FName::new(8, 0),
                archetype: PackageIndex::NULL,
                object_flags: 0x0007_0004,
                serial_size: payloads[0].len() as i32,
                serial_offset: 0,
                export_flags: 0,
                generation_net_object_count: vec![],
                guid: [0x11; 16],
                package_flags: 0,
            },
            ObjectExport {
                class_index: PackageIndex::from_import_index(2),
                super_index: PackageIndex::NULL,
                outer_index: PackageIndex::from_export_index(0),
                object_name: FName::new(9, 0),
                archetype: PackageIndex::NULL,
                object_flags: 0x0007_0004,
                serial_size: payloads[1].len() as i32,
                serial_offset: 0,
                export_flags: 0,
                generation_net_object_count: vec![],
                guid: [0x22; 16],
                package_flags: 0,
            },
            ObjectExport {
                class_index: PackageIndex::from_import_index(4),
                super_index: PackageIndex::NULL,
                outer_index: PackageIndex::from_export_index(0),
                object_name: FName::new(12, 0),
                archetype: PackageIndex::NULL,
                object_flags: 0x0007_0004,
                serial_size: payloads[2].len() as i32,
                serial_offset: 0,
                export_flags: 0,
                generation_net_object_count: vec![],
                guid: [0x33; 16],
                package_flags: 0,
            },
            ObjectExport {
                class_index: PackageIndex::from_import_index(3),
                super_index: PackageIndex::NULL,
                outer_index: PackageIndex::from_export_index(2),
                object_name: FName::new(13, 0),
                archetype: PackageIndex::NULL,
                object_flags: 0x0007_0004,
                serial_size: payloads[3].len() as i32,
                serial_offset: 0,
                export_flags: 0,
                generation_net_object_count: vec![],
                guid: [0x44; 16],
                package_flags: 0,
            },
            ObjectExport {
                class_index: PackageIndex::from_export_index(0),
                super_index: PackageIndex::NULL,
                outer_index: PackageIndex::NULL,
                object_name: FName::new(14, 0),
                archetype: PackageIndex::NULL,
                object_flags: 0x0007_0004,
                serial_size: payloads[4].len() as i32,
                serial_offset: 0,
                export_flags: 0,
                generation_net_object_count: vec![],
                guid: [0x55; 16],
                package_flags: 0,
            },
        ];

        let mut summary = PackageSummary {
            tag: UPK_MAGIC,
            file_version: 893,
            licensee_version: 0,
            total_header_size: 0,
            folder_name: "None".to_string(),
            package_flags: PKG_COOKED | PKG_COMPRESSED,
            name_count: names.len() as u32,
            name_offset: 0,
            export_count: exports.len() as u32,
            export_offset: 0,
            import_count: imports.len() as u32,
            import_offset: 0,
            depends_offset: 0,
            import_export_guids_offset: 0,
            import_guids_count: 0,
            export_guids_count: 0,
            thumbnail_table_offset: 0,
            guid: [0xAB; 16],
            generations: vec![GenerationInfo {
                export_count: exports.len() as i32,
                name_count: names.len() as i32,
                net_object_count: 20,
            }],
            engine_version: 10897,
            cooker_version: 393358,
            compression_flags: COMPRESS_LZO_XOR,
            compressed_chunks: vec![FCompressedChunk {
                uncompressed_offset: 0,
                uncompressed_size: 0,
                compressed_offset: 0,
                compressed_size: 0,
            }],
        };

        let mut header_probe = Vec::new();
        summary.write(&mut header_probe).unwrap();
        let header_len = header_probe.len() as u32;

        // First compute exact table sizes
        let mut table_probe = Vec::new();
        let name_off = 0usize;
        names.write(&mut table_probe).unwrap();
        let import_off = table_probe.len();
        imports.write(&mut table_probe).unwrap();
        let export_off = table_probe.len();
        ExportTable::new(exports.clone())
            .write(&mut table_probe)
            .unwrap();
        let mut cur_payload_off = header_len as usize + table_probe.len();

        for (exp, payload) in exports.iter_mut().zip(payloads.iter()) {
            exp.serial_offset = cur_payload_off as i32;
            cur_payload_off += payload.len();
        }

        let mut chunk_payload = Vec::new();
        names.write(&mut chunk_payload).unwrap();
        imports.write(&mut chunk_payload).unwrap();
        ExportTable::new(exports).write(&mut chunk_payload).unwrap();
        for payload in &payloads {
            chunk_payload.extend_from_slice(payload);
        }

        let mut chunk_bytes = Vec::new();
        let chunk_meta = write_compressed_chunk(
            &mut chunk_bytes,
            header_len,
            header_len,
            &chunk_payload,
            4096,
            COMPRESS_LZO_XOR,
        )
        .unwrap();

        summary.total_header_size = header_len;
        summary.name_offset = header_len + name_off as u32;
        summary.import_offset = header_len + import_off as u32;
        summary.export_offset = header_len + export_off as u32;
        summary.compressed_chunks = vec![chunk_meta];

        let mut file_bytes = Vec::new();
        summary.write(&mut file_bytes).unwrap();
        file_bytes.extend_from_slice(&chunk_bytes);
        fs::write(dest, file_bytes).unwrap();
    }

    #[test]
    fn test_parse_args_valid_subcommands() {
        assert_eq!(parse_args(&s(&["--help"])), Ok(CliAction::Help));
        assert_eq!(parse_args(&s(&["summary", "-h"])), Ok(CliAction::Help));

        assert_eq!(
            parse_args(&s(&["summary", "TgGame.upk", "--json"])),
            Ok(CliAction::Run(Command::Summary {
                path: PathBuf::from("TgGame.upk"),
                json: true,
            }))
        );

        assert_eq!(
            parse_args(&s(&[
                "exports",
                "TgGame.upk",
                "--filter",
                "Fernando",
                "--class=TgDevice",
                "--limit",
                "12",
            ])),
            Ok(CliAction::Run(Command::Exports {
                path: PathBuf::from("TgGame.upk"),
                filter: Some("Fernando".to_string()),
                class_filter: Some("TgDevice".to_string()),
                limit: 12,
                json: false,
            }))
        );

        assert_eq!(
            parse_args(&s(&[
                "props",
                "TgGame.upk",
                "Default__TgDevice_FernandoInhand",
                "--limit=20",
                "--json"
            ])),
            Ok(CliAction::Run(Command::Props {
                path: PathBuf::from("TgGame.upk"),
                selector: "Default__TgDevice_FernandoInhand".to_string(),
                limit: 20,
                json: true,
            }))
        );

        assert_eq!(
            parse_args(&s(&["netcache", "TgGame.upk", "--class", "TgPawn"])),
            Ok(CliAction::Run(Command::NetCache {
                path: PathBuf::from("TgGame.upk"),
                class_filter: Some("TgPawn".to_string()),
                limit: DEFAULT_LIMIT,
                json: false,
            }))
        );
    }

    #[test]
    fn test_parse_args_errors() {
        assert!(parse_args(&[]).is_err());
        assert!(parse_args(&s(&["unknown"])).is_err());
        assert!(parse_args(&s(&["summary"])).is_err());
        assert!(parse_args(&s(&["exports", "a.upk", "--limit", "0"])).is_err());
        assert!(parse_args(&s(&["exports", "a.upk", "--limit", "abc"])).is_err());
        assert!(parse_args(&s(&["exports", "a.upk", "--bogus"])).is_err());
        assert!(parse_args(&s(&["props", "a.upk"])).is_err());
        assert!(parse_args(&s(&["netcache", "a.upk", "--class"])).is_err());
    }

    #[test]
    fn test_synthetic_upk_subcommands_end_to_end() {
        let dir = TempDir::new("e2e");
        let pkg_path = dir.path().join("SyntheticGame.upk");
        build_synthetic_upk_file(&pkg_path);
        let pkg_str = pkg_path.to_str().unwrap();

        // 1. summary --json
        let mut out = Vec::new();
        let mut err = Vec::new();
        let rc = run_cli(&s(&["summary", pkg_str, "--json"]), &mut out, &mut err);
        assert_eq!(
            rc,
            ExitCode::SUCCESS,
            "stderr: {}",
            String::from_utf8_lossy(&err)
        );
        let summary_json: serde_json::Value = serde_json::from_slice(&out).unwrap();
        assert_eq!(summary_json["file_version"], 893);
        assert_eq!(summary_json["export_count"], 5);
        assert_eq!(summary_json["compression_codec"], "LZO+XOR(0x2A)");
        assert_eq!(summary_json["is_xor_compressed"], true);

        // 2. exports with filter, class, and limit
        out.clear();
        err.clear();
        let rc = run_cli(
            &s(&[
                "exports",
                pkg_str,
                "--filter",
                "TestWeapon",
                "--limit",
                "2",
                "--json",
            ]),
            &mut out,
            &mut err,
        );
        assert_eq!(
            rc,
            ExitCode::SUCCESS,
            "stderr: {}",
            String::from_utf8_lossy(&err)
        );
        let exports_json: serde_json::Value = serde_json::from_slice(&out).unwrap();
        assert_eq!(exports_json["total_exports"], 5);
        assert_eq!(exports_json["matched_count"], 5);
        assert_eq!(exports_json["returned_count"], 2);
        assert_eq!(exports_json["truncated"], true);
        assert_eq!(exports_json["exports"][0]["index"], 1);
        assert_eq!(exports_json["exports"][0]["class_name"], "Class");

        // 3. props by exact name + limit truncation
        out.clear();
        err.clear();
        let rc = run_cli(
            &s(&[
                "props",
                pkg_str,
                "Default__TestWeapon",
                "--limit",
                "2",
                "--json",
            ]),
            &mut out,
            &mut err,
        );
        assert_eq!(
            rc,
            ExitCode::SUCCESS,
            "stderr: {}",
            String::from_utf8_lossy(&err)
        );
        let props_json: serde_json::Value = serde_json::from_slice(&out).unwrap();
        assert_eq!(props_json["matched_exports"], 1);
        assert_eq!(props_json["exports"][0]["index"], 5);
        assert_eq!(props_json["exports"][0]["total_properties"], 3);
        assert_eq!(props_json["exports"][0]["returned_properties"], 2);
        assert_eq!(props_json["exports"][0]["truncated"], true);
        assert_eq!(
            props_json["exports"][0]["properties"][0]["name"],
            "AmmoCount"
        );
        assert_eq!(props_json["exports"][0]["properties"][0]["value"], "100");
        assert_eq!(props_json["exports"][0]["properties"][1]["name"], "Damage");
        assert_eq!(props_json["exports"][0]["properties"][1]["value"], "35.5");

        // 4. props by 1-based export index
        out.clear();
        err.clear();
        let rc = run_cli(&s(&["props", pkg_str, "5"]), &mut out, &mut err);
        assert_eq!(
            rc,
            ExitCode::SUCCESS,
            "stderr: {}",
            String::from_utf8_lossy(&err)
        );
        let props_text = String::from_utf8(out.clone()).unwrap();
        assert!(props_text.contains("FlameLance"));

        // 5. netcache
        out.clear();
        err.clear();
        let rc = run_cli(
            &s(&["netcache", pkg_str, "--class", "TestWeapon", "--json"]),
            &mut out,
            &mut err,
        );
        assert_eq!(
            rc,
            ExitCode::SUCCESS,
            "stderr: {}",
            String::from_utf8_lossy(&err)
        );
        let nc_json: serde_json::Value = serde_json::from_slice(&out).unwrap();
        assert_eq!(nc_json["matched_classes"], 1);
        assert_eq!(nc_json["total_replicated_fields"], 2);
        assert_eq!(nc_json["returned_fields"], 2);
        assert_eq!(nc_json["classes"][0]["class_name"], "TestWeapon");
        assert_eq!(
            nc_json["classes"][0]["own_fields"][0]["field_name"],
            "AmmoCount"
        );
        assert_eq!(
            nc_json["classes"][0]["own_fields"][1]["field_name"],
            "ServerFire"
        );
    }

    #[test]
    fn test_error_propagation_on_missing_or_corrupt_files() {
        let dir = TempDir::new("errs");
        let missing = dir.path().join("does_not_exist.upk");
        let corrupt = dir.path().join("corrupt.upk");
        fs::write(&corrupt, b"NOT_A_VALID_UPK_MAGIC").unwrap();
        let valid = dir.path().join("valid.upk");
        build_synthetic_upk_file(&valid);

        let mut out = Vec::new();
        let mut err = Vec::new();
        assert_eq!(
            run_cli(
                &s(&["summary", missing.to_str().unwrap()]),
                &mut out,
                &mut err
            ),
            ExitCode::FAILURE
        );
        assert!(!err.is_empty());

        err.clear();
        assert_eq!(
            run_cli(
                &s(&["summary", corrupt.to_str().unwrap()]),
                &mut out,
                &mut err
            ),
            ExitCode::FAILURE
        );
        assert!(String::from_utf8_lossy(&err).contains("Invalid UPK magic"));

        err.clear();
        assert_eq!(
            run_cli(
                &s(&["props", valid.to_str().unwrap(), "9999"]),
                &mut out,
                &mut err
            ),
            ExitCode::FAILURE
        );
        assert!(String::from_utf8_lossy(&err).contains("out of range"));

        err.clear();
        assert_eq!(
            run_cli(
                &s(&["props", valid.to_str().unwrap(), "NoSuchExport"]),
                &mut out,
                &mut err
            ),
            ExitCode::FAILURE
        );
        assert!(String::from_utf8_lossy(&err).contains("No export matching"));
    }
}
