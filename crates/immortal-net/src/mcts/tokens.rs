// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Canonical MCTS TCP 9000 wire framing, function IDs, and schema token constants.

pub use immortal_core::{FERNANDO_BOT_ID, LEGACY_GATEWAY_FERNANDO_BOT_ID, VIKTOR_BOT_ID};

/// Live MCTS Client Auth Request wire length (Step 1).
pub const MCTS_CLIENT_AUTH_REQUEST_LEN: u16 = 405;
/// Live MCTS Client Auth Request wire flags (Step 1).
pub const MCTS_CLIENT_AUTH_REQUEST_FLAGS: u16 = 0x0000;

/// Live MCTS Client Crypto Ticket wire length (Step 2).
pub const MCTS_CLIENT_CRYPTO_TICKET_LEN: u16 = 1117;
/// Live MCTS Client Crypto Ticket wire flags (Step 2).
pub const MCTS_CLIENT_CRYPTO_TICKET_FLAGS: u16 = 0x0100;

/// Framing flag indicating chunked MCTS marshal wire transport.
pub const MCTS_WIRE_FLAG_CHUNK: u16 = 0x0100;

/// Hi-Rez / Paladins mapGameId for Shooting Range map (`Shootingrange_P`).
pub const MAP_GAME_ID_SHOOTING_RANGE: u32 = immortal_core::MapId::SHOOTING_RANGE.as_u32();

/// Default map instance ID observed in live shooting range sessions.
pub const MAP_INSTANCE_ID_SHOOTING_RANGE: u32 = 1282927737;

/// Preserved Bot Template ID (`2285`) emitted in live shooting range MCTS gateway frames.
pub const BOT_ID_FERNANDO: u32 = immortal_core::LEGACY_GATEWAY_FERNANDO_BOT_ID;

/// Authentic Bot Template ID for Viktor in live shooting range sessions (`2285`).
pub const BOT_ID_VIKTOR: u32 = immortal_core::VIKTOR_BOT_ID;

// MCTS RPC Function IDs
pub const MCTS_FUNCTION_ID_ON_LOGIN_RESPONSE: u32 = 0x7a4036ab;
pub const MCTS_FUNCTION_ID_CHANGE_MAP: u32 = 0x847de68b;
pub const MCTS_FUNCTION_ID_RECEIVE_CHANGE_MAP: u32 = MCTS_FUNCTION_ID_CHANGE_MAP;
pub const MCTS_FUNCTION_ID_PLAYER_SVC_CHANGE_MAP: u32 = 0xae90091f;
pub const MCTS_FUNCTION_ID_PLAYER_SVC_CHANGE_MAP_BE: u32 = 0x1f0990ae;
pub const MCTS_FUNCTION_ID_PLAYER_SVC_CHANGE_MAP_LE: u32 = MCTS_FUNCTION_ID_PLAYER_SVC_CHANGE_MAP;
pub const MCTS_FUNCTION_ID_PLAYER_SVC_LAUNCH_MAP_INSTANCE: u32 = 0x4bee2ed8;
pub const MCTS_FUNCTION_ID_TERMINATE_SESSION: u32 = 0xe621824e;
pub const MCTS_FUNCTION_ID_MAP_TRANSITION: u32 = MCTS_FUNCTION_ID_TERMINATE_SESSION;
pub const MCTS_FUNCTION_ID_MATCH_INVITATION: u32 = 0x423b389a;
pub const MCTS_FUNCTION_ID_CHAMPION_ROSTER: u32 = 0xdb15d3d7;
pub const MCTS_FUNCTION_ID_MATCH_STATUS: u32 = 0x392dcda5;
pub const MCTS_FUNCTION_ID_ON_MATCH_STATUS: u32 = MCTS_FUNCTION_ID_MATCH_STATUS;
pub const MCTS_FUNCTION_ID_QUERY_SERVERS: u32 = 0xaf434825;
pub const MCTS_FUNCTION_ID_QUEUE_STATUS: u32 = 0x2cdbafe1;
pub const MCTS_FUNCTION_ID_MAP_INSTANCE_ASSIGNED: u32 = 0x15c61937;
#[deprecated(
    note = "0x1ad4a846 is MATCH_EXPIRED_INVITE; use create_mcts_match_invitation_frame instead"
)]
pub const MCTS_FUNCTION_ID_ON_MATCH_INVITE: u32 = 0x1ad4a846;
pub const MCTS_FUNCTION_ID_QUEUE_STATE_UPDATE: u32 = 0x39d5ce77;

// Canonical MCTS Schema Tokens (`s_pFields`)
pub const MCTS_TOKEN_PLAYER_ID: u16 = 11;
pub const MCTS_TOKEN_ACCOUNT_ID: u16 = 26;
pub const MCTS_TOKEN_QUEUE_ACTIVE: u16 = 36;
pub const MCTS_TOKEN_BOT_ID: u16 = 122;
pub const MCTS_TOKEN_QUEUE_STATUS: u16 = 242;
pub const MCTS_TOKEN_CHAMPION_ROSTER: u16 = 249;
pub const MCTS_TOKEN_MEMBERS: u16 = 312;
pub const MCTS_TOKEN_QUEUE_CATEGORY: u16 = 550;
pub const MCTS_TOKEN_MAP_HOST_NET_ADDR: u16 = 588;
pub const MCTS_TOKEN_MAP_GAME_ID: u16 = 682;
pub const MCTS_TOKEN_MAP_INSTANCE_ID: u16 = 685;
pub const MCTS_TOKEN_MATCH_ID: u16 = 700;
pub const MCTS_TOKEN_MATCH_QUEUE_ID: u16 = 703;
pub const MCTS_TOKEN_POSITION: u16 = 838;
pub const MCTS_TOKEN_TIMEOUT_WARNING: u16 = 847;
pub const MCTS_TOKEN_PROFILE_ID: u16 = 855;
pub const MCTS_TOKEN_TIMESTAMP: u16 = 912;
pub const MCTS_TOKEN_STATUS_CODE: u16 = 1053;
pub const MCTS_TOKEN_TASK_FORCE: u16 = 1092;
pub const MCTS_TOKEN_MATCH_LOBBY_STATE: u16 = 1342;
pub const MCTS_TOKEN_PLAYER_LOBBY_STATE: u16 = 1344;
pub const MCTS_TOKEN_COMPEL_FLAG: u16 = 1536;
pub const MCTS_TOKEN_MATCH_COMPOSITION: u16 = 1583;
pub const MCTS_TOKEN_INVITED_MEMBERS: u16 = 1619;
pub const MCTS_TOKEN_QUEUE_STATE: u16 = 1646;
pub const MCTS_TOKEN_LAUNCH_SECONDS: u16 = 1690;
pub const MCTS_TOKEN_INVITE_PRIVILEGES: u16 = 2143;
pub const MCTS_TOKEN_PLAYER_QUEUE_STATE: u16 = 2191;
pub const MCTS_TOKEN_PORTAL_SESSION_ID: u16 = 2287;
