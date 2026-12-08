// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! UE3 `UPackageMapLevel::SerializeObject` / `SerializeName` and actor-open header primitives.

use crate::bitstream::{BitReader, BitWriter};
use crate::error::NetError;
use crate::udp::packet::MAX_CHANNELS;

/// Maximum static object index serialized by `UPackageMapLevel::SerializeObject` (`0x80000000`).
pub const MAX_STATIC_OBJECT_INDEX: u32 = 0x8000_0000;

/// Maximum dynamic actor channel index serialized by `UPackageMapLevel::SerializeObject` (`0x800`).
pub const MAX_DYNAMIC_CHANNEL_INDEX: u32 = MAX_CHANNELS;

/// Maximum hardcoded `FName` index serialized by `UPackageMapLevel::SerializeName` (`0x4E3 = 1251`).
pub const MAX_NETNAME_INDEX: u32 = 0x4E3;

/// Object reference resolved via `UPackageMapLevel::SerializeObject`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ObjectRef {
    /// `bDynamicActor = 0`: Static object, archetype, CDO, or level actor (`SerializeInt(0x80000000)`).
    Static(u32),
    /// `bDynamicActor = 1`: Existing actor channel index (`SerializeInt(0x800)`).
    DynamicChannel(u32),
}

/// Net-serialized `FName` resolved via `UPackageMapLevel::SerializeName`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum NetName {
    /// `bHardcoded = 1`: Engine hardcoded name table index `< 0x4E3` (`SerializeInt(0x4E3)`).
    Hardcoded(u32),
    /// `bHardcoded = 0`: Dynamic `FString` + `i32` instance number.
    Dynamic { name: String, number: i32 },
}

/// Wire helpers for UE3 `UPackageMapLevel::SerializeObject` and `SerializeName`.
pub struct PackageMapLevel;

impl PackageMapLevel {
    /// Writes an [`ObjectRef`] using `UPackageMapLevel::SerializeObject` encoding.
    pub fn write_object_ref(w: &mut BitWriter, obj: ObjectRef) -> Result<(), NetError> {
        write_object_ref(w, obj)
    }

    /// Reads an [`ObjectRef`] using `UPackageMapLevel::SerializeObject` encoding.
    pub fn read_object_ref(r: &mut BitReader<'_>) -> Result<ObjectRef, NetError> {
        read_object_ref(r)
    }

    /// Writes a [`NetName`] using `UPackageMapLevel::SerializeName` encoding.
    pub fn write_net_name(w: &mut BitWriter, name: &NetName) -> Result<(), NetError> {
        write_net_name(w, name)
    }

    /// Reads a [`NetName`] using `UPackageMapLevel::SerializeName` encoding.
    pub fn read_net_name(r: &mut BitReader<'_>) -> Result<NetName, NetError> {
        read_net_name(r)
    }
}

/// Writes an [`ObjectRef`] (`1b bDyn`: `0` -> `SerializeInt(0x80000000)`, `1` -> `SerializeInt(0x800)`).
pub fn write_object_ref(w: &mut BitWriter, obj: ObjectRef) -> Result<(), NetError> {
    match obj {
        ObjectRef::Static(idx) => {
            w.write_bit(false);
            w.write_int(idx, MAX_STATIC_OBJECT_INDEX)?;
        }
        ObjectRef::DynamicChannel(ch_idx) => {
            w.write_bit(true);
            w.write_int(ch_idx, MAX_DYNAMIC_CHANNEL_INDEX)?;
        }
    }
    Ok(())
}

/// Reads an [`ObjectRef`] (`1b bDyn`: `0` -> `SerializeInt(0x80000000)`, `1` -> `SerializeInt(0x800)`).
pub fn read_object_ref(r: &mut BitReader<'_>) -> Result<ObjectRef, NetError> {
    if r.read_bit()? {
        Ok(ObjectRef::DynamicChannel(
            r.read_int(MAX_DYNAMIC_CHANNEL_INDEX)?,
        ))
    } else {
        Ok(ObjectRef::Static(r.read_int(MAX_STATIC_OBJECT_INDEX)?))
    }
}

/// Writes a [`NetName`] (`1b bHardcoded`: `1` -> `SerializeInt(0x4E3)`, `0` -> `FString + i32`).
pub fn write_net_name(w: &mut BitWriter, name: &NetName) -> Result<(), NetError> {
    match name {
        NetName::Hardcoded(idx) => {
            w.write_bit(true);
            w.write_int(*idx, MAX_NETNAME_INDEX)?;
        }
        NetName::Dynamic { name, number } => {
            w.write_bit(false);
            w.write_fstring(name);
            w.write_i32(*number);
        }
    }
    Ok(())
}

/// Reads a [`NetName`] (`1b bHardcoded`: `1` -> `SerializeInt(0x4E3)`, `0` -> `FString + i32`).
pub fn read_net_name(r: &mut BitReader<'_>) -> Result<NetName, NetError> {
    if r.read_bit()? {
        Ok(NetName::Hardcoded(r.read_int(MAX_NETNAME_INDEX)?))
    } else {
        let name = r.read_fstring()?;
        let number = r.read_i32()?;
        Ok(NetName::Dynamic { name, number })
    }
}

/// Caller-supplied layout flags resolved from the target archetype / class on channel open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ActorSpawnLayout {
    /// True when the resolved object has `RF_ClassDefaultObject | RF_ArchetypeObject` (`0x600`).
    pub has_location: bool,
    /// True when `has_location` and `Actor->bNetInitialRotation` is set.
    pub has_rotation: bool,
    /// True when `Actor->GetAPlayerController() != NULL`.
    pub is_player_controller: bool,
}

/// Leading actor-open header decoded when `bOpen = 1` on a `CHTYPE_Actor` channel.
#[derive(Debug, Clone, PartialEq)]
pub struct ActorOpenHeader {
    pub object_ref: ObjectRef,
    pub location: Option<[f32; 3]>,
    pub rotation: Option<[i32; 3]>,
    pub net_player_index: Option<u8>,
}

impl ActorOpenHeader {
    /// Decodes an [`ActorOpenHeader`] according to `layout`.
    pub fn decode(r: &mut BitReader<'_>, layout: ActorSpawnLayout) -> Result<Self, NetError> {
        let object_ref = read_object_ref(r)?;
        let location = if layout.has_location {
            Some(r.read_compressed_vector()?)
        } else {
            None
        };
        let rotation = if layout.has_location && layout.has_rotation {
            Some(r.read_compressed_rotator()?)
        } else {
            None
        };
        let net_player_index = if layout.is_player_controller {
            Some(r.read_u8()?)
        } else {
            None
        };
        Ok(Self {
            object_ref,
            location,
            rotation,
            net_player_index,
        })
    }

    /// Encodes an [`ActorOpenHeader`] to `w`.
    pub fn encode(&self, w: &mut BitWriter) -> Result<(), NetError> {
        if self.rotation.is_some() && self.location.is_none() {
            return Err(NetError::BunchError(
                "ActorOpenHeader cannot carry rotation without location".to_string(),
            ));
        }
        write_object_ref(w, self.object_ref)?;
        if let Some(loc) = self.location {
            w.write_compressed_vector(loc)?;
        }
        if let Some(rot) = self.rotation {
            w.write_compressed_rotator(rot);
        }
        if let Some(idx) = self.net_player_index {
            w.write_u8(idx);
        }
        Ok(())
    }
}
