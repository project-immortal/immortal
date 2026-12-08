// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Staged UDP handshake, CRC rejection, duplicate packet idempotency, close bunches,
//! bounded session table, and legacy `CPackUdp` handshake unit tests.

use crate::config::{
    GameServerConfig, DEFAULT_WELCOME_GAME_CLASS, DEFAULT_WELCOME_LEVEL, MAX_SESSIONS,
};
use crate::replication::ReplicationPayload;
use crate::server::{GameServer, SessionPhase};
use immortal_core::ChampionId;
use immortal_net::{
    ue3_handshake_crc, Bunch, ControlMessage, HandshakePhase, HelloRecvReply, HelloSend, PingRecv,
    PingSend, Ue3ChannelType, Ue3Packet, ACTOR_CHANNEL_INDEX, CONTROL_CHANNEL_INDEX,
    CPACK_OP_BUNCH, DEFAULT_ENGINE_MIN_NET_VERSION, DEFAULT_ENGINE_NET_VERSION, DEFAULT_HMAC_KEY,
    PCOM_PREFIX_LEN,
};
use std::net::SocketAddr;

#[tokio::test]
async fn test_flight034_full_staged_udp_handshake_to_welcome_and_join() {
    let config = GameServerConfig {
        bind_addr: SocketAddr::from(([127, 0, 0, 1], 0)),
        ..Default::default()
    };
    let server = GameServer::bind_with_config(config).await.unwrap();
    let client_addr: SocketAddr = "127.0.0.1:54321".parse().unwrap();
    let prefix: [u8; PCOM_PREFIX_LEN] = [0x00, 0x0C, 0xCE, 0x31, 0xC6, 0xF6];

    let pkt0_wire: &[u8] = &[
        0x00, 0x0C, 0xCE, 0x31, 0xC6, 0xF6, 0x00, 0x80, 0x05, 0x40, 0x00, 0x41, 0x01, 0x1A, 0x40,
        0x00, 0x00, 0x00, 0x01,
    ];
    let r0 = server
        .handle_datagram(pkt0_wire, client_addr)
        .await
        .unwrap();
    assert_eq!(r0.len(), 1);
    let s0 = Ue3Packet::decode(&r0[0]).unwrap();
    assert_eq!(s0.pcom_prefix, prefix);
    assert_eq!(s0.packet_id, 0);
    assert_eq!(s0.acks, vec![0]);
    assert_eq!(s0.bunches.len(), 1);
    assert!(!s0.bunches[0].header.flags.b_open);
    assert!(s0.bunches[0].header.flags.b_reliable);
    assert_eq!(s0.bunches[0].header.ch_index, CONTROL_CHANNEL_INDEX);
    assert_eq!(s0.bunches[0].header.ch_type, Ue3ChannelType::Control);
    assert_eq!(s0.bunches[0].header.ch_sequence, 1);
    let challenge = match ControlMessage::decode(&s0.bunches[0].data).unwrap() {
        ControlMessage::HandshakeChallenge { challenge } => challenge,
        other => panic!("Expected HandshakeChallenge, got {:?}", other),
    };

    let mut c1 = Ue3Packet::new(prefix, 1);
    c1.acks.push(0);
    c1.bunches.push(Bunch::control(
        2,
        ControlMessage::HandshakeResponse {
            crc_response: ue3_handshake_crc(challenge),
        }
        .encode(),
    ));
    let r1 = server
        .handle_datagram(&c1.encode().unwrap(), client_addr)
        .await
        .unwrap();
    let s1 = Ue3Packet::decode(&r1[0]).unwrap();
    assert_eq!(s1.packet_id, 1);
    assert_eq!(s1.acks, vec![1]);
    assert_eq!(s1.bunches[0].header.ch_sequence, 2);
    assert_eq!(
        ControlMessage::decode(&s1.bunches[0].data).unwrap(),
        ControlMessage::HandshakeComplete
    );

    let mut c2 = Ue3Packet::new(prefix, 2);
    c2.acks.push(1);
    c2.bunches.push(Bunch::control(
        3,
        ControlMessage::ServerAuthRequest.encode(),
    ));
    let r2 = server
        .handle_datagram(&c2.encode().unwrap(), client_addr)
        .await
        .unwrap();
    let s2 = Ue3Packet::decode(&r2[0]).unwrap();
    assert_eq!(s2.packet_id, 2);
    assert_eq!(s2.acks, vec![2]);
    assert_eq!(s2.bunches[0].header.ch_sequence, 3);
    assert_eq!(
        ControlMessage::decode(&s2.bunches[0].data).unwrap(),
        ControlMessage::client_auth_request_bypass()
    );

    let mut c3 = Ue3Packet::new(prefix, 3);
    c3.acks.push(2);
    c3.bunches.push(Bunch::control(
        4,
        ControlMessage::Hello {
            min_net_ver: DEFAULT_ENGINE_MIN_NET_VERSION,
            net_ver: DEFAULT_ENGINE_NET_VERSION,
            is_little_endian: 1,
        }
        .encode(),
    ));
    let r3 = server
        .handle_datagram(&c3.encode().unwrap(), client_addr)
        .await
        .unwrap();
    let s3 = Ue3Packet::decode(&r3[0]).unwrap();
    assert_eq!(s3.packet_id, 3);
    assert_eq!(s3.acks, vec![3]);
    assert_eq!(s3.bunches[0].header.ch_sequence, 4);
    assert_eq!(
        ControlMessage::decode(&s3.bunches[0].data).unwrap(),
        ControlMessage::Challenge {
            challenge_id: 0,
            challenge: "IMMORTAL".to_string(),
        }
    );

    let mut c4 = Ue3Packet::new(prefix, 4);
    c4.acks.push(3);
    c4.bunches.push(Bunch::control(
        5,
        ControlMessage::NetSpeed { rate: 24000 }.encode(),
    ));
    c4.bunches.push(Bunch::control(
        6,
        ControlMessage::Login {
            client_response: "0".to_string(),
            url: "Shootingrange_P?Name=Player?Team=0?game=TgGame.TgGame_Paladins?GameState=OGS_NoSession?GameMode=0".to_string(),
            unique_id: 0,
            portal_id: 0,
        }
        .encode(),
    ));
    let r4 = server
        .handle_datagram(&c4.encode().unwrap(), client_addr)
        .await
        .unwrap();
    assert!(!r4.is_empty());
    let mut welcome_msgs = Vec::new();
    for (pkt_idx, raw) in r4.iter().enumerate() {
        let pkt = Ue3Packet::decode(raw).unwrap();
        assert_eq!(pkt.pcom_prefix, prefix);
        assert_eq!(pkt.packet_id, 4 + pkt_idx as u16);
        if pkt_idx == 0 {
            assert_eq!(pkt.acks, vec![4]);
        }
        for b in &pkt.bunches {
            assert!(!b.header.flags.b_open);
            assert_eq!(b.header.ch_index, CONTROL_CHANNEL_INDEX);
            welcome_msgs.extend(ControlMessage::decode_all(&b.data, b.num_bits).unwrap());
        }
    }
    let expected_pkg_count = server.schemas().manifest.entries.len();
    assert_eq!(welcome_msgs.len(), expected_pkg_count + 2);
    for msg in &welcome_msgs[..expected_pkg_count] {
        assert!(matches!(msg, ControlMessage::UsesOpt { .. }));
    }
    assert_eq!(
        welcome_msgs[expected_pkg_count],
        ControlMessage::DownloadMgr {
            class_name: "Engine.ChannelDownload".to_string(),
            params: "Enabled".to_string(),
            compression: 0,
        }
    );
    assert_eq!(
        welcome_msgs[expected_pkg_count + 1],
        ControlMessage::Welcome {
            level_name: DEFAULT_WELCOME_LEVEL.to_string(),
            game_name: DEFAULT_WELCOME_GAME_CLASS.to_string(),
        }
    );

    let last_srv_pkt_id = 4 + r4.len() as u16 - 1;
    let mut c5 = Ue3Packet::new(prefix, 5);
    c5.acks.push(last_srv_pkt_id);
    c5.bunches
        .push(Bunch::control(7, ControlMessage::Join.encode()));
    let r5 = server
        .handle_datagram(&c5.encode().unwrap(), client_addr)
        .await
        .unwrap();
    assert_eq!(r5.len(), 1);
    let s5 = Ue3Packet::decode(&r5[0]).unwrap();
    assert_eq!(s5.acks, vec![5]);
    assert!(s5.bunches.is_empty());

    let sessions = server.sessions.read().await;
    let sess = sessions.get(&client_addr).unwrap();
    assert_eq!(sess.phase, SessionPhase::Replicating);
    assert_eq!(sess.handshake.phase, HandshakePhase::Joined);
}

