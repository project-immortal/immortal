// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Legacy/simulated replication bunches (`ReplicationPayload`, synthetic harness only).

use super::{
    ReplicationSession, REP_OP_OPEN_CHANNEL, REP_OP_POSSESS, REP_OP_SPAWN_ACTOR, REP_OP_SPAWN_BOT,
    REP_OP_SPAWN_DEVICE, REP_OP_UPDATE_TRANSFORM,
};
use byteorder::{LittleEndian, ReadBytesExt, WriteBytesExt};
use immortal_core::{ChampionId, Rotator, Vector3};
use immortal_net::{
    BitReader, BitWriter, Bunch, BunchFlags, BunchHeader, NetError, Ue3ChannelType,
};
use std::io::{Cursor, Read};

impl ReplicationSession {
    /// Generates a bunch that opens Actor Channel (`ACTOR_CHANNEL_INDEX = 3`) for `PlayerController`.
    pub fn open_channel_3(&mut self) -> Bunch {
        self.channel_opened = true;
        let payload = ReplicationPayload::OpenChannel {
            actor_id: self.controller.actor_id,
            channel_index: self.controller.channel_index,
        };
        let seq = self.next_actor_seq();
        Bunch::actor(seq, true, payload.encode())
    }

    /// Backward-compatibility alias for `open_channel_3`.
    pub fn open_channel_2(&mut self) -> Bunch {
        self.open_channel_3()
    }

    /// Generates possession bunch (`TgPlayerController_1 setplayer TgLocalPlayer_0`).
    pub fn possess_player_controller(&mut self) -> Bunch {
        self.player_possessed = true;
        let payload = ReplicationPayload::PossessPlayer {
            actor_id: self.controller.actor_id,
            controller_name: self.controller.controller_name.clone(),
            local_player_name: self.controller.local_player_name.clone(),
        };
        let seq = self.next_actor_seq();
        Bunch::actor(seq, false, payload.encode())
    }

    /// Spawns and replicates Fernando pawn (`TgPawn_Fernando`).
    pub fn spawn_fernando(&mut self) -> Bunch {
        self.pawn_spawned = true;
        let payload = ReplicationPayload::SpawnActor {
            actor_id: self.pawn.actor_id,
            champion_id: self.pawn.champion_id,
            weapon_device_id: self.pawn.weapon_device_id,
            team: self.pawn.team,
            class_name: self.pawn.class_name.clone(),
            location: self.pawn.location,
            rotation: self.pawn.rotation,
            health: self.pawn.health,
            max_health: self.pawn.max_health,
        };
        let seq = self.next_actor_seq();
        Bunch::actor(seq, false, payload.encode())
    }

    /// Replicates Fernando in-hand weapon device (`TgDevice_FernandoInhand_0`).
    pub fn spawn_fernando_weapon(&mut self) -> Bunch {
        self.weapon_spawned = true;
        let payload = ReplicationPayload::SpawnDevice {
            device_id: self.weapon_device.device_id,
            device_name: self.weapon_device.device_name.clone(),
            owner_pawn_id: self.weapon_device.owner_pawn_id,
        };
        let seq = self.next_actor_seq();
        Bunch::actor(seq, false, payload.encode())
    }

    /// Replicates bot opponent: `TgBot_Evie_0` / `TgPawn_Evie_0` on Channel 4.
    pub fn spawn_bot_opponent(&mut self) -> Bunch {
        let is_open = !self.bot_spawned;
        self.bot_spawned = true;
        let payload = ReplicationPayload::SpawnBot {
            bot_id: self.bot_opponent.bot_id,
            bot_name: self.bot_opponent.bot_name.clone(),
            pawn_name: self.bot_opponent.pawn_name.clone(),
            champion_id: self.bot_opponent.champion_id,
            team: self.bot_opponent.team,
            location: self.bot_opponent.location,
            health: self.bot_opponent.health,
        };
        let data = payload.encode();
        let seq = self.next_bot_seq();
        Bunch::new(
            BunchHeader {
                ch_index: 4,
                ch_type: Ue3ChannelType::Actor,
                flags: BunchFlags {
                    b_open: is_open,
                    b_close: false,
                    b_reliable: true,
                    b_partial: false,
                },
                ch_sequence: seq,
            },
            data,
        )
    }

    /// Simulated/placeholder initial replication bunches (legacy/synthetic harness only).
    pub fn initial_replication_bunches(&mut self) -> Vec<Bunch> {
        vec![
            self.open_channel_3(),
            self.possess_player_controller(),
            self.spawn_fernando(),
            self.spawn_fernando_weapon(),
            self.spawn_bot_opponent(),
            self.stream_baseline_delta(0.016),
        ]
    }

