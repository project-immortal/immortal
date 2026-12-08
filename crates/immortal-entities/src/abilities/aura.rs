// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Area-of-effect protective aura mechanic specification.

use serde::{Deserialize, Serialize};

/// Parameters for an area-of-effect defensive aura (e.g., Fernando Immortal).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AuraSpec {
    pub radius_uu: f32,
    pub min_health_floor: f32,
    pub duration_secs: f32,
    pub caster_ground_speed: f32,
    pub cc_immune: bool,
}
