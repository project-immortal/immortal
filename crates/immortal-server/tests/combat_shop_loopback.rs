// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Loopback tests verifying `?exudp=0` Flame Lance firing, archway damage, reload,
//! `ServerPurchaseItem` shop integration, and `jimhas-op-fernando` preset overrides.

mod common;

use common::{encode_actor_rpc, pcom_handshake_to_join, rpc_param};
use immortal_net::{
    ActorBunch, ActorBunchCodec, ControlMessage, NetValue, ReplicatedItem, Ue3ChannelType,
    PCOM_PREFIX_LEN,
};
use immortal_server::{
    GameServerConfig, SessionConfig, BOT_PRI_CHANNEL_INDEX, FLAME_LANCE_CHANNEL_INDEX,
    FLAME_LANCE_MAX_AMMO, PLAYABLE_PAWN_CHANNEL_INDEX, PLAYER_CONTROLLER_CHANNEL_INDEX,
    PLAYER_PAWN_CHANNEL_INDEX, PRI_CHANNEL_INDEX,
};
use std::net::SocketAddr;

fn flame_lance_start_fire_params() -> Vec<immortal_net::RpcParamValue> {
    vec![
        rpc_param("MovementTimeStamp", Some(vec![NetValue::Float(100.5)])),
        rpc_param(
            "MovementInAccel",
            Some(vec![NetValue::Vector([0.0, 0.0, 0.0])]),
        ),
        rpc_param(
            "MovementClientLoc",
            Some(vec![NetValue::Vector([1450.0, 239.0, 259.0])]),
        ),
        rpc_param("MovementNewFlags", Some(vec![NetValue::Byte(0)])),
        rpc_param("MovementClientRoll", Some(vec![NetValue::Byte(0)])),
        rpc_param("MovementView", Some(vec![NetValue::Int(0)])),
        rpc_param("ClientFireRequestId", Some(vec![NetValue::Int(1)])),
        rpc_param("ClientFireMode", Some(vec![NetValue::Byte(0)])),
        rpc_param("HitActor", None),
        rpc_param("StartTraceX", Some(vec![NetValue::Float(1450.0)])),
        rpc_param("StartTraceY", Some(vec![NetValue::Float(239.0)])),
        rpc_param("StartTraceZ", Some(vec![NetValue::Float(259.0)])),
        rpc_param("EndTraceX", Some(vec![NetValue::Float(1890.0)])),
        rpc_param("EndTraceY", Some(vec![NetValue::Float(239.0)])),
        rpc_param("EndTraceZ", Some(vec![NetValue::Float(259.0)])),
        rpc_param("nCompressedAimVector", Some(vec![NetValue::Int(0)])),
        rpc_param("bFirstBurstShot", Some(vec![NetValue::Bool(true)])),
        rpc_param("fAttackSpeedPercChange", Some(vec![NetValue::Float(1.0)])),
    ]
}

fn purchase_item_params(
    table_id: i32,
    item_id: i32,
    count: i32,
) -> Vec<immortal_net::RpcParamValue> {
    vec![
        rpc_param("nLootTableId", Some(vec![NetValue::Int(table_id)])),
        rpc_param("nLootTableItemId", Some(vec![NetValue::Int(item_id)])),
        rpc_param("nItemCount", Some(vec![NetValue::Int(count)])),
    ]
}

