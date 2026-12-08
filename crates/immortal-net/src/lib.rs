// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! # Immortal Net
//! Cleanroom Unreal Engine 3 bit-packed bunch protocol parser, control channel state
//! machine, and MCTS auth gateway protocol definitions.

pub mod bitstream;
pub mod error;
pub mod framing;
pub mod mcts;
pub mod udp;

/// Backwards-compatible module alias for `udp::actor` (until Wave 3 cleanup).
pub mod actor_channel {
    pub use crate::udp::actor::*;
}

/// Backwards-compatible module alias for UDP transport/bunch codecs (until Wave 3 cleanup).
pub mod bunch {
    pub use crate::bitstream::MAX_FSTRING_LEN;
    pub use crate::udp::control_msg::*;
    pub use crate::udp::cpack_udp::CPACK_OP_BUNCH;
    pub use crate::udp::handshake::*;
    pub use crate::udp::packet::*;
    pub use crate::udp::pcom_prefix::*;
}

/// Backwards-compatible module alias for `udp::cpack_udp` + `udp::crypto` (until Wave 3 cleanup).
pub mod udp_framing {
    pub use crate::udp::cpack_udp::*;
    pub use crate::udp::crypto::{hmac_sha256, sha256};
}

/// Backwards-compatible module alias for legacy MCTS `marshal` types (until Wave 3 cleanup).
pub mod marshal {
    pub use crate::mcts::legacy_login::*;
    pub use crate::mcts::legacy_marshal::*;
}

/// Backwards-compatible module alias for `mcts::{tokens,blobs,frames}` and UDP `marshal_pkg` (until Wave 3 cleanup).
#[allow(deprecated)]
pub mod mcts_handshake {
    pub use crate::mcts::blobs::*;
    pub use crate::mcts::frames::*;
    pub use crate::mcts::tokens::*;
    pub use crate::udp::marshal_pkg::*;
}

/// Backwards-compatible module alias for `mcts::gateway` (until Wave 3 cleanup).
pub mod gateway {
    pub use crate::mcts::gateway::*;
}

pub use bitstream::{
    strip_stop_bit, ue3_handshake_crc, ue3_str_crc, BitReader, BitWriter, HANDSHAKE_CRC_SALT,
    MAX_FSTRING_LEN, UE3_CRC32_POLY,
};
pub type FBitWriter = BitWriter;
pub type FBitReader<'a> = BitReader<'a>;

pub use error::{NetError, PcomError};
pub use framing::{CPackFrame, MagicToken, HEADER_LEN, MAX_PAYLOAD_LEN};

