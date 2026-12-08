// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Loopback tests verifying `?exudp=0` full 8-stage handshake, 23 `UActorChannel` opens +
//! 4 follow-up bunches, `r_fServerTimeStamp` heartbeat, `SEND_INVENTORY`, and `ServerMove`.

mod common;

use common::{encode_actor_rpc, pcom_handshake_to_join, rpc_param};
use immortal_net::{
    ActorBunch, ActorBunchCodec, ControlMessage, NetName, NetValue, ObjectRef, ReplicatedItem,
    Ue3ChannelType, PCOM_PREFIX_LEN,
};
use immortal_server::{
    game_server::detect_default_upk_dir, GameServerConfig, ARCHWAY_FERNANDO_SPAWN_X,
    ARCHWAY_FERNANDO_SPAWN_Y, ARCHWAY_FERNANDO_SPAWN_Z, ARCHWAY_FERNANDO_YAW,
    BOT_PRI_CHANNEL_INDEX, EFFECT_MANAGER_CHANNEL_INDEX, ENEMY_TASK_FORCE_CHANNEL_INDEX, EQP_AUTO,
    FLAME_LANCE_CHANNEL_INDEX, GRI_CHANNEL_INDEX, INVENTORY_MANAGER_CHANNEL_INDEX, PHYS_WALKING,
    PLAYABLE_EFFECT_MANAGER_CHANNEL_INDEX, PLAYABLE_PAWN_CHANNEL_INDEX,
    PLAYER_CONTROLLER_CHANNEL_INDEX, PLAYER_FERNANDO_SPAWN_X, PLAYER_FERNANDO_SPAWN_Y,
    PLAYER_FERNANDO_SPAWN_Z, PLAYER_PAWN_CHANNEL_INDEX, PRI_CHANNEL_INDEX, ROLE_AUTONOMOUS_PROXY,
    STATE_NAME_PLAYER_WALKING, TASK_FORCE_CHANNEL_INDEX, TG_GAME_TYPE_SHOOTING_RANGE,
};
use std::net::SocketAddr;
use std::time::Duration;

fn prop<'a>(bunch: &'a ActorBunch, target_name: &str) -> Option<&'a NetValue> {
    bunch.items.iter().find_map(|it| match it {
        ReplicatedItem::Property { name, value, .. } if name == target_name => Some(value),
        _ => None,
    })
}

fn has_rpc_first(bunch: &ActorBunch, rpc_name: &str, expected: &NetValue) -> bool {
    bunch.items.iter().any(|it| match it {
        ReplicatedItem::Rpc { name, params, .. } if name == rpc_name => params
            .first()
            .and_then(|p| p.values.as_ref())
            .and_then(|v| v.first())
            .is_some_and(|v| v == expected),
        _ => false,
    })
}

fn has_rpc(bunch: &ActorBunch, rpc_name: &str) -> bool {
    bunch
        .items
        .iter()
        .any(|it| matches!(it, ReplicatedItem::Rpc { name, .. } if name == rpc_name))
}

#[tokio::test]
async fn test_exudp0_full_handshake_and_uactor_channel_opens_loopback() {
    run_exudp0_full_handshake_case(GameServerConfig {
        bind_addr: SocketAddr::from(([127, 0, 0, 1], 0)),
        upk_dir: None,
        ..Default::default()
    })
    .await;
}

#[tokio::test]
#[ignore = "requires local Paladins UPKs via IMMORTAL_UPK_DIR"]
async fn test_exudp0_full_handshake_and_uactor_channel_opens_real_upks_loopback() {
    let upk_dir = detect_default_upk_dir()
        .expect("IMMORTAL_UPK_DIR / local Paladins UPK directory required for ignored test");
    assert!(
        upk_dir.join("TgGame.upk").exists(),
        "TgGame.upk not found in {}",
        upk_dir.display()
    );
    run_exudp0_full_handshake_case(GameServerConfig {
        bind_addr: SocketAddr::from(([127, 0, 0, 1], 0)),
        upk_dir: Some(upk_dir),
        ..Default::default()
    })
    .await;
}

