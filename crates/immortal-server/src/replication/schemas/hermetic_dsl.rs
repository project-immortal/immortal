// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Compact DSL constructors for hermetic `ClassNetCacheView` field schemas.

use immortal_net::{NetFieldKind, NetFieldSchema, NetPropertyType, NetRpcParam, NetStructField};

pub(super) fn hermetic_prop(
    rep_index: u32,
    owner_class: &str,
    name: &str,
    prop_type: NetPropertyType,
    array_dim: u16,
) -> NetFieldSchema {
    NetFieldSchema {
        rep_index,
        name: name.to_string(),
        owner_class: owner_class.to_string(),
        kind: NetFieldKind::Property {
            prop_type,
            array_dim,
        },
    }
}

pub(super) fn hermetic_param(
    name: &str,
    prop_type: NetPropertyType,
    array_dim: u16,
) -> NetRpcParam {
    NetRpcParam {
        name: name.to_string(),
        prop_type,
        array_dim,
    }
}

pub(super) fn hermetic_rpc(
    rep_index: u32,
    owner_class: &str,
    name: &str,
    params: Vec<NetRpcParam>,
) -> NetFieldSchema {
    NetFieldSchema {
        rep_index,
        name: name.to_string(),
        owner_class: owner_class.to_string(),
        kind: NetFieldKind::Rpc { params },
    }
}

pub(super) fn hermetic_struct_field(
    name: &str,
    prop_type: NetPropertyType,
    array_dim: u16,
) -> NetStructField {
    NetStructField {
        name: name.to_string(),
        prop_type: Box::new(prop_type),
        array_dim,
    }
}
