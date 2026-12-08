// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! `ReplicationSession` state container, `EffectiveKit` wiring, and channel sequence allocators.

use super::actors::{
    fernando_inventory_marshal_rows, BotActor, DeviceActor, PawnActor, PlayerControllerActor,
};
use super::{
    DEFAULT_PLAYER_CREDITS, DEFAULT_PLAYER_ID, DEFAULT_PLAYER_NAME, DEFAULT_START_TIME,
    DYNAMIC_CHANNEL_MAX_EXCL, DYNAMIC_CHANNEL_MIN, FERNANDO_DEFAULT_TEAM,
    FERNANDO_IMMORTAL_GROUND_SPEED, FERNANDO_SPAWN_X, FERNANDO_SPAWN_Y, FERNANDO_SPAWN_Z,
    FLAME_LANCE_CHANNEL_INDEX, INITIAL_UNIQUE_DEPLOYABLE_ID, PLAYER_FERNANDO_PAWN_ID,
};
use crate::combat::ShieldBarrier;
use crate::config::SessionConfig;
use crate::world::WeaponConeParams;
use immortal_core::{Rotator, Vector3};
use immortal_entities::champions::fernando;
use immortal_entities::{preset_by_slug, AbilitySlot, ActiveLoadout, EffectiveKit, MapSpec};
use immortal_net::{
    encode_send_inventory_marshal, Bunch, BunchFlags, BunchHeader, ControlMessage, ObjectRef,
    Ue3ChannelType, MAX_CHSEQUENCE,
};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::time::Instant;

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
    pub effective_kit: EffectiveKit,
    pub active_loadout: ActiveLoadout,
    pub preset_slug: &'static str,
    pub map_spec: &'static MapSpec,
}

impl Default for ReplicationSession {
    fn default() -> Self {
        Self::new()
    }
}

impl ReplicationSession {
    /// Creates a new `ReplicationSession` using the default `retail-8-1` preset and Shooting Range.
    pub fn new() -> Self {
        Self::with_config(&SessionConfig::default())
    }

    /// Creates a `ReplicationSession` configured with `SessionConfig` preset, loadout, and map.
    pub fn with_config(cfg: &SessionConfig) -> Self {
        let champ = &fernando::SPEC;
        let preset = cfg.resolved_preset();
        let map_spec = cfg.resolved_map();
        let active_loadout = cfg.active_loadout.clone().unwrap_or_else(|| ActiveLoadout {
            champion_id: champ.id,
            talent_id: None,
            cards: Vec::new(),
            items: Vec::new(),
        });
        let effective_kit = cfg.resolve_kit(champ);
        let pawn = PawnActor::from_kit(
            champ,
            &effective_kit,
            100,
            FERNANDO_DEFAULT_TEAM,
            Vector3::new(FERNANDO_SPAWN_X, FERNANDO_SPAWN_Y, FERNANDO_SPAWN_Z),
            Rotator::default(),
        );
        let max_ammo = effective_kit.ammo_capacity;
        let req_ult = champ.base_stats.required_ult_charge;

        Self {
            controller: PlayerControllerActor::default(),
            pawn,
            archway_pawn: PawnActor::archway_fernando(),
            weapon_device: DeviceActor::default(),
            bot_opponent: BotActor::default(),
            player_name: DEFAULT_PLAYER_NAME.to_string(),
            player_id: DEFAULT_PLAYER_ID,
            client_unique_id: 0,
            credits: DEFAULT_PLAYER_CREDITS,
            game_type: map_spec.game_type,
            match_has_begun: true,
            controller_location: map_spec.controller_spawn,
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
            playable_pawn_mode: cfg.enable_playable_pawn,
            last_move_timestamp: None,
            server_moves_received: 0,
            server_move_corrections: 0,
            flame_lance_firing: false,
            flame_lance_ammo: max_ammo,
            flame_lance_shots_received: 0,
            flame_lance_ammo_req_ids: VecDeque::with_capacity(32),
            flame_lance_impact_req_ids: VecDeque::with_capacity(32),
            flame_lance_stop_time_secs: None,
            flame_lance_ammo_at_stop: max_ammo,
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
            ultimate_charge: req_ult,
            required_ultimate_charge: req_ult,
            ult_passive_accum: 0.0,
            ult_damage_accum: 0.0,
            zoom_factor: 1.0,
            afk_enabled: false,
            client_ping: 0,
            pending_control_messages: Vec::new(),
            send_inventory_sent: false,
            send_inventory_refreshed: false,
            effective_kit,
            active_loadout,
            preset_slug: preset.slug,
            map_spec,
        }
    }

