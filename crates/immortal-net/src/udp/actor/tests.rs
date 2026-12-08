// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Unit tests for `UActorChannel`, `UPackageMapLevel`, and `ClassNetCacheView`.

use super::*;
use crate::bitstream::{BitReader, BitWriter};
use crate::error::NetError;

#[test]
fn test_package_map_level_object_ref_and_net_name_roundtrip() {
    let obj_cases = [
        (ObjectRef::Static(0), 32usize),
        (ObjectRef::Static(62_665), 32),
        (ObjectRef::Static(0x7FFF_FFFF), 32),
        (ObjectRef::DynamicChannel(3), 12),
        (ObjectRef::DynamicChannel(80), 12),
        (ObjectRef::DynamicChannel(0x7FF), 12),
    ];
    for (obj, expected_bits) in obj_cases {
        let mut w = BitWriter::new();
        PackageMapLevel::write_object_ref(&mut w, obj).unwrap();
        assert_eq!(w.num_bits(), expected_bits);
        let bits = w.num_bits();
        let bytes = w.into_bytes();
        let mut r = BitReader::new(&bytes, bits).unwrap();
        assert_eq!(PackageMapLevel::read_object_ref(&mut r).unwrap(), obj);
        assert!(r.at_end());
    }

    let name_cases = [
        NetName::Hardcoded(0),
        NetName::Hardcoded(920),
        NetName::Hardcoded(MAX_NETNAME_INDEX - 1),
        NetName::Dynamic {
            name: "shootingrange_lighting".to_string(),
            number: 0,
        },
        NetName::Dynamic {
            name: "Actor".to_string(),
            number: 42,
        },
    ];
    for name in &name_cases {
        let mut w = BitWriter::new();
        PackageMapLevel::write_net_name(&mut w, name).unwrap();
        let bits = w.num_bits();
        let bytes = w.into_bytes();
        let mut r = BitReader::new(&bytes, bits).unwrap();
        assert_eq!(&PackageMapLevel::read_net_name(&mut r).unwrap(), name);
        assert!(r.at_end());
    }

    let mut w = BitWriter::new();
    assert!(write_object_ref(&mut w, ObjectRef::Static(MAX_STATIC_OBJECT_INDEX)).is_err());
    assert!(
        write_object_ref(&mut w, ObjectRef::DynamicChannel(MAX_DYNAMIC_CHANNEL_INDEX)).is_err()
    );
    assert!(write_net_name(&mut w, &NetName::Hardcoded(MAX_NETNAME_INDEX)).is_err());
}

#[test]
fn test_actor_open_header_roundtrip_variants() {
    let cases = [
        (
            ActorOpenHeader {
                object_ref: ObjectRef::Static(62_665),
                location: Some([-224.0, 0.0, 203.0]),
                rotation: None,
                net_player_index: Some(0),
            },
            ActorSpawnLayout {
                has_location: true,
                has_rotation: false,
                is_player_controller: true,
            },
        ),
        (
            ActorOpenHeader {
                object_ref: ObjectRef::Static(92_990),
                location: Some([1890.0, 239.0, 259.0]),
                rotation: Some([0, 64512, 0]),
                net_player_index: None,
            },
            ActorSpawnLayout {
                has_location: true,
                has_rotation: true,
                is_player_controller: false,
            },
        ),
        (
            ActorOpenHeader {
                object_ref: ObjectRef::DynamicChannel(12),
                location: None,
                rotation: None,
                net_player_index: None,
            },
            ActorSpawnLayout {
                has_location: false,
                has_rotation: false,
                is_player_controller: false,
            },
        ),
    ];

    for (hdr, layout) in cases {
        let mut w = BitWriter::new();
        hdr.encode(&mut w).unwrap();
        let bits = w.num_bits();
        let bytes = w.into_bytes();
        let mut r = BitReader::new(&bytes, bits).unwrap();
        let dec = ActorOpenHeader::decode(&mut r, layout).unwrap();
        assert_eq!(dec, hdr);
        assert!(r.at_end());
    }

    let invalid = ActorOpenHeader {
        object_ref: ObjectRef::Static(100),
        location: None,
        rotation: Some([0, 256, 0]),
        net_player_index: None,
    };
    let mut w = BitWriter::new();
    assert!(invalid.encode(&mut w).is_err());
}

