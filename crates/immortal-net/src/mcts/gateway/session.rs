// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Per-connection MCTS TCP session loop (handshake, login, and post-login RPC routing).

use crate::error::NetError;
use crate::framing::{CPackFrame, MagicToken, HEADER_LEN, MAX_PAYLOAD_LEN};
use crate::mcts::blobs::{
    MCTS_HANDSHAKE_CHUNK2_ACK, MCTS_HANDSHAKE_CHUNK3_SESSION, MCTS_HELLO_RESPONSE_FRAME,
};
use crate::mcts::frames::{
    create_mcts_champion_roster_frame, create_mcts_login_response_frame,
    create_mcts_match_status_frame, create_mcts_queue_definition_frame,
};
use crate::mcts::gateway::matchmaking::{
    send_reactive_launch_burst, spawn_matchmaking_sequence, DEFAULT_ROSTER_CHAMPIONS,
};
use crate::mcts::gateway::router::classify_post_login_payload;
use crate::mcts::gateway::AuthGatewayConfig;
use crate::mcts::legacy_login::{LoginRequest, LoginResponse, MatchTicket};
use crate::mcts::tokens::{
    MCTS_CLIENT_AUTH_REQUEST_FLAGS, MCTS_CLIENT_AUTH_REQUEST_LEN, MCTS_CLIENT_CRYPTO_TICKET_FLAGS,
    MCTS_CLIENT_CRYPTO_TICKET_LEN, MCTS_WIRE_FLAG_CHUNK,
};
use crate::mcts::wire::frame_mcts_payload;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::sync::mpsc;
use tracing::{debug, error, info, warn};

fn map_send_err<T>(e: mpsc::error::SendError<T>) -> NetError {
    NetError::Io(std::io::Error::other(e.to_string()))
}

pub(crate) async fn handle_connection(
    stream: TcpStream,
    peer_addr: SocketAddr,
    config: Arc<AuthGatewayConfig>,
) -> Result<(), NetError> {
    debug!("Accepted incoming MCTS TCP connection from {}", peer_addr);
    let (mut reader, mut writer) = stream.into_split();
    let (write_tx, mut write_rx) = mpsc::channel::<Vec<u8>>(128);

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
            Ok(_) => debug!("Received wire header from {}: {:02x?}", peer_addr, &header),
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

            let dispatch = classify_post_login_payload(&payload, &config);
            info!(
                "Received Live MCTS post-login frame ({} bytes, flags 0x{:04x}, func_id={:?}, bot={:?}, map_req={}) from {}",
                payload_len, flags, dispatch.decoded_func_id, dispatch.selected_bot_id, dispatch.is_map_request, peer_addr
            );

            if let Some(bot_id) =
                config
                    .launch_policy
                    .evaluate(&config, post_login_count, payload_len, &dispatch)
            {
                if matchmaking_started
                    && transition_dispatched
                        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
                        .is_ok()
                {
                    send_reactive_launch_burst(&write_tx, &config, bot_id, peer_addr).await?;
                }
            }

            if dispatch.is_query_servers {
                let queue_state = if transition_dispatched.load(Ordering::SeqCst) {
                    crate::mcts::gateway::matchmaking::MCTS_QUEUE_STATE_IN_GAME
                } else {
                    7
                };
                let queue_def_frame = create_mcts_queue_definition_frame(
                    config.queue_id,
                    config.map_game_id,
                    queue_state,
                );
                write_tx.send(queue_def_frame).await.map_err(map_send_err)?;
                info!(
                    "Dispatched MCTS queue catalog definition (queue_id {}, map_id {}) on client request from {}",
                    config.queue_id, config.map_game_id, peer_addr
                );
            }

            if (post_login_count == 1 || dispatch.is_map_request) && !matchmaking_started {
                matchmaking_started = true;
                spawn_matchmaking_sequence(
                    write_tx.clone(),
                    Arc::clone(&config),
                    Arc::clone(&transition_dispatched),
                    peer_addr,
                );
            }
        } else if field0 == MCTS_CLIENT_AUTH_REQUEST_LEN && field1 == MCTS_CLIENT_AUTH_REQUEST_FLAGS
        {
            let mut payload = vec![0u8; MCTS_CLIENT_AUTH_REQUEST_LEN as usize];
            reader.read_exact(&mut payload).await?;
            let hex_preview: String = payload
                .iter()
                .take(16)
                .map(|b| format!("{:02x}", b))
                .collect();
            info!(
                "Received Live MCTS Step 1 Hello (405 bytes) from {}: {}...",
                peer_addr, hex_preview
            );
            write_tx
                .send(MCTS_HELLO_RESPONSE_FRAME.to_vec())
                .await
                .map_err(map_send_err)?;
            info!(
                "Sent unencrypted Live MCTS Hello Response (24 bytes, flags 0x0000) to {}. Awaiting SendLogin...",
                peer_addr
            );
        } else if (field0 == MCTS_CLIENT_CRYPTO_TICKET_LEN
            && field1 == MCTS_CLIENT_CRYPTO_TICKET_FLAGS)
            || (field0 > 0 && field1 == 0x0100)
        {
            let mut payload = vec![0u8; field0 as usize];
            reader.read_exact(&mut payload).await?;
            info!(
                "Received Live MCTS Step 2 SendLogin ({} bytes, flags 0x{:04x}) from {}",
                field0, field1, peer_addr
            );

            write_tx
                .send(frame_mcts_payload(
                    &MCTS_HANDSHAKE_CHUNK2_ACK,
                    MCTS_WIRE_FLAG_CHUNK,
                ))
                .await
                .map_err(map_send_err)?;
            write_tx
                .send(MCTS_HANDSHAKE_CHUNK3_SESSION.to_vec())
                .await
                .map_err(map_send_err)?;
            write_tx
                .send(create_mcts_login_response_frame(
                    config.account_id,
                    &config.player_name,
                    &config.session_token,
                ))
                .await
                .map_err(map_send_err)?;
            write_tx
                .send(create_mcts_queue_definition_frame(
                    config.queue_id,
                    config.map_game_id,
                    7,
                ))
                .await
                .map_err(map_send_err)?;
            write_tx
                .send(create_mcts_match_status_frame(0, 0, 0, 0, 0, 0))
                .await
                .map_err(map_send_err)?;
            write_tx
                .send(create_mcts_champion_roster_frame(DEFAULT_ROSTER_CHAMPIONS))
                .await
                .map_err(map_send_err)?;

            info!(
                "Sent Live MCTS Chunk 2 ACK, Chunk 3 Session, OnLoginResponse, OnMatchStatus, and Initial Champion Roster to {}",
                peer_addr
            );
            login_completed = true;
        } else {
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

            let uncompressed_req = CPackFrame { magic, payload }.uncompressed_payload()?;
            let login_req = LoginRequest::from_bytes(&uncompressed_req)?;
            debug!(
                "Validated SendLogin RPC from {}: version={}, platform_token={}",
                peer_addr, login_req.client_version, login_req.platform_token
            );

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
            write_tx.send(response_packet).await.map_err(map_send_err)?;
            debug!("Sent OnLoginResponse to {}", peer_addr);
        }
    }

    drop(write_tx);
    if let Err(e) = writer_task.await {
        warn!("Writer task join error for {}: {:?}", peer_addr, e);
    }
    Ok(())
}
