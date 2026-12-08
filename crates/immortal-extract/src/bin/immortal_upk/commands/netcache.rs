// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! `netcache` subcommand implementation for `immortal-upk`.

use std::io::Write;
use std::path::Path;

use immortal_extract::{
    FieldNetCacheEntry, NetCacheRegistry, NetFieldKind, CPF_REP_NOTIFY, FUNC_NET_CLIENT,
    FUNC_NET_SERVER,
};

use crate::reports::{NetCacheClassRow, NetCacheReport};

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

pub fn run_netcache(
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

    let mut matched_classes = 0usize;
    let mut total_replicated_fields = 0usize;
    let mut remaining_budget = limit;
    let mut returned_fields = 0usize;
    let mut class_rows = Vec::new();
    let mut truncated = false;

    for class_name in candidate_names {
        let cache = registry
            .build_class_net_cache(&class_name)
            .map_err(|e| format!("Failed to build ClassNetCache for '{class_name}': {e}"))?;
        if class_needle.is_none() && cache.own_fields.is_empty() {
            continue;
        }

        matched_classes += 1;
        let total_own = cache.own_fields.len();
        total_replicated_fields += total_own;

        if remaining_budget == 0 {
            truncated = true;
            continue;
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

#[cfg(test)]
mod tests {
    use super::*;
    use byteorder::{LittleEndian, WriteBytesExt};
    use immortal_extract::synthetic_upk::{
        write_uproperty_bytes, SyntheticUpkBuilder, TestPropSpec,
    };
    use immortal_extract::{
        FName, ObjectExport, ObjectImport, PackageIndex, COMPRESS_LZO_XOR, CPF_NET,
    };
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(prefix: &str) -> Self {
            let id = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "immortal_upk_netcache_test_{prefix}_{}_{}",
                std::process::id(),
                id
            ));
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn test_export(
        class_index: PackageIndex,
        super_index: PackageIndex,
        outer_index: PackageIndex,
        name_idx: i32,
        guid_byte: u8,
    ) -> ObjectExport {
        ObjectExport {
            class_index,
            super_index,
            outer_index,
            object_name: FName::new(name_idx, 0),
            archetype: PackageIndex::NULL,
            object_flags: 0x0007_0004,
            serial_size: 0,
            serial_offset: 0,
            export_flags: 0,
            generation_net_object_count: vec![],
            guid: [guid_byte; 16],
            package_flags: 0,
        }
    }

    #[test]
    fn test_netcache_text_output_formats_rep_notify_flag() {
        let dir = TempDir::new("rep_notify");
        let pkg_path = dir.0.join("RepNotifyWeapon.upk");

        let mut class_bytes = Vec::new();
        class_bytes.write_i32::<LittleEndian>(10).unwrap();
        PackageIndex::NULL.write(&mut class_bytes).unwrap();
        PackageIndex::from_import_index(1)
            .write(&mut class_bytes)
            .unwrap();
        PackageIndex::NULL.write(&mut class_bytes).unwrap();
        PackageIndex::from_export_index(1)
            .write(&mut class_bytes)
            .unwrap();

        let prop_rep_notify = write_uproperty_bytes(TestPropSpec {
            net_index: 11,
            none_idx: 0,
            next: PackageIndex::from_export_index(2).as_i32(),
            array_dim: 1,
            elem_flags: 0,
            property_flags: CPF_NET | CPF_REP_NOTIFY,
            category: FName::new(8, 0),
            rep_offset: Some(4),
            tail_indices: &[],
        });

        let prop_plain = write_uproperty_bytes(TestPropSpec {
            net_index: 12,
            none_idx: 0,
            next: 0,
            array_dim: 1,
            elem_flags: 0,
            property_flags: CPF_NET,
            category: FName::new(8, 0),
            rep_offset: Some(8),
            tail_indices: &[],
        });

        let mut builder = SyntheticUpkBuilder::new()
            .with_names(&[
                "None",
                "Core",
                "Class",
                "Object",
                "IntProperty",
                "TestWeapon",
                "ShieldHealth",
                "AmmoCount",
                "Weapon",
            ])
            .with_imports(vec![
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
            ])
            .with_compression(COMPRESS_LZO_XOR)
            .with_net_object_count(16);

        let cls_idx = builder.add_export(
            test_export(
                PackageIndex::NULL,
                PackageIndex::from_import_index(1),
                PackageIndex::NULL,
                5,
                1,
            ),
            class_bytes,
        );
        builder.add_export(
            test_export(
                PackageIndex::from_import_index(2),
                PackageIndex::NULL,
                cls_idx,
                6,
                2,
            ),
            prop_rep_notify,
        );
        builder.add_export(
            test_export(
                PackageIndex::from_import_index(2),
                PackageIndex::NULL,
                cls_idx,
                7,
                3,
            ),
            prop_plain,
        );
        builder.write_to_file(&pkg_path);

        let mut out = Vec::new();
        run_netcache(&pkg_path, Some("TestWeapon"), 50, false, &mut out).unwrap();
        let text = String::from_utf8(out).unwrap();

        let shield_line = text
            .lines()
            .find(|l| l.contains("ShieldHealth"))
            .expect("ShieldHealth property line present");
        assert!(
            shield_line.contains("[RepNotify]"),
            "expected [RepNotify] in line: {shield_line}"
        );

        let ammo_line = text
            .lines()
            .find(|l| l.contains("AmmoCount"))
            .expect("AmmoCount property line present");
        assert!(
            !ammo_line.contains("[RepNotify]"),
            "unexpected [RepNotify] in line: {ammo_line}"
        );
    }
}
