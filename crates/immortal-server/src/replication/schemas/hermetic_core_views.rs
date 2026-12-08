// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Hermetic `ClassNetCacheView` definitions for `TgPlayerController`, `TgRepInfo_TaskForce`,
//! `TgEffectManager`, and `TgInventoryManager_Player`.

use super::hermetic_dsl::{hermetic_param, hermetic_prop, hermetic_rpc, hermetic_struct_field};
use crate::replication::{
    INVENTORY_MANAGER_PLAYER_CLASS, PLAYER_CONTROLLER_CLASS, REP_INFO_EFFECT_MANAGER_CLASS,
    REP_INFO_TASK_FORCE_CLASS,
};
use immortal_net::{ClassNetCacheView, NetPropertyType, NetStructKind};

pub(super) fn hermetic_player_controller_view() -> ClassNetCacheView {
    let transition_params_struct = NetPropertyType::Struct(NetStructKind::ScriptStruct {
        name: "ViewTargetTransitionParams".to_string(),
        fields: vec![
            hermetic_struct_field("BlendTime", NetPropertyType::Float, 1),
            hermetic_struct_field(
                "BlendFunction",
                NetPropertyType::Byte {
                    enum_count: Some(6),
                },
                1,
            ),
            hermetic_struct_field("BlendExp", NetPropertyType::Float, 1),
            hermetic_struct_field("bLockOutgoing", NetPropertyType::Bool, 1),
        ],
    });

    ClassNetCacheView::new(PLAYER_CONTROLLER_CLASS, 303)
        .with_fields([
            hermetic_prop(2, "Actor", "bCollideWorld", NetPropertyType::Bool, 1),
            hermetic_prop(5, "Actor", "bNetOwner", NetPropertyType::Bool, 1),
            hermetic_prop(
                13,
                "Actor",
                "Role",
                NetPropertyType::Byte {
                    enum_count: Some(5),
                },
                1,
            ),
            hermetic_prop(
                19,
                "Actor",
                "Location",
                NetPropertyType::Struct(NetStructKind::Vector),
                1,
            ),
            hermetic_prop(28, "Controller", "Pawn", NetPropertyType::Object, 1),
            hermetic_prop(
                29,
                "Controller",
                "PlayerReplicationInfo",
                NetPropertyType::Object,
                1,
            ),
            hermetic_rpc(38, "PlayerController", "ServerShortTimeout", vec![]),
            hermetic_rpc(
                41,
                "PlayerController",
                "ClientGotoState",
                vec![
                    hermetic_param("NewState", NetPropertyType::Name, 1),
                    hermetic_param("NewLabel", NetPropertyType::Name, 1),
                ],
            ),
            hermetic_rpc(
                43,
                "PlayerController",
                "GivePawn",
                vec![hermetic_param("NewPawn", NetPropertyType::Object, 1)],
            ),
            hermetic_rpc(
                44,
                "PlayerController",
                "ServerAcknowledgePossession",
                vec![hermetic_param("P", NetPropertyType::Object, 1)],
            ),
            hermetic_rpc(
                45,
                "PlayerController",
                "ClientSetHUD",
                vec![hermetic_param("newHUDType", NetPropertyType::Object, 1)],
            ),
            hermetic_rpc(
                46,
                "PlayerController",
                "ClientSetSecondaryHUD",
                vec![hermetic_param("newHUDType", NetPropertyType::Object, 1)],
            ),
            hermetic_rpc(
                63,
                "PlayerController",
                "DualServerMove",
                vec![
                    hermetic_param("TimeStamp0", NetPropertyType::Float, 1),
                    hermetic_param(
                        "InAccel0",
                        NetPropertyType::Struct(NetStructKind::Vector),
                        1,
                    ),
                    hermetic_param(
                        "PendingFlags",
                        NetPropertyType::Byte { enum_count: None },
                        1,
                    ),
                    hermetic_param("View0", NetPropertyType::Int, 1),
                    hermetic_param("TimeStamp", NetPropertyType::Float, 1),
                    hermetic_param("InAccel", NetPropertyType::Struct(NetStructKind::Vector), 1),
                    hermetic_param(
                        "ClientLoc",
                        NetPropertyType::Struct(NetStructKind::Vector),
                        1,
                    ),
                    hermetic_param("NewFlags", NetPropertyType::Byte { enum_count: None }, 1),
                    hermetic_param("ClientRoll", NetPropertyType::Byte { enum_count: None }, 1),
                    hermetic_param("View", NetPropertyType::Int, 1),
                ],
            ),
            hermetic_rpc(
                64,
                "PlayerController",
                "OldServerMove",
                vec![
                    hermetic_param("OldTimeStamp", NetPropertyType::Float, 1),
                    hermetic_param("OldAccelX", NetPropertyType::Byte { enum_count: None }, 1),
                    hermetic_param("OldAccelY", NetPropertyType::Byte { enum_count: None }, 1),
                    hermetic_param("OldAccelZ", NetPropertyType::Byte { enum_count: None }, 1),
                    hermetic_param(
                        "OldMoveFlags",
                        NetPropertyType::Byte { enum_count: None },
                        1,
                    ),
                ],
            ),
            hermetic_rpc(
                65,
                "PlayerController",
                "ServerMove",
                vec![
                    hermetic_param("TimeStamp", NetPropertyType::Float, 1),
                    hermetic_param("InAccel", NetPropertyType::Struct(NetStructKind::Vector), 1),
                    hermetic_param(
                        "ClientLoc",
                        NetPropertyType::Struct(NetStructKind::Vector),
                        1,
                    ),
                    hermetic_param("MoveFlags", NetPropertyType::Byte { enum_count: None }, 1),
                    hermetic_param("ClientRoll", NetPropertyType::Byte { enum_count: None }, 1),
                    hermetic_param("View", NetPropertyType::Int, 1),
                ],
            ),
            hermetic_rpc(
                69,
                "PlayerController",
                "ShortClientAdjustPosition",
                vec![
                    hermetic_param("TimeStamp", NetPropertyType::Float, 1),
                    hermetic_param("NewState", NetPropertyType::Name, 1),
                    hermetic_param(
                        "newPhysics",
                        NetPropertyType::Byte {
                            enum_count: Some(19),
                        },
                        1,
                    ),
                    hermetic_param("NewLocX", NetPropertyType::Float, 1),
                    hermetic_param("NewLocY", NetPropertyType::Float, 1),
                    hermetic_param("NewLocZ", NetPropertyType::Float, 1),
                    hermetic_param("NewBase", NetPropertyType::Object, 1),
                ],
            ),
            hermetic_rpc(
                71,
                "PlayerController",
                "ClientCapBandwidth",
                vec![hermetic_param("Cap", NetPropertyType::Int, 1)],
            ),
            hermetic_rpc(
                72,
                "PlayerController",
                "ClientAckGoodMove",
                vec![hermetic_param("TimeStamp", NetPropertyType::Float, 1)],
            ),
            hermetic_rpc(
                74,
                "PlayerController",
                "ClientAdjustPosition",
                vec![
                    hermetic_param("TimeStamp", NetPropertyType::Float, 1),
                    hermetic_param("NewState", NetPropertyType::Name, 1),
                    hermetic_param(
                        "newPhysics",
                        NetPropertyType::Byte {
                            enum_count: Some(19),
                        },
                        1,
                    ),
                    hermetic_param("NewLocX", NetPropertyType::Float, 1),
                    hermetic_param("NewLocY", NetPropertyType::Float, 1),
                    hermetic_param("NewLocZ", NetPropertyType::Float, 1),
                    hermetic_param("NewVelX", NetPropertyType::Float, 1),
                    hermetic_param("NewVelY", NetPropertyType::Float, 1),
                    hermetic_param("NewVelZ", NetPropertyType::Float, 1),
                    hermetic_param("NewBase", NetPropertyType::Object, 1),
                ],
            ),
            hermetic_rpc(
                78,
                "PlayerController",
                "ServerUpdatePing",
                vec![hermetic_param("NewPing", NetPropertyType::Int, 1)],
            ),
            hermetic_rpc(
                79,
                "PlayerController",
                "ServerUpdateCamera",
                vec![
                    hermetic_param("CamLoc", NetPropertyType::Struct(NetStructKind::Vector), 1),
                    hermetic_param("CamPitchAndYaw", NetPropertyType::Int, 1),
                ],
            ),
            hermetic_rpc(
                91,
                "PlayerController",
                "ClientRestart",
                vec![hermetic_param("NewPawn", NetPropertyType::Object, 1)],
            ),
            hermetic_rpc(
                93,
                "PlayerController",
                "ClientSetViewTarget",
                vec![
                    hermetic_param("A", NetPropertyType::Object, 1),
                    hermetic_param("TransitionParams", transition_params_struct.clone(), 1),
                ],
            ),
            hermetic_rpc(
                95,
                "PlayerController",
                "ServerSetSpectatorLocation",
                vec![hermetic_param(
                    "NewLoc",
                    NetPropertyType::Struct(NetStructKind::Vector),
                    1,
                )],
            ),
            hermetic_rpc(
                98,
                "PlayerController",
                "ServerViewSelf",
                vec![hermetic_param(
                    "TransitionParams",
                    transition_params_struct,
                    1,
                )],
            ),
            hermetic_rpc(
                99,
                "PlayerController",
                "ClientIgnoreMoveInput",
                vec![hermetic_param("bIgnore", NetPropertyType::Bool, 1)],
            ),
            hermetic_rpc(
                109,
                "PlayerController",
                "ClientUpdateLevelStreamingStatus",
                vec![
                    hermetic_param("PackageName", NetPropertyType::Name, 1),
                    hermetic_param("bNewShouldBeLoaded", NetPropertyType::Bool, 1),
                    hermetic_param("bNewShouldBeVisible", NetPropertyType::Bool, 1),
                    hermetic_param("bNewShouldBlockOnLoad", NetPropertyType::Bool, 1),
                ],
            ),
            hermetic_rpc(
                110,
                "PlayerController",
                "ServerUpdateLevelVisibility",
                vec![
                    hermetic_param("PackageName", NetPropertyType::Name, 1),
                    hermetic_param("bIsVisible", NetPropertyType::Bool, 1),
                ],
            ),
            hermetic_rpc(114, "PlayerController", "ClientFlushLevelStreaming", vec![]),
            hermetic_rpc(117, "PlayerController", "ClientSetOnlineStatus", vec![]),
            hermetic_rpc(
                118,
                "PlayerController",
                "ClientVoiceHandshakeComplete",
                vec![],
            ),
            hermetic_rpc(131, "PlayerController", "ClientStartNetworkedVoice", vec![]),
            hermetic_rpc(
                165,
                PLAYER_CONTROLLER_CLASS,
                "ServerPurchaseItem",
                vec![
                    hermetic_param("nLootTableId", NetPropertyType::Int, 1),
                    hermetic_param("nLootTableItemId", NetPropertyType::Int, 1),
                    hermetic_param("nItemCount", NetPropertyType::Int, 1),
                ],
            ),
            hermetic_rpc(
                173,
                PLAYER_CONTROLLER_CLASS,
                "ServerRequestGraphData",
                vec![],
            ),
            hermetic_rpc(
                184,
                PLAYER_CONTROLLER_CLASS,
                "ServerSetAutoPurchase",
                vec![hermetic_param("bAutoPurchase", NetPropertyType::Bool, 1)],
            ),
            hermetic_rpc(
                186,
                PLAYER_CONTROLLER_CLASS,
                "ServerSetToggleZoom",
                vec![hermetic_param("bToggleZoom", NetPropertyType::Bool, 1)],
            ),
            hermetic_rpc(
                194,
                PLAYER_CONTROLLER_CLASS,
                "ClientPlayTakeHit",
                vec![
                    hermetic_param("HitDir", NetPropertyType::Struct(NetStructKind::Rotator), 1),
                    hermetic_param("Damage", NetPropertyType::Int, 1),
                    hermetic_param("DamageType", NetPropertyType::Object, 1),
                ],
            ),
            hermetic_rpc(
                199,
                PLAYER_CONTROLLER_CLASS,
                "ServerSetZoomFactor",
                vec![hermetic_param("fZoom", NetPropertyType::Float, 1)],
            ),
            hermetic_rpc(
                204,
                PLAYER_CONTROLLER_CLASS,
                "ServerToggleAFK",
                vec![hermetic_param("bEnabled", NetPropertyType::Bool, 1)],
            ),
            hermetic_rpc(
                207,
                PLAYER_CONTROLLER_CLASS,
                "ClientSetReadyState",
                vec![hermetic_param("bReadyToPlay", NetPropertyType::Bool, 1)],
            ),
            hermetic_rpc(
                243,
                PLAYER_CONTROLLER_CLASS,
                "ServerRequestEquipPassive",
                vec![],
            ),
            hermetic_rpc(
                244,
                PLAYER_CONTROLLER_CLASS,
                "ServerRequestAddTempItem",
                vec![
                    hermetic_param("nId", NetPropertyType::Int, 1),
                    hermetic_param("nRank", NetPropertyType::Int, 1),
                ],
            ),
            hermetic_rpc(
                248,
                PLAYER_CONTROLLER_CLASS,
                "ServerRequestPurchaseAllTempItems",
                vec![],
            ),
            hermetic_prop(
                286,
                PLAYER_CONTROLLER_CLASS,
                "r_bCanPurchaseItems",
                NetPropertyType::Bool,
                1,
            ),
            hermetic_prop(
                291,
                PLAYER_CONTROLLER_CLASS,
                "r_fServerTimeStamp",
                NetPropertyType::Float,
                1,
            ),
            hermetic_prop(
                292,
                PLAYER_CONTROLLER_CLASS,
                "r_bInputEnabled",
                NetPropertyType::Int,
                20,
            ),
        ])
        .expect("Hermetic TgPlayerController ClassNetCacheView")
}

