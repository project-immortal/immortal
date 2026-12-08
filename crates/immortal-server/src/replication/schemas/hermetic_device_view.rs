// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Hermetic `ClassNetCacheView` definition for `TgDevice_FernandoInhand` and base `TgDevice`.

use super::hermetic_dsl::{hermetic_param, hermetic_prop, hermetic_rpc, hermetic_struct_field};
use crate::replication::DEVICE_FERNANDO_INHAND_CLASS;
use immortal_net::{ClassNetCacheView, NetPropertyType, NetRpcParam, NetStructKind};

fn movement_fire_prefix_params() -> Vec<NetRpcParam> {
    vec![
        hermetic_param("MovementTimeStamp", NetPropertyType::Float, 1),
        hermetic_param(
            "MovementInAccel",
            NetPropertyType::Struct(NetStructKind::Vector),
            1,
        ),
        hermetic_param(
            "MovementClientLoc",
            NetPropertyType::Struct(NetStructKind::Vector),
            1,
        ),
        hermetic_param(
            "MovementNewFlags",
            NetPropertyType::Byte { enum_count: None },
            1,
        ),
        hermetic_param(
            "MovementClientRoll",
            NetPropertyType::Byte { enum_count: None },
            1,
        ),
        hermetic_param("MovementView", NetPropertyType::Int, 1),
        hermetic_param("ClientFireRequestId", NetPropertyType::Int, 1),
    ]
}

fn trace_and_burst_params(include_fire_mode_and_hit_actor: bool) -> Vec<NetRpcParam> {
    let mut params = movement_fire_prefix_params();
    if include_fire_mode_and_hit_actor {
        params.push(hermetic_param(
            "ClientFireMode",
            NetPropertyType::Byte { enum_count: None },
            1,
        ));
        params.push(hermetic_param("HitActor", NetPropertyType::Object, 1));
    }
    params.extend([
        hermetic_param("StartTraceX", NetPropertyType::Float, 1),
        hermetic_param("StartTraceY", NetPropertyType::Float, 1),
        hermetic_param("StartTraceZ", NetPropertyType::Float, 1),
        hermetic_param("EndTraceX", NetPropertyType::Float, 1),
        hermetic_param("EndTraceY", NetPropertyType::Float, 1),
        hermetic_param("EndTraceZ", NetPropertyType::Float, 1),
    ]);
    params
}

