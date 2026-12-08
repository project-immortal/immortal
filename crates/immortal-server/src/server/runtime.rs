// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Tokio UDP game server loop, combat tick timer, and legacy `CPackUdp` / dedicated dispatch.

use super::framing::pack_ue3_replies_opt_ack;
use super::session::{
    derive_dedicated_session_material, get_or_insert_session, ClientSession, SessionPhase,
};
use super::upk_cache::{resolve_schemas, resolve_world_collision_for_map};
use crate::config::GameServerConfig;
use crate::replication::ActorReplicationSchemas;
use crate::world::WorldCollisionScene;
use anyhow::{anyhow, Result};
use immortal_net::{
    current_time_millis, parse_cpack_udp, Bunch, CPackUdpPacket, ControlMessage,
    DedicatedControlFrame, HelloRecvReply, PingRecv, Ue3Packet, DEFAULT_MAX_PACKET,
    EXUDP_MAX_PACKET_BITS, HELLO_MIN_LEN, HELLO_PAYLOAD_OFFSET, PCOM_PREFIX_LEN,
};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::net::UdpSocket;
use tokio::sync::{broadcast, RwLock};
use tracing::{debug, error, info, warn};

/// Handle allowing graceful shutdown and inspection of running Game Server.
pub struct GameServerHandle {
    shutdown_tx: broadcast::Sender<()>,
    local_addr: SocketAddr,
    join_handle: tokio::task::JoinHandle<Result<()>>,
}

impl GameServerHandle {
    pub fn local_addr(&self) -> SocketAddr {
        self.local_addr
    }

    pub async fn shutdown(self) -> Result<()> {
        let _ = self.shutdown_tx.send(());
        match self.join_handle.await {
            Ok(res) => res,
            Err(e) => Err(anyhow!("Game server task join error: {}", e)),
        }
    }
}

/// Cleanroom Unreal Engine 3 UDP Game Server.
pub struct GameServer {
    pub(crate) socket: Arc<UdpSocket>,
    pub(crate) config: Arc<GameServerConfig>,
    pub(crate) schemas: Arc<ActorReplicationSchemas>,
    pub(crate) world: Arc<WorldCollisionScene>,
    pub(crate) sessions: Arc<RwLock<HashMap<SocketAddr, ClientSession>>>,
}

impl GameServer {
    pub async fn bind(addr: SocketAddr) -> Result<Self> {
        let config = GameServerConfig {
            bind_addr: addr,
            ..Default::default()
        };
        Self::bind_with_config(config).await
    }

    pub async fn bind_with_config(config: GameServerConfig) -> Result<Self> {
        let schemas = resolve_schemas(config.upk_dir.as_deref())?;
        let world = resolve_world_collision_for_map(
            config.upk_dir.as_deref(),
            config.session.resolved_map(),
        )?;
        let socket = UdpSocket::bind(config.bind_addr).await?;
        info!(
            "🎮 Game Server UDP bound to {} (schemas: {}, packages: {}, collision: {}, preset: {})",
            socket.local_addr()?,
            if schemas.from_real_upk {
                "real UPK"
            } else {
                "hermetic"
            },
            schemas.manifest.entries.len(),
            if world.from_real_upk {
                format!("{} UPK exports", world.volume_count())
            } else {
                "hermetic".to_string()
            },
            config.session.resolved_preset().slug
        );
        Ok(Self {
            socket: Arc::new(socket),
            config: Arc::new(config),
            schemas,
            world,
            sessions: Arc::new(RwLock::new(HashMap::new())),
        })
    }

    pub fn local_addr(&self) -> Result<SocketAddr> {
        self.socket.local_addr().map_err(Into::into)
    }

    /// Returns the active `ActorReplicationSchemas` (package manifest and `ClassNetCacheView`s).
    pub fn schemas(&self) -> &ActorReplicationSchemas {
        &self.schemas
    }

