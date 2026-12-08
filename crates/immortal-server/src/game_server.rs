// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! # Cleanroom Game Server Daemon (Port 7777)
//! High-performance asynchronous UDP server handling authentic UE3 / `PComNetConn`
//! bit-packed datagrams (`Ue3Packet`), the 7-stage Paladins Channel 0 Control Handshake
//! (`0x1A -> 0x1B -> 0x1C -> 0x1D -> 0x20 -> 0x1F(0) -> 0x00 -> 0x03 -> 0x04/0x05 -> 0x01 -> 0x09`),
//! bounded session management (`MAX_SESSIONS`), and legacy `CPackUdp` dispatch.

use crate::replication::{
    is_fernando_device_channel, ActorReplicationSchemas, ReplicationSession,
    INVENTORY_MANAGER_CHANNEL_INDEX, PLAYABLE_PAWN_CHANNEL_INDEX, PRI_CHANNEL_INDEX,
};
use crate::world::WorldCollisionScene;
use anyhow::{anyhow, Result};
use immortal_extract::netcache::PackageMapManifest;
use immortal_net::{
    current_time_millis, parse_cpack_udp, sha256, ActorBunchCodec, Bunch, CPackUdpPacket,
    ControlChannelHandshake, ControlMessage, DedicatedControlFrame, HandshakePhase, HelloRecvReply,
    PcomPrefix, PingRecv, Ue3Packet, ACTOR_CHANNEL_INDEX, CONTROL_CHANNEL_INDEX, DEFAULT_GAME_PORT,
    DEFAULT_HMAC_KEY, DEFAULT_MAX_PACKET, DEFAULT_MAX_PACKET_BITS, DEFAULT_NET_SPEED,
    EXUDP_MAX_PACKET_BITS, HELLO_MIN_LEN, HELLO_PAYLOAD_OFFSET, MAX_CHSEQUENCE, MAX_PACKETID,
    PCOM_PREFIX_LEN,
};
use std::collections::{HashMap, HashSet};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::time::Instant;
use tokio::net::UdpSocket;
use tokio::sync::{broadcast, RwLock};
use tracing::{debug, error, info, warn};

/// Upper capacity bound for tracked UDP client sessions (`PSL-INV-011 §4`).
pub const MAX_SESSIONS: usize = 1024;

/// Default local Paladins `CookedPCConsole` directory auto-detected when present.
pub const DEFAULT_PALADINS_UPK_DIR: &str =
    "/mnt/fast_data/games/SteamLibrary/steamapps/common/Paladins/ChaosGame/CookedPCConsole";

/// Environment variable overriding `GameServerConfig::default().upk_dir`.
pub const ENV_IMMORTAL_UPK_DIR: &str = "IMMORTAL_UPK_DIR";

/// Default Shooting Range level name emitted in `NMT_Welcome (0x01)` (`#40`).
pub const DEFAULT_WELCOME_LEVEL: &str = "shootingrange_p";

/// Default game class emitted in `NMT_Welcome (0x01)` (`#40`).
pub const DEFAULT_WELCOME_GAME_CLASS: &str = "TgGame.TgGame_Paladins";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionPhase {
    Connected,
    HelloCompleted,
    HandshakeCompleted,
    MapLoaded,
    /// Post-`NMT_Join (0x09)` state. Authentic `UActorChannel` open bunches (`ch=3, 4, 80, 81`)
    /// are emitted via `ActorBunchCodec` once `NMT_Have` + `NMT_MapLoaded` + `NMT_Join` arrive
    /// (unless `SessionConfig::enable_simulated_replication` is set for legacy synthetic mode).
    Replicating,
}

/// Client session state tracked by the Game Server.
pub struct ClientSession {
    pub addr: SocketAddr,
    pub session_id: u32,
    pub phase: SessionPhase,
    pub pcom_prefix: PcomPrefix,
    pub server_packet_id: u16,
    pub ctrl_sequence: u32,
    pub in_reliable_ctrl: u16,
    pub map_loaded: bool,
    pub is_dedicated: bool,
    pub dedicated_server_seq: u32,
    pub session_token: Option<[u8; 6]>,
    pub client_unique_id: u64,
    pub acked_package_guids: HashSet<[u32; 4]>,
    pub handshake: ControlChannelHandshake,
    pub replication: ReplicationSession,
    pub last_seen: Instant,
}

impl ClientSession {
    pub fn new(
        addr: SocketAddr,
        session_id: u32,
        level_url: &str,
        game_class: &str,
        net_speed: u32,
    ) -> Self {
        Self {
            addr,
            session_id,
            phase: SessionPhase::Connected,
            pcom_prefix: PcomPrefix::default(),
            server_packet_id: 0,
            ctrl_sequence: 1,
            in_reliable_ctrl: 0,
            map_loaded: false,
            is_dedicated: false,
            dedicated_server_seq: 1,
            session_token: None,
            client_unique_id: 0,
            acked_package_guids: HashSet::new(),
            handshake: ControlChannelHandshake::new(
                Some(level_url),
                Some(game_class),
                Some(net_speed),
            ),
            replication: ReplicationSession::new(),
            last_seen: Instant::now(),
        }
    }

    /// Returns `true` when every entry in `manifest` has been acknowledged via `0x08 NMT_Have`.
    pub fn has_all_required_packages(&self, manifest: &PackageMapManifest) -> bool {
        has_all_required_packages(manifest, &self.acked_package_guids)
    }

    /// Allocates the next 0-based 14-bit UE3 server `PacketId` modulo `MAX_PACKETID`.
    pub fn next_packet_id(&mut self) -> u16 {
        let id = self.server_packet_id;
        self.server_packet_id = ((u32::from(self.server_packet_id) + 1) % MAX_PACKETID) as u16;
        id
    }

    /// Allocates the next 1-based 10-bit UE3 Channel 0 reliable `ChSequence` modulo `MAX_CHSEQUENCE`.
    pub fn next_ctrl_seq(&mut self) -> u32 {
        let seq = self.ctrl_sequence;
        self.ctrl_sequence = (self.ctrl_sequence + 1) % MAX_CHSEQUENCE;
        seq
    }

    /// Allocates the next 1-based monotonic dedicated server sequence counter.
    pub fn next_dedicated_seq(&mut self) -> u32 {
        let seq = self.dedicated_server_seq;
        self.dedicated_server_seq = self.dedicated_server_seq.saturating_add(1);
        seq
    }
}

/// Dedicated-server (`?exudp>=1`) session handshake & replication policy parameters.
#[derive(Debug, Clone)]
pub struct SessionConfig {
    /// Optional 6-byte server cookie override for deterministic tests.
    /// When `None`, a fresh cookie is derived dynamically per session via SHA-256.
    pub server_cookie_override: Option<[u8; 6]>,
    /// Optional 24-byte challenge override for deterministic tests.
    /// When `None`, a fresh challenge is derived dynamically per session via SHA-256.
    pub challenge_override: Option<[u8; 24]>,
    /// Gates simulated placeholder `ReplicationPayload` emission in `SessionPhase::Replicating`.
    /// Defaults to `false` (Claim 16 / `UNK-UDP-004` hold invariant).
    pub enable_simulated_replication: bool,
    /// When `true` (default for Flight 037), spawns a playable Fernando (`ch=5`) and transitions
    /// `TgPlayerController` into `PlayerWalking` (`Hard(915)`). When `false`, stays in
    /// `CAP-04` `Spectating` (`Hard(920)`) mode.
    pub enable_playable_pawn: bool,
    /// Optional balance preset slug from `immortal-entities` (e.g., `"retail-8-1"` or
    /// `"jimhas-op-fernando"`). When `None`, defaults to retail `8.1.5839.0` (`"retail-8-1"`).
    pub balance_preset: Option<String>,
}

