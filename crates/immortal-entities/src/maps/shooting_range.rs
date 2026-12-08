// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Shooting Range (`Shootingrange_P`, `MapId(1615)`) map specification (`CAP-04`/`CAP-05`).

use crate::catalog::{BotFixtureSpec, MapSpec, WorldBounds};
use immortal_core::{
    BotTemplateId, ChampionId, MapId, QueueId, Rotator, Vector3, FERNANDO_DEFAULT_SKIN_ID,
    FERNANDO_DEFAULT_WEAPON_SKIN_ID, SHOOTING_RANGE_SUBLEVELS, TG_GAME_TYPE_SHOOTING_RANGE,
};

pub const PLAYER_SPAWN: Vector3 = Vector3::new(-224.0, 0.0, 259.0);
pub const CONTROLLER_SPAWN: Vector3 = Vector3::new(-224.0, 0.0, 203.0);

pub const ARCHWAY_FERNANDO_SPAWN: Vector3 = Vector3::new(1890.0, 239.0, 259.0);
pub const ARCHWAY_FERNANDO_YAW: i32 = 64512;
pub const ARCHWAY_FERNANDO_PAWN_ID: i32 = 64;

/// Spawn-room item-shop alcove box (`r_bIsInItemShop` flips false past `|Y| >= 192`, `CAP-05`).
pub const SHOOTING_RANGE_ITEM_SHOP_BOUNDS: WorldBounds = WorldBounds {
    min: Vector3::new(-448.0, -191.999, 100.0),
    max: Vector3::new(0.0, 191.999, 450.0),
};

/// Returns `true` when `loc` lies inside the Shooting Range spawn-room / item-shop alcove.
pub fn is_in_shooting_range_item_shop(loc: [f32; 3]) -> bool {
    (loc[0] - PLAYER_SPAWN.x).abs() <= 224.0
        && (loc[1] - PLAYER_SPAWN.y).abs() < 192.0
        && loc[2] >= 100.0
        && loc[2] <= 450.0
}

/// Verified Shooting Range bot fixtures (`CAP-04` / `UACTOR_CHANNEL_WIRE_SPEC.md`).
pub const SHOOTING_RANGE_BOTS: &[BotFixtureSpec] = &[
    BotFixtureSpec {
        name: "Fernando",
        champion_id: ChampionId::FERNANDO,
        bot_template_id: BotTemplateId::FERNANDO,
        pawn_id: ARCHWAY_FERNANDO_PAWN_ID,
        skin_id: FERNANDO_DEFAULT_SKIN_ID,
        weapon_skin_id: FERNANDO_DEFAULT_WEAPON_SKIN_ID,
        team: 1,
        location: ARCHWAY_FERNANDO_SPAWN,
        rotation: Rotator::new(0, ARCHWAY_FERNANDO_YAW, 0),
    },
    BotFixtureSpec {
        name: "Viktor",
        champion_id: ChampionId::VIKTOR,
        bot_template_id: BotTemplateId::VIKTOR,
        pawn_id: 50,
        skin_id: 0,
        weapon_skin_id: 0,
        team: 1,
        location: Vector3::new(254.0, -1969.0, 254.0),
        rotation: Rotator::new(0, 16384, 0),
    },
    BotFixtureSpec {
        name: "Ying",
        champion_id: ChampionId::YING,
        bot_template_id: BotTemplateId::YING,
        pawn_id: 36,
        skin_id: 0,
        weapon_skin_id: 0,
        team: 1,
        location: Vector3::new(4.0, -1977.0, 249.0),
        rotation: Rotator::new(0, 16384, 0),
    },
];

/// Canonical Shooting Range `MapSpec` (`MapId(1615)`, `Shootingrange_P`).
pub const SPEC: MapSpec = MapSpec {
    id: MapId::SHOOTING_RANGE,
    slug: "shooting-range",
    name: "Shooting Range",
    package_name: "Shootingrange_P",
    game_class: "TgGame.TgGame_Paladins_ShootingRange",
    game_type: TG_GAME_TYPE_SHOOTING_RANGE,
    default_queue_id: QueueId::SHOOTING_RANGE,
    sublevels: SHOOTING_RANGE_SUBLEVELS,
    player_spawn: PLAYER_SPAWN,
    player_rotation: Rotator::new(0, 0, 0),
    controller_spawn: CONTROLLER_SPAWN,
    item_shop_bounds: SHOOTING_RANGE_ITEM_SHOP_BOUNDS,
    bot_fixtures: SHOOTING_RANGE_BOTS,
};
