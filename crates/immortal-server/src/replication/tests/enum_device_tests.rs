// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Fixed-width UE3 enum serialization tests (`r_eEquippedAt`, `r_ReplicatedDeviceState`,
//! `Role`, `Physics`) and `Flight 041c` `TgDevice` subclass schema validation.

use crate::config::detect_default_upk_dir;
use crate::replication::writers::{rpc_item, rpc_param};
use crate::replication::*;
use crate::world::WorldCollisionScene;
use immortal_net::{
    ActorBunch, ActorBunchCodec, ActorSpawnLayout, BitWriter, NetFieldKind, NetPropertyType,
    NetValue, ReplicatedItem, RpcParamValue,
};

#[test]
fn test_stage1_gri_open_bunch_fixed_width_enums() {
    let hermetic = ActorReplicationSchemas::hermetic();
    let mut session = ReplicationSession::new();
    let gri_hermetic = session.encode_gri_open_bunch(&hermetic).unwrap();
    let decoded_hermetic = ActorBunchCodec::decode_bunch(
        &gri_hermetic,
        &hermetic.rep_info_game,
        Some(ActorSpawnLayout {
            has_location: true,
            has_rotation: false,
            is_player_controller: false,
        }),
    )
    .unwrap();
    assert!(decoded_hermetic.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Enum(3), .. }
            if name == "r_eGameTimerState"
    )));
    assert!(decoded_hermetic.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Enum(1), .. }
            if name == "r_nMissionTimerState"
    )));
    assert!(decoded_hermetic.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Enum(7), .. }
            if name == "r_GameType"
    )));
    assert!(decoded_hermetic.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Bool(true), .. }
            if name == "r_bCanSpoolUlt"
    )));
    assert!(decoded_hermetic.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Bool(false), .. }
            if name == "r_bUltimatesLocked"
    )));
}

#[test]
#[ignore = "requires local Paladins UPKs via IMMORTAL_UPK_DIR"]
fn test_stage1_gri_open_bunch_matches_real_upks_if_present() {
    let upk_dir = detect_default_upk_dir()
        .expect("IMMORTAL_UPK_DIR / local Paladins UPK directory required for ignored test");
    assert!(
        upk_dir.join("TgGame.upk").exists(),
        "TgGame.upk not found in {}",
        upk_dir.display()
    );
    let hermetic = ActorReplicationSchemas::hermetic();
    let mut hermetic_session = ReplicationSession::new();
    let gri_hermetic = hermetic_session.encode_gri_open_bunch(&hermetic).unwrap();
    let decoded_hermetic = ActorBunchCodec::decode_bunch(
        &gri_hermetic,
        &hermetic.rep_info_game,
        Some(ActorSpawnLayout {
            has_location: true,
            has_rotation: false,
            is_player_controller: false,
        }),
    )
    .unwrap();

    let real = ActorReplicationSchemas::from_upk_dir(&upk_dir).unwrap();
    let mut real_session = ReplicationSession::new();
    let gri_real = real_session.encode_gri_open_bunch(&real).unwrap();
    assert_eq!(gri_real.num_bits, 503);
    assert_eq!(gri_hermetic.num_bits, 503);
    let decoded_real = ActorBunchCodec::decode_bunch(
        &gri_real,
        &real.rep_info_game,
        Some(ActorSpawnLayout {
            has_location: true,
            has_rotation: false,
            is_player_controller: false,
        }),
    )
    .unwrap();
    assert_eq!(decoded_real, decoded_hermetic);
}

#[test]
fn test_stage1_tgdevice_equipped_at_6bit_fixed_width() {
    assert_eq!(immortal_net::actor_channel::enum_wire_bit_width(50), 6);
    let schemas = ActorReplicationSchemas::hermetic();
    let mut session = ReplicationSession::new();
    let bunches = session.open_real_actor_channels(&schemas).unwrap();

    let mut seen_eq = Vec::new();
    for spec in FERNANDO_DEVICE_SPECS {
        let b = bunches
            .iter()
            .find(|b| b.header.ch_index == spec.ch_index)
            .unwrap();
        let decoded = ActorBunchCodec::decode_bunch(
            b,
            schemas.for_device_archetype(spec.archetype),
            Some(ActorSpawnLayout {
                has_location: true,
                has_rotation: false,
                is_player_controller: false,
            }),
        )
        .unwrap();
        assert!(decoded.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Enum(v), .. }
                if name == "r_eEquippedAt" && *v == spec.equipped_at
        )));
        seen_eq.push(spec.equipped_at);
    }
    for expected in [17u32, 23, 24, 28] {
        assert!(seen_eq.contains(&expected));
    }

    for eq in [17u32, 23, 24, 28] {
        let mut w = BitWriter::new();
        ActorBunchCodec::encode_property_value(
            &mut w,
            &NetPropertyType::Byte {
                enum_count: Some(50),
            },
            &NetValue::Enum(eq),
            0,
        )
        .unwrap();
        assert_eq!(w.num_bits(), 6);
    }
}

