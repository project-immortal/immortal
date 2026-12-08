// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Separating Axis Theorem (SAT) overlap, raycast, sphere-sweep, point-containment,
//! and hull-closure queries for pure-Rust collision primitives.

use super::types::{AggregateGeometry, BoxElem, ConvexHull, RaycastHit, SphereElem, SphylElem};

#[inline]
fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[inline]
fn sub3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[inline]
fn cross3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

#[inline]
fn len3(v: [f32; 3]) -> f32 {
    dot3(v, v).sqrt()
}

#[inline]
fn normalize3(v: [f32; 3]) -> [f32; 3] {
    let l = len3(v);
    if l > 1e-12 {
        [v[0] / l, v[1] / l, v[2] / l]
    } else {
        [0.0, 0.0, 1.0]
    }
}

fn world_to_local_point(tm: &[[f32; 4]; 4], p: [f32; 3]) -> [f32; 3] {
    let rel = [p[0] - tm[3][0], p[1] - tm[3][1], p[2] - tm[3][2]];
    [
        dot3(rel, [tm[0][0], tm[0][1], tm[0][2]]),
        dot3(rel, [tm[1][0], tm[1][1], tm[1][2]]),
        dot3(rel, [tm[2][0], tm[2][1], tm[2][2]]),
    ]
}

fn world_to_local_dir(tm: &[[f32; 4]; 4], d: [f32; 3]) -> [f32; 3] {
    [
        dot3(d, [tm[0][0], tm[0][1], tm[0][2]]),
        dot3(d, [tm[1][0], tm[1][1], tm[1][2]]),
        dot3(d, [tm[2][0], tm[2][1], tm[2][2]]),
    ]
}

fn local_to_world_dir(tm: &[[f32; 4]; 4], n: [f32; 3]) -> [f32; 3] {
    [
        n[0] * tm[0][0] + n[1] * tm[1][0] + n[2] * tm[2][0],
        n[0] * tm[0][1] + n[1] * tm[1][1] + n[2] * tm[2][1],
        n[0] * tm[0][2] + n[1] * tm[1][2] + n[2] * tm[2][2],
    ]
}

impl ConvexHull {
    /// Computes the maximum signed distance `Ax + By + Cz + D` across all vertices and planes.
    /// Returns `f32::INFINITY` if `vertices` or `plane_equations` is empty.
    pub fn max_plane_violation(&self) -> f32 {
        if self.vertices.is_empty() || self.plane_equations.is_empty() {
            return f32::INFINITY;
        }
        let mut max_v = f32::NEG_INFINITY;
        for p in &self.plane_equations {
            for v in &self.vertices {
                let d = p[0] * v[0] + p[1] * v[1] + p[2] * v[2] + p[3];
                if d > max_v {
                    max_v = d;
                }
            }
        }
        max_v
    }

    /// Validates hull closure: every vertex lies on or inside every half-space plane within `epsilon`.
    pub fn validate_closure(&self, epsilon: f32) -> bool {
        self.max_plane_violation() <= epsilon
    }

    /// Returns `true` if `point` lies inside (or within `epsilon` of) this convex hull.
    pub fn contains_point(&self, point: [f32; 3], epsilon: f32) -> bool {
        if self.plane_equations.is_empty() {
            return false;
        }
        if point[0] < self.aabb_min[0] - epsilon
            || point[0] > self.aabb_max[0] + epsilon
            || point[1] < self.aabb_min[1] - epsilon
            || point[1] > self.aabb_max[1] + epsilon
            || point[2] < self.aabb_min[2] - epsilon
            || point[2] > self.aabb_max[2] + epsilon
        {
            return false;
        }

        self.plane_equations
            .iter()
            .all(|p| p[0] * point[0] + p[1] * point[1] + p[2] * point[2] + p[3] <= epsilon)
    }

