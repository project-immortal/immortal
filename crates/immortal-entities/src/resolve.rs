// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Entity loadout resolution (`EffectiveKit::resolve`) and catalog integrity validation.

use crate::abilities::AbilityBehavior;
use crate::catalog::{
    AbilitySlot, BalancePresetSpec, CardSpec, ChampionSpec, ItemSpec, TalentSpec,
    DEFAULT_PRESET_SLUG,
};
use immortal_core::{AbilityId, ChampionId, DeviceId, StatModifiers};
use serde::Serialize;
use std::collections::HashSet;
use std::fmt;

/// Hard upper bound on stacked cooldown reduction (75%) unless `zero_cooldowns` is active.
pub const MAX_COOLDOWN_REDUCTION: f32 = 0.75;

/// Resolved per-ability cooldown and damage values after modifiers.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct EffectiveAbility {
    pub id: AbilityId,
    pub slug: &'static str,
    pub name: &'static str,
    pub slot: AbilitySlot,
    pub device_id: DeviceId,
    pub cooldown_secs: f32,
    pub damage: f32,
}

/// Computed effective combat kit after composing champion, talent, cards, items, and preset.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct EffectiveKit {
    pub champion_id: ChampionId,
    pub preset_slug: &'static str,
    pub modifiers: StatModifiers,
    pub max_health: f32,
    pub ground_speed: f32,
    pub mount_ground_speed: f32,
    pub ammo_capacity: i32,
    pub effective_cdr: f32,
    pub damage_mult: f32,
    pub burn_damage_mult: f32,
    pub shield_health: f32,
    pub ult_charge_rate_mult: f32,
    pub infinite_shield: bool,
    pub zero_cooldowns: bool,
    pub abilities: Vec<EffectiveAbility>,
}

impl EffectiveKit {
    /// Resolves effective champion stats and abilities from base stats, talent, cards, items, and preset.
    pub fn resolve(
        champ: &ChampionSpec,
        talent: Option<&TalentSpec>,
        cards: &[(&CardSpec, u8)],
        items: &[(&ItemSpec, u8)],
        preset: Option<&BalancePresetSpec>,
    ) -> Self {
        let mut mods = StatModifiers::identity();
        if let Some(t) = talent.filter(|t| t.champion_id == champ.id) {
            mods = mods.compose(&t.modifiers);
        }
        for &(card, rank) in cards {
            if card.champion_id == champ.id && rank > 0 {
                let clamped_rank = rank.min(card.max_rank);
                mods = mods.compose(&card.base_modifiers_per_rank.scaled_by_rank(clamped_rank));
            }
        }
        for &(item, tier) in items {
            if (1..=3).contains(&tier) {
                mods = mods.compose(&item.tier_modifiers[(tier - 1) as usize]);
            }
        }
        if let Some(p) = preset {
            mods = mods.compose(&p.modifiers);
        }

        let effective_cdr = if mods.zero_cooldowns {
            1.0
        } else if mods.cooldown_reduction.is_finite() {
            mods.cooldown_reduction.clamp(0.0, MAX_COOLDOWN_REDUCTION)
        } else {
            0.0
        };
        let damage_mult = mods.damage_mult.max(0.0);
        let abilities = champ
            .abilities
            .iter()
            .map(|a| {
                let raw_cd = if a.slot == AbilitySlot::AltFire {
                    a.cooldown_secs * mods.shield_cooldown_mult.max(0.0)
                } else {
                    a.cooldown_secs
                };
                EffectiveAbility {
                    id: a.id,
                    slug: a.slug,
                    name: a.name,
                    slot: a.slot,
                    device_id: a.device_id,
                    cooldown_secs: mods.effective_cooldown(raw_cd, MAX_COOLDOWN_REDUCTION),
                    damage: (a.base_damage * damage_mult).max(0.0),
                }
            })
            .collect();

        let base_shield_hp = champ
            .abilities
            .iter()
            .find_map(|a| match a.behavior {
                Some(AbilityBehavior::Barrier(barrier)) => Some(barrier.max_health),
                _ => None,
            })
            .unwrap_or(0.0);

        Self {
            champion_id: champ.id,
            preset_slug: preset.map_or(DEFAULT_PRESET_SLUG, |p| p.slug),
            modifiers: mods,
            max_health: ((champ.base_stats.max_health + mods.max_health_flat)
                * mods.max_health_mult)
                .max(1.0),
            ground_speed: (champ.base_stats.ground_speed * mods.ground_speed_mult).max(0.0),
            mount_ground_speed: (champ.base_stats.mount_ground_speed * mods.ground_speed_mult)
                .max(0.0),
            ammo_capacity: (champ.base_stats.ammo_capacity + mods.ammo_capacity_delta).max(1),
            effective_cdr,
            damage_mult,
            burn_damage_mult: mods.burn_damage_mult.max(0.0),
            shield_health: ((base_shield_hp + mods.shield_health_flat) * mods.shield_health_mult)
                .max(0.0),
            ult_charge_rate_mult: mods.ult_charge_rate_mult.max(0.0),
            infinite_shield: mods.infinite_shield,
            zero_cooldowns: mods.zero_cooldowns,
            abilities,
        }
    }
}

