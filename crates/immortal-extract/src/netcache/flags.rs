// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! UE3 property/function network flags, bounded-cache limits, and manifest constants.

/// `CPF_Net`: Property is replicated over the network (implies `u16 RepOffset`).
pub const CPF_NET: u64 = 0x0000_0000_0000_0020;
/// `CPF_Parm`: Property is a function parameter.
pub const CPF_PARM: u64 = 0x0000_0000_0000_0080;
/// `CPF_ReturnParm`: Property is a function return value.
pub const CPF_RETURN_PARM: u64 = 0x0000_0000_0000_0400;
/// `CPF_RepNotify`: Property triggers a `ReplicatedEvent` notification on change.
pub const CPF_REP_NOTIFY: u64 = 0x0000_0001_0000_0000;

/// `FUNC_Net`: Function is replicated as an RPC (implies `u16 RepOffset`).
pub const FUNC_NET: u32 = 0x0000_0040;
/// `FUNC_NetServer`: Function executes on the server.
pub const FUNC_NET_SERVER: u32 = 0x0020_0000;
/// `FUNC_NetClient`: Function executes on the owning client.
pub const FUNC_NET_CLIENT: u32 = 0x0100_0000;

/// Maximum number of classes stored in `NetCacheRegistry` (`PSL-INV-011` bounded cache).
pub const MAX_NETCACHE_CLASSES: usize = 65_536;
/// Maximum number of packages in a `PackageMapManifest` (`PSL-INV-011` bounded cache).
pub const MAX_PACKAGE_MANIFEST_ENTRIES: usize = 1024;
/// Maximum traversal depth for `SuperClass` and `Children -> Next` chains.
pub const MAX_FIELD_CHAIN_DEPTH: usize = 4096;
/// Maximum number of entries allowed in a single `UEnum` export.
pub const MAX_ENUM_NAMES: usize = 65_536;
/// Maximum allowed `UFunction` script bytecode storage size (16 MiB).
pub const MAX_SCRIPT_STORAGE_SIZE: usize = 16 * 1024 * 1024;

/// Core Paladins package load order for `UPackageMapLevel` Shooting Range manifests.
pub use immortal_core::MINIMAL_SHOOTING_RANGE_PACKAGES;

use serde::{Deserialize, Serialize};

use crate::index::PackageIndex;

/// Supported UE3 `UProperty` subclass kinds in CookedPCConsole v893 packages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PropertyClass {
    IntProperty,
    FloatProperty,
    BoolProperty,
    ByteProperty,
    StrProperty,
    NameProperty,
    ObjectProperty,
    ClassProperty,
    ComponentProperty,
    InterfaceProperty,
    StructProperty,
    ArrayProperty,
    DelegateProperty,
    MapProperty,
}

impl PropertyClass {
    /// Maps a UE3 class name string to a `PropertyClass`, if it is a `UProperty` subclass.
    pub fn from_class_name(name: &str) -> Option<Self> {
        match name {
            "IntProperty" => Some(Self::IntProperty),
            "FloatProperty" => Some(Self::FloatProperty),
            "BoolProperty" => Some(Self::BoolProperty),
            "ByteProperty" => Some(Self::ByteProperty),
            "StrProperty" => Some(Self::StrProperty),
            "NameProperty" => Some(Self::NameProperty),
            "ObjectProperty" => Some(Self::ObjectProperty),
            "ClassProperty" => Some(Self::ClassProperty),
            "ComponentProperty" => Some(Self::ComponentProperty),
            "InterfaceProperty" => Some(Self::InterfaceProperty),
            "StructProperty" => Some(Self::StructProperty),
            "ArrayProperty" => Some(Self::ArrayProperty),
            "DelegateProperty" => Some(Self::DelegateProperty),
            "MapProperty" => Some(Self::MapProperty),
            _ => None,
        }
    }

    /// Returns the canonical UE3 class name for this property kind.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::IntProperty => "IntProperty",
            Self::FloatProperty => "FloatProperty",
            Self::BoolProperty => "BoolProperty",
            Self::ByteProperty => "ByteProperty",
            Self::StrProperty => "StrProperty",
            Self::NameProperty => "NameProperty",
            Self::ObjectProperty => "ObjectProperty",
            Self::ClassProperty => "ClassProperty",
            Self::ComponentProperty => "ComponentProperty",
            Self::InterfaceProperty => "InterfaceProperty",
            Self::StructProperty => "StructProperty",
            Self::ArrayProperty => "ArrayProperty",
            Self::DelegateProperty => "DelegateProperty",
            Self::MapProperty => "MapProperty",
        }
    }

    /// Returns the expected subclass tail size in bytes after `RepOffset` (or `ArraySizeEnum`).
    pub const fn tail_bytes(self) -> usize {
        match self {
            Self::IntProperty
            | Self::FloatProperty
            | Self::BoolProperty
            | Self::StrProperty
            | Self::NameProperty => 0,
            Self::ByteProperty
            | Self::ObjectProperty
            | Self::ComponentProperty
            | Self::InterfaceProperty
            | Self::StructProperty
            | Self::ArrayProperty => 4,
            Self::ClassProperty | Self::DelegateProperty | Self::MapProperty => 8,
        }
    }
}

/// Subclass-specific trailing fields on a serialized UE3 `UProperty` export.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PropertyTail {
    None,
    Byte {
        enum_index: PackageIndex,
    },
    Object {
        property_class: PackageIndex,
    },
    Struct {
        struct_index: PackageIndex,
    },
    Array {
        inner_index: PackageIndex,
    },
    Class {
        property_class: PackageIndex,
        meta_class: PackageIndex,
    },
    Delegate {
        function_index: PackageIndex,
        source_delegate: PackageIndex,
    },
    Map {
        key_index: PackageIndex,
        value_index: PackageIndex,
    },
}

impl PropertyTail {
    /// Returns the primary referenced `PackageIndex` from the subclass tail, if any.
    pub const fn primary_type_index(&self) -> Option<PackageIndex> {
        match *self {
            Self::None => None,
            Self::Byte { enum_index } => Some(enum_index),
            Self::Object { property_class } => Some(property_class),
            Self::Struct { struct_index } => Some(struct_index),
            Self::Array { inner_index } => Some(inner_index),
            Self::Class { property_class, .. } => Some(property_class),
            Self::Delegate { function_index, .. } => Some(function_index),
            Self::Map { key_index, .. } => Some(key_index),
        }
    }
}
