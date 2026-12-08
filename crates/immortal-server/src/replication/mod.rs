// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! # Actor Replication & Fernando Pawn Spawning
//! Cleanroom implementation of Unreal Engine 3 `UActorChannel` (`ACTOR_CHANNEL_INDEX = 3`)
//! bit-exact replication (`ActorBunchCodec` / `UPackageMapLevel` / `FClassNetCache`),
//! Fernando (`TgPawn_Fernando`, `ChampionId::Fernando = 1026`) pawn lifecycle,
//! and verified hooks into `physics.rs`, `combat/`, and `runtime/`.

pub mod actors;
pub mod dispatch;
pub mod legacy;
pub mod schemas;
pub mod session;
pub mod shop;
pub mod writers;

#[cfg(test)]
mod tests;

pub use actors::{
    fernando_device_spec_for_channel, fernando_inventory_marshal_rows, is_fernando_device_channel,
    BotActor, DeviceActor, DeviceArchetypeKind, FernandoDeviceSpec, PawnActor,
    PlayerControllerActor, FERNANDO_DEVICE_SPECS,
};
pub use legacy::ReplicationPayload;
pub use schemas::{ActorArchetypeRefs, ActorReplicationSchemas};
pub use session::ReplicationSession;

use immortal_core::{ChampionId, DeviceId};
pub use immortal_core::{
    Rotator, Vector3, DEFAULT_PLAYER_CREDITS, FERNANDO_VOICE_PREF_ID,
    MINIMAL_SHOOTING_RANGE_PACKAGES, PHYS_WALKING, ROLE_AUTONOMOUS_PROXY, ROLE_SIMULATED_PROXY,
    SHOOTING_RANGE_SUBLEVELS, STATE_NAME_PLAYER_WALKING, STATE_NAME_SPECTATING,
    TG_GAME_TYPE_SHOOTING_RANGE,
};
pub use immortal_entities::champions::fernando::{
    FERNANDO_BASE_HEALTH, FERNANDO_CURRENT_PROP_VALUES, FERNANDO_DEFAULT_GROUND_SPEED,
    FERNANDO_EQUIP_DEVICES, FERNANDO_IMMORTAL_DURATION_SECS, FERNANDO_IMMORTAL_GROUND_SPEED,
    FERNANDO_MOUNT_GROUND_SPEED,
};
pub use immortal_entities::champions::fernando::{
    FERNANDO_PACING_TYPE, FERNANDO_PHYSICAL_TYPE, NET_INDEX_CLASS_TG_GAME_PALADINS,
    NET_INDEX_CLASS_TG_HUD, NET_INDEX_DEFAULT_TG_DEPLOY_SHIELD_FERNANDO,
    NET_INDEX_DEFAULT_TG_DEVICE, NET_INDEX_DEFAULT_TG_DEVICE_AUTO_HEALING2,
    NET_INDEX_DEFAULT_TG_DEVICE_CHARGE_FERNANDO, NET_INDEX_DEFAULT_TG_DEVICE_EMOTE,
    NET_INDEX_DEFAULT_TG_DEVICE_FERNANDO_IMMORTAL, NET_INDEX_DEFAULT_TG_DEVICE_FERNANDO_INHAND,
    NET_INDEX_DEFAULT_TG_DEVICE_FIREBALL, NET_INDEX_DEFAULT_TG_DEVICE_MOUNT,
    NET_INDEX_DEFAULT_TG_DEVICE_SHIELD_FERNANDO, NET_INDEX_DEFAULT_TG_DEVICE_SPRAY,
    NET_INDEX_DEFAULT_TG_EFFECT_MANAGER, NET_INDEX_DEFAULT_TG_INVENTORY_MANAGER_PLAYER,
    NET_INDEX_DEFAULT_TG_PAWN_FERNANDO, NET_INDEX_DEFAULT_TG_PLAYER_CONTROLLER,
    NET_INDEX_DEFAULT_TG_REP_INFO_DEPLOYABLE, NET_INDEX_DEFAULT_TG_REP_INFO_GAME,
    NET_INDEX_DEFAULT_TG_REP_INFO_PLAYER, NET_INDEX_DEFAULT_TG_REP_INFO_TASK_FORCE,
    SHIELD_BARRIER_SPEC,
};
pub use immortal_entities::maps::shooting_range::{
    is_in_shooting_range_item_shop, ARCHWAY_FERNANDO_PAWN_ID, ARCHWAY_FERNANDO_YAW,
};
use immortal_entities::maps::shooting_range::{
    ARCHWAY_FERNANDO_SPAWN, CONTROLLER_SPAWN, PLAYER_SPAWN,
};
use immortal_net::ACTOR_CHANNEL_INDEX;
pub use immortal_net::{FBitReader, FBitWriter, FInBunch};
use std::time::Duration;

/// Legacy pre-capture MCTS Champion ID for Fernando (`1026`; retail profile ID is `2071`).
pub const FERNANDO_CHAMPION_ID: u32 = ChampionId::LEGACY_FERNANDO.as_u32();
pub const FERNANDO_PAWN_CLASS: &str = immortal_entities::champions::fernando::SPEC.pawn_class;
pub const FERNANDO_SPAWN_X: f32 = 0.0;
pub const FERNANDO_SPAWN_Y: f32 = 0.0;
pub const FERNANDO_SPAWN_Z: f32 = 100.0;
pub const DEVICE_FERNANDO_FLAME_LANCE: u32 = DeviceId::FERNANDO_FLAME_LANCE.as_u32();
/// Order (friendly player team) per `G2_SERVER_PROTOCOL.md` (`Team=0`).
pub const FERNANDO_DEFAULT_TEAM: u8 = 0;

