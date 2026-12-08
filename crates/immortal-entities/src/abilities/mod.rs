// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Declarative ability mechanic parameter specifications.

pub mod aura;
pub mod barrier;
pub mod cone_dot;
pub mod dash;
pub mod mount;
pub mod projectile;

pub use aura::AuraSpec;
pub use barrier::BarrierSpec;
pub use cone_dot::ConeDotSpec;
pub use dash::DashSpec;
pub use mount::{MountSpec, MOUNT_DEVICE_SPEC};
pub use projectile::ProjectileSpec;

use serde::{Deserialize, Serialize};

/// Pure mechanic descriptor union for champion abilities.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum AbilityBehavior {
    ConeDot(ConeDotSpec),
    Projectile(ProjectileSpec),
    Dash(DashSpec),
    Barrier(BarrierSpec),
    Aura(AuraSpec),
    Mount(MountSpec),
}
