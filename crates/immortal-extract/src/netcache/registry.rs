// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! `ClassNetCache`, `FieldNetCacheEntry`, and `NetCacheRegistry` builder across UE3 packages.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::{Read, Seek};
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::ExtractError;
use crate::index::PackageIndex;
use crate::package::{read_tables_from_bytes, UpkPackage};

use super::flags::{MAX_FIELD_CHAIN_DEPTH, MAX_NETCACHE_CLASSES};
use super::manifest::{
    collect_children_properties, resolve_package_index_name, slice_export_bytes,
    PackageMapManifest, PackageParseStats,
};
use super::reflection::{
    PropertyClass, UEnumExport, UFunctionExport, UPropertyExport, UStructExport,
};

/// Parameter descriptor for a replicated `UFunction` RPC in `ClassNetCache`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RpcParamSchema {
    pub name: String,
    pub property_class: PropertyClass,
    pub array_dim: u16,
    pub property_flags: u64,
    pub tail_type_name: Option<String>,
}

/// Discriminated metadata for an entry in `ClassNetCache` (`Property` vs `Function` RPC).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum NetFieldKind {
    Property {
        property_class: PropertyClass,
        array_dim: u16,
        property_flags: u64,
        rep_offset: u16,
        tail_type_name: Option<String>,
    },
    Function {
        function_flags: u32,
        rep_offset: u16,
        params: Vec<RpcParamSchema>,
    },
}

/// A single replicated field (`FFieldNetCache` equivalent) inside a `ClassNetCache`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldNetCacheEntry {
    pub rep_index: u32,
    pub owner_class: String,
    pub package_name: String,
    pub field_name: String,
    pub object_net_index: i32,
    pub global_object_index: Option<u32>,
    pub kind: NetFieldKind,
}

/// Reconstructed UE3 `FClassNetCache` for a `UClass`, including inherited `FieldsBase` and `MaxIndex`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClassNetCache {
    pub class_name: String,
    pub super_class: Option<String>,
    pub package_name: String,
    pub fields_base: u32,
    pub own_fields: Vec<FieldNetCacheEntry>,
    pub max_index: u32,
}

impl ClassNetCache {
    /// Looks up a `RepIndex` within this class's own `[fields_base, max_index)` range.
    pub fn lookup_own(&self, rep_index: u32) -> Option<&FieldNetCacheEntry> {
        if rep_index < self.fields_base || rep_index >= self.max_index {
            return None;
        }
        self.own_fields.get((rep_index - self.fields_base) as usize)
    }
}

#[derive(Debug, Clone)]
struct LoadedClassRecord {
    package_name: String,
    super_name: Option<String>,
    own_net_fields: Vec<RawNetField>,
}

#[derive(Debug, Clone)]
enum RawNetField {
    Prop(UPropertyExport),
    Func(UFunctionExport),
}

impl RawNetField {
    const fn net_index(&self) -> i32 {
        match self {
            Self::Prop(p) => p.net_index,
            Self::Func(f) => f.net_index,
        }
    }

    const fn export_index_i32(&self) -> i32 {
        match self {
            Self::Prop(p) => p.export_index.as_i32(),
            Self::Func(f) => f.export_index.as_i32(),
        }
    }
}

/// Cleanroom registry holding parsed UE3 v893 packages and bounded `ClassNetCache` instances.
#[derive(Debug, Default)]
pub struct NetCacheRegistry {
    classes: HashMap<String, LoadedClassRecord>,
    enums: HashMap<String, UEnumExport>,
    structs: HashMap<String, UStructExport>,
    cache_memo: BTreeMap<String, ClassNetCache>,
    manifest: Option<PackageMapManifest>,
    stats: Vec<PackageParseStats>,
}

impl NetCacheRegistry {
    /// Creates an empty `NetCacheRegistry`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a `NetCacheRegistry` configured with a `PackageMapManifest` for global object indices.
    pub fn with_manifest(manifest: PackageMapManifest) -> Self {
        Self {
            manifest: Some(manifest),
            ..Self::default()
        }
    }

    /// Attaches or replaces the `PackageMapManifest` and invalidates cached `ClassNetCache` entries.
    pub fn set_manifest(&mut self, manifest: PackageMapManifest) {
        self.manifest = Some(manifest);
        self.cache_memo.clear();
    }

