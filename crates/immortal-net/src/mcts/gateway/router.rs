// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! MCTS post-login `func_id` RPC dispatcher and explicit `DirectLaunchPolicy`.

use crate::framing::MAX_PAYLOAD_LEN;
use crate::mcts::gateway::AuthGatewayConfig;
use crate::mcts::tokens::{
    BOT_ID_VIKTOR, MCTS_FUNCTION_ID_CHANGE_MAP, MCTS_FUNCTION_ID_PLAYER_SVC_CHANGE_MAP,
    MCTS_FUNCTION_ID_QUERY_SERVERS, MCTS_TOKEN_BOT_ID, MCTS_TOKEN_MAP_GAME_ID,
    MCTS_TOKEN_MATCH_QUEUE_ID, MCTS_TOKEN_QUEUE_CATEGORY,
};
use crate::mcts::wire::CMarshalRowReader;

/// Explicit policy governing when post-login client frames trigger reactive map launch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DirectLaunchPolicy {
    pub min_post_login_frames: usize,
    pub max_chunk_len: usize,
    pub launch_on_map_request: bool,
}

impl Default for DirectLaunchPolicy {
    fn default() -> Self {
        Self {
            min_post_login_frames: 5,
            max_chunk_len: MAX_PAYLOAD_LEN,
            launch_on_map_request: true,
        }
    }
}

impl DirectLaunchPolicy {
    /// Evaluates whether a post-login frame should trigger immediate launch, returning `Some(bot_id)`.
    pub fn evaluate(
        &self,
        config: &AuthGatewayConfig,
        post_login_count: usize,
        payload_len: usize,
        dispatch: &PostLoginDispatch,
    ) -> Option<u32> {
        if post_login_count <= self.min_post_login_frames {
            return None;
        }
        let map_request_hit =
            self.launch_on_map_request && config.skip_match_invite && dispatch.is_map_request;
        let should_launch = dispatch.selected_bot_id.is_some()
            || map_request_hit
            || payload_len >= self.max_chunk_len;
        if !should_launch {
            return None;
        }
        let bot_id = if let Some(selected) = dispatch.selected_bot_id {
            selected
        } else if config.skip_match_invite {
            config.default_bot_id
        } else {
            BOT_ID_VIKTOR
        };
        Some(bot_id)
    }
}

/// Classification result from inspecting a post-login MCTS client frame.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PostLoginDispatch {
    pub decoded_func_id: Option<u32>,
    pub is_query_servers: bool,
    pub is_map_request: bool,
    pub selected_bot_id: Option<u32>,
}

/// Decodes structured `CMarshalRow` RPCs strictly via [`CMarshalRowReader`].
pub fn classify_post_login_payload(
    payload: &[u8],
    config: &AuthGatewayConfig,
) -> PostLoginDispatch {
    let mut dispatch = PostLoginDispatch::default();

    let Ok(rpc) = CMarshalRowReader::decode_rpc_payload(payload) else {
        return dispatch;
    };

    dispatch.decoded_func_id = Some(rpc.function_id);
    match rpc.function_id {
        MCTS_FUNCTION_ID_QUERY_SERVERS => dispatch.is_query_servers = true,
        MCTS_FUNCTION_ID_PLAYER_SVC_CHANGE_MAP | MCTS_FUNCTION_ID_CHANGE_MAP => {
            dispatch.is_map_request = true;
        }
        _ => {}
    }
    if rpc.row.has_token(MCTS_TOKEN_QUEUE_CATEGORY) {
        dispatch.is_query_servers = true;
    }
    if rpc.row.get_u32(MCTS_TOKEN_MAP_GAME_ID) == Some(config.map_game_id)
        || rpc.row.get_u64(MCTS_TOKEN_MATCH_QUEUE_ID) == Some(config.queue_id)
    {
        dispatch.is_map_request = true;
    }
    if let Some(bot_id) = rpc.row.get_u32(MCTS_TOKEN_BOT_ID) {
        dispatch.selected_bot_id = Some(bot_id);
    }
    dispatch
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mcts::tokens::BOT_ID_FERNANDO;
    use crate::mcts::wire::CMarshalRowBuilder;

    #[test]
    fn test_router_decodes_structured_cmarshalrow_rpcs() {
        let cfg = AuthGatewayConfig::default();
        let query_payload = CMarshalRowBuilder::new()
            .dword(MCTS_TOKEN_QUEUE_CATEGORY, 1)
            .build_rpc_payload(MCTS_FUNCTION_ID_QUERY_SERVERS);
        let d_query = classify_post_login_payload(&query_payload, &cfg);
        assert_eq!(
            d_query.decoded_func_id,
            Some(MCTS_FUNCTION_ID_QUERY_SERVERS)
        );
        assert!(d_query.is_query_servers);

        let select_payload = CMarshalRowBuilder::new()
            .dword(MCTS_TOKEN_BOT_ID, BOT_ID_FERNANDO)
            .build_rpc_payload(0x1122_3344);
        let d_select = classify_post_login_payload(&select_payload, &cfg);
        assert_eq!(d_select.decoded_func_id, Some(0x1122_3344));
        assert_eq!(d_select.selected_bot_id, Some(BOT_ID_FERNANDO));
        assert_eq!(
            cfg.launch_policy
                .evaluate(&cfg, 6, select_payload.len(), &d_select),
            Some(BOT_ID_FERNANDO)
        );
        assert_eq!(
            cfg.launch_policy
                .evaluate(&cfg, 5, select_payload.len(), &d_select),
            None
        );
    }

    #[test]
    fn test_router_rejects_raw_byte_stubs_and_count_20_fallback() {
        let cfg = AuthGatewayConfig {
            skip_match_invite: true,
            ..Default::default()
        };

        let mut raw_stub = vec![0u8; 15];
        raw_stub[6] = 0x9b;
        raw_stub[7] = 0x08;
        raw_stub[8..12].copy_from_slice(&BOT_ID_FERNANDO.to_le_bytes());
        assert_eq!(
            classify_post_login_payload(&raw_stub, &cfg),
            PostLoginDispatch::default()
        );

        let zero_1631 = vec![0u8; 1631];
        let d_zero = classify_post_login_payload(&zero_1631, &cfg);
        assert_eq!(d_zero, PostLoginDispatch::default());
        assert_eq!(
            cfg.launch_policy
                .evaluate(&cfg, 20, zero_1631.len(), &d_zero),
            None
        );

        let map_payload = CMarshalRowBuilder::new()
            .dword(MCTS_TOKEN_MAP_GAME_ID, cfg.map_game_id)
            .build_rpc_payload(MCTS_FUNCTION_ID_PLAYER_SVC_CHANGE_MAP);
        let d_map = classify_post_login_payload(&map_payload, &cfg);
        assert!(d_map.is_map_request);
        assert_eq!(d_map.selected_bot_id, None);
        assert_eq!(
            cfg.launch_policy
                .evaluate(&cfg, 6, map_payload.len(), &d_map),
            Some(cfg.default_bot_id)
        );
    }
}
