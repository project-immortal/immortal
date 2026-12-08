// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Hermetic synthetic pipeline tests for TFC/DDS, Wwise AKPK/WAV, glTF mesh, and weapon extraction.

use std::io::Cursor;

use immortal_extract::synthetic_upk::SyntheticUpkBuilder;
use immortal_extract::{
    convert_coord_ue3_to_gltf, convert_wem_to_wav, create_bkhd, export_dds,
    export_skeletal_mesh_to_gltf, export_to_wav, export_weapon_skeletal_mesh,
    export_weapon_static_mesh, extract_weapon_texture, get_weapon_mapping, inspect_weapon_package,
    parse_bkhd, parse_wav, write_tfc_chunk, FByteBulkData, FMeshBone, FName, FSkeletalMeshLODModel,
    FTexture2DMipMap, GPUSkinVertex, ObjectExport, ObjectImport, PackageIndex, PckArchive,
    RefSkeleton, TextureFormat, TfcResolver, UpkPackage, WavSpec, WeaponExtractionPipeline,
    BULKDATA_COMPRESSED_LZO, BULKDATA_COMPRESSED_ZLIB, BULKDATA_STORE_IN_SEPARATE_FILE,
    CHAMPION_FERNANDO, COMPRESS_LZO, COMPRESS_ZLIB, DEVICE_FERNANDO_FLAME_LANCE,
};

