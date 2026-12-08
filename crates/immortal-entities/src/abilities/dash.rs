// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Linear dash/charge movement ability mechanic specification.

use serde::{Deserialize, Serialize};

/// Parameters for a dash impact ability (e.g., Fernando Charge).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct DashSpec {
    pub speed_uu_per_sec: f32,
    pub impact_damage: f32,
    pub cooldown_secs: f32,
    pub fallback_distance_uu: f32,
    pub sweep_radius_uu: f32,
}
