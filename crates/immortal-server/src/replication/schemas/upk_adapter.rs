// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Cleanroom translation adapter converting `immortal-extract` UPK reflection schemas
//! (`ClassNetCache`) into `immortal-net` bit-packed wire views (`ClassNetCacheView`).

use super::ActorArchetypeRefs;
use anyhow::{anyhow, Context, Result};
use immortal_extract::netcache::{
    FieldNetCacheEntry, NetCacheRegistry, NetFieldKind as ExtractNetFieldKind, PackageMapManifest,
    PropertyClass,
};
use immortal_extract::package::read_tables_from_bytes;
use immortal_extract::UpkPackage;
use immortal_net::{
    ClassNetCacheView, NetFieldKind, NetFieldSchema, NetPropertyType, NetRpcParam, NetStructField,
    NetStructKind, MAX_STRUCT_DEPTH,
};
use std::collections::{BTreeMap, HashSet};
use std::path::Path;

pub(super) fn resolve_tggame_archetypes(
    tg_game_path: &Path,
    manifest: &PackageMapManifest,
) -> Result<ActorArchetypeRefs> {
    let mut pkg = UpkPackage::open_file(tg_game_path)
        .with_context(|| format!("Failed to open {}", tg_game_path.display()))?;
    let virtual_stream = pkg.decompress_all()?;
    let (name_table, _import_table, export_table) =
        read_tables_from_bytes(&virtual_stream, pkg.summary())?;

    let mut default_targets: BTreeMap<&str, Option<u32>> = BTreeMap::from([
        ("Default__TgPlayerController", None),
        ("Default__TgPawn_Fernando", None),
        ("Default__TgRepInfo_Player", None),
        ("Default__TgRepInfo_Game", None),
        ("Default__TgRepInfo_TaskForce", None),
        ("Default__TgEffectManager", None),
        ("Default__TgInventoryManager_Player", None),
        ("Default__TgDevice", None),
        ("Default__TgDevice_FernandoInhand", None),
        ("Default__TgDevice_FernandoImmortal", None),
        ("Default__TgDevice_Fireball", None),
        ("Default__TgDevice_ChargeFernando", None),
        ("Default__TgDevice_Emote", None),
        ("Default__TgDevice_AutoHealing2", None),
        ("Default__TgDevice_ShieldFernando", None),
        ("Default__TgDevice_Spray", None),
        ("Default__TgDevice_Mount", None),
        ("Default__TgDeploy_ShieldFernando", None),
        ("Default__TgRepInfo_Deployable", None),
    ]);
    let mut class_targets: BTreeMap<&str, Option<u32>> =
        BTreeMap::from([("TgHUD", None), ("TgGame_Paladins", None)]);

    for export in export_table.entries() {
        let Some(name) = export.resolve_object_name(&name_table) else {
            continue;
        };
        let slot = if export.class_index.is_null() {
            class_targets.get_mut(name.as_str())
        } else {
            default_targets.get_mut(name.as_str())
        };
        if let Some(slot) = slot {
            if let Ok(off) = usize::try_from(export.serial_offset) {
                if export.serial_size >= 4 && off + 4 <= virtual_stream.len() {
                    let net_index = i32::from_le_bytes(
                        virtual_stream[off..off + 4]
                            .try_into()
                            .expect("4-byte slice"),
                    );
                    *slot = manifest.resolve_global_index("TgGame", net_index);
                }
            }
        }
    }

    let get_default = |name: &str| -> Result<u32> {
        default_targets
            .get(name)
            .and_then(|v| *v)
            .ok_or_else(|| anyhow!("Missing or invalid NetIndex for {name} in TgGame.upk"))
    };
    let get_class = |name: &str| -> Result<u32> {
        class_targets
            .get(name)
            .and_then(|v| *v)
            .ok_or_else(|| anyhow!("Missing or invalid Class NetIndex for {name} in TgGame.upk"))
    };

    Ok(ActorArchetypeRefs {
        tg_player_controller: get_default("Default__TgPlayerController")?,
        tg_pawn_fernando: get_default("Default__TgPawn_Fernando")?,
        tg_rep_info_player: get_default("Default__TgRepInfo_Player")?,
        tg_rep_info_game: get_default("Default__TgRepInfo_Game")?,
        tg_rep_info_task_force: get_default("Default__TgRepInfo_TaskForce")?,
        tg_effect_manager: get_default("Default__TgEffectManager")?,
        tg_inventory_manager_player: get_default("Default__TgInventoryManager_Player")?,
        tg_device: get_default("Default__TgDevice")?,
        tg_device_fernando_inhand: get_default("Default__TgDevice_FernandoInhand")?,
        tg_device_fernando_immortal: get_default("Default__TgDevice_FernandoImmortal")?,
        tg_device_fireball: get_default("Default__TgDevice_Fireball")?,
        tg_device_charge_fernando: get_default("Default__TgDevice_ChargeFernando")?,
        tg_device_emote: get_default("Default__TgDevice_Emote")?,
        tg_device_auto_healing2: get_default("Default__TgDevice_AutoHealing2")?,
        tg_device_shield_fernando: get_default("Default__TgDevice_ShieldFernando")?,
        tg_device_spray: get_default("Default__TgDevice_Spray")?,
        tg_device_mount: get_default("Default__TgDevice_Mount")?,
        tg_deploy_shield_fernando: get_default("Default__TgDeploy_ShieldFernando")?,
        tg_rep_info_deployable: get_default("Default__TgRepInfo_Deployable")?,
        tg_hud: get_class("TgHUD")?,
        tg_game_paladins: get_class("TgGame_Paladins")?,
    })
}