impl SessionConfig {
    /// Resolves the configured `BalancePresetSpec`, defaulting to retail `8.1` (`"retail-8-1"`).
    pub fn resolved_preset(&self) -> &'static immortal_entities::BalancePresetSpec {
        self.balance_preset
            .as_deref()
            .and_then(immortal_entities::preset_by_slug)
            .unwrap_or(&immortal_entities::presets::retail_8_1::SPEC)
    }
}

impl Default for SessionConfig {
    fn default() -> Self {
        Self {
            server_cookie_override: None,
            challenge_override: None,
            enable_simulated_replication: false,
            enable_playable_pawn: true,
            balance_preset: None,
        }
    }
}

/// Game Server configuration parameters.
#[derive(Debug, Clone)]
pub struct GameServerConfig {
    pub bind_addr: SocketAddr,
    pub level_url: String,
    pub game_class: String,
    pub hmac_key: Vec<u8>,
    pub net_speed: u32,
    pub upk_dir: Option<PathBuf>,
    pub session: SessionConfig,
}

impl Default for GameServerConfig {
    fn default() -> Self {
        Self {
            bind_addr: SocketAddr::from(([0, 0, 0, 0], DEFAULT_GAME_PORT)),
            level_url: DEFAULT_WELCOME_LEVEL.to_string(),
            game_class: DEFAULT_WELCOME_GAME_CLASS.to_string(),
            hmac_key: DEFAULT_HMAC_KEY.to_vec(),
            net_speed: DEFAULT_NET_SPEED,
            upk_dir: detect_default_upk_dir(),
            session: SessionConfig::default(),
        }
    }
}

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
    socket: Arc<UdpSocket>,
    config: Arc<GameServerConfig>,
    schemas: Arc<ActorReplicationSchemas>,
    world: Arc<WorldCollisionScene>,
    sessions: Arc<RwLock<HashMap<SocketAddr, ClientSession>>>,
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
        let world = resolve_world_collision(config.upk_dir.as_deref())?;
        let socket = UdpSocket::bind(config.bind_addr).await?;
        info!(
            "🎮 Game Server UDP bound to {} (schemas: {}, packages: {}, collision: {})",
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
            }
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
        let world = resolve_world_collision(config.upk_dir.as_deref())?;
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
                                info!("📥 UDP datagram ({} bytes) from {}: {:02x?}", size, src, data);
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

    /// Ticks server-authoritative combat timers (e.g. Flame Lance ammo regen) for all active
    /// playable sessions and encodes any resulting bunches into UE3 datagrams.
    async fn tick_active_sessions(&self) -> Result<Vec<(SocketAddr, Vec<Vec<u8>>)>> {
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
                            tracing::warn!("Error ticking combat session {}: {}", addr, e);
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
                                tracing::warn!(
                                    "Error encoding combat tick control message for session {}: {}",
                                    addr,
                                    e
                                );
                                encode_failed = true;
                                break;
                            }
                        }
                    }
                    if encode_failed {
                        continue;
                    }
                    let packets = match pack_ue3_replies_opt_ack(session, None, tick_bunches) {
                        Ok(packets) => packets,
                        Err(e) => {
                            tracing::warn!(
                                "Error packing combat tick replies for session {}: {}",
                                addr,
                                e
                            );
                            continue;
                        }
                    };
                    outgoing.push((*addr, packets));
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
                        let (derived_cookie, derived_challenge) = derive_dedicated_session_material(
                            session.session_id,
                            src,
                            &connection_nonce,
                        );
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
                        return Ok(vec![reply.encode()]);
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
                        return Ok(vec![probe_reply.encode()]);
                    }
                    DedicatedControlFrame::HandshakeComplete { .. } => {
                        debug!("Ingested dedicated HandshakeComplete from {}", src);
                        session.phase = SessionPhase::HandshakeCompleted;
                        return Ok(Vec::new());
                    }
                    DedicatedControlFrame::Other { .. }
                    | DedicatedControlFrame::ServerChallenge { .. } => {
                        return Ok(Vec::new());
                    }
                }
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
            // Disambiguate overlapping 570..=582-byte legacy CPackUdp::HelloSend when
            // (connection_id & 0xFF) == 0: try UE3 decode first, falling through on failure.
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
                let now = current_time_millis();
                let reply = PingRecv::new(ping.sequence, ping.timestamp, now);
                responses.push(reply.encode());
            }

            CPackUdpPacket::HelloRecvReply(_) | CPackUdpPacket::PingRecv(_) => {}

            CPackUdpPacket::Bunch(bunch_raw) => match Bunch::decode(&bunch_raw) {
                Ok(bunch) => {
                    let bunch_responses = self.handle_bunch(bunch, session)?;
                    for b in bunch_responses {
                        responses.push(b.encode_cpack_udp()?);
                    }
                }
                Err(bunch_err) => match ControlMessage::decode(&bunch_raw) {
                    Ok(ctrl_msg) => {
                        warn!(
                            "Received raw unencapsulated ControlMessage from {} (bunch decode error: {})",
                            src, bunch_err
                        );
                        let replies = session.handshake.handle_control_message(&ctrl_msg)?;
                        for rep in replies {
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

    /// Handles an authentic UE3 / `PComNetConn` bit-packed UDP 7777 datagram.
    async fn handle_ue3_pcom_datagram(&self, data: &[u8], src: SocketAddr) -> Result<Vec<Vec<u8>>> {
        let pkt = Ue3Packet::decode(data)?;
        self.process_ue3_pcom_packet(pkt, src).await
    }

    /// Processes a decoded `Ue3Packet` atomically across all bunches: stages handshake,
    /// `map_loaded`, and reliable-sequence transitions and commits only after every bunch succeeds.
    async fn process_ue3_pcom_packet(
        &self,
        pkt: Ue3Packet,
        src: SocketAddr,
    ) -> Result<Vec<Vec<u8>>> {
        let mut sessions = self.sessions.write().await;
        let session = get_or_insert_session(&mut sessions, src, &self.config);

        debug!(
            "🎮 Ingested UE3 PComNetConn pkt from {} (pkt_id={}, acks={:?}, bunches={})",
            src,
            pkt.packet_id,
            pkt.acks,
            pkt.bunches.len()
        );

        // Suppress ACK-of-ACK storms on pure ACK packets
        if pkt.bunches.is_empty() && !pkt.acks.is_empty() {
            apply_pcom_prefix_metadata(session, &pkt.pcom_prefix);
            return Ok(Vec::new());
        }

        // Bare keepalive (no bunches, no ACKs): return standalone ACK
        if pkt.bunches.is_empty() {
            apply_pcom_prefix_metadata(session, &pkt.pcom_prefix);
            let prefix = if session.is_dedicated {
                let seq = session.next_dedicated_seq();
                let token = if seq == 1 {
                    session.session_token
                } else {
                    None
                };
                PcomPrefix::dedicated_sequenced(seq, token)
            } else {
                session.pcom_prefix.clone()
            };
            let mut ack_pkt = Ue3Packet::new_with_prefix(prefix, session.next_packet_id());
            ack_pkt.acks.push(pkt.packet_id);
            let max_bits = if session.is_dedicated {
                EXUDP_MAX_PACKET_BITS
            } else {
                DEFAULT_MAX_PACKET_BITS
            };
            return Ok(vec![ack_pkt.encode_with_max_bits(max_bits)?]);
        }

        let mut staged_handshake = session.handshake.clone();
        let mut staged_in_reliable = session.in_reliable_ctrl;
        let mut staged_map_loaded = session.map_loaded;
        let mut staged_unique_id = session.client_unique_id;
        let mut staged_acked_guids = session.acked_package_guids.clone();
        let mut staged_replication = session.replication.clone();
        let mut staged_reply_msgs: Vec<ControlMessage> = Vec::new();
        let mut staged_reply_actor_bunches: Vec<Bunch> = Vec::new();
        let mut staged_post_actor_ctrl_msgs: Vec<ControlMessage> = Vec::new();
        let mut suppress_ack = false;
        let mut closed_channel_seq: Option<u32> = None;

        for bunch in &pkt.bunches {
            match bunch.header.ch_index {
                CONTROL_CHANNEL_INDEX => {
                    if bunch.header.flags.b_close {
                        closed_channel_seq = Some(bunch.header.ch_sequence);
                        continue;
                    }

                    let incoming_seq = (bunch.header.ch_sequence % MAX_CHSEQUENCE) as u16;
                    if bunch.header.flags.b_reliable {
                        let delta = make_relative_seq(incoming_seq, staged_in_reliable);
                        if delta <= 0 {
                            debug!(
                                "Skipping duplicate/stale reliable Control bunch from {} (seq={}, last={})",
                                src, incoming_seq, staged_in_reliable
                            );
                            continue;
                        }
                        if delta > 1 {
                            debug!(
                                "Dropping out-of-order future reliable Control bunch from {} (seq={}, expected={}, delta={}); suppressing ACK",
                                src,
                                incoming_seq,
                                (u32::from(staged_in_reliable) + 1) % MAX_CHSEQUENCE,
                                delta
                            );
                            suppress_ack = true;
                            continue;
                        }
                    }

                    let messages = ControlMessage::decode_all(&bunch.data, bunch.num_bits)?;
                    for msg in &messages {
                        debug!("Ingested Channel 0 ControlMessage from {}: {:?}", src, msg);
                        match msg {
                            ControlMessage::Login { url, unique_id, .. } => {
                                staged_unique_id = *unique_id;
                                staged_replication.client_unique_id = *unique_id;
                                if let Some(name) = extract_url_param(url, "Name") {
                                    staged_replication.player_name = name.to_string();
                                }
                                let _ = staged_handshake.handle_control_message(msg)?;
                                staged_reply_msgs.extend(build_login_welcome_sequence(
                                    &self.schemas.manifest,
                                    &self.config.level_url,
                                    &self.config.game_class,
                                ));
                                continue;
                            }
                            ControlMessage::Have { guid, generation } => {
                                debug!(
                                    "📦 Client {} acknowledged package {:?} (gen={}) via NMT_Have",
                                    src, guid, generation
                                );
                                staged_acked_guids.insert(*guid);
                            }
                            ControlMessage::MapLoaded => {
                                staged_map_loaded = true;
                                info!("🗺️ Client {} loaded map (NMT_MapLoaded 0x2A)", src);
                            }
                            _ => {}
                        }
                        let replies = staged_handshake.handle_control_message(msg)?;
                        staged_reply_msgs.extend(replies);
                    }

                    if bunch.header.flags.b_reliable {
                        staged_in_reliable = incoming_seq;
                    }
                }
                ch_index
                    if ch_index == ACTOR_CHANNEL_INDEX
                        || ch_index == PLAYABLE_PAWN_CHANNEL_INDEX
                        || ch_index == INVENTORY_MANAGER_CHANNEL_INDEX
                        || ch_index == PRI_CHANNEL_INDEX
                        || is_fernando_device_channel(ch_index) =>
                {
                    if ch_index == ACTOR_CHANNEL_INDEX
                        && self.config.session.enable_simulated_replication
                    {
                        debug!(
                            "Ingested simulated Actor Channel {} bunch (len: {}) from {}",
                            ACTOR_CHANNEL_INDEX,
                            bunch.data.len(),
                            src
                        );
                        staged_reply_actor_bunches
                            .push(staged_replication.stream_baseline_delta(0.016));
                    } else {
                        if !bunch.header.flags.b_close && bunch.num_bits > 0 {
                            if let Some((cache, layout)) = self.schemas.for_channel(ch_index) {
                                let open_layout = bunch.header.flags.b_open.then_some(layout);
                                match ActorBunchCodec::decode_bunch(bunch, cache, open_layout) {
                                    Ok(decoded) => {
                                        let move_replies = staged_replication
                                            .process_inbound_actor_bunch(
                                                ch_index,
                                                &decoded,
                                                &self.schemas,
                                                &self.world,
                                            )?;
                                        staged_reply_actor_bunches.extend(move_replies);
                                        staged_post_actor_ctrl_msgs.extend(
                                            staged_replication.take_pending_control_messages(),
                                        );
                                    }
                                    Err(err) => {
                                        debug!(
                                            "Inbound actor bunch decode skipped on ch={} from {} ({} bits): {} (PSL-INV-012)",
                                            ch_index, src, bunch.num_bits, err
                                        );
                                    }
                                }
                            }
                        }
                        if ch_index == ACTOR_CHANNEL_INDEX {
                            if let Some(ts_bunch) = staged_replication
                                .maybe_server_timestamp_heartbeat(&self.schemas)?
                            {
                                staged_reply_actor_bunches.push(ts_bunch);
                            }
                        }
                    }
                }
                other_ch => {
                    debug!(
                        "Ignoring non-control bunch on channel {} from {}",
                        other_ch, src
                    );
                }
            }
        }

        // Future out-of-order gap: drop packet without committing state or ACKing,
        // allowing UE3 reliable transport to retransmit bunches in order.
        if suppress_ack {
            return Ok(Vec::new());
        }

        if let Some(close_seq) = closed_channel_seq {
            info!(
                "🔌 Client {} closed Control Channel 0 (seq={})",
                src, close_seq
            );
        }

        // Prepare initial UActorChannel bunches before atomic commit if all prerequisites are satisfied.
        if staged_handshake.phase == HandshakePhase::Joined {
            if self.config.session.enable_simulated_replication {
                if !staged_replication.channel_opened {
                    info!(
                        "🎉 Client {} sent NMT_Join — entering simulated Replicating phase",
                        src
                    );
                    staged_reply_actor_bunches
                        .extend(staged_replication.initial_replication_bunches());
                }
            } else if staged_map_loaded
                && has_all_required_packages(&self.schemas.manifest, &staged_acked_guids)
                && !staged_replication.real_channels_opened
            {
                info!(
                    "🎉 Client {} satisfied NMT_Have ({}/{}) + NMT_MapLoaded + NMT_Join — emitting UActorChannel opens (ch=3, 4, 5, 45, 46, 57, 61, 80, 81; playable={})",
                    src,
                    staged_acked_guids.len(),
                    self.schemas.manifest.entries.len(),
                    staged_replication.playable_pawn_mode
                );
                staged_reply_actor_bunches
                    .extend(staged_replication.open_real_actor_channels(&self.schemas)?);
            } else if !staged_replication.real_channels_opened {
                debug!(
                    "Client {} joined — waiting for prerequisites (map_loaded={}, acked={}/{})",
                    src,
                    staged_map_loaded,
                    staged_acked_guids.len(),
                    self.schemas.manifest.entries.len()
                );
            }
        }

        if staged_replication.real_channels_opened && staged_replication.playable_pawn_mode {
            let now_secs = staged_replication.current_server_timestamp();
            let tick_bunches = staged_replication.tick_combat(now_secs, &self.schemas)?;
            staged_reply_actor_bunches.extend(tick_bunches);
            staged_post_actor_ctrl_msgs.extend(staged_replication.take_pending_control_messages());
        }

        // Atomic commit point: all bunches decoded, validated, and actor opens prepared without error.
        apply_pcom_prefix_metadata(session, &pkt.pcom_prefix);
        let prev_phase = session.handshake.phase;
        session.handshake = staged_handshake;
        session.in_reliable_ctrl = staged_in_reliable;
        session.map_loaded = staged_map_loaded;
        session.client_unique_id = staged_unique_id;
        session.acked_package_guids = staged_acked_guids;
        session.replication = staged_replication;

        if session.handshake.phase != prev_phase {
            match session.handshake.phase {
                HandshakePhase::Welcomed => {
                    session.phase = SessionPhase::HandshakeCompleted;
                    info!(
                        "🎉 Welcomed client {} (UniqueId: {}, Level: {}, Game: {})",
                        src,
                        session.client_unique_id,
                        session.handshake.level_name,
                        session.handshake.game_name
                    );
                }
                HandshakePhase::Joined => {
                    session.phase = SessionPhase::Replicating;
                }
                _ => {}
            }
        } else if staged_map_loaded && session.phase != SessionPhase::Replicating {
            session.phase = SessionPhase::MapLoaded;
        }

        let mut reply_bunches = Vec::with_capacity(
            staged_reply_msgs.len()
                + staged_reply_actor_bunches.len()
                + staged_post_actor_ctrl_msgs.len(),
        );
        for reply_msg in staged_reply_msgs {
            let (bytes, num_bits) = reply_msg.try_encode_bits()?;
            reply_bunches.push(Bunch::control_with_bits(
                session.next_ctrl_seq(),
                num_bits,
                bytes,
            ));
        }
        reply_bunches.extend(staged_reply_actor_bunches);
        for post_msg in staged_post_actor_ctrl_msgs {
            let (bytes, num_bits) = post_msg.try_encode_bits()?;
            reply_bunches.push(Bunch::control_with_bits(
                session.next_ctrl_seq(),
                num_bits,
                bytes,
            ));
        }

        pack_ue3_replies(session, pkt.packet_id, reply_bunches)
    }

    /// Handles a parsed bunch on the legacy `CPackUdp` dispatch path.
    fn handle_bunch(&self, bunch: Bunch, session: &mut ClientSession) -> Result<Vec<Bunch>> {
        let mut out = Vec::new();

        match bunch.header.ch_index {
            CONTROL_CHANNEL_INDEX => {
                let messages = ControlMessage::decode_all(&bunch.data, bunch.num_bits)?;
                for msg in &messages {
                    debug!("Ingested legacy CPackUdp ControlMessage: {:?}", msg);
                    if let ControlMessage::MapLoaded = msg {
                        session.map_loaded = true;
                        info!("🗺️ Client {} loaded map (NMT_MapLoaded 0x2A)", session.addr);
                    }
                    let replies = session.handshake.handle_control_message(msg)?;
                    for reply in replies {
                        let (bytes, num_bits) = reply.try_encode_bits()?;
                        out.push(Bunch::control_with_bits(
                            session.next_ctrl_seq(),
                            num_bits,
                            bytes,
                        ));
                    }
                }

                if session.handshake.phase == HandshakePhase::Joined
                    && !session.replication.pawn_spawned
                {
                    info!(
                        "🎉 Legacy CPackUdp Handshake Joined for {}. Opening Actor Channel {} and Spawning Fernando!",
                        session.addr, ACTOR_CHANNEL_INDEX
                    );
                    session.phase = SessionPhase::Replicating;
                    out.push(session.replication.open_channel_2());
                    out.push(session.replication.spawn_fernando());
                    out.push(session.replication.stream_baseline_delta(0.016));
                }
            }
            ACTOR_CHANNEL_INDEX => {
                debug!(
                    "Ingested Actor Channel {} bunch (len: {}) from {}",
                    ACTOR_CHANNEL_INDEX,
                    bunch.data.len(),
                    session.addr
                );
                out.push(session.replication.stream_baseline_delta(0.016));
            }
            _ => {
                debug!(
                    "Ingested bunch on unknown channel: {}",
                    bunch.header.ch_index
                );
            }
        }

        Ok(out)
    }
}

/// Bounded session table lookup/insert with oldest-`last_seen` eviction (`MAX_SESSIONS = 1024`).
fn get_or_insert_session<'a>(
    sessions: &'a mut HashMap<SocketAddr, ClientSession>,
    src: SocketAddr,
    config: &GameServerConfig,
) -> &'a mut ClientSession {
    if !sessions.contains_key(&src) && sessions.len() >= MAX_SESSIONS {
        if let Some(oldest_addr) = sessions
            .iter()
            .min_by_key(|(_, s)| s.last_seen)
            .map(|(addr, _)| *addr)
        {
            sessions.remove(&oldest_addr);
        }
    }
    let session = sessions.entry(src).or_insert_with(|| {
        let session_id = rand_session_id();
        let mut s = ClientSession::new(
            src,
            session_id,
            &config.level_url,
            &config.game_class,
            config.net_speed,
        );
        s.replication.playable_pawn_mode = config.session.enable_playable_pawn;
        s
    });
    session.last_seen = Instant::now();
    session
}

/// Modular 10-bit UE3 `MakeRelative(seq, reference, MAX_CHSEQUENCE)`.
fn make_relative_seq(seq: u16, reference: u16) -> i32 {
    let max = MAX_CHSEQUENCE as i32;
    let half = max / 2;
    let mut delta = (i32::from(seq) - i32::from(reference)).rem_euclid(max);
    if delta >= half {
        delta -= max;
    }
    delta
}

/// Exact bit width of UE3 `SerializeInt(value, value_max)`.
fn serialize_int_width(value: u32, value_max: u32) -> usize {
    let max_u64 = u64::from(value_max);
    let val_u64 = u64::from(value);
    let mut written: u64 = 0;
    let mut mask: u64 = 1;
    let mut bits = 0usize;
    if max_u64 > 1 {
        while written.saturating_add(mask) < max_u64 {
            if mask >= (1u64 << 32) {
                break;
            }
            if (val_u64 & mask) != 0 {
                written |= mask;
            }
            bits += 1;
            mask <<= 1;
        }
    }
    bits
}

/// Computes exact wire bit length of a single `Bunch` entry (including leading `IsAck = 0` bit).
fn bunch_wire_bits(bunch: &Bunch, max_packet_bits: usize) -> usize {
    let b_control = bunch.header.flags.is_control();
    let mut bits = 1 + 1; // IsAck + bControl
    if b_control {
        bits += 2; // bOpen + bClose
    }
    bits += 1; // bReliable
    bits += 11; // ChIndex (MAX_CHANNELS = 0x800)
    if bunch.header.flags.b_reliable {
        bits += 10; // ChSequence (MAX_CHSEQUENCE = 0x400)
    }
    if bunch.header.flags.b_reliable || bunch.header.flags.b_open {
        bits += 3; // ChType (CHTYPE_MAX = 8)
    }
    bits += serialize_int_width(bunch.num_bits as u32, max_packet_bits as u32);
    bits += bunch.num_bits;
    bits
}

/// Packs `ack_packet_id` + `reply_bunches` into one or more `Ue3Packet` datagrams,
/// splitting cleanly only when total bit count would reach maximum allowed bits.
fn pack_ue3_replies(
    session: &mut ClientSession,
    ack_packet_id: u16,
    reply_bunches: Vec<Bunch>,
) -> Result<Vec<Vec<u8>>> {
    pack_ue3_replies_opt_ack(session, Some(ack_packet_id), reply_bunches)
}

fn pack_ue3_replies_opt_ack(
    session: &mut ClientSession,
    ack_packet_id: Option<u16>,
    reply_bunches: Vec<Bunch>,
) -> Result<Vec<Vec<u8>>> {
    let max_packet_bits = if session.is_dedicated {
        EXUDP_MAX_PACKET_BITS
    } else {
        DEFAULT_MAX_PACKET_BITS
    };

    let mut encoded_packets = Vec::new();
    let prefix = if session.is_dedicated {
        let seq = session.next_dedicated_seq();
        let token = if seq == 1 {
            session.session_token
        } else {
            None
        };
        PcomPrefix::dedicated_sequenced(seq, token)
    } else {
        session.pcom_prefix.clone()
    };
    let mut current = Ue3Packet::new_with_prefix(prefix, session.next_packet_id());
    let mut current_bits = 14; // 14-bit PacketId
    if let Some(ack_id) = ack_packet_id {
        current.acks.push(ack_id);
        current_bits += 15; // 15-bit ACK
    }

    for bunch in reply_bunches {
        let b_bits = bunch_wire_bits(&bunch, max_packet_bits);
        if current_bits + b_bits >= max_packet_bits
            && (!current.bunches.is_empty() || !current.acks.is_empty())
        {
            encoded_packets.push(current.encode_with_max_bits(max_packet_bits)?);
            let next_prefix = if session.is_dedicated {
                let seq = session.next_dedicated_seq();
                let token = if seq == 1 {
                    session.session_token
                } else {
                    None
                };
                PcomPrefix::dedicated_sequenced(seq, token)
            } else {
                session.pcom_prefix.clone()
            };
            current = Ue3Packet::new_with_prefix(next_prefix, session.next_packet_id());
            current_bits = 14;
        }
        current_bits += b_bits;
        current.bunches.push(bunch);
    }

    encoded_packets.push(current.encode_with_max_bits(max_packet_bits)?);
    Ok(encoded_packets)
}

fn detect_default_upk_dir() -> Option<PathBuf> {
    if let Some(env_dir) = std::env::var_os(ENV_IMMORTAL_UPK_DIR) {
        if !env_dir.is_empty() {
            let p = PathBuf::from(env_dir);
            if p.exists() {
                return Some(p);
            }
        }
    }
    let default_path = Path::new(DEFAULT_PALADINS_UPK_DIR);
    if default_path.join("TgGame.upk").exists() {
        Some(default_path.to_path_buf())
    } else {
        None
    }
}

static DEFAULT_UPK_SCHEMAS_CACHE: OnceLock<
    std::result::Result<Arc<ActorReplicationSchemas>, String>,
> = OnceLock::new();

fn resolve_schemas(upk_dir: Option<&Path>) -> Result<Arc<ActorReplicationSchemas>> {
    match upk_dir {
        Some(dir) if dir == Path::new(DEFAULT_PALADINS_UPK_DIR) => {
            let cached = DEFAULT_UPK_SCHEMAS_CACHE.get_or_init(|| {
                ActorReplicationSchemas::from_upk_dir(dir)
                    .map(Arc::new)
                    .map_err(|e| e.to_string())
            });
            cached
                .as_ref()
                .map(Arc::clone)
                .map_err(|msg| anyhow!("Failed to load default UPK schemas: {msg}"))
        }
        Some(dir) => Ok(Arc::new(ActorReplicationSchemas::from_upk_dir(dir)?)),
        None => Ok(Arc::new(ActorReplicationSchemas::hermetic())),
    }
}

static DEFAULT_WORLD_COLLISION_CACHE: OnceLock<
    std::result::Result<Arc<WorldCollisionScene>, String>,
> = OnceLock::new();

fn resolve_world_collision(upk_dir: Option<&Path>) -> Result<Arc<WorldCollisionScene>> {
    match upk_dir {
        Some(dir) if dir == Path::new(DEFAULT_PALADINS_UPK_DIR) => {
            let cached = DEFAULT_WORLD_COLLISION_CACHE.get_or_init(|| {
                WorldCollisionScene::from_upk_dir(dir)
                    .map(Arc::new)
                    .map_err(|e| e.to_string())
            });
            cached
                .as_ref()
                .map(Arc::clone)
                .map_err(|msg| anyhow!("Failed to load default world collision: {msg}"))
        }
        Some(dir) => Ok(Arc::new(WorldCollisionScene::from_upk_dir(dir)?)),
        None => Ok(Arc::new(WorldCollisionScene::hermetic())),
    }
}

fn guid_bytes_to_u32s(guid: [u8; 16]) -> [u32; 4] {
    [
        u32::from_le_bytes(guid[0..4].try_into().expect("4 bytes")),
        u32::from_le_bytes(guid[4..8].try_into().expect("4 bytes")),
        u32::from_le_bytes(guid[8..12].try_into().expect("4 bytes")),
        u32::from_le_bytes(guid[12..16].try_into().expect("4 bytes")),
    ]
}

fn has_all_required_packages(
    manifest: &PackageMapManifest,
    acked_guids: &HashSet<[u32; 4]>,
) -> bool {
    !manifest.entries.is_empty()
        && manifest
            .entries
            .iter()
            .all(|entry| acked_guids.contains(&guid_bytes_to_u32s(entry.guid)))
}

fn extract_url_param<'a>(url: &'a str, key: &str) -> Option<&'a str> {
    for part in url.split('?').skip(1) {
        if let Some((k, v)) = part.split_once('=') {
            if k.eq_ignore_ascii_case(key) && !v.is_empty() {
                return Some(v);
            }
        }
    }
    None
}

