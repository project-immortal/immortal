// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Hermetic `ClassNetCacheView` definitions for `TgPawn_Fernando`,
//! `TgDeploy_ShieldFernando`, and `TgRepInfo_Deployable`.

use super::hermetic_dsl::{hermetic_param, hermetic_prop, hermetic_rpc, hermetic_struct_field};
use crate::replication::{
    DEPLOY_SHIELD_FERNANDO_CLASS, FERNANDO_PAWN_CLASS, REP_INFO_DEPLOYABLE_CLASS,
};
use immortal_net::{ClassNetCacheView, NetPropertyType, NetStructKind};

pub(super) fn hermetic_fernando_view() -> ClassNetCacheView {
    let equip_device_struct = NetPropertyType::Struct(NetStructKind::ScriptStruct {
        name: "EquipDeviceInfo".to_string(),
        fields: vec![
            hermetic_struct_field("nDeviceId", NetPropertyType::Int, 1),
            hermetic_struct_field("nDeviceInstanceId", NetPropertyType::Int, 1),
            hermetic_struct_field("nMode", NetPropertyType::Int, 1),
        ],
    });
    let dword_struct = NetPropertyType::Struct(NetStructKind::ScriptStruct {
        name: "dword".to_string(),
        fields: vec![hermetic_struct_field("A", NetPropertyType::Int, 1)],
    });

    ClassNetCacheView::new(FERNANDO_PAWN_CLASS, 264)
        .with_fields([
            hermetic_prop(1, "Actor", "bCollideActors", NetPropertyType::Bool, 1),
            hermetic_prop(2, "Actor", "bCollideWorld", NetPropertyType::Bool, 1),
            hermetic_prop(5, "Actor", "bNetOwner", NetPropertyType::Bool, 1),
            hermetic_prop(6, "Actor", "bNetRelevant", NetPropertyType::Bool, 1),
            hermetic_prop(
                10,
                "Actor",
                "Physics",
                NetPropertyType::Byte {
                    enum_count: Some(19),
                },
                1,
            ),
            hermetic_prop(
                13,
                "Actor",
                "Role",
                NetPropertyType::Byte {
                    enum_count: Some(5),
                },
                1,
            ),
            hermetic_prop(18, "Actor", "Owner", NetPropertyType::Object, 1),
            hermetic_prop(
                19,
                "Actor",
                "Location",
                NetPropertyType::Struct(NetStructKind::Vector),
                1,
            ),
            hermetic_prop(
                22,
                "Actor",
                "Rotation",
                NetPropertyType::Struct(NetStructKind::Rotator),
                1,
            ),
            hermetic_prop(
                23,
                "Actor",
                "Velocity",
                NetPropertyType::Struct(NetStructKind::Vector),
                1,
            ),
            hermetic_prop(28, "Pawn", "InvManager", NetPropertyType::Object, 1),
            hermetic_prop(
                33,
                "Pawn",
                "PlayerReplicationInfo",
                NetPropertyType::Object,
                1,
            ),
            hermetic_prop(35, "Pawn", "Health", NetPropertyType::Int, 1),
            hermetic_prop(41, "Pawn", "GroundSpeed", NetPropertyType::Float, 1),
            hermetic_prop(52, "Pawn", "Controller", NetPropertyType::Object, 1),
            hermetic_rpc(63, "TgPawn", "ClientOnCrowdControlBreak", vec![]),
            hermetic_rpc(
                73,
                "TgPawn",
                "ClientSetActiveWeapon",
                vec![hermetic_param("NewWeapon", NetPropertyType::Object, 1)],
            ),
            hermetic_rpc(79, "TgPawn", "ServerRequestFiremodeModifications", vec![]),
            hermetic_prop(105, "TgPawn", "r_bIsCCImmune", NetPropertyType::Bool, 1),
            hermetic_prop(109, "TgPawn", "r_bIsInItemShop", NetPropertyType::Bool, 1),
            hermetic_prop(117, "TgPawn", "r_bIsMounted", NetPropertyType::Bool, 1),
            hermetic_prop(
                138,
                "TgPawn",
                "r_eDesiredInHand",
                NetPropertyType::Byte {
                    enum_count: Some(50),
                },
                1,
            ),
            hermetic_prop(
                146,
                "TgPawn",
                "r_ReplicatedDeviceState",
                NetPropertyType::Byte {
                    enum_count: Some(5),
                },
                49,
            ),
            hermetic_prop(
                148,
                "TgPawn",
                "r_CurrentPropValues",
                NetPropertyType::Float,
                153,
            ),
            hermetic_prop(
                149,
                "TgPawn",
                "r_fCachedMaxHealth",
                NetPropertyType::Float,
                1,
            ),
            hermetic_prop(160, "TgPawn", "r_fIntroOffset", NetPropertyType::Float, 1),
            hermetic_prop(
                181,
                "TgPawn",
                "r_nFirstValidFlashEventIdx",
                NetPropertyType::Int,
                1,
            ),
            hermetic_prop(189, "TgPawn", "r_nMountSkinId", NetPropertyType::Int, 1),
            hermetic_prop(190, "TgPawn", "r_nPacingType", NetPropertyType::Int, 1),
            hermetic_prop(192, "TgPawn", "r_nPawnId", NetPropertyType::Int, 1),
            hermetic_prop(194, "TgPawn", "r_nPhysicalType", NetPropertyType::Int, 1),
            hermetic_prop(196, "TgPawn", "r_nProfileId", NetPropertyType::Int, 1),
            hermetic_prop(199, "TgPawn", "r_nSkinId", NetPropertyType::Int, 1),
            hermetic_prop(202, "TgPawn", "r_nWeaponSkinId", NetPropertyType::Int, 1),
            hermetic_prop(212, "TgPawn", "r_EffectManager", NetPropertyType::Object, 1),
            hermetic_prop(228, "TgPawn", "r_EquipDeviceInfo", equip_device_struct, 49),
            hermetic_prop(229, "TgPawn", "r_eVoicePref", dword_struct, 1),
            hermetic_prop(
                242,
                "TgPawn_Character",
                "r_nInHandMaxAmmo",
                NetPropertyType::Int,
                1,
            ),
            hermetic_prop(
                243,
                "TgPawn_Character",
                "r_nInHandCurrentAmmo",
                NetPropertyType::Int,
                1,
            ),
            hermetic_prop(
                263,
                FERNANDO_PAWN_CLASS,
                "r_ShieldDisplayType",
                NetPropertyType::Int,
                1,
            ),
        ])
        .expect("Hermetic TgPawn_Fernando ClassNetCacheView")
}