async fn run_exudp0_full_handshake_case(config: GameServerConfig) {
    let prefix: [u8; PCOM_PREFIX_LEN] = [0x00, 0x0C, 0xCE, 0x31, 0xC6, 0xF6];
    let mut client = pcom_handshake_to_join(config, prefix).await;
    let schemas = client.schemas.clone();

    for ch in [
        PLAYER_CONTROLLER_CHANNEL_INDEX,
        PLAYER_PAWN_CHANNEL_INDEX,
        PLAYABLE_PAWN_CHANNEL_INDEX,
        EFFECT_MANAGER_CHANNEL_INDEX,
        PLAYABLE_EFFECT_MANAGER_CHANNEL_INDEX,
        INVENTORY_MANAGER_CHANNEL_INDEX,
        FLAME_LANCE_CHANNEL_INDEX,
        TASK_FORCE_CHANNEL_INDEX,
        BOT_PRI_CHANNEL_INDEX,
        ENEMY_TASK_FORCE_CHANNEL_INDEX,
        PRI_CHANNEL_INDEX,
        GRI_CHANNEL_INDEX,
    ] {
        assert!(
            client.actor_open_bunches.contains_key(&ch),
            "Missing ch={ch}"
        );
    }

    let decode_open = |ch: u32| {
        let (cache, layout) = schemas.for_channel(ch).unwrap();
        ActorBunchCodec::decode_bunch(
            client.actor_open_bunches.get(&ch).unwrap(),
            cache,
            Some(layout),
        )
        .unwrap()
    };
    let decode_followup = |ch: u32| {
        let (cache, _) = schemas.for_channel(ch).unwrap();
        ActorBunchCodec::decode_bunch(client.actor_followup_bunches.get(&ch).unwrap(), cache, None)
            .unwrap()
    };

    // ch=3 TgPlayerController open & follow-up
    let pc = decode_open(PLAYER_CONTROLLER_CHANNEL_INDEX);
    let pc_hdr = pc.open_header.as_ref().unwrap();
    assert_eq!(pc_hdr.net_player_index, Some(0));
    assert_eq!(
        pc_hdr.object_ref,
        ObjectRef::Static(schemas.archetypes.tg_player_controller)
    );
    assert_eq!(prop(&pc, "bCollideWorld"), Some(&NetValue::Bool(true)));
    assert_eq!(
        prop(&pc, "Role"),
        Some(&NetValue::Enum(ROLE_AUTONOMOUS_PROXY))
    );
    assert_eq!(prop(&pc, "bNetOwner"), Some(&NetValue::Bool(true)));
    assert_eq!(prop(&pc, "r_bInputEnabled"), Some(&NetValue::Int(1)));
    assert!(has_rpc_first(
        &pc,
        "ClientSetHUD",
        &NetValue::Object(ObjectRef::Static(schemas.archetypes.tg_hud))
    ));
    assert!(has_rpc_first(
        &pc,
        "ClientGotoState",
        &NetValue::Name(NetName::Hardcoded(STATE_NAME_PLAYER_WALKING))
    ));

    let pc_fu = decode_followup(PLAYER_CONTROLLER_CHANNEL_INDEX);
    assert_eq!(
        prop(&pc_fu, "PlayerReplicationInfo"),
        Some(&NetValue::Object(ObjectRef::DynamicChannel(80)))
    );
    assert_eq!(
        prop(&pc_fu, "Pawn"),
        Some(&NetValue::Object(ObjectRef::DynamicChannel(5)))
    );
    assert!(has_rpc_first(
        &pc_fu,
        "ClientRestart",
        &NetValue::Object(ObjectRef::DynamicChannel(5))
    ));
    assert!(has_rpc_first(
        &pc_fu,
        "ClientSetViewTarget",
        &NetValue::Object(ObjectRef::DynamicChannel(5))
    ));
    assert!(matches!(
        prop(&pc_fu, "r_fServerTimeStamp"),
        Some(NetValue::Float(_))
    ));

    // ch=57 TgRepInfo_TaskForce
    let tf = decode_open(TASK_FORCE_CHANNEL_INDEX);
    assert_eq!(
        tf.open_header.as_ref().unwrap().object_ref,
        ObjectRef::Static(schemas.archetypes.tg_rep_info_task_force)
    );
    assert_eq!(prop(&tf, "TeamIndex"), Some(&NetValue::Int(1)));
    assert_eq!(prop(&tf, "r_nTaskForce"), Some(&NetValue::Byte(1)));

    // ch=4 Archway TgPawn_Fernando & follow-up
    let pawn = decode_open(PLAYER_PAWN_CHANNEL_INDEX);
    let pawn_hdr = pawn.open_header.as_ref().unwrap();
    assert_eq!(
        pawn_hdr.object_ref,
        ObjectRef::Static(schemas.archetypes.tg_pawn_fernando)
    );
    assert_eq!(
        pawn_hdr.location,
        Some([
            ARCHWAY_FERNANDO_SPAWN_X,
            ARCHWAY_FERNANDO_SPAWN_Y,
            ARCHWAY_FERNANDO_SPAWN_Z
        ])
    );
    assert_eq!(prop(&pawn, "Health"), Some(&NetValue::Int(4600)));
    assert!(
        matches!(prop(&pawn, "r_fCachedMaxHealth"), Some(NetValue::Float(v)) if (*v - 4600.0).abs() < f32::EPSILON)
    );
    assert_eq!(prop(&pawn, "Physics"), Some(&NetValue::Enum(PHYS_WALKING)));
    assert_eq!(
        prop(&pawn, "Rotation"),
        Some(&NetValue::Rotator([0, ARCHWAY_FERNANDO_YAW, 0]))
    );
    assert_eq!(prop(&pawn, "r_nSkinId"), Some(&NetValue::Int(12203)));
    assert!(prop(&pawn, "Controller").is_none());
    let pawn_fu = decode_followup(PLAYER_PAWN_CHANNEL_INDEX);
    assert_eq!(
        prop(&pawn_fu, "PlayerReplicationInfo"),
        Some(&NetValue::Object(ObjectRef::DynamicChannel(61)))
    );
    assert_eq!(
        prop(&pawn_fu, "r_EffectManager"),
        Some(&NetValue::Object(ObjectRef::DynamicChannel(45)))
    );

    // ch=5 playable TgPawn_Fernando & follow-up
    let play = decode_open(PLAYABLE_PAWN_CHANNEL_INDEX);
    assert_eq!(
        play.open_header.as_ref().unwrap().location,
        Some([
            PLAYER_FERNANDO_SPAWN_X,
            PLAYER_FERNANDO_SPAWN_Y,
            PLAYER_FERNANDO_SPAWN_Z
        ])
    );
    assert_eq!(
        prop(&play, "Controller"),
        Some(&NetValue::Object(ObjectRef::DynamicChannel(3)))
    );
    assert_eq!(
        prop(&play, "Owner"),
        Some(&NetValue::Object(ObjectRef::DynamicChannel(3)))
    );
    assert_eq!(prop(&play, "bNetOwner"), Some(&NetValue::Bool(true)));
    assert_eq!(
        prop(&play, "Role"),
        Some(&NetValue::Enum(ROLE_AUTONOMOUS_PROXY))
    );
    let play_fu = decode_followup(PLAYABLE_PAWN_CHANNEL_INDEX);
    assert_eq!(
        prop(&play_fu, "PlayerReplicationInfo"),
        Some(&NetValue::Object(ObjectRef::DynamicChannel(80)))
    );
    assert_eq!(
        prop(&play_fu, "r_EffectManager"),
        Some(&NetValue::Object(ObjectRef::DynamicChannel(46)))
    );
    assert_eq!(
        prop(&play_fu, "InvManager"),
        Some(&NetValue::Object(ObjectRef::DynamicChannel(47)))
    );
    assert!(has_rpc_first(
        &play_fu,
        "ClientSetActiveWeapon",
        &NetValue::Object(ObjectRef::DynamicChannel(48))
    ));

    // ch=47 InvManager, ch=48 Flame Lance, ch=70 Enemy TF, ch=45/46 EffectManager, ch=61/80 PRI, ch=81 GRI
    let inv = decode_open(INVENTORY_MANAGER_CHANNEL_INDEX);
    assert_eq!(
        inv.open_header.as_ref().unwrap().object_ref,
        ObjectRef::Static(schemas.archetypes.tg_inventory_manager_player)
    );
    let inv_fu = decode_followup(INVENTORY_MANAGER_CHANNEL_INDEX);
    assert_eq!(
        prop(&inv_fu, "InventoryChain"),
        Some(&NetValue::Object(ObjectRef::DynamicChannel(48)))
    );

    let dev = decode_open(FLAME_LANCE_CHANNEL_INDEX);
    assert_eq!(prop(&dev, "r_nDeviceId"), Some(&NetValue::Int(10774)));
    assert_eq!(prop(&dev, "r_eEquippedAt"), Some(&NetValue::Enum(EQP_AUTO)));

    let enemy_tf = decode_open(ENEMY_TASK_FORCE_CHANNEL_INDEX);
    assert_eq!(prop(&enemy_tf, "TeamIndex"), Some(&NetValue::Int(2)));

    for (em_ch, owner_ch) in [
        (EFFECT_MANAGER_CHANNEL_INDEX, PLAYER_PAWN_CHANNEL_INDEX),
        (
            PLAYABLE_EFFECT_MANAGER_CHANNEL_INDEX,
            PLAYABLE_PAWN_CHANNEL_INDEX,
        ),
    ] {
        let em = decode_open(em_ch);
        assert_eq!(
            prop(&em, "r_Owner"),
            Some(&NetValue::Object(ObjectRef::DynamicChannel(owner_ch)))
        );
    }

    let bot_pri = decode_open(BOT_PRI_CHANNEL_INDEX);
    assert_eq!(
        prop(&bot_pri, "PlayerName"),
        Some(&NetValue::Str("Fernando".to_string()))
    );
    assert_eq!(prop(&bot_pri, "bBot"), Some(&NetValue::Bool(true)));

    let pri = decode_open(PRI_CHANNEL_INDEX);
    assert_eq!(
        prop(&pri, "PlayerName"),
        Some(&NetValue::Str("Player".to_string()))
    );
    assert_eq!(prop(&pri, "r_nCredits"), Some(&NetValue::Int(500)));

    let gri = decode_open(GRI_CHANNEL_INDEX);
    assert_eq!(prop(&gri, "bMatchHasBegun"), Some(&NetValue::Bool(true)));
    assert_eq!(
        prop(&gri, "GameClass"),
        Some(&NetValue::Object(ObjectRef::Static(
            schemas.archetypes.tg_game_paladins
        )))
    );
    assert_eq!(
        prop(&gri, "r_GameType"),
        Some(&NetValue::Enum(TG_GAME_TYPE_SHOOTING_RANGE))
    );

    // 9. Spectator/Camera RPCs -> r_fServerTimeStamp heartbeat
    let pc_cache = &schemas.player_controller;
    tokio::time::sleep(Duration::from_millis(55)).await;
    let spec_rep = pc_cache
        .fields()
        .find(|f| f.name == "ServerSetSpectatorLocation")
        .unwrap()
        .rep_index;
    let cam_rep = pc_cache
        .fields()
        .find(|f| f.name == "ServerUpdateCamera")
        .unwrap()
        .rep_index;
    let c2s_actor_bunch = ActorBunchCodec::encode_to_bunch(
        PLAYER_CONTROLLER_CHANNEL_INDEX,
        0,
        false,
        pc_cache,
        &ActorBunch {
            open_header: None,
            items: vec![
                ReplicatedItem::Rpc {
                    rep_index: spec_rep,
                    name: "ServerSetSpectatorLocation".to_string(),
                    params: vec![rpc_param(
                        "NewLoc",
                        Some(vec![NetValue::Vector([-224.0, 0.0, 203.0])]),
                    )],
                },
                ReplicatedItem::Rpc {
                    rep_index: cam_rep,
                    name: "ServerUpdateCamera".to_string(),
                    params: vec![
                        rpc_param("CamLoc", Some(vec![NetValue::Vector([-474.0, 0.0, 233.0])])),
                        rpc_param("CamPitchAndYaw", None),
                    ],
                },
            ],
        },
    )
    .unwrap();
    let s8 = client
        .send_recv_packet(Some(client.last_server_pkt_id), vec![c2s_actor_bunch])
        .await;
    assert_eq!(s8.bunches.len(), 1);
    let ts_dec = ActorBunchCodec::decode_bunch(&s8.bunches[0], pc_cache, None).unwrap();
    assert!(matches!(prop(&ts_dec, "r_fServerTimeStamp"), Some(NetValue::Float(v)) if *v >= 96.0));

    // 9b. ServerAcknowledgePossession -> 3500-bit SEND_INVENTORY
    let ack_possess_bunch = encode_actor_rpc(
        PLAYER_CONTROLLER_CHANNEL_INDEX,
        0,
        false,
        pc_cache,
        "ServerAcknowledgePossession",
        vec![rpc_param(
            "P",
            Some(vec![NetValue::Object(ObjectRef::DynamicChannel(
                PLAYABLE_PAWN_CHANNEL_INDEX,
            ))]),
        )],
    );
    let s8b = client
        .send_recv_packet(Some(s8.packet_id), vec![ack_possess_bunch])
        .await;
    let inv_bunch = s8b
        .bunches
        .iter()
        .find(|b| b.header.ch_type == Ue3ChannelType::Control)
        .expect("Expected SEND_INVENTORY MarshalPackage");
    assert_eq!(inv_bunch.num_bits, 3500);
    let inv_msgs = ControlMessage::decode_all(&inv_bunch.data, inv_bunch.num_bits).unwrap();
    assert!(
        matches!(inv_msgs.as_slice(), [ControlMessage::MarshalPackage { total_size: Some(433), chunk }] if chunk.len() == 433)
    );

    // 10. Valid ServerMove -> ClientAckGoodMove + idempotent SEND_INVENTORY refresh
    let move_params = |ts: f32, accel: [f32; 3], loc: [f32; 3]| {
        vec![
            rpc_param("TimeStamp", Some(vec![NetValue::Float(ts)])),
            rpc_param("InAccel", Some(vec![NetValue::Vector(accel)])),
            rpc_param("ClientLoc", Some(vec![NetValue::Vector(loc)])),
            rpc_param("MoveFlags", Some(vec![NetValue::Byte(0)])),
            rpc_param("ClientRoll", Some(vec![NetValue::Byte(0)])),
            rpc_param("View", Some(vec![NetValue::Int(0)])),
        ]
    };
    let valid_move = encode_actor_rpc(
        PLAYER_CONTROLLER_CHANNEL_INDEX,
        0,
        false,
        pc_cache,
        "ServerMove",
        move_params(
            100.5,
            [400.0, 0.0, 0.0],
            [
                PLAYER_FERNANDO_SPAWN_X + 10.0,
                PLAYER_FERNANDO_SPAWN_Y,
                PLAYER_FERNANDO_SPAWN_Z,
            ],
        ),
    );
    let s9 = client
        .send_recv_packet(Some(s8b.packet_id), vec![valid_move])
        .await;
    assert_eq!(s9.bunches.len(), 2);
    assert!(has_rpc(
        &ActorBunchCodec::decode_bunch(&s9.bunches[0], pc_cache, None).unwrap(),
        "ClientAckGoodMove"
    ));
    assert_eq!(s9.bunches[1].num_bits, 3500);

    // 11. Teleport ServerMove -> ShortClientAdjustPosition without SEND_INVENTORY re-emit
    let teleport_move = encode_actor_rpc(
        PLAYER_CONTROLLER_CHANNEL_INDEX,
        0,
        false,
        pc_cache,
        "ServerMove",
        move_params(
            100.516,
            [0.0, 0.0, 0.0],
            [9999.0, 0.0, PLAYER_FERNANDO_SPAWN_Z],
        ),
    );
    let s10 = client
        .send_recv_packet(Some(s9.packet_id), vec![teleport_move])
        .await;
    assert!(!s10
        .bunches
        .iter()
        .any(|b| b.header.ch_type == Ue3ChannelType::Control));
    assert!(has_rpc(
        &ActorBunchCodec::decode_bunch(&s10.bunches[0], pc_cache, None).unwrap(),
        "ShortClientAdjustPosition"
    ));

    client.server_handle.shutdown().await.unwrap();
}
