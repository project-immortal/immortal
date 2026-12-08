// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Shared synthetic UPK package and UE3 export payload builder for unit and integration tests.

use std::fs;
use std::path::Path;

use byteorder::{LittleEndian, WriteBytesExt};

use crate::chunk::{write_compressed_chunk, FCompressedChunk};
use crate::export::{ExportTable, ObjectExport};
use crate::import::{ImportTable, ObjectImport};
use crate::index::PackageIndex;
use crate::name::{FName, NameEntry, NameTable};
use crate::summary::{GenerationInfo, PackageSummary, PKG_COMPRESSED, PKG_COOKED};
use crate::UPK_MAGIC;

/// Writes a serialized 8-byte `FName` (`index: i32`, `number: i32 = 0`).
pub fn write_fname(buf: &mut Vec<u8>, idx: i32) {
    buf.write_i32::<LittleEndian>(idx).unwrap();
    buf.write_i32::<LittleEndian>(0).unwrap();
}

/// Specification for serializing a synthetic UE3 v893 `UProperty` export payload.
pub struct TestPropSpec<'a> {
    pub net_index: i32,
    pub none_idx: i32,
    pub next: i32,
    pub array_dim: u16,
    pub elem_flags: u16,
    pub property_flags: u64,
    pub category: FName,
    pub rep_offset: Option<u16>,
    pub tail_indices: &'a [i32],
}

/// Serializes a synthetic UE3 v893 `UProperty` export payload.
pub fn write_uproperty_bytes(spec: TestPropSpec<'_>) -> Vec<u8> {
    let mut buf = Vec::new();
    buf.write_i32::<LittleEndian>(spec.net_index).unwrap();
    FName::new(spec.none_idx, 0).write(&mut buf).unwrap();
    buf.write_i32::<LittleEndian>(spec.next).unwrap();
    buf.write_u16::<LittleEndian>(spec.array_dim).unwrap();
    buf.write_u16::<LittleEndian>(spec.elem_flags).unwrap();
    buf.write_u64::<LittleEndian>(spec.property_flags).unwrap();
    spec.category.write(&mut buf).unwrap();
    buf.write_i32::<LittleEndian>(0).unwrap();
    if let Some(ro) = spec.rep_offset {
        buf.write_u16::<LittleEndian>(ro).unwrap();
    }
    for &idx in spec.tail_indices {
        buf.write_i32::<LittleEndian>(idx).unwrap();
    }
    buf
}

/// Specification for serializing a synthetic UE3 v893 `UFunction` export payload.
pub struct TestFuncSpec<'a> {
    pub net_index: i32,
    pub none_idx: i32,
    pub next: i32,
    pub super_field: i32,
    pub children: i32,
    pub bytecode: &'a [u8],
    pub function_flags: u32,
    pub rep_offset: Option<u16>,
    pub friendly_name: FName,
}

/// Serializes a synthetic UE3 v893 `UFunction` export payload.
pub fn write_ufunction_bytes(spec: TestFuncSpec<'_>) -> Vec<u8> {
    let mut buf = Vec::new();
    buf.write_i32::<LittleEndian>(spec.net_index).unwrap();
    FName::new(spec.none_idx, 0).write(&mut buf).unwrap();
    buf.write_i32::<LittleEndian>(spec.next).unwrap();
    buf.write_i32::<LittleEndian>(spec.super_field).unwrap();
    buf.write_i32::<LittleEndian>(0).unwrap(); // ScriptText
    buf.write_i32::<LittleEndian>(spec.children).unwrap();
    buf.write_i32::<LittleEndian>(0).unwrap(); // CppText
    buf.write_i32::<LittleEndian>(1).unwrap(); // Line
    buf.write_i32::<LittleEndian>(0).unwrap(); // TextPos
    buf.write_i32::<LittleEndian>(spec.bytecode.len() as i32)
        .unwrap();
    buf.write_i32::<LittleEndian>(spec.bytecode.len() as i32)
        .unwrap();
    buf.extend_from_slice(spec.bytecode);
    buf.write_u16::<LittleEndian>(0).unwrap();
    buf.write_u8(0).unwrap();
    buf.write_u32::<LittleEndian>(spec.function_flags).unwrap();
    if let Some(ro) = spec.rep_offset {
        buf.write_u16::<LittleEndian>(ro).unwrap();
    }
    spec.friendly_name.write(&mut buf).unwrap();
    buf
}

