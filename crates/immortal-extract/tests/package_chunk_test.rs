// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Hermetic synthetic UPK package, compressed chunk, and object table resolution tests.

use std::io::Cursor;

use immortal_extract::synthetic_upk::{build_chunked_synthetic_upk, SyntheticUpkBuilder};
use immortal_extract::{
    FName, GenerationInfo, ObjectExport, ObjectImport, PackageIndex, PackageSummary, UpkPackage,
    COMPRESS_LZO, COMPRESS_ZLIB, PKG_COOKED, UPK_MAGIC,
};

#[test]
fn test_synthetic_upk_compressed_lzo() {
    let payload1 = b"Chunk 1: Synthetic Champion Mesh & Skeletal Animation Data".repeat(200);
    let payload2 = b"Chunk 2: Synthetic Texture LOD and Shader Microcode".repeat(300);

    let (package_data, expected_uncompressed) =
        build_chunked_synthetic_upk(COMPRESS_LZO, &[payload1.clone(), payload2.clone()]);

    let cursor = Cursor::new(package_data);
    let mut pkg = UpkPackage::open(cursor).expect("Failed to open synthetic UPK");

    assert_eq!(pkg.summary().tag, UPK_MAGIC);
    assert_eq!(pkg.summary().file_version, 893);
    assert_eq!(pkg.summary().folder_name, "ChaosGame/CookedPCConsole");
    assert!(pkg.summary().is_cooked());
    assert!(pkg.summary().is_compressed());
    assert_eq!(pkg.compressed_chunks().len(), 2);

    let decomp1 = pkg.decompress_chunk_at(0).unwrap();
    assert_eq!(decomp1, payload1);

    let decomp2 = pkg.decompress_chunk_at(1).unwrap();
    assert_eq!(decomp2, payload2);

    let full = pkg.decompress_all().unwrap();
    assert_eq!(full, expected_uncompressed);

    let header_slice = pkg.read_bytes(0, 50).unwrap();
    assert_eq!(header_slice, expected_uncompressed[0..50]);

    let chunk0_off = pkg.compressed_chunks()[0].uncompressed_offset as u64;
    let cross_offset = chunk0_off - 30;
    let cross_len = 100;
    let cross_slice = pkg.read_bytes(cross_offset, cross_len).unwrap();
    assert_eq!(
        cross_slice,
        expected_uncompressed[cross_offset as usize..(cross_offset as usize + cross_len)]
    );

    let offset = chunk0_off + 50;
    let read_len = 200;
    let slice = pkg.read_bytes(offset, read_len).unwrap();
    assert_eq!(
        slice,
        expected_uncompressed[offset as usize..(offset as usize + read_len)]
    );
}

#[test]
fn test_synthetic_upk_compressed_zlib() {
    let payload1 = b"Zlib Synthetic Audio Waveform & SoundCue Nodes".repeat(250);
    let payload2 = b"Zlib Synthetic Collision Mesh Hierarchy & Physics Body".repeat(150);

    let (package_data, expected_uncompressed) =
        build_chunked_synthetic_upk(COMPRESS_ZLIB, &[payload1.clone(), payload2.clone()]);

    let cursor = Cursor::new(package_data);
    let mut pkg = UpkPackage::open(cursor).expect("Failed to open synthetic Zlib UPK");

    assert_eq!(pkg.summary().tag, UPK_MAGIC);
    assert_eq!(pkg.summary().compression_flags, COMPRESS_ZLIB);

    let decomp1 = pkg.decompress_chunk_at(0).unwrap();
    assert_eq!(decomp1, payload1);

    let decomp2 = pkg.decompress_chunk_at(1).unwrap();
    assert_eq!(decomp2, payload2);

    let full = pkg.decompress_all().unwrap();
    assert_eq!(full, expected_uncompressed);
}

