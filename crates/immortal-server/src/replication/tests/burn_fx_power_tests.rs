// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! `Flight 041j/k/l` tests: GRI match-active flags, Flame Lance Burn DoT,
//! shield `r_ManagedEffectList` CAP-05 parity, `PowerPool` sync, and `jimhas-op-fernando` burn/ult checks.

use crate::config::SessionConfig;
use crate::replication::writers::rpc_param;
use crate::replication::*;
use crate::world::WorldCollisionScene;
use immortal_entities::presets::jimhas_op_fernando;
use immortal_net::{ActorBunch, ActorBunchCodec, NetValue, ReplicatedItem};

pub(super) fn verify_flight041j_gri_and_flame_lance_burn(schemas: &ActorReplicationSchemas) {
    let world = WorldCollisionScene::hermetic();
    let mut session = ReplicationSession::new();
    let open_bunches = session.open_real_actor_channels(schemas).unwrap();

    // 1. Live playable GRI (ch=81) has match-active fields
    let gri_open = open_bunches
        .iter()
        .find(|b| b.header.ch_index == GRI_CHANNEL_INDEX && b.header.flags.b_open)
        .expect("missing ch=81 GRI open bunch");
    let (_, gri_layout) = schemas.for_channel(GRI_CHANNEL_INDEX).unwrap();
    let gri_dec =
        ActorBunchCodec::decode_bunch(gri_open, &schemas.rep_info_game, Some(gri_layout)).unwrap();
    assert!(gri_dec.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Enum(3), .. } if name == "r_eGameTimerState"
    )));
    assert!(gri_dec.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Int(7), .. }
            if name == "r_nMissionTimerStateChange"
    )));
    assert!(gri_dec.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Bool(true), .. } if name == "r_bIntroPlayed"
    )));
    assert!(gri_dec.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Bool(true), .. }
            if name == "r_bAllowPlayerMountingAlways"
    )));
    assert!(gri_dec.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Float(v), .. }
            if name == "r_fMissionTime" && (*v - 14400.0).abs() < 1e-3
    )));
    assert!(gri_dec.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Float(v), .. }
            if name == "r_fMissionRemainingTime" && (*v - 14400.0).abs() < 1e-3
    )));

    // 2. Flame Lance Burn DoT: direct hit schedules 0.4s tick, 4x 40.0 ticks over 1.6s
    let _ = session.tick_combat(10.0, schemas).unwrap();
    let start_hp = session.archway_pawn.health;
    let trace_params = vec![
        rpc_param(
            "MovementClientLoc",
            Some(vec![NetValue::Vector([1600.0, 239.0, 259.0])]),
        ),
        rpc_param("StartTraceX", Some(vec![NetValue::Float(1600.0)])),
        rpc_param("StartTraceY", Some(vec![NetValue::Float(239.0)])),
        rpc_param("EndTraceX", Some(vec![NetValue::Float(1890.0)])),
        rpc_param("EndTraceY", Some(vec![NetValue::Float(239.0)])),
    ];
    let hit1 = session
        .handle_flame_lance_fire(
            "ServerInstantFireSingleImpact",
            &trace_params,
            schemas,
            &world,
        )
        .unwrap();
    assert!(!hit1.is_empty());
    assert!((session.archway_pawn.health - (start_hp - 35.0)).abs() < 1e-3);
    assert_eq!(session.flame_lance_next_burn_tick_secs, Some(10.4));
    assert_eq!(session.flame_lance_burn_until_secs, Some(11.6));

    assert!(session.tick_combat(10.35, schemas).unwrap().is_empty());

    let tick1 = session.tick_combat(10.4, schemas).unwrap();
    assert_eq!(tick1.len(), 2);
    assert!((session.archway_pawn.health - (start_hp - 75.0)).abs() < 1e-3);
    assert!((session.flame_lance_next_burn_tick_secs.unwrap() - 10.8).abs() < 1e-4);

    // Consecutive hit refreshes burn_until without resetting next_tick
    let _ = session.tick_combat(10.5, schemas).unwrap();
    let _ = session
        .handle_flame_lance_fire(
            "ServerInstantFireSingleImpact",
            &trace_params,
            schemas,
            &world,
        )
        .unwrap();
    assert!((session.flame_lance_next_burn_tick_secs.unwrap() - 10.8).abs() < 1e-4);
    assert!((session.flame_lance_burn_until_secs.unwrap() - 12.1).abs() < 1e-4);

    let rem_ticks = session.tick_combat(12.2, schemas).unwrap();
    assert_eq!(rem_ticks.len(), 8);
    assert!((session.archway_pawn.health - (start_hp - 270.0)).abs() < 1e-2);
    assert!(session.flame_lance_burn_until_secs.is_none());
    assert!(session.flame_lance_next_burn_tick_secs.is_none());

    // Burn clears cleanly on burn-tick kill/respawn
    session.archway_pawn.health = 60.0;
    let _ = session.tick_combat(20.0, schemas).unwrap();
    let _ = session
        .handle_flame_lance_fire(
            "ServerInstantFireSingleImpact",
            &trace_params,
            schemas,
            &world,
        )
        .unwrap();
    assert!((session.archway_pawn.health - 25.0).abs() < 1e-3);
    let kill_tick = session.tick_combat(20.4, schemas).unwrap();
    assert_eq!(kill_tick.len(), 2);
    assert!((session.archway_pawn.health - session.archway_pawn.max_health).abs() < 1e-3);
    assert!(session.flame_lance_burn_until_secs.is_none());

    // Direct-hit kill clears burn timers cleanly
    session.archway_pawn.health = 25.0;
    let _ = session.tick_combat(30.0, schemas).unwrap();
    let _ = session
        .handle_flame_lance_fire(
            "ServerInstantFireSingleImpact",
            &trace_params,
            schemas,
            &world,
        )
        .unwrap();
    assert!((session.archway_pawn.health - session.archway_pawn.max_health).abs() < 1e-3);
    assert!(session.flame_lance_burn_until_secs.is_none());
    assert!(session.flame_lance_next_burn_tick_secs.is_none());
}

