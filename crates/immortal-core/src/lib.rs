// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! # Immortal Core
//! Shared data structures, typed IDs, math primitives, UE3 constants, and
//! modifier primitives for Project Immortal.

pub mod constants;
pub mod ids;
pub mod math;
pub mod modifiers;

pub use constants::*;
pub use ids::*;
pub use math::{Rotator, Vector3};
pub use modifiers::{PresetKind, StatModifiers};

/// Core Project Immortal version and banner.
pub const PROJECT_NAME: &str = "Project Immortal";
pub const PROJECT_MOTTO: &str = "I will not die, not yet, amigo!";
pub const TARGET_GAME_VERSION: &str = "8.1.5839.0";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_core_constants() {
        assert_eq!(PROJECT_MOTTO, "I will not die, not yet, amigo!");
        assert_eq!(TARGET_GAME_VERSION, "8.1.5839.0");
    }

    #[test]
    fn test_fernando_champion() {
        let nando = ChampionId::Fernando;
        assert_eq!(nando.name(), "Fernando");
        assert_eq!(nando.as_u32(), 2071);
        assert_eq!(ChampionId::from_id(2071), ChampionId::FERNANDO);
        assert_eq!(ChampionId::LEGACY_FERNANDO.as_u32(), 1026);
        assert_eq!(ChampionId::from_legacy_id(1026), Some(ChampionId::FERNANDO));
    }

    #[test]
    fn test_evie_and_reconciled_legacy_ids() {
        assert_eq!(ChampionId::Evie.name(), "Evie");
        assert_eq!(ChampionId::EVIE.as_u32(), 2094);
        assert_eq!(ChampionId::from_id(2094), ChampionId::EVIE);
        assert_eq!(ChampionId::LEGACY_CASSIE.as_u32(), 1024);
        assert_eq!(ChampionId::LEGACY_CASSIE.name(), "Cassie");
        assert_eq!(ChampionId::LEGACY_VIKTOR.as_u32(), 1025);
        assert_eq!(ChampionId::LEGACY_VIKTOR.name(), "Viktor");
        assert_eq!(ChampionId::from_legacy_id(1024), Some(ChampionId::CASSIE));
        assert_eq!(ChampionId::from_legacy_id(1025), Some(ChampionId::VIKTOR));
        assert_eq!(FERNANDO_BOT_ID, 2071);
        assert_eq!(VIKTOR_BOT_ID, 2285);
        assert_eq!(LEGACY_GATEWAY_FERNANDO_BOT_ID, 2285);
    }

    #[test]
    fn test_math_and_modifiers_roundtrip() {
        let v = Vector3::new(1890.0, 239.0, 259.0);
        let mut buf = Vec::new();
        v.write_bytes(&mut buf).unwrap();
        assert_eq!(Vector3::read_bytes(&mut &buf[..]).unwrap(), v);

        let r = Rotator::new(0, 64512, 0);
        let mut rbuf = Vec::new();
        r.write_bytes(&mut rbuf).unwrap();
        assert_eq!(Rotator::read_bytes(&mut &rbuf[..]).unwrap(), r);

        let id_mod = StatModifiers::identity();
        assert_eq!(id_mod.effective_cooldown(10.0, 0.75), 10.0);
        let cdr = StatModifiers {
            cooldown_reduction: 0.90,
            ..StatModifiers::identity()
        };
        assert!((cdr.effective_cooldown(10.0, 0.75) - 2.5).abs() < 1e-5);
        assert_eq!(cdr.effective_cooldown(10.0, f32::NAN), 2.5);
        assert_eq!(cdr.effective_cooldown(f32::NAN, 0.75), 0.0);
        let nan_cdr = StatModifiers {
            cooldown_reduction: f32::NAN,
            ..StatModifiers::identity()
        };
        assert_eq!(nan_cdr.effective_cooldown(10.0, -0.5), 10.0);
    }
}
