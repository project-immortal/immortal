// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Integration tests for Gazebo lifecycle invariants, 0x7fe chunk framing, and launch dedup.

mod common;

use common::{complete_mcts_hello_and_login, read_decoded_mcts_frame};
use immortal_net::{
    create_mcts_change_map_frame, create_mcts_match_status_with_members_frame,
    mcts::frame_mcts_payload, AuthGateway, AuthGatewayConfig, CMarshalRowBuilder,
    CMarshalRowReader, BOT_ID_FERNANDO, BOT_ID_VIKTOR, MAP_GAME_ID_SHOOTING_RANGE,
    MAP_INSTANCE_ID_SHOOTING_RANGE, MAX_PAYLOAD_LEN, MCTS_FUNCTION_ID_CHANGE_MAP,
    MCTS_FUNCTION_ID_MAP_INSTANCE_ASSIGNED, MCTS_FUNCTION_ID_MATCH_STATUS,
    MCTS_FUNCTION_ID_PLAYER_SVC_LAUNCH_MAP_INSTANCE, MCTS_FUNCTION_ID_QUERY_SERVERS,
    MCTS_TOKEN_BOT_ID, MCTS_TOKEN_COMPEL_FLAG, MCTS_TOKEN_MAP_GAME_ID, MCTS_TOKEN_MAP_INSTANCE_ID,
    MCTS_TOKEN_QUEUE_CATEGORY,
};
use std::time::Instant;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

#[test]
fn test_gazebo_lifecycle_state8_to_state10_transition_invariants() {
    let account_id = 8302401u64;
    let match_id = 878850364u64;

    // 1. State 8: Champion Selection / Gazebo Staging
    let frame_8 = create_mcts_match_status_with_members_frame(
        0,
        match_id,
        8,
        30,
        0,
        4,
        account_id,
        BOT_ID_VIKTOR,
    );
    let d8 = CMarshalRowReader::decode_frame(&frame_8).unwrap();
    assert_eq!(d8.rpc.function_id, MCTS_FUNCTION_ID_MATCH_STATUS);
    let s8_match_lobby_state = d8.rpc.row.get_u32(1342).unwrap();
    let s8_launch_time = d8.rpc.row.get_u32(1690).unwrap();
    let s8_player_lobby_state = d8.rpc.row.get_u32(1344).unwrap();
    let s8_player_queue_state = d8.rpc.row.get_u32(2191).unwrap();
    let s8_status_code = d8.rpc.row.get_u32(1053).unwrap();
    let s8_match_id = d8.rpc.row.get_u64(700).unwrap();
    let s8_queue_id = d8.rpc.row.get_u64(703).unwrap();
    assert_eq!(s8_match_lobby_state, 8);
    assert_eq!(s8_launch_time, 30);
    assert_eq!(s8_player_lobby_state, 0);
    assert_eq!(s8_player_queue_state, 4);
    assert_eq!(s8_status_code, 4);
    assert_eq!(s8_match_id, match_id);
    assert_eq!(s8_queue_id, 0);

    // 2. State 10: Match Finalized / Launching
    let frame_10 = create_mcts_match_status_with_members_frame(
        434,
        match_id,
        10,
        0,
        5,
        7,
        account_id,
        BOT_ID_VIKTOR,
    );
    let d10 = CMarshalRowReader::decode_frame(&frame_10).unwrap();
    assert_eq!(d10.rpc.function_id, MCTS_FUNCTION_ID_MATCH_STATUS);
    let s10_match_lobby_state = d10.rpc.row.get_u32(1342).unwrap();
    let s10_launch_time = d10.rpc.row.get_u32(1690).unwrap();
    let s10_player_lobby_state = d10.rpc.row.get_u32(1344).unwrap();
    let s10_player_queue_state = d10.rpc.row.get_u32(2191).unwrap();
    let s10_status_code = d10.rpc.row.get_u32(1053).unwrap();
    let s10_queue_id = d10.rpc.row.get_u64(703).unwrap();
    assert_eq!(s10_match_lobby_state, 10);
    assert_eq!(s10_launch_time, 0);
    assert_eq!(s10_player_lobby_state, 5);
    assert_eq!(s10_player_queue_state, 7);
    assert_eq!(s10_status_code, 7);
    assert_eq!(s10_queue_id, 434);

    // 3. State Invariant Deltas (Gate Conditions)
    assert!(s8_player_lobby_state < 1);
    assert!(s10_player_lobby_state > 0);
    assert_eq!(s8_queue_id, 0);
    assert_eq!(s10_queue_id, 434);
    assert_eq!(s8_launch_time, 30);
    assert_eq!(s10_launch_time, 0);
    assert_eq!(s8_match_lobby_state, 8);
    assert_eq!(s10_match_lobby_state, 10);
    assert_eq!(s8_player_queue_state, 4);
    assert_eq!(s10_player_queue_state, 7);

    // 4. Authentic ChangeMap RPC frame (0x847de68b)
    let change_map_frame = create_mcts_change_map_frame(
        MAP_GAME_ID_SHOOTING_RANGE,
        MAP_INSTANCE_ID_SHOOTING_RANGE as u64,
        true,
    );
    assert_eq!(change_map_frame.len(), 36);
    let cm = CMarshalRowReader::decode_frame(&change_map_frame).unwrap();
    assert_eq!(cm.rpc.function_id, MCTS_FUNCTION_ID_CHANGE_MAP);
    assert_eq!(cm.rpc.row.get_bool(MCTS_TOKEN_COMPEL_FLAG), Some(true));
    assert_eq!(cm.rpc.row.get_u32(MCTS_TOKEN_MAP_GAME_ID), Some(1615));
    assert_eq!(
        cm.rpc.row.get_u64(MCTS_TOKEN_MAP_INSTANCE_ID),
        Some(1282927737)
    );
}

