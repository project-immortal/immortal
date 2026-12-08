// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Shared loopback test harness helpers for UE3 / PComNetConn UDP integration tests.

#![allow(dead_code)]

use immortal_net::{
    ue3_handshake_crc, ActorBunch, ActorBunchCodec, BitWriter, Bunch, BunchFlags, BunchHeader,
    ClassNetCacheView, ControlMessage, NetValue, RpcParamValue, Ue3ChannelType, Ue3Packet,
    CONTROL_CHANNEL_INDEX, DEFAULT_ENGINE_MIN_NET_VERSION, DEFAULT_ENGINE_NET_VERSION,
    PCOM_PREFIX_LEN,
};
use immortal_server::{ActorReplicationSchemas, GameServer, GameServerConfig, GameServerHandle};
use std::collections::BTreeMap;
use std::time::Duration;
use tokio::net::UdpSocket;
use tokio::time::timeout;

pub struct ConnectedExUdp0Client {
    pub socket: UdpSocket,
    pub prefix: [u8; PCOM_PREFIX_LEN],
    pub pkt_id: u16,
    pub ctrl_seq: u32,
    pub last_server_pkt_id: u16,
    pub expected_pkg_count: usize,
    pub received_guids: Vec<[u32; 4]>,
    pub saw_download_mgr: bool,
    pub saw_welcome: bool,
    pub actor_open_bunches: BTreeMap<u32, Bunch>,
    pub actor_followup_bunches: BTreeMap<u32, Bunch>,
    pub schemas: ActorReplicationSchemas,
    pub server_handle: GameServerHandle,
}

impl ConnectedExUdp0Client {
    pub async fn send_recv_packet(&mut self, ack: Option<u16>, bunches: Vec<Bunch>) -> Ue3Packet {
        let mut pkt = Ue3Packet::new(self.prefix, self.pkt_id);
        self.pkt_id += 1;
        if let Some(a) = ack {
            pkt.acks.push(a);
        }
        pkt.bunches = bunches;
        self.socket.send(&pkt.encode().unwrap()).await.unwrap();
        let mut buf = [0u8; 2048];
        let n = timeout(Duration::from_millis(500), self.socket.recv(&mut buf))
            .await
            .expect("Timeout waiting for server packet")
            .unwrap();
        let reply = Ue3Packet::decode(&buf[..n]).unwrap();
        self.last_server_pkt_id = reply.packet_id;
        reply
    }

    pub async fn recv_packet(&mut self) -> Ue3Packet {
        let mut buf = [0u8; 2048];
        let n = timeout(Duration::from_millis(500), self.socket.recv(&mut buf))
            .await
            .expect("Timeout waiting for server packet")
            .unwrap();
        let reply = Ue3Packet::decode(&buf[..n]).unwrap();
        self.last_server_pkt_id = reply.packet_id;
        reply
    }

    pub async fn send_ctrl(
        &mut self,
        msg: ControlMessage,
        open: bool,
        ack: Option<u16>,
    ) -> Ue3Packet {
        let seq = self.ctrl_seq;
        self.ctrl_seq += 1;
        let bunch = if open {
            Bunch::control_open(seq, msg.encode())
        } else {
            Bunch::control(seq, msg.encode())
        };
        self.send_recv_packet(ack, vec![bunch]).await
    }
}

pub fn rpc_param(name: &str, values: Option<Vec<NetValue>>) -> RpcParamValue {
    RpcParamValue {
        name: name.to_string(),
        values,
    }
}

pub fn encode_actor_rpc(
    ch_index: u32,
    ch_sequence: u32,
    b_reliable: bool,
    cache: &ClassNetCacheView,
    rpc_name: &str,
    params: Vec<RpcParamValue>,
) -> Bunch {
    let rep_index = cache
        .fields()
        .find(|f| f.name == rpc_name)
        .unwrap_or_else(|| panic!("missing RPC {rpc_name}"))
        .rep_index;
    ActorBunchCodec::encode_to_bunch(
        ch_index,
        ch_sequence,
        b_reliable,
        cache,
        &ActorBunch {
            open_header: None,
            items: vec![immortal_net::ReplicatedItem::Rpc {
                rep_index,
                name: rpc_name.to_string(),
                params,
            }],
        },
    )
    .unwrap()
}

