// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Inbound `C->S` actor RPC dispatch, authoritative movement validation, and combat damage hooks.

use super::actors::is_fernando_device_channel;
use super::writers::{find_rpc_param, prop_item, rpc_item, rpc_param};
use super::{
    ActorReplicationSchemas, ReplicationSession, ARCHWAY_FERNANDO_PAWN_ID, BOT_PRI_CHANNEL_INDEX,
    INVENTORY_MANAGER_CHANNEL_INDEX, MOUNT_CHANNEL_INDEX, PLAYABLE_PAWN_CHANNEL_INDEX,
    PLAYER_CONTROLLER_CHANNEL_INDEX, PLAYER_FERNANDO_PAWN_ID, PLAYER_PAWN_CHANNEL_INDEX,
    PRI_CHANNEL_INDEX, STATE_NAME_PLAYER_WALKING,
};
use crate::combat::{apply_immortal_aura_clamp, HitResult, TargetHitbox};
use crate::physics::resolve_surface_velocity;
use crate::runtime::maps::is_in_map_item_shop;
use crate::world::WorldCollisionScene;
use anyhow::Result;
use immortal_core::{Rotator, Vector3};
use immortal_entities::champions::fernando;
use immortal_net::{
    encode_combat_message_marshal, ActorBunch, ActorBunchCodec, Bunch, CombatMessagePayload,
    ControlMessage, NetName, NetValue, ReplicatedItem, RpcParamValue,
};

const MAX_VISIBLE_SUBLEVELS: usize = 64;

fn rpc_int_param(params: &[RpcParamValue], name: &str, default: i32) -> i32 {
    match find_rpc_param(params, name) {
        Some(NetValue::Int(v)) => *v,
        _ => default,
    }
}

