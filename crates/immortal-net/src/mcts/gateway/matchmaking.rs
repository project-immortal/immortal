// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! MCTS Auth Gateway matchmaking progression and post-launch queue unlock sequences.

use crate::error::NetError;
use crate::mcts::frames::{
    create_mcts_champion_roster_frame, create_mcts_change_map_frame,
    create_mcts_launch_map_instance_frame, create_mcts_match_composition_frame_for_target,
    create_mcts_match_invitation_frame, create_mcts_match_status_frame,
    create_mcts_match_status_with_members_frame, create_mcts_queue_definition_frame,
    create_mcts_queue_state_update_frame, create_mcts_queue_status_frame,
};
use crate::mcts::gateway::AuthGatewayConfig;
use crate::mcts::tokens::{BOT_ID_FERNANDO, BOT_ID_VIKTOR, MCTS_FUNCTION_ID_MAP_INSTANCE_ASSIGNED};
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tokio::sync::mpsc;
use tracing::info;

pub(crate) const MCTS_QUEUE_STATE_IN_GAME: u32 = 8;

/// Default playable champion roster emitted at login and match lobby transitions.
pub(crate) const DEFAULT_ROSTER_CHAMPIONS: &[u32] = &[
    1026,
    1024,
    1025,
    1027,
    BOT_ID_FERNANDO,
    BOT_ID_VIKTOR,
    2205,
    2404,
    2512,
];

fn map_send_err<T>(e: mpsc::error::SendError<T>) -> NetError {
    NetError::Io(std::io::Error::other(e.to_string()))
}

pub(crate) async fn send_reactive_launch_burst(
    write_tx: &mpsc::Sender<Vec<u8>>,
    config: &AuthGatewayConfig,
    bot_id: u32,
    peer_addr: SocketAddr,
) -> Result<(), NetError> {
    let match_status_10 = create_mcts_match_status_with_members_frame(
        config.queue_id,
        config.match_id,
        10,
        0,
        5,
        7,
        config.account_id,
        bot_id,
    );
    let match_composition_frame = create_mcts_match_composition_frame_for_target(
        config.match_id,
        config.queue_id as u32,
        &config.portal_session_id,
        config.account_id,
        bot_id,
        config.map_game_id,
        config.map_instance_id,
        config.game_server_ipv4(),
        config.game_server_port,
    );
    let launch_map_frame = create_mcts_launch_map_instance_frame(
        config.queue_id as u32,
        config.match_id,
        60,
        config.game_server_ipv4(),
        config.game_server_port,
    );
    let change_map_frame =
        create_mcts_change_map_frame(config.map_game_id, config.map_instance_id, true);

    if config.skip_match_invite {
        let queue_def_launching =
            create_mcts_queue_definition_frame(config.queue_id, config.map_game_id, 7);
        write_tx
            .send(queue_def_launching)
            .await
            .map_err(map_send_err)?;
    }
    write_tx.send(match_status_10).await.map_err(map_send_err)?;
    write_tx
        .send(match_composition_frame)
        .await
        .map_err(map_send_err)?;
    write_tx
        .send(launch_map_frame)
        .await
        .map_err(map_send_err)?;
    write_tx
        .send(change_map_frame)
        .await
        .map_err(map_send_err)?;

    spawn_post_launch_queue_state_unlock(
        write_tx.clone(),
        Arc::new(config.clone()),
        bot_id,
        peer_addr,
    );

    if config.skip_match_invite {
        info!(
            "Reactively dispatched direct launch sequence (QueryServers, MatchStatus 10, MapInstanceAssigned 0x{:08x}, LaunchMapInstance, ChangeMap 0x847de68b) upon champion selection from {}",
            MCTS_FUNCTION_ID_MAP_INSTANCE_ASSIGNED, peer_addr
        );
    } else {
        info!(
            "Reactively dispatched MatchStatus 10, MapInstanceAssigned (0x{:08x}), LaunchMapInstance, and ChangeMap 0x847de68b upon champion selection from {}",
            MCTS_FUNCTION_ID_MAP_INSTANCE_ASSIGNED, peer_addr
        );
    }
    Ok(())
}

