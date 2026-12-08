// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! MCTS Matchmaking, Champion Roster, Match Invitation, and Match Composition frame builders.

#[allow(deprecated)]
use crate::mcts::tokens::MCTS_FUNCTION_ID_ON_MATCH_INVITE;
use crate::mcts::tokens::{
    MAP_GAME_ID_SHOOTING_RANGE, MAP_INSTANCE_ID_SHOOTING_RANGE, MCTS_FUNCTION_ID_CHAMPION_ROSTER,
    MCTS_FUNCTION_ID_MAP_INSTANCE_ASSIGNED, MCTS_FUNCTION_ID_MATCH_INVITATION,
    MCTS_FUNCTION_ID_MATCH_STATUS, MCTS_TOKEN_ACCOUNT_ID, MCTS_TOKEN_BOT_ID,
    MCTS_TOKEN_CHAMPION_ROSTER, MCTS_TOKEN_INVITED_MEMBERS, MCTS_TOKEN_INVITE_PRIVILEGES,
    MCTS_TOKEN_LAUNCH_SECONDS, MCTS_TOKEN_MAP_GAME_ID, MCTS_TOKEN_MAP_HOST_NET_ADDR,
    MCTS_TOKEN_MAP_INSTANCE_ID, MCTS_TOKEN_MATCH_COMPOSITION, MCTS_TOKEN_MATCH_ID,
    MCTS_TOKEN_MATCH_LOBBY_STATE, MCTS_TOKEN_MATCH_QUEUE_ID, MCTS_TOKEN_MEMBERS,
    MCTS_TOKEN_PLAYER_ID, MCTS_TOKEN_PLAYER_LOBBY_STATE, MCTS_TOKEN_PLAYER_QUEUE_STATE,
    MCTS_TOKEN_PORTAL_SESSION_ID, MCTS_TOKEN_POSITION, MCTS_TOKEN_PROFILE_ID,
    MCTS_TOKEN_STATUS_CODE, MCTS_TOKEN_TASK_FORCE, MCTS_TOKEN_TIMEOUT_WARNING,
};
use crate::mcts::wire::CMarshalRowBuilder;

/// Builds an authentic live MCTS match invitation wire frame (`0x423b389a`) with Table 1619.
pub fn create_mcts_match_invitation_frame(
    queue_id: u64,
    match_id: u64,
    timeout_seconds: u32,
    account_id: u32,
) -> Vec<u8> {
    let member_row = CMarshalRowBuilder::new()
        .dword(MCTS_TOKEN_PLAYER_ID, account_id)
        .dword(MCTS_TOKEN_ACCOUNT_ID, account_id);
    CMarshalRowBuilder::new()
        .dword(MCTS_TOKEN_MATCH_LOBBY_STATE, 0)
        .dword(MCTS_TOKEN_LAUNCH_SECONDS, timeout_seconds)
        .qword(MCTS_TOKEN_MATCH_ID, match_id)
        .qword(MCTS_TOKEN_MATCH_QUEUE_ID, queue_id)
        .table(MCTS_TOKEN_INVITED_MEMBERS, vec![member_row])
        .build_rpc_frame(MCTS_FUNCTION_ID_MATCH_INVITATION)
}

/// Builds an authentic live MCTS `Champion Roster` wire frame (`0xdb15d3d7`).
pub fn create_mcts_champion_roster_frame(champions: &[u32]) -> Vec<u8> {
    let rows = champions
        .iter()
        .map(|&champ_id| CMarshalRowBuilder::new().dword(MCTS_TOKEN_BOT_ID, champ_id))
        .collect();
    CMarshalRowBuilder::new()
        .table(MCTS_TOKEN_CHAMPION_ROSTER, rows)
        .build_rpc_frame(MCTS_FUNCTION_ID_CHAMPION_ROSTER)
}