/// Builder for hermetic synthetic UE3 v893 `.upk` packages (uncompressed or compressed).
#[derive(Debug, Clone)]
pub struct SyntheticUpkBuilder {
    pub names: Vec<NameEntry>,
    pub imports: Vec<ObjectImport>,
    pub exports: Vec<(ObjectExport, Vec<u8>)>,
    pub folder_name: String,
    pub guid: [u8; 16],
    pub net_object_count: i32,
    pub compression_flags: u32,
    pub chunk_block_size: u32,
    pub package_flags: u32,
}

impl Default for SyntheticUpkBuilder {
    fn default() -> Self {
        Self {
            names: Vec::new(),
            imports: Vec::new(),
            exports: Vec::new(),
            folder_name: "None".to_string(),
            guid: [0x22; 16],
            net_object_count: 0,
            compression_flags: 0,
            chunk_block_size: 4096,
            package_flags: PKG_COOKED,
        }
    }
}

impl SyntheticUpkBuilder {
    /// Creates an empty synthetic UPK builder.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the `NameTable` entries from string slices (`flags = 0`).
    pub fn with_names(mut self, names: &[&str]) -> Self {
        self.names = names.iter().map(|n| NameEntry::new(*n, 0)).collect();
        self
    }

    /// Sets the `ImportTable` entries.
    pub fn with_imports(mut self, imports: Vec<ObjectImport>) -> Self {
        self.imports = imports;
        self
    }

    /// Appends an export entry and its raw serialized payload.
    pub fn add_export(&mut self, mut export: ObjectExport, payload: Vec<u8>) -> PackageIndex {
        if export.serial_size == 0 && !payload.is_empty() {
            export.serial_size = payload.len() as i32;
        }
        let idx = self.exports.len();
        self.exports.push((export, payload));
        PackageIndex::from_export_index(idx)
    }

    /// Configures compression flags (`COMPRESS_LZO`, `COMPRESS_ZLIB`, `COMPRESS_LZO_XOR`, or `0`).
    pub fn with_compression(mut self, compression_flags: u32) -> Self {
        self.compression_flags = compression_flags;
        if compression_flags != 0 {
            self.package_flags |= PKG_COMPRESSED;
        }
        self
    }

    /// Configures the package GUID.
    pub fn with_guid(mut self, guid: [u8; 16]) -> Self {
        self.guid = guid;
        self
    }

    /// Configures `Generations[0].net_object_count`.
    pub fn with_net_object_count(mut self, count: i32) -> Self {
        self.net_object_count = count;
        self
    }

    /// Configures `folder_name`.
    pub fn with_folder_name(mut self, folder_name: impl Into<String>) -> Self {
        self.folder_name = folder_name.into();
        self
    }

    /// Serializes the synthetic UPK package to an in-memory byte buffer.
    pub fn build_bytes(&self) -> Vec<u8> {
        let name_table = NameTable::new(self.names.clone());
        let import_table = ImportTable::new(self.imports.clone());
        let mut exports: Vec<ObjectExport> = self.exports.iter().map(|(e, _)| e.clone()).collect();

        let is_compressed = self.compression_flags != 0;
        let mut pkg_flags = self.package_flags;
        if is_compressed {
            pkg_flags |= PKG_COMPRESSED;
        }

        let mut summary = PackageSummary {
            tag: UPK_MAGIC,
            file_version: 893,
            licensee_version: 0,
            total_header_size: 0,
            folder_name: self.folder_name.clone(),
            package_flags: pkg_flags,
            name_count: name_table.len() as u32,
            name_offset: 0,
            export_count: exports.len() as u32,
            export_offset: 0,
            import_count: import_table.len() as u32,
            import_offset: 0,
            depends_offset: 0,
            import_export_guids_offset: 0,
            import_guids_count: 0,
            export_guids_count: 0,
            thumbnail_table_offset: 0,
            guid: self.guid,
            generations: vec![GenerationInfo {
                export_count: exports.len() as i32,
                name_count: name_table.len() as i32,
                net_object_count: self.net_object_count,
            }],
            engine_version: 10897,
            cooker_version: 393358,
            compression_flags: self.compression_flags,
            compressed_chunks: if is_compressed {
                vec![FCompressedChunk {
                    uncompressed_offset: 0,
                    uncompressed_size: 0,
                    compressed_offset: 0,
                    compressed_size: 0,
                }]
            } else {
                Vec::new()
            },
        };

        let mut hdr_probe = Vec::new();
        summary.write(&mut hdr_probe).unwrap();
        let hdr_len = hdr_probe.len() as u32;

        let mut table_probe = Vec::new();
        let name_off = 0usize;
        name_table.write(&mut table_probe).unwrap();
        let import_off = table_probe.len();
        import_table.write(&mut table_probe).unwrap();
        let export_off = table_probe.len();
        ExportTable::new(exports.clone())
            .write(&mut table_probe)
            .unwrap();

        let mut cur_payload_off = hdr_len as usize + table_probe.len();
        for (exp, (_, payload)) in exports.iter_mut().zip(self.exports.iter()) {
            if !payload.is_empty() {
                exp.serial_size = payload.len() as i32;
                exp.serial_offset = cur_payload_off as i32;
                cur_payload_off += payload.len();
            }
        }

        let mut body = Vec::new();
        name_table.write(&mut body).unwrap();
        import_table.write(&mut body).unwrap();
        ExportTable::new(exports).write(&mut body).unwrap();
        for (_, payload) in &self.exports {
            body.extend_from_slice(payload);
        }

        summary.name_offset = hdr_len + name_off as u32;
        summary.import_offset = hdr_len + import_off as u32;
        summary.export_offset = hdr_len + export_off as u32;

        if is_compressed {
            let mut chunk_bytes = Vec::new();
            let chunk_meta = write_compressed_chunk(
                &mut chunk_bytes,
                hdr_len,
                hdr_len,
                &body,
                self.chunk_block_size,
                self.compression_flags,
            )
            .unwrap();
            summary.total_header_size = hdr_len;
            summary.compressed_chunks = vec![chunk_meta];

            let mut out = Vec::new();
            summary.write(&mut out).unwrap();
            out.extend_from_slice(&chunk_bytes);
            out
        } else {
            summary.total_header_size = cur_payload_off as u32;
            let mut out = Vec::new();
            summary.write(&mut out).unwrap();
            out.extend_from_slice(&body);
            out
        }
    }

