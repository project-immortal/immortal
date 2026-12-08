// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Optional local Paladins UPK parity probes gated on `IMMORTAL_UPK_DIR`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use immortal_extract::{
    extract_package_collision, inspect_weapon_package, NetCacheRegistry, NetFieldKind,
    PackageIndex, PackageMapManifest, PropertyClass, UpkPackage, COMPRESS_LZO, COMPRESS_LZO_XOR,
    DEVICE_FERNANDO_FLAME_LANCE, MINIMAL_SHOOTING_RANGE_PACKAGES, UPK_MAGIC,
};

fn upk_dir() -> PathBuf {
    PathBuf::from(
        std::env::var("IMMORTAL_UPK_DIR")
            .expect("IMMORTAL_UPK_DIR must point to CookedPCConsole directory"),
    )
}

fn count_classes_and_check_unknowns(
    pkg: &mut UpkPackage<std::io::BufReader<std::fs::File>>,
) -> BTreeMap<String, usize> {
    let (names, imports, exports) = pkg.read_tables().expect("read_tables failed");
    assert_eq!(names.len(), pkg.summary().name_count as usize);
    assert_eq!(imports.len(), pkg.summary().import_count as usize);
    assert_eq!(exports.len(), pkg.summary().export_count as usize);

    let mut counts = BTreeMap::new();
    for (i, exp) in exports.entries().iter().enumerate() {
        let full = pkg.resolve_full_path(
            &names,
            &imports,
            &exports,
            PackageIndex::from_export_index(i),
        );
        assert!(
            !full.contains("UnknownExport_"),
            "Found UnknownExport_ at export #{i}: {full}"
        );
        if let Some(cls) = exp.resolve_class_name(&names, &imports, &exports) {
            *counts.entry(cls.to_ascii_lowercase()).or_insert(0) += 1;
        }
    }
    counts
}

#[test]
#[ignore = "requires local Paladins UPKs via IMMORTAL_UPK_DIR"]
fn test_probe_paladins_real_game_upk_if_present() {
    let base = upk_dir();
    let candidate_paths = [
        base.join("FERNANDO_ASSETS_SF.upk"),
        base.join("Fernando.upk"),
    ];
    let path = candidate_paths
        .iter()
        .find(|p| p.exists())
        .unwrap_or_else(|| panic!("No Fernando UPK found in {}", base.display()));

    let mut pkg = UpkPackage::open_file(path)
        .expect("Failed to parse real Paladins CookedPCConsole package header");

    assert_eq!(pkg.summary().tag, UPK_MAGIC);
    assert!(pkg.summary().file_version >= 860);
    assert!(pkg.summary().is_cooked());
    assert!(pkg.summary().is_compressed());
    assert_eq!(pkg.summary().compression_flags, COMPRESS_LZO);
    assert!(!pkg.compressed_chunks().is_empty());

    let chunk0 = pkg
        .decompress_chunk_at(0)
        .expect("Failed to decompress chunk 0 with LZO");
    assert_eq!(
        chunk0.len(),
        pkg.compressed_chunks()[0].uncompressed_size as usize
    );

    let (name_table, import_table, export_table) = pkg
        .read_tables()
        .expect("Failed to read package object tables");
    assert_eq!(name_table.len(), pkg.summary().name_count as usize);
    assert_eq!(import_table.len(), pkg.summary().import_count as usize);
    assert_eq!(export_table.len(), pkg.summary().export_count as usize);

    if path
        .file_name()
        .and_then(|s| s.to_str())
        .is_some_and(|n| n == "FERNANDO_ASSETS_SF.upk")
    {
        let export0 = export_table.get(0).expect("Export 0 must exist");
        assert_eq!(
            export0.resolve_object_name(&name_table).unwrap(),
            "wwb_pc_knight"
        );
        let class_name = export0
            .resolve_class_name(&name_table, &import_table, &export_table)
            .unwrap();
        assert_eq!(class_name.to_lowercase(), "akbank");
    }
}

#[test]
#[ignore = "requires local Paladins UPKs via IMMORTAL_UPK_DIR"]
fn test_probe_paladins_real_weapon_package_if_present() {
    let weapon_path = upk_dir().join("DEVICE10774_ASSETS_SF.upk");
    assert!(weapon_path.exists(), "Missing {}", weapon_path.display());

    let mut pkg =
        UpkPackage::open_file(&weapon_path).expect("Failed to open real Paladins weapon package");

    assert_eq!(pkg.summary().tag, UPK_MAGIC);
    assert_eq!(pkg.summary().file_version, 893);
    assert!(pkg.summary().is_cooked());
    assert!(pkg.summary().is_compressed());

    let inventory = inspect_weapon_package(&mut pkg, DEVICE_FERNANDO_FLAME_LANCE)
        .expect("Failed to inspect weapon package assets");

    assert_eq!(inventory.device_id, 10774);
    assert_eq!(inventory.champion_id, 1026);
    assert_eq!(inventory.skeletal_meshes.len(), 20);
    assert_eq!(inventory.static_meshes.len(), 38);
    assert_eq!(inventory.textures.len(), 172);

    assert_eq!(
        inventory.find_skeletal_mesh("1p").unwrap().object_name,
        "skl_wep_lance_skin03a_1p"
    );
    assert!(inventory.find_skeletal_mesh("skin11a_1p").is_some());
    assert_eq!(
        inventory.find_skeletal_mesh("3p").unwrap().object_name,
        "skl_wep_lance_skin03a_3p"
    );
    assert!(inventory.find_static_mesh("shield").is_some());

    let (names, imports, exports) = pkg.read_tables().unwrap();
    for i in 0..exports.len() {
        let full = pkg.resolve_full_path(
            &names,
            &imports,
            &exports,
            PackageIndex::from_export_index(i),
        );
        assert!(
            !full.contains("UnknownExport_"),
            "Unexpected UnknownExport_ in DEVICE10774_ASSETS_SF.upk at #{i}: {full}"
        );
    }
}