#[tokio::test]
async fn test_auth_gateway_post_login_zero_length_chunked_frame_reads_max_payload_without_desync() {
    let start = Instant::now();

    let config = AuthGatewayConfig {
        bind_addr: "127.0.0.1:0".parse().unwrap(),
        account_id: 8302401,
        post_login_settle_delay_ms: 5000,
        post_login_invite_delay_ms: 0,
        post_login_accept_delay_ms: 0,
        post_login_launch_delay_ms: 0,
        ..Default::default()
    };
    let gateway = AuthGateway::bind_with_config(config).await.unwrap();
    let handle = gateway.spawn().unwrap();

    let mut stream = TcpStream::connect(handle.local_addr()).await.unwrap();
    complete_mcts_hello_and_login(&mut stream, 8302401).await;

    // Post-login frame #1: start without Fernando/Shooting Range trigger bytes
    let mut init_frame = Vec::with_capacity(19);
    init_frame.extend_from_slice(&15u16.to_le_bytes());
    init_frame.extend_from_slice(&0x0000u16.to_le_bytes());
    init_frame.extend_from_slice(&[0x55u8; 15]);
    stream.write_all(&init_frame).await.unwrap();

    // Post-login frame #2: header [0x00, 0x00, 0x08, 0x01] (MAX_PAYLOAD_LEN chunk)
    let mut chunk_frame = Vec::with_capacity(4 + MAX_PAYLOAD_LEN);
    chunk_frame.extend_from_slice(&[0x00, 0x00, 0x08, 0x01]);
    let mut chunk_payload = vec![0x55u8; MAX_PAYLOAD_LEN];
    chunk_payload[..4].copy_from_slice(&[0xb0, 0xbf, 0x4c, 0xcb]);
    chunk_frame.extend_from_slice(&chunk_payload);
    stream.write_all(&chunk_frame).await.unwrap();

    // Post-login frame #3: QUERY_SERVERS request confirms framing was not desynced
    let query_payload = CMarshalRowBuilder::new()
        .dword(MCTS_TOKEN_QUEUE_CATEGORY, 1)
        .build_rpc_payload(MCTS_FUNCTION_ID_QUERY_SERVERS);
    let query_frame = frame_mcts_payload(&query_payload, 0x0108);
    stream.write_all(&query_frame).await.unwrap();
    stream.flush().await.unwrap();

    let (_raw, qdef) = tokio::time::timeout(
        std::time::Duration::from_millis(1000),
        read_decoded_mcts_frame(&mut stream),
    )
    .await
    .expect("Timed out waiting for QUERY_SERVERS response after [00, 00, 08, 01] chunk frame");
    assert_eq!(qdef.length, 63);
    assert_eq!(qdef.rpc.function_id, MCTS_FUNCTION_ID_QUERY_SERVERS);

    // Post-login frames #4 and #5 advance post_login_count to 5.
    for _ in 4..=5 {
        stream.write_all(&init_frame).await.unwrap();
    }

    // Post-login frame #6: Another 2046-byte chunk frame triggers reactive dispatch.
    stream.write_all(&chunk_frame).await.unwrap();
    stream.flush().await.unwrap();

    let mut received_func_ids = Vec::with_capacity(4);
    for _ in 0..4 {
        let (_raw, decoded) = tokio::time::timeout(
            std::time::Duration::from_millis(1000),
            read_decoded_mcts_frame(&mut stream),
        )
        .await
        .expect("Timed out waiting for reactive draft dispatch on 2046-byte chunk frame");
        received_func_ids.push((decoded.length as usize, decoded.rpc.function_id));
    }

    assert_eq!(
        received_func_ids,
        vec![
            (112, MCTS_FUNCTION_ID_MATCH_STATUS),
            (135, MCTS_FUNCTION_ID_MAP_INSTANCE_ASSIGNED),
            (53, MCTS_FUNCTION_ID_PLAYER_SVC_LAUNCH_MAP_INSTANCE),
            (32, MCTS_FUNCTION_ID_CHANGE_MAP),
        ]
    );

    drop(stream);
    handle.shutdown().await.unwrap();

    let elapsed = start.elapsed();
    assert!(
        elapsed.as_millis() < 1000,
        "Post-login 0x7fe chunk framing regression test must finish in < 1000ms, took {:?}",
        elapsed
    );
}