pub(super) fn hermetic_deploy_shield_fernando_view() -> ClassNetCacheView {
    ClassNetCacheView::new(DEPLOY_SHIELD_FERNANDO_CLASS, 46)
        .with_fields([
            hermetic_prop(1, "Actor", "bCollideActors", NetPropertyType::Bool, 1),
            hermetic_prop(3, "Actor", "bHardAttach", NetPropertyType::Bool, 1),
            hermetic_prop(16, "Actor", "Base", NetPropertyType::Object, 1),
            hermetic_prop(17, "Actor", "Instigator", NetPropertyType::Object, 1),
            hermetic_prop(
                20,
                "Actor",
                "RelativeLocation",
                NetPropertyType::Struct(NetStructKind::Vector),
                1,
            ),
            hermetic_prop(
                21,
                "Actor",
                "RelativeRotation",
                NetPropertyType::Struct(NetStructKind::Rotator),
                1,
            ),
            hermetic_prop(
                26,
                "TgDeployable",
                "r_bTakeDamage",
                NetPropertyType::Bool,
                1,
            ),
            hermetic_prop(
                28,
                "TgDeployable",
                "r_nFlashFireCount",
                NetPropertyType::Byte { enum_count: None },
                1,
            ),
            hermetic_prop(
                30,
                "TgDeployable",
                "r_fInitDeployTime",
                NetPropertyType::Float,
                1,
            ),
            hermetic_prop(
                32,
                "TgDeployable",
                "r_nCachedMaxHealth",
                NetPropertyType::Int,
                1,
            ),
            hermetic_prop(
                33,
                "TgDeployable",
                "r_nDeployableId",
                NetPropertyType::Int,
                1,
            ),
            hermetic_prop(34, "TgDeployable", "r_nHealth", NetPropertyType::Int, 1),
            hermetic_prop(
                36,
                "TgDeployable",
                "r_nPhysicalType",
                NetPropertyType::Int,
                1,
            ),
            hermetic_prop(
                37,
                "TgDeployable",
                "r_nReplicateDestroyIt",
                NetPropertyType::Int,
                1,
            ),
            hermetic_prop(38, "TgDeployable", "r_nSkinId", NetPropertyType::Int, 1),
            hermetic_prop(39, "TgDeployable", "r_DRI", NetPropertyType::Object, 1),
            hermetic_prop(
                40,
                "TgDeployable",
                "r_EffectManager",
                NetPropertyType::Object,
                1,
            ),
            hermetic_prop(
                44,
                DEPLOY_SHIELD_FERNANDO_CLASS,
                "r_nAegisBonusHealth",
                NetPropertyType::Int,
                1,
            ),
            hermetic_prop(
                45,
                DEPLOY_SHIELD_FERNANDO_CLASS,
                "r_nToweringBarrierHealth",
                NetPropertyType::Int,
                1,
            ),
        ])
        .expect("Hermetic TgDeploy_ShieldFernando ClassNetCacheView")
}

