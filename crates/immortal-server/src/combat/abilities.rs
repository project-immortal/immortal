// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Ability collision, cone attacks, planar barriers, projectile sweeps, and aura math.

use super::hitbox::{CylinderHitbox, HitResult, TargetHitbox};
use super::{add3, cross3, dot3, len3, normalize3, scale3, sub3};
use immortal_entities::champions::fernando::{
    CHARGE_SPEC, FIREBALL_SPEC, FLAME_LANCE_SPEC, IMMORTAL_AURA_SPEC, SHIELD_BARRIER_SPEC,
};
use immortal_entities::{BarrierSpec, EffectiveKit};

/// Fernando Flame Lance (`TgDevice_FlameThrower`) cone length in Unreal Units.
pub const FLAME_LANCE_RANGE_UU: f32 = FLAME_LANCE_SPEC.range_uu;
/// Fernando Flame Lance cone half-angle in degrees.
pub const FLAME_LANCE_HALF_ANGLE_DEG: f32 = FLAME_LANCE_SPEC.half_angle_deg;
/// Fernando Flame Lance base damage per tick (`0.1s` tick interval).
pub const FLAME_LANCE_TICK_DAMAGE: f32 = FLAME_LANCE_SPEC.direct_tick_damage;
/// Fernando Flame Lance tick interval in seconds.
pub const FLAME_LANCE_TICK_INTERVAL_SEC: f32 = FLAME_LANCE_SPEC.tick_interval_secs;

/// Fernando Shield (`TgDevice_Shield`) pool in HP.
pub const SHIELD_MAX_HP: f32 = SHIELD_BARRIER_SPEC.max_health;
/// Fernando Shield planar barrier width in Unreal Units.
pub const SHIELD_WIDTH_UU: f32 = SHIELD_BARRIER_SPEC.width_uu;
/// Fernando Shield planar barrier height in Unreal Units.
pub const SHIELD_HEIGHT_UU: f32 = SHIELD_BARRIER_SPEC.height_uu;

/// Fernando Fireball (`TgDevice_Fireball`) sphere sweep radius in Unreal Units.
pub const FIREBALL_RADIUS_UU: f32 = FIREBALL_SPEC.radius_uu;
/// Fernando Fireball linear velocity in Unreal Units per second.
pub const FIREBALL_VELOCITY_UU_PER_SEC: f32 = FIREBALL_SPEC.velocity_uu_per_sec;
/// Fernando Fireball damage multiplier increase per subsequent champion pierced (+20%).
pub const FIREBALL_PIERCE_BONUS_RATIO: f32 = FIREBALL_SPEC.pierce_bonus_ratio;

/// Fernando Charge (`TgDevice_Charge`) movement speed in Unreal Units per second.
pub const CHARGE_SPEED_UU_PER_SEC: f32 = CHARGE_SPEC.speed_uu_per_sec;
/// Fernando Charge impact damage on first champion struck.
pub const CHARGE_DAMAGE: f32 = CHARGE_SPEC.impact_damage;

/// Fernando Immortal (`TgDevice_Immortal`) spherical aura radius in Unreal Units.
pub const IMMORTAL_AURA_RADIUS_UU: f32 = IMMORTAL_AURA_SPEC.radius_uu;
/// Fernando Immortal minimum health clamp floor in HP.
pub const IMMORTAL_MIN_HEALTH_FLOOR: f32 = IMMORTAL_AURA_SPEC.min_health_floor;
/// Fernando Immortal active duration in seconds.
pub const IMMORTAL_DURATION_SEC: f32 = IMMORTAL_AURA_SPEC.duration_secs;

