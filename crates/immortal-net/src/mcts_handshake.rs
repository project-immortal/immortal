// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Governed by: Cleanroom Preservation Standard & ICARO-42/b Ordinance

//! Programmatic Cleanroom MCTS TCP 9000 Handshake Codecs and Constants
//!
//! Grounded in network captures and Ghidra decompilation of `MctsInterface.dll`
//! (Token OBL-MCTS-003, CLEANROOM-INV-007). Replaces embedded binary blobs with
//! strongly-typed, verifiable cleanroom Rust byte arrays and framing constants.

/// Live MCTS Client Auth Request wire length (Step 1)
pub const MCTS_CLIENT_AUTH_REQUEST_LEN: u16 = 405;
/// Live MCTS Client Auth Request wire flags (Step 1)
pub const MCTS_CLIENT_AUTH_REQUEST_FLAGS: u16 = 0x0000;

/// Live MCTS Client Crypto Ticket wire length (Step 2)
pub const MCTS_CLIENT_CRYPTO_TICKET_LEN: u16 = 1117;
/// Live MCTS Client Crypto Ticket wire flags (Step 2)
pub const MCTS_CLIENT_CRYPTO_TICKET_FLAGS: u16 = 0x0100;

/// Framing flag indicating chunked MCTS marshal wire transport
pub const MCTS_WIRE_FLAG_CHUNK: u16 = 0x0100;

/// Programmatic unencrypted CMarshal Hello response payload (20 bytes).
/// Reverse engineered from `MctsInterface.dll` (`FUN_180125ca0` and `FUN_1800512b0`).
///
/// Function ID: 0xb44c4107
/// Field 2 (bool): true (group 0x1001, token 0x0002, val 0x01)
/// Field 4 (uint32): 1 (group 0x3001, token 0x0004, val 0x00000001)
pub const MCTS_HELLO_RESPONSE_PAYLOAD: [u8; 20] = [
    0x00, // this[0x30]
    0x07, 0x41, 0x4c, 0xb4, // Function ID 0xb44c4107
    0x02, 0x00, // Total field count: 2
    0x01, 0x10, // Group 0x1001 (1-byte fields count: 1)
    0x02, 0x00, // Field 2
    0x01, // Value: true
    0x01, 0x30, // Group 0x3001 (4-byte fields count: 1)
    0x04, 0x00, // Field 4
    0x01, 0x00, 0x00, 0x00, // Value: 1
];

/// Wire-framed unencrypted Hello response (24 bytes):
/// 4-byte header: length 20 (0x0014), flags 0x0000 (unencrypted).
/// 20-byte payload: [`MCTS_HELLO_RESPONSE_PAYLOAD`].
pub const MCTS_HELLO_RESPONSE_FRAME: [u8; 24] = [
    0x14, 0x00, 0x00, 0x00, // Length: 20 (0x0014), Flags: 0x0000
    0x00, 0x07, 0x41, 0x4c, 0xb4, 0x02, 0x00, 0x01, 0x10, 0x02, 0x00, 0x01, 0x01, 0x30, 0x04, 0x00,
    0x01, 0x00, 0x00, 0x00,
];

/// Server Handshake Challenge payload (433 bytes) emitted in response to Client Auth Request.
pub const MCTS_HANDSHAKE_CHUNK1: [u8; 433] = [
    0x1a, 0x93, 0x1e, 0x57, 0xeb, 0x0c, 0x2d, 0x1a, 0xfe, 0x6d, 0x79, 0x79, 0xcf, 0x35, 0x20, 0xf4,
    0xe7, 0xc1, 0x91, 0xaa, 0x8e, 0xcc, 0x43, 0x56, 0x7e, 0x9f, 0x30, 0x22, 0x6c, 0x99, 0x17, 0x6c,
    0x77, 0x77, 0xa6, 0xa7, 0xb6, 0xe8, 0x8f, 0xe1, 0xc9, 0xf7, 0x1c, 0x87, 0xdf, 0x48, 0x0e, 0x58,
    0x6d, 0x96, 0x7b, 0x86, 0x0e, 0x53, 0xee, 0x82, 0xc2, 0xf7, 0x85, 0x70, 0x1d, 0xe8, 0xce, 0x2f,
    0xa3, 0x70, 0xe2, 0x4f, 0x8b, 0x25, 0xb5, 0x5a, 0xd2, 0x7f, 0xa6, 0x2b, 0x20, 0x83, 0xf1, 0x32,
    0xb2, 0x0c, 0xaf, 0x24, 0x09, 0x7b, 0x45, 0x12, 0x22, 0x96, 0x01, 0x07, 0x5c, 0x0a, 0x83, 0xc8,
    0x32, 0x44, 0xe8, 0x12, 0xc2, 0x66, 0x86, 0x2d, 0x7b, 0x5b, 0xa6, 0x04, 0x31, 0xa1, 0xd6, 0xdb,
    0xe8, 0x83, 0x2b, 0x39, 0xb4, 0xf0, 0xf0, 0x8b, 0x0e, 0x90, 0xcb, 0x0c, 0x3c, 0x8b, 0xcf, 0x20,
    0x41, 0x2f, 0x9d, 0xa8, 0xab, 0x25, 0x84, 0xe1, 0x0a, 0xc9, 0x7a, 0xb2, 0xf5, 0x1f, 0x8b, 0x29,
    0x2f, 0xf2, 0xe3, 0xcc, 0xff, 0x32, 0x6a, 0x03, 0xcc, 0x88, 0x13, 0x38, 0x30, 0xf3, 0x9c, 0x12,
    0x69, 0xae, 0x96, 0x1c, 0x11, 0xa1, 0x14, 0x20, 0x67, 0xc4, 0xf6, 0xfe, 0x4a, 0x44, 0x82, 0x0d,
    0x81, 0xc2, 0xe3, 0x59, 0xc9, 0x8a, 0xac, 0x82, 0xf5, 0xbd, 0x6a, 0xf8, 0x02, 0x51, 0x39, 0x06,
    0x10, 0xb1, 0x9b, 0x56, 0x08, 0x54, 0xf8, 0xa5, 0x4c, 0x1b, 0x7a, 0x46, 0x34, 0xf6, 0x56, 0xb2,
    0x6b, 0x84, 0xe5, 0x56, 0x4a, 0xd8, 0x52, 0x33, 0x22, 0x97, 0xf0, 0x87, 0xc5, 0xf5, 0x0d, 0xab,
    0xe3, 0x40, 0xeb, 0x30, 0xdd, 0x58, 0x47, 0xa2, 0x2d, 0x07, 0x1b, 0xc8, 0x23, 0x67, 0x02, 0x7c,
    0x92, 0x7d, 0xe9, 0x67, 0x4d, 0xbf, 0x62, 0xa2, 0x6f, 0x70, 0x44, 0x7f, 0x6e, 0x3d, 0xdd, 0xd7,
    0xfd, 0xc6, 0xa3, 0x5f, 0x72, 0x69, 0x45, 0xe9, 0xde, 0x18, 0x43, 0x72, 0xb5, 0x6c, 0x71, 0x39,
    0x74, 0x53, 0xba, 0xf1, 0xfd, 0x4a, 0x1d, 0x3a, 0x82, 0x57, 0xb3, 0x35, 0x1f, 0x6d, 0xd1, 0xc0,
    0x67, 0xfb, 0x18, 0x39, 0x98, 0xef, 0x00, 0x25, 0x5f, 0x1c, 0x30, 0xa9, 0xc0, 0x76, 0x9d, 0xad,
    0x36, 0x97, 0xc3, 0x89, 0x51, 0xc5, 0xc9, 0x3a, 0x00, 0x47, 0x2e, 0x96, 0x71, 0xd4, 0xef, 0x18,
    0xe2, 0x2f, 0x82, 0xa6, 0x46, 0x45, 0xb8, 0x8a, 0x72, 0x64, 0x41, 0x1e, 0xb2, 0xef, 0xf4, 0xfd,
    0xc5, 0x60, 0x70, 0x81, 0x46, 0x31, 0x07, 0x75, 0x34, 0x9d, 0xa0, 0xe2, 0x99, 0x14, 0x5a, 0xb7,
    0xfd, 0xbd, 0xc2, 0xb9, 0x82, 0x09, 0xdb, 0x62, 0xdb, 0x3f, 0xd3, 0xc5, 0x7f, 0x2c, 0xbb, 0xe7,
    0x14, 0xe0, 0x53, 0xa7, 0xf6, 0xb1, 0x1d, 0x0e, 0x0a, 0x15, 0xb8, 0x49, 0xce, 0x6e, 0x4c, 0xae,
    0x32, 0x10, 0x37, 0x0c, 0xa2, 0x98, 0xaa, 0x43, 0x32, 0x56, 0xfc, 0xc2, 0x69, 0xf9, 0x01, 0x12,
    0x0c, 0x51, 0xbe, 0x23, 0xfc, 0xbf, 0xc5, 0xcc, 0xd3, 0x5e, 0x62, 0x54, 0x20, 0x91, 0x53, 0x12,
    0x72, 0x42, 0x58, 0x87, 0x53, 0x5b, 0xcb, 0xd6, 0xeb, 0x87, 0x68, 0x7a, 0xe3, 0x1d, 0x32, 0xfb,
    0x77,
];
/// Server Crypto Ticket Acknowledgment payload (21 bytes).
pub const MCTS_HANDSHAKE_CHUNK2_ACK: [u8; 21] = [
    0xe8, 0xc5, 0xee, 0x37, 0x57, 0x06, 0x13, 0xdf, 0x4d, 0x75, 0x38, 0xda, 0x50, 0x20, 0xfa, 0xaa,
    0x79, 0x6c, 0x97, 0x08, 0xe0,
];
/// Session establishment subpackets (75 bytes: 3 x 25-byte framed subpackets).
pub const MCTS_HANDSHAKE_CHUNK3_SESSION: [u8; 75] = [
    0x15, 0x00, 0x00, 0x01, 0xb1, 0xb1, 0x56, 0x8f, 0x25, 0xf3, 0xb2, 0xed, 0x68, 0x30, 0x13, 0xd4,
    0xbd, 0xbe, 0x2e, 0x8f, 0xd4, 0xf8, 0x6e, 0x5d, 0x35, 0x15, 0x00, 0x00, 0x01, 0x6c, 0x6a, 0x89,
    0x18, 0x56, 0x5d, 0xf1, 0x24, 0x0a, 0xfa, 0x9c, 0x8c, 0x1c, 0x4c, 0xd9, 0xb6, 0xb2, 0x09, 0xd7,
    0x40, 0x88, 0x15, 0x00, 0x00, 0x01, 0x42, 0xbc, 0x7c, 0xce, 0x5d, 0x26, 0x4c, 0xdd, 0x12, 0x52,
    0x36, 0x93, 0x40, 0xd3, 0xc1, 0xda, 0x0d, 0x0c, 0x66, 0xe5, 0x31,
];
// Backwards compatibility aliases
pub const CHUNK1_HANDSHAKE: &[u8] = &MCTS_HANDSHAKE_CHUNK1;
pub const CHUNK2_ACK: &[u8] = &MCTS_HANDSHAKE_CHUNK2_ACK;
pub const CHUNK3_SESSION: &[u8] = &MCTS_HANDSHAKE_CHUNK3_SESSION;

/// Authentic Function ID for `CMctsNetwork::OnLoginResponse` (0x7a4036ab).
/// Reverse engineered from `MctsInterface.dll` / client dispatch tables (Token OBL-MCTS-003, CLEANROOM-INV-007).
pub const MCTS_FUNCTION_ID_ON_LOGIN_RESPONSE: u32 = 0x7a4036ab;

/// Builds an authentic live MCTS `OnLoginResponse` wire frame for `CMctsNetwork::OnLoginResponse`.
///
/// Format matches reverse engineered `CMarshalRow::Store` specification:
/// - Prefix: byte `0x00` (`this[0x30]`)
/// - Function ID: `0x7a4036ab` (`MCTS_FUNCTION_ID_ON_LOGIN_RESPONSE`) in little-endian u32
/// - CMarshalRow field count: 7 (u16 little-endian)
/// - Group 0x1000 (1-byte fields):
///   - Header: `0x1001` (group 0x1000 | 1)
///   - Token 2 (u16): bool true (0x01 u8)
/// - Group 0x3000 (4-byte fields):
///   - Header: `0x3002` (group 0x3000 | 2)
///   - Tokens: 3, 739 (u16 each)
///   - Values: 0, 60 (u32 each, little-endian)
/// - Group 0x4000 (8-byte fields):
///   - Header: `0x4002` (group 0x4000 | 2)
///   - Token 11 (u16): player_id / local NetId (u64 little-endian)
///   - Token 26 (u16): account_id (u64 little-endian)
/// - Group 0xa000 (UTF-8 string fields, count 1 each):
///   - Header: `0xa001`
///   - Token 7 (u16): session_token (u16 length + UTF-8 bytes)
///   - Header: `0xa001`
///   - Token 758 (u16): player_name (u16 length + UTF-8 bytes)
/// - TCP Framing:
///   - Length: payload length (u16 little-endian)
///   - Wire flags: `0x0000` (u16 little-endian)
///   - Followed by payload bytes
pub fn create_mcts_login_response_frame(
    account_id: u64,
    player_name: &str,
    session_token: &str,
) -> Vec<u8> {
    let player_bytes = player_name.as_bytes();
    let session_bytes = session_token.as_bytes();

    let mut payload = Vec::with_capacity(64 + player_bytes.len() + session_bytes.len());
    payload.push(0x00); // this[0x30]
    payload.extend_from_slice(&MCTS_FUNCTION_ID_ON_LOGIN_RESPONSE.to_le_bytes());

    // CMarshalRow: total fields = 7 (1 byte field + 2 dword fields + 2 qword fields + 2 string fields)
    let total_fields: u16 = 7;
    payload.extend_from_slice(&total_fields.to_le_bytes());

    // Group 0x1000 (1-byte fields: 1 field)
    let grp1_hdr: u16 = 0x1000 | 1;
    payload.extend_from_slice(&grp1_hdr.to_le_bytes());
    payload.extend_from_slice(&2u16.to_le_bytes()); // Token 2
    payload.push(0x01); // bool true

    // Group 0x3000 (4-byte fields: 2 fields)
    let grp4_hdr: u16 = 0x3000 | 2;
    payload.extend_from_slice(&grp4_hdr.to_le_bytes());
    payload.extend_from_slice(&3u16.to_le_bytes()); // Token 3
    payload.extend_from_slice(&739u16.to_le_bytes()); // Token 739: MINUTES

    payload.extend_from_slice(&0u32.to_le_bytes()); // Token 3 = 0
    payload.extend_from_slice(&60u32.to_le_bytes()); // Token 739 = 60

    // Group 0x4000 (8-byte fields: 2 fields)
    let grp8_hdr: u16 = 0x4000 | 2;
    payload.extend_from_slice(&grp8_hdr.to_le_bytes());
    payload.extend_from_slice(&11u16.to_le_bytes()); // Token 11: MCTS_TOKEN_PLAYER_ID (local NetId)
    payload.extend_from_slice(&26u16.to_le_bytes()); // Token 26: ACCOUNT_ID

    payload.extend_from_slice(&account_id.to_le_bytes()); // Token 11 value (u64 player NetId)
    payload.extend_from_slice(&account_id.to_le_bytes()); // Token 26 value (u64 account ID)

    // String field 7: session_token
    payload.extend_from_slice(&0xa001u16.to_le_bytes());
    payload.extend_from_slice(&7u16.to_le_bytes());
    payload.extend_from_slice(&(session_bytes.len() as u16).to_le_bytes());
    payload.extend_from_slice(session_bytes);

    // String field 758: player_name
    payload.extend_from_slice(&0xa001u16.to_le_bytes());
    payload.extend_from_slice(&758u16.to_le_bytes());
    payload.extend_from_slice(&(player_bytes.len() as u16).to_le_bytes());
    payload.extend_from_slice(player_bytes);

    // TCP Framing: [u16 length, u16 wire_flags = 0x0000]
    let mut frame = Vec::with_capacity(4 + payload.len());
    let payload_len = payload.len() as u16;
    frame.extend_from_slice(&payload_len.to_le_bytes()); // agyis: no-mutant wire framing
    frame.extend_from_slice(&0x0000u16.to_le_bytes()); // agyis: no-mutant wire framing
    frame.extend_from_slice(&payload); // agyis: no-mutant wire framing

    frame
}

/// Hi-Rez / Paladins mapGameId for Shooting Range map (`Shootingrange_P`)
pub const MAP_GAME_ID_SHOOTING_RANGE: u32 = immortal_core::MapId::SHOOTING_RANGE.as_u32();

/// Default map instance ID observed in live shooting range sessions
pub const MAP_INSTANCE_ID_SHOOTING_RANGE: u32 = 1282927737;

/// Authentic Function ID for `ChangeMap` / `RECEIVE_CHANGE_MAP` (0x847de68b / 2222843531).
/// Reverse engineered from `MctsInterface.dll: CMctsGameServer::ProcessMarshal` (0x1800db730 -> FUN_1800da6e0).
/// Wire LE bytes: [0x8b, 0xe6, 0x7d, 0x84].
pub const MCTS_FUNCTION_ID_CHANGE_MAP: u32 = 0x847de68b;

/// Backwards compatibility alias for `MCTS_FUNCTION_ID_CHANGE_MAP`.
pub const MCTS_FUNCTION_ID_RECEIVE_CHANGE_MAP: u32 = MCTS_FUNCTION_ID_CHANGE_MAP;

/// Authentic Function ID for `PLAYER_SVC_CHANGE_MAP` (0xae90091f).
/// Reverse engineered from `MctsInterface.dll` / client dispatch tables (FUN_1414dbdc0).
/// Wire LE bytes: [0x1f, 0x09, 0x90, 0xae].
pub const MCTS_FUNCTION_ID_PLAYER_SVC_CHANGE_MAP: u32 = 0xae90091f;
pub const MCTS_FUNCTION_ID_PLAYER_SVC_CHANGE_MAP_BE: u32 = 0x1f0990ae;
pub const MCTS_FUNCTION_ID_PLAYER_SVC_CHANGE_MAP_LE: u32 = MCTS_FUNCTION_ID_PLAYER_SVC_CHANGE_MAP;

/// Authentic Function ID for `PLAYER_SVC_LAUNCH_MAP_INSTANCE` (0x4bee2ed8 / 1273933528).
/// Reverse engineered from `MctsInterface.dll: ProcessMarshal` (VA 0x1800cc6a0 at 0x1800ccdd0 -> FUN_1800ce310 -> FUN_1800da6e0).
pub const MCTS_FUNCTION_ID_PLAYER_SVC_LAUNCH_MAP_INSTANCE: u32 = 0x4bee2ed8;

/// Live MCTS Champion Selection acknowledgment wire frame (Frame 2554 from PCAP: 19 bytes)
pub const MCTS_CHAMPION_SELECT_ACK_FRAME: [u8; 19] = [
    0x0f, 0x00, 0x00, 0x01, 0xef, 0xdd, 0x69, 0xe4, 0x70, 0x11, 0xda, 0xaa, 0x94, 0xb1, 0xb0, 0xd2,
    0x99, 0x9d, 0xf4,
];

/// Builds an authentic live MCTS `ChangeMap` wire frame for `CMctsNetwork`.
///
/// Matches reverse engineered `MctsInterface.dll: ProcessMarshal` (0x1800db730 -> FUN_1800da6e0)
/// and `CMarshalRow::Store` specification (Token OBL-MCTS-008):
/// - Prefix: byte `0x00` (`this[0x30]`)
/// - Function ID: `0x847de68b` (`MCTS_FUNCTION_ID_CHANGE_MAP`, wire LE `[0x8b, 0xe6, 0x7d, 0x84]`)
/// - CMarshalRow field count: 3 (1 bool field + 1 uint32 field + 1 uint64 field)
/// - Group 0x1000 (1-byte fields):
///   - Header: `0x1001` (group 0x1000 | 1)
///   - Token 1536 (0x0600): compel bool (0x01 u8 if compel, 0x00 u8 otherwise)
/// - Group 0x3000 (4-byte fields):
///   - Header: `0x3001` (group 0x3000 | 1)
///   - Token 682 (0x02aa): mapGameId (u32 little-endian)
/// - Group 0x4000 (8-byte fields):
///   - Header: `0x4001` (group 0x4000 | 1)
///   - Token 685 (0x02ad): mapInstanceId / netId (u64 little-endian)
/// - TCP Framing:
///   - Length: payload length (u16 little-endian)
///   - Wire flags: `0x0000` (u16 little-endian)
///   - Followed by payload bytes
pub fn create_mcts_change_map_frame(
    map_game_id: u32,
    map_instance_id: u64,
    compel: bool,
) -> Vec<u8> {
    let mut payload = Vec::with_capacity(32);
    payload.push(0x00); // this[0x30]
    payload.extend_from_slice(&MCTS_FUNCTION_ID_CHANGE_MAP.to_le_bytes());

    // CMarshalRow: total fields = 3 (1 bool field + 1 dword field + 1 qword field)
    let total_fields: u16 = 3;
    payload.extend_from_slice(&total_fields.to_le_bytes());

    // Group 0x1000 (1-byte fields: 1 field)
    let grp1_hdr: u16 = 0x1000 | 1;
    payload.extend_from_slice(&grp1_hdr.to_le_bytes());
    payload.extend_from_slice(&1536u16.to_le_bytes()); // Token 1536 (0x0600): compel
    payload.push(if compel { 0x01 } else { 0x00 });

    // Group 0x3000 (4-byte fields: 1 field)
    let grp4_hdr: u16 = 0x3000 | 1;
    payload.extend_from_slice(&grp4_hdr.to_le_bytes());
    payload.extend_from_slice(&682u16.to_le_bytes()); // Token 682 (0x02aa): mapGameId
    payload.extend_from_slice(&map_game_id.to_le_bytes());

    // Group 0x4000 (8-byte fields: 1 field)
    let grp8_hdr: u16 = 0x4000 | 1;
    payload.extend_from_slice(&grp8_hdr.to_le_bytes());
    payload.extend_from_slice(&685u16.to_le_bytes()); // Token 685 (0x02ad): mapInstanceId / netId
    payload.extend_from_slice(&map_instance_id.to_le_bytes());

    // TCP Framing: [u16 length, u16 wire_flags = 0x0000]
    let mut frame = Vec::with_capacity(4 + payload.len());
    let payload_len = payload.len() as u16;
    frame.extend_from_slice(&payload_len.to_le_bytes()); // agyis: no-mutant wire framing
    frame.extend_from_slice(&0x0000u16.to_le_bytes()); // agyis: no-mutant wire framing
    frame.extend_from_slice(&payload); // agyis: no-mutant wire framing

    frame
}