#[tokio::test]
async fn test_exudp0_flame_lance_firing_drains_archway_fernando_and_item_purchase() {
    let config = GameServerConfig {
        bind_addr: SocketAddr::from(([127, 0, 0, 1], 0)),
        upk_dir: None,
        ..Default::default()
    };
    let prefix: [u8; PCOM_PREFIX_LEN] = [0x00, 0x0D, 0xCE, 0x31, 0xC6, 0xF7];
    let mut client = pcom_handshake_to_join(config, prefix).await;
    let schemas = client.schemas.clone();
    let dev_cache = &schemas.device_fernando_inhand;

    // 1. Fire Flame Lance toward archway Fernando -> verify 35 dmg (4565 HP) & -2 ammo (98)
    let fire_bunch = encode_actor_rpc(
        FLAME_LANCE_CHANNEL_INDEX,
        1,
        true,
        dev_cache,
        "ServerStartFire",
        flame_lance_start_fire_params(),
    );
    let first = client
        .send_recv_packet(Some(client.last_server_pkt_id), vec![fire_bunch])
        .await;

    let mut saw_ch4_hp = false;
    let mut saw_ch61_hp = false;
    let mut saw_ch48_ammo = false;
    let mut saw_ch5_ammo = false;
    let mut saw_combat_marshal = false;

    let mut pending_packets = vec![first];
    while !(saw_ch4_hp && saw_ch61_hp && saw_ch48_ammo && saw_ch5_ammo && saw_combat_marshal) {
        let pkt = if let Some(p) = pending_packets.pop() {
            p
        } else {
            client.recv_packet().await
        };
        for b in &pkt.bunches {
            if b.header.ch_type == Ue3ChannelType::Control {
                assert_eq!(b.num_bits, 508);
                let msgs = ControlMessage::decode_all(&b.data, b.num_bits).unwrap();
                if matches!(
                    msgs.as_slice(),
                    [ControlMessage::MarshalPackage { total_size: Some(59), chunk }] if chunk.len() == 59
                ) {
                    saw_combat_marshal = true;
                }
                continue;
            }
            let (cache, _) = schemas.for_channel(b.header.ch_index).unwrap();
            let dec = ActorBunchCodec::decode_bunch(b, cache, None).unwrap();
            match b.header.ch_index {
                PLAYER_PAWN_CHANNEL_INDEX
                    if dec.items.iter().any(|it| matches!(
                        it, ReplicatedItem::Property { name, value: NetValue::Int(4565), .. } if name == "Health"
                    )) =>
                {
                    saw_ch4_hp = true;
                }
                BOT_PRI_CHANNEL_INDEX
                    if dec.items.iter().any(|it| matches!(
                        it, ReplicatedItem::Property { name, value: NetValue::Int(4565), .. } if name == "r_nHealthCurrent"
                    )) =>
                {
                    saw_ch61_hp = true;
                }
                FLAME_LANCE_CHANNEL_INDEX
                    if dec.items.iter().any(|it| matches!(
                        it, ReplicatedItem::Property { name, value: NetValue::Int(98), .. } if name == "r_nAmmoClipCount"
                    )) =>
                {
                    saw_ch48_ammo = true;
                }
                PLAYABLE_PAWN_CHANNEL_INDEX
                    if dec.items.iter().any(|it| matches!(
                        it, ReplicatedItem::Property { name, value: NetValue::Int(98), .. } if name == "r_nInHandCurrentAmmo"
                    )) =>
                {
                    saw_ch5_ammo = true;
                }
                _ => {}
            }
        }
    }

    // 2. Stop fire + reload -> ammo restored to FLAME_LANCE_MAX_AMMO (100)
    let stop_rep = dev_cache
        .fields()
        .find(|f| f.name == "ServerStopFire")
        .unwrap()
        .rep_index;
    let reload_rep = dev_cache
        .fields()
        .find(|f| f.name == "ServerStartReload")
        .unwrap()
        .rep_index;
    let reload_bunch = ActorBunchCodec::encode_to_bunch(
        FLAME_LANCE_CHANNEL_INDEX,
        2,
        true,
        dev_cache,
        &ActorBunch {
            open_header: None,
            items: vec![
                ReplicatedItem::Rpc {
                    rep_index: stop_rep,
                    name: "ServerStopFire".to_string(),
                    params: vec![],
                },
                ReplicatedItem::Rpc {
                    rep_index: reload_rep,
                    name: "ServerStartReload".to_string(),
                    params: vec![],
                },
            ],
        },
    )
    .unwrap();
    let mut pkt_rel = client
        .send_recv_packet(Some(client.last_server_pkt_id), vec![reload_bunch])
        .await;
    loop {
        let found = pkt_rel.bunches.iter().any(|b| {
            b.header.ch_index == FLAME_LANCE_CHANNEL_INDEX
                && ActorBunchCodec::decode_bunch(b, dev_cache, None)
                    .unwrap()
                    .items
                    .iter()
                    .any(|it| {
                        matches!(
                            it,
                            ReplicatedItem::Property { name, value: NetValue::Int(v), .. }
                                if name == "r_nAmmoClipCount" && *v == FLAME_LANCE_MAX_AMMO
                        )
                    })
        });
        if found {
            break;
        }
        pkt_rel = client.recv_packet().await;
    }

    // 3. Legacy/synthetic item purchase -> ch=80 r_nCredits = 250
    let pc_cache = &schemas.player_controller;
    let buy_bunch = encode_actor_rpc(
        PLAYER_CONTROLLER_CHANNEL_INDEX,
        1,
        true,
        pc_cache,
        "ServerPurchaseItem",
        purchase_item_params(1, 1001, 1),
    );
    let s_buy = client
        .send_recv_packet(Some(client.last_server_pkt_id), vec![buy_bunch])
        .await;
    let pri_cache = &schemas.rep_info_player;
    assert!(s_buy.bunches.iter().any(|b| {
        b.header.ch_index == PRI_CHANNEL_INDEX
            && ActorBunchCodec::decode_bunch(b, pri_cache, None)
                .unwrap()
                .items
                .iter()
                .any(|it| matches!(
                    it, ReplicatedItem::Property { name, value: NetValue::Int(250), .. } if name == "r_nCredits"
                ))
    }));

    client.server_handle.shutdown().await.unwrap();
}

