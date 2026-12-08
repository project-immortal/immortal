// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Hermetic `ClassNetCacheView` definitions for `TgRepInfo_Player` and `TgRepInfo_Game`.

use super::hermetic_dsl::{hermetic_param, hermetic_prop, hermetic_rpc, hermetic_struct_field};
use crate::replication::{REP_INFO_GAME_CLASS, REP_INFO_PLAYER_CLASS};
use immortal_net::{ClassNetCacheView, NetPropertyType, NetStructKind};

pub(super) fn hermetic_rep_info_player_view() -> ClassNetCacheView {
    let audio_device_struct = NetPropertyType::Struct(NetStructKind::ScriptStruct {
        name: "PRIAudioDeviceInfo".to_string(),
        fields: vec![
            hermetic_struct_field("Valid", NetPropertyType::Bool, 1),
            hermetic_struct_field(
                "DeviceCategory",
                NetPropertyType::Byte {
                    enum_count: Some(4),
                },
                1,
            ),
            hermetic_struct_field(
                "DeviceType",
                NetPropertyType::Byte {
                    enum_count: Some(3),
                },
                1,
            ),
            hermetic_struct_field("Id", NetPropertyType::Str, 1),
            hermetic_struct_field(
                "Sharing",
                NetPropertyType::Byte {
                    enum_count: Some(4),
                },
                1,
            ),
        ],
    });
    let dword_struct = NetPropertyType::Struct(NetStructKind::ScriptStruct {
        name: "dword".to_string(),
        fields: vec![hermetic_struct_field("A", NetPropertyType::Int, 1)],
    });

    ClassNetCacheView::new(REP_INFO_PLAYER_CLASS, 150)
        .with_fields([
            hermetic_rpc(
                25,
                "PlayerReplicationInfo",
                "ServerFinalizeRemoteUserData",
                vec![
                    hermetic_param("bGuest", NetPropertyType::Bool, 1),
                    hermetic_param("Id", NetPropertyType::Str, 1),
                ],
            ),
            hermetic_rpc(
                26,
                "PlayerReplicationInfo",
                "ServerUpdateRemoteUserData",
                vec![
                    hermetic_param("Device", audio_device_struct, 1),
                    hermetic_param("Index", NetPropertyType::Int, 1),
                ],
            ),
            hermetic_prop(
                28,
                "PlayerReplicationInfo",
                "bBot",
                NetPropertyType::Bool,
                1,
            ),
            hermetic_prop(
                31,
                "PlayerReplicationInfo",
                "bIsSpectator",
                NetPropertyType::Bool,
                1,
            ),
            hermetic_prop(
                32,
                "PlayerReplicationInfo",
                "bOnlySpectator",
                NetPropertyType::Bool,
                1,
            ),
            hermetic_prop(
                33,
                "PlayerReplicationInfo",
                "bOutOfLives",
                NetPropertyType::Bool,
                1,
            ),
            hermetic_prop(
                41,
                "PlayerReplicationInfo",
                "PlayerID",
                NetPropertyType::Int,
                1,
            ),
            hermetic_prop(
                42,
                "PlayerReplicationInfo",
                "StartTime",
                NetPropertyType::Int,
                1,
            ),
            hermetic_prop(
                43,
                "PlayerReplicationInfo",
                "Team",
                NetPropertyType::Object,
                1,
            ),
            hermetic_prop(
                44,
                "PlayerReplicationInfo",
                "PlayerName",
                NetPropertyType::Str,
                1,
            ),
            hermetic_prop(
                46,
                "PlayerReplicationInfo",
                "ConsoleUniqueId",
                NetPropertyType::Struct(NetStructKind::UniqueNetId),
                1,
            ),
            hermetic_prop(
                66,
                REP_INFO_PLAYER_CLASS,
                "r_nRequiredUltimateCharge",
                NetPropertyType::Int,
                1,
            ),
            hermetic_prop(
                67,
                REP_INFO_PLAYER_CLASS,
                "r_nUltimateCharge",
                NetPropertyType::Int,
                1,
            ),
            hermetic_prop(
                68,
                REP_INFO_PLAYER_CLASS,
                "r_fUltReadyInSecs",
                NetPropertyType::Float,
                1,
            ),
            hermetic_prop(
                70,
                REP_INFO_PLAYER_CLASS,
                "r_nLaneId",
                NetPropertyType::Int,
                1,
            ),
            hermetic_prop(
                71,
                REP_INFO_PLAYER_CLASS,
                "r_PawnOwner",
                NetPropertyType::Object,
                1,
            ),
            hermetic_prop(
                74,
                REP_INFO_PLAYER_CLASS,
                "r_nWeaponSkinId",
                NetPropertyType::Int,
                1,
            ),
            hermetic_prop(76, REP_INFO_PLAYER_CLASS, "r_eVoicePref", dword_struct, 1),
            hermetic_prop(
                78,
                REP_INFO_PLAYER_CLASS,
                "r_nSkinId",
                NetPropertyType::Int,
                1,
            ),
            hermetic_prop(
                79,
                REP_INFO_PLAYER_CLASS,
                "r_nProfileId",
                NetPropertyType::Int,
                1,
            ),
            hermetic_prop(
                88,
                REP_INFO_PLAYER_CLASS,
                "r_nEarnedCredits",
                NetPropertyType::Int,
                1,
            ),
            hermetic_prop(
                89,
                REP_INFO_PLAYER_CLASS,
                "r_nCredits",
                NetPropertyType::Int,
                1,
            ),
            hermetic_prop(
                97,
                REP_INFO_PLAYER_CLASS,
                "r_Scores",
                NetPropertyType::Int,
                23,
            ),
            hermetic_prop(
                103,
                REP_INFO_PLAYER_CLASS,
                "r_eDeployableOverlayIcon",
                NetPropertyType::Byte {
                    enum_count: Some(29),
                },
                1,
            ),
            hermetic_prop(
                105,
                REP_INFO_PLAYER_CLASS,
                "r_nVisibilityMask",
                NetPropertyType::Byte { enum_count: None },
                1,
            ),
            hermetic_prop(
                109,
                REP_INFO_PLAYER_CLASS,
                "r_bUltimateIsReady",
                NetPropertyType::Bool,
                1,
            ),
            hermetic_prop(
                113,
                REP_INFO_PLAYER_CLASS,
                "r_bForceNotBot",
                NetPropertyType::Bool,
                1,
            ),
            hermetic_prop(
                126,
                REP_INFO_PLAYER_CLASS,
                "r_TaskForce",
                NetPropertyType::Object,
                1,
            ),
            hermetic_prop(
                130,
                REP_INFO_PLAYER_CLASS,
                "r_nPacingType",
                NetPropertyType::Int,
                1,
            ),
            hermetic_prop(
                131,
                REP_INFO_PLAYER_CLASS,
                "r_nPowerMaximum",
                NetPropertyType::Int,
                1,
            ),
            hermetic_prop(
                132,
                REP_INFO_PLAYER_CLASS,
                "r_nPowerCurrent",
                NetPropertyType::Int,
                1,
            ),
            hermetic_prop(
                134,
                REP_INFO_PLAYER_CLASS,
                "r_nHealthMaximum",
                NetPropertyType::Int,
                1,
            ),
            hermetic_prop(
                135,
                REP_INFO_PLAYER_CLASS,
                "r_nHealthCurrent",
                NetPropertyType::Int,
                1,
            ),
            hermetic_prop(
                144,
                REP_INFO_PLAYER_CLASS,
                "r_nControlledPawnId",
                NetPropertyType::Int,
                1,
            ),
            hermetic_prop(
                145,
                REP_INFO_PLAYER_CLASS,
                "r_nPawnId",
                NetPropertyType::Int,
                1,
            ),
        ])
        .expect("Hermetic TgRepInfo_Player ClassNetCacheView")
}