/// Checks whether a target cylinder falls inside a cone `(range_uu, half_angle_deg)`.
pub fn evaluate_cone_attack_hitbox(
    origin: [f32; 3],
    forward: [f32; 3],
    target: &CylinderHitbox,
    range_uu: f32,
    half_angle_deg: f32,
) -> bool {
    let Some(fwd) = normalize3(forward) else {
        return false;
    };
    let target_center = target.center();
    let clamped_z = origin[2].clamp(target.base[2], target.base[2] + target.height);
    let sample_point = [target_center[0], target_center[1], clamped_z];
    let to_target = sub3(sample_point, origin);
    let dist = len3(to_target);
    if dist > range_uu + target.radius {
        return false;
    }
    if dist <= target.radius {
        return true;
    }

    let half_angle_rad = half_angle_deg.to_radians();
    let cos_half_angle = half_angle_rad.cos();
    let dir_to_target = scale3(to_target, 1.0 / dist);
    let center_cos = dot3(fwd, dir_to_target);
    if center_cos >= cos_half_angle {
        return true;
    }

    let angular_margin = (target.radius / dist).min(1.0).asin();
    let center_angle = center_cos.clamp(-1.0, 1.0).acos();
    center_angle <= half_angle_rad + angular_margin
}

/// Checks whether a target cylinder falls inside Fernando's Flame Lance cone (`1200 UU`, `15°`).
pub fn evaluate_flame_lance_cone(
    origin: [f32; 3],
    forward: [f32; 3],
    target: &CylinderHitbox,
) -> bool {
    evaluate_cone_attack_hitbox(
        origin,
        forward,
        target,
        FLAME_LANCE_RANGE_UU,
        FLAME_LANCE_HALF_ANGLE_DEG,
    )
}

/// Outcome of an incoming trace/projectile hitting or missing a Shield Barrier.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShieldInterceptResult {
    pub intercepted: bool,
    pub hit_location: [f32; 3],
    pub absorbed_damage: f32,
    pub remaining_shield_hp: f32,
    pub shield_broken: bool,
}

/// Directional planar shield barrier (`TgDevice_Shield`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShieldBarrier {
    pub center: [f32; 3],
    pub forward: [f32; 3],
    pub right: [f32; 3],
    pub up: [f32; 3],
    pub half_width: f32,
    pub half_height: f32,
    pub health: f32,
    pub max_health: f32,
    pub infinite: bool,
}

impl ShieldBarrier {
    /// Creates Fernando's canonical retail `400 x 300 UU`, `4000 HP` finite shield barrier.
    pub fn new_fernando(center: [f32; 3], forward: [f32; 3]) -> Option<Self> {
        Self::new_with_params(
            center,
            forward,
            SHIELD_WIDTH_UU,
            SHIELD_HEIGHT_UU,
            SHIELD_MAX_HP,
            false,
        )
    }

    /// Creates a planar shield barrier parameterized by `EffectiveKit` and `BarrierSpec`.
    pub fn from_kit(
        center: [f32; 3],
        forward: [f32; 3],
        kit: &EffectiveKit,
        barrier: &BarrierSpec,
    ) -> Option<Self> {
        let hp = if kit.shield_health > 0.0 {
            kit.shield_health
        } else {
            ((barrier.max_health + kit.modifiers.shield_health_flat)
                * kit.modifiers.shield_health_mult)
                .max(0.0)
        };
        Self::new_with_params(
            center,
            forward,
            barrier.width_uu,
            barrier.height_uu,
            hp,
            kit.infinite_shield,
        )
    }

    fn new_with_params(
        center: [f32; 3],
        forward: [f32; 3],
        width_uu: f32,
        height_uu: f32,
        max_health: f32,
        infinite: bool,
    ) -> Option<Self> {
        let fwd = normalize3(forward)?;
        let world_up = if fwd[2].abs() < 0.99 {
            [0.0, 0.0, 1.0]
        } else {
            [0.0, 1.0, 0.0]
        };
        let right = normalize3(cross3(fwd, world_up))?;
        let up = normalize3(cross3(right, fwd))?;
        Some(Self {
            center,
            forward: fwd,
            right,
            up,
            half_width: width_uu * 0.5,
            half_height: height_uu * 0.5,
            health: max_health,
            max_health,
            infinite,
        })
    }

