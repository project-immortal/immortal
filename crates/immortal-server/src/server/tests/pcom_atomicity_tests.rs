// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Reliable sequence wraparound, mid-packet rollback atomicity, packet split,
//! and `NMT_MapLoaded` hold-invariant tests.

use crate::config::{GameServerConfig, DEFAULT_WELCOME_GAME_CLASS, DEFAULT_WELCOME_LEVEL};
use crate::server::framing::{bunch_wire_bits, pack_ue3_replies};
use crate::server::{ClientSession, GameServer, SessionPhase};
use immortal_net::{
    ue3_handshake_crc, Bunch, ControlMessage, HandshakePhase, HelloRecvReply, Ue3Packet,
    DEFAULT_HANDSHAKE_CHALLENGE, DEFAULT_MAX_PACKET_BITS, DEFAULT_NET_SPEED, HELLO_MIN_LEN,
    HELLO_PAYLOAD_OFFSET, MAX_CHSEQUENCE, PCOM_PREFIX_LEN,
};
use std::net::SocketAddr;

#[tokio::test]
async fn test_pcom_out_of_order_future_reliable_bunch_rejected_and_wraparound() {
    let server = GameServer::bind("127.0.0.1:0".parse().unwrap())
        .await
        .unwrap();
    let client_addr: SocketAddr = "127.0.0.1:54325".parse().unwrap();
    let prefix: [u8; PCOM_PREFIX_LEN] = [0x00, 0x0C, 0x55, 0x66, 0x77, 0x88];

    // 1. Out-of-order seq=2 arriving before seq=1 must suppress ACK and keep state intact
    let mut future_pkt = Ue3Packet::new(prefix, 0);
    future_pkt.bunches.push(Bunch::control(
        2,
        ControlMessage::HandshakeResponse {
            crc_response: ue3_handshake_crc(DEFAULT_HANDSHAKE_CHALLENGE),
        }
        .encode(),
    ));
    let r_future = server
        .handle_datagram(&future_pkt.encode().unwrap(), client_addr)
        .await
        .unwrap();
    assert!(r_future.is_empty());
    {
        let sessions = server.sessions.read().await;
        let sess = sessions.get(&client_addr).unwrap();
        assert_eq!(sess.in_reliable_ctrl, 0);
        assert_eq!(sess.handshake.phase, HandshakePhase::AwaitingHandshakeStart);
        assert_eq!(sess.ctrl_sequence, 1);
        assert_eq!(sess.server_packet_id, 0);
    }

    // 2. seq=1 arrives -> advances cleanly to ChallengeSent
    let mut pkt1 = Ue3Packet::new(prefix, 1);
    pkt1.bunches.push(Bunch::control_open(
        1,
        ControlMessage::HandshakeStart {
            platform_flag: 0x40,
        }
        .encode(),
    ));
    let r1 = server
        .handle_datagram(&pkt1.encode().unwrap(), client_addr)
        .await
        .unwrap();
    let s1 = Ue3Packet::decode(&r1[0]).unwrap();
    let challenge = match ControlMessage::decode(&s1.bunches[0].data).unwrap() {
        ControlMessage::HandshakeChallenge { challenge } => challenge,
        other => panic!("Expected HandshakeChallenge, got {:?}", other),
    };

    // 3. seq=2 arrives in order -> HandshakeComplete
    let mut pkt2 = Ue3Packet::new(prefix, 2);
    pkt2.bunches.push(Bunch::control(
        2,
        ControlMessage::HandshakeResponse {
            crc_response: ue3_handshake_crc(challenge),
        }
        .encode(),
    ));
    let r2 = server
        .handle_datagram(&pkt2.encode().unwrap(), client_addr)
        .await
        .unwrap();
    assert_eq!(
        ControlMessage::decode(&Ue3Packet::decode(&r2[0]).unwrap().bunches[0].data).unwrap(),
        ControlMessage::HandshakeComplete
    );

    // 4. 10-bit modular wraparound: 1023 -> 0 -> 1, and stale 1023 rejected after 0
    {
        let mut sessions = server.sessions.write().await;
        let sess = sessions.get_mut(&client_addr).unwrap();
        sess.in_reliable_ctrl = (MAX_CHSEQUENCE - 1) as u16;
    }

    let mut wrap0 = Ue3Packet::new(prefix, 3);
    wrap0.bunches.push(Bunch::control(
        0,
        ControlMessage::NetSpeed { rate: 30000 }.encode(),
    ));
    let rw0 = server
        .handle_datagram(&wrap0.encode().unwrap(), client_addr)
        .await
        .unwrap();
    assert_eq!(rw0.len(), 1);
    {
        let sessions = server.sessions.read().await;
        let sess = sessions.get(&client_addr).unwrap();
        assert_eq!(sess.in_reliable_ctrl, 0);
        assert_eq!(sess.handshake.net_speed, 30000);
    }

    let mut stale = Ue3Packet::new(prefix, 4);
    stale.bunches.push(Bunch::control(
        MAX_CHSEQUENCE - 1,
        ControlMessage::NetSpeed { rate: 99999 }.encode(),
    ));
    let r_stale = server
        .handle_datagram(&stale.encode().unwrap(), client_addr)
        .await
        .unwrap();
    assert_eq!(r_stale.len(), 1);
    {
        let sessions = server.sessions.read().await;
        let sess = sessions.get(&client_addr).unwrap();
        assert_eq!(sess.in_reliable_ctrl, 0);
        assert_eq!(sess.handshake.net_speed, 30000);
    }

    let mut wrap1 = Ue3Packet::new(prefix, 5);
    wrap1.bunches.push(Bunch::control(
        1,
        ControlMessage::NetSpeed { rate: 48000 }.encode(),
    ));
    let rw1 = server
        .handle_datagram(&wrap1.encode().unwrap(), client_addr)
        .await
        .unwrap();
    assert_eq!(rw1.len(), 1);
    {
        let sessions = server.sessions.read().await;
        let sess = sessions.get(&client_addr).unwrap();
        assert_eq!(sess.in_reliable_ctrl, 1);
        assert_eq!(sess.handshake.net_speed, 48000);
    }
}