    /// Applies movement deltas to pawn location and rotation, generating an update bunch.
    pub fn apply_movement_delta(
        &mut self,
        dx: f32,
        dy: f32,
        dz: f32,
        new_rotation: Option<Rotator>,
    ) -> Bunch {
        self.pawn.location.x += dx;
        self.pawn.location.y += dy;
        self.pawn.location.z += dz;
        if let Some(rot) = new_rotation {
            self.pawn.rotation = rot;
        }
        self.stream_baseline_delta(0.016)
    }

    /// Streams baseline actor position/rotation delta.
    pub fn stream_baseline_delta(&mut self, _dt_seconds: f32) -> Bunch {
        let payload = ReplicationPayload::UpdateTransform {
            actor_id: self.pawn.actor_id,
            location: self.pawn.location,
            rotation: self.pawn.rotation,
            velocity: self.pawn.velocity,
        };
        let seq = self.next_actor_seq();
        Bunch::actor(seq, false, payload.encode())
    }
}

/// Parsed replication payload from legacy Actor Channel harness.
#[derive(Debug, Clone, PartialEq)]
pub enum ReplicationPayload {
    OpenChannel {
        actor_id: u32,
        channel_index: u32,
    },
    PossessPlayer {
        actor_id: u32,
        controller_name: String,
        local_player_name: String,
    },
    SpawnActor {
        actor_id: u32,
        champion_id: ChampionId,
        weapon_device_id: u32,
        team: u8,
        class_name: String,
        location: Vector3,
        rotation: Rotator,
        health: f32,
        max_health: f32,
    },
    SpawnDevice {
        device_id: u32,
        device_name: String,
        owner_pawn_id: u32,
    },
    SpawnBot {
        bot_id: u32,
        bot_name: String,
        pawn_name: String,
        champion_id: ChampionId,
        team: u8,
        location: Vector3,
        health: f32,
    },
    UpdateTransform {
        actor_id: u32,
        location: Vector3,
        rotation: Rotator,
        velocity: Vector3,
    },
    Unknown(Vec<u8>),
}

impl ReplicationPayload {
    /// Serializes this replication payload to raw bytes.
    pub fn encode(&self) -> Vec<u8> {
        let mut data = Vec::new();
        match self {
            Self::OpenChannel {
                actor_id,
                channel_index,
            } => {
                data.push(REP_OP_OPEN_CHANNEL);
                data.write_u32::<LittleEndian>(*actor_id).unwrap();
                data.write_u32::<LittleEndian>(*channel_index).unwrap();
            }
            Self::PossessPlayer {
                actor_id,
                controller_name,
                local_player_name,
            } => {
                data.push(REP_OP_POSSESS);
                data.write_u32::<LittleEndian>(*actor_id).unwrap();
                write_str_u16(&mut data, controller_name);
                write_str_u16(&mut data, local_player_name);
            }
            Self::SpawnActor {
                actor_id,
                champion_id,
                weapon_device_id,
                team,
                class_name,
                location,
                rotation,
                health,
                max_health,
            } => {
                data.push(REP_OP_SPAWN_ACTOR);
                data.write_u32::<LittleEndian>(*actor_id).unwrap();
                data.write_u32::<LittleEndian>(champion_id.as_u32())
                    .unwrap();
                data.write_u32::<LittleEndian>(*weapon_device_id).unwrap();
                data.push(*team);
                write_str_u16(&mut data, class_name);
                location.write_bytes(&mut data).unwrap();
                rotation.write_bytes(&mut data).unwrap();
                data.write_f32::<LittleEndian>(*health).unwrap();
                data.write_f32::<LittleEndian>(*max_health).unwrap();
            }
            Self::SpawnDevice {
                device_id,
                device_name,
                owner_pawn_id,
            } => {
                data.push(REP_OP_SPAWN_DEVICE);
                data.write_u32::<LittleEndian>(*device_id).unwrap();
                write_str_u16(&mut data, device_name);
                data.write_u32::<LittleEndian>(*owner_pawn_id).unwrap();
            }
            Self::SpawnBot {
                bot_id,
                bot_name,
                pawn_name,
                champion_id,
                team,
                location,
                health,
            } => {
                data.push(REP_OP_SPAWN_BOT);
                data.write_u32::<LittleEndian>(*bot_id).unwrap();
                write_str_u16(&mut data, bot_name);
                write_str_u16(&mut data, pawn_name);
                data.write_u32::<LittleEndian>(champion_id.as_u32())
                    .unwrap();
                data.push(*team);
                location.write_bytes(&mut data).unwrap();
                data.write_f32::<LittleEndian>(*health).unwrap();
            }
            Self::UpdateTransform {
                actor_id,
                location,
                rotation,
                velocity,
            } => {
                data.push(REP_OP_UPDATE_TRANSFORM);
                data.write_u32::<LittleEndian>(*actor_id).unwrap();
                location.write_bytes(&mut data).unwrap();
                rotation.write_bytes(&mut data).unwrap();
                velocity.write_bytes(&mut data).unwrap();
            }
            Self::Unknown(raw) => data.extend_from_slice(raw),
        }
        data
    }