#[tokio::test]
async fn test_auth_gateway_no_duplicate_composition_during_850ms_window() {
    let config = AuthGatewayConfig {
        bind_addr: "127.0.0.1:0".parse().unwrap(),
        account_id: 8302401,
        post_login_settle_delay_ms: 0,
        post_login_invite_delay_ms: 0,
        post_login_accept_delay_ms: 0,
        post_login_launch_delay_ms: 0,
        ..Default::default()
    };
    let gateway = AuthGateway::bind_with_config(config).await.unwrap();
    let handle = gateway.spawn().unwrap();

    let mut stream = TcpStream::connect(handle.local_addr()).await.unwrap();
    complete_mcts_hello_and_login(&mut stream, 8302401).await;

    let mut benign_frame = Vec::with_capacity(19);
    benign_frame.extend_from_slice(&15u16.to_le_bytes());
    benign_frame.extend_from_slice(&0x0000u16.to_le_bytes());
    benign_frame.extend_from_slice(&[0x55u8; 15]);
    for _ in 1..=5 {
        stream.write_all(&benign_frame).await.unwrap();
    }
    stream.flush().await.unwrap();

    let mut seen_composition = false;
    for _ in 0..16 {
        let (_raw, decoded) = tokio::time::timeout(
            std::time::Duration::from_millis(1000),
            read_decoded_mcts_frame(&mut stream),
        )
        .await
        .expect("Timed out waiting for timed transition sequence");
        if decoded.rpc.function_id == MCTS_FUNCTION_ID_MAP_INSTANCE_ASSIGNED {
            seen_composition = true;
            break;
        }
    }
    assert!(
        seen_composition,
        "Timed dispatch must emit 0x15c61937 before the 850ms launch sleep"
    );

    let mut chunk_frame = Vec::with_capacity(4 + MAX_PAYLOAD_LEN);
    chunk_frame.extend_from_slice(&[0x00, 0x00, 0x08, 0x01]);
    chunk_frame.extend_from_slice(&[0x55u8; MAX_PAYLOAD_LEN]);
    stream.write_all(&chunk_frame).await.unwrap();

    let fernando_frame = CMarshalRowBuilder::new()
        .dword(MCTS_TOKEN_BOT_ID, BOT_ID_FERNANDO)
        .build_rpc_frame(0x1122_3344);
    stream.write_all(&fernando_frame).await.unwrap();
    stream.flush().await.unwrap();

    let mut trailing_func_ids = Vec::with_capacity(2);
    for _ in 0..2 {
        let (_raw, decoded) = tokio::time::timeout(
            std::time::Duration::from_millis(2000),
            read_decoded_mcts_frame(&mut stream),
        )
        .await
        .expect("Timed out waiting for LaunchMapInstance/ChangeMap after 850ms window");
        trailing_func_ids.push(decoded.rpc.function_id);
    }
    assert_eq!(
        trailing_func_ids,
        vec![
            MCTS_FUNCTION_ID_PLAYER_SVC_LAUNCH_MAP_INSTANCE,
            MCTS_FUNCTION_ID_CHANGE_MAP,
        ]
    );

    let mut extra_buf = [0u8; 1];
    let probe_extra = tokio::time::timeout(
        std::time::Duration::from_millis(100),
        stream.read(&mut extra_buf),
    )
    .await;
    assert!(
        probe_extra.is_err(),
        "No duplicate 0x15c61937 or extra burst frames may be emitted during the 850ms window"
    );

    drop(stream);
    handle.shutdown().await.unwrap();
}
