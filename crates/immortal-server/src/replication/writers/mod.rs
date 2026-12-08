// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Bit-packed UE3 `UActorChannel` open/update writers and schema lookup helpers.

pub mod pawn_and_device;
pub mod pri_inv_and_device;
pub mod session_open;

use anyhow::{anyhow, Result};
use immortal_net::{ClassNetCacheView, NetValue, ReplicatedItem, RpcParamValue};

pub(crate) fn lookup_rep_index(cache: &ClassNetCacheView, field_name: &str) -> Result<u32> {
    cache
        .fields()
        .find(|f| f.name == field_name)
        .map(|f| f.rep_index)
        .ok_or_else(|| {
            anyhow!(
                "Missing replicated field '{field_name}' in ClassNetCacheView for {}",
                cache.class_name
            )
        })
}

pub(crate) fn prop_item(
    cache: &ClassNetCacheView,
    name: &str,
    array_index: u8,
    value: NetValue,
) -> Result<ReplicatedItem> {
    Ok(ReplicatedItem::Property {
        rep_index: lookup_rep_index(cache, name)?,
        name: name.to_string(),
        array_index,
        value,
    })
}

pub(crate) fn rpc_item(
    cache: &ClassNetCacheView,
    name: &str,
    params: Vec<RpcParamValue>,
) -> Result<ReplicatedItem> {
    Ok(ReplicatedItem::Rpc {
        rep_index: lookup_rep_index(cache, name)?,
        name: name.to_string(),
        params,
    })
}

pub(crate) fn rpc_param(name: &str, values: Option<Vec<NetValue>>) -> RpcParamValue {
    RpcParamValue {
        name: name.to_string(),
        values,
    }
}

pub(crate) fn find_rpc_param<'a>(params: &'a [RpcParamValue], name: &str) -> Option<&'a NetValue> {
    params
        .iter()
        .find(|p| p.name == name)
        .and_then(|p| p.values.as_ref())
        .and_then(|vals| vals.first())
}