fn build_login_welcome_sequence(
    manifest: &PackageMapManifest,
    level_url: &str,
    game_class: &str,
) -> Vec<ControlMessage> {
    let mut out = Vec::with_capacity(manifest.entries.len() + 2);
    for entry in &manifest.entries {
        out.push(ControlMessage::UsesOpt {
            guid: guid_bytes_to_u32s(entry.guid),
            package_name: entry.package_name.clone(),
            package_flags: entry.package_flags,
            cached_ext_index: -1,
        });
    }
    out.push(ControlMessage::DownloadMgr {
        class_name: "Engine.ChannelDownload".to_string(),
        params: "Enabled".to_string(),
        compression: 0,
    });
    out.push(ControlMessage::Welcome {
        level_name: level_url.to_string(),
        game_name: game_class.to_string(),
    });
    out
}

fn rand_session_id() -> u32 {
    let now = current_time_millis();
    (now & 0xFFFFFFFF) as u32
}

fn apply_pcom_prefix_metadata(session: &mut ClientSession, prefix: &PcomPrefix) {
    session.pcom_prefix = prefix.clone();
    if let Some(token) = prefix.session_token() {
        session.session_token = Some(*token);
    }
    if matches!(prefix, PcomPrefix::DedicatedSequenced { .. }) {
        session.is_dedicated = true;
    }
}