    /// Recomputes `effective_kit` after item purchases or loadout changes and updates pawn HP bounds.
    pub fn recompute_effective_kit(&mut self) {
        let cfg = SessionConfig {
            balance_preset: Some(self.preset_slug.to_string()),
            active_loadout: Some(self.active_loadout.clone()),
            map_slug: self.map_spec.slug.to_string(),
            ..Default::default()
        };
        let old_max = self.pawn.max_health;
        let next_kit = cfg.resolve_kit(&fernando::SPEC);
        let new_max = next_kit.max_health;
        if (new_max - old_max).abs() > 1e-3 {
            let delta = (new_max - old_max).max(0.0);
            self.pawn.max_health = new_max;
            self.pawn.health = (self.pawn.health + delta).min(new_max);
        }
        self.effective_kit = next_kit;
    }

    #[inline]
    pub fn effective_max_ammo(&self) -> i32 {
        self.effective_kit.ammo_capacity
    }

    pub fn effective_ability_cooldown(&self, slot: AbilitySlot) -> f32 {
        self.effective_kit
            .abilities
            .iter()
            .find(|ab| ab.slot == slot)
            .map_or(0.0, |ab| ab.cooldown_secs)
    }

    pub fn effective_ability_damage(&self, slot: AbilitySlot) -> f32 {
        self.effective_kit
            .abilities
            .iter()
            .find(|ab| ab.slot == slot)
            .map_or(0.0, |ab| ab.damage)
    }

    #[inline]
    pub fn effective_burn_damage_per_tick(&self) -> f32 {
        super::FLAME_LANCE_BURN_DAMAGE * self.effective_kit.burn_damage_mult
    }

    #[inline]
    pub fn effective_cone_params(&self) -> WeaponConeParams {
        WeaponConeParams::from_kit(&self.effective_kit)
    }

    #[inline]
    pub fn effective_immortal_ground_speed(&self) -> f32 {
        FERNANDO_IMMORTAL_GROUND_SPEED * self.effective_kit.modifiers.ground_speed_mult.max(0.0)
    }

    #[inline]
    pub fn effective_shield_health(&self) -> i32 {
        self.effective_kit.shield_health.round() as i32
    }

    #[inline]
    pub fn effective_shield_cached_max_health(&self) -> i32 {
        (self.effective_kit.shield_health * 2.0).round() as i32
    }

    #[inline]
    pub fn current_ground_speed(&self) -> f32 {
        if self.immortal_active {
            self.effective_immortal_ground_speed()
        } else if self.is_mounted {
            self.effective_kit.mount_ground_speed
        } else {
            self.effective_kit.ground_speed
        }
    }