#[test]
#[ignore = "requires local Paladins UPKs via IMMORTAL_UPK_DIR"]
fn test_probe_paladins_real_fernando_and_map_collision_upks_if_present() {
    let base = upk_dir();
    assert!(base.exists(), "Missing {}", base.display());

    let fernando_path = base.join("FERNANDO_ASSETS_SF.upk");
    if fernando_path.exists() {
        let mut pkg = UpkPackage::open_file(&fernando_path).unwrap();
        let counts = count_classes_and_check_unknowns(&mut pkg);
        assert_eq!(counts.get("skeletalmesh").copied().unwrap_or(0), 35);
        assert_eq!(counts.get("staticmesh").copied().unwrap_or(0), 93);
        assert_eq!(counts.get("texture2d").copied().unwrap_or(0), 374);
        assert_eq!(counts.get("rb_bodysetup").copied().unwrap_or(0), 36);

        let col = extract_package_collision(&mut pkg).unwrap();
        assert_eq!(col.len(), 36);
        for item in &col {
            assert!(
                item.geometry.validate_closure(0.1),
                "RB_BodySetup {} failed hull closure",
                item.full_path
            );
        }
    }

    let map_expectations = [
        ("Shootingrange_Collision.upk", 90usize, 0usize),
        ("SG_JaguarFalls_Rework_P.upk", 71usize, 7usize),
        ("SG_StoneKeep_P.upk", 62usize, 6usize),
    ];

    for (filename, expected_brushes, expected_bodies) in map_expectations {
        let path = base.join(filename);
        if !path.exists() {
            continue;
        }
        let mut pkg = UpkPackage::open_file(&path).unwrap();
        let counts = count_classes_and_check_unknowns(&mut pkg);
        assert_eq!(
            counts.get("brushcomponent").copied().unwrap_or(0),
            expected_brushes
        );
        assert_eq!(
            counts.get("rb_bodysetup").copied().unwrap_or(0),
            expected_bodies
        );

        let collisions = extract_package_collision(&mut pkg).unwrap();
        assert_eq!(collisions.len(), expected_brushes + expected_bodies);

        let mut total_hulls = 0usize;
        for entry in &collisions {
            assert!(entry.geometry.validate_closure(0.1));
            total_hulls += entry.geometry.convex_hulls.len();
        }
        assert!(total_hulls > 0);

        if filename == "SG_StoneKeep_P.upk" {
            let sample = collisions
                .iter()
                .flat_map(|c| c.geometry.convex_hulls.iter())
                .find(|h| !h.plane_equations.is_empty() && h.aabb_max[0] > h.aabb_min[0] + 1.0)
                .expect("SG_StoneKeep_P must contain a non-degenerate convex hull");

            let center = [
                0.5 * (sample.aabb_min[0] + sample.aabb_max[0]),
                0.5 * (sample.aabb_min[1] + sample.aabb_max[1]),
                0.5 * (sample.aabb_min[2] + sample.aabb_max[2]),
            ];
            let ray_origin = [sample.aabb_max[0] + 100.0, center[1], center[2]];
            let hit = sample
                .raycast(ray_origin, [-1.0, 0.0, 0.0], 500.0)
                .expect("Raycast toward StoneKeep hull +X face must hit");
            assert!((hit.point[0] - sample.aabb_max[0]).abs() <= 0.1);
        }
    }
}

