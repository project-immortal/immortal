// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Session-level `UActorChannel` open orchestration, `TgPlayerController`, `TgRepInfo_TaskForce`,
//! and `r_fServerTimeStamp` heartbeat writers.

use super::{lookup_rep_index, prop_item, rpc_item, rpc_param};
use crate::replication::actors::FERNANDO_DEVICE_SPECS;
use crate::replication::{
    ActorReplicationSchemas, ReplicationSession, CLIENT_BANDWIDTH_CAP, DEFAULT_START_TIME,
    EFFECT_MANAGER_CHANNEL_INDEX, ENEMY_TASK_FORCE_CHANNEL_INDEX,
    PLAYABLE_EFFECT_MANAGER_CHANNEL_INDEX, PLAYABLE_PAWN_CHANNEL_INDEX,
    PLAYER_CONTROLLER_CHANNEL_INDEX, PLAYER_PAWN_CHANNEL_INDEX, PRI_CHANNEL_INDEX,
    ROLE_AUTONOMOUS_PROXY, SERVER_TIMESTAMP_INTERVAL, STATE_NAME_PLAYER_WALKING,
    STATE_NAME_SPECTATING, TASK_FORCE_CHANNEL_INDEX,
};
use anyhow::Result;
use immortal_core::Vector3;
use immortal_net::{
    ActorBunch, ActorBunchCodec, ActorOpenHeader, Bunch, NetName, NetValue, ObjectRef,
    ReplicatedItem,
};
use std::time::Instant;

impl ReplicationSession {
    /// Emits bit-exact UE3 v893 `UActorChannel` open & initialization bunches for Shooting Range (`CAP-04`).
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
            self.pawn.location = self.map_spec.player_spawn;
            self.pawn.rotation = self.map_spec.player_rotation;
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

    pub(crate) fn encode_pc_open_bunch(
        &mut self,
        schemas: &ActorReplicationSchemas,
    ) -> Result<Bunch> {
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
        for sublevel in self.map_spec.sublevels {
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

    pub(crate) fn encode_task_force_open_bunch(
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
                prop_item(tf_cache, "TeamIndex", 0, NetValue::Int(1))?,
                prop_item(tf_cache, "r_nTaskForce", 0, NetValue::Byte(1))?,
            ],
        };
        let seq = self.next_task_force_seq();
        ActorBunchCodec::encode_to_bunch(TASK_FORCE_CHANNEL_INDEX, seq, true, tf_cache, &bunch_data)
            .map_err(Into::into)
    }

    pub(crate) fn encode_enemy_task_force_open_bunch(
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

    pub(crate) fn encode_pc_pri_and_timestamp_bunch(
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

    /// Emits an unreliable `ch=3` `r_fServerTimeStamp` heartbeat bunch (~22.5 Hz).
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
}
