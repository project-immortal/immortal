// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! UE3 v893 `UProperty`, `UFunction`, `UEnum`, and `UStruct`/`UClass` reflection parsers.

use std::io::Cursor;

use byteorder::{LittleEndian, ReadBytesExt};
use serde::{Deserialize, Serialize};

use crate::error::ExtractError;
use crate::index::PackageIndex;
use crate::name::{FName, NameTable};

pub use super::flags::{PropertyClass, PropertyTail};
use super::flags::{
    CPF_NET, CPF_PARM, CPF_REP_NOTIFY, CPF_RETURN_PARM, FUNC_NET, MAX_ENUM_NAMES,
    MAX_SCRIPT_STORAGE_SIZE,
};

fn verify_sentinel(
    object_name: &str,
    kind: &str,
    sentinel: FName,
    none_name_index: Option<i32>,
) -> Result<(), ExtractError> {
    if let Some(expected_none) = none_name_index {
        if sentinel.index != expected_none || sentinel.number != 0 {
            return Err(ExtractError::InvalidProperty {
                reason: format!(
                    "{kind} '{object_name}' sentinel FName mismatch: expected None ({expected_none}, 0), got ({}, {})",
                    sentinel.index, sentinel.number
                ),
            });
        }
    }
    Ok(())
}

/// Parsed UE3 v893 `UProperty` export payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UPropertyExport {
    pub export_index: PackageIndex,
    pub name: String,
    pub class_kind: PropertyClass,
    pub net_index: i32,
    pub sentinel_name: FName,
    pub next: PackageIndex,
    pub array_dim: u16,
    pub element_size_flags: u16,
    pub property_flags: u64,
    pub category: FName,
    pub array_size_enum: PackageIndex,
    pub rep_offset: Option<u16>,
    pub tail: PropertyTail,
    pub tail_type_name: Option<String>,
}

impl UPropertyExport {
    /// Returns `true` if `CPF_Net` (`0x20`) is set.
    pub const fn is_net(&self) -> bool {
        (self.property_flags & CPF_NET) != 0
    }

    /// Returns `true` if this property is an inbound/outbound RPC parameter (`CPF_Parm && !CPF_ReturnParm`).
    pub const fn is_rpc_param(&self) -> bool {
        (self.property_flags & (CPF_PARM | CPF_RETURN_PARM)) == CPF_PARM
    }

    /// Returns `true` if `CPF_RepNotify` (`0x100000000`) is set.
    pub const fn is_rep_notify(&self) -> bool {
        (self.property_flags & CPF_REP_NOTIFY) != 0
    }

    /// Parses a UE3 v893 `UProperty` export from its serialized byte slice.
    pub fn parse(
        data: &[u8],
        class_kind: PropertyClass,
        name: String,
        export_index: PackageIndex,
        none_name_index: Option<i32>,
    ) -> Result<Self, ExtractError> {
        let mut cursor = Cursor::new(data);
        let net_index = cursor.read_i32::<LittleEndian>()?;
        let sentinel_name = FName::read(&mut cursor)?;
        verify_sentinel(&name, "UProperty", sentinel_name, none_name_index)?;

        let next = PackageIndex::read(&mut cursor)?;
        let array_dim = cursor.read_u16::<LittleEndian>()?;
        let element_size_flags = cursor.read_u16::<LittleEndian>()?;
        let property_flags = cursor.read_u64::<LittleEndian>()?;
        let category = FName::read(&mut cursor)?;
        let array_size_enum = PackageIndex::read(&mut cursor)?;

        let rep_offset = if (property_flags & CPF_NET) != 0 {
            Some(cursor.read_u16::<LittleEndian>()?)
        } else {
            None
        };

        let tail = match class_kind {
            PropertyClass::IntProperty
            | PropertyClass::FloatProperty
            | PropertyClass::BoolProperty
            | PropertyClass::StrProperty
            | PropertyClass::NameProperty => PropertyTail::None,
            PropertyClass::ByteProperty => PropertyTail::Byte {
                enum_index: PackageIndex::read(&mut cursor)?,
            },
            PropertyClass::ObjectProperty
            | PropertyClass::ComponentProperty
            | PropertyClass::InterfaceProperty => PropertyTail::Object {
                property_class: PackageIndex::read(&mut cursor)?,
            },
            PropertyClass::StructProperty => PropertyTail::Struct {
                struct_index: PackageIndex::read(&mut cursor)?,
            },
            PropertyClass::ArrayProperty => PropertyTail::Array {
                inner_index: PackageIndex::read(&mut cursor)?,
            },
            PropertyClass::ClassProperty => PropertyTail::Class {
                property_class: PackageIndex::read(&mut cursor)?,
                meta_class: PackageIndex::read(&mut cursor)?,
            },
            PropertyClass::DelegateProperty => PropertyTail::Delegate {
                function_index: PackageIndex::read(&mut cursor)?,
                source_delegate: PackageIndex::read(&mut cursor)?,
            },
            PropertyClass::MapProperty => PropertyTail::Map {
                key_index: PackageIndex::read(&mut cursor)?,
                value_index: PackageIndex::read(&mut cursor)?,
            },
        };

        let consumed = cursor.position() as usize;
        if consumed != data.len() {
            return Err(ExtractError::InvalidProperty {
                reason: format!(
                    "UProperty '{name}' ({}) length mismatch: parsed {consumed} bytes, export is {} bytes",
                    class_kind.as_str(),
                    data.len()
                ),
            });
        }

        Ok(Self {
            export_index,
            name,
            class_kind,
            net_index,
            sentinel_name,
            next,
            array_dim,
            element_size_flags,
            property_flags,
            category,
            array_size_enum,
            rep_offset,
            tail,
            tail_type_name: None,
        })
    }
}