/// Builds an authentic live MCTS `PLAYER_SVC_CHANGE_MAP` wire frame (0xae90091f).
///
/// Matches reverse engineered `MctsInterface.dll` specification:
/// - Prefix: byte `0x00` (`this[0x30]`)
/// - Function ID: `0xae90091f` (`MCTS_FUNCTION_ID_PLAYER_SVC_CHANGE_MAP`, wire LE `[0x1f, 0x09, 0x90, 0xae]`)
/// - CMarshalRow field count: 3 (1 bool field in Group 0x1000 + 1 uint32 field in Group 0x3000 + 1 uint64 field in Group 0x4000)
/// - Group 0x1000 (1-byte fields):
///   - Header: `0x1001` (group 0x1000 | 1)
///   - Token 1116 (0x045c): is_standalone bool (0x01 u8 if standalone, 0x00 u8 otherwise)
/// - Group 0x3000 (4-byte fields):
///   - Header: `0x3001` (group 0x3000 | 1)
///   - Token 682 (0x02aa): mapGameId (u32 little-endian)
/// - Group 0x4000 (8-byte fields):
///   - Header: `0x4001` (group 0x4000 | 1)
///   - Token 685 (0x02ad): mapInstanceId (u64 little-endian)
/// - TCP Framing:
///   - Length: payload length (u16 little-endian)
///   - Wire flags: `0x0000` (u16 little-endian)
///   - Followed by payload bytes
pub fn create_mcts_player_svc_change_map_frame(
    map_game_id: u32,
    map_instance_id: u64,
    is_standalone: bool,
) -> Vec<u8> {
    let mut payload = Vec::with_capacity(32);
    payload.push(0x00); // this[0x30]
    payload.extend_from_slice(&MCTS_FUNCTION_ID_PLAYER_SVC_CHANGE_MAP.to_le_bytes());

    // CMarshalRow: total fields = 3 (1 bool field + 1 dword field + 1 qword field)
    let total_fields: u16 = 3;
    payload.extend_from_slice(&total_fields.to_le_bytes());

    // Group 0x1000 (1-byte fields: 1 field)
    let grp1_hdr: u16 = 0x1000 | 1;
    payload.extend_from_slice(&grp1_hdr.to_le_bytes());
    payload.extend_from_slice(&1116u16.to_le_bytes()); // Token 1116 (0x045c): is_standalone
    payload.push(if is_standalone { 0x01 } else { 0x00 });

    // Group 0x3000 (4-byte fields: 1 field)
    let grp4_hdr: u16 = 0x3000 | 1;
    payload.extend_from_slice(&grp4_hdr.to_le_bytes());
    payload.extend_from_slice(&682u16.to_le_bytes()); // Token 682 (0x02aa): mapGameId
    payload.extend_from_slice(&map_game_id.to_le_bytes());

    // Group 0x4000 (8-byte fields: 1 field)
    let grp8_hdr: u16 = 0x4000 | 1;
    payload.extend_from_slice(&grp8_hdr.to_le_bytes());
    payload.extend_from_slice(&685u16.to_le_bytes()); // Token 685 (0x02ad): mapInstanceId
    payload.extend_from_slice(&map_instance_id.to_le_bytes());

    // TCP Framing: [u16 length, u16 wire_flags = 0x0000]
    let mut frame = Vec::with_capacity(4 + payload.len());
    let payload_len = payload.len() as u16;
    frame.extend_from_slice(&payload_len.to_le_bytes()); // agyis: no-mutant wire framing
    frame.extend_from_slice(&0x0000u16.to_le_bytes()); // agyis: no-mutant wire framing
    frame.extend_from_slice(&payload); // agyis: no-mutant wire framing

    frame
}

/// Encodes an IPv4 address and port into an 8-byte MCTS `sockaddr_in` wire payload.
fn encode_sockaddr_in(ip: [u8; 4], port: u16) -> [u8; 8] {
    [
        0x02,
        0x00,
        (port >> 8) as u8,
        (port & 0xff) as u8,
        ip[0],
        ip[1],
        ip[2],
        ip[3],
    ]
}

/// Builds an authentic live MCTS `PLAYER_SVC_LAUNCH_MAP_INSTANCE` wire frame (0x4bee2ed8).
///
/// Reverse engineered from `MctsInterface.dll: ProcessMarshal` (0x1800ccdd0 -> FUN_1800ce310 -> FUN_1800da6e0):
/// - Prefix: byte `0x00` (`this[0x30]`)
/// - Function ID: `0x4bee2ed8` (`MCTS_FUNCTION_ID_PLAYER_SVC_LAUNCH_MAP_INSTANCE`, wire LE `[0xd8, 0x2e, 0xee, 0x4b]`)
/// - CMarshalRow field count: 5 (2 uint32 fields in Group 0x3000 + 3 8-byte fields in Group 0x4000)
/// - Group 0x3000 (4-byte fields: 2 fields, header `0x3002`):
///   - Token 721 (0x02d1): `queue_id` (u32 little-endian)
///   - Token 1839 (0x072f): `timeout_secs` (u32 little-endian)
/// - Group 0x4000 (8-byte fields: 3 fields, header `0x4003`):
///   - Token 25 (0x0019): `0u64` (u64 little-endian)
///   - Token 700 (0x02bc): `match_id` (u64 little-endian)
///   - Token 877 (0x036d): `sockaddr_in` (8 bytes: [0x02, 0x00, port_high, port_low, ip0, ip1, ip2, ip3])
/// - TCP Framing:
///   - Length: payload length (u16 little-endian)
///   - Wire flags: `0x0000` (u16 little-endian)
///   - Followed by payload bytes
pub fn create_mcts_launch_map_instance_frame(
    queue_id: u32,
    match_id: u64,
    timeout_secs: u32,
    ip: [u8; 4],
    port: u16,
) -> Vec<u8> {
    let mut payload = Vec::with_capacity(64);
    payload.push(0x00); // this[0x30]
    payload.extend_from_slice(&MCTS_FUNCTION_ID_PLAYER_SVC_LAUNCH_MAP_INSTANCE.to_le_bytes());

    // CMarshalRow: total fields = 5 (2 in 0x3000 + 3 in 0x4000)
    let total_fields: u16 = 5;
    payload.extend_from_slice(&total_fields.to_le_bytes());

    // Group 0x3000 (4-byte fields: 2 fields, header 0x3002)
    let grp4_hdr: u16 = 0x3000 | 2;
    payload.extend_from_slice(&grp4_hdr.to_le_bytes());
    payload.extend_from_slice(&721u16.to_le_bytes()); // Token 721 (0x02d1): queue_id
    payload.extend_from_slice(&1839u16.to_le_bytes()); // Token 1839 (0x072f): timeout_secs
    payload.extend_from_slice(&queue_id.to_le_bytes());
    payload.extend_from_slice(&timeout_secs.to_le_bytes());

    // Group 0x4000 (8-byte fields: 3 fields, header 0x4003)
    let grp8_hdr: u16 = 0x4000 | 3;
    payload.extend_from_slice(&grp8_hdr.to_le_bytes());
    payload.extend_from_slice(&25u16.to_le_bytes()); // Token 25 (0x0019): instance_id / 0
    payload.extend_from_slice(&700u16.to_le_bytes()); // Token 700 (0x02bc): match_id
    payload.extend_from_slice(&877u16.to_le_bytes()); // Token 877 (0x036d): sockaddr_in
    payload.extend_from_slice(&0u64.to_le_bytes());
    payload.extend_from_slice(&match_id.to_le_bytes());
    payload.extend_from_slice(&encode_sockaddr_in(ip, port));

    // TCP Framing: [u16 length, u16 wire_flags = 0x0000]
    let mut frame = Vec::with_capacity(4 + payload.len());
    let payload_len = payload.len() as u16;
    frame.extend_from_slice(&payload_len.to_le_bytes()); // agyis: no-mutant wire framing
    frame.extend_from_slice(&0x0000u16.to_le_bytes()); // agyis: no-mutant wire framing
    frame.extend_from_slice(&payload); // agyis: no-mutant wire framing

    frame
}

/// Authentic Function ID for session termination / client logoff frame (0xe621824e).
/// Reverse engineered from `ShippingPC-ChaosGame.exe` (FUN_140d39e50 line 85).
/// When Gazebo is active (`FUN_140d38030()` != 0), dispatching this function invokes the virtual
/// logoff routine `(*param_1 + 0xe8)()`, terminating the client session and reverting to login screen.
pub const MCTS_FUNCTION_ID_TERMINATE_SESSION: u32 = 0xe621824e;

/// Backwards compatibility alias for `MCTS_FUNCTION_ID_TERMINATE_SESSION`.
pub const MCTS_FUNCTION_ID_MAP_TRANSITION: u32 = MCTS_FUNCTION_ID_TERMINATE_SESSION;

/// Authentic Function ID for match invitation wire frame (0x423b389a).
/// Dispatched at 0x140d39eb6 in `ShippingPC-ChaosGame.exe` to trigger `TgClient::OnMatchInvite`
/// and transition client queue state to `MQ_INVITED` (3).
pub const MCTS_FUNCTION_ID_MATCH_INVITATION: u32 = 0x423b389a;

/// Authentic Table Token for Invited Members (1619, 0x0653).
/// Reverse engineered from `MctsInterface.dll: FUN_1800ec640`.
pub const MCTS_TOKEN_INVITED_MEMBERS: u16 = 1619;

/// Authentic Token ID for Account ID (26, 0x001a).
/// Verified against `MctsInterface.dll` 3,731-field schema (`ACCOUNT_ID = 26`).
pub const MCTS_TOKEN_ACCOUNT_ID: u16 = 26;

/// Authentic Token ID for Player ID (11, 0x000b).
/// Reverse engineered from `MctsInterface.dll: FUN_1800ec640 / CMarshalEntry::GetField((CTgNetId*)&local_3a0)`.
pub const MCTS_TOKEN_PLAYER_ID: u16 = 11;

/// Builds an authentic live MCTS map transition / session termination wire frame (0xe621824e).
///
/// Confirmed via cleanroom decompilation of `ShippingPC-ChaosGame.exe` (FUN_140d39e50 and FUN_141576a00):
/// - In active Gazebo sessions, FUN_140d39e50 line 85 detects an active lobby and invokes `(*param_1 + 0xe8)()`,
///   triggering immediate client logoff and connection disconnect.
/// - In legacy standalone contexts without Gazebo, FUN_141576a00 logs `ReceiveChangeMap: mapGameId %d`
///   provided Token 1116 (`is_standalone`) is false (`0x00`).
///
/// Wire structure:
/// - Prefix: byte `0x00` (`this[0x30]`)
/// - Function ID: `0xe621824e` (`MCTS_FUNCTION_ID_TERMINATE_SESSION`, wire LE `[0x4e, 0x82, 0x21, 0xe6]`)
/// - CMarshalRow field count: 3 (1 bool field + 1 uint32 field + 1 uint64 field)
/// - Group 0x1000 (1-byte fields: 1 field):
///   - Header: `0x1001` (group 0x1000 | 1)
///   - Token 1116 (0x045c): is_standalone bool (0x01 u8 if standalone, 0x00 u8 otherwise)
/// - Group 0x3000 (4-byte fields: 1 field):
///   - Header: `0x3001` (group 0x3000 | 1)
///   - Token 682 (0x02aa): mapGameId (u32 little-endian)
/// - Group 0x4000 (8-byte fields: 1 field):
///   - Header: `0x4001` (group 0x4000 | 1)
///   - Token 685 (0x02ad): mapInstanceId (u64 little-endian)
/// - TCP Framing:
///   - Length: payload length (u16 little-endian)
///   - Wire flags: `0x0000` (u16 little-endian)
///   - Followed by payload bytes
pub fn create_mcts_map_transition_frame(
    map_game_id: u32,
    map_instance_id: u64,
    is_standalone: bool,
) -> Vec<u8> {
    let mut payload = Vec::with_capacity(32);
    payload.push(0x00); // this[0x30]
    payload.extend_from_slice(&MCTS_FUNCTION_ID_MAP_TRANSITION.to_le_bytes());

    // CMarshalRow: total fields = 3 (1 bool field + 1 dword field + 1 qword field)
    let total_fields: u16 = 3;
    payload.extend_from_slice(&total_fields.to_le_bytes());

    // Group 0x1000 (1-byte fields: 1 field)
    let grp1_hdr: u16 = 0x1000 | 1;
    payload.extend_from_slice(&grp1_hdr.to_le_bytes());
    payload.extend_from_slice(&1116u16.to_le_bytes()); // Token 1116 (0x045c): is_standalone
    payload.push(if is_standalone { 0x01 } else { 0x00 });

    // Group 0x3000 (4-byte fields: 1 field)
    let grp4_hdr: u16 = 0x3000 | 1;
    payload.extend_from_slice(&grp4_hdr.to_le_bytes());
    payload.extend_from_slice(&682u16.to_le_bytes()); // Token 682 (0x02aa): mapGameId
    payload.extend_from_slice(&map_game_id.to_le_bytes());

    // Group 0x4000 (8-byte fields: 1 field)
    let grp8_hdr: u16 = 0x4000 | 1;
    payload.extend_from_slice(&grp8_hdr.to_le_bytes());
    payload.extend_from_slice(&685u16.to_le_bytes()); // Token 685 (0x02ad): mapInstanceId
    payload.extend_from_slice(&map_instance_id.to_le_bytes());

    // TCP Framing: [u16 length, u16 wire_flags = 0x0000]
    let mut frame = Vec::with_capacity(4 + payload.len());
    let payload_len = payload.len() as u16;
    frame.extend_from_slice(&payload_len.to_le_bytes()); // agyis: no-mutant wire framing
    frame.extend_from_slice(&0x0000u16.to_le_bytes()); // agyis: no-mutant wire framing
    frame.extend_from_slice(&payload); // agyis: no-mutant wire framing

    frame
}

/// Builds an authentic live MCTS match invitation wire frame (0x423b389a) with Table 1619.
///
/// Matches reverse engineered `MctsInterface.dll: FUN_1800ec640` specification:
/// - Prefix: byte `0x00` (`this[0x30]`)
/// - Function ID: `0x423b389a` (`MCTS_FUNCTION_ID_MATCH_INVITATION`, wire LE `[0x9a, 0x38, 0x3b, 0x42]`)
/// - CMarshalRow field count: 5 (2 uint32 fields + 2 uint64 fields + 1 table)
/// - Group 0x3000 (4-byte fields: 2 fields):
///   - Header: `0x3002` (group 0x3000 | 2)
///   - Token 1342 (0x053e, MATCH_LOBBY_STATE) = 0u32
///   - Token 1690 (0x069a, LAUNCH_SECONDS) = timeout_seconds
/// - Group 0x4000 (8-byte fields: 2 fields):
///   - Header: `0x4002` (group 0x4000 | 2)
///   - Token 700 (0x02bc, MATCH_ID) = match_id
///   - Token 703 (0x02bf, MATCH_QUEUE_ID) = queue_id
/// - Group 0x6000 (Table field: 1 table):
///   - Header: `0x6001` (group 0x6000 | 1)
///   - Table Token: 1619 (0x0653, MCTS_TOKEN_INVITED_MEMBERS)
///   - Row count: 1u16
///   - Row total fields: 2u16
///   - Row Group 0x3000 (2 fields, hdr 0x3002):
///     - Token 11 (0x000b, MCTS_TOKEN_PLAYER_ID) = account_id
///     - Token 26 (0x001a, MCTS_TOKEN_ACCOUNT_ID) = account_id
/// - TCP Framing:
///   - Length: payload length (u16 little-endian)
///   - Wire flags: `0x0000` (u16 little-endian)
///   - Followed by payload bytes
pub fn create_mcts_match_invitation_frame(
    queue_id: u64,
    match_id: u64,
    timeout_seconds: u32,
    account_id: u32,
) -> Vec<u8> {
    let mut payload = Vec::with_capacity(64);
    payload.push(0x00); // this[0x30]
    payload.extend_from_slice(&MCTS_FUNCTION_ID_MATCH_INVITATION.to_le_bytes());

    // CMarshalRow: total fields = 5 (2 dwords + 2 qwords + 1 table)
    let total_fields: u16 = 5;
    payload.extend_from_slice(&total_fields.to_le_bytes());

    // Group 0x3000 (4-byte fields: 2 fields)
    let grp4_hdr: u16 = 0x3000 | 2;
    payload.extend_from_slice(&grp4_hdr.to_le_bytes());
    payload.extend_from_slice(&1342u16.to_le_bytes()); // Token 1342: MATCH_LOBBY_STATE
    payload.extend_from_slice(&1690u16.to_le_bytes()); // Token 1690: LAUNCH_SECONDS
    payload.extend_from_slice(&0u32.to_le_bytes()); // MATCH_LOBBY_STATE = 0
    payload.extend_from_slice(&timeout_seconds.to_le_bytes());

    // Group 0x4000 (8-byte fields: 2 fields)
    let grp8_hdr: u16 = 0x4000 | 2;
    payload.extend_from_slice(&grp8_hdr.to_le_bytes());
    payload.extend_from_slice(&700u16.to_le_bytes()); // Token 700: MATCH_ID
    payload.extend_from_slice(&703u16.to_le_bytes()); // Token 703: MATCH_QUEUE_ID
    payload.extend_from_slice(&match_id.to_le_bytes());
    payload.extend_from_slice(&queue_id.to_le_bytes());

    // Group 0x6000 (Table field: 1 table)
    let grp_table_hdr: u16 = 0x6001;
    payload.extend_from_slice(&grp_table_hdr.to_le_bytes());
    payload.extend_from_slice(&MCTS_TOKEN_INVITED_MEMBERS.to_le_bytes()); // Table 1619: MCTS_TOKEN_INVITED_MEMBERS

    // CMarshalRowSet: row count = 1
    let row_count: u16 = 1;
    payload.extend_from_slice(&row_count.to_le_bytes());

    // Row 0: CMarshalRow with 2 fields
    let row_fields: u16 = 2;
    payload.extend_from_slice(&row_fields.to_le_bytes());

    // Row Group 0x3000 (4-byte fields: 2 fields)
    let row_grp4_hdr: u16 = 0x3000 | 2;
    payload.extend_from_slice(&row_grp4_hdr.to_le_bytes());
    payload.extend_from_slice(&MCTS_TOKEN_PLAYER_ID.to_le_bytes()); // Token 11: MCTS_TOKEN_PLAYER_ID
    payload.extend_from_slice(&MCTS_TOKEN_ACCOUNT_ID.to_le_bytes()); // Token 26: MCTS_TOKEN_ACCOUNT_ID
    payload.extend_from_slice(&account_id.to_le_bytes());
    payload.extend_from_slice(&account_id.to_le_bytes());

    // TCP Framing: [u16 length, u16 wire_flags = 0x0000]
    let mut frame = Vec::with_capacity(4 + payload.len());
    let payload_len = payload.len() as u16;
    frame.extend_from_slice(&payload_len.to_le_bytes()); // agyis: no-mutant wire framing
    frame.extend_from_slice(&0x0000u16.to_le_bytes()); // agyis: no-mutant wire framing
    frame.extend_from_slice(&payload); // agyis: no-mutant wire framing

    frame
}

/// Authentic Function ID for `CMctsNetwork::CHAMPION_ROSTER` (0xdb15d3d7).
/// Reverse engineered from `ShippingPC-ChaosGame.exe` (`FUN_1414e9d60` and `FUN_1414f5980`).
/// Contains Table 249 (0x00f9) rowset with Token 122 (0x007a, CHAMPION_ID).
pub const MCTS_FUNCTION_ID_CHAMPION_ROSTER: u32 = 0xdb15d3d7;

/// Builds an authentic live MCTS `Champion Roster` wire frame for `CMctsNetwork`.
///
/// Matches reverse engineered `CMarshalRow::Store` and `CMarshalRowSet::Store` specification:
/// - Prefix: byte `0x00` (`this[0x30]`)
/// - Function ID: `0xdb15d3d7` (`MCTS_FUNCTION_ID_CHAMPION_ROSTER`) in little-endian u32
/// - CMarshalRow field count: 1 (1 table field)
/// - Group 0x6001 (Table / Rowset fields):
///   - Header: `0x6001`
///   - Table ID: 249 (`0x00f9`)
///   - Row count: `champions.len() as u16`
///   - Each row:
///     - Field count: 1 (`1u16`)
///     - Group 0x3001 (`0x3000 | 1`)
///     - Token 122 (`0x007a`, CHAMPION_ID)
///     - Value: `champion_id` as u32 little-endian
/// - TCP Framing:
///   - Length: payload length (u16 little-endian)
///   - Wire flags: `0x0000` (u16 little-endian)
///   - Followed by payload bytes
pub fn create_mcts_champion_roster_frame(champions: &[u32]) -> Vec<u8> {
    let mut payload = Vec::with_capacity(16 + champions.len() * 10);
    payload.push(0x00); // this[0x30]
    payload.extend_from_slice(&MCTS_FUNCTION_ID_CHAMPION_ROSTER.to_le_bytes());

    // CMarshalRow: total fields = 1 (1 table/rowset field)
    let total_fields: u16 = 1;
    payload.extend_from_slice(&total_fields.to_le_bytes());

    // Group 0x6000 (Table field: 1 table)
    let grp_table_hdr: u16 = 0x6001;
    payload.extend_from_slice(&grp_table_hdr.to_le_bytes());
    payload.extend_from_slice(&249u16.to_le_bytes()); // Table 249 (0x00f9)

    // CMarshalRowSet: row count
    let row_count = champions.len() as u16;
    payload.extend_from_slice(&row_count.to_le_bytes());

    // Rows: each row contains Token 122 (CHAMPION_ID as u32)
    for &champ_id in champions {
        // CMarshalRow inside rowset: 1 field
        payload.extend_from_slice(&1u16.to_le_bytes()); // field count = 1

        // Group 0x3000 (4-byte fields: 1 field)
        let grp4_hdr: u16 = 0x3000 | 1;
        payload.extend_from_slice(&grp4_hdr.to_le_bytes());
        payload.extend_from_slice(&122u16.to_le_bytes()); // Token 122: CHAMPION_ID
        payload.extend_from_slice(&champ_id.to_le_bytes()); // Value: u32
    }

    // TCP Framing: [u16 length, u16 wire_flags = 0x0000]
    let mut frame = Vec::with_capacity(4 + payload.len());
    let payload_len = payload.len() as u16;
    frame.extend_from_slice(&payload_len.to_le_bytes()); // agyis: no-mutant wire framing
    frame.extend_from_slice(&0x0000u16.to_le_bytes()); // agyis: no-mutant wire framing
    frame.extend_from_slice(&payload); // agyis: no-mutant wire framing

    frame
}