    /// Serializes this replication payload into a UE3 `BitWriter`.
    pub fn encode_bits(&self, writer: &mut BitWriter) -> Result<(), NetError> {
        writer.write_bytes(&self.encode());
        Ok(())
    }

    /// Deserializes a replication payload from raw bytes.
    pub fn decode(bytes: &[u8]) -> std::io::Result<Self> {
        if bytes.is_empty() {
            return Ok(Self::Unknown(Vec::new()));
        }
        let mut cursor = Cursor::new(bytes);
        let opcode = cursor.read_u8()?;
        match opcode {
            REP_OP_OPEN_CHANNEL => Ok(Self::OpenChannel {
                actor_id: cursor.read_u32::<LittleEndian>()?,
                channel_index: cursor.read_u32::<LittleEndian>()?,
            }),
            REP_OP_POSSESS => Ok(Self::PossessPlayer {
                actor_id: cursor.read_u32::<LittleEndian>()?,
                controller_name: read_str_u16(&mut cursor)?,
                local_player_name: read_str_u16(&mut cursor)?,
            }),
            REP_OP_SPAWN_ACTOR => Ok(Self::SpawnActor {
                actor_id: cursor.read_u32::<LittleEndian>()?,
                champion_id: ChampionId::from_id(cursor.read_u32::<LittleEndian>()?),
                weapon_device_id: cursor.read_u32::<LittleEndian>()?,
                team: cursor.read_u8()?,
                class_name: read_str_u16(&mut cursor)?,
                location: Vector3::read_bytes(&mut cursor)?,
                rotation: Rotator::read_bytes(&mut cursor)?,
                health: cursor.read_f32::<LittleEndian>()?,
                max_health: cursor.read_f32::<LittleEndian>()?,
            }),
            REP_OP_SPAWN_DEVICE => Ok(Self::SpawnDevice {
                device_id: cursor.read_u32::<LittleEndian>()?,
                device_name: read_str_u16(&mut cursor)?,
                owner_pawn_id: cursor.read_u32::<LittleEndian>()?,
            }),
            REP_OP_SPAWN_BOT => Ok(Self::SpawnBot {
                bot_id: cursor.read_u32::<LittleEndian>()?,
                bot_name: read_str_u16(&mut cursor)?,
                pawn_name: read_str_u16(&mut cursor)?,
                champion_id: ChampionId::from_id(cursor.read_u32::<LittleEndian>()?),
                team: cursor.read_u8()?,
                location: Vector3::read_bytes(&mut cursor)?,
                health: cursor.read_f32::<LittleEndian>()?,
            }),
            REP_OP_UPDATE_TRANSFORM => Ok(Self::UpdateTransform {
                actor_id: cursor.read_u32::<LittleEndian>()?,
                location: Vector3::read_bytes(&mut cursor)?,
                rotation: Rotator::read_bytes(&mut cursor)?,
                velocity: Vector3::read_bytes(&mut cursor)?,
            }),
            _ => Ok(Self::Unknown(bytes.to_vec())),
        }
    }

    /// Deserializes a replication payload from a UE3 `BitReader`.
    pub fn decode_bits(reader: &mut BitReader) -> Result<Self, NetError> {
        let bytes_left = reader.bits_left() / 8;
        if bytes_left == 0 {
            return Ok(Self::Unknown(Vec::new()));
        }
        let raw = reader.read_bytes(bytes_left)?;
        Self::decode(&raw)
            .map_err(|e| NetError::BunchError(format!("Replication decode error: {}", e)))
    }
}

fn write_str_u16(out: &mut Vec<u8>, s: &str) {
    let bytes = s.as_bytes();
    out.write_u16::<LittleEndian>(bytes.len() as u16).unwrap();
    out.extend_from_slice(bytes);
}

fn read_str_u16(cursor: &mut Cursor<&[u8]>) -> std::io::Result<String> {
    let len = cursor.read_u16::<LittleEndian>()? as usize;
    let mut buf = vec![0u8; len];
    cursor.read_exact(&mut buf)?;
    Ok(String::from_utf8_lossy(&buf).to_string())
}