    /// Returns the active `WorldCollisionScene` (`ADOPT-01` SAT geometry).
    pub fn world(&self) -> &WorldCollisionScene {
        &self.world
    }

    /// Spawns the server as a background Tokio task.
    pub fn start(config: GameServerConfig) -> Result<GameServerHandle> {
        let (shutdown_tx, mut shutdown_rx) = broadcast::channel(1);
        let schemas = resolve_schemas(config.upk_dir.as_deref())?;
        let world = resolve_world_collision_for_map(
            config.upk_dir.as_deref(),
            config.session.resolved_map(),
        )?;
        let config_clone = config.clone();

        let std_socket = std::net::UdpSocket::bind(config.bind_addr)?;
        std_socket.set_nonblocking(true)?;
        let local_addr = std_socket.local_addr()?;

        let join_handle = tokio::spawn(async move {
            let socket = UdpSocket::from_std(std_socket)?;
            let server = GameServer {
                socket: Arc::new(socket),
                config: Arc::new(config_clone),
                schemas,
                world,
                sessions: Arc::new(RwLock::new(HashMap::new())),
            };

            let mut buf = [0u8; 2048];
            let mut combat_tick_interval =
                tokio::time::interval(std::time::Duration::from_millis(50));
            combat_tick_interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            loop {
                tokio::select! {
                    recv_res = server.socket.recv_from(&mut buf) => {
                        match recv_res {
                            Ok((size, src)) => {
                                let data = &buf[..size];
                                debug!("📥 UDP datagram ({} bytes) from {}: {:02x?}", size, src, data);
                                match server.handle_datagram(data, src).await {
                                    Ok(replies) => {
                                        for reply in replies {
                                            if let Err(e) = server.socket.send_to(&reply, src).await {
                                                error!("Failed to send datagram reply to {}: {}", src, e);
                                            }
                                        }
                                    }
                                    Err(e) => {
                                        warn!("Error processing datagram from {}: {}", src, e);
                                    }
                                }
                            }
                            Err(e) => {
                                error!("UDP socket recv_from error: {}", e);
                            }
                        }
                    }
                    _ = combat_tick_interval.tick() => {
                        match server.tick_active_sessions().await {
                            Ok(outgoing) => {
                                for (addr, packets) in outgoing {
                                    for pkt_bytes in packets {
                                        if let Err(e) = server.socket.send_to(&pkt_bytes, addr).await {
                                            error!("Failed to send combat tick datagram to {}: {}", addr, e);
                                        }
                                    }
                                }
                            }
                            Err(e) => {
                                warn!("Error ticking combat sessions: {}", e);
                            }
                        }
                    }
                    _ = shutdown_rx.recv() => {
                        info!("🛑 Game Server shutting down");
                        break;
                    }
                }
            }
            Ok(())
        });

        Ok(GameServerHandle {
            shutdown_tx,
            local_addr,
            join_handle,
        })
    }

    /// Ticks server-authoritative combat timers for all active playable sessions.
    pub(crate) async fn tick_active_sessions(&self) -> Result<Vec<(SocketAddr, Vec<Vec<u8>>)>> {
        let mut sessions = self.sessions.write().await;
        let mut outgoing = Vec::new();
        for (addr, session) in sessions.iter_mut() {
            if session.phase == SessionPhase::Replicating
                && session.replication.real_channels_opened
                && session.replication.playable_pawn_mode
            {
                let now_secs = session.replication.current_server_timestamp();
                let mut tick_bunches =
                    match session.replication.tick_combat(now_secs, &self.schemas) {
                        Ok(bunches) => bunches,
                        Err(e) => {
                            warn!("Error ticking combat session {}: {}", addr, e);
                            continue;
                        }
                    };
                let ctrl_msgs = session.replication.take_pending_control_messages();
                if !tick_bunches.is_empty() || !ctrl_msgs.is_empty() {
                    let mut encode_failed = false;
                    for msg in ctrl_msgs {
                        match msg.try_encode_bits() {
                            Ok((bytes, num_bits)) => {
                                tick_bunches.push(Bunch::control_with_bits(
                                    session.next_ctrl_seq(),
                                    num_bits,
                                    bytes,
                                ));
                            }
                            Err(e) => {
                                warn!(
                                    "Error encoding combat tick control message for session {}: {}",
                                    addr, e
                                );
                                encode_failed = true;
                                break;
                            }
                        }
                    }
                    if encode_failed {
                        continue;
                    }
                    match pack_ue3_replies_opt_ack(session, None, tick_bunches) {
                        Ok(packets) => outgoing.push((*addr, packets)),
                        Err(e) => {
                            warn!(
                                "Error packing combat tick replies for session {}: {}",
                                addr, e
                            );
                        }
                    }
                }
            }
        }
        Ok(outgoing)
    }

