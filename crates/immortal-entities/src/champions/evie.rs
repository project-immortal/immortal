// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Evie champion specification (`ChampionId(2094)`, `TgPawn_Evie` health `1800`).

use crate::catalog::{AbilitySlot, AbilitySpec, ChampionBaseStats, ChampionSpec};
use immortal_core::{AbilityId, BotTemplateId, ChampionId, DeviceId};

pub const EVIE_ABILITIES: &[AbilitySpec] = &[AbilitySpec {
    id: AbilityId(20941),
    slug: "evie-ice-staff",
    name: "Ice Staff",
    slot: AbilitySlot::Primary,
    device_id: DeviceId(0),
    cooldown_secs: 0.0,
    base_damage: 0.0,
    duration_secs: 0.0,
    range_uu: 0.0,
    behavior: None,
    description: "Stub pending non-Fernando TgDevice UPK extraction.",
}];

/// Canonical Evie `ChampionSpec`.
pub const SPEC: ChampionSpec = ChampionSpec {
    id: ChampionId::EVIE,
    legacy_marshal_id: Some(ChampionId::LEGACY_EVIE.as_u32()),
    bot_template_id: BotTemplateId::EVIE,
    slug: "evie",
    name: "Evie",
    pawn_class: "TgPawn_Evie",
    pawn_archetype_net_index: None,
    default_skin_id: 0,
    default_weapon_skin_id: 0,
    voice_pref_id: None,
    physical_type: None,
    pacing_type: None,
    base_stats: ChampionBaseStats {
        max_health: 1800.0,
        ground_speed: 350.0,
        mount_ground_speed: 595.0,
        collision_radius: 42.0,
        collision_height: 176.0,
        head_radius: 18.0,
        ammo_capacity: 6,
        required_ult_charge: 100,
        power_pool_max: 100.0,
    },
    abilities: EVIE_ABILITIES,
    devices: &[],
    talents: &[],
    cards: &[],
    is_playable_vertical_slice: false,
};