/// Catalog integrity violation discovered by [`validate_unique_ids`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogError(pub String);

impl fmt::Display for CatalogError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for CatalogError {}

/// Validates uniqueness and referential consistency across all compiled static registries.
pub fn validate_unique_ids() -> Result<(), CatalogError> {
    let champ_ids = validate_champions()?;
    validate_items_maps_presets(&champ_ids)
}

fn validate_champions() -> Result<HashSet<ChampionId>, CatalogError> {
    let mut champ_ids = HashSet::new();
    let mut champ_slugs = HashSet::new();
    let mut legacy_ids = HashSet::new();
    let mut ability_ids = HashSet::new();
    let mut talent_ids = HashSet::new();
    let mut card_ids = HashSet::new();

    for c in crate::ALL_CHAMPIONS {
        if !champ_ids.insert(c.id) || !champ_slugs.insert(c.slug) {
            return Err(CatalogError(format!(
                "duplicate champion {}/{}",
                c.id, c.slug
            )));
        }
        if let Some(leg) = c.legacy_marshal_id {
            if !legacy_ids.insert(leg) {
                return Err(CatalogError(format!("duplicate legacy champion id {leg}")));
            }
        }
        let mut dev_ids = HashSet::new();
        let mut dev_channels = HashSet::new();
        for d in c.devices {
            if !dev_ids.insert(d.device_id) || !dev_channels.insert(d.channel_index) {
                return Err(CatalogError(format!(
                    "duplicate device/channel {}/{} on {}",
                    d.device_id, d.channel_index, c.slug
                )));
            }
        }
        let mut ability_slugs = HashSet::new();
        for a in c.abilities {
            if !ability_ids.insert(a.id) || !ability_slugs.insert(a.slug) {
                return Err(CatalogError(format!(
                    "duplicate ability {}/{} on {}",
                    a.id, a.slug, c.slug
                )));
            }
            if c.is_playable_vertical_slice && !dev_ids.contains(&a.device_id) {
                return Err(CatalogError(format!(
                    "ability {} references missing device {} on {}",
                    a.slug, a.device_id, c.slug
                )));
            }
        }
        let mut talent_slugs = HashSet::new();
        for t in c.talents {
            if t.champion_id != c.id || !talent_ids.insert(t.id) || !talent_slugs.insert(t.slug) {
                return Err(CatalogError(format!(
                    "invalid/duplicate talent {}/{} on {}",
                    t.id, t.slug, c.slug
                )));
            }
        }
        let mut card_slugs = HashSet::new();
        for card in c.cards {
            if card.champion_id != c.id
                || !card_ids.insert(card.id)
                || !card_slugs.insert(card.slug)
            {
                return Err(CatalogError(format!(
                    "invalid/duplicate card {}/{} on {}",
                    card.id, card.slug, c.slug
                )));
            }
        }
    }
    Ok(champ_ids)
}

fn validate_items_maps_presets(champ_ids: &HashSet<ChampionId>) -> Result<(), CatalogError> {
    let mut item_ids = HashSet::new();
    let mut item_slugs = HashSet::new();
    for item in crate::ALL_ITEMS {
        if !item_ids.insert(item.id) || !item_slugs.insert(item.slug) {
            return Err(CatalogError(format!(
                "duplicate item {}/{}",
                item.id, item.slug
            )));
        }
    }
    let mut map_ids = HashSet::new();
    let mut map_slugs = HashSet::new();
    for map in crate::ALL_MAPS {
        if !map_ids.insert(map.id) || !map_slugs.insert(map.slug) {
            return Err(CatalogError(format!(
                "duplicate map {}/{}",
                map.id, map.slug
            )));
        }
        for bot in map.bot_fixtures {
            if !champ_ids.contains(&bot.champion_id) {
                return Err(CatalogError(format!(
                    "map {} fixture {} references unknown champion {}",
                    map.slug, bot.name, bot.champion_id
                )));
            }
        }
    }
    let mut preset_slugs = HashSet::new();
    for preset in crate::ALL_PRESETS {
        if !preset_slugs.insert(preset.slug) {
            return Err(CatalogError(format!(
                "duplicate preset slug {}",
                preset.slug
            )));
        }
    }
    Ok(())
}
