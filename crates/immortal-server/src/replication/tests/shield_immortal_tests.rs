// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! `Flight 041b` Immortal (`ch=49`) & Shield (`ch=55` / `ch=90..92`) activation,
//! `TgRepDeviceState` 2-bit alignment, and `jimhas-op-fernando` shield/ult-charge checks.

use crate::config::SessionConfig;
use crate::replication::writers::{prop_item, rpc_item};
use crate::replication::*;
use crate::world::WorldCollisionScene;
use immortal_entities::presets::jimhas_op_fernando;
use immortal_net::{
    ActorBunch, ActorBunchCodec, ActorSpawnLayout, BitReader, BitWriter, NetValue, ObjectRef,
    ReplicatedItem,
};

#[test]
fn test_tg_rep_device_state_2bit_alignment_with_shield_display_type() {
    let schemas = ActorReplicationSchemas::hermetic();
    let pawn_cache = &schemas.pawn_fernando;
    let bunch = ActorBunchCodec::encode_to_bunch(
        PLAYABLE_PAWN_CHANNEL_INDEX,
        1,
        true,
        pawn_cache,
        &ActorBunch {
            open_header: None,
            items: vec![
                prop_item(
                    pawn_cache,
                    "r_ReplicatedDeviceState",
                    FERNANDO_SHIELD_DEVICE_SLOT,
                    NetValue::Enum(RDS_INACTIVE),
                )
                .unwrap(),
                prop_item(pawn_cache, "r_ShieldDisplayType", 0, NetValue::Int(0)).unwrap(),
            ],
        },
    )
    .unwrap();

    let mut expected_w = BitWriter::new();
    expected_w.write_int(146, 264).unwrap();
    let after_rep1 = expected_w.num_bits();
    expected_w.write_u8(16);
    let before_enum = expected_w.num_bits();
    expected_w.write_bits(&[0], 2).unwrap();
    let after_enum = expected_w.num_bits();
    assert_eq!(after_enum - before_enum, 2);
    expected_w.write_int(263, 264).unwrap();
    expected_w.write_i32(0);
    assert_eq!(bunch.num_bits, expected_w.num_bits());
    assert_eq!(bunch.data, expected_w.into_bytes());

    let mut reader = BitReader::new(&bunch.data, bunch.num_bits).unwrap();
    assert_eq!(reader.read_int(264).unwrap(), 146);
    assert_eq!(reader.position(), after_rep1);
    assert_eq!(reader.read_u8().unwrap(), 16);
    assert!(!reader.read_bit().unwrap());
    assert!(!reader.read_bit().unwrap());
    assert_eq!(reader.position(), after_enum);

    let decoded = ActorBunchCodec::decode_bunch(&bunch, pawn_cache, None).unwrap();
    assert_eq!(decoded.items.len(), 2);
    assert!(matches!(
        &decoded.items[0],
        ReplicatedItem::Property {
            rep_index: 146,
            name,
            array_index: 16,
            value: NetValue::Enum(0),
        } if name == "r_ReplicatedDeviceState"
    ));
    assert!(matches!(
        &decoded.items[1],
        ReplicatedItem::Property {
            rep_index: 263,
            name,
            array_index: 0,
            value: NetValue::Int(0),
        } if name == "r_ShieldDisplayType"
    ));
}

