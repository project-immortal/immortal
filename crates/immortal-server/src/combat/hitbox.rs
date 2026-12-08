// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Dual-stage target hitboxes (`CylinderComponent` + normalized skeletal `b_head`).

use super::{add3, dot3, normalize3, scale3, sub3};
use immortal_core::ChampionId;
use immortal_entities::ChampionSpec;

/// Canonical UE3 skeletal head bone name queried during Stage 2 headshot checks.
pub const HEAD_BONE_NAME: &str = "b_head";

/// Result of a dual-stage weapon raycast or swept-sphere hit evaluation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HitResult {
    pub struck: bool,
    pub hit_location: [f32; 3],
    pub is_headshot: bool,
}

impl HitResult {
    /// Returns a canonical miss result.
    pub const fn miss() -> Self {
        Self {
            struck: false,
            hit_location: [0.0, 0.0, 0.0],
            is_headshot: false,
        }
    }
}

/// Upright vertical cylinder capsule (`UE3 CylinderComponent`) rooted at `base` (`+Z` up).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CylinderHitbox {
    /// Bottom center `(x, y, z_min)` of the cylinder in Unreal Units.
    pub base: [f32; 3],
    /// Horizontal collision radius `R` in Unreal Units.
    pub radius: f32,
    /// Vertical cylinder height `H` in Unreal Units (`z_max = base[2] + height`).
    pub height: f32,
}

impl CylinderHitbox {
    /// Constructs a cylinder hitbox from bottom-center `base`, `radius`, and `height`.
    pub fn new(base: [f32; 3], radius: f32, height: f32) -> Self {
        Self {
            base,
            radius: radius.max(0.0),
            height: height.max(0.0),
        }
    }

    /// Constructs a cylinder hitbox from geometric `center`, `radius`, and `half_height`.
    pub fn from_center(center: [f32; 3], radius: f32, half_height: f32) -> Self {
        let hh = half_height.max(0.0);
        Self::new([center[0], center[1], center[2] - hh], radius, hh * 2.0)
    }

    /// Returns the geometric center of the cylinder.
    pub fn center(&self) -> [f32; 3] {
        [self.base[0], self.base[1], self.base[2] + self.height * 0.5]
    }

    /// Returns the earliest non-negative intersection `(distance, point)` of ray `origin + t * dir`
    /// with this finite upright cylinder, where `dir` does not need to be pre-normalized.
    pub fn intersect_ray(&self, origin: [f32; 3], dir: [f32; 3]) -> Option<(f32, [f32; 3])> {
        let dir = normalize3(dir)?;
        intersect_ray_vertical_cylinder(origin, dir, self.base, self.radius, self.height)
    }

    /// Tests a swept sphere of `sweep_radius` along ray `origin + t * dir` against this cylinder
    /// via Minkowski expansion `(radius + sweep_radius, height + 2 * sweep_radius)`.
    pub fn intersect_swept_sphere(
        &self,
        origin: [f32; 3],
        dir: [f32; 3],
        sweep_radius: f32,
    ) -> Option<(f32, [f32; 3])> {
        let dir = normalize3(dir)?;
        let r = sweep_radius.max(0.0);
        let expanded_base = [self.base[0], self.base[1], self.base[2] - r];
        intersect_ray_vertical_cylinder(
            origin,
            dir,
            expanded_base,
            self.radius + r,
            self.height + 2.0 * r,
        )
    }
}

/// Skeletal head sphere (`PhysicsAsset` `b_head` bone) tested only after Stage 1 cylinder hit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeadHitbox {
    pub bone_name: &'static str,
    pub center: [f32; 3],
    pub radius: f32,
}

impl HeadHitbox {
    /// Creates a head sphere centered at `center` with `radius` for `b_head`.
    pub fn new(center: [f32; 3], radius: f32) -> Self {
        Self {
            bone_name: HEAD_BONE_NAME,
            center,
            radius: radius.max(0.0),
        }
    }

    /// Returns the earliest non-negative intersection `(distance, point)` against this sphere.
    pub fn intersect_ray(&self, origin: [f32; 3], dir: [f32; 3]) -> Option<(f32, [f32; 3])> {
        let dir = normalize3(dir)?;
        intersect_ray_sphere(origin, dir, self.center, self.radius)
    }
}

/// Authoritative champion hitbox combining the Stage 1 cylinder and normalized Stage 2 `b_head`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TargetHitbox {
    pub champion_id: ChampionId,
    pub cylinder: CylinderHitbox,
    pub head: HeadHitbox,
}