    /// Returns the attached `PackageMapManifest`, if any.
    pub fn manifest(&self) -> Option<&PackageMapManifest> {
        self.manifest.as_ref()
    }

    /// Returns per-package parse telemetry for all loaded packages.
    pub fn package_stats(&self) -> &[PackageParseStats] {
        &self.stats
    }

    /// Returns all loaded class names in deterministic sorted order.
    pub fn class_names(&self) -> Vec<&str> {
        let mut names: Vec<&str> = self.classes.keys().map(String::as_str).collect();
        names.sort_unstable();
        names
    }

    /// Looks up a parsed `UEnumExport` by name.
    pub fn get_enum(&self, enum_name: &str) -> Option<&UEnumExport> {
        self.enums.get(enum_name)
    }

    /// Looks up a parsed `UStructExport` (`ScriptStruct`) by name.
    pub fn get_struct(&self, struct_name: &str) -> Option<&UStructExport> {
        self.structs.get(struct_name)
    }

    /// Loads and parses a `.upk` file from disk into the registry.
    pub fn load_package_file<P: AsRef<Path>>(
        &mut self,
        path: P,
    ) -> Result<PackageParseStats, ExtractError> {
        let path_ref = path.as_ref();
        let package_name = path_ref
            .file_stem()
            .and_then(|s| s.to_str())
            .ok_or_else(|| ExtractError::InvalidString {
                reason: format!("Invalid package filename: {}", path_ref.display()),
            })?
            .to_string();
        let mut pkg = UpkPackage::open_file(path_ref)?;
        self.load_package(&package_name, &mut pkg)
    }

