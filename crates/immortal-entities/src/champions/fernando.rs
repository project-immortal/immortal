// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Golden reference champion specification for Fernando (`TgPawn_Fernando`, Flight 041 / `CAP-05`).

use crate::abilities::{
    AbilityBehavior, AuraSpec, BarrierSpec, ConeDotSpec, DashSpec, MountSpec, ProjectileSpec,
    MOUNT_DEVICE_SPEC,
};
use crate::catalog::{
    AbilitySlot, AbilitySpec, CardSpec, ChampionBaseStats, ChampionSpec, DeviceKind, DeviceSpec,
    TalentSpec,
};
use immortal_core::{
    AbilityId, BotTemplateId, CardId, ChampionId, DeviceId, StatModifiers, TalentId,
    FERNANDO_DEFAULT_SKIN_ID, FERNANDO_DEFAULT_WEAPON_SKIN_ID, FERNANDO_VOICE_PREF_ID,
};

// Verified TgGame.upk NetIndex values for Default__ archetypes and Class exports.
pub const NET_INDEX_DEFAULT_TG_PLAYER_CONTROLLER: i32 = 18_964;
pub const NET_INDEX_DEFAULT_TG_PAWN_FERNANDO: i32 = 49_289;
pub const NET_INDEX_DEFAULT_TG_REP_INFO_PLAYER: i32 = 54_728;
pub const NET_INDEX_DEFAULT_TG_REP_INFO_GAME: i32 = 41_505;
pub const NET_INDEX_DEFAULT_TG_REP_INFO_TASK_FORCE: i32 = 54_909;
pub const NET_INDEX_DEFAULT_TG_EFFECT_MANAGER: i32 = 39_558;
pub const NET_INDEX_DEFAULT_TG_INVENTORY_MANAGER_PLAYER: i32 = 46_006;
pub const NET_INDEX_DEFAULT_TG_DEVICE: i32 = 10_820;
pub const NET_INDEX_DEFAULT_TG_DEVICE_FERNANDO_INHAND: i32 = 26_696;
pub const NET_INDEX_DEFAULT_TG_DEVICE_FERNANDO_IMMORTAL: i32 = 26_687;
pub const NET_INDEX_DEFAULT_TG_DEVICE_FIREBALL: i32 = 26_698;
pub const NET_INDEX_DEFAULT_TG_DEVICE_CHARGE_FERNANDO: i32 = 24_656;
pub const NET_INDEX_DEFAULT_TG_DEVICE_EMOTE: i32 = 26_519;
pub const NET_INDEX_DEFAULT_TG_DEVICE_AUTO_HEALING2: i32 = 23_153;
pub const NET_INDEX_DEFAULT_TG_DEVICE_SHIELD_FERNANDO: i32 = 31_415;
pub const NET_INDEX_DEFAULT_TG_DEVICE_SPRAY: i32 = 31_780;
pub const NET_INDEX_DEFAULT_TG_DEVICE_MOUNT: i32 = 28_937;
pub const NET_INDEX_DEFAULT_TG_DEPLOY_SHIELD_FERNANDO: i32 = 22_046;
pub const NET_INDEX_DEFAULT_TG_REP_INFO_DEPLOYABLE: i32 = 54_174;
pub const NET_INDEX_CLASS_TG_HUD: i32 = 45_835;
pub const NET_INDEX_CLASS_TG_GAME_PALADINS: i32 = 42_511;

pub const FERNANDO_BASE_HEALTH: f32 = 4600.0;
pub const FERNANDO_DEFAULT_GROUND_SPEED: f32 = 350.0;
pub const FERNANDO_IMMORTAL_GROUND_SPEED: f32 = 175.0;
pub const FERNANDO_MOUNT_GROUND_SPEED: f32 = 595.0;
pub const FERNANDO_IMMORTAL_DURATION_SECS: f32 = 4.0;
pub const FERNANDO_PHYSICAL_TYPE: i32 = 10034;
pub const FERNANDO_PACING_TYPE: i32 = 10013;
pub const SHIELD_MAX_HP: f32 = 4000.0;

