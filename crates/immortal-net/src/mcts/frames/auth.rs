// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! MCTS Authentication (`OnLoginResponse`) frame builder.

use crate::mcts::tokens::{
    MCTS_FUNCTION_ID_ON_LOGIN_RESPONSE, MCTS_TOKEN_ACCOUNT_ID, MCTS_TOKEN_PLAYER_ID,
};
use crate::mcts::wire::CMarshalRowBuilder;

/// Builds an authentic live MCTS `OnLoginResponse` wire frame for `CMctsNetwork::OnLoginResponse`.
pub fn create_mcts_login_response_frame(
    account_id: u64,
    player_name: &str,
    session_token: &str,
) -> Vec<u8> {
    CMarshalRowBuilder::new()
        .bool(2, true)
        .dword(3, 0)
        .dword(739, 60)
        .qword(MCTS_TOKEN_PLAYER_ID, account_id)
        .qword(MCTS_TOKEN_ACCOUNT_ID, account_id)
        .string(7, session_token)
        .string(758, player_name)
        .build_rpc_frame(MCTS_FUNCTION_ID_ON_LOGIN_RESPONSE)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mcts::wire::CMarshalRowReader;

    #[test]
    fn test_create_mcts_login_response_frame_structure() {
        let frame = create_mcts_login_response_frame(10001, "Fernando", "IMMORTAL_SESSION_001");
        assert_eq!(frame.len(), 92);

        let decoded = CMarshalRowReader::decode_frame(&frame).unwrap();
        assert_eq!(decoded.flags, 0x0000);
        assert_eq!(decoded.rpc.function_id, MCTS_FUNCTION_ID_ON_LOGIN_RESPONSE);
        assert_eq!(decoded.rpc.row.total_fields, 7);
        assert_eq!(decoded.rpc.row.get_bool(2), Some(true));
        assert_eq!(decoded.rpc.row.get_u32(3), Some(0));
        assert_eq!(decoded.rpc.row.get_u32(739), Some(60));
        assert_eq!(decoded.rpc.row.get_u64(11), Some(10001));
        assert_eq!(decoded.rpc.row.get_u64(26), Some(10001));
        assert_eq!(decoded.rpc.row.get_str(7), Some("IMMORTAL_SESSION_001"));
        assert_eq!(decoded.rpc.row.get_str(758), Some("Fernando"));
    }

    #[test]
    fn test_create_mcts_login_response_frame_custom_parameters() {
        let frame = create_mcts_login_response_frame(8302401, "Cassie", "DEV_TOKEN_42");
        let decoded = CMarshalRowReader::decode_frame(&frame).unwrap();
        assert_eq!(decoded.rpc.row.get_u64(11), Some(8302401));
        assert_eq!(decoded.rpc.row.get_u64(26), Some(8302401));
        assert_eq!(decoded.rpc.row.get_str(7), Some("DEV_TOKEN_42"));
        assert_eq!(decoded.rpc.row.get_str(758), Some("Cassie"));
    }
}
