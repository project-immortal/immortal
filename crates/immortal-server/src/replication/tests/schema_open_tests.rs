// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! `CAP-04` channel-open wire roundtrip tests and `BalancePreset` baseline/override checks.

use crate::config::SessionConfig;
use crate::replication::*;
use immortal_core::{ChampionId, Rotator, Vector3};
use immortal_entities::champions::fernando;
use immortal_entities::presets::jimhas_op_fernando;
use immortal_net::{ActorBunchCodec, NetName, NetValue, ObjectRef, ReplicatedItem, Ue3ChannelType};
use std::collections::BTreeMap;

pub(super) fn verify_cap04_actor_channel_opens(schemas: &ActorReplicationSchemas) {
    let mut session = ReplicationSession::new();
    session.playable_pawn_mode = false;
    let bunches = session.open_real_actor_channels(schemas).unwrap();
    assert_eq!(bunches.len(), 9);
    assert!(session.real_channels_opened);

    let mut open_by_ch = BTreeMap::new();
    let mut followups_by_ch = BTreeMap::new();
    for b in &bunches {
        assert!(b.header.flags.b_reliable);
        assert_eq!(b.header.ch_type, Ue3ChannelType::Actor);
        let (cache, layout) = schemas
            .for_channel(b.header.ch_index)
            .expect("Channel schema must exist");
        let dec = ActorBunchCodec::decode_bunch(b, cache, b.header.flags.b_open.then_some(layout))
            .expect("ActorBunchCodec must decode with 0 leftover bits");
        if b.header.flags.b_open {
            assert_eq!(b.header.ch_sequence, 1);
            open_by_ch.insert(b.header.ch_index, dec);
        } else {
            assert_eq!(b.header.ch_sequence, 2);
            followups_by_ch.insert(b.header.ch_index, dec);
        }
    }

    // ch=3: TgPlayerController open + HUD + 9 sublevels + ClientGotoState(Hard(920))
    let pc = open_by_ch.get(&PLAYER_CONTROLLER_CHANNEL_INDEX).unwrap();
    let pc_hdr = pc.open_header.as_ref().unwrap();
    assert_eq!(
        pc_hdr.object_ref,
        ObjectRef::Static(schemas.archetypes.tg_player_controller)
    );
    assert_eq!(pc_hdr.location, Some([-224.0, 0.0, 203.0]));
    assert_eq!(pc_hdr.net_player_index, Some(0));
    assert!(pc.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Bool(true), .. } if name == "bCollideWorld"
    )));
    assert!(pc.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Enum(2), .. } if name == "Role"
    )));
    assert!(pc.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Bool(true), .. } if name == "bNetOwner"
    )));
    let input_count = pc
        .items
        .iter()
        .filter(|it| {
            matches!(
                it,
                ReplicatedItem::Property { name, value: NetValue::Int(1), .. }
                    if name == "r_bInputEnabled"
            )
        })
        .count();
    assert_eq!(input_count, 20);

    let rpc_names: Vec<&str> = pc
        .items
        .iter()
        .filter_map(|it| match it {
            ReplicatedItem::Rpc { name, .. } => Some(name.as_str()),
            _ => None,
        })
        .collect();
    let mut expected_rpcs = vec![
        "ClientSetReadyState",
        "ClientCapBandwidth",
        "ClientVoiceHandshakeComplete",
        "ClientSetHUD",
        "ClientSetSecondaryHUD",
    ];
    expected_rpcs.extend(std::iter::repeat_n("ClientUpdateLevelStreamingStatus", 9));
    expected_rpcs.extend([
        "ClientFlushLevelStreaming",
        "ClientSetOnlineStatus",
        "ClientStartNetworkedVoice",
        "ClientGotoState",
    ]);
    assert_eq!(rpc_names, expected_rpcs);

    assert!(pc.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Rpc { name, params, .. }
            if name == "ClientSetHUD"
                && matches!(
                    params.first().and_then(|p| p.values.as_ref()).and_then(|v| v.first()),
                    Some(NetValue::Object(ObjectRef::Static(id)))
                        if *id == schemas.archetypes.tg_hud
                )
    )));
    assert!(pc.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Rpc { name, params, .. }
            if name == "ClientGotoState"
                && matches!(
                    params.first().and_then(|p| p.values.as_ref()).and_then(|v| v.first()),
                    Some(NetValue::Name(NetName::Hardcoded(920)))
                )
    )));

    // ch=3 follow-up: PRI + r_fServerTimeStamp
    let pc_followup = followups_by_ch
        .get(&PLAYER_CONTROLLER_CHANNEL_INDEX)
        .unwrap();
    assert!(pc_followup.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property {
            name,
            value: NetValue::Object(ObjectRef::DynamicChannel(80)),
            ..
        } if name == "PlayerReplicationInfo"
    )));
    assert!(pc_followup.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Float(_), .. }
            if name == "r_fServerTimeStamp"
    )));

    // ch=57: TgRepInfo_TaskForce
    let tf = open_by_ch.get(&TASK_FORCE_CHANNEL_INDEX).unwrap();
    assert_eq!(
        tf.open_header.as_ref().unwrap().object_ref,
        ObjectRef::Static(schemas.archetypes.tg_rep_info_task_force)
    );
    assert!(tf.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Int(1), .. } if name == "TeamIndex"
    )));
    assert!(tf.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Byte(1), .. } if name == "r_nTaskForce"
    )));

    // ch=4: Archway TgPawn_Fernando (unpossessed, NO Controller = chan(3))
    let pawn = open_by_ch.get(&PLAYER_PAWN_CHANNEL_INDEX).unwrap();
    let pawn_hdr = pawn.open_header.as_ref().unwrap();
    assert_eq!(
        pawn_hdr.object_ref,
        ObjectRef::Static(schemas.archetypes.tg_pawn_fernando)
    );
    assert_eq!(pawn_hdr.location, Some([1890.0, 239.0, 259.0]));
    assert_eq!(pawn_hdr.rotation, None);
    assert_eq!(pawn_hdr.net_player_index, None);
    assert!(!pawn.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, .. } if name == "Controller"
    )));
    assert!(pawn.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Bool(true), .. } if name == "bNetRelevant"
    )));
    assert!(pawn.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Rotator([0, 64512, 0]), .. }
            if name == "Rotation"
    )));
    assert!(pawn.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Enum(1), .. } if name == "Physics"
    )));
    assert!(pawn.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Int(4600), .. } if name == "Health"
    )));
    assert!(pawn.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Float(v), .. }
            if name == "r_fCachedMaxHealth" && (*v - 4600.0).abs() < f32::EPSILON
    )));
    assert!(pawn.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Int(12203), .. } if name == "r_nSkinId"
    )));
    assert!(pawn.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Int(13173), .. }
            if name == "r_nWeaponSkinId"
    )));
    assert!(pawn.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, array_index: 1, value: NetValue::Struct(_), .. }
            if name == "r_EquipDeviceInfo"
    )));

    // ch=4 follow-up: PlayerReplicationInfo = DynamicChannel(61)
    let pawn_followup = followups_by_ch.get(&PLAYER_PAWN_CHANNEL_INDEX).unwrap();
    assert!(pawn_followup.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property {
            name,
            value: NetValue::Object(ObjectRef::DynamicChannel(61)),
            ..
        } if name == "PlayerReplicationInfo"
    )));

    // ch=61: Bot TgRepInfo_Player ("Fernando")
    let bot_pri = open_by_ch.get(&BOT_PRI_CHANNEL_INDEX).unwrap();
    assert!(bot_pri.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Str(s), .. }
            if name == "PlayerName" && s == "Fernando"
    )));
    assert!(bot_pri.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Bool(true), .. } if name == "bBot"
    )));
    assert!(bot_pri.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property {
            name,
            value: NetValue::Object(ObjectRef::DynamicChannel(TASK_FORCE_CHANNEL_INDEX)),
            ..
        } if name == "Team"
    )));
    assert!(bot_pri.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property {
            name,
            value: NetValue::Object(ObjectRef::DynamicChannel(57)),
            ..
        } if name == "r_TaskForce"
    )));
    assert!(bot_pri.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property {
            name,
            value: NetValue::Object(ObjectRef::DynamicChannel(4)),
            ..
        } if name == "r_PawnOwner"
    )));

    // ch=80: Local TgRepInfo_Player
    let pri = open_by_ch.get(&PRI_CHANNEL_INDEX).unwrap();
    assert!(pri.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Str(s), .. }
            if name == "PlayerName" && s == "Player"
    )));
    assert!(pri.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Bool(true), .. }
            if name == "bIsSpectator"
    )));
    assert!(pri.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Bool(true), .. }
            if name == "bOnlySpectator"
    )));
    assert!(pri.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Int(256), .. } if name == "PlayerID"
    )));
    assert!(pri.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Int(500), .. } if name == "r_nCredits"
    )));
    assert!(pri.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Int(500), .. }
            if name == "r_nEarnedCredits"
    )));

    // ch=81: TgRepInfo_Game
    let gri = open_by_ch.get(&GRI_CHANNEL_INDEX).unwrap();
    assert!(gri.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Bool(true), .. }
            if name == "bMatchHasBegun"
    )));
    assert!(gri.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property {
            name,
            value: NetValue::Object(ObjectRef::Static(id)),
            ..
        } if name == "GameClass" && *id == schemas.archetypes.tg_game_paladins
    )));
    assert!(gri.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Enum(7), .. } if name == "r_GameType"
    )));
    assert!(gri.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Bool(true), .. }
            if name == "r_bLoadoutSelectionEnabled"
    )));
}

