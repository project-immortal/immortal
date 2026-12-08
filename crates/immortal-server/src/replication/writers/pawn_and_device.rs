// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! `TgPawn_Fernando` and `TgEffectManager` channel open, binding, and transform writers.

use super::{lookup_rep_index, prop_item, rpc_item, rpc_param};
use crate::replication::actors::{PawnActor, FERNANDO_DEVICE_SPECS};
use crate::replication::{
    ActorReplicationSchemas, ReplicationSession, ARCHWAY_FERNANDO_PACING_TYPE,
    ARCHWAY_FERNANDO_PAWN_ID, ARCHWAY_FERNANDO_PHYSICAL_TYPE, ARCHWAY_FERNANDO_PROFILE_ID,
    ARCHWAY_FERNANDO_SKIN_ID, ARCHWAY_FERNANDO_WEAPON_SKIN_ID, BOT_PRI_CHANNEL_INDEX,
    EFFECT_MANAGER_CHANNEL_INDEX, EQP_AUTO, FERNANDO_CURRENT_PROP_VALUES,
    FERNANDO_DEFAULT_GROUND_SPEED, FERNANDO_EQUIP_DEVICES, FERNANDO_VOICE_PREF_ID,
    FLAME_LANCE_CHANNEL_INDEX, INVENTORY_MANAGER_CHANNEL_INDEX, PHYS_WALKING,
    PLAYABLE_EFFECT_MANAGER_CHANNEL_INDEX, PLAYABLE_PAWN_CHANNEL_INDEX,
    PLAYER_CONTROLLER_CHANNEL_INDEX, PLAYER_FERNANDO_PAWN_ID, PLAYER_PAWN_CHANNEL_INDEX,
    PRI_CHANNEL_INDEX, PROP_IDX_POWER_POOL, ROLE_AUTONOMOUS_PROXY,
};
use crate::runtime::maps::is_in_map_item_shop;
use anyhow::Result;
use immortal_net::{
    ActorBunch, ActorBunchCodec, ActorOpenHeader, Bunch, ClassNetCacheView, NetStructFieldValue,
    NetValue, ObjectRef, ReplicatedItem,
};