/// Parsed UE3 v893 `UFunction` export payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UFunctionExport {
    pub export_index: PackageIndex,
    pub name: String,
    pub net_index: i32,
    pub sentinel_name: FName,
    pub next: PackageIndex,
    pub super_field: PackageIndex,
    pub script_text: PackageIndex,
    pub children: PackageIndex,
    pub cpp_text: PackageIndex,
    pub line: i32,
    pub text_pos: i32,
    pub script_bytecode_size: i32,
    pub script_storage_size: i32,
    pub native_index: u16,
    pub oper_precedence: u8,
    pub function_flags: u32,
    pub rep_offset: Option<u16>,
    pub friendly_name: FName,
    pub params: Vec<UPropertyExport>,
}

impl UFunctionExport {
    /// Returns `true` if `FUNC_Net` (`0x40`) is set.
    pub const fn is_net(&self) -> bool {
        (self.function_flags & FUNC_NET) != 0
    }

    /// Returns `true` if this is a base replicated RPC included in `UClass::NetFields`
    /// (`FUNC_Net` set, `SuperField == 0`, and `NetIndex >= 0`).
    pub const fn is_base_net_rpc(&self) -> bool {
        self.is_net() && self.super_field.is_null() && self.net_index >= 0
    }

    /// Parses a UE3 v893 `UFunction` export from its serialized byte slice.
    pub fn parse(
        data: &[u8],
        name: String,
        export_index: PackageIndex,
        none_name_index: Option<i32>,
    ) -> Result<Self, ExtractError> {
        let mut cursor = Cursor::new(data);
        let net_index = cursor.read_i32::<LittleEndian>()?;
        let sentinel_name = FName::read(&mut cursor)?;
        verify_sentinel(&name, "UFunction", sentinel_name, none_name_index)?;

        let next = PackageIndex::read(&mut cursor)?;
        let super_field = PackageIndex::read(&mut cursor)?;
        let script_text = PackageIndex::read(&mut cursor)?;
        let children = PackageIndex::read(&mut cursor)?;
        let cpp_text = PackageIndex::read(&mut cursor)?;
        let line = cursor.read_i32::<LittleEndian>()?;
        let text_pos = cursor.read_i32::<LittleEndian>()?;
        let script_bytecode_size = cursor.read_i32::<LittleEndian>()?;
        let script_storage_size = cursor.read_i32::<LittleEndian>()?;

        if script_storage_size < 0 || (script_storage_size as usize) > MAX_SCRIPT_STORAGE_SIZE {
            return Err(ExtractError::InvalidProperty {
                reason: format!(
                    "UFunction '{name}' has invalid ScriptStorageSize: {script_storage_size}"
                ),
            });
        }

        let skip_len = script_storage_size as usize;
        let pos = cursor.position() as usize;
        if pos + skip_len > data.len() {
            return Err(ExtractError::BufferOverflow {
                required: pos + skip_len,
                available: data.len(),
            });
        }
        cursor.set_position((pos + skip_len) as u64);

        let native_index = cursor.read_u16::<LittleEndian>()?;
        let oper_precedence = cursor.read_u8()?;
        let function_flags = cursor.read_u32::<LittleEndian>()?;
        let rep_offset = if (function_flags & FUNC_NET) != 0 {
            Some(cursor.read_u16::<LittleEndian>()?)
        } else {
            None
        };
        let friendly_name = FName::read(&mut cursor)?;

        let consumed = cursor.position() as usize;
        if consumed != data.len() {
            return Err(ExtractError::InvalidProperty {
                reason: format!(
                    "UFunction '{name}' length mismatch: parsed {consumed} bytes, export is {} bytes",
                    data.len()
                ),
            });
        }

        Ok(Self {
            export_index,
            name,
            net_index,
            sentinel_name,
            next,
            super_field,
            script_text,
            children,
            cpp_text,
            line,
            text_pos,
            script_bytecode_size,
            script_storage_size,
            native_index,
            oper_precedence,
            function_flags,
            rep_offset,
            friendly_name,
            params: Vec::new(),
        })
    }
}