#[tokio::test]
async fn test_pcom_handshake_crc_mismatch_rejected() {
    let server = GameServer::bind("127.0.0.1:0".parse().unwrap())
        .await
        .unwrap();
    let client_addr: SocketAddr = "127.0.0.1:54322".parse().unwrap();
    let prefix: [u8; PCOM_PREFIX_LEN] = [0x00, 0x0C, 0x11, 0x22, 0x33, 0x44];

    let mut c0 = Ue3Packet::new(prefix, 0);
    c0.bunches.push(Bunch::control_open(
        1,
        ControlMessage::HandshakeStart {
            platform_flag: 0x40,
        }
        .encode(),
    ));
    let r0 = server
        .handle_datagram(&c0.encode().unwrap(), client_addr)
        .await
        .unwrap();
    let s0 = Ue3Packet::decode(&r0[0]).unwrap();
    let challenge = match ControlMessage::decode(&s0.bunches[0].data).unwrap() {
        ControlMessage::HandshakeChallenge { challenge } => challenge,
        other => panic!("Expected HandshakeChallenge, got {:?}", other),
    };

    let mut c1_bad = Ue3Packet::new(prefix, 1);
    c1_bad.acks.push(0);
    c1_bad.bunches.push(Bunch::control(
        2,
        ControlMessage::HandshakeResponse {
            crc_response: ue3_handshake_crc(challenge) ^ 0xFF,
        }
        .encode(),
    ));
    assert!(server
        .handle_datagram(&c1_bad.encode().unwrap(), client_addr)
        .await
        .is_err());

    let sessions = server.sessions.read().await;
    let sess = sessions.get(&client_addr).unwrap();
    assert_eq!(sess.handshake.phase, HandshakePhase::ChallengeSent);
    assert_eq!(sess.in_reliable_ctrl, 1);
}

