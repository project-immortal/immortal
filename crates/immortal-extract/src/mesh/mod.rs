// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! SkeletalMesh GPUSkin vertex buffer parsing, `RefSkeleton` bone hierarchies,
//! UE3-to-glTF coordinate conversions, and glTF 2.0 exporter.

pub mod gltf;
pub mod types;

pub use gltf::export_skeletal_mesh_to_gltf;
pub use types::{
    convert_coord_ue3_to_gltf, convert_quat_ue3_to_gltf, FMeshBone, FSkeletalMeshLODModel,
    GPUSkinVertex, GltfExport, RefSkeleton,
};

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn test_coordinate_conversion() {
        let ue3_pos = [10.0, 20.0, 30.0];
        let gltf_pos = convert_coord_ue3_to_gltf(ue3_pos);
        assert_eq!(gltf_pos, [10.0, 30.0, -20.0]);

        let ue3_rot = [0.0, 0.5, 0.0, 0.5];
        let gltf_rot = convert_quat_ue3_to_gltf(ue3_rot);
        assert_eq!(gltf_rot, [0.0, 0.0, -0.5, 0.5]);
    }

    #[test]
    fn test_mesh_bone_roundtrip() {
        let bone = FMeshBone {
            name: "Bip01_Spine".to_string(),
            parent_index: 0,
            position: [1.0, 2.0, 3.0],
            orientation: [0.1, 0.2, 0.3, 0.9],
            num_children: 2,
            flags: 0x1234,
        };

        let mut buf = Vec::new();
        bone.write(&mut buf).unwrap();

        let mut cursor = Cursor::new(buf);
        let read_bone = FMeshBone::read(&mut cursor).unwrap();
        assert_eq!(read_bone, bone);
    }

    #[test]
    fn test_skeletal_mesh_lod_model_roundtrip() {
        let model = FSkeletalMeshLODModel {
            vertices: vec![
                GPUSkinVertex {
                    position: [0.0, 0.0, 0.0],
                    normal: [0.0, 1.0, 0.0],
                    tangent: [1.0, 0.0, 0.0, 1.0],
                    tex_coord_0: [0.0, 0.0],
                    joints_0: [0, 1, 0, 0],
                    weights_0: [0.75, 0.25, 0.0, 0.0],
                },
                GPUSkinVertex {
                    position: [10.0, 0.0, 0.0],
                    normal: [0.0, 1.0, 0.0],
                    tangent: [1.0, 0.0, 0.0, 1.0],
                    tex_coord_0: [1.0, 0.0],
                    joints_0: [1, 0, 0, 0],
                    weights_0: [1.0, 0.0, 0.0, 0.0],
                },
            ],
            indices: vec![0, 1, 0],
        };

        let mut buf = Vec::new();
        model.write(&mut buf).unwrap();

        let mut cursor = Cursor::new(buf);
        let read_model = FSkeletalMeshLODModel::read(&mut cursor).unwrap();
        assert_eq!(read_model, model);
    }

    #[test]
    fn test_export_skeletal_mesh_to_gltf_json_validity() {
        let model = FSkeletalMeshLODModel {
            vertices: vec![
                GPUSkinVertex {
                    position: [0.0, 0.0, 0.0],
                    normal: [0.0, 0.0, 1.0],
                    tangent: [1.0, 0.0, 0.0, 1.0],
                    tex_coord_0: [0.0, 0.0],
                    joints_0: [0, 0, 0, 0],
                    weights_0: [1.0, 0.0, 0.0, 0.0],
                },
                GPUSkinVertex {
                    position: [1.0, 0.0, 0.0],
                    normal: [0.0, 0.0, 1.0],
                    tangent: [1.0, 0.0, 0.0, 1.0],
                    tex_coord_0: [1.0, 0.0],
                    joints_0: [0, 0, 0, 0],
                    weights_0: [1.0, 0.0, 0.0, 0.0],
                },
                GPUSkinVertex {
                    position: [0.0, 1.0, 0.0],
                    normal: [0.0, 0.0, 1.0],
                    tangent: [1.0, 0.0, 0.0, 1.0],
                    tex_coord_0: [0.0, 1.0],
                    joints_0: [0, 0, 0, 0],
                    weights_0: [1.0, 0.0, 0.0, 0.0],
                },
            ],
            indices: vec![0, 1, 2],
        };

        let skeleton = RefSkeleton::new(vec![
            FMeshBone {
                name: "Root".to_string(),
                parent_index: -1,
                position: [0.0, 0.0, 0.0],
                orientation: [0.0, 0.0, 0.0, 1.0],
                num_children: 1,
                flags: 0,
            },
            FMeshBone {
                name: "Spine".to_string(),
                parent_index: 0,
                position: [0.0, 0.0, 10.0],
                orientation: [0.0, 0.0, 0.0, 1.0],
                num_children: 0,
                flags: 0,
            },
        ]);

        let export =
            export_skeletal_mesh_to_gltf(&model, Some(&skeleton), "test_model.bin").unwrap();
        assert!(!export.bin_data.is_empty());
        assert_eq!(export.bin_filename, "test_model.bin");

        let json_val: serde_json::Value =
            serde_json::from_str(&export.gltf_json).expect("Invalid glTF JSON");
        assert_eq!(json_val["asset"]["version"], "2.0");
        assert_eq!(json_val["buffers"][0]["uri"], "test_model.bin");
        assert_eq!(json_val["meshes"].as_array().unwrap().len(), 1);
        assert_eq!(json_val["skins"].as_array().unwrap().len(), 1);
        assert_eq!(json_val["nodes"].as_array().unwrap().len(), 3);
    }

    #[test]
    fn test_empty_mesh_gltf_export_bounds() {
        let empty_model = FSkeletalMeshLODModel {
            vertices: Vec::new(),
            indices: Vec::new(),
        };

        let export = export_skeletal_mesh_to_gltf(&empty_model, None, "empty.bin")
            .expect("Empty mesh should export cleanly");

        let json_val: serde_json::Value = serde_json::from_str(&export.gltf_json).unwrap();
        let pos_accessor = &json_val["accessors"][1];
        let min_arr = pos_accessor["min"].as_array().unwrap();
        let max_arr = pos_accessor["max"].as_array().unwrap();

        assert_eq!(min_arr, &[0.0, 0.0, 0.0]);
        assert_eq!(max_arr, &[0.0, 0.0, 0.0]);
        for i in 0..3 {
            let min_val = min_arr[i].as_f64().unwrap();
            let max_val = max_arr[i].as_f64().unwrap();
            assert!(min_val <= max_val, "min must be <= max");
        }
    }
}