    /// Performs a raycast (`origin + t * dir`, `0 <= t <= max_distance`) against the convex hull.
    pub fn raycast(
        &self,
        origin: [f32; 3],
        dir: [f32; 3],
        max_distance: f32,
    ) -> Option<RaycastHit> {
        self.raycast_inflated(origin, dir, 0.0, max_distance)
    }

    /// Performs a sphere sweep of `radius` along `origin + t * dir` (`0 <= t <= max_distance`).
    pub fn sphere_sweep(
        &self,
        origin: [f32; 3],
        dir: [f32; 3],
        radius: f32,
        max_distance: f32,
    ) -> Option<RaycastHit> {
        self.raycast_inflated(origin, dir, radius.max(0.0), max_distance)
    }

    pub(super) fn raycast_inflated(
        &self,
        origin: [f32; 3],
        dir: [f32; 3],
        radius: f32,
        max_distance: f32,
    ) -> Option<RaycastHit> {
        if self.plane_equations.is_empty() || max_distance < 0.0 {
            return None;
        }

        let mut t_enter = 0.0f32;
        let mut t_exit = max_distance;
        let mut hit_normal: Option<[f32; 3]> = None;

        for p in &self.plane_equations {
            let n = [p[0], p[1], p[2]];
            let n_len = len3(n);
            let d = p[3] - radius * n_len;
            let dist = dot3(n, origin) + d;
            let denom = dot3(n, dir);

            if denom.abs() < 1e-8 {
                if dist > 1e-4 {
                    return None;
                }
            } else {
                let t = -dist / denom;
                if denom < 0.0 {
                    if t > t_enter {
                        t_enter = t;
                        hit_normal = Some(normalize3(n));
                    }
                } else if t < t_exit {
                    t_exit = t;
                }

                if t_enter > t_exit {
                    return None;
                }
            }
        }

        if t_enter <= t_exit && t_enter >= 0.0 && t_enter <= max_distance {
            let normal = hit_normal.unwrap_or_else(|| normalize3([-dir[0], -dir[1], -dir[2]]));
            let point = [
                origin[0] + dir[0] * t_enter,
                origin[1] + dir[1] * t_enter,
                origin[2] + dir[2] * t_enter,
            ];
            Some(RaycastHit {
                distance: t_enter,
                point,
                normal,
            })
        } else {
            None
        }
    }