pub(super) fn hermetic_rep_info_task_force_view() -> ClassNetCacheView {
    ClassNetCacheView::new(REP_INFO_TASK_FORCE_CLASS, 42)
        .with_fields([
            hermetic_prop(24, "TeamInfo", "TeamIndex", NetPropertyType::Int, 1),
            hermetic_prop(
                39,
                REP_INFO_TASK_FORCE_CLASS,
                "r_nTaskForce",
                NetPropertyType::Byte { enum_count: None },
                1,
            ),
        ])
        .expect("Hermetic TgRepInfo_TaskForce ClassNetCacheView")
}

pub(super) fn hermetic_effect_manager_view() -> ClassNetCacheView {
    let effect_list_entry_struct = NetPropertyType::Struct(NetStructKind::ScriptStruct {
        name: "EffectListEntry".to_string(),
        fields: vec![
            hermetic_struct_field("nEffectGroupID", NetPropertyType::Int, 1),
            hermetic_struct_field("byNumStacks", NetPropertyType::Byte { enum_count: None }, 1),
            hermetic_struct_field("fInitTimeRemaining", NetPropertyType::Float, 1),
            hermetic_struct_field("nExtraInfo", NetPropertyType::Int, 1),
        ],
    });
    ClassNetCacheView::new(REP_INFO_EFFECT_MANAGER_CLASS, 31)
        .with_fields([
            hermetic_prop(17, "Actor", "Instigator", NetPropertyType::Object, 1),
            hermetic_prop(
                24,
                REP_INFO_EFFECT_MANAGER_CLASS,
                "r_bRelevancyNotify",
                NetPropertyType::Bool,
                1,
            ),
            hermetic_prop(
                25,
                REP_INFO_EFFECT_MANAGER_CLASS,
                "r_ManagedEffectList",
                effect_list_entry_struct,
                16,
            ),
            hermetic_prop(
                29,
                REP_INFO_EFFECT_MANAGER_CLASS,
                "r_Owner",
                NetPropertyType::Object,
                1,
            ),
        ])
        .expect("Hermetic TgEffectManager ClassNetCacheView")
}

pub(super) fn hermetic_inventory_manager_view() -> ClassNetCacheView {
    ClassNetCacheView::new(INVENTORY_MANAGER_PLAYER_CLASS, 29)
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
            hermetic_prop(
                24,
                "InventoryManager",
                "InventoryChain",
                NetPropertyType::Object,
                1,
            ),
            hermetic_prop(
                25,
                "TgInventoryManager",
                "r_ItemCount",
                NetPropertyType::Int,
                1,
            ),
            hermetic_rpc(26, "TgInventoryManager", "ServerTestShowInventory", vec![]),
            hermetic_rpc(27, "TgInventoryManager", "ServerSetInventoryDirty", vec![]),
            hermetic_rpc(
                28,
                "TgInventoryManager",
                "ServerSetCurrentWeapon",
                vec![hermetic_param("NewWeapon", NetPropertyType::Object, 1)],
            ),
        ])
        .expect("Hermetic TgInventoryManager_Player ClassNetCacheView")
}
