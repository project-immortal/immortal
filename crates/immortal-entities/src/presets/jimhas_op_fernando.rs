// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Declarative opt-in sandbox preset stub (`jimhas-op-fernando`).
//!
//! Strictly opt-in (`PresetKind::SandboxOverpowered`); default retail `8.1` runs ignore this preset.

use crate::catalog::BalancePresetSpec;
use immortal_core::{PresetKind, StatModifiers};

/// Declarative opt-in sandbox overpowered Fernando preset stub.
pub const SPEC: BalancePresetSpec = BalancePresetSpec {
    slug: "jimhas-op-fernando",
    name: "Jimha's OP Fernando (Sandbox Preset)",
    kind: PresetKind::SandboxOverpowered,
    modifiers: StatModifiers {
        max_health_flat: 5400.0,
        max_health_mult: 1.0,
        ground_speed_mult: 1.50,
        cooldown_reduction: 0.75,
        damage_mult: 3.0,
        ammo_capacity_delta: 400,
        burn_damage_mult: 3.0,
        shield_health_flat: 16000.0,
        shield_health_mult: 2.0,
        shield_cooldown_mult: 0.0,
        ult_charge_rate_mult: 4.0,
        infinite_shield: true,
        zero_cooldowns: true,
    },
    description: "Opt-in sandbox overpowered preset stub; never enabled under default retail 8.1.",
};