impl ReplicationSession {
    pub(crate) fn push_fernando_common_props(
        pawn_cache: &ClassNetCacheView,
        pawn: &PawnActor,
        pawn_id: i32,
        ground_speed: f32,
        power_pool: f32,
        items: &mut Vec<ReplicatedItem>,
    ) -> Result<()> {
        items.push(prop_item(
            pawn_cache,
            "bNetRelevant",
            0,
            NetValue::Bool(true),
        )?);
        items.push(prop_item(
            pawn_cache,
            "Location",
            0,
            NetValue::Vector([pawn.location.x, pawn.location.y, pawn.location.z]),
        )?);
        items.push(prop_item(
            pawn_cache,
            "Rotation",
            0,
            NetValue::Rotator([pawn.rotation.pitch, pawn.rotation.yaw, pawn.rotation.roll]),
        )?);
        items.push(prop_item(
            pawn_cache,
            "Velocity",
            0,
            NetValue::Vector([pawn.velocity.x, pawn.velocity.y, pawn.velocity.z]),
        )?);
        items.push(prop_item(
            pawn_cache,
            "Physics",
            0,
            NetValue::Enum(PHYS_WALKING),
        )?);
        items.push(prop_item(
            pawn_cache,
            "Health",
            0,
            NetValue::Int(pawn.health.round() as i32),
        )?);
        items.push(prop_item(
            pawn_cache,
            "r_nPhysicalType",
            0,
            NetValue::Int(ARCHWAY_FERNANDO_PHYSICAL_TYPE),
        )?);
        items.push(prop_item(
            pawn_cache,
            "r_nPawnId",
            0,
            NetValue::Int(pawn_id),
        )?);
        items.push(prop_item(
            pawn_cache,
            "r_nProfileId",
            0,
            NetValue::Int(ARCHWAY_FERNANDO_PROFILE_ID),
        )?);
        items.push(prop_item(
            pawn_cache,
            "r_nSkinId",
            0,
            NetValue::Int(ARCHWAY_FERNANDO_SKIN_ID),
        )?);
        items.push(prop_item(
            pawn_cache,
            "r_nWeaponSkinId",
            0,
            NetValue::Int(ARCHWAY_FERNANDO_WEAPON_SKIN_ID),
        )?);
        items.push(prop_item(
            pawn_cache,
            "r_nMountSkinId",
            0,
            NetValue::Int(0),
        )?);
        items.push(prop_item(
            pawn_cache,
            "r_nPacingType",
            0,
            NetValue::Int(ARCHWAY_FERNANDO_PACING_TYPE),
        )?);
        items.push(prop_item(
            pawn_cache,
            "r_fCachedMaxHealth",
            0,
            NetValue::Float(pawn.max_health),
        )?);

        for &(idx, val) in FERNANDO_CURRENT_PROP_VALUES {
            let effective_val = match idx {
                PROP_IDX_POWER_POOL => power_pool,
                8 => ground_speed,
                17 => pawn.max_health,
                19 => pawn.health,
                _ => val,
            };
            items.push(prop_item(
                pawn_cache,
                "r_CurrentPropValues",
                idx,
                NetValue::Float(effective_val),
            )?);
        }

        if pawn_id == PLAYER_FERNANDO_PAWN_ID {
            for spec in FERNANDO_DEVICE_SPECS {
                items.push(prop_item(
                    pawn_cache,
                    "r_EquipDeviceInfo",
                    spec.equipped_at as u8,
                    equip_info_struct(spec.device_id, spec.device_instance_id),
                )?);
            }
        } else {
            for &(slot_idx, dev_id, inst_id) in FERNANDO_EQUIP_DEVICES {
                items.push(prop_item(
                    pawn_cache,
                    "r_EquipDeviceInfo",
                    slot_idx,
                    equip_info_struct(dev_id, inst_id),
                )?);
            }
        }

        items.push(prop_item(
            pawn_cache,
            "r_nFirstValidFlashEventIdx",
            0,
            NetValue::Int(1),
        )?);
        items.push(prop_item(
            pawn_cache,
            "r_eVoicePref",
            0,
            NetValue::Struct(vec![NetStructFieldValue {
                name: "A".to_string(),
                values: vec![NetValue::Int(FERNANDO_VOICE_PREF_ID)],
            }]),
        )?);
        items.push(prop_item(
            pawn_cache,
            "r_fIntroOffset",
            0,
            NetValue::Float(0.0),
        )?);

        Ok(())
    }

    pub(crate) fn encode_archway_fernando_open_bunch(
        &mut self,
        schemas: &ActorReplicationSchemas,
    ) -> Result<Bunch> {
        let pawn_cache = &schemas.pawn_fernando;
        let pawn = &self.archway_pawn;
        let mut items = Vec::with_capacity(40);
        Self::push_fernando_common_props(
            pawn_cache,
            pawn,
            ARCHWAY_FERNANDO_PAWN_ID,
            FERNANDO_DEFAULT_GROUND_SPEED,
            28.0,
            &mut items,
        )?;

        let bunch_data = ActorBunch {
            open_header: Some(ActorOpenHeader {
                object_ref: ObjectRef::Static(schemas.archetypes.tg_pawn_fernando),
                location: Some([pawn.location.x, pawn.location.y, pawn.location.z]),
                rotation: None,
                net_player_index: None,
            }),
            items,
        };
        let seq = self.next_pawn_seq();
        ActorBunchCodec::encode_to_bunch(
            PLAYER_PAWN_CHANNEL_INDEX,
            seq,
            true,
            pawn_cache,
            &bunch_data,
        )
        .map_err(Into::into)
    }

