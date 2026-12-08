// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! `Flight 041h/i` tests: Ultimate HUD, Mount (`ch=58`), item-shop proximity gating,
//! and `immortal_entities::items` (`ServerPurchaseItem`) integration.

use crate::replication::writers::{find_rpc_param, rpc_item, rpc_param};
use crate::replication::*;
use crate::world::WorldCollisionScene;
use immortal_core::ItemId;
use immortal_entities::AbilitySlot;
use immortal_net::{ActorBunch, ActorBunchCodec, NetValue, ReplicatedItem};

pub(super) fn verify_flight041h_ult_shield_mount_with_schemas(schemas: &ActorReplicationSchemas) {
    let world = WorldCollisionScene::hermetic();
    let mut session = ReplicationSession::new();
    let open_bunches = session.open_real_actor_channels(schemas).unwrap();

    // 1. PRI open bunch (ch=80) includes r_fUltReadyInSecs=0.0 and r_bUltimateIsReady=true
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
        ReplicatedItem::Property { name, value: NetValue::Float(v), .. }
            if name == "r_fUltReadyInSecs" && v.abs() < 1e-4
    )));
    assert!(pri_dec.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Bool(true), .. }
            if name == "r_bUltimateIsReady"
    )));

    // 2. Immortal start sets r_bUltimateIsReady=false; recharge to 100 sets r_bUltimateIsReady=true
    let imm_start = session
        .process_inbound_actor_bunch(
            49,
            &ActorBunch {
                open_header: None,
                items: vec![
                    rpc_item(&schemas.device_fernando_immortal, "ServerStartFire", vec![]).unwrap(),
                ],
            },
            schemas,
            &world,
        )
        .unwrap();
    let ch80_cast =
        ActorBunchCodec::decode_bunch(&imm_start[1], &schemas.rep_info_player, None).unwrap();
    assert!(ch80_cast.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Bool(false), .. }
            if name == "r_bUltimateIsReady"
    )));
    let exp = session.immortal_expires_at_secs.unwrap();
    let _ = session.tick_combat(exp, schemas).unwrap();
    let _ = session.tick_combat(exp + 198.5, schemas).unwrap();
    assert_eq!(session.ultimate_charge, 99);
    let full_tick = session.tick_combat(exp + 200.5, schemas).unwrap();
    assert_eq!(session.ultimate_charge, 100);
    let ch80_ready =
        ActorBunchCodec::decode_bunch(&full_tick[0], &schemas.rep_info_player, None).unwrap();
    assert!(ch80_ready.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Bool(true), .. }
            if name == "r_bUltimateIsReady"
    )));

    // 3. Shield active -> Shift Mount (ch=58) tears down Shield first, then mounts
    let _ = session
        .process_inbound_actor_bunch(
            SHIELD_DEVICE_CHANNEL_INDEX,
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
    assert!(session.active_shield_channels.is_some());

    let mount_replies = session
        .process_inbound_actor_bunch(
            MOUNT_CHANNEL_INDEX,
            &ActorBunch {
                open_header: None,
                items: vec![rpc_item(&schemas.device_mount, "ServerStartFire", vec![]).unwrap()],
            },
            schemas,
            &world,
        )
        .unwrap();
    assert!(session.active_shield_channels.is_none());
    assert!(session.is_mounted);
    assert_eq!(mount_replies.len(), 9);
    let ch58_mount =
        ActorBunchCodec::decode_bunch(&mount_replies[7], &schemas.device_mount, None).unwrap();
    assert!(ch58_mount.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Rpc { name, .. } if name == "ClientStartMount"
    )));
    let ch5_mount =
        ActorBunchCodec::decode_bunch(&mount_replies[8], &schemas.pawn_fernando, None).unwrap();
    assert!(ch5_mount.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Bool(true), .. } if name == "r_bIsMounted"
    )));
    assert!(ch5_mount.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property {
            name,
            array_index: 23,
            value: NetValue::Enum(RDS_FIRING),
            ..
        } if name == "r_ReplicatedDeviceState"
    )));
    assert!(ch5_mount.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Float(v), .. }
            if name == "GroundSpeed" && (*v - 595.0).abs() < 1e-3
    )));

    // 4. Firing Flame Lance while mounted auto-dismounts cleanly
    let fire_while_mounted = session
        .process_inbound_actor_bunch(
            FLAME_LANCE_CHANNEL_INDEX,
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
    assert!(!session.is_mounted);
    let ch58_dismount =
        ActorBunchCodec::decode_bunch(&fire_while_mounted[0], &schemas.device_mount, None).unwrap();
    assert!(ch58_dismount.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Rpc { name, .. } if name == "ClientGiveUpMounting"
    )));
    let ch5_dismount =
        ActorBunchCodec::decode_bunch(&fire_while_mounted[1], &schemas.pawn_fernando, None)
            .unwrap();
    assert!(ch5_dismount.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Float(v), .. }
            if name == "GroundSpeed" && (*v - 350.0).abs() < 1e-3
    )));

    // 5. Re-mount then ServerStopFire on ch=58 dismounts cleanly
    let _ = session
        .process_inbound_actor_bunch(
            MOUNT_CHANNEL_INDEX,
            &ActorBunch {
                open_header: None,
                items: vec![rpc_item(&schemas.device_mount, "ServerStartFire", vec![]).unwrap()],
            },
            schemas,
            &world,
        )
        .unwrap();
    assert!(session.is_mounted);
    let stop_mount = session
        .process_inbound_actor_bunch(
            MOUNT_CHANNEL_INDEX,
            &ActorBunch {
                open_header: None,
                items: vec![rpc_item(&schemas.device_mount, "ServerStopFire", vec![]).unwrap()],
            },
            schemas,
            &world,
        )
        .unwrap();
    assert!(!session.is_mounted);
    assert_eq!(stop_mount.len(), 2);

    // 6. Edge-case guards: Mounted -> charged Immortal dismounts & rejects Mount while Immortal
    let _ = session
        .process_inbound_actor_bunch(
            MOUNT_CHANNEL_INDEX,
            &ActorBunch {
                open_header: None,
                items: vec![rpc_item(&schemas.device_mount, "ServerStartFire", vec![]).unwrap()],
            },
            schemas,
            &world,
        )
        .unwrap();
    assert!(session.is_mounted);
    let mounted_imm = session
        .process_inbound_actor_bunch(
            49,
            &ActorBunch {
                open_header: None,
                items: vec![
                    rpc_item(&schemas.device_fernando_immortal, "ServerStartFire", vec![]).unwrap(),
                ],
            },
            schemas,
            &world,
        )
        .unwrap();
    assert!(!session.is_mounted);
    assert!(session.immortal_active);
    assert_eq!(mounted_imm.len(), 4);

    let mount_during_imm = session
        .process_inbound_actor_bunch(
            MOUNT_CHANNEL_INDEX,
            &ActorBunch {
                open_header: None,
                items: vec![rpc_item(&schemas.device_mount, "ServerStartFire", vec![]).unwrap()],
            },
            schemas,
            &world,
        )
        .unwrap();
    assert!(mount_during_imm.is_empty());
    assert!(!session.is_mounted);

    let exp2 = session.immortal_expires_at_secs.unwrap();
    let _ = session.tick_combat(exp2, schemas).unwrap();
    assert!(!session.immortal_active);

    // Mounted -> uncharged Immortal stays mounted
    let _ = session
        .process_inbound_actor_bunch(
            MOUNT_CHANNEL_INDEX,
            &ActorBunch {
                open_header: None,
                items: vec![rpc_item(&schemas.device_mount, "ServerStartFire", vec![]).unwrap()],
            },
            schemas,
            &world,
        )
        .unwrap();
    let uncharged_imm = session
        .process_inbound_actor_bunch(
            49,
            &ActorBunch {
                open_header: None,
                items: vec![
                    rpc_item(&schemas.device_fernando_immortal, "ServerStartFire", vec![]).unwrap(),
                ],
            },
            schemas,
            &world,
        )
        .unwrap();
    assert!(uncharged_imm.is_empty());
    assert!(session.is_mounted);

    // Mounted -> ch=55 Shield dismounts cleanly before Shield open
    let mounted_shield = session
        .process_inbound_actor_bunch(
            SHIELD_DEVICE_CHANNEL_INDEX,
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
    assert!(!session.is_mounted);
    assert!(session.active_shield_channels.is_some());
    assert_eq!(mounted_shield.len(), 9);
    let sh_dismount_pawn =
        ActorBunchCodec::decode_bunch(&mounted_shield[1], &schemas.pawn_fernando, None).unwrap();
    assert!(sh_dismount_pawn.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Float(v), .. }
            if name == "GroundSpeed" && (*v - 350.0).abs() < 1e-3
    )));
    assert!(mounted_shield[2].header.flags.b_open);
}

