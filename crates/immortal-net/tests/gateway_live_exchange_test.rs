// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! End-to-end integration test for the live MCTS two-step handshake and full matchmaking cadence.

mod common;

use common::{complete_mcts_hello_and_login, read_decoded_mcts_frame};
use immortal_net::{
    mcts::frame_mcts_payload, AuthGateway, AuthGatewayConfig, CMarshalRowBuilder, BOT_ID_FERNANDO,
    BOT_ID_VIKTOR, MCTS_FUNCTION_ID_CHAMPION_ROSTER, MCTS_FUNCTION_ID_CHANGE_MAP,
    MCTS_FUNCTION_ID_MAP_INSTANCE_ASSIGNED, MCTS_FUNCTION_ID_MATCH_INVITATION,
    MCTS_FUNCTION_ID_MATCH_STATUS, MCTS_FUNCTION_ID_PLAYER_SVC_LAUNCH_MAP_INSTANCE,
    MCTS_FUNCTION_ID_QUERY_SERVERS, MCTS_FUNCTION_ID_QUEUE_STATE_UPDATE,
    MCTS_FUNCTION_ID_QUEUE_STATUS, MCTS_TOKEN_ACCOUNT_ID, MCTS_TOKEN_BOT_ID,
    MCTS_TOKEN_COMPEL_FLAG, MCTS_TOKEN_INVITED_MEMBERS, MCTS_TOKEN_MAP_GAME_ID,
    MCTS_TOKEN_MAP_INSTANCE_ID, MCTS_TOKEN_MATCH_COMPOSITION, MCTS_TOKEN_MATCH_ID,
    MCTS_TOKEN_MATCH_QUEUE_ID, MCTS_TOKEN_MEMBERS, MCTS_TOKEN_PORTAL_SESSION_ID,
    MCTS_TOKEN_QUEUE_ACTIVE, MCTS_TOKEN_QUEUE_CATEGORY, MCTS_TOKEN_QUEUE_STATE,
    MCTS_TOKEN_QUEUE_STATUS, MCTS_TOKEN_TASK_FORCE,
};
use std::net::SocketAddr;
use std::time::Instant;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

