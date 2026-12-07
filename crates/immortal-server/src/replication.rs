// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! # Actor Replication & Fernando Pawn Spawning
//! Cleanroom implementation of Unreal Engine 3 `UActorChannel` (`ACTOR_CHANNEL_INDEX = 3`)
//! bit-exact replication (`ActorBunchCodec` / `UPackageMapLevel` / `FClassNetCache`),
//! Fernando (`TgPawn_Fernando`, `ChampionId::Fernando = 1026`) pawn lifecycle,
//! and verified hooks into `physics.rs` and `combat.rs`.
//!
//! ## `PSL-INV-012` Protocol Truth & Residual Unknowns
//! - **Verified S->C `UActorChannel` opens (`UNK-UDP-004` resolved)**:
//!   Bit-exact `ActorOpenHeader` + `FClassNetCache` `RepIndex` encoding/decoding for
//!   `ch=3` (`TgPlayerController`), `ch=4` (`TgPawn_Fernando`), `ch=80` (`TgRepInfo_Player`),
//!   and `ch=81` (`TgRepInfo_Game`) verified against live Oracle captures (`#40`, `#43`).
//! - **Pending `CAP-04` / `UNK-PROP-001` (uncaptured C->S RPCs)**:
//!   Inbound client-to-server movement/combat/loadout RPCs (`ServerMove`, combat firing RPCs,
//!   `m_CardDeck`, `ServerPurchaseItem`) have NOT yet been captured on the wire and remain
//!   explicitly documented as pending `CAP-04` / `UNK-PROP-001`. No speculative C->S RPC
//!   bitstreams are synthesized (`PSL-INV-012`).

use crate::combat::{
    evaluate_charge_sweep, CylinderHitbox, HeadHitbox, ShieldBarrier, TargetHitbox,
};
use crate::world::WorldCollisionScene;
use anyhow::{anyhow, Context, Result};
use byteorder::{LittleEndian, ReadBytesExt, WriteBytesExt};
use immortal_core::ChampionId;
use immortal_extract::netcache::{
    NetCacheRegistry, NetFieldKind as ExtractNetFieldKind, PackageMapManifest, PropertyClass,
    MINIMAL_SHOOTING_RANGE_PACKAGES,
};
use immortal_extract::package::read_tables_from_bytes;
use immortal_extract::{PackageSummary, UpkPackage};
use immortal_net::{
    encode_combat_message_marshal, encode_send_inventory_marshal, ActorBunch, ActorBunchCodec,
    ActorOpenHeader, ActorSpawnLayout, BitReader, BitWriter, Bunch, BunchFlags, BunchHeader,
    ClassNetCacheView, CombatMessagePayload, ControlMessage, NetError, NetFieldKind,
    NetFieldSchema, NetName, NetPropertyType, NetRpcParam, NetStructField, NetStructFieldValue,
    NetStructKind, NetValue, ObjectRef, ReplicatedItem, RpcParamValue, Ue3ChannelType,
    ACTOR_CHANNEL_INDEX, MAX_CHSEQUENCE, MAX_STRUCT_DEPTH,
};
pub use immortal_net::{FBitReader, FBitWriter, FInBunch};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::io::{Cursor, Read, Write};
use std::path::Path;
use std::time::{Duration, Instant};

pub const FERNANDO_CHAMPION_ID: u32 = 1026;
pub const FERNANDO_PAWN_CLASS: &str = "TgPawn_Fernando";
pub const FERNANDO_SPAWN_X: f32 = 0.0;
pub const FERNANDO_SPAWN_Y: f32 = 0.0;
pub const FERNANDO_SPAWN_Z: f32 = 100.0;
pub const FERNANDO_BASE_HEALTH: f32 = 4600.0;
pub const DEVICE_FERNANDO_FLAME_LANCE: u32 = 10774;
/// Order (friendly player team) per `G2_SERVER_PROTOCOL.md` (`Team=0`).
pub const FERNANDO_DEFAULT_TEAM: u8 = 0;

pub const EVIE_CHAMPION_ID: u32 = 1030;
pub const EVIE_PAWN_CLASS: &str = "TgPawn_Evie";
pub const EVIE_BOT_CLASS: &str = "TgBot_Evie";
pub const EVIE_SPAWN_X: f32 = 500.0;
pub const EVIE_SPAWN_Y: f32 = 500.0;
pub const EVIE_SPAWN_Z: f32 = 100.0;
pub const EVIE_BASE_HEALTH: f32 = 1800.0;
/// Chaos (enemy bot team) per `G2_SERVER_PROTOCOL.md` (`Team=1`).
pub const EVIE_DEFAULT_TEAM: u8 = 1;

pub const PLAYER_CONTROLLER_CLASS: &str = "TgPlayerController";
pub const LOCAL_PLAYER_NAME: &str = "TgLocalPlayer_0";
pub const CONTROLLER_NAME: &str = "TgPlayerController_1";
pub const DEVICE_FERNANDO_INHAND: &str = "TgDevice_FernandoInhand_0";
pub const BOT_EVIE_NAME: &str = "TgBot_Evie_0";
pub const PAWN_EVIE_NAME: &str = "TgPawn_Evie_0";
pub const PAWN_FERNANDO_NAME: &str = "TgPawn_Fernando_0";

// Legacy/Simulated Replication Message Sub-Opcodes (synthetic harness only)
pub const REP_OP_OPEN_CHANNEL: u8 = 0x01;
pub const REP_OP_SPAWN_ACTOR: u8 = 0x02;
pub const REP_OP_UPDATE_TRANSFORM: u8 = 0x03;
pub const REP_OP_DESTROY_ACTOR: u8 = 0x04;
pub const REP_OP_POSSESS: u8 = 0x05;
pub const REP_OP_SPAWN_DEVICE: u8 = 0x06;
pub const REP_OP_SPAWN_BOT: u8 = 0x07;

// Verified UE3 v893 / Paladins Shooting Range UActorChannel constants (`CAP-04` / `#40`, `#43`)
pub const PLAYER_CONTROLLER_CHANNEL_INDEX: u32 = ACTOR_CHANNEL_INDEX;
pub const PLAYER_PAWN_CHANNEL_INDEX: u32 = 4;
pub const PLAYABLE_PAWN_CHANNEL_INDEX: u32 = 5;
pub const EFFECT_MANAGER_CHANNEL_INDEX: u32 = 45;
pub const PLAYABLE_EFFECT_MANAGER_CHANNEL_INDEX: u32 = 46;
pub const INVENTORY_MANAGER_CHANNEL_INDEX: u32 = 47;
pub const FLAME_LANCE_CHANNEL_INDEX: u32 = 48;
pub const SHIELD_DEVICE_CHANNEL_INDEX: u32 = 55;
pub const MOUNT_CHANNEL_INDEX: u32 = 58;
pub const TASK_FORCE_CHANNEL_INDEX: u32 = 57;
pub const BOT_PRI_CHANNEL_INDEX: u32 = 61;
pub const ENEMY_TASK_FORCE_CHANNEL_INDEX: u32 = 70;
pub const PRI_CHANNEL_INDEX: u32 = 80;
pub const GRI_CHANNEL_INDEX: u32 = 81;

pub const REP_INFO_PLAYER_CLASS: &str = "TgRepInfo_Player";
pub const REP_INFO_GAME_CLASS: &str = "TgRepInfo_Game";
pub const REP_INFO_TASK_FORCE_CLASS: &str = "TgRepInfo_TaskForce";
pub const REP_INFO_EFFECT_MANAGER_CLASS: &str = "TgEffectManager";
pub const INVENTORY_MANAGER_PLAYER_CLASS: &str = "TgInventoryManager_Player";
pub const DEVICE_FERNANDO_INHAND_CLASS: &str = "TgDevice_FernandoInhand";
pub const DEVICE_FERNANDO_IMMORTAL_CLASS: &str = "TgDevice_FernandoImmortal";
pub const DEVICE_CHARGE_FERNANDO_CLASS: &str = "TgDevice_ChargeFernando";
pub const DEVICE_EMOTE_CLASS: &str = "TgDevice_Emote";
pub const DEVICE_SPRAY_CLASS: &str = "TgDevice_Spray";
pub const DEVICE_MOUNT_CLASS: &str = "TgDevice_Mount";
pub const DEPLOY_SHIELD_FERNANDO_CLASS: &str = "TgDeploy_ShieldFernando";
pub const REP_INFO_DEPLOYABLE_CLASS: &str = "TgRepInfo_Deployable";

pub const EQP_AUTO: u32 = 1;
pub const FERNANDO_IMMORTAL_DEVICE_SLOT: u8 = 2;
pub const FERNANDO_MOUNT_DEVICE_SLOT: u8 = 23;
pub const FERNANDO_SHIELD_DEVICE_SLOT: u8 = 16;
pub const RDS_INACTIVE: u32 = 0;
pub const RDS_FIRING: u32 = 1;
pub const FLAME_LANCE_MAX_AMMO: i32 = 100;
pub const FLAME_LANCE_BURN_DAMAGE: f32 = 40.0;
pub const FLAME_LANCE_BURN_TICK_INTERVAL_SECS: f32 = 0.4;
pub const FLAME_LANCE_BURN_DURATION_SECS: f32 = 1.6;
pub const DEFAULT_REQUIRED_ULTIMATE_CHARGE: i32 = 100;
pub const FERNANDO_DEFAULT_GROUND_SPEED: f32 = 350.0;
pub const FERNANDO_IMMORTAL_GROUND_SPEED: f32 = 175.0;
pub const FERNANDO_MOUNT_GROUND_SPEED: f32 = 595.0;
pub const FERNANDO_IMMORTAL_DURATION_SECS: f32 = 4.0;
pub const FERNANDO_SHIELD_DEPLOYABLE_ID: i32 = 704;
pub const FERNANDO_SHIELD_PHYSICAL_TYPE: i32 = 10035;
pub const FERNANDO_SHIELD_HEALTH: i32 = 4000;
pub const FERNANDO_SHIELD_CACHED_MAX_HEALTH: i32 = 8000;
pub const FERNANDO_SHIELD_OVERLAY_MASK: i32 = 48;
pub const FERNANDO_SHIELD_LIFESPAN_SECS: f32 = 298.0;
pub const DYNAMIC_CHANNEL_MIN: u32 = 90;
pub const DYNAMIC_CHANNEL_MAX_EXCL: u32 = 900;
pub const INITIAL_UNIQUE_DEPLOYABLE_ID: i32 = 188;

pub const ROLE_SIMULATED_PROXY: u32 = 1;
pub const ROLE_AUTONOMOUS_PROXY: u32 = 2;
pub const PHYS_WALKING: u32 = 1;
pub const TG_GAME_TYPE_SHOOTING_RANGE: u32 = 7;
pub const DEFAULT_PLAYER_NAME: &str = "Player";
pub const DEFAULT_PLAYER_ID: i32 = 256;
pub const DEFAULT_PLAYER_CREDITS: i32 = 500;
pub const DEFAULT_CONTROLLER_SPAWN_X: f32 = -224.0;
pub const DEFAULT_CONTROLLER_SPAWN_Y: f32 = 0.0;
pub const DEFAULT_CONTROLLER_SPAWN_Z: f32 = 203.0;
pub const PLAYER_FERNANDO_SPAWN_X: f32 = -224.0;
pub const PLAYER_FERNANDO_SPAWN_Y: f32 = 0.0;
pub const PLAYER_FERNANDO_SPAWN_Z: f32 = 259.0;
pub const PLAYER_FERNANDO_PAWN_ID: i32 = 65;

/// Returns `true` when `loc` is inside the Shooting Range spawn-room / item-shop alcove
/// around `(-224.0, 0.0, 195.0..259.0)`. In `CAP-05_oracle_interactive.pcapng` (`Ch 5` `f=3669`),
/// `r_bIsInItemShop` flips `True -> False` once the pawn steps past `Y ~ 192`.
pub fn is_in_shooting_range_item_shop(loc: [f32; 3]) -> bool {
    (loc[0] - PLAYER_FERNANDO_SPAWN_X).abs() <= 224.0
        && (loc[1] - PLAYER_FERNANDO_SPAWN_Y).abs() < 192.0
        && loc[2] >= 100.0
        && loc[2] <= 450.0
}

// Verified CAP-04 Shooting Range archway Fernando bot + game rules constants
pub const ARCHWAY_FERNANDO_SPAWN_X: f32 = 1890.0;
pub const ARCHWAY_FERNANDO_SPAWN_Y: f32 = 239.0;
pub const ARCHWAY_FERNANDO_SPAWN_Z: f32 = 259.0;
pub const ARCHWAY_FERNANDO_YAW: i32 = 64512;
pub const ARCHWAY_FERNANDO_PAWN_ID: i32 = 64;
pub const ARCHWAY_FERNANDO_PROFILE_ID: i32 = 2071;
pub const ARCHWAY_FERNANDO_SKIN_ID: i32 = 12203;
pub const ARCHWAY_FERNANDO_WEAPON_SKIN_ID: i32 = 13173;
pub const ARCHWAY_FERNANDO_PHYSICAL_TYPE: i32 = 10034;
pub const ARCHWAY_FERNANDO_PACING_TYPE: i32 = 10013;
pub const ARCHWAY_FERNANDO_DEVICE_INSTANCE_ID: i32 = 69;
pub const FERNANDO_VOICE_PREF_ID: i32 = 10813;
/// `ATgPawn::GetPowerPool()` reads `r_CurrentPropValues[2]` (`Pawn + 0x818`);
/// `ATgPawn::GetMaxPowerPool()` reads `r_CurrentPropValues[1]` (`100.0`).
pub const PROP_IDX_POWER_POOL: u8 = 2;
pub const FERNANDO_CURRENT_PROP_VALUES: &[(u8, f32)] = &[
    (0, 2000.0),
    (1, 100.0),
    (2, 28.0),
    (3, 1.5),
    (8, 350.0),
    (17, 4600.0),
    (19, 4600.0),
    (21, 100.0),
    (22, 100.0),
    (23, 80.0),
];
pub const FERNANDO_EQUIP_DEVICES: &[(u8, i32, i32)] = &[
    (1, 10774, 69),
    (2, 13008, 65),
    (3, 11481, 67),
    (4, 10289, 66),
    (7, 23516, 68),
    (13, 12433, 70),
    (15, 13029, 71),
    (16, 11059, 72),
    (17, 23535, 73),
    (23, 11512, 76),
    (24, 14319, 75),
    (28, 29030, 77),
];

/// Archetype selector for the 12 Fernando `TgDevice` channels (`Flight 039` / `CAP-05`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceArchetypeKind {
    TgDevice,
    FernandoInhand,
    FernandoImmortal,
    Fireball,
    ChargeFernando,
    Emote,
    AutoHealing2,
    ShieldFernando,
    Spray,
    Mount,
}

/// Static specification for one of Fernando's 12 replicated `TgDevice` channels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FernandoDeviceSpec {
    pub ch_index: u32,
    pub archetype: DeviceArchetypeKind,
    pub device_id: i32,
    pub device_instance_id: i32,
    pub equipped_at: u32,
    pub inventory_id: i32,
    pub recoil_seed: i32,
    pub equipped_slot_value_id: u16,
    pub is_ability: bool,
    pub is_flame_lance: bool,
}

/// All 12 `TgDevice` channels for playable Fernando (`CAP-05` / `Flight 039`).
/// `FLAME_LANCE_CHANNEL_INDEX = 48` is preserved; the remaining 11 occupy `49..=56, 58..=60`
/// (disjoint from `57, 61, 70, 80, 81`).
pub const FERNANDO_DEVICE_SPECS: &[FernandoDeviceSpec; 12] = &[
    FernandoDeviceSpec {
        ch_index: FLAME_LANCE_CHANNEL_INDEX,
        archetype: DeviceArchetypeKind::FernandoInhand,
        device_id: 10774,
        device_instance_id: 179,
        equipped_at: 1,
        inventory_id: -144,
        recoil_seed: 255,
        equipped_slot_value_id: 221,
        is_ability: false,
        is_flame_lance: true,
    },
    FernandoDeviceSpec {
        ch_index: 49,
        archetype: DeviceArchetypeKind::FernandoImmortal,
        device_id: 13008,
        device_instance_id: 175,
        equipped_at: 2,
        inventory_id: -140,
        recoil_seed: 4815,
        equipped_slot_value_id: 198,
        is_ability: true,
        is_flame_lance: false,
    },
    FernandoDeviceSpec {
        ch_index: 50,
        archetype: DeviceArchetypeKind::Fireball,
        device_id: 11481,
        device_instance_id: 177,
        equipped_at: 3,
        inventory_id: -142,
        recoil_seed: 15630,
        equipped_slot_value_id: 200,
        is_ability: true,
        is_flame_lance: false,
    },
    FernandoDeviceSpec {
        ch_index: 51,
        archetype: DeviceArchetypeKind::ChargeFernando,
        device_id: 10289,
        device_instance_id: 176,
        equipped_at: 4,
        inventory_id: -141,
        recoil_seed: 3852,
        equipped_slot_value_id: 199,
        is_ability: true,
        is_flame_lance: false,
    },
    FernandoDeviceSpec {
        ch_index: 52,
        archetype: DeviceArchetypeKind::Emote,
        device_id: 23516,
        device_instance_id: 178,
        equipped_at: 7,
        inventory_id: -143,
        recoil_seed: 11753,
        equipped_slot_value_id: 203,
        is_ability: false,
        is_flame_lance: false,
    },
    FernandoDeviceSpec {
        ch_index: 53,
        archetype: DeviceArchetypeKind::AutoHealing2,
        device_id: 12433,
        device_instance_id: 180,
        equipped_at: 13,
        inventory_id: -145,
        recoil_seed: 5046,
        equipped_slot_value_id: 501,
        is_ability: false,
        is_flame_lance: false,
    },
    FernandoDeviceSpec {
        ch_index: 54,
        archetype: DeviceArchetypeKind::TgDevice,
        device_id: 13029,
        device_instance_id: 181,
        equipped_at: 15,
        inventory_id: -146,
        recoil_seed: 447,
        equipped_slot_value_id: 823,
        is_ability: false,
        is_flame_lance: false,
    },
    FernandoDeviceSpec {
        ch_index: 55,
        archetype: DeviceArchetypeKind::ShieldFernando,
        device_id: 11059,
        device_instance_id: 182,
        equipped_at: 16,
        inventory_id: -147,
        recoil_seed: 10046,
        equipped_slot_value_id: 996,
        is_ability: true,
        is_flame_lance: false,
    },
    FernandoDeviceSpec {
        ch_index: 56,
        archetype: DeviceArchetypeKind::Spray,
        device_id: 23535,
        device_instance_id: 183,
        equipped_at: 17,
        inventory_id: -148,
        recoil_seed: 351,
        equipped_slot_value_id: 997,
        is_ability: false,
        is_flame_lance: false,
    },
    FernandoDeviceSpec {
        ch_index: 58,
        archetype: DeviceArchetypeKind::Mount,
        device_id: 11512,
        device_instance_id: 184,
        equipped_at: 23,
        inventory_id: -149,
        recoil_seed: 1727,
        equipped_slot_value_id: 1003,
        is_ability: false,
        is_flame_lance: false,
    },
    FernandoDeviceSpec {
        ch_index: 59,
        archetype: DeviceArchetypeKind::TgDevice,
        device_id: 14319,
        device_instance_id: 185,
        equipped_at: 24,
        inventory_id: -150,
        recoil_seed: 8301,
        equipped_slot_value_id: 1004,
        is_ability: true,
        is_flame_lance: false,
    },
    FernandoDeviceSpec {
        ch_index: 60,
        archetype: DeviceArchetypeKind::TgDevice,
        device_id: 29030,
        device_instance_id: 186,
        equipped_at: 28,
        inventory_id: -151,
        recoil_seed: 26374,
        equipped_slot_value_id: 10924,
        is_ability: true,
        is_flame_lance: false,
    },
];

/// Returns the `FernandoDeviceSpec` for `ch_index` if it is one of the 12 `TgDevice` channels.
#[inline]
pub fn fernando_device_spec_for_channel(ch_index: u32) -> Option<&'static FernandoDeviceSpec> {
    FERNANDO_DEVICE_SPECS
        .iter()
        .find(|spec| spec.ch_index == ch_index)
}

/// Returns `true` if `ch_index` is one of the 12 Fernando `TgDevice` channels.
#[inline]
pub fn is_fernando_device_channel(ch_index: u32) -> bool {
    fernando_device_spec_for_channel(ch_index).is_some()
}

/// Builds the 12 `InventoryMarshalRow` entries for `SEND_INVENTORY (0x94CA_C4E2)`, ordered by `device_instance_id` (`175..=186`).
pub fn fernando_inventory_marshal_rows() -> Vec<immortal_net::InventoryMarshalRow> {
    let mut specs: Vec<&FernandoDeviceSpec> = FERNANDO_DEVICE_SPECS.iter().collect();
    specs.sort_by_key(|s| s.device_instance_id);
    specs
        .into_iter()
        .map(|s| immortal_net::InventoryMarshalRow {
            item_id: s.device_id as u16,
            device_instance_id: s.device_instance_id as u8,
            equipped_slot_value_id: s.equipped_slot_value_id,
            inventory_id: i64::from(s.inventory_id),
        })
        .collect()
}
pub const DEFAULT_START_TIME: i32 = 96;
pub const DEFAULT_PLAYER_VIEW_DISTANCE: f32 = 7200.0;
pub const CLIENT_BANDWIDTH_CAP: i32 = 25_000;
/// Hardcoded UE3 `FName` index `0x393 = 915` (`"PlayerWalking"`).
pub const STATE_NAME_PLAYER_WALKING: u32 = 915;
/// Hardcoded UE3 `FName` index `0x398 = 920` (`"Spectating"`).
pub const STATE_NAME_SPECTATING: u32 = 920;
/// Cadence (~22.5 Hz) for `r_fServerTimeStamp` heartbeat updates on `ch=3`.
pub const SERVER_TIMESTAMP_INTERVAL: Duration = Duration::from_millis(45);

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

// Verified TgGame.upk NetIndex values for Default__ archetypes and Class exports (offset by TgGame ObjectBase=43503)
const HERMETIC_MINIMAL_NET_COUNTS: &[(&str, i32, u32)] = &[
    ("Core", 1562, 0xE2AA_0008),
    ("Engine", 35793, 0xE2AA_0008),
    ("GFxUI", 901, 0xE2AA_0009),
    ("GameFramework", 3838, 0xE2AA_0008),
    ("PlatformCommon", 1247, 0xE2AA_0009),
    ("Vivox", 64, 0xE2AA_0009),
    ("AkAudio", 98, 0xE2AA_0009),
    ("TgGame", 66967, 0xE2AA_0009),
    ("Shootingrange_P", 1038, 0xA28A_0009),
];
const NET_INDEX_DEFAULT_TG_PLAYER_CONTROLLER: i32 = 18_964;
const NET_INDEX_DEFAULT_TG_PAWN_FERNANDO: i32 = 49_289;
const NET_INDEX_DEFAULT_TG_REP_INFO_PLAYER: i32 = 54_728;
const NET_INDEX_DEFAULT_TG_REP_INFO_GAME: i32 = 41_505;
const NET_INDEX_DEFAULT_TG_REP_INFO_TASK_FORCE: i32 = 54_909;
const NET_INDEX_DEFAULT_TG_EFFECT_MANAGER: i32 = 39_558;
const NET_INDEX_DEFAULT_TG_INVENTORY_MANAGER_PLAYER: i32 = 46_006;
const NET_INDEX_DEFAULT_TG_DEVICE: i32 = 10_820;
const NET_INDEX_DEFAULT_TG_DEVICE_FERNANDO_INHAND: i32 = 26_696;
const NET_INDEX_DEFAULT_TG_DEVICE_FERNANDO_IMMORTAL: i32 = 26_687;
const NET_INDEX_DEFAULT_TG_DEVICE_FIREBALL: i32 = 26_698;
const NET_INDEX_DEFAULT_TG_DEVICE_CHARGE_FERNANDO: i32 = 24_656;
const NET_INDEX_DEFAULT_TG_DEVICE_EMOTE: i32 = 26_519;
const NET_INDEX_DEFAULT_TG_DEVICE_AUTO_HEALING2: i32 = 23_153;
const NET_INDEX_DEFAULT_TG_DEVICE_SHIELD_FERNANDO: i32 = 31_415;
const NET_INDEX_DEFAULT_TG_DEVICE_SPRAY: i32 = 31_780;
const NET_INDEX_DEFAULT_TG_DEVICE_MOUNT: i32 = 28_937;
const NET_INDEX_DEFAULT_TG_DEPLOY_SHIELD_FERNANDO: i32 = 22_046;
const NET_INDEX_DEFAULT_TG_REP_INFO_DEPLOYABLE: i32 = 54_174;
const NET_INDEX_CLASS_TG_HUD: i32 = 45_835;
const NET_INDEX_CLASS_TG_GAME_PALADINS: i32 = 42_511;

/// Global `UPackageMapLevel` static object indices for Shooting Range actor archetypes and classes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActorArchetypeRefs {
    pub tg_player_controller: u32,
    pub tg_pawn_fernando: u32,
    pub tg_rep_info_player: u32,
    pub tg_rep_info_game: u32,
    pub tg_rep_info_task_force: u32,
    pub tg_effect_manager: u32,
    pub tg_inventory_manager_player: u32,
    pub tg_device: u32,
    pub tg_device_fernando_inhand: u32,
    pub tg_device_fernando_immortal: u32,
    pub tg_device_fireball: u32,
    pub tg_device_charge_fernando: u32,
    pub tg_device_emote: u32,
    pub tg_device_auto_healing2: u32,
    pub tg_device_shield_fernando: u32,
    pub tg_device_spray: u32,
    pub tg_device_mount: u32,
    pub tg_deploy_shield_fernando: u32,
    pub tg_rep_info_deployable: u32,
    pub tg_hud: u32,
    pub tg_game_paladins: u32,
}

impl ActorArchetypeRefs {
    /// Resolves the static archetype `ObjectRef` index for a `DeviceArchetypeKind`.
    pub fn device_archetype(&self, kind: DeviceArchetypeKind) -> u32 {
        match kind {
            DeviceArchetypeKind::TgDevice => self.tg_device,
            DeviceArchetypeKind::FernandoInhand => self.tg_device_fernando_inhand,
            DeviceArchetypeKind::FernandoImmortal => self.tg_device_fernando_immortal,
            DeviceArchetypeKind::Fireball => self.tg_device_fireball,
            DeviceArchetypeKind::ChargeFernando => self.tg_device_charge_fernando,
            DeviceArchetypeKind::Emote => self.tg_device_emote,
            DeviceArchetypeKind::AutoHealing2 => self.tg_device_auto_healing2,
            DeviceArchetypeKind::ShieldFernando => self.tg_device_shield_fernando,
            DeviceArchetypeKind::Spray => self.tg_device_spray,
            DeviceArchetypeKind::Mount => self.tg_device_mount,
        }
    }
}

/// Loaded `PackageMapManifest` and `ClassNetCacheView` schemas driving bit-exact
/// `UActorChannel` replication (`ch=3, 4, 5, 45, 46, 47, 48, 57, 61, 70, 80, 81`).
#[derive(Debug, Clone)]
pub struct ActorReplicationSchemas {
    pub manifest: PackageMapManifest,
    pub archetypes: ActorArchetypeRefs,
    pub player_controller: ClassNetCacheView,
    pub pawn_fernando: ClassNetCacheView,
    pub rep_info_player: ClassNetCacheView,
    pub rep_info_game: ClassNetCacheView,
    pub rep_info_task_force: ClassNetCacheView,
    pub effect_manager: ClassNetCacheView,
    pub inventory_manager: ClassNetCacheView,
    pub device_fernando_inhand: ClassNetCacheView,
    pub device_fernando_immortal: ClassNetCacheView,
    pub device_charge_fernando: ClassNetCacheView,
    pub device_emote: ClassNetCacheView,
    pub device_spray: ClassNetCacheView,
    pub device_mount: ClassNetCacheView,
    pub deploy_shield_fernando: ClassNetCacheView,
    pub rep_info_deployable: ClassNetCacheView,
    pub from_real_upk: bool,
}

impl ActorReplicationSchemas {
    /// Loads the minimal Shooting Range package manifest and builds `ClassNetCacheView`
    /// schemas directly from cooked `.upk` packages in `upk_dir`.
    pub fn from_upk_dir(upk_dir: &Path) -> Result<Self> {
        for required in ["Core", "Engine", "TgGame", "Shootingrange_P"] {
            let p = upk_dir.join(format!("{required}.upk"));
            if !p.exists() {
                return Err(anyhow!(
                    "Required UPK package {} not found in {}",
                    p.display(),
                    upk_dir.display()
                ));
            }
        }

        let ordered_paths: Vec<_> = MINIMAL_SHOOTING_RANGE_PACKAGES
            .iter()
            .map(|stem| upk_dir.join(format!("{stem}.upk")))
            .filter(|p| p.exists())
            .collect();

        let manifest = PackageMapManifest::from_package_paths(&ordered_paths)
            .context("Failed to build PackageMapManifest from UPK directory")?;

        let mut registry = NetCacheRegistry::with_manifest(manifest.clone());
        for path in &ordered_paths {
            registry.load_package_file(path).with_context(|| {
                format!(
                    "Failed to load UPK into NetCacheRegistry: {}",
                    path.display()
                )
            })?;
        }

        let player_controller = class_net_cache_to_view(&mut registry, PLAYER_CONTROLLER_CLASS)?;
        let pawn_fernando = class_net_cache_to_view(&mut registry, FERNANDO_PAWN_CLASS)?;
        let rep_info_player = class_net_cache_to_view(&mut registry, REP_INFO_PLAYER_CLASS)?;
        let rep_info_game = class_net_cache_to_view(&mut registry, REP_INFO_GAME_CLASS)?;
        let rep_info_task_force =
            class_net_cache_to_view(&mut registry, REP_INFO_TASK_FORCE_CLASS)?;
        let effect_manager = class_net_cache_to_view(&mut registry, REP_INFO_EFFECT_MANAGER_CLASS)?;
        let inventory_manager =
            class_net_cache_to_view(&mut registry, INVENTORY_MANAGER_PLAYER_CLASS)?;
        let device_fernando_inhand =
            class_net_cache_to_view(&mut registry, DEVICE_FERNANDO_INHAND_CLASS)?;
        let device_fernando_immortal =
            class_net_cache_to_view(&mut registry, DEVICE_FERNANDO_IMMORTAL_CLASS)?;
        let device_charge_fernando =
            class_net_cache_to_view(&mut registry, DEVICE_CHARGE_FERNANDO_CLASS)?;
        let device_emote = class_net_cache_to_view(&mut registry, DEVICE_EMOTE_CLASS)?;
        let device_spray = class_net_cache_to_view(&mut registry, DEVICE_SPRAY_CLASS)?;
        let device_mount = class_net_cache_to_view(&mut registry, DEVICE_MOUNT_CLASS)?;
        let deploy_shield_fernando =
            class_net_cache_to_view(&mut registry, DEPLOY_SHIELD_FERNANDO_CLASS)?;
        let rep_info_deployable =
            class_net_cache_to_view(&mut registry, REP_INFO_DEPLOYABLE_CLASS)?;

        let tg_game_path = upk_dir.join("TgGame.upk");
        let archetypes = resolve_tggame_archetypes(&tg_game_path, &manifest)?;

        Ok(Self {
            manifest,
            archetypes,
            player_controller,
            pawn_fernando,
            rep_info_player,
            rep_info_game,
            rep_info_task_force,
            effect_manager,
            inventory_manager,
            device_fernando_inhand,
            device_fernando_immortal,
            device_charge_fernando,
            device_emote,
            device_spray,
            device_mount,
            deploy_shield_fernando,
            rep_info_deployable,
            from_real_upk: true,
        })
    }

    /// Builds a deterministic, hermetic manifest and `ClassNetCacheView` registry for
    /// tests/environments where Paladins `.upk` files are absent (`PSL-INV-001`).
    pub fn hermetic() -> Self {
        let summaries: Vec<(&str, PackageSummary)> = HERMETIC_MINIMAL_NET_COUNTS
            .iter()
            .enumerate()
            .map(|(idx, (name, net_count, flags))| {
                let mut guid = [0u8; 16];
                guid[0..4].copy_from_slice(&((idx as u32) + 1).to_le_bytes());
                guid[4..8].copy_from_slice(&0x494D_4D4Fu32.to_le_bytes()); // "IMMO"
                let mut summary = PackageSummary {
                    tag: immortal_extract::UPK_MAGIC,
                    file_version: 893,
                    licensee_version: 0,
                    total_header_size: 0,
                    folder_name: "None".to_string(),
                    package_flags: *flags,
                    name_count: 0,
                    name_offset: 0,
                    export_count: 0,
                    export_offset: 0,
                    import_count: 0,
                    import_offset: 0,
                    depends_offset: 0,
                    import_export_guids_offset: 0,
                    import_guids_count: 0,
                    export_guids_count: 0,
                    thumbnail_table_offset: 0,
                    guid,
                    generations: vec![immortal_extract::GenerationInfo {
                        export_count: 0,
                        name_count: 0,
                        net_object_count: *net_count,
                    }],
                    engine_version: 10897,
                    cooker_version: 393358,
                    compression_flags: 0,
                    compressed_chunks: Vec::new(),
                };
                // Keep Shootingrange_P lowercase package_name in NMT_UsesOpt matching trace if desired;
                // PackageMapManifest stores the stem name.
                summary.package_flags = *flags;
                (*name, summary)
            })
            .collect();

        let manifest = PackageMapManifest::from_summaries(
            summaries.iter().map(|(name, summary)| (*name, summary)),
        )
        .expect("Hermetic PackageMapManifest must never overflow");

        let archetypes = ActorArchetypeRefs {
            tg_player_controller: manifest
                .resolve_global_index("TgGame", NET_INDEX_DEFAULT_TG_PLAYER_CONTROLLER)
                .expect("TgGame Default__TgPlayerController index in range"),
            tg_pawn_fernando: manifest
                .resolve_global_index("TgGame", NET_INDEX_DEFAULT_TG_PAWN_FERNANDO)
                .expect("TgGame Default__TgPawn_Fernando index in range"),
            tg_rep_info_player: manifest
                .resolve_global_index("TgGame", NET_INDEX_DEFAULT_TG_REP_INFO_PLAYER)
                .expect("TgGame Default__TgRepInfo_Player index in range"),
            tg_rep_info_game: manifest
                .resolve_global_index("TgGame", NET_INDEX_DEFAULT_TG_REP_INFO_GAME)
                .expect("TgGame Default__TgRepInfo_Game index in range"),
            tg_rep_info_task_force: manifest
                .resolve_global_index("TgGame", NET_INDEX_DEFAULT_TG_REP_INFO_TASK_FORCE)
                .expect("TgGame Default__TgRepInfo_TaskForce index in range"),
            tg_effect_manager: manifest
                .resolve_global_index("TgGame", NET_INDEX_DEFAULT_TG_EFFECT_MANAGER)
                .expect("TgGame Default__TgEffectManager index in range"),
            tg_inventory_manager_player: manifest
                .resolve_global_index("TgGame", NET_INDEX_DEFAULT_TG_INVENTORY_MANAGER_PLAYER)
                .expect("TgGame Default__TgInventoryManager_Player index in range"),
            tg_device: manifest
                .resolve_global_index("TgGame", NET_INDEX_DEFAULT_TG_DEVICE)
                .expect("TgGame Default__TgDevice index in range"),
            tg_device_fernando_inhand: manifest
                .resolve_global_index("TgGame", NET_INDEX_DEFAULT_TG_DEVICE_FERNANDO_INHAND)
                .expect("TgGame Default__TgDevice_FernandoInhand index in range"),
            tg_device_fernando_immortal: manifest
                .resolve_global_index("TgGame", NET_INDEX_DEFAULT_TG_DEVICE_FERNANDO_IMMORTAL)
                .expect("TgGame Default__TgDevice_FernandoImmortal index in range"),
            tg_device_fireball: manifest
                .resolve_global_index("TgGame", NET_INDEX_DEFAULT_TG_DEVICE_FIREBALL)
                .expect("TgGame Default__TgDevice_Fireball index in range"),
            tg_device_charge_fernando: manifest
                .resolve_global_index("TgGame", NET_INDEX_DEFAULT_TG_DEVICE_CHARGE_FERNANDO)
                .expect("TgGame Default__TgDevice_ChargeFernando index in range"),
            tg_device_emote: manifest
                .resolve_global_index("TgGame", NET_INDEX_DEFAULT_TG_DEVICE_EMOTE)
                .expect("TgGame Default__TgDevice_Emote index in range"),
            tg_device_auto_healing2: manifest
                .resolve_global_index("TgGame", NET_INDEX_DEFAULT_TG_DEVICE_AUTO_HEALING2)
                .expect("TgGame Default__TgDevice_AutoHealing2 index in range"),
            tg_device_shield_fernando: manifest
                .resolve_global_index("TgGame", NET_INDEX_DEFAULT_TG_DEVICE_SHIELD_FERNANDO)
                .expect("TgGame Default__TgDevice_ShieldFernando index in range"),
            tg_device_spray: manifest
                .resolve_global_index("TgGame", NET_INDEX_DEFAULT_TG_DEVICE_SPRAY)
                .expect("TgGame Default__TgDevice_Spray index in range"),
            tg_device_mount: manifest
                .resolve_global_index("TgGame", NET_INDEX_DEFAULT_TG_DEVICE_MOUNT)
                .expect("TgGame Default__TgDevice_Mount index in range"),
            tg_deploy_shield_fernando: manifest
                .resolve_global_index("TgGame", NET_INDEX_DEFAULT_TG_DEPLOY_SHIELD_FERNANDO)
                .expect("TgGame Default__TgDeploy_ShieldFernando index in range"),
            tg_rep_info_deployable: manifest
                .resolve_global_index("TgGame", NET_INDEX_DEFAULT_TG_REP_INFO_DEPLOYABLE)
                .expect("TgGame Default__TgRepInfo_Deployable index in range"),
            tg_hud: manifest
                .resolve_global_index("TgGame", NET_INDEX_CLASS_TG_HUD)
                .expect("TgGame TgHUD class index in range"),
            tg_game_paladins: manifest
                .resolve_global_index("TgGame", NET_INDEX_CLASS_TG_GAME_PALADINS)
                .expect("TgGame TgGame_Paladins class index in range"),
        };

        let device_fernando_inhand = hermetic_device_fernando_inhand_view();
        let hermetic_device_subclass = |class_name: &str, max_index: u32| {
            let mut v = device_fernando_inhand.clone();
            v.class_name = class_name.to_string();
            v.max_index = max_index;
            v
        };

        let device_mount = hermetic_device_subclass(DEVICE_MOUNT_CLASS, 90)
            .with_fields([
                hermetic_rpc(88, "TgDevice_Mount", "ClientGiveUpMounting", vec![]),
                hermetic_rpc(89, "TgDevice_Mount", "ClientStartMount", vec![]),
            ])
            .expect("Hermetic TgDevice_Mount ClassNetCacheView");

        Self {
            manifest,
            archetypes,
            player_controller: hermetic_player_controller_view(),
            pawn_fernando: hermetic_fernando_view(),
            rep_info_player: hermetic_rep_info_player_view(),
            rep_info_game: hermetic_rep_info_game_view(),
            rep_info_task_force: hermetic_rep_info_task_force_view(),
            effect_manager: hermetic_effect_manager_view(),
            inventory_manager: hermetic_inventory_manager_view(),
            device_fernando_immortal: hermetic_device_subclass(DEVICE_FERNANDO_IMMORTAL_CLASS, 89),
            device_charge_fernando: hermetic_device_subclass(DEVICE_CHARGE_FERNANDO_CLASS, 89),
            device_emote: hermetic_device_subclass(DEVICE_EMOTE_CLASS, 89),
            device_spray: hermetic_device_subclass(DEVICE_SPRAY_CLASS, 90),
            device_mount,
            device_fernando_inhand,
            deploy_shield_fernando: hermetic_deploy_shield_fernando_view(),
            rep_info_deployable: hermetic_rep_info_deployable_view(),
            from_real_upk: false,
        }
    }

    /// Returns the `ClassNetCacheView` for a given `DeviceArchetypeKind`.
    pub fn for_device_archetype(&self, archetype: DeviceArchetypeKind) -> &ClassNetCacheView {
        match archetype {
            DeviceArchetypeKind::FernandoImmortal => &self.device_fernando_immortal,
            DeviceArchetypeKind::ChargeFernando => &self.device_charge_fernando,
            DeviceArchetypeKind::Emote => &self.device_emote,
            DeviceArchetypeKind::Spray => &self.device_spray,
            DeviceArchetypeKind::Mount => &self.device_mount,
            DeviceArchetypeKind::FernandoInhand
            | DeviceArchetypeKind::Fireball
            | DeviceArchetypeKind::AutoHealing2
            | DeviceArchetypeKind::TgDevice
            | DeviceArchetypeKind::ShieldFernando => &self.device_fernando_inhand,
        }
    }

    /// Returns the `ClassNetCacheView` for a supported actor class name.
    pub fn for_class(&self, class_name: &str) -> Option<&ClassNetCacheView> {
        match class_name {
            PLAYER_CONTROLLER_CLASS => Some(&self.player_controller),
            FERNANDO_PAWN_CLASS => Some(&self.pawn_fernando),
            REP_INFO_PLAYER_CLASS => Some(&self.rep_info_player),
            REP_INFO_GAME_CLASS => Some(&self.rep_info_game),
            REP_INFO_TASK_FORCE_CLASS => Some(&self.rep_info_task_force),
            REP_INFO_EFFECT_MANAGER_CLASS => Some(&self.effect_manager),
            INVENTORY_MANAGER_PLAYER_CLASS => Some(&self.inventory_manager),
            DEVICE_FERNANDO_INHAND_CLASS => Some(&self.device_fernando_inhand),
            DEVICE_FERNANDO_IMMORTAL_CLASS => Some(&self.device_fernando_immortal),
            DEVICE_CHARGE_FERNANDO_CLASS => Some(&self.device_charge_fernando),
            DEVICE_EMOTE_CLASS => Some(&self.device_emote),
            DEVICE_SPRAY_CLASS => Some(&self.device_spray),
            DEVICE_MOUNT_CLASS => Some(&self.device_mount),
            DEPLOY_SHIELD_FERNANDO_CLASS => Some(&self.deploy_shield_fernando),
            REP_INFO_DEPLOYABLE_CLASS => Some(&self.rep_info_deployable),
            _ => None,
        }
    }

    /// Returns `(ClassNetCacheView, ActorSpawnLayout)` for the standard Shooting Range channels.
    pub fn for_channel(&self, ch_index: u32) -> Option<(&ClassNetCacheView, ActorSpawnLayout)> {
        let non_pc_layout = ActorSpawnLayout {
            has_location: true,
            has_rotation: false,
            is_player_controller: false,
        };
        match ch_index {
            PLAYER_CONTROLLER_CHANNEL_INDEX => Some((
                &self.player_controller,
                ActorSpawnLayout {
                    has_location: true,
                    has_rotation: false,
                    is_player_controller: true,
                },
            )),
            PLAYER_PAWN_CHANNEL_INDEX | PLAYABLE_PAWN_CHANNEL_INDEX => {
                Some((&self.pawn_fernando, non_pc_layout))
            }
            EFFECT_MANAGER_CHANNEL_INDEX | PLAYABLE_EFFECT_MANAGER_CHANNEL_INDEX => {
                Some((&self.effect_manager, non_pc_layout))
            }
            INVENTORY_MANAGER_CHANNEL_INDEX => Some((&self.inventory_manager, non_pc_layout)),
            ch if is_fernando_device_channel(ch) => {
                let spec = fernando_device_spec_for_channel(ch)?;
                Some((self.for_device_archetype(spec.archetype), non_pc_layout))
            }
            TASK_FORCE_CHANNEL_INDEX | ENEMY_TASK_FORCE_CHANNEL_INDEX => {
                Some((&self.rep_info_task_force, non_pc_layout))
            }
            BOT_PRI_CHANNEL_INDEX | PRI_CHANNEL_INDEX => {
                Some((&self.rep_info_player, non_pc_layout))
            }
            GRI_CHANNEL_INDEX => Some((&self.rep_info_game, non_pc_layout)),
            _ => None,
        }
    }
}

fn resolve_tggame_archetypes(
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

fn class_net_cache_to_view(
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
    entry: &immortal_extract::netcache::FieldNetCacheEntry,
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

fn hermetic_prop(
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

fn hermetic_param(name: &str, prop_type: NetPropertyType, array_dim: u16) -> NetRpcParam {
    NetRpcParam {
        name: name.to_string(),
        prop_type,
        array_dim,
    }
}

fn hermetic_rpc(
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

fn hermetic_struct_field(name: &str, prop_type: NetPropertyType, array_dim: u16) -> NetStructField {
    NetStructField {
        name: name.to_string(),
        prop_type: Box::new(prop_type),
        array_dim,
    }
}

fn hermetic_player_controller_view() -> ClassNetCacheView {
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

fn hermetic_fernando_view() -> ClassNetCacheView {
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

fn hermetic_rep_info_player_view() -> ClassNetCacheView {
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

fn hermetic_rep_info_game_view() -> ClassNetCacheView {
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

fn hermetic_rep_info_task_force_view() -> ClassNetCacheView {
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

fn hermetic_effect_manager_view() -> ClassNetCacheView {
    let effect_list_entry_struct = NetPropertyType::Struct(NetStructKind::ScriptStruct {
        name: "EffectListEntry".to_string(),
        fields: vec![
            hermetic_struct_field("nEffectGroupID", NetPropertyType::Int, 1),
            hermetic_struct_field(
                "byNumStacks",
                NetPropertyType::Byte { enum_count: None },
                1,
            ),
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

fn hermetic_inventory_manager_view() -> ClassNetCacheView {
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

fn hermetic_device_fernando_inhand_view() -> ClassNetCacheView {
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
                    hermetic_param(
                        "ClientFireMode",
                        NetPropertyType::Byte { enum_count: None },
                        1,
                    ),
                    hermetic_param("HitActor", NetPropertyType::Object, 1),
                    hermetic_param("StartTraceX", NetPropertyType::Float, 1),
                    hermetic_param("StartTraceY", NetPropertyType::Float, 1),
                    hermetic_param("StartTraceZ", NetPropertyType::Float, 1),
                    hermetic_param("EndTraceX", NetPropertyType::Float, 1),
                    hermetic_param("EndTraceY", NetPropertyType::Float, 1),
                    hermetic_param("EndTraceZ", NetPropertyType::Float, 1),
                    hermetic_param("nCompressedAimVector", NetPropertyType::Int, 1),
                    hermetic_param("bFirstBurstShot", NetPropertyType::Bool, 1),
                    hermetic_param("fAttackSpeedPercChange", NetPropertyType::Float, 1),
                ],
            ),
            hermetic_rpc(
                41,
                "TgDevice",
                "ServerStartFire",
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
                    hermetic_param(
                        "ClientFireMode",
                        NetPropertyType::Byte { enum_count: None },
                        1,
                    ),
                    hermetic_param("HitActor", NetPropertyType::Object, 1),
                    hermetic_param("StartTraceX", NetPropertyType::Float, 1),
                    hermetic_param("StartTraceY", NetPropertyType::Float, 1),
                    hermetic_param("StartTraceZ", NetPropertyType::Float, 1),
                    hermetic_param("EndTraceX", NetPropertyType::Float, 1),
                    hermetic_param("EndTraceY", NetPropertyType::Float, 1),
                    hermetic_param("EndTraceZ", NetPropertyType::Float, 1),
                    hermetic_param("nCompressedAimVector", NetPropertyType::Int, 1),
                    hermetic_param("bFirstBurstShot", NetPropertyType::Bool, 1),
                    hermetic_param("fAttackSpeedPercChange", NetPropertyType::Float, 1),
                ],
            ),
            hermetic_rpc(42, "TgDevice", "ServerForceStopFire", vec![]),
            hermetic_rpc(
                43,
                "TgDevice",
                "ServerInstantFire",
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
                    hermetic_param("StartTraceX", NetPropertyType::Float, 1),
                    hermetic_param("StartTraceY", NetPropertyType::Float, 1),
                    hermetic_param("StartTraceZ", NetPropertyType::Float, 1),
                    hermetic_param("EndTraceX", NetPropertyType::Float, 1),
                    hermetic_param("EndTraceY", NetPropertyType::Float, 1),
                    hermetic_param("EndTraceZ", NetPropertyType::Float, 1),
                    hermetic_param("Impact", impact_to_validate_struct.clone(), 1),
                    hermetic_param("NumImpacts", NetPropertyType::Int, 1),
                    hermetic_param("InImpactList", impact_to_validate_struct.clone(), 7),
                ],
            ),
            hermetic_rpc(
                45,
                "TgDevice",
                "ServerInstantFireSingleImpact",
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
                    hermetic_param("StartTraceX", NetPropertyType::Float, 1),
                    hermetic_param("StartTraceY", NetPropertyType::Float, 1),
                    hermetic_param("StartTraceZ", NetPropertyType::Float, 1),
                    hermetic_param("EndTraceX", NetPropertyType::Float, 1),
                    hermetic_param("EndTraceY", NetPropertyType::Float, 1),
                    hermetic_param("EndTraceZ", NetPropertyType::Float, 1),
                    hermetic_param("Impact", impact_to_validate_struct, 1),
                ],
            ),
            hermetic_rpc(
                46,
                "TgDevice",
                "ServerProjectileFire",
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
                ],
            ),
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

fn hermetic_deploy_shield_fernando_view() -> ClassNetCacheView {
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
            hermetic_prop(26, "TgDeployable", "r_bTakeDamage", NetPropertyType::Bool, 1),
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

fn hermetic_rep_info_deployable_view() -> ClassNetCacheView {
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

fn lookup_rep_index(cache: &ClassNetCacheView, field_name: &str) -> Result<u32> {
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

fn prop_item(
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

fn rpc_item(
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

fn rpc_param(name: &str, values: Option<Vec<NetValue>>) -> RpcParamValue {
    RpcParamValue {
        name: name.to_string(),
        values,
    }
}

fn find_rpc_param<'a>(params: &'a [RpcParamValue], name: &str) -> Option<&'a NetValue> {
    params
        .iter()
        .find(|p| p.name == name)
        .and_then(|p| p.values.as_ref())
        .and_then(|vals| vals.first())
}

/// 3D Spatial Vector for Unreal Engine 3 actor replication.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Vector3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Vector3 {
    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }

    pub fn zero() -> Self {
        Self::new(0.0, 0.0, 0.0)
    }

    pub fn distance_to(&self, other: &Self) -> f32 {
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        let dz = self.z - other.z;
        (dx * dx + dy * dy + dz * dz).sqrt()
    }

    pub fn write_bytes<W: Write>(&self, w: &mut W) -> std::io::Result<()> {
        w.write_f32::<LittleEndian>(self.x)?;
        w.write_f32::<LittleEndian>(self.y)?;
        w.write_f32::<LittleEndian>(self.z)?;
        Ok(())
    }

    pub fn read_bytes<R: Read>(r: &mut R) -> std::io::Result<Self> {
        let x = r.read_f32::<LittleEndian>()?;
        let y = r.read_f32::<LittleEndian>()?;
        let z = r.read_f32::<LittleEndian>()?;
        Ok(Self { x, y, z })
    }
}

/// Angular orientation in UE3 rotator units (65536 units = 360 degrees).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Rotator {
    pub pitch: i32,
    pub yaw: i32,
    pub roll: i32,
}

impl Rotator {
    pub const fn new(pitch: i32, yaw: i32, roll: i32) -> Self {
        Self { pitch, yaw, roll }
    }

    pub fn from_degrees(pitch_deg: f32, yaw_deg: f32, roll_deg: f32) -> Self {
        let to_unit = |deg: f32| ((deg / 360.0) * 65536.0) as i32;
        Self {
            pitch: to_unit(pitch_deg),
            yaw: to_unit(yaw_deg),
            roll: to_unit(roll_deg),
        }
    }

    pub fn write_bytes<W: Write>(&self, w: &mut W) -> std::io::Result<()> {
        w.write_i32::<LittleEndian>(self.pitch)?;
        w.write_i32::<LittleEndian>(self.yaw)?;
        w.write_i32::<LittleEndian>(self.roll)?;
        Ok(())
    }

    pub fn read_bytes<R: Read>(r: &mut R) -> std::io::Result<Self> {
        let pitch = r.read_i32::<LittleEndian>()?;
        let yaw = r.read_i32::<LittleEndian>()?;
        let roll = r.read_i32::<LittleEndian>()?;
        Ok(Self { pitch, yaw, roll })
    }
}

/// PlayerController actor definition replicated across Channel 3.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlayerControllerActor {
    pub actor_id: u32,
    pub channel_index: u32,
    pub pawn_actor_id: u32,
    pub controller_name: String,
    pub local_player_name: String,
    pub view_rotation: Rotator,
}

impl Default for PlayerControllerActor {
    fn default() -> Self {
        Self {
            actor_id: 10,
            channel_index: ACTOR_CHANNEL_INDEX,
            pawn_actor_id: 100,
            controller_name: CONTROLLER_NAME.to_string(),
            local_player_name: LOCAL_PLAYER_NAME.to_string(),
            view_rotation: Rotator::default(),
        }
    }
}

/// Weapon / Device actor definition (e.g. `TgDevice_FernandoInhand_0`, Device ID 10774).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeviceActor {
    pub device_id: u32,
    pub device_name: String,
    pub owner_pawn_id: u32,
}

impl Default for DeviceActor {
    fn default() -> Self {
        Self {
            device_id: DEVICE_FERNANDO_FLAME_LANCE,
            device_name: DEVICE_FERNANDO_INHAND.to_string(),
            owner_pawn_id: 100,
        }
    }
}

/// Bot AI Opponent definition (e.g. `TgBot_Evie_0` / `TgPawn_Evie_0`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BotActor {
    pub bot_id: u32,
    pub bot_name: String,
    pub pawn_name: String,
    pub champion_id: ChampionId,
    pub team: u8,
    pub location: Vector3,
    pub rotation: Rotator,
    pub health: f32,
    pub max_health: f32,
}

impl Default for BotActor {
    fn default() -> Self {
        Self {
            bot_id: 200,
            bot_name: BOT_EVIE_NAME.to_string(),
            pawn_name: PAWN_EVIE_NAME.to_string(),
            champion_id: ChampionId::Evie,
            team: EVIE_DEFAULT_TEAM,
            location: Vector3::new(EVIE_SPAWN_X, EVIE_SPAWN_Y, EVIE_SPAWN_Z),
            rotation: Rotator::default(),
            health: EVIE_BASE_HEALTH,
            max_health: EVIE_BASE_HEALTH,
        }
    }
}

/// Fernando Pawn Actor definition and replicated properties.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PawnActor {
    pub actor_id: u32,
    pub class_name: String,
    pub champion_id: ChampionId,
    pub weapon_device_id: u32,
    pub team: u8,
    pub location: Vector3,
    pub rotation: Rotator,
    pub velocity: Vector3,
    pub health: f32,
    pub max_health: f32,
}

impl Default for PawnActor {
    fn default() -> Self {
        Self {
            actor_id: 100,
            class_name: FERNANDO_PAWN_CLASS.to_string(),
            champion_id: ChampionId::Fernando,
            weapon_device_id: DEVICE_FERNANDO_FLAME_LANCE,
            team: FERNANDO_DEFAULT_TEAM,
            location: Vector3::new(FERNANDO_SPAWN_X, FERNANDO_SPAWN_Y, FERNANDO_SPAWN_Z),
            rotation: Rotator::default(),
            velocity: Vector3::zero(),
            health: FERNANDO_BASE_HEALTH,
            max_health: FERNANDO_BASE_HEALTH,
        }
    }
}

impl PawnActor {
    /// Visible unpossessed archway Fernando bot (`ch=4`) matching `CAP-04` Frame 714.
    pub fn archway_fernando() -> Self {
        Self {
            actor_id: 100,
            class_name: FERNANDO_PAWN_CLASS.to_string(),
            champion_id: ChampionId::Fernando,
            weapon_device_id: DEVICE_FERNANDO_FLAME_LANCE,
            team: 1,
            location: Vector3::new(
                ARCHWAY_FERNANDO_SPAWN_X,
                ARCHWAY_FERNANDO_SPAWN_Y,
                ARCHWAY_FERNANDO_SPAWN_Z,
            ),
            rotation: Rotator::new(0, ARCHWAY_FERNANDO_YAW, 0),
            velocity: Vector3::zero(),
            health: FERNANDO_BASE_HEALTH,
            max_health: FERNANDO_BASE_HEALTH,
        }
    }
}

/// High-level replication manager for a connected game client session.
#[derive(Debug, Clone)]
pub struct ReplicationSession {
    pub controller: PlayerControllerActor,
    pub pawn: PawnActor,
    pub archway_pawn: PawnActor,
    pub weapon_device: DeviceActor,
    pub bot_opponent: BotActor,
    pub player_name: String,
    pub player_id: i32,
    pub client_unique_id: u64,
    pub credits: i32,
    pub game_type: u32,
    pub match_has_begun: bool,
    pub controller_location: Vector3,
    pub spectator_location: Option<[f32; 3]>,
    pub camera_location: Option<[f32; 3]>,
    pub camera_pitch_yaw: Option<i32>,
    pub visible_sublevels: BTreeMap<String, bool>,
    pub toggle_zoom: bool,
    pub auto_purchase: bool,
    pub acknowledged_possession: Option<ObjectRef>,
    pub remote_user_data_updates: u32,
    pub remote_user_data_finalized: bool,
    pub server_timestamp_secs: f32,
    pub opened_at: Option<Instant>,
    pub last_timestamp_sent: Option<Instant>,
    pub channel_opened: bool,
    pub real_channels_opened: bool,
    pub player_possessed: bool,
    pub pawn_spawned: bool,
    pub weapon_spawned: bool,
    pub bot_spawned: bool,
    pub actor_sequence: u32,
    pub bot_sequence: u32,
    pub pawn_channel_sequence: u32,
    pub playable_pawn_sequence: u32,
    pub effect_manager_sequence: u32,
    pub playable_effect_manager_sequence: u32,
    pub inventory_manager_sequence: u32,
    pub flame_lance_sequence: u32,
    pub device_sequences: BTreeMap<u32, u32>,
    pub task_force_sequence: u32,
    pub enemy_task_force_sequence: u32,
    pub bot_pri_sequence: u32,
    pub pri_sequence: u32,
    pub gri_sequence: u32,
    pub playable_pawn_mode: bool,
    pub last_move_timestamp: Option<f32>,
    pub server_moves_received: u64,
    pub server_move_corrections: u64,
    pub flame_lance_firing: bool,
    pub flame_lance_ammo: i32,
    pub flame_lance_shots_received: u64,
    pub flame_lance_ammo_req_ids: VecDeque<i32>,
    pub flame_lance_impact_req_ids: VecDeque<i32>,
    pub flame_lance_stop_time_secs: Option<f32>,
    pub flame_lance_ammo_at_stop: i32,
    pub flame_lance_regen_accum: f32,
    pub flame_lance_burn_until_secs: Option<f32>,
    pub flame_lance_next_burn_tick_secs: Option<f32>,
    pub last_combat_tick_secs: Option<f32>,
    pub fireball_hit_request_ids: VecDeque<i32>,
    pub archway_damage_dealt: f32,
    pub purchased_items: Vec<(i32, i32, i32)>,
    pub shield_barrier: Option<ShieldBarrier>,
    pub active_shield_channels: Option<(u32, u32, u32)>,
    pub next_dynamic_channel_index: u32,
    pub next_unique_deployable_id: i32,
    pub dynamic_channel_sequences: HashMap<u32, u32>,
    pub immortal_active: bool,
    pub immortal_expires_at_secs: Option<f32>,
    pub is_mounted: bool,
    pub is_in_item_shop: bool,
    pub ultimate_charge: i32,
    pub required_ultimate_charge: i32,
    pub ult_passive_accum: f32,
    pub ult_damage_accum: f32,
    pub zoom_factor: f32,
    pub afk_enabled: bool,
    pub client_ping: i32,
    pub pending_control_messages: Vec<ControlMessage>,
    pub send_inventory_sent: bool,
    pub send_inventory_refreshed: bool,
}

impl Default for ReplicationSession {
    fn default() -> Self {
        Self::new()
    }
}

impl ReplicationSession {
    pub fn new() -> Self {
        Self {
            controller: PlayerControllerActor::default(),
            pawn: PawnActor::default(),
            archway_pawn: PawnActor::archway_fernando(),
            weapon_device: DeviceActor::default(),
            bot_opponent: BotActor::default(),
            player_name: DEFAULT_PLAYER_NAME.to_string(),
            player_id: DEFAULT_PLAYER_ID,
            client_unique_id: 0,
            credits: DEFAULT_PLAYER_CREDITS,
            game_type: TG_GAME_TYPE_SHOOTING_RANGE,
            match_has_begun: true,
            controller_location: Vector3::new(
                DEFAULT_CONTROLLER_SPAWN_X,
                DEFAULT_CONTROLLER_SPAWN_Y,
                DEFAULT_CONTROLLER_SPAWN_Z,
            ),
            spectator_location: None,
            camera_location: None,
            camera_pitch_yaw: None,
            visible_sublevels: BTreeMap::new(),
            toggle_zoom: false,
            auto_purchase: false,
            acknowledged_possession: None,
            remote_user_data_updates: 0,
            remote_user_data_finalized: false,
            server_timestamp_secs: DEFAULT_START_TIME as f32,
            opened_at: None,
            last_timestamp_sent: None,
            channel_opened: false,
            real_channels_opened: false,
            player_possessed: false,
            pawn_spawned: false,
            weapon_spawned: false,
            bot_spawned: false,
            actor_sequence: 1,
            bot_sequence: 1,
            pawn_channel_sequence: 1,
            playable_pawn_sequence: 1,
            effect_manager_sequence: 1,
            playable_effect_manager_sequence: 1,
            inventory_manager_sequence: 1,
            flame_lance_sequence: 1,
            device_sequences: BTreeMap::new(),
            task_force_sequence: 1,
            enemy_task_force_sequence: 1,
            bot_pri_sequence: 1,
            pri_sequence: 1,
            gri_sequence: 1,
            playable_pawn_mode: true,
            last_move_timestamp: None,
            server_moves_received: 0,
            server_move_corrections: 0,
            flame_lance_firing: false,
            flame_lance_ammo: FLAME_LANCE_MAX_AMMO,
            flame_lance_shots_received: 0,
            flame_lance_ammo_req_ids: VecDeque::with_capacity(32),
            flame_lance_impact_req_ids: VecDeque::with_capacity(32),
            flame_lance_stop_time_secs: None,
            flame_lance_ammo_at_stop: FLAME_LANCE_MAX_AMMO,
            flame_lance_regen_accum: 0.0,
            flame_lance_burn_until_secs: None,
            flame_lance_next_burn_tick_secs: None,
            last_combat_tick_secs: None,
            fireball_hit_request_ids: VecDeque::with_capacity(32),
            archway_damage_dealt: 0.0,
            purchased_items: Vec::new(),
            shield_barrier: None,
            active_shield_channels: None,
            next_dynamic_channel_index: DYNAMIC_CHANNEL_MIN,
            next_unique_deployable_id: INITIAL_UNIQUE_DEPLOYABLE_ID,
            dynamic_channel_sequences: HashMap::new(),
            immortal_active: false,
            immortal_expires_at_secs: None,
            is_mounted: false,
            is_in_item_shop: true,
            ultimate_charge: DEFAULT_REQUIRED_ULTIMATE_CHARGE,
            required_ultimate_charge: DEFAULT_REQUIRED_ULTIMATE_CHARGE,
            ult_passive_accum: 0.0,
            ult_damage_accum: 0.0,
            zoom_factor: 1.0,
            afk_enabled: false,
            client_ping: 0,
            pending_control_messages: Vec::new(),
            send_inventory_sent: false,
            send_inventory_refreshed: false,
        }
    }

    /// Drains any pending Channel 0 `ControlMessage`s (e.g. `NMT_MarshalPackage` `COMBAT_MESSAGE`)
    /// queued while processing inbound actor RPCs.
    pub fn take_pending_control_messages(&mut self) -> Vec<ControlMessage> {
        std::mem::take(&mut self.pending_control_messages)
    }

    /// Builds the `NMT_MarshalPackage (0x27)` `SEND_INVENTORY (0x94CA_C4E2)` control message
    /// for playable Fernando (`PAWN_ID = PLAYER_FERNANDO_PAWN_ID as u8 = 65`).
    pub fn build_send_inventory_control_message(&self) -> ControlMessage {
        let rows = fernando_inventory_marshal_rows();
        let payload = encode_send_inventory_marshal(PLAYER_FERNANDO_PAWN_ID as u8, &rows);
        ControlMessage::MarshalPackage {
            total_size: Some(payload.len() as u32),
            chunk: payload,
        }
    }

    /// Allocates the next 10-bit UE3 Actor Channel 3 reliable `ChSequence` modulo `MAX_CHSEQUENCE`.
    pub fn next_actor_seq(&mut self) -> u32 {
        let seq = self.actor_sequence;
        self.actor_sequence = (self.actor_sequence + 1) % MAX_CHSEQUENCE;
        seq
    }

    /// Allocates the next 10-bit UE3 Actor Channel 4 (bot / pawn) reliable `ChSequence` modulo `MAX_CHSEQUENCE`.
    pub fn next_bot_seq(&mut self) -> u32 {
        let seq = self.bot_sequence;
        self.bot_sequence = (self.bot_sequence + 1) % MAX_CHSEQUENCE;
        seq
    }

    /// Allocates the next 10-bit UE3 Actor Channel 4 (`TgPawn_Fernando`) reliable `ChSequence`.
    pub fn next_pawn_seq(&mut self) -> u32 {
        let seq = self.pawn_channel_sequence;
        self.pawn_channel_sequence = (self.pawn_channel_sequence + 1) % MAX_CHSEQUENCE;
        seq
    }

    /// Allocates the next 10-bit UE3 Actor Channel 5 (playable `TgPawn_Fernando`) reliable `ChSequence`.
    pub fn next_playable_pawn_seq(&mut self) -> u32 {
        let seq = self.playable_pawn_sequence;
        self.playable_pawn_sequence = (self.playable_pawn_sequence + 1) % MAX_CHSEQUENCE;
        seq
    }

    /// Allocates the next 10-bit UE3 Actor Channel 45 (`TgEffectManager`) reliable `ChSequence`.
    pub fn next_effect_manager_seq(&mut self) -> u32 {
        let seq = self.effect_manager_sequence;
        self.effect_manager_sequence = (self.effect_manager_sequence + 1) % MAX_CHSEQUENCE;
        seq
    }

    /// Allocates the next 10-bit UE3 Actor Channel 46 (playable `TgEffectManager`) reliable `ChSequence`.
    pub fn next_playable_effect_manager_seq(&mut self) -> u32 {
        let seq = self.playable_effect_manager_sequence;
        self.playable_effect_manager_sequence =
            (self.playable_effect_manager_sequence + 1) % MAX_CHSEQUENCE;
        seq
    }

    /// Allocates the next 10-bit UE3 Actor Channel 57 (`TgRepInfo_TaskForce`) reliable `ChSequence`.
    pub fn next_task_force_seq(&mut self) -> u32 {
        let seq = self.task_force_sequence;
        self.task_force_sequence = (self.task_force_sequence + 1) % MAX_CHSEQUENCE;
        seq
    }

    /// Allocates the next 10-bit UE3 Actor Channel 70 (Enemy `TgRepInfo_TaskForce`) reliable `ChSequence`.
    pub fn next_enemy_task_force_seq(&mut self) -> u32 {
        let seq = self.enemy_task_force_sequence;
        self.enemy_task_force_sequence = (self.enemy_task_force_sequence + 1) % MAX_CHSEQUENCE;
        seq
    }

    /// Allocates the next 10-bit UE3 Actor Channel 47 (`TgInventoryManager_Player`) reliable `ChSequence`.
    pub fn next_inventory_manager_seq(&mut self) -> u32 {
        let seq = self.inventory_manager_sequence;
        self.inventory_manager_sequence = (self.inventory_manager_sequence + 1) % MAX_CHSEQUENCE;
        seq
    }

    /// Allocates the next 10-bit UE3 Actor Channel 48 (`TgDevice_FernandoInhand`) reliable `ChSequence`.
    pub fn next_flame_lance_seq(&mut self) -> u32 {
        let seq = self.flame_lance_sequence;
        self.flame_lance_sequence = (self.flame_lance_sequence + 1) % MAX_CHSEQUENCE;
        seq
    }

    /// Allocates the next 10-bit reliable `ChSequence` for any of the 12 Fernando `TgDevice` channels.
    pub fn next_device_seq(&mut self, ch_index: u32) -> u32 {
        if ch_index == FLAME_LANCE_CHANNEL_INDEX {
            return self.next_flame_lance_seq();
        }
        let entry = self.device_sequences.entry(ch_index).or_insert(1);
        let seq = *entry;
        *entry = (*entry + 1) % MAX_CHSEQUENCE;
        seq
    }

    /// Allocates the next 10-bit UE3 Actor Channel 61 (Bot `TgRepInfo_Player`) reliable `ChSequence`.
    pub fn next_bot_pri_seq(&mut self) -> u32 {
        let seq = self.bot_pri_sequence;
        self.bot_pri_sequence = (self.bot_pri_sequence + 1) % MAX_CHSEQUENCE;
        seq
    }

    /// Allocates the next 10-bit UE3 Actor Channel 80 (`TgRepInfo_Player`) reliable `ChSequence`.
    pub fn next_pri_seq(&mut self) -> u32 {
        let seq = self.pri_sequence;
        self.pri_sequence = (self.pri_sequence + 1) % MAX_CHSEQUENCE;
        seq
    }

    /// Allocates the next 10-bit UE3 Actor Channel 81 (`TgRepInfo_Game`) reliable `ChSequence`.
    pub fn next_gri_seq(&mut self) -> u32 {
        let seq = self.gri_sequence;
        self.gri_sequence = (self.gri_sequence + 1) % MAX_CHSEQUENCE;
        seq
    }

    /// Allocates a fresh dynamic actor channel index in `90..900` (disjoint from `3..89`),
    /// wrapping cleanly and initializing its reliable sequence counter at `1`.
    fn allocate_dynamic_channel(&mut self) -> u32 {
        let ch = if (DYNAMIC_CHANNEL_MIN..DYNAMIC_CHANNEL_MAX_EXCL)
            .contains(&self.next_dynamic_channel_index)
        {
            self.next_dynamic_channel_index
        } else {
            DYNAMIC_CHANNEL_MIN
        };
        let next = ch + 1;
        self.next_dynamic_channel_index = if next >= DYNAMIC_CHANNEL_MAX_EXCL {
            DYNAMIC_CHANNEL_MIN
        } else {
            next
        };
        self.dynamic_channel_sequences.insert(ch, 1);
        ch
    }

    /// Allocates the next 10-bit reliable `ChSequence` for a dynamic deployable channel.
    fn next_dynamic_channel_seq(&mut self, ch_index: u32) -> u32 {
        let entry = self.dynamic_channel_sequences.entry(ch_index).or_insert(1);
        let seq = *entry;
        *entry = (*entry + 1) % MAX_CHSEQUENCE;
        seq
    }

    /// Encodes a reliable empty actor-channel `CLOSE` bunch (`b_close = true`) and purges
    /// the channel's sequence entry so `dynamic_channel_sequences` stays bounded (`PSL-INV-008`).
    fn encode_actor_channel_close_bunch(&mut self, ch_index: u32) -> Bunch {
        let seq = self.next_dynamic_channel_seq(ch_index);
        self.dynamic_channel_sequences.remove(&ch_index);
        Bunch::with_bits(
            BunchHeader {
                ch_index,
                ch_type: Ue3ChannelType::Actor,
                flags: BunchFlags {
                    b_open: false,
                    b_close: true,
                    b_reliable: true,
                    b_partial: false,
                },
                ch_sequence: seq,
            },
            0,
            Vec::new(),
        )
    }

    /// Returns the monotonic server match timestamp in seconds (`StartTime + elapsed`).
    pub fn current_server_timestamp(&self) -> f32 {
        let elapsed = self
            .opened_at
            .map(|t| t.elapsed().as_secs_f32())
            .unwrap_or(0.0);
        (DEFAULT_START_TIME as f32) + elapsed
    }

    /// Emits bit-exact UE3 v893 `UActorChannel` open & initialization bunches for Shooting Range (`CAP-04`):
    /// - `ch=3` `TgPlayerController`: `bCollideWorld`, `Role`, `bNetOwner`, `r_bInputEnabled[0..19]`,
    ///   `ClientSetReadyState`, `ClientCapBandwidth(25000)`, `ClientVoiceHandshakeComplete`,
    ///   `ClientSetHUD(TgHUD)`, `ClientSetSecondaryHUD()`, `9 × ClientUpdateLevelStreamingStatus`,
    ///   `ClientFlushLevelStreaming`, `ClientSetOnlineStatus`, `ClientStartNetworkedVoice`,
    ///   `ClientGotoState(Spectating)`
    /// - `ch=57` `TgRepInfo_TaskForce`: `TeamIndex = 1`, `r_nTaskForce = 1`
    /// - `ch=4` `TgPawn_Fernando`: unpossessed archway bot at `(1890, 239, 259)` facing courtyard
    ///   (`Yaw = 64512`) with Fernando skin `12203`, weapon skin `13173`, and Flame Lance device `10774`
    /// - `ch=61` bot `TgRepInfo_Player`: `"Fernando"`, `bBot = true`, `r_TaskForce = chan(57)`, `r_PawnOwner = chan(4)`
    /// - `ch=80` local `TgRepInfo_Player`: spectator flags, `StartTime = 96`, `PlayerID = 256`, `500` credits
    /// - `ch=81` `TgRepInfo_Game`: `bMatchHasBegun = true`, `GameClass = TgGame_Paladins`, `r_GameType = 7`, timers/talents
    /// - Follow-up `ch=4` bunch: `PlayerReplicationInfo = DynamicChannel(61)`
    /// - Follow-up `ch=3` bunch: `PlayerReplicationInfo = DynamicChannel(80)` + `r_fServerTimeStamp`
    ///
    /// Note (`PSL-INV-012`): Uncaptured C->S combat/shop RPCs (`ServerMove`, `ServerPurchaseItem`)
    /// remain documented as pending `CAP-04` / `UNK-PROP-001`.
    pub fn open_real_actor_channels(
        &mut self,
        schemas: &ActorReplicationSchemas,
    ) -> Result<Vec<Bunch>> {
        let now = Instant::now();
        self.real_channels_opened = true;
        self.channel_opened = true;
        self.pawn_spawned = true;
        self.opened_at = Some(now);
        self.last_timestamp_sent = Some(now);
        self.server_timestamp_secs = DEFAULT_START_TIME as f32;

        if self.playable_pawn_mode {
            self.pawn.location = Vector3::new(
                PLAYER_FERNANDO_SPAWN_X,
                PLAYER_FERNANDO_SPAWN_Y,
                PLAYER_FERNANDO_SPAWN_Z,
            );
            self.pawn.rotation = Rotator::new(0, 0, 0);
            self.pawn.velocity = Vector3::zero();
        }

        let mut bunches = Vec::with_capacity(16);
        bunches.push(self.encode_pc_open_bunch(schemas)?);
        bunches.push(self.encode_task_force_open_bunch(schemas)?);
        if self.playable_pawn_mode {
            bunches.push(self.encode_enemy_task_force_open_bunch(schemas)?);
        }
        bunches.push(self.encode_archway_fernando_open_bunch(schemas)?);
        bunches.push(self.encode_effect_manager_open_bunch(
            schemas,
            EFFECT_MANAGER_CHANNEL_INDEX,
            PLAYER_PAWN_CHANNEL_INDEX,
            true,
        )?);
        bunches.push(self.encode_bot_pri_open_bunch(schemas)?);
        if self.playable_pawn_mode {
            bunches.push(self.encode_playable_fernando_open_bunch(schemas)?);
            bunches.push(self.encode_effect_manager_open_bunch(
                schemas,
                PLAYABLE_EFFECT_MANAGER_CHANNEL_INDEX,
                PLAYABLE_PAWN_CHANNEL_INDEX,
                false,
            )?);
            bunches.push(self.encode_inventory_manager_open_bunch(schemas)?);
            for spec in FERNANDO_DEVICE_SPECS {
                bunches.push(self.encode_device_open_bunch(schemas, spec)?);
            }
        }
        bunches.push(self.encode_local_pri_open_bunch(schemas)?);
        bunches.push(self.encode_gri_open_bunch(schemas)?);
        bunches.push(self.encode_archway_fernando_pri_bind(schemas)?);
        if self.playable_pawn_mode {
            bunches.push(self.encode_inventory_manager_chain_bind(schemas)?);
            bunches.push(self.encode_playable_fernando_pri_bind(schemas)?);
        }
        bunches.push(self.encode_pc_pri_and_timestamp_bunch(schemas)?);

        Ok(bunches)
    }

    fn encode_pc_open_bunch(&mut self, schemas: &ActorReplicationSchemas) -> Result<Bunch> {
        let pc_cache = &schemas.player_controller;
        let mut items = Vec::with_capacity(42);
        items.push(prop_item(
            pc_cache,
            "bCollideWorld",
            0,
            NetValue::Bool(true),
        )?);
        items.push(prop_item(
            pc_cache,
            "Role",
            0,
            NetValue::Enum(ROLE_AUTONOMOUS_PROXY),
        )?);
        items.push(prop_item(pc_cache, "bNetOwner", 0, NetValue::Bool(true))?);
        if self.playable_pawn_mode {
            items.push(prop_item(
                pc_cache,
                "r_bCanPurchaseItems",
                0,
                NetValue::Bool(true),
            )?);
        }

        let input_rep = lookup_rep_index(pc_cache, "r_bInputEnabled")?;
        for idx in 0..20u8 {
            items.push(ReplicatedItem::Property {
                rep_index: input_rep,
                name: "r_bInputEnabled".to_string(),
                array_index: idx,
                value: NetValue::Int(1),
            });
        }

        items.push(rpc_item(
            pc_cache,
            "ClientSetReadyState",
            vec![rpc_param("bReadyToPlay", Some(vec![NetValue::Bool(false)]))],
        )?);
        items.push(rpc_item(
            pc_cache,
            "ClientCapBandwidth",
            vec![rpc_param(
                "Cap",
                Some(vec![NetValue::Int(CLIENT_BANDWIDTH_CAP)]),
            )],
        )?);
        items.push(rpc_item(pc_cache, "ClientVoiceHandshakeComplete", vec![])?);
        items.push(rpc_item(
            pc_cache,
            "ClientSetHUD",
            vec![rpc_param(
                "newHUDType",
                Some(vec![NetValue::Object(ObjectRef::Static(
                    schemas.archetypes.tg_hud,
                ))]),
            )],
        )?);
        items.push(rpc_item(
            pc_cache,
            "ClientSetSecondaryHUD",
            vec![rpc_param("newHUDType", None)],
        )?);

        let stream_rep = lookup_rep_index(pc_cache, "ClientUpdateLevelStreamingStatus")?;
        for sublevel in SHOOTING_RANGE_SUBLEVELS {
            items.push(ReplicatedItem::Rpc {
                rep_index: stream_rep,
                name: "ClientUpdateLevelStreamingStatus".to_string(),
                params: vec![
                    rpc_param(
                        "PackageName",
                        Some(vec![NetValue::Name(NetName::Dynamic {
                            name: (*sublevel).to_string(),
                            number: 0,
                        })]),
                    ),
                    rpc_param("bNewShouldBeLoaded", Some(vec![NetValue::Bool(false)])),
                    rpc_param("bNewShouldBeVisible", Some(vec![NetValue::Bool(false)])),
                    rpc_param("bNewShouldBlockOnLoad", Some(vec![NetValue::Bool(false)])),
                ],
            });
        }

        items.push(rpc_item(pc_cache, "ClientFlushLevelStreaming", vec![])?);
        items.push(rpc_item(pc_cache, "ClientSetOnlineStatus", vec![])?);
        items.push(rpc_item(pc_cache, "ClientStartNetworkedVoice", vec![])?);
        if self.playable_pawn_mode {
            items.push(rpc_item(
                pc_cache,
                "ClientIgnoreMoveInput",
                vec![rpc_param("bIgnore", Some(vec![NetValue::Bool(false)]))],
            )?);
        }
        let initial_state = if self.playable_pawn_mode {
            STATE_NAME_PLAYER_WALKING
        } else {
            STATE_NAME_SPECTATING
        };
        items.push(rpc_item(
            pc_cache,
            "ClientGotoState",
            vec![
                rpc_param(
                    "NewState",
                    Some(vec![NetValue::Name(NetName::Hardcoded(initial_state))]),
                ),
                rpc_param("NewLabel", None),
            ],
        )?);

        let bunch_data = ActorBunch {
            open_header: Some(ActorOpenHeader {
                object_ref: ObjectRef::Static(schemas.archetypes.tg_player_controller),
                location: Some([
                    self.controller_location.x,
                    self.controller_location.y,
                    self.controller_location.z,
                ]),
                rotation: None,
                net_player_index: Some(0),
            }),
            items,
        };
        let seq = self.next_actor_seq();
        ActorBunchCodec::encode_to_bunch(
            PLAYER_CONTROLLER_CHANNEL_INDEX,
            seq,
            true,
            pc_cache,
            &bunch_data,
        )
        .map_err(Into::into)
    }

    fn encode_task_force_open_bunch(&mut self, schemas: &ActorReplicationSchemas) -> Result<Bunch> {
        let tf_cache = &schemas.rep_info_task_force;
        let bunch_data = ActorBunch {
            open_header: Some(ActorOpenHeader {
                object_ref: ObjectRef::Static(schemas.archetypes.tg_rep_info_task_force),
                location: Some([0.0, 0.0, 0.0]),
                rotation: None,
                net_player_index: None,
            }),
            items: vec![
                prop_item(tf_cache, "TeamIndex", 0, NetValue::Int(1))?,
                prop_item(tf_cache, "r_nTaskForce", 0, NetValue::Byte(1))?,
            ],
        };
        let seq = self.next_task_force_seq();
        ActorBunchCodec::encode_to_bunch(TASK_FORCE_CHANNEL_INDEX, seq, true, tf_cache, &bunch_data)
            .map_err(Into::into)
    }

    fn encode_enemy_task_force_open_bunch(
        &mut self,
        schemas: &ActorReplicationSchemas,
    ) -> Result<Bunch> {
        let tf_cache = &schemas.rep_info_task_force;
        let bunch_data = ActorBunch {
            open_header: Some(ActorOpenHeader {
                object_ref: ObjectRef::Static(schemas.archetypes.tg_rep_info_task_force),
                location: Some([0.0, 0.0, 0.0]),
                rotation: None,
                net_player_index: None,
            }),
            items: vec![
                prop_item(tf_cache, "TeamIndex", 0, NetValue::Int(2))?,
                prop_item(tf_cache, "r_nTaskForce", 0, NetValue::Byte(2))?,
            ],
        };
        let seq = self.next_enemy_task_force_seq();
        ActorBunchCodec::encode_to_bunch(
            ENEMY_TASK_FORCE_CHANNEL_INDEX,
            seq,
            true,
            tf_cache,
            &bunch_data,
        )
        .map_err(Into::into)
    }

    fn push_fernando_common_props(
        pawn_cache: &ClassNetCacheView,
        pawn: &PawnActor,
        pawn_id: i32,
        power_pool: f32,
        items: &mut Vec<ReplicatedItem>,
    ) -> Result<()> {
        items.push(prop_item(
            pawn_cache,
            "bNetRelevant",
            0,
            NetValue::Bool(true),
        )?);
        items.push(prop_item(
            pawn_cache,
            "Location",
            0,
            NetValue::Vector([pawn.location.x, pawn.location.y, pawn.location.z]),
        )?);
        items.push(prop_item(
            pawn_cache,
            "Rotation",
            0,
            NetValue::Rotator([pawn.rotation.pitch, pawn.rotation.yaw, pawn.rotation.roll]),
        )?);
        items.push(prop_item(
            pawn_cache,
            "Velocity",
            0,
            NetValue::Vector([pawn.velocity.x, pawn.velocity.y, pawn.velocity.z]),
        )?);
        items.push(prop_item(
            pawn_cache,
            "Physics",
            0,
            NetValue::Enum(PHYS_WALKING),
        )?);
        items.push(prop_item(
            pawn_cache,
            "Health",
            0,
            NetValue::Int(pawn.health.round() as i32),
        )?);
        items.push(prop_item(
            pawn_cache,
            "r_nPhysicalType",
            0,
            NetValue::Int(ARCHWAY_FERNANDO_PHYSICAL_TYPE),
        )?);
        items.push(prop_item(
            pawn_cache,
            "r_nPawnId",
            0,
            NetValue::Int(pawn_id),
        )?);
        items.push(prop_item(
            pawn_cache,
            "r_nProfileId",
            0,
            NetValue::Int(ARCHWAY_FERNANDO_PROFILE_ID),
        )?);
        items.push(prop_item(
            pawn_cache,
            "r_nSkinId",
            0,
            NetValue::Int(ARCHWAY_FERNANDO_SKIN_ID),
        )?);
        items.push(prop_item(
            pawn_cache,
            "r_nWeaponSkinId",
            0,
            NetValue::Int(ARCHWAY_FERNANDO_WEAPON_SKIN_ID),
        )?);
        items.push(prop_item(
            pawn_cache,
            "r_nMountSkinId",
            0,
            NetValue::Int(0),
        )?);
        items.push(prop_item(
            pawn_cache,
            "r_nPacingType",
            0,
            NetValue::Int(ARCHWAY_FERNANDO_PACING_TYPE),
        )?);
        items.push(prop_item(
            pawn_cache,
            "r_fCachedMaxHealth",
            0,
            NetValue::Float(pawn.max_health),
        )?);

        for &(idx, val) in FERNANDO_CURRENT_PROP_VALUES {
            let effective_val = if idx == PROP_IDX_POWER_POOL {
                power_pool
            } else {
                val
            };
            items.push(prop_item(
                pawn_cache,
                "r_CurrentPropValues",
                idx,
                NetValue::Float(effective_val),
            )?);
        }

        if pawn_id == PLAYER_FERNANDO_PAWN_ID {
            for spec in FERNANDO_DEVICE_SPECS {
                let equip_val = NetValue::Struct(vec![
                    NetStructFieldValue {
                        name: "nDeviceId".to_string(),
                        values: vec![NetValue::Int(spec.device_id)],
                    },
                    NetStructFieldValue {
                        name: "nDeviceInstanceId".to_string(),
                        values: vec![NetValue::Int(spec.device_instance_id)],
                    },
                    NetStructFieldValue {
                        name: "nMode".to_string(),
                        values: vec![NetValue::Int(0)],
                    },
                ]);
                items.push(prop_item(
                    pawn_cache,
                    "r_EquipDeviceInfo",
                    spec.equipped_at as u8,
                    equip_val,
                )?);
            }
        } else {
            for &(slot_idx, dev_id, inst_id) in FERNANDO_EQUIP_DEVICES {
                let equip_val = NetValue::Struct(vec![
                    NetStructFieldValue {
                        name: "nDeviceId".to_string(),
                        values: vec![NetValue::Int(dev_id)],
                    },
                    NetStructFieldValue {
                        name: "nDeviceInstanceId".to_string(),
                        values: vec![NetValue::Int(inst_id)],
                    },
                    NetStructFieldValue {
                        name: "nMode".to_string(),
                        values: vec![NetValue::Int(0)],
                    },
                ]);
                items.push(prop_item(
                    pawn_cache,
                    "r_EquipDeviceInfo",
                    slot_idx,
                    equip_val,
                )?);
            }
        }

        items.push(prop_item(
            pawn_cache,
            "r_nFirstValidFlashEventIdx",
            0,
            NetValue::Int(1),
        )?);
        items.push(prop_item(
            pawn_cache,
            "r_eVoicePref",
            0,
            NetValue::Struct(vec![NetStructFieldValue {
                name: "A".to_string(),
                values: vec![NetValue::Int(FERNANDO_VOICE_PREF_ID)],
            }]),
        )?);
        items.push(prop_item(
            pawn_cache,
            "r_fIntroOffset",
            0,
            NetValue::Float(0.0),
        )?);

        Ok(())
    }

    fn encode_archway_fernando_open_bunch(
        &mut self,
        schemas: &ActorReplicationSchemas,
    ) -> Result<Bunch> {
        let pawn_cache = &schemas.pawn_fernando;
        let pawn = &self.archway_pawn;
        let mut items = Vec::with_capacity(40);
        Self::push_fernando_common_props(
            pawn_cache,
            pawn,
            ARCHWAY_FERNANDO_PAWN_ID,
            28.0,
            &mut items,
        )?;

        let bunch_data = ActorBunch {
            open_header: Some(ActorOpenHeader {
                object_ref: ObjectRef::Static(schemas.archetypes.tg_pawn_fernando),
                location: Some([pawn.location.x, pawn.location.y, pawn.location.z]),
                rotation: None,
                net_player_index: None,
            }),
            items,
        };
        let seq = self.next_pawn_seq();
        ActorBunchCodec::encode_to_bunch(
            PLAYER_PAWN_CHANNEL_INDEX,
            seq,
            true,
            pawn_cache,
            &bunch_data,
        )
        .map_err(Into::into)
    }

    fn encode_playable_fernando_open_bunch(
        &mut self,
        schemas: &ActorReplicationSchemas,
    ) -> Result<Bunch> {
        let pawn_cache = &schemas.pawn_fernando;
        let pawn = &self.pawn;
        let mut items = Vec::with_capacity(48);
        items.push(prop_item(
            pawn_cache,
            "bCollideActors",
            0,
            NetValue::Bool(true),
        )?);
        items.push(prop_item(
            pawn_cache,
            "bCollideWorld",
            0,
            NetValue::Bool(true),
        )?);
        items.push(prop_item(pawn_cache, "bNetOwner", 0, NetValue::Bool(true))?);
        items.push(prop_item(
            pawn_cache,
            "Role",
            0,
            NetValue::Enum(ROLE_AUTONOMOUS_PROXY),
        )?);
        items.push(prop_item(
            pawn_cache,
            "Owner",
            0,
            NetValue::Object(ObjectRef::DynamicChannel(PLAYER_CONTROLLER_CHANNEL_INDEX)),
        )?);
        items.push(prop_item(
            pawn_cache,
            "Controller",
            0,
            NetValue::Object(ObjectRef::DynamicChannel(PLAYER_CONTROLLER_CHANNEL_INDEX)),
        )?);
        Self::push_fernando_common_props(
            pawn_cache,
            pawn,
            PLAYER_FERNANDO_PAWN_ID,
            self.ultimate_charge as f32,
            &mut items,
        )?;
        self.is_in_item_shop =
            is_in_shooting_range_item_shop([pawn.location.x, pawn.location.y, pawn.location.z]);
        items.push(prop_item(
            pawn_cache,
            "r_bIsInItemShop",
            0,
            NetValue::Bool(self.is_in_item_shop),
        )?);
        items.push(prop_item(
            pawn_cache,
            "r_eDesiredInHand",
            0,
            NetValue::Enum(EQP_AUTO),
        )?);
        items.push(prop_item(
            pawn_cache,
            "r_nInHandMaxAmmo",
            0,
            NetValue::Int(FLAME_LANCE_MAX_AMMO),
        )?);
        items.push(prop_item(
            pawn_cache,
            "r_nInHandCurrentAmmo",
            0,
            NetValue::Int(self.flame_lance_ammo),
        )?);

        let bunch_data = ActorBunch {
            open_header: Some(ActorOpenHeader {
                object_ref: ObjectRef::Static(schemas.archetypes.tg_pawn_fernando),
                location: Some([pawn.location.x, pawn.location.y, pawn.location.z]),
                rotation: None,
                net_player_index: None,
            }),
            items,
        };
        let seq = self.next_playable_pawn_seq();
        ActorBunchCodec::encode_to_bunch(
            PLAYABLE_PAWN_CHANNEL_INDEX,
            seq,
            true,
            pawn_cache,
            &bunch_data,
        )
        .map_err(Into::into)
    }

    fn encode_effect_manager_open_bunch(
        &mut self,
        schemas: &ActorReplicationSchemas,
        em_channel: u32,
        owner_pawn_channel: u32,
        is_archway: bool,
    ) -> Result<Bunch> {
        let em_cache = &schemas.effect_manager;
        let bunch_data = ActorBunch {
            open_header: Some(ActorOpenHeader {
                object_ref: ObjectRef::Static(schemas.archetypes.tg_effect_manager),
                location: Some([0.0, 0.0, 0.0]),
                rotation: None,
                net_player_index: None,
            }),
            items: vec![
                prop_item(
                    em_cache,
                    "Instigator",
                    0,
                    NetValue::Object(ObjectRef::DynamicChannel(owner_pawn_channel)),
                )?,
                prop_item(
                    em_cache,
                    "r_Owner",
                    0,
                    NetValue::Object(ObjectRef::DynamicChannel(owner_pawn_channel)),
                )?,
                prop_item(em_cache, "r_bRelevancyNotify", 0, NetValue::Bool(true))?,
            ],
        };
        let seq = if is_archway {
            self.next_effect_manager_seq()
        } else {
            self.next_playable_effect_manager_seq()
        };
        ActorBunchCodec::encode_to_bunch(em_channel, seq, true, em_cache, &bunch_data)
            .map_err(Into::into)
    }

    fn encode_bot_pri_open_bunch(&mut self, schemas: &ActorReplicationSchemas) -> Result<Bunch> {
        let pri_cache = &schemas.rep_info_player;
        let hp = self.archway_pawn.health.round() as i32;
        let bot_tf_channel = if self.playable_pawn_mode {
            ENEMY_TASK_FORCE_CHANNEL_INDEX
        } else {
            TASK_FORCE_CHANNEL_INDEX
        };
        let bunch_data = ActorBunch {
            open_header: Some(ActorOpenHeader {
                object_ref: ObjectRef::Static(schemas.archetypes.tg_rep_info_player),
                location: Some([0.0, 0.0, 0.0]),
                rotation: None,
                net_player_index: None,
            }),
            items: vec![
                prop_item(
                    pri_cache,
                    "PlayerName",
                    0,
                    NetValue::Str("Fernando".to_string()),
                )?,
                prop_item(pri_cache, "bBot", 0, NetValue::Bool(true))?,
                prop_item(
                    pri_cache,
                    "Team",
                    0,
                    NetValue::Object(ObjectRef::DynamicChannel(bot_tf_channel)),
                )?,
                prop_item(
                    pri_cache,
                    "r_TaskForce",
                    0,
                    NetValue::Object(ObjectRef::DynamicChannel(bot_tf_channel)),
                )?,
                prop_item(pri_cache, "r_nHealthMaximum", 0, NetValue::Int(hp))?,
                prop_item(
                    pri_cache,
                    "r_nPacingType",
                    0,
                    NetValue::Int(ARCHWAY_FERNANDO_PACING_TYPE),
                )?,
                prop_item(pri_cache, "r_nPowerMaximum", 0, NetValue::Int(100))?,
                prop_item(pri_cache, "r_nPowerCurrent", 0, NetValue::Int(100))?,
                prop_item(pri_cache, "r_nLaneId", 0, NetValue::Int(-1))?,
                prop_item(
                    pri_cache,
                    "r_PawnOwner",
                    0,
                    NetValue::Object(ObjectRef::DynamicChannel(PLAYER_PAWN_CHANNEL_INDEX)),
                )?,
                prop_item(pri_cache, "r_nHealthCurrent", 0, NetValue::Int(hp))?,
                prop_item(
                    pri_cache,
                    "r_nProfileId",
                    0,
                    NetValue::Int(ARCHWAY_FERNANDO_PROFILE_ID),
                )?,
                prop_item(
                    pri_cache,
                    "r_nSkinId",
                    0,
                    NetValue::Int(ARCHWAY_FERNANDO_SKIN_ID),
                )?,
                prop_item(
                    pri_cache,
                    "r_eVoicePref",
                    0,
                    NetValue::Struct(vec![NetStructFieldValue {
                        name: "A".to_string(),
                        values: vec![NetValue::Int(FERNANDO_VOICE_PREF_ID)],
                    }]),
                )?,
                prop_item(
                    pri_cache,
                    "r_nWeaponSkinId",
                    0,
                    NetValue::Int(ARCHWAY_FERNANDO_WEAPON_SKIN_ID),
                )?,
                prop_item(
                    pri_cache,
                    "r_nPawnId",
                    0,
                    NetValue::Int(ARCHWAY_FERNANDO_PAWN_ID),
                )?,
                prop_item(pri_cache, "r_nUltimateCharge", 0, NetValue::Int(28))?,
                prop_item(
                    pri_cache,
                    "r_nRequiredUltimateCharge",
                    0,
                    NetValue::Int(100),
                )?,
                prop_item(pri_cache, "r_nVisibilityMask", 0, NetValue::Byte(1))?,
                prop_item(pri_cache, "r_bForceNotBot", 0, NetValue::Bool(true))?,
                prop_item(pri_cache, "r_eDeployableOverlayIcon", 0, NetValue::Enum(0))?,
                prop_item(
                    pri_cache,
                    "r_Scores",
                    12,
                    NetValue::Int(DEFAULT_PLAYER_CREDITS),
                )?,
                prop_item(
                    pri_cache,
                    "r_nCredits",
                    0,
                    NetValue::Int(DEFAULT_PLAYER_CREDITS),
                )?,
                prop_item(
                    pri_cache,
                    "r_nEarnedCredits",
                    0,
                    NetValue::Int(DEFAULT_PLAYER_CREDITS),
                )?,
            ],
        };
        let seq = self.next_bot_pri_seq();
        ActorBunchCodec::encode_to_bunch(BOT_PRI_CHANNEL_INDEX, seq, true, pri_cache, &bunch_data)
            .map_err(Into::into)
    }

    fn encode_local_pri_open_bunch(&mut self, schemas: &ActorReplicationSchemas) -> Result<Bunch> {
        let pri_cache = &schemas.rep_info_player;
        let is_spec = !self.playable_pawn_mode;
        let mut items = vec![
            prop_item(
                pri_cache,
                "PlayerName",
                0,
                NetValue::Str(self.player_name.clone()),
            )?,
            prop_item(pri_cache, "bIsSpectator", 0, NetValue::Bool(is_spec))?,
            prop_item(pri_cache, "bOnlySpectator", 0, NetValue::Bool(is_spec))?,
            prop_item(pri_cache, "bOutOfLives", 0, NetValue::Bool(is_spec))?,
            prop_item(pri_cache, "StartTime", 0, NetValue::Int(DEFAULT_START_TIME))?,
            prop_item(
                pri_cache,
                "ConsoleUniqueId",
                0,
                NetValue::UniqueNetId(self.client_unique_id.to_le_bytes()),
            )?,
            prop_item(pri_cache, "PlayerID", 0, NetValue::Int(self.player_id))?,
            prop_item(pri_cache, "r_nCredits", 0, NetValue::Int(self.credits))?,
            prop_item(
                pri_cache,
                "r_nEarnedCredits",
                0,
                NetValue::Int(self.credits),
            )?,
        ];

        if self.playable_pawn_mode {
            let hp = self.pawn.health.round() as i32;
            items.extend([
                prop_item(
                    pri_cache,
                    "Team",
                    0,
                    NetValue::Object(ObjectRef::DynamicChannel(TASK_FORCE_CHANNEL_INDEX)),
                )?,
                prop_item(
                    pri_cache,
                    "r_TaskForce",
                    0,
                    NetValue::Object(ObjectRef::DynamicChannel(TASK_FORCE_CHANNEL_INDEX)),
                )?,
                prop_item(
                    pri_cache,
                    "r_PawnOwner",
                    0,
                    NetValue::Object(ObjectRef::DynamicChannel(PLAYABLE_PAWN_CHANNEL_INDEX)),
                )?,
                prop_item(
                    pri_cache,
                    "r_nControlledPawnId",
                    0,
                    NetValue::Int(PLAYER_FERNANDO_PAWN_ID),
                )?,
                prop_item(
                    pri_cache,
                    "r_nPawnId",
                    0,
                    NetValue::Int(PLAYER_FERNANDO_PAWN_ID),
                )?,
                prop_item(
                    pri_cache,
                    "r_nProfileId",
                    0,
                    NetValue::Int(ARCHWAY_FERNANDO_PROFILE_ID),
                )?,
                prop_item(
                    pri_cache,
                    "r_nSkinId",
                    0,
                    NetValue::Int(ARCHWAY_FERNANDO_SKIN_ID),
                )?,
                prop_item(
                    pri_cache,
                    "r_nWeaponSkinId",
                    0,
                    NetValue::Int(ARCHWAY_FERNANDO_WEAPON_SKIN_ID),
                )?,
                prop_item(pri_cache, "r_nHealthMaximum", 0, NetValue::Int(hp))?,
                prop_item(pri_cache, "r_nHealthCurrent", 0, NetValue::Int(hp))?,
                prop_item(pri_cache, "r_nPowerMaximum", 0, NetValue::Int(100))?,
                prop_item(pri_cache, "r_nPowerCurrent", 0, NetValue::Int(100))?,
                prop_item(
                    pri_cache,
                    "r_nRequiredUltimateCharge",
                    0,
                    NetValue::Int(self.required_ultimate_charge),
                )?,
                prop_item(
                    pri_cache,
                    "r_nUltimateCharge",
                    0,
                    NetValue::Int(self.ultimate_charge),
                )?,
                prop_item(pri_cache, "r_fUltReadyInSecs", 0, NetValue::Float(0.0))?,
                prop_item(
                    pri_cache,
                    "r_bUltimateIsReady",
                    0,
                    NetValue::Bool(self.ultimate_charge >= self.required_ultimate_charge),
                )?,
                prop_item(
                    pri_cache,
                    "r_nPacingType",
                    0,
                    NetValue::Int(ARCHWAY_FERNANDO_PACING_TYPE),
                )?,
                prop_item(
                    pri_cache,
                    "r_eVoicePref",
                    0,
                    NetValue::Struct(vec![NetStructFieldValue {
                        name: "A".to_string(),
                        values: vec![NetValue::Int(FERNANDO_VOICE_PREF_ID)],
                    }]),
                )?,
                prop_item(pri_cache, "r_nVisibilityMask", 0, NetValue::Byte(1))?,
            ]);
        }

        let bunch_data = ActorBunch {
            open_header: Some(ActorOpenHeader {
                object_ref: ObjectRef::Static(schemas.archetypes.tg_rep_info_player),
                location: Some([0.0, 0.0, 0.0]),
                rotation: None,
                net_player_index: None,
            }),
            items,
        };
        let seq = self.next_pri_seq();
        ActorBunchCodec::encode_to_bunch(PRI_CHANNEL_INDEX, seq, true, pri_cache, &bunch_data)
            .map_err(Into::into)
    }

    fn encode_gri_open_bunch(&mut self, schemas: &ActorReplicationSchemas) -> Result<Bunch> {
        let gri_cache = &schemas.rep_info_game;
        let bunch_data = ActorBunch {
            open_header: Some(ActorOpenHeader {
                object_ref: ObjectRef::Static(schemas.archetypes.tg_rep_info_game),
                location: Some([0.0, 0.0, 0.0]),
                rotation: None,
                net_player_index: None,
            }),
            items: vec![
                prop_item(
                    gri_cache,
                    "bMatchHasBegun",
                    0,
                    NetValue::Bool(self.match_has_begun),
                )?,
                prop_item(
                    gri_cache,
                    "GameClass",
                    0,
                    NetValue::Object(ObjectRef::Static(schemas.archetypes.tg_game_paladins)),
                )?,
                prop_item(
                    gri_cache,
                    "ElapsedTime",
                    0,
                    NetValue::Int(DEFAULT_START_TIME),
                )?,
                prop_item(
                    gri_cache,
                    "r_fPlayerViewDistance",
                    0,
                    NetValue::Float(DEFAULT_PLAYER_VIEW_DISTANCE),
                )?,
                prop_item(
                    gri_cache,
                    "r_fMissionTime",
                    0,
                    NetValue::Float(if self.playable_pawn_mode { 14400.0 } else { 90.0 }),
                )?,
                prop_item(
                    gri_cache,
                    "r_nMissionTimerStateChange",
                    0,
                    NetValue::Int(if self.playable_pawn_mode { 7 } else { 1 }),
                )?,
                prop_item(
                    gri_cache,
                    "r_fMissionRemainingTime",
                    0,
                    NetValue::Float(if self.playable_pawn_mode { 14400.0 } else { 90.0 }),
                )?,
                prop_item(gri_cache, "r_bEnableHeadshots", 0, NetValue::Bool(true))?,
                prop_item(
                    gri_cache,
                    "r_bAllowWeaponLagPrediction",
                    0,
                    NetValue::Bool(true),
                )?,
                prop_item(
                    gri_cache,
                    "r_bDisablePlayerMovement",
                    0,
                    NetValue::Bool(!self.playable_pawn_mode),
                )?,
                prop_item(
                    gri_cache,
                    "r_eGameTimerState",
                    0,
                    NetValue::Enum(if self.playable_pawn_mode { 3 } else { 1 }),
                )?,
                prop_item(gri_cache, "r_nMissionTimerState", 0, NetValue::Enum(1))?,
                prop_item(gri_cache, "r_eTalentsEnabled", 0, NetValue::Enum(2))?,
                prop_item(gri_cache, "r_GameType", 0, NetValue::Enum(self.game_type))?,
                prop_item(
                    gri_cache,
                    "r_bLoadoutSelectionEnabled",
                    0,
                    NetValue::Bool(true),
                )?,
                prop_item(
                    gri_cache,
                    "r_bCanPurchaseMasterRiding",
                    0,
                    NetValue::Bool(true),
                )?,
                prop_item(
                    gri_cache,
                    "r_bAllowPlayerMountingAlways",
                    0,
                    NetValue::Bool(self.playable_pawn_mode),
                )?,
                prop_item(
                    gri_cache,
                    "r_bIntroPlayed",
                    0,
                    NetValue::Bool(self.playable_pawn_mode),
                )?,
                prop_item(gri_cache, "r_bCanSpoolUlt", 0, NetValue::Bool(true))?,
                prop_item(gri_cache, "r_bUltimatesLocked", 0, NetValue::Bool(false))?,
                prop_item(
                    gri_cache,
                    "r_bIsMission",
                    0,
                    NetValue::Bool(!self.playable_pawn_mode),
                )?,
                prop_item(
                    gri_cache,
                    "r_nGlobalLoadoutChangeOverride",
                    0,
                    NetValue::Int(if self.playable_pawn_mode { 1 } else { 0 }),
                )?,
                prop_item(
                    gri_cache,
                    "r_nGlobalItemPurchaseOverride",
                    0,
                    NetValue::Int(if self.playable_pawn_mode { 1 } else { 0 }),
                )?,
            ],
        };
        let seq = self.next_gri_seq();
        ActorBunchCodec::encode_to_bunch(GRI_CHANNEL_INDEX, seq, true, gri_cache, &bunch_data)
            .map_err(Into::into)
    }

    fn encode_archway_fernando_pri_bind(
        &mut self,
        schemas: &ActorReplicationSchemas,
    ) -> Result<Bunch> {
        let pawn_cache = &schemas.pawn_fernando;
        let update = ActorBunch {
            open_header: None,
            items: vec![
                prop_item(
                    pawn_cache,
                    "PlayerReplicationInfo",
                    0,
                    NetValue::Object(ObjectRef::DynamicChannel(BOT_PRI_CHANNEL_INDEX)),
                )?,
                prop_item(
                    pawn_cache,
                    "r_EffectManager",
                    0,
                    NetValue::Object(ObjectRef::DynamicChannel(EFFECT_MANAGER_CHANNEL_INDEX)),
                )?,
            ],
        };
        let seq = self.next_pawn_seq();
        ActorBunchCodec::encode_to_bunch(PLAYER_PAWN_CHANNEL_INDEX, seq, true, pawn_cache, &update)
            .map_err(Into::into)
    }

    fn encode_playable_fernando_pri_bind(
        &mut self,
        schemas: &ActorReplicationSchemas,
    ) -> Result<Bunch> {
        let pawn_cache = &schemas.pawn_fernando;
        let update = ActorBunch {
            open_header: None,
            items: vec![
                prop_item(
                    pawn_cache,
                    "PlayerReplicationInfo",
                    0,
                    NetValue::Object(ObjectRef::DynamicChannel(PRI_CHANNEL_INDEX)),
                )?,
                prop_item(
                    pawn_cache,
                    "r_EffectManager",
                    0,
                    NetValue::Object(ObjectRef::DynamicChannel(
                        PLAYABLE_EFFECT_MANAGER_CHANNEL_INDEX,
                    )),
                )?,
                prop_item(
                    pawn_cache,
                    "InvManager",
                    0,
                    NetValue::Object(ObjectRef::DynamicChannel(INVENTORY_MANAGER_CHANNEL_INDEX)),
                )?,
                rpc_item(
                    pawn_cache,
                    "ClientSetActiveWeapon",
                    vec![rpc_param(
                        "NewWeapon",
                        Some(vec![NetValue::Object(ObjectRef::DynamicChannel(
                            FLAME_LANCE_CHANNEL_INDEX,
                        ))]),
                    )],
                )?,
            ],
        };
        let seq = self.next_playable_pawn_seq();
        ActorBunchCodec::encode_to_bunch(
            PLAYABLE_PAWN_CHANNEL_INDEX,
            seq,
            true,
            pawn_cache,
            &update,
        )
        .map_err(Into::into)
    }

    fn encode_inventory_manager_open_bunch(
        &mut self,
        schemas: &ActorReplicationSchemas,
    ) -> Result<Bunch> {
        let inv_cache = &schemas.inventory_manager;
        let bunch_data = ActorBunch {
            open_header: Some(ActorOpenHeader {
                object_ref: ObjectRef::Static(schemas.archetypes.tg_inventory_manager_player),
                location: Some([
                    self.pawn.location.x,
                    self.pawn.location.y,
                    self.pawn.location.z,
                ]),
                rotation: None,
                net_player_index: None,
            }),
            items: vec![
                prop_item(inv_cache, "bNetOwner", 0, NetValue::Bool(true))?,
                prop_item(inv_cache, "bNetRelevant", 0, NetValue::Bool(true))?,
                prop_item(inv_cache, "Role", 0, NetValue::Enum(ROLE_SIMULATED_PROXY))?,
                prop_item(
                    inv_cache,
                    "Instigator",
                    0,
                    NetValue::Object(ObjectRef::DynamicChannel(PLAYABLE_PAWN_CHANNEL_INDEX)),
                )?,
                prop_item(
                    inv_cache,
                    "Owner",
                    0,
                    NetValue::Object(ObjectRef::DynamicChannel(PLAYABLE_PAWN_CHANNEL_INDEX)),
                )?,
                prop_item(inv_cache, "r_ItemCount", 0, NetValue::Int(1))?,
            ],
        };
        let seq = self.next_inventory_manager_seq();
        ActorBunchCodec::encode_to_bunch(
            INVENTORY_MANAGER_CHANNEL_INDEX,
            seq,
            true,
            inv_cache,
            &bunch_data,
        )
        .map_err(Into::into)
    }

    fn encode_inventory_manager_chain_bind(
        &mut self,
        schemas: &ActorReplicationSchemas,
    ) -> Result<Bunch> {
        let inv_cache = &schemas.inventory_manager;
        let update = ActorBunch {
            open_header: None,
            items: vec![prop_item(
                inv_cache,
                "InventoryChain",
                0,
                NetValue::Object(ObjectRef::DynamicChannel(FLAME_LANCE_CHANNEL_INDEX)),
            )?],
        };
        let seq = self.next_inventory_manager_seq();
        ActorBunchCodec::encode_to_bunch(
            INVENTORY_MANAGER_CHANNEL_INDEX,
            seq,
            true,
            inv_cache,
            &update,
        )
        .map_err(Into::into)
    }

    fn encode_device_open_bunch(
        &mut self,
        schemas: &ActorReplicationSchemas,
        spec: &FernandoDeviceSpec,
    ) -> Result<Bunch> {
        let dev_cache = schemas.for_device_archetype(spec.archetype);
        let archetype_ref = schemas.archetypes.device_archetype(spec.archetype);
        let mut items = vec![
            prop_item(dev_cache, "bNetOwner", 0, NetValue::Bool(true))?,
            prop_item(dev_cache, "bNetRelevant", 0, NetValue::Bool(true))?,
            prop_item(dev_cache, "Role", 0, NetValue::Enum(ROLE_SIMULATED_PROXY))?,
            prop_item(
                dev_cache,
                "Instigator",
                0,
                NetValue::Object(ObjectRef::DynamicChannel(PLAYABLE_PAWN_CHANNEL_INDEX)),
            )?,
            prop_item(
                dev_cache,
                "Owner",
                0,
                NetValue::Object(ObjectRef::DynamicChannel(PLAYABLE_PAWN_CHANNEL_INDEX)),
            )?,
            prop_item(
                dev_cache,
                "InvManager",
                0,
                NetValue::Object(ObjectRef::DynamicChannel(INVENTORY_MANAGER_CHANNEL_INDEX)),
            )?,
            prop_item(dev_cache, "r_nDeviceLevel", 0, NetValue::Int(0))?,
            prop_item(
                dev_cache,
                "r_nRecoilSeed",
                0,
                NetValue::Int(spec.recoil_seed),
            )?,
        ];
        if spec.is_flame_lance {
            items.push(prop_item(
                dev_cache,
                "r_nMaxAmmoClipCount",
                0,
                NetValue::Int(FLAME_LANCE_MAX_AMMO),
            )?);
            items.push(prop_item(
                dev_cache,
                "r_nAmmoClipCount",
                0,
                NetValue::Int(self.flame_lance_ammo),
            )?);
        }
        items.push(prop_item(
            dev_cache,
            "r_nInventoryId",
            0,
            NetValue::Int(spec.inventory_id),
        )?);
        if spec.is_ability {
            items.push(prop_item(
                dev_cache,
                "r_nPointsAllocated",
                0,
                NetValue::Int(1),
            )?);
        }
        items.push(prop_item(
            dev_cache,
            "r_eEquippedAt",
            0,
            NetValue::Enum(spec.equipped_at),
        )?);
        items.push(prop_item(
            dev_cache,
            "r_nInstanceCount",
            0,
            NetValue::Int(1),
        )?);
        items.push(prop_item(
            dev_cache,
            "r_nDeviceInstanceId",
            0,
            NetValue::Int(spec.device_instance_id),
        )?);
        items.push(prop_item(
            dev_cache,
            "r_nDeviceId",
            0,
            NetValue::Int(spec.device_id),
        )?);
        items.push(rpc_item(
            dev_cache,
            "ClientInterrupt",
            vec![rpc_param(
                "bServerFireFailed",
                Some(vec![NetValue::Bool(false)]),
            )],
        )?);

        let bunch_data = ActorBunch {
            open_header: Some(ActorOpenHeader {
                object_ref: ObjectRef::Static(archetype_ref),
                location: Some([
                    self.pawn.location.x,
                    self.pawn.location.y,
                    self.pawn.location.z,
                ]),
                rotation: None,
                net_player_index: None,
            }),
            items,
        };
        let seq = self.next_device_seq(spec.ch_index);
        ActorBunchCodec::encode_to_bunch(spec.ch_index, seq, true, dev_cache, &bunch_data)
            .map_err(Into::into)
    }

    fn encode_pc_pri_and_timestamp_bunch(
        &mut self,
        schemas: &ActorReplicationSchemas,
    ) -> Result<Bunch> {
        let pc_cache = &schemas.player_controller;
        let ts = self.current_server_timestamp();
        self.server_timestamp_secs = ts;
        let mut items = vec![
            prop_item(
                pc_cache,
                "PlayerReplicationInfo",
                0,
                NetValue::Object(ObjectRef::DynamicChannel(PRI_CHANNEL_INDEX)),
            )?,
            prop_item(pc_cache, "r_fServerTimeStamp", 0, NetValue::Float(ts))?,
        ];

        if self.playable_pawn_mode {
            items.push(prop_item(
                pc_cache,
                "Pawn",
                0,
                NetValue::Object(ObjectRef::DynamicChannel(PLAYABLE_PAWN_CHANNEL_INDEX)),
            )?);
            items.push(rpc_item(
                pc_cache,
                "ClientRestart",
                vec![rpc_param(
                    "NewPawn",
                    Some(vec![NetValue::Object(ObjectRef::DynamicChannel(
                        PLAYABLE_PAWN_CHANNEL_INDEX,
                    ))]),
                )],
            )?);
            items.push(rpc_item(
                pc_cache,
                "ClientSetViewTarget",
                vec![
                    rpc_param(
                        "A",
                        Some(vec![NetValue::Object(ObjectRef::DynamicChannel(
                            PLAYABLE_PAWN_CHANNEL_INDEX,
                        ))]),
                    ),
                    rpc_param("TransitionParams", None),
                ],
            )?);
            items.push(rpc_item(
                pc_cache,
                "ClientGotoState",
                vec![
                    rpc_param(
                        "NewState",
                        Some(vec![NetValue::Name(NetName::Hardcoded(
                            STATE_NAME_PLAYER_WALKING,
                        ))]),
                    ),
                    rpc_param("NewLabel", None),
                ],
            )?);
        }

        let update = ActorBunch {
            open_header: None,
            items,
        };
        let seq = self.next_actor_seq();
        ActorBunchCodec::encode_to_bunch(
            PLAYER_CONTROLLER_CHANNEL_INDEX,
            seq,
            true,
            pc_cache,
            &update,
        )
        .map_err(Into::into)
    }

    /// Emits an unreliable `ch=3` `r_fServerTimeStamp` heartbeat bunch when at least
    /// `SERVER_TIMESTAMP_INTERVAL` (~45ms) has elapsed since the previous timestamp update.
    pub fn maybe_server_timestamp_heartbeat(
        &mut self,
        schemas: &ActorReplicationSchemas,
    ) -> Result<Option<Bunch>> {
        if !self.real_channels_opened {
            return Ok(None);
        }
        let now = Instant::now();
        if let Some(last) = self.last_timestamp_sent {
            if now.duration_since(last) < SERVER_TIMESTAMP_INTERVAL {
                return Ok(None);
            }
        }
        self.last_timestamp_sent = Some(now);
        let ts = self.current_server_timestamp();
        self.server_timestamp_secs = ts;
        let pc_cache = &schemas.player_controller;
        let update = ActorBunch {
            open_header: None,
            items: vec![prop_item(
                pc_cache,
                "r_fServerTimeStamp",
                0,
                NetValue::Float(ts),
            )?],
        };
        let bunch = ActorBunchCodec::encode_to_bunch(
            PLAYER_CONTROLLER_CHANNEL_INDEX,
            0,
            false,
            pc_cache,
            &update,
        )?;
        Ok(Some(bunch))
    }

    /// Processes decoded inbound `C->S` actor RPCs/properties on `ch=3` (`TgPlayerController`),
    /// `ch=5` (playable `TgPawn_Fernando`), and `ch=80` (`TgRepInfo_Player`), returning any
    /// server-authoritative reply bunches (e.g., `ClientAckGoodMove` / `ShortClientAdjustPosition`).
    pub fn process_inbound_actor_bunch(
        &mut self,
        ch_index: u32,
        decoded: &ActorBunch,
        schemas: &ActorReplicationSchemas,
        world: &WorldCollisionScene,
    ) -> Result<Vec<Bunch>> {
        let mut replies = Vec::new();
        for item in &decoded.items {
            match item {
                ReplicatedItem::Rpc { name, params, .. } => {
                    replies.extend(self.apply_inbound_rpc(ch_index, name, params, schemas, world)?);
                }
                ReplicatedItem::Property {
                    name,
                    array_index,
                    value,
                    ..
                } => {
                    tracing::debug!(
                        "Inbound C->S property ch={} {}[{}]={:?}",
                        ch_index,
                        name,
                        array_index,
                        value
                    );
                }
            }
        }
        Ok(replies)
    }

    /// Applies decoded inbound `C->S` actor RPCs/properties without generating reply bunches.
    pub fn apply_inbound_actor_bunch(&mut self, ch_index: u32, decoded: &ActorBunch) {
        let schemas = ActorReplicationSchemas::hermetic();
        let world = WorldCollisionScene::hermetic();
        let _ = self.process_inbound_actor_bunch(ch_index, decoded, &schemas, &world);
    }

    fn apply_inbound_rpc(
        &mut self,
        ch_index: u32,
        name: &str,
        params: &[RpcParamValue],
        schemas: &ActorReplicationSchemas,
        world: &WorldCollisionScene,
    ) -> Result<Vec<Bunch>> {
        match (ch_index, name) {
            (PLAYER_CONTROLLER_CHANNEL_INDEX, "ServerSetSpectatorLocation") => {
                if let Some(NetValue::Vector(loc)) = find_rpc_param(params, "NewLoc") {
                    self.spectator_location = Some(*loc);
                    self.controller_location = Vector3::new(loc[0], loc[1], loc[2]);
                }
            }
            (PLAYER_CONTROLLER_CHANNEL_INDEX, "ServerUpdateCamera") => {
                if let Some(NetValue::Vector(cam_loc)) = find_rpc_param(params, "CamLoc") {
                    self.camera_location = Some(*cam_loc);
                }
                if let Some(NetValue::Int(py)) = find_rpc_param(params, "CamPitchAndYaw") {
                    self.camera_pitch_yaw = Some(*py);
                }
            }
            (PLAYER_CONTROLLER_CHANNEL_INDEX, "ServerViewSelf") => {
                tracing::debug!("C->S ch=3 ServerViewSelf: {:?}", params);
            }
            (PLAYER_CONTROLLER_CHANNEL_INDEX, "ServerUpdateLevelVisibility") => {
                let pkg = match find_rpc_param(params, "PackageName") {
                    Some(NetValue::Name(NetName::Dynamic { name, .. })) => Some(name.clone()),
                    Some(NetValue::Name(NetName::Hardcoded(idx))) => Some(format!("Hard_{idx}")),
                    _ => None,
                };
                let visible = matches!(
                    find_rpc_param(params, "bIsVisible"),
                    Some(NetValue::Bool(true))
                );
                if let Some(pkg_name) = pkg {
                    self.visible_sublevels.insert(pkg_name, visible);
                }
            }
            (PLAYER_CONTROLLER_CHANNEL_INDEX, "ServerSetToggleZoom") => {
                if let Some(NetValue::Bool(b)) = find_rpc_param(params, "bToggleZoom") {
                    self.toggle_zoom = *b;
                }
            }
            (PLAYER_CONTROLLER_CHANNEL_INDEX, "ServerUpdatePing") => {
                if let Some(NetValue::Int(ping)) = find_rpc_param(params, "NewPing") {
                    self.client_ping = *ping;
                }
            }
            (PLAYER_CONTROLLER_CHANNEL_INDEX, "ServerSetZoomFactor") => {
                if let Some(NetValue::Float(zoom)) = find_rpc_param(params, "fZoom") {
                    self.zoom_factor = *zoom;
                }
            }
            (PLAYER_CONTROLLER_CHANNEL_INDEX, "ServerToggleAFK") => {
                if let Some(NetValue::Bool(b)) = find_rpc_param(params, "bEnabled") {
                    self.afk_enabled = *b;
                }
            }
            (PLAYER_CONTROLLER_CHANNEL_INDEX, "ServerRequestEquipPassive") => {
                tracing::debug!("C->S ch=3 ServerRequestEquipPassive");
            }
            (PLAYER_CONTROLLER_CHANNEL_INDEX, "ServerSetAutoPurchase") => {
                if let Some(NetValue::Bool(b)) = find_rpc_param(params, "bAutoPurchase") {
                    self.auto_purchase = *b;
                }
            }
            (PLAYER_CONTROLLER_CHANNEL_INDEX, "ServerShortTimeout")
            | (PLAYER_CONTROLLER_CHANNEL_INDEX, "ServerRequestGraphData") => {
                tracing::debug!("C->S ch=3 {}", name);
            }
            (PLAYER_CONTROLLER_CHANNEL_INDEX, "ServerAcknowledgePossession") => {
                if let Some(NetValue::Object(obj_ref)) = find_rpc_param(params, "P") {
                    self.acknowledged_possession = Some(*obj_ref);
                    self.player_possessed = true;
                    tracing::info!("✅ Client acknowledged pawn possession: {:?}", obj_ref);
                    if self.playable_pawn_mode && !self.send_inventory_sent {
                        self.send_inventory_sent = true;
                        tracing::info!(
                            "📦 Emitting NMT_MarshalPackage (0x27) SEND_INVENTORY (12 devices, PAWN_ID={}) post-possession",
                            PLAYER_FERNANDO_PAWN_ID
                        );
                        self.pending_control_messages
                            .push(self.build_send_inventory_control_message());
                    }
                }
            }
            (PLAYER_CONTROLLER_CHANNEL_INDEX, "ServerMove")
            | (PLAYER_CONTROLLER_CHANNEL_INDEX, "DualServerMove") => {
                return self.handle_server_move(params, schemas, world);
            }
            (PLAYER_CONTROLLER_CHANNEL_INDEX, "OldServerMove") => {
                tracing::debug!("C->S ch=3 OldServerMove: {:?}", params);
            }
            (PLAYER_CONTROLLER_CHANNEL_INDEX, "ServerPurchaseItem") => {
                let table_id = match find_rpc_param(params, "nLootTableId") {
                    Some(NetValue::Int(v)) => *v,
                    _ => 0,
                };
                let item_id = match find_rpc_param(params, "nLootTableItemId") {
                    Some(NetValue::Int(v)) => *v,
                    _ => 0,
                };
                let count = match find_rpc_param(params, "nItemCount") {
                    Some(NetValue::Int(v)) => *v,
                    _ => 1,
                };
                return self.handle_purchase_item(table_id, item_id, count, schemas);
            }
            (PLAYER_CONTROLLER_CHANNEL_INDEX, "ServerRequestAddTempItem") => {
                let item_id = match find_rpc_param(params, "nId") {
                    Some(NetValue::Int(v)) => *v,
                    _ => 0,
                };
                let rank = match find_rpc_param(params, "nRank") {
                    Some(NetValue::Int(v)) => *v,
                    _ => 1,
                };
                return self.handle_purchase_item(0, item_id, rank, schemas);
            }
            (PLAYER_CONTROLLER_CHANNEL_INDEX, "ServerRequestPurchaseAllTempItems") => {
                tracing::info!("🛒 C->S ch=3 ServerRequestPurchaseAllTempItems received");
            }
            (MOUNT_CHANNEL_INDEX, "ServerStartFire") => return self.handle_mount_start(schemas),
            (
                MOUNT_CHANNEL_INDEX,
                "ServerStopFire"
                | "OnCanceled"
                | "InterruptFiringServerOnly"
                | "InterruptFiring"
                | "ServerForceStopFire",
            ) => {
                return if self.is_mounted {
                    self.encode_dismount_bunches(schemas)
                } else {
                    Ok(Vec::new())
                };
            }
            (ch, rpc_name) if is_fernando_device_channel(ch) => {
                let mut replies = Vec::new();
                let skip_auto_dismount = ch == 49
                    && (self.immortal_active
                        || self.ultimate_charge < self.required_ultimate_charge);
                if self.is_mounted
                    && !skip_auto_dismount
                    && matches!(ch, 48 | 49 | 50 | 51 | 55)
                    && matches!(
                        rpc_name,
                        "ServerStartFire"
                            | "ServerRestartFireLoop"
                            | "ServerInstantFire"
                            | "ServerInstantFireSingleImpact"
                            | "ServerProjectileFire"
                    )
                {
                    replies.extend(self.encode_dismount_bunches(schemas)?);
                }
                replies.extend(self.handle_device_rpc(ch, rpc_name, params, schemas, world)?);
                return Ok(replies);
            }
            (
                INVENTORY_MANAGER_CHANNEL_INDEX,
                "ServerSetCurrentWeapon" | "ServerSetInventoryDirty" | "ServerTestShowInventory",
            )
            | (PLAYABLE_PAWN_CHANNEL_INDEX, "ServerRequestFiremodeModifications") => {
                tracing::info!("🔫 C->S ch={} {}: {:?}", ch_index, name, params);
            }
            (PRI_CHANNEL_INDEX, "ServerUpdateRemoteUserData") => {
                self.remote_user_data_updates = self.remote_user_data_updates.saturating_add(1);
                tracing::debug!(
                    "C->S ch=80 ServerUpdateRemoteUserData (count={})",
                    self.remote_user_data_updates
                );
            }
            (PRI_CHANNEL_INDEX, "ServerFinalizeRemoteUserData") => {
                self.remote_user_data_finalized = true;
                tracing::debug!("C->S ch=80 ServerFinalizeRemoteUserData: {:?}", params);
            }
            _ => {
                tracing::debug!("C->S ch={} unhandled RPC {}: {:?}", ch_index, name, params);
            }
        }
        Ok(Vec::new())
    }

    fn handle_server_move(
        &mut self,
        params: &[RpcParamValue],
        schemas: &ActorReplicationSchemas,
        world: &WorldCollisionScene,
    ) -> Result<Vec<Bunch>> {
        let Some(NetValue::Float(timestamp)) = find_rpc_param(params, "TimeStamp") else {
            return Ok(Vec::new());
        };
        let Some(NetValue::Vector(client_loc)) = find_rpc_param(params, "ClientLoc") else {
            return Ok(Vec::new());
        };
        let accel = match find_rpc_param(params, "InAccel") {
            Some(NetValue::Vector(a)) => *a,
            _ => [0.0, 0.0, 0.0],
        };
        let view = match find_rpc_param(params, "View") {
            Some(NetValue::Int(v)) => *v,
            _ => 0,
        };

        let dt = self
            .last_move_timestamp
            .map(|prev| (*timestamp - prev).clamp(0.001, 0.25))
            .unwrap_or(0.016);
        self.last_move_timestamp = Some(*timestamp);
        self.server_moves_received = self.server_moves_received.saturating_add(1);

        let prev_loc = [
            self.pawn.location.x,
            self.pawn.location.y,
            self.pawn.location.z,
        ];
        let res = world.resolve_player_move(prev_loc, *client_loc, accel, dt);

        self.pawn.location = Vector3::new(
            res.accepted_location[0],
            res.accepted_location[1],
            res.accepted_location[2],
        );
        self.pawn.velocity = Vector3::new(res.velocity[0], res.velocity[1], res.velocity[2]);
        let pitch = ((view as u32 >> 16) & 0xFFFF) as i32;
        let yaw = ((view as u32) & 0xFFFF) as i32;
        self.pawn.rotation = Rotator::new(pitch, yaw, 0);
        self.controller_location = self.pawn.location;

        if self.server_moves_received == 1 {
            tracing::info!(
                "🏃 First live C->S ServerMove received: ts={:.3} client_loc={:?} accepted={:?} corr={}",
                timestamp,
                client_loc,
                res.accepted_location,
                res.needs_correction
            );
            if self.playable_pawn_mode && !self.send_inventory_refreshed {
                self.send_inventory_refreshed = true;
                tracing::info!(
                    "📦 Refreshing NMT_MarshalPackage (0x27) SEND_INVENTORY on first ServerMove for UIHudSkills"
                );
                self.pending_control_messages
                    .push(self.build_send_inventory_control_message());
            }
        } else {
            tracing::debug!(
                "C->S ServerMove #{}: ts={:.3} accepted={:?} phys={} corr={}",
                self.server_moves_received,
                timestamp,
                res.accepted_location,
                res.physics,
                res.needs_correction
            );
        }

        let pc_cache = &schemas.player_controller;
        let reply_item = if res.needs_correction {
            self.server_move_corrections = self.server_move_corrections.saturating_add(1);
            rpc_item(
                pc_cache,
                "ShortClientAdjustPosition",
                vec![
                    rpc_param("TimeStamp", Some(vec![NetValue::Float(*timestamp)])),
                    rpc_param(
                        "NewState",
                        Some(vec![NetValue::Name(NetName::Hardcoded(
                            STATE_NAME_PLAYER_WALKING,
                        ))]),
                    ),
                    rpc_param("newPhysics", Some(vec![NetValue::Enum(res.physics)])),
                    rpc_param(
                        "NewLocX",
                        Some(vec![NetValue::Float(res.accepted_location[0])]),
                    ),
                    rpc_param(
                        "NewLocY",
                        Some(vec![NetValue::Float(res.accepted_location[1])]),
                    ),
                    rpc_param(
                        "NewLocZ",
                        Some(vec![NetValue::Float(res.accepted_location[2])]),
                    ),
                    rpc_param("NewBase", None),
                ],
            )?
        } else {
            rpc_item(
                pc_cache,
                "ClientAckGoodMove",
                vec![rpc_param(
                    "TimeStamp",
                    Some(vec![NetValue::Float(*timestamp)]),
                )],
            )?
        };

        let bunch = ActorBunchCodec::encode_to_bunch(
            PLAYER_CONTROLLER_CHANNEL_INDEX,
            0,
            false,
            pc_cache,
            &ActorBunch {
                open_header: None,
                items: vec![reply_item],
            },
        )?;
        let mut out = vec![bunch];
        let now_in_shop = is_in_shooting_range_item_shop(res.accepted_location);
        if self.playable_pawn_mode && now_in_shop != self.is_in_item_shop {
            self.is_in_item_shop = now_in_shop;
            let pawn_cache = &schemas.pawn_fernando;
            let pawn_seq = self.next_playable_pawn_seq();
            out.push(ActorBunchCodec::encode_to_bunch(
                PLAYABLE_PAWN_CHANNEL_INDEX,
                pawn_seq,
                true,
                pawn_cache,
                &ActorBunch {
                    open_header: None,
                    items: vec![prop_item(
                        pawn_cache,
                        "r_bIsInItemShop",
                        0,
                        NetValue::Bool(now_in_shop),
                    )?],
                },
            )?);
        }
        Ok(out)
    }

    fn push_bounded_req_id(queue: &mut VecDeque<i32>, id: i32) {
        if queue.len() >= 32 {
            queue.pop_front();
        }
        queue.push_back(id);
    }

    fn archway_target_hitbox(&self) -> TargetHitbox {
        const PAWN_RADIUS_UU: f32 = 45.0;
        const PAWN_HEIGHT_UU: f32 = 180.0;
        let target_base = [
            self.archway_pawn.location.x,
            self.archway_pawn.location.y,
            self.archway_pawn.location.z - PAWN_HEIGHT_UU * 0.5,
        ];
        TargetHitbox::new_normalized(
            ChampionId::Fernando,
            CylinderHitbox::new(target_base, PAWN_RADIUS_UU, PAWN_HEIGHT_UU),
            HeadHitbox::new(
                [
                    self.archway_pawn.location.x,
                    self.archway_pawn.location.y,
                    self.archway_pawn.location.z + PAWN_HEIGHT_UU * 0.35,
                ],
                22.0,
            ),
        )
    }

    /// Applies combat damage to the archway Fernando (`ch=4`, `ch=61`), emitting both `Health`
    /// and `r_CurrentPropValues[19]` on `ch=4`, `r_nHealthCurrent` on `ch=61`, and queueing a
    /// `COMBAT_MESSAGE` `CMarshal` packet on Channel 0.
    pub fn apply_archway_combat_damage(
        &mut self,
        schemas: &ActorReplicationSchemas,
        damage: f32,
        device_id: u32,
    ) -> Result<Vec<Bunch>> {
        if damage <= 0.0 {
            return Ok(Vec::new());
        }
        self.archway_damage_dealt += damage;
        let raw_next = self.archway_pawn.health - damage;
        if raw_next <= 0.0 {
            self.archway_pawn.health = self.archway_pawn.max_health;
            self.flame_lance_burn_until_secs = None;
            self.flame_lance_next_burn_tick_secs = None;
            tracing::info!(
                "💀 Archway Fernando defeated (total_dmg={:.1}); respawned at {:.0} HP",
                self.archway_damage_dealt,
                self.archway_pawn.health
            );
        } else {
            self.archway_pawn.health = raw_next;
        }
        let new_hp = self.archway_pawn.health.round() as i32;

        let pawn_cache = &schemas.pawn_fernando;
        let ch4_seq = self.next_pawn_seq();
        let ch4_bunch = ActorBunchCodec::encode_to_bunch(
            PLAYER_PAWN_CHANNEL_INDEX,
            ch4_seq,
            true,
            pawn_cache,
            &ActorBunch {
                open_header: None,
                items: vec![
                    prop_item(pawn_cache, "Health", 0, NetValue::Int(new_hp))?,
                    prop_item(
                        pawn_cache,
                        "r_CurrentPropValues",
                        19,
                        NetValue::Float(self.archway_pawn.health),
                    )?,
                ],
            },
        )?;

        let pri_cache = &schemas.rep_info_player;
        let ch61_seq = self.next_bot_pri_seq();
        let ch61_bunch = ActorBunchCodec::encode_to_bunch(
            BOT_PRI_CHANNEL_INDEX,
            ch61_seq,
            true,
            pri_cache,
            &ActorBunch {
                open_header: None,
                items: vec![prop_item(
                    pri_cache,
                    "r_nHealthCurrent",
                    0,
                    NetValue::Int(new_hp),
                )?],
            },
        )?;

        let combat_bytes = encode_combat_message_marshal(&CombatMessagePayload::hit(
            self.pawn.location.x.round() as i16,
            self.pawn.location.y.round() as i16,
            PLAYER_FERNANDO_PAWN_ID as i16,
            ARCHWAY_FERNANDO_PAWN_ID as i16,
            damage.round() as i16,
            device_id,
        ));
        self.pending_control_messages
            .push(ControlMessage::MarshalPackage {
                total_size: Some(combat_bytes.len() as u32),
                chunk: combat_bytes,
            });

        let mut replies = vec![ch4_bunch, ch61_bunch];
        if !self.immortal_active && self.ultimate_charge < self.required_ultimate_charge {
            self.ult_damage_accum += damage;
            let gained = (self.ult_damage_accum / 100.0).floor() as i32;
            if gained > 0 {
                self.ult_damage_accum -= (gained as f32) * 100.0;
                let old_ult = self.ultimate_charge;
                self.ultimate_charge =
                    (self.ultimate_charge + gained).min(self.required_ultimate_charge);
                if self.ultimate_charge >= self.required_ultimate_charge {
                    self.ult_damage_accum = 0.0;
                }
                if self.ultimate_charge != old_ult {
                    replies.push(self.encode_local_pri_ult_charge_bunch(schemas)?);
                    replies.push(self.encode_local_pawn_power_pool_bunch(schemas)?);
                }
            }
        }

        Ok(replies)
    }

    fn encode_local_pri_ult_charge_bunch(
        &mut self,
        schemas: &ActorReplicationSchemas,
    ) -> Result<Bunch> {
        let pri_cache = &schemas.rep_info_player;
        let seq = self.next_pri_seq();
        ActorBunchCodec::encode_to_bunch(
            PRI_CHANNEL_INDEX,
            seq,
            true,
            pri_cache,
            &ActorBunch {
                open_header: None,
                items: vec![
                    prop_item(
                        pri_cache,
                        "r_nUltimateCharge",
                        0,
                        NetValue::Int(self.ultimate_charge),
                    )?,
                    prop_item(
                        pri_cache,
                        "r_bUltimateIsReady",
                        0,
                        NetValue::Bool(self.ultimate_charge >= self.required_ultimate_charge),
                    )?,
                ],
            },
        )
        .map_err(Into::into)
    }

    fn encode_local_pawn_power_pool_bunch(
        &mut self,
        schemas: &ActorReplicationSchemas,
    ) -> Result<Bunch> {
        let pawn_cache = &schemas.pawn_fernando;
        let seq = self.next_playable_pawn_seq();
        ActorBunchCodec::encode_to_bunch(
            PLAYABLE_PAWN_CHANNEL_INDEX,
            seq,
            true,
            pawn_cache,
            &ActorBunch {
                open_header: None,
                items: vec![prop_item(
                    pawn_cache,
                    "r_CurrentPropValues",
                    PROP_IDX_POWER_POOL,
                    NetValue::Float(self.ultimate_charge as f32),
                )?],
            },
        )
        .map_err(Into::into)
    }

    fn encode_immortal_end_bunch(&mut self, schemas: &ActorReplicationSchemas) -> Result<Bunch> {
        let pawn_cache = &schemas.pawn_fernando;
        let seq = self.next_playable_pawn_seq();
        ActorBunchCodec::encode_to_bunch(
            PLAYABLE_PAWN_CHANNEL_INDEX,
            seq,
            true,
            pawn_cache,
            &ActorBunch {
                open_header: None,
                items: vec![
                    prop_item(
                        pawn_cache,
                        "GroundSpeed",
                        0,
                        NetValue::Float(FERNANDO_DEFAULT_GROUND_SPEED),
                    )?,
                    prop_item(
                        pawn_cache,
                        "r_ReplicatedDeviceState",
                        FERNANDO_IMMORTAL_DEVICE_SLOT,
                        NetValue::Enum(RDS_INACTIVE),
                    )?,
                    prop_item(pawn_cache, "r_bIsCCImmune", 0, NetValue::Bool(false))?,
                ],
            },
        )
        .map_err(Into::into)
    }

    fn encode_flame_lance_ammo_bunches(
        &mut self,
        schemas: &ActorReplicationSchemas,
    ) -> Result<Vec<Bunch>> {
        let dev_cache = &schemas.device_fernando_inhand;
        let pawn_cache = &schemas.pawn_fernando;
        let dev_seq = self.next_flame_lance_seq();
        let pawn_seq = self.next_playable_pawn_seq();
        Ok(vec![
            ActorBunchCodec::encode_to_bunch(
                FLAME_LANCE_CHANNEL_INDEX,
                dev_seq,
                true,
                dev_cache,
                &ActorBunch {
                    open_header: None,
                    items: vec![prop_item(
                        dev_cache,
                        "r_nAmmoClipCount",
                        0,
                        NetValue::Int(self.flame_lance_ammo),
                    )?],
                },
            )?,
            ActorBunchCodec::encode_to_bunch(
                PLAYABLE_PAWN_CHANNEL_INDEX,
                pawn_seq,
                true,
                pawn_cache,
                &ActorBunch {
                    open_header: None,
                    items: vec![prop_item(
                        pawn_cache,
                        "r_nInHandCurrentAmmo",
                        0,
                        NetValue::Int(self.flame_lance_ammo),
                    )?],
                },
            )?,
        ])
    }

    /// Advances server-authoritative combat timers (E Immortal 4.0s expiry, passive ultimate
    /// recharge `+1` every `2.0s`, and Flame Lance delayed ammo regen after `0.55s` post-stop
    /// at `100.0` ammo/sec) and emits replication bunches on state changes.
    pub fn tick_combat(
        &mut self,
        now_secs: f32,
        schemas: &ActorReplicationSchemas,
    ) -> Result<Vec<Bunch>> {
        let prev_tick = self.last_combat_tick_secs;
        let mut replies = Vec::new();

        // 1. E Immortal expiry (4.0s duration)
        let mut immortal_expired_at: Option<f32> = None;
        if self.immortal_active
            && self
                .immortal_expires_at_secs
                .is_some_and(|exp| now_secs >= exp)
        {
            immortal_expired_at = self.immortal_expires_at_secs.take();
            self.immortal_active = false;
            replies.push(self.encode_immortal_end_bunch(schemas)?);
        }

        // 2. Passive ultimate recharge (+1 every 2.0s while not Immortal and below required)
        if !self.immortal_active && self.ultimate_charge < self.required_ultimate_charge {
            let base_t = match (prev_tick, immortal_expired_at) {
                (Some(p), Some(exp)) => Some(p.max(exp)),
                (None, Some(exp)) => Some(exp),
                (Some(p), None) => Some(p),
                (None, None) => None,
            };
            if let Some(prev) = base_t {
                let dt = (now_secs - prev).max(0.0);
                self.ult_passive_accum += dt;
                let gained = (self.ult_passive_accum / 2.0).floor() as i32;
                if gained > 0 {
                    self.ult_passive_accum -= (gained as f32) * 2.0;
                    let old_ult = self.ultimate_charge;
                    self.ultimate_charge =
                        (self.ultimate_charge + gained).min(self.required_ultimate_charge);
                    if self.ultimate_charge >= self.required_ultimate_charge {
                        self.ult_passive_accum = 0.0;
                    }
                    if self.ultimate_charge != old_ult {
                        replies.push(self.encode_local_pri_ult_charge_bunch(schemas)?);
                        replies.push(self.encode_local_pawn_power_pool_bunch(schemas)?);
                    }
                }
            }
        }

        // 3. Flame Lance delayed ammo regen (0.55s post-stop, 100.0 ammo/sec)
        if !self.flame_lance_firing && self.flame_lance_ammo < FLAME_LANCE_MAX_AMMO {
            if let Some(stop_secs) = self.flame_lance_stop_time_secs {
                let regen_start = stop_secs + 0.55;
                if now_secs > regen_start {
                    let prev = prev_tick.unwrap_or(regen_start).max(regen_start);
                    let dt = (now_secs - prev).max(0.0);
                    self.flame_lance_regen_accum += 100.0 * dt;
                    let whole = self.flame_lance_regen_accum.floor() as i32;
                    if whole > 0 {
                        self.flame_lance_regen_accum -= whole as f32;
                        let old_ammo = self.flame_lance_ammo;
                        self.flame_lance_ammo =
                            (self.flame_lance_ammo + whole).min(FLAME_LANCE_MAX_AMMO);
                        if self.flame_lance_ammo >= FLAME_LANCE_MAX_AMMO {
                            self.flame_lance_stop_time_secs = None;
                            self.flame_lance_regen_accum = 0.0;
                        }
                        if self.flame_lance_ammo != old_ammo {
                            replies.extend(self.encode_flame_lance_ammo_bunches(schemas)?);
                        }
                    }
                }
            }
        }

        // 4. Flame Lance burn DoT (40.0 dmg every 0.4s for 1.6s after last direct hit)
        while let (Some(next_tick), Some(burn_until)) = (
            self.flame_lance_next_burn_tick_secs,
            self.flame_lance_burn_until_secs,
        ) {
            if next_tick > now_secs + 1e-4 || next_tick > burn_until + 1e-4 {
                if next_tick > burn_until + 1e-4 {
                    self.flame_lance_burn_until_secs = None;
                    self.flame_lance_next_burn_tick_secs = None;
                }
                break;
            }
            let killed_dummy = self.archway_pawn.health <= FLAME_LANCE_BURN_DAMAGE;
            replies.extend(self.apply_archway_combat_damage(
                schemas,
                FLAME_LANCE_BURN_DAMAGE,
                DEVICE_FERNANDO_FLAME_LANCE,
            )?);
            if killed_dummy {
                self.flame_lance_burn_until_secs = None;
                self.flame_lance_next_burn_tick_secs = None;
                break;
            }
            let updated_tick = next_tick + FLAME_LANCE_BURN_TICK_INTERVAL_SECS;
            if updated_tick > burn_until + 1e-4 {
                self.flame_lance_burn_until_secs = None;
                self.flame_lance_next_burn_tick_secs = None;
                break;
            }
            self.flame_lance_next_burn_tick_secs = Some(updated_tick);
        }

        self.last_combat_tick_secs = Some(now_secs);
        Ok(replies)
    }

    fn handle_flame_lance_fire(
        &mut self,
        rpc_name: &str,
        params: &[RpcParamValue],
        schemas: &ActorReplicationSchemas,
        world: &WorldCollisionScene,
    ) -> Result<Vec<Bunch>> {
        let req_id = match find_rpc_param(params, "ClientFireRequestId") {
            Some(NetValue::Int(id)) => Some(*id),
            _ => None,
        };
        let is_impact_rpc = matches!(
            rpc_name,
            "ServerInstantFireSingleImpact" | "ServerInstantFire"
        );

        let attacker_loc = match find_rpc_param(params, "MovementClientLoc") {
            Some(NetValue::Vector(loc)) => *loc,
            _ => [
                self.pawn.location.x,
                self.pawn.location.y,
                self.pawn.location.z,
            ],
        };
        let sx = match find_rpc_param(params, "StartTraceX") {
            Some(NetValue::Float(v)) => Some(*v),
            _ => None,
        };
        let sy = match find_rpc_param(params, "StartTraceY") {
            Some(NetValue::Float(v)) => Some(*v),
            _ => None,
        };
        let ex = match find_rpc_param(params, "EndTraceX") {
            Some(NetValue::Float(v)) => Some(*v),
            _ => None,
        };
        let ey = match find_rpc_param(params, "EndTraceY") {
            Some(NetValue::Float(v)) => Some(*v),
            _ => None,
        };
        let yaw_units = match (sx, sy, ex, ey) {
            (Some(sx), Some(sy), Some(ex), Some(ey))
                if (ex - sx) * (ex - sx) + (ey - sy) * (ey - sy) > 1e-4 =>
            {
                let angle = (ey - sy).atan2(ex - sx).rem_euclid(std::f32::consts::TAU);
                ((angle / std::f32::consts::TAU) * 65_536.0).round() as i32
            }
            _ => match find_rpc_param(params, "MovementView") {
                Some(NetValue::Int(v)) => (*v as u32 & 0xFFFF) as i32,
                _ => self.pawn.rotation.yaw,
            },
        };

        let mut replies = Vec::with_capacity(4);
        if !is_impact_rpc {
            self.flame_lance_firing = true;
            self.flame_lance_stop_time_secs = None;
            self.flame_lance_regen_accum = 0.0;
            self.flame_lance_shots_received = self.flame_lance_shots_received.saturating_add(1);

            let should_decrement_ammo = match req_id {
                Some(id) if self.flame_lance_ammo_req_ids.contains(&id) => false,
                Some(id) => {
                    Self::push_bounded_req_id(&mut self.flame_lance_ammo_req_ids, id);
                    true
                }
                None => true,
            };
            if should_decrement_ammo {
                self.flame_lance_ammo = (self.flame_lance_ammo - 2).max(0);
                let pawn_cache = &schemas.pawn_fernando;
                let ch5_seq = self.next_playable_pawn_seq();
                replies.push(ActorBunchCodec::encode_to_bunch(
                    PLAYABLE_PAWN_CHANNEL_INDEX,
                    ch5_seq,
                    true,
                    pawn_cache,
                    &ActorBunch {
                        open_header: None,
                        items: vec![
                            prop_item(
                                pawn_cache,
                                "r_ReplicatedDeviceState",
                                EQP_AUTO as u8,
                                NetValue::Enum(RDS_FIRING),
                            )?,
                            prop_item(
                                pawn_cache,
                                "r_nInHandCurrentAmmo",
                                0,
                                NetValue::Int(self.flame_lance_ammo),
                            )?,
                        ],
                    },
                )?);

                let dev_cache = &schemas.device_fernando_inhand;
                let ch48_seq = self.next_flame_lance_seq();
                replies.push(ActorBunchCodec::encode_to_bunch(
                    FLAME_LANCE_CHANNEL_INDEX,
                    ch48_seq,
                    true,
                    dev_cache,
                    &ActorBunch {
                        open_header: None,
                        items: vec![prop_item(
                            dev_cache,
                            "r_nAmmoClipCount",
                            0,
                            NetValue::Int(self.flame_lance_ammo),
                        )?],
                    },
                )?);
            }
        }

        let should_eval_impact = (is_impact_rpc || sx.is_some())
            && match req_id {
                Some(id) if self.flame_lance_impact_req_ids.contains(&id) => false,
                Some(id) => {
                    Self::push_bounded_req_id(&mut self.flame_lance_impact_req_ids, id);
                    true
                }
                None => true,
            };

        if should_eval_impact {
            let target_loc = [
                self.archway_pawn.location.x,
                self.archway_pawn.location.y,
                self.archway_pawn.location.z,
            ];
            let attack = world.evaluate_flame_lance_attack(
                attacker_loc,
                yaw_units,
                target_loc,
                ChampionId::Fernando,
            );

            tracing::info!(
                "🔥 C->S ch=48 {} shot #{} loc={:?} yaw={} ammo={} struck={} occluded={} dmg={:.1}",
                rpc_name,
                self.flame_lance_shots_received,
                attacker_loc,
                yaw_units,
                self.flame_lance_ammo,
                attack.struck,
                attack.occluded,
                attack.damage
            );

            if attack.struck && attack.damage > 0.0 {
                let killed_dummy = self.archway_pawn.health <= attack.damage;
                replies.extend(self.apply_archway_combat_damage(
                    schemas,
                    attack.damage,
                    DEVICE_FERNANDO_FLAME_LANCE,
                )?);
                if !killed_dummy {
                    let now = self
                        .last_combat_tick_secs
                        .unwrap_or_else(|| self.current_server_timestamp());
                    self.flame_lance_burn_until_secs = Some(now + FLAME_LANCE_BURN_DURATION_SECS);
                    if self.flame_lance_next_burn_tick_secs.is_none() {
                        self.flame_lance_next_burn_tick_secs =
                            Some(now + FLAME_LANCE_BURN_TICK_INTERVAL_SECS);
                    }
                }
            }
        }

        Ok(replies)
    }

    fn encode_client_start_cooldown(
        &mut self,
        ch_index: u32,
        schemas: &ActorReplicationSchemas,
        cooldown_secs: f32,
    ) -> Result<Bunch> {
        let dev_cache = fernando_device_spec_for_channel(ch_index)
            .map(|s| schemas.for_device_archetype(s.archetype))
            .unwrap_or(&schemas.device_fernando_inhand);
        let seq = self.next_device_seq(ch_index);
        ActorBunchCodec::encode_to_bunch(
            ch_index,
            seq,
            true,
            dev_cache,
            &ActorBunch {
                open_header: None,
                items: vec![rpc_item(
                    dev_cache,
                    "ClientStartCooldown",
                    vec![
                        rpc_param("nMode", None),
                        rpc_param("fCooldownTime", Some(vec![NetValue::Float(cooldown_secs)])),
                    ],
                )?],
            },
        )
        .map_err(Into::into)
    }

    fn handle_device_rpc(
        &mut self,
        ch_index: u32,
        rpc_name: &str,
        params: &[RpcParamValue],
        schemas: &ActorReplicationSchemas,
        world: &WorldCollisionScene,
    ) -> Result<Vec<Bunch>> {
        let Some(spec) = fernando_device_spec_for_channel(ch_index) else {
            return Ok(Vec::new());
        };
        match (spec.device_id, rpc_name) {
            // Flame Lance (10774)
            (
                10774,
                "ServerStartFire"
                | "ServerRestartFireLoop"
                | "ServerInstantFire"
                | "ServerInstantFireSingleImpact",
            ) => self.handle_flame_lance_fire(rpc_name, params, schemas, world),
            (10774, "ServerStopFire" | "ServerForceStopFire") => {
                self.handle_flame_lance_stop_fire(schemas)
            }
            (10774, "ServerStartReload") => self.handle_flame_lance_reload(schemas),
            (10774, "ServerValidateDelayedRegenAmmoTransaction") => {
                let tx_id = match find_rpc_param(params, "nTransactionID") {
                    Some(NetValue::Int(v)) => *v,
                    _ => 0,
                };
                let requested = match find_rpc_param(params, "nAmmoChanged") {
                    Some(NetValue::Int(v)) => *v,
                    _ => 0,
                };
                let initiate = match find_rpc_param(params, "bInitiateNewTransactionForRegen") {
                    Some(NetValue::Bool(v)) => *v,
                    _ => false,
                };
                let validated = if self.flame_lance_firing {
                    0
                } else {
                    let max_regen = (FLAME_LANCE_MAX_AMMO - self.flame_lance_ammo_at_stop).max(0);
                    let validated = requested.clamp(0, max_regen);
                    let candidate =
                        (self.flame_lance_ammo_at_stop + validated).min(FLAME_LANCE_MAX_AMMO);
                    self.flame_lance_ammo = self.flame_lance_ammo.max(candidate);
                    if self.flame_lance_ammo >= FLAME_LANCE_MAX_AMMO {
                        self.flame_lance_stop_time_secs = None;
                        self.flame_lance_regen_accum = 0.0;
                    }
                    if initiate {
                        self.flame_lance_ammo_at_stop = self.flame_lance_ammo;
                    }
                    validated
                };
                tracing::debug!(
                    "C->S ch={} ServerValidateDelayedRegenAmmoTransaction tx={} req={} init={} firing={} -> validated={} ammo={}",
                    ch_index,
                    tx_id,
                    requested,
                    initiate,
                    self.flame_lance_firing,
                    validated,
                    self.flame_lance_ammo
                );
                let dev_cache = &schemas.device_fernando_inhand;
                let seq = self.next_flame_lance_seq();
                let resp_bunch = ActorBunchCodec::encode_to_bunch(
                    FLAME_LANCE_CHANNEL_INDEX,
                    seq,
                    true,
                    dev_cache,
                    &ActorBunch {
                        open_header: None,
                        items: vec![rpc_item(
                            dev_cache,
                            "ClientValidateDelayedRegenAmmoResponse",
                            vec![
                                rpc_param("nTransactionID", Some(vec![NetValue::Int(tx_id)])),
                                rpc_param("nAmmoChanged", Some(vec![NetValue::Int(validated)])),
                            ],
                        )?],
                    },
                )?;
                let mut replies = vec![resp_bunch];
                if !self.flame_lance_firing {
                    replies.extend(self.encode_flame_lance_ammo_bunches(schemas)?);
                }
                Ok(replies)
            }
            // Fireball (11481)
            (11481, "ServerStartFire") => Ok(Vec::new()),
            (11481, "ServerProjectileFire") => Ok(vec![
                self.encode_client_start_cooldown(ch_index, schemas, 7.0)?,
            ]),
            (11481, "ServerAckProjectileSpawn") => Ok(Vec::new()),
            (11481, "ServerQueueProjectileExplode") => {
                let req_id = match find_rpc_param(params, "ClientFireRequestId") {
                    Some(NetValue::Int(id)) => Some(*id),
                    _ => None,
                };
                let hit_archway = matches!(
                    find_rpc_param(params, "Other"),
                    Some(NetValue::Object(ObjectRef::DynamicChannel(ch)))
                        if *ch == PLAYER_PAWN_CHANNEL_INDEX
                );
                if !hit_archway {
                    return Ok(Vec::new());
                }
                if let Some(id) = req_id {
                    if self.fireball_hit_request_ids.contains(&id) {
                        return Ok(Vec::new());
                    }
                    Self::push_bounded_req_id(&mut self.fireball_hit_request_ids, id);
                }
                self.apply_archway_combat_damage(schemas, 450.0, 11481)
            }
            // Charge (10289)
            (10289, "ServerStartFire") => {
                let mut replies =
                    vec![self.encode_client_start_cooldown(ch_index, schemas, 10.0)?];
                let sx = match find_rpc_param(params, "StartTraceX") {
                    Some(NetValue::Float(v)) => Some(*v),
                    _ => None,
                };
                let sy = match find_rpc_param(params, "StartTraceY") {
                    Some(NetValue::Float(v)) => Some(*v),
                    _ => None,
                };
                let sz = match find_rpc_param(params, "StartTraceZ") {
                    Some(NetValue::Float(v)) => Some(*v),
                    _ => None,
                };
                let ex = match find_rpc_param(params, "EndTraceX") {
                    Some(NetValue::Float(v)) => Some(*v),
                    _ => None,
                };
                let ey = match find_rpc_param(params, "EndTraceY") {
                    Some(NetValue::Float(v)) => Some(*v),
                    _ => None,
                };
                let ez = match find_rpc_param(params, "EndTraceZ") {
                    Some(NetValue::Float(v)) => Some(*v),
                    _ => None,
                };
                let (origin, dir, max_distance) = match (sx, sy, sz, ex, ey, ez) {
                    (Some(sx), Some(sy), Some(sz), Some(ex), Some(ey), Some(ez)) => {
                        let delta = [ex - sx, ey - sy, ez - sz];
                        let len = (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2])
                            .sqrt();
                        if len > 1e-4 {
                            ([sx, sy, sz], delta, len)
                        } else {
                            let origin = match find_rpc_param(params, "MovementClientLoc") {
                                Some(NetValue::Vector(loc)) => *loc,
                                _ => [
                                    self.pawn.location.x,
                                    self.pawn.location.y,
                                    self.pawn.location.z,
                                ],
                            };
                            let yaw_rad = (self.pawn.rotation.yaw as f32)
                                * (std::f32::consts::TAU / 65536.0);
                            (origin, [yaw_rad.cos(), yaw_rad.sin(), 0.0], 1000.0)
                        }
                    }
                    _ => {
                        let origin = match find_rpc_param(params, "MovementClientLoc") {
                            Some(NetValue::Vector(loc)) => *loc,
                            _ => [
                                self.pawn.location.x,
                                self.pawn.location.y,
                                self.pawn.location.z,
                            ],
                        };
                        let yaw_rad =
                            (self.pawn.rotation.yaw as f32) * (std::f32::consts::TAU / 65536.0);
                        (origin, [yaw_rad.cos(), yaw_rad.sin(), 0.0], 1000.0)
                    }
                };
                let target_hitbox = self.archway_target_hitbox();
                let res =
                    evaluate_charge_sweep(origin, dir, max_distance, 45.0, &[target_hitbox]);
                if res.struck_target_index.is_some() && res.damage > 0.0 {
                    replies.extend(self.apply_archway_combat_damage(
                        schemas,
                        res.damage,
                        10289,
                    )?);
                }
                Ok(replies)
            }
            // Shield (11059)
            (11059, "ServerStartFire") => self.handle_shield_start(ch_index, schemas),
            (
                11059,
                "OnCanceled"
                | "InterruptFiringServerOnly"
                | "InterruptFiring"
                | "ServerStopFire"
                | "ServerForceStopFire",
            ) => self.handle_shield_teardown(ch_index, schemas),
            // Immortal (13008)
            (13008, "ServerStartFire") => self.handle_immortal_start(schemas),
            (13008, "OnCanceled") => {
                if !self.immortal_active {
                    return Ok(Vec::new());
                }
                self.immortal_active = false;
                self.immortal_expires_at_secs = None;
                Ok(vec![self.encode_immortal_end_bunch(schemas)?])
            }
            _ => {
                tracing::debug!(
                    "C->S ch={} (device {}) unhandled RPC {}: {:?}",
                    ch_index,
                    spec.device_id,
                    rpc_name,
                    params
                );
                Ok(Vec::new())
            }
        }
    }

    fn handle_immortal_start(&mut self, schemas: &ActorReplicationSchemas) -> Result<Vec<Bunch>> {
        if self.immortal_active || self.ultimate_charge < self.required_ultimate_charge {
            return Ok(Vec::new());
        }
        let now = self.current_server_timestamp();
        self.immortal_active = true;
        self.immortal_expires_at_secs = Some(now + FERNANDO_IMMORTAL_DURATION_SECS);
        self.ultimate_charge = 0;
        self.ult_passive_accum = 0.0;
        self.ult_damage_accum = 0.0;

        let pawn_cache = &schemas.pawn_fernando;
        let pawn_seq = self.next_playable_pawn_seq();
        let ch5_bunch = ActorBunchCodec::encode_to_bunch(
            PLAYABLE_PAWN_CHANNEL_INDEX,
            pawn_seq,
            true,
            pawn_cache,
            &ActorBunch {
                open_header: None,
                items: vec![
                    rpc_item(pawn_cache, "ClientOnCrowdControlBreak", vec![])?,
                    prop_item(
                        pawn_cache,
                        "GroundSpeed",
                        0,
                        NetValue::Float(FERNANDO_IMMORTAL_GROUND_SPEED),
                    )?,
                    prop_item(
                        pawn_cache,
                        "r_ReplicatedDeviceState",
                        FERNANDO_IMMORTAL_DEVICE_SLOT,
                        NetValue::Enum(RDS_FIRING),
                    )?,
                    prop_item(pawn_cache, "r_bIsCCImmune", 0, NetValue::Bool(true))?,
                    prop_item(
                        pawn_cache,
                        "r_CurrentPropValues",
                        PROP_IDX_POWER_POOL,
                        NetValue::Float(0.0),
                    )?,
                ],
            },
        )?;
        let ch80_bunch = self.encode_local_pri_ult_charge_bunch(schemas)?;
        Ok(vec![ch5_bunch, ch80_bunch])
    }

    fn encode_shield_managed_effect_bunch(
        &mut self,
        schemas: &ActorReplicationSchemas,
        active: bool,
    ) -> Result<Bunch> {
        let fx_cache = &schemas.effect_manager;
        let seq = self.next_playable_effect_manager_seq();
        let (group_id, stacks, time_remaining) = if active {
            (64022, 1, -1.0f32)
        } else {
            (0, 0, 0.0f32)
        };
        ActorBunchCodec::encode_to_bunch(
            PLAYABLE_EFFECT_MANAGER_CHANNEL_INDEX,
            seq,
            true,
            fx_cache,
            &ActorBunch {
                open_header: None,
                items: vec![prop_item(
                    fx_cache,
                    "r_ManagedEffectList",
                    0,
                    NetValue::Struct(vec![
                        NetStructFieldValue {
                            name: "nEffectGroupID".to_string(),
                            values: vec![NetValue::Int(group_id)],
                        },
                        NetStructFieldValue {
                            name: "byNumStacks".to_string(),
                            values: vec![NetValue::Byte(stacks)],
                        },
                        NetStructFieldValue {
                            name: "fInitTimeRemaining".to_string(),
                            values: vec![NetValue::Float(time_remaining)],
                        },
                        NetStructFieldValue {
                            name: "nExtraInfo".to_string(),
                            values: vec![NetValue::Int(0x2303_0000)],
                        },
                    ]),
                )?],
            },
        )
        .map_err(Into::into)
    }

    fn handle_shield_start(
        &mut self,
        ch_index: u32,
        schemas: &ActorReplicationSchemas,
    ) -> Result<Vec<Bunch>> {
        if self.active_shield_channels.is_some() {
            return Ok(Vec::new());
        }

        let shield_ch = self.allocate_dynamic_channel();
        let dri_ch = self.allocate_dynamic_channel();
        let fx_ch = self.allocate_dynamic_channel();
        let unique_id = self.next_unique_deployable_id;
        self.next_unique_deployable_id = self.next_unique_deployable_id.wrapping_add(1);
        self.active_shield_channels = Some((shield_ch, dri_ch, fx_ch));

        let yaw_rad = (self.pawn.rotation.yaw as f32) * (std::f32::consts::TAU / 65536.0);
        let forward = [yaw_rad.cos(), yaw_rad.sin(), 0.0];
        let center = [
            self.pawn.location.x + forward[0] * 120.0,
            self.pawn.location.y + forward[1] * 120.0,
            self.pawn.location.z,
        ];
        self.shield_barrier = ShieldBarrier::new_fernando(center, forward);

        let server_time = self.current_server_timestamp();
        let pawn_loc = [
            self.pawn.location.x,
            self.pawn.location.y,
            self.pawn.location.z,
        ];

        // 1. OPEN shield_ch (Default__TgDeploy_ShieldFernando)
        let shield_cache = &schemas.deploy_shield_fernando;
        let shield_seq = self.next_dynamic_channel_seq(shield_ch);
        let shield_open = ActorBunchCodec::encode_to_bunch(
            shield_ch,
            shield_seq,
            true,
            shield_cache,
            &ActorBunch {
                open_header: Some(ActorOpenHeader {
                    object_ref: ObjectRef::Static(schemas.archetypes.tg_deploy_shield_fernando),
                    location: Some(pawn_loc),
                    rotation: None,
                    net_player_index: None,
                }),
                items: vec![
                    prop_item(shield_cache, "bHardAttach", 0, NetValue::Bool(true))?,
                    prop_item(
                        shield_cache,
                        "Base",
                        0,
                        NetValue::Object(ObjectRef::DynamicChannel(PLAYABLE_PAWN_CHANNEL_INDEX)),
                    )?,
                    prop_item(
                        shield_cache,
                        "RelativeLocation",
                        0,
                        NetValue::Vector([62.0, 0.0, -30.0]),
                    )?,
                    prop_item(
                        shield_cache,
                        "RelativeRotation",
                        0,
                        NetValue::Rotator([0, 0, 0]),
                    )?,
                    prop_item(
                        shield_cache,
                        "Instigator",
                        0,
                        NetValue::Object(ObjectRef::DynamicChannel(PLAYABLE_PAWN_CHANNEL_INDEX)),
                    )?,
                    prop_item(
                        shield_cache,
                        "r_nDeployableId",
                        0,
                        NetValue::Int(FERNANDO_SHIELD_DEPLOYABLE_ID),
                    )?,
                    prop_item(
                        shield_cache,
                        "r_nSkinId",
                        0,
                        NetValue::Int(ARCHWAY_FERNANDO_SKIN_ID),
                    )?,
                    prop_item(shield_cache, "r_bTakeDamage", 0, NetValue::Bool(true))?,
                    prop_item(
                        shield_cache,
                        "r_nPhysicalType",
                        0,
                        NetValue::Int(FERNANDO_SHIELD_PHYSICAL_TYPE),
                    )?,
                    prop_item(
                        shield_cache,
                        "r_nHealth",
                        0,
                        NetValue::Int(FERNANDO_SHIELD_HEALTH),
                    )?,
                    prop_item(
                        shield_cache,
                        "r_fInitDeployTime",
                        0,
                        NetValue::Float(server_time),
                    )?,
                    prop_item(
                        shield_cache,
                        "r_nCachedMaxHealth",
                        0,
                        NetValue::Int(FERNANDO_SHIELD_CACHED_MAX_HEALTH),
                    )?,
                    prop_item(shield_cache, "r_nFlashFireCount", 0, NetValue::Byte(1))?,
                ],
            },
        )?;

        // 2. OPEN dri_ch (Default__TgRepInfo_Deployable)
        let dri_cache = &schemas.rep_info_deployable;
        let dri_seq = self.next_dynamic_channel_seq(dri_ch);
        let dri_open = ActorBunchCodec::encode_to_bunch(
            dri_ch,
            dri_seq,
            true,
            dri_cache,
            &ActorBunch {
                open_header: Some(ActorOpenHeader {
                    object_ref: ObjectRef::Static(schemas.archetypes.tg_rep_info_deployable),
                    location: Some([0.0, 0.0, 0.0]),
                    rotation: None,
                    net_player_index: None,
                }),
                items: vec![
                    prop_item(
                        dri_cache,
                        "r_nHealthCurrent",
                        0,
                        NetValue::Int(FERNANDO_SHIELD_HEALTH),
                    )?,
                    prop_item(
                        dri_cache,
                        "r_InstigatorInfo",
                        0,
                        NetValue::Object(ObjectRef::DynamicChannel(PRI_CHANNEL_INDEX)),
                    )?,
                    prop_item(
                        dri_cache,
                        "r_ApproxLocation",
                        0,
                        NetValue::Vector(pawn_loc),
                    )?,
                    prop_item(
                        dri_cache,
                        "r_nDeployableOverlayDisplayMask",
                        0,
                        NetValue::Int(FERNANDO_SHIELD_OVERLAY_MASK),
                    )?,
                    prop_item(
                        dri_cache,
                        "r_fLifespanInitial",
                        0,
                        NetValue::Float(FERNANDO_SHIELD_LIFESPAN_SECS),
                    )?,
                    prop_item(
                        dri_cache,
                        "r_fLifespanSync",
                        0,
                        NetValue::Float(FERNANDO_SHIELD_LIFESPAN_SECS),
                    )?,
                    prop_item(
                        dri_cache,
                        "r_DeployableOwner",
                        0,
                        NetValue::Object(ObjectRef::DynamicChannel(shield_ch)),
                    )?,
                    prop_item(
                        dri_cache,
                        "r_nHealthMaximum",
                        0,
                        NetValue::Int(FERNANDO_SHIELD_HEALTH),
                    )?,
                    prop_item(
                        dri_cache,
                        "r_nDeployableId",
                        0,
                        NetValue::Int(FERNANDO_SHIELD_DEPLOYABLE_ID),
                    )?,
                    prop_item(
                        dri_cache,
                        "r_nUniqueDeployableId",
                        0,
                        NetValue::Int(unique_id),
                    )?,
                ],
            },
        )?;

        // 3. OPEN fx_ch (Default__TgEffectManager)
        let fx_cache = &schemas.effect_manager;
        let fx_seq = self.next_dynamic_channel_seq(fx_ch);
        let fx_open = ActorBunchCodec::encode_to_bunch(
            fx_ch,
            fx_seq,
            true,
            fx_cache,
            &ActorBunch {
                open_header: Some(ActorOpenHeader {
                    object_ref: ObjectRef::Static(schemas.archetypes.tg_effect_manager),
                    location: Some([0.0, 0.0, 0.0]),
                    rotation: None,
                    net_player_index: None,
                }),
                items: vec![
                    prop_item(
                        fx_cache,
                        "r_Owner",
                        0,
                        NetValue::Object(ObjectRef::DynamicChannel(shield_ch)),
                    )?,
                    prop_item(fx_cache, "r_bRelevancyNotify", 0, NetValue::Bool(true))?,
                ],
            },
        )?;

        // 3b. Follow-up update on shield_ch linking r_DRI and r_EffectManager after dri_ch/fx_ch are open
        let shield_link_seq = self.next_dynamic_channel_seq(shield_ch);
        let shield_link_update = ActorBunchCodec::encode_to_bunch(
            shield_ch,
            shield_link_seq,
            true,
            shield_cache,
            &ActorBunch {
                open_header: None,
                items: vec![
                    prop_item(
                        shield_cache,
                        "r_DRI",
                        0,
                        NetValue::Object(ObjectRef::DynamicChannel(dri_ch)),
                    )?,
                    prop_item(
                        shield_cache,
                        "r_EffectManager",
                        0,
                        NetValue::Object(ObjectRef::DynamicChannel(fx_ch)),
                    )?,
                ],
            },
        )?;

        // 4. Update ch=55: r_Deployable = DynCh(shield_ch)
        let dev_cache = fernando_device_spec_for_channel(ch_index)
            .map(|s| schemas.for_device_archetype(s.archetype))
            .unwrap_or(&schemas.device_fernando_inhand);
        let dev_seq = self.next_device_seq(ch_index);
        let ch55_update = ActorBunchCodec::encode_to_bunch(
            ch_index,
            dev_seq,
            true,
            dev_cache,
            &ActorBunch {
                open_header: None,
                items: vec![prop_item(
                    dev_cache,
                    "r_Deployable",
                    0,
                    NetValue::Object(ObjectRef::DynamicChannel(shield_ch)),
                )?],
            },
        )?;

        // 5. Update ch=5: r_ReplicatedDeviceState[16] = RDS_FIRING, r_ShieldDisplayType = 1
        let pawn_cache = &schemas.pawn_fernando;
        let pawn_seq = self.next_playable_pawn_seq();
        let ch5_update = ActorBunchCodec::encode_to_bunch(
            PLAYABLE_PAWN_CHANNEL_INDEX,
            pawn_seq,
            true,
            pawn_cache,
            &ActorBunch {
                open_header: None,
                items: vec![
                    prop_item(
                        pawn_cache,
                        "r_ReplicatedDeviceState",
                        FERNANDO_SHIELD_DEVICE_SLOT,
                        NetValue::Enum(RDS_FIRING),
                    )?,
                    prop_item(pawn_cache, "r_ShieldDisplayType", 0, NetValue::Int(1))?,
                ],
            },
        )?;

        // 6. Update ch=46: r_ManagedEffectList[0] = (64022, 1, -1.0, 0x23030000)
        let ch46_update = self.encode_shield_managed_effect_bunch(schemas, true)?;

        Ok(vec![
            shield_open,
            dri_open,
            fx_open,
            shield_link_update,
            ch55_update,
            ch5_update,
            ch46_update,
        ])
    }

    fn handle_mount_start(&mut self, schemas: &ActorReplicationSchemas) -> Result<Vec<Bunch>> {
        if self.immortal_active {
            return Ok(Vec::new());
        }
        let mut replies = Vec::new();
        if self.active_shield_channels.is_some() {
            replies.extend(self.handle_shield_teardown(SHIELD_DEVICE_CHANNEL_INDEX, schemas)?);
        }
        if self.is_mounted {
            replies.extend(self.encode_dismount_bunches(schemas)?);
            return Ok(replies);
        }

        self.is_mounted = true;
        let mount_cache = &schemas.device_mount;
        let mount_seq = self.next_device_seq(MOUNT_CHANNEL_INDEX);
        replies.push(ActorBunchCodec::encode_to_bunch(
            MOUNT_CHANNEL_INDEX,
            mount_seq,
            true,
            mount_cache,
            &ActorBunch {
                open_header: None,
                items: vec![rpc_item(mount_cache, "ClientStartMount", vec![])?],
            },
        )?);

        let pawn_cache = &schemas.pawn_fernando;
        let pawn_seq = self.next_playable_pawn_seq();
        replies.push(ActorBunchCodec::encode_to_bunch(
            PLAYABLE_PAWN_CHANNEL_INDEX,
            pawn_seq,
            true,
            pawn_cache,
            &ActorBunch {
                open_header: None,
                items: vec![
                    prop_item(pawn_cache, "r_bIsMounted", 0, NetValue::Bool(true))?,
                    prop_item(
                        pawn_cache,
                        "r_ReplicatedDeviceState",
                        FERNANDO_MOUNT_DEVICE_SLOT,
                        NetValue::Enum(RDS_FIRING),
                    )?,
                    prop_item(
                        pawn_cache,
                        "GroundSpeed",
                        0,
                        NetValue::Float(FERNANDO_MOUNT_GROUND_SPEED),
                    )?,
                ],
            },
        )?);
        Ok(replies)
    }

    fn encode_dismount_bunches(&mut self, schemas: &ActorReplicationSchemas) -> Result<Vec<Bunch>> {
        self.is_mounted = false;
        let mount_cache = &schemas.device_mount;
        let mount_seq = self.next_device_seq(MOUNT_CHANNEL_INDEX);
        let ch58_dismount = ActorBunchCodec::encode_to_bunch(
            MOUNT_CHANNEL_INDEX,
            mount_seq,
            true,
            mount_cache,
            &ActorBunch {
                open_header: None,
                items: vec![
                    rpc_item(mount_cache, "ClientGiveUpMounting", vec![])?,
                    rpc_item(
                        mount_cache,
                        "ClientInterrupt",
                        vec![rpc_param(
                            "bServerFireFailed",
                            Some(vec![NetValue::Bool(false)]),
                        )],
                    )?,
                ],
            },
        )?;

        let pawn_cache = &schemas.pawn_fernando;
        let pawn_seq = self.next_playable_pawn_seq();
        let ch5_dismount = ActorBunchCodec::encode_to_bunch(
            PLAYABLE_PAWN_CHANNEL_INDEX,
            pawn_seq,
            true,
            pawn_cache,
            &ActorBunch {
                open_header: None,
                items: vec![
                    prop_item(pawn_cache, "r_bIsMounted", 0, NetValue::Bool(false))?,
                    prop_item(
                        pawn_cache,
                        "r_ReplicatedDeviceState",
                        FERNANDO_MOUNT_DEVICE_SLOT,
                        NetValue::Enum(RDS_INACTIVE),
                    )?,
                    prop_item(
                        pawn_cache,
                        "GroundSpeed",
                        0,
                        NetValue::Float(FERNANDO_DEFAULT_GROUND_SPEED),
                    )?,
                ],
            },
        )?;

        Ok(vec![ch58_dismount, ch5_dismount])
    }

    fn handle_shield_teardown(
        &mut self,
        ch_index: u32,
        schemas: &ActorReplicationSchemas,
    ) -> Result<Vec<Bunch>> {
        let Some((shield_ch, dri_ch, fx_ch)) = self.active_shield_channels.take() else {
            return Ok(Vec::new());
        };
        self.shield_barrier = None;

        // 1. Update ch=55: ClientStartCooldown(None, 0.5) + ClientInterrupt(false) + r_Deployable = DynCh(0)
        let dev_cache = fernando_device_spec_for_channel(ch_index)
            .map(|s| schemas.for_device_archetype(s.archetype))
            .unwrap_or(&schemas.device_fernando_inhand);
        let dev_seq = self.next_device_seq(ch_index);
        let ch55_update = ActorBunchCodec::encode_to_bunch(
            ch_index,
            dev_seq,
            true,
            dev_cache,
            &ActorBunch {
                open_header: None,
                items: vec![
                    rpc_item(
                        dev_cache,
                        "ClientStartCooldown",
                        vec![
                            rpc_param("nMode", None),
                            rpc_param("fCooldownTime", Some(vec![NetValue::Float(0.5)])),
                        ],
                    )?,
                    rpc_item(
                        dev_cache,
                        "ClientInterrupt",
                        vec![rpc_param(
                            "bServerFireFailed",
                            Some(vec![NetValue::Bool(false)]),
                        )],
                    )?,
                    prop_item(
                        dev_cache,
                        "r_Deployable",
                        0,
                        NetValue::Object(ObjectRef::DynamicChannel(0)),
                    )?,
                ],
            },
        )?;

        // 2. Update ch=5: r_ReplicatedDeviceState[16] = RDS_INACTIVE, r_ShieldDisplayType = 0
        let pawn_cache = &schemas.pawn_fernando;
        let pawn_seq = self.next_playable_pawn_seq();
        let ch5_update = ActorBunchCodec::encode_to_bunch(
            PLAYABLE_PAWN_CHANNEL_INDEX,
            pawn_seq,
            true,
            pawn_cache,
            &ActorBunch {
                open_header: None,
                items: vec![
                    prop_item(
                        pawn_cache,
                        "r_ReplicatedDeviceState",
                        FERNANDO_SHIELD_DEVICE_SLOT,
                        NetValue::Enum(RDS_INACTIVE),
                    )?,
                    prop_item(pawn_cache, "r_ShieldDisplayType", 0, NetValue::Int(0))?,
                ],
            },
        )?;

        // 3. Update shield_ch: bCollideActors = false, r_nReplicateDestroyIt = 1
        let shield_cache = &schemas.deploy_shield_fernando;
        let shield_seq = self.next_dynamic_channel_seq(shield_ch);
        let shield_destroy = ActorBunchCodec::encode_to_bunch(
            shield_ch,
            shield_seq,
            true,
            shield_cache,
            &ActorBunch {
                open_header: None,
                items: vec![
                    prop_item(shield_cache, "bCollideActors", 0, NetValue::Bool(false))?,
                    prop_item(
                        shield_cache,
                        "r_nReplicateDestroyIt",
                        0,
                        NetValue::Int(1),
                    )?,
                ],
            },
        )?;

        // 4. Reliable CLOSE bunches on shield_ch, dri_ch, fx_ch (removing sequence entries)
        let shield_close = self.encode_actor_channel_close_bunch(shield_ch);
        let dri_close = self.encode_actor_channel_close_bunch(dri_ch);
        let fx_close = self.encode_actor_channel_close_bunch(fx_ch);

        // 5. Update ch=46: clear r_ManagedEffectList[0] = (0, 0, 0.0, 0x23030000)
        let ch46_clear = self.encode_shield_managed_effect_bunch(schemas, false)?;

        Ok(vec![
            ch55_update,
            ch5_update,
            shield_destroy,
            shield_close,
            dri_close,
            fx_close,
            ch46_clear,
        ])
    }

    fn handle_flame_lance_stop_fire(
        &mut self,
        schemas: &ActorReplicationSchemas,
    ) -> Result<Vec<Bunch>> {
        let stop_secs = self.current_server_timestamp();
        self.flame_lance_firing = false;
        self.flame_lance_stop_time_secs = Some(stop_secs);
        self.flame_lance_ammo_at_stop = self.flame_lance_ammo;
        self.flame_lance_regen_accum = 0.0;
        if self.last_combat_tick_secs.is_some_and(|t| t > stop_secs) {
            self.last_combat_tick_secs = None;
        }
        let pawn_cache = &schemas.pawn_fernando;
        let seq = self.next_playable_pawn_seq();
        let bunch = ActorBunchCodec::encode_to_bunch(
            PLAYABLE_PAWN_CHANNEL_INDEX,
            seq,
            true,
            pawn_cache,
            &ActorBunch {
                open_header: None,
                items: vec![prop_item(
                    pawn_cache,
                    "r_ReplicatedDeviceState",
                    EQP_AUTO as u8,
                    NetValue::Enum(RDS_INACTIVE),
                )?],
            },
        )?;
        Ok(vec![bunch])
    }

    fn handle_flame_lance_reload(
        &mut self,
        schemas: &ActorReplicationSchemas,
    ) -> Result<Vec<Bunch>> {
        self.flame_lance_ammo = FLAME_LANCE_MAX_AMMO;
        self.flame_lance_stop_time_secs = None;
        self.flame_lance_ammo_at_stop = FLAME_LANCE_MAX_AMMO;
        self.flame_lance_regen_accum = 0.0;
        self.encode_flame_lance_ammo_bunches(schemas)
    }

    fn handle_purchase_item(
        &mut self,
        table_id: i32,
        item_id: i32,
        count: i32,
        schemas: &ActorReplicationSchemas,
    ) -> Result<Vec<Bunch>> {
        let cost = 250_i32.saturating_mul(count.max(1));
        if self.credits >= cost {
            self.credits -= cost;
            if self.purchased_items.len() < 32 {
                self.purchased_items.push((table_id, item_id, count));
            }
            tracing::info!(
                "🛒 C->S ch=3 ServerPurchaseItem table={} item={} count={} cost={} -> credits={}",
                table_id,
                item_id,
                count,
                cost,
                self.credits
            );
            let pri_cache = &schemas.rep_info_player;
            let seq = self.next_pri_seq();
            let bunch = ActorBunchCodec::encode_to_bunch(
                PRI_CHANNEL_INDEX,
                seq,
                true,
                pri_cache,
                &ActorBunch {
                    open_header: None,
                    items: vec![prop_item(
                        pri_cache,
                        "r_nCredits",
                        0,
                        NetValue::Int(self.credits),
                    )?],
                },
            )?;
            return Ok(vec![bunch]);
        }
        tracing::info!(
            "🛒 C->S ch=3 ServerPurchaseItem rejected (insufficient credits: have {}, need {})",
            self.credits,
            cost
        );
        Ok(Vec::new())
    }

    /// Encodes a bit-exact `ch=4` (`TgPawn_Fernando`) transform update bunch via `ActorBunchCodec`.
    pub fn encode_pawn_state_update(&mut self, schemas: &ActorReplicationSchemas) -> Result<Bunch> {
        let pawn_cache = &schemas.pawn_fernando;
        let update = ActorBunch {
            open_header: None,
            items: vec![
                ReplicatedItem::Property {
                    rep_index: lookup_rep_index(pawn_cache, "Location")?,
                    name: "Location".to_string(),
                    array_index: 0,
                    value: NetValue::Vector([
                        self.pawn.location.x,
                        self.pawn.location.y,
                        self.pawn.location.z,
                    ]),
                },
                ReplicatedItem::Property {
                    rep_index: lookup_rep_index(pawn_cache, "Rotation")?,
                    name: "Rotation".to_string(),
                    array_index: 0,
                    value: NetValue::Rotator([
                        self.pawn.rotation.pitch,
                        self.pawn.rotation.yaw,
                        self.pawn.rotation.roll,
                    ]),
                },
                ReplicatedItem::Property {
                    rep_index: lookup_rep_index(pawn_cache, "Velocity")?,
                    name: "Velocity".to_string(),
                    array_index: 0,
                    value: NetValue::Vector([
                        self.pawn.velocity.x,
                        self.pawn.velocity.y,
                        self.pawn.velocity.z,
                    ]),
                },
            ],
        };
        let seq = self.next_pawn_seq();
        ActorBunchCodec::encode_to_bunch(PLAYER_PAWN_CHANNEL_INDEX, seq, false, pawn_cache, &update)
            .map_err(Into::into)
    }

    /// Verified hook into `physics.rs`: resolves surface velocity against `surface_normal`
    /// (`m_bCanBaseOn`), integrates pawn location over `dt_sec`, and encodes a bit-exact
    /// `UActorChannel` `ch=4` transform update bunch.
    /// (Inbound C->S `ServerMove` RPCs remain uncaptured pending `CAP-04` / `PSL-INV-012`.)
    pub fn step_physics_movement(
        &mut self,
        schemas: &ActorReplicationSchemas,
        surface_normal: [f32; 3],
        m_b_can_base_on: bool,
        dt_sec: f32,
    ) -> Result<Bunch> {
        let vel = [
            self.pawn.velocity.x,
            self.pawn.velocity.y,
            self.pawn.velocity.z,
        ];
        let (resolved, _interaction) = crate::physics::resolve_surface_velocity(
            vel,
            surface_normal,
            m_b_can_base_on,
            980.0,
            dt_sec,
        );
        self.pawn.velocity = Vector3::new(resolved[0], resolved[1], resolved[2]);
        self.pawn.location.x += resolved[0] * dt_sec;
        self.pawn.location.y += resolved[1] * dt_sec;
        self.pawn.location.z += resolved[2] * dt_sec;
        self.encode_pawn_state_update(schemas)
    }

    /// Verified hook into `combat.rs`: applies incoming damage (with optional Fernando Immortal
    /// aura floor clamp via `apply_immortal_aura_clamp`), updates `pawn.health`, and emits a
    /// bit-exact `UActorChannel` `ch=4` `Health` update bunch.
    /// (Inbound C->S combat RPCs remain uncaptured pending `CAP-04` / `PSL-INV-012`.)
    pub fn apply_combat_damage(
        &mut self,
        schemas: &ActorReplicationSchemas,
        raw_damage: f32,
        immortal_aura_active: bool,
    ) -> Result<(f32, Bunch)> {
        let post_damage = (self.pawn.health - raw_damage.max(0.0)).clamp(0.0, self.pawn.max_health);
        let clamped_next = if immortal_aura_active {
            let pos = [
                self.pawn.location.x,
                self.pawn.location.y,
                self.pawn.location.z,
            ];
            crate::combat::apply_immortal_aura_clamp(pos, pos, post_damage, self.pawn.max_health)
        } else {
            post_damage
        };
        let actual_damage = (self.pawn.health - clamped_next).max(0.0);
        self.pawn.health = clamped_next;

        let pawn_cache = &schemas.pawn_fernando;
        let update = ActorBunch {
            open_header: None,
            items: vec![
                ReplicatedItem::Property {
                    rep_index: lookup_rep_index(pawn_cache, "Health")?,
                    name: "Health".to_string(),
                    array_index: 0,
                    value: NetValue::Int(self.pawn.health.round() as i32),
                },
                prop_item(
                    pawn_cache,
                    "r_CurrentPropValues",
                    19,
                    NetValue::Float(self.pawn.health),
                )?,
            ],
        };
        let seq = self.next_pawn_seq();
        let bunch = ActorBunchCodec::encode_to_bunch(
            PLAYER_PAWN_CHANNEL_INDEX,
            seq,
            true,
            pawn_cache,
            &update,
        )?;
        Ok((actual_damage, bunch))
    }

    /// Verified hook into `combat.rs` hitbox collision: evaluates a dual-stage ray against the
    /// pawn's normalized cylinder + head hitbox anchored at `self.pawn.location`.
    pub fn evaluate_pawn_hit(
        &self,
        origin: [f32; 3],
        dir: [f32; 3],
        head_center_offset_z: f32,
    ) -> crate::combat::HitResult {
        let base = [
            self.pawn.location.x,
            self.pawn.location.y,
            self.pawn.location.z,
        ];
        let cylinder = crate::combat::CylinderHitbox::new(base, 45.0, 180.0);
        let head = crate::combat::HeadHitbox::new(
            [base[0], base[1], base[2] + head_center_offset_z],
            22.0,
        );
        let target =
            crate::combat::TargetHitbox::new_normalized(self.pawn.champion_id, cylinder, head);
        target.evaluate_ray_hit(origin, dir, None)
    }

    /// Generates a bunch that opens Actor Channel (`ACTOR_CHANNEL_INDEX = 3`) for `PlayerController`.
    /// Sets `bOpen = true, bReliable = true, ChSequence = 1, ChType = 2 (CHTYPE_Actor)`.
    pub fn open_channel_3(&mut self) -> Bunch {
        self.channel_opened = true;
        let payload = ReplicationPayload::OpenChannel {
            actor_id: self.controller.actor_id,
            channel_index: self.controller.channel_index,
        };
        let seq = self.next_actor_seq();
        Bunch::actor(seq, true, payload.encode())
    }

    /// Backward-compatibility alias for `open_channel_3`.
    pub fn open_channel_2(&mut self) -> Bunch {
        self.open_channel_3()
    }

    /// Generates possession bunch (`TgPlayerController_1 setplayer TgLocalPlayer_0`).
    pub fn possess_player_controller(&mut self) -> Bunch {
        self.player_possessed = true;
        let payload = ReplicationPayload::PossessPlayer {
            actor_id: self.controller.actor_id,
            controller_name: self.controller.controller_name.clone(),
            local_player_name: self.controller.local_player_name.clone(),
        };
        let seq = self.next_actor_seq();
        Bunch::actor(seq, false, payload.encode())
    }

    /// Spawns and replicates Fernando pawn (`TgPawn_Fernando`, `ChampionId::Fernando = 1026`)
    /// with Weapon Device ID 10774 (`DEVICE_FERNANDO_FLAME_LANCE`) and Team 0 (Order)
    /// at spawn coordinates `(0.0, 0.0, 100.0)`.
    pub fn spawn_fernando(&mut self) -> Bunch {
        self.pawn_spawned = true;
        let payload = ReplicationPayload::SpawnActor {
            actor_id: self.pawn.actor_id,
            champion_id: self.pawn.champion_id,
            weapon_device_id: self.pawn.weapon_device_id,
            team: self.pawn.team,
            class_name: self.pawn.class_name.clone(),
            location: self.pawn.location,
            rotation: self.pawn.rotation,
            health: self.pawn.health,
            max_health: self.pawn.max_health,
        };
        let seq = self.next_actor_seq();
        Bunch::actor(seq, false, payload.encode())
    }

    /// Replicates Fernando in-hand weapon device (`TgDevice_FernandoInhand_0`, Device ID 10774 / Flame Lance).
    pub fn spawn_fernando_weapon(&mut self) -> Bunch {
        self.weapon_spawned = true;
        let payload = ReplicationPayload::SpawnDevice {
            device_id: self.weapon_device.device_id,
            device_name: self.weapon_device.device_name.clone(),
            owner_pawn_id: self.weapon_device.owner_pawn_id,
        };
        let seq = self.next_actor_seq();
        Bunch::actor(seq, false, payload.encode())
    }

    /// Replicates bot opponent: `TgBot_Evie_0` / `TgPawn_Evie_0` on Channel 4.
    /// Sets `bOpen = true` only on the first call and increments Channel 4 `ChSequence` monotonically.
    pub fn spawn_bot_opponent(&mut self) -> Bunch {
        let is_open = !self.bot_spawned;
        self.bot_spawned = true;
        let payload = ReplicationPayload::SpawnBot {
            bot_id: self.bot_opponent.bot_id,
            bot_name: self.bot_opponent.bot_name.clone(),
            pawn_name: self.bot_opponent.pawn_name.clone(),
            champion_id: self.bot_opponent.champion_id,
            team: self.bot_opponent.team,
            location: self.bot_opponent.location,
            health: self.bot_opponent.health,
        };
        let data = payload.encode();
        let seq = self.next_bot_seq();
        Bunch::new(
            BunchHeader {
                ch_index: 4,
                ch_type: Ue3ChannelType::Actor,
                flags: BunchFlags {
                    b_open: is_open,
                    b_close: false,
                    b_reliable: true,
                    b_partial: false,
                },
                ch_sequence: seq,
            },
            data,
        )
    }

    /// Simulated/placeholder initial replication bunches (legacy/synthetic harness only).
    /// Note (`Claim 16` / `UNK-UDP-004`): Authentic `PComNetConn` UDP 7777 sessions MUST NOT
    /// emit these invented `ReplicationPayload` bytes on `NMT_MapLoaded (0x2A)` or `NMT_Join (0x09)`
    /// until `UNK-UDP-004` (`UActorChannel` bitstream) is verified from unencrypted Flight 036 / Oracle captures.
    pub fn initial_replication_bunches(&mut self) -> Vec<Bunch> {
        vec![
            self.open_channel_3(),
            self.possess_player_controller(),
            self.spawn_fernando(),
            self.spawn_fernando_weapon(),
            self.spawn_bot_opponent(),
            self.stream_baseline_delta(0.016),
        ]
    }

    /// Applies movement deltas to Fernando's pawn location and rotation, generating an update bunch.
    pub fn apply_movement_delta(
        &mut self,
        dx: f32,
        dy: f32,
        dz: f32,
        new_rotation: Option<Rotator>,
    ) -> Bunch {
        self.pawn.location.x += dx;
        self.pawn.location.y += dy;
        self.pawn.location.z += dz;
        if let Some(rot) = new_rotation {
            self.pawn.rotation = rot;
        }

        let payload = ReplicationPayload::UpdateTransform {
            actor_id: self.pawn.actor_id,
            location: self.pawn.location,
            rotation: self.pawn.rotation,
            velocity: self.pawn.velocity,
        };
        let seq = self.next_actor_seq();
        Bunch::actor(seq, false, payload.encode())
    }

    /// Streams baseline actor position/rotation delta so client can walk around Shooting Range.
    pub fn stream_baseline_delta(&mut self, _dt_seconds: f32) -> Bunch {
        let payload = ReplicationPayload::UpdateTransform {
            actor_id: self.pawn.actor_id,
            location: self.pawn.location,
            rotation: self.pawn.rotation,
            velocity: self.pawn.velocity,
        };
        let seq = self.next_actor_seq();
        Bunch::actor(seq, false, payload.encode())
    }
}

/// Parsed replication payload from Actor Channel.
#[derive(Debug, Clone, PartialEq)]
pub enum ReplicationPayload {
    OpenChannel {
        actor_id: u32,
        channel_index: u32,
    },
    PossessPlayer {
        actor_id: u32,
        controller_name: String,
        local_player_name: String,
    },
    SpawnActor {
        actor_id: u32,
        champion_id: ChampionId,
        weapon_device_id: u32,
        team: u8,
        class_name: String,
        location: Vector3,
        rotation: Rotator,
        health: f32,
        max_health: f32,
    },
    SpawnDevice {
        device_id: u32,
        device_name: String,
        owner_pawn_id: u32,
    },
    SpawnBot {
        bot_id: u32,
        bot_name: String,
        pawn_name: String,
        champion_id: ChampionId,
        team: u8,
        location: Vector3,
        health: f32,
    },
    UpdateTransform {
        actor_id: u32,
        location: Vector3,
        rotation: Rotator,
        velocity: Vector3,
    },
    Unknown(Vec<u8>),
}

impl ReplicationPayload {
    /// Serializes this replication payload to raw bytes.
    pub fn encode(&self) -> Vec<u8> {
        let mut data = Vec::new();
        match self {
            Self::OpenChannel {
                actor_id,
                channel_index,
            } => {
                data.push(REP_OP_OPEN_CHANNEL);
                data.write_u32::<LittleEndian>(*actor_id).unwrap();
                data.write_u32::<LittleEndian>(*channel_index).unwrap();
            }
            Self::PossessPlayer {
                actor_id,
                controller_name,
                local_player_name,
            } => {
                data.push(REP_OP_POSSESS);
                data.write_u32::<LittleEndian>(*actor_id).unwrap();
                let ctrl_bytes = controller_name.as_bytes();
                data.write_u16::<LittleEndian>(ctrl_bytes.len() as u16)
                    .unwrap();
                data.extend_from_slice(ctrl_bytes);
                let ply_bytes = local_player_name.as_bytes();
                data.write_u16::<LittleEndian>(ply_bytes.len() as u16)
                    .unwrap();
                data.extend_from_slice(ply_bytes);
            }
            Self::SpawnActor {
                actor_id,
                champion_id,
                weapon_device_id,
                team,
                class_name,
                location,
                rotation,
                health,
                max_health,
            } => {
                data.push(REP_OP_SPAWN_ACTOR);
                data.write_u32::<LittleEndian>(*actor_id).unwrap();
                data.write_u32::<LittleEndian>(*champion_id as u32).unwrap();
                data.write_u32::<LittleEndian>(*weapon_device_id).unwrap();
                data.push(*team);
                let class_bytes = class_name.as_bytes();
                data.write_u16::<LittleEndian>(class_bytes.len() as u16)
                    .unwrap();
                data.extend_from_slice(class_bytes);
                location.write_bytes(&mut data).unwrap();
                rotation.write_bytes(&mut data).unwrap();
                data.write_f32::<LittleEndian>(*health).unwrap();
                data.write_f32::<LittleEndian>(*max_health).unwrap();
            }
            Self::SpawnDevice {
                device_id,
                device_name,
                owner_pawn_id,
            } => {
                data.push(REP_OP_SPAWN_DEVICE);
                data.write_u32::<LittleEndian>(*device_id).unwrap();
                let dev_bytes = device_name.as_bytes();
                data.write_u16::<LittleEndian>(dev_bytes.len() as u16)
                    .unwrap();
                data.extend_from_slice(dev_bytes);
                data.write_u32::<LittleEndian>(*owner_pawn_id).unwrap();
            }
            Self::SpawnBot {
                bot_id,
                bot_name,
                pawn_name,
                champion_id,
                team,
                location,
                health,
            } => {
                data.push(REP_OP_SPAWN_BOT);
                data.write_u32::<LittleEndian>(*bot_id).unwrap();
                let b_bytes = bot_name.as_bytes();
                data.write_u16::<LittleEndian>(b_bytes.len() as u16)
                    .unwrap();
                data.extend_from_slice(b_bytes);
                let p_bytes = pawn_name.as_bytes();
                data.write_u16::<LittleEndian>(p_bytes.len() as u16)
                    .unwrap();
                data.extend_from_slice(p_bytes);
                data.write_u32::<LittleEndian>(*champion_id as u32).unwrap();
                data.push(*team);
                location.write_bytes(&mut data).unwrap();
                data.write_f32::<LittleEndian>(*health).unwrap();
            }
            Self::UpdateTransform {
                actor_id,
                location,
                rotation,
                velocity,
            } => {
                data.push(REP_OP_UPDATE_TRANSFORM);
                data.write_u32::<LittleEndian>(*actor_id).unwrap();
                location.write_bytes(&mut data).unwrap();
                rotation.write_bytes(&mut data).unwrap();
                velocity.write_bytes(&mut data).unwrap();
            }
            Self::Unknown(raw) => {
                data.extend_from_slice(raw);
            }
        }
        data
    }

    /// Serializes this replication payload into a UE3 `BitWriter` / `FBitWriter`.
    pub fn encode_bits(&self, writer: &mut BitWriter) -> Result<(), NetError> {
        let bytes = self.encode();
        writer.write_bytes(&bytes);
        Ok(())
    }

    /// Deserializes a replication payload from raw bytes.
    pub fn decode(bytes: &[u8]) -> std::io::Result<Self> {
        if bytes.is_empty() {
            return Ok(Self::Unknown(Vec::new()));
        }
        let mut cursor = Cursor::new(bytes);
        let opcode = cursor.read_u8()?;

        match opcode {
            REP_OP_OPEN_CHANNEL => {
                let actor_id = cursor.read_u32::<LittleEndian>()?;
                let channel_index = cursor.read_u32::<LittleEndian>()?;
                Ok(Self::OpenChannel {
                    actor_id,
                    channel_index,
                })
            }
            REP_OP_POSSESS => {
                let actor_id = cursor.read_u32::<LittleEndian>()?;
                let ctrl_len = cursor.read_u16::<LittleEndian>()? as usize;
                let mut ctrl_buf = vec![0u8; ctrl_len];
                cursor.read_exact(&mut ctrl_buf)?;
                let controller_name = String::from_utf8_lossy(&ctrl_buf).to_string();

                let ply_len = cursor.read_u16::<LittleEndian>()? as usize;
                let mut ply_buf = vec![0u8; ply_len];
                cursor.read_exact(&mut ply_buf)?;
                let local_player_name = String::from_utf8_lossy(&ply_buf).to_string();

                Ok(Self::PossessPlayer {
                    actor_id,
                    controller_name,
                    local_player_name,
                })
            }
            REP_OP_SPAWN_ACTOR => {
                let actor_id = cursor.read_u32::<LittleEndian>()?;
                let champ_raw = cursor.read_u32::<LittleEndian>()?;
                let champ_id = ChampionId::from_id(champ_raw);
                let weapon_device_id = cursor.read_u32::<LittleEndian>()?;
                let team = cursor.read_u8()?;

                let class_len = cursor.read_u16::<LittleEndian>()? as usize;
                let mut class_buf = vec![0u8; class_len];
                cursor.read_exact(&mut class_buf)?;
                let class_name = String::from_utf8_lossy(&class_buf).to_string();

                let location = Vector3::read_bytes(&mut cursor)?;
                let rotation = Rotator::read_bytes(&mut cursor)?;
                let health = cursor.read_f32::<LittleEndian>()?;
                let max_health = cursor.read_f32::<LittleEndian>()?;

                Ok(Self::SpawnActor {
                    actor_id,
                    champion_id: champ_id,
                    weapon_device_id,
                    team,
                    class_name,
                    location,
                    rotation,
                    health,
                    max_health,
                })
            }
            REP_OP_SPAWN_DEVICE => {
                let device_id = cursor.read_u32::<LittleEndian>()?;
                let dev_len = cursor.read_u16::<LittleEndian>()? as usize;
                let mut dev_buf = vec![0u8; dev_len];
                cursor.read_exact(&mut dev_buf)?;
                let device_name = String::from_utf8_lossy(&dev_buf).to_string();
                let owner_pawn_id = cursor.read_u32::<LittleEndian>()?;

                Ok(Self::SpawnDevice {
                    device_id,
                    device_name,
                    owner_pawn_id,
                })
            }
            REP_OP_SPAWN_BOT => {
                let bot_id = cursor.read_u32::<LittleEndian>()?;
                let b_len = cursor.read_u16::<LittleEndian>()? as usize;
                let mut b_buf = vec![0u8; b_len];
                cursor.read_exact(&mut b_buf)?;
                let bot_name = String::from_utf8_lossy(&b_buf).to_string();

                let p_len = cursor.read_u16::<LittleEndian>()? as usize;
                let mut p_buf = vec![0u8; p_len];
                cursor.read_exact(&mut p_buf)?;
                let pawn_name = String::from_utf8_lossy(&p_buf).to_string();

                let champ_raw = cursor.read_u32::<LittleEndian>()?;
                let champ_id = ChampionId::from_id(champ_raw);
                let team = cursor.read_u8()?;
                let location = Vector3::read_bytes(&mut cursor)?;
                let health = cursor.read_f32::<LittleEndian>()?;

                Ok(Self::SpawnBot {
                    bot_id,
                    bot_name,
                    pawn_name,
                    champion_id: champ_id,
                    team,
                    location,
                    health,
                })
            }
            REP_OP_UPDATE_TRANSFORM => {
                let actor_id = cursor.read_u32::<LittleEndian>()?;
                let location = Vector3::read_bytes(&mut cursor)?;
                let rotation = Rotator::read_bytes(&mut cursor)?;
                let velocity = Vector3::read_bytes(&mut cursor)?;
                Ok(Self::UpdateTransform {
                    actor_id,
                    location,
                    rotation,
                    velocity,
                })
            }
            _ => Ok(Self::Unknown(bytes.to_vec())),
        }
    }

    /// Deserializes a replication payload from a UE3 `BitReader` / `FBitReader`.
    pub fn decode_bits(reader: &mut BitReader) -> Result<Self, NetError> {
        let bits_left = reader.bits_left();
        let bytes_left = bits_left / 8;
        if bytes_left == 0 {
            return Ok(Self::Unknown(Vec::new()));
        }
        let raw = reader.read_bytes(bytes_left)?;
        Self::decode(&raw)
            .map_err(|e| NetError::BunchError(format!("Replication decode error: {}", e)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_fernando_spawn_constants() {
        assert_eq!(FERNANDO_CHAMPION_ID, 1026);
        assert_eq!(FERNANDO_PAWN_CLASS, "TgPawn_Fernando");
        assert_eq!(FERNANDO_SPAWN_X, 0.0);
        assert_eq!(FERNANDO_SPAWN_Y, 0.0);
        assert_eq!(FERNANDO_SPAWN_Z, 100.0);
        assert_eq!(FERNANDO_BASE_HEALTH, 4600.0);
        assert_eq!(DEVICE_FERNANDO_FLAME_LANCE, 10774);
        assert_eq!(FERNANDO_DEFAULT_TEAM, 0);
        assert_eq!(DEVICE_FERNANDO_INHAND, "TgDevice_FernandoInhand_0");
    }

    #[test]
    fn test_evie_bot_constants() {
        assert_eq!(EVIE_CHAMPION_ID, 1030);
        assert_eq!(EVIE_PAWN_CLASS, "TgPawn_Evie");
        assert_eq!(EVIE_BOT_CLASS, "TgBot_Evie");
        assert_eq!(EVIE_BASE_HEALTH, 1800.0);
        assert_eq!(EVIE_DEFAULT_TEAM, 1);
        assert_eq!(BOT_EVIE_NAME, "TgBot_Evie_0");
        assert_eq!(PAWN_EVIE_NAME, "TgPawn_Evie_0");
    }

    #[test]
    fn test_open_channel_3_bunch() {
        let mut session = ReplicationSession::new();
        assert!(!session.channel_opened);

        let bunch = session.open_channel_3();
        assert!(session.channel_opened);
        assert_eq!(bunch.header.ch_index, ACTOR_CHANNEL_INDEX);
        assert_eq!(bunch.header.ch_index, 3);
        assert_eq!(bunch.header.ch_sequence, 1);
        assert!(bunch.header.flags.b_open);
        assert!(bunch.header.flags.b_reliable);
        assert_eq!(bunch.header.ch_type, Ue3ChannelType::Actor);

        let parsed = ReplicationPayload::decode(&bunch.data).unwrap();
        match parsed {
            ReplicationPayload::OpenChannel {
                actor_id,
                channel_index,
            } => {
                assert_eq!(actor_id, 10);
                assert_eq!(channel_index, ACTOR_CHANNEL_INDEX);
            }
            other => panic!("Expected OpenChannel, got {:?}", other),
        }
    }

    #[test]
    fn test_possess_player_controller_bunch() {
        let mut session = ReplicationSession::new();
        let _ = session.open_channel_3();
        let possess_bunch = session.possess_player_controller();

        assert!(session.player_possessed);
        assert_eq!(possess_bunch.header.ch_index, ACTOR_CHANNEL_INDEX);
        assert_eq!(possess_bunch.header.ch_sequence, 2);
        assert!(!possess_bunch.header.flags.b_open);
        assert!(possess_bunch.header.flags.b_reliable);

        let parsed = ReplicationPayload::decode(&possess_bunch.data).unwrap();
        match parsed {
            ReplicationPayload::PossessPlayer {
                actor_id,
                controller_name,
                local_player_name,
            } => {
                assert_eq!(actor_id, 10);
                assert_eq!(controller_name, "TgPlayerController_1");
                assert_eq!(local_player_name, "TgLocalPlayer_0");
            }
            other => panic!("Expected PossessPlayer, got {:?}", other),
        }
    }

    #[test]
    fn test_spawn_fernando_and_weapon_bunch() {
        let mut session = ReplicationSession::new();
        let _ = session.open_channel_3();
        let spawn_bunch = session.spawn_fernando();
        let weapon_bunch = session.spawn_fernando_weapon();

        assert!(session.pawn_spawned);
        assert!(session.weapon_spawned);
        assert_eq!(spawn_bunch.header.ch_index, ACTOR_CHANNEL_INDEX);
        assert_eq!(weapon_bunch.header.ch_index, ACTOR_CHANNEL_INDEX);

        let spawn_parsed = ReplicationPayload::decode(&spawn_bunch.data).unwrap();
        match spawn_parsed {
            ReplicationPayload::SpawnActor {
                actor_id,
                champion_id,
                weapon_device_id,
                team,
                class_name,
                location,
                health,
                ..
            } => {
                assert_eq!(actor_id, 100);
                assert_eq!(champion_id, ChampionId::Fernando);
                assert_eq!(weapon_device_id, 10774);
                assert_eq!(team, 0);
                assert_eq!(class_name, "TgPawn_Fernando");
                assert_eq!(location.x, 0.0);
                assert_eq!(location.y, 0.0);
                assert_eq!(location.z, 100.0);
                assert_eq!(health, 4600.0);
            }
            other => panic!("Expected SpawnActor, got {:?}", other),
        }

        let weapon_parsed = ReplicationPayload::decode(&weapon_bunch.data).unwrap();
        match weapon_parsed {
            ReplicationPayload::SpawnDevice {
                device_id,
                device_name,
                owner_pawn_id,
            } => {
                assert_eq!(device_id, 10774);
                assert_eq!(device_name, "TgDevice_FernandoInhand_0");
                assert_eq!(owner_pawn_id, 100);
            }
            other => panic!("Expected SpawnDevice, got {:?}", other),
        }
    }

    #[test]
    fn test_spawn_bot_opponent_bunch() {
        let mut session = ReplicationSession::new();
        let bot_bunch = session.spawn_bot_opponent();

        assert!(session.bot_spawned);
        assert_eq!(bot_bunch.header.ch_index, 4);
        assert!(bot_bunch.header.flags.b_open);
        assert!(bot_bunch.header.flags.b_reliable);
        assert_eq!(bot_bunch.header.ch_type, Ue3ChannelType::Actor);

        let parsed = ReplicationPayload::decode(&bot_bunch.data).unwrap();
        match parsed {
            ReplicationPayload::SpawnBot {
                bot_id,
                bot_name,
                pawn_name,
                champion_id,
                team,
                location,
                health,
            } => {
                assert_eq!(bot_id, 200);
                assert_eq!(bot_name, "TgBot_Evie_0");
                assert_eq!(pawn_name, "TgPawn_Evie_0");
                assert_eq!(champion_id, ChampionId::Evie);
                assert_eq!(team, 1);
                assert_eq!(location.x, 500.0);
                assert_eq!(health, 1800.0);
            }
            other => panic!("Expected SpawnBot, got {:?}", other),
        }

        let bot_bunch_2 = session.spawn_bot_opponent();
        assert_eq!(bot_bunch_2.header.ch_index, 4);
        assert!(!bot_bunch_2.header.flags.b_open);
        assert_eq!(bot_bunch_2.header.ch_sequence, 2);
    }

    #[test]
    fn test_initial_replication_bunches_sequence() {
        let mut session = ReplicationSession::new();
        let bunches = session.initial_replication_bunches();
        assert_eq!(bunches.len(), 6);

        // Bunch 0: Open Channel 3
        assert_eq!(bunches[0].header.ch_index, 3);
        assert!(bunches[0].header.flags.b_open);
        assert_eq!(bunches[0].header.ch_sequence, 1);

        // Bunch 1: Possess TgPlayerController_1 -> TgLocalPlayer_0
        assert_eq!(bunches[1].header.ch_index, 3);
        assert_eq!(bunches[1].header.ch_sequence, 2);

        // Bunch 2: Spawn Fernando Pawn
        assert_eq!(bunches[2].header.ch_index, 3);
        assert_eq!(bunches[2].header.ch_sequence, 3);

        // Bunch 3: Spawn Fernando Weapon Device 10774
        assert_eq!(bunches[3].header.ch_index, 3);
        assert_eq!(bunches[3].header.ch_sequence, 4);

        // Bunch 4: Spawn Bot Evie on Channel 4
        assert_eq!(bunches[4].header.ch_index, 4);
        assert!(bunches[4].header.flags.b_open);

        // Bunch 5: Transform delta
        assert_eq!(bunches[5].header.ch_index, 3);
        assert_eq!(bunches[5].header.ch_sequence, 5);
    }

    #[test]
    fn test_bitwriter_fbitwriter_roundtrip() {
        let payload = ReplicationPayload::PossessPlayer {
            actor_id: 10,
            controller_name: "TgPlayerController_1".to_string(),
            local_player_name: "TgLocalPlayer_0".to_string(),
        };

        let mut writer = FBitWriter::with_capacity_bits(128);
        payload.encode_bits(&mut writer).unwrap();
        let bytes = writer.into_bytes();

        let mut reader = FBitReader::new(&bytes, bytes.len() * 8).unwrap();
        let decoded = ReplicationPayload::decode_bits(&mut reader).unwrap();
        assert_eq!(decoded, payload);
    }

    #[test]
    fn test_movement_delta_streaming() {
        let mut session = ReplicationSession::new();
        let _ = session.open_channel_2();
        let _ = session.spawn_fernando();

        // Move Fernando forward by 50 units in X and 20 in Y
        let move_bunch = session.apply_movement_delta(50.0, 20.0, 0.0, None);
        assert_eq!(session.pawn.location.x, 50.0);
        assert_eq!(session.pawn.location.y, 20.0);
        assert_eq!(session.pawn.location.z, 100.0);

        let parsed = ReplicationPayload::decode(&move_bunch.data).unwrap();
        match parsed {
            ReplicationPayload::UpdateTransform { location, .. } => {
                assert_eq!(location.x, 50.0);
                assert_eq!(location.y, 20.0);
                assert_eq!(location.z, 100.0);
            }
            other => panic!("Expected UpdateTransform, got {:?}", other),
        }
    }

    #[test]
    fn test_actor_sequence_wraps_mod_max_chsequence() {
        let mut session = ReplicationSession::new();
        session.actor_sequence = MAX_CHSEQUENCE - 1;

        let b_last = session.stream_baseline_delta(0.016);
        assert_eq!(b_last.header.ch_sequence, MAX_CHSEQUENCE - 1);
        assert_eq!(session.actor_sequence, 0);

        let b_wrap = session.stream_baseline_delta(0.016);
        assert_eq!(b_wrap.header.ch_sequence, 0);
        assert_eq!(session.actor_sequence, 1);

        let b_next = session.stream_baseline_delta(0.016);
        assert_eq!(b_next.header.ch_sequence, 1);
        assert_eq!(session.actor_sequence, 2);
    }

    fn verify_cap04_actor_channel_opens(schemas: &ActorReplicationSchemas) {
        let mut session = ReplicationSession::new();
        session.playable_pawn_mode = false;
        let bunches = session.open_real_actor_channels(schemas).unwrap();
        assert_eq!(bunches.len(), 9);
        assert!(session.real_channels_opened);

        let mut open_by_ch = BTreeMap::new();
        let mut followups_by_ch = BTreeMap::new();
        for b in &bunches {
            assert!(b.header.flags.b_reliable);
            assert_eq!(b.header.ch_type, Ue3ChannelType::Actor);
            let (cache, layout) = schemas
                .for_channel(b.header.ch_index)
                .expect("Channel schema must exist");
            let dec =
                ActorBunchCodec::decode_bunch(b, cache, b.header.flags.b_open.then_some(layout))
                    .expect("ActorBunchCodec must decode with 0 leftover bits");
            if b.header.flags.b_open {
                assert_eq!(b.header.ch_sequence, 1);
                open_by_ch.insert(b.header.ch_index, dec);
            } else {
                assert_eq!(b.header.ch_sequence, 2);
                followups_by_ch.insert(b.header.ch_index, dec);
            }
        }

        // ch=3: TgPlayerController open + HUD + 9 sublevels + ClientGotoState(Hard(920))
        let pc = open_by_ch.get(&PLAYER_CONTROLLER_CHANNEL_INDEX).unwrap();
        let pc_hdr = pc.open_header.as_ref().unwrap();
        assert_eq!(
            pc_hdr.object_ref,
            ObjectRef::Static(schemas.archetypes.tg_player_controller)
        );
        assert_eq!(pc_hdr.location, Some([-224.0, 0.0, 203.0]));
        assert_eq!(pc_hdr.net_player_index, Some(0));
        assert!(pc.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Bool(true), .. } if name == "bCollideWorld"
        )));
        assert!(pc.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Enum(2), .. } if name == "Role"
        )));
        assert!(pc.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Bool(true), .. } if name == "bNetOwner"
        )));
        let input_count = pc
            .items
            .iter()
            .filter(|it| {
                matches!(
                    it,
                    ReplicatedItem::Property { name, value: NetValue::Int(1), .. } if name == "r_bInputEnabled"
                )
            })
            .count();
        assert_eq!(input_count, 20);

        let rpc_names: Vec<&str> = pc
            .items
            .iter()
            .filter_map(|it| match it {
                ReplicatedItem::Rpc { name, .. } => Some(name.as_str()),
                _ => None,
            })
            .collect();
        let mut expected_rpcs = vec![
            "ClientSetReadyState",
            "ClientCapBandwidth",
            "ClientVoiceHandshakeComplete",
            "ClientSetHUD",
            "ClientSetSecondaryHUD",
        ];
        expected_rpcs.extend(std::iter::repeat_n("ClientUpdateLevelStreamingStatus", 9));
        expected_rpcs.extend([
            "ClientFlushLevelStreaming",
            "ClientSetOnlineStatus",
            "ClientStartNetworkedVoice",
            "ClientGotoState",
        ]);
        assert_eq!(rpc_names, expected_rpcs);

        assert!(pc.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Rpc { name, params, .. }
                if name == "ClientSetHUD"
                    && matches!(
                        params.first().and_then(|p| p.values.as_ref()).and_then(|v| v.first()),
                        Some(NetValue::Object(ObjectRef::Static(id))) if *id == schemas.archetypes.tg_hud
                    )
        )));
        assert!(pc.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Rpc { name, params, .. }
                if name == "ClientGotoState"
                    && matches!(
                        params.first().and_then(|p| p.values.as_ref()).and_then(|v| v.first()),
                        Some(NetValue::Name(NetName::Hardcoded(920)))
                    )
        )));

        // ch=3 follow-up: PRI + r_fServerTimeStamp
        let pc_followup = followups_by_ch
            .get(&PLAYER_CONTROLLER_CHANNEL_INDEX)
            .unwrap();
        assert!(pc_followup.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property {
                name,
                value: NetValue::Object(ObjectRef::DynamicChannel(80)),
                ..
            } if name == "PlayerReplicationInfo"
        )));
        assert!(pc_followup.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Float(_), .. } if name == "r_fServerTimeStamp"
        )));

        // ch=57: TgRepInfo_TaskForce
        let tf = open_by_ch.get(&TASK_FORCE_CHANNEL_INDEX).unwrap();
        assert_eq!(
            tf.open_header.as_ref().unwrap().object_ref,
            ObjectRef::Static(schemas.archetypes.tg_rep_info_task_force)
        );
        assert!(tf.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Int(1), .. } if name == "TeamIndex"
        )));
        assert!(tf.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Byte(1), .. } if name == "r_nTaskForce"
        )));

        // ch=4: Archway TgPawn_Fernando (unpossessed, NO Controller = chan(3))
        let pawn = open_by_ch.get(&PLAYER_PAWN_CHANNEL_INDEX).unwrap();
        let pawn_hdr = pawn.open_header.as_ref().unwrap();
        assert_eq!(
            pawn_hdr.object_ref,
            ObjectRef::Static(schemas.archetypes.tg_pawn_fernando)
        );
        assert_eq!(pawn_hdr.location, Some([1890.0, 239.0, 259.0]));
        assert_eq!(pawn_hdr.rotation, None);
        assert_eq!(pawn_hdr.net_player_index, None);
        assert!(!pawn.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, .. } if name == "Controller"
        )));
        assert!(pawn.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Bool(true), .. } if name == "bNetRelevant"
        )));
        assert!(pawn.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Rotator([0, 64512, 0]), .. } if name == "Rotation"
        )));
        assert!(pawn.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Enum(1), .. } if name == "Physics"
        )));
        assert!(pawn.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Int(4600), .. } if name == "Health"
        )));
        assert!(pawn.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Float(v), .. }
                if name == "r_fCachedMaxHealth" && (*v - 4600.0).abs() < f32::EPSILON
        )));
        assert!(pawn.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Int(12203), .. } if name == "r_nSkinId"
        )));
        assert!(pawn.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Int(13173), .. } if name == "r_nWeaponSkinId"
        )));
        assert!(pawn.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, array_index: 1, value: NetValue::Struct(_), .. }
                if name == "r_EquipDeviceInfo"
        )));

        // ch=4 follow-up: PlayerReplicationInfo = DynamicChannel(61)
        let pawn_followup = followups_by_ch.get(&PLAYER_PAWN_CHANNEL_INDEX).unwrap();
        assert!(pawn_followup.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property {
                name,
                value: NetValue::Object(ObjectRef::DynamicChannel(61)),
                ..
            } if name == "PlayerReplicationInfo"
        )));

        // ch=61: Bot TgRepInfo_Player ("Fernando")
        let bot_pri = open_by_ch.get(&BOT_PRI_CHANNEL_INDEX).unwrap();
        assert!(bot_pri.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Str(s), .. } if name == "PlayerName" && s == "Fernando"
        )));
        assert!(bot_pri.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Bool(true), .. } if name == "bBot"
        )));
        assert!(bot_pri.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property {
                name,
                value: NetValue::Object(ObjectRef::DynamicChannel(TASK_FORCE_CHANNEL_INDEX)),
                ..
            } if name == "Team"
        )));
        assert!(bot_pri.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property {
                name,
                value: NetValue::Object(ObjectRef::DynamicChannel(57)),
                ..
            } if name == "r_TaskForce"
        )));
        assert!(bot_pri.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property {
                name,
                value: NetValue::Object(ObjectRef::DynamicChannel(4)),
                ..
            } if name == "r_PawnOwner"
        )));

        // ch=80: Local TgRepInfo_Player
        let pri = open_by_ch.get(&PRI_CHANNEL_INDEX).unwrap();
        assert!(pri.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Str(s), .. } if name == "PlayerName" && s == "Player"
        )));
        assert!(pri.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Bool(true), .. } if name == "bIsSpectator"
        )));
        assert!(pri.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Bool(true), .. } if name == "bOnlySpectator"
        )));
        assert!(pri.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Int(256), .. } if name == "PlayerID"
        )));
        assert!(pri.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Int(500), .. } if name == "r_nCredits"
        )));
        assert!(pri.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Int(500), .. } if name == "r_nEarnedCredits"
        )));

        // ch=81: TgRepInfo_Game
        let gri = open_by_ch.get(&GRI_CHANNEL_INDEX).unwrap();
        assert!(gri.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Bool(true), .. } if name == "bMatchHasBegun"
        )));
        assert!(gri.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property {
                name,
                value: NetValue::Object(ObjectRef::Static(id)),
                ..
            } if name == "GameClass" && *id == schemas.archetypes.tg_game_paladins
        )));
        assert!(gri.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Enum(7), .. } if name == "r_GameType"
        )));
        assert!(gri.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Bool(true), .. }
                if name == "r_bLoadoutSelectionEnabled"
        )));
    }

    #[test]
    fn test_real_uactor_channel_open_bunches_hermetic_roundtrip() {
        let schemas = ActorReplicationSchemas::hermetic();
        assert!(!schemas.from_real_upk);
        assert_eq!(schemas.manifest.entries.len(), 9);
        assert_eq!(schemas.player_controller.max_index, 303);
        assert_eq!(schemas.pawn_fernando.max_index, 264);
        assert_eq!(schemas.rep_info_player.max_index, 150);
        assert_eq!(schemas.rep_info_game.max_index, 198);
        assert_eq!(schemas.rep_info_task_force.max_index, 42);
        assert_eq!(schemas.inventory_manager.max_index, 29);
        assert_eq!(schemas.device_fernando_inhand.max_index, 88);
        verify_cap04_actor_channel_opens(&schemas);
    }

    #[test]
    fn test_real_uactor_channel_schemas_from_real_upks_if_present() {
        let upk_dir = Path::new(
            "/mnt/fast_data/games/SteamLibrary/steamapps/common/Paladins/ChaosGame/CookedPCConsole",
        );
        if !upk_dir.join("TgGame.upk").exists() {
            return;
        }
        let schemas = ActorReplicationSchemas::from_upk_dir(upk_dir)
            .expect("from_upk_dir must succeed on real CookedPCConsole");
        assert!(schemas.from_real_upk);
        assert_eq!(schemas.manifest.entries.len(), 9);
        assert_eq!(schemas.player_controller.max_index, 303);
        assert_eq!(schemas.pawn_fernando.max_index, 264);
        assert_eq!(schemas.rep_info_player.max_index, 150);
        assert_eq!(schemas.rep_info_game.max_index, 198);
        assert_eq!(schemas.rep_info_task_force.max_index, 42);
        assert_eq!(schemas.inventory_manager.max_index, 29);
        assert_eq!(schemas.device_fernando_inhand.max_index, 88);
        assert_eq!(schemas.device_fernando_immortal.max_index, 89);
        assert_eq!(schemas.device_charge_fernando.max_index, 89);
        assert_eq!(schemas.device_emote.max_index, 89);
        assert_eq!(schemas.device_spray.max_index, 90);
        assert_eq!(schemas.device_mount.max_index, 90);
        assert_eq!(schemas.deploy_shield_fernando.max_index, 46);
        assert_eq!(schemas.rep_info_deployable.max_index, 45);
        assert_eq!(
            lookup_rep_index(&schemas.device_fernando_inhand, "ClientGivenTo").unwrap(),
            26
        );
        assert_eq!(
            lookup_rep_index(&schemas.device_fernando_inhand, "ServerStopFire").unwrap(),
            27
        );
        assert_eq!(
            lookup_rep_index(&schemas.device_fernando_inhand, "InterruptFiring").unwrap(),
            30
        );
        assert_eq!(
            lookup_rep_index(&schemas.device_fernando_inhand, "InterruptFiringServerOnly").unwrap(),
            31
        );
        assert_eq!(
            lookup_rep_index(&schemas.device_fernando_inhand, "ClientInterrupt").unwrap(),
            33
        );
        assert_eq!(
            lookup_rep_index(
                &schemas.device_fernando_inhand,
                "ServerQueueProjectileExplode"
            )
            .unwrap(),
            38
        );
        assert_eq!(
            lookup_rep_index(&schemas.device_fernando_inhand, "ServerStartFire").unwrap(),
            41
        );
        assert_eq!(
            lookup_rep_index(&schemas.device_fernando_inhand, "ServerForceStopFire").unwrap(),
            42
        );
        assert_eq!(
            lookup_rep_index(
                &schemas.device_fernando_inhand,
                "ClientUpdateResetAmmoRegenCounter"
            )
            .unwrap(),
            47
        );
        assert_eq!(
            lookup_rep_index(
                &schemas.device_fernando_inhand,
                "ClientValidateDelayedRegenAmmoResponse"
            )
            .unwrap(),
            56
        );
        assert_eq!(
            lookup_rep_index(
                &schemas.device_fernando_inhand,
                "ClientSyncAmmoGivenFromServer"
            )
            .unwrap(),
            57
        );
        assert_eq!(
            lookup_rep_index(&schemas.device_fernando_inhand, "OnCanceled").unwrap(),
            63
        );
        assert_eq!(
            lookup_rep_index(&schemas.device_fernando_inhand, "r_Deployable").unwrap(),
            73
        );
        assert_eq!(
            lookup_rep_index(&schemas.device_fernando_inhand, "r_eEquippedAt").unwrap(),
            84
        );
        assert_eq!(
            lookup_rep_index(&schemas.device_fernando_inhand, "r_nDeviceId").unwrap(),
            87
        );
        assert_eq!(
            lookup_rep_index(&schemas.pawn_fernando, "InvManager").unwrap(),
            28
        );
        assert_eq!(
            lookup_rep_index(&schemas.pawn_fernando, "GroundSpeed").unwrap(),
            41
        );
        assert_eq!(
            lookup_rep_index(&schemas.pawn_fernando, "ClientOnCrowdControlBreak").unwrap(),
            63
        );
        assert_eq!(
            lookup_rep_index(&schemas.pawn_fernando, "ClientSetActiveWeapon").unwrap(),
            73
        );
        assert_eq!(
            lookup_rep_index(&schemas.pawn_fernando, "r_bIsCCImmune").unwrap(),
            105
        );
        assert_eq!(
            lookup_rep_index(&schemas.pawn_fernando, "r_ShieldDisplayType").unwrap(),
            263
        );
        assert_eq!(
            lookup_rep_index(&schemas.rep_info_player, "r_nRequiredUltimateCharge").unwrap(),
            66
        );
        assert_eq!(
            lookup_rep_index(&schemas.rep_info_player, "r_nUltimateCharge").unwrap(),
            67
        );
        assert_eq!(
            lookup_rep_index(&schemas.rep_info_player, "r_fUltReadyInSecs").unwrap(),
            68
        );
        assert_eq!(
            lookup_rep_index(&schemas.rep_info_player, "r_bUltimateIsReady").unwrap(),
            109
        );
        assert_eq!(
            lookup_rep_index(&schemas.pawn_fernando, "r_bIsMounted").unwrap(),
            117
        );
        assert_eq!(
            lookup_rep_index(&schemas.device_mount, "ClientGiveUpMounting").unwrap(),
            88
        );
        assert_eq!(
            lookup_rep_index(&schemas.device_mount, "ClientStartMount").unwrap(),
            89
        );
        assert!(matches!(
            schemas
                .pawn_fernando
                .get(146)
                .map(|f| &f.kind),
            Some(NetFieldKind::Property {
                prop_type: NetPropertyType::Byte {
                    enum_count: Some(5)
                },
                array_dim: 49,
            })
        ));
        assert_eq!(immortal_net::actor_channel::enum_wire_bit_width(5), 2);
        assert_eq!(
            lookup_rep_index(&schemas.rep_info_game, "r_nGlobalLoadoutChangeOverride").unwrap(),
            94
        );
        assert_eq!(
            lookup_rep_index(&schemas.rep_info_game, "r_nGlobalItemPurchaseOverride").unwrap(),
            95
        );
        assert_eq!(
            lookup_rep_index(&schemas.rep_info_game, "r_nMissionTimerStateChange").unwrap(),
            115
        );
        assert_eq!(
            lookup_rep_index(&schemas.rep_info_game, "r_bAllowPlayerMountingAlways").unwrap(),
            131
        );
        assert_eq!(
            lookup_rep_index(&schemas.rep_info_game, "r_bCanSpoolUlt").unwrap(),
            164
        );
        assert_eq!(
            lookup_rep_index(&schemas.rep_info_game, "r_bUltimatesLocked").unwrap(),
            165
        );
        assert_eq!(
            lookup_rep_index(&schemas.rep_info_game, "r_bIntroPlayed").unwrap(),
            167
        );
        assert_eq!(
            lookup_rep_index(&schemas.rep_info_game, "r_eGameTimerState").unwrap(),
            192
        );
        assert_eq!(
            lookup_rep_index(&schemas.rep_info_game, "r_bIsMission").unwrap(),
            181
        );
        assert_eq!(
            lookup_rep_index(&schemas.effect_manager, "r_ManagedEffectList").unwrap(),
            25
        );
        assert_eq!(
            lookup_rep_index(&schemas.player_controller, "ServerPurchaseItem").unwrap(),
            165
        );
        // Verify dynamic resolution matches CAP-04 / CAP-05 TgGame NetIndex values
        let tg_base = schemas.manifest.get("TgGame").unwrap().object_base;
        assert_eq!(schemas.archetypes.tg_hud, tg_base + 45_835);
        assert_eq!(schemas.archetypes.tg_game_paladins, tg_base + 42_511);
        assert_eq!(schemas.archetypes.tg_rep_info_task_force, tg_base + 54_909);
        assert_eq!(
            schemas.archetypes.tg_inventory_manager_player,
            tg_base + 46_006
        );
        assert_eq!(
            schemas.archetypes.tg_device_fernando_inhand,
            tg_base + 26_696
        );
        assert_eq!(
            schemas.archetypes.tg_deploy_shield_fernando,
            tg_base + 22_046
        );
        assert_eq!(schemas.archetypes.tg_rep_info_deployable, tg_base + 54_174);
        verify_cap04_actor_channel_opens(&schemas);
        verify_flight041b_shield_and_immortal_with_schemas(&schemas);
        verify_flight041c_device_subclass_schemas(&schemas);
        verify_flight041h_ult_shield_mount_with_schemas(&schemas);
        verify_item_shop_and_gri_ult_flags(&schemas);
        verify_flight041j_gri_and_flame_lance_burn(&schemas);
        verify_flight041k_gri_and_shield_effect(&schemas);
        verify_flight041l_power_pool_sync(&schemas);
    }

    #[test]
    fn test_physics_and_combat_replication_hooks() {
        let schemas = ActorReplicationSchemas::hermetic();
        let mut session = ReplicationSession::new();
        session.pawn.velocity = Vector3::new(300.0, 0.0, -200.0);

        let move_bunch = session
            .step_physics_movement(&schemas, [0.0, 0.0, 1.0], true, 0.5)
            .unwrap();
        let decoded_move =
            ActorBunchCodec::decode_bunch(&move_bunch, &schemas.pawn_fernando, None).unwrap();
        assert!(decoded_move.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Vector(v), .. }
                if name == "Location" && (v[0] - 150.0).abs() < 1.0 && (v[2] - 100.0).abs() < 1.0
        )));

        let hit = session.evaluate_pawn_hit([-200.0, 0.0, 260.0], [1.0, 0.0, 0.0], 160.0);
        assert!(hit.struck);
        assert!(hit.is_headshot);

        // Immortal aura clamps Fernando's health at IMMORTAL_MIN_HEALTH_FLOOR (1500)
        let (_dmg, hp_bunch) = session
            .apply_combat_damage(&schemas, 10_000.0, true)
            .unwrap();
        let decoded_hp =
            ActorBunchCodec::decode_bunch(&hp_bunch, &schemas.pawn_fernando, None).unwrap();
        assert!(decoded_hp.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Int(1500), .. } if name == "Health"
        )));
    }

    #[test]
    fn test_client_start_cooldown_encodes_exact_40_bits_cap05() {
        let schemas = ActorReplicationSchemas::hermetic();
        let mut session = ReplicationSession::new();

        let b7 = session
            .encode_client_start_cooldown(50, &schemas, 7.0)
            .expect("encode 7.0s cooldown");
        assert_eq!(b7.num_bits, 40);
        assert_eq!(b7.data, vec![0xb0, 0x00, 0x00, 0xe0, 0x40]);

        let b10 = session
            .encode_client_start_cooldown(51, &schemas, 10.0)
            .expect("encode 10.0s cooldown");
        assert_eq!(b10.num_bits, 40);
        assert_eq!(b10.data, vec![0xb0, 0x00, 0x00, 0x20, 0x41]);
    }

    #[test]
    fn test_flight039_opens_all_12_tgdevice_channels_and_routes_abilities() {
        let schemas = ActorReplicationSchemas::hermetic();
        let world = WorldCollisionScene::hermetic();
        let mut session = ReplicationSession::new();
        let bunches = session.open_real_actor_channels(&schemas).unwrap();

        for spec in FERNANDO_DEVICE_SPECS {
            let b = bunches
                .iter()
                .find(|b| b.header.ch_index == spec.ch_index)
                .unwrap_or_else(|| panic!("missing open bunch for ch={}", spec.ch_index));
            assert!(b.header.flags.b_open);
            let decoded = ActorBunchCodec::decode_bunch(
                b,
                schemas.for_device_archetype(spec.archetype),
                Some(ActorSpawnLayout {
                    has_location: true,
                    has_rotation: false,
                    is_player_controller: false,
                }),
            )
            .unwrap_or_else(|e| panic!("decode failed on ch={}: {}", spec.ch_index, e));

            assert!(decoded.items.iter().any(|it| matches!(
                it,
                ReplicatedItem::Property { name, value: NetValue::Enum(v), .. }
                    if name == "r_eEquippedAt" && *v == spec.equipped_at
            )));
            assert!(decoded.items.iter().any(|it| matches!(
                it,
                ReplicatedItem::Property { name, value: NetValue::Int(v), .. }
                    if name == "r_nDeviceInstanceId" && *v == spec.device_instance_id
            )));
            assert!(decoded.items.iter().any(|it| matches!(
                it,
                ReplicatedItem::Rpc { name, .. } if name == "ClientInterrupt"
            )));
        }

        // Test Fireball (ch=50): ServerStartFire (prefire) -> ServerProjectileFire (cooldown) -> ServerAckProjectileSpawn -> ServerQueueProjectileExplode (damage)
        let fb_prefire = session
            .process_inbound_actor_bunch(
                50,
                &ActorBunch {
                    open_header: None,
                    items: vec![rpc_item(
                        &schemas.device_fernando_inhand,
                        "ServerStartFire",
                        vec![],
                    )
                    .unwrap()],
                },
                &schemas,
                &world,
            )
            .unwrap();
        assert!(fb_prefire.is_empty());

        let fb_proj = session
            .process_inbound_actor_bunch(
                50,
                &ActorBunch {
                    open_header: None,
                    items: vec![rpc_item(
                        &schemas.device_fernando_inhand,
                        "ServerProjectileFire",
                        vec![],
                    )
                    .unwrap()],
                },
                &schemas,
                &world,
            )
            .unwrap();
        assert_eq!(fb_proj[0].num_bits, 40);
        assert_eq!(fb_proj[0].data, vec![0xb0, 0x00, 0x00, 0xe0, 0x40]);

        let fb_ack = session
            .process_inbound_actor_bunch(
                50,
                &ActorBunch {
                    open_header: None,
                    items: vec![rpc_item(
                        &schemas.device_fernando_inhand,
                        "ServerAckProjectileSpawn",
                        vec![rpc_param("ClientFireRequestId", Some(vec![NetValue::Int(11)]))],
                    )
                    .unwrap()],
                },
                &schemas,
                &world,
            )
            .unwrap();
        assert!(fb_ack.is_empty());

        let fb_explode = session
            .process_inbound_actor_bunch(
                50,
                &ActorBunch {
                    open_header: None,
                    items: vec![rpc_item(
                        &schemas.device_fernando_inhand,
                        "ServerQueueProjectileExplode",
                        vec![
                            rpc_param("ClientFireRequestId", Some(vec![NetValue::Int(11)])),
                            rpc_param(
                                "Other",
                                Some(vec![NetValue::Object(ObjectRef::DynamicChannel(
                                    PLAYER_PAWN_CHANNEL_INDEX,
                                ))]),
                            ),
                        ],
                    )
                    .unwrap()],
                },
                &schemas,
                &world,
            )
            .unwrap();
        assert_eq!(fb_explode.len(), 2);
        assert!((session.archway_pawn.health - 4150.0).abs() < 1e-3);
        // Duplicate ClientFireRequestId does not double-damage
        let fb_dup = session
            .process_inbound_actor_bunch(
                50,
                &ActorBunch {
                    open_header: None,
                    items: vec![rpc_item(
                        &schemas.device_fernando_inhand,
                        "ServerQueueProjectileExplode",
                        vec![
                            rpc_param("ClientFireRequestId", Some(vec![NetValue::Int(11)])),
                            rpc_param(
                                "Other",
                                Some(vec![NetValue::Object(ObjectRef::DynamicChannel(
                                    PLAYER_PAWN_CHANNEL_INDEX,
                                ))]),
                            ),
                        ],
                    )
                    .unwrap()],
                },
                &schemas,
                &world,
            )
            .unwrap();
        assert!(fb_dup.is_empty());

        let chg_replies = session
            .process_inbound_actor_bunch(
                51,
                &ActorBunch {
                    open_header: None,
                    items: vec![rpc_item(
                        &schemas.device_fernando_inhand,
                        "ServerStartFire",
                        vec![],
                    )
                    .unwrap()],
                },
                &schemas,
                &world,
            )
            .unwrap();
        assert_eq!(chg_replies[0].num_bits, 40);
        assert_eq!(chg_replies[0].data, vec![0xb0, 0x00, 0x00, 0x20, 0x41]);

        let sh_replies = session
            .process_inbound_actor_bunch(
                55,
                &ActorBunch {
                    open_header: None,
                    items: vec![rpc_item(
                        &schemas.device_fernando_inhand,
                        "ServerStartFire",
                        vec![],
                    )
                    .unwrap()],
                },
                &schemas,
                &world,
            )
            .unwrap();
        assert!(session.shield_barrier.is_some());
        assert!(session.active_shield_channels.is_some());
        assert_eq!(sh_replies.len(), 7);
        assert!(sh_replies[0].header.flags.b_open);

        let _ = session
            .process_inbound_actor_bunch(
                49,
                &ActorBunch {
                    open_header: None,
                    items: vec![rpc_item(
                        &schemas.device_fernando_inhand,
                        "ServerStartFire",
                        vec![],
                    )
                    .unwrap()],
                },
                &schemas,
                &world,
            )
            .unwrap();
        assert!(session.immortal_active);
    }

    #[test]
    fn test_flight041a_archway_damage_charge_and_flame_lance_regen() {
        let schemas = ActorReplicationSchemas::hermetic();
        let world = WorldCollisionScene::hermetic();
        let mut session = ReplicationSession::new();
        session.open_real_actor_channels(&schemas).unwrap();

        // 1. Charge (ch=51) hitting archway Fernando
        let target_x = session.archway_pawn.location.x;
        let target_y = session.archway_pawn.location.y;
        let target_z = session.archway_pawn.location.z;
        let chg_replies = session
            .process_inbound_actor_bunch(
                51,
                &ActorBunch {
                    open_header: None,
                    items: vec![rpc_item(
                        &schemas.device_fernando_inhand,
                        "ServerStartFire",
                        vec![
                            rpc_param("StartTraceX", Some(vec![NetValue::Float(target_x - 300.0)])),
                            rpc_param("StartTraceY", Some(vec![NetValue::Float(target_y)])),
                            rpc_param("StartTraceZ", Some(vec![NetValue::Float(target_z)])),
                            rpc_param("EndTraceX", Some(vec![NetValue::Float(target_x + 100.0)])),
                            rpc_param("EndTraceY", Some(vec![NetValue::Float(target_y)])),
                            rpc_param("EndTraceZ", Some(vec![NetValue::Float(target_z)])),
                        ],
                    )
                    .unwrap()],
                },
                &schemas,
                &world,
            )
            .unwrap();
        assert_eq!(chg_replies.len(), 3); // cooldown + ch=4 + ch=61
        assert!((session.archway_pawn.health - 4400.0).abs() < 1e-3);
        let decoded_ch4 =
            ActorBunchCodec::decode_bunch(&chg_replies[1], &schemas.pawn_fernando, None).unwrap();
        assert!(decoded_ch4.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Int(4400), .. } if name == "Health"
        )));
        assert!(decoded_ch4.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, array_index: 19, value: NetValue::Float(v), .. }
                if name == "r_CurrentPropValues" && (*v - 4400.0).abs() < 1e-3
        )));
        let ctrl = session.take_pending_control_messages();
        assert_eq!(ctrl.len(), 1);

        // 2. Flame Lance (ch=48) single decrement (-2) & single impact per ClientFireRequestId
        let start_fire = rpc_item(
            &schemas.device_fernando_inhand,
            "ServerStartFire",
            vec![
                rpc_param("ClientFireRequestId", Some(vec![NetValue::Int(77)])),
                rpc_param(
                    "MovementClientLoc",
                    Some(vec![NetValue::Vector([target_x - 200.0, target_y, target_z])]),
                ),
                rpc_param("StartTraceX", Some(vec![NetValue::Float(target_x - 200.0)])),
                rpc_param("StartTraceY", Some(vec![NetValue::Float(target_y)])),
                rpc_param("EndTraceX", Some(vec![NetValue::Float(target_x)])),
                rpc_param("EndTraceY", Some(vec![NetValue::Float(target_y)])),
            ],
        )
        .unwrap();
        let impact_rpc = rpc_item(
            &schemas.device_fernando_inhand,
            "ServerInstantFireSingleImpact",
            vec![
                rpc_param("ClientFireRequestId", Some(vec![NetValue::Int(77)])),
                rpc_param(
                    "MovementClientLoc",
                    Some(vec![NetValue::Vector([target_x - 200.0, target_y, target_z])]),
                ),
                rpc_param("StartTraceX", Some(vec![NetValue::Float(target_x - 200.0)])),
                rpc_param("StartTraceY", Some(vec![NetValue::Float(target_y)])),
                rpc_param("EndTraceX", Some(vec![NetValue::Float(target_x)])),
                rpc_param("EndTraceY", Some(vec![NetValue::Float(target_y)])),
            ],
        )
        .unwrap();
        let _ = session
            .process_inbound_actor_bunch(
                48,
                &ActorBunch {
                    open_header: None,
                    items: vec![start_fire, impact_rpc],
                },
                &schemas,
                &world,
            )
            .unwrap();
        assert_eq!(session.flame_lance_ammo, 98);
        assert!((session.archway_pawn.health - 4365.0).abs() < 1e-3);

        // 3. Stop fire & delayed ammo regen after 0.55s at 100 ammo/sec + ServerValidateDelayedRegenAmmoTransaction
        let _ = session
            .process_inbound_actor_bunch(
                48,
                &ActorBunch {
                    open_header: None,
                    items: vec![rpc_item(
                        &schemas.device_fernando_inhand,
                        "ServerStopFire",
                        vec![],
                    )
                    .unwrap()],
                },
                &schemas,
                &world,
            )
            .unwrap();
        let stop_t = session.flame_lance_stop_time_secs.unwrap();
        let pre_regen = session.tick_combat(stop_t + 0.40, &schemas).unwrap();
        assert!(!pre_regen
            .iter()
            .any(|b| b.header.ch_index == FLAME_LANCE_CHANNEL_INDEX));
        assert_eq!(session.flame_lance_ammo, 98);

        let tx_replies = session
            .process_inbound_actor_bunch(
                48,
                &ActorBunch {
                    open_header: None,
                    items: vec![rpc_item(
                        &schemas.device_fernando_inhand,
                        "ServerValidateDelayedRegenAmmoTransaction",
                        vec![
                            rpc_param("nTransactionID", Some(vec![NetValue::Int(1)])),
                            rpc_param("nAmmoChanged", Some(vec![NetValue::Int(1)])),
                            rpc_param("bInitiateNewTransactionForRegen", Some(vec![NetValue::Bool(true)])),
                        ],
                    )
                    .unwrap()],
                },
                &schemas,
                &world,
            )
            .unwrap();
        assert_eq!(session.flame_lance_ammo, 99);
        assert_eq!(tx_replies.len(), 3); // response RPC + ch=48 + ch=5

        let regen_bunches = session.tick_combat(stop_t + 0.65, &schemas).unwrap();
        assert_eq!(regen_bunches.len(), 2);
        assert_eq!(session.flame_lance_ammo, 100);
    }

    #[test]
    fn test_flight041a_delayed_regen_ammo_tx_monotonic_and_mid_fire_guard() {
        let schemas = ActorReplicationSchemas::hermetic();
        let world = WorldCollisionScene::hermetic();
        let mut session = ReplicationSession::new();
        session.open_real_actor_channels(&schemas).unwrap();

        let fire_bunch = |req_id: i32| ActorBunch {
            open_header: None,
            items: vec![rpc_item(
                &schemas.device_fernando_inhand,
                "ServerStartFire",
                vec![rpc_param(
                    "ClientFireRequestId",
                    Some(vec![NetValue::Int(req_id)]),
                )],
            )
            .unwrap()],
        };
        let stop_bunch = || ActorBunch {
            open_header: None,
            items: vec![
                rpc_item(&schemas.device_fernando_inhand, "ServerStopFire", vec![]).unwrap(),
            ],
        };
        let tx_bunch = |tx_id: i32, changed: i32, init: bool| ActorBunch {
            open_header: None,
            items: vec![rpc_item(
                &schemas.device_fernando_inhand,
                "ServerValidateDelayedRegenAmmoTransaction",
                vec![
                    rpc_param("nTransactionID", Some(vec![NetValue::Int(tx_id)])),
                    rpc_param("nAmmoChanged", Some(vec![NetValue::Int(changed)])),
                    rpc_param(
                        "bInitiateNewTransactionForRegen",
                        Some(vec![NetValue::Bool(init)]),
                    ),
                ],
            )
            .unwrap()],
        };

        // (a) Late ServerValidateDelayedRegenAmmoTransaction after tick_combat already reached 100
        //     must NOT rewind flame_lance_ammo backwards and must keep stop_time_secs == None.
        session
            .process_inbound_actor_bunch(48, &fire_bunch(101), &schemas, &world)
            .unwrap();
        session
            .process_inbound_actor_bunch(48, &fire_bunch(102), &schemas, &world)
            .unwrap();
        assert_eq!(session.flame_lance_ammo, 96);

        session
            .process_inbound_actor_bunch(48, &stop_bunch(), &schemas, &world)
            .unwrap();
        let stop_t1 = session.flame_lance_stop_time_secs.unwrap();
        let full_regen = session.tick_combat(stop_t1 + 0.70, &schemas).unwrap();
        assert_eq!(full_regen.len(), 2);
        assert_eq!(session.flame_lance_ammo, 100);
        assert!(session.flame_lance_stop_time_secs.is_none());

        let late_tx = session
            .process_inbound_actor_bunch(48, &tx_bunch(11, 2, false), &schemas, &world)
            .unwrap();
        assert_eq!(session.flame_lance_ammo, 100);
        assert!(session.flame_lance_stop_time_secs.is_none());
        assert_eq!(session.flame_lance_regen_accum, 0.0);
        assert_eq!(late_tx.len(), 3);
        let late_ammo =
            ActorBunchCodec::decode_bunch(&late_tx[1], &schemas.device_fernando_inhand, None)
                .unwrap();
        assert!(late_ammo.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Int(100), .. }
                if name == "r_nAmmoClipCount"
        )));

        // (b) In-flight ServerValidateDelayedRegenAmmoTransaction while flame_lance_firing == true
        //     must NOT mutate flame_lance_ammo and must reply with validated = 0.
        session
            .process_inbound_actor_bunch(48, &fire_bunch(103), &schemas, &world)
            .unwrap();
        session
            .process_inbound_actor_bunch(48, &fire_bunch(104), &schemas, &world)
            .unwrap();
        assert_eq!(session.flame_lance_ammo, 96);
        session
            .process_inbound_actor_bunch(48, &stop_bunch(), &schemas, &world)
            .unwrap();
        assert_eq!(session.flame_lance_ammo_at_stop, 96);

        // Resume firing so flame_lance_firing == true and ammo drops to 94
        session
            .process_inbound_actor_bunch(48, &fire_bunch(105), &schemas, &world)
            .unwrap();
        assert!(session.flame_lance_firing);
        assert_eq!(session.flame_lance_ammo, 94);

        let mid_fire_tx = session
            .process_inbound_actor_bunch(48, &tx_bunch(12, 4, true), &schemas, &world)
            .unwrap();
        assert_eq!(session.flame_lance_ammo, 94);
        assert_eq!(mid_fire_tx.len(), 1);
        let mid_fire_resp =
            ActorBunchCodec::decode_bunch(&mid_fire_tx[0], &schemas.device_fernando_inhand, None)
                .unwrap();
        assert!(mid_fire_resp.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Rpc { name, params, .. }
                if name == "ClientValidateDelayedRegenAmmoResponse"
                    && matches!(find_rpc_param(params, "nTransactionID"), Some(NetValue::Int(12)))
                    && matches!(find_rpc_param(params, "nAmmoChanged"), Some(NetValue::Int(0)))
        )));

        // (c) ServerValidateDelayedRegenAmmoTransaction bringing ammo to 100 clears
        //     flame_lance_stop_time_secs and flame_lance_regen_accum.
        session
            .process_inbound_actor_bunch(48, &stop_bunch(), &schemas, &world)
            .unwrap();
        assert!(!session.flame_lance_firing);
        assert_eq!(session.flame_lance_ammo, 94);
        let stop_t2 = session.flame_lance_stop_time_secs.unwrap();
        // Partially advance regen accumulator (< 1 whole ammo) so accum > 0 while ammo stays 94
        assert!(session.tick_combat(stop_t2 + 0.555, &schemas).unwrap().is_empty());
        assert!(session.flame_lance_regen_accum > 0.0);
        assert!(session.flame_lance_stop_time_secs.is_some());

        let fill_tx = session
            .process_inbound_actor_bunch(48, &tx_bunch(13, 6, false), &schemas, &world)
            .unwrap();
        assert_eq!(session.flame_lance_ammo, 100);
        assert!(session.flame_lance_stop_time_secs.is_none());
        assert_eq!(session.flame_lance_regen_accum, 0.0);
        assert_eq!(fill_tx.len(), 3);
        let fill_resp =
            ActorBunchCodec::decode_bunch(&fill_tx[0], &schemas.device_fernando_inhand, None)
                .unwrap();
        assert!(fill_resp.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Rpc { name, params, .. }
                if name == "ClientValidateDelayedRegenAmmoResponse"
                    && matches!(find_rpc_param(params, "nTransactionID"), Some(NetValue::Int(13)))
                    && matches!(find_rpc_param(params, "nAmmoChanged"), Some(NetValue::Int(6)))
        )));
    }

    #[test]
    fn test_tg_rep_device_state_2bit_alignment_with_shield_display_type() {
        let schemas = ActorReplicationSchemas::hermetic();
        let pawn_cache = &schemas.pawn_fernando;
        let bunch = ActorBunchCodec::encode_to_bunch(
            PLAYABLE_PAWN_CHANNEL_INDEX,
            1,
            true,
            pawn_cache,
            &ActorBunch {
                open_header: None,
                items: vec![
                    prop_item(
                        pawn_cache,
                        "r_ReplicatedDeviceState",
                        FERNANDO_SHIELD_DEVICE_SLOT,
                        NetValue::Enum(RDS_INACTIVE),
                    )
                    .unwrap(),
                    prop_item(pawn_cache, "r_ShieldDisplayType", 0, NetValue::Int(0)).unwrap(),
                ],
            },
        )
        .unwrap();

        // Exact bit accounting (SerializeInt(val, max) uses variable bits when val + high_bit < max):
        // - rep_index 146 with max 264 -> 8 bits (146 + 256 >= 264)
        // - array_index 16 -> 8 bits
        // - RDS_INACTIVE (0) with enum_count=5 -> fixed 2 bits via SerializeBits(2) (`00`, NOT 3 bits `000`!)
        // - rep_index 263 with max 264 -> 9 bits (263 = 7 + 256, 7 + 256 < 264)
        // - r_ShieldDisplayType (0i32) -> 32 bits
        let mut expected_w = BitWriter::new();
        expected_w.write_int(146, 264).unwrap();
        let after_rep1 = expected_w.num_bits();
        expected_w.write_u8(16);
        let before_enum = expected_w.num_bits();
        expected_w.write_bits(&[0], 2).unwrap();
        let after_enum = expected_w.num_bits();
        assert_eq!(after_enum - before_enum, 2, "RDS_INACTIVE must encode in exactly 2 bits");
        expected_w.write_int(263, 264).unwrap();
        expected_w.write_i32(0);
        assert_eq!(bunch.num_bits, expected_w.num_bits());
        assert_eq!(bunch.data, expected_w.into_bytes());

        // Inspect raw bits at [before_enum..after_enum] to confirm exact `00` encoding
        let mut reader = BitReader::new(&bunch.data, bunch.num_bits).unwrap();
        assert_eq!(reader.read_int(264).unwrap(), 146);
        assert_eq!(reader.position(), after_rep1);
        assert_eq!(reader.read_u8().unwrap(), 16);
        assert!(!reader.read_bit().unwrap());
        assert!(!reader.read_bit().unwrap());
        assert_eq!(reader.position(), after_enum);

        // Full ActorBunchCodec decode must consume all bits with 0 leftover
        let decoded = ActorBunchCodec::decode_bunch(&bunch, pawn_cache, None).unwrap();
        assert_eq!(decoded.items.len(), 2);
        assert!(matches!(
            &decoded.items[0],
            ReplicatedItem::Property {
                rep_index: 146,
                name,
                array_index: 16,
                value: NetValue::Enum(0),
            } if name == "r_ReplicatedDeviceState"
        ));
        assert!(matches!(
            &decoded.items[1],
            ReplicatedItem::Property {
                rep_index: 263,
                name,
                array_index: 0,
                value: NetValue::Int(0),
            } if name == "r_ShieldDisplayType"
        ));
    }

    fn verify_flight041b_shield_and_immortal_with_schemas(schemas: &ActorReplicationSchemas) {
        let world = WorldCollisionScene::hermetic();
        let mut session = ReplicationSession::new();
        let open_bunches = session.open_real_actor_channels(schemas).unwrap();

        // 1. Local PRI open bunch (ch=80) replicates r_nRequiredUltimateCharge=100 & r_nUltimateCharge=100
        let pri_open = open_bunches
            .iter()
            .find(|b| b.header.ch_index == PRI_CHANNEL_INDEX && b.header.flags.b_open)
            .expect("missing ch=80 open bunch");
        let (_, pri_layout) = schemas.for_channel(PRI_CHANNEL_INDEX).unwrap();
        let pri_dec =
            ActorBunchCodec::decode_bunch(pri_open, &schemas.rep_info_player, Some(pri_layout))
                .unwrap();
        assert!(pri_dec.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property {
                name,
                value: NetValue::Object(ObjectRef::DynamicChannel(TASK_FORCE_CHANNEL_INDEX)),
                ..
            } if name == "Team"
        )));
        assert!(pri_dec.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Int(100), .. }
                if name == "r_nRequiredUltimateCharge"
        )));
        assert!(pri_dec.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Int(100), .. }
                if name == "r_nUltimateCharge"
        )));

        // 1b. Bot PRI open bunch (ch=61) in playable_pawn_mode replicates Team=ENEMY_TASK_FORCE_CHANNEL_INDEX (70)
        let bot_pri_open = open_bunches
            .iter()
            .find(|b| b.header.ch_index == BOT_PRI_CHANNEL_INDEX && b.header.flags.b_open)
            .expect("missing ch=61 open bunch");
        let (_, bot_pri_layout) = schemas.for_channel(BOT_PRI_CHANNEL_INDEX).unwrap();
        let bot_pri_dec = ActorBunchCodec::decode_bunch(
            bot_pri_open,
            &schemas.rep_info_player,
            Some(bot_pri_layout),
        )
        .unwrap();
        assert!(bot_pri_dec.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property {
                name,
                value: NetValue::Object(ObjectRef::DynamicChannel(ENEMY_TASK_FORCE_CHANNEL_INDEX)),
                ..
            } if name == "Team"
        )));

        // 2. E Immortal cast (ch=49 ServerStartFire)
        let imm_start = session
            .process_inbound_actor_bunch(
                49,
                &ActorBunch {
                    open_header: None,
                    items: vec![rpc_item(
                        &schemas.device_fernando_inhand,
                        "ServerStartFire",
                        vec![],
                    )
                    .unwrap()],
                },
                schemas,
                &world,
            )
            .unwrap();
        assert!(session.immortal_active);
        assert_eq!(session.ultimate_charge, 0);
        let exp = session
            .immortal_expires_at_secs
            .expect("immortal_expires_at_secs set");
        assert_eq!(imm_start.len(), 2);
        assert_eq!(imm_start[0].header.ch_index, PLAYABLE_PAWN_CHANNEL_INDEX);
        assert_eq!(imm_start[1].header.ch_index, PRI_CHANNEL_INDEX);

        let ch5_start =
            ActorBunchCodec::decode_bunch(&imm_start[0], &schemas.pawn_fernando, None).unwrap();
        assert!(ch5_start
            .items
            .iter()
            .any(|it| matches!(it, ReplicatedItem::Rpc { name, .. } if name == "ClientOnCrowdControlBreak")));
        assert!(ch5_start.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Float(v), .. }
                if name == "GroundSpeed" && (*v - 175.0).abs() < 1e-3
        )));
        assert!(ch5_start.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, array_index: 2, value: NetValue::Enum(RDS_FIRING), .. }
                if name == "r_ReplicatedDeviceState"
        )));
        assert!(ch5_start.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Bool(true), .. }
                if name == "r_bIsCCImmune"
        )));

        let ch80_zero =
            ActorBunchCodec::decode_bunch(&imm_start[1], &schemas.rep_info_player, None).unwrap();
        assert!(ch80_zero.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Int(0), .. }
                if name == "r_nUltimateCharge"
        )));

        // While Immortal is active: duplicate ServerStartFire is an idempotent no-op without resetting expiry
        let dup_imm_start = session
            .process_inbound_actor_bunch(
                49,
                &ActorBunch {
                    open_header: None,
                    items: vec![rpc_item(
                        &schemas.device_fernando_inhand,
                        "ServerStartFire",
                        vec![],
                    )
                    .unwrap()],
                },
                schemas,
                &world,
            )
            .unwrap();
        assert!(dup_imm_start.is_empty());
        assert!(session.immortal_active);
        assert_eq!(session.immortal_expires_at_secs, Some(exp));

        // While Immortal is active: no expiry before exp, no passive or damage ult recharge
        assert!(session.tick_combat(exp - 1.0, schemas).unwrap().is_empty());
        assert!(session.immortal_active);
        assert_eq!(session.ultimate_charge, 0);
        let dmg_while_imm = session
            .apply_archway_combat_damage(schemas, 250.0, DEVICE_FERNANDO_FLAME_LANCE)
            .unwrap();
        assert_eq!(dmg_while_imm.len(), 2);
        assert_eq!(session.ultimate_charge, 0);

        // At exp (+4.0s): Immortal expires cleanly, restoring GroundSpeed=350, RDS_INACTIVE, CCImmune=false
        let exp_bunches = session.tick_combat(exp, schemas).unwrap();
        assert!(!session.immortal_active);
        assert!(session.immortal_expires_at_secs.is_none());
        assert_eq!(session.ultimate_charge, 0);
        assert_eq!(exp_bunches.len(), 1);
        assert_eq!(exp_bunches[0].header.ch_index, PLAYABLE_PAWN_CHANNEL_INDEX);
        let ch5_end =
            ActorBunchCodec::decode_bunch(&exp_bunches[0], &schemas.pawn_fernando, None).unwrap();
        assert!(ch5_end.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Float(v), .. }
                if name == "GroundSpeed" && (*v - 350.0).abs() < 1e-3
        )));
        assert!(ch5_end.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, array_index: 2, value: NetValue::Enum(RDS_INACTIVE), .. }
                if name == "r_ReplicatedDeviceState"
        )));
        assert!(ch5_end.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Bool(false), .. }
                if name == "r_bIsCCImmune"
        )));

        // After expiry while ultimate_charge < required_ultimate_charge: ServerStartFire is rejected (0 bunches)
        let uncharged_imm_start = session
            .process_inbound_actor_bunch(
                49,
                &ActorBunch {
                    open_header: None,
                    items: vec![rpc_item(
                        &schemas.device_fernando_inhand,
                        "ServerStartFire",
                        vec![],
                    )
                    .unwrap()],
                },
                schemas,
                &world,
            )
            .unwrap();
        assert!(uncharged_imm_start.is_empty());
        assert!(!session.immortal_active);
        assert!(session.immortal_expires_at_secs.is_none());

        // Passive ult recharge (+1 per 2.0s)
        assert!(session.tick_combat(exp + 1.5, schemas).unwrap().is_empty());
        assert_eq!(session.ultimate_charge, 0);
        let pass1 = session.tick_combat(exp + 2.0, schemas).unwrap();
        assert_eq!(session.ultimate_charge, 1);
        assert_eq!(pass1.len(), 2);
        assert_eq!(pass1[0].header.ch_index, PRI_CHANNEL_INDEX);
        assert_eq!(pass1[1].header.ch_index, PLAYABLE_PAWN_CHANNEL_INDEX);
        let pass1_dec =
            ActorBunchCodec::decode_bunch(&pass1[0], &schemas.rep_info_player, None).unwrap();
        assert!(pass1_dec.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Int(1), .. }
                if name == "r_nUltimateCharge"
        )));

        // Damage ult recharge (+1 per 100.0 damage dealt)
        let dmg_res = session
            .apply_archway_combat_damage(schemas, 450.0, 11481)
            .unwrap();
        assert_eq!(session.ultimate_charge, 5);
        assert!((session.ult_damage_accum - 50.0).abs() < 1e-3);
        assert_eq!(dmg_res.len(), 4);
        assert_eq!(dmg_res[2].header.ch_index, PRI_CHANNEL_INDEX);
        assert_eq!(dmg_res[3].header.ch_index, PLAYABLE_PAWN_CHANNEL_INDEX);
        let dmg_ult_dec =
            ActorBunchCodec::decode_bunch(&dmg_res[2], &schemas.rep_info_player, None).unwrap();
        assert!(dmg_ult_dec.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Int(5), .. }
                if name == "r_nUltimateCharge"
        )));

        let dmg_res2 = session
            .apply_archway_combat_damage(schemas, 50.0, DEVICE_FERNANDO_FLAME_LANCE)
            .unwrap();
        assert_eq!(session.ultimate_charge, 6);
        assert_eq!(dmg_res2.len(), 4);

        // 3. RMB Shield activation (ch=55 ServerStartFire)
        let sh_open = session
            .process_inbound_actor_bunch(
                55,
                &ActorBunch {
                    open_header: None,
                    items: vec![rpc_item(
                        &schemas.device_fernando_inhand,
                        "ServerStartFire",
                        vec![],
                    )
                    .unwrap()],
                },
                schemas,
                &world,
            )
            .unwrap();
        assert_eq!(session.active_shield_channels, Some((90, 91, 92)));
        assert!(session.shield_barrier.is_some());
        assert_eq!(sh_open.len(), 7);

        let spawn_layout = ActorSpawnLayout {
            has_location: true,
            has_rotation: false,
            is_player_controller: false,
        };
        // 3a. OPEN shield_ch (90)
        assert_eq!(sh_open[0].header.ch_index, 90);
        assert!(sh_open[0].header.flags.b_open);
        assert_eq!(sh_open[0].header.ch_sequence, 1);
        let dec_shield = ActorBunchCodec::decode_bunch(
            &sh_open[0],
            &schemas.deploy_shield_fernando,
            Some(spawn_layout),
        )
        .unwrap();
        assert_eq!(
            dec_shield.open_header.as_ref().unwrap().object_ref,
            ObjectRef::Static(schemas.archetypes.tg_deploy_shield_fernando)
        );
        assert!(dec_shield.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Bool(true), .. }
                if name == "bHardAttach"
        )));
        assert!(dec_shield.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property {
                name,
                value: NetValue::Object(ObjectRef::DynamicChannel(PLAYABLE_PAWN_CHANNEL_INDEX)),
                ..
            } if name == "Base"
        )));
        assert!(dec_shield.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Vector(v), .. }
                if name == "RelativeLocation"
                    && (v[0] - 62.0).abs() < 1.0
                    && v[1].abs() < 1.0
                    && (v[2] + 30.0).abs() < 1.0
        )));
        assert!(dec_shield.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Int(704), .. }
                if name == "r_nDeployableId"
        )));
        assert!(dec_shield.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Int(12203), .. }
                if name == "r_nSkinId"
        )));
        assert!(dec_shield.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Int(10035), .. }
                if name == "r_nPhysicalType"
        )));
        assert!(dec_shield.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Int(4000), .. }
                if name == "r_nHealth"
        )));
        assert!(dec_shield.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Int(8000), .. }
                if name == "r_nCachedMaxHealth"
        )));
        assert!(dec_shield.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Byte(1), .. }
                if name == "r_nFlashFireCount"
        )));
        assert!(!dec_shield.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, .. } if name == "r_DRI" || name == "r_EffectManager"
        )));

        // 3b. OPEN dri_ch (91)
        assert_eq!(sh_open[1].header.ch_index, 91);
        assert!(sh_open[1].header.flags.b_open);
        assert_eq!(sh_open[1].header.ch_sequence, 1);
        let dec_dri = ActorBunchCodec::decode_bunch(
            &sh_open[1],
            &schemas.rep_info_deployable,
            Some(spawn_layout),
        )
        .unwrap();
        assert_eq!(
            dec_dri.open_header.as_ref().unwrap().object_ref,
            ObjectRef::Static(schemas.archetypes.tg_rep_info_deployable)
        );
        assert!(dec_dri.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Int(4000), .. }
                if name == "r_nHealthCurrent"
        )));
        assert!(dec_dri.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property {
                name,
                value: NetValue::Object(ObjectRef::DynamicChannel(PRI_CHANNEL_INDEX)),
                ..
            } if name == "r_InstigatorInfo"
        )));
        assert!(dec_dri.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Int(48), .. }
                if name == "r_nDeployableOverlayDisplayMask"
        )));
        assert!(dec_dri.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property {
                name,
                value: NetValue::Object(ObjectRef::DynamicChannel(90)),
                ..
            } if name == "r_DeployableOwner"
        )));
        assert!(dec_dri.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Int(188), .. }
                if name == "r_nUniqueDeployableId"
        )));

        // 3c. OPEN fx_ch (92)
        assert_eq!(sh_open[2].header.ch_index, 92);
        assert!(sh_open[2].header.flags.b_open);
        let dec_fx = ActorBunchCodec::decode_bunch(
            &sh_open[2],
            &schemas.effect_manager,
            Some(spawn_layout),
        )
        .unwrap();
        assert!(dec_fx.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property {
                name,
                value: NetValue::Object(ObjectRef::DynamicChannel(90)),
                ..
            } if name == "r_Owner"
        )));
        assert!(dec_fx.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Bool(true), .. }
                if name == "r_bRelevancyNotify"
        )));

        // 3c-2. Follow-up update on shield_ch (90) linking r_DRI and r_EffectManager
        assert_eq!(sh_open[3].header.ch_index, 90);
        assert!(!sh_open[3].header.flags.b_open);
        assert_eq!(sh_open[3].header.ch_sequence, 2);
        let dec_shield_link =
            ActorBunchCodec::decode_bunch(&sh_open[3], &schemas.deploy_shield_fernando, None)
                .unwrap();
        assert!(dec_shield_link.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property {
                name,
                value: NetValue::Object(ObjectRef::DynamicChannel(91)),
                ..
            } if name == "r_DRI"
        )));
        assert!(dec_shield_link.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property {
                name,
                value: NetValue::Object(ObjectRef::DynamicChannel(92)),
                ..
            } if name == "r_EffectManager"
        )));

        // 3d. ch=55 r_Deployable = DynCh(90)
        assert_eq!(sh_open[4].header.ch_index, 55);
        let dec_ch55_open =
            ActorBunchCodec::decode_bunch(&sh_open[4], &schemas.device_fernando_inhand, None)
                .unwrap();
        assert!(dec_ch55_open.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property {
                name,
                value: NetValue::Object(ObjectRef::DynamicChannel(90)),
                ..
            } if name == "r_Deployable"
        )));

        // 3e. ch=5 r_ReplicatedDeviceState[16] = RDS_FIRING, r_ShieldDisplayType = 1
        assert_eq!(sh_open[5].header.ch_index, PLAYABLE_PAWN_CHANNEL_INDEX);
        let dec_ch5_open =
            ActorBunchCodec::decode_bunch(&sh_open[5], &schemas.pawn_fernando, None).unwrap();
        assert!(dec_ch5_open.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property {
                name,
                array_index: 16,
                value: NetValue::Enum(RDS_FIRING),
                ..
            } if name == "r_ReplicatedDeviceState"
        )));
        assert!(dec_ch5_open.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Int(1), .. }
                if name == "r_ShieldDisplayType"
        )));

        // Duplicate ServerStartFire while shield is active is an idempotent no-op
        let dup_start = session
            .process_inbound_actor_bunch(
                55,
                &ActorBunch {
                    open_header: None,
                    items: vec![rpc_item(
                        &schemas.device_fernando_inhand,
                        "ServerStartFire",
                        vec![],
                    )
                    .unwrap()],
                },
                schemas,
                &world,
            )
            .unwrap();
        assert!(dup_start.is_empty());

        // 4. Packed teardown: OnCanceled + InterruptFiringServerOnly in the same bunch -> single idempotent teardown
        let sh_close = session
            .process_inbound_actor_bunch(
                55,
                &ActorBunch {
                    open_header: None,
                    items: vec![
                        rpc_item(&schemas.device_fernando_inhand, "OnCanceled", vec![]).unwrap(),
                        rpc_item(
                            &schemas.device_fernando_inhand,
                            "InterruptFiringServerOnly",
                            vec![],
                        )
                        .unwrap(),
                    ],
                },
                schemas,
                &world,
            )
            .unwrap();
        assert!(session.active_shield_channels.is_none());
        assert!(session.shield_barrier.is_none());
        assert!(session.dynamic_channel_sequences.is_empty());
        assert_eq!(sh_close.len(), 7);

        // 4a. ch=55: ClientStartCooldown(0.5) + ClientInterrupt(false) + r_Deployable=DynCh(0)
        assert_eq!(sh_close[0].header.ch_index, 55);
        let dec_ch55_close =
            ActorBunchCodec::decode_bunch(&sh_close[0], &schemas.device_fernando_inhand, None)
                .unwrap();
        assert!(dec_ch55_close.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Rpc { name, params, .. }
                if name == "ClientStartCooldown"
                    && find_rpc_param(params, "nMode").is_none()
                    && matches!(find_rpc_param(params, "fCooldownTime"), Some(NetValue::Float(v)) if (*v - 0.5).abs() < 1e-4)
        )));
        assert!(dec_ch55_close.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Rpc { name, params, .. }
                if name == "ClientInterrupt"
                    && matches!(find_rpc_param(params, "bServerFireFailed"), Some(NetValue::Bool(false)))
        )));
        assert!(dec_ch55_close.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property {
                name,
                value: NetValue::Object(ObjectRef::DynamicChannel(0)),
                ..
            } if name == "r_Deployable"
        )));

        // 4b. ch=5: r_ReplicatedDeviceState[16]=0, r_ShieldDisplayType=0
        assert_eq!(sh_close[1].header.ch_index, PLAYABLE_PAWN_CHANNEL_INDEX);
        let dec_ch5_close =
            ActorBunchCodec::decode_bunch(&sh_close[1], &schemas.pawn_fernando, None).unwrap();
        assert!(dec_ch5_close.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property {
                name,
                array_index: 16,
                value: NetValue::Enum(RDS_INACTIVE),
                ..
            } if name == "r_ReplicatedDeviceState"
        )));
        assert!(dec_ch5_close.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Int(0), .. }
                if name == "r_ShieldDisplayType"
        )));

        // 4c. ch=90: bCollideActors=false, r_nReplicateDestroyIt=1
        assert_eq!(sh_close[2].header.ch_index, 90);
        assert_eq!(sh_close[2].header.ch_sequence, 3);
        let dec_shield_destroy =
            ActorBunchCodec::decode_bunch(&sh_close[2], &schemas.deploy_shield_fernando, None)
                .unwrap();
        assert!(dec_shield_destroy.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Bool(false), .. }
                if name == "bCollideActors"
        )));
        assert!(dec_shield_destroy.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Int(1), .. }
                if name == "r_nReplicateDestroyIt"
        )));

        // 4d. Reliable CLOSE bunches on 90, 91, 92 with wire round-trip verification
        for (idx, (expected_ch, expected_seq)) in [(90, 4), (91, 2), (92, 2)].into_iter().enumerate()
        {
            let b = &sh_close[3 + idx];
            assert_eq!(b.header.ch_index, expected_ch);
            assert_eq!(b.header.ch_type, Ue3ChannelType::Actor);
            assert!(!b.header.flags.b_open);
            assert!(b.header.flags.b_close);
            assert!(b.header.flags.b_reliable);
            assert_eq!(b.header.ch_sequence, expected_seq);
            assert_eq!(b.num_bits, 0);
            assert!(b.data.is_empty());
            let encoded = b.encode().unwrap();
            let decoded_wire = Bunch::decode(&encoded).unwrap();
            assert_eq!(decoded_wire, *b);
        }

        // Subsequent teardown RPCs (ServerStopFire / ServerForceStopFire / InterruptFiring) are idempotent no-ops
        for extra_rpc in ["ServerStopFire", "ServerForceStopFire", "InterruptFiring"] {
            let params = if extra_rpc == "InterruptFiring" {
                vec![rpc_param("bServerFireFailed", Some(vec![NetValue::Bool(false)]))]
            } else {
                vec![]
            };
            let noop = session
                .process_inbound_actor_bunch(
                    55,
                    &ActorBunch {
                        open_header: None,
                        items: vec![
                            rpc_item(&schemas.device_fernando_inhand, extra_rpc, params).unwrap(),
                        ],
                    },
                    schemas,
                    &world,
                )
                .unwrap();
            assert!(noop.is_empty(), "{extra_rpc} must be idempotent when no shield active");
        }

        // Re-activation allocates fresh channels (93, 94, 95) and unique_id = 189
        let sh_open_2 = session
            .process_inbound_actor_bunch(
                55,
                &ActorBunch {
                    open_header: None,
                    items: vec![rpc_item(
                        &schemas.device_fernando_inhand,
                        "ServerStartFire",
                        vec![],
                    )
                    .unwrap()],
                },
                schemas,
                &world,
            )
            .unwrap();
        assert_eq!(session.active_shield_channels, Some((93, 94, 95)));
        let dec_dri_2 = ActorBunchCodec::decode_bunch(
            &sh_open_2[1],
            &schemas.rep_info_deployable,
            Some(spawn_layout),
        )
        .unwrap();
        assert!(dec_dri_2.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Int(189), .. }
                if name == "r_nUniqueDeployableId"
        )));
    }

    #[test]
    fn test_flight041b_ultimate_hud_immortal_and_rmb_shield_hermetic() {
        let schemas = ActorReplicationSchemas::hermetic();
        assert_eq!(schemas.deploy_shield_fernando.max_index, 46);
        assert_eq!(schemas.rep_info_deployable.max_index, 45);
        verify_flight041b_shield_and_immortal_with_schemas(&schemas);

        // Also verify dynamic channel allocator wraps cleanly within 90..900
        let mut session = ReplicationSession::new();
        session.next_dynamic_channel_index = DYNAMIC_CHANNEL_MAX_EXCL - 1;
        assert_eq!(session.allocate_dynamic_channel(), 899);
        assert_eq!(session.allocate_dynamic_channel(), 90);
        assert_eq!(session.allocate_dynamic_channel(), 91);
    }

    #[test]
    fn test_stage1_gri_open_bunch_fixed_width_enums() {
        let hermetic = ActorReplicationSchemas::hermetic();
        let mut session = ReplicationSession::new();
        let gri_hermetic = session.encode_gri_open_bunch(&hermetic).unwrap();
        let decoded_hermetic = ActorBunchCodec::decode_bunch(
            &gri_hermetic,
            &hermetic.rep_info_game,
            Some(ActorSpawnLayout {
                has_location: true,
                has_rotation: false,
                is_player_controller: false,
            }),
        )
        .unwrap();
        assert!(decoded_hermetic.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Enum(3), .. }
                if name == "r_eGameTimerState"
        )));
        assert!(decoded_hermetic.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Enum(1), .. }
                if name == "r_nMissionTimerState"
        )));
        assert!(decoded_hermetic.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Enum(7), .. }
                if name == "r_GameType"
        )));
        assert!(decoded_hermetic.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Bool(true), .. }
                if name == "r_bCanSpoolUlt"
        )));
        assert!(decoded_hermetic.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Bool(false), .. }
                if name == "r_bUltimatesLocked"
        )));

        let upk_dir = Path::new(
            "/mnt/fast_data/games/SteamLibrary/steamapps/common/Paladins/ChaosGame/CookedPCConsole",
        );
        if upk_dir.join("TgGame.upk").exists() {
            let real = ActorReplicationSchemas::from_upk_dir(upk_dir).unwrap();
            let mut real_session = ReplicationSession::new();
            let gri_real = real_session.encode_gri_open_bunch(&real).unwrap();
            assert_eq!(gri_real.num_bits, 503);
            assert_eq!(gri_hermetic.num_bits, 503);
            let decoded_real = ActorBunchCodec::decode_bunch(
                &gri_real,
                &real.rep_info_game,
                Some(ActorSpawnLayout {
                    has_location: true,
                    has_rotation: false,
                    is_player_controller: false,
                }),
            )
            .unwrap();
            assert_eq!(decoded_real, decoded_hermetic);
        }
    }

    #[test]
    fn test_stage1_tgdevice_equipped_at_6bit_fixed_width() {
        assert_eq!(immortal_net::actor_channel::enum_wire_bit_width(50), 6);
        let schemas = ActorReplicationSchemas::hermetic();
        let mut session = ReplicationSession::new();
        let bunches = session.open_real_actor_channels(&schemas).unwrap();

        let mut seen_eq = Vec::new();
        for spec in FERNANDO_DEVICE_SPECS {
            let b = bunches
                .iter()
                .find(|b| b.header.ch_index == spec.ch_index)
                .unwrap();
            let decoded = ActorBunchCodec::decode_bunch(
                b,
                schemas.for_device_archetype(spec.archetype),
                Some(ActorSpawnLayout {
                    has_location: true,
                    has_rotation: false,
                    is_player_controller: false,
                }),
            )
            .unwrap();
            assert!(decoded.items.iter().any(|it| matches!(
                it,
                ReplicatedItem::Property { name, value: NetValue::Enum(v), .. }
                    if name == "r_eEquippedAt" && *v == spec.equipped_at
            )));
            seen_eq.push(spec.equipped_at);
        }
        for expected in [17u32, 23, 24, 28] {
            assert!(seen_eq.contains(&expected));
        }

        // Verify raw bit width of r_eEquippedAt (enum_count=50 -> 6 bits)
        for eq in [17u32, 23, 24, 28] {
            let mut w = BitWriter::new();
            ActorBunchCodec::encode_property_value(
                &mut w,
                &NetPropertyType::Byte {
                    enum_count: Some(50),
                },
                &NetValue::Enum(eq),
                0,
            )
            .unwrap();
            assert_eq!(w.num_bits(), 6);
        }
    }

    #[test]
    fn test_stage1_enum_bit_widths_device_state_role_physics() {
        assert_eq!(immortal_net::actor_channel::enum_wire_bit_width(5), 2);
        assert_eq!(immortal_net::actor_channel::enum_wire_bit_width(18), 5);

        // TG_REP_DEVICE_STATE (N=5): 0..3 -> 2 fixed bits
        for v in 0..=3 {
            let mut w = BitWriter::new();
            ActorBunchCodec::encode_property_value(
                &mut w,
                &NetPropertyType::Byte {
                    enum_count: Some(5),
                },
                &NetValue::Enum(v),
                0,
            )
            .unwrap();
            assert_eq!(w.num_bits(), 2);
        }

        // ENetRole (N=5) -> 2 fixed bits
        for v in 0..=3 {
            let mut w = BitWriter::new();
            ActorBunchCodec::encode_property_value(
                &mut w,
                &NetPropertyType::Byte {
                    enum_count: Some(5),
                },
                &NetValue::Enum(v),
                0,
            )
            .unwrap();
            assert_eq!(w.num_bits(), 2);
        }

        // EPhysics (N=18) -> 5 fixed bits
        for v in [0u32, 1, 2, 11, 17] {
            let mut w = BitWriter::new();
            ActorBunchCodec::encode_property_value(
                &mut w,
                &NetPropertyType::Byte {
                    enum_count: Some(18),
                },
                &NetValue::Enum(v),
                0,
            )
            .unwrap();
            assert_eq!(w.num_bits(), 5);
        }
    }

    fn verify_flight041c_device_subclass_schemas(schemas: &ActorReplicationSchemas) {
        let expected = [
            (DeviceArchetypeKind::TgDevice, 88),
            (DeviceArchetypeKind::FernandoInhand, 88),
            (DeviceArchetypeKind::Fireball, 88),
            (DeviceArchetypeKind::AutoHealing2, 88),
            (DeviceArchetypeKind::ShieldFernando, 88),
            (DeviceArchetypeKind::FernandoImmortal, 89),
            (DeviceArchetypeKind::ChargeFernando, 89),
            (DeviceArchetypeKind::Emote, 89),
            (DeviceArchetypeKind::Spray, 90),
            (DeviceArchetypeKind::Mount, 90),
        ];
        for (kind, max_idx) in expected {
            assert_eq!(
                schemas.for_device_archetype(kind).max_index,
                max_idx,
                "unexpected max_index for {:?}",
                kind
            );
        }

        assert_eq!(
            schemas
                .for_class(DEVICE_FERNANDO_IMMORTAL_CLASS)
                .unwrap()
                .max_index,
            89
        );
        assert_eq!(
            schemas
                .for_class(DEVICE_CHARGE_FERNANDO_CLASS)
                .unwrap()
                .max_index,
            89
        );
        assert_eq!(schemas.for_class(DEVICE_EMOTE_CLASS).unwrap().max_index, 89);
        assert_eq!(schemas.for_class(DEVICE_SPRAY_CLASS).unwrap().max_index, 90);
        assert_eq!(schemas.for_class(DEVICE_MOUNT_CLASS).unwrap().max_index, 90);

        let mut session = ReplicationSession::new();
        let bunches = session.open_real_actor_channels(schemas).unwrap();
        for spec in FERNANDO_DEVICE_SPECS {
            let b = bunches
                .iter()
                .find(|b| b.header.ch_index == spec.ch_index)
                .unwrap();
            let cache = schemas.for_device_archetype(spec.archetype);
            let decoded = ActorBunchCodec::decode_bunch(
                b,
                cache,
                Some(ActorSpawnLayout {
                    has_location: true,
                    has_rotation: false,
                    is_player_controller: false,
                }),
            )
            .unwrap();
            assert!(!decoded.items.is_empty());
        }

        let world = WorldCollisionScene::hermetic();
        for (ch, expected_max_idx) in [(49u32, 89u32), (51u32, 89u32)] {
            let (ch_cache, _) = schemas.for_channel(ch).unwrap();
            assert_eq!(ch_cache.max_index, expected_max_idx);

            let start_fire_params: Vec<RpcParamValue> = ch_cache
                .fields()
                .find(|f| f.name == "ServerStartFire")
                .and_then(|f| match &f.kind {
                    NetFieldKind::Rpc { params, .. } => Some(
                        params
                            .iter()
                            .map(|p| {
                                if matches!(p.prop_type, NetPropertyType::Bool) {
                                    rpc_param(&p.name, Some(vec![NetValue::Bool(false)]))
                                } else {
                                    rpc_param(&p.name, None)
                                }
                            })
                            .collect(),
                    ),
                    _ => None,
                })
                .unwrap();
            let inbound = ActorBunchCodec::encode_to_bunch(
                ch,
                1,
                true,
                ch_cache,
                &ActorBunch {
                    open_header: None,
                    items: vec![rpc_item(ch_cache, "ServerStartFire", start_fire_params).unwrap()],
                },
            )
            .unwrap();
            let decoded_in = ActorBunchCodec::decode_bunch(&inbound, ch_cache, None).unwrap();
            assert!(matches!(
                decoded_in.items.first(),
                Some(ReplicatedItem::Rpc { name, .. }) if name == "ServerStartFire"
            ));

            let replies = session
                .process_inbound_actor_bunch(ch, &decoded_in, schemas, &world)
                .unwrap();
            if ch == 51 {
                let cd_bunch = replies
                    .iter()
                    .find(|b| b.header.ch_index == 51)
                    .expect("ch=51 ServerStartFire must emit ClientStartCooldown");
                let decoded_cd =
                    ActorBunchCodec::decode_bunch(cd_bunch, ch_cache, None).unwrap();
                assert!(decoded_cd.items.iter().any(|it| matches!(
                    it,
                    ReplicatedItem::Rpc { name, .. } if name == "ClientStartCooldown"
                )));
            }
        }

        // Also explicitly verify ClientStartCooldown encoding on ch=49 under max_index=89
        let cd49 = session
            .encode_client_start_cooldown(49, schemas, 1.0)
            .unwrap();
        let (ch49_cache, _) = schemas.for_channel(49).unwrap();
        let dec49 = ActorBunchCodec::decode_bunch(&cd49, ch49_cache, None).unwrap();
        assert!(dec49.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Rpc { name, .. } if name == "ClientStartCooldown"
        )));
    }

    fn verify_flight041h_ult_shield_mount_with_schemas(schemas: &ActorReplicationSchemas) {
        let world = WorldCollisionScene::hermetic();
        let mut session = ReplicationSession::new();
        let open_bunches = session.open_real_actor_channels(schemas).unwrap();

        // 1. PRI open bunch (ch=80) includes r_fUltReadyInSecs=0.0 and r_bUltimateIsReady=true
        let pri_open = open_bunches
            .iter()
            .find(|b| b.header.ch_index == PRI_CHANNEL_INDEX && b.header.flags.b_open)
            .expect("missing ch=80 open bunch");
        let (_, pri_layout) = schemas.for_channel(PRI_CHANNEL_INDEX).unwrap();
        let pri_dec =
            ActorBunchCodec::decode_bunch(pri_open, &schemas.rep_info_player, Some(pri_layout))
                .unwrap();
        assert!(pri_dec.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Float(v), .. }
                if name == "r_fUltReadyInSecs" && v.abs() < 1e-4
        )));
        assert!(pri_dec.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Bool(true), .. }
                if name == "r_bUltimateIsReady"
        )));

        // 2. Immortal start sets r_bUltimateIsReady=false; recharge to 100 sets r_bUltimateIsReady=true
        let imm_start = session
            .process_inbound_actor_bunch(
                49,
                &ActorBunch {
                    open_header: None,
                    items: vec![rpc_item(&schemas.device_fernando_immortal, "ServerStartFire", vec![]).unwrap()],
                },
                schemas,
                &world,
            )
            .unwrap();
        let ch80_cast =
            ActorBunchCodec::decode_bunch(&imm_start[1], &schemas.rep_info_player, None).unwrap();
        assert!(ch80_cast.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Bool(false), .. }
                if name == "r_bUltimateIsReady"
        )));
        let exp = session.immortal_expires_at_secs.unwrap();
        let _ = session.tick_combat(exp, schemas).unwrap();
        let _ = session.tick_combat(exp + 198.5, schemas).unwrap();
        assert_eq!(session.ultimate_charge, 99);
        let full_tick = session.tick_combat(exp + 200.5, schemas).unwrap();
        assert_eq!(session.ultimate_charge, 100);
        let ch80_ready =
            ActorBunchCodec::decode_bunch(&full_tick[0], &schemas.rep_info_player, None).unwrap();
        assert!(ch80_ready.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Bool(true), .. }
                if name == "r_bUltimateIsReady"
        )));

        // 3. Shield active -> Shift Mount (ch=58 ServerStartFire) tears down Shield first, then mounts
        let _ = session
            .process_inbound_actor_bunch(
                SHIELD_DEVICE_CHANNEL_INDEX,
                &ActorBunch {
                    open_header: None,
                    items: vec![rpc_item(&schemas.device_fernando_inhand, "ServerStartFire", vec![]).unwrap()],
                },
                schemas,
                &world,
            )
            .unwrap();
        assert!(session.active_shield_channels.is_some());

        let mount_replies = session
            .process_inbound_actor_bunch(
                MOUNT_CHANNEL_INDEX,
                &ActorBunch {
                    open_header: None,
                    items: vec![rpc_item(&schemas.device_mount, "ServerStartFire", vec![]).unwrap()],
                },
                schemas,
                &world,
            )
            .unwrap();
        assert!(session.active_shield_channels.is_none());
        assert!(session.is_mounted);
        // Shield teardown emits 7 bunches (ch55, ch5, ch90 destroy, 3 closes, ch46 clear), followed by ch58 ClientStartMount + ch5 mount props
        assert_eq!(mount_replies.len(), 9);
        let ch58_mount =
            ActorBunchCodec::decode_bunch(&mount_replies[7], &schemas.device_mount, None).unwrap();
        assert!(ch58_mount.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Rpc { name, .. } if name == "ClientStartMount"
        )));
        let ch5_mount =
            ActorBunchCodec::decode_bunch(&mount_replies[8], &schemas.pawn_fernando, None).unwrap();
        assert!(ch5_mount.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Bool(true), .. }
                if name == "r_bIsMounted"
        )));
        assert!(ch5_mount.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property {
                name,
                array_index: 23,
                value: NetValue::Enum(RDS_FIRING),
                ..
            } if name == "r_ReplicatedDeviceState"
        )));
        assert!(ch5_mount.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Float(v), .. }
                if name == "GroundSpeed" && (*v - 595.0).abs() < 1e-3
        )));

        // 4. Firing Flame Lance (ch=48) while mounted auto-dismounts cleanly
        let fire_while_mounted = session
            .process_inbound_actor_bunch(
                FLAME_LANCE_CHANNEL_INDEX,
                &ActorBunch {
                    open_header: None,
                    items: vec![rpc_item(&schemas.device_fernando_inhand, "ServerStartFire", vec![]).unwrap()],
                },
                schemas,
                &world,
            )
            .unwrap();
        assert!(!session.is_mounted);
        let ch58_dismount =
            ActorBunchCodec::decode_bunch(&fire_while_mounted[0], &schemas.device_mount, None)
                .unwrap();
        assert!(ch58_dismount.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Rpc { name, .. } if name == "ClientGiveUpMounting"
        )));
        let ch5_dismount =
            ActorBunchCodec::decode_bunch(&fire_while_mounted[1], &schemas.pawn_fernando, None)
                .unwrap();
        assert!(ch5_dismount.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Bool(false), .. }
                if name == "r_bIsMounted"
        )));
        assert!(ch5_dismount.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Float(v), .. }
                if name == "GroundSpeed" && (*v - 350.0).abs() < 1e-3
        )));

        // 5. Re-mount then ServerStopFire on ch=58 dismounts cleanly
        let _ = session
            .process_inbound_actor_bunch(
                MOUNT_CHANNEL_INDEX,
                &ActorBunch {
                    open_header: None,
                    items: vec![rpc_item(&schemas.device_mount, "ServerStartFire", vec![]).unwrap()],
                },
                schemas,
                &world,
            )
            .unwrap();
        assert!(session.is_mounted);
        let stop_mount = session
            .process_inbound_actor_bunch(
                MOUNT_CHANNEL_INDEX,
                &ActorBunch {
                    open_header: None,
                    items: vec![rpc_item(&schemas.device_mount, "ServerStopFire", vec![]).unwrap()],
                },
                schemas,
                &world,
            )
            .unwrap();
        assert!(!session.is_mounted);
        assert_eq!(stop_mount.len(), 2);

        // 6. Edge-case guards:
        // (a) Mounted -> charged ch=49 Immortal (dismounts GroundSpeed 350.0, then Immortal 175.0)
        // (d) Immortal active -> ch=58 Mount (rejected; stays unmounted at 175.0)
        let _ = session
            .process_inbound_actor_bunch(
                MOUNT_CHANNEL_INDEX,
                &ActorBunch {
                    open_header: None,
                    items: vec![rpc_item(&schemas.device_mount, "ServerStartFire", vec![]).unwrap()],
                },
                schemas,
                &world,
            )
            .unwrap();
        assert!(session.is_mounted);
        assert_eq!(session.ultimate_charge, 100);
        let mounted_imm = session
            .process_inbound_actor_bunch(
                49,
                &ActorBunch {
                    open_header: None,
                    items: vec![
                        rpc_item(&schemas.device_fernando_immortal, "ServerStartFire", vec![])
                            .unwrap(),
                    ],
                },
                schemas,
                &world,
            )
            .unwrap();
        assert!(!session.is_mounted);
        assert!(session.immortal_active);
        assert_eq!(mounted_imm.len(), 4);
        let dismount_pawn =
            ActorBunchCodec::decode_bunch(&mounted_imm[1], &schemas.pawn_fernando, None).unwrap();
        assert!(dismount_pawn.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Float(v), .. }
                if name == "GroundSpeed" && (*v - 350.0).abs() < 1e-3
        )));
        let imm_pawn =
            ActorBunchCodec::decode_bunch(&mounted_imm[2], &schemas.pawn_fernando, None).unwrap();
        assert!(imm_pawn.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Float(v), .. }
                if name == "GroundSpeed" && (*v - 175.0).abs() < 1e-3
        )));

        let mount_during_imm = session
            .process_inbound_actor_bunch(
                MOUNT_CHANNEL_INDEX,
                &ActorBunch {
                    open_header: None,
                    items: vec![rpc_item(&schemas.device_mount, "ServerStartFire", vec![]).unwrap()],
                },
                schemas,
                &world,
            )
            .unwrap();
        assert!(mount_during_imm.is_empty());
        assert!(!session.is_mounted);
        assert!(session.immortal_active);

        // Expire Immortal cleanly before testing uncharged ch=49 & Shield-while-mounted
        let exp2 = session.immortal_expires_at_secs.unwrap();
        let _ = session.tick_combat(exp2, schemas).unwrap();
        assert!(!session.immortal_active);
        assert_eq!(session.ultimate_charge, 0);

        // (b) Mounted -> uncharged ch=49 (stays mounted)
        let _ = session
            .process_inbound_actor_bunch(
                MOUNT_CHANNEL_INDEX,
                &ActorBunch {
                    open_header: None,
                    items: vec![rpc_item(&schemas.device_mount, "ServerStartFire", vec![]).unwrap()],
                },
                schemas,
                &world,
            )
            .unwrap();
        assert!(session.is_mounted);
        let uncharged_imm = session
            .process_inbound_actor_bunch(
                49,
                &ActorBunch {
                    open_header: None,
                    items: vec![
                        rpc_item(&schemas.device_fernando_immortal, "ServerStartFire", vec![])
                            .unwrap(),
                    ],
                },
                schemas,
                &world,
            )
            .unwrap();
        assert!(uncharged_imm.is_empty());
        assert!(session.is_mounted);

        // (c) Mounted -> ch=55 Shield (dismounts 350.0 before Shield open)
        let mounted_shield = session
            .process_inbound_actor_bunch(
                SHIELD_DEVICE_CHANNEL_INDEX,
                &ActorBunch {
                    open_header: None,
                    items: vec![
                        rpc_item(&schemas.device_fernando_inhand, "ServerStartFire", vec![])
                            .unwrap(),
                    ],
                },
                schemas,
                &world,
            )
            .unwrap();
        assert!(!session.is_mounted);
        assert!(session.active_shield_channels.is_some());
        assert_eq!(mounted_shield.len(), 9);
        let sh_dismount_pawn =
            ActorBunchCodec::decode_bunch(&mounted_shield[1], &schemas.pawn_fernando, None)
                .unwrap();
        assert!(sh_dismount_pawn.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Float(v), .. }
                if name == "GroundSpeed" && (*v - 350.0).abs() < 1e-3
        )));
        assert!(mounted_shield[2].header.flags.b_open);
    }

    fn verify_item_shop_and_gri_ult_flags(schemas: &ActorReplicationSchemas) {
        let world = WorldCollisionScene::hermetic();
        let mut session = ReplicationSession::new();
        let open_bunches = session.open_real_actor_channels(schemas).unwrap();

        // 1. ch=81 GRI open bunch replicates r_bCanSpoolUlt=true and r_bUltimatesLocked=false
        let gri_open = open_bunches
            .iter()
            .find(|b| b.header.ch_index == GRI_CHANNEL_INDEX && b.header.flags.b_open)
            .expect("missing ch=81 GRI open bunch");
        let (_, gri_layout) = schemas.for_channel(GRI_CHANNEL_INDEX).unwrap();
        let gri_dec =
            ActorBunchCodec::decode_bunch(gri_open, &schemas.rep_info_game, Some(gri_layout))
                .unwrap();
        assert!(gri_dec.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Bool(true), .. }
                if name == "r_bCanSpoolUlt"
        )));
        assert!(gri_dec.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Bool(false), .. }
                if name == "r_bUltimatesLocked"
        )));

        // 2. ch=5 Pawn open bunch starts with r_bIsInItemShop=true at spawn
        assert!(session.is_in_item_shop);
        let ch5_open = open_bunches
            .iter()
            .find(|b| b.header.ch_index == PLAYABLE_PAWN_CHANNEL_INDEX && b.header.flags.b_open)
            .expect("missing ch=5 open bunch");
        let (_, ch5_layout) = schemas.for_channel(PLAYABLE_PAWN_CHANNEL_INDEX).unwrap();
        let ch5_dec =
            ActorBunchCodec::decode_bunch(ch5_open, &schemas.pawn_fernando, Some(ch5_layout))
                .unwrap();
        assert!(ch5_dec.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Bool(true), .. }
                if name == "r_bIsInItemShop"
        )));

        // Helper to send a ServerMove to a target location
        let send_move = |sess: &mut ReplicationSession, ts: f32, loc: [f32; 3]| {
            let decoded = ActorBunch {
                open_header: None,
                items: vec![rpc_item(
                    &schemas.player_controller,
                    "ServerMove",
                    vec![
                        rpc_param("TimeStamp", Some(vec![NetValue::Float(ts)])),
                        rpc_param("InAccel", Some(vec![NetValue::Vector([0.0, 0.0, 0.0])])),
                        rpc_param("ClientLoc", Some(vec![NetValue::Vector(loc)])),
                        rpc_param("CompressedFlags", Some(vec![NetValue::Byte(0)])),
                        rpc_param("ClientRoll", Some(vec![NetValue::Byte(0)])),
                        rpc_param("View", Some(vec![NetValue::Int(0)])),
                    ],
                )
                .unwrap()],
            };
            sess.process_inbound_actor_bunch(
                PLAYER_CONTROLLER_CHANNEL_INDEX,
                &decoded,
                schemas,
                &world,
            )
            .unwrap()
        };

        // 3. Stepping inside spawn keeps is_in_item_shop=true (no ch=5 bunch)
        let inside_replies = send_move(&mut session, 1.0, [-224.0, 50.0, 213.0]);
        assert!(session.is_in_item_shop);
        assert_eq!(inside_replies.len(), 1);

        // 4. Stepping out past Y=192 flips r_bIsInItemShop -> false on ch=5
        let _ = send_move(&mut session, 1.25, [-224.0, 140.0, 213.0]);
        let exit_replies = send_move(&mut session, 1.50, [-224.0, 200.0, 213.0]);
        assert!(!session.is_in_item_shop);
        assert_eq!(exit_replies.len(), 2);
        assert_eq!(exit_replies[1].header.ch_index, PLAYABLE_PAWN_CHANNEL_INDEX);
        let ch5_exit =
            ActorBunchCodec::decode_bunch(&exit_replies[1], &schemas.pawn_fernando, None).unwrap();
        assert!(ch5_exit.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Bool(false), .. }
                if name == "r_bIsInItemShop"
        )));

        // 5. Walking further out does not re-emit ch=5 r_bIsInItemShop
        let courtyard_replies = send_move(&mut session, 1.75, [-224.0, 250.0, 213.0]);
        assert!(!session.is_in_item_shop);
        assert_eq!(courtyard_replies.len(), 1);

        // 6. Re-entering spawn alcove flips r_bIsInItemShop -> true on ch=5
        let mut reentry_ch5_bunches = Vec::new();
        for (ts, y) in [(2.00, 160.0), (2.25, 80.0)] {
            for b in send_move(&mut session, ts, [-224.0, y, 213.0]) {
                if b.header.ch_index == PLAYABLE_PAWN_CHANNEL_INDEX {
                    reentry_ch5_bunches.push(b);
                }
            }
        }
        assert!(session.is_in_item_shop);
        assert_eq!(reentry_ch5_bunches.len(), 1);
        let ch5_reentry = ActorBunchCodec::decode_bunch(
            &reentry_ch5_bunches[0],
            &schemas.pawn_fernando,
            None,
        )
        .unwrap();
        assert!(ch5_reentry.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Bool(true), .. }
                if name == "r_bIsInItemShop"
        )));
    }

    fn verify_flight041j_gri_and_flame_lance_burn(schemas: &ActorReplicationSchemas) {
        let world = WorldCollisionScene::hermetic();
        let mut session = ReplicationSession::new();
        let open_bunches = session.open_real_actor_channels(schemas).unwrap();

        // 1. Live playable GRI (ch=81) has match-active fields
        let gri_open = open_bunches
            .iter()
            .find(|b| b.header.ch_index == GRI_CHANNEL_INDEX && b.header.flags.b_open)
            .expect("missing ch=81 GRI open bunch");
        let (_, gri_layout) = schemas.for_channel(GRI_CHANNEL_INDEX).unwrap();
        let gri_dec =
            ActorBunchCodec::decode_bunch(gri_open, &schemas.rep_info_game, Some(gri_layout))
                .unwrap();
        assert!(gri_dec.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Enum(3), .. }
                if name == "r_eGameTimerState"
        )));
        assert!(gri_dec.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Int(7), .. }
                if name == "r_nMissionTimerStateChange"
        )));
        assert!(gri_dec.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Bool(true), .. }
                if name == "r_bIntroPlayed"
        )));
        assert!(gri_dec.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Bool(true), .. }
                if name == "r_bAllowPlayerMountingAlways"
        )));
        assert!(gri_dec.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Float(v), .. }
                if name == "r_fMissionTime" && (*v - 14400.0).abs() < 1e-3
        )));
        assert!(gri_dec.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Float(v), .. }
                if name == "r_fMissionRemainingTime" && (*v - 14400.0).abs() < 1e-3
        )));

        // 2. Flame Lance Burn DoT: direct hit schedules 0.4s tick, 4x 40.0 ticks over 1.6s,
        //    refreshes without resetting tick phase, and clears cleanly on dummy death/respawn.
        let _ = session.tick_combat(10.0, schemas).unwrap();
        let start_hp = session.archway_pawn.health;
        let hit1 = session
            .handle_flame_lance_fire(
                "ServerInstantFireSingleImpact",
                &[
                    rpc_param(
                        "MovementClientLoc",
                        Some(vec![NetValue::Vector([1600.0, 239.0, 259.0])]),
                    ),
                    rpc_param("StartTraceX", Some(vec![NetValue::Float(1600.0)])),
                    rpc_param("StartTraceY", Some(vec![NetValue::Float(239.0)])),
                    rpc_param("EndTraceX", Some(vec![NetValue::Float(1890.0)])),
                    rpc_param("EndTraceY", Some(vec![NetValue::Float(239.0)])),
                ],
                schemas,
                &world,
            )
            .unwrap();
        assert!(!hit1.is_empty());
        assert!((session.archway_pawn.health - (start_hp - 35.0)).abs() < 1e-3);
        assert_eq!(session.flame_lance_next_burn_tick_secs, Some(10.4));
        assert_eq!(session.flame_lance_burn_until_secs, Some(11.6));

        // Before 10.4s: no burn tick yet
        let pre_tick = session.tick_combat(10.35, schemas).unwrap();
        assert!(pre_tick.is_empty());

        // At 10.4s: tick 1 (40.0 dmg)
        let tick1 = session.tick_combat(10.4, schemas).unwrap();
        assert_eq!(tick1.len(), 2);
        assert!((session.archway_pawn.health - (start_hp - 75.0)).abs() < 1e-3);
        assert!((session.flame_lance_next_burn_tick_secs.unwrap() - 10.8).abs() < 1e-4);

        // Consecutive hit at 10.5s refreshes burn_until to 12.1 without resetting next_tick (10.8)
        let _ = session.tick_combat(10.5, schemas).unwrap();
        let _ = session
            .handle_flame_lance_fire(
                "ServerInstantFireSingleImpact",
                &[
                    rpc_param(
                        "MovementClientLoc",
                        Some(vec![NetValue::Vector([1600.0, 239.0, 259.0])]),
                    ),
                    rpc_param("StartTraceX", Some(vec![NetValue::Float(1600.0)])),
                    rpc_param("StartTraceY", Some(vec![NetValue::Float(239.0)])),
                    rpc_param("EndTraceX", Some(vec![NetValue::Float(1890.0)])),
                    rpc_param("EndTraceY", Some(vec![NetValue::Float(239.0)])),
                ],
                schemas,
                &world,
            )
            .unwrap();
        assert!((session.flame_lance_next_burn_tick_secs.unwrap() - 10.8).abs() < 1e-4);
        assert!((session.flame_lance_burn_until_secs.unwrap() - 12.1).abs() < 1e-4);

        // Advance past 12.1s -> 4 ticks (10.8, 11.2, 11.6, 12.0) = 160.0 dmg, then cleared
        let rem_ticks = session.tick_combat(12.2, schemas).unwrap();
        assert_eq!(rem_ticks.len(), 8);
        assert!((session.archway_pawn.health - (start_hp - 270.0)).abs() < 1e-2);
        assert!(session.flame_lance_burn_until_secs.is_none());
        assert!(session.flame_lance_next_burn_tick_secs.is_none());

        // Burn clears cleanly when dummy dies/respawns from a burn tick
        session.archway_pawn.health = 60.0;
        let _ = session.tick_combat(20.0, schemas).unwrap();
        let _ = session
            .handle_flame_lance_fire(
                "ServerInstantFireSingleImpact",
                &[
                    rpc_param(
                        "MovementClientLoc",
                        Some(vec![NetValue::Vector([1600.0, 239.0, 259.0])]),
                    ),
                    rpc_param("StartTraceX", Some(vec![NetValue::Float(1600.0)])),
                    rpc_param("StartTraceY", Some(vec![NetValue::Float(239.0)])),
                    rpc_param("EndTraceX", Some(vec![NetValue::Float(1890.0)])),
                    rpc_param("EndTraceY", Some(vec![NetValue::Float(239.0)])),
                ],
                schemas,
                &world,
            )
            .unwrap();
        assert!((session.archway_pawn.health - 25.0).abs() < 1e-3);
        let kill_tick = session.tick_combat(20.4, schemas).unwrap();
        assert_eq!(kill_tick.len(), 2);
        assert!((session.archway_pawn.health - session.archway_pawn.max_health).abs() < 1e-3);
        assert!(session.flame_lance_burn_until_secs.is_none());
        assert!(session.flame_lance_next_burn_tick_secs.is_none());

        // Direct-hit kill clears burn timers cleanly (does not leave respawned dummy burning)
        session.archway_pawn.health = 25.0;
        let _ = session.tick_combat(30.0, schemas).unwrap();
        let _ = session
            .handle_flame_lance_fire(
                "ServerInstantFireSingleImpact",
                &[
                    rpc_param(
                        "MovementClientLoc",
                        Some(vec![NetValue::Vector([1600.0, 239.0, 259.0])]),
                    ),
                    rpc_param("StartTraceX", Some(vec![NetValue::Float(1600.0)])),
                    rpc_param("StartTraceY", Some(vec![NetValue::Float(239.0)])),
                    rpc_param("EndTraceX", Some(vec![NetValue::Float(1890.0)])),
                    rpc_param("EndTraceY", Some(vec![NetValue::Float(239.0)])),
                ],
                schemas,
                &world,
            )
            .unwrap();
        assert!((session.archway_pawn.health - session.archway_pawn.max_health).abs() < 1e-3);
        assert!(session.flame_lance_burn_until_secs.is_none());
        assert!(session.flame_lance_next_burn_tick_secs.is_none());
    }

    fn verify_flight041k_gri_and_shield_effect(schemas: &ActorReplicationSchemas) {
        let world = WorldCollisionScene::hermetic();
        let mut session = ReplicationSession::new();
        let open_bunches = session.open_real_actor_channels(schemas).unwrap();

        // 1. GRI open bunch sets r_bIsMission=false, r_nGlobalLoadoutChangeOverride=1, r_nGlobalItemPurchaseOverride=1
        let gri_open = open_bunches
            .iter()
            .find(|b| b.header.ch_index == GRI_CHANNEL_INDEX && b.header.flags.b_open)
            .expect("missing ch=81 GRI open bunch");
        let (_, gri_layout) = schemas.for_channel(GRI_CHANNEL_INDEX).unwrap();
        let gri_dec =
            ActorBunchCodec::decode_bunch(gri_open, &schemas.rep_info_game, Some(gri_layout))
                .unwrap();
        assert!(gri_dec.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Bool(false), .. }
                if name == "r_bIsMission"
        )));
        assert!(gri_dec.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Int(1), .. }
                if name == "r_nGlobalLoadoutChangeOverride"
        )));
        assert!(gri_dec.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Int(1), .. }
                if name == "r_nGlobalItemPurchaseOverride"
        )));

        // 2. Shield start / stop emit ch=46 r_ManagedEffectList[0] matching CAP-05 117-bit ground truth
        let sh_open = session
            .process_inbound_actor_bunch(
                SHIELD_DEVICE_CHANNEL_INDEX,
                &ActorBunch {
                    open_header: None,
                    items: vec![rpc_item(&schemas.device_fernando_inhand, "ServerStartFire", vec![]).unwrap()],
                },
                schemas,
                &world,
            )
            .unwrap();
        let ch46_start = sh_open
            .iter()
            .find(|b| b.header.ch_index == PLAYABLE_EFFECT_MANAGER_CHANNEL_INDEX)
            .expect("expected ch=46 r_ManagedEffectList[0] on shield start");
        assert_eq!(ch46_start.num_bits, 117);
        assert_eq!(
            ch46_start.data,
            vec![
                0x19, 0xc0, 0x42, 0x1f, 0x00, 0x20, 0x00, 0x00, 0x00, 0xf0, 0x17, 0x00, 0x60,
                0x60, 0x04
            ]
        );
        let dec_start =
            ActorBunchCodec::decode_bunch(ch46_start, &schemas.effect_manager, None).unwrap();
        assert!(dec_start.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, array_index: 0, .. }
                if name == "r_ManagedEffectList"
        )));

        let sh_stop = session
            .process_inbound_actor_bunch(
                SHIELD_DEVICE_CHANNEL_INDEX,
                &ActorBunch {
                    open_header: None,
                    items: vec![rpc_item(&schemas.device_fernando_inhand, "ServerStopFire", vec![]).unwrap()],
                },
                schemas,
                &world,
            )
            .unwrap();
        let ch46_stop = sh_stop
            .iter()
            .find(|b| b.header.ch_index == PLAYABLE_EFFECT_MANAGER_CHANNEL_INDEX)
            .expect("expected ch=46 r_ManagedEffectList[0] clear on shield stop");
        assert_eq!(ch46_stop.num_bits, 117);
        assert_eq!(
            ch46_stop.data,
            vec![
                0x19, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x60,
                0x60, 0x04
            ]
        );
        let dec_stop =
            ActorBunchCodec::decode_bunch(ch46_stop, &schemas.effect_manager, None).unwrap();
        assert!(dec_stop.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, array_index: 0, .. }
                if name == "r_ManagedEffectList"
        )));
    }

    fn verify_flight041l_power_pool_sync(schemas: &ActorReplicationSchemas) {
        let world = WorldCollisionScene::hermetic();
        let mut session = ReplicationSession::new();
        let open_bunches = session.open_real_actor_channels(schemas).unwrap();

        // 1. Playable ch=5 open bunch has r_CurrentPropValues[2] == 100.0; archway ch=4 has 28.0
        let ch5_open = open_bunches
            .iter()
            .find(|b| b.header.ch_index == PLAYABLE_PAWN_CHANNEL_INDEX && b.header.flags.b_open)
            .expect("missing ch=5 open bunch");
        let (_, pawn_layout) = schemas.for_channel(PLAYABLE_PAWN_CHANNEL_INDEX).unwrap();
        let dec_ch5 =
            ActorBunchCodec::decode_bunch(ch5_open, &schemas.pawn_fernando, Some(pawn_layout))
                .unwrap();
        assert!(dec_ch5.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property {
                name,
                array_index: 2,
                value: NetValue::Float(v),
                ..
            } if name == "r_CurrentPropValues" && (*v - 100.0).abs() < 1e-3
        )));

        let ch4_open = open_bunches
            .iter()
            .find(|b| b.header.ch_index == PLAYER_PAWN_CHANNEL_INDEX && b.header.flags.b_open)
            .expect("missing ch=4 open bunch");
        let dec_ch4 =
            ActorBunchCodec::decode_bunch(ch4_open, &schemas.pawn_fernando, Some(pawn_layout))
                .unwrap();
        assert!(dec_ch4.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property {
                name,
                array_index: 2,
                value: NetValue::Float(v),
                ..
            } if name == "r_CurrentPropValues" && (*v - 28.0).abs() < 1e-3
        )));

        // 2. Immortal start (ch=49) sets ch=5 r_CurrentPropValues[2] == 0.0 alongside ch=80 r_nUltimateCharge == 0
        let imm_start = session
            .process_inbound_actor_bunch(
                49,
                &ActorBunch {
                    open_header: None,
                    items: vec![rpc_item(
                        &schemas.device_fernando_immortal,
                        "ServerStartFire",
                        vec![],
                    )
                    .unwrap()],
                },
                schemas,
                &world,
            )
            .unwrap();
        assert_eq!(imm_start.len(), 2);
        let dec_imm_ch5 =
            ActorBunchCodec::decode_bunch(&imm_start[0], &schemas.pawn_fernando, None).unwrap();
        assert!(dec_imm_ch5.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property {
                name,
                array_index: 2,
                value: NetValue::Float(v),
                ..
            } if name == "r_CurrentPropValues" && v.abs() < 1e-3
        )));
        let dec_imm_ch80 =
            ActorBunchCodec::decode_bunch(&imm_start[1], &schemas.rep_info_player, None).unwrap();
        assert!(dec_imm_ch80.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Int(0), .. }
                if name == "r_nUltimateCharge"
        )));

        // Expire Immortal
        let exp = session.immortal_expires_at_secs.unwrap();
        let _ = session.tick_combat(exp, schemas).unwrap();

        // 3. Damage ult gain updates ch=5 r_CurrentPropValues[2] == 3.0 alongside ch=80 r_nUltimateCharge == 3
        let dmg_bunches = session
            .apply_archway_combat_damage(schemas, 300.0, DEVICE_FERNANDO_FLAME_LANCE)
            .unwrap();
        assert_eq!(session.ultimate_charge, 3);
        let dec_dmg_ch5 = ActorBunchCodec::decode_bunch(
            dmg_bunches
                .iter()
                .find(|b| b.header.ch_index == PLAYABLE_PAWN_CHANNEL_INDEX)
                .unwrap(),
            &schemas.pawn_fernando,
            None,
        )
        .unwrap();
        assert!(dec_dmg_ch5.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property {
                name,
                array_index: 2,
                value: NetValue::Float(v),
                ..
            } if name == "r_CurrentPropValues" && (*v - 3.0).abs() < 1e-3
        )));

        // 4. Passive tick_combat ult gain reaches 100.0 on ch=5 r_CurrentPropValues[2] alongside ch=80
        let full_tick = session.tick_combat(exp + 194.5, schemas).unwrap();
        assert_eq!(session.ultimate_charge, 100);
        let dec_full_ch5 = ActorBunchCodec::decode_bunch(
            full_tick
                .iter()
                .find(|b| b.header.ch_index == PLAYABLE_PAWN_CHANNEL_INDEX)
                .unwrap(),
            &schemas.pawn_fernando,
            None,
        )
        .unwrap();
        assert!(dec_full_ch5.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property {
                name,
                array_index: 2,
                value: NetValue::Float(v),
                ..
            } if name == "r_CurrentPropValues" && (*v - 100.0).abs() < 1e-3
        )));
    }

    #[test]
    fn test_flight041l_power_pool_sync_hermetic() {
        let schemas = ActorReplicationSchemas::hermetic();
        verify_flight041l_power_pool_sync(&schemas);
    }

    #[test]
    fn test_flight041k_gri_and_shield_effect_hermetic() {
        let schemas = ActorReplicationSchemas::hermetic();
        verify_flight041k_gri_and_shield_effect(&schemas);
    }

    #[test]
    fn test_flight041j_gri_and_flame_lance_burn_hermetic() {
        let schemas = ActorReplicationSchemas::hermetic();
        verify_flight041j_gri_and_flame_lance_burn(&schemas);
    }

    #[test]
    fn test_flight041i_item_shop_transition_and_gri_ult_flags_hermetic() {
        let schemas = ActorReplicationSchemas::hermetic();
        verify_item_shop_and_gri_ult_flags(&schemas);
    }

    #[test]
    fn test_flight041h_ult_shield_mount_hermetic() {
        let schemas = ActorReplicationSchemas::hermetic();
        verify_flight041h_ult_shield_mount_with_schemas(&schemas);
    }

    #[test]
    fn test_flight041c_tgdevice_subclass_max_index_hermetic() {
        let schemas = ActorReplicationSchemas::hermetic();
        verify_flight041c_device_subclass_schemas(&schemas);
    }
}