/// Runs the 8-stage `?exudp=0` PComNetConn handshake through `NMT_Join` and captures
/// all 23 initial `UActorChannel` open bunches plus 4 follow-up bunches.
pub async fn pcom_handshake_to_join(
    config: GameServerConfig,
    prefix: [u8; PCOM_PREFIX_LEN],
) -> ConnectedExUdp0Client {
    let schemas = match config.upk_dir.as_deref() {
        Some(dir) => {
            ActorReplicationSchemas::from_upk_dir(dir).expect("Load ActorReplicationSchemas")
        }
        None => ActorReplicationSchemas::hermetic(),
    };
    let expected_pkg_count = schemas.manifest.entries.len();

    let server_handle = GameServer::start(config).expect("Failed to start GameServer");
    let server_addr = server_handle.local_addr();
    let socket = UdpSocket::bind("127.0.0.1:0")
        .await
        .expect("Failed to bind client UdpSocket");
    socket
        .connect(server_addr)
        .await
        .expect("Failed to connect client to GameServer");

    let mut client = ConnectedExUdp0Client {
        socket,
        prefix,
        pkt_id: 0,
        ctrl_seq: 1,
        last_server_pkt_id: 0,
        expected_pkg_count,
        received_guids: Vec::new(),
        saw_download_mgr: false,
        saw_welcome: false,
        actor_open_bunches: BTreeMap::new(),
        actor_followup_bunches: BTreeMap::new(),
        schemas,
        server_handle,
    };

    // 1. 0x1A NMT_HandshakeStart -> 0x1B NMT_HandshakeChallenge
    let s0 = client
        .send_ctrl(
            ControlMessage::HandshakeStart {
                platform_flag: 0x40,
            },
            true,
            None,
        )
        .await;
    let challenge = match ControlMessage::decode(&s0.bunches[0].data).unwrap() {
        ControlMessage::HandshakeChallenge { challenge } => challenge,
        other => panic!("Expected 0x1B HandshakeChallenge, got {other:?}"),
    };

    // 2. 0x1C NMT_HandshakeResponse -> 0x1D NMT_HandshakeComplete
    let s1 = client
        .send_ctrl(
            ControlMessage::HandshakeResponse {
                crc_response: ue3_handshake_crc(challenge),
            },
            false,
            Some(s0.packet_id),
        )
        .await;
    assert_eq!(
        ControlMessage::decode(&s1.bunches[0].data).unwrap(),
        ControlMessage::HandshakeComplete
    );

    // 3. 0x20 NMT_ServerAuthRequest -> 0x1F NMT_ClientAuthRequest(0)
    let s2 = client
        .send_ctrl(ControlMessage::ServerAuthRequest, false, Some(s1.packet_id))
        .await;
    assert_eq!(
        ControlMessage::decode(&s2.bunches[0].data).unwrap(),
        ControlMessage::client_auth_request_bypass()
    );

    // 4. 0x00 NMT_Hello -> 0x03 NMT_Challenge
    let s3 = client
        .send_ctrl(
            ControlMessage::Hello {
                min_net_ver: DEFAULT_ENGINE_MIN_NET_VERSION,
                net_ver: DEFAULT_ENGINE_NET_VERSION,
                is_little_endian: 1,
            },
            false,
            Some(s2.packet_id),
        )
        .await;
    assert!(matches!(
        ControlMessage::decode(&s3.bunches[0].data).unwrap(),
        ControlMessage::Challenge { .. }
    ));

    // 5. 0x04 NMT_Netspeed + 0x05 NMT_Login(UniqueId=0) -> UsesOpt + DownloadMgr + Welcome
    let ns_seq = client.ctrl_seq;
    client.ctrl_seq += 1;
    let login_seq = client.ctrl_seq;
    client.ctrl_seq += 1;
    let mut c4 = Ue3Packet::new(prefix, client.pkt_id);
    client.pkt_id += 1;
    c4.acks.push(s3.packet_id);
    c4.bunches.push(Bunch::control(
        ns_seq,
        ControlMessage::NetSpeed { rate: 24000 }.encode(),
    ));
    c4.bunches.push(Bunch::control(
        login_seq,
        ControlMessage::Login {
            client_response: "0".to_string(),
            url: "Shootingrange_P?Name=Player?Team=0?game=TgGame.TgGame_Paladins".to_string(),
            unique_id: 0,
            portal_id: 0,
        }
        .encode(),
    ));
    client.socket.send(&c4.encode().unwrap()).await.unwrap();

    let mut acks_to_send = Vec::new();
    while !client.saw_welcome {
        let pkt = client.recv_packet().await;
        acks_to_send.push(pkt.packet_id);
        for b in &pkt.bunches {
            for msg in ControlMessage::decode_all(&b.data, b.num_bits).unwrap() {
                match msg {
                    ControlMessage::UsesOpt { guid, .. } => client.received_guids.push(guid),
                    ControlMessage::DownloadMgr {
                        class_name,
                        params,
                        compression,
                    } => {
                        assert_eq!(class_name, "Engine.ChannelDownload");
                        assert_eq!(params, "Enabled");
                        assert_eq!(compression, 0);
                        client.saw_download_mgr = true;
                    }
                    ControlMessage::Welcome {
                        level_name,
                        game_name,
                    } => {
                        assert_eq!(level_name, "shootingrange_p");
                        assert_eq!(game_name, "TgGame.TgGame_Paladins");
                        client.saw_welcome = true;
                    }
                    other => panic!("Unexpected post-login control msg: {other:?}"),
                }
            }
        }
    }
    assert_eq!(client.received_guids.len(), expected_pkg_count);
    assert!(client.saw_download_mgr);

    // 6. 0x08 NMT_Have for every package GUID
    let mut have_writer = BitWriter::new();
    for guid in &client.received_guids {
        ControlMessage::Have {
            guid: *guid,
            generation: 1,
        }
        .encode_into(&mut have_writer)
        .unwrap();
    }
    let have_bits = have_writer.num_bits();
    let have_seq = client.ctrl_seq;
    client.ctrl_seq += 1;
    let have_bunch = Bunch::with_bits(
        BunchHeader {
            ch_index: CONTROL_CHANNEL_INDEX,
            ch_type: Ue3ChannelType::Control,
            flags: BunchFlags {
                b_open: false,
                b_close: false,
                b_reliable: true,
                b_partial: false,
            },
            ch_sequence: have_seq,
        },
        have_bits,
        have_writer.into_bytes(),
    );
    let mut c5 = Ue3Packet::new(prefix, client.pkt_id);
    client.pkt_id += 1;
    c5.acks.append(&mut acks_to_send);
    c5.bunches.push(have_bunch);
    client.socket.send(&c5.encode().unwrap()).await.unwrap();
    let s5 = client.recv_packet().await;
    assert!(s5.bunches.is_empty());

    // 7. 0x2A NMT_MapLoaded
    let s6 = client
        .send_ctrl(ControlMessage::MapLoaded, false, Some(s5.packet_id))
        .await;
    assert!(s6.bunches.is_empty());

    // 8. 0x09 NMT_Join -> receive 23 UActorChannel opens + 4 follow-ups
    let join_seq = client.ctrl_seq;
    client.ctrl_seq += 1;
    let mut c7 = Ue3Packet::new(prefix, client.pkt_id);
    client.pkt_id += 1;
    c7.acks.push(s6.packet_id);
    c7.bunches
        .push(Bunch::control(join_seq, ControlMessage::Join.encode()));
    client.socket.send(&c7.encode().unwrap()).await.unwrap();

    while client.actor_open_bunches.len() < 23 || client.actor_followup_bunches.len() < 4 {
        let pkt = client.recv_packet().await;
        for b in pkt.bunches {
            assert!(b.header.flags.b_reliable);
            match b.header.ch_type {
                Ue3ChannelType::Control => {
                    panic!("NMT_Join must not emit premature Control bunches before actor opens");
                }
                Ue3ChannelType::Actor => {
                    if b.header.flags.b_open {
                        client.actor_open_bunches.insert(b.header.ch_index, b);
                    } else {
                        client.actor_followup_bunches.insert(b.header.ch_index, b);
                    }
                }
                other => panic!("unexpected channel type: {other:?}"),
            }
        }
    }

    client
}
