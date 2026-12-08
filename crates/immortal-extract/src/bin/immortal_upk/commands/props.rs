// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! `props` subcommand implementation for `immortal-upk`.

use std::io::Write;
use std::path::Path;

use immortal_extract::{
    read_object_properties, read_object_properties_with_flags, ExportTable, FPropertyTag,
    ImportTable, NameTable, ObjectPropertyHeader, PackageIndex, PropertyValue, StructValue,
    UpkPackage, RF_HAS_STACK,
};

use crate::cli::RAW_HEX_PREVIEW_BYTES;
use crate::reports::{format_hex_preview, ExportPropsRow, PropertyRow, PropsReport};

fn format_struct_value(
    struct_name: &str,
    data: &StructValue,
    pkg: &UpkPackage<std::io::BufReader<std::fs::File>>,
    name_table: &NameTable,
    import_table: &ImportTable,
    export_table: &ExportTable,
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
    export_table: &ExportTable,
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
) -> Result<(ObjectPropertyHeader, Vec<FPropertyTag>, usize), String> {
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

pub fn run_props(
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
