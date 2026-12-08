// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! `ClassNetCacheView` actor schemas used by `local_oracle_trace_parity`.

use immortal_net::{
    ClassNetCacheView, NetFieldKind, NetFieldSchema, NetPropertyType, NetRpcParam, NetStructField,
    NetStructKind,
};

fn prop(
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

fn rpc(
    rep_index: u32,
    owner_class: &str,
    name: &str,
    params: Vec<(&str, NetPropertyType, u16)>,
) -> NetFieldSchema {
    NetFieldSchema {
        rep_index,
        name: name.to_string(),
        owner_class: owner_class.to_string(),
        kind: NetFieldKind::Rpc {
            params: params
                .into_iter()
                .map(|(pname, prop_type, array_dim)| NetRpcParam {
                    name: pname.to_string(),
                    prop_type,
                    array_dim,
                })
                .collect(),
        },
    }
}

fn sfield(name: &str, prop_type: NetPropertyType, array_dim: u16) -> NetStructField {
    NetStructField {
        name: name.to_string(),
        prop_type: Box::new(prop_type),
        array_dim,
    }
}

pub fn schema_tg_player_controller() -> ClassNetCacheView {
    ClassNetCacheView::new("TgPlayerController", 303)
        .with_fields([
            prop(2, "Actor", "bCollideWorld", NetPropertyType::Bool, 1),
            prop(5, "Actor", "bNetOwner", NetPropertyType::Bool, 1),
            prop(
                13,
                "Actor",
                "Role",
                NetPropertyType::Byte {
                    enum_count: Some(5),
                },
                1,
            ),
            prop(
                29,
                "Controller",
                "PlayerReplicationInfo",
                NetPropertyType::Object,
                1,
            ),
            rpc(
                41,
                "PlayerController",
                "ClientGotoState",
                vec![
                    ("NewState", NetPropertyType::Name, 1),
                    ("NewLabel", NetPropertyType::Name, 1),
                ],
            ),
            rpc(
                45,
                "PlayerController",
                "ClientSetHUD",
                vec![("newHUDType", NetPropertyType::Object, 1)],
            ),
            rpc(
                46,
                "PlayerController",
                "ClientSetSecondaryHUD",
                vec![("newHUDType", NetPropertyType::Object, 1)],
            ),
            rpc(
                71,
                "PlayerController",
                "ClientCapBandwidth",
                vec![("Cap", NetPropertyType::Int, 1)],
            ),
            rpc(
                109,
                "PlayerController",
                "ClientUpdateLevelStreamingStatus",
                vec![
                    ("PackageName", NetPropertyType::Name, 1),
                    ("bNewShouldBeLoaded", NetPropertyType::Bool, 1),
                    ("bNewShouldBeVisible", NetPropertyType::Bool, 1),
                    ("bNewShouldBlockOnLoad", NetPropertyType::Bool, 1),
                ],
            ),
            rpc(114, "PlayerController", "ClientFlushLevelStreaming", vec![]),
            rpc(117, "PlayerController", "ClientSetOnlineStatus", vec![]),
            rpc(
                118,
                "PlayerController",
                "ClientVoiceHandshakeComplete",
                vec![],
            ),
            rpc(131, "PlayerController", "ClientStartNetworkedVoice", vec![]),
            rpc(
                207,
                "TgPlayerController",
                "ClientSetReadyState",
                vec![("bReadyToPlay", NetPropertyType::Bool, 1)],
            ),
            prop(
                291,
                "TgPlayerController",
                "r_fServerTimeStamp",
                NetPropertyType::Float,
                1,
            ),
            prop(
                292,
                "TgPlayerController",
                "r_bInputEnabled",
                NetPropertyType::Int,
                20,
            ),
        ])
        .unwrap()
}

pub fn schema_tg_pawn_fernando() -> ClassNetCacheView {
    let equip_device_info = NetPropertyType::Struct(NetStructKind::ScriptStruct {
        name: "EquipDeviceInfo".to_string(),
        fields: vec![
            sfield("nDeviceId", NetPropertyType::Int, 1),
            sfield("nDeviceInstanceId", NetPropertyType::Int, 1),
            sfield("nMode", NetPropertyType::Int, 1),
        ],
    });
    let dword_struct = NetPropertyType::Struct(NetStructKind::ScriptStruct {
        name: "dword".to_string(),
        fields: vec![sfield("A", NetPropertyType::Int, 1)],
    });

    ClassNetCacheView::new("TgPawn_Fernando", 264)
        .with_fields([
            prop(6, "Actor", "bNetRelevant", NetPropertyType::Bool, 1),
            prop(
                10,
                "Actor",
                "Physics",
                NetPropertyType::Byte {
                    enum_count: Some(19),
                },
                1,
            ),
            prop(16, "Actor", "Base", NetPropertyType::Object, 1),
            prop(
                19,
                "Actor",
                "Location",
                NetPropertyType::Struct(NetStructKind::Vector),
                1,
            ),
            prop(
                22,
                "Actor",
                "Rotation",
                NetPropertyType::Struct(NetStructKind::Rotator),
                1,
            ),
            prop(
                23,
                "Actor",
                "Velocity",
                NetPropertyType::Struct(NetStructKind::Vector),
                1,
            ),
            prop(
                33,
                "Pawn",
                "PlayerReplicationInfo",
                NetPropertyType::Object,
                1,
            ),
            prop(35, "Pawn", "Health", NetPropertyType::Int, 1),
            prop(
                148,
                "TgPawn",
                "r_CurrentPropValues",
                NetPropertyType::Float,
                153,
            ),
            prop(
                149,
                "TgPawn",
                "r_fCachedMaxHealth",
                NetPropertyType::Float,
                1,
            ),
            prop(160, "TgPawn", "r_fIntroOffset", NetPropertyType::Float, 1),
            prop(
                181,
                "TgPawn",
                "r_nFirstValidFlashEventIdx",
                NetPropertyType::Int,
                1,
            ),
            prop(189, "TgPawn", "r_nMountSkinId", NetPropertyType::Int, 1),
            prop(190, "TgPawn", "r_nPacingType", NetPropertyType::Int, 1),
            prop(192, "TgPawn", "r_nPawnId", NetPropertyType::Int, 1),
            prop(194, "TgPawn", "r_nPhysicalType", NetPropertyType::Int, 1),
            prop(196, "TgPawn", "r_nProfileId", NetPropertyType::Int, 1),
            prop(199, "TgPawn", "r_nSkinId", NetPropertyType::Int, 1),
            prop(202, "TgPawn", "r_nWeaponSkinId", NetPropertyType::Int, 1),
            prop(212, "TgPawn", "r_EffectManager", NetPropertyType::Object, 1),
            prop(228, "TgPawn", "r_EquipDeviceInfo", equip_device_info, 49),
            prop(229, "TgPawn", "r_eVoicePref", dword_struct, 1),
        ])
        .unwrap()
}

pub fn schema_matinee_actor() -> ClassNetCacheView {
    ClassNetCacheView::new("MatineeActor", 32)
        .with_fields([
            prop(26, "MatineeActor", "Position", NetPropertyType::Float, 1),
            prop(27, "MatineeActor", "PlayRate", NetPropertyType::Float, 1),
            prop(30, "MatineeActor", "bIsPlaying", NetPropertyType::Bool, 1),
            prop(
                31,
                "MatineeActor",
                "InterpAction",
                NetPropertyType::Object,
                1,
            ),
        ])
        .unwrap()
}

pub fn schema_tg_rep_info_player() -> ClassNetCacheView {
    ClassNetCacheView::new("TgRepInfo_Player", 150)
        .with_fields([
            prop(
                31,
                "PlayerReplicationInfo",
                "bIsSpectator",
                NetPropertyType::Bool,
                1,
            ),
            prop(
                32,
                "PlayerReplicationInfo",
                "bOnlySpectator",
                NetPropertyType::Bool,
                1,
            ),
            prop(
                33,
                "PlayerReplicationInfo",
                "bOutOfLives",
                NetPropertyType::Bool,
                1,
            ),
            prop(
                41,
                "PlayerReplicationInfo",
                "PlayerID",
                NetPropertyType::Int,
                1,
            ),
            prop(
                42,
                "PlayerReplicationInfo",
                "StartTime",
                NetPropertyType::Int,
                1,
            ),
            prop(
                44,
                "PlayerReplicationInfo",
                "PlayerName",
                NetPropertyType::Str,
                1,
            ),
            prop(
                88,
                "TgRepInfo_Player",
                "r_nEarnedCredits",
                NetPropertyType::Int,
                1,
            ),
            prop(
                89,
                "TgRepInfo_Player",
                "r_nCredits",
                NetPropertyType::Int,
                1,
            ),
        ])
        .unwrap()
}

pub fn schema_tg_rep_info_game() -> ClassNetCacheView {
    let skill_pct_data = NetPropertyType::Struct(NetStructKind::ScriptStruct {
        name: "SkillLevelPercentageData".to_string(),
        fields: vec![
            sfield("NumDeathsPercentage", NetPropertyType::Float, 1),
            sfield("DamagePercentage", NetPropertyType::Float, 1),
            sfield("KillsPercentage", NetPropertyType::Float, 1),
            sfield("SoloKillsPercentage", NetPropertyType::Float, 1),
            sfield("AssistsPercentage", NetPropertyType::Float, 1),
            sfield("HealingPercentage", NetPropertyType::Float, 1),
            sfield("CreditsPercentage", NetPropertyType::Float, 1),
            sfield("ObjectiveTimePercentage", NetPropertyType::Float, 1),
            sfield("ShieldingPercentage", NetPropertyType::Float, 1),
            sfield("KillstreakMultiplier", NetPropertyType::Float, 1),
        ],
    });
    let bot_difficulty_debug = NetPropertyType::Struct(NetStructKind::ScriptStruct {
        name: "BotDifficultyDebugData".to_string(),
        fields: vec![
            sfield("CurrentlyActive", NetPropertyType::Bool, 1),
            sfield("DisparityDetected", NetPropertyType::Bool, 1),
            sfield("ChangesLockedOut", NetPropertyType::Bool, 1),
            sfield("TimeBeforeTrigger", NetPropertyType::Int, 1),
            sfield(
                "TaskForce1BotDifficulty",
                NetPropertyType::Byte {
                    enum_count: Some(10),
                },
                1,
            ),
            sfield(
                "TaskForce2BotDifficulty",
                NetPropertyType::Byte {
                    enum_count: Some(10),
                },
                1,
            ),
            sfield("TaskForce1Skill", NetPropertyType::Float, 1),
            sfield("TaskForce2Skill", NetPropertyType::Float, 1),
            sfield("SkillPercentages", skill_pct_data, 2),
        ],
    });

    ClassNetCacheView::new("TgRepInfo_Game", 198)
        .with_fields([
            prop(
                25,
                "GameReplicationInfo",
                "ServerName",
                NetPropertyType::Str,
                1,
            ),
            prop(
                29,
                "GameReplicationInfo",
                "ElapsedTime",
                NetPropertyType::Int,
                1,
            ),
            prop(
                32,
                "GameReplicationInfo",
                "bMatchHasBegun",
                NetPropertyType::Bool,
                1,
            ),
            prop(
                34,
                "GameReplicationInfo",
                "GameClass",
                NetPropertyType::Object,
                1,
            ),
            prop(
                42,
                "TgRepInfo_Game",
                "r_DifficultyDebugData",
                bot_difficulty_debug,
                1,
            ),
            prop(
                47,
                "TgRepInfo_Game",
                "r_fRemountLockoutTime",
                NetPropertyType::Float,
                1,
            ),
            prop(
                55,
                "TgRepInfo_Game",
                "r_fPlayerViewDistance",
                NetPropertyType::Float,
                1,
            ),
            prop(
                114,
                "TgRepInfo_Game",
                "r_fMissionTime",
                NetPropertyType::Float,
                1,
            ),
            prop(
                115,
                "TgRepInfo_Game",
                "r_nMissionTimerStateChange",
                NetPropertyType::Int,
                1,
            ),
            prop(
                116,
                "TgRepInfo_Game",
                "r_fMissionRemainingTime",
                NetPropertyType::Float,
                1,
            ),
            prop(
                134,
                "TgRepInfo_Game",
                "r_bEnableHeadshots",
                NetPropertyType::Bool,
                1,
            ),
            prop(
                142,
                "TgRepInfo_Game",
                "r_bAllowWeaponLagPrediction",
                NetPropertyType::Bool,
                1,
            ),
            prop(
                143,
                "TgRepInfo_Game",
                "r_bUseInstantFireMeshTrace",
                NetPropertyType::Bool,
                1,
            ),
            prop(
                173,
                "TgRepInfo_Game",
                "r_bDisablePlayerMovement",
                NetPropertyType::Bool,
                1,
            ),
            prop(
                176,
                "TgRepInfo_Game",
                "r_bLoadoutSelectionEnabled",
                NetPropertyType::Bool,
                1,
            ),
            prop(
                178,
                "TgRepInfo_Game",
                "r_bCanPurchaseMasterRiding",
                NetPropertyType::Bool,
                1,
            ),
            prop(
                192,
                "TgRepInfo_Game",
                "r_eGameTimerState",
                NetPropertyType::Byte {
                    enum_count: Some(10),
                },
                1,
            ),
            prop(
                193,
                "TgRepInfo_Game",
                "r_nMissionTimerState",
                NetPropertyType::Byte {
                    enum_count: Some(4),
                },
                1,
            ),
            prop(
                194,
                "TgRepInfo_Game",
                "r_eTalentsEnabled",
                NetPropertyType::Byte {
                    enum_count: Some(4),
                },
                1,
            ),
            prop(
                196,
                "TgRepInfo_Game",
                "r_GameType",
                NetPropertyType::Byte {
                    enum_count: Some(50),
                },
                1,
            ),
        ])
        .unwrap()
}