#[tokio::test]
async fn test_pcom_multi_bunch_mid_packet_error_is_atomic() {
    let server = GameServer::bind("127.0.0.1:0".parse().unwrap())
        .await
        .unwrap();
    let client_addr: SocketAddr = "127.0.0.1:54326".parse().unwrap();
    let prefix: [u8; PCOM_PREFIX_LEN] = [0x00, 0x0C, 0xAA, 0xBB, 0xCC, 0xDD];

    let mut pkt = Ue3Packet::new(prefix, 0);
    pkt.bunches.push(Bunch::control_open(
        1,
        ControlMessage::HandshakeStart {
            platform_flag: 0x40,
        }
        .encode(),
    ));
    pkt.bunches.push(Bunch::control(
        2,
        ControlMessage::HandshakeResponse {
            crc_response: ue3_handshake_crc(DEFAULT_HANDSHAKE_CHALLENGE) ^ 0x1,
        }
        .encode(),
    ));

    assert!(server
        .handle_datagram(&pkt.encode().unwrap(), client_addr)
        .await
        .is_err());

    let sessions = server.sessions.read().await;
    let sess = sessions.get(&client_addr).unwrap();
    assert_eq!(sess.ctrl_sequence, 1);
    assert_eq!(sess.in_reliable_ctrl, 0);
    assert_eq!(sess.handshake.phase, HandshakePhase::AwaitingHandshakeStart);
    assert_eq!(sess.server_packet_id, 0);
}

#[tokio::test]
async fn test_cpack_hello_send_570_bytes_zero_lo_conn_id_not_misrouted() {
    let server = GameServer::bind("127.0.0.1:0".parse().unwrap())
        .await
        .unwrap();
    let client_addr: SocketAddr = "127.0.0.1:54327".parse().unwrap();

    let mut raw = vec![0u8; HELLO_MIN_LEN];
    raw[0..4].copy_from_slice(&0x0100u32.to_le_bytes());
    raw[HELLO_PAYLOAD_OFFSET] = 0;

    let replies = server.handle_datagram(&raw, client_addr).await.unwrap();
    assert_eq!(replies.len(), 1);
    assert_eq!(
        HelloRecvReply::decode(&replies[0]).unwrap().negotiated_mtu,
        1414
    );
}

