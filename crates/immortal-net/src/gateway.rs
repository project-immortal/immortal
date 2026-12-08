// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Governed by: Cleanroom Preservation Standard & ICARO-42/b Ordinance
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! # Tokio TCP Auth Gateway
//! Cleanroom MCTS TCP Auth Gateway server (default port 9000).
//! Accepts incoming client connections, decodes `CPackFrame` packets, parses `SendLogin` RPCs,
//! and responds with `OnLoginResponse` packages routing authenticated players to the game server.

use crate::error::NetError;
use crate::framing::{CPackFrame, MagicToken, HEADER_LEN, MAX_PAYLOAD_LEN};
use crate::marshal::{LoginRequest, LoginResponse, MatchTicket};
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{broadcast, mpsc};
use tracing::{debug, error, info, warn};

const MCTS_QUEUE_STATE_IN_GAME: u32 = 8;
const MCTS_QUEUE_ID_CACHE_BREAKER: u64 = 435;

/// Configuration options for the Tokio TCP Auth Gateway server.
#[derive(Debug, Clone)]
pub struct AuthGatewayConfig {
    pub bind_addr: SocketAddr,
    pub game_server_host: String,
    pub game_server_port: u16,
    pub account_id: u64,
    pub player_name: String,
    pub session_token: String,
    pub match_ticket_str: String,
    pub compress_response: bool,
    pub post_login_settle_delay_ms: u64,
    pub post_login_invite_delay_ms: u64,
    pub post_login_accept_delay_ms: u64,
    pub post_login_launch_delay_ms: u64,
    pub post_launch_queue_state_delay_ms: u64,
    pub skip_match_invite: bool,
}

impl Default for AuthGatewayConfig {
    fn default() -> Self {
        Self {
            bind_addr: SocketAddr::from(([127, 0, 0, 1], crate::DEFAULT_AUTH_PORT)),
            game_server_host: "127.0.0.1".to_string(),
            game_server_port: crate::DEFAULT_GAME_PORT,
            account_id: 109775243102792335,
            player_name: "Fernando".to_string(),
            session_token: "IMMORTAL-DEV-SESSION-TICKET".to_string(),
            match_ticket_str: "IMMORTAL-MATCH-TICKET-7777".to_string(),
            compress_response: false,
            post_login_settle_delay_ms: 1500,
            post_login_invite_delay_ms: 100,
            post_login_accept_delay_ms: 4000,
            post_login_launch_delay_ms: 3000,
            post_launch_queue_state_delay_ms: 1500,
            skip_match_invite: false,
        }
    }
}

/// Running handle for the Tokio TCP Auth Gateway server, exposing shutdown and address inspection.
pub struct AuthGatewayHandle {
    shutdown_tx: broadcast::Sender<()>,
    local_addr: SocketAddr,
    join_handle: tokio::task::JoinHandle<Result<(), NetError>>,
}

impl AuthGatewayHandle {
    /// Returns the local socket address this gateway is listening on.
    pub fn local_addr(&self) -> SocketAddr {
        self.local_addr
    }

    /// Sends a shutdown signal to the accept loop and awaits graceful termination.
    pub async fn shutdown(self) -> Result<(), NetError> {
        let _ = self.shutdown_tx.send(());
        match self.join_handle.await {
            Ok(res) => res,
            Err(e) => Err(NetError::Io(std::io::Error::other(e.to_string()))),
        }
    }
}

/// Tokio-based TCP Auth Gateway server that authenticates client connections and routes players to game servers.
pub struct AuthGateway {
    listener: TcpListener,
    config: Arc<AuthGatewayConfig>,
}

impl AuthGateway {
    /// Binds the AuthGateway TCP listener to the specified socket address using default configuration settings.
    pub async fn bind(addr: SocketAddr) -> Result<Self, NetError> {
        let config = AuthGatewayConfig {
            bind_addr: addr,
            ..Default::default()
        };
        Self::bind_with_config(config).await
    }

    /// Binds the AuthGateway TCP listener using a custom [`AuthGatewayConfig`].
    pub async fn bind_with_config(config: AuthGatewayConfig) -> Result<Self, NetError> {
        let listener = TcpListener::bind(config.bind_addr).await?;
        Ok(Self {
            listener,
            config: Arc::new(config),
        })
    }

    /// Returns the local socket address of the underlying TCP listener.
    pub fn local_addr(&self) -> Result<SocketAddr, NetError> {
        self.listener.local_addr().map_err(NetError::Io)
    }

    /// Spawns the AuthGateway accept loop on a background Tokio task and returns an [`AuthGatewayHandle`].
    pub fn spawn(self) -> Result<AuthGatewayHandle, NetError> {
        let local_addr = self.local_addr()?;
        let (shutdown_tx, shutdown_rx) = broadcast::channel(1);
        let join_handle = tokio::spawn(async move { self.run(shutdown_rx).await });
        Ok(AuthGatewayHandle {
            shutdown_tx,
            local_addr,
            join_handle,
        })
    }

    /// Runs the AuthGateway accept loop until a shutdown signal is received.
    pub async fn run(self, mut shutdown: broadcast::Receiver<()>) -> Result<(), NetError> {
        let config = self.config;
        loop {
            tokio::select! {
                res = self.listener.accept() => {
                    match res {
                        Ok((stream, peer_addr)) => {
                            let cfg = Arc::clone(&config);
                            tokio::spawn(async move {
                                if let Err(e) = handle_connection(stream, peer_addr, cfg).await {
                                    warn!("Client connection {} finished or error: {:?}", peer_addr, e);
                                }
                            });
                        }
                        Err(e) => {
                            error!("AuthGateway accept error: {:?}", e);
                        }
                    }
                }
                _ = shutdown.recv() => {
                    info!("AuthGateway received shutdown signal, halting accept loop.");
                    break;
                }
            }
        }
        Ok(())
    }
}