    /// Loads and parses an opened `UpkPackage` into the registry.
    pub fn load_package<R: Read + Seek>(
        &mut self,
        package_name: &str,
        pkg: &mut UpkPackage<R>,
    ) -> Result<PackageParseStats, ExtractError> {
        let summary = pkg.summary().clone();
        let virtual_stream = pkg.decompress_all()?;
        let (name_table, import_table, export_table) =
            read_tables_from_bytes(&virtual_stream, &summary)?;

        let none_name_index = name_table
            .entries()
            .iter()
            .position(|entry| entry.name == "None")
            .map(|idx| idx as i32);

        let mut stats = PackageParseStats {
            package_name: package_name.to_string(),
            file_version: summary.file_version,
            licensee_version: summary.licensee_version,
            compression_flags: summary.compression_flags,
            net_object_count: summary
                .generations
                .first()
                .map(|g| g.net_object_count)
                .unwrap_or(0),
            properties_parsed: 0,
            properties_failed: 0,
            net_properties: 0,
            functions_parsed: 0,
            functions_failed: 0,
            net_functions: 0,
            enums_parsed: 0,
            structs_parsed: 0,
            classes_parsed: 0,
        };

        let mut parsed_props: HashMap<i32, UPropertyExport> = HashMap::new();
        let mut parsed_funcs: Vec<(i32, UFunctionExport)> = Vec::new();
        let mut parsed_structs: Vec<UStructExport> = Vec::new();
        let mut class_exports: HashMap<i32, (String, Option<String>)> = HashMap::new();

        for (idx, export) in export_table.entries().iter().enumerate() {
            let exp_pkg_idx = PackageIndex::from_export_index(idx);
            let exp_name = export
                .resolve_object_name(&name_table)
                .unwrap_or_else(|| format!("Export_{idx}"));
            let class_name = export
                .resolve_class_name(&name_table, &import_table, &export_table)
                .unwrap_or_default();

            let slice = slice_export_bytes(&virtual_stream, export)?;

            if export.class_index.is_null() {
                if export.serial_size <= 0 {
                    continue;
                }
                if self.classes.len() >= MAX_NETCACHE_CLASSES {
                    return Err(ExtractError::CorruptChunk {
                        reason: format!(
                            "NetCacheRegistry exceeded MAX_NETCACHE_CLASSES ({MAX_NETCACHE_CLASSES})"
                        ),
                    });
                }
                let super_name = resolve_package_index_name(
                    export.super_index,
                    &name_table,
                    &import_table,
                    &export_table,
                );
                let _header = UStructExport::parse_class_header(
                    slice,
                    package_name.to_string(),
                    exp_name.clone(),
                    exp_pkg_idx,
                    export.super_index,
                    super_name.clone(),
                )?;
                class_exports.insert(exp_pkg_idx.as_i32(), (exp_name.clone(), super_name.clone()));
                self.classes.insert(
                    exp_name,
                    LoadedClassRecord {
                        package_name: package_name.to_string(),
                        super_name,
                        own_net_fields: Vec::new(),
                    },
                );
                stats.classes_parsed += 1;
                continue;
            }

            if let Some(prop_kind) = PropertyClass::from_class_name(&class_name) {
                match UPropertyExport::parse(
                    slice,
                    prop_kind,
                    exp_name,
                    exp_pkg_idx,
                    none_name_index,
                ) {
                    Ok(mut prop) => {
                        prop.tail_type_name = prop.tail.primary_type_index().and_then(|tidx| {
                            resolve_package_index_name(
                                tidx,
                                &name_table,
                                &import_table,
                                &export_table,
                            )
                        });
                        if prop.is_net() {
                            stats.net_properties += 1;
                        }
                        stats.properties_parsed += 1;
                        parsed_props.insert(exp_pkg_idx.as_i32(), prop);
                    }
                    Err(_) => {
                        stats.properties_failed += 1;
                    }
                }
            } else if class_name == "Function" {
                match UFunctionExport::parse(slice, exp_name, exp_pkg_idx, none_name_index) {
                    Ok(func) => {
                        if func.is_net() {
                            stats.net_functions += 1;
                        }
                        stats.functions_parsed += 1;
                        parsed_funcs.push((export.outer_index.as_i32(), func));
                    }
                    Err(_) => {
                        stats.functions_failed += 1;
                    }
                }
            } else if class_name == "Enum" {
                let enum_exp = UEnumExport::parse(
                    slice,
                    exp_name.clone(),
                    exp_pkg_idx,
                    &name_table,
                    none_name_index,
                )?;
                self.enums.insert(exp_name, enum_exp);
                stats.enums_parsed += 1;
            } else if class_name == "ScriptStruct" {
                let super_name = resolve_package_index_name(
                    export.super_index,
                    &name_table,
                    &import_table,
                    &export_table,
                );
                let struct_exp = UStructExport::parse_script_struct_header(
                    slice,
                    package_name.to_string(),
                    exp_name,
                    exp_pkg_idx,
                    super_name,
                    none_name_index,
                )?;
                parsed_structs.push(struct_exp);
                stats.structs_parsed += 1;
            }
        }

        for (outer_i32, mut func) in parsed_funcs {
            func.params = collect_children_properties(
                func.children,
                &parsed_props,
                &virtual_stream,
                &export_table,
                true,
            )?;

            if let Some((cls_name, _)) = class_exports.get(&outer_i32) {
                if func.is_base_net_rpc() {
                    if let Some(record) = self.classes.get_mut(cls_name) {
                        record.own_net_fields.push(RawNetField::Func(func));
                    }
                }
            }
        }

        for mut st in parsed_structs {
            st.fields = collect_children_properties(
                st.children,
                &parsed_props,
                &virtual_stream,
                &export_table,
                false,
            )?;
            self.structs.insert(st.name.clone(), st);
        }

        for (prop_id, prop) in parsed_props {
            if !prop.is_net() || prop.net_index < 0 {
                continue;
            }
            if let Some(exp_idx) = PackageIndex::new(prop_id).to_export_index() {
                if let Some(export) = export_table.get(exp_idx) {
                    if let Some((cls_name, _)) = class_exports.get(&export.outer_index.as_i32()) {
                        if let Some(record) = self.classes.get_mut(cls_name) {
                            record.own_net_fields.push(RawNetField::Prop(prop));
                        }
                    }
                }
            }
        }

        self.cache_memo.clear();
        self.stats.push(stats.clone());
        Ok(stats)
    }

    /// Recursively constructs (or returns cached) `ClassNetCache` for `class_name`.
    pub fn build_class_net_cache(
        &mut self,
        class_name: &str,
    ) -> Result<ClassNetCache, ExtractError> {
        let mut visiting = HashSet::new();
        self.build_class_net_cache_inner(class_name, &mut visiting, 0)
    }