pub const FLAME_LANCE_SPEC: ConeDotSpec = ConeDotSpec {
    range_uu: 1200.0,
    half_angle_deg: 15.0,
    direct_tick_damage: 35.0,
    tick_interval_secs: 0.1,
    ammo_cost_per_tick: 2,
    burn_damage_per_tick: 40.0,
    burn_tick_interval_secs: 0.4,
    burn_duration_secs: 1.6,
};

pub const SHIELD_BARRIER_SPEC: BarrierSpec = BarrierSpec {
    max_health: SHIELD_MAX_HP,
    cached_max_health: 8000.0,
    width_uu: 400.0,
    height_uu: 300.0,
    deployable_id: 704,
    physical_type: 10035,
    overlay_mask: 48,
    lifespan_secs: 298.0,
    cancel_cooldown_secs: 0.5,
};

pub const FIREBALL_SPEC: ProjectileSpec = ProjectileSpec {
    radius_uu: 40.0,
    velocity_uu_per_sec: 3500.0,
    base_damage: 450.0,
    pierce_bonus_ratio: 0.20,
    cooldown_secs: 7.0,
};

pub const CHARGE_SPEC: DashSpec = DashSpec {
    speed_uu_per_sec: 1500.0,
    impact_damage: 200.0,
    cooldown_secs: 10.0,
    fallback_distance_uu: 1000.0,
    sweep_radius_uu: 45.0,
};

pub const IMMORTAL_AURA_SPEC: AuraSpec = AuraSpec {
    radius_uu: 600.0,
    min_health_floor: 1500.0,
    duration_secs: FERNANDO_IMMORTAL_DURATION_SECS,
    caster_ground_speed: FERNANDO_IMMORTAL_GROUND_SPEED,
    cc_immune: true,
};

pub const FERNANDO_MOUNT_SPEC: MountSpec = MountSpec {
    ground_speed: FERNANDO_MOUNT_GROUND_SPEED,
    device_id: DeviceId::FERNANDO_MOUNT,
    channel_index: 58,
    equipped_at: 23,
};

/// `r_CurrentPropValues` defaults observed on `TgPawn_Fernando` (`CAP-04`/`CAP-05`).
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

/// Archway unpossessed bot `r_EquipDeviceInfo` `(slot, device_id, device_instance_id)` (`CAP-04`).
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

macro_rules! device_spec {
    ($id:expr, $name:expr, $class:expr, $net:expr, $kind:expr, $ch:expr, $inst:expr, $slot:expr, $inv:expr, $seed:expr, $val:expr, $abil:expr, $inhand:expr) => {
        DeviceSpec {
            device_id: $id,
            name: $name,
            archetype_class: $class,
            default_object_net_index: $net,
            kind: $kind,
            channel_index: $ch,
            device_instance_id: $inst,
            equipped_at: $slot,
            inventory_id: $inv,
            recoil_seed: $seed,
            equipped_slot_value_id: $val,
            is_ability: $abil,
            is_inhand_weapon: $inhand,
        }
    };
}

