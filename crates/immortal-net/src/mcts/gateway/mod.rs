// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! # Tokio TCP Auth Gateway
//! Cleanroom MCTS TCP Auth Gateway server (default port 9000).

pub mod matchmaking;
pub mod router;
pub mod session;

use crate::error::NetError;
use immortal_entities::maps::shooting_range::SPEC as SHOOTING_RANGE_MAP_SPEC;
use immortal_entities::{ChampionSpec, MapSpec};
use std::net::{Ipv4Addr, SocketAddr};
use std::sync::Arc;
use tokio::net::TcpListener;
use tokio::sync::broadcast;
use tracing::{error, info, warn};

pub use router::{DirectLaunchPolicy, PostLoginDispatch};

#[allow(deprecated)]
pub use crate::mcts::{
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
    pub map_game_id: u32,
    pub map_instance_id: u64,
    pub queue_id: u64,
    pub cache_breaker_queue_id: u64,
    pub match_id: u64,
    pub portal_session_id: String,
    pub default_bot_id: u32,
    pub launch_policy: DirectLaunchPolicy,
}

impl Default for AuthGatewayConfig {
    fn default() -> Self {
        let default_queue = u64::from(SHOOTING_RANGE_MAP_SPEC.default_queue_id.as_u32());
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
            map_game_id: SHOOTING_RANGE_MAP_SPEC.id.as_u32(),
            map_instance_id: MAP_INSTANCE_ID_SHOOTING_RANGE as u64,
            queue_id: default_queue,
            cache_breaker_queue_id: default_queue + 1,
            match_id: 878850364,
            portal_session_id: "IMMORTAL_SHOOTING_RANGE_PORTAL_SESSION".to_string(),
            default_bot_id: BOT_ID_FERNANDO,
            launch_policy: DirectLaunchPolicy::default(),
        }
    }
}

impl AuthGatewayConfig {
    /// Parameterizes map ID and default queue ID from an `immortal-entities` [`MapSpec`].
    pub fn with_map_spec(mut self, map: &MapSpec) -> Self {
        self.map_game_id = map.id.as_u32();
        self.queue_id = u64::from(map.default_queue_id.as_u32());
        self.cache_breaker_queue_id = self.queue_id + 1;
        self
    }

    /// Parameterizes default champion identity from an `immortal-entities` [`ChampionSpec`].
    pub fn with_champion_spec(mut self, champ: &ChampionSpec) -> Self {
        self.player_name = champ.name.to_string();
        self.default_bot_id = champ.bot_template_id.as_u32();
        self
    }

    /// Parses `game_server_host` as IPv4 octets, falling back to `127.0.0.1` for hostnames.
    pub fn game_server_ipv4(&self) -> [u8; 4] {
        self.game_server_host
            .parse::<Ipv4Addr>()
            .map(|ip| ip.octets())
            .unwrap_or([127, 0, 0, 1])
    }
}

/// Running handle for the Tokio TCP Auth Gateway server, exposing shutdown and address inspection.
pub struct AuthGatewayHandle {
    shutdown_tx: broadcast::Sender<()>,
    local_addr: SocketAddr,
    join_handle: tokio::task::JoinHandle<Result<(), NetError>>,
}

impl AuthGatewayHandle {
    pub fn local_addr(&self) -> SocketAddr {
        self.local_addr
    }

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
    pub async fn bind(addr: SocketAddr) -> Result<Self, NetError> {
        let config = AuthGatewayConfig {
            bind_addr: addr,
            ..Default::default()
        };
        Self::bind_with_config(config).await
    }

    pub async fn bind_with_config(config: AuthGatewayConfig) -> Result<Self, NetError> {
        let listener = TcpListener::bind(config.bind_addr).await?;
        Ok(Self {
            listener,
            config: Arc::new(config),
        })
    }

    pub fn local_addr(&self) -> Result<SocketAddr, NetError> {
        self.listener.local_addr().map_err(NetError::Io)
    }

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

    pub async fn run(self, mut shutdown: broadcast::Receiver<()>) -> Result<(), NetError> {
        let config = self.config;
        loop {
            tokio::select! {
                res = self.listener.accept() => {
                    match res {
                        Ok((stream, peer_addr)) => {
                            let cfg = Arc::clone(&config);
                            tokio::spawn(async move {
                                if let Err(e) = session::handle_connection(stream, peer_addr, cfg).await {
                                    warn!("Client connection {} finished or error: {:?}", peer_addr, e);
                                }
                            });
                        }
                        Err(e) => error!("AuthGateway accept error: {:?}", e),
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

#[cfg(test)]
mod tests;