/// Derives per-session cookie (6 bytes) and challenge (24 bytes) dynamically via SHA-256
/// instead of using hardcoded CAP-03 capture bytes (`PSL-INV-012`).
fn derive_dedicated_session_material(
    session_id: u32,
    src: SocketAddr,
    connection_nonce: &[u8; 6],
) -> ([u8; 6], [u8; 24]) {
    let mut seed = Vec::with_capacity(32);
    seed.extend_from_slice(&session_id.to_le_bytes());
    seed.extend_from_slice(&src.port().to_le_bytes());
    seed.extend_from_slice(connection_nonce);
    seed.extend_from_slice(&current_time_millis().to_le_bytes());
    let digest = sha256(&seed);
    let mut server_cookie = [0u8; 6];
    let mut challenge = [0u8; 24];
    server_cookie.copy_from_slice(&digest[0..6]);
    challenge.copy_from_slice(&digest[6..30]);
    (server_cookie, challenge)
}

#[cfg(test)]
mod tests {
    use super::*;
    use immortal_net::{
        ue3_handshake_crc, HelloSend, PingSend, Ue3ChannelType, DEFAULT_ENGINE_MIN_NET_VERSION,
        DEFAULT_ENGINE_NET_VERSION,
    };

    #[tokio::test]
    async fn test_flight034_full_staged_udp_handshake_to_welcome_and_join() {
        let config = GameServerConfig {
            bind_addr: SocketAddr::from(([127, 0, 0, 1], 0)),
            ..Default::default()
        };
        let server = GameServer::bind_with_config(config).await.unwrap();
        let client_addr: SocketAddr = "127.0.0.1:54321".parse().unwrap();
        let prefix: [u8; PCOM_PREFIX_LEN] = [0x00, 0x0C, 0xCE, 0x31, 0xC6, 0xF6];

        // Step 0 -> 1: Exact Flight 034 Packet 0 bytes (NMT_HandshakeStart 0x1A, platform=0x40)
        let pkt0_wire: &[u8] = &[
            0x00, 0x0C, 0xCE, 0x31, 0xC6, 0xF6, 0x00, 0x80, 0x05, 0x40, 0x00, 0x41, 0x01, 0x1A,
            0x40, 0x00, 0x00, 0x00, 0x01,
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

        // Step 2 -> 3: NMT_HandshakeResponse (0x1C) with real signed %d CRC -> NMT_HandshakeComplete (0x1D)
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
        assert_eq!(r1.len(), 1);
        let s1 = Ue3Packet::decode(&r1[0]).unwrap();
        assert_eq!(s1.pcom_prefix, prefix);
        assert_eq!(s1.packet_id, 1);
        assert_eq!(s1.acks, vec![1]);
        assert_eq!(s1.bunches[0].header.ch_sequence, 2);
        assert_eq!(
            ControlMessage::decode(&s1.bunches[0].data).unwrap(),
            ControlMessage::HandshakeComplete
        );

        // Step 4 -> 5: NMT_ServerAuthRequest (0x20) -> NMT_ClientAuthRequest (0x1F, ServerSteamId=0)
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
        assert_eq!(r2.len(), 1);
        let s2 = Ue3Packet::decode(&r2[0]).unwrap();
        assert_eq!(s2.packet_id, 2);
        assert_eq!(s2.acks, vec![2]);
        assert_eq!(s2.bunches[0].header.ch_sequence, 3);
        assert_eq!(
            ControlMessage::decode(&s2.bunches[0].data).unwrap(),
            ControlMessage::client_auth_request_bypass()
        );

        // Step 6 -> 7: NMT_Hello (0x00) -> NMT_Challenge (0x03)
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
        assert_eq!(r3.len(), 1);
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

        // Step 8 + 9 -> 10: Packed NMT_Netspeed (0x04) + NMT_Login (0x05, UniqueId=0) ->
        // NMT_UsesOpt (9 minimal packages) + NMT_DownloadMgr + NMT_Welcome("shootingrange_p", "TgGame.TgGame_Paladins")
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

        // Step 11: NMT_Join (0x09) without NMT_Have / NMT_MapLoaded -> ACK only (waits for NMT_Have + NMT_MapLoaded)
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
        assert!(
            s5.bunches.is_empty(),
            "UActorChannel opens must await NMT_Have + NMT_MapLoaded"
        );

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

        // Send invalid CRC
        let mut c1_bad = Ue3Packet::new(prefix, 1);
        c1_bad.acks.push(0);
        c1_bad.bunches.push(Bunch::control(
            2,
            ControlMessage::HandshakeResponse {
                crc_response: ue3_handshake_crc(challenge) ^ 0xFF,
            }
            .encode(),
        ));
        let res = server
            .handle_datagram(&c1_bad.encode().unwrap(), client_addr)
            .await;
        assert!(res.is_err());

        // Phase must remain ChallengeSent and in_reliable_ctrl must still be 1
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

        // Send Flight 034 Packet 0 twice (retransmit with same ChSequence = 1)
        let pkt0_wire: &[u8] = &[
            0x00, 0x0C, 0xCE, 0x31, 0xC6, 0xF6, 0x00, 0x80, 0x05, 0x40, 0x00, 0x41, 0x01, 0x1A,
            0x40, 0x00, 0x00, 0x00, 0x01,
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
        assert!(
            s_dup.bunches.is_empty(),
            "Duplicate reliable bunch must not re-advance handshake state"
        );

        // Pure ACK packet (exact Flight 034 Packet 2) must return 0 packets (no ACK storm)
        let pkt2_wire: &[u8] = &[
            0x00, 0x0C, 0xCE, 0x31, 0xC6, 0xF6, 0x02, 0xC0, 0x00, 0xA0, 0x00, 0x70, 0x00, 0x48,
            0x00, 0x2C, 0x00, 0x02,
        ];
        let r_ack = server
            .handle_datagram(pkt2_wire, client_addr)
            .await
            .unwrap();
        assert!(
            r_ack.is_empty(),
            "Pure ACK packet must not trigger an ACK-of-ACK storm"
        );
    }

    #[tokio::test]
    async fn test_pcom_client_close_bunch_handled_gracefully() {
        let server = GameServer::bind("127.0.0.1:0".parse().unwrap())
            .await
            .unwrap();
        let client_addr: SocketAddr = "127.0.0.1:54324".parse().unwrap();

        // Exact Flight 034 Packet 1 (ACKs=[1,2,3], Ch0 bClose=1, 0 payload bits)
        let pkt1_wire: &[u8] = &[
            0x00, 0x0C, 0xCE, 0x31, 0xC6, 0xF6, 0x01, 0xC0, 0x00, 0xA0, 0x00, 0x70, 0x00, 0xD0,
            0x00, 0x10, 0x20, 0x00, 0x20,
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
            0x00, 0x0C, 0xCE, 0x31, 0xC6, 0xF6, 0x02, 0xC0, 0x00, 0xA0, 0x00, 0x70, 0x00, 0x48,
            0x00, 0x2C, 0x00, 0x02,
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

        // 1. Legacy CPackUdp HelloSend
        let hello_bytes = HelloSend::build(DEFAULT_HMAC_KEY, 1001, None, 650);
        let replies = server
            .handle_datagram(&hello_bytes, client_addr)
            .await
            .expect("Failed to handle HelloSend");
        assert_eq!(replies.len(), 1);
        let hello_reply = HelloRecvReply::decode(&replies[0]).unwrap();
        assert_eq!(hello_reply.negotiated_mtu, 1414);

        // 2. Legacy CPackUdp PingSend
        let ping_bytes = PingSend::new(1, 1000, true).encode();
        let ping_replies = server
            .handle_datagram(&ping_bytes, client_addr)
            .await
            .expect("Failed to handle PingSend");
        assert_eq!(ping_replies.len(), 1);
        let ping_reply = PingRecv::decode(&ping_replies[0]).unwrap();
        assert_eq!(ping_reply.sequence, 1);
        assert_eq!(ping_reply.negotiated_mtu, 1414);

        // 3. Channel 0 NMT_Hello (3x u32) -> NMT_Challenge (1-based ChSeq = 1)
        let nmt_hello = ControlMessage::Hello {
            min_net_ver: DEFAULT_ENGINE_MIN_NET_VERSION,
            net_ver: DEFAULT_ENGINE_NET_VERSION,
            is_little_endian: 1,
        };
        let hello_bunch = Bunch::control(1, nmt_hello.encode());
        let challenge_replies = server
            .handle_datagram(&hello_bunch.encode_cpack_udp().unwrap(), client_addr)
            .await
            .expect("Failed to handle NMT_Hello bunch");
        assert_eq!(challenge_replies.len(), 1);
        assert_eq!(challenge_replies[0][0], immortal_net::CPACK_OP_BUNCH);
        let ch_bunch = Bunch::decode_cpack_udp(&challenge_replies[0]).unwrap();
        assert_eq!(ch_bunch.header.ch_index, CONTROL_CHANNEL_INDEX);
        assert_eq!(ch_bunch.header.ch_sequence, 1);
        assert_eq!(
            ControlMessage::decode(&ch_bunch.data).unwrap(),
            ControlMessage::Challenge {
                challenge_id: 0,
                challenge: "IMMORTAL".to_string(),
            }
        );

        // 4. Channel 0 NMT_Login -> bare NMT_Welcome (ChSeq = 2)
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
            .expect("Failed to handle NMT_Login");
        assert_eq!(welcome_replies.len(), 1);
        let w_bunch = Bunch::decode_cpack_udp(&welcome_replies[0]).unwrap();
        assert_eq!(w_bunch.header.ch_sequence, 2);
        assert_eq!(
            ControlMessage::decode(&w_bunch.data).unwrap(),
            ControlMessage::Welcome {
                level_name: DEFAULT_WELCOME_LEVEL.to_string(),
                game_name: DEFAULT_WELCOME_GAME_CLASS.to_string(),
            }
        );

        // 5. Channel 0 NMT_Join -> Actor Channel 3 open (seq 1) + Spawn Fernando (seq 2)
        let join_bunch = Bunch::control(3, ControlMessage::Join.encode());
        let join_replies = server
            .handle_datagram(&join_bunch.encode_cpack_udp().unwrap(), client_addr)
            .await
            .expect("Failed to handle NMT_Join");
        assert!(join_replies.len() >= 2);
        let open_bunch = Bunch::decode_cpack_udp(&join_replies[0]).unwrap();
        let spawn_bunch = Bunch::decode_cpack_udp(&join_replies[1]).unwrap();
        assert_eq!(open_bunch.header.ch_index, ACTOR_CHANNEL_INDEX);
        assert_eq!(open_bunch.header.ch_sequence, 1);
        assert!(open_bunch.header.flags.b_open);
        assert_eq!(spawn_bunch.header.ch_index, ACTOR_CHANNEL_INDEX);
        assert_eq!(spawn_bunch.header.ch_sequence, 2);
        let payload = crate::replication::ReplicationPayload::decode(&spawn_bunch.data).unwrap();
        assert!(matches!(
            payload,
            crate::replication::ReplicationPayload::SpawnActor {
                champion_id: immortal_core::ChampionId::Fernando,
                weapon_device_id: 10774,
                ..
            }
        ));
    }

    #[tokio::test]
    async fn test_pcom_out_of_order_future_reliable_bunch_rejected_and_wraparound() {
        let server = GameServer::bind("127.0.0.1:0".parse().unwrap())
            .await
            .unwrap();
        let client_addr: SocketAddr = "127.0.0.1:54325".parse().unwrap();
        let prefix: [u8; PCOM_PREFIX_LEN] = [0x00, 0x0C, 0x55, 0x66, 0x77, 0x88];

        // 1. Out-of-order seq=2 arriving before seq=1 (delta = 2 > 1):
        //    must NOT advance in_reliable_ctrl, must NOT mutate phase, and must suppress ACK!
        let mut future_pkt = Ue3Packet::new(prefix, 0);
        future_pkt.bunches.push(Bunch::control(
            2,
            ControlMessage::HandshakeResponse {
                crc_response: ue3_handshake_crc(immortal_net::DEFAULT_HANDSHAKE_CHALLENGE),
            }
            .encode(),
        ));
        let r_future = server
            .handle_datagram(&future_pkt.encode().unwrap(), client_addr)
            .await
            .unwrap();
        assert!(
            r_future.is_empty(),
            "Future reliable bunch gap (delta > 1) must suppress ACK to allow UE3 retransmit"
        );
        {
            let sessions = server.sessions.read().await;
            let sess = sessions.get(&client_addr).unwrap();
            assert_eq!(sess.in_reliable_ctrl, 0);
            assert_eq!(sess.handshake.phase, HandshakePhase::AwaitingHandshakeStart);
            assert_eq!(sess.ctrl_sequence, 1);
            assert_eq!(sess.server_packet_id, 0);
        }

        // 2. Now seq=1 arrives -> advances cleanly to ChallengeSent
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
        assert_eq!(r1.len(), 1);
        let s1 = Ue3Packet::decode(&r1[0]).unwrap();
        let challenge = match ControlMessage::decode(&s1.bunches[0].data).unwrap() {
            ControlMessage::HandshakeChallenge { challenge } => challenge,
            other => panic!("Expected HandshakeChallenge, got {:?}", other),
        };

        // 3. Now seq=2 arrives in order -> succeeds cleanly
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
        assert_eq!(r2.len(), 1);
        assert_eq!(
            ControlMessage::decode(&Ue3Packet::decode(&r2[0]).unwrap().bunches[0].data).unwrap(),
            ControlMessage::HandshakeComplete
        );

        // 4. Exercise 10-bit modular wraparound: 1023 -> 0 -> 1, and reject stale 1023 after 0
        {
            let mut sessions = server.sessions.write().await;
            let sess = sessions.get_mut(&client_addr).unwrap();
            sess.in_reliable_ctrl = (MAX_CHSEQUENCE - 1) as u16; // 1023
        }

        // seq=0 after 1023 -> delta == 1 -> accepted!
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
        assert_eq!(
            server
                .sessions
                .read()
                .await
                .get(&client_addr)
                .unwrap()
                .in_reliable_ctrl,
            0
        );
        assert_eq!(
            server
                .sessions
                .read()
                .await
                .get(&client_addr)
                .unwrap()
                .handshake
                .net_speed,
            30000
        );

        // Stale seq=1023 after advancing to 0 -> delta == -1 <= 0 -> skipped (does NOT overwrite net_speed)
        let mut stale = Ue3Packet::new(prefix, 4);
        stale.bunches.push(Bunch::control(
            MAX_CHSEQUENCE - 1,
            ControlMessage::NetSpeed { rate: 99999 }.encode(),
        ));
        let r_stale = server
            .handle_datagram(&stale.encode().unwrap(), client_addr)
            .await
            .unwrap();
        assert_eq!(r_stale.len(), 1); // still ACKed
        assert_eq!(
            server
                .sessions
                .read()
                .await
                .get(&client_addr)
                .unwrap()
                .in_reliable_ctrl,
            0
        );
        assert_eq!(
            server
                .sessions
                .read()
                .await
                .get(&client_addr)
                .unwrap()
                .handshake
                .net_speed,
            30000
        );

        // seq=1 after 0 -> delta == 1 -> accepted!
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
        assert_eq!(
            server
                .sessions
                .read()
                .await
                .get(&client_addr)
                .unwrap()
                .in_reliable_ctrl,
            1
        );
        assert_eq!(
            server
                .sessions
                .read()
                .await
                .get(&client_addr)
                .unwrap()
                .handshake
                .net_speed,
            48000
        );
    }

    #[tokio::test]
    async fn test_pcom_multi_bunch_mid_packet_error_is_atomic() {
        let server = GameServer::bind("127.0.0.1:0".parse().unwrap())
            .await
            .unwrap();
        let client_addr: SocketAddr = "127.0.0.1:54326".parse().unwrap();
        let prefix: [u8; PCOM_PREFIX_LEN] = [0x00, 0x0C, 0xAA, 0xBB, 0xCC, 0xDD];

        // 2-bunch packet: Bunch 0 is valid NMT_HandshakeStart (seq=1),
        // Bunch 1 is invalid NMT_HandshakeResponse (seq=2) with wrong CRC.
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
                crc_response: ue3_handshake_crc(immortal_net::DEFAULT_HANDSHAKE_CHALLENGE) ^ 0x1,
            }
            .encode(),
        ));

        let res = server
            .handle_datagram(&pkt.encode().unwrap(), client_addr)
            .await;
        assert!(res.is_err());

        // Entire packet must roll back cleanly: ctrl_sequence, in_reliable_ctrl, phase untouched!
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

        // Build a 570-byte (HELLO_MIN_LEN) HelloSend with connection_id = 0x0100 (byte 0 == 0x00!)
        let mut raw = vec![0u8; HELLO_MIN_LEN];
        raw[0..4].copy_from_slice(&0x0100u32.to_le_bytes());
        raw[HELLO_PAYLOAD_OFFSET] = 0;

        let replies = server
            .handle_datagram(&raw, client_addr)
            .await
            .expect("570-byte HelloSend with connection_id=0x0100 must route to CPackUdp");
        assert_eq!(replies.len(), 1);
        let reply = HelloRecvReply::decode(&replies[0]).unwrap();
        assert_eq!(reply.negotiated_mtu, 1414);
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

        // 568 bytes = 4544 payload bits; bunch header = 40 bits (13-bit len for 4544 >= 4096).
        // Total b_bits = 4584: fits alone (14 + 4584 = 4598 < 4608),
        // but does NOT fit alongside 15-bit ACK (29 + 4584 = 4613 >= 4608).
        let big_bunch = Bunch::control(1, vec![0xAB; 568]);
        let b_bits = bunch_wire_bits(&big_bunch, DEFAULT_MAX_PACKET_BITS);
        assert!(
            (4579..=4593).contains(&b_bits),
            "Expected b_bits in 4579..=4593, got {}",
            b_bits
        );

        let packets = pack_ue3_replies(&mut session, 7, vec![big_bunch.clone()])
            .expect("Near-max bunch must flush ACK first and split cleanly");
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
        let encoded = pkt.encode().unwrap();

        let replies = server.handle_datagram(&encoded, src).await.unwrap();
        assert_eq!(replies.len(), 1);
        let reply_pkt = Ue3Packet::decode(&replies[0]).unwrap();
        assert_eq!(reply_pkt.acks, vec![0]);
        assert!(
            reply_pkt.bunches.is_empty(),
            "Claim 16 hold invariant: NMT_MapLoaded (0x2A) must NOT emit ReplicationPayload bunches"
        );

        let sessions = server.sessions.read().await;
        let session = sessions.get(&src).expect("Session should exist");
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

        // Bunch 0: valid NMT_MapLoaded (seq=1), Bunch 1: invalid HandshakeResponse CRC (seq=2)
        let mut pkt = Ue3Packet::new(prefix, 0);
        pkt.bunches
            .push(Bunch::control(1, ControlMessage::MapLoaded.encode()));
        pkt.bunches.push(Bunch::control(
            2,
            ControlMessage::HandshakeResponse {
                crc_response: ue3_handshake_crc(immortal_net::DEFAULT_HANDSHAKE_CHALLENGE) ^ 0x1,
            }
            .encode(),
        ));

        let res = server.handle_datagram(&pkt.encode().unwrap(), src).await;
        assert!(res.is_err());

        let sessions = server.sessions.read().await;
        let session = sessions.get(&src).expect("Session should exist");
        assert!(
            !session.map_loaded,
            "map_loaded must roll back on mid-packet error"
        );
        assert_eq!(session.phase, SessionPhase::Connected);
        assert_eq!(session.in_reliable_ctrl, 0);
    }