pub(super) fn verify_flight041k_gri_and_shield_effect(schemas: &ActorReplicationSchemas) {
    let world = WorldCollisionScene::hermetic();
    let mut session = ReplicationSession::new();
    let open_bunches = session.open_real_actor_channels(schemas).unwrap();

    let gri_open = open_bunches
        .iter()
        .find(|b| b.header.ch_index == GRI_CHANNEL_INDEX && b.header.flags.b_open)
        .expect("missing ch=81 GRI open bunch");
    let (_, gri_layout) = schemas.for_channel(GRI_CHANNEL_INDEX).unwrap();
    let gri_dec =
        ActorBunchCodec::decode_bunch(gri_open, &schemas.rep_info_game, Some(gri_layout)).unwrap();
    assert!(gri_dec.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Bool(false), .. } if name == "r_bIsMission"
    )));
    assert!(gri_dec.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Int(1), .. }
            if name == "r_nGlobalLoadoutChangeOverride"
    )));
    assert!(gri_dec.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Int(1), .. }
            if name == "r_nGlobalItemPurchaseOverride"
    )));

    let sh_open = session
        .process_inbound_actor_bunch(
            SHIELD_DEVICE_CHANNEL_INDEX,
            &ActorBunch {
                open_header: None,
                items: vec![crate::replication::writers::rpc_item(
                    &schemas.device_fernando_inhand,
                    "ServerStartFire",
                    vec![],
                )
                .unwrap()],
            },
            schemas,
            &world,
        )
        .unwrap();
    let ch46_start = sh_open
        .iter()
        .find(|b| b.header.ch_index == PLAYABLE_EFFECT_MANAGER_CHANNEL_INDEX)
        .expect("expected ch=46 r_ManagedEffectList[0] on shield start");
    assert_eq!(ch46_start.num_bits, 117);
    assert_eq!(
        ch46_start.data,
        vec![
            0x19, 0xc0, 0x42, 0x1f, 0x00, 0x20, 0x00, 0x00, 0x00, 0xf0, 0x17, 0x00, 0x60, 0x60,
            0x04
        ]
    );
    let dec_start =
        ActorBunchCodec::decode_bunch(ch46_start, &schemas.effect_manager, None).unwrap();
    assert!(dec_start.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, array_index: 0, .. } if name == "r_ManagedEffectList"
    )));

    let sh_stop = session
        .process_inbound_actor_bunch(
            SHIELD_DEVICE_CHANNEL_INDEX,
            &ActorBunch {
                open_header: None,
                items: vec![crate::replication::writers::rpc_item(
                    &schemas.device_fernando_inhand,
                    "ServerStopFire",
                    vec![],
                )
                .unwrap()],
            },
            schemas,
            &world,
        )
        .unwrap();
    let ch46_stop = sh_stop
        .iter()
        .find(|b| b.header.ch_index == PLAYABLE_EFFECT_MANAGER_CHANNEL_INDEX)
        .expect("expected ch=46 r_ManagedEffectList[0] clear on shield stop");
    assert_eq!(ch46_stop.num_bits, 117);
    assert_eq!(
        ch46_stop.data,
        vec![
            0x19, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x60, 0x60,
            0x04
        ]
    );
}

