// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Schema-driven `FClassNetCache` view (`ClassNetCacheView`) and UE3 property descriptors.
//! Kept strictly decoupled from `immortal-extract`'s `ClassNetCache`.

use crate::error::NetError;
use std::collections::BTreeMap;

/// Maximum recursive `UScriptStruct` nesting depth (`PSL-INV-011`).
pub const MAX_STRUCT_DEPTH: usize = 16;

/// Struct serialization strategy for `StructProperty`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NetStructKind {
    /// UE3 `FVector` (`SerializeCompressedVector`).
    Vector,
    /// UE3 `FRotator` (`SerializeCompressedRotator`).
    Rotator,
    /// UE3 `FUniqueNetId` (8 raw bytes).
    UniqueNetId,
    /// Generic `UScriptStruct` whose fields serialize sequentially in `Children -> Next` order.
    ScriptStruct {
        name: String,
        fields: Vec<NetStructField>,
    },
}

/// Field descriptor inside a [`NetStructKind::ScriptStruct`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetStructField {
    pub name: String,
    pub prop_type: Box<NetPropertyType>,
    pub array_dim: u16,
}

/// Wire property type supported by `UProperty::NetSerializeItem`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NetPropertyType {
    /// `BoolProperty`: 1 bit.
    Bool,
    /// `ByteProperty`: fixed-width `SerializeBits(appCeilLogTwo(Enum->Names.Num() - 1))`
    /// when `Some(enum_names_num)`, or 8-bit `u8` when `None`.
    Byte { enum_count: Option<u32> },
    /// `IntProperty`: 32-bit little-endian `i32`.
    Int,
    /// `FloatProperty`: 32-bit little-endian `f32`.
    Float,
    /// `ObjectProperty`, `ClassProperty`, `ComponentProperty`, `InterfaceProperty`: `ObjectRef`.
    Object,
    /// `NameProperty`: `NetName`.
    Name,
    /// `StrProperty`: `FString`.
    Str,
    /// `StructProperty`: built-in or recursive `UScriptStruct`.
    Struct(NetStructKind),
}

/// Fixed-width wire bit count for `UByteProperty::NetSerializeItem` (`0x1401f00f0`):
/// `appCeilLogTwo(Enum->Names.Num() - 1)`.
pub fn enum_wire_bit_width(enum_names_num: u32) -> usize {
    let arg = enum_names_num.saturating_sub(1);
    if arg <= 1 {
        0
    } else {
        (32 - (arg - 1).leading_zeros()) as usize
    }
}

/// Non-return `CPF_Parm` parameter descriptor for a replicated RPC (`UFunction`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetRpcParam {
    pub name: String,
    pub prop_type: NetPropertyType,
    pub array_dim: u16,
}

/// Replication field kind in `FClassNetCache`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NetFieldKind {
    Property {
        prop_type: NetPropertyType,
        array_dim: u16,
    },
    Rpc {
        params: Vec<NetRpcParam>,
    },
}

/// Single entry in a [`ClassNetCacheView`] (`FFieldNetCache`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetFieldSchema {
    pub rep_index: u32,
    pub name: String,
    pub owner_class: String,
    pub kind: NetFieldKind,
}

/// Schema-driven `FClassNetCache` view for a single UE3 class (decoupled from `immortal-extract`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassNetCacheView {
    pub class_name: String,
    pub max_index: u32,
    fields: BTreeMap<u32, NetFieldSchema>,
}

impl ClassNetCacheView {
    /// Creates an empty [`ClassNetCacheView`] with `max_index = super_max + own_count`.
    pub fn new(class_name: impl Into<String>, max_index: u32) -> Self {
        Self {
            class_name: class_name.into(),
            max_index,
            fields: BTreeMap::new(),
        }
    }

    /// Inserts a [`NetFieldSchema`] entry, rejecting `rep_index >= max_index`.
    pub fn insert(&mut self, field: NetFieldSchema) -> Result<(), NetError> {
        if field.rep_index >= self.max_index {
            return Err(NetError::BunchError(format!(
                "RepIndex {} out of bounds for class {} (max_index={})",
                field.rep_index, self.class_name, self.max_index
            )));
        }
        self.fields.insert(field.rep_index, field);
        Ok(())
    }

    /// Builder-style insertion of a single [`NetFieldSchema`].
    pub fn with_field(mut self, field: NetFieldSchema) -> Result<Self, NetError> {
        self.insert(field)?;
        Ok(self)
    }

    /// Builder-style insertion of multiple [`NetFieldSchema`] entries.
    pub fn with_fields<I: IntoIterator<Item = NetFieldSchema>>(
        mut self,
        fields: I,
    ) -> Result<Self, NetError> {
        for field in fields {
            self.insert(field)?;
        }
        Ok(self)
    }

    /// Looks up a field schema by `rep_index`.
    #[inline]
    pub fn get(&self, rep_index: u32) -> Option<&NetFieldSchema> {
        self.fields.get(&rep_index)
    }

    /// Iterates over registered fields in ascending `rep_index` order.
    #[inline]
    pub fn fields(&self) -> impl Iterator<Item = &NetFieldSchema> {
        self.fields.values()
    }

    /// Number of registered fields in this view.
    #[inline]
    pub fn len(&self) -> usize {
        self.fields.len()
    }

    /// Returns `true` if no fields are registered.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.fields.is_empty()
    }
}
