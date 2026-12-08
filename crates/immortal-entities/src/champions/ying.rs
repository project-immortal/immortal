// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Ying champion specification (`ChampionId(2267)`, `CAP-04` `TgPawn_Ying` health `2200`).

use crate::catalog::{AbilitySlot, AbilitySpec, ChampionBaseStats, ChampionSpec};
use immortal_core::{AbilityId, BotTemplateId, ChampionId, DeviceId};

pub const YING_ABILITIES: &[AbilitySpec] = &[AbilitySpec {
    id: AbilityId(22671),
    slug: "ying-illusionary-mirror",
    name: "Illusionary Mirror",
    slot: AbilitySlot::Primary,
    device_id: DeviceId(0),
    cooldown_secs: 0.0,
    base_damage: 0.0,
    duration_secs: 0.0,
    range_uu: 0.0,
    behavior: None,
    description: "Stub pending non-Fernando TgDevice UPK extraction.",
}];

/// Canonical Ying `ChampionSpec`.
pub const SPEC: ChampionSpec = ChampionSpec {
    id: ChampionId::YING,
    legacy_marshal_id: Some(ChampionId::LEGACY_YING.as_u32()),
    bot_template_id: BotTemplateId::YING,
    slug: "ying",
    name: "Ying",
    pawn_class: "TgPawn_Ying",
    pawn_archetype_net_index: None,
    default_skin_id: 0,
    default_weapon_skin_id: 0,
    voice_pref_id: None,
    physical_type: None,
    pacing_type: None,
    base_stats: ChampionBaseStats {
        max_health: 2200.0,
        ground_speed: 350.0,
        mount_ground_speed: 595.0,
        collision_radius: 45.0,
        collision_height: 180.0,
        head_radius: 20.0,
        ammo_capacity: 8,
        required_ult_charge: 100,
        power_pool_max: 100.0,
    },
    abilities: YING_ABILITIES,
    devices: &[],
    talents: &[],
    cards: &[],
    is_playable_vertical_slice: false,
};
