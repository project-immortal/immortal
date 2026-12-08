// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

use super::*;
use crate::mcts::gateway::matchmaking::MCTS_QUEUE_STATE_IN_GAME;
use crate::mcts::tokens::{MCTS_TOKEN_BOT_ID, MCTS_TOKEN_MAP_GAME_ID};
use crate::mcts::wire::{CMarshalRowBuilder, CMarshalRowReader};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

async fn complete_hello_and_login(addr: SocketAddr) -> TcpStream {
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

    stream
}

async fn read_frames_until_change_map(stream: &mut TcpStream) -> Vec<Vec<u8>> {
    let mut frames = Vec::new();
    loop {
        let mut hdr = [0u8; 4];
        stream.read_exact(&mut hdr).await.unwrap();
        let len = u16::from_le_bytes([hdr[0], hdr[1]]) as usize;
        let mut payload = vec![0u8; len];
        stream.read_exact(&mut payload).await.unwrap();
        let mut full = Vec::with_capacity(4 + len);
        full.extend_from_slice(&hdr);
        full.extend_from_slice(&payload);
        let decoded = CMarshalRowReader::decode_frame(&full).expect("valid server MCTS frame");
        let is_change_map = decoded.rpc.function_id == MCTS_FUNCTION_ID_CHANGE_MAP;
        frames.push(full);
        if is_change_map {
            break;
        }
    }
    frames
}

#[test]
fn test_auth_gateway_config_default_cadence() {
    let config = AuthGatewayConfig::default();
    assert_eq!(config.account_id, 109775243102792335);
    assert_eq!(config.post_login_settle_delay_ms, 1500);
    assert_eq!(config.post_login_invite_delay_ms, 100);
    assert_eq!(config.post_login_accept_delay_ms, 4000);
    assert_eq!(config.post_login_launch_delay_ms, 3000);
    assert_eq!(config.post_launch_queue_state_delay_ms, 1500);
    assert_eq!(config.map_game_id, MAP_GAME_ID_SHOOTING_RANGE);
    assert_eq!(config.queue_id, 434);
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

    let mut stream = complete_hello_and_login(addr).await;

    // Step 3: Post-login trigger frame (4 bytes, flags 0x0000)
    let started_at = std::time::Instant::now();
    let mut post_login = Vec::with_capacity(8);
    post_login.extend_from_slice(&4u16.to_le_bytes());
    post_login.extend_from_slice(&0u16.to_le_bytes());
    post_login.extend_from_slice(&[0u8; 4]);
    stream.write_all(&post_login).await.unwrap();

    let frames = tokio::time::timeout(
        tokio::time::Duration::from_secs(5),
        read_frames_until_change_map(&mut stream),
    )
    .await
    .expect("timed out waiting for ChangeMap");
    let elapsed = started_at.elapsed();
    assert!(
        elapsed < std::time::Duration::from_millis(700),
        "expected ChangeMap within 700ms in skip_match_invite mode, got {:?}",
        elapsed
    );

    let decoded_funcs: Vec<u32> = frames
        .iter()
        .map(|f| CMarshalRowReader::decode_frame(f).unwrap().rpc.function_id)
        .collect();
    assert!(decoded_funcs.contains(&MCTS_FUNCTION_ID_CHANGE_MAP));
    assert!(
        frames
            .iter()
            .any(|f| f.windows(4).any(|w| w == BOT_ID_FERNANDO.to_le_bytes())),
        "expected BOT_ID_FERNANDO in skip_match_invite launch sequence"
    );
    assert!(
        !decoded_funcs.contains(&MCTS_FUNCTION_ID_MATCH_INVITATION),
        "skip_match_invite=true must NOT emit OnMatchInvite"
    );
    assert!(
        !decoded_funcs.contains(&0x39d5_ce77),
        "skip_match_invite=true must NOT emit 0x39d5ce77 (TgUIMatchLobby push)"
    );
    assert!(
        decoded_funcs.contains(&MCTS_FUNCTION_ID_QUERY_SERVERS),
        "expected OnQueryServers (queue_def_launching) frame"
    );
    assert!(
        !decoded_funcs.contains(&MCTS_FUNCTION_ID_QUEUE_STATUS),
        "skip_match_invite=true must NOT emit QUEUE_STATUS"
    );
    assert_eq!(
        decoded_funcs
            .iter()
            .filter(|&&id| id == MCTS_FUNCTION_ID_MATCH_STATUS)
            .count(),
        1,
        "skip_match_invite=true must emit MatchStatus 10 exactly once"
    );
    assert!(decoded_funcs.contains(&MCTS_FUNCTION_ID_MAP_INSTANCE_ASSIGNED));
    assert!(decoded_funcs.contains(&MCTS_FUNCTION_ID_PLAYER_SVC_LAUNCH_MAP_INSTANCE));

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

    let mut stream = complete_hello_and_login(addr).await;

    // Step 3: Send 6 post-login frames; the 6th carries structured MCTS_TOKEN_BOT_ID = BOT_ID_FERNANDO
    // to trigger the reactive fast-path immediately before the settle timer fires.
    let noop_frame = CMarshalRowBuilder::new().build_rpc_frame(0x0000_0001);
    let fernando_frame = CMarshalRowBuilder::new()
        .dword(MCTS_TOKEN_BOT_ID, BOT_ID_FERNANDO)
        .build_rpc_frame(0x1122_3344);
    for i in 0..6u8 {
        let frame = if i == 5 { &fernando_frame } else { &noop_frame };
        stream.write_all(frame).await.unwrap();
    }

    let frames = tokio::time::timeout(
        tokio::time::Duration::from_secs(2),
        read_frames_until_change_map(&mut stream),
    )
    .await
    .expect("timed out waiting for reactive ChangeMap");

    let decoded_funcs: Vec<u32> = frames
        .iter()
        .map(|f| CMarshalRowReader::decode_frame(f).unwrap().rpc.function_id)
        .collect();
    let query_pos = decoded_funcs
        .iter()
        .rposition(|&id| id == MCTS_FUNCTION_ID_QUERY_SERVERS)
        .expect("expected QueryServers frame before ChangeMap");
    let change_map_pos = decoded_funcs
        .iter()
        .position(|&id| id == MCTS_FUNCTION_ID_CHANGE_MAP)
        .expect("expected ChangeMap frame");

    assert!(query_pos < change_map_pos);
    assert!(
        !decoded_funcs.contains(&MCTS_FUNCTION_ID_QUEUE_STATUS),
        "reactive skip_match_invite=true must NOT emit QUEUE_STATUS"
    );
    assert_eq!(
        decoded_funcs
            .iter()
            .filter(|&&id| id == MCTS_FUNCTION_ID_MATCH_STATUS)
            .count(),
        1,
        "reactive skip_match_invite=true must emit MatchStatus 10 exactly once"
    );
    assert!(
        !decoded_funcs.contains(&0x39d5_ce77),
        "reactive skip_match_invite=true must NOT emit 0x39d5ce77"
    );

    drop(stream);
    handle.shutdown().await.unwrap();
}

