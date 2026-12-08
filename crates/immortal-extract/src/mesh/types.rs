// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! UE3 SkeletalMesh coordinate transforms, `RefSkeleton` bones, `GPUSkinVertex`,
//! `FSkeletalMeshLODModel`, and `GltfExport` container types.

use byteorder::{LittleEndian, ReadBytesExt, WriteBytesExt};
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use crate::error::ExtractError;

/// Converts a UE3 coordinate `[x, y, z]` (Z-up left-handed)
/// to glTF 2.0 `[x, z, -y]` (Y-up right-handed).
#[inline]
pub fn convert_coord_ue3_to_gltf(coord: [f32; 3]) -> [f32; 3] {
    [coord[0], coord[2], -coord[1]]
}

/// Converts a UE3 rotation quaternion `[qx, qy, qz, qw]`
/// to glTF 2.0 `[qx, qz, -qy, qw]`.
#[inline]
pub fn convert_quat_ue3_to_gltf(quat: [f32; 4]) -> [f32; 4] {
    [quat[0], quat[2], -quat[1], quat[3]]
}

/// Describes a bone in the Unreal Engine 3 `RefSkeleton`.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FMeshBone {
    /// Bone name (e.g. "Root", "Pelvis", "Spine_01").
    pub name: String,
    /// Parent bone index (-1 for root, or parent bone index).
    pub parent_index: i32,
    /// Position translation in UE3 coordinates [x, y, z].
    pub position: [f32; 3],
    /// Orientation quaternion in UE3 coordinates [qx, qy, qz, qw].
    pub orientation: [f32; 4],
    /// Number of direct children.
    pub num_children: i32,
    /// Bone flags.
    pub flags: u32,
}

impl FMeshBone {
    /// Reads an `FMeshBone` from a binary stream.
    pub fn read<R: Read>(reader: &mut R) -> Result<Self, ExtractError> {
        let name_len = reader.read_u32::<LittleEndian>()? as usize;
        let mut name_buf = vec![0u8; name_len];
        reader.read_exact(&mut name_buf)?;
        let name = String::from_utf8_lossy(&name_buf).to_string();

        let parent_index = reader.read_i32::<LittleEndian>()?;
        let px = reader.read_f32::<LittleEndian>()?;
        let py = reader.read_f32::<LittleEndian>()?;
        let pz = reader.read_f32::<LittleEndian>()?;

        let qx = reader.read_f32::<LittleEndian>()?;
        let qy = reader.read_f32::<LittleEndian>()?;
        let qz = reader.read_f32::<LittleEndian>()?;
        let qw = reader.read_f32::<LittleEndian>()?;

        let num_children = reader.read_i32::<LittleEndian>()?;
        let flags = reader.read_u32::<LittleEndian>()?;

        Ok(Self {
            name,
            parent_index,
            position: [px, py, pz],
            orientation: [qx, qy, qz, qw],
            num_children,
            flags,
        })
    }

    /// Writes an `FMeshBone` to a binary stream.
    pub fn write<W: Write>(&self, writer: &mut W) -> Result<(), ExtractError> {
        let name_bytes = self.name.as_bytes();
        writer.write_u32::<LittleEndian>(name_bytes.len() as u32)?;
        writer.write_all(name_bytes)?;

        writer.write_i32::<LittleEndian>(self.parent_index)?;
        writer.write_f32::<LittleEndian>(self.position[0])?;
        writer.write_f32::<LittleEndian>(self.position[1])?;
        writer.write_f32::<LittleEndian>(self.position[2])?;

        writer.write_f32::<LittleEndian>(self.orientation[0])?;
        writer.write_f32::<LittleEndian>(self.orientation[1])?;
        writer.write_f32::<LittleEndian>(self.orientation[2])?;
        writer.write_f32::<LittleEndian>(self.orientation[3])?;

        writer.write_i32::<LittleEndian>(self.num_children)?;
        writer.write_u32::<LittleEndian>(self.flags)?;
        Ok(())
    }
}

/// Unreal Engine 3 `RefSkeleton` containing bone array.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct RefSkeleton {
    pub bones: Vec<FMeshBone>,
}

impl RefSkeleton {
    pub fn new(bones: Vec<FMeshBone>) -> Self {
        Self { bones }
    }

    /// Reads `RefSkeleton` from a binary stream.
    pub fn read<R: Read>(reader: &mut R) -> Result<Self, ExtractError> {
        let count = reader.read_u32::<LittleEndian>()? as usize;
        let mut bones = Vec::with_capacity(count);
        for _ in 0..count {
            bones.push(FMeshBone::read(reader)?);
        }
        Ok(Self { bones })
    }

    /// Writes `RefSkeleton` to a binary stream.
    pub fn write<W: Write>(&self, writer: &mut W) -> Result<(), ExtractError> {
        writer.write_u32::<LittleEndian>(self.bones.len() as u32)?;
        for bone in &self.bones {
            bone.write(writer)?;
        }
        Ok(())
    }
}

/// A GPUSkin vertex with standard UE3 attributes.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct GPUSkinVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub tangent: [f32; 4],
    pub tex_coord_0: [f32; 2],
    pub joints_0: [u16; 4],
    pub weights_0: [f32; 4],
}