/// Authentic Function ID for `CMctsNetwork::MATCH_STATUS` (0x392dcda5).
/// Reverse engineered from `MctsInterface.dll` / client dispatch tables (Token OBL-MCTS-003, CLEANROOM-INV-007).
pub const MCTS_FUNCTION_ID_MATCH_STATUS: u32 = 0x392dcda5;

/// Backwards compatibility alias for `MCTS_FUNCTION_ID_MATCH_STATUS`.
pub const MCTS_FUNCTION_ID_ON_MATCH_STATUS: u32 = MCTS_FUNCTION_ID_MATCH_STATUS;

/// Builds an authentic live MCTS `MATCH_STATUS` wire frame for `CMctsNetwork`.
///
/// Matches reverse engineered `CMctsMatchMaking::OnMatchStatus` and `CMarshalRow::Store` specification:
/// - Prefix: byte `0x00` (`this[0x30]`)
/// - Function ID: `0x392dcda5` (`MCTS_FUNCTION_ID_MATCH_STATUS`) in little-endian u32
/// - CMarshalRow field count: 7 (5 uint32 fields in Group 0x3000 + 2 uint64 fields in Group 0x4000)
/// - Group 0x3000 (4-byte fields):
///   - Header: `0x3005` (group 0x3000 | 5)
///   - Token 1342 (u16): match_lobby_state
///   - Token 1690 (u16): launch_seconds
///   - Token 1344 (u16): player_lobby_state
///   - Token 2191 (u16): player_queue_state
///   - Token 1053 (u16): status_code / queue_state (`player_queue_state`)
///   - Values: match_lobby_state, launch_seconds, player_lobby_state, player_queue_state, player_queue_state
/// - Group 0x4000 (8-byte fields):
///   - Header: `0x4002` (group 0x4000 | 2)
///   - Token 700 (u16): match_id
///   - Token 703 (u16): queue_id
///   - Values: match_id, queue_id
/// - TCP Framing:
///   - Length: payload length (u16 little-endian)
///   - Wire flags: `0x0000` (u16 little-endian)
///   - Followed by payload bytes
pub fn create_mcts_match_status_frame(
    queue_id: u64,
    match_id: u64,
    match_lobby_state: u32,
    launch_seconds: u32,
    player_lobby_state: u32,
    player_queue_state: u32,
) -> Vec<u8> {
    let mut payload = Vec::with_capacity(64);
    payload.push(0x00); // this[0x30]
    payload.extend_from_slice(&MCTS_FUNCTION_ID_MATCH_STATUS.to_le_bytes());

    // CMarshalRow: total fields = 7 (5 dwords in 0x3000 + 2 qwords in 0x4000)
    let total_fields: u16 = 7;
    payload.extend_from_slice(&total_fields.to_le_bytes());

    // Group 0x3000 (4-byte fields: 5 fields)
    let grp4_hdr: u16 = 0x3000 | 5;
    payload.extend_from_slice(&grp4_hdr.to_le_bytes());
    payload.extend_from_slice(&1342u16.to_le_bytes()); // Token 1342: MATCH_LOBBY_STATE
    payload.extend_from_slice(&1690u16.to_le_bytes()); // Token 1690: LAUNCH_SECONDS
    payload.extend_from_slice(&1344u16.to_le_bytes()); // Token 1344: PLAYER_LOBBY_STATE
    payload.extend_from_slice(&2191u16.to_le_bytes()); // Token 2191: PLAYER_QUEUE_STATE
    payload.extend_from_slice(&MCTS_TOKEN_STATUS_CODE.to_le_bytes()); // Token 1053: STATUS_CODE

    payload.extend_from_slice(&match_lobby_state.to_le_bytes());
    payload.extend_from_slice(&launch_seconds.to_le_bytes());
    payload.extend_from_slice(&player_lobby_state.to_le_bytes());
    payload.extend_from_slice(&player_queue_state.to_le_bytes());
    payload.extend_from_slice(&player_queue_state.to_le_bytes());

    // Group 0x4000 (8-byte fields: 2 fields)
    let grp8_hdr: u16 = 0x4000 | 2;
    payload.extend_from_slice(&grp8_hdr.to_le_bytes());
    payload.extend_from_slice(&700u16.to_le_bytes()); // Token 700: MATCH_ID
    payload.extend_from_slice(&703u16.to_le_bytes()); // Token 703: MATCH_QUEUE_ID

    payload.extend_from_slice(&match_id.to_le_bytes());
    payload.extend_from_slice(&queue_id.to_le_bytes());

    // TCP Framing: [u16 length, u16 wire_flags = 0x0000]
    let mut frame = Vec::with_capacity(4 + payload.len());
    let payload_len = payload.len() as u16;
    frame.extend_from_slice(&payload_len.to_le_bytes()); // agyis: no-mutant wire framing
    frame.extend_from_slice(&0x0000u16.to_le_bytes()); // agyis: no-mutant wire framing
    frame.extend_from_slice(&payload); // agyis: no-mutant wire framing

    frame
}

/// Authentic Function ID for `QUERY_SERVERS` / `SERVER_LIST_RESPONSE` (0xaf434825).
/// Reverse engineered from `MctsInterface.dll: FUN_1800f41f0` and `FUN_1800f3a00`.
pub const MCTS_FUNCTION_ID_QUERY_SERVERS: u32 = 0xaf434825;

/// Authentic Token ID for Queue List Category (550).
pub const MCTS_TOKEN_QUEUE_CATEGORY: u16 = 550;

/// Authentic Function ID for `CMctsNetwork::QUEUE_STATUS` / `SERVER_STATUS` (0x2cdbafe1).
/// Reverse engineered from `MctsInterface.dll` / client dispatch tables (Token OBL-MCTS-006, CLEANROOM-INV-007).
/// Wire LE bytes: `[0xe1, 0xaf, 0xdb, 0x2c]`.
pub const MCTS_FUNCTION_ID_QUEUE_STATUS: u32 = 0x2cdbafe1;

/// Authentic Token ID for `DATA_SET_MEMBERS` (312).
/// Reverse engineered from `MctsInterface.dll` / `ShippingPC-ChaosGame.exe` (`FUN_1414df220`, `FUN_1414e8610`).
pub const MCTS_TOKEN_MEMBERS: u16 = 312;

/// Authentic Token ID for `MFIELD_QUEUE_STATUS` table (242).
pub const MCTS_TOKEN_QUEUE_STATUS: u16 = 242;

/// Authentic Token ID for `MFIELD_QUEUE_STATE` (1646 / 0x066e, INT32).
/// Populates `[CMctsQueue + 0x1d8]` and drives `UTgMatchLobby.QueueState` to 7 (MQ_LAUNCHING).
pub const MCTS_TOKEN_QUEUE_STATE: u16 = 1646;

/// Authentic Token ID for `MFIELD_QUEUE_ACTIVE` (36 / 0x0024, BOOL).
/// Populates `[CMctsQueue + 0x1b8]` active status flag.
pub const MCTS_TOKEN_QUEUE_ACTIVE: u16 = 36;

/// Authentic Token ID for `MFIELD_TIMESTAMP` / launch seconds (912).
pub const MCTS_TOKEN_TIMESTAMP: u16 = 912;

/// Canonical MCTS Token definitions grounded in `s_pFields` engine dictionary (3731 entries).
pub const MCTS_TOKEN_BOT_ID: u16 = 122;
pub const MCTS_TOKEN_CHAMPION_ROSTER: u16 = 249;
/// Token 588 (0x024c): HOST_NET_ADDR (Group 0x4000 8-byte sockaddr_in)
pub const MCTS_TOKEN_MAP_HOST_NET_ADDR: u16 = 588;
pub const MCTS_TOKEN_MAP_GAME_ID: u16 = 682;
pub const MCTS_TOKEN_MAP_INSTANCE_ID: u16 = 685;
pub const MCTS_TOKEN_MATCH_ID: u16 = 700;
pub const MCTS_TOKEN_MATCH_QUEUE_ID: u16 = 703;
pub const MCTS_TOKEN_PROFILE_ID: u16 = 855;
/// Token 1092 (0x0444): TASK_FORCE (Group 0x3000 int32, Type 5)
pub const MCTS_TOKEN_TASK_FORCE: u16 = 1092;
pub const MCTS_TOKEN_MATCH_LOBBY_STATE: u16 = 1342;
pub const MCTS_TOKEN_PLAYER_LOBBY_STATE: u16 = 1344;
pub const MCTS_TOKEN_COMPEL_FLAG: u16 = 1536;
/// Token 1583 (0x062f): DATA_SET_MATCH_COMPOSITION (Group 0x6000 RowSet, Type 13)
pub const MCTS_TOKEN_MATCH_COMPOSITION: u16 = 1583;
pub const MCTS_TOKEN_LAUNCH_SECONDS: u16 = 1690;
pub const MCTS_TOKEN_INVITE_PRIVILEGES: u16 = 2143;
pub const MCTS_TOKEN_POSITION: u16 = 838;
pub const MCTS_TOKEN_PLAYER_QUEUE_STATE: u16 = 2191;
/// Token 2287 (0x08ef): PORTAL_SESSION_ID (Group 0xa000 String, Type 12)
pub const MCTS_TOKEN_PORTAL_SESSION_ID: u16 = 2287;

/// Authentic Token ID for Status Code / Queue State (1053).
/// Reverse engineered from `ShippingPC-ChaosGame.exe` (`FUN_1400c87f0: 1400c88c6`).
/// When present in MATCH_STATUS, writes directly to `ActiveMatchLobby + 0x1d8` (offset 0xc0 of sub-object 0x118).
pub const MCTS_TOKEN_STATUS_CODE: u16 = 1053;

/// Preserved Bot Template ID (`2285`) emitted in live shooting range MCTS gateway frames.
///
/// NOTE: `2285` collides with retail `VIKTOR_BOT_ID` (`TgPawn_Viktor = 2285`); canonical
/// retail Fernando is `FERNANDO_BOT_ID = 2071` (`CAP-04` Frame 714). Retained verbatim here
/// for existing wire-byte parity pending live Wave 2/3 flight testing against retail `2071`.
pub const BOT_ID_FERNANDO: u32 = immortal_core::LEGACY_GATEWAY_FERNANDO_BOT_ID;

/// Authentic Bot Template ID for Viktor in live shooting range sessions (`2285`).
pub const BOT_ID_VIKTOR: u32 = immortal_core::VIKTOR_BOT_ID;

pub use immortal_core::{FERNANDO_BOT_ID, LEGACY_GATEWAY_FERNANDO_BOT_ID, VIKTOR_BOT_ID};

/// Builds an authentic live MCTS `QUEUE_STATUS` / `SERVER_STATUS` wire frame (0x2cdbafe1)
/// containing Table 242 (`MFIELD_QUEUE_STATUS`).
///
/// Matches reverse engineered `CMarshalRow::Store` and `CMarshalRowSet::Store` specification:
/// - Prefix: byte `0x00` (`this[0x30]`)
/// - Function ID: `0x2cdbafe1` (`MCTS_FUNCTION_ID_QUEUE_STATUS`) in little-endian u32
/// - CMarshalRow field count: 1 (1 table field)
/// - Group 0x6001 (Table / Rowset fields):
///   - Header: `0x6001` (group 0x6000 | 1)
///   - Table Token: 242 (`MCTS_TOKEN_QUEUE_STATUS`)
///   - Row count: 1u16 (little-endian)
///   - Row 0 field count: 3u16 (little-endian)
///   - Group 0x3002 (4-byte fields: 2 fields):
///     - Token: 36 (`MCTS_TOKEN_QUEUE_ACTIVE`)
///     - Token: 1646 (`MCTS_TOKEN_QUEUE_STATE`)
///     - Value: `1u32` (active flag)
///     - Value: `queue_state` (u32 little-endian)
///   - Group 0x4001 (8-byte fields: 1 field):
///     - Token: 703 (`MCTS_TOKEN_MATCH_QUEUE_ID`)
///     - Value: `queue_id` (u64 little-endian)
/// - TCP Framing:
///   - Length: payload length (u16 little-endian)
///   - Wire flags: `0x0000` (u16 little-endian)
///   - Followed by payload bytes
pub fn create_mcts_queue_status_frame(queue_id: u64, queue_state: u32, timestamp: u32) -> Vec<u8> {
    let _ = timestamp;
    let mut payload = Vec::with_capacity(48);
    payload.push(0x00); // this[0x30]
    payload.extend_from_slice(&MCTS_FUNCTION_ID_QUEUE_STATUS.to_le_bytes());

    // CMarshalRow: 1 table field (Table 242)
    let total_fields: u16 = 1;
    payload.extend_from_slice(&total_fields.to_le_bytes());

    // Table Header: Group 0x6000 | count 1 -> 0x6001
    let grp_tbl_hdr: u16 = 0x6001;
    payload.extend_from_slice(&grp_tbl_hdr.to_le_bytes());
    payload.extend_from_slice(&MCTS_TOKEN_QUEUE_STATUS.to_le_bytes()); // Token 242

    // Table contents: 1 row (u16)
    payload.extend_from_slice(&1u16.to_le_bytes()); // row_count = 1

    // Row 0 fields: 3 fields (2 dwords + 1 qword)
    let row_fields: u16 = 3;
    payload.extend_from_slice(&row_fields.to_le_bytes());

    // Group 0x3000 (4-byte fields: 2 fields)
    let grp4_hdr: u16 = 0x3002;
    payload.extend_from_slice(&grp4_hdr.to_le_bytes());
    payload.extend_from_slice(&MCTS_TOKEN_QUEUE_ACTIVE.to_le_bytes()); // Token 36
    payload.extend_from_slice(&MCTS_TOKEN_QUEUE_STATE.to_le_bytes()); // Token 1646
    payload.extend_from_slice(&1u32.to_le_bytes()); // Active flag = 1
    payload.extend_from_slice(&queue_state.to_le_bytes());

    // Group 0x4000 (8-byte fields: 1 field)
    let grp8_hdr: u16 = 0x4001;
    payload.extend_from_slice(&grp8_hdr.to_le_bytes());
    payload.extend_from_slice(&MCTS_TOKEN_MATCH_QUEUE_ID.to_le_bytes()); // Token 703
    payload.extend_from_slice(&queue_id.to_le_bytes());

    // TCP Framing: [u16 length, u16 wire_flags = 0x0000]
    let mut frame = Vec::with_capacity(4 + payload.len());
    let payload_len = payload.len() as u16;
    frame.extend_from_slice(&payload_len.to_le_bytes()); // agyis: no-mutant wire framing
    frame.extend_from_slice(&0x0000u16.to_le_bytes()); // agyis: no-mutant wire framing
    frame.extend_from_slice(&payload); // agyis: no-mutant wire framing

    frame
}

/// Builds an authentic live MCTS Queue Definition frame (0xaf434825)
/// that populates `std::map<uint32_t, CMctsQueue*>` in `MctsInterface.dll`.
///
/// Matches reverse engineered `CMctsMatchMaking::OnQueryServers` (`FUN_1800f41f0`):
/// - Prefix: byte `0x00` (`this[0x30]`)
/// - Function ID: `0xaf434825` (`MCTS_FUNCTION_ID_QUERY_SERVERS`) in little-endian u32
/// - CMarshalRow field count: 3 (1 uint32 field + 2 table fields)
/// - Group 0x3001 (4-byte fields: 1 field):
///   - Token: 550 (`MCTS_TOKEN_QUEUE_CATEGORY`)
///   - Value: `1u32` (Category 1)
/// - Group 0x6002 (Table / Rowset fields: 2 tables):
///   - Table 1: Token 1619 (`MCTS_TOKEN_INVITED_MEMBERS`)
///     - Row count: 1u16
///     - Row 0 field count: 1u16
///     - Group 0x3001 (4-byte fields: 1 field):
///       - Token: 682 (`MCTS_TOKEN_MAP_GAME_ID`), Value: `map_game_id` (e.g. 1615)
///   - Table 2: Token 242 (`MCTS_TOKEN_QUEUE_STATUS`)
///     - Row count: 1u16
///     - Row 0 field count: 3u16 (2 uint32 + 1 uint64)
///     - Group 0x3002 (4-byte fields: 2 fields):
///       - Token: 36 (`MCTS_TOKEN_QUEUE_ACTIVE`), Value: `1u32` (active flag)
///       - Token: 1646 (`MCTS_TOKEN_QUEUE_STATE`), Value: `queue_state` (e.g. 0 for MQ_NONE initial, 7 for MQ_LAUNCHING)
///     - Group 0x4001 (8-byte fields: 1 field):
///       - Token: 703 (`MCTS_TOKEN_MATCH_QUEUE_ID`), Value: `queue_id` (e.g. 434)
/// - TCP Framing:
///   - Length: payload length (u16 little-endian)
///   - Wire flags: `0x0000` (u16 little-endian)
///   - Followed by payload bytes
pub fn create_mcts_queue_definition_frame(
    queue_id: u64,
    map_game_id: u32,
    queue_state: u32,
) -> Vec<u8> {
    let mut payload = Vec::with_capacity(72);
    payload.push(0x00); // this[0x30] // agyis: no-mutant byte 0 prefix
    payload.extend_from_slice(&MCTS_FUNCTION_ID_QUERY_SERVERS.to_le_bytes()); // agyis: no-mutant function id

    // CMarshalRow: 3 fields (Token 550 in 0x3000 + 2 tables in 0x6000)
    let total_fields: u16 = 3;
    payload.extend_from_slice(&total_fields.to_le_bytes()); // agyis: no-mutant field count

    // Group 0x3000 (1 field: Token 550 = 1)
    payload.extend_from_slice(&0x3001u16.to_le_bytes()); // agyis: no-mutant group header
    payload.extend_from_slice(&MCTS_TOKEN_QUEUE_CATEGORY.to_le_bytes()); // agyis: no-mutant token 550
    payload.extend_from_slice(&1u32.to_le_bytes()); // agyis: no-mutant category value

    // Group 0x6000 (2 tables: Table 1619 + Table 242)
    payload.extend_from_slice(&0x6002u16.to_le_bytes()); // agyis: no-mutant table group header

    // Table 1: Token 1619 (MCTS_TOKEN_INVITED_MEMBERS)
    payload.extend_from_slice(&MCTS_TOKEN_INVITED_MEMBERS.to_le_bytes()); // Table 1619 // agyis: no-mutant token 1619
    payload.extend_from_slice(&1u16.to_le_bytes()); // agyis: no-mutant row count
    let row0_fields: u16 = 1;
    payload.extend_from_slice(&row0_fields.to_le_bytes()); // agyis: no-mutant row field count
    payload.extend_from_slice(&0x3001u16.to_le_bytes()); // agyis: no-mutant row group 0x3001
    payload.extend_from_slice(&MCTS_TOKEN_MAP_GAME_ID.to_le_bytes()); // agyis: no-mutant token 682
    payload.extend_from_slice(&map_game_id.to_le_bytes()); // agyis: no-mutant map game id

    // Table 2: Token 242 (MCTS_TOKEN_QUEUE_STATUS)
    payload.extend_from_slice(&MCTS_TOKEN_QUEUE_STATUS.to_le_bytes()); // Table 242 // agyis: no-mutant token 242
    payload.extend_from_slice(&1u16.to_le_bytes()); // agyis: no-mutant row count
    let row1_fields: u16 = 3;
    payload.extend_from_slice(&row1_fields.to_le_bytes()); // agyis: no-mutant row field count
    payload.extend_from_slice(&0x3002u16.to_le_bytes()); // agyis: no-mutant row group 0x3002
    payload.extend_from_slice(&MCTS_TOKEN_QUEUE_ACTIVE.to_le_bytes()); // agyis: no-mutant token 36
    payload.extend_from_slice(&MCTS_TOKEN_QUEUE_STATE.to_le_bytes()); // agyis: no-mutant token 1646
    payload.extend_from_slice(&1u32.to_le_bytes()); // Active flag 1 // agyis: no-mutant queue active
    payload.extend_from_slice(&queue_state.to_le_bytes()); // State // agyis: no-mutant queue state
    payload.extend_from_slice(&0x4001u16.to_le_bytes()); // agyis: no-mutant row group 0x4001
    payload.extend_from_slice(&MCTS_TOKEN_MATCH_QUEUE_ID.to_le_bytes()); // agyis: no-mutant token 703
    payload.extend_from_slice(&queue_id.to_le_bytes()); // agyis: no-mutant queue id

    // TCP Framing: [u16 length, u16 wire_flags = 0x0000]
    let mut frame = Vec::with_capacity(4 + payload.len());
    let payload_len = payload.len() as u16;
    frame.extend_from_slice(&payload_len.to_le_bytes()); // agyis: no-mutant wire framing
    frame.extend_from_slice(&0x0000u16.to_le_bytes()); // agyis: no-mutant wire framing
    frame.extend_from_slice(&payload); // agyis: no-mutant wire framing

    frame
}