/// Legacy pre-capture MCTS Champion ID for Evie (`1030`; retail profile ID is `2094`).
pub const EVIE_CHAMPION_ID: u32 = ChampionId::LEGACY_EVIE.as_u32();
pub const EVIE_PAWN_CLASS: &str = immortal_entities::champions::evie::SPEC.pawn_class;
pub const EVIE_BOT_CLASS: &str = "TgBot_Evie";
pub const EVIE_SPAWN_X: f32 = 500.0;
pub const EVIE_SPAWN_Y: f32 = 500.0;
pub const EVIE_SPAWN_Z: f32 = 100.0;
pub const EVIE_BASE_HEALTH: f32 = immortal_entities::champions::evie::SPEC
    .base_stats
    .max_health;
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
pub const FLAME_LANCE_MAX_AMMO: i32 = immortal_entities::champions::fernando::SPEC
    .base_stats
    .ammo_capacity;
pub const FLAME_LANCE_BURN_DAMAGE: f32 =
    immortal_entities::champions::fernando::FLAME_LANCE_SPEC.burn_damage_per_tick;
pub const FLAME_LANCE_BURN_TICK_INTERVAL_SECS: f32 =
    immortal_entities::champions::fernando::FLAME_LANCE_SPEC.burn_tick_interval_secs;
pub const FLAME_LANCE_BURN_DURATION_SECS: f32 =
    immortal_entities::champions::fernando::FLAME_LANCE_SPEC.burn_duration_secs;
pub const DEFAULT_REQUIRED_ULTIMATE_CHARGE: i32 = immortal_entities::champions::fernando::SPEC
    .base_stats
    .required_ult_charge;
pub const FERNANDO_SHIELD_DEPLOYABLE_ID: i32 = SHIELD_BARRIER_SPEC.deployable_id;
pub const FERNANDO_SHIELD_PHYSICAL_TYPE: i32 = SHIELD_BARRIER_SPEC.physical_type;
pub const FERNANDO_SHIELD_HEALTH: i32 = SHIELD_BARRIER_SPEC.max_health as i32;
pub const FERNANDO_SHIELD_CACHED_MAX_HEALTH: i32 = SHIELD_BARRIER_SPEC.cached_max_health as i32;
pub const FERNANDO_SHIELD_OVERLAY_MASK: i32 = SHIELD_BARRIER_SPEC.overlay_mask;
pub const FERNANDO_SHIELD_LIFESPAN_SECS: f32 = SHIELD_BARRIER_SPEC.lifespan_secs;
pub const DYNAMIC_CHANNEL_MIN: u32 = 90;
pub const DYNAMIC_CHANNEL_MAX_EXCL: u32 = 900;
pub const INITIAL_UNIQUE_DEPLOYABLE_ID: i32 = 188;

pub const DEFAULT_PLAYER_NAME: &str = "Player";
pub const DEFAULT_PLAYER_ID: i32 = 256;
pub const DEFAULT_CONTROLLER_SPAWN_X: f32 = CONTROLLER_SPAWN.x;
pub const DEFAULT_CONTROLLER_SPAWN_Y: f32 = CONTROLLER_SPAWN.y;
pub const DEFAULT_CONTROLLER_SPAWN_Z: f32 = CONTROLLER_SPAWN.z;
pub const PLAYER_FERNANDO_SPAWN_X: f32 = PLAYER_SPAWN.x;
pub const PLAYER_FERNANDO_SPAWN_Y: f32 = PLAYER_SPAWN.y;
pub const PLAYER_FERNANDO_SPAWN_Z: f32 = PLAYER_SPAWN.z;
pub const PLAYER_FERNANDO_PAWN_ID: i32 = 65;

pub const ARCHWAY_FERNANDO_SPAWN_X: f32 = ARCHWAY_FERNANDO_SPAWN.x;
pub const ARCHWAY_FERNANDO_SPAWN_Y: f32 = ARCHWAY_FERNANDO_SPAWN.y;
pub const ARCHWAY_FERNANDO_SPAWN_Z: f32 = ARCHWAY_FERNANDO_SPAWN.z;
pub const ARCHWAY_FERNANDO_PROFILE_ID: i32 = ChampionId::FERNANDO.as_u32() as i32;
pub const ARCHWAY_FERNANDO_SKIN_ID: i32 = immortal_core::FERNANDO_DEFAULT_SKIN_ID;
pub const ARCHWAY_FERNANDO_WEAPON_SKIN_ID: i32 = immortal_core::FERNANDO_DEFAULT_WEAPON_SKIN_ID;
pub const ARCHWAY_FERNANDO_PHYSICAL_TYPE: i32 = FERNANDO_PHYSICAL_TYPE;
pub const ARCHWAY_FERNANDO_PACING_TYPE: i32 = FERNANDO_PACING_TYPE;
pub const ARCHWAY_FERNANDO_DEVICE_INSTANCE_ID: i32 = 69;
/// `ATgPawn::GetPowerPool()` reads `r_CurrentPropValues[2]` (`Pawn + 0x818`).
pub const PROP_IDX_POWER_POOL: u8 = 2;

pub const DEFAULT_START_TIME: i32 = 96;
pub const DEFAULT_PLAYER_VIEW_DISTANCE: f32 = 7200.0;
pub const CLIENT_BANDWIDTH_CAP: i32 = 25_000;
/// Cadence (~22.5 Hz) for `r_fServerTimeStamp` heartbeat updates on `ch=3`.
pub const SERVER_TIMESTAMP_INTERVAL: Duration = Duration::from_millis(45);
