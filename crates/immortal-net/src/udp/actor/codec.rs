// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Schema-driven `ActorBunchCodec` for UE3 `UActorChannel` bunches.

use crate::bitstream::{BitReader, BitWriter};
use crate::error::NetError;
use crate::udp::actor::package_map::{
    read_net_name, read_object_ref, write_net_name, write_object_ref, ActorOpenHeader,
    ActorSpawnLayout, NetName, ObjectRef,
};
use crate::udp::actor::schema::{
    enum_wire_bit_width, ClassNetCacheView, NetFieldKind, NetPropertyType, NetStructKind,
    MAX_STRUCT_DEPTH,
};
use crate::udp::packet::{Bunch, BunchFlags, BunchHeader, Ue3ChannelType};

/// Decoded field entry inside a [`NetValue::Struct`].
#[derive(Debug, Clone, PartialEq)]
pub struct NetStructFieldValue {
    pub name: String,
    pub values: Vec<NetValue>,
}

/// Runtime value decoded/encoded by [`ActorBunchCodec`].
#[derive(Debug, Clone, PartialEq)]
pub enum NetValue {
    Bool(bool),
    Byte(u8),
    Enum(u32),
    Int(i32),
    Float(f32),
    Object(ObjectRef),
    Name(NetName),
    Str(String),
    Vector([f32; 3]),
    Rotator([i32; 3]),
    UniqueNetId([u8; 8]),
    Struct(Vec<NetStructFieldValue>),
}

/// Decoded/encoded parameter passed to a replicated RPC.
#[derive(Debug, Clone, PartialEq)]
pub struct RpcParamValue {
    pub name: String,
    /// `None` when `bHasParam = 0` (only valid for non-`Bool` parameters).
    /// `Some(values)` holds `array_dim` elements (`1` for scalar parameters).
    pub values: Option<Vec<NetValue>>,
}

/// Single replicated property or RPC item inside an actor bunch.
#[derive(Debug, Clone, PartialEq)]
pub enum ReplicatedItem {
    Property {
        rep_index: u32,
        name: String,
        array_index: u8,
        value: NetValue,
    },
    Rpc {
        rep_index: u32,
        name: String,
        params: Vec<RpcParamValue>,
    },
}

/// Complete decoded `UActorChannel` bunch (optional open header + replicated items).
#[derive(Debug, Clone, PartialEq)]
pub struct ActorBunch {
    pub open_header: Option<ActorOpenHeader>,
    pub items: Vec<ReplicatedItem>,
}

/// Schema-driven encoder/decoder for UE3 `UActorChannel` bunches.
pub struct ActorBunchCodec;

impl ActorBunchCodec {
    /// Decodes a `bOpen = 1` actor bunch from `reader` using `cache` and `layout`.
    pub fn decode_open_bunch(
        reader: &mut BitReader<'_>,
        cache: &ClassNetCacheView,
        layout: ActorSpawnLayout,
    ) -> Result<ActorBunch, NetError> {
        let open_header = ActorOpenHeader::decode(reader, layout)?;
        let items = Self::decode_replication_loop(reader, cache)?;
        Ok(ActorBunch {
            open_header: Some(open_header),
            items,
        })
    }

    /// Decodes a `bOpen = 0` actor update bunch from `reader` using `cache`.
    pub fn decode_update_bunch(
        reader: &mut BitReader<'_>,
        cache: &ClassNetCacheView,
    ) -> Result<ActorBunch, NetError> {
        let items = Self::decode_replication_loop(reader, cache)?;
        Ok(ActorBunch {
            open_header: None,
            items,
        })
    }

    /// Decodes a [`Bunch`] (`bOpen = 1` uses `layout`, `bOpen = 0` ignores `layout`),
    /// asserting that all `bunch.num_bits` bits are consumed with 0 leftover bits.
    pub fn decode_bunch(
        bunch: &Bunch,
        cache: &ClassNetCacheView,
        layout: Option<ActorSpawnLayout>,
    ) -> Result<ActorBunch, NetError> {
        let mut reader = BitReader::new(&bunch.data, bunch.num_bits)?;
        let decoded = if bunch.header.flags.b_open {
            Self::decode_open_bunch(&mut reader, cache, layout.unwrap_or_default())?
        } else {
            Self::decode_update_bunch(&mut reader, cache)?
        };
        if !reader.at_end() {
            return Err(NetError::BunchError(format!(
                "ActorBunchCodec left {} unread bits on class {}",
                reader.bits_left(),
                cache.class_name
            )));
        }
        Ok(decoded)
    }

