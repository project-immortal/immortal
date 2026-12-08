// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! # World SAT Collision & Authoritative Movement / Combat Integration
//! Bridges `immortal-extract` (`ADOPT-01` SAT `ConvexHull` / `AggregateGeometry`),
//! `physics.rs` (`ADOPT-03` steep-surface / heavy-wall correction), and
//! `combat/` (`ADOPT-02` dual-stage hitbox & cone attack math).

use crate::combat::{
    add3, dot3, evaluate_cone_attack_hitbox, len3, normalize3, scale3, sub3, CylinderHitbox,
    FLAME_LANCE_HALF_ANGLE_DEG, FLAME_LANCE_RANGE_UU, FLAME_LANCE_TICK_DAMAGE,
};
use crate::physics::{resolve_surface_velocity, STEEP_SURFACE_COS_45};
use anyhow::{Context, Result};
use immortal_core::ChampionId;
use immortal_entities::abilities::AbilityBehavior;
use immortal_entities::champions::fernando::FLAME_LANCE_SPEC;
use immortal_entities::{
    champion_by_id, champion_by_legacy_id, maps::shooting_range, AbilitySlot, ConeDotSpec,
    EffectiveKit, MapSpec,
};
use immortal_extract::collision::{extract_world_collision, RaycastHit, WorldCollisionExport};
use immortal_extract::UpkPackage;
use std::path::{Path, PathBuf};

pub use immortal_core::{PHYS_FALLING, PHYS_WALKING};

const PAWN_COLLISION_RADIUS_UU: f32 = 45.0;
const PAWN_COLLISION_HEIGHT_UU: f32 = 180.0;
const PAWN_GROUND_PROBE_DIST_UU: f32 = 105.0;
const MOVE_CORRECTION_THRESHOLD_UU: f32 = 25.0;
const MAX_SERVER_SPEED_UU_PER_SEC: f32 = 2500.0;
const MIN_STEP_CAP_UU: f32 = 120.0;
const GRAVITY_UU_PER_SEC2: f32 = 980.0;
const HERMETIC_FLOOR_Z: f32 = 169.0;

/// Parameterized cone weapon specification used for world-occluded cone hit evaluation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WeaponConeParams {
    pub range_uu: f32,
    pub half_angle_deg: f32,
    pub tick_damage: f32,
}

impl From<&ConeDotSpec> for WeaponConeParams {
    fn from(spec: &ConeDotSpec) -> Self {
        Self {
            range_uu: spec.range_uu,
            half_angle_deg: spec.half_angle_deg,
            tick_damage: spec.direct_tick_damage,
        }
    }
}

impl WeaponConeParams {
    /// Derives primary cone attack parameters from a resolved `EffectiveKit`.
    pub fn from_kit(kit: &EffectiveKit) -> Self {
        let base_cone = champion_by_id(kit.champion_id)
            .and_then(|champ| {
                champ.abilities.iter().find_map(|ab| match ab.behavior {
                    Some(AbilityBehavior::ConeDot(cone)) => Some((ab.slot, cone)),
                    _ => None,
                })
            })
            .unwrap_or((AbilitySlot::Primary, FLAME_LANCE_SPEC));
        let eff_dmg = kit
            .abilities
            .iter()
            .find(|ab| ab.slot == base_cone.0)
            .map_or(base_cone.1.direct_tick_damage * kit.damage_mult, |ab| {
                ab.damage
            });
        Self {
            range_uu: base_cone.1.range_uu,
            half_angle_deg: base_cone.1.half_angle_deg,
            tick_damage: eff_dmg,
        }
    }
}

/// Outcome of authoritative server validation for an inbound `ServerMove`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MoveResolution {
    pub accepted_location: [f32; 3],
    pub velocity: [f32; 3],
    pub physics: u32,
    pub needs_correction: bool,
    pub surface_normal: Option<[f32; 3]>,
}

/// Outcome of evaluating a server-authoritative cone weapon attack.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FlameLanceAttackResult {
    pub struck: bool,
    pub occluded: bool,
    pub damage: f32,
}