    pub fn preset_spec(&self) -> &'static immortal_entities::BalancePresetSpec {
        preset_by_slug(self.preset_slug).unwrap_or(&immortal_entities::presets::retail_8_1::SPEC)
    }

    /// Drains pending Channel 0 `ControlMessage`s queued while processing inbound actor RPCs.
    pub fn take_pending_control_messages(&mut self) -> Vec<ControlMessage> {
        std::mem::take(&mut self.pending_control_messages)
    }

    /// Builds `NMT_MarshalPackage (0x27)` `SEND_INVENTORY (0x94CA_C4E2)` for playable Fernando.
    pub fn build_send_inventory_control_message(&self) -> ControlMessage {
        let rows = fernando_inventory_marshal_rows();
        let payload = encode_send_inventory_marshal(PLAYER_FERNANDO_PAWN_ID as u8, &rows);
        ControlMessage::MarshalPackage {
            total_size: Some(payload.len() as u32),
            chunk: payload,
        }
    }

    pub fn next_actor_seq(&mut self) -> u32 {
        let seq = self.actor_sequence;
        self.actor_sequence = (self.actor_sequence + 1) % MAX_CHSEQUENCE;
        seq
    }

    pub fn next_bot_seq(&mut self) -> u32 {
        let seq = self.bot_sequence;
        self.bot_sequence = (self.bot_sequence + 1) % MAX_CHSEQUENCE;
        seq
    }

    pub fn next_pawn_seq(&mut self) -> u32 {
        let seq = self.pawn_channel_sequence;
        self.pawn_channel_sequence = (self.pawn_channel_sequence + 1) % MAX_CHSEQUENCE;
        seq
    }

    pub fn next_playable_pawn_seq(&mut self) -> u32 {
        let seq = self.playable_pawn_sequence;
        self.playable_pawn_sequence = (self.playable_pawn_sequence + 1) % MAX_CHSEQUENCE;
        seq
    }

    pub fn next_effect_manager_seq(&mut self) -> u32 {
        let seq = self.effect_manager_sequence;
        self.effect_manager_sequence = (self.effect_manager_sequence + 1) % MAX_CHSEQUENCE;
        seq
    }

    pub fn next_playable_effect_manager_seq(&mut self) -> u32 {
        let seq = self.playable_effect_manager_sequence;
        self.playable_effect_manager_sequence =
            (self.playable_effect_manager_sequence + 1) % MAX_CHSEQUENCE;
        seq
    }

    pub fn next_task_force_seq(&mut self) -> u32 {
        let seq = self.task_force_sequence;
        self.task_force_sequence = (self.task_force_sequence + 1) % MAX_CHSEQUENCE;
        seq
    }

    pub fn next_enemy_task_force_seq(&mut self) -> u32 {
        let seq = self.enemy_task_force_sequence;
        self.enemy_task_force_sequence = (self.enemy_task_force_sequence + 1) % MAX_CHSEQUENCE;
        seq
    }

    pub fn next_inventory_manager_seq(&mut self) -> u32 {
        let seq = self.inventory_manager_sequence;
        self.inventory_manager_sequence = (self.inventory_manager_sequence + 1) % MAX_CHSEQUENCE;
        seq
    }

    pub fn next_flame_lance_seq(&mut self) -> u32 {
        let seq = self.flame_lance_sequence;
        self.flame_lance_sequence = (self.flame_lance_sequence + 1) % MAX_CHSEQUENCE;
        seq
    }

    pub fn next_device_seq(&mut self, ch_index: u32) -> u32 {
        if ch_index == FLAME_LANCE_CHANNEL_INDEX {
            return self.next_flame_lance_seq();
        }
        let entry = self.device_sequences.entry(ch_index).or_insert(1);
        let seq = *entry;
        *entry = (*entry + 1) % MAX_CHSEQUENCE;
        seq
    }

    pub fn next_bot_pri_seq(&mut self) -> u32 {
        let seq = self.bot_pri_sequence;
        self.bot_pri_sequence = (self.bot_pri_sequence + 1) % MAX_CHSEQUENCE;
        seq
    }

    pub fn next_pri_seq(&mut self) -> u32 {
        let seq = self.pri_sequence;
        self.pri_sequence = (self.pri_sequence + 1) % MAX_CHSEQUENCE;
        seq
    }

    pub fn next_gri_seq(&mut self) -> u32 {
        let seq = self.gri_sequence;
        self.gri_sequence = (self.gri_sequence + 1) % MAX_CHSEQUENCE;
        seq
    }

    pub(crate) fn allocate_dynamic_channel(&mut self) -> u32 {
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

    pub(crate) fn next_dynamic_channel_seq(&mut self, ch_index: u32) -> u32 {
        let entry = self.dynamic_channel_sequences.entry(ch_index).or_insert(1);
        let seq = *entry;
        *entry = (*entry + 1) % MAX_CHSEQUENCE;
        seq
    }

    pub(crate) fn encode_actor_channel_close_bunch(&mut self, ch_index: u32) -> Bunch {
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

    pub(crate) fn push_bounded_req_id(queue: &mut VecDeque<i32>, id: i32) {
        if queue.len() >= 32 {
            queue.pop_front();
        }
        queue.push_back(id);
    }
}