pub(super) fn verify_item_shop_and_gri_ult_flags(schemas: &ActorReplicationSchemas) {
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
        ReplicatedItem::Property { name, value: NetValue::Bool(true), .. } if name == "r_bCanSpoolUlt"
    )));
    assert!(gri_dec.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Bool(false), .. }
            if name == "r_bUltimatesLocked"
    )));

    assert!(session.is_in_item_shop);
    let ch5_open = open_bunches
        .iter()
        .find(|b| b.header.ch_index == PLAYABLE_PAWN_CHANNEL_INDEX && b.header.flags.b_open)
        .expect("missing ch=5 open bunch");
    let (_, ch5_layout) = schemas.for_channel(PLAYABLE_PAWN_CHANNEL_INDEX).unwrap();
    let ch5_dec =
        ActorBunchCodec::decode_bunch(ch5_open, &schemas.pawn_fernando, Some(ch5_layout)).unwrap();
    assert!(ch5_dec.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Bool(true), .. } if name == "r_bIsInItemShop"
    )));

    let send_move = |sess: &mut ReplicationSession, ts: f32, loc: [f32; 3]| {
        let decoded = ActorBunch {
            open_header: None,
            items: vec![rpc_item(
                &schemas.player_controller,
                "ServerMove",
                vec![
                    rpc_param("TimeStamp", Some(vec![NetValue::Float(ts)])),
                    rpc_param("InAccel", Some(vec![NetValue::Vector([0.0, 0.0, 0.0])])),
                    rpc_param("ClientLoc", Some(vec![NetValue::Vector(loc)])),
                    rpc_param("CompressedFlags", Some(vec![NetValue::Byte(0)])),
                    rpc_param("ClientRoll", Some(vec![NetValue::Byte(0)])),
                    rpc_param("View", Some(vec![NetValue::Int(0)])),
                ],
            )
            .unwrap()],
        };
        sess.process_inbound_actor_bunch(PLAYER_CONTROLLER_CHANNEL_INDEX, &decoded, schemas, &world)
            .unwrap()
    };

    let inside_replies = send_move(&mut session, 1.0, [-224.0, 50.0, 213.0]);
    assert!(session.is_in_item_shop);
    assert_eq!(inside_replies.len(), 1);

    let _ = send_move(&mut session, 1.25, [-224.0, 140.0, 213.0]);
    let exit_replies = send_move(&mut session, 1.50, [-224.0, 200.0, 213.0]);
    assert!(!session.is_in_item_shop);
    assert_eq!(exit_replies.len(), 2);
    let ch5_exit =
        ActorBunchCodec::decode_bunch(&exit_replies[1], &schemas.pawn_fernando, None).unwrap();
    assert!(ch5_exit.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Bool(false), .. }
            if name == "r_bIsInItemShop"
    )));

    let courtyard_replies = send_move(&mut session, 1.75, [-224.0, 250.0, 213.0]);
    assert_eq!(courtyard_replies.len(), 1);

    let mut reentry_ch5_bunches = Vec::new();
    for (ts, y) in [(2.00, 160.0), (2.25, 80.0)] {
        for b in send_move(&mut session, ts, [-224.0, y, 213.0]) {
            if b.header.ch_index == PLAYABLE_PAWN_CHANNEL_INDEX {
                reentry_ch5_bunches.push(b);
            }
        }
    }
    assert!(session.is_in_item_shop);
    assert_eq!(reentry_ch5_bunches.len(), 1);
}