#[test]
fn test_actor_bunch_property_and_rpc_roundtrip() {
    let nested_struct = NetPropertyType::Struct(NetStructKind::ScriptStruct {
        name: "InnerPair".to_string(),
        fields: vec![
            NetStructField {
                name: "Weights".to_string(),
                prop_type: Box::new(NetPropertyType::Float),
                array_dim: 2,
            },
            NetStructField {
                name: "Active".to_string(),
                prop_type: Box::new(NetPropertyType::Bool),
                array_dim: 1,
            },
        ],
    });

    let outer_struct = NetPropertyType::Struct(NetStructKind::ScriptStruct {
        name: "OuterState".to_string(),
        fields: vec![
            NetStructField {
                name: "NetId".to_string(),
                prop_type: Box::new(NetPropertyType::Struct(NetStructKind::UniqueNetId)),
                array_dim: 1,
            },
            NetStructField {
                name: "Inner".to_string(),
                prop_type: Box::new(nested_struct),
                array_dim: 1,
            },
        ],
    });

    let prop = |rep_index, name: &str, owner: &str, prop_type, array_dim| NetFieldSchema {
        rep_index,
        name: name.to_string(),
        owner_class: owner.to_string(),
        kind: NetFieldKind::Property {
            prop_type,
            array_dim,
        },
    };

    let cache = ClassNetCacheView::new("TestActor", 32)
        .with_fields([
            prop(1, "bReady", "TestActor", NetPropertyType::Bool, 1),
            prop(
                2,
                "Role",
                "Actor",
                NetPropertyType::Byte {
                    enum_count: Some(5),
                },
                1,
            ),
            prop(
                3,
                "RawByte",
                "TestActor",
                NetPropertyType::Byte { enum_count: None },
                1,
            ),
            prop(4, "Health", "Pawn", NetPropertyType::Int, 1),
            prop(5, "Stats", "TestActor", NetPropertyType::Float, 10),
            prop(
                6,
                "Location",
                "Actor",
                NetPropertyType::Struct(NetStructKind::Vector),
                1,
            ),
            prop(
                7,
                "Rotation",
                "Actor",
                NetPropertyType::Struct(NetStructKind::Rotator),
                1,
            ),
            prop(8, "PlayerName", "PRI", NetPropertyType::Str, 1),
            prop(9, "StateName", "TestActor", NetPropertyType::Name, 1),
            prop(10, "Owner", "Actor", NetPropertyType::Object, 1),
            prop(11, "Outer", "TestActor", outer_struct, 1),
            NetFieldSchema {
                rep_index: 12,
                name: "ClientGotoState".to_string(),
                owner_class: "PlayerController".to_string(),
                kind: NetFieldKind::Rpc {
                    params: vec![
                        NetRpcParam {
                            name: "NewState".into(),
                            prop_type: NetPropertyType::Name,
                            array_dim: 1,
                        },
                        NetRpcParam {
                            name: "bImmediate".into(),
                            prop_type: NetPropertyType::Bool,
                            array_dim: 1,
                        },
                        NetRpcParam {
                            name: "NewLabel".into(),
                            prop_type: NetPropertyType::Name,
                            array_dim: 1,
                        },
                    ],
                },
            },
        ])
        .unwrap();

    let original = ActorBunch {
        open_header: Some(ActorOpenHeader {
            object_ref: ObjectRef::Static(55_555),
            location: Some([100.0, -250.0, 64.0]),
            rotation: None,
            net_player_index: Some(0),
        }),
        items: vec![
            ReplicatedItem::Property {
                rep_index: 1,
                name: "bReady".into(),
                array_index: 0,
                value: NetValue::Bool(true),
            },
            ReplicatedItem::Property {
                rep_index: 2,
                name: "Role".into(),
                array_index: 0,
                value: NetValue::Enum(2),
            },
            ReplicatedItem::Property {
                rep_index: 3,
                name: "RawByte".into(),
                array_index: 0,
                value: NetValue::Byte(0xAB),
            },
            ReplicatedItem::Property {
                rep_index: 4,
                name: "Health".into(),
                array_index: 0,
                value: NetValue::Int(4600),
            },
            ReplicatedItem::Property {
                rep_index: 5,
                name: "Stats".into(),
                array_index: 7,
                value: NetValue::Float(12.5),
            },
            ReplicatedItem::Property {
                rep_index: 6,
                name: "Location".into(),
                array_index: 0,
                value: NetValue::Vector([100.0, -250.0, 64.0]),
            },
            ReplicatedItem::Property {
                rep_index: 7,
                name: "Rotation".into(),
                array_index: 0,
                value: NetValue::Rotator([0, 16384, 0]),
            },
            ReplicatedItem::Property {
                rep_index: 8,
                name: "PlayerName".into(),
                array_index: 0,
                value: NetValue::Str("Player".into()),
            },
            ReplicatedItem::Property {
                rep_index: 9,
                name: "StateName".into(),
                array_index: 0,
                value: NetValue::Name(NetName::Dynamic {
                    name: "trm_sky".into(),
                    number: 0,
                }),
            },
            ReplicatedItem::Property {
                rep_index: 10,
                name: "Owner".into(),
                array_index: 0,
                value: NetValue::Object(ObjectRef::DynamicChannel(3)),
            },
            ReplicatedItem::Property {
                rep_index: 11,
                name: "Outer".into(),
                array_index: 0,
                value: NetValue::Struct(vec![
                    NetStructFieldValue {
                        name: "NetId".into(),
                        values: vec![NetValue::UniqueNetId([1, 2, 3, 4, 5, 6, 7, 8])],
                    },
                    NetStructFieldValue {
                        name: "Inner".into(),
                        values: vec![NetValue::Struct(vec![
                            NetStructFieldValue {
                                name: "Weights".into(),
                                values: vec![NetValue::Float(1.25), NetValue::Float(2.5)],
                            },
                            NetStructFieldValue {
                                name: "Active".into(),
                                values: vec![NetValue::Bool(false)],
                            },
                        ])],
                    },
                ]),
            },
            ReplicatedItem::Rpc {
                rep_index: 12,
                name: "ClientGotoState".into(),
                params: vec![
                    RpcParamValue {
                        name: "NewState".into(),
                        values: Some(vec![NetValue::Name(NetName::Hardcoded(920))]),
                    },
                    RpcParamValue {
                        name: "bImmediate".into(),
                        values: Some(vec![NetValue::Bool(true)]),
                    },
                    RpcParamValue {
                        name: "NewLabel".into(),
                        values: None,
                    },
                ],
            },
        ],
    };

    let layout = ActorSpawnLayout {
        has_location: true,
        has_rotation: false,
        is_player_controller: true,
    };
    let bunch = ActorBunchCodec::encode_to_bunch(3, 1, true, &cache, &original).unwrap();
    let decoded = ActorBunchCodec::decode_bunch(&bunch, &cache, Some(layout)).unwrap();
    assert_eq!(decoded, original);

    let reencoded = ActorBunchCodec::encode_to_bunch(3, 1, true, &cache, &decoded).unwrap();
    assert_eq!(reencoded.num_bits, bunch.num_bits);
    assert_eq!(reencoded.data, bunch.data);
}

