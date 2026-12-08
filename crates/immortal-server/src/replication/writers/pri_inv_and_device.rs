// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! `TgRepInfo_Player` (bot + local), `TgRepInfo_Game`, `TgInventoryManager_Player`,
//! and `TgDevice` channel writers.

use super::{prop_item, rpc_item, rpc_param};
use crate::replication::actors::FernandoDeviceSpec;
use crate::replication::{
    ActorReplicationSchemas, ReplicationSession, ARCHWAY_FERNANDO_PACING_TYPE,
    ARCHWAY_FERNANDO_PAWN_ID, ARCHWAY_FERNANDO_PROFILE_ID, ARCHWAY_FERNANDO_SKIN_ID,
    ARCHWAY_FERNANDO_WEAPON_SKIN_ID, BOT_PRI_CHANNEL_INDEX, DEFAULT_PLAYER_CREDITS,
    DEFAULT_PLAYER_VIEW_DISTANCE, DEFAULT_START_TIME, ENEMY_TASK_FORCE_CHANNEL_INDEX,
    FERNANDO_VOICE_PREF_ID, FLAME_LANCE_CHANNEL_INDEX, GRI_CHANNEL_INDEX,
    INVENTORY_MANAGER_CHANNEL_INDEX, PLAYABLE_PAWN_CHANNEL_INDEX, PLAYER_FERNANDO_PAWN_ID,
    PLAYER_PAWN_CHANNEL_INDEX, PRI_CHANNEL_INDEX, PROP_IDX_POWER_POOL, ROLE_SIMULATED_PROXY,
    TASK_FORCE_CHANNEL_INDEX,
};
use anyhow::Result;
use immortal_net::{
    ActorBunch, ActorBunchCodec, ActorOpenHeader, Bunch, ClassNetCacheView, NetStructFieldValue,
    NetValue, ObjectRef, ReplicatedItem,
};

fn push_props(
    cache: &ClassNetCacheView,
    items: &mut Vec<ReplicatedItem>,
    specs: &[(&str, NetValue)],
) -> Result<()> {
    for (name, value) in specs {
        items.push(prop_item(cache, name, 0, value.clone())?);
    }
    Ok(())
}

fn push_fernando_pri_identity_props(
    pri_cache: &ClassNetCacheView,
    items: &mut Vec<immortal_net::ReplicatedItem>,
    team_tf_channel: u32,
    pawn_channel: u32,
    pawn_id: i32,
) -> Result<()> {
    let tf_ref = ObjectRef::DynamicChannel(team_tf_channel);
    items.extend([
        prop_item(pri_cache, "Team", 0, NetValue::Object(tf_ref))?,
        prop_item(pri_cache, "r_TaskForce", 0, NetValue::Object(tf_ref))?,
        prop_item(
            pri_cache,
            "r_PawnOwner",
            0,
            NetValue::Object(ObjectRef::DynamicChannel(pawn_channel)),
        )?,
        prop_item(pri_cache, "r_nPawnId", 0, NetValue::Int(pawn_id))?,
        prop_item(
            pri_cache,
            "r_nProfileId",
            0,
            NetValue::Int(ARCHWAY_FERNANDO_PROFILE_ID),
        )?,
        prop_item(
            pri_cache,
            "r_nSkinId",
            0,
            NetValue::Int(ARCHWAY_FERNANDO_SKIN_ID),
        )?,
        prop_item(
            pri_cache,
            "r_nWeaponSkinId",
            0,
            NetValue::Int(ARCHWAY_FERNANDO_WEAPON_SKIN_ID),
        )?,
        prop_item(
            pri_cache,
            "r_nPacingType",
            0,
            NetValue::Int(ARCHWAY_FERNANDO_PACING_TYPE),
        )?,
        prop_item(pri_cache, "r_nPowerMaximum", 0, NetValue::Int(100))?,
        prop_item(pri_cache, "r_nPowerCurrent", 0, NetValue::Int(100))?,
        prop_item(
            pri_cache,
            "r_eVoicePref",
            0,
            NetValue::Struct(vec![NetStructFieldValue {
                name: "A".to_string(),
                values: vec![NetValue::Int(FERNANDO_VOICE_PREF_ID)],
            }]),
        )?,
        prop_item(pri_cache, "r_nVisibilityMask", 0, NetValue::Byte(1))?,
    ]);
    Ok(())
}