    /// Tests whether an incoming ray intercepts the active shield plane and subtracts
    /// `incoming_damage` (unless `infinite == true`) with zero bleed-through.
    pub fn intercept_ray(
        &mut self,
        origin: [f32; 3],
        dir: [f32; 3],
        incoming_damage: f32,
    ) -> ShieldInterceptResult {
        if !self.infinite && self.health <= 0.0 {
            return ShieldInterceptResult {
                intercepted: false,
                hit_location: [0.0; 3],
                absorbed_damage: 0.0,
                remaining_shield_hp: 0.0,
                shield_broken: true,
            };
        }
        let miss = |hp: f32| ShieldInterceptResult {
            intercepted: false,
            hit_location: [0.0; 3],
            absorbed_damage: 0.0,
            remaining_shield_hp: hp,
            shield_broken: false,
        };
        let Some(unit_dir) = normalize3(dir) else {
            return miss(self.health);
        };
        let denom = dot3(unit_dir, self.forward);
        if denom.abs() < 1e-6 {
            return miss(self.health);
        }
        let t = dot3(sub3(self.center, origin), self.forward) / denom;
        if t < 0.0 {
            return miss(self.health);
        }
        let hit = add3(origin, scale3(unit_dir, t));
        let rel = sub3(hit, self.center);
        let u = dot3(rel, self.right);
        let v = dot3(rel, self.up);
        if u.abs() > self.half_width || v.abs() > self.half_height {
            return miss(self.health);
        }

        let dmg = incoming_damage.max(0.0);
        if !self.infinite {
            self.health = (self.health - dmg).max(0.0);
        }
        ShieldInterceptResult {
            intercepted: true,
            hit_location: hit,
            absorbed_damage: dmg,
            remaining_shield_hp: self.health,
            shield_broken: !self.infinite && self.health <= 0.0,
        }
    }
}

/// Computes piercing projectile damage with parameterized per-pierce `bonus_ratio`.
#[inline]
pub fn fireball_pierce_damage_with_ratio(
    base_damage: f32,
    pierce_bonus_ratio: f32,
    pierce_index: usize,
) -> f32 {
    base_damage.max(0.0) * (1.0 + pierce_bonus_ratio.max(0.0) * (pierce_index as f32))
}

/// Computes Fernando Fireball damage for target `pierce_index` (`0`-based), scaling `+20%`
/// per subsequent champion pierced.
#[inline]
pub fn fireball_pierce_damage(base_damage: f32, pierce_index: usize) -> f32 {
    fireball_pierce_damage_with_ratio(base_damage, FIREBALL_PIERCE_BONUS_RATIO, pierce_index)
}

/// Sweeps a projectile sphere (`radius_uu`) along `origin + t * dir` up to `max_distance`,
/// piercing targets in ascending distance order with parameterized damage & pierce ratio.
pub fn evaluate_fireball_sweep_with_params(
    origin: [f32; 3],
    dir: [f32; 3],
    max_distance: f32,
    radius_uu: f32,
    targets: &[TargetHitbox],
    base_damage: f32,
    pierce_bonus_ratio: f32,
) -> Vec<(usize, f32, HitResult)> {
    let Some(unit_dir) = normalize3(dir) else {
        return Vec::new();
    };
    let mut hits: Vec<(usize, f32, HitResult)> = Vec::new();
    for (idx, target) in targets.iter().enumerate() {
        if let Some((dist, _)) = target
            .cylinder
            .intersect_swept_sphere(origin, unit_dir, radius_uu)
            .filter(|(d, _)| *d <= max_distance)
        {
            let res = target.evaluate_swept_sphere_hit(origin, unit_dir, radius_uu, None);
            if res.struck {
                hits.push((idx, dist, res));
            }
        }
    }
    hits.sort_by(|a, b| a.1.total_cmp(&b.1));
    hits.into_iter()
        .enumerate()
        .map(|(pierce_idx, (target_idx, _dist, res))| {
            (
                target_idx,
                fireball_pierce_damage_with_ratio(base_damage, pierce_bonus_ratio, pierce_idx),
                res,
            )
        })
        .collect()
}

/// Sweeps Fernando's Fireball (`radius = 40 UU`) with `+20%` per-pierce damage scaling.
pub fn evaluate_fireball_sweep(
    origin: [f32; 3],
    dir: [f32; 3],
    max_distance: f32,
    targets: &[TargetHitbox],
    base_damage: f32,
) -> Vec<(usize, f32, HitResult)> {
    evaluate_fireball_sweep_with_params(
        origin,
        dir,
        max_distance,
        FIREBALL_RADIUS_UU,
        targets,
        base_damage,
        FIREBALL_PIERCE_BONUS_RATIO,
    )
}