pub use crate::mcts_handshake::{
    create_mcts_champion_roster_frame, create_mcts_change_map_frame,
    create_mcts_launch_map_instance_frame, create_mcts_login_response_frame,
    create_mcts_map_transition_frame, create_mcts_match_composition_frame,
    create_mcts_match_invitation_frame, create_mcts_match_status_frame,
    create_mcts_match_status_with_members_frame, create_mcts_player_svc_change_map_frame,
    create_mcts_queue_definition_frame, create_mcts_queue_state_update_frame,
    create_mcts_queue_status_frame, BOT_ID_FERNANDO, BOT_ID_VIKTOR, CHUNK1_HANDSHAKE, CHUNK2_ACK,
    CHUNK3_SESSION, MAP_GAME_ID_SHOOTING_RANGE, MAP_INSTANCE_ID_SHOOTING_RANGE,
    MCTS_CHAMPION_SELECT_ACK_FRAME, MCTS_CLIENT_AUTH_REQUEST_FLAGS, MCTS_CLIENT_AUTH_REQUEST_LEN,
    MCTS_CLIENT_CRYPTO_TICKET_FLAGS, MCTS_CLIENT_CRYPTO_TICKET_LEN,
    MCTS_FUNCTION_ID_CHAMPION_ROSTER, MCTS_FUNCTION_ID_CHANGE_MAP,
    MCTS_FUNCTION_ID_MAP_INSTANCE_ASSIGNED, MCTS_FUNCTION_ID_MAP_TRANSITION,
    MCTS_FUNCTION_ID_MATCH_INVITATION, MCTS_FUNCTION_ID_MATCH_STATUS,
    MCTS_FUNCTION_ID_ON_LOGIN_RESPONSE, MCTS_FUNCTION_ID_PLAYER_SVC_CHANGE_MAP,
    MCTS_FUNCTION_ID_PLAYER_SVC_LAUNCH_MAP_INSTANCE, MCTS_FUNCTION_ID_QUERY_SERVERS,
    MCTS_FUNCTION_ID_QUEUE_STATUS, MCTS_FUNCTION_ID_RECEIVE_CHANGE_MAP,
    MCTS_FUNCTION_ID_TERMINATE_SESSION, MCTS_HANDSHAKE_CHUNK1, MCTS_HANDSHAKE_CHUNK2_ACK,
    MCTS_HANDSHAKE_CHUNK3_SESSION, MCTS_HELLO_RESPONSE_FRAME, MCTS_HELLO_RESPONSE_PAYLOAD,
    MCTS_TOKEN_ACCOUNT_ID, MCTS_TOKEN_INVITED_MEMBERS, MCTS_TOKEN_MAP_HOST_NET_ADDR,
    MCTS_TOKEN_MATCH_COMPOSITION, MCTS_TOKEN_MEMBERS, MCTS_TOKEN_PORTAL_SESSION_ID,
    MCTS_TOKEN_QUEUE_CATEGORY, MCTS_TOKEN_TASK_FORCE, MCTS_TOKEN_TIMEOUT_WARNING,
    MCTS_WIRE_FLAG_CHUNK,
};

fn spawn_post_launch_queue_state_unlock(
    tx: mpsc::Sender<Vec<u8>>,
    delay_ms: u64,
    account_id: u64,
    bot_id: u32,
    peer_addr: SocketAddr,
) {
    tokio::spawn(async move {
        if delay_ms > 0 {
            tokio::time::sleep(tokio::time::Duration::from_millis(delay_ms)).await;
        }
        let frames = [
            create_mcts_queue_definition_frame(
                MCTS_QUEUE_ID_CACHE_BREAKER,
                MAP_GAME_ID_SHOOTING_RANGE,
                MCTS_QUEUE_STATE_IN_GAME,
            ),
            create_mcts_queue_definition_frame(
                434,
                MAP_GAME_ID_SHOOTING_RANGE,
                MCTS_QUEUE_STATE_IN_GAME,
            ),
            create_mcts_match_status_with_members_frame(
                MCTS_QUEUE_ID_CACHE_BREAKER,
                878850364,
                10,
                0,
                5,
                MCTS_QUEUE_STATE_IN_GAME,
                account_id,
                bot_id,
            ),
            create_mcts_match_status_with_members_frame(
                434,
                878850364,
                10,
                0,
                5,
                MCTS_QUEUE_STATE_IN_GAME,
                account_id,
                bot_id,
            ),
        ];
        for frame in frames {
            if tx.send(frame).await.is_err() {
                return;
            }
        }
        info!(
            "Dispatched post-launch QueueState={} unlock sequence (cache-break 434 -> {} -> 434) for {}",
            MCTS_QUEUE_STATE_IN_GAME, MCTS_QUEUE_ID_CACHE_BREAKER, peer_addr
        );
    });
}

