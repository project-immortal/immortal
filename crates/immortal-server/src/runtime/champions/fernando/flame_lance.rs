// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Fernando Flame Lance (`TgDevice_FernandoInhand`) firing, burn DoT, and ammo regen runtime.

use crate::replication::writers::{find_rpc_param, prop_item, rpc_item, rpc_param};
use crate::replication::{
    ActorReplicationSchemas, ReplicationSession, DEVICE_FERNANDO_FLAME_LANCE, EQP_AUTO,
    FLAME_LANCE_BURN_DURATION_SECS, FLAME_LANCE_BURN_TICK_INTERVAL_SECS, FLAME_LANCE_CHANNEL_INDEX,
    PLAYABLE_PAWN_CHANNEL_INDEX, RDS_FIRING, RDS_INACTIVE,
};
use crate::world::WorldCollisionScene;
use anyhow::Result;
use immortal_entities::champions::fernando::FLAME_LANCE_SPEC;
use immortal_net::{ActorBunch, ActorBunchCodec, Bunch, NetValue, RpcParamValue};

impl ReplicationSession {
    pub(crate) fn encode_flame_lance_ammo_bunches(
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

    pub(crate) fn tick_flame_lance_combat(
        &mut self,
        now_secs: f32,
        prev_tick: Option<f32>,
        schemas: &ActorReplicationSchemas,
    ) -> Result<Vec<Bunch>> {
        let mut replies = Vec::new();
        let max_ammo = self.effective_max_ammo();

        // Delayed ammo regen (0.55s post-stop, 100.0 ammo/sec)
        if !self.flame_lance_firing && self.flame_lance_ammo < max_ammo {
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
                        self.flame_lance_ammo = (self.flame_lance_ammo + whole).min(max_ammo);
                        if self.flame_lance_ammo >= max_ammo {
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

        // Burn DoT (scaled by EffectiveKit::burn_damage_mult every 0.4s for 1.6s)
        let burn_dmg = self.effective_burn_damage_per_tick();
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
            let killed_dummy = self.archway_pawn.health <= burn_dmg;
            replies.extend(self.apply_archway_combat_damage(
                schemas,
                burn_dmg,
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

        Ok(replies)
    }

    pub(crate) fn handle_flame_lance_fire(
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
        let trace = |name: &str| match find_rpc_param(params, name) {
            Some(NetValue::Float(v)) => Some(*v),
            _ => None,
        };
        let (sx, sy, ex, ey) = (
            trace("StartTraceX"),
            trace("StartTraceY"),
            trace("EndTraceX"),
            trace("EndTraceY"),
        );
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
                self.flame_lance_ammo =
                    (self.flame_lance_ammo - FLAME_LANCE_SPEC.ammo_cost_per_tick).max(0);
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
            let cone = self.effective_cone_params();
            let attack =
                world.evaluate_cone_attack(attacker_loc, yaw_units, target_loc, 45.0, 180.0, cone);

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

    pub(crate) fn handle_flame_lance_regen_tx(
        &mut self,
        ch_index: u32,
        params: &[RpcParamValue],
        schemas: &ActorReplicationSchemas,
    ) -> Result<Vec<Bunch>> {
        let tx_id = match find_rpc_param(params, "nTransactionID") {
            Some(NetValue::Int(v)) => *v,
            _ => 0,
        };
        let requested = match find_rpc_param(params, "nAmmoChanged") {
            Some(NetValue::Int(v)) => *v,
            _ => 0,
        };
        let initiate = matches!(
            find_rpc_param(params, "bInitiateNewTransactionForRegen"),
            Some(NetValue::Bool(true))
        );
        let max_ammo = self.effective_max_ammo();
        let validated = if self.flame_lance_firing {
            0
        } else {
            let max_regen = (max_ammo - self.flame_lance_ammo_at_stop).max(0);
            let validated = requested.clamp(0, max_regen);
            let candidate = (self.flame_lance_ammo_at_stop + validated).min(max_ammo);
            self.flame_lance_ammo = self.flame_lance_ammo.max(candidate);
            if self.flame_lance_ammo >= max_ammo {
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
            ch_index, tx_id, requested, initiate, self.flame_lance_firing, validated, self.flame_lance_ammo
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

    pub(crate) fn handle_flame_lance_stop_fire(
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

    pub(crate) fn handle_flame_lance_reload(
        &mut self,
        schemas: &ActorReplicationSchemas,
    ) -> Result<Vec<Bunch>> {
        let max_ammo = self.effective_max_ammo();
        self.flame_lance_ammo = max_ammo;
        self.flame_lance_stop_time_secs = None;
        self.flame_lance_ammo_at_stop = max_ammo;
        self.flame_lance_regen_accum = 0.0;
        self.encode_flame_lance_ammo_bunches(schemas)
    }
}
