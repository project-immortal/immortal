// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Fernando Shield (`TgDeploy_ShieldFernando` + `TgRepInfo_Deployable` + `TgEffectManager`) runtime.

use crate::combat::ShieldBarrier;
use crate::replication::actors::fernando_device_spec_for_channel;
use crate::replication::writers::{prop_item, rpc_item, rpc_param};
use crate::replication::{
    ActorReplicationSchemas, ReplicationSession, ARCHWAY_FERNANDO_SKIN_ID,
    FERNANDO_SHIELD_DEPLOYABLE_ID, FERNANDO_SHIELD_DEVICE_SLOT, FERNANDO_SHIELD_LIFESPAN_SECS,
    FERNANDO_SHIELD_OVERLAY_MASK, FERNANDO_SHIELD_PHYSICAL_TYPE,
    PLAYABLE_EFFECT_MANAGER_CHANNEL_INDEX, PLAYABLE_PAWN_CHANNEL_INDEX, PRI_CHANNEL_INDEX,
    RDS_FIRING, RDS_INACTIVE,
};
use anyhow::Result;
use immortal_entities::champions::fernando::SHIELD_BARRIER_SPEC;
use immortal_entities::AbilitySlot;
use immortal_net::{
    ActorBunch, ActorBunchCodec, ActorOpenHeader, Bunch, NetStructFieldValue, NetValue, ObjectRef,
};

impl ReplicationSession {
    pub(crate) fn encode_shield_managed_effect_bunch(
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

    pub(crate) fn handle_shield_start(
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
        self.shield_barrier =
            ShieldBarrier::from_kit(center, forward, &self.effective_kit, &SHIELD_BARRIER_SPEC);

        let shield_hp = self.effective_shield_health();
        let cached_max_hp = self.effective_shield_cached_max_health();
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
                    prop_item(shield_cache, "r_nHealth", 0, NetValue::Int(shield_hp))?,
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
                        NetValue::Int(cached_max_hp),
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
                    prop_item(dri_cache, "r_nHealthCurrent", 0, NetValue::Int(shield_hp))?,
                    prop_item(
                        dri_cache,
                        "r_InstigatorInfo",
                        0,
                        NetValue::Object(ObjectRef::DynamicChannel(PRI_CHANNEL_INDEX)),
                    )?,
                    prop_item(dri_cache, "r_ApproxLocation", 0, NetValue::Vector(pawn_loc))?,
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
                    prop_item(dri_cache, "r_nHealthMaximum", 0, NetValue::Int(shield_hp))?,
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

        // 3b. Link r_DRI and r_EffectManager on shield_ch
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

    pub(crate) fn handle_shield_teardown(
        &mut self,
        ch_index: u32,
        schemas: &ActorReplicationSchemas,
    ) -> Result<Vec<Bunch>> {
        let Some((shield_ch, dri_ch, fx_ch)) = self.active_shield_channels.take() else {
            return Ok(Vec::new());
        };
        self.shield_barrier = None;

        let cancel_cd = self.effective_ability_cooldown(AbilitySlot::AltFire);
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
                            rpc_param("fCooldownTime", Some(vec![NetValue::Float(cancel_cd)])),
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
                    prop_item(shield_cache, "r_nReplicateDestroyIt", 0, NetValue::Int(1))?,
                ],
            },
        )?;

        let shield_close = self.encode_actor_channel_close_bunch(shield_ch);
        let dri_close = self.encode_actor_channel_close_bunch(dri_ch);
        let fx_close = self.encode_actor_channel_close_bunch(fx_ch);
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
}