#[allow(deprecated)]
pub use mcts::{
    create_default_inventory, create_mcts_champion_roster_frame, create_mcts_change_map_frame,
    create_mcts_launch_map_instance_frame, create_mcts_login_response_frame,
    create_mcts_map_transition_frame, create_mcts_match_composition_frame,
    create_mcts_match_composition_frame_for_target, create_mcts_match_invitation_frame,
    create_mcts_match_status_frame, create_mcts_match_status_with_members_frame,
    create_mcts_match_status_with_queue_and_members_frame, create_mcts_on_match_invite_frame,
    create_mcts_player_svc_change_map_frame, create_mcts_queue_definition_frame,
    create_mcts_queue_state_update_frame, create_mcts_queue_status_frame, AuthGateway,
    AuthGatewayConfig, AuthGatewayHandle, CMarshalMessage, CMarshalRowBuilder, CMarshalRowReader,
    ChampionRosterEntry, DeckEntry, DecodedMarshalRow, DecodedMctsFrame, DecodedMctsRpc,
    DeviceEntry, DirectLaunchPolicy, FieldValue, InventoryResponse, LoginRequest, LoginResponse,
    MarshalField, MatchTicket, PostLoginDispatch, RowSetCodec, RowSetEntry, BOT_ID_FERNANDO,
    BOT_ID_VIKTOR, CHAMPION_CASSIE, CHAMPION_FERNANDO, CHAMPION_VIKTOR, CHUNK1_HANDSHAKE,
    CHUNK2_ACK, CHUNK3_SESSION, DECK_FERNANDO_STARTER, DEVICE_FERNANDO_FLAME_LANCE,
    FERNANDO_BOT_ID, FUNCTION_ID_ON_LOGIN_RESPONSE, FUNCTION_ID_SEND_LOGIN,
    LEGACY_GATEWAY_FERNANDO_BOT_ID, MAP_GAME_ID_SHOOTING_RANGE, MAP_INSTANCE_ID_SHOOTING_RANGE,
    MCTS_CHAMPION_SELECT_ACK_FRAME, MCTS_CLIENT_AUTH_REQUEST_FLAGS, MCTS_CLIENT_AUTH_REQUEST_LEN,
    MCTS_CLIENT_CRYPTO_TICKET_FLAGS, MCTS_CLIENT_CRYPTO_TICKET_LEN,
    MCTS_FUNCTION_ID_CHAMPION_ROSTER, MCTS_FUNCTION_ID_CHANGE_MAP,
    MCTS_FUNCTION_ID_MAP_INSTANCE_ASSIGNED, MCTS_FUNCTION_ID_MAP_TRANSITION,
    MCTS_FUNCTION_ID_MATCH_INVITATION, MCTS_FUNCTION_ID_MATCH_STATUS,
    MCTS_FUNCTION_ID_ON_LOGIN_RESPONSE, MCTS_FUNCTION_ID_ON_MATCH_INVITE,
    MCTS_FUNCTION_ID_ON_MATCH_STATUS, MCTS_FUNCTION_ID_PLAYER_SVC_CHANGE_MAP,
    MCTS_FUNCTION_ID_PLAYER_SVC_CHANGE_MAP_BE, MCTS_FUNCTION_ID_PLAYER_SVC_CHANGE_MAP_LE,
    MCTS_FUNCTION_ID_PLAYER_SVC_LAUNCH_MAP_INSTANCE, MCTS_FUNCTION_ID_QUERY_SERVERS,
    MCTS_FUNCTION_ID_QUEUE_STATE_UPDATE, MCTS_FUNCTION_ID_QUEUE_STATUS,
    MCTS_FUNCTION_ID_RECEIVE_CHANGE_MAP, MCTS_FUNCTION_ID_TERMINATE_SESSION, MCTS_HANDSHAKE_CHUNK1,
    MCTS_HANDSHAKE_CHUNK2_ACK, MCTS_HANDSHAKE_CHUNK3_SESSION, MCTS_HELLO_RESPONSE_FRAME,
    MCTS_HELLO_RESPONSE_PAYLOAD, MCTS_TOKEN_ACCOUNT_ID, MCTS_TOKEN_BOT_ID,
    MCTS_TOKEN_CHAMPION_ROSTER, MCTS_TOKEN_COMPEL_FLAG, MCTS_TOKEN_INVITED_MEMBERS,
    MCTS_TOKEN_INVITE_PRIVILEGES, MCTS_TOKEN_LAUNCH_SECONDS, MCTS_TOKEN_MAP_GAME_ID,
    MCTS_TOKEN_MAP_HOST_NET_ADDR, MCTS_TOKEN_MAP_INSTANCE_ID, MCTS_TOKEN_MATCH_COMPOSITION,
    MCTS_TOKEN_MATCH_ID, MCTS_TOKEN_MATCH_LOBBY_STATE, MCTS_TOKEN_MATCH_QUEUE_ID,
    MCTS_TOKEN_MEMBERS, MCTS_TOKEN_PLAYER_ID, MCTS_TOKEN_PLAYER_LOBBY_STATE,
    MCTS_TOKEN_PLAYER_QUEUE_STATE, MCTS_TOKEN_PORTAL_SESSION_ID, MCTS_TOKEN_POSITION,
    MCTS_TOKEN_PROFILE_ID, MCTS_TOKEN_QUEUE_ACTIVE, MCTS_TOKEN_QUEUE_CATEGORY,
    MCTS_TOKEN_QUEUE_STATE, MCTS_TOKEN_QUEUE_STATUS, MCTS_TOKEN_STATUS_CODE, MCTS_TOKEN_TASK_FORCE,
    MCTS_TOKEN_TIMEOUT_WARNING, MCTS_TOKEN_TIMESTAMP, MCTS_WIRE_FLAG_CHUNK, TOKEN_ACCOUNT_ID,
    TOKEN_CHAMPION_ROSTER, TOKEN_DECK_LOADOUTS, TOKEN_MATCH_TICKET, TOKEN_SESSION_TOKEN,
    TOKEN_STATUS, TOKEN_WEAPON_DEVICES, VIKTOR_BOT_ID,
};