    /// Handles an incoming datagram and returns any outgoing response datagrams.
    pub async fn handle_datagram(&self, data: &[u8], src: SocketAddr) -> Result<Vec<Vec<u8>>> {
        // 0. Dedicated server unsequenced control / handshake / PMTU frames (`0x0010`)
        if data.len() >= 10
            && (data.starts_with(&[0x01, 0x00, 0x00, 0x00])
                || data.starts_with(&[0x00, 0x00, 0x00, 0x00]))
            && data[8..10] == [0x00, 0x10]
        {
            if let Some(frame) = DedicatedControlFrame::parse(data) {
                return self.handle_dedicated_control_frame(frame, src).await;
            }
        }

        // 1. Dedicated server sequenced gameplay datagrams (`0x0001`)
        if data.len() >= 10
            && (data.starts_with(&[0x01, 0x00, 0x00, 0x00])
                || data.starts_with(&[0x00, 0x00, 0x00, 0x00]))
            && data[8..10] == [0x00, 0x01]
        {
            let pkt = Ue3Packet::decode_with_max_bits(data, EXUDP_MAX_PACKET_BITS)?;
            return self.process_ue3_pcom_packet(pkt, src).await;
        }

        // 2. Route UE3 / PComNetConn datagrams (`0x00` outer prefix + bit-packed UE3 payload)
        if data.len() >= PCOM_PREFIX_LEN + 2
            && data[0] == 0x00
            && data.len() <= DEFAULT_MAX_PACKET + PCOM_PREFIX_LEN
        {
            let overlaps_cpack_hello =
                data.len() >= HELLO_MIN_LEN && data[HELLO_PAYLOAD_OFFSET] == 0;
            if overlaps_cpack_hello {
                if let Ok(pkt) = Ue3Packet::decode(data) {
                    return self.process_ue3_pcom_packet(pkt, src).await;
                }
            } else {
                return self.handle_ue3_pcom_datagram(data, src).await;
            }
        }

        // 3. Legacy CPackUdp dispatch path (`HelloSend`, `PingSend`, `CPACK_OP_BUNCH`)
        self.handle_legacy_cpack_udp(data, src).await
    }