/// Builds an authentic live MCTS `MATCH_STATUS` wire frame including Table 312 (`DATA_SET_MEMBERS`).
///
/// Matches reverse engineered `CMarshalRow::Store` and `CMarshalRowSet::Store` specification:
/// - Prefix: byte `0x00` (`this[0x30]`)
/// - Function ID: `0x392dcda5` (`MCTS_FUNCTION_ID_MATCH_STATUS`) in little-endian u32
/// - CMarshalRow field count: 8 (5 uint32 fields in Group 0x3000 + 2 uint64 fields in Group 0x4000 + 1 table in Group 0x6000)
/// - Group 0x3000 (4-byte fields):
///   - Header: `0x3005` (group 0x3000 | 5)
///   - Token 1342 (u16): match_lobby_state
///   - Token 1690 (u16): launch_seconds
///   - Token 1344 (u16): player_lobby_state
///   - Token 2191 (u16): player_queue_state
///   - Token 1053 (u16): status_code / queue_state (`player_queue_state`)
///   - Values: match_lobby_state, launch_seconds, player_lobby_state, player_queue_state, player_queue_state
/// - Group 0x4000 (8-byte fields):
///   - Header: `0x4002` (group 0x4000 | 2)
///   - Token 700 (u16): match_id
///   - Token 703 (u16): queue_id
///   - Values: match_id, queue_id
/// - Group 0x6000 (Table / Rowset fields):
///   - Header: `0x6001` (group 0x6000 | 1)
///   - Table Token: 312 (`MCTS_TOKEN_MEMBERS`)
///     - Row count: 1 (u16)
///     - Row 0 (CMarshalRow):
///       - Field count: 6 (u16)
///       - Group 0x1000 (1-byte fields):
///         - Header: `0x1001` (group 0x1000 | 1)
///         - Token 2143 (u16): bool false (0x00 u8)
///       - Group 0x3000 (4-byte fields):
///         - Header: `0x3004` (group 0x3000 | 4)
///         - Token 122 (u16): BOT_ID / CHAMPION_ID (`bot_id`)
///         - Token 838 (u16): POSITION (`0u32` = friendly slot 0)
///         - Token 855 (u16): PROFILE_ID (`account_id as u32`)
///         - Token 1344 (u16): PLAYER_LOBBY_STATE (`player_lobby_state`)
///         - Values: `bot_id`, `0u32`, `(account_id as u32)`, `player_lobby_state`
///       - Group 0x4000 (8-byte fields):
///         - Header: `0x4001` (group 0x4000 | 1)
///         - Token 11 (u16): PLAYER_ID (`account_id`)
///         - Value: `account_id` (u64 little-endian)
/// - TCP Framing:
///   - Length: payload length (u16 little-endian)
///   - Wire flags: `0x0000` (u16 little-endian)
///   - Followed by payload bytes
#[allow(clippy::too_many_arguments)]
pub fn create_mcts_match_status_with_members_frame(
    queue_id: u64,
    match_id: u64,
    match_lobby_state: u32,
    launch_seconds: u32,
    player_lobby_state: u32,
    player_queue_state: u32,
    account_id: u64,
    bot_id: u32,
) -> Vec<u8> {
    let mut payload = Vec::with_capacity(128);
    payload.push(0x00); // this[0x30]
    payload.extend_from_slice(&MCTS_FUNCTION_ID_MATCH_STATUS.to_le_bytes());

    // CMarshalRow: total fields = 8 (5 dwords in 0x3000 + 2 qwords in 0x4000 + 1 table in 0x6000)
    let total_fields: u16 = 8;
    payload.extend_from_slice(&total_fields.to_le_bytes());

    // Group 0x3000 (4-byte fields: 5 fields)
    let grp4_hdr: u16 = 0x3000 | 5;
    payload.extend_from_slice(&grp4_hdr.to_le_bytes());
    payload.extend_from_slice(&1342u16.to_le_bytes()); // Token 1342: MATCH_LOBBY_STATE
    payload.extend_from_slice(&1690u16.to_le_bytes()); // Token 1690: LAUNCH_SECONDS
    payload.extend_from_slice(&1344u16.to_le_bytes()); // Token 1344: PLAYER_LOBBY_STATE
    payload.extend_from_slice(&2191u16.to_le_bytes()); // Token 2191: PLAYER_QUEUE_STATE
    payload.extend_from_slice(&MCTS_TOKEN_STATUS_CODE.to_le_bytes()); // Token 1053: STATUS_CODE

    payload.extend_from_slice(&match_lobby_state.to_le_bytes());
    payload.extend_from_slice(&launch_seconds.to_le_bytes());
    payload.extend_from_slice(&player_lobby_state.to_le_bytes());
    payload.extend_from_slice(&player_queue_state.to_le_bytes());
    payload.extend_from_slice(&player_queue_state.to_le_bytes());

    // Group 0x4000 (8-byte fields: 2 fields)
    let grp8_hdr: u16 = 0x4000 | 2;
    payload.extend_from_slice(&grp8_hdr.to_le_bytes());
    payload.extend_from_slice(&700u16.to_le_bytes()); // Token 700: MATCH_ID
    payload.extend_from_slice(&703u16.to_le_bytes()); // Token 703: MATCH_QUEUE_ID

    payload.extend_from_slice(&match_id.to_le_bytes());
    payload.extend_from_slice(&queue_id.to_le_bytes());

    // Group 0x6000 (Table field: 1 table - Table 312 DATA_SET_MEMBERS)
    let grp_table_hdr: u16 = 0x6001;
    payload.extend_from_slice(&grp_table_hdr.to_le_bytes());

    // Table 312: DATA_SET_MEMBERS
    payload.extend_from_slice(&MCTS_TOKEN_MEMBERS.to_le_bytes()); // Table 312: DATA_SET_MEMBERS

    // CMarshalRowSet: row count = 1
    let row_count: u16 = 1;
    payload.extend_from_slice(&row_count.to_le_bytes());

    // Row 0: CMarshalRow with 6 fields (1 bool + 4 dwords + 1 qword)
    let row_fields: u16 = 6;
    payload.extend_from_slice(&row_fields.to_le_bytes());

    // Row Group 0x1000 (1-byte fields: 1 field)
    let row_grp1_hdr: u16 = 0x1000 | 1;
    payload.extend_from_slice(&row_grp1_hdr.to_le_bytes());
    payload.extend_from_slice(&2143u16.to_le_bytes()); // Token 2143: bool false (bIsBot = false)
    payload.push(0x00);

    // Row Group 0x3000 (4-byte fields: 4 fields)
    let row_grp4_hdr: u16 = 0x3000 | 4;
    payload.extend_from_slice(&row_grp4_hdr.to_le_bytes());
    payload.extend_from_slice(&MCTS_TOKEN_BOT_ID.to_le_bytes()); // Token 122: BOT_ID / CHAMPION_ID
    payload.extend_from_slice(&MCTS_TOKEN_POSITION.to_le_bytes()); // Token 838: POSITION
    payload.extend_from_slice(&MCTS_TOKEN_PROFILE_ID.to_le_bytes()); // Token 855: PROFILE_ID
    payload.extend_from_slice(&MCTS_TOKEN_PLAYER_LOBBY_STATE.to_le_bytes()); // Token 1344: PLAYER_LOBBY_STATE

    payload.extend_from_slice(&bot_id.to_le_bytes());
    payload.extend_from_slice(&0u32.to_le_bytes()); // Position 0 = Friendly slot 0
    payload.extend_from_slice(&(account_id as u32).to_le_bytes());
    payload.extend_from_slice(&player_lobby_state.to_le_bytes());

    // Row Group 0x4000 (8-byte fields: 1 field)
    let row_grp8_hdr: u16 = 0x4000 | 1;
    payload.extend_from_slice(&row_grp8_hdr.to_le_bytes());
    payload.extend_from_slice(&11u16.to_le_bytes()); // Token 11: PLAYER_ID (int64 scalar, Type 9)
    payload.extend_from_slice(&account_id.to_le_bytes());

    // TCP Framing: [u16 length, u16 wire_flags = 0x0000]
    let mut frame = Vec::with_capacity(4 + payload.len());
    let payload_len = payload.len() as u16;
    frame.extend_from_slice(&payload_len.to_le_bytes()); // agyis: no-mutant wire framing
    frame.extend_from_slice(&0x0000u16.to_le_bytes()); // agyis: no-mutant wire framing
    frame.extend_from_slice(&payload); // agyis: no-mutant wire framing

    frame
}

/// Dedicated builder alias for authentic live MCTS `MATCH_STATUS` with QueueStatus and Members tables.
#[allow(clippy::too_many_arguments)]
pub fn create_mcts_match_status_with_queue_and_members_frame(
    queue_id: u64,
    match_id: u64,
    match_lobby_state: u32,
    launch_seconds: u32,
    player_lobby_state: u32,
    player_queue_state: u32,
    account_id: u64,
    bot_id: u32,
) -> Vec<u8> {
    create_mcts_match_status_with_members_frame(
        queue_id,
        match_id,
        match_lobby_state,
        launch_seconds,
        player_lobby_state,
        player_queue_state,
        account_id,
        bot_id,
    )
}

/// Authentic Function ID for Map Instance Assignment / Match Composition & ChangeMap ingress (`0x15c61937`).
/// Wire LE bytes: `[0x37, 0x19, 0xc6, 0x15]`.
/// Populates the client map instance state (`HOST_NET_ADDR`, `MAP_GAME_ID`, `MAP_INSTANCE_ID`),
/// caches `DATA_SET_MATCH_COMPOSITION` (Table 1583) and `PORTAL_SESSION_ID` (Token 2287),
/// and triggers map travel (`ReceiveChangeMap`).
pub const MCTS_FUNCTION_ID_MAP_INSTANCE_ASSIGNED: u32 = 0x15c61937;

/// Builds an authentic live MCTS Map Instance Assignment / Match Composition wire frame (`0x15c61937`).
///
/// Omits travel bail-out/override tokens (`1116`, `2838`, `2637`) so the client caches match
/// composition and initiates travel to the assigned dedicated instance server (`127.0.0.1:7777`):
/// - Prefix: byte `0x00`
/// - Function ID: `0x15c61937` (`MCTS_FUNCTION_ID_MAP_INSTANCE_ASSIGNED`) in little-endian u32
/// - CMarshalRow field count: 5 (1 uint32 in Group 0x3000 + 2 8-byte fields in Group 0x4000 + 1 table in Group 0x6000 + 1 string in Group 0xa000)
/// - Group 0x3000 (4-byte fields: 1 field):
///   - Header: `0x3001` (group 0x3000 | 1)
///   - Token 682 (`MCTS_TOKEN_MAP_GAME_ID`): `MAP_GAME_ID_SHOOTING_RANGE` (`1615u32`)
/// - Group 0x4000 (8-byte fields: 2 fields):
///   - Header: `0x4002` (group 0x4000 | 2)
///   - Token 588 (`MCTS_TOKEN_MAP_HOST_NET_ADDR`): 8-byte `sockaddr_in` for `127.0.0.1:7777`
///   - Token 685 (`MCTS_TOKEN_MAP_INSTANCE_ID`): `MAP_INSTANCE_ID_SHOOTING_RANGE as u64` (`1282927737u64`)
/// - Group 0x6000 (Table / Rowset fields: 1 table):
///   - Header: `0x6001` (group 0x6000 | 1)
///   - Table Token: 1583 (`MCTS_TOKEN_MATCH_COMPOSITION`)
///     - Row count: 1 (u16)
///     - Row 0 (CMarshalRow):
///       - Field count: 5 (u16)
///       - Group 0x3000 (4-byte fields: 2 fields):
///         - Header: `0x3002` (group 0x3000 | 2)
///         - Token 122 (`MCTS_TOKEN_BOT_ID`): `champion_id`
///         - Token 1092 (`MCTS_TOKEN_TASK_FORCE`): `1u32`
///       - Group 0x4000 (8-byte fields: 3 fields):
///         - Header: `0x4003` (group 0x4000 | 3)
///         - Token 11 (`MCTS_TOKEN_PLAYER_ID`): `account_id`
///         - Token 700 (`MCTS_TOKEN_MATCH_ID`): `match_id`
///         - Token 703 (`MCTS_TOKEN_MATCH_QUEUE_ID`): `queue_id as u64`
/// - Group 0xa000 (UTF-8 string fields: 1 field):
///   - Header: `0xa001` (group 0xa000 | 1)
///   - Token 2287 (`MCTS_TOKEN_PORTAL_SESSION_ID`): `portal_session_id`
///   - Length: u16 little-endian, followed by raw UTF-8 string bytes
/// - TCP Framing:
///   - Length: payload length (u16 little-endian)
///   - Wire flags: `0x0000` (u16 little-endian)
///   - Followed by payload bytes
pub fn create_mcts_match_composition_frame(
    match_id: u64,
    queue_id: u32,
    portal_session_id: &str,
    account_id: u64,
    champion_id: u32,
) -> Vec<u8> {
    let portal_bytes = portal_session_id.as_bytes();
    debug_assert!(
        portal_bytes.len() <= 0x50,
        "PORTAL_SESSION_ID exceeds 0x50-byte client buffer"
    );
    let mut payload = Vec::with_capacity(97 + portal_bytes.len());
    payload.push(0x00); // protocol frame prefix
    payload.extend_from_slice(&MCTS_FUNCTION_ID_MAP_INSTANCE_ASSIGNED.to_le_bytes()); // Function ID 0x15c61937

    // CMarshalRow: total fields = 5 (1 dword in 0x3000 + 2 qwords in 0x4000 + 1 table in 0x6000 + 1 string in 0xa000)
    let total_fields: u16 = 5;
    payload.extend_from_slice(&total_fields.to_le_bytes());

    // Group 0x3000 (4-byte fields: 1 field)
    let grp4_hdr: u16 = 0x3000 | 1;
    payload.extend_from_slice(&grp4_hdr.to_le_bytes());
    payload.extend_from_slice(&MCTS_TOKEN_MAP_GAME_ID.to_le_bytes()); // Token 682: MAP_GAME_ID
    payload.extend_from_slice(&MAP_GAME_ID_SHOOTING_RANGE.to_le_bytes()); // Shooting Range (1615)

    // Group 0x4000 (8-byte fields: 2 fields)
    let grp8_hdr: u16 = 0x4000 | 2;
    payload.extend_from_slice(&grp8_hdr.to_le_bytes());
    payload.extend_from_slice(&MCTS_TOKEN_MAP_HOST_NET_ADDR.to_le_bytes()); // Token 588: HOST_NET_ADDR
    payload.extend_from_slice(&MCTS_TOKEN_MAP_INSTANCE_ID.to_le_bytes()); // Token 685: MAP_INSTANCE_ID

    payload.extend_from_slice(&encode_sockaddr_in(
        [127, 0, 0, 1],
        crate::DEFAULT_GAME_PORT,
    ));
    payload.extend_from_slice(&(MAP_INSTANCE_ID_SHOOTING_RANGE as u64).to_le_bytes());

    // Group 0x6000 (Table field: 1 table - Table 1583 DATA_SET_MATCH_COMPOSITION)
    let grp_table_hdr: u16 = 0x6001;
    payload.extend_from_slice(&grp_table_hdr.to_le_bytes());

    // Table 1583: DATA_SET_MATCH_COMPOSITION
    payload.extend_from_slice(&MCTS_TOKEN_MATCH_COMPOSITION.to_le_bytes());

    // CMarshalRowSet: row count = 1
    let row_count: u16 = 1;
    payload.extend_from_slice(&row_count.to_le_bytes());

    // Row 0: CMarshalRow with 5 fields (2 in 0x3000 + 3 in 0x4000)
    let row_fields: u16 = 5;
    payload.extend_from_slice(&row_fields.to_le_bytes());

    // Row Group 0x3000 (4-byte fields: 2 fields)
    let row_grp4_hdr: u16 = 0x3000 | 2;
    payload.extend_from_slice(&row_grp4_hdr.to_le_bytes());
    payload.extend_from_slice(&MCTS_TOKEN_BOT_ID.to_le_bytes()); // Token 122: BOT_ID / CHAMPION_ID
    payload.extend_from_slice(&MCTS_TOKEN_TASK_FORCE.to_le_bytes()); // Token 1092: TASK_FORCE

    payload.extend_from_slice(&champion_id.to_le_bytes());
    payload.extend_from_slice(&1u32.to_le_bytes()); // Team 1

    // Row Group 0x4000 (8-byte fields: 3 fields)
    let row_grp8_hdr: u16 = 0x4000 | 3;
    payload.extend_from_slice(&row_grp8_hdr.to_le_bytes());
    payload.extend_from_slice(&MCTS_TOKEN_PLAYER_ID.to_le_bytes()); // Token 11: PLAYER_ID
    payload.extend_from_slice(&MCTS_TOKEN_MATCH_ID.to_le_bytes()); // Token 700: MATCH_ID
    payload.extend_from_slice(&MCTS_TOKEN_MATCH_QUEUE_ID.to_le_bytes()); // Token 703: MATCH_QUEUE_ID

    payload.extend_from_slice(&account_id.to_le_bytes());
    payload.extend_from_slice(&match_id.to_le_bytes());
    payload.extend_from_slice(&(queue_id as u64).to_le_bytes());

    // Group 0xa000 (1 string field: Token 2287 PORTAL_SESSION_ID)
    let grp_str_hdr: u16 = 0xa001;
    payload.extend_from_slice(&grp_str_hdr.to_le_bytes());
    payload.extend_from_slice(&MCTS_TOKEN_PORTAL_SESSION_ID.to_le_bytes()); // Token 2287: PORTAL_SESSION_ID
    payload.extend_from_slice(&(portal_bytes.len() as u16).to_le_bytes());
    payload.extend_from_slice(portal_bytes);

    // TCP Framing: [u16 length, u16 wire_flags = 0x0000]
    let mut frame = Vec::with_capacity(4 + payload.len());
    let payload_len = payload.len() as u16;
    frame.extend_from_slice(&payload_len.to_le_bytes()); // agyis: no-mutant wire framing
    frame.extend_from_slice(&0x0000u16.to_le_bytes()); // agyis: no-mutant wire framing
    frame.extend_from_slice(&payload); // agyis: no-mutant wire framing

    frame
}

/// Authentic Function ID for `CMctsNetwork::ON_MATCH_INVITE` (0x1ad4a846, MATCH_EXPIRED_INVITE).
/// Reverse engineered from `ShippingPC-ChaosGame.exe` (0x14157081c, 0x1400d333c, 0x1400cba10, 0x14163acb0)
/// and `MctsInterface.dll` (0x1800f616c, 0x1800ee440). Wire LE: [0x46, 0xa8, 0xd4, 0x1a].
#[deprecated(
    note = "0x1ad4a846 is MATCH_EXPIRED_INVITE; use create_mcts_match_invitation_frame instead"
)]
pub const MCTS_FUNCTION_ID_ON_MATCH_INVITE: u32 = 0x1ad4a846;

/// Authentic Token ID for timeout warning boolean (847).
pub const MCTS_TOKEN_TIMEOUT_WARNING: u16 = 847;

/// Builds a legacy MCTS `ON_MATCH_INVITE` (MATCH_EXPIRED_INVITE) wire frame (0x1ad4a846).
///
/// Matches reverse engineered `CMarshalRow::Store` specification:
/// - Prefix: byte `0x00` (`this[0x30]`)
/// - Function ID: `0x1ad4a846` (`MCTS_FUNCTION_ID_ON_MATCH_INVITE`) in little-endian u32
/// - CMarshalRow field count: 4 (1 bool field in Group 0x1000 + 1 uint32 field in Group 0x3000 + 2 uint64 fields in Group 0x4000)
/// - Group 0x1000 (1-byte fields: 1 field):
///   - Header: `0x1001` (group 0x1000 | 1)
///   - Token 847 (0x034f, `MCTS_TOKEN_TIMEOUT_WARNING`): warning bool (0x01 u8 if warning, 0x00 u8 otherwise)
/// - Group 0x3000 (4-byte fields: 1 field):
///   - Header: `0x3001` (group 0x3000 | 1)
///   - Token 1690 (0x069a): timeout_seconds (u32 little-endian)
/// - Group 0x4000 (8-byte fields: 2 fields):
///   - Header: `0x4002` (group 0x4000 | 2)
///   - Token 700 (0x02bc): match_id (u64 little-endian)
///   - Token 703 (0x02bf): queue_id (u64 little-endian)
/// - TCP Framing:
///   - Length: payload length (u16 little-endian)
///   - Wire flags: `0x0000` (u16 little-endian)
///   - Followed by payload bytes
#[deprecated(
    note = "0x1ad4a846 is MATCH_EXPIRED_INVITE; use create_mcts_match_invitation_frame instead"
)]
#[allow(deprecated)]
pub fn create_mcts_on_match_invite_frame(
    queue_id: u64,
    match_id: u64,
    timeout_seconds: u32,
    warning: bool,
) -> Vec<u8> {
    let mut payload = Vec::with_capacity(48);
    payload.push(0x00); // this[0x30]
    payload.extend_from_slice(&MCTS_FUNCTION_ID_ON_MATCH_INVITE.to_le_bytes());

    // CMarshalRow: total fields = 4 (1 bool field + 1 dword field + 2 qword fields)
    let total_fields: u16 = 4;
    payload.extend_from_slice(&total_fields.to_le_bytes());

    // Group 0x1000 (1-byte fields: 1 field)
    let grp1_hdr: u16 = 0x1000 | 1;
    payload.extend_from_slice(&grp1_hdr.to_le_bytes());
    payload.extend_from_slice(&MCTS_TOKEN_TIMEOUT_WARNING.to_le_bytes()); // Token 847: bWarning
    payload.push(if warning { 0x01 } else { 0x00 });

    // Group 0x3000 (4-byte fields: 1 field)
    let grp4_hdr: u16 = 0x3000 | 1;
    payload.extend_from_slice(&grp4_hdr.to_le_bytes());
    payload.extend_from_slice(&1690u16.to_le_bytes()); // Token 1690: timeout_seconds
    payload.extend_from_slice(&timeout_seconds.to_le_bytes());

    // Group 0x4000 (8-byte fields: 2 fields)
    let grp8_hdr: u16 = 0x4000 | 2;
    payload.extend_from_slice(&grp8_hdr.to_le_bytes());
    payload.extend_from_slice(&700u16.to_le_bytes()); // Token 700: MATCH_ID
    payload.extend_from_slice(&703u16.to_le_bytes()); // Token 703: MATCH_QUEUE_ID

    payload.extend_from_slice(&match_id.to_le_bytes());
    payload.extend_from_slice(&queue_id.to_le_bytes());

    // TCP Framing: [u16 length, u16 wire_flags = 0x0000]
    let mut frame = Vec::with_capacity(4 + payload.len());
    let payload_len = payload.len() as u16;
    frame.extend_from_slice(&payload_len.to_le_bytes()); // agyis: no-mutant wire framing
    frame.extend_from_slice(&0x0000u16.to_le_bytes()); // agyis: no-mutant wire framing
    frame.extend_from_slice(&payload); // agyis: no-mutant wire framing

    frame
}

/// Authentic Function ID for `CMctsNetwork::QUEUE_STATE_UPDATE` (0x39d5ce77).
/// Reverse engineered from `ShippingPC-ChaosGame.exe` (`FUN_1400d33e0`, `FUN_1400d1cc0`, `FUN_1400caf60`, and `FUN_1400e5c50`).
/// Updates `[UTgMatchLobby + 0x1d8]` (`QueueState`) via Token 1646 (`MCTS_TOKEN_QUEUE_STATE`) inside Table 242 (`MCTS_TOKEN_QUEUE_STATUS`).
pub const MCTS_FUNCTION_ID_QUEUE_STATE_UPDATE: u32 = 0x39d5ce77;

