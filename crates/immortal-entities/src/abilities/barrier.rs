// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Planar deployable shield barrier mechanic specification.

use serde::{Deserialize, Serialize};

/// Parameters for a planar defensive barrier (e.g., Fernando Shield).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BarrierSpec {
    pub max_health: f32,
    pub cached_max_health: f32,
    pub width_uu: f32,
    pub height_uu: f32,
    pub deployable_id: i32,
    pub physical_type: i32,
    pub overlay_mask: i32,
    pub lifespan_secs: f32,
    pub cancel_cooldown_secs: f32,
}
