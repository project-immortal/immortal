// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Entity specification catalog structs and registry lookup helpers.

use crate::abilities::AbilityBehavior;
pub use crate::resolve::{
    validate_unique_ids, CatalogError, EffectiveAbility, EffectiveKit, MAX_COOLDOWN_REDUCTION,
};
use immortal_core::{
    AbilityId, BotTemplateId, CardId, ChampionId, DeviceId, ItemId, MapId, PresetKind, QueueId,
    Rotator, StatModifiers, TalentId, Vector3,
};
use serde::{Deserialize, Serialize};

/// Default retail balance preset slug (`Paladins 8.1.5839.0`).
pub const DEFAULT_PRESET_SLUG: &str = "retail-8-1";

/// Base physical and gameplay attributes for a champion pawn.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ChampionBaseStats {
    pub max_health: f32,
    pub ground_speed: f32,
    pub mount_ground_speed: f32,
    pub collision_radius: f32,
    pub collision_height: f32,
    pub head_radius: f32,
    pub ammo_capacity: i32,
    pub required_ult_charge: i32,
    pub power_pool_max: f32,
}

/// Ability keybind / slot classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AbilitySlot {
    Primary,
    AltFire,
    Ability1,
    Movement,
    Ultimate,
    Mount,
    Utility,
}

/// Replicated `TgDevice` archetype category.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DeviceKind {
    InhandWeapon,
    Shield,
    ProjectileAbility,
    MovementAbility,
    Ultimate,
    Mount,
    Emote,
    Spray,
    AutoHealing,
    Auxiliary,
}

/// Static data descriptor for a `TgDevice` entry on a champion pawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct DeviceSpec {
    pub device_id: DeviceId,
    pub name: &'static str,
    pub archetype_class: &'static str,
    pub default_object_net_index: i32,
    pub kind: DeviceKind,
    pub channel_index: u32,
    pub device_instance_id: i32,
    pub equipped_at: u32,
    pub inventory_id: i32,
    pub recoil_seed: i32,
    pub equipped_slot_value_id: u16,
    pub is_ability: bool,
    pub is_inhand_weapon: bool,
}

/// Static ability definition linked to a champion slot and device.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct AbilitySpec {
    pub id: AbilityId,
    pub slug: &'static str,
    pub name: &'static str,
    pub slot: AbilitySlot,
    pub device_id: DeviceId,
    pub cooldown_secs: f32,
    pub base_damage: f32,
    pub duration_secs: f32,
    pub range_uu: f32,
    pub behavior: Option<AbilityBehavior>,
    pub description: &'static str,
}

/// Champion talent specification.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct TalentSpec {
    pub id: TalentId,
    pub slug: &'static str,
    pub name: &'static str,
    pub champion_id: ChampionId,
    pub modifiers: StatModifiers,
    /// `true` until retail UPK talent table extraction completes (`OBL-PROP-001`).
    pub is_placeholder: bool,
    pub notes: &'static str,
}

/// Champion loadout card specification (per-rank scaling).
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct CardSpec {
    pub id: CardId,
    pub slug: &'static str,
    pub name: &'static str,
    pub champion_id: ChampionId,
    pub base_modifiers_per_rank: StatModifiers,
    pub max_rank: u8,
    /// `true` until `m_CardDeck` wire capture completes (`OBL-PROP-001`).
    pub is_placeholder: bool,
}

/// In-match item shop category.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ItemCategory {
    Offense,
    Defense,
    Utility,
    Healing,
}

/// In-match shop item specification across tiers 1..=3.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct ItemSpec {
    pub id: ItemId,
    pub slug: &'static str,
    pub name: &'static str,
    pub category: ItemCategory,
    pub tier_costs: [i32; 3],
    pub tier_modifiers: [StatModifiers; 3],
    /// `true` when IDs/tier scales await `OBL-PROP-001` `ServerPurchaseItem` UPK extraction.
    pub is_sandbox_default: bool,
    pub notes: &'static str,
}

/// Axis-aligned bounding box in Unreal Units (`Z`-up).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WorldBounds {
    pub min: Vector3,
    pub max: Vector3,
}

impl WorldBounds {
    /// Returns `true` if `loc` lies inside `[min, max]` (exclusive on Y bounds if desired by map).
    pub const fn contains(&self, loc: Vector3) -> bool {
        loc.x >= self.min.x
            && loc.x <= self.max.x
            && loc.y >= self.min.y
            && loc.y <= self.max.y
            && loc.z >= self.min.z
            && loc.z <= self.max.z
    }
}

/// Static map bot fixture placement.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct BotFixtureSpec {
    pub name: &'static str,
    pub champion_id: ChampionId,
    pub bot_template_id: BotTemplateId,
    pub pawn_id: i32,
    pub skin_id: i32,
    pub weapon_skin_id: i32,
    pub team: u8,
    pub location: Vector3,
    pub rotation: Rotator,
}

