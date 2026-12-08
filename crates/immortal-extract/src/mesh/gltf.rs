// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! glTF 2.0 skeletal mesh exporter (`FSkeletalMeshLODModel` + `RefSkeleton` -> `.gltf` + `.bin`).

use serde_json::json;

use crate::error::ExtractError;

use super::types::{
    convert_coord_ue3_to_gltf, convert_quat_ue3_to_gltf, FSkeletalMeshLODModel, GltfExport,
    RefSkeleton,
};

/// Computes the 4x4 matrix for translation and quaternion rotation in column-major order.
fn transform_matrix_column_major(t: [f32; 3], q: [f32; 4]) -> [f32; 16] {
    let [x, y, z, w] = q;
    let (xx, yy, zz) = (x * x, y * y, z * z);
    let (xy, xz, yz) = (x * y, x * z, y * z);
    let (wx, wy, wz) = (w * x, w * y, w * z);

    let r00 = 1.0 - 2.0 * (yy + zz);
    let r10 = 2.0 * (xy + wz);
    let r20 = 2.0 * (xz - wy);

    let r01 = 2.0 * (xy - wz);
    let r11 = 1.0 - 2.0 * (xx + zz);
    let r21 = 2.0 * (yz + wx);

    let r02 = 2.0 * (xz + wy);
    let r12 = 2.0 * (yz - wx);
    let r22 = 1.0 - 2.0 * (xx + yy);

    [
        r00, r10, r20, 0.0, // Column 0
        r01, r11, r21, 0.0, // Column 1
        r02, r12, r22, 0.0, // Column 2
        t[0], t[1], t[2], 1.0, // Column 3
    ]
}

/// Multiplies two 4x4 column-major matrices: `C = A * B`.
fn multiply_mat4(a: &[f32; 16], b: &[f32; 16]) -> [f32; 16] {
    let mut out = [0.0f32; 16];
    for col in 0..4 {
        for row in 0..4 {
            let mut sum = 0.0;
            for k in 0..4 {
                sum += a[k * 4 + row] * b[col * 4 + k];
            }
            out[col * 4 + row] = sum;
        }
    }
    out
}

/// Inverts a 4x4 affine rigid transform matrix (orthonormal rotation + translation).
fn invert_affine_rigid_matrix(m: &[f32; 16]) -> [f32; 16] {
    let (r00, r01, r02) = (m[0], m[4], m[8]);
    let (r10, r11, r12) = (m[1], m[5], m[9]);
    let (r20, r21, r22) = (m[2], m[6], m[10]);
    let (tx, ty, tz) = (m[12], m[13], m[14]);

    let itx = -(r00 * tx + r10 * ty + r20 * tz);
    let ity = -(r01 * tx + r11 * ty + r21 * tz);
    let itz = -(r02 * tx + r12 * ty + r22 * tz);

    [
        r00, r01, r02, 0.0, // Column 0
        r10, r11, r12, 0.0, // Column 1
        r20, r21, r22, 0.0, // Column 2
        itx, ity, itz, 1.0, // Column 3
    ]
}

fn push_array_accessor(
    buffer_views: &mut Vec<serde_json::Value>,
    accessors: &mut Vec<serde_json::Value>,
    byte_offset: usize,
    byte_length: usize,
    component_type: u32,
    count: usize,
    accessor_type: &str,
) -> usize {
    let bv_idx = buffer_views.len();
    buffer_views.push(json!({
        "buffer": 0,
        "byteOffset": byte_offset,
        "byteLength": byte_length,
        "target": 34962
    }));
    let acc_idx = accessors.len();
    accessors.push(json!({
        "bufferView": bv_idx,
        "byteOffset": 0,
        "componentType": component_type,
        "count": count,
        "type": accessor_type
    }));
    acc_idx
}