/// Result of a Charge (`TgDevice_Charge`) capsule sweep along a dash vector.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChargeSweepResult {
    pub struck_target_index: Option<usize>,
    pub damage: f32,
    pub hit_location: [f32; 3],
}

/// Sweeps a dash capsule (`pawn_radius`) along `origin + t * dir` up to `max_distance`,
/// returning the first champion struck with `impact_damage`.
pub fn evaluate_charge_sweep_with_damage(
    origin: [f32; 3],
    dir: [f32; 3],
    max_distance: f32,
    pawn_radius: f32,
    targets: &[TargetHitbox],
    impact_damage: f32,
) -> ChargeSweepResult {
    let Some(unit_dir) = normalize3(dir) else {
        return ChargeSweepResult {
            struck_target_index: None,
            damage: 0.0,
            hit_location: [0.0; 3],
        };
    };
    let mut best: Option<(usize, f32, [f32; 3])> = None;
    for (idx, target) in targets.iter().enumerate() {
        if let Some((dist, hit_loc)) =
            target
                .cylinder
                .intersect_swept_sphere(origin, unit_dir, pawn_radius.max(0.0))
        {
            if dist <= max_distance && best.is_none_or(|(_, best_d, _)| dist < best_d) {
                best = Some((idx, dist, hit_loc));
            }
        }
    }

    match best {
        Some((idx, _, hit_location)) => ChargeSweepResult {
            struck_target_index: Some(idx),
            damage: impact_damage.max(0.0),
            hit_location,
        },
        None => ChargeSweepResult {
            struck_target_index: None,
            damage: 0.0,
            hit_location: [0.0; 3],
        },
    }
}

/// Sweeps Fernando's Charge capsule (`200` base impact damage).
pub fn evaluate_charge_sweep(
    origin: [f32; 3],
    dir: [f32; 3],
    max_distance: f32,
    pawn_radius: f32,
    targets: &[TargetHitbox],
) -> ChargeSweepResult {
    evaluate_charge_sweep_with_damage(
        origin,
        dir,
        max_distance,
        pawn_radius,
        targets,
        CHARGE_DAMAGE,
    )
}

/// Clamps an ally's health within `aura_radius_uu` above `min_health_floor.min(max_hp)`.
pub fn apply_immortal_aura_clamp_with_params(
    aura_center: [f32; 3],
    target_pos: [f32; 3],
    current_hp: f32,
    max_hp: f32,
    aura_radius_uu: f32,
    min_health_floor: f32,
) -> f32 {
    let dist = len3(sub3(target_pos, aura_center));
    if dist <= aura_radius_uu {
        current_hp.max(min_health_floor.min(max_hp))
    } else {
        current_hp
    }
}

