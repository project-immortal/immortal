// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Atomic UE3 / `PComNetConn` packet processor and legacy `CPackUdp` bunch dispatch.

use super::framing::{
    build_login_welcome_sequence, extract_url_param, has_all_required_packages, make_relative_seq,
    pack_ue3_replies, session_reply_prefix,
};
use super::runtime::GameServer;
use super::session::{
    apply_pcom_prefix_metadata, get_or_insert_session, ClientSession, SessionPhase,
};
use crate::replication::{
    is_fernando_device_channel, INVENTORY_MANAGER_CHANNEL_INDEX, PLAYABLE_PAWN_CHANNEL_INDEX,
    PRI_CHANNEL_INDEX,
};
use anyhow::Result;
use immortal_net::{
    Bunch, ControlMessage, HandshakePhase, Ue3Packet, ACTOR_CHANNEL_INDEX, CONTROL_CHANNEL_INDEX,
    DEFAULT_MAX_PACKET_BITS, EXUDP_MAX_PACKET_BITS, MAX_CHSEQUENCE,
};
use tracing::{debug, info};

impl GameServer {
    /// Handles an authentic UE3 / `PComNetConn` bit-packed UDP 7777 datagram.
    pub(crate) async fn handle_ue3_pcom_datagram(
        &self,
        data: &[u8],
        src: SocketAddr,
    ) -> Result<Vec<Vec<u8>>> {
        let pkt = Ue3Packet::decode(data)?;
        self.process_ue3_pcom_packet(pkt, src).await
    }

    /// Processes a decoded `Ue3Packet` atomically across all bunches.
    pub(crate) async fn process_ue3_pcom_packet(
        &self,
        pkt: Ue3Packet,
        src: std::net::SocketAddr,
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
            let prefix = session_reply_prefix(session);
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
                                match immortal_net::ActorBunchCodec::decode_bunch(
                                    bunch,
                                    cache,
                                    open_layout,
                                ) {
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

        if suppress_ack {
            return Ok(Vec::new());
        }

        if let Some(close_seq) = closed_channel_seq {
            info!(
                "🔌 Client {} closed Control Channel 0 (seq={})",
                src, close_seq
            );
        }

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

        // Atomic commit point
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
    pub(crate) fn handle_bunch(
        &self,
        bunch: Bunch,
        session: &mut ClientSession,
    ) -> Result<Vec<Bunch>> {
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
                    for reply in session.handshake.handle_control_message(msg)? {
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

use std::net::SocketAddr;
