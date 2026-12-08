// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Cleanroom UE3 v893 `UProperty`, `UFunction`, `UEnum`, `UStruct`/`UClass`,
//! `FClassNetCache`, and `UPackageMap` manifest builder.

pub mod flags;
pub mod manifest;
pub mod reflection;
pub mod registry;

pub use flags::{
    CPF_NET, CPF_PARM, CPF_REP_NOTIFY, CPF_RETURN_PARM, FUNC_NET, FUNC_NET_CLIENT, FUNC_NET_SERVER,
    MAX_ENUM_NAMES, MAX_FIELD_CHAIN_DEPTH, MAX_NETCACHE_CLASSES, MAX_PACKAGE_MANIFEST_ENTRIES,
    MAX_SCRIPT_STORAGE_SIZE, MINIMAL_SHOOTING_RANGE_PACKAGES,
};
pub use manifest::{PackageMapEntry, PackageMapManifest, PackageParseStats};
pub use reflection::{
    PropertyClass, PropertyTail, UEnumExport, UFunctionExport, UPropertyExport, UStructExport,
};
pub use registry::{
    ClassNetCache, FieldNetCacheEntry, NetCacheRegistry, NetFieldKind, RpcParamSchema,
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chunk::COMPRESS_LZO_XOR;
    use crate::export::ObjectExport;
    use crate::import::ObjectImport;
    use crate::index::PackageIndex;
    use crate::name::{FName, NameEntry, NameTable};
    use crate::package::UpkPackage;
    use crate::summary::{GenerationInfo, PackageSummary, PKG_COOKED};
    use crate::synthetic_upk::{
        write_ufunction_bytes, write_uproperty_bytes, SyntheticUpkBuilder, TestFuncSpec,
        TestPropSpec,
    };
    use crate::UPK_MAGIC;
    use byteorder::{LittleEndian, WriteBytesExt};
    use std::io::Cursor;

    #[test]
    fn test_parse_uproperty_all_subclasses_and_rep_offset() {
        let none_idx = 0;
        let cases: &[(PropertyClass, u64, Option<u16>, &[i32])] = &[
            (PropertyClass::IntProperty, CPF_NET, Some(0x0120), &[]),
            (PropertyClass::FloatProperty, 0, None, &[]),
            (
                PropertyClass::BoolProperty,
                CPF_NET | CPF_REP_NOTIFY,
                Some(0x0044),
                &[],
            ),
            (PropertyClass::StrProperty, 0, None, &[]),
            (PropertyClass::NameProperty, 0, None, &[]),
            (PropertyClass::ByteProperty, CPF_NET, Some(0x0010), &[-3]),
            (PropertyClass::ObjectProperty, CPF_NET, Some(0x0200), &[-4]),
            (PropertyClass::ComponentProperty, 0, None, &[-5]),
            (PropertyClass::InterfaceProperty, 0, None, &[-6]),
            (PropertyClass::StructProperty, CPF_NET, Some(0x0080), &[-7]),
            (PropertyClass::ArrayProperty, 0, None, &[12]),
            (
                PropertyClass::ClassProperty,
                CPF_NET,
                Some(0x0090),
                &[-8, -9],
            ),
            (PropertyClass::DelegateProperty, 0, None, &[15, 16]),
            (PropertyClass::MapProperty, 0, None, &[17, 18]),
        ];

        for &(kind, flags, rep_off, tail) in cases {
            let bytes = write_uproperty_bytes(TestPropSpec {
                net_index: 77,
                none_idx,
                next: 5,
                array_dim: 2,
                elem_flags: 4,
                property_flags: flags,
                category: FName::new(1, 0),
                rep_offset: rep_off,
                tail_indices: tail,
            });
            let parsed = UPropertyExport::parse(
                &bytes,
                kind,
                format!("Prop_{}", kind.as_str()),
                PackageIndex::from_export_index(0),
                Some(none_idx),
            )
            .unwrap();
            assert_eq!(parsed.net_index, 77);
            assert_eq!(parsed.next, PackageIndex::new(5));
            assert_eq!(parsed.array_dim, 2);
            assert_eq!(parsed.property_flags, flags);
            assert_eq!(parsed.rep_offset, rep_off);
            assert_eq!(parsed.is_net(), (flags & CPF_NET) != 0);
        }

        let mut bad = write_uproperty_bytes(TestPropSpec {
            net_index: 1,
            none_idx,
            next: 0,
            array_dim: 1,
            elem_flags: 4,
            property_flags: 0,
            category: FName::new(1, 0),
            rep_offset: None,
            tail_indices: &[],
        });
        bad.push(0xAA);
        assert!(UPropertyExport::parse(
            &bad,
            PropertyClass::IntProperty,
            "BadProp".to_string(),
            PackageIndex::from_export_index(0),
            Some(none_idx),
        )
        .is_err());
    }

    #[test]
    fn test_parse_ufunction_and_uenum() {
        let none_idx = 0;
        let bytecode = [0x0B, 0x53, 0x01, 0x00];
        let fn_bytes = write_ufunction_bytes(TestFuncSpec {
            net_index: 310,
            none_idx,
            next: 9,
            super_field: 0,
            children: 11,
            bytecode: &bytecode,
            function_flags: FUNC_NET | FUNC_NET_SERVER,
            rep_offset: Some(0x0018),
            friendly_name: FName::new(2, 0),
        });
        let parsed_fn = UFunctionExport::parse(
            &fn_bytes,
            "ServerPing".to_string(),
            PackageIndex::from_export_index(4),
            Some(none_idx),
        )
        .unwrap();
        assert_eq!(parsed_fn.net_index, 310);
        assert_eq!(parsed_fn.script_storage_size, 4);
        assert_eq!(parsed_fn.rep_offset, Some(0x0018));
        assert!(parsed_fn.is_base_net_rpc());

        let table = NameTable::new(vec![
            NameEntry::new("None", 0),
            NameEntry::new("ROLE_None", 0),
            NameEntry::new("ROLE_SimulatedProxy", 0),
            NameEntry::new("ROLE_Authority", 0),
        ]);
        let mut enum_bytes = Vec::new();
        enum_bytes.write_i32::<LittleEndian>(42).unwrap();
        FName::new(0, 0).write(&mut enum_bytes).unwrap();
        enum_bytes.write_i32::<LittleEndian>(0).unwrap();
        enum_bytes.write_i32::<LittleEndian>(3).unwrap();
        FName::new(1, 0).write(&mut enum_bytes).unwrap();
        FName::new(2, 0).write(&mut enum_bytes).unwrap();
        FName::new(3, 0).write(&mut enum_bytes).unwrap();

        let parsed_enum = UEnumExport::parse(
            &enum_bytes,
            "ENetRole".to_string(),
            PackageIndex::from_export_index(5),
            &table,
            Some(0),
        )
        .unwrap();
        assert_eq!(
            parsed_enum.resolved_names,
            vec!["ROLE_None", "ROLE_SimulatedProxy", "ROLE_Authority"]
        );
    }

    fn export_entry(
        class_index: PackageIndex,
        super_index: PackageIndex,
        outer_index: PackageIndex,
        name_idx: i32,
    ) -> ObjectExport {
        ObjectExport {
            class_index,
            super_index,
            outer_index,
            object_name: FName::new(name_idx, 0),
            archetype: PackageIndex::NULL,
            object_flags: 1,
            serial_size: 0,
            serial_offset: 0,
            export_flags: 0,
            generation_net_object_count: vec![],
            guid: [0; 16],
            package_flags: 0,
        }
    }

    #[test]
    fn test_synthetic_class_netcache_and_package_map_manifest() {
        let summary_core = PackageSummary {
            tag: UPK_MAGIC,
            file_version: 893,
            licensee_version: 0,
            total_header_size: 0,
            folder_name: "None".to_string(),
            package_flags: PKG_COOKED,
            name_count: 0,
            name_offset: 0,
            export_count: 0,
            export_offset: 0,
            import_count: 0,
            import_offset: 0,
            depends_offset: 0,
            import_export_guids_offset: 0,
            import_guids_count: 0,
            export_guids_count: 0,
            thumbnail_table_offset: 0,
            guid: [1; 16],
            generations: vec![GenerationInfo {
                export_count: 10,
                name_count: 10,
                net_object_count: 100,
            }],
            engine_version: 10897,
            cooker_version: 393358,
            compression_flags: 0,
            compressed_chunks: vec![],
        };
        let mut summary_game = summary_core.clone();
        summary_game.guid = [2; 16];
        summary_game.generations[0].net_object_count = 250;

        let manifest = PackageMapManifest::from_summaries([
            ("Core", &summary_core),
            ("TgGame", &summary_game),
        ])
        .unwrap();
        assert_eq!(manifest.total_objects, 350);
        assert_eq!(manifest.resolve_global_index("Core", 15), Some(15));
        assert_eq!(manifest.resolve_global_index("TgGame", 42), Some(142));
        assert_eq!(manifest.resolve_global_index("Core", 100), None);
        let (entry, local) = manifest.resolve_net_index(142).unwrap();
        assert_eq!(entry.package_name, "TgGame");
        assert_eq!(local, 42);

        let mut class_base_bytes = Vec::new();
        for v in [100i32, 0, 0, 0, 2] {
            class_base_bytes.write_i32::<LittleEndian>(v).unwrap();
        }
        let mut class_child_bytes = Vec::new();
        for v in [200i32, 0, 1, 0, 5] {
            class_child_bytes.write_i32::<LittleEndian>(v).unwrap();
        }
        let health_bytes = write_uproperty_bytes(TestPropSpec {
            net_index: 50,
            none_idx: 0,
            next: 0,
            array_dim: 1,
            elem_flags: 4,
            property_flags: CPF_NET,
            category: FName::new(0, 0),
            rep_offset: Some(0x10),
            tail_indices: &[],
        });
        let hidden_bytes = write_uproperty_bytes(TestPropSpec {
            net_index: 10,
            none_idx: 0,
            next: 0,
            array_dim: 1,
            elem_flags: 1,
            property_flags: CPF_NET,
            category: FName::new(0, 0),
            rep_offset: Some(0x14),
            tail_indices: &[],
        });
        let jump_bytes = write_ufunction_bytes(TestFuncSpec {
            net_index: 5,
            none_idx: 0,
            next: 0,
            super_field: 0,
            children: 6,
            bytecode: &[0x53],
            function_flags: FUNC_NET | FUNC_NET_SERVER,
            rep_offset: Some(0x20),
            friendly_name: FName::new(9, 0),
        });
        let param_bytes = write_uproperty_bytes(TestPropSpec {
            net_index: 6,
            none_idx: 0,
            next: 0,
            array_dim: 1,
            elem_flags: 1,
            property_flags: CPF_PARM,
            category: FName::new(0, 0),
            rep_offset: None,
            tail_indices: &[],
        });
        let override_bytes = write_ufunction_bytes(TestFuncSpec {
            net_index: 4,
            none_idx: 0,
            next: 0,
            super_field: 5,
            children: 0,
            bytecode: &[0x53],
            function_flags: FUNC_NET,
            rep_offset: Some(0x24),
            friendly_name: FName::new(10, 0),
        });

        let mut builder = SyntheticUpkBuilder::new()
            .with_names(&[
                "None",
                "Core",
                "IntProperty",
                "BoolProperty",
                "Function",
                "BaseActor",
                "ChildPawn",
                "Health",
                "bHidden",
                "ServerJump",
                "OverrideNoBase",
                "ParamBool",
            ])
            .with_imports(vec![
                ObjectImport {
                    class_package: FName::new(1, 0),
                    class_name: FName::new(1, 0),
                    outer_index: PackageIndex::NULL,
                    object_name: FName::new(2, 0),
                },
                ObjectImport {
                    class_package: FName::new(1, 0),
                    class_name: FName::new(1, 0),
                    outer_index: PackageIndex::NULL,
                    object_name: FName::new(3, 0),
                },
                ObjectImport {
                    class_package: FName::new(1, 0),
                    class_name: FName::new(1, 0),
                    outer_index: PackageIndex::NULL,
                    object_name: FName::new(4, 0),
                },
            ])
            .with_compression(COMPRESS_LZO_XOR)
            .with_net_object_count(250);

        let base_idx = builder.add_export(
            export_entry(
                PackageIndex::NULL,
                PackageIndex::NULL,
                PackageIndex::NULL,
                5,
            ),
            class_base_bytes,
        );
        builder.add_export(
            export_entry(
                PackageIndex::from_import_index(0),
                PackageIndex::NULL,
                base_idx,
                7,
            ),
            health_bytes,
        );
        builder.add_export(
            export_entry(
                PackageIndex::from_import_index(1),
                PackageIndex::NULL,
                base_idx,
                8,
            ),
            hidden_bytes,
        );
        let child_idx = builder.add_export(
            export_entry(PackageIndex::NULL, base_idx, PackageIndex::NULL, 6),
            class_child_bytes,
        );
        let jump_idx = builder.add_export(
            export_entry(
                PackageIndex::from_import_index(2),
                PackageIndex::NULL,
                child_idx,
                9,
            ),
            jump_bytes,
        );
        builder.add_export(
            export_entry(
                PackageIndex::from_import_index(1),
                PackageIndex::NULL,
                jump_idx,
                11,
            ),
            param_bytes,
        );
        builder.add_export(
            export_entry(
                PackageIndex::from_import_index(2),
                PackageIndex::NULL,
                child_idx,
                10,
            ),
            override_bytes,
        );

        let mut pkg = UpkPackage::open(Cursor::new(builder.build_bytes())).unwrap();
        let mut reg = NetCacheRegistry::with_manifest(manifest);
        let stats = reg.load_package("TgGame", &mut pkg).unwrap();
        assert_eq!(stats.properties_parsed, 3);
        assert_eq!(stats.properties_failed, 0);
        assert_eq!(stats.functions_parsed, 2);
        assert_eq!(stats.functions_failed, 0);
        assert_eq!(stats.classes_parsed, 2);

        let base_cache = reg.build_class_net_cache("BaseActor").unwrap();
        assert_eq!(base_cache.fields_base, 0);
        assert_eq!(base_cache.max_index, 2);
        assert_eq!(base_cache.own_fields[0].field_name, "bHidden");
        assert_eq!(base_cache.own_fields[0].rep_index, 0);
        assert_eq!(base_cache.own_fields[0].global_object_index, Some(110));
        assert_eq!(base_cache.own_fields[1].field_name, "Health");
        assert_eq!(base_cache.own_fields[1].rep_index, 1);
        assert_eq!(base_cache.own_fields[1].global_object_index, Some(150));

        let child_cache = reg.build_class_net_cache("ChildPawn").unwrap();
        assert_eq!(child_cache.fields_base, 2);
        assert_eq!(child_cache.max_index, 3);
        assert_eq!(child_cache.own_fields.len(), 1);
        assert_eq!(child_cache.own_fields[0].field_name, "ServerJump");
        assert_eq!(child_cache.own_fields[0].rep_index, 2);
        assert_eq!(child_cache.own_fields[0].global_object_index, Some(105));
        if let NetFieldKind::Function { params, .. } = &child_cache.own_fields[0].kind {
            assert_eq!(params.len(), 1);
            assert_eq!(params[0].name, "ParamBool");
        } else {
            panic!("Expected Function kind for ServerJump");
        }

        let inherited = reg.lookup_rep_field("ChildPawn", 0).unwrap().unwrap();
        assert_eq!(inherited.field_name, "bHidden");
        assert_eq!(inherited.owner_class, "BaseActor");
    }
}