    async fn handle_dedicated_control_frame(
        &self,
        frame: DedicatedControlFrame,
        src: SocketAddr,
    ) -> Result<Vec<Vec<u8>>> {
        let mut sessions = self.sessions.write().await;
        let session = get_or_insert_session(&mut sessions, src, &self.config);
        session.is_dedicated = true;
        match frame {
            DedicatedControlFrame::ClientHello {
                connection_nonce, ..
            } => {
                debug!(
                    "Ingested dedicated unsequenced ClientHello (570B) from {}",
                    src
                );
                let mut client_cookie = [0u8; 5];
                client_cookie.copy_from_slice(&connection_nonce[0..5]);
                let (derived_cookie, derived_challenge) =
                    derive_dedicated_session_material(session.session_id, src, &connection_nonce);
                let server_cookie = self
                    .config
                    .session
                    .server_cookie_override
                    .unwrap_or(derived_cookie);
                let challenge = self
                    .config
                    .session
                    .challenge_override
                    .unwrap_or(derived_challenge);
                session.session_token = Some(server_cookie);
                session.phase = SessionPhase::HelloCompleted;
                let reply = DedicatedControlFrame::ServerChallenge {
                    magic: [0x01, 0x00, 0x00, 0x00],
                    handshake_flag: 0x5D,
                    client_cookie,
                    server_cookie,
                    challenge,
                };
                Ok(vec![reply.encode()])
            }
            DedicatedControlFrame::PmtuProbe {
                probe_token,
                probe_marker,
                total_len,
                ..
            } => {
                debug!(
                    "Ingested dedicated PMTU probe ({}B) from {}",
                    total_len, src
                );
                let probe_reply = DedicatedControlFrame::PmtuProbe {
                    magic: [0x01, 0x00, 0x00, 0x00],
                    probe_token,
                    probe_marker,
                    total_len: 1440,
                };
                Ok(vec![probe_reply.encode()])
            }
            DedicatedControlFrame::HandshakeComplete { .. } => {
                debug!("Ingested dedicated HandshakeComplete from {}", src);
                session.phase = SessionPhase::HandshakeCompleted;
                Ok(Vec::new())
            }
            DedicatedControlFrame::Other { .. } | DedicatedControlFrame::ServerChallenge { .. } => {
                Ok(Vec::new())
            }
        }
    }

    async fn handle_legacy_cpack_udp(&self, data: &[u8], src: SocketAddr) -> Result<Vec<Vec<u8>>> {
        let packet = parse_cpack_udp(data)?;
        let mut responses = Vec::new();
        let mut sessions = self.sessions.write().await;
        let session = get_or_insert_session(&mut sessions, src, &self.config);

        match packet {
            CPackUdpPacket::HelloSend(hello) => {
                debug!(
                    "Ingested HelloSend from {} (conn_id: {})",
                    src, hello.connection_id
                );
                if hello.raw.len() >= 650 && !hello.validate_hmac(&self.config.hmac_key) {
                    warn!("HelloSend from {} failed HMAC validation", src);
                    return Err(anyhow!("HMAC validation failed"));
                }
                session.phase = SessionPhase::HelloCompleted;
                let reply = HelloRecvReply::new(session.session_id, 0x1337C0DE);
                responses.push(reply.encode());
            }
            CPackUdpPacket::PingSend(ping) => {
                debug!("Ingested PingSend seq: {} from {}", ping.sequence, src);
                let reply = PingRecv::new(ping.sequence, ping.timestamp, current_time_millis());
                responses.push(reply.encode());
            }
            CPackUdpPacket::HelloRecvReply(_) | CPackUdpPacket::PingRecv(_) => {}
            CPackUdpPacket::Bunch(bunch_raw) => match Bunch::decode(&bunch_raw) {
                Ok(bunch) => {
                    for b in self.handle_bunch(bunch, session)? {
                        responses.push(b.encode_cpack_udp()?);
                    }
                }
                Err(bunch_err) => match ControlMessage::decode(&bunch_raw) {
                    Ok(ctrl_msg) => {
                        warn!(
                            "Received raw unencapsulated ControlMessage from {} (bunch decode error: {})",
                            src, bunch_err
                        );
                        for rep in session.handshake.handle_control_message(&ctrl_msg)? {
                            let b = Bunch::control(session.next_ctrl_seq(), rep.encode());
                            responses.push(b.encode_cpack_udp()?);
                        }
                    }
                    Err(ctrl_err) => {
                        warn!(
                            "Failed to decode bunch payload from {}: bunch decode error ({}), control decode error ({})",
                            src, bunch_err, ctrl_err
                        );
                    }
                },
            },
        }
        Ok(responses)
    }
}