    /// Separating Axis Theorem (SAT) overlap test between this convex hull and an AABB.
    pub fn intersects_aabb(&self, box_min: [f32; 3], box_max: [f32; 3]) -> bool {
        if self.vertices.is_empty() {
            return false;
        }
        for axis in 0..3 {
            if self.aabb_max[axis] < box_min[axis] || self.aabb_min[axis] > box_max[axis] {
                return false;
            }
        }

        let box_center = [
            0.5 * (box_min[0] + box_max[0]),
            0.5 * (box_min[1] + box_max[1]),
            0.5 * (box_min[2] + box_max[2]),
        ];
        let box_extents = [
            0.5 * (box_max[0] - box_min[0]),
            0.5 * (box_max[1] - box_min[1]),
            0.5 * (box_max[2] - box_min[2]),
        ];

        let separated_on_axis = |axis: [f32; 3]| -> bool {
            if dot3(axis, axis) < 1e-10 {
                return false;
            }
            let mut hull_min = f32::INFINITY;
            let mut hull_max = f32::NEG_INFINITY;
            for v in &self.vertices {
                let p = dot3(*v, axis);
                hull_min = hull_min.min(p);
                hull_max = hull_max.max(p);
            }
            let box_c = dot3(box_center, axis);
            let box_r = box_extents[0] * axis[0].abs()
                + box_extents[1] * axis[1].abs()
                + box_extents[2] * axis[2].abs();
            hull_max < box_c - box_r || hull_min > box_c + box_r
        };

        for p in &self.plane_equations {
            if separated_on_axis([p[0], p[1], p[2]]) {
                return false;
            }
        }

        const CARDINAL: [[f32; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        for edge in &self.edge_directions {
            for cardinal in &CARDINAL {
                if separated_on_axis(cross3(*cardinal, *edge)) {
                    return false;
                }
            }
        }

        true
    }
}

impl BoxElem {
    /// Checks whether a point lies inside (or within `epsilon` of) this oriented box.
    pub fn contains_point(&self, point: [f32; 3], epsilon: f32) -> bool {
        let local = world_to_local_point(&self.transform, point);
        let hx = 0.5 * self.x + epsilon;
        let hy = 0.5 * self.y + epsilon;
        let hz = 0.5 * self.z + epsilon;
        local[0].abs() <= hx && local[1].abs() <= hy && local[2].abs() <= hz
    }

    /// Raycasts against this oriented box (`radius >= 0` inflates half-extents conservatively).
    pub fn raycast(
        &self,
        origin: [f32; 3],
        dir: [f32; 3],
        radius: f32,
        max_distance: f32,
    ) -> Option<RaycastHit> {
        let lo = world_to_local_point(&self.transform, origin);
        let ld = world_to_local_dir(&self.transform, dir);
        let half = [
            0.5 * self.x + radius,
            0.5 * self.y + radius,
            0.5 * self.z + radius,
        ];

        let mut t_enter = 0.0f32;
        let mut t_exit = max_distance;
        let mut hit_local_normal: Option<[f32; 3]> = None;

        for axis in 0..3 {
            if ld[axis].abs() < 1e-8 {
                if lo[axis].abs() > half[axis] {
                    return None;
                }
            } else {
                let inv = 1.0 / ld[axis];
                let mut t1 = (-half[axis] - lo[axis]) * inv;
                let mut t2 = (half[axis] - lo[axis]) * inv;
                let mut n1 = [0.0f32; 3];
                n1[axis] = -1.0;
                if t1 > t2 {
                    std::mem::swap(&mut t1, &mut t2);
                    n1[axis] = 1.0;
                }
                if t1 > t_enter {
                    t_enter = t1;
                    hit_local_normal = Some(n1);
                }
                t_exit = t_exit.min(t2);
                if t_enter > t_exit {
                    return None;
                }
            }
        }

        if t_enter <= t_exit && t_enter >= 0.0 && t_enter <= max_distance {
            let local_n = hit_local_normal.unwrap_or_else(|| normalize3([-ld[0], -ld[1], -ld[2]]));
            let normal = normalize3(local_to_world_dir(&self.transform, local_n));
            let point = [
                origin[0] + dir[0] * t_enter,
                origin[1] + dir[1] * t_enter,
                origin[2] + dir[2] * t_enter,
            ];
            Some(RaycastHit {
                distance: t_enter,
                point,
                normal,
            })
        } else {
            None
        }
    }
}

impl SphereElem {
    /// Checks whether a point lies inside (or within `epsilon` of) this sphere.
    pub fn contains_point(&self, point: [f32; 3], epsilon: f32) -> bool {
        let center = [
            self.transform[3][0],
            self.transform[3][1],
            self.transform[3][2],
        ];
        let diff = sub3(point, center);
        let r = self.radius + epsilon;
        dot3(diff, diff) <= r * r
    }

    /// Raycasts against this sphere (`extra_radius >= 0` supports sphere sweeps).
    pub fn raycast(
        &self,
        origin: [f32; 3],
        dir: [f32; 3],
        extra_radius: f32,
        max_distance: f32,
    ) -> Option<RaycastHit> {
        let center = [
            self.transform[3][0],
            self.transform[3][1],
            self.transform[3][2],
        ];
        let oc = sub3(origin, center);
        let r = self.radius + extra_radius;
        let a = dot3(dir, dir);
        if a < 1e-12 {
            return None;
        }
        let b = dot3(oc, dir);
        let c = dot3(oc, oc) - r * r;
        if c <= 0.0 {
            let normal = if dot3(oc, oc) > 1e-12 {
                normalize3(oc)
            } else {
                normalize3([-dir[0], -dir[1], -dir[2]])
            };
            return Some(RaycastHit {
                distance: 0.0,
                point: origin,
                normal,
            });
        }
        let disc = b * b - a * c;
        if disc < 0.0 {
            return None;
        }
        let t = (-b - disc.sqrt()) / a;
        if t < 0.0 || t > max_distance {
            return None;
        }
        let point = [
            origin[0] + dir[0] * t,
            origin[1] + dir[1] * t,
            origin[2] + dir[2] * t,
        ];
        Some(RaycastHit {
            distance: t,
            point,
            normal: normalize3(sub3(point, center)),
        })
    }
}

impl SphylElem {
    /// Checks whether a point lies inside (or within `epsilon` of) this capsule (`Z`-axis aligned in local space).
    pub fn contains_point(&self, point: [f32; 3], epsilon: f32) -> bool {
        let local = world_to_local_point(&self.transform, point);
        let half_len = 0.5 * self.length;
        let clamped_z = local[2].clamp(-half_len, half_len);
        let dx = local[0];
        let dy = local[1];
        let dz = local[2] - clamped_z;
        let r = self.radius + epsilon;
        dx * dx + dy * dy + dz * dz <= r * r
    }
}

impl AggregateGeometry {
    /// Returns `true` if all convex hulls satisfy hull closure within `epsilon`.
    pub fn validate_closure(&self, epsilon: f32) -> bool {
        self.convex_hulls
            .iter()
            .all(|h| h.validate_closure(epsilon))
    }

    /// Returns `true` if `point` is contained in any primitive of this `AggregateGeometry`.
    pub fn contains_point(&self, point: [f32; 3], epsilon: f32) -> bool {
        self.convex_hulls
            .iter()
            .any(|h| h.contains_point(point, epsilon))
            || self
                .boxes
                .iter()
                .any(|b| !b.no_rb_collision && b.contains_point(point, epsilon))
            || self
                .spheres
                .iter()
                .any(|s| !s.no_rb_collision && s.contains_point(point, epsilon))
            || self
                .sphyls
                .iter()
                .any(|c| !c.no_rb_collision && c.contains_point(point, epsilon))
    }

    /// Finds the closest raycast intersection across all primitives in this `AggregateGeometry`.
    pub fn raycast(
        &self,
        origin: [f32; 3],
        dir: [f32; 3],
        max_distance: f32,
    ) -> Option<RaycastHit> {
        self.sweep_internal(origin, dir, 0.0, max_distance)
    }

    /// Finds the closest sphere-sweep intersection across convex hulls, boxes, and spheres.
    pub fn sphere_sweep(
        &self,
        origin: [f32; 3],
        dir: [f32; 3],
        radius: f32,
        max_distance: f32,
    ) -> Option<RaycastHit> {
        self.sweep_internal(origin, dir, radius.max(0.0), max_distance)
    }

    fn sweep_internal(
        &self,
        origin: [f32; 3],
        dir: [f32; 3],
        radius: f32,
        max_distance: f32,
    ) -> Option<RaycastHit> {
        let mut best: Option<RaycastHit> = None;
        let mut limit = max_distance;

        fn consider(best: &mut Option<RaycastHit>, limit: &mut f32, hit: Option<RaycastHit>) {
            if let Some(h) = hit {
                if best.is_none_or(|b| h.distance < b.distance) {
                    *limit = h.distance;
                    *best = Some(h);
                }
            }
        }

        for hull in &self.convex_hulls {
            let hit = hull.raycast_inflated(origin, dir, radius, limit);
            consider(&mut best, &mut limit, hit);
        }
        for b in &self.boxes {
            if !b.no_rb_collision {
                let hit = b.raycast(origin, dir, radius, limit);
                consider(&mut best, &mut limit, hit);
            }
        }
        for s in &self.spheres {
            if !s.no_rb_collision {
                let hit = s.raycast(origin, dir, radius, limit);
                consider(&mut best, &mut limit, hit);
            }
        }
        best
    }
}