impl ReplicationSession {
    pub(crate) fn encode_bot_pri_open_bunch(
        &mut self,
        schemas: &ActorReplicationSchemas,
    ) -> Result<Bunch> {
        let pri_cache = &schemas.rep_info_player;
        let hp = self.archway_pawn.health.round() as i32;
        let bot_tf_channel = if self.playable_pawn_mode {
            ENEMY_TASK_FORCE_CHANNEL_INDEX
        } else {
            TASK_FORCE_CHANNEL_INDEX
        };
        let mut items = vec![
            prop_item(
                pri_cache,
                "PlayerName",
                0,
                NetValue::Str("Fernando".to_string()),
            )?,
            prop_item(pri_cache, "bBot", 0, NetValue::Bool(true))?,
            prop_item(pri_cache, "r_nHealthMaximum", 0, NetValue::Int(hp))?,
            prop_item(pri_cache, "r_nHealthCurrent", 0, NetValue::Int(hp))?,
            prop_item(pri_cache, "r_nLaneId", 0, NetValue::Int(-1))?,
            prop_item(pri_cache, "r_nUltimateCharge", 0, NetValue::Int(28))?,
            prop_item(
                pri_cache,
                "r_nRequiredUltimateCharge",
                0,
                NetValue::Int(100),
            )?,
            prop_item(pri_cache, "r_bForceNotBot", 0, NetValue::Bool(true))?,
            prop_item(pri_cache, "r_eDeployableOverlayIcon", 0, NetValue::Enum(0))?,
            prop_item(
                pri_cache,
                "r_Scores",
                12,
                NetValue::Int(DEFAULT_PLAYER_CREDITS),
            )?,
            prop_item(
                pri_cache,
                "r_nCredits",
                0,
                NetValue::Int(DEFAULT_PLAYER_CREDITS),
            )?,
            prop_item(
                pri_cache,
                "r_nEarnedCredits",
                0,
                NetValue::Int(DEFAULT_PLAYER_CREDITS),
            )?,
        ];
        push_fernando_pri_identity_props(
            pri_cache,
            &mut items,
            bot_tf_channel,
            PLAYER_PAWN_CHANNEL_INDEX,
            ARCHWAY_FERNANDO_PAWN_ID,
        )?;
        let bunch_data = ActorBunch {
            open_header: Some(ActorOpenHeader {
                object_ref: ObjectRef::Static(schemas.archetypes.tg_rep_info_player),
                location: Some([0.0, 0.0, 0.0]),
                rotation: None,
                net_player_index: None,
            }),
            items,
        };
        let seq = self.next_bot_pri_seq();
        ActorBunchCodec::encode_to_bunch(BOT_PRI_CHANNEL_INDEX, seq, true, pri_cache, &bunch_data)
            .map_err(Into::into)
    }