    /// Encodes an [`ActorBunch`] directly into `writer` using `cache`.
    pub fn encode_bunch(
        writer: &mut BitWriter,
        cache: &ClassNetCacheView,
        actor_bunch: &ActorBunch,
    ) -> Result<(), NetError> {
        if let Some(ref open) = actor_bunch.open_header {
            open.encode(writer)?;
        }
        for item in &actor_bunch.items {
            match item {
                ReplicatedItem::Property {
                    rep_index,
                    array_index,
                    value,
                    ..
                } => Self::encode_property_item(writer, cache, *rep_index, *array_index, value)?,
                ReplicatedItem::Rpc {
                    rep_index, params, ..
                } => Self::encode_rpc_item(writer, cache, *rep_index, params)?,
            }
        }
        Ok(())
    }

    fn encode_property_item(
        writer: &mut BitWriter,
        cache: &ClassNetCacheView,
        rep_index: u32,
        array_index: u8,
        value: &NetValue,
    ) -> Result<(), NetError> {
        let schema = cache.get(rep_index).ok_or_else(|| {
            NetError::BunchError(format!(
                "Unmapped RepIndex {} on class {} (max_index={})",
                rep_index, cache.class_name, cache.max_index
            ))
        })?;
        let NetFieldKind::Property {
            prop_type,
            array_dim,
        } = &schema.kind
        else {
            return Err(NetError::BunchError(format!(
                "RepIndex {} ({}) on {} is an RPC, not a Property",
                rep_index, schema.name, cache.class_name
            )));
        };
        if *array_dim == 0 {
            return Err(NetError::BunchError(format!(
                "Property {} has invalid array_dim == 0",
                schema.name
            )));
        }
        writer.write_int(rep_index, cache.max_index)?;
        if *array_dim > 1 {
            if u16::from(array_index) >= *array_dim {
                return Err(NetError::BunchError(format!(
                    "Property {} array_index {} >= array_dim {}",
                    schema.name, array_index, array_dim
                )));
            }
            writer.write_u8(array_index);
        } else if array_index != 0 {
            return Err(NetError::BunchError(format!(
                "Scalar property {} requires array_index == 0, got {}",
                schema.name, array_index
            )));
        }
        Self::encode_property_value(writer, prop_type, value, 0)
    }

    fn encode_rpc_item(
        writer: &mut BitWriter,
        cache: &ClassNetCacheView,
        rep_index: u32,
        params: &[RpcParamValue],
    ) -> Result<(), NetError> {
        let schema = cache.get(rep_index).ok_or_else(|| {
            NetError::BunchError(format!(
                "Unmapped RepIndex {} on class {} (max_index={})",
                rep_index, cache.class_name, cache.max_index
            ))
        })?;
        let NetFieldKind::Rpc {
            params: param_schemas,
        } = &schema.kind
        else {
            return Err(NetError::BunchError(format!(
                "RepIndex {} ({}) on {} is a Property, not an RPC",
                rep_index, schema.name, cache.class_name
            )));
        };
        if params.len() != param_schemas.len() {
            return Err(NetError::BunchError(format!(
                "RPC {} expected {} params, got {}",
                schema.name,
                param_schemas.len(),
                params.len()
            )));
        }
        writer.write_int(rep_index, cache.max_index)?;
        for (pschema, pval) in param_schemas.iter().zip(params.iter()) {
            let is_bool = matches!(pschema.prop_type, NetPropertyType::Bool);
            match &pval.values {
                Some(vals) => {
                    if vals.len() != usize::from(pschema.array_dim) {
                        return Err(NetError::BunchError(format!(
                            "RPC {} param {} expected {} elements, got {}",
                            schema.name,
                            pschema.name,
                            pschema.array_dim,
                            vals.len()
                        )));
                    }
                    if !is_bool {
                        writer.write_bit(true);
                    }
                    for v in vals {
                        Self::encode_property_value(writer, &pschema.prop_type, v, 0)?;
                    }
                }
                None => {
                    if is_bool {
                        return Err(NetError::BunchError(format!(
                            "RPC {} bool param {} cannot be omitted (no presence bit)",
                            schema.name, pschema.name
                        )));
                    }
                    writer.write_bit(false);
                }
            }
        }
        Ok(())
    }

    /// Encodes an [`ActorBunch`] into a [`Bunch`] with exact `num_bits`.
    pub fn encode_to_bunch(
        ch_index: u32,
        ch_sequence: u32,
        b_reliable: bool,
        cache: &ClassNetCacheView,
        actor_bunch: &ActorBunch,
    ) -> Result<Bunch, NetError> {
        let mut writer = BitWriter::new();
        Self::encode_bunch(&mut writer, cache, actor_bunch)?;
        let num_bits = writer.num_bits();
        let data = writer.into_bytes();
        Ok(Bunch::with_bits(
            BunchHeader {
                ch_index,
                ch_type: Ue3ChannelType::Actor,
                flags: BunchFlags {
                    b_open: actor_bunch.open_header.is_some(),
                    b_close: false,
                    b_reliable,
                    b_partial: false,
                },
                ch_sequence,
            },
            num_bits,
            data,
        ))
    }