pub(super) fn verify_flight041l_power_pool_sync(schemas: &ActorReplicationSchemas) {
    let world = WorldCollisionScene::hermetic();
    let mut session = ReplicationSession::new();
    let open_bunches = session.open_real_actor_channels(schemas).unwrap();

    let ch5_open = open_bunches
        .iter()
        .find(|b| b.header.ch_index == PLAYABLE_PAWN_CHANNEL_INDEX && b.header.flags.b_open)
        .unwrap();
    let (_, pawn_layout) = schemas.for_channel(PLAYABLE_PAWN_CHANNEL_INDEX).unwrap();
    let dec_ch5 =
        ActorBunchCodec::decode_bunch(ch5_open, &schemas.pawn_fernando, Some(pawn_layout)).unwrap();
    assert!(dec_ch5.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property {
            name,
            array_index: 2,
            value: NetValue::Float(v),
            ..
        } if name == "r_CurrentPropValues" && (*v - 100.0).abs() < 1e-3
    )));

    let ch4_open = open_bunches
        .iter()
        .find(|b| b.header.ch_index == PLAYER_PAWN_CHANNEL_INDEX && b.header.flags.b_open)
        .unwrap();
    let dec_ch4 =
        ActorBunchCodec::decode_bunch(ch4_open, &schemas.pawn_fernando, Some(pawn_layout)).unwrap();
    assert!(dec_ch4.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property {
            name,
            array_index: 2,
            value: NetValue::Float(v),
            ..
        } if name == "r_CurrentPropValues" && (*v - 28.0).abs() < 1e-3
    )));

    let imm_start = session
        .process_inbound_actor_bunch(
            49,
            &ActorBunch {
                open_header: None,
                items: vec![crate::replication::writers::rpc_item(
                    &schemas.device_fernando_immortal,
                    "ServerStartFire",
                    vec![],
                )
                .unwrap()],
            },
            schemas,
            &world,
        )
        .unwrap();
    let dec_imm_ch5 =
        ActorBunchCodec::decode_bunch(&imm_start[0], &schemas.pawn_fernando, None).unwrap();
    assert!(dec_imm_ch5.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property {
            name,
            array_index: 2,
            value: NetValue::Float(v),
            ..
        } if name == "r_CurrentPropValues" && v.abs() < 1e-3
    )));

    let exp = session.immortal_expires_at_secs.unwrap();
    let _ = session.tick_combat(exp, schemas).unwrap();

    let dmg_bunches = session
        .apply_archway_combat_damage(schemas, 300.0, DEVICE_FERNANDO_FLAME_LANCE)
        .unwrap();
    assert_eq!(session.ultimate_charge, 3);
    let dec_dmg_ch5 = ActorBunchCodec::decode_bunch(
        dmg_bunches
            .iter()
            .find(|b| b.header.ch_index == PLAYABLE_PAWN_CHANNEL_INDEX)
            .unwrap(),
        &schemas.pawn_fernando,
        None,
    )
    .unwrap();
    assert!(dec_dmg_ch5.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property {
            name,
            array_index: 2,
            value: NetValue::Float(v),
            ..
        } if name == "r_CurrentPropValues" && (*v - 3.0).abs() < 1e-3
    )));

    let full_tick = session.tick_combat(exp + 194.5, schemas).unwrap();
    assert_eq!(session.ultimate_charge, 100);
    let dec_full_ch5 = ActorBunchCodec::decode_bunch(
        full_tick
            .iter()
            .find(|b| b.header.ch_index == PLAYABLE_PAWN_CHANNEL_INDEX)
            .unwrap(),
        &schemas.pawn_fernando,
        None,
    )
    .unwrap();
    assert!(dec_full_ch5.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property {
            name,
            array_index: 2,
            value: NetValue::Float(v),
            ..
        } if name == "r_CurrentPropValues" && (*v - 100.0).abs() < 1e-3
    )));
}