/// Server-authoritative world collision scene backed by map collision `.upk` volumes
/// or a deterministic hermetic courtyard floor when `.upk` files are absent.
#[derive(Debug, Clone)]
pub struct WorldCollisionScene {
    pub volumes: Vec<WorldCollisionExport>,
    pub from_real_upk: bool,
    pub synthetic_floor_z: Option<f32>,
}

impl WorldCollisionScene {
    /// Loads `Shootingrange_Collision.upk` from `upk_dir` translated into world space,
    /// falling back to `hermetic()` if the collision package is absent.
    pub fn from_upk_dir(upk_dir: &Path) -> Result<Self> {
        Self::from_upk_dir_for_map(upk_dir, &shooting_range::SPEC)
    }

    /// Loads the collision sublevel UPK declared by `map` from `upk_dir`, falling back to
    /// `hermetic()` if the collision package is absent on disk.
    pub fn from_upk_dir_for_map(upk_dir: &Path, map: &MapSpec) -> Result<Self> {
        let Some(collision_upk) = find_collision_upk(upk_dir, map) else {
            return Ok(Self::hermetic());
        };
        let mut pkg = UpkPackage::open_file(&collision_upk)
            .with_context(|| format!("Failed to open {}", collision_upk.display()))?;
        let volumes = extract_world_collision(&mut pkg).with_context(|| {
            format!(
                "Failed to extract world collision from {}",
                collision_upk.display()
            )
        })?;
        Ok(Self {
            volumes,
            from_real_upk: true,
            synthetic_floor_z: None,
        })
    }

    /// Builds a deterministic hermetic courtyard floor at `z = 169.0` (`PSL-INV-001`).
    pub fn hermetic() -> Self {
        Self {
            volumes: Vec::new(),
            from_real_upk: false,
            synthetic_floor_z: Some(HERMETIC_FLOOR_Z),
        }
    }

    /// Returns the number of loaded world-space collision volumes.
    pub fn volume_count(&self) -> usize {
        self.volumes.len()
    }

    /// Returns the nearest raycast hit across all collision volumes and optional synthetic floor.
    pub fn raycast(&self, origin: [f32; 3], dir: [f32; 3], max_dist: f32) -> Option<RaycastHit> {
        self.sweep_with_base_flag(origin, dir, 0.0, max_dist)
            .map(|(hit, _)| hit)
    }

    /// Returns the nearest swept-sphere hit across all collision volumes and optional floor.
    pub fn sphere_sweep(
        &self,
        origin: [f32; 3],
        dir: [f32; 3],
        radius: f32,
        max_dist: f32,
    ) -> Option<RaycastHit> {
        self.sweep_with_base_flag(origin, dir, radius.max(0.0), max_dist)
            .map(|(hit, _)| hit)
    }

    fn sweep_with_base_flag(
        &self,
        origin: [f32; 3],
        dir: [f32; 3],
        radius: f32,
        max_dist: f32,
    ) -> Option<(RaycastHit, bool)> {
        let dir = normalize3(dir)?;
        let mut best: Option<(RaycastHit, bool)> = None;

        for vol in &self.volumes {
            let geom = &vol.export.geometry;
            let hit = if radius > 0.0 {
                geom.sphere_sweep(origin, dir, radius, max_dist)
            } else {
                geom.raycast(origin, dir, max_dist)
            };
            if let Some(hit) = hit.filter(|h| best.is_none_or(|(b, _)| h.distance < b.distance)) {
                best = Some((hit, vol.m_b_can_base_on));
            }
        }

        if let Some(floor_z) = self.synthetic_floor_z {
            if let Some(hit) = raycast_horizontal_plane(origin, dir, radius, floor_z, max_dist)
                .filter(|h| best.is_none_or(|(b, _)| h.distance < b.distance))
            {
                best = Some((hit, hit.normal[2] >= STEEP_SURFACE_COS_45));
            }
        }

        best
    }