    pub(crate) fn encode_local_pri_open_bunch(
        &mut self,
        schemas: &ActorReplicationSchemas,
    ) -> Result<Bunch> {
        let pri_cache = &schemas.rep_info_player;
        let is_spec = !self.playable_pawn_mode;
        let mut items = vec![
            prop_item(
                pri_cache,
                "PlayerName",
                0,
                NetValue::Str(self.player_name.clone()),
            )?,
            prop_item(pri_cache, "bIsSpectator", 0, NetValue::Bool(is_spec))?,
            prop_item(pri_cache, "bOnlySpectator", 0, NetValue::Bool(is_spec))?,
            prop_item(pri_cache, "bOutOfLives", 0, NetValue::Bool(is_spec))?,
            prop_item(pri_cache, "StartTime", 0, NetValue::Int(DEFAULT_START_TIME))?,
            prop_item(
                pri_cache,
                "ConsoleUniqueId",
                0,
                NetValue::UniqueNetId(self.client_unique_id.to_le_bytes()),
            )?,
            prop_item(pri_cache, "PlayerID", 0, NetValue::Int(self.player_id))?,
            prop_item(pri_cache, "r_nCredits", 0, NetValue::Int(self.credits))?,
            prop_item(
                pri_cache,
                "r_nEarnedCredits",
                0,
                NetValue::Int(self.credits),
            )?,
        ];

        if self.playable_pawn_mode {
            let max_hp = self.pawn.max_health.round() as i32;
            let cur_hp = self.pawn.health.round() as i32;
            push_fernando_pri_identity_props(
                pri_cache,
                &mut items,
                TASK_FORCE_CHANNEL_INDEX,
                PLAYABLE_PAWN_CHANNEL_INDEX,
                PLAYER_FERNANDO_PAWN_ID,
            )?;
            items.extend([
                prop_item(
                    pri_cache,
                    "r_nControlledPawnId",
                    0,
                    NetValue::Int(PLAYER_FERNANDO_PAWN_ID),
                )?,
                prop_item(pri_cache, "r_nHealthMaximum", 0, NetValue::Int(max_hp))?,
                prop_item(pri_cache, "r_nHealthCurrent", 0, NetValue::Int(cur_hp))?,
                prop_item(
                    pri_cache,
                    "r_nRequiredUltimateCharge",
                    0,
                    NetValue::Int(self.required_ultimate_charge),
                )?,
                prop_item(
                    pri_cache,
                    "r_nUltimateCharge",
                    0,
                    NetValue::Int(self.ultimate_charge),
                )?,
                prop_item(pri_cache, "r_fUltReadyInSecs", 0, NetValue::Float(0.0))?,
                prop_item(
                    pri_cache,
                    "r_bUltimateIsReady",
                    0,
                    NetValue::Bool(self.ultimate_charge >= self.required_ultimate_charge),
                )?,
            ]);
        }

        let bunch_data = ActorBunch {
            open_header: Some(ActorOpenHeader {
                object_ref: ObjectRef::Static(schemas.archetypes.tg_rep_info_player),
                location: Some([0.0, 0.0, 0.0]),
                rotation: None,
                net_player_index: None,
            }),
            items,
        };
        let seq = self.next_pri_seq();
        ActorBunchCodec::encode_to_bunch(PRI_CHANNEL_INDEX, seq, true, pri_cache, &bunch_data)
            .map_err(Into::into)
    }

    pub(crate) fn encode_gri_open_bunch(
        &mut self,
        schemas: &ActorReplicationSchemas,
    ) -> Result<Bunch> {
        let gri_cache = &schemas.rep_info_game;
        let playable = self.playable_pawn_mode;
        let mission_time = if playable { 14400.0 } else { 90.0 };
        let mut items = Vec::with_capacity(24);
        push_props(
            gri_cache,
            &mut items,
            &[
                ("bMatchHasBegun", NetValue::Bool(self.match_has_begun)),
                (
                    "GameClass",
                    NetValue::Object(ObjectRef::Static(schemas.archetypes.tg_game_paladins)),
                ),
                ("ElapsedTime", NetValue::Int(DEFAULT_START_TIME)),
                (
                    "r_fPlayerViewDistance",
                    NetValue::Float(DEFAULT_PLAYER_VIEW_DISTANCE),
                ),
                ("r_fMissionTime", NetValue::Float(mission_time)),
                (
                    "r_nMissionTimerStateChange",
                    NetValue::Int(if playable { 7 } else { 1 }),
                ),
                ("r_fMissionRemainingTime", NetValue::Float(mission_time)),
                ("r_bEnableHeadshots", NetValue::Bool(true)),
                ("r_bAllowWeaponLagPrediction", NetValue::Bool(true)),
                ("r_bDisablePlayerMovement", NetValue::Bool(!playable)),
                (
                    "r_eGameTimerState",
                    NetValue::Enum(if playable { 3 } else { 1 }),
                ),
                ("r_nMissionTimerState", NetValue::Enum(1)),
                ("r_eTalentsEnabled", NetValue::Enum(2)),
                ("r_GameType", NetValue::Enum(self.game_type)),
                ("r_bLoadoutSelectionEnabled", NetValue::Bool(true)),
                ("r_bCanPurchaseMasterRiding", NetValue::Bool(true)),
                ("r_bAllowPlayerMountingAlways", NetValue::Bool(playable)),
                ("r_bIntroPlayed", NetValue::Bool(playable)),
                ("r_bCanSpoolUlt", NetValue::Bool(true)),
                ("r_bUltimatesLocked", NetValue::Bool(false)),
                ("r_bIsMission", NetValue::Bool(!playable)),
                (
                    "r_nGlobalLoadoutChangeOverride",
                    NetValue::Int(i32::from(playable)),
                ),
                (
                    "r_nGlobalItemPurchaseOverride",
                    NetValue::Int(i32::from(playable)),
                ),
            ],
        )?;
        let bunch_data = ActorBunch {
            open_header: Some(ActorOpenHeader {
                object_ref: ObjectRef::Static(schemas.archetypes.tg_rep_info_game),
                location: Some([0.0, 0.0, 0.0]),
                rotation: None,
                net_player_index: None,
            }),
            items,
        };
        let seq = self.next_gri_seq();
        ActorBunchCodec::encode_to_bunch(GRI_CHANNEL_INDEX, seq, true, gri_cache, &bunch_data)
            .map_err(Into::into)
    }