/// Builds an authentic live MCTS `MATCH_STATUS` wire frame (`0x392dcda5`).
pub fn create_mcts_match_status_frame(
    queue_id: u64,
    match_id: u64,
    match_lobby_state: u32,
    launch_seconds: u32,
    player_lobby_state: u32,
    player_queue_state: u32,
) -> Vec<u8> {
    CMarshalRowBuilder::new()
        .dword(MCTS_TOKEN_MATCH_LOBBY_STATE, match_lobby_state)
        .dword(MCTS_TOKEN_LAUNCH_SECONDS, launch_seconds)
        .dword(MCTS_TOKEN_PLAYER_LOBBY_STATE, player_lobby_state)
        .dword(MCTS_TOKEN_PLAYER_QUEUE_STATE, player_queue_state)
        .dword(MCTS_TOKEN_STATUS_CODE, player_queue_state)
        .qword(MCTS_TOKEN_MATCH_ID, match_id)
        .qword(MCTS_TOKEN_MATCH_QUEUE_ID, queue_id)
        .build_rpc_frame(MCTS_FUNCTION_ID_MATCH_STATUS)
}

/// Builds an authentic live MCTS `MATCH_STATUS` wire frame including Table 312 (`DATA_SET_MEMBERS`).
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
    let member_row = CMarshalRowBuilder::new()
        .bool(MCTS_TOKEN_INVITE_PRIVILEGES, false)
        .dword(MCTS_TOKEN_BOT_ID, bot_id)
        .dword(MCTS_TOKEN_POSITION, 0)
        .dword(MCTS_TOKEN_PROFILE_ID, account_id as u32)
        .dword(MCTS_TOKEN_PLAYER_LOBBY_STATE, player_lobby_state)
        .qword(MCTS_TOKEN_PLAYER_ID, account_id);

    CMarshalRowBuilder::new()
        .dword(MCTS_TOKEN_MATCH_LOBBY_STATE, match_lobby_state)
        .dword(MCTS_TOKEN_LAUNCH_SECONDS, launch_seconds)
        .dword(MCTS_TOKEN_PLAYER_LOBBY_STATE, player_lobby_state)
        .dword(MCTS_TOKEN_PLAYER_QUEUE_STATE, player_queue_state)
        .dword(MCTS_TOKEN_STATUS_CODE, player_queue_state)
        .qword(MCTS_TOKEN_MATCH_ID, match_id)
        .qword(MCTS_TOKEN_MATCH_QUEUE_ID, queue_id)
        .table(MCTS_TOKEN_MEMBERS, vec![member_row])
        .build_rpc_frame(MCTS_FUNCTION_ID_MATCH_STATUS)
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

/// Parameterized Map Instance Assignment / Match Composition wire frame (`0x15c61937`).
#[allow(clippy::too_many_arguments)]
pub fn create_mcts_match_composition_frame_for_target(
    match_id: u64,
    queue_id: u32,
    portal_session_id: &str,
    account_id: u64,
    champion_id: u32,
    map_game_id: u32,
    map_instance_id: u64,
    host_ip: [u8; 4],
    host_port: u16,
) -> Vec<u8> {
    debug_assert!(
        portal_session_id.len() <= 0x50,
        "PORTAL_SESSION_ID exceeds 0x50-byte client buffer"
    );
    let comp_row = CMarshalRowBuilder::new()
        .dword(MCTS_TOKEN_BOT_ID, champion_id)
        .dword(MCTS_TOKEN_TASK_FORCE, 1)
        .qword(MCTS_TOKEN_PLAYER_ID, account_id)
        .qword(MCTS_TOKEN_MATCH_ID, match_id)
        .qword(MCTS_TOKEN_MATCH_QUEUE_ID, u64::from(queue_id));

    CMarshalRowBuilder::new()
        .dword(MCTS_TOKEN_MAP_GAME_ID, map_game_id)
        .sockaddr_in(MCTS_TOKEN_MAP_HOST_NET_ADDR, host_ip, host_port)
        .qword(MCTS_TOKEN_MAP_INSTANCE_ID, map_instance_id)
        .table(MCTS_TOKEN_MATCH_COMPOSITION, vec![comp_row])
        .string(MCTS_TOKEN_PORTAL_SESSION_ID, portal_session_id)
        .build_rpc_frame(MCTS_FUNCTION_ID_MAP_INSTANCE_ASSIGNED)
}

