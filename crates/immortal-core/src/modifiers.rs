// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Pure stat modifier and balance preset primitives for loadout/preset composition.

use serde::{Deserialize, Serialize};

/// Classification of a gameplay balance preset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum PresetKind {
    /// Authentic Paladins `8.1.5839.0` baseline tuning.
    #[default]
    RetailBaseline,
    /// Explicitly opt-in sandbox / overpowered preset.
    SandboxOverpowered,
    /// User-defined or test balance configuration.
    Custom,
}

/// Composable gameplay stat modifiers applied across talents, cards, items, and presets.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct StatModifiers {
    pub max_health_flat: f32,
    pub max_health_mult: f32,
    pub ground_speed_mult: f32,
    /// Fractional cooldown reduction in `[0.0, 1.0)` (e.g., `0.10` = 10% CDR).
    pub cooldown_reduction: f32,
    pub damage_mult: f32,
    pub ammo_capacity_delta: i32,
    pub burn_damage_mult: f32,
    pub shield_health_flat: f32,
    pub shield_health_mult: f32,
    pub shield_cooldown_mult: f32,
    pub ult_charge_rate_mult: f32,
    pub infinite_shield: bool,
    pub zero_cooldowns: bool,
}

impl StatModifiers {
    /// Returns identity modifiers producing zero change to base champion stats.
    pub const fn identity() -> Self {
        Self {
            max_health_flat: 0.0,
            max_health_mult: 1.0,
            ground_speed_mult: 1.0,
            cooldown_reduction: 0.0,
            damage_mult: 1.0,
            ammo_capacity_delta: 0,
            burn_damage_mult: 1.0,
            shield_health_flat: 0.0,
            shield_health_mult: 1.0,
            shield_cooldown_mult: 1.0,
            ult_charge_rate_mult: 1.0,
            infinite_shield: false,
            zero_cooldowns: false,
        }
    }

    /// Composes `other` onto `self` (additive flats/CDR/ammo, multiplicative multipliers, OR flags).
    pub fn compose(&self, other: &Self) -> Self {
        Self {
            max_health_flat: self.max_health_flat + other.max_health_flat,
            max_health_mult: self.max_health_mult * other.max_health_mult,
            ground_speed_mult: self.ground_speed_mult * other.ground_speed_mult,
            cooldown_reduction: self.cooldown_reduction + other.cooldown_reduction,
            damage_mult: self.damage_mult * other.damage_mult,
            ammo_capacity_delta: self.ammo_capacity_delta + other.ammo_capacity_delta,
            burn_damage_mult: self.burn_damage_mult * other.burn_damage_mult,
            shield_health_flat: self.shield_health_flat + other.shield_health_flat,
            shield_health_mult: self.shield_health_mult * other.shield_health_mult,
            shield_cooldown_mult: self.shield_cooldown_mult * other.shield_cooldown_mult,
            ult_charge_rate_mult: self.ult_charge_rate_mult * other.ult_charge_rate_mult,
            infinite_shield: self.infinite_shield || other.infinite_shield,
            zero_cooldowns: self.zero_cooldowns || other.zero_cooldowns,
        }
    }

    /// Scales linear/additive bonuses and fractional multipliers by `rank` (for ranked cards).
    pub fn scaled_by_rank(&self, rank: u8) -> Self {
        let r = f32::from(rank);
        Self {
            max_health_flat: self.max_health_flat * r,
            max_health_mult: 1.0 + (self.max_health_mult - 1.0) * r,
            ground_speed_mult: 1.0 + (self.ground_speed_mult - 1.0) * r,
            cooldown_reduction: self.cooldown_reduction * r,
            damage_mult: 1.0 + (self.damage_mult - 1.0) * r,
            ammo_capacity_delta: self.ammo_capacity_delta * i32::from(rank),
            burn_damage_mult: 1.0 + (self.burn_damage_mult - 1.0) * r,
            shield_health_flat: self.shield_health_flat * r,
            shield_health_mult: 1.0 + (self.shield_health_mult - 1.0) * r,
            shield_cooldown_mult: (1.0 + (self.shield_cooldown_mult - 1.0) * r).max(0.0),
            ult_charge_rate_mult: 1.0 + (self.ult_charge_rate_mult - 1.0) * r,
            infinite_shield: self.infinite_shield && rank > 0,
            zero_cooldowns: self.zero_cooldowns && rank > 0,
        }
    }

    /// Computes effective ability cooldown seconds under `max_cdr` clamping.
    ///
    /// Guards non-finite (`NaN`/`inf`) inputs and negative cooldowns against `f32::clamp` panics.
    pub fn effective_cooldown(&self, base_cooldown_secs: f32, max_cdr: f32) -> f32 {
        if self.zero_cooldowns || !base_cooldown_secs.is_finite() || base_cooldown_secs <= 0.0 {
            return 0.0;
        }
        let safe_max = if max_cdr.is_finite() {
            max_cdr.clamp(0.0, 0.99)
        } else {
            0.75
        };
        let safe_cdr = if self.cooldown_reduction.is_finite() {
            self.cooldown_reduction.clamp(0.0, safe_max)
        } else {
            0.0
        };
        (base_cooldown_secs * (1.0 - safe_cdr)).max(0.0)
    }
}

impl Default for StatModifiers {
    fn default() -> Self {
        Self::identity()
    }
}