/// All 12 `TgDevice` entries for playable Fernando (`CAP-05` / Flight 039-041).
pub const FERNANDO_DEVICES: &[DeviceSpec; 12] = &[
    device_spec!(DeviceId::FERNANDO_FLAME_LANCE, "Flame Lance", "TgDevice_FernandoInhand", NET_INDEX_DEFAULT_TG_DEVICE_FERNANDO_INHAND, DeviceKind::InhandWeapon, 48, 179, 1, -144, 255, 221, false, true),
    device_spec!(DeviceId::FERNANDO_IMMORTAL, "Immortal", "TgDevice_FernandoImmortal", NET_INDEX_DEFAULT_TG_DEVICE_FERNANDO_IMMORTAL, DeviceKind::Ultimate, 49, 175, 2, -140, 4815, 198, true, false),
    device_spec!(DeviceId::FERNANDO_FIREBALL, "Fireball", "TgDevice_Fireball", NET_INDEX_DEFAULT_TG_DEVICE_FIREBALL, DeviceKind::ProjectileAbility, 50, 177, 3, -142, 15630, 200, true, false),
    device_spec!(DeviceId::FERNANDO_CHARGE, "Charge", "TgDevice_ChargeFernando", NET_INDEX_DEFAULT_TG_DEVICE_CHARGE_FERNANDO, DeviceKind::MovementAbility, 51, 176, 4, -141, 3852, 199, true, false),
    device_spec!(DeviceId::FERNANDO_EMOTE, "Emote", "TgDevice_Emote", NET_INDEX_DEFAULT_TG_DEVICE_EMOTE, DeviceKind::Emote, 52, 178, 7, -143, 11753, 203, false, false),
    device_spec!(DeviceId::FERNANDO_AUTO_HEALING_2, "OutOfCombatHeal", "TgDevice_AutoHealing2", NET_INDEX_DEFAULT_TG_DEVICE_AUTO_HEALING2, DeviceKind::AutoHealing, 53, 180, 13, -145, 5046, 501, false, false),
    device_spec!(DeviceId::FERNANDO_AUX_13029, "FernandoPassiveAux", "TgDevice", NET_INDEX_DEFAULT_TG_DEVICE, DeviceKind::Auxiliary, 54, 181, 15, -146, 447, 823, false, false),
    device_spec!(DeviceId::FERNANDO_SHIELD, "Shield", "TgDevice_ShieldFernando", NET_INDEX_DEFAULT_TG_DEVICE_SHIELD_FERNANDO, DeviceKind::Shield, 55, 182, 16, -147, 10046, 996, true, false),
    device_spec!(DeviceId::FERNANDO_SPRAY, "Spray", "TgDevice_Spray", NET_INDEX_DEFAULT_TG_DEVICE_SPRAY, DeviceKind::Spray, 56, 183, 17, -148, 351, 997, false, false),
    MOUNT_DEVICE_SPEC,
    device_spec!(DeviceId::FERNANDO_AUX_14319, "FernandoAux14319", "TgDevice", NET_INDEX_DEFAULT_TG_DEVICE, DeviceKind::Auxiliary, 59, 185, 24, -150, 8301, 1004, true, false),
    device_spec!(DeviceId::FERNANDO_AUX_29030, "FernandoAux29030", "TgDevice", NET_INDEX_DEFAULT_TG_DEVICE, DeviceKind::Auxiliary, 60, 186, 28, -151, 26374, 10924, true, false),
];

pub const FERNANDO_ABILITIES: &[AbilitySpec] = &[
    AbilitySpec { id: AbilityId(10774), slug: "fernando-flame-lance", name: "Flame Lance", slot: AbilitySlot::Primary, device_id: DeviceId::FERNANDO_FLAME_LANCE, cooldown_secs: 0.0, base_damage: 35.0, duration_secs: 0.0, range_uu: 1200.0, behavior: Some(AbilityBehavior::ConeDot(FLAME_LANCE_SPEC)), description: "Close-range flame cone dealing 35 per 0.1s tick plus 40 burn DoT." },
    AbilitySpec { id: AbilityId(11059), slug: "fernando-shield", name: "Shield", slot: AbilitySlot::AltFire, device_id: DeviceId::FERNANDO_SHIELD, cooldown_secs: 0.5, base_damage: 0.0, duration_secs: 298.0, range_uu: 400.0, behavior: Some(AbilityBehavior::Barrier(SHIELD_BARRIER_SPEC)), description: "Projects a 4000 HP forward barrier; 0.5s cancel cooldown." },
    AbilitySpec { id: AbilityId(11481), slug: "fernando-fireball", name: "Fireball", slot: AbilitySlot::Ability1, device_id: DeviceId::FERNANDO_FIREBALL, cooldown_secs: 7.0, base_damage: 450.0, duration_secs: 0.0, range_uu: 3500.0, behavior: Some(AbilityBehavior::Projectile(FIREBALL_SPEC)), description: "Piercing fire projectile dealing 450 damage (+20% per extra target)." },
    AbilitySpec { id: AbilityId(10289), slug: "fernando-charge", name: "Charge", slot: AbilitySlot::Movement, device_id: DeviceId::FERNANDO_CHARGE, cooldown_secs: 10.0, base_damage: 200.0, duration_secs: 0.0, range_uu: 1000.0, behavior: Some(AbilityBehavior::Dash(CHARGE_SPEC)), description: "Forward dash at 1500 UU/s dealing 200 impact damage." },
    AbilitySpec { id: AbilityId(13008), slug: "fernando-immortal", name: "Immortal", slot: AbilitySlot::Ultimate, device_id: DeviceId::FERNANDO_IMMORTAL, cooldown_secs: 0.0, base_damage: 0.0, duration_secs: 4.0, range_uu: 600.0, behavior: Some(AbilityBehavior::Aura(IMMORTAL_AURA_SPEC)), description: "4.0s CC-immune aura clamping nearby allies above 1500 HP." },
];