pub(super) fn verify_flight041b_immortal_phase(
    schemas: &ActorReplicationSchemas,
) -> (ReplicationSession, WorldCollisionScene, f32) {
    let world = WorldCollisionScene::hermetic();
    let mut session = ReplicationSession::new();
    let open_bunches = session.open_real_actor_channels(schemas).unwrap();

    // 1. Local PRI open bunch (ch=80) replicates r_nRequiredUltimateCharge=100 & r_nUltimateCharge=100
    let pri_open = open_bunches
        .iter()
        .find(|b| b.header.ch_index == PRI_CHANNEL_INDEX && b.header.flags.b_open)
        .expect("missing ch=80 open bunch");
    let (_, pri_layout) = schemas.for_channel(PRI_CHANNEL_INDEX).unwrap();
    let pri_dec =
        ActorBunchCodec::decode_bunch(pri_open, &schemas.rep_info_player, Some(pri_layout))
            .unwrap();
    assert!(pri_dec.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property {
            name,
            value: NetValue::Object(ObjectRef::DynamicChannel(TASK_FORCE_CHANNEL_INDEX)),
            ..
        } if name == "Team"
    )));
    assert!(pri_dec.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Int(100), .. }
            if name == "r_nRequiredUltimateCharge"
    )));
    assert!(pri_dec.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Int(100), .. }
            if name == "r_nUltimateCharge"
    )));

    // 1b. Bot PRI open bunch (ch=61) replicates Team=ENEMY_TASK_FORCE_CHANNEL_INDEX (70)
    let bot_pri_open = open_bunches
        .iter()
        .find(|b| b.header.ch_index == BOT_PRI_CHANNEL_INDEX && b.header.flags.b_open)
        .expect("missing ch=61 open bunch");
    let (_, bot_pri_layout) = schemas.for_channel(BOT_PRI_CHANNEL_INDEX).unwrap();
    let bot_pri_dec =
        ActorBunchCodec::decode_bunch(bot_pri_open, &schemas.rep_info_player, Some(bot_pri_layout))
            .unwrap();
    assert!(bot_pri_dec.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property {
            name,
            value: NetValue::Object(ObjectRef::DynamicChannel(ENEMY_TASK_FORCE_CHANNEL_INDEX)),
            ..
        } if name == "Team"
    )));

    // 2. E Immortal cast (ch=49 ServerStartFire)
    let imm_start = session
        .process_inbound_actor_bunch(
            49,
            &ActorBunch {
                open_header: None,
                items: vec![
                    rpc_item(&schemas.device_fernando_inhand, "ServerStartFire", vec![]).unwrap(),
                ],
            },
            schemas,
            &world,
        )
        .unwrap();
    assert!(session.immortal_active);
    assert_eq!(session.ultimate_charge, 0);
    let exp = session.immortal_expires_at_secs.unwrap();
    assert_eq!(imm_start.len(), 2);

    let ch5_start =
        ActorBunchCodec::decode_bunch(&imm_start[0], &schemas.pawn_fernando, None).unwrap();
    assert!(ch5_start.items.iter().any(
        |it| matches!(it, ReplicatedItem::Rpc { name, .. } if name == "ClientOnCrowdControlBreak")
    ));
    assert!(ch5_start.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Float(v), .. }
            if name == "GroundSpeed" && (*v - 175.0).abs() < 1e-3
    )));
    assert!(ch5_start.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, array_index: 2, value: NetValue::Enum(RDS_FIRING), .. }
            if name == "r_ReplicatedDeviceState"
    )));
    assert!(ch5_start.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Bool(true), .. } if name == "r_bIsCCImmune"
    )));

    let ch80_zero =
        ActorBunchCodec::decode_bunch(&imm_start[1], &schemas.rep_info_player, None).unwrap();
    assert!(ch80_zero.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Int(0), .. } if name == "r_nUltimateCharge"
    )));

    // Idempotent duplicate cast while Immortal is active
    assert!(session
        .process_inbound_actor_bunch(
            49,
            &ActorBunch {
                open_header: None,
                items: vec![
                    rpc_item(&schemas.device_fernando_inhand, "ServerStartFire", vec![]).unwrap(),
                ],
            },
            schemas,
            &world,
        )
        .unwrap()
        .is_empty());
    assert_eq!(session.immortal_expires_at_secs, Some(exp));

    assert!(session.tick_combat(exp - 1.0, schemas).unwrap().is_empty());
    assert_eq!(
        session
            .apply_archway_combat_damage(schemas, 250.0, DEVICE_FERNANDO_FLAME_LANCE)
            .unwrap()
            .len(),
        2
    );
    assert_eq!(session.ultimate_charge, 0);

    // At exp (+4.0s): Immortal expires cleanly
    let exp_bunches = session.tick_combat(exp, schemas).unwrap();
    assert!(!session.immortal_active);
    assert_eq!(exp_bunches.len(), 1);
    let ch5_end =
        ActorBunchCodec::decode_bunch(&exp_bunches[0], &schemas.pawn_fernando, None).unwrap();
    assert!(ch5_end.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Float(v), .. }
            if name == "GroundSpeed" && (*v - 350.0).abs() < 1e-3
    )));
    assert!(ch5_end.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, array_index: 2, value: NetValue::Enum(RDS_INACTIVE), .. }
            if name == "r_ReplicatedDeviceState"
    )));
    assert!(ch5_end.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Bool(false), .. } if name == "r_bIsCCImmune"
    )));

    // Uncharged cast rejected, then passive (+1/2s) and damage (+1/100dmg) recharge verified
    assert!(session
        .process_inbound_actor_bunch(
            49,
            &ActorBunch {
                open_header: None,
                items: vec![
                    rpc_item(&schemas.device_fernando_inhand, "ServerStartFire", vec![]).unwrap(),
                ],
            },
            schemas,
            &world,
        )
        .unwrap()
        .is_empty());
    assert!(session.tick_combat(exp + 1.5, schemas).unwrap().is_empty());
    let pass1 = session.tick_combat(exp + 2.0, schemas).unwrap();
    assert_eq!(session.ultimate_charge, 1);
    assert_eq!(pass1.len(), 2);

    let dmg_res = session
        .apply_archway_combat_damage(schemas, 450.0, 11481)
        .unwrap();
    assert_eq!(session.ultimate_charge, 5);
    assert!((session.ult_damage_accum - 50.0).abs() < 1e-3);
    assert_eq!(dmg_res.len(), 4);

    let dmg_res2 = session
        .apply_archway_combat_damage(schemas, 50.0, DEVICE_FERNANDO_FLAME_LANCE)
        .unwrap();
    assert_eq!(session.ultimate_charge, 6);
    assert_eq!(dmg_res2.len(), 4);

    (session, world, exp)
}