#[test]
fn test_pack_ue3_replies_splits_ack_from_near_max_bunch() {
    let addr: SocketAddr = "127.0.0.1:54328".parse().unwrap();
    let mut session = ClientSession::new(
        addr,
        1,
        DEFAULT_WELCOME_LEVEL,
        DEFAULT_WELCOME_GAME_CLASS,
        DEFAULT_NET_SPEED,
    );
    session.pcom_prefix = [0x00, 0x0C, 0x10, 0x20, 0x30, 0x40].into();

    let big_bunch = Bunch::control(1, vec![0xAB; 568]);
    let b_bits = bunch_wire_bits(&big_bunch, DEFAULT_MAX_PACKET_BITS);
    assert!((4579..=4593).contains(&b_bits));

    let packets = pack_ue3_replies(&mut session, 7, vec![big_bunch.clone()]).unwrap();
    assert_eq!(packets.len(), 2);

    let p0 = Ue3Packet::decode(&packets[0]).unwrap();
    assert_eq!(p0.packet_id, 0);
    assert_eq!(p0.acks, vec![7]);
    assert!(p0.bunches.is_empty());

    let p1 = Ue3Packet::decode(&packets[1]).unwrap();
    assert_eq!(p1.packet_id, 1);
    assert!(p1.acks.is_empty());
    assert_eq!(p1.bunches, vec![big_bunch]);
}

#[tokio::test]
async fn test_pcom_map_loaded_flag_set() {
    let config = GameServerConfig {
        bind_addr: SocketAddr::from(([127, 0, 0, 1], 0)),
        ..Default::default()
    };
    let server = GameServer::bind_with_config(config).await.unwrap();
    let src: SocketAddr = "127.0.0.1:54329".parse().unwrap();

    let mut pkt = Ue3Packet::new([0x00, 0x01, 0x02, 0x03, 0x04, 0x05], 0);
    pkt.bunches
        .push(Bunch::control(1, ControlMessage::MapLoaded.encode()));

    let replies = server
        .handle_datagram(&pkt.encode().unwrap(), src)
        .await
        .unwrap();
    assert_eq!(replies.len(), 1);
    let reply_pkt = Ue3Packet::decode(&replies[0]).unwrap();
    assert_eq!(reply_pkt.acks, vec![0]);
    assert!(reply_pkt.bunches.is_empty());

    let sessions = server.sessions.read().await;
    let session = sessions.get(&src).unwrap();
    assert!(session.map_loaded);
    assert_eq!(session.phase, SessionPhase::MapLoaded);
    assert!(!session.replication.channel_opened);
}

#[tokio::test]
async fn test_pcom_map_loaded_mid_packet_error_is_atomic() {
    let server = GameServer::bind("127.0.0.1:0".parse().unwrap())
        .await
        .unwrap();
    let src: SocketAddr = "127.0.0.1:54330".parse().unwrap();
    let prefix: [u8; PCOM_PREFIX_LEN] = [0x00, 0x0C, 0x22, 0x33, 0x44, 0x55];

    let mut pkt = Ue3Packet::new(prefix, 0);
    pkt.bunches
        .push(Bunch::control(1, ControlMessage::MapLoaded.encode()));
    pkt.bunches.push(Bunch::control(
        2,
        ControlMessage::HandshakeResponse {
            crc_response: ue3_handshake_crc(DEFAULT_HANDSHAKE_CHALLENGE) ^ 0x1,
        }
        .encode(),
    ));

    assert!(server
        .handle_datagram(&pkt.encode().unwrap(), src)
        .await
        .is_err());

    let sessions = server.sessions.read().await;
    let session = sessions.get(&src).unwrap();
    assert!(!session.map_loaded);
    assert_eq!(session.phase, SessionPhase::Connected);
    assert_eq!(session.in_reliable_ctrl, 0);
}