pub(super) fn class_net_cache_to_view(
    registry: &mut NetCacheRegistry,
    class_name: &str,
) -> Result<ClassNetCacheView> {
    let root = registry
        .build_class_net_cache(class_name)
        .with_context(|| format!("Failed to build ClassNetCache for {class_name}"))?;
    let mut view = ClassNetCacheView::new(class_name, root.max_index);

    let mut current = Some(class_name.to_string());
    let mut visited = HashSet::new();
    while let Some(cname) = current {
        if !visited.insert(cname.clone()) {
            break;
        }
        let cache = registry.build_class_net_cache(&cname)?;
        for entry in &cache.own_fields {
            if let Some(schema) = convert_field_entry(registry, entry) {
                view.insert(schema)
                    .map_err(|e| anyhow!("ClassNetCacheView insert failed: {e}"))?;
            }
        }
        current = cache.super_class;
    }

    Ok(view)
}

fn convert_field_entry(
    registry: &NetCacheRegistry,
    entry: &FieldNetCacheEntry,
) -> Option<NetFieldSchema> {
    let kind = match &entry.kind {
        ExtractNetFieldKind::Property {
            property_class,
            array_dim,
            tail_type_name,
            ..
        } => {
            let prop_type =
                convert_property_type(registry, *property_class, tail_type_name.as_deref(), 0)?;
            NetFieldKind::Property {
                prop_type,
                array_dim: *array_dim,
            }
        }
        ExtractNetFieldKind::Function { params, .. } => {
            let mut converted_params = Vec::with_capacity(params.len());
            for p in params {
                let prop_type = convert_property_type(
                    registry,
                    p.property_class,
                    p.tail_type_name.as_deref(),
                    0,
                )?;
                converted_params.push(NetRpcParam {
                    name: p.name.clone(),
                    prop_type,
                    array_dim: p.array_dim,
                });
            }
            NetFieldKind::Rpc {
                params: converted_params,
            }
        }
    };

    Some(NetFieldSchema {
        rep_index: entry.rep_index,
        name: entry.field_name.clone(),
        owner_class: entry.owner_class.clone(),
        kind,
    })
}

fn convert_property_type(
    registry: &NetCacheRegistry,
    class_kind: PropertyClass,
    tail_type_name: Option<&str>,
    depth: usize,
) -> Option<NetPropertyType> {
    if depth >= MAX_STRUCT_DEPTH {
        return None;
    }
    match class_kind {
        PropertyClass::BoolProperty => Some(NetPropertyType::Bool),
        PropertyClass::ByteProperty => {
            let enum_count = tail_type_name
                .and_then(|name| registry.get_enum(name))
                .map(|en| en.names.len() as u32);
            Some(NetPropertyType::Byte { enum_count })
        }
        PropertyClass::IntProperty => Some(NetPropertyType::Int),
        PropertyClass::FloatProperty => Some(NetPropertyType::Float),
        PropertyClass::ObjectProperty
        | PropertyClass::ClassProperty
        | PropertyClass::ComponentProperty
        | PropertyClass::InterfaceProperty => Some(NetPropertyType::Object),
        PropertyClass::NameProperty => Some(NetPropertyType::Name),
        PropertyClass::StrProperty => Some(NetPropertyType::Str),
        PropertyClass::StructProperty => {
            let sname = tail_type_name?;
            match sname {
                "Vector" => Some(NetPropertyType::Struct(NetStructKind::Vector)),
                "Rotator" => Some(NetPropertyType::Struct(NetStructKind::Rotator)),
                "UniqueNetId" => Some(NetPropertyType::Struct(NetStructKind::UniqueNetId)),
                _ => {
                    let fields = collect_struct_fields(registry, sname, depth + 1)?;
                    Some(NetPropertyType::Struct(NetStructKind::ScriptStruct {
                        name: sname.to_string(),
                        fields,
                    }))
                }
            }
        }
        PropertyClass::ArrayProperty
        | PropertyClass::DelegateProperty
        | PropertyClass::MapProperty => None,
    }
}

fn collect_struct_fields(
    registry: &NetCacheRegistry,
    struct_name: &str,
    depth: usize,
) -> Option<Vec<NetStructField>> {
    if depth > MAX_STRUCT_DEPTH {
        return None;
    }
    let st = registry.get_struct(struct_name)?;
    let mut fields = Vec::new();
    if let Some(ref sup) = st.super_name {
        if registry.get_struct(sup).is_some() {
            fields.extend(collect_struct_fields(registry, sup, depth + 1)?);
        }
    }
    for prop in &st.fields {
        let prop_type = convert_property_type(
            registry,
            prop.class_kind,
            prop.tail_type_name.as_deref(),
            depth + 1,
        )?;
        fields.push(NetStructField {
            name: prop.name.clone(),
            prop_type: Box::new(prop_type),
            array_dim: prop.array_dim,
        });
    }
    Some(fields)
}