pub(crate) fn spawn_post_launch_queue_state_unlock(
    tx: mpsc::Sender<Vec<u8>>,
    config: Arc<AuthGatewayConfig>,
    bot_id: u32,
    peer_addr: SocketAddr,
) {
    tokio::spawn(async move {
        if config.post_launch_queue_state_delay_ms > 0 {
            tokio::time::sleep(tokio::time::Duration::from_millis(
                config.post_launch_queue_state_delay_ms,
            ))
            .await;
        }
        let frames = [
            create_mcts_queue_definition_frame(
                config.cache_breaker_queue_id,
                config.map_game_id,
                MCTS_QUEUE_STATE_IN_GAME,
            ),
            create_mcts_queue_definition_frame(
                config.queue_id,
                config.map_game_id,
                MCTS_QUEUE_STATE_IN_GAME,
            ),
            create_mcts_match_status_with_members_frame(
                config.cache_breaker_queue_id,
                config.match_id,
                10,
                0,
                5,
                MCTS_QUEUE_STATE_IN_GAME,
                config.account_id,
                bot_id,
            ),
            create_mcts_match_status_with_members_frame(
                config.queue_id,
                config.match_id,
                10,
                0,
                5,
                MCTS_QUEUE_STATE_IN_GAME,
                config.account_id,
                bot_id,
            ),
        ];
        for frame in frames {
            if tx.send(frame).await.is_err() {
                return;
            }
        }
        info!(
            "Dispatched post-launch QueueState={} unlock sequence (cache-break {} -> {} -> {}) for {}",
            MCTS_QUEUE_STATE_IN_GAME,
            config.queue_id,
            config.cache_breaker_queue_id,
            config.queue_id,
            peer_addr
        );
    });
}

