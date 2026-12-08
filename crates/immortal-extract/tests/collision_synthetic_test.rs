// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Hermetic synthetic UPK collision extraction and SAT query tests.

use std::io::Cursor;

use byteorder::{LittleEndian, WriteBytesExt};
use immortal_extract::synthetic_upk::{write_fname, SyntheticUpkBuilder};
use immortal_extract::{
    extract_package_collision, FName, ObjectExport, ObjectImport, PackageIndex, UpkPackage,
};

#[test]
fn test_integration_synthetic_upk_collision_extraction() {
    let mut ce = Vec::new();
    write_fname(&mut ce, 9);
    write_fname(&mut ce, 8);
    ce.write_u32::<LittleEndian>(4 + 8 * 12).unwrap();
    ce.write_u32::<LittleEndian>(0).unwrap();
    ce.write_u32::<LittleEndian>(8).unwrap();
    for v in [
        [10.0f32, -10.0, 0.0],
        [20.0, -10.0, 0.0],
        [20.0, 10.0, 0.0],
        [10.0, 10.0, 0.0],
        [10.0, -10.0, 50.0],
        [20.0, -10.0, 50.0],
        [20.0, 10.0, 50.0],
        [10.0, 10.0, 50.0],
    ] {
        for c in v {
            ce.write_f32::<LittleEndian>(c).unwrap();
        }
    }
    write_fname(&mut ce, 10);
    write_fname(&mut ce, 8);
    ce.write_u32::<LittleEndian>(4 + 6 * 16).unwrap();
    ce.write_u32::<LittleEndian>(0).unwrap();
    ce.write_u32::<LittleEndian>(6).unwrap();
    for p in [
        [20.0f32, 1.0, 0.0, 0.0],
        [-10.0, -1.0, 0.0, 0.0],
        [10.0, 0.0, 1.0, 0.0],
        [10.0, 0.0, -1.0, 0.0],
        [50.0, 0.0, 0.0, 1.0],
        [0.0, 0.0, 0.0, -1.0],
    ] {
        for c in p {
            ce.write_f32::<LittleEndian>(c).unwrap();
        }
    }
    write_fname(&mut ce, 11);
    write_fname(&mut ce, 5);
    ce.write_u32::<LittleEndian>(25).unwrap();
    ce.write_u32::<LittleEndian>(0).unwrap();
    write_fname(&mut ce, 12);
    for c in [10.0f32, -10.0, 0.0, 20.0, 10.0, 50.0] {
        ce.write_f32::<LittleEndian>(c).unwrap();
    }
    ce.write_u8(1).unwrap();
    write_fname(&mut ce, 0);

    let mut agg = Vec::new();
    write_fname(&mut agg, 7);
    write_fname(&mut agg, 8);
    agg.write_u32::<LittleEndian>(4 + ce.len() as u32).unwrap();
    agg.write_u32::<LittleEndian>(0).unwrap();
    agg.write_u32::<LittleEndian>(1).unwrap();
    agg.extend_from_slice(&ce);
    write_fname(&mut agg, 0);

    let mut export_payload = Vec::new();
    export_payload.write_i32::<LittleEndian>(0).unwrap();
    export_payload.write_i32::<LittleEndian>(1).unwrap();
    write_fname(&mut export_payload, 4);
    write_fname(&mut export_payload, 5);
    export_payload
        .write_u32::<LittleEndian>(agg.len() as u32)
        .unwrap();
    export_payload.write_u32::<LittleEndian>(0).unwrap();
    write_fname(&mut export_payload, 6);
    export_payload.extend_from_slice(&agg);
    write_fname(&mut export_payload, 0);

    let mut builder = SyntheticUpkBuilder::new()
        .with_names(&[
            "None",
            "Core",
            "Class",
            "BrushComponent",
            "BrushAggGeom",
            "StructProperty",
            "KAggregateGeom",
            "ConvexElems",
            "ArrayProperty",
            "VertexData",
            "FacePlaneData",
            "ElemBox",
            "Box",
            "BrushComponent_0",
        ])
        .with_imports(vec![ObjectImport {
            class_package: FName::new(1, 0),
            class_name: FName::new(2, 0),
            outer_index: PackageIndex::NULL,
            object_name: FName::new(3, 0),
        }])
        .with_folder_name("ChaosGame/CookedPCConsole")
        .with_guid([0x66; 16]);

    builder.add_export(
        ObjectExport {
            class_index: PackageIndex::from_import_index(0),
            super_index: PackageIndex::NULL,
            outer_index: PackageIndex::NULL,
            object_name: FName::new(13, 0),
            archetype: PackageIndex::NULL,
            object_flags: 0x00070000,
            serial_size: export_payload.len() as i32,
            serial_offset: 0,
            export_flags: 0,
            generation_net_object_count: vec![],
            guid: [0x55; 16],
            package_flags: 0,
        },
        export_payload,
    );

    let mut pkg = UpkPackage::open(Cursor::new(builder.build_bytes())).unwrap();
    let extracted = extract_package_collision(&mut pkg).unwrap();
    assert_eq!(extracted.len(), 1);
    assert_eq!(extracted[0].object_name, "BrushComponent_0");
    assert!(extracted[0].geometry.validate_closure(1e-4));
    assert!(extracted[0]
        .geometry
        .contains_point([15.0, 0.0, 25.0], 1e-4));
    let hit = extracted[0]
        .geometry
        .raycast([100.0, 0.0, 25.0], [-1.0, 0.0, 0.0], 200.0)
        .unwrap();
    assert!((hit.point[0] - 20.0).abs() < 1e-4);
}