    /// Validates and resolves an inbound `ServerMove` step against world collision (`ADOPT-01`)
    /// and steep-surface / heavy-wall physics (`ADOPT-03`).
    pub fn resolve_player_move(
        &self,
        prev_loc: [f32; 3],
        client_loc: [f32; 3],
        accel: [f32; 3],
        dt_sec: f32,
    ) -> MoveResolution {
        let dt = dt_sec.clamp(0.001, 0.25);
        let delta = sub3(client_loc, prev_loc);
        let dist = len3(delta);
        let max_step = (MAX_SERVER_SPEED_UU_PER_SEC * dt).max(MIN_STEP_CAP_UU);
        let clamped_dist = dist.min(max_step);

        let mut surface_normal = None;
        let mut velocity = if dist > 1e-3 {
            scale3(delta, clamped_dist / (dist * dt))
        } else {
            scale3(accel, dt)
        };

        let accepted_location = if clamped_dist > 1e-3 {
            let dir = scale3(delta, 1.0 / dist);
            let sweep =
                self.sweep_with_base_flag(prev_loc, dir, PAWN_COLLISION_RADIUS_UU, clamped_dist);
            if let Some((hit, vol_can_base_on)) = sweep.filter(|(h, _)| h.distance < clamped_dist) {
                surface_normal = Some(hit.normal);
                let can_base = vol_can_base_on && hit.normal[2] >= STEEP_SURFACE_COS_45;
                let (resolved_vel, _) = resolve_surface_velocity(
                    velocity,
                    hit.normal,
                    can_base,
                    GRAVITY_UU_PER_SEC2,
                    dt,
                );
                velocity = resolved_vel;
                if hit.distance > 1e-4 {
                    let contact_pos = add3(prev_loc, scale3(dir, (hit.distance - 0.1).max(0.0)));
                    let rem_frac = ((clamped_dist - hit.distance) / clamped_dist).max(0.0);
                    add3(contact_pos, scale3(resolved_vel, dt * rem_frac))
                } else {
                    let clamped_delta = scale3(dir, clamped_dist);
                    let vn = dot3(clamped_delta, hit.normal);
                    let tangent = if vn < 0.0 {
                        sub3(clamped_delta, scale3(hit.normal, vn))
                    } else {
                        clamped_delta
                    };
                    add3(prev_loc, tangent)
                }
            } else {
                add3(prev_loc, scale3(dir, clamped_dist))
            }
        } else {
            prev_loc
        };

        let physics = if self
            .raycast(
                accepted_location,
                [0.0, 0.0, -1.0],
                PAWN_GROUND_PROBE_DIST_UU,
            )
            .is_some()
        {
            PHYS_WALKING
        } else {
            PHYS_FALLING
        };

        let needs_correction =
            len3(sub3(accepted_location, client_loc)) > MOVE_CORRECTION_THRESHOLD_UU;
        MoveResolution {
            accepted_location,
            velocity,
            physics,
            needs_correction,
            surface_normal,
        }
    }

    /// Evaluates a parameterized server-authoritative cone weapon attack (`ADOPT-02`)
    /// with world line-of-sight occlusion (`ADOPT-01`).
    pub fn evaluate_cone_attack(
        &self,
        attacker_loc: [f32; 3],
        attacker_yaw_units: i32,
        target_loc: [f32; 3],
        target_radius: f32,
        target_height: f32,
        cone: WeaponConeParams,
    ) -> FlameLanceAttackResult {
        let yaw_rad = (attacker_yaw_units as f32) * (std::f32::consts::TAU / 65536.0);
        let forward = [yaw_rad.cos(), yaw_rad.sin(), 0.0];
        let target_base = [
            target_loc[0],
            target_loc[1],
            target_loc[2] - target_height * 0.5,
        ];
        let target_cylinder = CylinderHitbox::new(target_base, target_radius, target_height);

        if !evaluate_cone_attack_hitbox(
            attacker_loc,
            forward,
            &target_cylinder,
            cone.range_uu,
            cone.half_angle_deg,
        ) {
            return FlameLanceAttackResult {
                struck: false,
                occluded: false,
                damage: 0.0,
            };
        }

        let to_target = sub3(target_loc, attacker_loc);
        let dist = len3(to_target).min(cone.range_uu);
        if dist > 1e-3 {
            if let Some(hit) = self.raycast(attacker_loc, to_target, dist) {
                if hit.distance + 1.0 < dist {
                    return FlameLanceAttackResult {
                        struck: false,
                        occluded: true,
                        damage: 0.0,
                    };
                }
            }
        }

        FlameLanceAttackResult {
            struck: true,
            occluded: false,
            damage: cone.tick_damage,
        }
    }