#[tokio::test]
async fn test_auth_gateway_reactive_fast_path_triggers_on_map_request_rpc_without_bot_id() {
    let config = AuthGatewayConfig {
        bind_addr: SocketAddr::from(([127, 0, 0, 1], 0)),
        post_login_settle_delay_ms: 2000,
        skip_match_invite: true,
        ..Default::default()
    };
    let gateway = AuthGateway::bind_with_config(config).await.unwrap();
    let addr = gateway.local_addr().unwrap();
    let handle = gateway.spawn().unwrap();

    let mut stream = complete_hello_and_login(addr).await;

    // Step 3: Send 5 structured no-op RPCs, then a structured map-request RPC without MCTS_TOKEN_BOT_ID.
    let started_at = std::time::Instant::now();
    let noop_frame = CMarshalRowBuilder::new().build_rpc_frame(0x0000_0001);
    for _ in 0..5 {
        stream.write_all(&noop_frame).await.unwrap();
    }
    let map_req_frame = CMarshalRowBuilder::new()
        .dword(MCTS_TOKEN_MAP_GAME_ID, MAP_GAME_ID_SHOOTING_RANGE)
        .build_rpc_frame(MCTS_FUNCTION_ID_PLAYER_SVC_CHANGE_MAP);
    stream.write_all(&map_req_frame).await.unwrap();

    let frames = tokio::time::timeout(
        tokio::time::Duration::from_secs(2),
        read_frames_until_change_map(&mut stream),
    )
    .await
    .expect("timed out waiting for reactive ChangeMap");
    assert!(
        started_at.elapsed() < std::time::Duration::from_millis(250),
        "before 350ms timer cap"
    );

    let decoded_funcs: Vec<u32> = frames
        .iter()
        .map(|f| CMarshalRowReader::decode_frame(f).unwrap().rpc.function_id)
        .collect();
    assert!(decoded_funcs.contains(&MCTS_FUNCTION_ID_QUERY_SERVERS));
    assert!(frames
        .iter()
        .any(|f| f.windows(4).any(|w| w == BOT_ID_FERNANDO.to_le_bytes())));
    assert_eq!(
        decoded_funcs
            .iter()
            .filter(|&&id| id == MCTS_FUNCTION_ID_MATCH_STATUS)
            .count(),
        1
    );
    assert!(!decoded_funcs.contains(&MCTS_FUNCTION_ID_QUEUE_STATUS));
    assert!(!decoded_funcs.contains(&0x39d5_ce77));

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

    let mut stream = complete_hello_and_login(addr).await;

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

    let decoded4 = CMarshalRowReader::decode_frame(&frames[4]).unwrap();
    assert_eq!(decoded4.rpc.function_id, MCTS_FUNCTION_ID_CHANGE_MAP);

    let expected_frames = [
        create_mcts_queue_definition_frame(
            435,
            MAP_GAME_ID_SHOOTING_RANGE,
            MCTS_QUEUE_STATE_IN_GAME,
        ),
        create_mcts_queue_definition_frame(
            434,
            MAP_GAME_ID_SHOOTING_RANGE,
            MCTS_QUEUE_STATE_IN_GAME,
        ),
        create_mcts_match_status_with_members_frame(
            435,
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