#[tokio::test]
async fn test_pcom_duplicate_packet_idempotent_and_no_ack_storm() {
    let server = GameServer::bind("127.0.0.1:0".parse().unwrap())
        .await
        .unwrap();
    let client_addr: SocketAddr = "127.0.0.1:54323".parse().unwrap();

    let pkt0_wire: &[u8] = &[
        0x00, 0x0C, 0xCE, 0x31, 0xC6, 0xF6, 0x00, 0x80, 0x05, 0x40, 0x00, 0x41, 0x01, 0x1A, 0x40,
        0x00, 0x00, 0x00, 0x01,
    ];
    let r_first = server
        .handle_datagram(pkt0_wire, client_addr)
        .await
        .unwrap();
    assert_eq!(Ue3Packet::decode(&r_first[0]).unwrap().bunches.len(), 1);

    let r_dup = server
        .handle_datagram(pkt0_wire, client_addr)
        .await
        .unwrap();
    assert_eq!(r_dup.len(), 1);
    let s_dup = Ue3Packet::decode(&r_dup[0]).unwrap();
    assert_eq!(s_dup.acks, vec![0]);
    assert!(s_dup.bunches.is_empty());

    let pkt2_wire: &[u8] = &[
        0x00, 0x0C, 0xCE, 0x31, 0xC6, 0xF6, 0x02, 0xC0, 0x00, 0xA0, 0x00, 0x70, 0x00, 0x48, 0x00,
        0x2C, 0x00, 0x02,
    ];
    let r_ack = server
        .handle_datagram(pkt2_wire, client_addr)
        .await
        .unwrap();
    assert!(r_ack.is_empty());
}

#[tokio::test]
async fn test_pcom_client_close_bunch_handled_gracefully() {
    let server = GameServer::bind("127.0.0.1:0".parse().unwrap())
        .await
        .unwrap();
    let client_addr: SocketAddr = "127.0.0.1:54324".parse().unwrap();

    let pkt1_wire: &[u8] = &[
        0x00, 0x0C, 0xCE, 0x31, 0xC6, 0xF6, 0x01, 0xC0, 0x00, 0xA0, 0x00, 0x70, 0x00, 0xD0, 0x00,
        0x10, 0x20, 0x00, 0x20,
    ];
    let replies = server
        .handle_datagram(pkt1_wire, client_addr)
        .await
        .unwrap();
    assert_eq!(replies.len(), 1);
    let s = Ue3Packet::decode(&replies[0]).unwrap();
    assert_eq!(s.acks, vec![1]);
    assert!(s.bunches.is_empty());
}