    pub(crate) fn encode_inventory_manager_open_bunch(
        &mut self,
        schemas: &ActorReplicationSchemas,
    ) -> Result<Bunch> {
        let inv_cache = &schemas.inventory_manager;
        let pawn_ref = ObjectRef::DynamicChannel(PLAYABLE_PAWN_CHANNEL_INDEX);
        let mut items = Vec::with_capacity(6);
        push_props(
            inv_cache,
            &mut items,
            &[
                ("bNetOwner", NetValue::Bool(true)),
                ("bNetRelevant", NetValue::Bool(true)),
                ("Role", NetValue::Enum(ROLE_SIMULATED_PROXY)),
                ("Instigator", NetValue::Object(pawn_ref)),
                ("Owner", NetValue::Object(pawn_ref)),
                ("r_ItemCount", NetValue::Int(1)),
            ],
        )?;
        let bunch_data = ActorBunch {
            open_header: Some(ActorOpenHeader {
                object_ref: ObjectRef::Static(schemas.archetypes.tg_inventory_manager_player),
                location: Some([
                    self.pawn.location.x,
                    self.pawn.location.y,
                    self.pawn.location.z,
                ]),
                rotation: None,
                net_player_index: None,
            }),
            items,
        };
        let seq = self.next_inventory_manager_seq();
        ActorBunchCodec::encode_to_bunch(
            INVENTORY_MANAGER_CHANNEL_INDEX,
            seq,
            true,
            inv_cache,
            &bunch_data,
        )
        .map_err(Into::into)
    }

    pub(crate) fn encode_inventory_manager_chain_bind(
        &mut self,
        schemas: &ActorReplicationSchemas,
    ) -> Result<Bunch> {
        let inv_cache = &schemas.inventory_manager;
        let update = ActorBunch {
            open_header: None,
            items: vec![prop_item(
                inv_cache,
                "InventoryChain",
                0,
                NetValue::Object(ObjectRef::DynamicChannel(FLAME_LANCE_CHANNEL_INDEX)),
            )?],
        };
        let seq = self.next_inventory_manager_seq();
        ActorBunchCodec::encode_to_bunch(
            INVENTORY_MANAGER_CHANNEL_INDEX,
            seq,
            true,
            inv_cache,
            &update,
        )
        .map_err(Into::into)
    }

