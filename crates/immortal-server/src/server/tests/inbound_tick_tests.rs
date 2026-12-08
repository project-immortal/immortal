// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Inbound actor RPC dispatch, combat tick marshal drain, and `SessionConfig` preset tests.

use crate::config::{GameServerConfig, SessionConfig};
use crate::replication::{BOT_PRI_CHANNEL_INDEX, PLAYER_PAWN_CHANNEL_INDEX, PRI_CHANNEL_INDEX};
use crate::server::session::get_or_insert_session;
use crate::server::{GameServer, SessionPhase};
use immortal_net::{
    ActorBunch, ActorBunchCodec, Bunch, BunchFlags, BunchHeader, ClassNetCacheView, ControlMessage,
    HandshakePhase, NetName, NetStructFieldValue, NetValue, ObjectRef, ReplicatedItem,
    RpcParamValue, Ue3ChannelType, Ue3Packet, ACTOR_CHANNEL_INDEX, PCOM_PREFIX_LEN,
};
use std::net::SocketAddr;

#[tokio::test]
async fn test_pcom_inbound_actor_rpcs_and_unknown_channels_handled_cleanly() {
    let config = GameServerConfig {
        bind_addr: SocketAddr::from(([127, 0, 0, 1], 0)),
        upk_dir: None,
        ..Default::default()
    };
    let server = GameServer::bind_with_config(config).await.unwrap();
    let src: SocketAddr = "127.0.0.1:54331".parse().unwrap();
    let prefix: [u8; PCOM_PREFIX_LEN] = [0x00, 0x0C, 0x33, 0x44, 0x55, 0x66];

    {
        let mut sessions = server.sessions.write().await;
        let sess = get_or_insert_session(&mut sessions, src, &server.config);
        sess.handshake.phase = HandshakePhase::Joined;
        sess.phase = SessionPhase::Replicating;
        let _ = sess
            .replication
            .open_real_actor_channels(&server.schemas)
            .unwrap();
    }

    let pc_cache = &server.schemas.player_controller;
    let pri_cache = &server.schemas.rep_info_player;
    let rpc_id = |cache: &ClassNetCacheView, name: &str| {
        cache.fields().find(|f| f.name == name).unwrap().rep_index
    };

    let ch3_rel_bunch = ActorBunchCodec::encode_to_bunch(
        ACTOR_CHANNEL_INDEX,
        1,
        true,
        pc_cache,
        &ActorBunch {
            open_header: None,
            items: vec![
                ReplicatedItem::Rpc {
                    rep_index: rpc_id(pc_cache, "ServerSetToggleZoom"),
                    name: "ServerSetToggleZoom".to_string(),
                    params: vec![RpcParamValue {
                        name: "bToggleZoom".to_string(),
                        values: Some(vec![NetValue::Bool(true)]),
                    }],
                },
                ReplicatedItem::Rpc {
                    rep_index: rpc_id(pc_cache, "ServerSetAutoPurchase"),
                    name: "ServerSetAutoPurchase".to_string(),
                    params: vec![RpcParamValue {
                        name: "bAutoPurchase".to_string(),
                        values: Some(vec![NetValue::Bool(true)]),
                    }],
                },
                ReplicatedItem::Rpc {
                    rep_index: rpc_id(pc_cache, "ServerUpdateLevelVisibility"),
                    name: "ServerUpdateLevelVisibility".to_string(),
                    params: vec![
                        RpcParamValue {
                            name: "PackageName".to_string(),
                            values: Some(vec![NetValue::Name(NetName::Dynamic {
                                name: "trm_courtyard_abc".to_string(),
                                number: 0,
                            })]),
                        },
                        RpcParamValue {
                            name: "bIsVisible".to_string(),
                            values: Some(vec![NetValue::Bool(true)]),
                        },
                    ],
                },
                ReplicatedItem::Rpc {
                    rep_index: rpc_id(pc_cache, "ServerRequestGraphData"),
                    name: "ServerRequestGraphData".to_string(),
                    params: vec![],
                },
                ReplicatedItem::Rpc {
                    rep_index: rpc_id(pc_cache, "ServerShortTimeout"),
                    name: "ServerShortTimeout".to_string(),
                    params: vec![],
                },
                ReplicatedItem::Rpc {
                    rep_index: rpc_id(pc_cache, "ServerAcknowledgePossession"),
                    name: "ServerAcknowledgePossession".to_string(),
                    params: vec![RpcParamValue {
                        name: "P".to_string(),
                        values: Some(vec![NetValue::Object(ObjectRef::DynamicChannel(4))]),
                    }],
                },
                ReplicatedItem::Rpc {
                    rep_index: rpc_id(pc_cache, "ServerViewSelf"),
                    name: "ServerViewSelf".to_string(),
                    params: vec![RpcParamValue {
                        name: "TransitionParams".to_string(),
                        values: Some(vec![NetValue::Struct(vec![
                            NetStructFieldValue {
                                name: "BlendTime".to_string(),
                                values: vec![NetValue::Float(0.0)],
                            },
                            NetStructFieldValue {
                                name: "BlendFunction".to_string(),
                                values: vec![NetValue::Enum(1)],
                            },
                            NetStructFieldValue {
                                name: "BlendExp".to_string(),
                                values: vec![NetValue::Float(2.0)],
                            },
                            NetStructFieldValue {
                                name: "bLockOutgoing".to_string(),
                                values: vec![NetValue::Bool(false)],
                            },
                        ])]),
                    }],
                },
            ],
        },
    )
    .unwrap();

    let ch80_bunch = ActorBunchCodec::encode_to_bunch(
        PRI_CHANNEL_INDEX,
        1,
        true,
        pri_cache,
        &ActorBunch {
            open_header: None,
            items: vec![
                ReplicatedItem::Rpc {
                    rep_index: rpc_id(pri_cache, "ServerUpdateRemoteUserData"),
                    name: "ServerUpdateRemoteUserData".to_string(),
                    params: vec![
                        RpcParamValue {
                            name: "Device".to_string(),
                            values: Some(vec![NetValue::Struct(vec![
                                NetStructFieldValue {
                                    name: "Valid".to_string(),
                                    values: vec![NetValue::Bool(true)],
                                },
                                NetStructFieldValue {
                                    name: "DeviceCategory".to_string(),
                                    values: vec![NetValue::Enum(0)],
                                },
                                NetStructFieldValue {
                                    name: "DeviceType".to_string(),
                                    values: vec![NetValue::Enum(1)],
                                },
                                NetStructFieldValue {
                                    name: "Id".to_string(),
                                    values: vec![NetValue::Str("dev-0".to_string())],
                                },
                                NetStructFieldValue {
                                    name: "Sharing".to_string(),
                                    values: vec![NetValue::Enum(0)],
                                },
                            ])]),
                        },
                        RpcParamValue {
                            name: "Index".to_string(),
                            values: None,
                        },
                    ],
                },
                ReplicatedItem::Rpc {
                    rep_index: rpc_id(pri_cache, "ServerFinalizeRemoteUserData"),
                    name: "ServerFinalizeRemoteUserData".to_string(),
                    params: vec![
                        RpcParamValue {
                            name: "bGuest".to_string(),
                            values: Some(vec![NetValue::Bool(false)]),
                        },
                        RpcParamValue {
                            name: "Id".to_string(),
                            values: None,
                        },
                    ],
                },
            ],
        },
    )
    .unwrap();

    let unknown_ch_bunch = Bunch::new(
        BunchHeader {
            ch_index: 99,
            ch_type: Ue3ChannelType::Actor,
            flags: BunchFlags {
                b_open: false,
                b_close: false,
                b_reliable: false,
                b_partial: false,
            },
            ch_sequence: 0,
        },
        vec![0xDE, 0xAD, 0xBE, 0xEF],
    );

    let mut p0 = Ue3Packet::new(prefix, 0);
    p0.bunches.push(ch3_rel_bunch);
    p0.bunches.push(ch80_bunch);
    p0.bunches.push(unknown_ch_bunch);
    let r0 = server
        .handle_datagram(&p0.encode().unwrap(), src)
        .await
        .unwrap();
    let s0 = Ue3Packet::decode(&r0[0]).unwrap();
    assert_eq!(s0.acks, vec![0]);
    assert_eq!(s0.bunches.len(), 1);
    assert_eq!(s0.bunches[0].header.ch_type, Ue3ChannelType::Control);
    assert_eq!(s0.bunches[0].num_bits, 3500);

    tokio::time::sleep(std::time::Duration::from_millis(55)).await;
    let ch3_cam_bunch = ActorBunchCodec::encode_to_bunch(
        ACTOR_CHANNEL_INDEX,
        0,
        false,
        pc_cache,
        &ActorBunch {
            open_header: None,
            items: vec![
                ReplicatedItem::Rpc {
                    rep_index: rpc_id(pc_cache, "ServerSetSpectatorLocation"),
                    name: "ServerSetSpectatorLocation".to_string(),
                    params: vec![RpcParamValue {
                        name: "NewLoc".to_string(),
                        values: Some(vec![NetValue::Vector([355.0, 0.0, 203.0])]),
                    }],
                },
                ReplicatedItem::Rpc {
                    rep_index: rpc_id(pc_cache, "ServerUpdateCamera"),
                    name: "ServerUpdateCamera".to_string(),
                    params: vec![
                        RpcParamValue {
                            name: "CamLoc".to_string(),
                            values: Some(vec![NetValue::Vector([105.0, 0.0, 233.0])]),
                        },
                        RpcParamValue {
                            name: "CamPitchAndYaw".to_string(),
                            values: Some(vec![NetValue::Int(1234)]),
                        },
                    ],
                },
            ],
        },
    )
    .unwrap();
    let mut p1 = Ue3Packet::new(prefix, 1);
    p1.bunches.push(ch3_cam_bunch);
    let r1 = server
        .handle_datagram(&p1.encode().unwrap(), src)
        .await
        .unwrap();
    let s1 = Ue3Packet::decode(&r1[0]).unwrap();
    assert_eq!(s1.acks, vec![1]);
    assert_eq!(s1.bunches.len(), 1);
    let ts_dec = ActorBunchCodec::decode_bunch(&s1.bunches[0], pc_cache, None).unwrap();
    assert!(ts_dec.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Float(_), .. } if name == "r_fServerTimeStamp"
    )));

    let sessions = server.sessions.read().await;
    let sess = sessions.get(&src).unwrap();
    assert!(sess.replication.toggle_zoom && sess.replication.auto_purchase);
    assert_eq!(
        sess.replication.visible_sublevels.get("trm_courtyard_abc"),
        Some(&true)
    );
    assert_eq!(
        sess.replication.acknowledged_possession,
        Some(ObjectRef::DynamicChannel(4))
    );
    assert_eq!(sess.replication.remote_user_data_updates, 1);
    assert!(sess.replication.remote_user_data_finalized);
    assert_eq!(
        sess.replication.spectator_location,
        Some([355.0, 0.0, 203.0])
    );
    assert_eq!(sess.replication.camera_location, Some([105.0, 0.0, 233.0]));
    assert_eq!(sess.replication.camera_pitch_yaw, Some(1234));
}

