// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Fernando Fireball, Charge, Immortal, Mount, and ability device routing runtime.

use crate::combat::evaluate_charge_sweep_with_damage;
use crate::replication::actors::fernando_device_spec_for_channel;
use crate::replication::writers::{find_rpc_param, prop_item, rpc_item, rpc_param};
use crate::replication::{
    ActorReplicationSchemas, ReplicationSession, FERNANDO_IMMORTAL_DEVICE_SLOT,
    FERNANDO_IMMORTAL_DURATION_SECS, FERNANDO_MOUNT_DEVICE_SLOT, MOUNT_CHANNEL_INDEX,
    PLAYABLE_PAWN_CHANNEL_INDEX, PLAYER_PAWN_CHANNEL_INDEX, PROP_IDX_POWER_POOL, RDS_FIRING,
    RDS_INACTIVE, SHIELD_DEVICE_CHANNEL_INDEX,
};
use crate::world::WorldCollisionScene;
use anyhow::Result;
use immortal_entities::AbilitySlot;
use immortal_net::{ActorBunch, ActorBunchCodec, Bunch, NetValue, ObjectRef, RpcParamValue};

impl ReplicationSession {
    /// Advances server-authoritative combat timers (E Immortal expiry, passive ultimate
    /// recharge scaled by `EffectiveKit::ult_charge_rate_mult`, and Flame Lance ammo regen / burn DoT).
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

        // 2. Passive ultimate recharge (+1 every 2.0s * ult_charge_rate_mult while not Immortal)
        if !self.immortal_active && self.ultimate_charge < self.required_ultimate_charge {
            let base_t = match (prev_tick, immortal_expired_at) {
                (Some(p), Some(exp)) => Some(p.max(exp)),
                (None, Some(exp)) => Some(exp),
                (Some(p), None) => Some(p),
                (None, None) => None,
            };
            if let Some(prev) = base_t {
                let dt = (now_secs - prev).max(0.0);
                self.ult_passive_accum += dt * self.effective_kit.ult_charge_rate_mult;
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

        // 3 & 4. Flame Lance ammo regen & burn DoT
        replies.extend(self.tick_flame_lance_combat(now_secs, prev_tick, schemas)?);

        self.last_combat_tick_secs = Some(now_secs);
        Ok(replies)
    }

    pub(crate) fn encode_immortal_end_bunch(
        &mut self,
        schemas: &ActorReplicationSchemas,
    ) -> Result<Bunch> {
        let pawn_cache = &schemas.pawn_fernando;
        let seq = self.next_playable_pawn_seq();
        let restored_speed = self.effective_kit.ground_speed;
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
                        NetValue::Float(restored_speed),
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

    pub(crate) fn encode_client_start_cooldown(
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

    pub(crate) fn handle_device_rpc(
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
                self.handle_flame_lance_regen_tx(ch_index, params, schemas)
            }
            // Fireball (11481)
            (11481, "ServerStartFire") => Ok(Vec::new()),
            (11481, "ServerProjectileFire") => {
                let cd = self.effective_ability_cooldown(AbilitySlot::Ability1);
                Ok(vec![
                    self.encode_client_start_cooldown(ch_index, schemas, cd)?
                ])
            }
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
                let dmg = self.effective_ability_damage(AbilitySlot::Ability1);
                self.apply_archway_combat_damage(schemas, dmg, 11481)
            }
            // Charge (10289)
            (10289, "ServerStartFire") => self.handle_charge_fire(ch_index, params, schemas),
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

    fn handle_charge_fire(
        &mut self,
        ch_index: u32,
        params: &[RpcParamValue],
        schemas: &ActorReplicationSchemas,
    ) -> Result<Vec<Bunch>> {
        let cd = self.effective_ability_cooldown(AbilitySlot::Movement);
        let mut replies = vec![self.encode_client_start_cooldown(ch_index, schemas, cd)?];

        let trace = |name: &str| match find_rpc_param(params, name) {
            Some(NetValue::Float(v)) => Some(*v),
            _ => None,
        };
        let fallback = || {
            let origin = match find_rpc_param(params, "MovementClientLoc") {
                Some(NetValue::Vector(loc)) => *loc,
                _ => [
                    self.pawn.location.x,
                    self.pawn.location.y,
                    self.pawn.location.z,
                ],
            };
            let yaw_rad = (self.pawn.rotation.yaw as f32) * (std::f32::consts::TAU / 65536.0);
            (origin, [yaw_rad.cos(), yaw_rad.sin(), 0.0], 1000.0)
        };
        let (origin, dir, max_distance) = match (
            trace("StartTraceX"),
            trace("StartTraceY"),
            trace("StartTraceZ"),
            trace("EndTraceX"),
            trace("EndTraceY"),
            trace("EndTraceZ"),
        ) {
            (Some(sx), Some(sy), Some(sz), Some(ex), Some(ey), Some(ez)) => {
                let delta = [ex - sx, ey - sy, ez - sz];
                let len = (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]).sqrt();
                if len > 1e-4 {
                    ([sx, sy, sz], delta, len)
                } else {
                    fallback()
                }
            }
            _ => fallback(),
        };
        let target_hitbox = self.archway_target_hitbox();
        let charge_dmg = self.effective_ability_damage(AbilitySlot::Movement);
        let res = evaluate_charge_sweep_with_damage(
            origin,
            dir,
            max_distance,
            45.0,
            &[target_hitbox],
            charge_dmg,
        );
        if res.struck_target_index.is_some() && res.damage > 0.0 {
            replies.extend(self.apply_archway_combat_damage(schemas, res.damage, 10289)?);
        }
        Ok(replies)
    }

    pub(crate) fn handle_immortal_start(
        &mut self,
        schemas: &ActorReplicationSchemas,
    ) -> Result<Vec<Bunch>> {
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
        let immortal_speed = self.effective_immortal_ground_speed();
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
                        NetValue::Float(immortal_speed),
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

    pub(crate) fn handle_mount_start(
        &mut self,
        schemas: &ActorReplicationSchemas,
    ) -> Result<Vec<Bunch>> {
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
        let mount_speed = self.effective_kit.mount_ground_speed;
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
                    prop_item(pawn_cache, "GroundSpeed", 0, NetValue::Float(mount_speed))?,
                ],
            },
        )?);
        Ok(replies)
    }

    pub(crate) fn encode_dismount_bunches(
        &mut self,
        schemas: &ActorReplicationSchemas,
    ) -> Result<Vec<Bunch>> {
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
        let ground_speed = self.effective_kit.ground_speed;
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
                    prop_item(pawn_cache, "GroundSpeed", 0, NetValue::Float(ground_speed))?,
                ],
            },
        )?;

        Ok(vec![ch58_dismount, ch5_dismount])
    }
}
