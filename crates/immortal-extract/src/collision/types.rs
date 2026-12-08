// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Pure-Rust collision geometry types (`ADOPT-01` / `OBL-COL-001`).

pub(super) const IDENTITY_MATRIX: [[f32; 4]; 4] = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
];

/// Result of a raycast or sphere sweep against collision geometry.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct RaycastHit {
    /// Distance along the ray direction (`t >= 0`).
    pub distance: f32,
    /// World/local-space intersection point (`origin + dir * distance`).
    pub point: [f32; 3],
    /// Outward surface unit normal at the hit point.
    pub normal: [f32; 3],
}

/// Precomputed convex polyhedron extracted from UE3 `FKConvexElem`.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ConvexHull {
    pub vertices: Vec<[f32; 3]>,
    /// SIMD SoA-permuted vertex blocks from UE3 `PermutedVertexData`.
    pub permuted_planes: Vec<[f32; 4]>,
    pub edge_directions: Vec<[f32; 3]>,
    pub face_normals: Vec<[f32; 3]>,
    /// Half-space plane equations `[A, B, C, D]` such that interior points satisfy
    /// `A*x + B*y + C*z + D <= 0`.
    pub plane_equations: Vec<[f32; 4]>,
    pub aabb_min: [f32; 3],
    pub aabb_max: [f32; 3],
}

/// Oriented box primitive extracted from UE3 `FKBoxElem`.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct BoxElem {
    pub transform: [[f32; 4]; 4],
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub no_rb_collision: bool,
    pub per_poly_shape: bool,
}

/// Sphere primitive extracted from UE3 `FKSphereElem`.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SphereElem {
    pub transform: [[f32; 4]; 4],
    pub radius: f32,
    pub no_rb_collision: bool,
    pub per_poly_shape: bool,
}

/// Capsule primitive extracted from UE3 `FKSphylElem`.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SphylElem {
    pub transform: [[f32; 4]; 4],
    pub radius: f32,
    pub length: f32,
    pub no_rb_collision: bool,
    pub per_poly_shape: bool,
}

/// Pure-Rust representation of UE3 `FKAggregateGeom`.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AggregateGeometry {
    pub convex_hulls: Vec<ConvexHull>,
    pub boxes: Vec<BoxElem>,
    pub spheres: Vec<SphereElem>,
    pub sphyls: Vec<SphylElem>,
}

/// Collision geometry extracted from a single package export (`UBrushComponent` or `URB_BodySetup`).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CollisionExport {
    pub export_index: usize,
    pub class_name: String,
    pub object_name: String,
    pub full_path: String,
    pub geometry: AggregateGeometry,
}

/// World-space `UBrushComponent` collision geometry translated by its parent actor's `Location`
/// along with the parent actor's `m_bCanBaseOn` flag (`ADOPT-03`).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct WorldCollisionExport {
    pub export: CollisionExport,
    pub world_location: [f32; 3],
    pub m_b_can_base_on: bool,
}

impl ConvexHull {
    /// Returns a copy of this convex hull translated into world space by `offset`.
    pub fn translated(&self, offset: [f32; 3]) -> Self {
        let vertices = self
            .vertices
            .iter()
            .map(|v| [v[0] + offset[0], v[1] + offset[1], v[2] + offset[2]])
            .collect();
        let plane_equations = self
            .plane_equations
            .iter()
            .map(|p| {
                [
                    p[0],
                    p[1],
                    p[2],
                    p[3] - (p[0] * offset[0] + p[1] * offset[1] + p[2] * offset[2]),
                ]
            })
            .collect();
        Self {
            vertices,
            permuted_planes: self.permuted_planes.clone(),
            edge_directions: self.edge_directions.clone(),
            face_normals: self.face_normals.clone(),
            plane_equations,
            aabb_min: [
                self.aabb_min[0] + offset[0],
                self.aabb_min[1] + offset[1],
                self.aabb_min[2] + offset[2],
            ],
            aabb_max: [
                self.aabb_max[0] + offset[0],
                self.aabb_max[1] + offset[1],
                self.aabb_max[2] + offset[2],
            ],
        }
    }
}

impl AggregateGeometry {
    /// Returns a copy of this `AggregateGeometry` translated into world space by `offset`.
    pub fn translated(&self, offset: [f32; 3]) -> Self {
        let translate_tm = |mut tm: [[f32; 4]; 4]| {
            tm[3][0] += offset[0];
            tm[3][1] += offset[1];
            tm[3][2] += offset[2];
            tm
        };
        Self {
            convex_hulls: self
                .convex_hulls
                .iter()
                .map(|h| h.translated(offset))
                .collect(),
            boxes: self
                .boxes
                .iter()
                .map(|b| {
                    let mut out = b.clone();
                    out.transform = translate_tm(out.transform);
                    out
                })
                .collect(),
            spheres: self
                .spheres
                .iter()
                .map(|s| {
                    let mut out = s.clone();
                    out.transform = translate_tm(out.transform);
                    out
                })
                .collect(),
            sphyls: self
                .sphyls
                .iter()
                .map(|c| {
                    let mut out = c.clone();
                    out.transform = translate_tm(out.transform);
                    out
                })
                .collect(),
        }
    }
}