    pub(crate) fn encode_device_open_bunch(
        &mut self,
        schemas: &ActorReplicationSchemas,
        spec: &FernandoDeviceSpec,
    ) -> Result<Bunch> {
        let dev_cache = schemas.for_device_archetype(spec.archetype);
        let archetype_ref = schemas.archetypes.device_archetype(spec.archetype);
        let pawn_ref = ObjectRef::DynamicChannel(PLAYABLE_PAWN_CHANNEL_INDEX);
        let mut items = Vec::with_capacity(18);
        push_props(
            dev_cache,
            &mut items,
            &[
                ("bNetOwner", NetValue::Bool(true)),
                ("bNetRelevant", NetValue::Bool(true)),
                ("Role", NetValue::Enum(ROLE_SIMULATED_PROXY)),
                ("Instigator", NetValue::Object(pawn_ref)),
                ("Owner", NetValue::Object(pawn_ref)),
                (
                    "InvManager",
                    NetValue::Object(ObjectRef::DynamicChannel(INVENTORY_MANAGER_CHANNEL_INDEX)),
                ),
                ("r_nDeviceLevel", NetValue::Int(0)),
                ("r_nRecoilSeed", NetValue::Int(spec.recoil_seed)),
            ],
        )?;
        if spec.is_flame_lance {
            push_props(
                dev_cache,
                &mut items,
                &[
                    (
                        "r_nMaxAmmoClipCount",
                        NetValue::Int(self.effective_max_ammo()),
                    ),
                    ("r_nAmmoClipCount", NetValue::Int(self.flame_lance_ammo)),
                ],
            )?;
        }
        push_props(
            dev_cache,
            &mut items,
            &[("r_nInventoryId", NetValue::Int(spec.inventory_id))],
        )?;
        if spec.is_ability {
            items.push(prop_item(
                dev_cache,
                "r_nPointsAllocated",
                0,
                NetValue::Int(1),
            )?);
        }
        push_props(
            dev_cache,
            &mut items,
            &[
                ("r_eEquippedAt", NetValue::Enum(spec.equipped_at)),
                ("r_nInstanceCount", NetValue::Int(1)),
                (
                    "r_nDeviceInstanceId",
                    NetValue::Int(spec.device_instance_id),
                ),
                ("r_nDeviceId", NetValue::Int(spec.device_id)),
            ],
        )?;
        items.push(rpc_item(
            dev_cache,
            "ClientInterrupt",
            vec![rpc_param(
                "bServerFireFailed",
                Some(vec![NetValue::Bool(false)]),
            )],
        )?);

        let bunch_data = ActorBunch {
            open_header: Some(ActorOpenHeader {
                object_ref: ObjectRef::Static(archetype_ref),
                location: Some([
                    self.pawn.location.x,
                    self.pawn.location.y,
                    self.pawn.location.z,
                ]),
                rotation: None,
                net_player_index: None,
            }),
            items,
        };
        let seq = self.next_device_seq(spec.ch_index);
        ActorBunchCodec::encode_to_bunch(spec.ch_index, seq, true, dev_cache, &bunch_data)
            .map_err(Into::into)
    }

    pub(crate) fn encode_local_pri_ult_charge_bunch(
        &mut self,
        schemas: &ActorReplicationSchemas,
    ) -> Result<Bunch> {
        let pri_cache = &schemas.rep_info_player;
        let seq = self.next_pri_seq();
        ActorBunchCodec::encode_to_bunch(
            PRI_CHANNEL_INDEX,
            seq,
            true,
            pri_cache,
            &ActorBunch {
                open_header: None,
                items: vec![
                    prop_item(
                        pri_cache,
                        "r_nUltimateCharge",
                        0,
                        NetValue::Int(self.ultimate_charge),
                    )?,
                    prop_item(
                        pri_cache,
                        "r_bUltimateIsReady",
                        0,
                        NetValue::Bool(self.ultimate_charge >= self.required_ultimate_charge),
                    )?,
                ],
            },
        )
        .map_err(Into::into)
    }

    pub(crate) fn encode_local_pawn_power_pool_bunch(
        &mut self,
        schemas: &ActorReplicationSchemas,
    ) -> Result<Bunch> {
        let pawn_cache = &schemas.pawn_fernando;
        let seq = self.next_playable_pawn_seq();
        ActorBunchCodec::encode_to_bunch(
            PLAYABLE_PAWN_CHANNEL_INDEX,
            seq,
            true,
            pawn_cache,
            &ActorBunch {
                open_header: None,
                items: vec![prop_item(
                    pawn_cache,
                    "r_CurrentPropValues",
                    PROP_IDX_POWER_POOL,
                    NetValue::Float(self.ultimate_charge as f32),
                )?],
            },
        )
        .map_err(Into::into)
    }
}