impl GPUSkinVertex {
    pub fn read<R: Read>(reader: &mut R) -> Result<Self, ExtractError> {
        let px = reader.read_f32::<LittleEndian>()?;
        let py = reader.read_f32::<LittleEndian>()?;
        let pz = reader.read_f32::<LittleEndian>()?;

        let nx = reader.read_f32::<LittleEndian>()?;
        let ny = reader.read_f32::<LittleEndian>()?;
        let nz = reader.read_f32::<LittleEndian>()?;

        let tx = reader.read_f32::<LittleEndian>()?;
        let ty = reader.read_f32::<LittleEndian>()?;
        let tz = reader.read_f32::<LittleEndian>()?;
        let tw = reader.read_f32::<LittleEndian>()?;

        let u = reader.read_f32::<LittleEndian>()?;
        let v = reader.read_f32::<LittleEndian>()?;

        let j0 = reader.read_u16::<LittleEndian>()?;
        let j1 = reader.read_u16::<LittleEndian>()?;
        let j2 = reader.read_u16::<LittleEndian>()?;
        let j3 = reader.read_u16::<LittleEndian>()?;

        let w0 = reader.read_f32::<LittleEndian>()?;
        let w1 = reader.read_f32::<LittleEndian>()?;
        let w2 = reader.read_f32::<LittleEndian>()?;
        let w3 = reader.read_f32::<LittleEndian>()?;

        Ok(Self {
            position: [px, py, pz],
            normal: [nx, ny, nz],
            tangent: [tx, ty, tz, tw],
            tex_coord_0: [u, v],
            joints_0: [j0, j1, j2, j3],
            weights_0: [w0, w1, w2, w3],
        })
    }

    pub fn write<W: Write>(&self, writer: &mut W) -> Result<(), ExtractError> {
        for &c in &self.position {
            writer.write_f32::<LittleEndian>(c)?;
        }
        for &c in &self.normal {
            writer.write_f32::<LittleEndian>(c)?;
        }
        for &c in &self.tangent {
            writer.write_f32::<LittleEndian>(c)?;
        }
        for &c in &self.tex_coord_0 {
            writer.write_f32::<LittleEndian>(c)?;
        }
        for &j in &self.joints_0 {
            writer.write_u16::<LittleEndian>(j)?;
        }
        for &w in &self.weights_0 {
            writer.write_f32::<LittleEndian>(w)?;
        }
        Ok(())
    }
}

/// Skeletal mesh LOD model containing GPUSkin vertices and index buffer.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FSkeletalMeshLODModel {
    pub vertices: Vec<GPUSkinVertex>,
    pub indices: Vec<u32>,
}

impl FSkeletalMeshLODModel {
    pub fn read<R: Read>(reader: &mut R) -> Result<Self, ExtractError> {
        let v_count = reader.read_u32::<LittleEndian>()? as usize;
        let mut vertices = Vec::with_capacity(v_count);
        for _ in 0..v_count {
            vertices.push(GPUSkinVertex::read(reader)?);
        }

        let i_count = reader.read_u32::<LittleEndian>()? as usize;
        let mut indices = Vec::with_capacity(i_count);
        for _ in 0..i_count {
            indices.push(reader.read_u32::<LittleEndian>()?);
        }

        Ok(Self { vertices, indices })
    }

    pub fn write<W: Write>(&self, writer: &mut W) -> Result<(), ExtractError> {
        writer.write_u32::<LittleEndian>(self.vertices.len() as u32)?;
        for v in &self.vertices {
            v.write(writer)?;
        }

        writer.write_u32::<LittleEndian>(self.indices.len() as u32)?;
        for idx in &self.indices {
            writer.write_u32::<LittleEndian>(*idx)?;
        }
        Ok(())
    }
}

/// glTF 2.0 export container with companion `.bin` data.
#[derive(Debug, Clone, PartialEq)]
pub struct GltfExport {
    /// Valid glTF 2.0 JSON string.
    pub gltf_json: String,
    /// Binary buffer payload.
    pub bin_data: Vec<u8>,
    /// Companion binary filename referenced in the glTF JSON `buffers[0].uri`.
    pub bin_filename: String,
}

impl GltfExport {
    /// Writes the `.gltf` and `.bin` files to target paths on disk.
    pub fn write_to_disk(&self, gltf_path: &Path, bin_path: &Path) -> std::io::Result<()> {
        let mut f_gltf = File::create(gltf_path)?;
        f_gltf.write_all(self.gltf_json.as_bytes())?;

        let mut f_bin = File::create(bin_path)?;
        f_bin.write_all(&self.bin_data)?;
        Ok(())
    }

    /// Convenience method to save both files into a directory using `name.gltf` and `name.bin`.
    pub fn save_to_dir(&self, dir: &Path, base_name: &str) -> std::io::Result<(PathBuf, PathBuf)> {
        let gltf_path = dir.join(format!("{base_name}.gltf"));
        let bin_path = dir.join(format!("{base_name}.bin"));
        self.write_to_disk(&gltf_path, &bin_path)?;
        Ok((gltf_path, bin_path))
    }
}