#[test]
fn test_unmapped_rep_index_rejected() {
    let cache = ClassNetCacheView::new("Empty", 16);
    let mut w = BitWriter::new();
    w.write_int(5, 16).unwrap();
    w.write_bit(true);
    let bytes = w.into_bytes();
    let mut r = BitReader::new(&bytes, 5).unwrap();
    let err = ActorBunchCodec::decode_update_bunch(&mut r, &cache).unwrap_err();
    assert!(matches!(err, NetError::BunchError(_)));
}

#[test]
fn test_enum_wire_bit_width_values() {
    assert_eq!(enum_wire_bit_width(2), 0);
    assert_eq!(enum_wire_bit_width(3), 1);
    assert_eq!(enum_wire_bit_width(4), 2);
    assert_eq!(enum_wire_bit_width(5), 2);
    assert_eq!(enum_wire_bit_width(10), 4);
    assert_eq!(enum_wire_bit_width(18), 5);
    assert_eq!(enum_wire_bit_width(50), 6);
}

#[test]
fn test_byte_enum_fixed_width_roundtrip() {
    let cases: &[(u32, u32, usize)] = &[
        (10, 1, 4),
        (4, 1, 2),
        (50, 17, 6),
        (50, 23, 6),
        (50, 24, 6),
        (50, 28, 6),
        (5, 0, 2),
        (5, 1, 2),
        (5, 2, 2),
        (5, 3, 2),
    ];

    for &(enum_count, value, expected_bits) in cases {
        let mut w = BitWriter::new();
        ActorBunchCodec::encode_property_value(
            &mut w,
            &NetPropertyType::Byte {
                enum_count: Some(enum_count),
            },
            &NetValue::Enum(value),
            0,
        )
        .unwrap();
        assert_eq!(w.num_bits(), expected_bits);

        let bytes = w.into_bytes();
        let mut r = BitReader::new(&bytes, expected_bits).unwrap();
        let decoded = ActorBunchCodec::decode_property_value_depth(
            &mut r,
            &NetPropertyType::Byte {
                enum_count: Some(enum_count),
            },
            0,
        )
        .unwrap();
        assert_eq!(decoded, NetValue::Enum(value));
        assert_eq!(r.bits_left(), 0);
    }
}