/// Clamps an ally's health during Fernando's Immortal (`TgDevice_Immortal`) aura (`600 UU`, `1500 HP`).
pub fn apply_immortal_aura_clamp(
    aura_center: [f32; 3],
    target_pos: [f32; 3],
    current_hp: f32,
    max_hp: f32,
) -> f32 {
    apply_immortal_aura_clamp_with_params(
        aura_center,
        target_pos,
        current_hp,
        max_hp,
        IMMORTAL_AURA_RADIUS_UU,
        IMMORTAL_MIN_HEALTH_FLOOR,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::combat::hitbox::HeadHitbox;
    use immortal_core::ChampionId;
    use immortal_entities::{
        champions::fernando, presets::jimhas_op_fernando, presets::retail_8_1,
    };

    #[test]
    fn test_fernando_flame_lance_cone_bounds() {
        let in_cone = CylinderHitbox::new([600.0, 0.0, 0.0], 42.0, 176.0);
        assert!(evaluate_flame_lance_cone(
            [0.0, 0.0, 90.0],
            [1.0, 0.0, 0.0],
            &in_cone
        ));

        let out_range = CylinderHitbox::new([1400.0, 0.0, 0.0], 42.0, 176.0);
        assert!(!evaluate_flame_lance_cone(
            [0.0, 0.0, 90.0],
            [1.0, 0.0, 0.0],
            &out_range
        ));

        let out_angle = CylinderHitbox::new([200.0, 400.0, 0.0], 42.0, 176.0);
        assert!(!evaluate_flame_lance_cone(
            [0.0, 0.0, 90.0],
            [1.0, 0.0, 0.0],
            &out_angle
        ));
    }

    #[test]
    fn test_fernando_shield_retail_and_jimhas_op_infinite() {
        let mk_shield = |preset| {
            let kit = EffectiveKit::resolve(&fernando::SPEC, None, &[], &[], Some(preset));
            ShieldBarrier::from_kit(
                [100.0, 0.0, 100.0],
                [1.0, 0.0, 0.0],
                &kit,
                &SHIELD_BARRIER_SPEC,
            )
            .unwrap()
        };
        let mut shield = mk_shield(&retail_8_1::SPEC);
        assert!(!shield.infinite && (shield.health - 4000.0).abs() < f32::EPSILON);

        let hit1 = shield.intercept_ray([500.0, 50.0, 120.0], [-1.0, 0.0, 0.0], 1200.0);
        assert!(hit1.intercepted && !hit1.shield_broken && hit1.remaining_shield_hp == 2800.0);

        let hit2 = shield.intercept_ray([500.0, 0.0, 100.0], [-1.0, 0.0, 0.0], 3500.0);
        assert!(hit2.intercepted && hit2.shield_broken && hit2.remaining_shield_hp == 0.0);
        assert!(
            !shield
                .intercept_ray([500.0, 0.0, 100.0], [-1.0, 0.0, 0.0], 500.0)
                .intercepted
        );

        let mut op_shield = mk_shield(&jimhas_op_fernando::SPEC);
        assert!(op_shield.infinite && (op_shield.health - 40_000.0).abs() < f32::EPSILON);
        let op_hit = op_shield.intercept_ray([500.0, 0.0, 100.0], [-1.0, 0.0, 0.0], 99_999.0);
        assert!(op_hit.intercepted && !op_hit.shield_broken);
        assert_eq!(
            (op_hit.absorbed_damage, op_hit.remaining_shield_hp),
            (99_999.0, 40_000.0)
        );
    }

    #[test]
    fn test_fireball_pierce_charge_and_immortal_aura() {
        let cyl = |x, r, h| CylinderHitbox::new([x, 0.0, 0.0], r, h);
        let head = |x, z, r| HeadHitbox::new([x, 0.0, z], r);
        let t0 = TargetHitbox::new_normalized(
            ChampionId::EVIE,
            cyl(300.0, 36.0, 160.0),
            head(300.0, 140.0, 14.0),
        );
        let t1 = TargetHitbox::new_normalized(
            ChampionId::VIKTOR,
            cyl(600.0, 38.0, 170.0),
            head(600.0, 145.0, 15.0),
        );
        let t2 = TargetHitbox::new_normalized(
            ChampionId::CASSIE,
            cyl(900.0, 36.0, 165.0),
            head(900.0, 140.0, 14.0),
        );

        let hits = evaluate_fireball_sweep(
            [0.0, 0.0, 90.0],
            [1.0, 0.0, 0.0],
            2000.0,
            &[t2, t0, t1],
            450.0,
        );
        assert_eq!(hits.len(), 3);
        assert_eq!(hits[0].0, 1);
        assert!((hits[0].1 - 450.0).abs() < 1e-4);
        assert!((hits[1].1 - 540.0).abs() < 1e-4);
        assert!((hits[2].1 - 630.0).abs() < 1e-4);

        let charge =
            evaluate_charge_sweep([0.0, 0.0, 90.0], [1.0, 0.0, 0.0], 1000.0, 42.0, &[t1, t0]);
        assert_eq!(
            (charge.struck_target_index, charge.damage),
            (Some(1), 200.0)
        );

        let scaled = evaluate_charge_sweep_with_damage(
            [0.0, 0.0, 90.0],
            [1.0, 0.0, 0.0],
            1000.0,
            42.0,
            &[t1, t0],
            600.0,
        );
        assert_eq!(scaled.damage, 600.0);
        assert_eq!(
            apply_immortal_aura_clamp([0.0; 3], [300.0, 0.0, 0.0], 100.0, 4600.0),
            1500.0
        );
        assert_eq!(
            apply_immortal_aura_clamp([0.0; 3], [700.0, 0.0, 0.0], 100.0, 4600.0),
            100.0
        );
    }
}
