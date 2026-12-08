// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Live MCTS `CMarshalRow` frame constructors.

pub mod auth;
pub mod map_travel;
pub mod matchmaking;
pub mod queue;

pub use auth::create_mcts_login_response_frame;
pub use map_travel::{
    create_mcts_change_map_frame, create_mcts_launch_map_instance_frame,
    create_mcts_map_transition_frame, create_mcts_player_svc_change_map_frame,
};
#[allow(deprecated)]
pub use matchmaking::{
    create_mcts_champion_roster_frame, create_mcts_match_composition_frame,
    create_mcts_match_composition_frame_for_target, create_mcts_match_invitation_frame,
    create_mcts_match_status_frame, create_mcts_match_status_with_members_frame,
    create_mcts_match_status_with_queue_and_members_frame, create_mcts_on_match_invite_frame,
};
pub use queue::{
    create_mcts_queue_definition_frame, create_mcts_queue_state_update_frame,
    create_mcts_queue_status_frame,
};