pub(super) fn hermetic_device_fernando_inhand_view() -> ClassNetCacheView {
    let trace_hit_info_struct = NetPropertyType::Struct(NetStructKind::ScriptStruct {
        name: "TraceHitInfo".to_string(),
        fields: vec![
            hermetic_struct_field("Material", NetPropertyType::Object, 1),
            hermetic_struct_field("PhysMaterial", NetPropertyType::Object, 1),
            hermetic_struct_field("Item", NetPropertyType::Int, 1),
            hermetic_struct_field("LevelIndex", NetPropertyType::Int, 1),
            hermetic_struct_field("BoneName", NetPropertyType::Name, 1),
            hermetic_struct_field("HitComponent", NetPropertyType::Object, 1),
        ],
    });
    let impact_info_struct = NetPropertyType::Struct(NetStructKind::ScriptStruct {
        name: "ImpactInfo".to_string(),
        fields: vec![
            hermetic_struct_field("HitActor", NetPropertyType::Object, 1),
            hermetic_struct_field(
                "HitLocation",
                NetPropertyType::Struct(NetStructKind::Vector),
                1,
            ),
            hermetic_struct_field(
                "HitNormal",
                NetPropertyType::Struct(NetStructKind::Vector),
                1,
            ),
            hermetic_struct_field("RayDir", NetPropertyType::Struct(NetStructKind::Vector), 1),
            hermetic_struct_field(
                "StartTrace",
                NetPropertyType::Struct(NetStructKind::Vector),
                1,
            ),
            hermetic_struct_field("HitInfo", trace_hit_info_struct, 1),
            hermetic_struct_field("PercAbsorbedDamage", NetPropertyType::Float, 1),
            hermetic_struct_field("DeviceModeReference", NetPropertyType::Object, 1),
            hermetic_struct_field("Projectile", NetPropertyType::Object, 1),
            hermetic_struct_field("bDirectHit", NetPropertyType::Bool, 1),
            hermetic_struct_field("nShotsHit", NetPropertyType::Byte { enum_count: None }, 1),
        ],
    });
    let impact_to_validate_struct = NetPropertyType::Struct(NetStructKind::ScriptStruct {
        name: "ImpactToValidate".to_string(),
        fields: vec![
            hermetic_struct_field("PackedAssociatedShotIDs", NetPropertyType::Int, 1),
            hermetic_struct_field("ImpactTimeStamp", NetPropertyType::Float, 1),
            hermetic_struct_field("Impact", impact_info_struct, 1),
            hermetic_struct_field(
                "byPackedExtraInfo",
                NetPropertyType::Byte { enum_count: None },
                1,
            ),
            hermetic_struct_field("byOffsetX", NetPropertyType::Byte { enum_count: None }, 1),
            hermetic_struct_field("byOffsetY", NetPropertyType::Byte { enum_count: None }, 1),
            hermetic_struct_field("byOffsetZ", NetPropertyType::Byte { enum_count: None }, 1),
        ],
    });

    let mut start_fire_params = trace_and_burst_params(true);
    start_fire_params.extend([
        hermetic_param("nCompressedAimVector", NetPropertyType::Int, 1),
        hermetic_param("bFirstBurstShot", NetPropertyType::Bool, 1),
        hermetic_param("fAttackSpeedPercChange", NetPropertyType::Float, 1),
    ]);

    let mut instant_fire_params = trace_and_burst_params(false);
    instant_fire_params.extend([
        hermetic_param("Impact", impact_to_validate_struct.clone(), 1),
        hermetic_param("NumImpacts", NetPropertyType::Int, 1),
        hermetic_param("InImpactList", impact_to_validate_struct.clone(), 7),
    ]);

    let mut single_impact_params = trace_and_burst_params(false);
    single_impact_params.push(hermetic_param("Impact", impact_to_validate_struct, 1));

    let mut projectile_params = movement_fire_prefix_params();
    projectile_params.extend([
        hermetic_param("ProjectileIndex", NetPropertyType::Int, 1),
        hermetic_param("ProjectileLocationX", NetPropertyType::Float, 1),
        hermetic_param("ProjectileLocationY", NetPropertyType::Float, 1),
        hermetic_param("ProjectileLocationZ", NetPropertyType::Float, 1),
        hermetic_param("ProjectileAimVectorX", NetPropertyType::Float, 1),
        hermetic_param("ProjectileAimVectorY", NetPropertyType::Float, 1),
        hermetic_param("ProjectileAimVectorZ", NetPropertyType::Float, 1),
        hermetic_param("ProjectileEndTraceX", NetPropertyType::Float, 1),
        hermetic_param("ProjectileEndTraceY", NetPropertyType::Float, 1),
        hermetic_param("ProjectileEndTraceZ", NetPropertyType::Float, 1),
        hermetic_param("ExtraInfo", NetPropertyType::Byte { enum_count: None }, 1),
    ]);

    ClassNetCacheView::new(DEVICE_FERNANDO_INHAND_CLASS, 88)
        .with_fields([
            hermetic_prop(5, "Actor", "bNetOwner", NetPropertyType::Bool, 1),
            hermetic_prop(6, "Actor", "bNetRelevant", NetPropertyType::Bool, 1),
            hermetic_prop(
                13,
                "Actor",
                "Role",
                NetPropertyType::Byte {
                    enum_count: Some(5),
                },
                1,
            ),
            hermetic_prop(17, "Actor", "Instigator", NetPropertyType::Object, 1),
            hermetic_prop(18, "Actor", "Owner", NetPropertyType::Object, 1),
            hermetic_prop(24, "Inventory", "InvManager", NetPropertyType::Object, 1),
            hermetic_prop(25, "Inventory", "Inventory", NetPropertyType::Object, 1),
            hermetic_rpc(
                26,
                "Inventory",
                "ClientGivenTo",
                vec![
                    hermetic_param("NewOwner", NetPropertyType::Object, 1),
                    hermetic_param("bDoNotActivate", NetPropertyType::Bool, 1),
                ],
            ),
            hermetic_rpc(27, "Weapon", "ServerStopFire", vec![]),
            hermetic_rpc(
                30,
                "TgDevice",
                "InterruptFiring",
                vec![hermetic_param(
                    "bServerFireFailed",
                    NetPropertyType::Bool,
                    1,
                )],
            ),
            hermetic_rpc(31, "TgDevice", "InterruptFiringServerOnly", vec![]),
            hermetic_rpc(
                33,
                "TgDevice",
                "ClientInterrupt",
                vec![hermetic_param(
                    "bServerFireFailed",
                    NetPropertyType::Bool,
                    1,
                )],
            ),
            hermetic_rpc(37, "TgDevice", "ClientSimulateStartFireFromServer", vec![]),
            hermetic_rpc(
                38,
                "TgDevice",
                "ServerQueueProjectileExplode",
                vec![
                    hermetic_param("ClientFireRequestId", NetPropertyType::Int, 1),
                    hermetic_param("ProjectileAliveTime", NetPropertyType::Float, 1),
                    hermetic_param("Other", NetPropertyType::Object, 1),
                    hermetic_param("MovementTimeStamp", NetPropertyType::Float, 1),
                    hermetic_param("HitLocationX", NetPropertyType::Float, 1),
                    hermetic_param("HitLocationY", NetPropertyType::Float, 1),
                    hermetic_param("HitLocationZ", NetPropertyType::Float, 1),
                    hermetic_param("HitNormalX", NetPropertyType::Float, 1),
                    hermetic_param("HitNormalY", NetPropertyType::Float, 1),
                    hermetic_param("HitNormalZ", NetPropertyType::Float, 1),
                ],
            ),
            hermetic_rpc(
                39,
                "TgDevice",
                "ServerAckProjectileSpawn",
                vec![hermetic_param(
                    "ClientFireRequestId",
                    NetPropertyType::Int,
                    1,
                )],
            ),
            hermetic_rpc(
                40,
                "TgDevice",
                "ServerRestartFireLoop",
                start_fire_params.clone(),
            ),
            hermetic_rpc(41, "TgDevice", "ServerStartFire", start_fire_params),
            hermetic_rpc(42, "TgDevice", "ServerForceStopFire", vec![]),
            hermetic_rpc(43, "TgDevice", "ServerInstantFire", instant_fire_params),
            hermetic_rpc(
                45,
                "TgDevice",
                "ServerInstantFireSingleImpact",
                single_impact_params,
            ),
            hermetic_rpc(46, "TgDevice", "ServerProjectileFire", projectile_params),
            hermetic_rpc(
                47,
                "TgDevice",
                "ClientUpdateResetAmmoRegenCounter",
                vec![hermetic_param("deltaSec", NetPropertyType::Float, 1)],
            ),
            hermetic_rpc(
                48,
                "TgDevice",
                "ClientStartCooldown",
                vec![
                    hermetic_param("nMode", NetPropertyType::Int, 1),
                    hermetic_param("fCooldownTime", NetPropertyType::Float, 1),
                ],
            ),
            hermetic_rpc(
                55,
                "TgDevice",
                "ServerValidateDelayedRegenAmmoTransaction",
                vec![
                    hermetic_param("nTransactionID", NetPropertyType::Int, 1),
                    hermetic_param("nAmmoChanged", NetPropertyType::Int, 1),
                    hermetic_param("bInitiateNewTransactionForRegen", NetPropertyType::Bool, 1),
                ],
            ),
            hermetic_rpc(
                56,
                "TgDevice",
                "ClientValidateDelayedRegenAmmoResponse",
                vec![
                    hermetic_param("nTransactionID", NetPropertyType::Int, 1),
                    hermetic_param("nAmmoChanged", NetPropertyType::Int, 1),
                ],
            ),
            hermetic_rpc(
                57,
                "TgDevice",
                "ClientSyncAmmoGivenFromServer",
                vec![hermetic_param("Amount", NetPropertyType::Int, 1)],
            ),
            hermetic_rpc(59, "TgDevice", "ServerStartReload", vec![]),
            hermetic_rpc(63, "TgDevice", "OnCanceled", vec![]),
            hermetic_prop(66, "TgDevice", "r_nDeviceLevel", NetPropertyType::Int, 1),
            hermetic_prop(69, "TgDevice", "r_nRecoilSeed", NetPropertyType::Int, 1),
            hermetic_prop(73, "TgDevice", "r_Deployable", NetPropertyType::Object, 1),
            hermetic_prop(
                74,
                "TgDevice",
                "r_nMaxAmmoClipCount",
                NetPropertyType::Int,
                1,
            ),
            hermetic_prop(75, "TgDevice", "r_nAmmoClipCount", NetPropertyType::Int, 1),
            hermetic_prop(76, "TgDevice", "r_nInventoryId", NetPropertyType::Int, 1),
            hermetic_prop(
                82,
                "TgDevice",
                "r_nPointsAllocated",
                NetPropertyType::Int,
                1,
            ),
            hermetic_prop(
                83,
                "TgDevice",
                "CurrentFireMode",
                NetPropertyType::Byte { enum_count: None },
                1,
            ),
            hermetic_prop(
                84,
                "TgDevice",
                "r_eEquippedAt",
                NetPropertyType::Byte {
                    enum_count: Some(50),
                },
                1,
            ),
            hermetic_prop(85, "TgDevice", "r_nInstanceCount", NetPropertyType::Int, 1),
            hermetic_prop(
                86,
                "TgDevice",
                "r_nDeviceInstanceId",
                NetPropertyType::Int,
                1,
            ),
            hermetic_prop(87, "TgDevice", "r_nDeviceId", NetPropertyType::Int, 1),
        ])
        .expect("Hermetic TgDevice_FernandoInhand ClassNetCacheView")
}