pub(super) fn hermetic_rep_info_game_view() -> ClassNetCacheView {
    ClassNetCacheView::new(REP_INFO_GAME_CLASS, 198)
        .with_fields([
            hermetic_prop(
                29,
                "GameReplicationInfo",
                "ElapsedTime",
                NetPropertyType::Int,
                1,
            ),
            hermetic_prop(
                32,
                "GameReplicationInfo",
                "bMatchHasBegun",
                NetPropertyType::Bool,
                1,
            ),
            hermetic_prop(
                34,
                "GameReplicationInfo",
                "GameClass",
                NetPropertyType::Object,
                1,
            ),
            hermetic_prop(
                55,
                REP_INFO_GAME_CLASS,
                "r_fPlayerViewDistance",
                NetPropertyType::Float,
                1,
            ),
            hermetic_prop(
                94,
                REP_INFO_GAME_CLASS,
                "r_nGlobalLoadoutChangeOverride",
                NetPropertyType::Int,
                1,
            ),
            hermetic_prop(
                95,
                REP_INFO_GAME_CLASS,
                "r_nGlobalItemPurchaseOverride",
                NetPropertyType::Int,
                1,
            ),
            hermetic_prop(
                114,
                REP_INFO_GAME_CLASS,
                "r_fMissionTime",
                NetPropertyType::Float,
                1,
            ),
            hermetic_prop(
                115,
                REP_INFO_GAME_CLASS,
                "r_nMissionTimerStateChange",
                NetPropertyType::Int,
                1,
            ),
            hermetic_prop(
                116,
                REP_INFO_GAME_CLASS,
                "r_fMissionRemainingTime",
                NetPropertyType::Float,
                1,
            ),
            hermetic_prop(
                164,
                REP_INFO_GAME_CLASS,
                "r_bCanSpoolUlt",
                NetPropertyType::Bool,
                1,
            ),
            hermetic_prop(
                165,
                REP_INFO_GAME_CLASS,
                "r_bUltimatesLocked",
                NetPropertyType::Bool,
                1,
            ),
            hermetic_prop(
                131,
                REP_INFO_GAME_CLASS,
                "r_bAllowPlayerMountingAlways",
                NetPropertyType::Bool,
                1,
            ),
            hermetic_prop(
                134,
                REP_INFO_GAME_CLASS,
                "r_bEnableHeadshots",
                NetPropertyType::Bool,
                1,
            ),
            hermetic_prop(
                142,
                REP_INFO_GAME_CLASS,
                "r_bAllowWeaponLagPrediction",
                NetPropertyType::Bool,
                1,
            ),
            hermetic_prop(
                167,
                REP_INFO_GAME_CLASS,
                "r_bIntroPlayed",
                NetPropertyType::Bool,
                1,
            ),
            hermetic_prop(
                173,
                REP_INFO_GAME_CLASS,
                "r_bDisablePlayerMovement",
                NetPropertyType::Bool,
                1,
            ),
            hermetic_prop(
                176,
                REP_INFO_GAME_CLASS,
                "r_bLoadoutSelectionEnabled",
                NetPropertyType::Bool,
                1,
            ),
            hermetic_prop(
                178,
                REP_INFO_GAME_CLASS,
                "r_bCanPurchaseMasterRiding",
                NetPropertyType::Bool,
                1,
            ),
            hermetic_prop(
                181,
                REP_INFO_GAME_CLASS,
                "r_bIsMission",
                NetPropertyType::Bool,
                1,
            ),
            hermetic_prop(
                192,
                REP_INFO_GAME_CLASS,
                "r_eGameTimerState",
                NetPropertyType::Byte {
                    enum_count: Some(10),
                },
                1,
            ),
            hermetic_prop(
                193,
                REP_INFO_GAME_CLASS,
                "r_nMissionTimerState",
                NetPropertyType::Byte {
                    enum_count: Some(4),
                },
                1,
            ),
            hermetic_prop(
                194,
                REP_INFO_GAME_CLASS,
                "r_eTalentsEnabled",
                NetPropertyType::Byte {
                    enum_count: Some(4),
                },
                1,
            ),
            hermetic_prop(
                196,
                REP_INFO_GAME_CLASS,
                "r_GameType",
                NetPropertyType::Byte {
                    enum_count: Some(50),
                },
                1,
            ),
        ])
        .expect("Hermetic TgRepInfo_Game ClassNetCacheView")
}