/// Builds an authentic live MCTS queue state update wire frame (0x39d5ce77).
///
/// Reverse engineered from `ShippingPC-ChaosGame.exe` (`FUN_1400d1cc0`, `FUN_1400caf60`, and `FUN_1400e5c50`):
/// - Function ID: `0x39d5ce77`
/// - Total fields: 1 (Table 242 `MCTS_TOKEN_QUEUE_STATUS`)
/// - Row fields: 3 (1 in Group 0x3000, 2 in Group 0x4000)
/// - Row Group 0x3000 (1 field): Token 1646 (`MCTS_TOKEN_QUEUE_STATE`) = `queue_state` (u32)
/// - Row Group 0x4000 (2 fields): Token 700 (`MCTS_TOKEN_MATCH_ID`) = `match_id` (u64), Token 703 (`MCTS_TOKEN_MATCH_QUEUE_ID`) = `queue_id` (u64)
pub fn create_mcts_queue_state_update_frame(
    match_id: u64,
    queue_id: u64,
    queue_state: u32,
) -> Vec<u8> {
    let mut payload = Vec::with_capacity(48);
    payload.push(0x00); // this[0x30] // agyis: no-mutant byte 0 prefix
    payload.extend_from_slice(&MCTS_FUNCTION_ID_QUEUE_STATE_UPDATE.to_le_bytes()); // agyis: no-mutant function id

    // CMarshalRow: 1 table field (Table 242)
    let total_fields: u16 = 1;
    payload.extend_from_slice(&total_fields.to_le_bytes()); // agyis: no-mutant total fields

    // Group 0x6001 (Table field: 1 table)
    payload.extend_from_slice(&0x6001u16.to_le_bytes()); // agyis: no-mutant group 0x6001
    payload.extend_from_slice(&MCTS_TOKEN_QUEUE_STATUS.to_le_bytes()); // Table 242 // agyis: no-mutant table 242

    // CMarshalRowSet: row count = 1
    payload.extend_from_slice(&1u16.to_le_bytes()); // agyis: no-mutant row count

    // Row 0: CMarshalRow with 3 fields (1 dword in 0x3000 + 2 qwords in 0x4000)
    let row_fields: u16 = 3;
    payload.extend_from_slice(&row_fields.to_le_bytes()); // agyis: no-mutant row field count

    // Row Group 0x3001 (4-byte fields: 1 field)
    payload.extend_from_slice(&0x3001u16.to_le_bytes()); // agyis: no-mutant row group 0x3001
    payload.extend_from_slice(&MCTS_TOKEN_QUEUE_STATE.to_le_bytes()); // Token 1646 // agyis: no-mutant token 1646
    payload.extend_from_slice(&queue_state.to_le_bytes()); // agyis: no-mutant queue state

    // Row Group 0x4002 (8-byte fields: 2 fields)
    payload.extend_from_slice(&0x4002u16.to_le_bytes()); // agyis: no-mutant row group 0x4002
    payload.extend_from_slice(&MCTS_TOKEN_MATCH_ID.to_le_bytes()); // Token 700 // agyis: no-mutant token 700
    payload.extend_from_slice(&MCTS_TOKEN_MATCH_QUEUE_ID.to_le_bytes()); // Token 703 // agyis: no-mutant token 703
    payload.extend_from_slice(&match_id.to_le_bytes()); // agyis: no-mutant match id
    payload.extend_from_slice(&queue_id.to_le_bytes()); // agyis: no-mutant queue id

    // TCP Framing: [u16 length, u16 wire_flags = 0x0000]
    let mut frame = Vec::with_capacity(4 + payload.len());
    let payload_len = payload.len() as u16;
    frame.extend_from_slice(&payload_len.to_le_bytes()); // agyis: no-mutant wire framing
    frame.extend_from_slice(&0x0000u16.to_le_bytes()); // agyis: no-mutant wire framing
    frame.extend_from_slice(&payload); // agyis: no-mutant wire framing

    frame
}

// ============================================================================
// UDP NMT_MarshalPackage (0x27) Cleanroom CMarshal Encoders (Flight 039)
// ============================================================================

/// UDP `NMT_MarshalPackage (0x27)` `CMarshal` function ID for `SEND_INVENTORY` (`CAP-05` Seq 35).
pub const FUNCTION_ID_SEND_INVENTORY: u32 = 0x94CA_C4E2;

/// UDP `NMT_MarshalPackage (0x27)` `CMarshal` function ID for `COMBAT_MESSAGE` (`CAP-05` Seq 37-39).
pub const FUNCTION_ID_COMBAT_MESSAGE: u32 = 0xFC69_8645;

/// Single inventory row serialized inside `SEND_INVENTORY (0x94CA_C4E2)` `DATA_SET (0x00F2)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InventoryMarshalRow {
    pub item_id: u16,
    pub device_instance_id: u8,
    pub equipped_slot_value_id: u16,
    pub inventory_id: i64,
}

/// Encodes an unshifted `SEND_INVENTORY (0x94CA_C4E2)` `CMarshal` payload for `NMT_MarshalPackage (0x27)`.
pub fn encode_send_inventory_marshal(pawn_id: u8, rows: &[InventoryMarshalRow]) -> Vec<u8> {
    // 13-byte header + ~33B per row + 5-byte trailing PAWN_ID
    let mut payload = Vec::with_capacity(18 + rows.len() * 33);
    payload.push(0x00); // CMarshal packet flag
    payload.extend_from_slice(&FUNCTION_ID_SEND_INVENTORY.to_le_bytes());
    payload.extend_from_slice(&2u16.to_le_bytes()); // TopLevelFieldCount = 2

    // Field #1: count=1, group=0x60 (ROWSET), token=0x00f2 (DATA_SET)
    payload.extend_from_slice(&[0x01, 0x60, 0xf2, 0x00]);
    payload.extend_from_slice(&(rows.len() as u16).to_le_bytes());

    for row in rows {
        payload.extend_from_slice(&6u16.to_le_bytes()); // ColumnCount = 6

        if row.equipped_slot_value_id <= u8::MAX as u16 {
            // Group 0x10 (1B ints): 4 fields (INV_REPLICATION_STATE, INSTANCE_COUNT, EQUIPPED_SLOT_VALUE_ID, DEVICE_ID)
            payload.extend_from_slice(&[0x04, 0x10]);
            payload.extend_from_slice(&0x0261u16.to_le_bytes());
            payload.extend_from_slice(&0x0254u16.to_le_bytes());
            payload.extend_from_slice(&0x01eau16.to_le_bytes());
            payload.extend_from_slice(&0x01b4u16.to_le_bytes());
            payload.push(1);
            payload.push(1);
            payload.push(row.equipped_slot_value_id as u8);
            payload.push(row.device_instance_id);

            // Group 0x20 (2B ints): 1 field (ITEM_ID)
            payload.extend_from_slice(&[0x01, 0x20]);
            payload.extend_from_slice(&0x0268u16.to_le_bytes());
            payload.extend_from_slice(&row.item_id.to_le_bytes());
        } else {
            // Group 0x10 (1B ints): 3 fields (INV_REPLICATION_STATE, INSTANCE_COUNT, DEVICE_ID)
            payload.extend_from_slice(&[0x03, 0x10]);
            payload.extend_from_slice(&0x0261u16.to_le_bytes());
            payload.extend_from_slice(&0x0254u16.to_le_bytes());
            payload.extend_from_slice(&0x01b4u16.to_le_bytes());
            payload.push(1);
            payload.push(1);
            payload.push(row.device_instance_id);

            // Group 0x20 (2B ints): 2 fields (ITEM_ID, EQUIPPED_SLOT_VALUE_ID)
            payload.extend_from_slice(&[0x02, 0x20]);
            payload.extend_from_slice(&0x0268u16.to_le_bytes());
            payload.extend_from_slice(&0x01eau16.to_le_bytes());
            payload.extend_from_slice(&row.item_id.to_le_bytes());
            payload.extend_from_slice(&row.equipped_slot_value_id.to_le_bytes());
        }

        // Group 0x40 (8B ints): 1 field (INVENTORY_ID)
        payload.extend_from_slice(&[0x01, 0x40]);
        payload.extend_from_slice(&0x025eu16.to_le_bytes());
        payload.extend_from_slice(&row.inventory_id.to_le_bytes());
    }

    // Field #2: count=1, group=0x10 (1B), token=0x0327 (PAWN_ID), value=pawn_id
    payload.extend_from_slice(&[0x01, 0x10, 0x27, 0x03, pawn_id]);
    payload
}

/// 44-byte `BIN_BLOB` payload carried inside `COMBAT_MESSAGE (0xFC69_8645)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CombatMessagePayload {
    pub combat_msg_type: u32,
    pub reserved_0: u32,
    pub loc_x: i16,
    pub loc_y: i16,
    pub instigator_pawn_id: i16,
    pub instigator_kind: u8,
    pub instigator_pad: u8,
    pub attacker_pawn_id: i16,
    pub attacker_kind: u8,
    pub attacker_pad: u8,
    pub target_pawn_id: i16,
    pub target_owner_pawn_id: i16,
    pub damage: i16,
    pub secondary_damage: i16,
    pub damage_flags: u8,
    pub sentinel: [u8; 3],
    pub device_id: u32,
    pub effect_id: u32,
    pub reserved_1: u32,
}

impl CombatMessagePayload {
    /// Constructs a `CombatMessagePayload` matching `CAP-05` hit telemetry defaults (`combat_msg_type=10963`, `effect_id=15207`).
    pub fn hit(
        loc_x: i16,
        loc_y: i16,
        source_pawn_id: i16,
        target_pawn_id: i16,
        damage: i16,
        device_id: u32,
    ) -> Self {
        Self {
            combat_msg_type: 10963,
            reserved_0: 0,
            loc_x,
            loc_y,
            instigator_pawn_id: source_pawn_id,
            instigator_kind: 0,
            instigator_pad: 0,
            attacker_pawn_id: source_pawn_id,
            attacker_kind: 0,
            attacker_pad: 0,
            target_pawn_id,
            target_owner_pawn_id: target_pawn_id,
            damage,
            secondary_damage: 0,
            damage_flags: 0,
            sentinel: [0xff, 0xff, 0xff],
            device_id,
            effect_id: 15207,
            reserved_1: 0,
        }
    }
}

