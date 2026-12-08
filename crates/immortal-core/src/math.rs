// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Unreal Engine 3 math primitives (`Vector3`, `Rotator`) shared across crates.

use serde::{Deserialize, Serialize};
use std::io::{Read, Write};

/// 3D spatial vector in Unreal Units (UU), right/left-handed Z-up coordinate system.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Vector3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Vector3 {
    /// Constructs a new `Vector3` from `(x, y, z)` coordinates.
    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }

    /// Returns the zero vector `(0.0, 0.0, 0.0)`.
    pub const fn zero() -> Self {
        Self::new(0.0, 0.0, 0.0)
    }

    /// Computes Euclidean distance to `other` in Unreal Units.
    pub fn distance_to(&self, other: &Self) -> f32 {
        self.distance_sq(other).sqrt()
    }

    /// Computes squared Euclidean distance to `other` in Unreal Units squared.
    pub fn distance_sq(&self, other: &Self) -> f32 {
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        let dz = self.z - other.z;
        dx * dx + dy * dy + dz * dz
    }

    /// Converts to a `[f32; 3]` array.
    pub const fn to_array(self) -> [f32; 3] {
        [self.x, self.y, self.z]
    }

    /// Constructs from a `[f32; 3]` array.
    pub const fn from_array(v: [f32; 3]) -> Self {
        Self {
            x: v[0],
            y: v[1],
            z: v[2],
        }
    }

    /// Writes `x`, `y`, `z` as little-endian IEEE 754 `f32` bytes.
    pub fn write_bytes<W: Write>(&self, w: &mut W) -> std::io::Result<()> {
        w.write_all(&self.x.to_le_bytes())?;
        w.write_all(&self.y.to_le_bytes())?;
        w.write_all(&self.z.to_le_bytes())
    }

    /// Reads `x`, `y`, `z` from little-endian IEEE 754 `f32` bytes.
    pub fn read_bytes<R: Read>(r: &mut R) -> std::io::Result<Self> {
        let mut buf = [0u8; 12];
        r.read_exact(&mut buf)?;
        Ok(Self {
            x: f32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]),
            y: f32::from_le_bytes([buf[4], buf[5], buf[6], buf[7]]),
            z: f32::from_le_bytes([buf[8], buf[9], buf[10], buf[11]]),
        })
    }
}

impl From<[f32; 3]> for Vector3 {
    fn from(v: [f32; 3]) -> Self {
        Self::from_array(v)
    }
}

impl From<Vector3> for [f32; 3] {
    fn from(v: Vector3) -> Self {
        v.to_array()
    }
}

/// Angular orientation in UE3 rotator units (`65536` units = `360` degrees).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Rotator {
    pub pitch: i32,
    pub yaw: i32,
    pub roll: i32,
}

impl Rotator {
    /// Constructs a new `Rotator` in UE3 integer rotation units.
    pub const fn new(pitch: i32, yaw: i32, roll: i32) -> Self {
        Self { pitch, yaw, roll }
    }

    /// Converts Euler angles in degrees to UE3 rotator units.
    pub fn from_degrees(pitch_deg: f32, yaw_deg: f32, roll_deg: f32) -> Self {
        let to_unit = |deg: f32| ((deg / 360.0) * 65536.0) as i32;
        Self {
            pitch: to_unit(pitch_deg),
            yaw: to_unit(yaw_deg),
            roll: to_unit(roll_deg),
        }
    }

    /// Converts to a `[i32; 3]` `[pitch, yaw, roll]` array.
    pub const fn to_array(self) -> [i32; 3] {
        [self.pitch, self.yaw, self.roll]
    }

    /// Writes `pitch`, `yaw`, `roll` as little-endian `i32` bytes.
    pub fn write_bytes<W: Write>(&self, w: &mut W) -> std::io::Result<()> {
        w.write_all(&self.pitch.to_le_bytes())?;
        w.write_all(&self.yaw.to_le_bytes())?;
        w.write_all(&self.roll.to_le_bytes())
    }

    /// Reads `pitch`, `yaw`, `roll` from little-endian `i32` bytes.
    pub fn read_bytes<R: Read>(r: &mut R) -> std::io::Result<Self> {
        let mut buf = [0u8; 12];
        r.read_exact(&mut buf)?;
        Ok(Self {
            pitch: i32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]),
            yaw: i32::from_le_bytes([buf[4], buf[5], buf[6], buf[7]]),
            roll: i32::from_le_bytes([buf[8], buf[9], buf[10], buf[11]]),
        })
    }
}

impl From<[i32; 3]> for Rotator {
    fn from(v: [i32; 3]) -> Self {
        Self::new(v[0], v[1], v[2])
    }
}

impl From<Rotator> for [i32; 3] {
    fn from(r: Rotator) -> Self {
        r.to_array()
    }
}
