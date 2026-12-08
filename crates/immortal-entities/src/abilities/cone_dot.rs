// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Cone beam + burn damage-over-time mechanic specification.

use serde::{Deserialize, Serialize};

/// Parameters for a close-range cone weapon with burn DoT (e.g., Fernando Flame Lance).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ConeDotSpec {
    pub range_uu: f32,
    pub half_angle_deg: f32,
    pub direct_tick_damage: f32,
    pub tick_interval_secs: f32,
    pub ammo_cost_per_tick: i32,
    pub burn_damage_per_tick: f32,
    pub burn_tick_interval_secs: f32,
    pub burn_duration_secs: f32,
}