/// Builds an authentic live MCTS Map Instance Assignment / Match Composition wire frame (`0x15c61937`).
pub fn create_mcts_match_composition_frame(
    match_id: u64,
    queue_id: u32,
    portal_session_id: &str,
    account_id: u64,
    champion_id: u32,
) -> Vec<u8> {
    create_mcts_match_composition_frame_for_target(
        match_id,
        queue_id,
        portal_session_id,
        account_id,
        champion_id,
        MAP_GAME_ID_SHOOTING_RANGE,
        MAP_INSTANCE_ID_SHOOTING_RANGE as u64,
        [127, 0, 0, 1],
        crate::DEFAULT_GAME_PORT,
    )
}

/// Builds a legacy MCTS `ON_MATCH_INVITE` (MATCH_EXPIRED_INVITE) wire frame (`0x1ad4a846`).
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
    CMarshalRowBuilder::new()
        .bool(MCTS_TOKEN_TIMEOUT_WARNING, warning)
        .dword(MCTS_TOKEN_LAUNCH_SECONDS, timeout_seconds)
        .qword(MCTS_TOKEN_MATCH_ID, match_id)
        .qword(MCTS_TOKEN_MATCH_QUEUE_ID, queue_id)
        .build_rpc_frame(MCTS_FUNCTION_ID_ON_MATCH_INVITE)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mcts::tokens::BOT_ID_FERNANDO;
    use crate::mcts::wire::CMarshalRowReader;

    #[test]
    fn test_create_mcts_champion_roster_frame_structure() {
        let champs = [1026, 1024, 1025, 1027];
        let frame = create_mcts_champion_roster_frame(&champs);
        assert_eq!(frame.len(), 57);

        let dec = CMarshalRowReader::decode_frame(&frame).unwrap();
        assert_eq!(dec.rpc.function_id, MCTS_FUNCTION_ID_CHAMPION_ROSTER);
        let rows = dec.rpc.row.get_table(MCTS_TOKEN_CHAMPION_ROSTER).unwrap();
        assert_eq!(rows.len(), 4);
        for (row, &expected) in rows.iter().zip(champs.iter()) {
            assert_eq!(row.get_u32(MCTS_TOKEN_BOT_ID), Some(expected));
        }
    }

    #[test]
    fn test_create_mcts_match_status_and_members_structure() {
        let frame = create_mcts_match_status_frame(434, 878850364, 1, 120, 5, 7);
        assert_eq!(frame.len(), 65);
        let dec = CMarshalRowReader::decode_frame(&frame).unwrap();
        assert_eq!(dec.rpc.function_id, MCTS_FUNCTION_ID_MATCH_STATUS);
        assert_eq!(dec.rpc.row.total_fields, 7);
        assert_eq!(dec.rpc.row.get_u32(MCTS_TOKEN_MATCH_LOBBY_STATE), Some(1));
        assert_eq!(dec.rpc.row.get_u32(MCTS_TOKEN_LAUNCH_SECONDS), Some(120));
        assert_eq!(dec.rpc.row.get_u32(MCTS_TOKEN_PLAYER_LOBBY_STATE), Some(5));
        assert_eq!(dec.rpc.row.get_u32(MCTS_TOKEN_PLAYER_QUEUE_STATE), Some(7));
        assert_eq!(dec.rpc.row.get_u32(MCTS_TOKEN_STATUS_CODE), Some(7));
        assert_eq!(dec.rpc.row.get_u64(MCTS_TOKEN_MATCH_ID), Some(878850364));
        assert_eq!(dec.rpc.row.get_u64(MCTS_TOKEN_MATCH_QUEUE_ID), Some(434));

        assert_eq!(BOT_ID_FERNANDO, 2285);
        let mframe = create_mcts_match_status_with_members_frame(
            434,
            878850364,
            10,
            0,
            5,
            7,
            8302401,
            BOT_ID_FERNANDO,
        );
        assert_eq!(mframe.len(), 116);
        let mdec = CMarshalRowReader::decode_frame(&mframe).unwrap();
        assert_eq!(mdec.rpc.row.total_fields, 8);
        let members = mdec.rpc.row.get_table(MCTS_TOKEN_MEMBERS).unwrap();
        assert_eq!(members.len(), 1);
        assert_eq!(
            members[0].get_bool(MCTS_TOKEN_INVITE_PRIVILEGES),
            Some(false)
        );
        assert_eq!(members[0].get_u32(MCTS_TOKEN_BOT_ID), Some(BOT_ID_FERNANDO));
        assert_eq!(members[0].get_u32(MCTS_TOKEN_POSITION), Some(0));
        assert_eq!(members[0].get_u32(MCTS_TOKEN_PROFILE_ID), Some(8302401));
        assert_eq!(members[0].get_u32(MCTS_TOKEN_PLAYER_LOBBY_STATE), Some(5));
        assert_eq!(members[0].get_u64(MCTS_TOKEN_PLAYER_ID), Some(8302401));
    }

    #[test]
    #[allow(deprecated)]
    fn test_create_mcts_invitation_and_composition_frames() {
        let inv = create_mcts_match_invitation_frame(434, 878850364, 30, 8302401);
        assert_eq!(inv.len(), 69);
        let idec = CMarshalRowReader::decode_frame(&inv).unwrap();
        assert_eq!(idec.rpc.function_id, MCTS_FUNCTION_ID_MATCH_INVITATION);
        let invited = idec.rpc.row.get_table(MCTS_TOKEN_INVITED_MEMBERS).unwrap();
        assert_eq!(invited[0].get_u32(MCTS_TOKEN_PLAYER_ID), Some(8302401));
        assert_eq!(invited[0].get_u32(MCTS_TOKEN_ACCOUNT_ID), Some(8302401));

        let legacy = create_mcts_on_match_invite_frame(434, 878850364, 30, false);
        assert_eq!(legacy.len(), 46);
        let ldec = CMarshalRowReader::decode_frame(&legacy).unwrap();
        assert_eq!(ldec.rpc.function_id, MCTS_FUNCTION_ID_ON_MATCH_INVITE);
        assert_eq!(
            ldec.rpc.row.get_bool(MCTS_TOKEN_TIMEOUT_WARNING),
            Some(false)
        );

        let portal = "IMMORTAL_SHOOTING_RANGE_PORTAL_SESSION";
        let comp = create_mcts_match_composition_frame(
            878850364,
            434,
            portal,
            109775243102792335,
            BOT_ID_FERNANDO,
        );
        assert_eq!(comp.len(), 4 + 97 + portal.len());
        let cdec = CMarshalRowReader::decode_frame(&comp).unwrap();
        assert_eq!(cdec.rpc.function_id, MCTS_FUNCTION_ID_MAP_INSTANCE_ASSIGNED);
        assert_eq!(
            cdec.rpc.row.get_u32(MCTS_TOKEN_MAP_GAME_ID),
            Some(MAP_GAME_ID_SHOOTING_RANGE)
        );
        assert_eq!(
            cdec.rpc.row.get_bytes8(MCTS_TOKEN_MAP_HOST_NET_ADDR),
            Some([0x02, 0x00, 0x1e, 0x61, 127, 0, 0, 1])
        );
        assert_eq!(
            cdec.rpc.row.get_u64(MCTS_TOKEN_MAP_INSTANCE_ID),
            Some(MAP_INSTANCE_ID_SHOOTING_RANGE as u64)
        );
        assert_eq!(
            cdec.rpc.row.get_str(MCTS_TOKEN_PORTAL_SESSION_ID),
            Some(portal)
        );
        let crow = &cdec
            .rpc
            .row
            .get_table(MCTS_TOKEN_MATCH_COMPOSITION)
            .unwrap()[0];
        assert_eq!(crow.get_u32(MCTS_TOKEN_BOT_ID), Some(BOT_ID_FERNANDO));
        assert_eq!(crow.get_u32(MCTS_TOKEN_TASK_FORCE), Some(1));
        assert_eq!(crow.get_u64(MCTS_TOKEN_PLAYER_ID), Some(109775243102792335));
    }
}
