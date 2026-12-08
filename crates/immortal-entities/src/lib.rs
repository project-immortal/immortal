// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! # Immortal Entities
//! Declarative data-driven champion, ability, item, card, map, and balance preset catalog
//! for Project Immortal. Pure entity definitions strictly decoupled from UE3 wire schemas.

pub mod abilities;
pub mod cards;
pub mod catalog;
pub mod champions;
pub mod items;
pub mod maps;
pub mod presets;
pub mod resolve;

pub use abilities::{
    AbilityBehavior, AuraSpec, BarrierSpec, ConeDotSpec, DashSpec, MountSpec, ProjectileSpec,
    MOUNT_DEVICE_SPEC,
};
pub use cards::{CardDeck, CardRank, FERNANDO_STARTER_DECK};
pub use catalog::{
    champion_by_id, champion_by_legacy_id, champion_by_slug, item_by_id, item_by_slug, map_by_id,
    map_by_slug, preset_by_slug, validate_unique_ids, AbilitySlot, AbilitySpec, ActiveLoadout,
    BalancePresetSpec, BotFixtureSpec, CardSpec, CatalogError, ChampionBaseStats, ChampionSpec,
    DeviceKind, DeviceSpec, EffectiveAbility, EffectiveKit, ItemCategory, ItemSpec, MapSpec,
    TalentSpec, WorldBounds, DEFAULT_PRESET_SLUG, MAX_COOLDOWN_REDUCTION,
};
pub use champions::ALL_CHAMPIONS;
pub use items::ALL_ITEMS;
pub use maps::ALL_MAPS;
pub use presets::ALL_PRESETS;