impl TargetHitbox {
    /// Creates a `TargetHitbox` and normalizes `raw_head` inside `cylinder` bounds so cosmetic
    /// accessories or extreme animations cannot displace `b_head` outside the hit envelope.
    pub fn new_normalized(
        champion_id: ChampionId,
        cylinder: CylinderHitbox,
        raw_head: HeadHitbox,
    ) -> Self {
        let head = normalize_head_to_cylinder(&cylinder, raw_head);
        Self {
            champion_id,
            cylinder,
            head,
        }
    }

    /// Constructs a normalized `TargetHitbox` directly from a `ChampionSpec` anchored at `base`.
    pub fn from_champion_spec(spec: &ChampionSpec, base: [f32; 3], head_z_offset: f32) -> Self {
        let cyl = CylinderHitbox::new(
            base,
            spec.base_stats.collision_radius,
            spec.base_stats.collision_height,
        );
        let raw_head = HeadHitbox::new(
            [base[0], base[1], base[2] + head_z_offset],
            spec.base_stats.head_radius,
        );
        Self::new_normalized(spec.id, cyl, raw_head)
    }

    /// Evaluates a hitscan ray against this target using the two-stage hitbox model.
    pub fn evaluate_ray_hit(
        &self,
        origin: [f32; 3],
        dir: [f32; 3],
        headshot_tolerance: Option<f32>,
    ) -> HitResult {
        self.evaluate_swept_sphere_hit(origin, dir, 0.0, headshot_tolerance)
    }

    /// Evaluates a swept-sphere projectile trace `(origin, dir, sweep_radius)` against this target.
    pub fn evaluate_swept_sphere_hit(
        &self,
        origin: [f32; 3],
        dir: [f32; 3],
        sweep_radius: f32,
        headshot_tolerance: Option<f32>,
    ) -> HitResult {
        let Some(unit_dir) = normalize3(dir) else {
            return HitResult::miss();
        };
        let Some((cyl_dist, cyl_hit)) =
            self.cylinder
                .intersect_swept_sphere(origin, unit_dir, sweep_radius)
        else {
            return HitResult::miss();
        };

        let tolerance = headshot_tolerance.unwrap_or(self.cylinder.radius + 1.0);
        let effective_head_r = self.head.radius + sweep_radius.max(0.0);
        if let Some((head_dist, head_hit)) =
            intersect_ray_sphere(origin, unit_dir, self.head.center, effective_head_r)
        {
            if head_dist <= cyl_dist + tolerance {
                return HitResult {
                    struck: true,
                    hit_location: head_hit,
                    is_headshot: true,
                };
            }
        }

        HitResult {
            struck: true,
            hit_location: cyl_hit,
            is_headshot: false,
        }
    }
}

/// Normalizes a raw skeletal `b_head` sphere to reside strictly inside `cylinder` bounds,
/// eliminating skin/cosmetic pay-to-win or pay-to-lose hitbox artifacts.
pub fn normalize_head_to_cylinder(cylinder: &CylinderHitbox, raw_head: HeadHitbox) -> HeadHitbox {
    let max_head_r = (cylinder.radius * 0.6).max(1.0).min(cylinder.radius);
    let clamped_r = raw_head.radius.clamp(1.0_f32.min(max_head_r), max_head_r);

    let dx = raw_head.center[0] - cylinder.base[0];
    let dy = raw_head.center[1] - cylinder.base[1];
    let dist_xy = (dx * dx + dy * dy).sqrt();
    let max_xy_offset = (cylinder.radius - clamped_r).max(0.0);
    let (nx, ny) = if dist_xy > max_xy_offset && dist_xy > f32::EPSILON {
        let scale = max_xy_offset / dist_xy;
        (cylinder.base[0] + dx * scale, cylinder.base[1] + dy * scale)
    } else {
        (raw_head.center[0], raw_head.center[1])
    };

    let min_z = cylinder.base[2] + clamped_r;
    let max_z = cylinder.base[2] + cylinder.height - clamped_r;
    let nz = if min_z <= max_z {
        raw_head.center[2].clamp(min_z, max_z)
    } else {
        cylinder.base[2] + cylinder.height * 0.5
    };

    HeadHitbox::new([nx, ny, nz], clamped_r)
}