async fn handle_connection(
    stream: TcpStream,
    peer_addr: SocketAddr,
    config: Arc<AuthGatewayConfig>,
) -> Result<(), NetError> {
    debug!("Accepted incoming MCTS TCP connection from {}", peer_addr);
    let (mut reader, mut writer) = stream.into_split();
    let (write_tx, mut write_rx) = mpsc::channel::<Vec<u8>>(128);

    // Dedicated writer task continuously flushing frames queued onto write_tx
    let writer_task = tokio::spawn(async move {
        while let Some(pkt) = write_rx.recv().await {
            writer.write_all(&pkt).await?;
            writer.flush().await?;
        }
        Ok::<(), std::io::Error>(())
    });

    let mut post_login_count: usize = 0;
    let mut login_completed = false;
    let mut matchmaking_started = false;
    let transition_dispatched = Arc::new(AtomicBool::new(false));

    loop {
        let mut header = [0u8; HEADER_LEN];
        match reader.read_exact(&mut header).await {
            Ok(_) => {
                debug!("Received wire header from {}: {:02x?}", peer_addr, &header);
            }
            Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => {
                info!("Peer {} closed connection (EOF)", peer_addr);
                break;
            }
            Err(e) => {
                error!("Peer {} read error: {:?}", peer_addr, e);
                return Err(NetError::Io(e));
            }
        }

        let field0 = u16::from_le_bytes([header[0], header[1]]);
        let field1 = u16::from_le_bytes([header[2], header[3]]);

        if login_completed {
            // Post-login frames with field0 == 0 encode a full MAX_PAYLOAD_LEN (0x7fe / 2046 byte)
            // chunk payload rather than an empty frame.
            let payload_len = if field0 == 0 {
                MAX_PAYLOAD_LEN
            } else {
                field0 as usize
            };
            let flags = field1;
            let mut payload = vec![0u8; payload_len];
            reader.read_exact(&mut payload).await?;
            post_login_count += 1;

            if payload_len <= 64 {
                debug!(
                    "Frame payload hex ({} bytes, flags 0x{:04x}): {:02x?}",
                    payload_len, flags, payload
                );
            }

            let has_fernando = payload.windows(2).any(|w| w == [0x9b, 0x08] || w == [0x08, 0x9b]) // agyis: no-mutant diagnostic logging
                || payload.windows(2).any(|w| w == 2203u16.to_le_bytes() || w == 2203u16.to_be_bytes()) // agyis: no-mutant diagnostic logging
                || payload.windows(2).any(|w| w == (BOT_ID_FERNANDO as u16).to_le_bytes() || w == (BOT_ID_FERNANDO as u16).to_be_bytes());
            let has_shooting_range_req = payload.windows(2).any(|w| w == 434u16.to_le_bytes())
                || payload
                    .windows(4)
                    .any(|w| w == MAP_GAME_ID_SHOOTING_RANGE.to_le_bytes());
            info!( // agyis: no-mutant logging
                "Received Live MCTS post-login/queue/champion select frame ({} bytes, flags 0x{:04x}, fernando={}, shooting_range={}) from {}",
                payload_len, flags, has_fernando, has_shooting_range_req, peer_addr
            );

            // If the client submits a champion selection or full-chunk draft frame while matchmaking is active,
            // reactively dispatch the match status 10 confirmation, MapInstanceAssigned (0x15c61937),
            // launch map instance, and ChangeMap (0x847de68b).
            if (has_fernando
                || (config.skip_match_invite && post_login_count >= 20 && payload_len >= 1000)
                || payload_len >= MAX_PAYLOAD_LEN)
                && post_login_count > 5
                && matchmaking_started
                && transition_dispatched
                    .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
                    .is_ok()
            {
                let bot_id = if has_fernando || config.skip_match_invite {
                    BOT_ID_FERNANDO
                } else {
                    BOT_ID_VIKTOR
                };
                let match_status_10 = create_mcts_match_status_with_members_frame(
                    434,
                    878850364,
                    10,
                    0,
                    5,
                    7,
                    config.account_id,
                    bot_id,
                );
                let match_composition_frame = create_mcts_match_composition_frame(
                    878850364,
                    434,
                    "IMMORTAL_SHOOTING_RANGE_PORTAL_SESSION",
                    config.account_id,
                    bot_id,
                );
                let launch_map_frame =
                    create_mcts_launch_map_instance_frame(434, 878850364, 60, [127, 0, 0, 1], 7777);
                let change_map_frame = create_mcts_change_map_frame(
                    MAP_GAME_ID_SHOOTING_RANGE,
                    MAP_INSTANCE_ID_SHOOTING_RANGE as u64,
                    true,
                );

                if config.skip_match_invite {
                    let queue_def_launching =
                        create_mcts_queue_definition_frame(434, MAP_GAME_ID_SHOOTING_RANGE, 7);
                    write_tx
                        .send(queue_def_launching)
                        .await
                        .map_err(|e| NetError::Io(std::io::Error::other(e.to_string())))?;
                }
                write_tx
                    .send(match_status_10)
                    .await
                    .map_err(|e| NetError::Io(std::io::Error::other(e.to_string())))?;
                write_tx
                    .send(match_composition_frame)
                    .await
                    .map_err(|e| NetError::Io(std::io::Error::other(e.to_string())))?;
                write_tx
                    .send(launch_map_frame)
                    .await
                    .map_err(|e| NetError::Io(std::io::Error::other(e.to_string())))?;
                write_tx
                    .send(change_map_frame)
                    .await
                    .map_err(|e| NetError::Io(std::io::Error::other(e.to_string())))?;
                spawn_post_launch_queue_state_unlock(
                    write_tx.clone(),
                    config.post_launch_queue_state_delay_ms,
                    config.account_id,
                    bot_id,
                    peer_addr,
                );
                if config.skip_match_invite {
                    info!(
                        "Reactively dispatched direct Shooting Range sequence (QueryServers, MatchStatus 10, MapInstanceAssigned 0x{:08x}, LaunchMapInstance, ChangeMap 0x847de68b) upon champion selection from {}",
                        MCTS_FUNCTION_ID_MAP_INSTANCE_ASSIGNED, peer_addr
                    );
                } else {
                    info!(
                        "Reactively dispatched MatchStatus 10, MapInstanceAssigned (0x{:08x}), LaunchMapInstance, and ChangeMap 0x847de68b upon champion selection from {}",
                        MCTS_FUNCTION_ID_MAP_INSTANCE_ASSIGNED, peer_addr
                    );
                }
            }

            // Respond if client requests queue catalog definitions (Function ID 0xaf434825 or RequestList)
            let is_query_servers = (payload.len() >= 4
                && payload
                    .windows(4)
                    .any(|w| w == MCTS_FUNCTION_ID_QUERY_SERVERS.to_le_bytes()))
                || payload
                    .windows(2)
                    .any(|w| w == MCTS_TOKEN_QUEUE_CATEGORY.to_le_bytes());
            if is_query_servers {
                let queue_state = if transition_dispatched.load(Ordering::SeqCst) {
                    MCTS_QUEUE_STATE_IN_GAME
                } else {
                    7
                };
                let queue_def_frame = create_mcts_queue_definition_frame(
                    434,
                    MAP_GAME_ID_SHOOTING_RANGE,
                    queue_state,
                );
                write_tx
                    .send(queue_def_frame)
                    .await
                    .map_err(|e| NetError::Io(std::io::Error::other(e.to_string())))?;
                info!(
                    "Dispatched MCTS queue catalog definition (queue_id 434, map_id {}) on client request from {}",
                    MAP_GAME_ID_SHOOTING_RANGE, peer_addr
                );
            }

            if (post_login_count == 1 || has_shooting_range_req) && !matchmaking_started {
                matchmaking_started = true;
                let tx = write_tx.clone();
                let cfg = Arc::clone(&config);
                let transition_flag = Arc::clone(&transition_dispatched);
                tokio::spawn(async move {
                    // Calibrated settling cadence: give client HUD time to finish scene and vendor loading before match launch
                    let settle_delay_ms = if cfg.skip_match_invite {
                        cfg.post_login_settle_delay_ms.min(350)
                    } else {
                        cfg.post_login_settle_delay_ms
                    };
                    if settle_delay_ms > 0 {
                        tokio::time::sleep(tokio::time::Duration::from_millis(settle_delay_ms))
                            .await;
                    }

                    if !cfg.skip_match_invite {
                        // Emit Shooting Range transition: QUEUE_DEFINITION (queue 434, map_id 1615)
                        // -> QUEUE_STATUS (queue 434, state 2 MQ_QUEUED)
                        // -> MATCH_STATUS queued (queue 434, match 0, queue_state 2 MQ_QUEUED)
                        // -> QUEUE_STATUS (queue 434, state 3 MQ_INVITED)
                        // -> MATCH_STATUS invited (queue 0, match 878850364, queue_state 3 MQ_INVITED)
                        // -> MATCH_INVITATION (queue 434, match 878850364, timeout 30s, Table 1619 account_id)
                        // -> QUEUE_STATUS (queue 434, state 4 MQ_ACCEPTED)
                        // -> MATCH_STATUS state 8 with members table (queue 0, match 878850364, queue_state 4 MQ_ACCEPTED)
                        // -> Champion Roster
                        // -> QUEUE_DEFINITION (queue 434, map_id 1615)
                        // -> QUEUE_STATUS (queue 434, state 7 MQ_LAUNCHING)
                        // -> MATCH_STATUS state 10 with members table (queue 434, match 878850364, queue_state 7 MQ_LAUNCHING)
                        // -> Map Transition
                        let queue_def_frame =
                            create_mcts_queue_definition_frame(434, MAP_GAME_ID_SHOOTING_RANGE, 7);
                        if tx.send(queue_def_frame).await.is_err() {
                            return;
                        }
                        info!(
                            "Dispatched MCTS queue catalog definition (queue_id 434, map_id {}) prior to queue status for {}",
                            MAP_GAME_ID_SHOOTING_RANGE, peer_addr
                        );

                        let queue_status_frame = create_mcts_queue_status_frame(434, 2, 0);
                        if tx.send(queue_status_frame).await.is_err() {
                            return;
                        }
                        info!(
                            "Dispatched MCTS QUEUE_STATUS (queue_id 434, state 2) for {}",
                            peer_addr
                        );

                        tokio::time::sleep(tokio::time::Duration::from_millis(50)).await;

                        let match_status_queued =
                            create_mcts_match_status_frame(434, 0, 0, 0, 0, 2);
                        if tx.send(match_status_queued).await.is_err() {
                            return;
                        }

                        if cfg.post_login_invite_delay_ms > 0 {
                            tokio::time::sleep(tokio::time::Duration::from_millis(
                                cfg.post_login_invite_delay_ms,
                            ))
                            .await;
                        }

                        let queue_status_invited = create_mcts_queue_status_frame(434, 3, 0);
                        if tx.send(queue_status_invited).await.is_err() {
                            return;
                        }

                        let match_status_invited =
                            create_mcts_match_status_frame(0, 878850364, 0, 30, 0, 3);
                        if tx.send(match_status_invited).await.is_err() {
                            return;
                        }

                        let match_invite_frame = create_mcts_match_invitation_frame(
                            434,
                            878850364,
                            30,
                            cfg.account_id as u32,
                        );
                        if tx.send(match_invite_frame).await.is_err() {
                            return;
                        }

                        // Cadence: allow client thread time to process OnMatchInvite and auto-accept,
                        // transitioning internal m_QueueState from 3 (MQ_INVITED) to 4 (MQ_ACCEPTED).
                        if cfg.post_login_accept_delay_ms > 0 {
                            tokio::time::sleep(tokio::time::Duration::from_millis(
                                cfg.post_login_accept_delay_ms,
                            ))
                            .await;
                        }

                        let queue_status_accepted = create_mcts_queue_status_frame(434, 4, 0);
                        if tx.send(queue_status_accepted).await.is_err() {
                            return;
                        }

                        // In authentic retail Paladins trace (pcaps/live_paladins_launch.log line 1084 & 1090),
                        // QueueId is 0 in both frames.
                        // launch_seconds is set to 30 in state 8 so that transitioning
                        // to launch_seconds 0 in state 10 forces FUN_1414f84f0 to detect a LaunchTime change (30 -> 0),
                        // run the tick handler, and fire AUTOPICK (FUN_1414d9350).
                        //
                        // PlayerLobbyState is set to 0 during state 8 so that transitioning to
                        // PlayerLobbyState 5 in state 10 satisfies the launch gate condition
                        // (PlayerLobbyState_OLD < 1 && PlayerLobbyState_NEW > 0 && MatchLobbyState != 1),
                        // firing event 0x3af7.
                        let match_status_8 = create_mcts_match_status_with_members_frame(
                            0,
                            878850364,
                            8,
                            30,
                            0,
                            4,
                            cfg.account_id,
                            BOT_ID_VIKTOR,
                        );
                        if tx.send(match_status_8).await.is_err() {
                            return;
                        }

                        // NOTE: `BOT_ID_FERNANDO` (`LEGACY_GATEWAY_FERNANDO_BOT_ID = 2285`) collides with
                        // retail `VIKTOR = 2285`; preserved pending live Wave 2/3 validation against retail `2071`.
                        let champion_roster_frame = create_mcts_champion_roster_frame(&[
                            1026,
                            1024,
                            1025,
                            1027,
                            BOT_ID_FERNANDO,
                            BOT_ID_VIKTOR,
                            2205,
                            2404,
                            2512,
                        ]);
                        if tx.send(champion_roster_frame).await.is_err() {
                            return;
                        }

                        if cfg.post_login_launch_delay_ms > 0 {
                            tokio::time::sleep(tokio::time::Duration::from_millis(
                                cfg.post_login_launch_delay_ms,
                            ))
                            .await;
                        }
                    }

                    if transition_flag.load(Ordering::SeqCst) {
                        return;
                    }

                    // Ground truth from cleanroom decompiler analysis (RCA MISSION-2026-IMMORTAL-RCA-QUEUE-STATE-001):
                    // QUEUE_STATUS (0x2cdbafe1) only updates Token 36 and 912 in FUN_1400e7500, discarding Token 1646.
                    // Token 1646 (MCTS_TOKEN_QUEUE_STATE) is parsed EXCLUSIVELY by FUN_1400e5c50 under OnQueryServers
                    // (0xaf434825 / MCTS_FUNCTION_ID_QUERY_SERVERS), which sets QueueEntry[434].QueueState = 7 (MQ_LAUNCHING).
                    // In ShippingPC-ChaosGame.exe: FUN_140d39e50 at 0x140d39f0d..0x140d39f1b, the client evaluates
                    // UTgMatchLobby->QueueState at offset 0x1d8, asserting QueueState == 7 or 9 before arming map session
                    // descriptors [rbx+0x874] and [rbx+0x88c].
                    // Dispatching OnQueryServers primes QueueEntry[434].QueueState = 7 in client memory. When MATCH_STATUS 10
                    // arrives with QueueId = 434, UTgMatchLobby breaks its cache, executes FindQueueById(434), and copies
                    // QueueEntry[434].QueueState (7) into [UTgMatchLobby + 0x1d8], satisfying gate 0x140d39f1b.
                    let queue_def_launching =
                        create_mcts_queue_definition_frame(434, MAP_GAME_ID_SHOOTING_RANGE, 7);
                    if tx.send(queue_def_launching).await.is_err() {
                        return;
                    }
                    info!(
                        "Dispatched MCTS queue definition priming QueueState = 7 (queue_id 434) for {}",
                        peer_addr
                    );

                    if !cfg.skip_match_invite {
                        let queue_status_launching = create_mcts_queue_status_frame(434, 7, 0);
                        if tx.send(queue_status_launching).await.is_err() {
                            return;
                        }
                    }

                    // In ShippingPC-ChaosGame.exe: FUN_1400caf60 line 1400cb238 asserts MatchLobby->QueueId != 0
                    // before processing 0x39d5ce77 and copying QueueState = 7 to [UTgMatchLobby + 0x1d8].
                    // Therefore, MATCH_STATUS 10 (which transitions QueueId from 0 to 434) MUST be dispatched FIRST.

                    let bot_id = if cfg.skip_match_invite {
                        BOT_ID_FERNANDO
                    } else {
                        BOT_ID_VIKTOR
                    };
                    let match_status_10 = create_mcts_match_status_with_members_frame(
                        434,
                        878850364,
                        10,
                        0,
                        5,
                        7,
                        cfg.account_id,
                        bot_id,
                    );
                    if tx.send(match_status_10.clone()).await.is_err() {
                        return;
                    }

                    if !cfg.skip_match_invite {
                        let queue_state_update =
                            create_mcts_queue_state_update_frame(878850364, 434, 7);
                        if tx.send(queue_state_update).await.is_err() {
                            return;
                        }
                        info!(
                            "Dispatched MCTS QueueState update frame 0x39d5ce77 (QueueState: 7) for {}",
                            peer_addr
                        );

                        tokio::time::sleep(tokio::time::Duration::from_millis(50)).await;
                        if tx.send(match_status_10).await.is_err() {
                            return;
                        }
                    }

                    if transition_flag
                        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
                        .is_err()
                    {
                        return;
                    }

                    let match_composition_frame = create_mcts_match_composition_frame(
                        878850364,
                        434,
                        "IMMORTAL_SHOOTING_RANGE_PORTAL_SESSION",
                        cfg.account_id,
                        BOT_ID_FERNANDO,
                    );
                    if tx.send(match_composition_frame).await.is_err() {
                        return;
                    }

                    if !cfg.skip_match_invite {
                        tokio::time::sleep(tokio::time::Duration::from_millis(850)).await;
                    }

                    let launch_map_frame = create_mcts_launch_map_instance_frame(
                        434,
                        878850364,
                        60,
                        [127, 0, 0, 1],
                        7777,
                    );
                    if tx.send(launch_map_frame).await.is_err() {
                        return;
                    }

                    // Grounded in cleanroom decompiler analysis of MctsInterface.dll (0x1800db730 -> FUN_1800da6e0)
                    // and ShippingPC-ChaosGame.exe (FUN_140d39e50 line 85).
                    // Function ID 0x847de68b is the authentic ChangeMap RPC. Legacy 0xe621824e triggers an explicit
                    // virtual logoff routine (*param_1 + 0xe8)() when Gazebo is active.
                    // Token 1536 (compel) is set to true (0x01) to force immediate engine scene transition,
                    // Token 682 is Shooting Range mapGameId (1615), and Token 685 is mapInstanceId (1282927737).
                    let change_map_frame = create_mcts_change_map_frame(
                        MAP_GAME_ID_SHOOTING_RANGE,
                        MAP_INSTANCE_ID_SHOOTING_RANGE as u64,
                        true,
                    );
                    if tx.send(change_map_frame).await.is_err() {
                        return;
                    }
                    spawn_post_launch_queue_state_unlock(
                        tx.clone(),
                        cfg.post_launch_queue_state_delay_ms,
                        cfg.account_id,
                        bot_id,
                        peer_addr,
                    );

                    info!(
                        "Dispatched Live MCTS Shooting Range transition sequence (queued -> invited -> invite -> status 8 -> roster -> status 10 -> map_instance_assigned 0x{:08x} -> launch_map_instance -> change_map 0x847de68b) for {}",
                        MCTS_FUNCTION_ID_MAP_INSTANCE_ASSIGNED, peer_addr
                    );
                });
            }
        } else if field0 == MCTS_CLIENT_AUTH_REQUEST_LEN && field1 == MCTS_CLIENT_AUTH_REQUEST_FLAGS
        {
            // Live MCTS Step 1: Client Auth Request / Hello (405 bytes, flags 0x0000)
            let mut payload = vec![0u8; MCTS_CLIENT_AUTH_REQUEST_LEN as usize];
            reader.read_exact(&mut payload).await?;

            let hex_preview = payload
                .iter()
                .take(16)
                .map(|b| format!("{:02x}", b))
                .collect::<String>();
            info!(
                "Received Live MCTS Step 1 Hello (405 bytes) from {}: {}...",
                peer_addr, hex_preview
            );

            // Respond with unencrypted CMarshal Hello response (wire flags 0x0000, 20-byte payload)
            // Client checks Field 2 (true) and Field 4 (1), setting CPackSession to authenticated.
            write_tx
                .send(MCTS_HELLO_RESPONSE_FRAME.to_vec())
                .await
                .map_err(|e| NetError::Io(std::io::Error::other(e.to_string())))?;
            info!(
                "Sent unencrypted Live MCTS Hello Response (24 bytes, flags 0x0000) to {}. Awaiting SendLogin...",
                peer_addr
            );
        } else if (field0 == MCTS_CLIENT_CRYPTO_TICKET_LEN
            && field1 == MCTS_CLIENT_CRYPTO_TICKET_FLAGS)
            || (field0 > 0 && field1 == 0x0100)
        {
            // Live MCTS Step 2: Client SendLogin (1117 bytes or chunked wire transport)
            let mut payload = vec![0u8; field0 as usize];
            reader.read_exact(&mut payload).await?;

            info!(
                "Received Live MCTS Step 2 SendLogin ({} bytes, flags 0x{:04x}) from {}",
                field0, field1, peer_addr
            );

            // Send Chunk 2 ACK (21 bytes) with wire header [21 as u16, 0x0100]
            let mut ack_pkt = Vec::with_capacity(4 + MCTS_HANDSHAKE_CHUNK2_ACK.len());
            ack_pkt.extend_from_slice(&(MCTS_HANDSHAKE_CHUNK2_ACK.len() as u16).to_le_bytes());
            ack_pkt.extend_from_slice(&MCTS_WIRE_FLAG_CHUNK.to_le_bytes());
            ack_pkt.extend_from_slice(&MCTS_HANDSHAKE_CHUNK2_ACK);
            write_tx
                .send(ack_pkt)
                .await
                .map_err(|e| NetError::Io(std::io::Error::other(e.to_string())))?;

            // Send Chunk 3 Session (75 bytes, which already contains the 3 framed subpackets)
            write_tx
                .send(MCTS_HANDSHAKE_CHUNK3_SESSION.to_vec())
                .await
                .map_err(|e| NetError::Io(std::io::Error::other(e.to_string())))?;

            // Send authentic Live MCTS OnLoginResponse wire frame (reverse engineered CMarshalRow::Store format)
            let login_frame = create_mcts_login_response_frame(
                config.account_id,
                &config.player_name,
                &config.session_token,
            );
            write_tx
                .send(login_frame)
                .await
                .map_err(|e| NetError::Io(std::io::Error::other(e.to_string())))?;

            let queue_def_frame =
                create_mcts_queue_definition_frame(434, MAP_GAME_ID_SHOOTING_RANGE, 7);
            write_tx
                .send(queue_def_frame)
                .await
                .map_err(|e| NetError::Io(std::io::Error::other(e.to_string())))?;
            info!(
                "Dispatched MCTS queue catalog definition (queue_id 434, map_id {}) for {}",
                MAP_GAME_ID_SHOOTING_RANGE, peer_addr
            );

            // Emit OnMatchStatus frame declaring initial lobby state (queue_id 0, match_id 0, match_lobby_state 0, launch_seconds 0, player_lobby_state 0, player_queue_state 0)
            let initial_status_frame = create_mcts_match_status_frame(0, 0, 0, 0, 0, 0);
            write_tx
                .send(initial_status_frame)
                .await
                .map_err(|e| NetError::Io(std::io::Error::other(e.to_string())))?;

            // Emit initial champion roster frame granting playable champions
            // (preserving `BOT_ID_FERNANDO` / `LEGACY_GATEWAY_FERNANDO_BOT_ID = 2285` wire parity).
            let initial_champion_roster = create_mcts_champion_roster_frame(&[
                1026,
                1024,
                1025,
                1027,
                BOT_ID_FERNANDO,
                BOT_ID_VIKTOR,
                2205,
                2404,
                2512,
            ]);
            write_tx
                .send(initial_champion_roster)
                .await
                .map_err(|e| NetError::Io(std::io::Error::other(e.to_string())))?;

            info!(
                "Sent Live MCTS Chunk 2 ACK, Chunk 3 Session, OnLoginResponse, OnMatchStatus, and Initial Champion Roster to {}",
                peer_addr
            );
            login_completed = true;
        } else {
            // Synthetic / standard CPackFrame flow
            let magic = MagicToken::from_u16(field0)?;
            let payload_len = field1 as usize;

            if payload_len > MAX_PAYLOAD_LEN {
                return Err(NetError::PayloadTooLarge {
                    length: payload_len,
                    max: MAX_PAYLOAD_LEN,
                });
            }

            let mut payload = vec![0u8; payload_len];
            reader.read_exact(&mut payload).await?;

            let req_frame = CPackFrame { magic, payload };
            let uncompressed_req = req_frame.uncompressed_payload()?;

            let login_req = LoginRequest::from_bytes(&uncompressed_req)?;
            debug!(
                "Validated SendLogin RPC from {}: version={}, platform_token={}",
                peer_addr, login_req.client_version, login_req.platform_token
            );

            // Construct OnLoginResponse
            let match_ticket = MatchTicket::new(
                &config.game_server_host,
                config.game_server_port,
                &config.match_ticket_str,
            );

            let response = LoginResponse::new(
                config.account_id as i32,
                &config.session_token,
                match_ticket,
            );

            let response_bytes = response.to_bytes()?;

            let should_compress = config.compress_response || magic == MagicToken::Compressed;
            let response_packet = if should_compress {
                CPackFrame::encode_compressed(&response_bytes)?
            } else {
                CPackFrame::encode_uncompressed(&response_bytes)?
            };

            write_tx
                .send(response_packet)
                .await
                .map_err(|e| NetError::Io(std::io::Error::other(e.to_string())))?;
            debug!("Sent OnLoginResponse to {}", peer_addr);
        }
    }

    drop(write_tx);
    let _ = writer_task.await;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_auth_gateway_config_default_cadence() {
        let config = AuthGatewayConfig::default();
        assert_eq!(config.account_id, 109775243102792335);
        assert_eq!(config.post_login_settle_delay_ms, 1500);
        assert_eq!(config.post_login_invite_delay_ms, 100);
        assert_eq!(config.post_login_accept_delay_ms, 4000);
        assert_eq!(config.post_login_launch_delay_ms, 3000);
        assert_eq!(config.post_launch_queue_state_delay_ms, 1500);
        assert!(!config.skip_match_invite);
    }

    #[tokio::test]
    async fn test_auth_gateway_skip_match_invite_direct_launch() {
        let config = AuthGatewayConfig {
            bind_addr: SocketAddr::from(([127, 0, 0, 1], 0)),
            skip_match_invite: true,
            ..Default::default()
        };
        let gateway = AuthGateway::bind_with_config(config).await.unwrap();
        let addr = gateway.local_addr().unwrap();
        let handle = gateway.spawn().unwrap();

        let mut stream = TcpStream::connect(addr).await.unwrap();

        // Step 1: Client Auth Request / Hello (405 bytes, flags 0x0000)
        let mut hello = Vec::with_capacity(4 + MCTS_CLIENT_AUTH_REQUEST_LEN as usize);
        hello.extend_from_slice(&MCTS_CLIENT_AUTH_REQUEST_LEN.to_le_bytes());
        hello.extend_from_slice(&MCTS_CLIENT_AUTH_REQUEST_FLAGS.to_le_bytes());
        hello.resize(4 + MCTS_CLIENT_AUTH_REQUEST_LEN as usize, 0);
        stream.write_all(&hello).await.unwrap();

        // Read Hello Response (24 bytes)
        let mut hello_resp = [0u8; 24];
        stream.read_exact(&mut hello_resp).await.unwrap();

        // Step 2: Client SendLogin (1117 bytes, flags 0x0000) and drain login/roster frames
        let mut login = Vec::with_capacity(4 + MCTS_CLIENT_CRYPTO_TICKET_LEN as usize);
        login.extend_from_slice(&MCTS_CLIENT_CRYPTO_TICKET_LEN.to_le_bytes());
        login.extend_from_slice(&MCTS_CLIENT_CRYPTO_TICKET_FLAGS.to_le_bytes());
        login.resize(4 + MCTS_CLIENT_CRYPTO_TICKET_LEN as usize, 0);
        stream.write_all(&login).await.unwrap();

        let mut login_buf = Vec::new();
        tokio::time::timeout(tokio::time::Duration::from_secs(2), async {
            let mut buf = [0u8; 4096];
            loop {
                let n = stream.read(&mut buf).await.unwrap();
                assert!(n > 0);
                login_buf.extend_from_slice(&buf[..n]);
                if login_buf
                    .windows(4)
                    .any(|w| w == MCTS_FUNCTION_ID_CHAMPION_ROSTER.to_le_bytes())
                {
                    break;
                }
            }
        })
        .await
        .expect("timed out waiting for login roster");

        // Step 3: Post-login trigger frame (4 bytes, flags 0x0000)
        let started_at = std::time::Instant::now();
        let mut post_login = Vec::with_capacity(8);
        post_login.extend_from_slice(&4u16.to_le_bytes());
        post_login.extend_from_slice(&0u16.to_le_bytes());
        post_login.extend_from_slice(&[0u8; 4]);
        stream.write_all(&post_login).await.unwrap();

        let mut received = Vec::new();
        let mut saw_change_map = false;
        let read_res = tokio::time::timeout(tokio::time::Duration::from_secs(5), async {
            let mut buf = [0u8; 4096];
            loop {
                let n = stream.read(&mut buf).await.unwrap();
                if n == 0 {
                    break;
                }
                received.extend_from_slice(&buf[..n]);
                if received
                    .windows(4)
                    .any(|w| w == MCTS_FUNCTION_ID_CHANGE_MAP.to_le_bytes())
                {
                    saw_change_map = true;
                    break;
                }
            }
        })
        .await;
        let elapsed = started_at.elapsed();
        assert!(read_res.is_ok(), "timed out waiting for ChangeMap");
        assert!(saw_change_map, "expected ChangeMap frame");
        assert!(
            elapsed < std::time::Duration::from_millis(700),
            "expected ChangeMap within 700ms in skip_match_invite mode, got {:?}",
            elapsed
        );
        assert!(
            received
                .windows(4)
                .any(|w| w == BOT_ID_FERNANDO.to_le_bytes()),
            "expected BOT_ID_FERNANDO in skip_match_invite launch sequence"
        );

        assert!(
            !received
                .windows(4)
                .any(|w| w == MCTS_FUNCTION_ID_MATCH_INVITATION.to_le_bytes()),
            "skip_match_invite=true must NOT emit OnMatchInvite"
        );
        assert!(
            !received
                .windows(4)
                .any(|w| w == 0x39d5_ce77u32.to_le_bytes()),
            "skip_match_invite=true must NOT emit 0x39d5ce77 (TgUIMatchLobby push)"
        );
        assert!(
            received
                .windows(4)
                .any(|w| w == MCTS_FUNCTION_ID_QUERY_SERVERS.to_le_bytes()),
            "expected OnQueryServers (queue_def_launching) frame"
        );
        assert!(
            !received
                .windows(4)
                .any(|w| w == MCTS_FUNCTION_ID_QUEUE_STATUS.to_le_bytes()),
            "skip_match_invite=true must NOT emit QUEUE_STATUS"
        );
        assert_eq!(
            received
                .windows(4)
                .filter(|w| *w == MCTS_FUNCTION_ID_MATCH_STATUS.to_le_bytes())
                .count(),
            1,
            "skip_match_invite=true must emit MatchStatus 10 exactly once"
        );
        assert!(
            received
                .windows(4)
                .any(|w| w == MCTS_FUNCTION_ID_MAP_INSTANCE_ASSIGNED.to_le_bytes()),
            "expected MapInstanceAssigned frame"
        );
        assert!(
            received
                .windows(4)
                .any(|w| w == MCTS_FUNCTION_ID_PLAYER_SVC_LAUNCH_MAP_INSTANCE.to_le_bytes()),
            "expected LaunchMapInstance frame"
        );

        drop(stream);
        handle.shutdown().await.unwrap();
    }

    #[tokio::test]
    async fn test_auth_gateway_reactive_fast_path_emits_query_servers_without_queue_state_update() {
        let config = AuthGatewayConfig {
            bind_addr: SocketAddr::from(([127, 0, 0, 1], 0)),
            post_login_settle_delay_ms: 2000,
            skip_match_invite: true,
            ..Default::default()
        };
        let gateway = AuthGateway::bind_with_config(config).await.unwrap();
        let addr = gateway.local_addr().unwrap();
        let handle = gateway.spawn().unwrap();

        let mut stream = TcpStream::connect(addr).await.unwrap();

        // Step 1: Client Auth Request / Hello (405 bytes, flags 0x0000)
        let mut hello = Vec::with_capacity(4 + MCTS_CLIENT_AUTH_REQUEST_LEN as usize);
        hello.extend_from_slice(&MCTS_CLIENT_AUTH_REQUEST_LEN.to_le_bytes());
        hello.extend_from_slice(&MCTS_CLIENT_AUTH_REQUEST_FLAGS.to_le_bytes());
        hello.resize(4 + MCTS_CLIENT_AUTH_REQUEST_LEN as usize, 0);
        stream.write_all(&hello).await.unwrap();

        let mut hello_resp = [0u8; 24];
        stream.read_exact(&mut hello_resp).await.unwrap();

        // Step 2: Client SendLogin (1117 bytes, flags 0x0000) and drain login/roster frames
        let mut login = Vec::with_capacity(4 + MCTS_CLIENT_CRYPTO_TICKET_LEN as usize);
        login.extend_from_slice(&MCTS_CLIENT_CRYPTO_TICKET_LEN.to_le_bytes());
        login.extend_from_slice(&MCTS_CLIENT_CRYPTO_TICKET_FLAGS.to_le_bytes());
        login.resize(4 + MCTS_CLIENT_CRYPTO_TICKET_LEN as usize, 0);
        stream.write_all(&login).await.unwrap();

        let mut login_buf = Vec::new();
        tokio::time::timeout(tokio::time::Duration::from_secs(2), async {
            let mut buf = [0u8; 4096];
            loop {
                let n = stream.read(&mut buf).await.unwrap();
                assert!(n > 0);
                login_buf.extend_from_slice(&buf[..n]);
                if login_buf
                    .windows(4)
                    .any(|w| w == MCTS_FUNCTION_ID_CHAMPION_ROSTER.to_le_bytes())
                {
                    break;
                }
            }
        })
        .await
        .expect("timed out waiting for login roster");

        // Step 3: Send 6 post-login frames; the 6th carries BOT_ID_FERNANDO to trigger the reactive fast-path
        // immediately before the 350ms timer fires.
        for i in 0..6u8 {
            let mut post_login = Vec::with_capacity(8);
            post_login.extend_from_slice(&4u16.to_le_bytes());
            post_login.extend_from_slice(&0u16.to_le_bytes());
            if i == 5 {
                post_login.extend_from_slice(&(BOT_ID_FERNANDO as u16).to_le_bytes());
                post_login.extend_from_slice(&[0u8; 2]);
            } else {
                post_login.extend_from_slice(&[0u8; 4]);
            }
            stream.write_all(&post_login).await.unwrap();
        }

        let mut received = Vec::new();
        let read_res = tokio::time::timeout(tokio::time::Duration::from_secs(2), async {
            let mut buf = [0u8; 4096];
            loop {
                let n = stream.read(&mut buf).await.unwrap();
                if n == 0 {
                    break;
                }
                received.extend_from_slice(&buf[..n]);
                if received
                    .windows(4)
                    .any(|w| w == MCTS_FUNCTION_ID_CHANGE_MAP.to_le_bytes())
                {
                    break;
                }
            }
        })
        .await;
        assert!(read_res.is_ok(), "timed out waiting for reactive ChangeMap");

        let query_pos = received
            .windows(4)
            .rposition(|w| w == MCTS_FUNCTION_ID_QUERY_SERVERS.to_le_bytes())
            .expect("expected QueryServers frame before ChangeMap");
        let change_map_pos = received
            .windows(4)
            .position(|w| w == MCTS_FUNCTION_ID_CHANGE_MAP.to_le_bytes())
            .expect("expected ChangeMap frame");

        assert!(query_pos < change_map_pos);
        assert!(
            !received
                .windows(4)
                .any(|w| w == MCTS_FUNCTION_ID_QUEUE_STATUS.to_le_bytes()),
            "reactive skip_match_invite=true must NOT emit QUEUE_STATUS"
        );
        assert_eq!(
            received
                .windows(4)
                .filter(|w| *w == MCTS_FUNCTION_ID_MATCH_STATUS.to_le_bytes())
                .count(),
            1,
            "reactive skip_match_invite=true must emit MatchStatus 10 exactly once"
        );
        assert!(
            !received
                .windows(4)
                .any(|w| w == 0x39d5_ce77u32.to_le_bytes()),
            "reactive skip_match_invite=true must NOT emit 0x39d5ce77"
        );

        drop(stream);
        handle.shutdown().await.unwrap();
    }

    #[tokio::test]
    async fn test_auth_gateway_reactive_fast_path_triggers_on_1000b_frame_at_count_20() {
        let config = AuthGatewayConfig {
            bind_addr: SocketAddr::from(([127, 0, 0, 1], 0)),
            post_login_settle_delay_ms: 2000,
            skip_match_invite: true,
            ..Default::default()
        };
        let gateway = AuthGateway::bind_with_config(config).await.unwrap();
        let addr = gateway.local_addr().unwrap();
        let handle = gateway.spawn().unwrap();

        let mut stream = TcpStream::connect(addr).await.unwrap();

        // Step 1: Client Auth Request / Hello (405 bytes, flags 0x0000)
        let mut hello = Vec::with_capacity(4 + MCTS_CLIENT_AUTH_REQUEST_LEN as usize);
        hello.extend_from_slice(&MCTS_CLIENT_AUTH_REQUEST_LEN.to_le_bytes());
        hello.extend_from_slice(&MCTS_CLIENT_AUTH_REQUEST_FLAGS.to_le_bytes());
        hello.resize(4 + MCTS_CLIENT_AUTH_REQUEST_LEN as usize, 0);
        stream.write_all(&hello).await.unwrap();

        let mut hello_resp = [0u8; 24];
        stream.read_exact(&mut hello_resp).await.unwrap();

        // Step 2: Client SendLogin (1117 bytes, flags 0x0000) and drain login/roster frames
        let mut login = Vec::with_capacity(4 + MCTS_CLIENT_CRYPTO_TICKET_LEN as usize);
        login.extend_from_slice(&MCTS_CLIENT_CRYPTO_TICKET_LEN.to_le_bytes());
        login.extend_from_slice(&MCTS_CLIENT_CRYPTO_TICKET_FLAGS.to_le_bytes());
        login.resize(4 + MCTS_CLIENT_CRYPTO_TICKET_LEN as usize, 0);
        stream.write_all(&login).await.unwrap();

        let mut login_buf = Vec::new();
        tokio::time::timeout(tokio::time::Duration::from_secs(2), async {
            let mut buf = [0u8; 4096];
            loop {
                let n = stream.read(&mut buf).await.unwrap();
                assert!(n > 0);
                login_buf.extend_from_slice(&buf[..n]);
                if login_buf
                    .windows(4)
                    .any(|w| w == MCTS_FUNCTION_ID_CHAMPION_ROSTER.to_le_bytes())
                {
                    break;
                }
            }
        })
        .await
        .expect("timed out waiting for login roster");

        // Step 3: Send 19 small frames, then a 1631B frame without BOT_ID_FERNANDO (post_login_count == 20).
        let started_at = std::time::Instant::now();
        for _ in 0..19 {
            let mut small = Vec::with_capacity(8);
            small.extend_from_slice(&4u16.to_le_bytes());
            small.extend_from_slice(&0u16.to_le_bytes());
            small.extend_from_slice(&[0u8; 4]);
            stream.write_all(&small).await.unwrap();
        }
        let mut frame_1631 = Vec::with_capacity(4 + 1631);
        frame_1631.extend_from_slice(&1631u16.to_le_bytes());
        frame_1631.extend_from_slice(&0u16.to_le_bytes());
        frame_1631.resize(4 + 1631, 0);
        stream.write_all(&frame_1631).await.unwrap();

        let mut received = Vec::new();
        let read_res = tokio::time::timeout(tokio::time::Duration::from_secs(2), async {
            let mut buf = [0u8; 4096];
            loop {
                let n = stream.read(&mut buf).await.unwrap();
                if n == 0 {
                    break;
                }
                received.extend_from_slice(&buf[..n]);
                if received
                    .windows(4)
                    .any(|w| w == MCTS_FUNCTION_ID_CHANGE_MAP.to_le_bytes())
                {
                    break;
                }
            }
        })
        .await;
        assert!(read_res.is_ok(), "timed out waiting for reactive ChangeMap");
        assert!(
            started_at.elapsed() < std::time::Duration::from_millis(250),
            "before 350ms timer cap"
        );
        assert!(received
            .windows(4)
            .any(|w| w == MCTS_FUNCTION_ID_QUERY_SERVERS.to_le_bytes()));
        assert!(received
            .windows(4)
            .any(|w| w == BOT_ID_FERNANDO.to_le_bytes()));
        assert_eq!(
            received
                .windows(4)
                .filter(|w| *w == MCTS_FUNCTION_ID_MATCH_STATUS.to_le_bytes())
                .count(),
            1
        );
        assert!(!received
            .windows(4)
            .any(|w| w == MCTS_FUNCTION_ID_QUEUE_STATUS.to_le_bytes()));
        assert!(!received
            .windows(4)
            .any(|w| w == 0x39d5_ce77u32.to_le_bytes()));

        drop(stream);
        handle.shutdown().await.unwrap();
    }

    #[tokio::test]
    async fn test_auth_gateway_post_launch_queue_state_unlock_breaks_cache_434_435_434() {
        let config = AuthGatewayConfig {
            bind_addr: SocketAddr::from(([127, 0, 0, 1], 0)),
            post_login_settle_delay_ms: 10,
            post_launch_queue_state_delay_ms: 0,
            skip_match_invite: true,
            ..Default::default()
        };
        let gateway = AuthGateway::bind_with_config(config).await.unwrap();
        let addr = gateway.local_addr().unwrap();
        let handle = gateway.spawn().unwrap();

        let mut stream = TcpStream::connect(addr).await.unwrap();

        // Step 1: Client Auth Request / Hello
        let mut hello = Vec::with_capacity(4 + MCTS_CLIENT_AUTH_REQUEST_LEN as usize);
        hello.extend_from_slice(&MCTS_CLIENT_AUTH_REQUEST_LEN.to_le_bytes());
        hello.extend_from_slice(&MCTS_CLIENT_AUTH_REQUEST_FLAGS.to_le_bytes());
        hello.resize(4 + MCTS_CLIENT_AUTH_REQUEST_LEN as usize, 0);
        stream.write_all(&hello).await.unwrap();
        let mut hello_resp = [0u8; 24];
        stream.read_exact(&mut hello_resp).await.unwrap();

        // Step 2: Client SendLogin and drain login/roster frames
        let mut login = Vec::with_capacity(4 + MCTS_CLIENT_CRYPTO_TICKET_LEN as usize);
        login.extend_from_slice(&MCTS_CLIENT_CRYPTO_TICKET_LEN.to_le_bytes());
        login.extend_from_slice(&MCTS_CLIENT_CRYPTO_TICKET_FLAGS.to_le_bytes());
        login.resize(4 + MCTS_CLIENT_CRYPTO_TICKET_LEN as usize, 0);
        stream.write_all(&login).await.unwrap();

        let mut login_buf = Vec::new();
        tokio::time::timeout(tokio::time::Duration::from_secs(2), async {
            let mut buf = [0u8; 4096];
            loop {
                let n = stream.read(&mut buf).await.unwrap();
                assert!(n > 0);
                login_buf.extend_from_slice(&buf[..n]);
                if login_buf
                    .windows(4)
                    .any(|w| w == MCTS_FUNCTION_ID_CHAMPION_ROSTER.to_le_bytes())
                {
                    break;
                }
            }
        })
        .await
        .expect("timed out waiting for login roster");

        // Step 3: Trigger launch and read all frames through the 4 post-launch QueueState=8 unlock frames
        let mut post_login = Vec::with_capacity(8);
        post_login.extend_from_slice(&4u16.to_le_bytes());
        post_login.extend_from_slice(&0u16.to_le_bytes());
        post_login.extend_from_slice(&[0u8; 4]);
        stream.write_all(&post_login).await.unwrap();

        let mut frames: Vec<Vec<u8>> = Vec::new();
        let read_res = tokio::time::timeout(tokio::time::Duration::from_secs(2), async {
            // Expected in skip_match_invite=true mode:
            // [0] QueryServers(434, 7), [1] MatchStatus(434, 7), [2] MapInstanceAssigned,
            // [3] LaunchMapInstance, [4] ChangeMap,
            // [5] QueryServers(435, 8), [6] QueryServers(434, 8),
            // [7] MatchStatus(435, 8), [8] MatchStatus(434, 8)
            for _ in 0..9 {
                let mut hdr = [0u8; 4];
                stream.read_exact(&mut hdr).await.unwrap();
                let len = u16::from_le_bytes([hdr[0], hdr[1]]) as usize;
                let mut payload = vec![0u8; len];
                stream.read_exact(&mut payload).await.unwrap();
                let mut full = Vec::with_capacity(4 + len);
                full.extend_from_slice(&hdr);
                full.extend_from_slice(&payload);
                frames.push(full);
            }
        })
        .await;
        assert!(
            read_res.is_ok(),
            "timed out waiting for 9 launch+unlock frames"
        );

        assert!(
            !frames
                .iter()
                .any(|f| f.windows(4).any(|w| w == 0x39d5_ce77u32.to_le_bytes())),
            "skip_match_invite=true must NOT emit 0x39d5ce77"
        );

        let func_id = |f: &[u8]| u32::from_le_bytes([f[5], f[6], f[7], f[8]]);
        assert_eq!(func_id(&frames[4]), MCTS_FUNCTION_ID_CHANGE_MAP);

        let expected_frames = [
            create_mcts_queue_definition_frame(
                MCTS_QUEUE_ID_CACHE_BREAKER,
                MAP_GAME_ID_SHOOTING_RANGE,
                MCTS_QUEUE_STATE_IN_GAME,
            ),
            create_mcts_queue_definition_frame(
                434,
                MAP_GAME_ID_SHOOTING_RANGE,
                MCTS_QUEUE_STATE_IN_GAME,
            ),
            create_mcts_match_status_with_members_frame(
                MCTS_QUEUE_ID_CACHE_BREAKER,
                878850364,
                10,
                0,
                5,
                MCTS_QUEUE_STATE_IN_GAME,
                109775243102792335,
                BOT_ID_FERNANDO,
            ),
            create_mcts_match_status_with_members_frame(
                434,
                878850364,
                10,
                0,
                5,
                MCTS_QUEUE_STATE_IN_GAME,
                109775243102792335,
                BOT_ID_FERNANDO,
            ),
        ];
        assert_eq!(&frames[5..9], &expected_frames);

        drop(stream);
        handle.shutdown().await.unwrap();
    }
}