pub(super) fn verify_flight041b_shield_open_phase(
    schemas: &ActorReplicationSchemas,
    session: &mut ReplicationSession,
    world: &WorldCollisionScene,
) {
    let sh_open = session
        .process_inbound_actor_bunch(
            55,
            &ActorBunch {
                open_header: None,
                items: vec![
                    rpc_item(&schemas.device_fernando_inhand, "ServerStartFire", vec![]).unwrap(),
                ],
            },
            schemas,
            world,
        )
        .unwrap();
    assert_eq!(session.active_shield_channels, Some((90, 91, 92)));
    assert!(session.shield_barrier.is_some());
    assert_eq!(sh_open.len(), 7);

    let spawn_layout = ActorSpawnLayout {
        has_location: true,
        has_rotation: false,
        is_player_controller: false,
    };

    // 3a. OPEN shield_ch (90)
    assert_eq!(sh_open[0].header.ch_index, 90);
    assert!(sh_open[0].header.flags.b_open);
    let dec_shield = ActorBunchCodec::decode_bunch(
        &sh_open[0],
        &schemas.deploy_shield_fernando,
        Some(spawn_layout),
    )
    .unwrap();
    assert_eq!(
        dec_shield.open_header.as_ref().unwrap().object_ref,
        ObjectRef::Static(schemas.archetypes.tg_deploy_shield_fernando)
    );
    assert!(dec_shield.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Bool(true), .. } if name == "bHardAttach"
    )));
    assert!(dec_shield.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property {
            name,
            value: NetValue::Object(ObjectRef::DynamicChannel(PLAYABLE_PAWN_CHANNEL_INDEX)),
            ..
        } if name == "Base"
    )));
    assert!(dec_shield.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Vector(v), .. }
            if name == "RelativeLocation"
                && (v[0] - 62.0).abs() < 1.0
                && v[1].abs() < 1.0
                && (v[2] + 30.0).abs() < 1.0
    )));
    assert!(dec_shield.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Int(704), .. } if name == "r_nDeployableId"
    )));
    assert!(dec_shield.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Int(4000), .. } if name == "r_nHealth"
    )));
    assert!(dec_shield.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Int(8000), .. }
            if name == "r_nCachedMaxHealth"
    )));
    assert!(!dec_shield.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, .. } if name == "r_DRI" || name == "r_EffectManager"
    )));

    // 3b. OPEN dri_ch (91)
    assert_eq!(sh_open[1].header.ch_index, 91);
    let dec_dri = ActorBunchCodec::decode_bunch(
        &sh_open[1],
        &schemas.rep_info_deployable,
        Some(spawn_layout),
    )
    .unwrap();
    assert!(dec_dri.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Int(4000), .. } if name == "r_nHealthCurrent"
    )));
    assert!(dec_dri.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Int(188), .. }
            if name == "r_nUniqueDeployableId"
    )));

    // 3c. OPEN fx_ch (92) + follow-up links on 90, 55, 5
    assert_eq!(sh_open[2].header.ch_index, 92);
    let dec_fx =
        ActorBunchCodec::decode_bunch(&sh_open[2], &schemas.effect_manager, Some(spawn_layout))
            .unwrap();
    assert!(dec_fx.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property {
            name,
            value: NetValue::Object(ObjectRef::DynamicChannel(90)),
            ..
        } if name == "r_Owner"
    )));

    let dec_shield_link =
        ActorBunchCodec::decode_bunch(&sh_open[3], &schemas.deploy_shield_fernando, None).unwrap();
    assert!(dec_shield_link.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property {
            name,
            value: NetValue::Object(ObjectRef::DynamicChannel(91)),
            ..
        } if name == "r_DRI"
    )));
    assert!(dec_shield_link.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property {
            name,
            value: NetValue::Object(ObjectRef::DynamicChannel(92)),
            ..
        } if name == "r_EffectManager"
    )));

    let dec_ch55_open =
        ActorBunchCodec::decode_bunch(&sh_open[4], &schemas.device_fernando_inhand, None).unwrap();
    assert!(dec_ch55_open.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property {
            name,
            value: NetValue::Object(ObjectRef::DynamicChannel(90)),
            ..
        } if name == "r_Deployable"
    )));

    let dec_ch5_open =
        ActorBunchCodec::decode_bunch(&sh_open[5], &schemas.pawn_fernando, None).unwrap();
    assert!(dec_ch5_open.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property {
            name,
            array_index: 16,
            value: NetValue::Enum(RDS_FIRING),
            ..
        } if name == "r_ReplicatedDeviceState"
    )));
    assert!(dec_ch5_open.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Int(1), .. }
            if name == "r_ShieldDisplayType"
    )));
}