#[test]
fn test_stage1_enum_bit_widths_device_state_role_physics() {
    assert_eq!(immortal_net::actor_channel::enum_wire_bit_width(5), 2);
    assert_eq!(immortal_net::actor_channel::enum_wire_bit_width(18), 5);

    for v in 0..=3 {
        let mut w = BitWriter::new();
        ActorBunchCodec::encode_property_value(
            &mut w,
            &NetPropertyType::Byte {
                enum_count: Some(5),
            },
            &NetValue::Enum(v),
            0,
        )
        .unwrap();
        assert_eq!(w.num_bits(), 2);
    }

    for v in [0u32, 1, 2, 11, 17] {
        let mut w = BitWriter::new();
        ActorBunchCodec::encode_property_value(
            &mut w,
            &NetPropertyType::Byte {
                enum_count: Some(18),
            },
            &NetValue::Enum(v),
            0,
        )
        .unwrap();
        assert_eq!(w.num_bits(), 5);
    }
}

pub(super) fn verify_flight041c_device_subclass_schemas(schemas: &ActorReplicationSchemas) {
    let expected = [
        (DeviceArchetypeKind::TgDevice, 88),
        (DeviceArchetypeKind::FernandoInhand, 88),
        (DeviceArchetypeKind::Fireball, 88),
        (DeviceArchetypeKind::AutoHealing2, 88),
        (DeviceArchetypeKind::ShieldFernando, 88),
        (DeviceArchetypeKind::FernandoImmortal, 89),
        (DeviceArchetypeKind::ChargeFernando, 89),
        (DeviceArchetypeKind::Emote, 89),
        (DeviceArchetypeKind::Spray, 90),
        (DeviceArchetypeKind::Mount, 90),
    ];
    for (kind, max_idx) in expected {
        assert_eq!(
            schemas.for_device_archetype(kind).max_index,
            max_idx,
            "unexpected max_index for {:?}",
            kind
        );
    }

    assert_eq!(
        schemas
            .for_class(DEVICE_FERNANDO_IMMORTAL_CLASS)
            .unwrap()
            .max_index,
        89
    );
    assert_eq!(
        schemas
            .for_class(DEVICE_CHARGE_FERNANDO_CLASS)
            .unwrap()
            .max_index,
        89
    );
    assert_eq!(schemas.for_class(DEVICE_EMOTE_CLASS).unwrap().max_index, 89);
    assert_eq!(schemas.for_class(DEVICE_SPRAY_CLASS).unwrap().max_index, 90);
    assert_eq!(schemas.for_class(DEVICE_MOUNT_CLASS).unwrap().max_index, 90);

    let mut session = ReplicationSession::new();
    let bunches = session.open_real_actor_channels(schemas).unwrap();
    for spec in FERNANDO_DEVICE_SPECS {
        let b = bunches
            .iter()
            .find(|b| b.header.ch_index == spec.ch_index)
            .unwrap();
        let cache = schemas.for_device_archetype(spec.archetype);
        let decoded = ActorBunchCodec::decode_bunch(
            b,
            cache,
            Some(ActorSpawnLayout {
                has_location: true,
                has_rotation: false,
                is_player_controller: false,
            }),
        )
        .unwrap();
        assert!(!decoded.items.is_empty());
    }

    let world = WorldCollisionScene::hermetic();
    for (ch, expected_max_idx) in [(49u32, 89u32), (51u32, 89u32)] {
        let (ch_cache, _) = schemas.for_channel(ch).unwrap();
        assert_eq!(ch_cache.max_index, expected_max_idx);

        let start_fire_params: Vec<RpcParamValue> = ch_cache
            .fields()
            .find(|f| f.name == "ServerStartFire")
            .and_then(|f| match &f.kind {
                NetFieldKind::Rpc { params, .. } => Some(
                    params
                        .iter()
                        .map(|p| {
                            if matches!(p.prop_type, NetPropertyType::Bool) {
                                rpc_param(&p.name, Some(vec![NetValue::Bool(false)]))
                            } else {
                                rpc_param(&p.name, None)
                            }
                        })
                        .collect(),
                ),
                _ => None,
            })
            .unwrap();
        let inbound = ActorBunchCodec::encode_to_bunch(
            ch,
            1,
            true,
            ch_cache,
            &ActorBunch {
                open_header: None,
                items: vec![rpc_item(ch_cache, "ServerStartFire", start_fire_params).unwrap()],
            },
        )
        .unwrap();
        let decoded_in = ActorBunchCodec::decode_bunch(&inbound, ch_cache, None).unwrap();
        assert!(matches!(
            decoded_in.items.first(),
            Some(ReplicatedItem::Rpc { name, .. }) if name == "ServerStartFire"
        ));

        let replies = session
            .process_inbound_actor_bunch(ch, &decoded_in, schemas, &world)
            .unwrap();
        if ch == 51 {
            let cd_bunch = replies
                .iter()
                .find(|b| b.header.ch_index == 51)
                .expect("ch=51 ServerStartFire must emit ClientStartCooldown");
            let decoded_cd = ActorBunchCodec::decode_bunch(cd_bunch, ch_cache, None).unwrap();
            assert!(decoded_cd.items.iter().any(|it| matches!(
                it,
                ReplicatedItem::Rpc { name, .. } if name == "ClientStartCooldown"
            )));
        }
    }

    let cd49 = session
        .encode_client_start_cooldown(49, schemas, 1.0)
        .unwrap();
    let (ch49_cache, _) = schemas.for_channel(49).unwrap();
    let dec49 = ActorBunchCodec::decode_bunch(&cd49, ch49_cache, None).unwrap();
    assert!(dec49.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Rpc { name, .. } if name == "ClientStartCooldown"
    )));
}

#[test]
fn test_flight041c_tgdevice_subclass_max_index_hermetic() {
    let schemas = ActorReplicationSchemas::hermetic();
    verify_flight041c_device_subclass_schemas(&schemas);
}