#[tokio::test]
async fn test_game_server_session_table_bounded() {
    let server = GameServer::bind("127.0.0.1:0".parse().unwrap())
        .await
        .unwrap();
    let pkt2_wire: &[u8] = &[
        0x00, 0x0C, 0xCE, 0x31, 0xC6, 0xF6, 0x02, 0xC0, 0x00, 0xA0, 0x00, 0x70, 0x00, 0x48, 0x00,
        0x2C, 0x00, 0x02,
    ];

    for i in 0..(MAX_SESSIONS + 25) {
        let addr = SocketAddr::from(([127, 0, ((i >> 8) & 0xFF) as u8, 1], 10000 + (i as u16)));
        server.handle_datagram(pkt2_wire, addr).await.unwrap();
    }

    let sessions = server.sessions.read().await;
    assert_eq!(sessions.len(), MAX_SESSIONS);
}

#[tokio::test]
async fn test_game_server_hello_handshake_flow() {
    let config = GameServerConfig {
        bind_addr: SocketAddr::from(([127, 0, 0, 1], 0)),
        ..Default::default()
    };
    let server = GameServer::bind_with_config(config).await.unwrap();
    let client_addr: SocketAddr = "127.0.0.1:45678".parse().unwrap();

    let hello_bytes = HelloSend::build(DEFAULT_HMAC_KEY, 1001, None, 650);
    let replies = server
        .handle_datagram(&hello_bytes, client_addr)
        .await
        .unwrap();
    assert_eq!(
        HelloRecvReply::decode(&replies[0]).unwrap().negotiated_mtu,
        1414
    );

    let ping_bytes = PingSend::new(1, 1000, true).encode();
    let ping_replies = server
        .handle_datagram(&ping_bytes, client_addr)
        .await
        .unwrap();
    let ping_reply = PingRecv::decode(&ping_replies[0]).unwrap();
    assert_eq!((ping_reply.sequence, ping_reply.negotiated_mtu), (1, 1414));

    let nmt_hello = ControlMessage::Hello {
        min_net_ver: DEFAULT_ENGINE_MIN_NET_VERSION,
        net_ver: DEFAULT_ENGINE_NET_VERSION,
        is_little_endian: 1,
    };
    let challenge_replies = server
        .handle_datagram(
            &Bunch::control(1, nmt_hello.encode())
                .encode_cpack_udp()
                .unwrap(),
            client_addr,
        )
        .await
        .unwrap();
    assert_eq!(challenge_replies[0][0], CPACK_OP_BUNCH);
    let ch_bunch = Bunch::decode_cpack_udp(&challenge_replies[0]).unwrap();
    assert_eq!(ch_bunch.header.ch_index, CONTROL_CHANNEL_INDEX);
    assert_eq!(ch_bunch.header.ch_sequence, 1);

    let login_bunch = Bunch::control(
        2,
        ControlMessage::Login {
            client_response: "0".to_string(),
            url: "Shootingrange_P".to_string(),
            unique_id: 10001,
            portal_id: 0,
        }
        .encode(),
    );
    let welcome_replies = server
        .handle_datagram(&login_bunch.encode_cpack_udp().unwrap(), client_addr)
        .await
        .unwrap();
    let w_bunch = Bunch::decode_cpack_udp(&welcome_replies[0]).unwrap();
    assert_eq!(
        ControlMessage::decode(&w_bunch.data).unwrap(),
        ControlMessage::Welcome {
            level_name: DEFAULT_WELCOME_LEVEL.to_string(),
            game_name: DEFAULT_WELCOME_GAME_CLASS.to_string(),
        }
    );

    let join_bunch = Bunch::control(3, ControlMessage::Join.encode());
    let join_replies = server
        .handle_datagram(&join_bunch.encode_cpack_udp().unwrap(), client_addr)
        .await
        .unwrap();
    assert!(join_replies.len() >= 2);
    let open_bunch = Bunch::decode_cpack_udp(&join_replies[0]).unwrap();
    let spawn_bunch = Bunch::decode_cpack_udp(&join_replies[1]).unwrap();
    assert_eq!(open_bunch.header.ch_index, ACTOR_CHANNEL_INDEX);
    assert!(open_bunch.header.flags.b_open);
    let payload = ReplicationPayload::decode(&spawn_bunch.data).unwrap();
    assert!(matches!(
        payload,
        ReplicationPayload::SpawnActor {
            champion_id: ChampionId::Fernando,
            weapon_device_id: 10774,
            ..
        }
    ));
}