    /// Evaluates a server-authoritative Fernando Flame Lance cone attack (`ADOPT-02`)
    /// with world line-of-sight occlusion (`ADOPT-01`).
    pub fn evaluate_flame_lance_attack(
        &self,
        attacker_loc: [f32; 3],
        attacker_yaw_units: i32,
        target_loc: [f32; 3],
        target_champion: ChampionId,
    ) -> FlameLanceAttackResult {
        let (target_radius, target_height) = champion_by_id(target_champion)
            .or_else(|| champion_by_legacy_id(target_champion.as_u32()))
            .map_or((PAWN_COLLISION_RADIUS_UU, PAWN_COLLISION_HEIGHT_UU), |c| {
                (c.base_stats.collision_radius, c.base_stats.collision_height)
            });
        self.evaluate_cone_attack(
            attacker_loc,
            attacker_yaw_units,
            target_loc,
            target_radius,
            target_height,
            WeaponConeParams {
                range_uu: FLAME_LANCE_RANGE_UU,
                half_angle_deg: FLAME_LANCE_HALF_ANGLE_DEG,
                tick_damage: FLAME_LANCE_TICK_DAMAGE,
            },
        )
    }
}

fn find_collision_upk(upk_dir: &Path, map: &MapSpec) -> Option<PathBuf> {
    let stem = map
        .sublevels
        .iter()
        .find(|s| s.ends_with("_collision"))
        .copied()
        .unwrap_or("shootingrange_collision");
    let direct = upk_dir.join(format!("{stem}.upk"));
    if direct.exists() {
        return Some(direct);
    }
    let target_lower = format!("{stem}.upk").to_ascii_lowercase();
    std::fs::read_dir(upk_dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .find(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.to_ascii_lowercase() == target_lower)
        })
}