pub(super) fn hermetic_rep_info_deployable_view() -> ClassNetCacheView {
    ClassNetCacheView::new(REP_INFO_DEPLOYABLE_CLASS, 45)
        .with_fields([
            hermetic_prop(
                26,
                REP_INFO_DEPLOYABLE_CLASS,
                "r_nDeployableOverlayDisplayMask",
                NetPropertyType::Int,
                1,
            ),
            hermetic_prop(
                31,
                REP_INFO_DEPLOYABLE_CLASS,
                "r_ApproxLocation",
                NetPropertyType::Struct(NetStructKind::Vector),
                1,
            ),
            hermetic_prop(
                36,
                REP_INFO_DEPLOYABLE_CLASS,
                "r_InstigatorInfo",
                NetPropertyType::Object,
                1,
            ),
            hermetic_prop(
                37,
                REP_INFO_DEPLOYABLE_CLASS,
                "r_DeployableOwner",
                NetPropertyType::Object,
                1,
            ),
            hermetic_prop(
                38,
                REP_INFO_DEPLOYABLE_CLASS,
                "r_fLifespanSync",
                NetPropertyType::Float,
                1,
            ),
            hermetic_prop(
                39,
                REP_INFO_DEPLOYABLE_CLASS,
                "r_fLifespanInitial",
                NetPropertyType::Float,
                1,
            ),
            hermetic_prop(
                40,
                REP_INFO_DEPLOYABLE_CLASS,
                "r_nUniqueDeployableId",
                NetPropertyType::Int,
                1,
            ),
            hermetic_prop(
                41,
                REP_INFO_DEPLOYABLE_CLASS,
                "r_nDeployableId",
                NetPropertyType::Int,
                1,
            ),
            hermetic_prop(
                43,
                REP_INFO_DEPLOYABLE_CLASS,
                "r_nHealthMaximum",
                NetPropertyType::Int,
                1,
            ),
            hermetic_prop(
                44,
                REP_INFO_DEPLOYABLE_CLASS,
                "r_nHealthCurrent",
                NetPropertyType::Int,
                1,
            ),
        ])
        .expect("Hermetic TgRepInfo_Deployable ClassNetCacheView")
}