    /// Decodes a single property value according to `prop_type`.
    pub fn decode_property_value(
        reader: &mut BitReader<'_>,
        prop_type: &NetPropertyType,
    ) -> Result<NetValue, NetError> {
        Self::decode_property_value_depth(reader, prop_type, 0)
    }

    /// Encodes a single property value according to `prop_type`.
    pub fn encode_property_value(
        writer: &mut BitWriter,
        prop_type: &NetPropertyType,
        value: &NetValue,
        depth: usize,
    ) -> Result<(), NetError> {
        if depth > MAX_STRUCT_DEPTH {
            return Err(NetError::BunchError(format!(
                "Struct nesting depth exceeded limit {}",
                MAX_STRUCT_DEPTH
            )));
        }
        match (prop_type, value) {
            (NetPropertyType::Bool, NetValue::Bool(b)) => writer.write_bit(*b),
            (NetPropertyType::Byte { enum_count: None }, NetValue::Byte(b)) => writer.write_u8(*b),
            (
                NetPropertyType::Byte {
                    enum_count: Some(count),
                },
                NetValue::Enum(v),
            ) => {
                let bits = enum_wire_bit_width(*count);
                if *count == 0
                    || bits > 8
                    || *v >= *count
                    || !((bits == 0 && *v == 0) || (bits > 0 && *v < (1u32 << bits)))
                {
                    return Err(NetError::BunchError(format!(
                        "Enum value {} out of bounds for count {} ({} bits)",
                        v, count, bits
                    )));
                }
                if bits > 0 {
                    writer.write_bits(&[*v as u8], bits)?;
                }
            }
            (NetPropertyType::Int, NetValue::Int(i)) => writer.write_i32(*i),
            (NetPropertyType::Float, NetValue::Float(f)) => writer.write_f32(*f),
            (NetPropertyType::Object, NetValue::Object(obj)) => write_object_ref(writer, *obj)?,
            (NetPropertyType::Name, NetValue::Name(name)) => write_net_name(writer, name)?,
            (NetPropertyType::Str, NetValue::Str(s)) => writer.write_fstring(s),
            (NetPropertyType::Struct(NetStructKind::Vector), NetValue::Vector(v)) => {
                writer.write_compressed_vector(*v)?;
            }
            (NetPropertyType::Struct(NetStructKind::Rotator), NetValue::Rotator(rot)) => {
                writer.write_compressed_rotator(*rot);
            }
            (NetPropertyType::Struct(NetStructKind::UniqueNetId), NetValue::UniqueNetId(id)) => {
                writer.write_bytes(id);
            }
            (
                NetPropertyType::Struct(NetStructKind::ScriptStruct { name, fields }),
                NetValue::Struct(val_fields),
            ) => {
                if fields.len() != val_fields.len() {
                    return Err(NetError::BunchError(format!(
                        "Struct {} expected {} fields, got {}",
                        name,
                        fields.len(),
                        val_fields.len()
                    )));
                }
                for (fschema, fval) in fields.iter().zip(val_fields.iter()) {
                    if fval.values.len() != usize::from(fschema.array_dim) {
                        return Err(NetError::BunchError(format!(
                            "Struct {}.{} expected {} elements, got {}",
                            name,
                            fschema.name,
                            fschema.array_dim,
                            fval.values.len()
                        )));
                    }
                    for elem in &fval.values {
                        Self::encode_property_value(writer, &fschema.prop_type, elem, depth + 1)?;
                    }
                }
            }
            (expected, got) => {
                return Err(NetError::BunchError(format!(
                    "Property type mismatch: expected {:?}, got {:?}",
                    expected, got
                )));
            }
        }
        Ok(())
    }