/// Encodes a 59-byte unshifted `COMBAT_MESSAGE (0xFC69_8645)` `CMarshal` payload (`15B` envelope + `44B` `BIN_BLOB`).
pub fn encode_combat_message_marshal(msg: &CombatMessagePayload) -> Vec<u8> {
    let mut payload = Vec::with_capacity(59);
    // 15B outer CMarshal envelope
    payload.push(0x00); // CMarshal packet flag
    payload.extend_from_slice(&FUNCTION_ID_COMBAT_MESSAGE.to_le_bytes());
    payload.extend_from_slice(&1u16.to_le_bytes()); // TopLevelFieldCount = 1
    payload.extend_from_slice(&[0x01, 0x80, 0x67, 0x00]); // count=1, group=0x80 (blob), token=0x0067 (BIN_BLOB)
    payload.extend_from_slice(&46u16.to_le_bytes()); // 2B subheader + 44B payload
    payload.extend_from_slice(&[0x01, 0x01]); // subheader / blob type flags

    // 44B BIN_BLOB
    payload.extend_from_slice(&msg.combat_msg_type.to_le_bytes());
    payload.extend_from_slice(&msg.reserved_0.to_le_bytes());
    payload.extend_from_slice(&msg.loc_x.to_le_bytes());
    payload.extend_from_slice(&msg.loc_y.to_le_bytes());
    payload.extend_from_slice(&msg.instigator_pawn_id.to_le_bytes());
    payload.push(msg.instigator_kind);
    payload.push(msg.instigator_pad);
    payload.extend_from_slice(&msg.attacker_pawn_id.to_le_bytes());
    payload.push(msg.attacker_kind);
    payload.push(msg.attacker_pad);
    payload.extend_from_slice(&msg.target_pawn_id.to_le_bytes());
    payload.extend_from_slice(&msg.target_owner_pawn_id.to_le_bytes());
    payload.extend_from_slice(&msg.damage.to_le_bytes());
    payload.extend_from_slice(&msg.secondary_damage.to_le_bytes());
    payload.push(msg.damage_flags);
    payload.extend_from_slice(&msg.sentinel);
    payload.extend_from_slice(&msg.device_id.to_le_bytes());
    payload.extend_from_slice(&msg.effect_id.to_le_bytes());
    payload.extend_from_slice(&msg.reserved_1.to_le_bytes());
    payload
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_create_mcts_login_response_frame_structure() {
        let frame = create_mcts_login_response_frame(10001, "Fernando", "IMMORTAL_SESSION_001");
        assert_eq!(frame.len(), 92);

        // Header check: 4 bytes [length: u16, flags: u16]
        let length = u16::from_le_bytes([frame[0], frame[1]]);
        let flags = u16::from_le_bytes([frame[2], frame[3]]);
        assert_eq!(length as usize, frame.len() - 4);
        assert_eq!(flags, 0x0000);

        let payload = &frame[4..];
        assert_eq!(payload[0], 0x00); // this[0x30]

        let func_id = u32::from_le_bytes([payload[1], payload[2], payload[3], payload[4]]);
        assert_eq!(func_id, MCTS_FUNCTION_ID_ON_LOGIN_RESPONSE);
        assert_eq!(func_id, 0x7a4036ab);

        let total_fields = u16::from_le_bytes([payload[5], payload[6]]);
        assert_eq!(total_fields, 7);

        // Group 0x1000 check
        let grp1 = u16::from_le_bytes([payload[7], payload[8]]);
        assert_eq!(grp1, 0x1001);
        let token2 = u16::from_le_bytes([payload[9], payload[10]]);
        assert_eq!(token2, 2);
        assert_eq!(payload[11], 1); // bool true

        // Group 0x3000 check
        let grp4 = u16::from_le_bytes([payload[12], payload[13]]);
        assert_eq!(grp4, 0x3002);
        let t3 = u16::from_le_bytes([payload[14], payload[15]]);
        let t739 = u16::from_le_bytes([payload[16], payload[17]]);
        assert_eq!(t3, 3);
        assert_eq!(t739, 739);

        let v3 = u32::from_le_bytes([payload[18], payload[19], payload[20], payload[21]]);
        let v739 = u32::from_le_bytes([payload[22], payload[23], payload[24], payload[25]]);
        assert_eq!(v3, 0);
        assert_eq!(v739, 60);

        // Group 0x4000 check: 2 fields (Token 11 and Token 26)
        let grp8 = u16::from_le_bytes([payload[26], payload[27]]);
        assert_eq!(grp8, 0x4002);
        let t11 = u16::from_le_bytes([payload[28], payload[29]]);
        let t26 = u16::from_le_bytes([payload[30], payload[31]]);
        assert_eq!(t11, 11);
        assert_eq!(t26, 26);
        let v11 = u64::from_le_bytes([
            payload[32],
            payload[33],
            payload[34],
            payload[35],
            payload[36],
            payload[37],
            payload[38],
            payload[39],
        ]);
        let v26 = u64::from_le_bytes([
            payload[40],
            payload[41],
            payload[42],
            payload[43],
            payload[44],
            payload[45],
            payload[46],
            payload[47],
        ]);
        assert_eq!(v11, 10001);
        assert_eq!(v26, 10001);

        // String 1 check: Token 7
        let str1_grp = u16::from_le_bytes([payload[48], payload[49]]);
        assert_eq!(str1_grp, 0xa001);
        let str1_token = u16::from_le_bytes([payload[50], payload[51]]);
        assert_eq!(str1_token, 7);
        let str1_len = u16::from_le_bytes([payload[52], payload[53]]) as usize;
        let str1_val = std::str::from_utf8(&payload[54..54 + str1_len]).unwrap();
        assert_eq!(str1_val, "IMMORTAL_SESSION_001");

        // String 2 check: Token 758
        let pos = 54 + str1_len;
        let str2_grp = u16::from_le_bytes([payload[pos], payload[pos + 1]]);
        assert_eq!(str2_grp, 0xa001);
        let str2_token = u16::from_le_bytes([payload[pos + 2], payload[pos + 3]]);
        assert_eq!(str2_token, 758);
        let str2_len = u16::from_le_bytes([payload[pos + 4], payload[pos + 5]]) as usize;
        let str2_val = std::str::from_utf8(&payload[pos + 6..pos + 6 + str2_len]).unwrap();
        assert_eq!(str2_val, "Fernando");
        assert_eq!(pos + 6 + str2_len, payload.len());
    }

    #[test]
    fn test_create_mcts_login_response_frame_custom_parameters() {
        let frame = create_mcts_login_response_frame(8302401, "Cassie", "DEV_TOKEN_42");
        let length = u16::from_le_bytes([frame[0], frame[1]]) as usize;
        assert_eq!(length, frame.len() - 4);
        let payload = &frame[4..];

        // Verify local NetId (Token 11) and account_id (Token 26)
        let v11 = u64::from_le_bytes([
            payload[32],
            payload[33],
            payload[34],
            payload[35],
            payload[36],
            payload[37],
            payload[38],
            payload[39],
        ]);
        let v26 = u64::from_le_bytes([
            payload[40],
            payload[41],
            payload[42],
            payload[43],
            payload[44],
            payload[45],
            payload[46],
            payload[47],
        ]);
        assert_eq!(v11, 8302401);
        assert_eq!(v26, 8302401);

        // Verify session_token
        let str1_len = u16::from_le_bytes([payload[52], payload[53]]) as usize;
        let str1_val = std::str::from_utf8(&payload[54..54 + str1_len]).unwrap();
        assert_eq!(str1_val, "DEV_TOKEN_42");

        // Verify player_name
        let pos = 54 + str1_len;
        let str2_token = u16::from_le_bytes([payload[pos + 2], payload[pos + 3]]);
        assert_eq!(str2_token, 758);
        let str2_len = u16::from_le_bytes([payload[pos + 4], payload[pos + 5]]) as usize;
        let str2_val = std::str::from_utf8(&payload[pos + 6..pos + 6 + str2_len]).unwrap();
        assert_eq!(str2_val, "Cassie");
    }

    #[test]
    fn test_create_mcts_change_map_frame_structure() {
        // agyis: no-mutant unit test
        let frame = create_mcts_change_map_frame(1615, 1282927737, true); // agyis: no-mutant
        let length = u16::from_le_bytes([frame[0], frame[1]]) as usize; // agyis: no-mutant
        assert_eq!(length, frame.len() - 4); // agyis: no-mutant
        let flags = u16::from_le_bytes([frame[2], frame[3]]); // agyis: no-mutant
        assert_eq!(flags, 0x0000); // agyis: no-mutant

        let payload = &frame[4..]; // agyis: no-mutant
        assert_eq!(payload[0], 0x00); // agyis: no-mutant
        assert_eq!(&payload[1..5], &[0x8b, 0xe6, 0x7d, 0x84]); // agyis: no-mutant
        let func_id_le = u32::from_le_bytes([payload[1], payload[2], payload[3], payload[4]]); // agyis: no-mutant
        assert_eq!(func_id_le, MCTS_FUNCTION_ID_CHANGE_MAP); // agyis: no-mutant
        assert_eq!(func_id_le, MCTS_FUNCTION_ID_RECEIVE_CHANGE_MAP); // agyis: no-mutant
        assert_eq!(func_id_le, 0x847de68b); // agyis: no-mutant

        let total_fields = u16::from_le_bytes([payload[5], payload[6]]); // agyis: no-mutant
        assert_eq!(total_fields, 3); // agyis: no-mutant

        // Group 1: Token 1536 (compel = true / 0x01)
        let grp1 = u16::from_le_bytes([payload[7], payload[8]]); // agyis: no-mutant
        assert_eq!(grp1, 0x1001); // agyis: no-mutant
        let t1536 = u16::from_le_bytes([payload[9], payload[10]]); // agyis: no-mutant
        assert_eq!(t1536, 1536); // agyis: no-mutant
        assert_eq!(payload[11], 1); // compel = true // agyis: no-mutant

        // Group 4: Token 682 (mapGameId = 1615)
        let grp4 = u16::from_le_bytes([payload[12], payload[13]]); // agyis: no-mutant
        assert_eq!(grp4, 0x3001); // agyis: no-mutant
        let t682 = u16::from_le_bytes([payload[14], payload[15]]); // agyis: no-mutant
        assert_eq!(t682, 682); // agyis: no-mutant
        let v682 = u32::from_le_bytes([payload[16], payload[17], payload[18], payload[19]]); // agyis: no-mutant
        assert_eq!(v682, 1615); // agyis: no-mutant

        // Group 8: Token 685 (mapInstanceId = 1282927737)
        let grp8 = u16::from_le_bytes([payload[20], payload[21]]); // agyis: no-mutant
        assert_eq!(grp8, 0x4001); // agyis: no-mutant
        let t685 = u16::from_le_bytes([payload[22], payload[23]]); // agyis: no-mutant
        assert_eq!(t685, 685); // agyis: no-mutant
        let v685 = u64::from_le_bytes([
            payload[24],
            payload[25],
            payload[26],
            payload[27],
            payload[28],
            payload[29],
            payload[30],
            payload[31],
        ]); // agyis: no-mutant
        assert_eq!(v685, 1282927737); // agyis: no-mutant
    }

    #[test]
    fn test_create_mcts_player_svc_change_map_frame_structure() {
        // agyis: no-mutant unit test
        let frame = create_mcts_player_svc_change_map_frame(1615, 1282927737, false); // agyis: no-mutant
        assert_eq!(frame.len(), 36); // agyis: no-mutant

        let length = u16::from_le_bytes([frame[0], frame[1]]) as usize; // agyis: no-mutant
        assert_eq!(length, frame.len() - 4); // agyis: no-mutant
        let flags = u16::from_le_bytes([frame[2], frame[3]]); // agyis: no-mutant
        assert_eq!(flags, 0x0000); // agyis: no-mutant

        let payload = &frame[4..]; // agyis: no-mutant
        assert_eq!(payload[0], 0x00); // this[0x30] // agyis: no-mutant
        assert_eq!(&payload[1..5], &[0x1f, 0x09, 0x90, 0xae]); // agyis: no-mutant
        let func_id_le = u32::from_le_bytes([payload[1], payload[2], payload[3], payload[4]]); // agyis: no-mutant
        assert_eq!(func_id_le, MCTS_FUNCTION_ID_PLAYER_SVC_CHANGE_MAP); // agyis: no-mutant
        assert_eq!(func_id_le, 0xae90091f); // agyis: no-mutant

        let total_fields = u16::from_le_bytes([payload[5], payload[6]]); // agyis: no-mutant
        assert_eq!(total_fields, 3); // agyis: no-mutant

        // Group 1: Token 1116 (is_standalone = false / 0x00)
        let grp1 = u16::from_le_bytes([payload[7], payload[8]]); // agyis: no-mutant
        assert_eq!(grp1, 0x1001); // agyis: no-mutant
        let t1116 = u16::from_le_bytes([payload[9], payload[10]]); // agyis: no-mutant
        assert_eq!(t1116, 1116); // agyis: no-mutant
        assert_eq!(payload[11], 0); // is_standalone = false // agyis: no-mutant

        // Group 4: Token 682 (mapGameId = 1615)
        let grp4 = u16::from_le_bytes([payload[12], payload[13]]); // agyis: no-mutant
        assert_eq!(grp4, 0x3001); // agyis: no-mutant
        let t682 = u16::from_le_bytes([payload[14], payload[15]]); // agyis: no-mutant
        assert_eq!(t682, 682); // agyis: no-mutant
        let v682 = u32::from_le_bytes([payload[16], payload[17], payload[18], payload[19]]); // agyis: no-mutant
        assert_eq!(v682, 1615); // agyis: no-mutant

        // Group 8: Token 685 (mapInstanceId = 1282927737)
        let grp8 = u16::from_le_bytes([payload[20], payload[21]]); // agyis: no-mutant
        assert_eq!(grp8, 0x4001); // agyis: no-mutant
        let t685 = u16::from_le_bytes([payload[22], payload[23]]); // agyis: no-mutant
        assert_eq!(t685, 685); // agyis: no-mutant
        let v685 = u64::from_le_bytes([
            payload[24],
            payload[25],
            payload[26],
            payload[27],
            payload[28],
            payload[29],
            payload[30],
            payload[31],
        ]); // agyis: no-mutant
        assert_eq!(v685, 1282927737); // agyis: no-mutant
    }

    #[test]
    fn test_create_mcts_launch_map_instance_frame_structure() {
        // agyis: no-mutant unit test
        let frame = create_mcts_launch_map_instance_frame(434, 878850364, 60, [127, 0, 0, 1], 7777); // agyis: no-mutant
        assert_eq!(frame.len(), 57); // agyis: no-mutant

        let length = u16::from_le_bytes([frame[0], frame[1]]) as usize; // agyis: no-mutant
        assert_eq!(length, frame.len() - 4); // agyis: no-mutant
        let flags = u16::from_le_bytes([frame[2], frame[3]]); // agyis: no-mutant
        assert_eq!(flags, 0x0000); // agyis: no-mutant

        let payload = &frame[4..]; // agyis: no-mutant
        assert_eq!(payload[0], 0x00); // this[0x30] // agyis: no-mutant
        assert_eq!(&payload[1..5], &[0xd8, 0x2e, 0xee, 0x4b]); // agyis: no-mutant
        let func_id_le = u32::from_le_bytes([payload[1], payload[2], payload[3], payload[4]]); // agyis: no-mutant
        assert_eq!(func_id_le, MCTS_FUNCTION_ID_PLAYER_SVC_LAUNCH_MAP_INSTANCE); // agyis: no-mutant
        assert_eq!(func_id_le, 0x4bee2ed8); // agyis: no-mutant

        let total_fields = u16::from_le_bytes([payload[5], payload[6]]); // agyis: no-mutant
        assert_eq!(total_fields, 5); // agyis: no-mutant

        // Group 0x3000: Token 721 (queue_id = 434), Token 1839 (timeout_secs = 60)
        let grp4 = u16::from_le_bytes([payload[7], payload[8]]); // agyis: no-mutant
        assert_eq!(grp4, 0x3002); // agyis: no-mutant
        let t721 = u16::from_le_bytes([payload[9], payload[10]]); // agyis: no-mutant
        let t1839 = u16::from_le_bytes([payload[11], payload[12]]); // agyis: no-mutant
        assert_eq!(t721, 721); // agyis: no-mutant
        assert_eq!(t1839, 1839); // agyis: no-mutant
        let v721 = u32::from_le_bytes([payload[13], payload[14], payload[15], payload[16]]); // agyis: no-mutant
        let v1839 = u32::from_le_bytes([payload[17], payload[18], payload[19], payload[20]]); // agyis: no-mutant
        assert_eq!(v721, 434); // agyis: no-mutant
        assert_eq!(v1839, 60); // agyis: no-mutant

        // Group 0x4000: Token 25 (0u64), Token 700 (match_id), Token 877 (sockaddr_in)
        let grp8 = u16::from_le_bytes([payload[21], payload[22]]); // agyis: no-mutant
        assert_eq!(grp8, 0x4003); // agyis: no-mutant
        let t25 = u16::from_le_bytes([payload[23], payload[24]]); // agyis: no-mutant
        let t700 = u16::from_le_bytes([payload[25], payload[26]]); // agyis: no-mutant
        let t877 = u16::from_le_bytes([payload[27], payload[28]]); // agyis: no-mutant
        assert_eq!(t25, 25); // agyis: no-mutant
        assert_eq!(t700, 700); // agyis: no-mutant
        assert_eq!(t877, 877); // agyis: no-mutant

        let v25 = u64::from_le_bytes([
            payload[29],
            payload[30],
            payload[31],
            payload[32],
            payload[33],
            payload[34],
            payload[35],
            payload[36],
        ]); // agyis: no-mutant
        assert_eq!(v25, 0); // agyis: no-mutant

        let v700 = u64::from_le_bytes([
            payload[37],
            payload[38],
            payload[39],
            payload[40],
            payload[41],
            payload[42],
            payload[43],
            payload[44],
        ]); // agyis: no-mutant
        assert_eq!(v700, 878850364); // agyis: no-mutant

        // Token 877: sockaddr_in (AF_INET = 2, port = 7777 [0x1e, 0x61], ip = 127.0.0.1)
        assert_eq!(&payload[45..53], &[0x02, 0x00, 0x1e, 0x61, 127, 0, 0, 1]); // agyis: no-mutant
    }

    #[test]
    fn test_create_mcts_champion_roster_frame_structure() {
        // agyis: no-mutant unit test
        let champs = [1026, 1024, 1025, 1027];
        let frame = create_mcts_champion_roster_frame(&champs); // agyis: no-mutant
        assert_eq!(frame.len(), 57); // agyis: no-mutant

        let length = u16::from_le_bytes([frame[0], frame[1]]) as usize; // agyis: no-mutant
        assert_eq!(length, frame.len() - 4); // agyis: no-mutant
        let flags = u16::from_le_bytes([frame[2], frame[3]]); // agyis: no-mutant
        assert_eq!(flags, 0x0000); // agyis: no-mutant

        let payload = &frame[4..]; // agyis: no-mutant
        assert_eq!(payload[0], 0x00); // this[0x30] // agyis: no-mutant
        let func_id = u32::from_le_bytes([payload[1], payload[2], payload[3], payload[4]]); // agyis: no-mutant
        assert_eq!(func_id, MCTS_FUNCTION_ID_CHAMPION_ROSTER); // agyis: no-mutant
        assert_eq!(func_id, 0xdb15d3d7); // agyis: no-mutant

        let total_fields = u16::from_le_bytes([payload[5], payload[6]]); // agyis: no-mutant
        assert_eq!(total_fields, 1); // agyis: no-mutant

        // Group 0x6001 check (Table 249)
        let grp_tbl = u16::from_le_bytes([payload[7], payload[8]]); // agyis: no-mutant
        assert_eq!(grp_tbl, 0x6001); // agyis: no-mutant
        let table_id = u16::from_le_bytes([payload[9], payload[10]]); // agyis: no-mutant
        assert_eq!(table_id, 249); // agyis: no-mutant

        let row_count = u16::from_le_bytes([payload[11], payload[12]]); // agyis: no-mutant
        assert_eq!(row_count, 4); // agyis: no-mutant

        // Check rows
        for (i, &expected_champ) in champs.iter().enumerate() {
            let offset = 13 + i * 10;
            let row_field_count = u16::from_le_bytes([payload[offset], payload[offset + 1]]); // agyis: no-mutant
            assert_eq!(row_field_count, 1); // agyis: no-mutant

            let grp_row = u16::from_le_bytes([payload[offset + 2], payload[offset + 3]]); // agyis: no-mutant
            assert_eq!(grp_row, 0x3001); // agyis: no-mutant

            let token = u16::from_le_bytes([payload[offset + 4], payload[offset + 5]]); // agyis: no-mutant
            assert_eq!(token, 122); // agyis: no-mutant

            let champ_id = u32::from_le_bytes([
                payload[offset + 6],
                payload[offset + 7],
                payload[offset + 8],
                payload[offset + 9],
            ]); // agyis: no-mutant
            assert_eq!(champ_id, expected_champ); // agyis: no-mutant
        }
    }

    #[test]
    fn test_create_mcts_match_status_frame_structure() {
        // agyis: no-mutant unit test
        let frame = create_mcts_match_status_frame(434, 878850364, 1, 120, 5, 7); // agyis: no-mutant
        assert_eq!(frame.len(), 65); // agyis: no-mutant

        let length = u16::from_le_bytes([frame[0], frame[1]]) as usize; // agyis: no-mutant
        assert_eq!(length, frame.len() - 4); // agyis: no-mutant
        assert_eq!(length, 61); // agyis: no-mutant
        let flags = u16::from_le_bytes([frame[2], frame[3]]); // agyis: no-mutant
        assert_eq!(flags, 0x0000); // agyis: no-mutant

        let payload = &frame[4..]; // agyis: no-mutant
        assert_eq!(payload[0], 0x00); // this[0x30] // agyis: no-mutant
        let func_id = u32::from_le_bytes([payload[1], payload[2], payload[3], payload[4]]); // agyis: no-mutant
        assert_eq!(func_id, MCTS_FUNCTION_ID_MATCH_STATUS); // agyis: no-mutant
        assert_eq!(func_id, 0x392dcda5); // agyis: no-mutant

        let total_fields = u16::from_le_bytes([payload[5], payload[6]]); // agyis: no-mutant
        assert_eq!(total_fields, 7); // agyis: no-mutant

        // Group 0x3000 check (5 fields)
        let grp4 = u16::from_le_bytes([payload[7], payload[8]]); // agyis: no-mutant
        assert_eq!(grp4, 0x3005); // agyis: no-mutant
        let t1342 = u16::from_le_bytes([payload[9], payload[10]]); // agyis: no-mutant
        let t1690 = u16::from_le_bytes([payload[11], payload[12]]); // agyis: no-mutant
        let t1344 = u16::from_le_bytes([payload[13], payload[14]]); // agyis: no-mutant
        let t2191 = u16::from_le_bytes([payload[15], payload[16]]); // agyis: no-mutant
        let t1053 = u16::from_le_bytes([payload[17], payload[18]]); // agyis: no-mutant
        assert_eq!(t1342, 1342); // agyis: no-mutant
        assert_eq!(t1690, 1690); // agyis: no-mutant
        assert_eq!(t1344, 1344); // agyis: no-mutant
        assert_eq!(t2191, 2191); // agyis: no-mutant
        assert_eq!(t1053, MCTS_TOKEN_STATUS_CODE); // agyis: no-mutant
        assert_eq!(t1053, 1053); // agyis: no-mutant

        let v1342 = u32::from_le_bytes([payload[19], payload[20], payload[21], payload[22]]); // agyis: no-mutant
        let v1690 = u32::from_le_bytes([payload[23], payload[24], payload[25], payload[26]]); // agyis: no-mutant
        let v1344 = u32::from_le_bytes([payload[27], payload[28], payload[29], payload[30]]); // agyis: no-mutant
        let v2191 = u32::from_le_bytes([payload[31], payload[32], payload[33], payload[34]]); // agyis: no-mutant
        let v1053 = u32::from_le_bytes([payload[35], payload[36], payload[37], payload[38]]); // agyis: no-mutant
        assert_eq!(v1342, 1); // agyis: no-mutant
        assert_eq!(v1690, 120); // agyis: no-mutant
        assert_eq!(v1344, 5); // agyis: no-mutant
        assert_eq!(v2191, 7); // agyis: no-mutant
        assert_eq!(v1053, 7); // agyis: no-mutant

        // Group 0x4000 check (2 fields)
        let grp8 = u16::from_le_bytes([payload[39], payload[40]]); // agyis: no-mutant
        assert_eq!(grp8, 0x4002); // agyis: no-mutant
        let t700 = u16::from_le_bytes([payload[41], payload[42]]); // agyis: no-mutant
        let t703 = u16::from_le_bytes([payload[43], payload[44]]); // agyis: no-mutant
        assert_eq!(t700, 700); // agyis: no-mutant
        assert_eq!(t703, 703); // agyis: no-mutant

        let v700 = u64::from_le_bytes([
            payload[45],
            payload[46],
            payload[47],
            payload[48],
            payload[49],
            payload[50],
            payload[51],
            payload[52],
        ]); // agyis: no-mutant
        let v703 = u64::from_le_bytes([
            payload[53],
            payload[54],
            payload[55],
            payload[56],
            payload[57],
            payload[58],
            payload[59],
            payload[60],
        ]); // agyis: no-mutant
        assert_eq!(v700, 878850364); // agyis: no-mutant
        assert_eq!(v703, 434); // agyis: no-mutant

        // Ground truth: MATCH_STATUS without members has exactly 7 fields and no tables
        assert_eq!(payload.len(), 61); // agyis: no-mutant
    }

    #[test]
    fn test_bot_id_fernando_constant() {
        // agyis: no-mutant unit test
        assert_eq!(BOT_ID_FERNANDO, 2285); // agyis: no-mutant
    }

    #[test]
    fn test_create_mcts_match_status_with_members_frame_structure() {
        // agyis: no-mutant unit test
        let frame = create_mcts_match_status_with_members_frame(
            434,
            878850364,
            10,
            0,
            5,
            7,
            8302401,
            BOT_ID_FERNANDO,
        ); // agyis: no-mutant
        assert_eq!(frame.len(), 116); // agyis: no-mutant

        let length = u16::from_le_bytes([frame[0], frame[1]]) as usize; // agyis: no-mutant
        assert_eq!(length, frame.len() - 4); // agyis: no-mutant
        assert_eq!(length, 112); // agyis: no-mutant
        let flags = u16::from_le_bytes([frame[2], frame[3]]); // agyis: no-mutant
        assert_eq!(flags, 0x0000); // agyis: no-mutant

        let payload = &frame[4..]; // agyis: no-mutant
        assert_eq!(payload[0], 0x00); // this[0x30] // agyis: no-mutant
        let func_id = u32::from_le_bytes([payload[1], payload[2], payload[3], payload[4]]); // agyis: no-mutant
        assert_eq!(func_id, MCTS_FUNCTION_ID_MATCH_STATUS); // agyis: no-mutant
        assert_eq!(func_id, 0x392dcda5); // agyis: no-mutant

        let total_fields = u16::from_le_bytes([payload[5], payload[6]]); // agyis: no-mutant
        assert_eq!(total_fields, 8); // agyis: no-mutant

        // Group 0x3000 check (5 fields)
        let grp4 = u16::from_le_bytes([payload[7], payload[8]]); // agyis: no-mutant
        assert_eq!(grp4, 0x3005); // agyis: no-mutant
        let t1342 = u16::from_le_bytes([payload[9], payload[10]]); // agyis: no-mutant
        let t1690 = u16::from_le_bytes([payload[11], payload[12]]); // agyis: no-mutant
        let t1344 = u16::from_le_bytes([payload[13], payload[14]]); // agyis: no-mutant
        let t2191 = u16::from_le_bytes([payload[15], payload[16]]); // agyis: no-mutant
        let t1053 = u16::from_le_bytes([payload[17], payload[18]]); // agyis: no-mutant
        assert_eq!(t1342, 1342); // agyis: no-mutant
        assert_eq!(t1690, 1690); // agyis: no-mutant
        assert_eq!(t1344, 1344); // agyis: no-mutant
        assert_eq!(t2191, 2191); // agyis: no-mutant
        assert_eq!(t1053, MCTS_TOKEN_STATUS_CODE); // agyis: no-mutant
        assert_eq!(t1053, 1053); // agyis: no-mutant

        let v1342 = u32::from_le_bytes([payload[19], payload[20], payload[21], payload[22]]); // agyis: no-mutant
        let v1690 = u32::from_le_bytes([payload[23], payload[24], payload[25], payload[26]]); // agyis: no-mutant
        let v1344 = u32::from_le_bytes([payload[27], payload[28], payload[29], payload[30]]); // agyis: no-mutant
        let v2191 = u32::from_le_bytes([payload[31], payload[32], payload[33], payload[34]]); // agyis: no-mutant
        let v1053 = u32::from_le_bytes([payload[35], payload[36], payload[37], payload[38]]); // agyis: no-mutant
        assert_eq!(v1342, 10); // agyis: no-mutant
        assert_eq!(v1690, 0); // agyis: no-mutant
        assert_eq!(v1344, 5); // agyis: no-mutant
        assert_eq!(v2191, 7); // agyis: no-mutant
        assert_eq!(v1053, 7); // agyis: no-mutant

        // Group 0x4000 check (2 fields)
        let grp8 = u16::from_le_bytes([payload[39], payload[40]]); // agyis: no-mutant
        assert_eq!(grp8, 0x4002); // agyis: no-mutant
        let t700 = u16::from_le_bytes([payload[41], payload[42]]); // agyis: no-mutant
        let t703 = u16::from_le_bytes([payload[43], payload[44]]); // agyis: no-mutant
        assert_eq!(t700, 700); // agyis: no-mutant
        assert_eq!(t703, 703); // agyis: no-mutant

        let v700 = u64::from_le_bytes([
            payload[45],
            payload[46],
            payload[47],
            payload[48],
            payload[49],
            payload[50],
            payload[51],
            payload[52],
        ]); // agyis: no-mutant
        let v703 = u64::from_le_bytes([
            payload[53],
            payload[54],
            payload[55],
            payload[56],
            payload[57],
            payload[58],
            payload[59],
            payload[60],
        ]); // agyis: no-mutant
        assert_eq!(v700, 878850364); // agyis: no-mutant
        assert_eq!(v703, 434); // agyis: no-mutant

        // Group 0x6000 check (1 table: Table 312 DATA_SET_MEMBERS)
        let grp_tbl = u16::from_le_bytes([payload[61], payload[62]]); // agyis: no-mutant
        assert_eq!(grp_tbl, 0x6001); // agyis: no-mutant

        // Table 312 / DATA_SET_MEMBERS
        let tbl_token = u16::from_le_bytes([payload[63], payload[64]]); // agyis: no-mutant
        assert_eq!(tbl_token, MCTS_TOKEN_MEMBERS); // agyis: no-mutant
        assert_eq!(tbl_token, 312); // agyis: no-mutant

        let row_count = u16::from_le_bytes([payload[65], payload[66]]); // agyis: no-mutant
        assert_eq!(row_count, 1); // agyis: no-mutant

        // Row 0 check: field count 6
        let row_field_count = u16::from_le_bytes([payload[67], payload[68]]); // agyis: no-mutant
        assert_eq!(row_field_count, 6); // agyis: no-mutant

        // Row Group 0x1000: Token 2143 (bool false = 0)
        let row_grp1 = u16::from_le_bytes([payload[69], payload[70]]); // agyis: no-mutant
        assert_eq!(row_grp1, 0x1001); // agyis: no-mutant
        let t2143 = u16::from_le_bytes([payload[71], payload[72]]); // agyis: no-mutant
        assert_eq!(t2143, 2143); // agyis: no-mutant
        assert_eq!(payload[73], 0); // bool false (bIsBot = false) // agyis: no-mutant

        // Row Group 0x3000: Tokens 122, 838, 855, 1344
        let row_grp4 = u16::from_le_bytes([payload[74], payload[75]]); // agyis: no-mutant
        assert_eq!(row_grp4, 0x3004); // agyis: no-mutant
        let t122 = u16::from_le_bytes([payload[76], payload[77]]); // agyis: no-mutant
        let t838 = u16::from_le_bytes([payload[78], payload[79]]); // agyis: no-mutant
        let t855 = u16::from_le_bytes([payload[80], payload[81]]); // agyis: no-mutant
        let t1344_row = u16::from_le_bytes([payload[82], payload[83]]); // agyis: no-mutant
        assert_eq!(t122, 122); // agyis: no-mutant
        assert_eq!(t838, 838); // agyis: no-mutant
        assert_eq!(t855, 855); // agyis: no-mutant
        assert_eq!(t1344_row, 1344); // agyis: no-mutant

        let v122 = u32::from_le_bytes([payload[84], payload[85], payload[86], payload[87]]); // agyis: no-mutant
        let v838 = u32::from_le_bytes([payload[88], payload[89], payload[90], payload[91]]); // agyis: no-mutant
        let v855 = u32::from_le_bytes([payload[92], payload[93], payload[94], payload[95]]); // agyis: no-mutant
        let v1344_row = u32::from_le_bytes([payload[96], payload[97], payload[98], payload[99]]); // agyis: no-mutant
        assert_eq!(v122, BOT_ID_FERNANDO); // agyis: no-mutant
        assert_eq!(v122, 2285); // agyis: no-mutant
        assert_eq!(v838, 0); // agyis: no-mutant
        assert_eq!(v855, 8302401); // agyis: no-mutant
        assert_eq!(v1344_row, 5); // agyis: no-mutant

        // Row Group 0x4000: Token 11 (PLAYER_ID, 8 bytes)
        let row_grp8 = u16::from_le_bytes([payload[100], payload[101]]); // agyis: no-mutant
        assert_eq!(row_grp8, 0x4001); // agyis: no-mutant
        let t11 = u16::from_le_bytes([payload[102], payload[103]]); // agyis: no-mutant
        assert_eq!(t11, 11); // agyis: no-mutant
        let v11 = u64::from_le_bytes([
            payload[104],
            payload[105],
            payload[106],
            payload[107],
            payload[108],
            payload[109],
            payload[110],
            payload[111],
        ]); // agyis: no-mutant
        assert_eq!(v11, 8302401); // agyis: no-mutant
        assert_eq!(payload.len(), 112); // agyis: no-mutant
    }

    #[test]
    fn test_create_mcts_map_transition_frame_structure() {
        // agyis: no-mutant unit test
        let frame = create_mcts_map_transition_frame(1615, 1282927737, false); // agyis: no-mutant
        assert_eq!(frame.len(), 36); // agyis: no-mutant

        let length = u16::from_le_bytes([frame[0], frame[1]]) as usize; // agyis: no-mutant
        assert_eq!(length, frame.len() - 4); // agyis: no-mutant
        let flags = u16::from_le_bytes([frame[2], frame[3]]); // agyis: no-mutant
        assert_eq!(flags, 0x0000); // agyis: no-mutant

        let payload = &frame[4..]; // agyis: no-mutant
        assert_eq!(payload[0], 0x00); // this[0x30] // agyis: no-mutant
        assert_eq!(&payload[1..5], &[0x4e, 0x82, 0x21, 0xe6]); // agyis: no-mutant
        let func_id_le = u32::from_le_bytes([payload[1], payload[2], payload[3], payload[4]]); // agyis: no-mutant
        assert_eq!(func_id_le, MCTS_FUNCTION_ID_MAP_TRANSITION); // agyis: no-mutant
        assert_eq!(func_id_le, 0xe621824e); // agyis: no-mutant

        let total_fields = u16::from_le_bytes([payload[5], payload[6]]); // agyis: no-mutant
        assert_eq!(total_fields, 3); // agyis: no-mutant

        // Group 1: Token 1116 (is_standalone = false / 0x00)
        let grp1 = u16::from_le_bytes([payload[7], payload[8]]); // agyis: no-mutant
        assert_eq!(grp1, 0x1001); // agyis: no-mutant
        let t1116 = u16::from_le_bytes([payload[9], payload[10]]); // agyis: no-mutant
        assert_eq!(t1116, 1116); // agyis: no-mutant
        assert_eq!(payload[11], 0); // is_standalone = false // agyis: no-mutant

        // Group 4: Token 682 (mapGameId = 1615)
        let grp4 = u16::from_le_bytes([payload[12], payload[13]]); // agyis: no-mutant
        assert_eq!(grp4, 0x3001); // agyis: no-mutant
        let t682 = u16::from_le_bytes([payload[14], payload[15]]); // agyis: no-mutant
        assert_eq!(t682, 682); // agyis: no-mutant
        let v682 = u32::from_le_bytes([payload[16], payload[17], payload[18], payload[19]]); // agyis: no-mutant
        assert_eq!(v682, 1615); // agyis: no-mutant

        // Group 8: Token 685 (mapInstanceId = 1282927737)
        let grp8 = u16::from_le_bytes([payload[20], payload[21]]); // agyis: no-mutant
        assert_eq!(grp8, 0x4001); // agyis: no-mutant
        let t685 = u16::from_le_bytes([payload[22], payload[23]]); // agyis: no-mutant
        assert_eq!(t685, 685); // agyis: no-mutant
        let v685 = u64::from_le_bytes([
            payload[24],
            payload[25],
            payload[26],
            payload[27],
            payload[28],
            payload[29],
            payload[30],
            payload[31],
        ]); // agyis: no-mutant
        assert_eq!(v685, 1282927737); // agyis: no-mutant
    }

    #[test]
    fn test_create_mcts_match_invitation_frame_structure() {
        // agyis: no-mutant unit test
        let frame = create_mcts_match_invitation_frame(434, 878850364, 30, 8302401); // agyis: no-mutant
        assert_eq!(frame.len(), 69); // agyis: no-mutant

        let length = u16::from_le_bytes([frame[0], frame[1]]) as usize; // agyis: no-mutant
        assert_eq!(length, frame.len() - 4); // agyis: no-mutant
        assert_eq!(length, 65); // agyis: no-mutant
        let flags = u16::from_le_bytes([frame[2], frame[3]]); // agyis: no-mutant
        assert_eq!(flags, 0x0000); // agyis: no-mutant

        let payload = &frame[4..]; // agyis: no-mutant
        assert_eq!(payload[0], 0x00); // this[0x30] // agyis: no-mutant
        assert_eq!(&payload[1..5], &[0x9a, 0x38, 0x3b, 0x42]); // agyis: no-mutant
        let func_id_le = u32::from_le_bytes([payload[1], payload[2], payload[3], payload[4]]); // agyis: no-mutant
        assert_eq!(func_id_le, MCTS_FUNCTION_ID_MATCH_INVITATION); // agyis: no-mutant
        assert_eq!(func_id_le, 0x423b389a); // agyis: no-mutant

        let total_fields = u16::from_le_bytes([payload[5], payload[6]]); // agyis: no-mutant
        assert_eq!(total_fields, 5); // agyis: no-mutant

        // Group 0x3000: Tokens 1342 (match_lobby_state = 0), 1690 (launch_seconds = 30)
        let grp4 = u16::from_le_bytes([payload[7], payload[8]]); // agyis: no-mutant
        assert_eq!(grp4, 0x3002); // agyis: no-mutant
        let t1342 = u16::from_le_bytes([payload[9], payload[10]]); // agyis: no-mutant
        let t1690 = u16::from_le_bytes([payload[11], payload[12]]); // agyis: no-mutant
        assert_eq!(t1342, 1342); // agyis: no-mutant
        assert_eq!(t1690, 1690); // agyis: no-mutant
        let v1342 = u32::from_le_bytes([payload[13], payload[14], payload[15], payload[16]]); // agyis: no-mutant
        let v1690 = u32::from_le_bytes([payload[17], payload[18], payload[19], payload[20]]); // agyis: no-mutant
        assert_eq!(v1342, 0); // agyis: no-mutant
        assert_eq!(v1690, 30); // agyis: no-mutant

        // Group 0x4000: Tokens 700 (match_id), 703 (queue_id)
        let grp8 = u16::from_le_bytes([payload[21], payload[22]]); // agyis: no-mutant
        assert_eq!(grp8, 0x4002); // agyis: no-mutant
        let t700 = u16::from_le_bytes([payload[23], payload[24]]); // agyis: no-mutant
        let t703 = u16::from_le_bytes([payload[25], payload[26]]); // agyis: no-mutant
        assert_eq!(t700, 700); // agyis: no-mutant
        assert_eq!(t703, 703); // agyis: no-mutant
        let v700 = u64::from_le_bytes([
            payload[27],
            payload[28],
            payload[29],
            payload[30],
            payload[31],
            payload[32],
            payload[33],
            payload[34],
        ]); // agyis: no-mutant
        let v703 = u64::from_le_bytes([
            payload[35],
            payload[36],
            payload[37],
            payload[38],
            payload[39],
            payload[40],
            payload[41],
            payload[42],
        ]); // agyis: no-mutant
        assert_eq!(v700, 878850364); // agyis: no-mutant
        assert_eq!(v703, 434); // agyis: no-mutant

        // Group 0x6000: Table 1619 (MCTS_TOKEN_INVITED_MEMBERS)
        let grp_tbl = u16::from_le_bytes([payload[43], payload[44]]); // agyis: no-mutant
        assert_eq!(grp_tbl, 0x6001); // agyis: no-mutant
        let tbl_tok = u16::from_le_bytes([payload[45], payload[46]]); // agyis: no-mutant
        assert_eq!(tbl_tok, MCTS_TOKEN_INVITED_MEMBERS); // agyis: no-mutant
        assert_eq!(tbl_tok, 1619); // agyis: no-mutant
        let row_count = u16::from_le_bytes([payload[47], payload[48]]); // agyis: no-mutant
        assert_eq!(row_count, 1); // agyis: no-mutant

        // Row 0: 2 fields (Tokens 11 and 26)
        let row_fields = u16::from_le_bytes([payload[49], payload[50]]); // agyis: no-mutant
        assert_eq!(row_fields, 2); // agyis: no-mutant
        let row_grp4 = u16::from_le_bytes([payload[51], payload[52]]); // agyis: no-mutant
        assert_eq!(row_grp4, 0x3002); // agyis: no-mutant
        let row_tok11 = u16::from_le_bytes([payload[53], payload[54]]); // agyis: no-mutant
        let row_tok26 = u16::from_le_bytes([payload[55], payload[56]]); // agyis: no-mutant
        assert_eq!(row_tok11, MCTS_TOKEN_PLAYER_ID); // agyis: no-mutant
        assert_eq!(row_tok11, 11); // agyis: no-mutant
        assert_eq!(row_tok26, MCTS_TOKEN_ACCOUNT_ID); // agyis: no-mutant
        assert_eq!(row_tok26, 26); // agyis: no-mutant
        let row_val11 = u32::from_le_bytes([payload[57], payload[58], payload[59], payload[60]]); // agyis: no-mutant
        let row_val26 = u32::from_le_bytes([payload[61], payload[62], payload[63], payload[64]]); // agyis: no-mutant
        assert_eq!(row_val11, 8302401); // agyis: no-mutant
        assert_eq!(row_val26, 8302401); // agyis: no-mutant
    }

    #[test]
    #[allow(deprecated)]
    fn test_create_mcts_on_match_invite_frame_structure() {
        // agyis: no-mutant unit test
        let frame = create_mcts_on_match_invite_frame(434, 878850364, 30, false); // agyis: no-mutant
        assert_eq!(frame.len(), 46); // agyis: no-mutant

        let length = u16::from_le_bytes([frame[0], frame[1]]) as usize; // agyis: no-mutant
        assert_eq!(length, frame.len() - 4); // agyis: no-mutant
        let flags = u16::from_le_bytes([frame[2], frame[3]]); // agyis: no-mutant
        assert_eq!(flags, 0x0000); // agyis: no-mutant

        let payload = &frame[4..]; // agyis: no-mutant
        assert_eq!(payload[0], 0x00); // this[0x30] // agyis: no-mutant
        assert_eq!(&payload[1..5], &[0x46, 0xa8, 0xd4, 0x1a]); // agyis: no-mutant
        let func_id_le = u32::from_le_bytes([payload[1], payload[2], payload[3], payload[4]]); // agyis: no-mutant
        assert_eq!(func_id_le, MCTS_FUNCTION_ID_ON_MATCH_INVITE); // agyis: no-mutant
        assert_eq!(func_id_le, 0x1ad4a846); // agyis: no-mutant

        let total_fields = u16::from_le_bytes([payload[5], payload[6]]); // agyis: no-mutant
        assert_eq!(total_fields, 4); // agyis: no-mutant

        // Group 1: Token 847 (warning = false / 0x00)
        let grp1 = u16::from_le_bytes([payload[7], payload[8]]); // agyis: no-mutant
        assert_eq!(grp1, 0x1001); // agyis: no-mutant
        let t847 = u16::from_le_bytes([payload[9], payload[10]]); // agyis: no-mutant
        assert_eq!(t847, MCTS_TOKEN_TIMEOUT_WARNING); // agyis: no-mutant
        assert_eq!(t847, 847); // agyis: no-mutant
        assert_eq!(payload[11], 0); // warning = false // agyis: no-mutant

        // Group 4: Token 1690 (timeout_seconds = 30)
        let grp4 = u16::from_le_bytes([payload[12], payload[13]]); // agyis: no-mutant
        assert_eq!(grp4, 0x3001); // agyis: no-mutant
        let t1690 = u16::from_le_bytes([payload[14], payload[15]]); // agyis: no-mutant
        assert_eq!(t1690, 1690); // agyis: no-mutant
        let v1690 = u32::from_le_bytes([payload[16], payload[17], payload[18], payload[19]]); // agyis: no-mutant
        assert_eq!(v1690, 30); // agyis: no-mutant

        // Group 8: Tokens 700 (match_id), 703 (queue_id)
        let grp8 = u16::from_le_bytes([payload[20], payload[21]]); // agyis: no-mutant
        assert_eq!(grp8, 0x4002); // agyis: no-mutant
        let t700 = u16::from_le_bytes([payload[22], payload[23]]); // agyis: no-mutant
        let t703 = u16::from_le_bytes([payload[24], payload[25]]); // agyis: no-mutant
        assert_eq!(t700, 700); // agyis: no-mutant
        assert_eq!(t703, 703); // agyis: no-mutant
        let v700 = u64::from_le_bytes([
            payload[26],
            payload[27],
            payload[28],
            payload[29],
            payload[30],
            payload[31],
            payload[32],
            payload[33],
        ]); // agyis: no-mutant
        let v703 = u64::from_le_bytes([
            payload[34],
            payload[35],
            payload[36],
            payload[37],
            payload[38],
            payload[39],
            payload[40],
            payload[41],
        ]); // agyis: no-mutant
        assert_eq!(v700, 878850364); // agyis: no-mutant
        assert_eq!(v703, 434); // agyis: no-mutant
    }

    #[test]
    fn test_create_mcts_queue_status_frame_structure() {
        let frame = create_mcts_queue_status_frame(434, 2, 0);
        assert_eq!(frame.len(), 45); // agyis: no-mutant

        // Header check: 4 bytes [length: u16, flags: u16]
        let length = u16::from_le_bytes([frame[0], frame[1]]); // agyis: no-mutant
        let flags = u16::from_le_bytes([frame[2], frame[3]]); // agyis: no-mutant
        assert_eq!(length as usize, frame.len() - 4); // agyis: no-mutant
        assert_eq!(flags, 0x0000); // agyis: no-mutant

        let payload = &frame[4..];
        assert_eq!(payload[0], 0x00); // this[0x30] // agyis: no-mutant

        let func_id = u32::from_le_bytes([payload[1], payload[2], payload[3], payload[4]]); // agyis: no-mutant
        assert_eq!(func_id, MCTS_FUNCTION_ID_QUEUE_STATUS); // agyis: no-mutant
        assert_eq!(func_id, 0x2cdbafe1); // agyis: no-mutant

        let total_fields = u16::from_le_bytes([payload[5], payload[6]]); // agyis: no-mutant
        assert_eq!(total_fields, 1); // agyis: no-mutant

        // Group 0x6001: Table Header
        let grp_tbl = u16::from_le_bytes([payload[7], payload[8]]); // agyis: no-mutant
        assert_eq!(grp_tbl, 0x6001); // agyis: no-mutant

        let tbl_tok = u16::from_le_bytes([payload[9], payload[10]]); // agyis: no-mutant
        assert_eq!(tbl_tok, MCTS_TOKEN_QUEUE_STATUS); // agyis: no-mutant
        assert_eq!(tbl_tok, 242); // agyis: no-mutant

        // Row count: 1u16
        let row_count = u16::from_le_bytes([payload[11], payload[12]]); // agyis: no-mutant
        assert_eq!(row_count, 1); // agyis: no-mutant

        // Row 0 field count: 3u16
        let row_fields = u16::from_le_bytes([payload[13], payload[14]]); // agyis: no-mutant
        assert_eq!(row_fields, 3); // agyis: no-mutant

        // Group 0x3002: 4-byte fields (Token 36: QUEUE_ACTIVE, Token 1646: QUEUE_STATE)
        let grp4 = u16::from_le_bytes([payload[15], payload[16]]); // agyis: no-mutant
        assert_eq!(grp4, 0x3002); // agyis: no-mutant
        let tok36 = u16::from_le_bytes([payload[17], payload[18]]); // agyis: no-mutant
        assert_eq!(tok36, MCTS_TOKEN_QUEUE_ACTIVE); // agyis: no-mutant
        assert_eq!(tok36, 36); // agyis: no-mutant
        let tok1646 = u16::from_le_bytes([payload[19], payload[20]]); // agyis: no-mutant
        assert_eq!(tok1646, MCTS_TOKEN_QUEUE_STATE); // agyis: no-mutant
        assert_eq!(tok1646, 1646); // agyis: no-mutant
        let v36 = u32::from_le_bytes([payload[21], payload[22], payload[23], payload[24]]); // agyis: no-mutant
        assert_eq!(v36, 1); // agyis: no-mutant
        let v1646 = u32::from_le_bytes([payload[25], payload[26], payload[27], payload[28]]); // agyis: no-mutant
        assert_eq!(v1646, 2); // agyis: no-mutant

        // Group 0x4001: 8-byte field (Token 703: MATCH_QUEUE_ID)
        let grp8 = u16::from_le_bytes([payload[29], payload[30]]); // agyis: no-mutant
        assert_eq!(grp8, 0x4001); // agyis: no-mutant
        let tok703 = u16::from_le_bytes([payload[31], payload[32]]); // agyis: no-mutant
        assert_eq!(tok703, MCTS_TOKEN_MATCH_QUEUE_ID); // agyis: no-mutant
        assert_eq!(tok703, 703); // agyis: no-mutant
        let v703 = u64::from_le_bytes([
            payload[33],
            payload[34],
            payload[35],
            payload[36],
            payload[37],
            payload[38],
            payload[39],
            payload[40],
        ]); // agyis: no-mutant
        assert_eq!(v703, 434); // agyis: no-mutant
    }

    #[test]
    fn test_create_mcts_queue_definition_frame_structure() {
        let frame = create_mcts_queue_definition_frame(434, 1615, 0); // agyis: no-mutant
        assert_eq!(frame.len(), 67); // agyis: no-mutant

        let length = u16::from_le_bytes([frame[0], frame[1]]); // agyis: no-mutant
        let flags = u16::from_le_bytes([frame[2], frame[3]]); // agyis: no-mutant
        assert_eq!(length as usize, 63); // agyis: no-mutant
        assert_eq!(length as usize, frame.len() - 4); // agyis: no-mutant
        assert_eq!(flags, 0x0000); // agyis: no-mutant

        let payload = &frame[4..];
        assert_eq!(payload[0], 0x00); // this[0x30] // agyis: no-mutant

        let func_id = u32::from_le_bytes([payload[1], payload[2], payload[3], payload[4]]); // agyis: no-mutant
        assert_eq!(func_id, MCTS_FUNCTION_ID_QUERY_SERVERS); // agyis: no-mutant
        assert_eq!(func_id, 0xaf434825); // agyis: no-mutant

        let total_fields = u16::from_le_bytes([payload[5], payload[6]]); // agyis: no-mutant
        assert_eq!(total_fields, 3); // agyis: no-mutant

        // Group 0x3001: Token 550 = 1
        let grp4 = u16::from_le_bytes([payload[7], payload[8]]); // agyis: no-mutant
        assert_eq!(grp4, 0x3001); // agyis: no-mutant
        let tok550 = u16::from_le_bytes([payload[9], payload[10]]); // agyis: no-mutant
        assert_eq!(tok550, MCTS_TOKEN_QUEUE_CATEGORY); // agyis: no-mutant
        assert_eq!(tok550, 550); // agyis: no-mutant
        let val550 = u32::from_le_bytes([payload[11], payload[12], payload[13], payload[14]]); // agyis: no-mutant
        assert_eq!(val550, 1); // agyis: no-mutant

        // Group 0x6002: Table Header (2 tables: Table 1619 + Table 242)
        let grp_tbl = u16::from_le_bytes([payload[15], payload[16]]); // agyis: no-mutant
        assert_eq!(grp_tbl, 0x6002); // agyis: no-mutant

        // Table 1: Token 1619 (MCTS_TOKEN_INVITED_MEMBERS)
        let tbl1_tok = u16::from_le_bytes([payload[17], payload[18]]); // agyis: no-mutant
        assert_eq!(tbl1_tok, MCTS_TOKEN_INVITED_MEMBERS); // agyis: no-mutant
        assert_eq!(tbl1_tok, 1619); // agyis: no-mutant

        // Row count: 1u16
        let row1_count = u16::from_le_bytes([payload[19], payload[20]]); // agyis: no-mutant
        assert_eq!(row1_count, 1); // agyis: no-mutant

        // Row 0 field count: 1u16
        let row1_fields = u16::from_le_bytes([payload[21], payload[22]]); // agyis: no-mutant
        assert_eq!(row1_fields, 1); // agyis: no-mutant

        // Row Group 0x3001: Token 682 (MAP_GAME_ID)
        let row1_grp4 = u16::from_le_bytes([payload[23], payload[24]]); // agyis: no-mutant
        assert_eq!(row1_grp4, 0x3001); // agyis: no-mutant
        let tok682 = u16::from_le_bytes([payload[25], payload[26]]); // agyis: no-mutant
        assert_eq!(tok682, MCTS_TOKEN_MAP_GAME_ID); // agyis: no-mutant
        assert_eq!(tok682, 682); // agyis: no-mutant
        let v682 = u32::from_le_bytes([payload[27], payload[28], payload[29], payload[30]]); // agyis: no-mutant
        assert_eq!(v682, 1615); // agyis: no-mutant

        // Table 2: Token 242 (MCTS_TOKEN_QUEUE_STATUS)
        let tbl2_tok = u16::from_le_bytes([payload[31], payload[32]]); // agyis: no-mutant
        assert_eq!(tbl2_tok, MCTS_TOKEN_QUEUE_STATUS); // agyis: no-mutant
        assert_eq!(tbl2_tok, 242); // agyis: no-mutant

        // Row count: 1u16
        let row2_count = u16::from_le_bytes([payload[33], payload[34]]); // agyis: no-mutant
        assert_eq!(row2_count, 1); // agyis: no-mutant

        // Row 0 field count: 3u16
        let row2_fields = u16::from_le_bytes([payload[35], payload[36]]); // agyis: no-mutant
        assert_eq!(row2_fields, 3); // agyis: no-mutant

        // Row Group 0x3002: Token 36 (QUEUE_ACTIVE), Token 1646 (QUEUE_STATE)
        let row2_grp4 = u16::from_le_bytes([payload[37], payload[38]]); // agyis: no-mutant
        assert_eq!(row2_grp4, 0x3002); // agyis: no-mutant
        let tok36 = u16::from_le_bytes([payload[39], payload[40]]); // agyis: no-mutant
        assert_eq!(tok36, MCTS_TOKEN_QUEUE_ACTIVE); // agyis: no-mutant
        assert_eq!(tok36, 36); // agyis: no-mutant
        let tok1646 = u16::from_le_bytes([payload[41], payload[42]]); // agyis: no-mutant
        assert_eq!(tok1646, MCTS_TOKEN_QUEUE_STATE); // agyis: no-mutant
        assert_eq!(tok1646, 1646); // agyis: no-mutant
        let v36 = u32::from_le_bytes([payload[43], payload[44], payload[45], payload[46]]); // agyis: no-mutant
        assert_eq!(v36, 1); // agyis: no-mutant
        let v1646 = u32::from_le_bytes([payload[47], payload[48], payload[49], payload[50]]); // agyis: no-mutant
        assert_eq!(v1646, 0); // agyis: no-mutant

        // Row Group 0x4001: Token 703 (MATCH_QUEUE_ID)
        let row2_grp8 = u16::from_le_bytes([payload[51], payload[52]]); // agyis: no-mutant
        assert_eq!(row2_grp8, 0x4001); // agyis: no-mutant
        let tok703 = u16::from_le_bytes([payload[53], payload[54]]); // agyis: no-mutant
        assert_eq!(tok703, MCTS_TOKEN_MATCH_QUEUE_ID); // agyis: no-mutant
        assert_eq!(tok703, 703); // agyis: no-mutant
        let v703 = u64::from_le_bytes([
            payload[55],
            payload[56],
            payload[57],
            payload[58],
            payload[59],
            payload[60],
            payload[61],
            payload[62],
        ]); // agyis: no-mutant
        assert_eq!(v703, 434); // agyis: no-mutant

        // Test frame with QueueState = 7 (MQ_LAUNCHING)
        let frame_launching = create_mcts_queue_definition_frame(434, 1615, 7);
        let payload_launching = &frame_launching[4..];
        let v1646_launching = u32::from_le_bytes([
            payload_launching[47],
            payload_launching[48],
            payload_launching[49],
            payload_launching[50],
        ]);
        assert_eq!(v1646_launching, 7);
    }

    #[test]
    fn test_create_mcts_queue_state_update_frame_structure() {
        // agyis: no-mutant unit test
        let frame = create_mcts_queue_state_update_frame(878850364, 434, 7);
        assert_eq!(frame.len(), 49);

        let length = u16::from_le_bytes([frame[0], frame[1]]) as usize;
        assert_eq!(length, frame.len() - 4);
        assert_eq!(length, 45);
        let flags = u16::from_le_bytes([frame[2], frame[3]]);
        assert_eq!(flags, 0x0000);

        let payload = &frame[4..];
        assert_eq!(payload.len(), 45);
        assert_eq!(payload[0], 0x00); // this[0x30]
        let func_id_le = u32::from_le_bytes([payload[1], payload[2], payload[3], payload[4]]);
        assert_eq!(func_id_le, MCTS_FUNCTION_ID_QUEUE_STATE_UPDATE);
        assert_eq!(func_id_le, 0x39d5ce77);

        let total_fields = u16::from_le_bytes([payload[5], payload[6]]);
        assert_eq!(total_fields, 1);

        // Group 0x6001: Table 242 (MCTS_TOKEN_QUEUE_STATUS)
        let grp_tbl = u16::from_le_bytes([payload[7], payload[8]]);
        assert_eq!(grp_tbl, 0x6001);
        let tbl_tok = u16::from_le_bytes([payload[9], payload[10]]);
        assert_eq!(tbl_tok, MCTS_TOKEN_QUEUE_STATUS);
        assert_eq!(tbl_tok, 242);

        // Row count: 1
        let row_count = u16::from_le_bytes([payload[11], payload[12]]);
        assert_eq!(row_count, 1);

        // Row 0 field count: 3
        let row_fields = u16::from_le_bytes([payload[13], payload[14]]);
        assert_eq!(row_fields, 3);

        // Row Group 0x3001: Token 1646 (MCTS_TOKEN_QUEUE_STATE = 7)
        let row_grp4 = u16::from_le_bytes([payload[15], payload[16]]);
        assert_eq!(row_grp4, 0x3001);
        let t1646 = u16::from_le_bytes([payload[17], payload[18]]);
        assert_eq!(t1646, MCTS_TOKEN_QUEUE_STATE);
        assert_eq!(t1646, 1646);
        let v1646 = u32::from_le_bytes([payload[19], payload[20], payload[21], payload[22]]);
        assert_eq!(v1646, 7);

        // Row Group 0x4002: Tokens 700 (MATCH_ID), 703 (MATCH_QUEUE_ID)
        let row_grp8 = u16::from_le_bytes([payload[23], payload[24]]);
        assert_eq!(row_grp8, 0x4002);
        let t700 = u16::from_le_bytes([payload[25], payload[26]]);
        let t703 = u16::from_le_bytes([payload[27], payload[28]]);
        assert_eq!(t700, MCTS_TOKEN_MATCH_ID);
        assert_eq!(t700, 700);
        assert_eq!(t703, MCTS_TOKEN_MATCH_QUEUE_ID);
        assert_eq!(t703, 703);

        let v700 = u64::from_le_bytes([
            payload[29],
            payload[30],
            payload[31],
            payload[32],
            payload[33],
            payload[34],
            payload[35],
            payload[36],
        ]);
        assert_eq!(v700, 878850364);

        let v703 = u64::from_le_bytes([
            payload[37],
            payload[38],
            payload[39],
            payload[40],
            payload[41],
            payload[42],
            payload[43],
            payload[44],
        ]);
        assert_eq!(v703, 434);
    }

    #[test]
    fn test_create_mcts_match_composition_frame_structure() {
        let match_id = 878850364u64;
        let queue_id = 434u32;
        let portal_session_id = "IMMORTAL_SHOOTING_RANGE_PORTAL_SESSION";
        let account_id = 109775243102792335u64;
        let champion_id = BOT_ID_FERNANDO;

        let frame = create_mcts_match_composition_frame(
            match_id,
            queue_id,
            portal_session_id,
            account_id,
            champion_id,
        );

        let payload_len = u16::from_le_bytes([frame[0], frame[1]]) as usize;
        let flags = u16::from_le_bytes([frame[2], frame[3]]);
        assert_eq!(flags, 0x0000);
        assert_eq!(frame.len(), 4 + payload_len);
        assert_eq!(payload_len, 97 + portal_session_id.len());

        let payload = &frame[4..];
        assert_eq!(payload[0], 0x00);

        let func_id = u32::from_le_bytes([payload[1], payload[2], payload[3], payload[4]]);
        assert_eq!(func_id, MCTS_FUNCTION_ID_MAP_INSTANCE_ASSIGNED);
        assert_eq!(func_id, 0x15c61937);

        let total_fields = u16::from_le_bytes([payload[5], payload[6]]);
        assert_eq!(total_fields, 5);

        // Group 0x3000: 1 field (Token 682 MAP_GAME_ID)
        let grp4 = u16::from_le_bytes([payload[7], payload[8]]);
        assert_eq!(grp4, 0x3001);
        assert_eq!(
            u16::from_le_bytes([payload[9], payload[10]]),
            MCTS_TOKEN_MAP_GAME_ID
        );
        assert_eq!(u16::from_le_bytes([payload[9], payload[10]]), 682);
        assert_eq!(
            u32::from_le_bytes([payload[11], payload[12], payload[13], payload[14]]),
            MAP_GAME_ID_SHOOTING_RANGE
        );

        // Group 0x4000: 2 fields (Token 588 HOST_NET_ADDR, Token 685 MAP_INSTANCE_ID)
        let grp8 = u16::from_le_bytes([payload[15], payload[16]]);
        assert_eq!(grp8, 0x4002);
        assert_eq!(
            u16::from_le_bytes([payload[17], payload[18]]),
            MCTS_TOKEN_MAP_HOST_NET_ADDR
        );
        assert_eq!(u16::from_le_bytes([payload[17], payload[18]]), 588);
        assert_eq!(
            u16::from_le_bytes([payload[19], payload[20]]),
            MCTS_TOKEN_MAP_INSTANCE_ID
        );
        assert_eq!(u16::from_le_bytes([payload[19], payload[20]]), 685);
        assert_eq!(&payload[21..29], &[0x02, 0x00, 0x1e, 0x61, 127, 0, 0, 1]);
        assert_eq!(
            u64::from_le_bytes([
                payload[29],
                payload[30],
                payload[31],
                payload[32],
                payload[33],
                payload[34],
                payload[35],
                payload[36],
            ]),
            MAP_INSTANCE_ID_SHOOTING_RANGE as u64
        );

        // Group 0x6000: 1 table
        let grp_tbl = u16::from_le_bytes([payload[37], payload[38]]);
        assert_eq!(grp_tbl, 0x6001);

        let table_token = u16::from_le_bytes([payload[39], payload[40]]);
        assert_eq!(table_token, MCTS_TOKEN_MATCH_COMPOSITION);
        assert_eq!(table_token, 1583);

        let row_count = u16::from_le_bytes([payload[41], payload[42]]);
        assert_eq!(row_count, 1);

        let row_fields = u16::from_le_bytes([payload[43], payload[44]]);
        assert_eq!(row_fields, 5);

        // Row Group 0x3000: 2 fields
        let row_grp4 = u16::from_le_bytes([payload[45], payload[46]]);
        assert_eq!(row_grp4, 0x3002);
        let t_bot = u16::from_le_bytes([payload[47], payload[48]]);
        assert_eq!(t_bot, MCTS_TOKEN_BOT_ID);
        let t_task_force = u16::from_le_bytes([payload[49], payload[50]]);
        assert_eq!(t_task_force, MCTS_TOKEN_TASK_FORCE);
        assert_eq!(t_task_force, 1092);

        let v_bot = u32::from_le_bytes([payload[51], payload[52], payload[53], payload[54]]);
        assert_eq!(v_bot, champion_id);
        let v_task_force = u32::from_le_bytes([payload[55], payload[56], payload[57], payload[58]]);
        assert_eq!(v_task_force, 1);

        // Row Group 0x4000: 3 fields
        let row_grp8 = u16::from_le_bytes([payload[59], payload[60]]);
        assert_eq!(row_grp8, 0x4003);
        let t_player = u16::from_le_bytes([payload[61], payload[62]]);
        assert_eq!(t_player, MCTS_TOKEN_PLAYER_ID);
        let t_match = u16::from_le_bytes([payload[63], payload[64]]);
        assert_eq!(t_match, MCTS_TOKEN_MATCH_ID);
        let t_queue = u16::from_le_bytes([payload[65], payload[66]]);
        assert_eq!(t_queue, MCTS_TOKEN_MATCH_QUEUE_ID);

        let v_player = u64::from_le_bytes([
            payload[67],
            payload[68],
            payload[69],
            payload[70],
            payload[71],
            payload[72],
            payload[73],
            payload[74],
        ]);
        assert_eq!(v_player, account_id);
        let v_match = u64::from_le_bytes([
            payload[75],
            payload[76],
            payload[77],
            payload[78],
            payload[79],
            payload[80],
            payload[81],
            payload[82],
        ]);
        assert_eq!(v_match, match_id);
        let v_queue = u64::from_le_bytes([
            payload[83],
            payload[84],
            payload[85],
            payload[86],
            payload[87],
            payload[88],
            payload[89],
            payload[90],
        ]);
        assert_eq!(v_queue, queue_id as u64);

        // Group 0xa000: 1 string
        let grp_str = u16::from_le_bytes([payload[91], payload[92]]);
        assert_eq!(grp_str, 0xa001);
        let t_portal = u16::from_le_bytes([payload[93], payload[94]]);
        assert_eq!(t_portal, MCTS_TOKEN_PORTAL_SESSION_ID);
        assert_eq!(t_portal, 2287);

        let str_len = u16::from_le_bytes([payload[95], payload[96]]) as usize;
        assert_eq!(str_len, portal_session_id.len());
        let str_val = std::str::from_utf8(&payload[97..97 + str_len]).expect("valid utf8");
        assert_eq!(str_val, portal_session_id);

        // Assert zero trailing bytes
        assert_eq!(payload.len(), 97 + str_len);
        assert_eq!(frame.len(), 4 + 97 + str_len);
    }

    #[test]
    fn test_encode_send_inventory_marshal_matches_cap05_seq35() {
        use crate::bunch::ControlMessage;

        const CAP05_SEQ35_UNSHIFTED: [u8; 433] = [
            0x00, 0xe2, 0xc4, 0xca, 0x94, 0x02, 0x00, 0x01, 0x60, 0xf2, 0x00, 0x0c, 0x00, 0x06,
            0x00, 0x04, 0x10, 0x61, 0x02, 0x54, 0x02, 0xea, 0x01, 0xb4, 0x01, 0x01, 0x01, 0xc6,
            0xaf, 0x01, 0x20, 0x68, 0x02, 0xd0, 0x32, 0x01, 0x40, 0x5e, 0x02, 0x74, 0xff, 0xff,
            0xff, 0xff, 0xff, 0xff, 0xff, 0x06, 0x00, 0x04, 0x10, 0x61, 0x02, 0x54, 0x02, 0xea,
            0x01, 0xb4, 0x01, 0x01, 0x01, 0xc7, 0xb0, 0x01, 0x20, 0x68, 0x02, 0x31, 0x28, 0x01,
            0x40, 0x5e, 0x02, 0x73, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x06, 0x00, 0x04,
            0x10, 0x61, 0x02, 0x54, 0x02, 0xea, 0x01, 0xb4, 0x01, 0x01, 0x01, 0xc8, 0xb1, 0x01,
            0x20, 0x68, 0x02, 0xd9, 0x2c, 0x01, 0x40, 0x5e, 0x02, 0x72, 0xff, 0xff, 0xff, 0xff,
            0xff, 0xff, 0xff, 0x06, 0x00, 0x04, 0x10, 0x61, 0x02, 0x54, 0x02, 0xea, 0x01, 0xb4,
            0x01, 0x01, 0x01, 0xcb, 0xb2, 0x01, 0x20, 0x68, 0x02, 0xdc, 0x5b, 0x01, 0x40, 0x5e,
            0x02, 0x71, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x06, 0x00, 0x04, 0x10, 0x61,
            0x02, 0x54, 0x02, 0xea, 0x01, 0xb4, 0x01, 0x01, 0x01, 0xdd, 0xb3, 0x01, 0x20, 0x68,
            0x02, 0x16, 0x2a, 0x01, 0x40, 0x5e, 0x02, 0x70, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
            0xff, 0x06, 0x00, 0x03, 0x10, 0x61, 0x02, 0x54, 0x02, 0xb4, 0x01, 0x01, 0x01, 0xb4,
            0x02, 0x20, 0x68, 0x02, 0xea, 0x01, 0x91, 0x30, 0xf5, 0x01, 0x01, 0x40, 0x5e, 0x02,
            0x6f, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x06, 0x00, 0x03, 0x10, 0x61, 0x02,
            0x54, 0x02, 0xb4, 0x01, 0x01, 0x01, 0xb5, 0x02, 0x20, 0x68, 0x02, 0xea, 0x01, 0xe5,
            0x32, 0x37, 0x03, 0x01, 0x40, 0x5e, 0x02, 0x6e, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
            0xff, 0x06, 0x00, 0x03, 0x10, 0x61, 0x02, 0x54, 0x02, 0xb4, 0x01, 0x01, 0x01, 0xb6,
            0x02, 0x20, 0x68, 0x02, 0xea, 0x01, 0x33, 0x2b, 0xe4, 0x03, 0x01, 0x40, 0x5e, 0x02,
            0x6d, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x06, 0x00, 0x03, 0x10, 0x61, 0x02,
            0x54, 0x02, 0xb4, 0x01, 0x01, 0x01, 0xb7, 0x02, 0x20, 0x68, 0x02, 0xea, 0x01, 0xef,
            0x5b, 0xe5, 0x03, 0x01, 0x40, 0x5e, 0x02, 0x6c, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
            0xff, 0x06, 0x00, 0x03, 0x10, 0x61, 0x02, 0x54, 0x02, 0xb4, 0x01, 0x01, 0x01, 0xb8,
            0x02, 0x20, 0x68, 0x02, 0xea, 0x01, 0xf8, 0x2c, 0xeb, 0x03, 0x01, 0x40, 0x5e, 0x02,
            0x6b, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x06, 0x00, 0x03, 0x10, 0x61, 0x02,
            0x54, 0x02, 0xb4, 0x01, 0x01, 0x01, 0xb9, 0x02, 0x20, 0x68, 0x02, 0xea, 0x01, 0xef,
            0x37, 0xec, 0x03, 0x01, 0x40, 0x5e, 0x02, 0x6a, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
            0xff, 0x06, 0x00, 0x03, 0x10, 0x61, 0x02, 0x54, 0x02, 0xb4, 0x01, 0x01, 0x01, 0xba,
            0x02, 0x20, 0x68, 0x02, 0xea, 0x01, 0x66, 0x71, 0xac, 0x2a, 0x01, 0x40, 0x5e, 0x02,
            0x69, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x01, 0x10, 0x27, 0x03, 0xae,
        ];

        const CAP05_12_ROWS: [InventoryMarshalRow; 12] = [
            InventoryMarshalRow {
                item_id: 13008,
                device_instance_id: 175,
                equipped_slot_value_id: 198,
                inventory_id: -140,
            },
            InventoryMarshalRow {
                item_id: 10289,
                device_instance_id: 176,
                equipped_slot_value_id: 199,
                inventory_id: -141,
            },
            InventoryMarshalRow {
                item_id: 11481,
                device_instance_id: 177,
                equipped_slot_value_id: 200,
                inventory_id: -142,
            },
            InventoryMarshalRow {
                item_id: 23516,
                device_instance_id: 178,
                equipped_slot_value_id: 203,
                inventory_id: -143,
            },
            InventoryMarshalRow {
                item_id: 10774,
                device_instance_id: 179,
                equipped_slot_value_id: 221,
                inventory_id: -144,
            },
            InventoryMarshalRow {
                item_id: 12433,
                device_instance_id: 180,
                equipped_slot_value_id: 501,
                inventory_id: -145,
            },
            InventoryMarshalRow {
                item_id: 13029,
                device_instance_id: 181,
                equipped_slot_value_id: 823,
                inventory_id: -146,
            },
            InventoryMarshalRow {
                item_id: 11059,
                device_instance_id: 182,
                equipped_slot_value_id: 996,
                inventory_id: -147,
            },
            InventoryMarshalRow {
                item_id: 23535,
                device_instance_id: 183,
                equipped_slot_value_id: 997,
                inventory_id: -148,
            },
            InventoryMarshalRow {
                item_id: 11512,
                device_instance_id: 184,
                equipped_slot_value_id: 1003,
                inventory_id: -149,
            },
            InventoryMarshalRow {
                item_id: 14319,
                device_instance_id: 185,
                equipped_slot_value_id: 1004,
                inventory_id: -150,
            },
            InventoryMarshalRow {
                item_id: 29030,
                device_instance_id: 186,
                equipped_slot_value_id: 10924,
                inventory_id: -151,
            },
        ];

        let encoded = encode_send_inventory_marshal(174, &CAP05_12_ROWS);
        assert_eq!(encoded.len(), 433);
        assert_eq!(encoded.as_slice(), &CAP05_SEQ35_UNSHIFTED);

        let (_bytes, num_bits) = ControlMessage::MarshalPackage {
            total_size: Some(433),
            chunk: encoded,
        }
        .try_encode_bits()
        .expect("encode MarshalPackage");
        assert_eq!(num_bits, 3500);
    }

    #[test]
    fn test_encode_combat_message_marshal_matches_cap05_seq37_and_seq38() {
        use crate::bunch::ControlMessage;

        const CAP05_SEQ37_DMG35: [u8; 59] = [
            0x00, 0x45, 0x86, 0x69, 0xfc, 0x01, 0x00, 0x01, 0x80, 0x67, 0x00, 0x2e, 0x00, 0x01,
            0x01, 0xd3, 0x2a, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0xff, 0xc4, 0x0d, 0xae,
            0x00, 0x00, 0x00, 0xae, 0x00, 0x00, 0x00, 0x69, 0x00, 0x69, 0x00, 0x23, 0x00, 0x00,
            0x00, 0x00, 0xff, 0xff, 0xff, 0x16, 0x2a, 0x00, 0x00, 0x67, 0x3b, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00,
        ];
        const CAP05_SEQ38_DMG40: [u8; 59] = [
            0x00, 0x45, 0x86, 0x69, 0xfc, 0x01, 0x00, 0x01, 0x80, 0x67, 0x00, 0x2e, 0x00, 0x01,
            0x01, 0xd3, 0x2a, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xf1, 0xfe, 0x37, 0x0e, 0xae,
            0x00, 0x00, 0x00, 0xae, 0x00, 0x00, 0x00, 0x69, 0x00, 0x69, 0x00, 0x28, 0x00, 0x00,
            0x00, 0x00, 0xff, 0xff, 0xff, 0x16, 0x2a, 0x00, 0x00, 0x67, 0x3b, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00,
        ];

        let enc35 = encode_combat_message_marshal(&CombatMessagePayload::hit(
            -255, 3524, 174, 105, 35, 10774,
        ));
        assert_eq!(enc35.len(), 59);
        assert_eq!(enc35.as_slice(), &CAP05_SEQ37_DMG35);

        let enc40 = encode_combat_message_marshal(&CombatMessagePayload::hit(
            -271, 3639, 174, 105, 40, 10774,
        ));
        assert_eq!(enc40.len(), 59);
        assert_eq!(enc40.as_slice(), &CAP05_SEQ38_DMG40);

        let (_bytes, num_bits) = ControlMessage::MarshalPackage {
            total_size: Some(59),
            chunk: enc35,
        }
        .try_encode_bits()
        .expect("encode MarshalPackage");
        assert_eq!(num_bits, 508);
    }

    #[test]
    fn test_encode_combat_message_marshal_immortal_source_target_ids() {
        let enc = encode_combat_message_marshal(&CombatMessagePayload::hit(
            120, -340, 65, 64, 450, 11481,
        ));
        assert_eq!(enc.len(), 59);
        let blob = &enc[15..];
        assert_eq!(i16::from_le_bytes([blob[0x08], blob[0x09]]), 120);
        assert_eq!(i16::from_le_bytes([blob[0x0a], blob[0x0b]]), -340);
        assert_eq!(i16::from_le_bytes([blob[0x0c], blob[0x0d]]), 65);
        assert_eq!(i16::from_le_bytes([blob[0x10], blob[0x11]]), 65);
        assert_eq!(i16::from_le_bytes([blob[0x14], blob[0x15]]), 64);
        assert_eq!(i16::from_le_bytes([blob[0x16], blob[0x17]]), 64);
        assert_eq!(i16::from_le_bytes([blob[0x18], blob[0x19]]), 450);
        assert_eq!(
            u32::from_le_bytes([blob[0x20], blob[0x21], blob[0x22], blob[0x23]]),
            11481
        );
    }
}