/// Placeholder Aegis talent stub pending `OBL-PROP-001` UPK talent extraction.
pub const FERNANDO_TALENTS: &[TalentSpec] = &[TalentSpec {
    id: TalentId(207101),
    slug: "fernando-aegis",
    name: "Aegis",
    champion_id: ChampionId::FERNANDO,
    modifiers: StatModifiers {
        infinite_shield: false,
        shield_cooldown_mult: 1.0,
        ..StatModifiers::identity()
    },
    is_placeholder: true,
    notes: "Placeholder Aegis stub pending OBL-PROP-001 UPK talent table extraction.",
}];

/// Placeholder starter card stub pending `OBL-PROP-001` `m_CardDeck` wire capture.
pub const FERNANDO_CARDS: &[CardSpec] = &[CardSpec {
    id: CardId(207101),
    slug: "fernando-cavalier-stub",
    name: "Cavalier (Placeholder)",
    champion_id: ChampionId::FERNANDO,
    base_modifiers_per_rank: StatModifiers {
        max_health_flat: 150.0,
        ..StatModifiers::identity()
    },
    max_rank: 5,
    is_placeholder: true,
}];

/// Canonical Fernando `ChampionSpec`.
pub const SPEC: ChampionSpec = ChampionSpec {
    id: ChampionId::FERNANDO,
    legacy_marshal_id: Some(ChampionId::LEGACY_FERNANDO.as_u32()),
    bot_template_id: BotTemplateId::FERNANDO,
    slug: "fernando",
    name: "Fernando",
    pawn_class: "TgPawn_Fernando",
    pawn_archetype_net_index: Some(NET_INDEX_DEFAULT_TG_PAWN_FERNANDO),
    default_skin_id: FERNANDO_DEFAULT_SKIN_ID,
    default_weapon_skin_id: FERNANDO_DEFAULT_WEAPON_SKIN_ID,
    voice_pref_id: Some(FERNANDO_VOICE_PREF_ID),
    physical_type: Some(FERNANDO_PHYSICAL_TYPE),
    pacing_type: Some(FERNANDO_PACING_TYPE),
    base_stats: ChampionBaseStats {
        max_health: FERNANDO_BASE_HEALTH,
        ground_speed: FERNANDO_DEFAULT_GROUND_SPEED,
        mount_ground_speed: FERNANDO_MOUNT_GROUND_SPEED,
        collision_radius: 45.0,
        collision_height: 180.0,
        head_radius: 22.0,
        ammo_capacity: 100,
        required_ult_charge: 100,
        power_pool_max: 100.0,
    },
    abilities: FERNANDO_ABILITIES,
    devices: FERNANDO_DEVICES,
    talents: FERNANDO_TALENTS,
    cards: FERNANDO_CARDS,
    is_playable_vertical_slice: true,
};
