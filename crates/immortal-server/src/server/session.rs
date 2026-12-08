// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! UDP client session lifecycle, bounded session table, and dynamic challenge material.

use crate::config::{GameServerConfig, SessionConfig, MAX_SESSIONS};
use crate::replication::ReplicationSession;
use immortal_extract::netcache::PackageMapManifest;
use immortal_net::{
    current_time_millis, sha256, ControlChannelHandshake, PcomPrefix, MAX_CHSEQUENCE, MAX_PACKETID,
};
use std::collections::{HashMap, HashSet};
use std::net::SocketAddr;
use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionPhase {
    Connected,
    HelloCompleted,
    HandshakeCompleted,
    MapLoaded,
    /// Post-`NMT_Join (0x09)` state with authentic `UActorChannel` opens.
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
    /// Creates a new `ClientSession` with default `retail-8-1` `SessionConfig`.
    pub fn new(
        addr: SocketAddr,
        session_id: u32,
        level_url: &str,
        game_class: &str,
        net_speed: u32,
    ) -> Self {
        Self::with_session_config(
            addr,
            session_id,
            level_url,
            game_class,
            net_speed,
            &SessionConfig::default(),
        )
    }

    /// Creates a new `ClientSession` initialized with `SessionConfig` preset & loadout.
    pub fn with_session_config(
        addr: SocketAddr,
        session_id: u32,
        level_url: &str,
        game_class: &str,
        net_speed: u32,
        session_cfg: &SessionConfig,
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
            replication: ReplicationSession::with_config(session_cfg),
            last_seen: Instant::now(),
        }
    }

    /// Returns `true` when every entry in `manifest` has been acknowledged via `0x08 NMT_Have`.
    pub fn has_all_required_packages(&self, manifest: &PackageMapManifest) -> bool {
        super::framing::has_all_required_packages(manifest, &self.acked_package_guids)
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

/// Bounded session table lookup/insert with oldest-`last_seen` eviction (`MAX_SESSIONS = 1024`).
pub(crate) fn get_or_insert_session<'a>(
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
        ClientSession::with_session_config(
            src,
            rand_session_id(),
            &config.level_url,
            &config.game_class,
            config.net_speed,
            &config.session,
        )
    });
    session.last_seen = Instant::now();
    session
}

pub(crate) fn rand_session_id() -> u32 {
    (current_time_millis() & 0xFFFF_FFFF) as u32
}

pub(crate) fn apply_pcom_prefix_metadata(session: &mut ClientSession, prefix: &PcomPrefix) {
    session.pcom_prefix = prefix.clone();
    if let Some(token) = prefix.session_token() {
        session.session_token = Some(*token);
    }
    if matches!(prefix, PcomPrefix::DedicatedSequenced { .. }) {
        session.is_dedicated = true;
    }
}

/// Derives per-session cookie (6 bytes) and challenge (24 bytes) dynamically via SHA-256.
pub(crate) fn derive_dedicated_session_material(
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