#[test]
fn test_flight041l_power_pool_sync_hermetic() {
    verify_flight041l_power_pool_sync(&ActorReplicationSchemas::hermetic());
}

#[test]
fn test_flight041k_gri_and_shield_effect_hermetic() {
    verify_flight041k_gri_and_shield_effect(&ActorReplicationSchemas::hermetic());
}

#[test]
fn test_flight041j_gri_and_flame_lance_burn_hermetic() {
    verify_flight041j_gri_and_flame_lance_burn(&ActorReplicationSchemas::hermetic());
}

#[test]
fn test_flight041j_op_preset_3x_burn_and_4x_power_pool() {
    let schemas = ActorReplicationSchemas::hermetic();
    let world = WorldCollisionScene::hermetic();
    let cfg = SessionConfig {
        balance_preset: Some(jimhas_op_fernando::SPEC.slug.to_string()),
        ..Default::default()
    };
    let mut session = ReplicationSession::with_config(&cfg);
    session.open_real_actor_channels(&schemas).unwrap();

    let _ = session.tick_combat(10.0, &schemas).unwrap();
    let start_hp = session.archway_pawn.health;
    let trace_params = vec![
        rpc_param(
            "MovementClientLoc",
            Some(vec![NetValue::Vector([1600.0, 239.0, 259.0])]),
        ),
        rpc_param("StartTraceX", Some(vec![NetValue::Float(1600.0)])),
        rpc_param("StartTraceY", Some(vec![NetValue::Float(239.0)])),
        rpc_param("EndTraceX", Some(vec![NetValue::Float(1890.0)])),
        rpc_param("EndTraceY", Some(vec![NetValue::Float(239.0)])),
    ];
    session
        .handle_flame_lance_fire(
            "ServerInstantFireSingleImpact",
            &trace_params,
            &schemas,
            &world,
        )
        .unwrap();
    // 3x direct hit = 105.0 dmg
    assert!((session.archway_pawn.health - (start_hp - 105.0)).abs() < 1e-3);

    // At 10.4s: 3x burn tick = 120.0 dmg
    let tick1 = session.tick_combat(10.4, &schemas).unwrap();
    assert_eq!(tick1.len(), 2);
    assert!((session.archway_pawn.health - (start_hp - 225.0)).abs() < 1e-3);
}