#[tokio::test]
async fn test_exudp0_jimhas_op_fernando_preset_loopback() {
    let config = GameServerConfig {
        bind_addr: SocketAddr::from(([127, 0, 0, 1], 0)),
        upk_dir: None,
        session: SessionConfig {
            balance_preset: Some("jimhas-op-fernando".to_string()),
            ..Default::default()
        },
        ..Default::default()
    };
    let prefix: [u8; PCOM_PREFIX_LEN] = [0x00, 0x0E, 0xCE, 0x31, 0xC6, 0xF8];
    let mut client = pcom_handshake_to_join(config, prefix).await;
    let schemas = client.schemas.clone();

    // Verify open bunches reflect jimhas-op-fernando preset overrides (10000 HP, 525 speed, 500 ammo)
    let (pawn_cache, pawn_layout) = schemas.for_channel(PLAYABLE_PAWN_CHANNEL_INDEX).unwrap();
    let ch5_dec = ActorBunchCodec::decode_bunch(
        client
            .actor_open_bunches
            .get(&PLAYABLE_PAWN_CHANNEL_INDEX)
            .unwrap(),
        pawn_cache,
        Some(pawn_layout),
    )
    .unwrap();
    assert!(ch5_dec.items.iter().any(|it| matches!(
        it, ReplicatedItem::Property { name, value: NetValue::Int(10_000), .. } if name == "Health"
    )));
    assert!(ch5_dec.items.iter().any(|it| matches!(
        it, ReplicatedItem::Property { name, value: NetValue::Float(v), .. }
            if name == "GroundSpeed" && (*v - 525.0).abs() < 1e-3
    )));
    assert!(ch5_dec.items.iter().any(|it| matches!(
        it, ReplicatedItem::Property { name, value: NetValue::Int(500), .. } if name == "r_nInHandMaxAmmo"
    )));

    let (dev_cache, dev_layout) = schemas.for_channel(FLAME_LANCE_CHANNEL_INDEX).unwrap();
    let ch48_dec = ActorBunchCodec::decode_bunch(
        client
            .actor_open_bunches
            .get(&FLAME_LANCE_CHANNEL_INDEX)
            .unwrap(),
        dev_cache,
        Some(dev_layout),
    )
    .unwrap();
    assert!(ch48_dec.items.iter().any(|it| matches!(
        it, ReplicatedItem::Property { name, value: NetValue::Int(500), .. } if name == "r_nMaxAmmoClipCount"
    )));
    assert!(ch48_dec.items.iter().any(|it| matches!(
        it, ReplicatedItem::Property { name, value: NetValue::Int(500), .. } if name == "r_nAmmoClipCount"
    )));

    // Flame Lance deals 3x (105 dmg -> 4495 HP) & decrements 500 -> 498 ammo over loopback UDP
    let fire_bunch = encode_actor_rpc(
        FLAME_LANCE_CHANNEL_INDEX,
        1,
        true,
        dev_cache,
        "ServerStartFire",
        flame_lance_start_fire_params(),
    );
    let mut pkt_opt = Some(
        client
            .send_recv_packet(Some(client.last_server_pkt_id), vec![fire_bunch])
            .await,
    );
    let mut saw_op_dmg = false;
    let mut saw_op_ammo = false;
    while !(saw_op_dmg && saw_op_ammo) {
        let pkt = if let Some(p) = pkt_opt.take() {
            p
        } else {
            client.recv_packet().await
        };
        for b in &pkt.bunches {
            if b.header.ch_type != Ue3ChannelType::Actor {
                continue;
            }
            let (cache, _) = schemas.for_channel(b.header.ch_index).unwrap();
            let dec = ActorBunchCodec::decode_bunch(b, cache, None).unwrap();
            if b.header.ch_index == PLAYER_PAWN_CHANNEL_INDEX
                && dec.items.iter().any(|it| matches!(
                    it, ReplicatedItem::Property { name, value: NetValue::Int(4495), .. } if name == "Health"
                ))
            {
                saw_op_dmg = true;
            }
            if b.header.ch_index == FLAME_LANCE_CHANNEL_INDEX
                && dec.items.iter().any(|it| matches!(
                    it, ReplicatedItem::Property { name, value: NetValue::Int(498), .. } if name == "r_nAmmoClipCount"
                ))
            {
                saw_op_ammo = true;
            }
        }
    }

    // Buy catalog item Haven T1 (9003, cost 250) -> credits 250 + Health 10500 replicated on ch=5 & ch=80
    let buy_haven = encode_actor_rpc(
        PLAYER_CONTROLLER_CHANNEL_INDEX,
        1,
        true,
        &schemas.player_controller,
        "ServerPurchaseItem",
        purchase_item_params(1, 9003, 1),
    );
    let s_buy = client
        .send_recv_packet(Some(client.last_server_pkt_id), vec![buy_haven])
        .await;
    assert!(s_buy.bunches.iter().any(|b| {
        b.header.ch_index == PRI_CHANNEL_INDEX
            && ActorBunchCodec::decode_bunch(b, &schemas.rep_info_player, None)
                .unwrap()
                .items
                .iter()
                .any(|it| matches!(
                    it, ReplicatedItem::Property { name, value: NetValue::Int(250), .. } if name == "r_nCredits"
                ))
    }));
    assert!(s_buy.bunches.iter().any(|b| {
        b.header.ch_index == PLAYABLE_PAWN_CHANNEL_INDEX
            && ActorBunchCodec::decode_bunch(b, pawn_cache, None)
                .unwrap()
                .items
                .iter()
                .any(|it| matches!(
                    it, ReplicatedItem::Property { name, value: NetValue::Int(10_500), .. } if name == "Health"
                ))
    }));

    client.server_handle.shutdown().await.unwrap();
}