    fn build_class_net_cache_inner(
        &mut self,
        class_name: &str,
        visiting: &mut HashSet<String>,
        depth: usize,
    ) -> Result<ClassNetCache, ExtractError> {
        if let Some(cached) = self.cache_memo.get(class_name) {
            return Ok(cached.clone());
        }

        if depth >= MAX_FIELD_CHAIN_DEPTH {
            return Err(ExtractError::CorruptChunk {
                reason: format!(
                    "Class inheritance depth exceeded {MAX_FIELD_CHAIN_DEPTH} at '{class_name}'"
                ),
            });
        }

        if !visiting.insert(class_name.to_string()) {
            return Err(ExtractError::CorruptChunk {
                reason: format!("Cycle detected in class inheritance at '{class_name}'"),
            });
        }

        let record = match self.classes.get(class_name) {
            Some(rec) => rec.clone(),
            None => {
                visiting.remove(class_name);
                return Ok(ClassNetCache {
                    class_name: class_name.to_string(),
                    super_class: None,
                    package_name: String::new(),
                    fields_base: 0,
                    own_fields: Vec::new(),
                    max_index: 0,
                });
            }
        };

        let fields_base = if let Some(ref sup_name) = record.super_name {
            let sup_cache = self.build_class_net_cache_inner(sup_name, visiting, depth + 1)?;
            sup_cache.max_index
        } else {
            0
        };

        let mut sorted = record.own_net_fields;
        sorted.sort_by_key(|field| (field.net_index(), field.export_index_i32()));

        let mut own_fields = Vec::with_capacity(sorted.len());
        for (offset, field) in sorted.into_iter().enumerate() {
            let rep_index = fields_base + offset as u32;
            let object_net_index = field.net_index();
            let global_object_index = self
                .manifest
                .as_ref()
                .and_then(|m| m.resolve_global_index(&record.package_name, object_net_index));

            let (field_name, kind) = match field {
                RawNetField::Prop(prop) => (
                    prop.name,
                    NetFieldKind::Property {
                        property_class: prop.class_kind,
                        array_dim: prop.array_dim,
                        property_flags: prop.property_flags,
                        rep_offset: prop.rep_offset.unwrap_or(0),
                        tail_type_name: prop.tail_type_name,
                    },
                ),
                RawNetField::Func(func) => {
                    let params = func
                        .params
                        .into_iter()
                        .map(|p| RpcParamSchema {
                            name: p.name,
                            property_class: p.class_kind,
                            array_dim: p.array_dim,
                            property_flags: p.property_flags,
                            tail_type_name: p.tail_type_name,
                        })
                        .collect();
                    (
                        func.name,
                        NetFieldKind::Function {
                            function_flags: func.function_flags,
                            rep_offset: func.rep_offset.unwrap_or(0),
                            params,
                        },
                    )
                }
            };

            own_fields.push(FieldNetCacheEntry {
                rep_index,
                owner_class: class_name.to_string(),
                package_name: record.package_name.clone(),
                field_name,
                object_net_index,
                global_object_index,
                kind,
            });
        }

        let max_index = fields_base + own_fields.len() as u32;
        let cache = ClassNetCache {
            class_name: class_name.to_string(),
            super_class: record.super_name,
            package_name: record.package_name,
            fields_base,
            own_fields,
            max_index,
        };

        visiting.remove(class_name);

        if self.cache_memo.len() < MAX_NETCACHE_CLASSES {
            self.cache_memo
                .insert(class_name.to_string(), cache.clone());
        }

        Ok(cache)
    }

    /// Resolves a `RepIndex` across `class_name` and its superclass chain (`FClassNetCache::GetFromIndex`).
    pub fn lookup_rep_field(
        &mut self,
        class_name: &str,
        rep_index: u32,
    ) -> Result<Option<FieldNetCacheEntry>, ExtractError> {
        let mut current = Some(class_name.to_string());
        let mut visited = HashSet::new();

        while let Some(cname) = current {
            if visited.len() >= MAX_FIELD_CHAIN_DEPTH || !visited.insert(cname.clone()) {
                break;
            }
            let cache = self.build_class_net_cache(&cname)?;
            if let Some(entry) = cache.lookup_own(rep_index) {
                return Ok(Some(entry.clone()));
            }
            current = cache.super_class;
        }

        Ok(None)
    }
}