#[tokio::test]
async fn test_auth_gateway_live_mcts_two_step_exchange() {
    let start = Instant::now();

    let bind_addr: SocketAddr = "127.0.0.1:0".parse().unwrap();
    let config = AuthGatewayConfig {
        bind_addr,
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

    // Steps 1-3: Hello + Login + Chunk2/Chunk3 + OnLoginResponse + initial QueryServers/MatchStatus/Roster
    complete_mcts_hello_and_login(&mut stream, 8302401).await;

    // Step 4: Client sends first post-login frame (structured CMarshalRow RPC carrying Fernando bot id)
    let champ_frame = CMarshalRowBuilder::new()
        .dword(MCTS_TOKEN_BOT_ID, BOT_ID_FERNANDO)
        .build_rpc_frame(0x1122_3344);
    stream.write_all(&champ_frame).await.unwrap();
    stream.flush().await.unwrap();

    // (a0) QueryServers (434, state 7)
    let (_raw, qdef_start) = read_decoded_mcts_frame(&mut stream).await;
    assert_eq!(qdef_start.flags, 0x0000);
    assert_eq!(qdef_start.length, 63);
    assert_eq!(qdef_start.rpc.function_id, MCTS_FUNCTION_ID_QUERY_SERVERS);
    assert_eq!(
        qdef_start.rpc.row.get_u32(MCTS_TOKEN_QUEUE_CATEGORY),
        Some(1)
    );

    // (a0) QueueStatus (434, state 2 MQ_QUEUED)
    let (_raw, q_status2) = read_decoded_mcts_frame(&mut stream).await;
    assert_eq!(q_status2.length, 41);
    assert_eq!(q_status2.rpc.function_id, MCTS_FUNCTION_ID_QUEUE_STATUS);
    let qs2_rows = q_status2
        .rpc
        .row
        .get_table(MCTS_TOKEN_QUEUE_STATUS)
        .unwrap();
    assert_eq!(qs2_rows[0].get_u32(MCTS_TOKEN_QUEUE_ACTIVE), Some(1));
    assert_eq!(qs2_rows[0].get_u32(MCTS_TOKEN_QUEUE_STATE), Some(2));
    assert_eq!(qs2_rows[0].get_u64(MCTS_TOKEN_MATCH_QUEUE_ID), Some(434));

    // (a0) MatchStatus queued (434, match 0, player_queue_state 2)
    let (_raw, ms_queued) = read_decoded_mcts_frame(&mut stream).await;
    assert_eq!(ms_queued.length, 61);
    assert_eq!(ms_queued.rpc.function_id, MCTS_FUNCTION_ID_MATCH_STATUS);
    assert_eq!(ms_queued.rpc.row.get_u32(2191), Some(2));
    assert_eq!(ms_queued.rpc.row.get_u64(700), Some(0));
    assert_eq!(ms_queued.rpc.row.get_u64(703), Some(434));

    // (a1) QueueStatus invited (434, state 3)
    let (_raw, q_status3) = read_decoded_mcts_frame(&mut stream).await;
    assert_eq!(q_status3.length, 41);
    assert_eq!(q_status3.rpc.function_id, MCTS_FUNCTION_ID_QUEUE_STATUS);
    let qs3_rows = q_status3
        .rpc
        .row
        .get_table(MCTS_TOKEN_QUEUE_STATUS)
        .unwrap();
    assert_eq!(qs3_rows[0].get_u32(MCTS_TOKEN_QUEUE_STATE), Some(3));

    // (a1) MatchStatus invited (match 878850364, timeout 30, player_queue_state 3)
    let (_raw, ms_invited) = read_decoded_mcts_frame(&mut stream).await;
    assert_eq!(ms_invited.length, 61);
    assert_eq!(ms_invited.rpc.function_id, MCTS_FUNCTION_ID_MATCH_STATUS);
    assert_eq!(ms_invited.rpc.row.get_u32(1690), Some(30));
    assert_eq!(ms_invited.rpc.row.get_u32(2191), Some(3));
    assert_eq!(ms_invited.rpc.row.get_u64(700), Some(878850364));

    // (a1) MatchInvitation (queue 434, match 878850364, invited member 8302401)
    let (_raw, invite) = read_decoded_mcts_frame(&mut stream).await;
    assert_eq!(invite.rpc.function_id, MCTS_FUNCTION_ID_MATCH_INVITATION);
    assert_eq!(invite.rpc.row.get_u32(1690), Some(30));
    assert_eq!(invite.rpc.row.get_u64(700), Some(878850364));
    assert_eq!(invite.rpc.row.get_u64(703), Some(434));
    let invited_rows = invite
        .rpc
        .row
        .get_table(MCTS_TOKEN_INVITED_MEMBERS)
        .unwrap();
    assert_eq!(
        invited_rows[0].get_u32(MCTS_TOKEN_ACCOUNT_ID),
        Some(8302401)
    );

    // (a) QueueStatus accepted (state 4) + MatchStatus 8 (members table) + ChampionRoster
    let (_raw, q_status4) = read_decoded_mcts_frame(&mut stream).await;
    assert_eq!(q_status4.rpc.function_id, MCTS_FUNCTION_ID_QUEUE_STATUS);
    assert_eq!(
        q_status4
            .rpc
            .row
            .get_table(MCTS_TOKEN_QUEUE_STATUS)
            .unwrap()[0]
            .get_u32(MCTS_TOKEN_QUEUE_STATE),
        Some(4)
    );

    let (_raw, ms8) = read_decoded_mcts_frame(&mut stream).await;
    assert_eq!(ms8.rpc.function_id, MCTS_FUNCTION_ID_MATCH_STATUS);
    assert_eq!(ms8.rpc.row.get_u32(1342), Some(8));
    assert_eq!(ms8.rpc.row.get_u32(2191), Some(4));
    let ms8_members = ms8.rpc.row.get_table(MCTS_TOKEN_MEMBERS).unwrap();
    assert_eq!(
        ms8_members[0].get_u32(MCTS_TOKEN_BOT_ID),
        Some(BOT_ID_VIKTOR)
    );

    let (_raw, lobby_roster) = read_decoded_mcts_frame(&mut stream).await;
    assert_eq!(
        lobby_roster.rpc.function_id,
        MCTS_FUNCTION_ID_CHAMPION_ROSTER
    );
    assert_eq!(lobby_roster.rpc.row.get_table(249).unwrap().len(), 9);

    // (b) QueryServers(7) + QueueStatus(7) + MatchStatus 10 + QueueStateUpdate(7) + MatchStatus 10 tick
    let (_raw, qdef_launch) = read_decoded_mcts_frame(&mut stream).await;
    assert_eq!(qdef_launch.rpc.function_id, MCTS_FUNCTION_ID_QUERY_SERVERS);
    assert_eq!(
        qdef_launch
            .rpc
            .row
            .get_table(MCTS_TOKEN_QUEUE_STATUS)
            .unwrap()[0]
            .get_u32(MCTS_TOKEN_QUEUE_STATE),
        Some(7)
    );

    let (_raw, qs7) = read_decoded_mcts_frame(&mut stream).await;
    assert_eq!(qs7.rpc.function_id, MCTS_FUNCTION_ID_QUEUE_STATUS);
    assert_eq!(
        qs7.rpc.row.get_table(MCTS_TOKEN_QUEUE_STATUS).unwrap()[0].get_u32(MCTS_TOKEN_QUEUE_STATE),
        Some(7)
    );

    let (_raw, ms10) = read_decoded_mcts_frame(&mut stream).await;
    assert_eq!(ms10.length, 112);
    assert_eq!(ms10.rpc.function_id, MCTS_FUNCTION_ID_MATCH_STATUS);
    assert_eq!(ms10.rpc.row.get_u32(1342), Some(10));
    assert_eq!(ms10.rpc.row.get_u32(1344), Some(5));
    assert_eq!(ms10.rpc.row.get_u32(2191), Some(7));

    let (_raw, qsu) = read_decoded_mcts_frame(&mut stream).await;
    assert_eq!(qsu.rpc.function_id, MCTS_FUNCTION_ID_QUEUE_STATE_UPDATE);

    let (_raw, ms10_tick) = read_decoded_mcts_frame(&mut stream).await;
    assert_eq!(ms10_tick.length, 112);
    assert_eq!(ms10_tick.rpc.function_id, MCTS_FUNCTION_ID_MATCH_STATUS);
    assert_eq!(ms10_tick.rpc.row.get_u32(1342), Some(10));

    // (c4) MapInstanceAssigned / MatchComposition (0x15c61937, len 135)
    let (_raw, comp) = read_decoded_mcts_frame(&mut stream).await;
    assert_eq!(comp.length, 135);
    assert_eq!(comp.rpc.function_id, MCTS_FUNCTION_ID_MAP_INSTANCE_ASSIGNED);
    assert_eq!(comp.rpc.row.get_u32(MCTS_TOKEN_MAP_GAME_ID), Some(1615));
    assert_eq!(
        comp.rpc.row.get_u64(MCTS_TOKEN_MAP_INSTANCE_ID),
        Some(1282927737)
    );
    assert_eq!(
        comp.rpc.row.get_str(MCTS_TOKEN_PORTAL_SESSION_ID),
        Some("IMMORTAL_SHOOTING_RANGE_PORTAL_SESSION")
    );
    let comp_members = comp
        .rpc
        .row
        .get_table(MCTS_TOKEN_MATCH_COMPOSITION)
        .unwrap();
    assert_eq!(comp_members[0].get_u32(MCTS_TOKEN_TASK_FORCE), Some(1));

    // (d) PlayerSvcLaunchMapInstance (0x4bee2ed8, len 53)
    let (_raw, launch) = read_decoded_mcts_frame(&mut stream).await;
    assert_eq!(launch.length, 53);
    assert_eq!(
        launch.rpc.function_id,
        MCTS_FUNCTION_ID_PLAYER_SVC_LAUNCH_MAP_INSTANCE
    );
    assert_eq!(launch.rpc.row.get_u64(MCTS_TOKEN_MATCH_ID), Some(878850364));
    assert_eq!(launch.rpc.row.get_u32(721), Some(434));
    assert_eq!(launch.rpc.row.get_u32(1839), Some(60));
    assert_eq!(
        launch.rpc.row.get_bytes8(877),
        Some([2, 0, 0x1e, 0x61, 127, 0, 0, 1])
    );

    // (e) ChangeMap (0x847de68b, len 32, compel=true, mapGameId=1615, mapInstanceId=1282927737)
    let (_raw, change_map) = read_decoded_mcts_frame(&mut stream).await;
    assert_eq!(change_map.length, 32);
    assert_eq!(change_map.rpc.function_id, MCTS_FUNCTION_ID_CHANGE_MAP);
    assert_eq!(
        change_map.rpc.row.get_bool(MCTS_TOKEN_COMPEL_FLAG),
        Some(true)
    );
    assert_eq!(
        change_map.rpc.row.get_u32(MCTS_TOKEN_MAP_GAME_ID),
        Some(1615)
    );
    assert_eq!(
        change_map.rpc.row.get_u64(MCTS_TOKEN_MAP_INSTANCE_ID),
        Some(1282927737)
    );

    // Step 5: 1631-byte manifest frame + 3 dummy frames + duplicate Fernando frame must not re-fire
    let mut manifest_frame = Vec::with_capacity(1635);
    manifest_frame.extend_from_slice(&1631u16.to_le_bytes());
    manifest_frame.extend_from_slice(&0x0000u16.to_le_bytes());
    manifest_frame.extend_from_slice(&vec![0x33u8; 1631]);
    stream.write_all(&manifest_frame).await.unwrap();
    stream.flush().await.unwrap();

    let mut probe_buf = [0u8; 1];
    assert!(
        tokio::time::timeout(
            std::time::Duration::from_millis(50),
            stream.read(&mut probe_buf)
        )
        .await
        .is_err(),
        "1631-byte manifest at post_login_count == 2 must not trigger reactive burst"
    );

    let mut frame_19 = Vec::with_capacity(23);
    frame_19.extend_from_slice(&19u16.to_le_bytes());
    frame_19.extend_from_slice(&0x0000u16.to_le_bytes());
    frame_19.extend_from_slice(&[0x11u8; 19]);
    for _ in 3..=5 {
        stream.write_all(&frame_19).await.unwrap();
    }
    stream.write_all(&champ_frame).await.unwrap();
    stream.flush().await.unwrap();
    assert!(
        tokio::time::timeout(
            std::time::Duration::from_millis(50),
            stream.read(&mut probe_buf)
        )
        .await
        .is_err(),
        "Duplicate Fernando frame after dispatch must not re-fire RPC burst"
    );

    // Steps 6-8: 25B, 19B, 37B frames and 15B seq-ack drained cleanly without unsolicited ACKs
    for len in [25u16, 19, 37] {
        let mut f = Vec::with_capacity(4 + len as usize);
        f.extend_from_slice(&len.to_le_bytes());
        f.extend_from_slice(&0x0000u16.to_le_bytes());
        f.resize(4 + len as usize, 0x77);
        stream.write_all(&f).await.unwrap();
    }
    let mut seq_ack = Vec::with_capacity(19);
    seq_ack.extend_from_slice(&15u16.to_le_bytes());
    seq_ack.extend_from_slice(&0x0100u16.to_le_bytes());
    let mut seq_ack_payload = [0u8; 15];
    seq_ack_payload[..9].copy_from_slice(&[0xf8, 0x85, 0x8d, 0x96, 0xbe, 0x4c, 0xc3, 0x01, 0x00]);
    seq_ack.extend_from_slice(&seq_ack_payload);
    stream.write_all(&seq_ack).await.unwrap();
    stream.flush().await.unwrap();
    assert!(tokio::time::timeout(
        std::time::Duration::from_millis(50),
        stream.read(&mut probe_buf)
    )
    .await
    .is_err());

    // Explicit QueryServers RPC is answered with QueryServers frame (63B)
    let req_payload = CMarshalRowBuilder::new()
        .dword(MCTS_TOKEN_QUEUE_CATEGORY, 1)
        .build_rpc_payload(MCTS_FUNCTION_ID_QUERY_SERVERS);
    let req_list = frame_mcts_payload(&req_payload, 0x0108);
    stream.write_all(&req_list).await.unwrap();
    stream.flush().await.unwrap();

    let (_raw, qdef_reply) = read_decoded_mcts_frame(&mut stream).await;
    assert_eq!(qdef_reply.length, 63);
    assert_eq!(qdef_reply.rpc.function_id, MCTS_FUNCTION_ID_QUERY_SERVERS);
    assert!(tokio::time::timeout(
        std::time::Duration::from_millis(50),
        stream.read(&mut probe_buf)
    )
    .await
    .is_err());

    let _ = BOT_ID_FERNANDO;
    handle.shutdown().await.unwrap();
    assert!(
        start.elapsed().as_millis() < 2500,
        "Live MCTS exchange exceeded 2500ms budget"
    );
}
