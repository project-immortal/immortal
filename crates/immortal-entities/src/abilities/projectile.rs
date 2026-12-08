// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Swept-sphere projectile mechanic specification.

use serde::{Deserialize, Serialize};

/// Parameters for a linear swept-sphere projectile ability (e.g., Fernando Fireball).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ProjectileSpec {
    pub radius_uu: f32,
    pub velocity_uu_per_sec: f32,
    pub base_damage: f32,
    pub pierce_bonus_ratio: f32,
    pub cooldown_secs: f32,
}