#[test]
fn test_real_uactor_channel_open_bunches_hermetic_roundtrip() {
    let schemas = ActorReplicationSchemas::hermetic();
    assert!(!schemas.from_real_upk);
    assert_eq!(schemas.manifest.entries.len(), 9);
    assert_eq!(schemas.player_controller.max_index, 303);
    assert_eq!(schemas.pawn_fernando.max_index, 264);
    assert_eq!(schemas.rep_info_player.max_index, 150);
    assert_eq!(schemas.rep_info_game.max_index, 198);
    assert_eq!(schemas.rep_info_task_force.max_index, 42);
    assert_eq!(schemas.inventory_manager.max_index, 29);
    assert_eq!(schemas.device_fernando_inhand.max_index, 88);
    verify_cap04_actor_channel_opens(&schemas);
}

#[test]
fn test_pawn_actor_from_kit_and_preset_channel_replication() {
    let schemas = ActorReplicationSchemas::hermetic();

    // Retail 8.1 baseline parity
    let retail_sess = ReplicationSession::new();
    assert_eq!(retail_sess.preset_slug, "retail-8-1");
    assert_eq!(retail_sess.pawn.max_health, 4600.0);
    assert_eq!(retail_sess.flame_lance_ammo, 100);
    assert!((retail_sess.current_ground_speed() - 350.0).abs() < 1e-3);

    // jimhas-op-fernando preset overrides replicated actor open bunches cleanly
    let op_cfg = SessionConfig {
        balance_preset: Some(jimhas_op_fernando::SPEC.slug.to_string()),
        ..Default::default()
    };
    let op_kit = op_cfg.resolve_kit(&fernando::SPEC);
    let op_pawn = PawnActor::from_kit(
        &fernando::SPEC,
        &op_kit,
        PLAYER_FERNANDO_PAWN_ID as u32,
        FERNANDO_DEFAULT_TEAM,
        Vector3::new(
            PLAYER_FERNANDO_SPAWN_X,
            PLAYER_FERNANDO_SPAWN_Y,
            PLAYER_FERNANDO_SPAWN_Z,
        ),
        Rotator::default(),
    );
    assert_eq!(op_pawn.champion_id, ChampionId::FERNANDO);
    assert!((op_pawn.max_health - 10_000.0).abs() < 1e-3);

    let mut op_sess = ReplicationSession::with_config(&op_cfg);
    assert_eq!(op_sess.preset_slug, "jimhas-op-fernando");
    assert_eq!(op_sess.effective_max_ammo(), 500);
    assert_eq!(op_sess.flame_lance_ammo, 500);
    assert!((op_sess.current_ground_speed() - 525.0).abs() < 1e-3);

    let open_bunches = op_sess.open_real_actor_channels(&schemas).unwrap();
    let ch5_open = open_bunches
        .iter()
        .find(|b| b.header.ch_index == PLAYABLE_PAWN_CHANNEL_INDEX && b.header.flags.b_open)
        .unwrap();
    let (_, ch5_layout) = schemas.for_channel(PLAYABLE_PAWN_CHANNEL_INDEX).unwrap();
    let dec_ch5 =
        ActorBunchCodec::decode_bunch(ch5_open, &schemas.pawn_fernando, Some(ch5_layout)).unwrap();
    assert!(dec_ch5.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Int(10_000), .. } if name == "Health"
    )));
    assert!(dec_ch5.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Float(v), .. }
            if name == "GroundSpeed" && (*v - 525.0).abs() < 1e-3
    )));
    assert!(dec_ch5.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, array_index: 8, value: NetValue::Float(v), .. }
            if name == "r_CurrentPropValues" && (*v - 525.0).abs() < 1e-3
    )));
    assert!(dec_ch5.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, array_index: 17, value: NetValue::Float(v), .. }
            if name == "r_CurrentPropValues" && (*v - 10_000.0).abs() < 1e-3
    )));
    assert!(dec_ch5.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Int(500), .. } if name == "r_nInHandMaxAmmo"
    )));

    let ch48_open = open_bunches
        .iter()
        .find(|b| b.header.ch_index == FLAME_LANCE_CHANNEL_INDEX && b.header.flags.b_open)
        .unwrap();
    let (_, ch48_layout) = schemas.for_channel(FLAME_LANCE_CHANNEL_INDEX).unwrap();
    let dec_ch48 = ActorBunchCodec::decode_bunch(
        ch48_open,
        &schemas.device_fernando_inhand,
        Some(ch48_layout),
    )
    .unwrap();
    assert!(dec_ch48.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Int(500), .. }
            if name == "r_nMaxAmmoClipCount"
    )));
    assert!(dec_ch48.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Int(500), .. } if name == "r_nAmmoClipCount"
    )));
}