/// Exports a `FSkeletalMeshLODModel` and optional `RefSkeleton` to glTF 2.0 JSON and companion binary.
pub fn export_skeletal_mesh_to_gltf(
    model: &FSkeletalMeshLODModel,
    skeleton: Option<&RefSkeleton>,
    bin_filename: &str,
) -> Result<GltfExport, ExtractError> {
    let mut bin = Vec::new();
    let mut buffer_views = Vec::new();
    let mut accessors = Vec::new();

    // 1. Indices BufferView & Accessor
    let indices_offset = bin.len();
    let mut min_idx = u32::MAX;
    let mut max_idx = 0;
    for &idx in &model.indices {
        min_idx = min_idx.min(idx);
        max_idx = max_idx.max(idx);
        bin.extend_from_slice(&idx.to_le_bytes());
    }
    let indices_len = bin.len() - indices_offset;
    buffer_views.push(json!({
        "buffer": 0,
        "byteOffset": indices_offset,
        "byteLength": indices_len,
        "target": 34963 // ELEMENT_ARRAY_BUFFER
    }));
    let indices_accessor_idx = accessors.len();
    accessors.push(json!({
        "bufferView": 0,
        "byteOffset": 0,
        "componentType": 5125, // UNSIGNED_INT
        "count": model.indices.len(),
        "type": "SCALAR",
        "min": [if model.indices.is_empty() { 0 } else { min_idx }],
        "max": [if model.indices.is_empty() { 0 } else { max_idx }]
    }));

    while bin.len() % 4 != 0 {
        bin.push(0);
    }

    // 2. Positions (converted to glTF coordinate system [x, z, -y])
    let pos_offset = bin.len();
    let mut min_pos = [f32::MAX; 3];
    let mut max_pos = [f32::MIN; 3];
    for v in &model.vertices {
        let p = convert_coord_ue3_to_gltf(v.position);
        for i in 0..3 {
            min_pos[i] = min_pos[i].min(p[i]);
            max_pos[i] = max_pos[i].max(p[i]);
            bin.extend_from_slice(&p[i].to_le_bytes());
        }
    }
    let (min_pos, max_pos) = if model.vertices.is_empty() {
        ([0.0, 0.0, 0.0], [0.0, 0.0, 0.0])
    } else {
        (min_pos, max_pos)
    };
    let pos_bv_idx = buffer_views.len();
    buffer_views.push(json!({
        "buffer": 0,
        "byteOffset": pos_offset,
        "byteLength": bin.len() - pos_offset,
        "target": 34962
    }));
    let pos_accessor_idx = accessors.len();
    accessors.push(json!({
        "bufferView": pos_bv_idx,
        "byteOffset": 0,
        "componentType": 5126, // FLOAT
        "count": model.vertices.len(),
        "type": "VEC3",
        "min": [min_pos[0], min_pos[1], min_pos[2]],
        "max": [max_pos[0], max_pos[1], max_pos[2]]
    }));

    // 3. Normals
    let norm_offset = bin.len();
    for v in &model.vertices {
        for val in convert_coord_ue3_to_gltf(v.normal) {
            bin.extend_from_slice(&val.to_le_bytes());
        }
    }
    let norm_accessor_idx = push_array_accessor(
        &mut buffer_views,
        &mut accessors,
        norm_offset,
        bin.len() - norm_offset,
        5126,
        model.vertices.len(),
        "VEC3",
    );

    // 4. Tangents
    let tang_offset = bin.len();
    for v in &model.vertices {
        for val in [v.tangent[0], v.tangent[2], -v.tangent[1], v.tangent[3]] {
            bin.extend_from_slice(&val.to_le_bytes());
        }
    }
    let tang_accessor_idx = push_array_accessor(
        &mut buffer_views,
        &mut accessors,
        tang_offset,
        bin.len() - tang_offset,
        5126,
        model.vertices.len(),
        "VEC4",
    );

    // 5. TexCoords (TEXCOORD_0)
    let uv_offset = bin.len();
    for v in &model.vertices {
        bin.extend_from_slice(&v.tex_coord_0[0].to_le_bytes());
        bin.extend_from_slice(&v.tex_coord_0[1].to_le_bytes());
    }
    let uv_accessor_idx = push_array_accessor(
        &mut buffer_views,
        &mut accessors,
        uv_offset,
        bin.len() - uv_offset,
        5126,
        model.vertices.len(),
        "VEC2",
    );

    // 6. Joints (JOINTS_0)
    let joints_offset = bin.len();
    for v in &model.vertices {
        for &joint in &v.joints_0 {
            bin.extend_from_slice(&joint.to_le_bytes());
        }
    }
    let joints_accessor_idx = push_array_accessor(
        &mut buffer_views,
        &mut accessors,
        joints_offset,
        bin.len() - joints_offset,
        5123, // UNSIGNED_SHORT
        model.vertices.len(),
        "VEC4",
    );

    // 7. Weights (WEIGHTS_0)
    let weights_offset = bin.len();
    for v in &model.vertices {
        for &weight in &v.weights_0 {
            bin.extend_from_slice(&weight.to_le_bytes());
        }
    }
    let weights_accessor_idx = push_array_accessor(
        &mut buffer_views,
        &mut accessors,
        weights_offset,
        bin.len() - weights_offset,
        5126,
        model.vertices.len(),
        "VEC4",
    );

    // 8. Optional Inverse Bind Matrices for RefSkeleton
    let mut inv_bind_accessor_idx = None;
    if let Some(skel) = skeleton {
        if !skel.bones.is_empty() {
            while bin.len() % 4 != 0 {
                bin.push(0);
            }

            let ibm_offset = bin.len();
            let mut world_matrices = Vec::with_capacity(skel.bones.len());
            for (i, bone) in skel.bones.iter().enumerate() {
                let pos = convert_coord_ue3_to_gltf(bone.position);
                let rot = convert_quat_ue3_to_gltf(bone.orientation);
                let local = transform_matrix_column_major(pos, rot);

                let world = if bone.parent_index >= 0 && (bone.parent_index as usize) < i {
                    multiply_mat4(&world_matrices[bone.parent_index as usize], &local)
                } else {
                    local
                };
                world_matrices.push(world);
            }

            for world in &world_matrices {
                for val in invert_affine_rigid_matrix(world) {
                    bin.extend_from_slice(&val.to_le_bytes());
                }
            }

            let ibm_bv_idx = buffer_views.len();
            buffer_views.push(json!({
                "buffer": 0,
                "byteOffset": ibm_offset,
                "byteLength": bin.len() - ibm_offset
            }));

            inv_bind_accessor_idx = Some(accessors.len());
            accessors.push(json!({
                "bufferView": ibm_bv_idx,
                "byteOffset": 0,
                "componentType": 5126,
                "count": skel.bones.len(),
                "type": "MAT4"
            }));
        }
    }

    let mut nodes = Vec::new();
    let mut scene_nodes = Vec::new();

    let mut mesh_node = json!({
        "name": "SkeletalMeshNode",
        "mesh": 0
    });
    if let Some(skel) = skeleton {
        if !skel.bones.is_empty() {
            mesh_node["skin"] = json!(0);
        }
    }
    nodes.push(mesh_node);
    scene_nodes.push(0);

    let mut skin_joints = Vec::new();
    if let Some(skel) = skeleton {
        if !skel.bones.is_empty() {
            let bone_node_start = 1;
            let mut children_map: Vec<Vec<u32>> = vec![Vec::new(); skel.bones.len()];
            for (idx, bone) in skel.bones.iter().enumerate() {
                if bone.parent_index >= 0
                    && (bone.parent_index as usize) < skel.bones.len()
                    && bone.parent_index as usize != idx
                {
                    children_map[bone.parent_index as usize].push((bone_node_start + idx) as u32);
                }
            }

            for (idx, bone) in skel.bones.iter().enumerate() {
                let node_id = (bone_node_start + idx) as u32;
                skin_joints.push(node_id);

                let pos = convert_coord_ue3_to_gltf(bone.position);
                let rot = convert_quat_ue3_to_gltf(bone.orientation);

                let mut b_node = json!({
                    "name": bone.name,
                    "translation": [pos[0], pos[1], pos[2]],
                    "rotation": [rot[0], rot[1], rot[2], rot[3]]
                });

                if !children_map[idx].is_empty() {
                    b_node["children"] = json!(children_map[idx]);
                }

                if bone.parent_index < 0 || bone.parent_index as usize == idx {
                    scene_nodes.push(node_id);
                }

                nodes.push(b_node);
            }
        }
    }

    let mesh_def = json!({
        "name": "SkeletalMesh",
        "primitives": [
            {
                "attributes": {
                    "POSITION": pos_accessor_idx,
                    "NORMAL": norm_accessor_idx,
                    "TANGENT": tang_accessor_idx,
                    "TEXCOORD_0": uv_accessor_idx,
                    "JOINTS_0": joints_accessor_idx,
                    "WEIGHTS_0": weights_accessor_idx
                },
                "indices": indices_accessor_idx,
                "mode": 4
            }
        ]
    });

    let mut skins = Vec::new();
    if let Some(ibm_idx) = inv_bind_accessor_idx {
        skins.push(json!({
            "name": "Armature",
            "inverseBindMatrices": ibm_idx,
            "joints": skin_joints
        }));
    }

    let mut gltf_root = json!({
        "asset": {
            "version": "2.0",
            "generator": "Project Immortal Cleanroom UE3 SkeletalMesh Exporter"
        },
        "scene": 0,
        "scenes": [
            {
                "name": "DefaultScene",
                "nodes": scene_nodes
            }
        ],
        "nodes": nodes,
        "meshes": [mesh_def],
        "accessors": accessors,
        "bufferViews": buffer_views,
        "buffers": [
            {
                "byteLength": bin.len(),
                "uri": bin_filename
            }
        ]
    });

    if !skins.is_empty() {
        gltf_root["skins"] = json!(skins);
    }

    let gltf_json =
        serde_json::to_string_pretty(&gltf_root).map_err(|e| ExtractError::GltfExport {
            reason: format!("JSON serialization failed: {e}"),
        })?;

    Ok(GltfExport {
        gltf_json,
        bin_data: bin,
        bin_filename: bin_filename.to_string(),
    })
}