#[test]
fn test_jimhas_op_fernando_infinite_40000_shield_and_4x_ult_charge() {
    let schemas = ActorReplicationSchemas::hermetic();
    let world = WorldCollisionScene::hermetic();
    let cfg = SessionConfig {
        balance_preset: Some(jimhas_op_fernando::SPEC.slug.to_string()),
        ..Default::default()
    };
    let mut session = ReplicationSession::with_config(&cfg);
    session.open_real_actor_channels(&schemas).unwrap();

    // Activate Shield (ch=55) -> opens with 40000 HP and infinite=true
    let sh_open = session
        .process_inbound_actor_bunch(
            SHIELD_DEVICE_CHANNEL_INDEX,
            &ActorBunch {
                open_header: None,
                items: vec![
                    rpc_item(&schemas.device_fernando_inhand, "ServerStartFire", vec![]).unwrap(),
                ],
            },
            &schemas,
            &world,
        )
        .unwrap();
    let barrier = session.shield_barrier.as_mut().expect("shield active");
    assert!(barrier.infinite);
    assert!((barrier.health - 40_000.0).abs() < 1e-3);

    let spawn_layout = ActorSpawnLayout {
        has_location: true,
        has_rotation: false,
        is_player_controller: false,
    };
    let dec_shield = ActorBunchCodec::decode_bunch(
        &sh_open[0],
        &schemas.deploy_shield_fernando,
        Some(spawn_layout),
    )
    .unwrap();
    assert!(dec_shield.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Int(40_000), .. } if name == "r_nHealth"
    )));
    assert!(dec_shield.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Int(80_000), .. }
            if name == "r_nCachedMaxHealth"
    )));

    // Cast & expire Immortal, then verify 4x ult charge rate (passive +2/s => +4 in 2.0s; damage 100 -> +4)
    session
        .process_inbound_actor_bunch(
            49,
            &ActorBunch {
                open_header: None,
                items: vec![
                    rpc_item(&schemas.device_fernando_immortal, "ServerStartFire", vec![]).unwrap(),
                ],
            },
            &schemas,
            &world,
        )
        .unwrap();
    let exp = session.immortal_expires_at_secs.unwrap();
    session.tick_combat(exp, &schemas).unwrap();
    assert_eq!(session.ultimate_charge, 0);

    session.tick_combat(exp + 2.0, &schemas).unwrap();
    assert_eq!(session.ultimate_charge, 4);

    session
        .apply_archway_combat_damage(&schemas, 100.0, DEVICE_FERNANDO_FLAME_LANCE)
        .unwrap();
    assert_eq!(session.ultimate_charge, 8);
}