    fn decode_replication_loop(
        reader: &mut BitReader<'_>,
        cache: &ClassNetCacheView,
    ) -> Result<Vec<ReplicatedItem>, NetError> {
        let mut items = Vec::new();
        while !reader.at_end() {
            let start_pos = reader.position();
            let rep_index = reader.read_int(cache.max_index)?;
            let schema = cache.get(rep_index).ok_or_else(|| {
                NetError::BunchError(format!(
                    "Unmapped RepIndex {} on class {} (max_index={})",
                    rep_index, cache.class_name, cache.max_index
                ))
            })?;

            match &schema.kind {
                NetFieldKind::Property {
                    prop_type,
                    array_dim,
                } => {
                    if *array_dim == 0 {
                        return Err(NetError::BunchError(format!(
                            "Property {} has invalid array_dim == 0",
                            schema.name
                        )));
                    }
                    let array_index = if *array_dim > 1 { reader.read_u8()? } else { 0 };
                    let value = Self::decode_property_value_depth(reader, prop_type, 0)?;
                    items.push(ReplicatedItem::Property {
                        rep_index,
                        name: schema.name.clone(),
                        array_index,
                        value,
                    });
                }
                NetFieldKind::Rpc { params } => {
                    let mut decoded_params = Vec::with_capacity(params.len());
                    for param in params {
                        let is_bool = matches!(param.prop_type, NetPropertyType::Bool);
                        let present = if is_bool { true } else { reader.read_bit()? };
                        let values = if present {
                            let mut arr = Vec::with_capacity(usize::from(param.array_dim));
                            for _ in 0..param.array_dim {
                                arr.push(Self::decode_property_value_depth(
                                    reader,
                                    &param.prop_type,
                                    0,
                                )?);
                            }
                            Some(arr)
                        } else {
                            None
                        };
                        decoded_params.push(RpcParamValue {
                            name: param.name.clone(),
                            values,
                        });
                    }
                    items.push(ReplicatedItem::Rpc {
                        rep_index,
                        name: schema.name.clone(),
                        params: decoded_params,
                    });
                }
            }

            if reader.position() == start_pos {
                return Err(NetError::BunchError(format!(
                    "Zero-bit progress decoding RepIndex {} ({}) on class {}",
                    rep_index, schema.name, cache.class_name
                )));
            }
        }
        Ok(items)
    }

    pub(crate) fn decode_property_value_depth(
        reader: &mut BitReader<'_>,
        prop_type: &NetPropertyType,
        depth: usize,
    ) -> Result<NetValue, NetError> {
        if depth > MAX_STRUCT_DEPTH {
            return Err(NetError::BunchError(format!(
                "Struct nesting depth exceeded limit {}",
                MAX_STRUCT_DEPTH
            )));
        }
        match prop_type {
            NetPropertyType::Bool => Ok(NetValue::Bool(reader.read_bit()?)),
            NetPropertyType::Byte { enum_count: None } => Ok(NetValue::Byte(reader.read_u8()?)),
            NetPropertyType::Byte {
                enum_count: Some(count),
            } => {
                let bits = enum_wire_bit_width(*count);
                if *count == 0 || bits > 8 {
                    return Err(NetError::BunchError(format!(
                        "Invalid enum_count {} ({} bits) for ByteProperty",
                        count, bits
                    )));
                }
                let val = if bits == 0 {
                    0
                } else {
                    let bytes = reader.read_bits(bits)?;
                    u32::from(bytes[0])
                };
                Ok(NetValue::Enum(val))
            }
            NetPropertyType::Int => Ok(NetValue::Int(reader.read_i32()?)),
            NetPropertyType::Float => Ok(NetValue::Float(reader.read_f32()?)),
            NetPropertyType::Object => Ok(NetValue::Object(read_object_ref(reader)?)),
            NetPropertyType::Name => Ok(NetValue::Name(read_net_name(reader)?)),
            NetPropertyType::Str => Ok(NetValue::Str(reader.read_fstring()?)),
            NetPropertyType::Struct(kind) => match kind {
                NetStructKind::Vector => Ok(NetValue::Vector(reader.read_compressed_vector()?)),
                NetStructKind::Rotator => Ok(NetValue::Rotator(reader.read_compressed_rotator()?)),
                NetStructKind::UniqueNetId => {
                    let bytes = reader.read_bytes(8)?;
                    let arr: [u8; 8] = bytes.try_into().map_err(|_| {
                        NetError::BunchError("UniqueNetId length mismatch".to_string())
                    })?;
                    Ok(NetValue::UniqueNetId(arr))
                }
                NetStructKind::ScriptStruct { fields, .. } => {
                    let mut out = Vec::with_capacity(fields.len());
                    for field in fields {
                        let mut values = Vec::with_capacity(usize::from(field.array_dim));
                        for _ in 0..field.array_dim {
                            values.push(Self::decode_property_value_depth(
                                reader,
                                &field.prop_type,
                                depth + 1,
                            )?);
                        }
                        out.push(NetStructFieldValue {
                            name: field.name.clone(),
                            values,
                        });
                    }
                    Ok(NetValue::Struct(out))
                }
            },
        }
    }
}