fn raycast_horizontal_plane(
    origin: [f32; 3],
    dir: [f32; 3],
    radius: f32,
    plane_z: f32,
    max_dist: f32,
) -> Option<RaycastHit> {
    if dir[2].abs() < 1e-6 {
        return None;
    }
    let t = (plane_z + radius - origin[2]) / dir[2];
    (0.0..=max_dist).contains(&t).then(|| RaycastHit {
        distance: t,
        point: add3(origin, scale3(dir, t)),
        normal: [0.0, 0.0, 1.0],
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::detect_default_upk_dir;
    use immortal_entities::{champions::fernando, presets::jimhas_op_fernando};
    use immortal_extract::collision::{AggregateGeometry, BoxElem, CollisionExport};

    fn scene_with_wall_at_x(wall_x: f32) -> WorldCollisionScene {
        let wall_box = BoxElem {
            transform: [
                [1.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
                [wall_x, 0.0, 260.0, 1.0],
            ],
            x: 40.0,
            y: 400.0,
            z: 400.0,
            no_rb_collision: false,
            per_poly_shape: false,
        };
        WorldCollisionScene {
            volumes: vec![WorldCollisionExport {
                export: CollisionExport {
                    export_index: 1,
                    class_name: "BrushComponent".to_string(),
                    object_name: "TestWall".to_string(),
                    full_path: "Test.TestWall".to_string(),
                    geometry: AggregateGeometry {
                        convex_hulls: Vec::new(),
                        boxes: vec![wall_box],
                        spheres: Vec::new(),
                        sphyls: Vec::new(),
                    },
                },
                world_location: [wall_x, 0.0, 260.0],
                m_b_can_base_on: false,
            }],
            from_real_upk: false,
            synthetic_floor_z: Some(HERMETIC_FLOOR_Z),
        }
    }

    #[test]
    fn test_resolve_player_move_walk_wall_teleport_and_floor_stability() {
        let scene = WorldCollisionScene::hermetic();
        let walk = scene.resolve_player_move(
            [-224.0, 0.0, 259.0],
            [-200.0, 10.0, 259.0],
            [100.0, 0.0, 0.0],
            0.016,
        );
        assert!(!walk.needs_correction && walk.physics == PHYS_WALKING);
        assert!(
            (walk.accepted_location[0] - (-200.0)).abs() < 1e-3 && walk.surface_normal.is_none()
        );

        let walled = scene_with_wall_at_x(100.0);
        let wall_res = walled.resolve_player_move(
            [20.0, 0.0, 259.0],
            [120.0, 40.0, 259.0],
            [100.0, 50.0, 0.0],
            0.05,
        );
        assert!(wall_res.needs_correction && wall_res.surface_normal.is_some());
        assert!(
            (wall_res.accepted_location[2] - 259.0).abs() < 1e-2
                && wall_res.accepted_location[0] < 80.0
        );

        let tp =
            scene.resolve_player_move([-224.0, 0.0, 259.0], [5000.0, 0.0, 259.0], [0.0; 3], 0.016);
        assert!(tp.needs_correction && tp.accepted_location[0] < 0.0);

        let mut loc = [-224.0, 0.0, 259.0];
        for _ in 0..100 {
            let res =
                scene.resolve_player_move(loc, [loc[0], loc[1], loc[2] - 4.0], [0.0; 3], 0.016);
            assert!(res.accepted_location[2] <= 259.0 + 1e-4 && !res.needs_correction);
            loc = res.accepted_location;
        }
        assert!(loc[2] >= HERMETIC_FLOOR_Z + PAWN_COLLISION_RADIUS_UU - 1.0);
    }

    #[test]
    #[ignore = "requires local Paladins UPKs via IMMORTAL_UPK_DIR"]
    fn test_real_shootingrange_collision_spawn_is_clear_air_if_present() {
        let upk_dir =
            detect_default_upk_dir().expect("IMMORTAL_UPK_DIR or local Paladins UPKs required");
        let scene = WorldCollisionScene::from_upk_dir(&upk_dir).unwrap();
        assert!(scene.from_real_upk && !scene.volumes.is_empty());
        assert!(scene
            .volumes
            .iter()
            .any(|v| v.world_location != [0.0, 0.0, 0.0]));

        let hit = scene.sphere_sweep([-224.0, 0.0, 259.0], [0.0, 0.0, -1.0], 45.0, 20.0);
        assert!(
            hit.is_none_or(|h| h.distance > 0.1),
            "Spawn (-224, 0, 259) must be clear air, hit: {:?}",
            hit
        );
    }

    #[test]
    fn test_flame_lance_attack_hit_wall_occlusion_and_preset_cone() {
        let open_scene = WorldCollisionScene::hermetic();
        let hit = open_scene.evaluate_flame_lance_attack(
            [0.0, 0.0, 259.0],
            0,
            [600.0, 0.0, 259.0],
            ChampionId::Fernando,
        );
        assert!(
            hit.struck
                && !hit.occluded
                && (hit.damage - FLAME_LANCE_TICK_DAMAGE).abs() < f32::EPSILON
        );

        let op_kit = EffectiveKit::resolve(
            &fernando::SPEC,
            None,
            &[],
            &[],
            Some(&jimhas_op_fernando::SPEC),
        );
        let op_hit = open_scene.evaluate_cone_attack(
            [0.0, 0.0, 259.0],
            0,
            [600.0, 0.0, 259.0],
            45.0,
            180.0,
            WeaponConeParams::from_kit(&op_kit),
        );
        assert!(op_hit.struck && (op_hit.damage - 105.0).abs() < 1e-4);

        let walled_scene = scene_with_wall_at_x(300.0);
        let blocked = walled_scene.evaluate_flame_lance_attack(
            [0.0, 0.0, 259.0],
            0,
            [600.0, 0.0, 259.0],
            ChampionId::Fernando,
        );
        assert!(!blocked.struck && blocked.occluded && blocked.damage == 0.0);
    }
}