pub(crate) fn spawn_matchmaking_sequence(
    tx: mpsc::Sender<Vec<u8>>,
    cfg: Arc<AuthGatewayConfig>,
    transition_flag: Arc<AtomicBool>,
    peer_addr: SocketAddr,
) {
    tokio::spawn(async move {
        let settle_delay_ms = if cfg.skip_match_invite {
            cfg.post_login_settle_delay_ms.min(350)
        } else {
            cfg.post_login_settle_delay_ms
        };
        if settle_delay_ms > 0 {
            tokio::time::sleep(tokio::time::Duration::from_millis(settle_delay_ms)).await;
        }

        if !cfg.skip_match_invite && !run_invite_and_lobby_cadence(&tx, &cfg, peer_addr).await {
            return;
        }

        if transition_flag.load(Ordering::SeqCst) {
            return;
        }

        let queue_def_launching =
            create_mcts_queue_definition_frame(cfg.queue_id, cfg.map_game_id, 7);
        if tx.send(queue_def_launching).await.is_err() {
            return;
        }
        info!(
            "Dispatched MCTS queue definition priming QueueState = 7 (queue_id {}) for {}",
            cfg.queue_id, peer_addr
        );

        if !cfg.skip_match_invite
            && tx
                .send(create_mcts_queue_status_frame(cfg.queue_id, 7, 0))
                .await
                .is_err()
        {
            return;
        }

        let bot_id = if cfg.skip_match_invite {
            cfg.default_bot_id
        } else {
            BOT_ID_VIKTOR
        };
        let match_status_10 = create_mcts_match_status_with_members_frame(
            cfg.queue_id,
            cfg.match_id,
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
                create_mcts_queue_state_update_frame(cfg.match_id, cfg.queue_id, 7);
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

        let match_composition_frame = create_mcts_match_composition_frame_for_target(
            cfg.match_id,
            cfg.queue_id as u32,
            &cfg.portal_session_id,
            cfg.account_id,
            cfg.default_bot_id,
            cfg.map_game_id,
            cfg.map_instance_id,
            cfg.game_server_ipv4(),
            cfg.game_server_port,
        );
        if tx.send(match_composition_frame).await.is_err() {
            return;
        }

        if !cfg.skip_match_invite {
            tokio::time::sleep(tokio::time::Duration::from_millis(850)).await;
        }

        let launch_map_frame = create_mcts_launch_map_instance_frame(
            cfg.queue_id as u32,
            cfg.match_id,
            60,
            cfg.game_server_ipv4(),
            cfg.game_server_port,
        );
        if tx.send(launch_map_frame).await.is_err() {
            return;
        }

        let change_map_frame =
            create_mcts_change_map_frame(cfg.map_game_id, cfg.map_instance_id, true);
        if tx.send(change_map_frame).await.is_err() {
            return;
        }

        spawn_post_launch_queue_state_unlock(tx, cfg, bot_id, peer_addr);
        info!(
            "Dispatched Live MCTS transition sequence (map_instance_assigned 0x{:08x} -> launch_map_instance -> change_map 0x847de68b) for {}",
            MCTS_FUNCTION_ID_MAP_INSTANCE_ASSIGNED, peer_addr
        );
    });
}

async fn run_invite_and_lobby_cadence(
    tx: &mpsc::Sender<Vec<u8>>,
    cfg: &AuthGatewayConfig,
    peer_addr: SocketAddr,
) -> bool {
    let queue_def_frame = create_mcts_queue_definition_frame(cfg.queue_id, cfg.map_game_id, 7);
    if tx.send(queue_def_frame).await.is_err() {
        return false;
    }
    info!(
        "Dispatched MCTS queue catalog definition (queue_id {}, map_id {}) prior to queue status for {}",
        cfg.queue_id, cfg.map_game_id, peer_addr
    );

    if tx
        .send(create_mcts_queue_status_frame(cfg.queue_id, 2, 0))
        .await
        .is_err()
    {
        return false;
    }
    info!(
        "Dispatched MCTS QUEUE_STATUS (queue_id {}, state 2) for {}",
        cfg.queue_id, peer_addr
    );

    tokio::time::sleep(tokio::time::Duration::from_millis(50)).await;
    if tx
        .send(create_mcts_match_status_frame(cfg.queue_id, 0, 0, 0, 0, 2))
        .await
        .is_err()
    {
        return false;
    }

    if cfg.post_login_invite_delay_ms > 0 {
        tokio::time::sleep(tokio::time::Duration::from_millis(
            cfg.post_login_invite_delay_ms,
        ))
        .await;
    }

    if tx
        .send(create_mcts_queue_status_frame(cfg.queue_id, 3, 0))
        .await
        .is_err()
    {
        return false;
    }
    if tx
        .send(create_mcts_match_status_frame(0, cfg.match_id, 0, 30, 0, 3))
        .await
        .is_err()
    {
        return false;
    }
    if tx
        .send(create_mcts_match_invitation_frame(
            cfg.queue_id,
            cfg.match_id,
            30,
            cfg.account_id as u32,
        ))
        .await
        .is_err()
    {
        return false;
    }

    if cfg.post_login_accept_delay_ms > 0 {
        tokio::time::sleep(tokio::time::Duration::from_millis(
            cfg.post_login_accept_delay_ms,
        ))
        .await;
    }

    if tx
        .send(create_mcts_queue_status_frame(cfg.queue_id, 4, 0))
        .await
        .is_err()
    {
        return false;
    }
    if tx
        .send(create_mcts_match_status_with_members_frame(
            0,
            cfg.match_id,
            8,
            30,
            0,
            4,
            cfg.account_id,
            BOT_ID_VIKTOR,
        ))
        .await
        .is_err()
    {
        return false;
    }
    if tx
        .send(create_mcts_champion_roster_frame(DEFAULT_ROSTER_CHAMPIONS))
        .await
        .is_err()
    {
        return false;
    }

    if cfg.post_login_launch_delay_ms > 0 {
        tokio::time::sleep(tokio::time::Duration::from_millis(
            cfg.post_login_launch_delay_ms,
        ))
        .await;
    }
    true
}
