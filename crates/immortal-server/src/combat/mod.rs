// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! # Server-Authoritative Combat & Dual-Stage Hitbox Engine (`ADOPT-02`)
//! Cleanroom implementation of `OBL-COMBAT-001` (`SPEC-TEMPEST-ADOPT-2026-01`):
//! - Stage 1: Upright `CylinderComponent` (`CollisionRadius`, `CollisionHeight`) ray/sphere check.
//! - Stage 2: Secondary `b_head` sphere headshot check gated on Stage 1 intersection, with
//!   skin hitbox normalization clamping cosmetic/animation head displacements inside the
//!   canonical cylinder bounds.
//! - Champion ability collision & damage math (`TgDevice_FlameThrower`, `TgDevice_Shield`,
//!   `TgDevice_Fireball`, `TgDevice_Charge`, `TgDevice_Immortal`), parameterized by `EffectiveKit`.

pub mod abilities;
pub mod hitbox;

pub use abilities::{
    apply_immortal_aura_clamp, apply_immortal_aura_clamp_with_params, evaluate_charge_sweep,
    evaluate_charge_sweep_with_damage, evaluate_cone_attack_hitbox, evaluate_fireball_sweep,
    evaluate_fireball_sweep_with_params, evaluate_flame_lance_cone, fireball_pierce_damage,
    fireball_pierce_damage_with_ratio, ChargeSweepResult, ShieldBarrier, ShieldInterceptResult,
    CHARGE_DAMAGE, CHARGE_SPEED_UU_PER_SEC, FIREBALL_PIERCE_BONUS_RATIO, FIREBALL_RADIUS_UU,
    FIREBALL_VELOCITY_UU_PER_SEC, FLAME_LANCE_HALF_ANGLE_DEG, FLAME_LANCE_RANGE_UU,
    FLAME_LANCE_TICK_DAMAGE, FLAME_LANCE_TICK_INTERVAL_SEC, IMMORTAL_AURA_RADIUS_UU,
    IMMORTAL_DURATION_SEC, IMMORTAL_MIN_HEALTH_FLOOR, SHIELD_HEIGHT_UU, SHIELD_MAX_HP,
    SHIELD_WIDTH_UU,
};
pub use hitbox::{
    normalize_head_to_cylinder, CylinderHitbox, HeadHitbox, HitResult, TargetHitbox, HEAD_BONE_NAME,
};

#[inline]
pub(crate) fn sub3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[inline]
pub(crate) fn add3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

#[inline]
pub(crate) fn scale3(v: [f32; 3], s: f32) -> [f32; 3] {
    [v[0] * s, v[1] * s, v[2] * s]
}

#[inline]
pub(crate) fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[inline]
pub(crate) fn cross3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

#[inline]
pub(crate) fn len3(v: [f32; 3]) -> f32 {
    dot3(v, v).sqrt()
}

pub(crate) fn normalize3(v: [f32; 3]) -> Option<[f32; 3]> {
    let len = len3(v);
    if !len.is_finite() || len <= 1e-8 {
        None
    } else {
        Some(scale3(v, 1.0 / len))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_evaluate_cone_attack_hitbox_rejects_degenerate_forward() {
        let target = CylinderHitbox::new([200.0, 0.0, 0.0], 45.0, 180.0);
        assert!(!evaluate_cone_attack_hitbox(
            [0.0, 0.0, 90.0],
            [0.0, 0.0, 0.0],
            &target,
            500.0,
            30.0,
        ));
        assert!(!evaluate_cone_attack_hitbox(
            [0.0, 0.0, 90.0],
            [f32::NAN, 0.0, 0.0],
            &target,
            500.0,
            30.0,
        ));
        assert!(evaluate_cone_attack_hitbox(
            [0.0, 0.0, 90.0],
            [1.0, 0.0, 0.0],
            &target,
            500.0,
            30.0,
        ));
    }
}