#[test]
fn test_integration_synthetic_tfc_and_dds_pipeline() {
    let temp_dir = std::env::temp_dir().join(format!("immortal_test_tfc_{}", std::process::id()));
    let cooked_dir = temp_dir.join("ChaosGame").join("CookedPCConsole");
    std::fs::create_dir_all(&cooked_dir).expect("Failed to create cooked directory");

    let tfc_file_path = cooked_dir.join("CharNormals0.tfc");
    let mut tfc_file = std::fs::File::create(&tfc_file_path).expect("Failed to create TFC file");

    let dxt1_pixels = vec![0x55u8; 1024];
    let (offset_mip0, size_mip0) =
        write_tfc_chunk(&mut tfc_file, &dxt1_pixels, Some(COMPRESS_LZO)).unwrap();

    let dxt5_pixels = vec![0xAAu8; 2048];
    let (offset_mip1, size_mip1) =
        write_tfc_chunk(&mut tfc_file, &dxt5_pixels, Some(COMPRESS_ZLIB)).unwrap();

    let bc7_pixels = vec![0x77u8; 4096];
    let (offset_mip2, size_mip2) = write_tfc_chunk(&mut tfc_file, &bc7_pixels, None).unwrap();
    drop(tfc_file);

    let resolver = TfcResolver::new(&temp_dir);
    let resolved_path = resolver.resolve_tfc_path("CharNormals0");
    assert_eq!(resolved_path, tfc_file_path);

    let mip0 = FTexture2DMipMap {
        bulk_data: FByteBulkData {
            bulk_data_flags: BULKDATA_STORE_IN_SEPARATE_FILE | BULKDATA_COMPRESSED_LZO,
            element_count: dxt1_pixels.len() as u32,
            size_on_disk: size_mip0,
            offset_in_file: offset_mip0 as i64,
        },
        size_x: 64,
        size_y: 64,
        inline_data: None,
    };
    let extracted_mip0 = resolver
        .extract_mip_from_tfc("CharNormals0", &mip0)
        .unwrap();
    assert_eq!(extracted_mip0, dxt1_pixels);
    let dds0 = export_dds(64, 64, TextureFormat::Dxt1, &extracted_mip0);
    assert_eq!(&dds0[0..4], b"DDS ");
    assert_eq!(dds0.len(), 128 + dxt1_pixels.len());

    let mip1 = FTexture2DMipMap {
        bulk_data: FByteBulkData {
            bulk_data_flags: BULKDATA_STORE_IN_SEPARATE_FILE | BULKDATA_COMPRESSED_ZLIB,
            element_count: dxt5_pixels.len() as u32,
            size_on_disk: size_mip1,
            offset_in_file: offset_mip1 as i64,
        },
        size_x: 64,
        size_y: 64,
        inline_data: None,
    };
    let extracted_mip1 = resolver
        .extract_mip_from_tfc("CharNormals0", &mip1)
        .unwrap();
    assert_eq!(extracted_mip1, dxt5_pixels);
    let dds1 = export_dds(64, 64, TextureFormat::Dxt5, &extracted_mip1);
    assert_eq!(&dds1[0..4], b"DDS ");
    assert_eq!(dds1.len(), 128 + dxt5_pixels.len());

    let mip2 = FTexture2DMipMap {
        bulk_data: FByteBulkData {
            bulk_data_flags: BULKDATA_STORE_IN_SEPARATE_FILE,
            element_count: bc7_pixels.len() as u32,
            size_on_disk: size_mip2,
            offset_in_file: offset_mip2 as i64,
        },
        size_x: 128,
        size_y: 64,
        inline_data: None,
    };
    let extracted_mip2 = resolver
        .extract_mip_from_tfc("CharNormals0", &mip2)
        .unwrap();
    assert_eq!(extracted_mip2, bc7_pixels);
    let dds2 = export_dds(128, 64, TextureFormat::Bc7, &extracted_mip2);
    assert_eq!(&dds2[0..4], b"DDS ");
    assert_eq!(&dds2[84..88], b"DX10");
    assert_eq!(dds2.len(), 148 + bc7_pixels.len());

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[test]
fn test_integration_synthetic_akpk_soundbank_and_wav_pipeline() {
    let mut pck_stream = Cursor::new(Vec::new());
    let bank_payload = create_bkhd(120, 133742, b"PaladinsWwiseBankData");
    let raw_pcm_stream = [0x34, 0x12].repeat(500);
    let wav_stream = export_to_wav(&WavSpec::pcm(44100, 2, 16), &[0x77; 400]);

    PckArchive::write(
        &mut pck_stream,
        1,
        &[(133742, &bank_payload)],
        &[(9001, &raw_pcm_stream), (9002, &wav_stream)],
    )
    .expect("Failed to write synthetic PCK");

    pck_stream.set_position(0);
    let archive = PckArchive::read(&mut pck_stream).expect("Failed to parse PCK archive");

    assert_eq!(archive.soundbanks.len(), 1);
    assert_eq!(archive.streams.len(), 2);

    let bkhd_entry = archive
        .get_soundbank(133742)
        .expect("Soundbank 133742 not found");
    let extracted_bank = archive.extract_entry(&mut pck_stream, bkhd_entry).unwrap();
    let bkhd_header = parse_bkhd(&extracted_bank).unwrap();
    assert_eq!(bkhd_header.soundbank_id, 133742);
    assert_eq!(bkhd_header.generator_version, 120);

    let stream1_entry = archive
        .find_entry("9001.wem")
        .expect("Stream 9001 not found");
    let extracted_stream1 = archive
        .extract_entry(&mut pck_stream, stream1_entry)
        .unwrap();
    let wav1 = convert_wem_to_wav(&extracted_stream1, Some(WavSpec::pcm(48000, 1, 16))).unwrap();
    let (spec1, samples1) = parse_wav(&wav1).unwrap();
    assert_eq!(spec1.sample_rate, 48000);
    assert_eq!(spec1.num_channels, 1);
    assert_eq!(samples1, raw_pcm_stream.as_slice());

    let stream2_entry = archive.find_entry("9002").expect("Stream 9002 not found");
    let extracted_stream2 = archive
        .extract_entry(&mut pck_stream, stream2_entry)
        .unwrap();
    let wav2 = convert_wem_to_wav(&extracted_stream2, None).unwrap();
    let (spec2, samples2) = parse_wav(&wav2).unwrap();
    assert_eq!(spec2.sample_rate, 44100);
    assert_eq!(spec2.num_channels, 2);
    assert_eq!(samples2, &[0x77; 400]);
}

#[test]
fn test_integration_synthetic_skeletal_mesh_to_gltf_pipeline() {
    let skeleton = RefSkeleton::new(vec![
        FMeshBone {
            name: "Root".to_string(),
            parent_index: -1,
            position: [0.0, 0.0, 0.0],
            orientation: [0.0, 0.0, 0.0, 1.0],
            num_children: 1,
            flags: 0,
        },
        FMeshBone {
            name: "Pelvis".to_string(),
            parent_index: 0,
            position: [0.0, 0.0, 50.0],
            orientation: [0.0, 0.0, 0.0, 1.0],
            num_children: 1,
            flags: 0,
        },
        FMeshBone {
            name: "Spine".to_string(),
            parent_index: 1,
            position: [0.0, 0.0, 40.0],
            orientation: [0.0, 0.0, 0.0, 1.0],
            num_children: 0,
            flags: 0,
        },
    ]);

    let vertices = vec![
        GPUSkinVertex {
            position: [-10.0, 0.0, 50.0],
            normal: [0.0, 1.0, 0.0],
            tangent: [1.0, 0.0, 0.0, 1.0],
            tex_coord_0: [0.0, 1.0],
            joints_0: [1, 0, 0, 0],
            weights_0: [1.0, 0.0, 0.0, 0.0],
        },
        GPUSkinVertex {
            position: [10.0, 0.0, 50.0],
            normal: [0.0, 1.0, 0.0],
            tangent: [1.0, 0.0, 0.0, 1.0],
            tex_coord_0: [1.0, 1.0],
            joints_0: [1, 0, 0, 0],
            weights_0: [1.0, 0.0, 0.0, 0.0],
        },
        GPUSkinVertex {
            position: [0.0, 0.0, 90.0],
            normal: [0.0, 1.0, 0.0],
            tangent: [1.0, 0.0, 0.0, 1.0],
            tex_coord_0: [0.5, 0.0],
            joints_0: [2, 1, 0, 0],
            weights_0: [0.75, 0.25, 0.0, 0.0],
        },
    ];
    let indices = vec![0, 1, 2];
    let lod_model = FSkeletalMeshLODModel { vertices, indices };

    let export = export_skeletal_mesh_to_gltf(&lod_model, Some(&skeleton), "character.bin")
        .expect("Failed to export glTF");

    let root: serde_json::Value = serde_json::from_str(&export.gltf_json).unwrap();
    assert_eq!(root["asset"]["version"], "2.0");
    assert_eq!(root["buffers"][0]["uri"], "character.bin");
    assert_eq!(root["nodes"].as_array().unwrap().len(), 4);
    assert_eq!(root["skins"].as_array().unwrap().len(), 1);

    let converted_pos0 = convert_coord_ue3_to_gltf([-10.0, 0.0, 50.0]);
    assert_eq!(converted_pos0, [-10.0, 50.0, 0.0]);

    let temp_dir = std::env::temp_dir().join(format!("immortal_gltf_test_{}", std::process::id()));
    std::fs::create_dir_all(&temp_dir).unwrap();
    let (gltf_path, bin_path) = export.save_to_dir(&temp_dir, "character").unwrap();

    assert!(gltf_path.exists());
    assert!(bin_path.exists());
    assert_eq!(
        std::fs::metadata(&bin_path).unwrap().len(),
        export.bin_data.len() as u64
    );

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[test]
fn test_integration_synthetic_weapon_package_and_gltf_pipeline() {
    let mapping = get_weapon_mapping(DEVICE_FERNANDO_FLAME_LANCE)
        .expect("Mapping for DEVICE_FERNANDO_FLAME_LANCE must exist");
    assert_eq!(mapping.device_id, 10774);
    assert_eq!(mapping.champion_id, CHAMPION_FERNANDO);
    assert_eq!(mapping.device_name, "Flame Lance");
    assert_eq!(mapping.champion_name, "Fernando");

    let mut builder = SyntheticUpkBuilder::new()
        .with_names(&[
            "None",
            "Core",
            "Class",
            "SkeletalMesh",
            "StaticMesh",
            "Texture2D",
            "skl_wep_fernando_skin11a_1p",
            "skl_wep_fernando_skin11a_3p",
            "sm_fernando_skin11a_aresshield_center",
            "t_pc_fernando_arms_skin00a_dif",
        ])
        .with_imports(vec![
            ObjectImport {
                class_package: FName::new(1, 0),
                class_name: FName::new(2, 0),
                outer_index: PackageIndex::NULL,
                object_name: FName::new(3, 0),
            },
            ObjectImport {
                class_package: FName::new(1, 0),
                class_name: FName::new(2, 0),
                outer_index: PackageIndex::NULL,
                object_name: FName::new(4, 0),
            },
            ObjectImport {
                class_package: FName::new(1, 0),
                class_name: FName::new(2, 0),
                outer_index: PackageIndex::NULL,
                object_name: FName::new(5, 0),
            },
        ])
        .with_folder_name("ChaosGame/CookedPCConsole")
        .with_guid([0x77; 16]);

    let make_meta = |imp: usize, name_idx: i32, size: i32, off: i32, g: u8| ObjectExport {
        class_index: PackageIndex::from_import_index(imp),
        super_index: PackageIndex::NULL,
        outer_index: PackageIndex::NULL,
        object_name: FName::new(name_idx, 0),
        archetype: PackageIndex::NULL,
        object_flags: 0x00070010,
        serial_size: size,
        serial_offset: off,
        export_flags: 0,
        generation_net_object_count: vec![],
        guid: [g; 16],
        package_flags: 0,
    };

    builder.add_export(make_meta(0, 6, 442925, 1000, 0x10), Vec::new());
    builder.add_export(make_meta(0, 7, 890820, 500000, 0x20), Vec::new());
    builder.add_export(make_meta(1, 8, 9809, 1400000, 0x30), Vec::new());
    builder.add_export(make_meta(2, 9, 3420, 1500000, 0x40), Vec::new());

    let mut pkg = UpkPackage::open(Cursor::new(builder.build_bytes()))
        .expect("Open synthetic weapon UPK failed");
    let inventory = inspect_weapon_package(&mut pkg, DEVICE_FERNANDO_FLAME_LANCE)
        .expect("Inspect weapon package failed");

    assert_eq!(inventory.device_id, 10774);
    assert_eq!(inventory.champion_id, 1026);
    assert_eq!(inventory.skeletal_meshes.len(), 2);
    assert_eq!(inventory.static_meshes.len(), 1);
    assert_eq!(inventory.textures.len(), 1);

    assert_eq!(
        inventory.find_skeletal_mesh("1p").unwrap().object_name,
        "skl_wep_fernando_skin11a_1p"
    );
    assert_eq!(
        inventory.find_static_mesh("shield").unwrap().object_name,
        "sm_fernando_skin11a_aresshield_center"
    );

    let vertices = vec![
        GPUSkinVertex {
            position: [0.0, 0.0, 0.0],
            normal: [0.0, 1.0, 0.0],
            tangent: [1.0, 0.0, 0.0, 1.0],
            tex_coord_0: [0.0, 0.0],
            joints_0: [0, 0, 0, 0],
            weights_0: [1.0, 0.0, 0.0, 0.0],
        },
        GPUSkinVertex {
            position: [10.0, 0.0, 0.0],
            normal: [0.0, 1.0, 0.0],
            tangent: [1.0, 0.0, 0.0, 1.0],
            tex_coord_0: [1.0, 0.0],
            joints_0: [0, 0, 0, 0],
            weights_0: [1.0, 0.0, 0.0, 0.0],
        },
        GPUSkinVertex {
            position: [0.0, 10.0, 0.0],
            normal: [0.0, 1.0, 0.0],
            tangent: [1.0, 0.0, 0.0, 1.0],
            tex_coord_0: [0.0, 1.0],
            joints_0: [0, 0, 0, 0],
            weights_0: [1.0, 0.0, 0.0, 0.0],
        },
    ];
    let indices = vec![0, 1, 2];

    let static_export = export_weapon_static_mesh(&vertices, &indices, "flame_lance.bin")
        .expect("Export static weapon mesh failed");
    let json_val: serde_json::Value =
        serde_json::from_str(&static_export.gltf_json).expect("Invalid glTF JSON");
    assert_eq!(json_val["asset"]["version"], "2.0");
    assert_eq!(json_val["buffers"][0]["uri"], "flame_lance.bin");

    let skeleton = RefSkeleton::new(vec![FMeshBone {
        name: "Lance_Root".to_string(),
        parent_index: -1,
        position: [0.0, 0.0, 0.0],
        orientation: [0.0, 0.0, 0.0, 1.0],
        num_children: 0,
        flags: 0,
    }]);
    let lod_model = FSkeletalMeshLODModel { vertices, indices };
    let skel_export =
        export_weapon_skeletal_mesh(&lod_model, Some(&skeleton), "flame_lance_skel.bin")
            .expect("Export skeletal weapon mesh failed");
    assert!(!skel_export.bin_data.is_empty());

    let temp_dir =
        std::env::temp_dir().join(format!("immortal_weapon_test_{}", std::process::id()));
    std::fs::create_dir_all(&temp_dir).unwrap();
    let tfc_file_path = temp_dir.join("CharNormals0.tfc");
    let mut tfc_file = std::fs::File::create(&tfc_file_path).unwrap();
    let raw_mip_bytes = vec![0x33u8; 512];
    let (offset_mip, size_mip) = write_tfc_chunk(&mut tfc_file, &raw_mip_bytes, None).unwrap();
    drop(tfc_file);

    let pipeline = WeaponExtractionPipeline::new(&temp_dir);
    assert_eq!(pipeline.cooked_dir(), temp_dir.as_path());
    let mip = FTexture2DMipMap {
        bulk_data: FByteBulkData {
            bulk_data_flags: BULKDATA_STORE_IN_SEPARATE_FILE,
            element_count: 512,
            size_on_disk: size_mip,
            offset_in_file: offset_mip as i64,
        },
        size_x: 32,
        size_y: 32,
        inline_data: None,
    };
    let dds_data = extract_weapon_texture(
        pipeline.tfc_resolver(),
        "CharNormals0",
        &mip,
        TextureFormat::Dxt1,
    )
    .unwrap();
    assert_eq!(&dds_data[0..4], b"DDS ");
    assert_eq!(dds_data.len(), 128 + 512);

    let _ = std::fs::remove_dir_all(&temp_dir);
}