fn intersect_ray_vertical_cylinder(
    origin: [f32; 3],
    dir: [f32; 3],
    base: [f32; 3],
    radius: f32,
    height: f32,
) -> Option<(f32, [f32; 3])> {
    let z_min = base[2];
    let z_max = base[2] + height;
    let ox = origin[0] - base[0];
    let oy = origin[1] - base[1];
    let dx = dir[0];
    let dy = dir[1];

    let mut best_t: Option<f32> = None;
    let mut record = |t: f32| {
        if t >= 0.0 && best_t.is_none_or(|b| t < b) {
            best_t = Some(t);
        }
    };

    let a = dx * dx + dy * dy;
    let r2 = radius * radius;
    if a > 1e-8 {
        let b = 2.0 * (ox * dx + oy * dy);
        let c = ox * ox + oy * oy - r2;
        let disc = b * b - 4.0 * a * c;
        if disc >= 0.0 {
            let sqrt_d = disc.sqrt();
            let inv_2a = 0.5 / a;
            for t in [(-b - sqrt_d) * inv_2a, (-b + sqrt_d) * inv_2a] {
                if t >= 0.0 {
                    let z = origin[2] + t * dir[2];
                    if z >= z_min && z <= z_max {
                        record(t);
                    }
                }
            }
        }
    }

    if dir[2].abs() > 1e-8 {
        for z_cap in [z_min, z_max] {
            let t = (z_cap - origin[2]) / dir[2];
            if t >= 0.0 {
                let x = ox + t * dx;
                let y = oy + t * dy;
                if x * x + y * y <= r2 + 1e-4 {
                    record(t);
                }
            }
        }
    }

    best_t.map(|t| (t, add3(origin, scale3(dir, t))))
}

fn intersect_ray_sphere(
    origin: [f32; 3],
    dir: [f32; 3],
    center: [f32; 3],
    radius: f32,
) -> Option<(f32, [f32; 3])> {
    let oc = sub3(origin, center);
    let b = dot3(oc, dir);
    let c = dot3(oc, oc) - radius * radius;
    let disc = b * b - c;
    if disc < 0.0 {
        return None;
    }
    let sqrt_d = disc.sqrt();
    let t0 = -b - sqrt_d;
    let t1 = -b + sqrt_d;
    let t = if t0 >= 0.0 {
        t0
    } else if t1 >= 0.0 {
        t1
    } else {
        return None;
    };
    Some((t, add3(origin, scale3(dir, t))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use immortal_entities::champions::fernando;

    fn sample_fernando_target() -> TargetHitbox {
        let cyl = CylinderHitbox::new([0.0, 0.0, 0.0], 42.0, 176.0);
        let head = HeadHitbox::new([0.0, 0.0, 150.0], 16.0);
        TargetHitbox::new_normalized(ChampionId::FERNANDO, cyl, head)
    }

    #[test]
    fn test_dual_stage_ray_misses_and_hits() {
        let target = sample_fernando_target();
        let miss = target.evaluate_ray_hit([-200.0, 80.0, 90.0], [1.0, 0.0, 0.0], None);
        assert!(!miss.struck);
        assert!(!miss.is_headshot);

        let body = target.evaluate_ray_hit([-200.0, 0.0, 90.0], [1.0, 0.0, 0.0], None);
        assert!(body.struck);
        assert!(!body.is_headshot);
        assert!((body.hit_location[0] - (-42.0)).abs() < 1e-3);
        assert!((body.hit_location[2] - 90.0).abs() < 1e-3);

        let head = target.evaluate_ray_hit([-200.0, 0.0, 150.0], [1.0, 0.0, 0.0], None);
        assert!(head.struck);
        assert!(head.is_headshot);
        assert!((head.hit_location[0] - (-16.0)).abs() < 1e-3);
        assert!((head.hit_location[2] - 150.0).abs() < 1e-3);
    }

    #[test]
    fn test_skin_normalization_and_from_champion_spec() {
        let cyl = CylinderHitbox::new([0.0, 0.0, 0.0], 42.0, 176.0);
        let displaced_head = HeadHitbox::new([120.0, 0.0, 220.0], 80.0);
        let normalized = TargetHitbox::new_normalized(ChampionId::EVIE, cyl, displaced_head);

        let dx = normalized.head.center[0] - cyl.base[0];
        let dy = normalized.head.center[1] - cyl.base[1];
        let radial_dist = (dx * dx + dy * dy).sqrt();
        assert!(radial_dist + normalized.head.radius <= cyl.radius + 1e-4);
        assert!(
            normalized.head.center[2] + normalized.head.radius <= cyl.base[2] + cyl.height + 1e-4
        );

        let res = normalized.evaluate_ray_hit(
            [-200.0, normalized.head.center[1], normalized.head.center[2]],
            [1.0, 0.0, 0.0],
            None,
        );
        assert!(res.struck && res.is_headshot);

        let spec_target = TargetHitbox::from_champion_spec(&fernando::SPEC, [0.0, 0.0, 0.0], 150.0);
        assert_eq!(spec_target.champion_id, ChampionId::FERNANDO);
        assert_eq!(spec_target.cylinder.radius, 45.0);
        assert_eq!(spec_target.cylinder.height, 180.0);
    }
}
