// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! MCTS Map Travel, `ChangeMap`, and `LaunchMapInstance` frame builders.

use crate::mcts::tokens::{
    MCTS_FUNCTION_ID_CHANGE_MAP, MCTS_FUNCTION_ID_MAP_TRANSITION,
    MCTS_FUNCTION_ID_PLAYER_SVC_CHANGE_MAP, MCTS_FUNCTION_ID_PLAYER_SVC_LAUNCH_MAP_INSTANCE,
    MCTS_TOKEN_COMPEL_FLAG, MCTS_TOKEN_MAP_GAME_ID, MCTS_TOKEN_MAP_INSTANCE_ID,
    MCTS_TOKEN_MATCH_ID,
};
use crate::mcts::wire::CMarshalRowBuilder;

/// Builds an authentic live MCTS `ChangeMap` wire frame (`0x847de68b`) for `CMctsNetwork`.
pub fn create_mcts_change_map_frame(
    map_game_id: u32,
    map_instance_id: u64,
    compel: bool,
) -> Vec<u8> {
    CMarshalRowBuilder::new()
        .bool(MCTS_TOKEN_COMPEL_FLAG, compel)
        .dword(MCTS_TOKEN_MAP_GAME_ID, map_game_id)
        .qword(MCTS_TOKEN_MAP_INSTANCE_ID, map_instance_id)
        .build_rpc_frame(MCTS_FUNCTION_ID_CHANGE_MAP)
}

/// Builds an authentic live MCTS `PLAYER_SVC_CHANGE_MAP` wire frame (`0xae90091f`).
pub fn create_mcts_player_svc_change_map_frame(
    map_game_id: u32,
    map_instance_id: u64,
    is_standalone: bool,
) -> Vec<u8> {
    CMarshalRowBuilder::new()
        .bool(1116, is_standalone)
        .dword(MCTS_TOKEN_MAP_GAME_ID, map_game_id)
        .qword(MCTS_TOKEN_MAP_INSTANCE_ID, map_instance_id)
        .build_rpc_frame(MCTS_FUNCTION_ID_PLAYER_SVC_CHANGE_MAP)
}

/// Builds an authentic live MCTS `PLAYER_SVC_LAUNCH_MAP_INSTANCE` wire frame (`0x4bee2ed8`).
pub fn create_mcts_launch_map_instance_frame(
    queue_id: u32,
    match_id: u64,
    timeout_secs: u32,
    ip: [u8; 4],
    port: u16,
) -> Vec<u8> {
    CMarshalRowBuilder::new()
        .dword(721, queue_id)
        .dword(1839, timeout_secs)
        .qword(25, 0)
        .qword(MCTS_TOKEN_MATCH_ID, match_id)
        .sockaddr_in(877, ip, port)
        .build_rpc_frame(MCTS_FUNCTION_ID_PLAYER_SVC_LAUNCH_MAP_INSTANCE)
}

/// Builds an authentic live MCTS map transition / session termination wire frame (`0xe621824e`).
pub fn create_mcts_map_transition_frame(
    map_game_id: u32,
    map_instance_id: u64,
    is_standalone: bool,
) -> Vec<u8> {
    CMarshalRowBuilder::new()
        .bool(1116, is_standalone)
        .dword(MCTS_TOKEN_MAP_GAME_ID, map_game_id)
        .qword(MCTS_TOKEN_MAP_INSTANCE_ID, map_instance_id)
        .build_rpc_frame(MCTS_FUNCTION_ID_MAP_TRANSITION)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mcts::tokens::MCTS_FUNCTION_ID_RECEIVE_CHANGE_MAP;
    use crate::mcts::wire::CMarshalRowReader;

    #[test]
    fn test_create_mcts_change_map_and_transition_frames() {
        let frame = create_mcts_change_map_frame(1615, 1282927737, true);
        assert_eq!(frame.len(), 36);
        let dec = CMarshalRowReader::decode_frame(&frame).unwrap();
        assert_eq!(dec.rpc.function_id, MCTS_FUNCTION_ID_CHANGE_MAP);
        assert_eq!(dec.rpc.function_id, MCTS_FUNCTION_ID_RECEIVE_CHANGE_MAP);
        assert_eq!(dec.rpc.row.get_bool(MCTS_TOKEN_COMPEL_FLAG), Some(true));
        assert_eq!(dec.rpc.row.get_u32(MCTS_TOKEN_MAP_GAME_ID), Some(1615));
        assert_eq!(
            dec.rpc.row.get_u64(MCTS_TOKEN_MAP_INSTANCE_ID),
            Some(1282927737)
        );

        let svc = create_mcts_player_svc_change_map_frame(1615, 1282927737, false);
        assert_eq!(svc.len(), 36);
        let sdec = CMarshalRowReader::decode_frame(&svc).unwrap();
        assert_eq!(sdec.rpc.function_id, MCTS_FUNCTION_ID_PLAYER_SVC_CHANGE_MAP);
        assert_eq!(sdec.rpc.row.get_bool(1116), Some(false));

        let trans = create_mcts_map_transition_frame(1615, 1282927737, false);
        assert_eq!(trans.len(), 36);
        let tdec = CMarshalRowReader::decode_frame(&trans).unwrap();
        assert_eq!(tdec.rpc.function_id, MCTS_FUNCTION_ID_MAP_TRANSITION);
        assert_eq!(tdec.rpc.row.get_bool(1116), Some(false));
        assert_eq!(tdec.rpc.row.get_u32(MCTS_TOKEN_MAP_GAME_ID), Some(1615));
        assert_eq!(
            tdec.rpc.row.get_u64(MCTS_TOKEN_MAP_INSTANCE_ID),
            Some(1282927737)
        );
    }

    #[test]
    fn test_create_mcts_launch_map_instance_frame_structure() {
        let frame = create_mcts_launch_map_instance_frame(434, 878850364, 60, [127, 0, 0, 1], 7777);
        assert_eq!(frame.len(), 57);
        let dec = CMarshalRowReader::decode_frame(&frame).unwrap();
        assert_eq!(
            dec.rpc.function_id,
            MCTS_FUNCTION_ID_PLAYER_SVC_LAUNCH_MAP_INSTANCE
        );
        assert_eq!(dec.rpc.row.total_fields, 5);
        assert_eq!(dec.rpc.row.get_u32(721), Some(434));
        assert_eq!(dec.rpc.row.get_u32(1839), Some(60));
        assert_eq!(dec.rpc.row.get_u64(25), Some(0));
        assert_eq!(dec.rpc.row.get_u64(MCTS_TOKEN_MATCH_ID), Some(878850364));
        assert_eq!(
            dec.rpc.row.get_bytes8(877),
            Some([0x02, 0x00, 0x1e, 0x61, 127, 0, 0, 1])
        );
    }
}