    #[tokio::test]
    async fn test_pcom_inbound_actor_rpcs_and_unknown_channels_handled_cleanly() {
        use immortal_net::{
            ActorBunch, NetName, NetStructFieldValue, NetValue, ObjectRef, ReplicatedItem,
            RpcParamValue,
        };

        let config = GameServerConfig {
            bind_addr: SocketAddr::from(([127, 0, 0, 1], 0)),
            upk_dir: None,
            ..Default::default()
        };
        let server = GameServer::bind_with_config(config).await.unwrap();
        let src: SocketAddr = "127.0.0.1:54331".parse().unwrap();
        let prefix: [u8; PCOM_PREFIX_LEN] = [0x00, 0x0C, 0x33, 0x44, 0x55, 0x66];

        // Mark session as joined & opened so timestamp heartbeat is active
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
        let rpc_id = |cache: &immortal_net::ClassNetCacheView, name: &str| {
            cache.fields().find(|f| f.name == name).unwrap().rep_index
        };

        // Packet 0: ch=3 reliable RPCs (SetToggleZoom, SetAutoPurchase, UpdateLevelVisibility, RequestGraphData, ShortTimeout, AcknowledgePossession, ViewSelf)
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

        // Also include ch=80 ServerUpdateRemoteUserData + ServerFinalizeRemoteUserData + unknown ch=99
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
            immortal_net::BunchHeader {
                ch_index: 99,
                ch_type: immortal_net::Ue3ChannelType::Actor,
                flags: immortal_net::BunchFlags {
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
        // Within 45ms of open_real_actor_channels, no extra heartbeat should fire yet;
        // ServerAcknowledgePossession emits only the 3500-bit SEND_INVENTORY MarshalPackage.
        assert_eq!(s0.bunches.len(), 1);
        assert_eq!(s0.bunches[0].header.ch_type, Ue3ChannelType::Control);
        assert_eq!(s0.bunches[0].num_bits, 3500);

        // Packet 1: ch=3 ServerSetSpectatorLocation + ServerUpdateCamera after >45ms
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
        assert!(sess.replication.toggle_zoom);
        assert!(sess.replication.auto_purchase);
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
            let pkt = Ue3Packet::decode(raw_pkt).unwrap();
            decoded_bunches.extend(pkt.bunches);
        }
        assert!(decoded_bunches
            .iter()
            .any(|b| b.header.ch_index == crate::replication::PLAYER_PAWN_CHANNEL_INDEX));
        assert!(decoded_bunches
            .iter()
            .any(|b| b.header.ch_index == crate::replication::BOT_PRI_CHANNEL_INDEX));

        let ctrl_bunch = decoded_bunches
            .iter()
            .find(|b| b.header.ch_index == 0)
            .expect("expected Channel 0 0x27 COMBAT_MESSAGE bunch from burn tick");
        match ControlMessage::decode(&ctrl_bunch.data).unwrap() {
            ControlMessage::MarshalPackage { chunk, .. } => {
                // Verify 44B COMBAT_MESSAGE marshal payload contains device_id=10774, effect_id=15207, damage=40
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
}