pub use udp::{
    current_time_millis, encode_combat_message_marshal, encode_send_inventory_marshal, hmac_sha256,
    parse_cpack_udp, read_net_name, read_object_ref, sha256, write_net_name, write_object_ref,
    ActorBunch, ActorBunchCodec, ActorOpenHeader, ActorSpawnLayout, Bunch, BunchFlags, BunchHeader,
    CPackUdpPacket, ClassNetCacheView, CombatMessagePayload, ControlChannelHandshake,
    ControlMessage, DedicatedControlFrame, FInBunch, HandshakePhase, HelloRecvReply, HelloSend,
    InventoryMarshalRow, NetFieldKind, NetFieldSchema, NetName, NetPropertyType, NetRpcParam,
    NetStructField, NetStructFieldValue, NetStructKind, NetValue, NmtDownloadMgr, NmtHave, NmtUses,
    NmtUsesOpt, NmtUsesOptEx, ObjectRef, PackageMapLevel, PcomPrefix, PingRecv, PingSend,
    ReplicatedItem, RpcParamValue, Ue3ChannelType, Ue3Packet, ACTOR_CHANNEL_INDEX, CHTYPE_MAX,
    CONTROL_CHANNEL_INDEX, CPACK_OP_BUNCH, CPACK_OP_HELLO_REPLY, CPACK_OP_HELLO_SEND,
    CPACK_OP_PING_RECV, CPACK_OP_PING_SEND, DEDICATED_PREFIX_LEN, DEFAULT_ENGINE_MIN_NET_VERSION,
    DEFAULT_ENGINE_NET_VERSION, DEFAULT_GAME_CLASS, DEFAULT_HANDSHAKE_CHALLENGE, DEFAULT_HMAC_KEY,
    DEFAULT_MAX_PACKET, DEFAULT_MAX_PACKET_BITS, DEFAULT_NET_SPEED, DEFAULT_SHOOTING_RANGE_LEVEL,
    DEFAULT_SHOOTING_RANGE_MAP, EXUDP_MAX_PACKET_BITS, FUNCTION_ID_COMBAT_MESSAGE,
    FUNCTION_ID_SEND_INVENTORY, HELLO_FULL_LEN, HELLO_HMAC_OFFSET, HELLO_MIN_LEN,
    HELLO_PAYLOAD_LEN, HELLO_PAYLOAD_OFFSET, MARSHAL_CHANNEL_INDEX, MAX_ALLOWED_PACKET_BITS,
    MAX_CHANNELS, MAX_CHSEQUENCE, MAX_DYNAMIC_CHANNEL_INDEX, MAX_NETNAME_INDEX, MAX_PACKETID,
    MAX_STATIC_OBJECT_INDEX, MAX_STRUCT_DEPTH, NEGOTIATED_MTU, NMT_ACTOR_CHANNEL_FAILURE,
    NMT_CHALLENGE, NMT_CLIENT_AUTH_REQUEST, NMT_DOWNLOAD_MGR, NMT_FAILURE, NMT_HANDSHAKE_CHALLENGE,
    NMT_HANDSHAKE_COMPLETE, NMT_HANDSHAKE_RESPONSE, NMT_HANDSHAKE_START, NMT_HAVE, NMT_HELLO,
    NMT_JOIN, NMT_JOIN_SPLIT, NMT_LOGIN, NMT_MAP_LOADED, NMT_MARSHAL_PACKAGE, NMT_NETSPEED,
    NMT_PLAY_TIME, NMT_REDIRECT, NMT_SERVER_AUTH_REQUEST, NMT_TIME_LAPSE, NMT_UPGRADE, NMT_USES,
    NMT_USES_OPT, NMT_USES_OPT_EX, NMT_WELCOME, PCOM_PREFIX_LEN, SESSION_TOKEN_LEN,
    SUBFLAG_SEQUENCED, SUBFLAG_UNSEQUENCED, VOICE_CHANNEL_INDEX,
};

pub const DEFAULT_GAME_PORT: u16 = 7777;
pub const DEFAULT_AUTH_PORT: u16 = 9000;

/// Unified 1-based UE3 channel type (`CHTYPE_Control = 1..=5`).
pub type ChannelType = Ue3ChannelType;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_ports() {
        assert_eq!(DEFAULT_GAME_PORT, 7777);
        assert_eq!(DEFAULT_AUTH_PORT, 9000);
    }
}