#[test]
#[ignore = "requires local Paladins UPKs via IMMORTAL_UPK_DIR"]
fn test_paladins_real_upk_netcache_and_manifest_parity_if_present() {
    let cooked_dir = upk_dir();
    let ordered_paths: Vec<_> = MINIMAL_SHOOTING_RANGE_PACKAGES
        .iter()
        .map(|stem| Path::new(&cooked_dir).join(format!("{stem}.upk")))
        .filter(|p| p.exists())
        .collect();

    let manifest = PackageMapManifest::from_package_paths(&ordered_paths)
        .expect("Failed to build PackageMapManifest from real UPKs");

    assert_eq!(manifest.get("Core").unwrap().object_base, 0);
    assert_eq!(manifest.get("Core").unwrap().object_count, 1562);
    assert_eq!(manifest.get("Engine").unwrap().object_base, 1562);
    assert_eq!(manifest.get("Engine").unwrap().object_count, 35793);
    assert_eq!(manifest.get("TgGame").unwrap().object_count, 66967);
    assert_eq!(manifest.get("Shootingrange_P").unwrap().object_count, 1038);

    let mut registry = NetCacheRegistry::with_manifest(manifest);
    for path in &ordered_paths {
        let stats = registry.load_package_file(path).unwrap();
        assert_eq!(stats.properties_failed, 0);
        assert_eq!(stats.functions_failed, 0);

        match stats.package_name.as_str() {
            "Core" => {
                assert_eq!(stats.compression_flags, COMPRESS_LZO_XOR);
                assert_eq!(stats.properties_parsed, 1132);
                assert_eq!(stats.functions_parsed, 308);
            }
            "Engine" => {
                assert_eq!(stats.compression_flags, COMPRESS_LZO_XOR);
                assert_eq!(stats.properties_parsed, 23_294);
                assert_eq!(stats.net_properties, 164);
                assert_eq!(stats.functions_parsed, 5_250);
                assert_eq!(stats.net_functions, 160);
            }
            "TgGame" => {
                assert_eq!(stats.compression_flags, COMPRESS_LZO_XOR);
                assert_eq!(stats.properties_parsed, 38_009);
                assert_eq!(stats.net_properties, 992);
                assert_eq!(stats.functions_parsed, 13_796);
                assert_eq!(stats.net_functions, 412);
            }
            "Shootingrange_P" => {
                assert_eq!(stats.compression_flags, COMPRESS_LZO);
                assert_eq!(stats.properties_parsed, 0);
                assert_eq!(stats.functions_parsed, 0);
            }
            _ => {}
        }
    }

    let pc = registry
        .build_class_net_cache("TgPlayerController")
        .unwrap();
    assert_eq!(pc.fields_base, 161);
    assert_eq!(pc.own_fields.len(), 142);
    assert_eq!(pc.max_index, 303);
    assert_eq!(pc.own_fields[0].rep_index, 161);
    assert_eq!(pc.own_fields[0].field_name, "PlayNotifySound");
    assert_eq!(pc.own_fields[0].object_net_index, 16952);
    assert!(matches!(
        pc.own_fields[0].kind,
        NetFieldKind::Function { .. }
    ));

    let last_pc = pc.own_fields.last().unwrap();
    assert_eq!(last_pc.rep_index, 302);
    assert_eq!(last_pc.field_name, "r_LastPurchasedItems");
    assert_eq!(last_pc.object_net_index, 62203);
    assert!(matches!(
        last_pc.kind,
        NetFieldKind::Property {
            property_class: PropertyClass::StructProperty,
            array_dim: 26,
            tail_type_name: Some(ref t),
            ..
        } if t == "TG_LAST_PURCHASE"
    ));

    let ts = registry
        .lookup_rep_field("TgPlayerController", 291)
        .unwrap()
        .unwrap();
    assert_eq!(ts.field_name, "r_fServerTimeStamp");

    let fernando = registry.build_class_net_cache("TgPawn_Fernando").unwrap();
    assert_eq!(fernando.fields_base, 261);
    assert_eq!(fernando.own_fields.len(), 3);
    assert_eq!(fernando.max_index, 264);
    assert_eq!(
        fernando.own_fields[0].field_name,
        "r_bAegisShieldWasDestroyed"
    );
    assert_eq!(fernando.own_fields[1].field_name, "r_bHasAegisTalent");
    assert_eq!(fernando.own_fields[2].field_name, "r_ShieldDisplayType");
    assert_eq!(
        registry
            .lookup_rep_field("TgPawn_Fernando", 23)
            .unwrap()
            .unwrap()
            .field_name,
        "Velocity"
    );

    let pri = registry.build_class_net_cache("TgRepInfo_Player").unwrap();
    assert_eq!(pri.fields_base, 49);
    assert_eq!(pri.own_fields.len(), 101);
    assert_eq!(pri.max_index, 150);
    assert_eq!(pri.own_fields[0].field_name, "r_vWaypoint");
    assert_eq!(
        pri.own_fields.last().unwrap().field_name,
        "SetAnnouncerPlaying"
    );

    let gri = registry.build_class_net_cache("TgRepInfo_Game").unwrap();
    assert_eq!(gri.fields_base, 35);
    assert_eq!(gri.own_fields.len(), 163);
    assert_eq!(gri.max_index, 198);
    assert_eq!(gri.own_fields[0].field_name, "r_AbyssalEcho");
    assert_eq!(
        gri.own_fields.last().unwrap().field_name,
        "ClientHandleAlert"
    );

    assert!(registry.get_enum("ENetRole").unwrap().resolved_names.len() >= 4);
    assert!(!registry
        .get_struct("TG_LAST_PURCHASE")
        .unwrap()
        .fields
        .is_empty());
}