/// Parsed UE3 v893 `UEnum` export payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UEnumExport {
    pub export_index: PackageIndex,
    pub name: String,
    pub net_index: i32,
    pub sentinel_name: FName,
    pub next: PackageIndex,
    pub names: Vec<FName>,
    pub resolved_names: Vec<String>,
}

impl UEnumExport {
    /// Parses a UE3 v893 `UEnum` export from its serialized byte slice.
    pub fn parse(
        data: &[u8],
        name: String,
        export_index: PackageIndex,
        name_table: &NameTable,
        none_name_index: Option<i32>,
    ) -> Result<Self, ExtractError> {
        let mut cursor = Cursor::new(data);
        let net_index = cursor.read_i32::<LittleEndian>()?;
        let sentinel_name = FName::read(&mut cursor)?;
        verify_sentinel(&name, "UEnum", sentinel_name, none_name_index)?;

        let next = PackageIndex::read(&mut cursor)?;
        let count = cursor.read_i32::<LittleEndian>()?;
        if count < 0 || (count as usize) > MAX_ENUM_NAMES {
            return Err(ExtractError::InvalidProperty {
                reason: format!("UEnum '{name}' has invalid element count: {count}"),
            });
        }

        let count_usize = count as usize;
        let mut names = Vec::with_capacity(count_usize);
        let mut resolved_names = Vec::with_capacity(count_usize);
        for _ in 0..count_usize {
            let entry = FName::read(&mut cursor)?;
            let resolved = entry
                .resolve(name_table)
                .unwrap_or_else(|| format!("<bad_fname:{}>", entry.index));
            names.push(entry);
            resolved_names.push(resolved);
        }

        let consumed = cursor.position() as usize;
        if consumed != data.len() {
            return Err(ExtractError::InvalidProperty {
                reason: format!(
                    "UEnum '{name}' length mismatch: parsed {consumed} bytes, export is {} bytes",
                    data.len()
                ),
            });
        }

        Ok(Self {
            export_index,
            name,
            net_index,
            sentinel_name,
            next,
            names,
            resolved_names,
        })
    }
}

/// Parsed UE3 v893 `UScriptStruct` or `UClass` chain metadata.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UStructExport {
    pub export_index: PackageIndex,
    pub package_name: String,
    pub name: String,
    pub is_class: bool,
    pub net_index: i32,
    pub next: PackageIndex,
    pub super_field: PackageIndex,
    pub super_name: Option<String>,
    pub children: PackageIndex,
    pub fields: Vec<UPropertyExport>,
}

impl UStructExport {
    /// Parses the leading `UObject`/`UField`/`UStruct` header for a `ScriptStruct` export.
    pub fn parse_script_struct_header(
        data: &[u8],
        package_name: String,
        name: String,
        export_index: PackageIndex,
        super_name: Option<String>,
        none_name_index: Option<i32>,
    ) -> Result<Self, ExtractError> {
        let mut cursor = Cursor::new(data);
        let net_index = cursor.read_i32::<LittleEndian>()?;
        let sentinel_name = FName::read(&mut cursor)?;
        verify_sentinel(&name, "ScriptStruct", sentinel_name, none_name_index)?;

        let next = PackageIndex::read(&mut cursor)?;
        let super_field = PackageIndex::read(&mut cursor)?;
        let _script_text = PackageIndex::read(&mut cursor)?;
        let children = PackageIndex::read(&mut cursor)?;

        Ok(Self {
            export_index,
            package_name,
            name,
            is_class: false,
            net_index,
            next,
            super_field,
            super_name,
            children,
            fields: Vec::new(),
        })
    }

    /// Parses the leading `UField`/`UStruct` header for a `UClass` export (`class_index == 0`).
    pub fn parse_class_header(
        data: &[u8],
        package_name: String,
        name: String,
        export_index: PackageIndex,
        export_super_index: PackageIndex,
        super_name: Option<String>,
    ) -> Result<Self, ExtractError> {
        let mut cursor = Cursor::new(data);
        let net_index = cursor.read_i32::<LittleEndian>()?;
        let next = PackageIndex::read(&mut cursor)?;
        let serialized_super = PackageIndex::read(&mut cursor)?;
        let _script_text = PackageIndex::read(&mut cursor)?;
        let children = PackageIndex::read(&mut cursor)?;

        let super_field = if !export_super_index.is_null() {
            export_super_index
        } else {
            serialized_super
        };

        Ok(Self {
            export_index,
            package_name,
            name,
            is_class: true,
            net_index,
            next,
            super_field,
            super_name,
            children,
            fields: Vec::new(),
        })
    }
}
