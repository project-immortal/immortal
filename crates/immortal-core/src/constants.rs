// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Shared Unreal Engine 3 and Paladins `8.1.5839.0` protocol-neutral constants.

/// UE3 `EPhysics::PHYS_Walking`.
pub const PHYS_WALKING: u32 = 1;
/// UE3 `EPhysics::PHYS_Falling`.
pub const PHYS_FALLING: u32 = 2;

/// UE3 `ENetRole::ROLE_None`.
pub const ROLE_NONE: u32 = 0;
/// UE3 `ENetRole::ROLE_SimulatedProxy`.
pub const ROLE_SIMULATED_PROXY: u32 = 1;
/// UE3 `ENetRole::ROLE_AutonomousProxy`.
pub const ROLE_AUTONOMOUS_PROXY: u32 = 2;
/// UE3 `ENetRole::ROLE_Authority`.
pub const ROLE_AUTHORITY: u32 = 3;

/// `TgRepInfo_Game.r_GameType` value for Shooting Range (`CAP-04`).
pub const TG_GAME_TYPE_SHOOTING_RANGE: u32 = 7;

/// Hardcoded UE3 `FName` index `0x393 = 915` (`"PlayerWalking"`).
pub const STATE_NAME_PLAYER_WALKING: u32 = 915;
/// Hardcoded UE3 `FName` index `0x398 = 920` (`"Spectating"`).
pub const STATE_NAME_SPECTATING: u32 = 920;
/// Hardcoded UE3 `FName` index `0x399 = 921` (`"PlayerWaiting"`).
pub const STATE_NAME_PLAYER_WAITING: u32 = 921;
/// Hardcoded UE3 `FName` index `0x39a = 922` (`"WaitingForPawn"`).
pub const STATE_NAME_WAITING_FOR_PAWN: u32 = 922;

/// Verified retail Fernando default skin ID (`CAP-04` Frame 714 `r_nSkinId`).
pub const FERNANDO_DEFAULT_SKIN_ID: i32 = 12203;
/// Verified retail Fernando default weapon skin ID (`CAP-04` Frame 714 `r_nWeaponSkinId`).
pub const FERNANDO_DEFAULT_WEAPON_SKIN_ID: i32 = 13173;
/// Verified retail Fernando default voice preference ID (`r_eVoicePref`).
pub const FERNANDO_VOICE_PREF_ID: i32 = 10813;

/// Initial player credits observed in `CAP-04` Shooting Range `TgRepInfo_Player`.
pub const DEFAULT_PLAYER_CREDITS: i32 = 500;

/// Core Paladins package load order for `UPackageMapLevel` Shooting Range manifests.
pub const MINIMAL_SHOOTING_RANGE_PACKAGES: &[&str] = &[
    "Core",
    "Engine",
    "GFxUI",
    "GameFramework",
    "PlatformCommon",
    "Vivox",
    "AkAudio",
    "TgGame",
    "Shootingrange_P",
];

/// Streamed sublevels loaded for `Shootingrange_P` via `ClientUpdateLevelStreamingStatus`.
pub const SHOOTING_RANGE_SUBLEVELS: &[&str] = &[
    "shootingrange_lighting",
    "shootingrange_collision",
    "shootingrange_vfx",
    "shootingrange_sound",
    "trm_courtyard_abc",
    "trm_room_d",
    "trm_room_e-room_g",
    "trm_room_f-hallway",
    "trm_sky",
];