    pub(crate) fn encode_playable_fernando_open_bunch(
        &mut self,
        schemas: &ActorReplicationSchemas,
    ) -> Result<Bunch> {
        let pawn_cache = &schemas.pawn_fernando;
        let pawn = &self.pawn;
        let mut items = Vec::with_capacity(48);
        items.push(prop_item(
            pawn_cache,
            "bCollideActors",
            0,
            NetValue::Bool(true),
        )?);
        items.push(prop_item(
            pawn_cache,
            "bCollideWorld",
            0,
            NetValue::Bool(true),
        )?);
        items.push(prop_item(pawn_cache, "bNetOwner", 0, NetValue::Bool(true))?);
        items.push(prop_item(
            pawn_cache,
            "Role",
            0,
            NetValue::Enum(ROLE_AUTONOMOUS_PROXY),
        )?);
        items.push(prop_item(
            pawn_cache,
            "Owner",
            0,
            NetValue::Object(ObjectRef::DynamicChannel(PLAYER_CONTROLLER_CHANNEL_INDEX)),
        )?);
        items.push(prop_item(
            pawn_cache,
            "Controller",
            0,
            NetValue::Object(ObjectRef::DynamicChannel(PLAYER_CONTROLLER_CHANNEL_INDEX)),
        )?);
        Self::push_fernando_common_props(
            pawn_cache,
            pawn,
            PLAYER_FERNANDO_PAWN_ID,
            self.effective_kit.ground_speed,
            self.ultimate_charge as f32,
            &mut items,
        )?;
        if (self.effective_kit.ground_speed - FERNANDO_DEFAULT_GROUND_SPEED).abs() > 1e-3 {
            items.push(prop_item(
                pawn_cache,
                "GroundSpeed",
                0,
                NetValue::Float(self.effective_kit.ground_speed),
            )?);
        }
        self.is_in_item_shop = is_in_map_item_shop(
            self.map_spec,
            [pawn.location.x, pawn.location.y, pawn.location.z],
        );
        items.push(prop_item(
            pawn_cache,
            "r_bIsInItemShop",
            0,
            NetValue::Bool(self.is_in_item_shop),
        )?);
        items.push(prop_item(
            pawn_cache,
            "r_eDesiredInHand",
            0,
            NetValue::Enum(EQP_AUTO),
        )?);
        items.push(prop_item(
            pawn_cache,
            "r_nInHandMaxAmmo",
            0,
            NetValue::Int(self.effective_max_ammo()),
        )?);
        items.push(prop_item(
            pawn_cache,
            "r_nInHandCurrentAmmo",
            0,
            NetValue::Int(self.flame_lance_ammo),
        )?);

        let bunch_data = ActorBunch {
            open_header: Some(ActorOpenHeader {
                object_ref: ObjectRef::Static(schemas.archetypes.tg_pawn_fernando),
                location: Some([pawn.location.x, pawn.location.y, pawn.location.z]),
                rotation: None,
                net_player_index: None,
            }),
            items,
        };
        let seq = self.next_playable_pawn_seq();
        ActorBunchCodec::encode_to_bunch(
            PLAYABLE_PAWN_CHANNEL_INDEX,
            seq,
            true,
            pawn_cache,
            &bunch_data,
        )
        .map_err(Into::into)
    }

    pub(crate) fn encode_effect_manager_open_bunch(
        &mut self,
        schemas: &ActorReplicationSchemas,
        em_channel: u32,
        owner_pawn_channel: u32,
        is_archway: bool,
    ) -> Result<Bunch> {
        let em_cache = &schemas.effect_manager;
        let bunch_data = ActorBunch {
            open_header: Some(ActorOpenHeader {
                object_ref: ObjectRef::Static(schemas.archetypes.tg_effect_manager),
                location: Some([0.0, 0.0, 0.0]),
                rotation: None,
                net_player_index: None,
            }),
            items: vec![
                prop_item(
                    em_cache,
                    "Instigator",
                    0,
                    NetValue::Object(ObjectRef::DynamicChannel(owner_pawn_channel)),
                )?,
                prop_item(
                    em_cache,
                    "r_Owner",
                    0,
                    NetValue::Object(ObjectRef::DynamicChannel(owner_pawn_channel)),
                )?,
                prop_item(em_cache, "r_bRelevancyNotify", 0, NetValue::Bool(true))?,
            ],
        };
        let seq = if is_archway {
            self.next_effect_manager_seq()
        } else {
            self.next_playable_effect_manager_seq()
        };
        ActorBunchCodec::encode_to_bunch(em_channel, seq, true, em_cache, &bunch_data)
            .map_err(Into::into)
    }

    pub(crate) fn encode_archway_fernando_pri_bind(
        &mut self,
        schemas: &ActorReplicationSchemas,
    ) -> Result<Bunch> {
        let pawn_cache = &schemas.pawn_fernando;
        let update = ActorBunch {
            open_header: None,
            items: vec![
                prop_item(
                    pawn_cache,
                    "PlayerReplicationInfo",
                    0,
                    NetValue::Object(ObjectRef::DynamicChannel(BOT_PRI_CHANNEL_INDEX)),
                )?,
                prop_item(
                    pawn_cache,
                    "r_EffectManager",
                    0,
                    NetValue::Object(ObjectRef::DynamicChannel(EFFECT_MANAGER_CHANNEL_INDEX)),
                )?,
            ],
        };
        let seq = self.next_pawn_seq();
        ActorBunchCodec::encode_to_bunch(PLAYER_PAWN_CHANNEL_INDEX, seq, true, pawn_cache, &update)
            .map_err(Into::into)
    }