#[test]
fn test_flight041i_item_shop_transition_and_gri_ult_flags_hermetic() {
    verify_item_shop_and_gri_ult_flags(&ActorReplicationSchemas::hermetic());
}

#[test]
fn test_flight041h_ult_shield_mount_hermetic() {
    verify_flight041h_ult_shield_mount_with_schemas(&ActorReplicationSchemas::hermetic());
}

#[test]
fn test_catalog_item_purchases_chronos_haven_nimble_recompute_kit() {
    let schemas = ActorReplicationSchemas::hermetic();
    let world = WorldCollisionScene::hermetic();
    let mut session = ReplicationSession::new();
    session.credits = 1500;
    session.open_real_actor_channels(&schemas).unwrap();

    // 1. Purchase Chronos T1 (9002, cost 300 -> 1200 credits, 10% CDR -> Fireball 6.3s)
    session
        .process_inbound_actor_bunch(
            PLAYER_CONTROLLER_CHANNEL_INDEX,
            &ActorBunch {
                open_header: None,
                items: vec![rpc_item(
                    &schemas.player_controller,
                    "ServerPurchaseItem",
                    vec![
                        rpc_param("nLootTableId", Some(vec![NetValue::Int(1)])),
                        rpc_param("nLootTableItemId", Some(vec![NetValue::Int(9002)])),
                        rpc_param("nItemCount", Some(vec![NetValue::Int(1)])),
                    ],
                )
                .unwrap()],
            },
            &schemas,
            &world,
        )
        .unwrap();
    assert_eq!(session.credits, 1200);
    assert!(session.active_loadout.items.contains(&(ItemId(9002), 1)));
    assert!((session.effective_ability_cooldown(AbilitySlot::Ability1) - 6.3).abs() < 1e-3);

    let fb_cd = session
        .process_inbound_actor_bunch(
            50,
            &ActorBunch {
                open_header: None,
                items: vec![rpc_item(
                    &schemas.device_fernando_inhand,
                    "ServerProjectileFire",
                    vec![],
                )
                .unwrap()],
            },
            &schemas,
            &world,
        )
        .unwrap();
    let dec_fb_cd =
        ActorBunchCodec::decode_bunch(&fb_cd[0], &schemas.device_fernando_inhand, None).unwrap();
    assert!(dec_fb_cd.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Rpc { name, params, .. }
            if name == "ClientStartCooldown"
                && matches!(find_rpc_param(params, "fCooldownTime"), Some(NetValue::Float(v)) if (*v - 6.3).abs() < 1e-3)
    )));

    // 2. Purchase Haven T1 (9003, cost 250 -> 950 credits, max_health = 4830) & Nimble T1 (9004, cost 150 -> speed 374.5)
    let haven_replies = session
        .process_inbound_actor_bunch(
            PLAYER_CONTROLLER_CHANNEL_INDEX,
            &ActorBunch {
                open_header: None,
                items: vec![rpc_item(
                    &schemas.player_controller,
                    "ServerPurchaseItem",
                    vec![
                        rpc_param("nLootTableId", Some(vec![NetValue::Int(1)])),
                        rpc_param("nLootTableItemId", Some(vec![NetValue::Int(9003)])),
                        rpc_param("nItemCount", Some(vec![NetValue::Int(1)])),
                    ],
                )
                .unwrap()],
            },
            &schemas,
            &world,
        )
        .unwrap();
    assert_eq!(session.credits, 950);
    assert!((session.pawn.max_health - 4830.0).abs() < 1e-3);
    let ch5_hp =
        ActorBunchCodec::decode_bunch(&haven_replies[1], &schemas.pawn_fernando, None).unwrap();
    assert!(ch5_hp.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Int(4830), .. } if name == "Health"
    )));

    let nimble_replies = session
        .process_inbound_actor_bunch(
            PLAYER_CONTROLLER_CHANNEL_INDEX,
            &ActorBunch {
                open_header: None,
                items: vec![rpc_item(
                    &schemas.player_controller,
                    "ServerPurchaseItem",
                    vec![
                        rpc_param("nLootTableId", Some(vec![NetValue::Int(1)])),
                        rpc_param("nLootTableItemId", Some(vec![NetValue::Int(9004)])),
                        rpc_param("nItemCount", Some(vec![NetValue::Int(1)])),
                    ],
                )
                .unwrap()],
            },
            &schemas,
            &world,
        )
        .unwrap();
    assert_eq!(session.credits, 800);
    assert!((session.current_ground_speed() - 374.5).abs() < 1e-3);
    let ch5_spd =
        ActorBunchCodec::decode_bunch(&nimble_replies[1], &schemas.pawn_fernando, None).unwrap();
    assert!(ch5_spd.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Float(v), .. }
            if name == "GroundSpeed" && (*v - 374.5).abs() < 1e-3
    )));

    // 3. Invalid non-positive counts (<= 0) for catalog items must be rejected cleanly
    for bad_count in [0, -1] {
        let rejected = session
            .process_inbound_actor_bunch(
                PLAYER_CONTROLLER_CHANNEL_INDEX,
                &ActorBunch {
                    open_header: None,
                    items: vec![rpc_item(
                        &schemas.player_controller,
                        "ServerPurchaseItem",
                        vec![
                            rpc_param("nLootTableId", Some(vec![NetValue::Int(1)])),
                            rpc_param("nLootTableItemId", Some(vec![NetValue::Int(9001)])),
                            rpc_param("nItemCount", Some(vec![NetValue::Int(bad_count)])),
                        ],
                    )
                    .unwrap()],
                },
                &schemas,
                &world,
            )
            .unwrap();
        assert!(rejected.is_empty());
        assert_eq!(session.credits, 800);
        assert!(!session
            .active_loadout
            .items
            .iter()
            .any(|&(id, _)| id == ItemId(9001)));
    }
}
