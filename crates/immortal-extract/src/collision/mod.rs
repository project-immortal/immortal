// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Server-authoritative physical collision extractor (`ADOPT-01` / `OBL-COL-001`).
//!
//! Parses UE3 `UBrushComponent` (`BrushAggGeom`) and `URB_BodySetup` (`AggGeom`)
//! into pure-Rust `AggregateGeometry` / `ConvexHull` primitives and provides
//! Separating Axis Theorem (SAT) raycast, sphere-sweep, point-containment, and
//! hull-closure queries without linking external C++ physics engines.

pub mod sat;
pub mod types;
pub mod upk_parser;

pub use types::{
    AggregateGeometry, BoxElem, CollisionExport, ConvexHull, RaycastHit, SphereElem, SphylElem,
    WorldCollisionExport,
};
pub use upk_parser::{
    extract_body_setup_collision, extract_brush_component_collision, extract_package_collision,
    extract_world_collision, parse_aggregate_geom,
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::name::{NameEntry, NameTable};
    use crate::synthetic_upk::write_fname;
    use byteorder::{LittleEndian, WriteBytesExt};

    fn build_synthetic_brush_component_payload() -> (NameTable, Vec<u8>) {
        // Box [0, 100] x [-50, 50] x [0, 200]
        let names = NameTable::new(vec![
            NameEntry::new("None", 0),                 // 0
            NameEntry::new("StructProperty", 0),       // 1
            NameEntry::new("ArrayProperty", 0),        // 2
            NameEntry::new("FloatProperty", 0),        // 3
            NameEntry::new("BoolProperty", 0),         // 4
            NameEntry::new("BrushAggGeom", 0),         // 5
            NameEntry::new("KAggregateGeom", 0),       // 6
            NameEntry::new("ConvexElems", 0),          // 7
            NameEntry::new("VertexData", 0),           // 8
            NameEntry::new("PermutedVertexData", 0),   // 9
            NameEntry::new("EdgeDirections", 0),       // 10
            NameEntry::new("FaceNormalDirections", 0), // 11
            NameEntry::new("FacePlaneData", 0),        // 12
            NameEntry::new("ElemBox", 0),              // 13
            NameEntry::new("Box", 0),                  // 14
            NameEntry::new("SphereElems", 0),          // 15
            NameEntry::new("TM", 0),                   // 16
            NameEntry::new("Matrix", 0),               // 17
            NameEntry::new("Radius", 0),               // 18
        ]);

        let mut convex_elem = Vec::new();
        let verts: [[f32; 3]; 8] = [
            [0.0, -50.0, 0.0],
            [100.0, -50.0, 0.0],
            [100.0, 50.0, 0.0],
            [0.0, 50.0, 0.0],
            [0.0, -50.0, 200.0],
            [100.0, -50.0, 200.0],
            [100.0, 50.0, 200.0],
            [0.0, 50.0, 200.0],
        ];
        write_fname(&mut convex_elem, 8);
        write_fname(&mut convex_elem, 2);
        convex_elem.write_u32::<LittleEndian>(4 + 8 * 12).unwrap();
        convex_elem.write_u32::<LittleEndian>(0).unwrap();
        convex_elem.write_u32::<LittleEndian>(8).unwrap();
        for v in &verts {
            for &c in v {
                convex_elem.write_f32::<LittleEndian>(c).unwrap();
            }
        }

        let planes_wxyz: [[f32; 4]; 6] = [
            [100.0, 1.0, 0.0, 0.0],
            [0.0, -1.0, 0.0, 0.0],
            [50.0, 0.0, 1.0, 0.0],
            [50.0, 0.0, -1.0, 0.0],
            [200.0, 0.0, 0.0, 1.0],
            [0.0, 0.0, 0.0, -1.0],
        ];
        write_fname(&mut convex_elem, 12);
        write_fname(&mut convex_elem, 2);
        convex_elem.write_u32::<LittleEndian>(4 + 6 * 16).unwrap();
        convex_elem.write_u32::<LittleEndian>(0).unwrap();
        convex_elem.write_u32::<LittleEndian>(6).unwrap();
        for p in &planes_wxyz {
            for &c in p {
                convex_elem.write_f32::<LittleEndian>(c).unwrap();
            }
        }

        write_fname(&mut convex_elem, 10);
        write_fname(&mut convex_elem, 2);
        convex_elem.write_u32::<LittleEndian>(4 + 3 * 12).unwrap();
        convex_elem.write_u32::<LittleEndian>(0).unwrap();
        convex_elem.write_u32::<LittleEndian>(3).unwrap();
        for d in [[1.0f32, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]] {
            for c in d {
                convex_elem.write_f32::<LittleEndian>(c).unwrap();
            }
        }

        write_fname(&mut convex_elem, 13);
        write_fname(&mut convex_elem, 1);
        convex_elem.write_u32::<LittleEndian>(25).unwrap();
        convex_elem.write_u32::<LittleEndian>(0).unwrap();
        write_fname(&mut convex_elem, 14);
        for c in [0.0f32, -50.0, 0.0, 100.0, 50.0, 200.0] {
            convex_elem.write_f32::<LittleEndian>(c).unwrap();
        }
        convex_elem.write_u8(1).unwrap();
        write_fname(&mut convex_elem, 0);

        let mut sphere_elem = Vec::new();
        write_fname(&mut sphere_elem, 16);
        write_fname(&mut sphere_elem, 1);
        sphere_elem.write_u32::<LittleEndian>(64).unwrap();
        sphere_elem.write_u32::<LittleEndian>(0).unwrap();
        write_fname(&mut sphere_elem, 17);
        for p in [
            [0.0f32, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
            [1.0, 500.0, 0.0, 50.0],
        ] {
            for c in p {
                sphere_elem.write_f32::<LittleEndian>(c).unwrap();
            }
        }
        write_fname(&mut sphere_elem, 18);
        write_fname(&mut sphere_elem, 3);
        sphere_elem.write_u32::<LittleEndian>(4).unwrap();
        sphere_elem.write_u32::<LittleEndian>(0).unwrap();
        sphere_elem.write_f32::<LittleEndian>(25.0).unwrap();
        write_fname(&mut sphere_elem, 0);

        let mut agg = Vec::new();
        write_fname(&mut agg, 7);
        write_fname(&mut agg, 2);
        agg.write_u32::<LittleEndian>(4 + convex_elem.len() as u32)
            .unwrap();
        agg.write_u32::<LittleEndian>(0).unwrap();
        agg.write_u32::<LittleEndian>(1).unwrap();
        agg.extend_from_slice(&convex_elem);

        write_fname(&mut agg, 15);
        write_fname(&mut agg, 2);
        agg.write_u32::<LittleEndian>(4 + sphere_elem.len() as u32)
            .unwrap();
        agg.write_u32::<LittleEndian>(0).unwrap();
        agg.write_u32::<LittleEndian>(1).unwrap();
        agg.extend_from_slice(&sphere_elem);
        write_fname(&mut agg, 0);

        let mut export = Vec::new();
        export.write_i32::<LittleEndian>(0).unwrap();
        export.write_i32::<LittleEndian>(1).unwrap();
        write_fname(&mut export, 5);
        write_fname(&mut export, 1);
        export.write_u32::<LittleEndian>(agg.len() as u32).unwrap();
        export.write_u32::<LittleEndian>(0).unwrap();
        write_fname(&mut export, 6);
        export.extend_from_slice(&agg);
        write_fname(&mut export, 0);

        (names, export)
    }

    #[test]
    fn test_synthetic_brush_component_collision_closure_and_sat_queries() {
        let (names, payload) = build_synthetic_brush_component_payload();
        let geom = extract_brush_component_collision(&payload, &names).unwrap();

        assert_eq!(geom.convex_hulls.len(), 1);
        assert_eq!(geom.spheres.len(), 1);
        assert!(geom.validate_closure(1e-4));

        let hull = &geom.convex_hulls[0];
        assert_eq!(hull.aabb_min, [0.0, -50.0, 0.0]);
        assert_eq!(hull.aabb_max, [100.0, 50.0, 200.0]);
        assert!(hull.contains_point([50.0, 0.0, 100.0], 1e-4));
        assert!(!hull.contains_point([101.0, 0.0, 100.0], 1e-4));

        let hit = geom
            .raycast([250.0, 0.0, 100.0], [-1.0, 0.0, 0.0], 500.0)
            .expect("Expected raycast hit on X=100 wall plane");
        assert!((hit.distance - 150.0).abs() < 1e-4);
        assert!((hit.point[0] - 100.0).abs() < 1e-4);
        assert_eq!(hit.normal, [1.0, 0.0, 0.0]);

        let sweep_hit = geom
            .sphere_sweep([250.0, 0.0, 100.0], [-1.0, 0.0, 0.0], 10.0, 500.0)
            .expect("Expected sphere sweep hit");
        assert!((sweep_hit.distance - 140.0).abs() < 1e-4);
        assert!((sweep_hit.point[0] - 110.0).abs() < 1e-4);

        assert!(hull.intersects_aabb([95.0, -10.0, 10.0], [120.0, 10.0, 30.0]));
        assert!(!hull.intersects_aabb([105.0, -10.0, 10.0], [120.0, 10.0, 30.0]));

        assert!(geom.contains_point([510.0, 0.0, 50.0], 1e-4));
        let sphere_hit = geom
            .raycast([600.0, 0.0, 50.0], [-1.0, 0.0, 0.0], 200.0)
            .expect("Expected sphere hit");
        assert!((sphere_hit.point[0] - 525.0).abs() < 1e-4);
    }

    #[test]
    fn test_hull_closure_detects_invalid_open_plane() {
        let hull = ConvexHull {
            vertices: vec![[0.0, 0.0, 0.0], [10.0, 10.0, 10.0]],
            permuted_planes: vec![],
            edge_directions: vec![],
            face_normals: vec![],
            plane_equations: vec![[1.0, 0.0, 0.0, -5.0]],
            aabb_min: [0.0, 0.0, 0.0],
            aabb_max: [10.0, 10.0, 10.0],
        };
        assert!(!hull.validate_closure(0.1));
        assert!((hull.max_plane_violation() - 5.0).abs() < 1e-5);
    }

    #[test]
    fn test_convex_hull_translated_preserves_closure_and_shifts_queries() {
        let (names, payload) = build_synthetic_brush_component_payload();
        let geom = extract_brush_component_collision(&payload, &names).unwrap();
        let offset = [1000.0, -500.0, 200.0];
        let shifted = geom.translated(offset);

        assert!(shifted.validate_closure(1e-4));
        let hull = &shifted.convex_hulls[0];
        assert_eq!(hull.aabb_min, [1000.0, -550.0, 200.0]);
        assert_eq!(hull.aabb_max, [1100.0, -450.0, 400.0]);
        assert!(hull.contains_point([1050.0, -500.0, 300.0], 1e-4));
        assert!(!hull.contains_point([50.0, 0.0, 100.0], 1e-4));

        let hit = shifted
            .raycast([1250.0, -500.0, 300.0], [-1.0, 0.0, 0.0], 500.0)
            .expect("Expected translated raycast hit on X=1100");
        assert!((hit.distance - 150.0).abs() < 1e-4);
        assert!((hit.point[0] - 1100.0).abs() < 1e-4);

        let sweep = shifted
            .sphere_sweep([1250.0, -500.0, 300.0], [-1.0, 0.0, 0.0], 10.0, 500.0)
            .expect("Expected translated sphere sweep hit on X=1110");
        assert!((sweep.distance - 140.0).abs() < 1e-4);
        assert!((sweep.point[0] - 1110.0).abs() < 1e-4);
    }
}