/// Playable map / level specification.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct MapSpec {
    pub id: MapId,
    pub slug: &'static str,
    pub name: &'static str,
    pub package_name: &'static str,
    pub game_class: &'static str,
    pub game_type: u32,
    pub default_queue_id: QueueId,
    pub sublevels: &'static [&'static str],
    pub player_spawn: Vector3,
    pub player_rotation: Rotator,
    pub controller_spawn: Vector3,
    pub item_shop_bounds: WorldBounds,
    pub bot_fixtures: &'static [BotFixtureSpec],
}

/// Declarative balance preset specification (`retail-8-1` or sandbox overrides).
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct BalancePresetSpec {
    pub slug: &'static str,
    pub name: &'static str,
    pub kind: PresetKind,
    pub modifiers: StatModifiers,
    pub description: &'static str,
}

/// Complete declarative specification for a Paladins champion.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct ChampionSpec {
    pub id: ChampionId,
    pub legacy_marshal_id: Option<u32>,
    pub bot_template_id: BotTemplateId,
    pub slug: &'static str,
    pub name: &'static str,
    pub pawn_class: &'static str,
    pub pawn_archetype_net_index: Option<i32>,
    pub default_skin_id: i32,
    pub default_weapon_skin_id: i32,
    pub voice_pref_id: Option<i32>,
    pub physical_type: Option<i32>,
    pub pacing_type: Option<i32>,
    pub base_stats: ChampionBaseStats,
    pub abilities: &'static [AbilitySpec],
    pub devices: &'static [DeviceSpec],
    pub talents: &'static [TalentSpec],
    pub cards: &'static [CardSpec],
    pub is_playable_vertical_slice: bool,
}

/// Active player loadout and shop state bound to a champion session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActiveLoadout {
    pub champion_id: ChampionId,
    pub talent_id: Option<TalentId>,
    pub cards: Vec<(CardId, u8)>,
    pub items: Vec<(ItemId, u8)>,
}

/// Looks up a champion specification by retail [`ChampionId`].
pub fn champion_by_id(id: ChampionId) -> Option<&'static ChampionSpec> {
    crate::ALL_CHAMPIONS.iter().copied().find(|c| c.id == id)
}

/// Looks up a champion specification by legacy pre-capture MCTS inventory ID (`1024..=1030`).
pub fn champion_by_legacy_id(legacy_id: u32) -> Option<&'static ChampionSpec> {
    crate::ALL_CHAMPIONS
        .iter()
        .copied()
        .find(|c| c.legacy_marshal_id == Some(legacy_id))
}

/// Looks up a champion specification by kebab-case slug (e.g., `"fernando"`).
pub fn champion_by_slug(slug: &str) -> Option<&'static ChampionSpec> {
    crate::ALL_CHAMPIONS
        .iter()
        .copied()
        .find(|c| c.slug == slug)
}

/// Looks up an in-match item specification by [`ItemId`].
pub fn item_by_id(id: ItemId) -> Option<&'static ItemSpec> {
    crate::ALL_ITEMS.iter().copied().find(|i| i.id == id)
}

/// Looks up an in-match item specification by kebab-case slug (e.g., `"chronos"`).
pub fn item_by_slug(slug: &str) -> Option<&'static ItemSpec> {
    crate::ALL_ITEMS.iter().copied().find(|i| i.slug == slug)
}

/// Looks up a map specification by MCTS [`MapId`] (`mapGameId`).
pub fn map_by_id(id: MapId) -> Option<&'static MapSpec> {
    crate::ALL_MAPS.iter().copied().find(|m| m.id == id)
}

/// Looks up a map specification by kebab-case slug (e.g., `"shooting-range"`).
pub fn map_by_slug(slug: &str) -> Option<&'static MapSpec> {
    crate::ALL_MAPS.iter().copied().find(|m| m.slug == slug)
}

/// Looks up a balance preset specification by slug (e.g., `"retail-8-1"`).
pub fn preset_by_slug(slug: &str) -> Option<&'static BalancePresetSpec> {
    crate::ALL_PRESETS.iter().copied().find(|p| p.slug == slug)
}

impl ChampionSpec {
    /// Looks up a champion specification by retail [`ChampionId`].
    pub fn by_id(id: ChampionId) -> Option<&'static Self> {
        champion_by_id(id)
    }

    /// Looks up a champion specification by kebab-case slug.
    pub fn by_slug(slug: &str) -> Option<&'static Self> {
        champion_by_slug(slug)
    }
}

impl ItemSpec {
    /// Looks up an item specification by [`ItemId`].
    pub fn by_id(id: ItemId) -> Option<&'static Self> {
        item_by_id(id)
    }

    /// Looks up an item specification by kebab-case slug.
    pub fn by_slug(slug: &str) -> Option<&'static Self> {
        item_by_slug(slug)
    }
}

impl MapSpec {
    /// Looks up a map specification by [`MapId`].
    pub fn by_id(id: MapId) -> Option<&'static Self> {
        map_by_id(id)
    }

    /// Looks up a map specification by kebab-case slug.
    pub fn by_slug(slug: &str) -> Option<&'static Self> {
        map_by_slug(slug)
    }
}

impl BalancePresetSpec {
    /// Looks up a balance preset specification by kebab-case slug.
    pub fn by_slug(slug: &str) -> Option<&'static Self> {
        preset_by_slug(slug)
    }
}