#[test]
fn test_synthetic_upk_uncompressed() {
    let summary = PackageSummary {
        tag: UPK_MAGIC,
        file_version: 893,
        licensee_version: 0,
        total_header_size: 512,
        folder_name: "ChaosGame/CookedPCConsole".to_string(),
        package_flags: PKG_COOKED,
        name_count: 5,
        name_offset: 100,
        export_count: 2,
        export_offset: 200,
        import_count: 1,
        import_offset: 300,
        depends_offset: 400,
        import_export_guids_offset: 500,
        import_guids_count: 0,
        export_guids_count: 0,
        thumbnail_table_offset: 0,
        guid: [0x55; 16],
        generations: vec![GenerationInfo {
            export_count: 2,
            name_count: 5,
            net_object_count: 0,
        }],
        engine_version: 10897,
        cooker_version: 393358,
        compression_flags: 0,
        compressed_chunks: Vec::new(),
    };

    let mut buf = Vec::new();
    summary.write(&mut buf).unwrap();
    let body = b"Direct uncompressed package body payload data".repeat(20);
    buf.extend_from_slice(&body);

    let cursor = Cursor::new(buf.clone());
    let mut pkg = UpkPackage::open(cursor).unwrap();

    assert!(!pkg.summary().is_compressed());
    let full = pkg.decompress_all().unwrap();
    assert_eq!(full, buf);

    let slice = pkg.read_bytes(10, 25).unwrap();
    assert_eq!(slice, buf[10..35]);
}

#[test]
fn test_synthetic_upk_object_tables_and_path_resolution() {
    let mut builder = SyntheticUpkBuilder::new()
        .with_names(&[
            "None",
            "Core",
            "Package",
            "Class",
            "ChaosGame",
            "Characters",
            "Fernando",
            "SkeletalMesh",
            "akbank",
        ])
        .with_imports(vec![
            ObjectImport {
                class_package: FName::new(1, 0),
                class_name: FName::new(2, 0),
                outer_index: PackageIndex::NULL,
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
                class_name: FName::new(3, 0),
                outer_index: PackageIndex::NULL,
                object_name: FName::new(8, 0),
            },
        ])
        .with_folder_name("ChaosGame/CookedPCConsole")
        .with_guid([0x33; 16]);

    let exp0_idx = builder.add_export(
        ObjectExport {
            class_index: PackageIndex::from_import_index(2),
            super_index: PackageIndex::NULL,
            outer_index: PackageIndex::from_import_index(1),
            object_name: FName::new(6, 0),
            archetype: PackageIndex::NULL,
            object_flags: 0x00070010,
            serial_size: 1024,
            serial_offset: 2048,
            export_flags: 0,
            generation_net_object_count: vec![],
            guid: [0x11; 16],
            package_flags: 0,
        },
        Vec::new(),
    );
    builder.add_export(
        ObjectExport {
            class_index: PackageIndex::from_import_index(2),
            super_index: PackageIndex::NULL,
            outer_index: exp0_idx,
            object_name: FName::new(7, 0),
            archetype: PackageIndex::NULL,
            object_flags: 0x00070010,
            serial_size: 2048,
            serial_offset: 3072,
            export_flags: 0,
            generation_net_object_count: vec![],
            guid: [0x22; 16],
            package_flags: 0,
        },
        Vec::new(),
    );

    let pkg_buf = builder.build_bytes();
    let mut pkg = UpkPackage::open(Cursor::new(pkg_buf)).expect("Open synthetic package failed");

    let (read_names, read_imports, read_exports) = pkg
        .read_tables()
        .expect("Reading tables from synthetic package failed");

    assert_eq!(read_names.len(), builder.names.len());
    assert_eq!(read_imports.len(), builder.imports.len());
    assert_eq!(read_exports.len(), builder.exports.len());

    let path_exp0 = pkg.resolve_full_path(
        &read_names,
        &read_imports,
        &read_exports,
        PackageIndex::from_export_index(0),
    );
    assert_eq!(path_exp0, "ChaosGame.Characters.Fernando");

    let path_exp1 = pkg.resolve_full_path(
        &read_names,
        &read_imports,
        &read_exports,
        PackageIndex::from_export_index(1),
    );
    assert_eq!(path_exp1, "ChaosGame.Characters.Fernando.SkeletalMesh");

    assert_eq!(
        pkg.resolve_full_path(
            &read_names,
            &read_imports,
            &read_exports,
            PackageIndex::NULL
        ),
        "None"
    );

    let exp0 = read_exports.get(0).unwrap();
    let class_name = exp0
        .resolve_class_name(&read_names, &read_imports, &read_exports)
        .unwrap();
    assert_eq!(class_name, "akbank");
}
