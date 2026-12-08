// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Shared test helpers for `immortal-net` integration test suites.

#[allow(dead_code)]
pub mod oracle_schemas;

use immortal_net::{
    CMarshalRowReader, DecodedMctsFrame, BOT_ID_FERNANDO, BOT_ID_VIKTOR, CHUNK2_ACK,
    CHUNK3_SESSION, MCTS_CLIENT_AUTH_REQUEST_LEN, MCTS_CLIENT_CRYPTO_TICKET_LEN,
    MCTS_FUNCTION_ID_CHAMPION_ROSTER, MCTS_FUNCTION_ID_MATCH_STATUS,
    MCTS_FUNCTION_ID_ON_LOGIN_RESPONSE, MCTS_FUNCTION_ID_QUERY_SERVERS,
    MCTS_HELLO_RESPONSE_PAYLOAD, MCTS_TOKEN_ACCOUNT_ID, MCTS_TOKEN_INVITED_MEMBERS,
    MCTS_TOKEN_MAP_GAME_ID, MCTS_TOKEN_MATCH_QUEUE_ID, MCTS_TOKEN_PLAYER_ID,
    MCTS_TOKEN_QUEUE_CATEGORY, MCTS_TOKEN_QUEUE_STATUS,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

#[allow(dead_code)]
pub async fn read_raw_mcts_frame(stream: &mut TcpStream) -> (u16, Vec<u8>) {
    let mut hdr = [0u8; 4];
    stream.read_exact(&mut hdr).await.unwrap();
    let len = u16::from_le_bytes([hdr[0], hdr[1]]) as usize;
    let flags = u16::from_le_bytes([hdr[2], hdr[3]]);
    let mut payload = vec![0u8; len];
    stream.read_exact(&mut payload).await.unwrap();
    let mut full = Vec::with_capacity(4 + len);
    full.extend_from_slice(&hdr);
    full.extend_from_slice(&payload);
    (flags, full)
}

#[allow(dead_code)]
pub async fn read_decoded_mcts_frame(stream: &mut TcpStream) -> (Vec<u8>, DecodedMctsFrame) {
    let (_flags, raw) = read_raw_mcts_frame(stream).await;
    let decoded = CMarshalRowReader::decode_frame(&raw).expect("decode server MCTS frame");
    (raw, decoded)
}

/// Executes Step 1 (Hello), Step 2 (CryptoTicket + Chunk2/Chunk3), and Step 3 initial frames
/// (`OnLoginResponse`, initial `QueryServers`, initial `MatchStatus`, and `ChampionRoster`).
#[allow(dead_code)]
pub async fn complete_mcts_hello_and_login(stream: &mut TcpStream, expected_account_id: u64) {
    // Step 1: Client Auth Request (405 bytes payload, flags 0x0000)
    let mut client_frame_4 = Vec::with_capacity(4 + MCTS_CLIENT_AUTH_REQUEST_LEN as usize);
    client_frame_4.extend_from_slice(&MCTS_CLIENT_AUTH_REQUEST_LEN.to_le_bytes());
    client_frame_4.extend_from_slice(&0x0000u16.to_le_bytes());
    client_frame_4.resize(4 + MCTS_CLIENT_AUTH_REQUEST_LEN as usize, 0xAA);
    stream.write_all(&client_frame_4).await.unwrap();
    stream.flush().await.unwrap();

    let (hello_flags, hello_raw) = read_raw_mcts_frame(stream).await;
    assert_eq!(hello_flags, 0x0000);
    assert_eq!(hello_raw.len() - 4, 20);
    assert_eq!(&hello_raw[4..], &MCTS_HELLO_RESPONSE_PAYLOAD[..]);

    // Step 2: Client Crypto Ticket (1117 bytes payload, flags 0x0100)
    let mut client_frame_8 = Vec::with_capacity(4 + MCTS_CLIENT_CRYPTO_TICKET_LEN as usize);
    client_frame_8.extend_from_slice(&MCTS_CLIENT_CRYPTO_TICKET_LEN.to_le_bytes());
    client_frame_8.extend_from_slice(&0x0100u16.to_le_bytes());
    client_frame_8.resize(4 + MCTS_CLIENT_CRYPTO_TICKET_LEN as usize, 0xBB);
    stream.write_all(&client_frame_8).await.unwrap();
    stream.flush().await.unwrap();

    // Chunk 2 ACK (21 bytes payload, flags 0x0100) + Chunk 3 Session (75 raw bytes)
    let (chunk2_flags, chunk2_raw) = read_raw_mcts_frame(stream).await;
    assert_eq!(chunk2_flags, 0x0100);
    assert_eq!(chunk2_raw.len() - 4, 21);
    assert_eq!(&chunk2_raw[4..], CHUNK2_ACK);

    let mut chunk3_buf = vec![0u8; 75];
    stream.read_exact(&mut chunk3_buf).await.unwrap();
    assert_eq!(&chunk3_buf[..], CHUNK3_SESSION);

    // Step 3a: OnLoginResponse
    let (_raw, login_resp) = read_decoded_mcts_frame(stream).await;
    assert_eq!(login_resp.flags, 0x0000);
    assert_eq!(
        login_resp.rpc.function_id,
        MCTS_FUNCTION_ID_ON_LOGIN_RESPONSE
    );
    assert_eq!(login_resp.rpc.row.total_fields, 7);
    assert_eq!(login_resp.rpc.row.get_bool(2), Some(true));
    assert_eq!(login_resp.rpc.row.get_u32(3), Some(0));
    assert_eq!(login_resp.rpc.row.get_u32(739), Some(60));
    assert_eq!(
        login_resp.rpc.row.get_u64(MCTS_TOKEN_PLAYER_ID),
        Some(expected_account_id)
    );
    assert_eq!(
        login_resp.rpc.row.get_u64(MCTS_TOKEN_ACCOUNT_ID),
        Some(expected_account_id)
    );
    assert_eq!(
        login_resp.rpc.row.get_str(7),
        Some("IMMORTAL-DEV-SESSION-TICKET")
    );
    assert_eq!(login_resp.rpc.row.get_str(758), Some("Fernando"));

    // Step 3b: Initial QueryServers
    let (_raw, qdef) = read_decoded_mcts_frame(stream).await;
    assert_eq!(qdef.flags, 0x0000);
    assert_eq!(qdef.length, 63);
    assert_eq!(qdef.rpc.function_id, MCTS_FUNCTION_ID_QUERY_SERVERS);
    assert_eq!(qdef.rpc.row.total_fields, 3);
    assert_eq!(qdef.rpc.row.get_u32(MCTS_TOKEN_QUEUE_CATEGORY), Some(1));
    let invited = qdef.rpc.row.get_table(MCTS_TOKEN_INVITED_MEMBERS).unwrap();
    assert_eq!(invited.len(), 1);
    assert_eq!(invited[0].get_u32(MCTS_TOKEN_MAP_GAME_ID), Some(1615));
    let qstatus = qdef.rpc.row.get_table(MCTS_TOKEN_QUEUE_STATUS).unwrap();
    assert_eq!(qstatus.len(), 1);
    assert_eq!(qstatus[0].get_u32(36), Some(1));
    assert_eq!(qstatus[0].get_u32(1646), Some(7));
    assert_eq!(qstatus[0].get_u64(MCTS_TOKEN_MATCH_QUEUE_ID), Some(434));

    // Step 3c: Initial MatchStatus (0..0)
    let (_raw, mstatus) = read_decoded_mcts_frame(stream).await;
    assert_eq!(mstatus.flags, 0x0000);
    assert_eq!(mstatus.length, 61);
    assert_eq!(mstatus.rpc.function_id, MCTS_FUNCTION_ID_MATCH_STATUS);
    assert_eq!(mstatus.rpc.row.get_u32(1342), Some(0));
    assert_eq!(mstatus.rpc.row.get_u32(1690), Some(0));
    assert_eq!(mstatus.rpc.row.get_u32(1344), Some(0));
    assert_eq!(mstatus.rpc.row.get_u32(2191), Some(0));
    assert_eq!(mstatus.rpc.row.get_u32(1053), Some(0));
    assert_eq!(mstatus.rpc.row.get_u64(700), Some(0));
    assert_eq!(mstatus.rpc.row.get_u64(703), Some(0));

    // Step 3d: ChampionRoster (9 champions)
    let (_raw, roster) = read_decoded_mcts_frame(stream).await;
    assert_eq!(roster.flags, 0x0000);
    assert_eq!(roster.rpc.function_id, MCTS_FUNCTION_ID_CHAMPION_ROSTER);
    let rows = roster.rpc.row.get_table(249).unwrap();
    assert_eq!(rows.len(), 9);
    assert_eq!(rows[4].get_u32(122), Some(BOT_ID_FERNANDO));
    assert_eq!(rows[5].get_u32(122), Some(BOT_ID_VIKTOR));
}
