// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Replicated UE3 actor state structs and Fernando `TgDevice` catalog mappings.

use super::{
    ARCHWAY_FERNANDO_SPAWN_X, ARCHWAY_FERNANDO_SPAWN_Y, ARCHWAY_FERNANDO_SPAWN_Z,
    ARCHWAY_FERNANDO_YAW, BOT_EVIE_NAME, CONTROLLER_NAME, DEVICE_FERNANDO_FLAME_LANCE,
    DEVICE_FERNANDO_INHAND, EVIE_BASE_HEALTH, EVIE_DEFAULT_TEAM, EVIE_SPAWN_X, EVIE_SPAWN_Y,
    EVIE_SPAWN_Z, FERNANDO_BASE_HEALTH, FERNANDO_DEFAULT_TEAM, FERNANDO_PAWN_CLASS,
    FERNANDO_SPAWN_X, FERNANDO_SPAWN_Y, FERNANDO_SPAWN_Z, LOCAL_PLAYER_NAME, PAWN_EVIE_NAME,
};
use immortal_core::{ChampionId, Rotator, Vector3};
use immortal_entities::champions::fernando::FERNANDO_DEVICES;
use immortal_entities::{ChampionSpec, DeviceKind, DeviceSpec, EffectiveKit};
use immortal_net::ACTOR_CHANNEL_INDEX;
use serde::{Deserialize, Serialize};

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

const fn archetype_for_kind(kind: DeviceKind) -> DeviceArchetypeKind {
    match kind {
        DeviceKind::InhandWeapon => DeviceArchetypeKind::FernandoInhand,
        DeviceKind::Shield => DeviceArchetypeKind::ShieldFernando,
        DeviceKind::ProjectileAbility => DeviceArchetypeKind::Fireball,
        DeviceKind::MovementAbility => DeviceArchetypeKind::ChargeFernando,
        DeviceKind::Ultimate => DeviceArchetypeKind::FernandoImmortal,
        DeviceKind::Mount => DeviceArchetypeKind::Mount,
        DeviceKind::Emote => DeviceArchetypeKind::Emote,
        DeviceKind::Spray => DeviceArchetypeKind::Spray,
        DeviceKind::AutoHealing => DeviceArchetypeKind::AutoHealing2,
        DeviceKind::Auxiliary => DeviceArchetypeKind::TgDevice,
    }
}

const fn device_spec_to_fernando(d: &DeviceSpec) -> FernandoDeviceSpec {
    FernandoDeviceSpec {
        ch_index: d.channel_index,
        archetype: archetype_for_kind(d.kind),
        device_id: d.device_id.as_u32() as i32,
        device_instance_id: d.device_instance_id,
        equipped_at: d.equipped_at,
        inventory_id: d.inventory_id,
        recoil_seed: d.recoil_seed,
        equipped_slot_value_id: d.equipped_slot_value_id,
        is_ability: d.is_ability,
        is_flame_lance: d.is_inhand_weapon,
    }
}

const FERNANDO_DEVICE_SPECS_ARRAY: [FernandoDeviceSpec; 12] = [
    device_spec_to_fernando(&FERNANDO_DEVICES[0]),
    device_spec_to_fernando(&FERNANDO_DEVICES[1]),
    device_spec_to_fernando(&FERNANDO_DEVICES[2]),
    device_spec_to_fernando(&FERNANDO_DEVICES[3]),
    device_spec_to_fernando(&FERNANDO_DEVICES[4]),
    device_spec_to_fernando(&FERNANDO_DEVICES[5]),
    device_spec_to_fernando(&FERNANDO_DEVICES[6]),
    device_spec_to_fernando(&FERNANDO_DEVICES[7]),
    device_spec_to_fernando(&FERNANDO_DEVICES[8]),
    device_spec_to_fernando(&FERNANDO_DEVICES[9]),
    device_spec_to_fernando(&FERNANDO_DEVICES[10]),
    device_spec_to_fernando(&FERNANDO_DEVICES[11]),
];

/// All 12 `TgDevice` channels for playable Fernando (`CAP-05` / `Flight 039`),
/// derived directly from `immortal_entities::champions::fernando::FERNANDO_DEVICES`.
pub const FERNANDO_DEVICE_SPECS: &[FernandoDeviceSpec; 12] = &FERNANDO_DEVICE_SPECS_ARRAY;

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

/// Builds the 12 `InventoryMarshalRow` entries for `SEND_INVENTORY (0x94CA_C4E2)`.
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

/// Champion Pawn Actor definition and replicated properties.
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
    /// Constructs a `PawnActor` populated from a `ChampionSpec` and resolved `EffectiveKit`.
    pub fn from_kit(
        champ: &ChampionSpec,
        kit: &EffectiveKit,
        actor_id: u32,
        team: u8,
        location: Vector3,
        rotation: Rotator,
    ) -> Self {
        let weapon_device_id = champ
            .devices
            .iter()
            .find(|d| d.is_inhand_weapon)
            .map_or(DEVICE_FERNANDO_FLAME_LANCE, |d| d.device_id.as_u32());
        Self {
            actor_id,
            class_name: champ.pawn_class.to_string(),
            champion_id: champ.id,
            weapon_device_id,
            team,
            location,
            rotation,
            velocity: Vector3::zero(),
            health: kit.max_health,
            max_health: kit.max_health,
        }
    }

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