impl ReplicationSession {
    /// Processes decoded inbound `C->S` actor RPCs/properties, returning authoritative reply bunches.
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
                if let Some(NetValue::Vector(cam)) = find_rpc_param(params, "CamLoc") {
                    self.camera_location = Some(*cam);
                }
                if let Some(NetValue::Int(py)) = find_rpc_param(params, "CamPitchAndYaw") {
                    self.camera_pitch_yaw = Some(*py);
                }
            }
            (PLAYER_CONTROLLER_CHANNEL_INDEX, "ServerUpdateLevelVisibility") => {
                let pkg = match find_rpc_param(params, "PackageName") {
                    Some(NetValue::Name(NetName::Dynamic { name, .. })) => Some(name.clone()),
                    Some(NetValue::Name(NetName::Hardcoded(idx))) => Some(format!("Hard_{idx}")),
                    _ => None,
                };
                if let Some(pkg_name) = pkg.filter(|p| {
                    self.visible_sublevels.len() < MAX_VISIBLE_SUBLEVELS
                        || self.visible_sublevels.contains_key(p)
                }) {
                    let vis = matches!(
                        find_rpc_param(params, "bIsVisible"),
                        Some(NetValue::Bool(true))
                    );
                    self.visible_sublevels.insert(pkg_name, vis);
                }
            }
            (
                PLAYER_CONTROLLER_CHANNEL_INDEX,
                "ServerSetToggleZoom" | "ServerToggleAFK" | "ServerSetAutoPurchase",
            ) => {
                let (key, slot) = match name {
                    "ServerSetToggleZoom" => ("bToggleZoom", &mut self.toggle_zoom),
                    "ServerToggleAFK" => ("bEnabled", &mut self.afk_enabled),
                    _ => ("bAutoPurchase", &mut self.auto_purchase),
                };
                if let Some(NetValue::Bool(b)) = find_rpc_param(params, key) {
                    *slot = *b;
                }
            }
            (PLAYER_CONTROLLER_CHANNEL_INDEX, "ServerUpdatePing") => {
                self.client_ping = rpc_int_param(params, "NewPing", self.client_ping);
            }
            (PLAYER_CONTROLLER_CHANNEL_INDEX, "ServerSetZoomFactor") => {
                if let Some(NetValue::Float(zoom)) = find_rpc_param(params, "fZoom") {
                    self.zoom_factor = *zoom;
                }
            }
            (
                PLAYER_CONTROLLER_CHANNEL_INDEX,
                "ServerViewSelf"
                | "ServerRequestEquipPassive"
                | "ServerShortTimeout"
                | "ServerRequestGraphData"
                | "OldServerMove",
            ) => tracing::debug!("C->S ch=3 {}", name),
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
            (PLAYER_CONTROLLER_CHANNEL_INDEX, "ServerMove" | "DualServerMove") => {
                return self.handle_server_move(params, schemas, world);
            }
            (PLAYER_CONTROLLER_CHANNEL_INDEX, "ServerPurchaseItem") => {
                return self.handle_purchase_item(
                    rpc_int_param(params, "nLootTableId", 0),
                    rpc_int_param(params, "nLootTableItemId", 0),
                    rpc_int_param(params, "nItemCount", 1),
                    schemas,
                );
            }
            (PLAYER_CONTROLLER_CHANNEL_INDEX, "ServerRequestAddTempItem") => {
                return self.handle_purchase_item(
                    0,
                    rpc_int_param(params, "nId", 0),
                    rpc_int_param(params, "nRank", 1),
                    schemas,
                );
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
            ) if self.is_mounted => return self.encode_dismount_bunches(schemas),
            (
                MOUNT_CHANNEL_INDEX,
                "ServerStopFire"
                | "OnCanceled"
                | "InterruptFiringServerOnly"
                | "InterruptFiring"
                | "ServerForceStopFire",
            ) => {}
            (ch, rpc_name) if is_fernando_device_channel(ch) => {
                let mut replies = Vec::new();
                let unready_ult = ch == 49
                    && (self.immortal_active
                        || self.ultimate_charge < self.required_ultimate_charge);
                let is_fire = [
                    "ServerStartFire",
                    "ServerRestartFireLoop",
                    "ServerInstantFire",
                    "ServerInstantFireSingleImpact",
                    "ServerProjectileFire",
                ]
                .contains(&rpc_name);
                if self.is_mounted
                    && !unready_ult
                    && matches!(ch, 48 | 49 | 50 | 51 | 55)
                    && is_fire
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
            }
            (PRI_CHANNEL_INDEX, "ServerFinalizeRemoteUserData") => {
                self.remote_user_data_finalized = true;
            }
            _ => tracing::debug!("C->S ch={} unhandled RPC {}: {:?}", ch_index, name, params),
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
        let view = rpc_int_param(params, "View", 0);
        let dt = self
            .last_move_timestamp
            .map(|prev| (*timestamp - prev).clamp(0.001, 0.25))
            .unwrap_or(0.016);
        self.last_move_timestamp = Some(*timestamp);
        self.server_moves_received = self.server_moves_received.saturating_add(1);

        let arr = |v: Vector3| [v.x, v.y, v.z];
        let res = world.resolve_player_move(arr(self.pawn.location), *client_loc, accel, dt);
        let [ax, ay, az] = res.accepted_location;
        let [vx, vy, vz] = res.velocity;
        self.pawn.location = Vector3::new(ax, ay, az);
        self.pawn.velocity = Vector3::new(vx, vy, vz);
        let uview = view as u32;
        self.pawn.rotation =
            Rotator::new(((uview >> 16) & 0xFFFF) as i32, (uview & 0xFFFF) as i32, 0);
        self.controller_location = self.pawn.location;

        if self.server_moves_received == 1 {
            tracing::info!(
                "🏃 First live C->S ServerMove received: ts={:.3} client_loc={:?} accepted={:?} corr={}",
                timestamp, client_loc, res.accepted_location, res.needs_correction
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
        let fparam = |k, v| rpc_param(k, Some(vec![NetValue::Float(v)]));
        let reply_item = if res.needs_correction {
            self.server_move_corrections = self.server_move_corrections.saturating_add(1);
            rpc_item(
                pc_cache,
                "ShortClientAdjustPosition",
                vec![
                    fparam("TimeStamp", *timestamp),
                    rpc_param(
                        "NewState",
                        Some(vec![NetValue::Name(NetName::Hardcoded(
                            STATE_NAME_PLAYER_WALKING,
                        ))]),
                    ),
                    rpc_param("newPhysics", Some(vec![NetValue::Enum(res.physics)])),
                    fparam("NewLocX", res.accepted_location[0]),
                    fparam("NewLocY", res.accepted_location[1]),
                    fparam("NewLocZ", res.accepted_location[2]),
                    rpc_param("NewBase", None),
                ],
            )?
        } else {
            rpc_item(
                pc_cache,
                "ClientAckGoodMove",
                vec![fparam("TimeStamp", *timestamp)],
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
        let now_in_shop = is_in_map_item_shop(self.map_spec, res.accepted_location);
        if self.playable_pawn_mode && now_in_shop != self.is_in_item_shop {
            self.is_in_item_shop = now_in_shop;
            let pawn_seq = self.next_playable_pawn_seq();
            out.push(Self::encode_single_prop(
                &schemas.pawn_fernando,
                PLAYABLE_PAWN_CHANNEL_INDEX,
                pawn_seq,
                "r_bIsInItemShop",
                NetValue::Bool(now_in_shop),
            )?);
        }
        Ok(out)
    }

    pub(crate) fn archway_target_hitbox(&self) -> TargetHitbox {
        let half_h = fernando::SPEC.base_stats.collision_height * 0.5;
        let target_base = [
            self.archway_pawn.location.x,
            self.archway_pawn.location.y,
            self.archway_pawn.location.z - half_h,
        ];
        TargetHitbox::from_champion_spec(
            &fernando::SPEC,
            target_base,
            fernando::SPEC.base_stats.collision_height * 0.85,
        )
    }

    fn encode_single_prop(
        cache: &immortal_net::ClassNetCacheView,
        ch_index: u32,
        seq: u32,
        prop_name: &str,
        value: NetValue,
    ) -> Result<Bunch> {
        ActorBunchCodec::encode_to_bunch(
            ch_index,
            seq,
            true,
            cache,
            &ActorBunch {
                open_header: None,
                items: vec![prop_item(cache, prop_name, 0, value)?],
            },
        )
        .map_err(Into::into)
    }

    fn encode_pawn_health_update(
        pawn_cache: &immortal_net::ClassNetCacheView,
        ch_index: u32,
        seq: u32,
        health: f32,
    ) -> Result<Bunch> {
        let hp = health.round() as i32;
        ActorBunchCodec::encode_to_bunch(
            ch_index,
            seq,
            true,
            pawn_cache,
            &ActorBunch {
                open_header: None,
                items: vec![
                    prop_item(pawn_cache, "Health", 0, NetValue::Int(hp))?,
                    prop_item(
                        pawn_cache,
                        "r_CurrentPropValues",
                        19,
                        NetValue::Float(health),
                    )?,
                ],
            },
        )
        .map_err(Into::into)
    }

    /// Applies combat damage to the archway Fernando (`ch=4`, `ch=61`) and queues `COMBAT_MESSAGE`.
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
        let ch4_seq = self.next_pawn_seq();
        let ch4_bunch = Self::encode_pawn_health_update(
            &schemas.pawn_fernando,
            PLAYER_PAWN_CHANNEL_INDEX,
            ch4_seq,
            self.archway_pawn.health,
        )?;

        let pri_cache = &schemas.rep_info_player;
        let ch61_seq = self.next_bot_pri_seq();
        let ch61_bunch = Self::encode_single_prop(
            pri_cache,
            BOT_PRI_CHANNEL_INDEX,
            ch61_seq,
            "r_nHealthCurrent",
            NetValue::Int(new_hp),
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
            self.ult_damage_accum += damage * self.effective_kit.ult_charge_rate_mult;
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

    /// Resolves surface velocity against `surface_normal` (`m_bCanBaseOn`) and emits `ch=4` transform.
    pub fn step_physics_movement(
        &mut self,
        schemas: &ActorReplicationSchemas,
        surface_normal: [f32; 3],
        m_b_can_base_on: bool,
        dt_sec: f32,
    ) -> Result<Bunch> {
        let v = self.pawn.velocity;
        let (r, _) = resolve_surface_velocity(
            [v.x, v.y, v.z],
            surface_normal,
            m_b_can_base_on,
            980.0,
            dt_sec,
        );
        self.pawn.velocity = Vector3::new(r[0], r[1], r[2]);
        self.pawn.location.x += r[0] * dt_sec;
        self.pawn.location.y += r[1] * dt_sec;
        self.pawn.location.z += r[2] * dt_sec;
        self.encode_pawn_state_update(schemas)
    }

    /// Applies incoming damage (with optional Immortal aura floor clamp) and emits `ch=4` `Health`.
    pub fn apply_combat_damage(
        &mut self,
        schemas: &ActorReplicationSchemas,
        raw_damage: f32,
        immortal_aura_active: bool,
    ) -> Result<(f32, Bunch)> {
        let post = (self.pawn.health - raw_damage.max(0.0)).clamp(0.0, self.pawn.max_health);
        let clamped = if immortal_aura_active {
            let p = [
                self.pawn.location.x,
                self.pawn.location.y,
                self.pawn.location.z,
            ];
            apply_immortal_aura_clamp(p, p, post, self.pawn.max_health)
        } else {
            post
        };
        let actual_damage = (self.pawn.health - clamped).max(0.0);
        self.pawn.health = clamped;
        let seq = self.next_pawn_seq();
        let bunch = Self::encode_pawn_health_update(
            &schemas.pawn_fernando,
            PLAYER_PAWN_CHANNEL_INDEX,
            seq,
            self.pawn.health,
        )?;
        Ok((actual_damage, bunch))
    }

    /// Evaluates a dual-stage ray against the pawn's normalized cylinder + head hitbox.
    pub fn evaluate_pawn_hit(
        &self,
        origin: [f32; 3],
        dir: [f32; 3],
        head_center_offset_z: f32,
    ) -> HitResult {
        let p = self.pawn.location;
        TargetHitbox::from_champion_spec(&fernando::SPEC, [p.x, p.y, p.z], head_center_offset_z)
            .evaluate_ray_hit(origin, dir, None)
    }
}