    /// Writes the built UPK bytes directly to `dest`.
    pub fn write_to_file(&self, dest: &Path) {
        fs::write(dest, self.build_bytes()).unwrap();
    }
}

/// Builds a multi-chunk compressed synthetic UPK returning `(package_bytes, virtual_uncompressed)`.
pub fn build_chunked_synthetic_upk(
    compression_flags: u32,
    chunk_payloads: &[Vec<u8>],
) -> (Vec<u8>, Vec<u8>) {
    let mut header_buf = Vec::new();
    let mut summary = PackageSummary {
        tag: UPK_MAGIC,
        file_version: 893,
        licensee_version: 0,
        total_header_size: 0,
        folder_name: "ChaosGame/CookedPCConsole".to_string(),
        package_flags: PKG_COOKED | PKG_COMPRESSED,
        name_count: 10,
        name_offset: 0,
        export_count: 5,
        export_offset: 0,
        import_count: 2,
        import_offset: 0,
        depends_offset: 0,
        import_export_guids_offset: 0,
        import_guids_count: 0,
        export_guids_count: 0,
        thumbnail_table_offset: 0,
        guid: [0x42; 16],
        generations: vec![GenerationInfo {
            export_count: 5,
            name_count: 10,
            net_object_count: 0,
        }],
        engine_version: 10897,
        cooker_version: 393358,
        compression_flags,
        compressed_chunks: Vec::new(),
    };

    summary.write(&mut header_buf).unwrap();
    let header_uncompressed_prefix_len = header_buf.len() as u32;

    let dummy_chunk = FCompressedChunk {
        uncompressed_offset: 0,
        uncompressed_size: 0,
        compressed_offset: 0,
        compressed_size: 0,
    };
    summary.compressed_chunks = vec![dummy_chunk; chunk_payloads.len()];
    header_buf.clear();
    summary.write(&mut header_buf).unwrap();

    let mut chunks = Vec::new();
    let mut compressed_chunks_buf = Vec::new();
    let mut current_uncompressed_offset = header_uncompressed_prefix_len;
    let mut current_comp_offset = header_buf.len() as u32;

    for payload in chunk_payloads {
        let chunk_meta = write_compressed_chunk(
            &mut compressed_chunks_buf,
            current_uncompressed_offset,
            current_comp_offset,
            payload,
            2048,
            compression_flags,
        )
        .unwrap();
        current_uncompressed_offset += payload.len() as u32;
        current_comp_offset += chunk_meta.compressed_size;
        chunks.push(chunk_meta);
    }

    summary.compressed_chunks = chunks;
    summary.total_header_size = current_uncompressed_offset;

    let mut package_buf = Vec::new();
    summary.write(&mut package_buf).unwrap();
    package_buf.extend_from_slice(&compressed_chunks_buf);

    let mut virtual_uncompressed = Vec::new();
    let first_uncomp_offset = summary.compressed_chunks[0].uncompressed_offset as usize;
    virtual_uncompressed.extend_from_slice(&package_buf[..first_uncomp_offset]);
    for payload in chunk_payloads {
        virtual_uncompressed.extend_from_slice(payload);
    }

    (package_buf, virtual_uncompressed)
}