    pub(crate) fn encode_playable_fernando_pri_bind(
        &mut self,
        schemas: &ActorReplicationSchemas,
    ) -> Result<Bunch> {
        let pawn_cache = &schemas.pawn_fernando;
        let update = ActorBunch {
            open_header: None,
            items: vec![
                prop_item(
                    pawn_cache,
                    "PlayerReplicationInfo",
                    0,
                    NetValue::Object(ObjectRef::DynamicChannel(PRI_CHANNEL_INDEX)),
                )?,
                prop_item(
                    pawn_cache,
                    "r_EffectManager",
                    0,
                    NetValue::Object(ObjectRef::DynamicChannel(
                        PLAYABLE_EFFECT_MANAGER_CHANNEL_INDEX,
                    )),
                )?,
                prop_item(
                    pawn_cache,
                    "InvManager",
                    0,
                    NetValue::Object(ObjectRef::DynamicChannel(INVENTORY_MANAGER_CHANNEL_INDEX)),
                )?,
                rpc_item(
                    pawn_cache,
                    "ClientSetActiveWeapon",
                    vec![rpc_param(
                        "NewWeapon",
                        Some(vec![NetValue::Object(ObjectRef::DynamicChannel(
                            FLAME_LANCE_CHANNEL_INDEX,
                        ))]),
                    )],
                )?,
            ],
        };
        let seq = self.next_playable_pawn_seq();
        ActorBunchCodec::encode_to_bunch(
            PLAYABLE_PAWN_CHANNEL_INDEX,
            seq,
            true,
            pawn_cache,
            &update,
        )
        .map_err(Into::into)
    }

    /// Encodes a bit-exact `ch=4` (`TgPawn_Fernando`) transform update bunch via `ActorBunchCodec`.
    pub fn encode_pawn_state_update(&mut self, schemas: &ActorReplicationSchemas) -> Result<Bunch> {
        let pawn_cache = &schemas.pawn_fernando;
        let update = ActorBunch {
            open_header: None,
            items: vec![
                ReplicatedItem::Property {
                    rep_index: lookup_rep_index(pawn_cache, "Location")?,
                    name: "Location".to_string(),
                    array_index: 0,
                    value: NetValue::Vector([
                        self.pawn.location.x,
                        self.pawn.location.y,
                        self.pawn.location.z,
                    ]),
                },
                ReplicatedItem::Property {
                    rep_index: lookup_rep_index(pawn_cache, "Rotation")?,
                    name: "Rotation".to_string(),
                    array_index: 0,
                    value: NetValue::Rotator([
                        self.pawn.rotation.pitch,
                        self.pawn.rotation.yaw,
                        self.pawn.rotation.roll,
                    ]),
                },
                ReplicatedItem::Property {
                    rep_index: lookup_rep_index(pawn_cache, "Velocity")?,
                    name: "Velocity".to_string(),
                    array_index: 0,
                    value: NetValue::Vector([
                        self.pawn.velocity.x,
                        self.pawn.velocity.y,
                        self.pawn.velocity.z,
                    ]),
                },
            ],
        };
        let seq = self.next_pawn_seq();
        ActorBunchCodec::encode_to_bunch(PLAYER_PAWN_CHANNEL_INDEX, seq, false, pawn_cache, &update)
            .map_err(Into::into)
    }
}

fn equip_info_struct(device_id: i32, instance_id: i32) -> NetValue {
    NetValue::Struct(vec![
        NetStructFieldValue {
            name: "nDeviceId".to_string(),
            values: vec![NetValue::Int(device_id)],
        },
        NetStructFieldValue {
            name: "nDeviceInstanceId".to_string(),
            values: vec![NetValue::Int(instance_id)],
        },
        NetStructFieldValue {
            name: "nMode".to_string(),
            values: vec![NetValue::Int(0)],
        },
    ])
}
