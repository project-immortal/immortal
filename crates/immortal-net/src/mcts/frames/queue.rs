// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! MCTS Queue catalog (`QUERY_SERVERS`) and queue state frame builders.

use crate::mcts::tokens::{
    MCTS_FUNCTION_ID_QUERY_SERVERS, MCTS_FUNCTION_ID_QUEUE_STATE_UPDATE,
    MCTS_FUNCTION_ID_QUEUE_STATUS, MCTS_TOKEN_INVITED_MEMBERS, MCTS_TOKEN_MAP_GAME_ID,
    MCTS_TOKEN_MATCH_ID, MCTS_TOKEN_MATCH_QUEUE_ID, MCTS_TOKEN_QUEUE_ACTIVE,
    MCTS_TOKEN_QUEUE_CATEGORY, MCTS_TOKEN_QUEUE_STATE, MCTS_TOKEN_QUEUE_STATUS,
};
use crate::mcts::wire::CMarshalRowBuilder;

/// Builds an authentic live MCTS `QUEUE_STATUS` / `SERVER_STATUS` wire frame (`0x2cdbafe1`)
/// containing Table 242 (`MFIELD_QUEUE_STATUS`).
pub fn create_mcts_queue_status_frame(queue_id: u64, queue_state: u32, timestamp: u32) -> Vec<u8> {
    let _ = timestamp;
    let row = CMarshalRowBuilder::new()
        .dword(MCTS_TOKEN_QUEUE_ACTIVE, 1)
        .dword(MCTS_TOKEN_QUEUE_STATE, queue_state)
        .qword(MCTS_TOKEN_MATCH_QUEUE_ID, queue_id);
    CMarshalRowBuilder::new()
        .table(MCTS_TOKEN_QUEUE_STATUS, vec![row])
        .build_rpc_frame(MCTS_FUNCTION_ID_QUEUE_STATUS)
}

/// Builds an authentic live MCTS Queue Definition frame (`0xaf434825`)
/// that populates `std::map<uint32_t, CMctsQueue*>` in `MctsInterface.dll`.
pub fn create_mcts_queue_definition_frame(
    queue_id: u64,
    map_game_id: u32,
    queue_state: u32,
) -> Vec<u8> {
    let map_row = CMarshalRowBuilder::new().dword(MCTS_TOKEN_MAP_GAME_ID, map_game_id);
    let queue_row = CMarshalRowBuilder::new()
        .dword(MCTS_TOKEN_QUEUE_ACTIVE, 1)
        .dword(MCTS_TOKEN_QUEUE_STATE, queue_state)
        .qword(MCTS_TOKEN_MATCH_QUEUE_ID, queue_id);
    CMarshalRowBuilder::new()
        .dword(MCTS_TOKEN_QUEUE_CATEGORY, 1)
        .table(MCTS_TOKEN_INVITED_MEMBERS, vec![map_row])
        .table(MCTS_TOKEN_QUEUE_STATUS, vec![queue_row])
        .build_rpc_frame(MCTS_FUNCTION_ID_QUERY_SERVERS)
}

/// Builds an authentic live MCTS queue state update wire frame (`0x39d5ce77`).
pub fn create_mcts_queue_state_update_frame(
    match_id: u64,
    queue_id: u64,
    queue_state: u32,
) -> Vec<u8> {
    let row = CMarshalRowBuilder::new()
        .dword(MCTS_TOKEN_QUEUE_STATE, queue_state)
        .qword(MCTS_TOKEN_MATCH_ID, match_id)
        .qword(MCTS_TOKEN_MATCH_QUEUE_ID, queue_id);
    CMarshalRowBuilder::new()
        .table(MCTS_TOKEN_QUEUE_STATUS, vec![row])
        .build_rpc_frame(MCTS_FUNCTION_ID_QUEUE_STATE_UPDATE)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mcts::wire::CMarshalRowReader;

    #[test]
    fn test_create_mcts_queue_status_frame_structure() {
        let frame = create_mcts_queue_status_frame(434, 2, 0);
        assert_eq!(frame.len(), 45);

        let decoded = CMarshalRowReader::decode_frame(&frame).unwrap();
        assert_eq!(decoded.flags, 0x0000);
        assert_eq!(decoded.rpc.function_id, MCTS_FUNCTION_ID_QUEUE_STATUS);
        assert_eq!(decoded.rpc.row.total_fields, 1);

        let rows = decoded.rpc.row.get_table(MCTS_TOKEN_QUEUE_STATUS).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].get_u32(MCTS_TOKEN_QUEUE_ACTIVE), Some(1));
        assert_eq!(rows[0].get_u32(MCTS_TOKEN_QUEUE_STATE), Some(2));
        assert_eq!(rows[0].get_u64(MCTS_TOKEN_MATCH_QUEUE_ID), Some(434));
    }

    #[test]
    fn test_create_mcts_queue_definition_frame_structure() {
        let frame = create_mcts_queue_definition_frame(434, 1615, 0);
        assert_eq!(frame.len(), 67);

        let decoded = CMarshalRowReader::decode_frame(&frame).unwrap();
        assert_eq!(decoded.flags, 0x0000);
        assert_eq!(decoded.rpc.function_id, MCTS_FUNCTION_ID_QUERY_SERVERS);
        assert_eq!(decoded.rpc.row.total_fields, 3);
        assert_eq!(decoded.rpc.row.get_u32(MCTS_TOKEN_QUEUE_CATEGORY), Some(1));

        let maps = decoded
            .rpc
            .row
            .get_table(MCTS_TOKEN_INVITED_MEMBERS)
            .unwrap();
        assert_eq!(maps.len(), 1);
        assert_eq!(maps[0].get_u32(MCTS_TOKEN_MAP_GAME_ID), Some(1615));

        let qs = decoded.rpc.row.get_table(MCTS_TOKEN_QUEUE_STATUS).unwrap();
        assert_eq!(qs.len(), 1);
        assert_eq!(qs[0].get_u32(MCTS_TOKEN_QUEUE_ACTIVE), Some(1));
        assert_eq!(qs[0].get_u32(MCTS_TOKEN_QUEUE_STATE), Some(0));
        assert_eq!(qs[0].get_u64(MCTS_TOKEN_MATCH_QUEUE_ID), Some(434));

        let launching = create_mcts_queue_definition_frame(434, 1615, 7);
        let launching_dec = CMarshalRowReader::decode_frame(&launching).unwrap();
        let launching_qs = launching_dec
            .rpc
            .row
            .get_table(MCTS_TOKEN_QUEUE_STATUS)
            .unwrap();
        assert_eq!(launching_qs[0].get_u32(MCTS_TOKEN_QUEUE_STATE), Some(7));
    }

    #[test]
    fn test_create_mcts_queue_state_update_frame_structure() {
        let frame = create_mcts_queue_state_update_frame(878850364, 434, 7);
        assert_eq!(frame.len(), 49);

        let decoded = CMarshalRowReader::decode_frame(&frame).unwrap();
        assert_eq!(decoded.flags, 0x0000);
        assert_eq!(decoded.rpc.function_id, MCTS_FUNCTION_ID_QUEUE_STATE_UPDATE);

        let rows = decoded.rpc.row.get_table(MCTS_TOKEN_QUEUE_STATUS).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].get_u32(MCTS_TOKEN_QUEUE_STATE), Some(7));
        assert_eq!(rows[0].get_u64(MCTS_TOKEN_MATCH_ID), Some(878850364));
        assert_eq!(rows[0].get_u64(MCTS_TOKEN_MATCH_QUEUE_ID), Some(434));
    }
}