#[tokio::test]
async fn test_tick_active_sessions_drains_burn_dot_combat_message() {
    let server = GameServer::bind("127.0.0.1:0".parse().unwrap())
        .await
        .unwrap();
    let src: SocketAddr = "127.0.0.1:49999".parse().unwrap();

    {
        let mut sessions = server.sessions.write().await;
        let session = get_or_insert_session(&mut sessions, src, &server.config);
        session.phase = SessionPhase::Replicating;
        session.replication.real_channels_opened = true;
        session.replication.playable_pawn_mode = true;
        let now = session.replication.current_server_timestamp();
        session.replication.flame_lance_burn_until_secs = Some(now + 1.0);
        session.replication.flame_lance_next_burn_tick_secs = Some(now - 0.05);
    }

    let outgoing = server.tick_active_sessions().await.unwrap();
    assert_eq!(outgoing.len(), 1);
    assert_eq!(outgoing[0].0, src);

    let mut decoded_bunches = Vec::new();
    for raw_pkt in &outgoing[0].1 {
        decoded_bunches.extend(Ue3Packet::decode(raw_pkt).unwrap().bunches);
    }
    assert!(decoded_bunches
        .iter()
        .any(|b| b.header.ch_index == PLAYER_PAWN_CHANNEL_INDEX));
    assert!(decoded_bunches
        .iter()
        .any(|b| b.header.ch_index == BOT_PRI_CHANNEL_INDEX));

    let ctrl_bunch = decoded_bunches
        .iter()
        .find(|b| b.header.ch_index == 0)
        .expect("expected Channel 0 0x27 COMBAT_MESSAGE bunch from burn tick");
    match ControlMessage::decode(&ctrl_bunch.data).unwrap() {
        ControlMessage::MarshalPackage { chunk, .. } => {
            assert!(chunk.windows(4).any(|w| w == 10774u32.to_le_bytes()));
            assert!(chunk.windows(4).any(|w| w == 15207u32.to_le_bytes()));
            assert!(chunk.windows(4).any(|w| w == 40i32.to_le_bytes()));
        }
        other => panic!("expected MarshalPackage, got {:?}", other),
    }

    let mut sessions = server.sessions.write().await;
    let session = sessions.get_mut(&src).unwrap();
    assert!(session
        .replication
        .take_pending_control_messages()
        .is_empty());
}

#[test]
fn test_session_config_resolved_preset() {
    let default_cfg = SessionConfig::default();
    let retail = default_cfg.resolved_preset();
    assert_eq!(retail.slug, "retail-8-1");
    assert_eq!(retail.kind, immortal_core::PresetKind::RetailBaseline);

    let op_cfg = SessionConfig {
        balance_preset: Some("jimhas-op-fernando".to_string()),
        ..SessionConfig::default()
    };
    let op = op_cfg.resolved_preset();
    assert_eq!(op.slug, "jimhas-op-fernando");
    assert_eq!(op.kind, immortal_core::PresetKind::SandboxOverpowered);

    let unknown_cfg = SessionConfig {
        balance_preset: Some("nonexistent-preset".to_string()),
        ..SessionConfig::default()
    };
    let fallback = unknown_cfg.resolved_preset();
    assert_eq!(fallback.slug, "retail-8-1");
    assert_eq!(fallback.kind, immortal_core::PresetKind::RetailBaseline);
}
