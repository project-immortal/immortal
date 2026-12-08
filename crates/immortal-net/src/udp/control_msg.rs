// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! UE3 / Paladins Channel 0 Control Messages (`FNetControlMessageInfo::Names`).

use crate::bitstream::{BitReader, BitWriter};
use crate::error::NetError;

pub use crate::udp::control_types::*;

fn write_guid(w: &mut BitWriter, guid: &[u32; 4]) {
    for &part in guid {
        w.write_u32(part);
    }
}

fn read_guid(r: &mut BitReader<'_>) -> Result<[u32; 4], NetError> {
    Ok([r.read_u32()?, r.read_u32()?, r.read_u32()?, r.read_u32()?])
}

/// Cleanroom representation of verified UE3 / Paladins Control Channel messages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ControlMessage {
    Hello {
        min_net_ver: u32,
        net_ver: u32,
        is_little_endian: u32,
    },
    Welcome {
        level_name: String,
        game_name: String,
    },
    Upgrade {
        remote_net_ver: u32,
        remote_net_features: u32,
    },
    Challenge {
        challenge_id: u32,
        challenge: String,
    },
    NetSpeed {
        rate: u32,
    },
    Login {
        client_response: String,
        url: String,
        unique_id: u64,
        portal_id: u64,
    },
    Failure {
        reason: String,
    },
    Uses {
        guid: [u32; 4],
        package_name: String,
        extension: String,
        url: String,
        package_flags: u32,
        remote_generation: u32,
        local_package_name: String,
        loading_from_cache: u8,
    },
    Have {
        guid: [u32; 4],
        generation: i32,
    },
    Join,
    DownloadMgr {
        class_name: String,
        params: String,
        compression: u32,
    },
    ActorChannelFailure {
        ch_index: i32,
    },
    HandshakeStart {
        platform_flag: u32,
    },
    HandshakeChallenge {
        challenge: u32,
    },
    HandshakeResponse {
        crc_response: u32,
    },
    HandshakeComplete,
    Redirect {
        redirect_addr: String,
    },
    ClientAuthRequest {
        server_steam_id: u64,
        param_a: u32,
        param_b: u32,
        param_c: u32,
        param_d: u32,
    },
    ServerAuthRequest,
    MarshalPackage {
        total_size: Option<u32>,
        chunk: Vec<u8>,
    },
    PlayTime {
        play_time: u32,
    },
    MapLoaded,
    TimeLapse {
        param_a: u32,
        param_b: u32,
    },
    UsesOpt {
        guid: [u32; 4],
        package_name: String,
        package_flags: u32,
        cached_ext_index: i32,
    },
    UsesOptEx {
        guid: [u32; 4],
        package_name: String,
        package_flags: u32,
        gen_or_flags: i32,
        extension_or_parent: String,
    },
}

impl ControlMessage {
    /// Constructs `NMT_ClientAuthRequest (0x1F)` with `server_steam_id = 0`,
    /// instructing the client to bypass Steam AuthBlob and immediately emit `NMT_Hello (0x00)`.
    pub fn client_auth_request_bypass() -> Self {
        Self::ClientAuthRequest {
            server_steam_id: 0,
            param_a: 0,
            param_b: 0,
            param_c: 0,
            param_d: 0,
        }
    }

    /// Serializes control message into bunch payload bytes and returns `(bytes, exact_num_bits)`.
    pub fn try_encode_bits(&self) -> Result<(Vec<u8>, usize), NetError> {
        let mut w = BitWriter::new();
        self.encode_into(&mut w)?;
        let num_bits = w.num_bits();
        Ok((w.into_bytes(), num_bits))
    }

    /// Serializes control message into an existing `BitWriter` without trailing byte padding.
    pub fn encode_into(&self, w: &mut BitWriter) -> Result<(), NetError> {
        w.write_u8(self.opcode());
        match self {
            Self::Hello {
                min_net_ver,
                net_ver,
                is_little_endian,
            } => {
                w.write_u32(*min_net_ver);
                w.write_u32(*net_ver);
                w.write_u32(*is_little_endian);
            }
            Self::Welcome {
                level_name,
                game_name,
            } => {
                w.write_fstring(level_name);
                w.write_fstring(game_name);
            }
            Self::Upgrade {
                remote_net_ver,
                remote_net_features,
            } => {
                w.write_u32(*remote_net_ver);
                w.write_u32(*remote_net_features);
            }
            Self::Challenge {
                challenge_id,
                challenge,
            } => {
                w.write_u32(*challenge_id);
                w.write_fstring(challenge);
            }
            Self::NetSpeed { rate } => w.write_u32(*rate),
            Self::Login {
                client_response,
                url,
                unique_id,
                portal_id,
            } => {
                w.write_fstring(client_response);
                w.write_fstring(url);
                w.write_u64(*unique_id);
                w.write_u64(*portal_id);
            }
            Self::Failure { reason } => w.write_fstring(reason),
            Self::Uses {
                guid,
                package_name,
                extension,
                url,
                package_flags,
                remote_generation,
                local_package_name,
                loading_from_cache,
            } => {
                write_guid(w, guid);
                w.write_fstring(package_name);
                w.write_fstring(extension);
                w.write_fstring(url);
                w.write_u32(*package_flags);
                w.write_u32(*remote_generation);
                w.write_fstring(local_package_name);
                w.write_u8(*loading_from_cache);
            }
            Self::Have { guid, generation } => {
                write_guid(w, guid);
                w.write_i32(*generation);
            }
            Self::Join | Self::HandshakeComplete | Self::ServerAuthRequest | Self::MapLoaded => {}
            Self::DownloadMgr {
                class_name,
                params,
                compression,
            } => {
                w.write_fstring(class_name);
                w.write_fstring(params);
                w.write_u32(*compression);
            }
            Self::ActorChannelFailure { ch_index } => w.write_i32(*ch_index),
            Self::HandshakeStart { platform_flag } => w.write_u32(*platform_flag),
            Self::HandshakeChallenge { challenge } => w.write_u32(*challenge),
            Self::HandshakeResponse { crc_response } => w.write_u32(*crc_response),
            Self::Redirect { redirect_addr } => w.write_fstring(redirect_addr),
            Self::ClientAuthRequest {
                server_steam_id,
                param_a,
                param_b,
                param_c,
                param_d,
            } => {
                w.write_u64(*server_steam_id);
                w.write_u32(*param_a);
                w.write_u32(*param_b);
                w.write_u32(*param_c);
                w.write_u32(*param_d);
            }
            Self::MarshalPackage { total_size, chunk } => {
                if let Some(total) = total_size {
                    w.write_int(*total, 0x80000)?;
                }
                w.write_int(chunk.len() as u32, 0x200)?;
                w.write_bytes(chunk);
            }
            Self::PlayTime { play_time } => w.write_u32(*play_time),
            Self::TimeLapse { param_a, param_b } => {
                w.write_u32(*param_a);
                w.write_u32(*param_b);
            }
            Self::UsesOpt {
                guid,
                package_name,
                package_flags,
                cached_ext_index,
            } => {
                write_guid(w, guid);
                w.write_fstring(package_name);
                w.write_u32(*package_flags);
                w.write_i32(*cached_ext_index);
            }
            Self::UsesOptEx {
                guid,
                package_name,
                package_flags,
                gen_or_flags,
                extension_or_parent,
            } => {
                write_guid(w, guid);
                w.write_fstring(package_name);
                w.write_u32(*package_flags);
                w.write_i32(*gen_or_flags);
                w.write_fstring(extension_or_parent);
            }
        }
        Ok(())
    }

    /// Serializes control message into bunch payload bytes.
    pub fn encode(&self) -> Vec<u8> {
        let (bytes, _) = self
            .try_encode_bits()
            .expect("ControlMessage payload exceeds UE3 SerializeInt bounds");
        bytes
    }

    /// Returns the wire opcode for this control message.
    pub fn opcode(&self) -> u8 {
        match self {
            Self::Hello { .. } => NMT_HELLO,
            Self::Welcome { .. } => NMT_WELCOME,
            Self::Upgrade { .. } => NMT_UPGRADE,
            Self::Challenge { .. } => NMT_CHALLENGE,
            Self::NetSpeed { .. } => NMT_NETSPEED,
            Self::Login { .. } => NMT_LOGIN,
            Self::Failure { .. } => NMT_FAILURE,
            Self::Uses { .. } => NMT_USES,
            Self::Have { .. } => NMT_HAVE,
            Self::Join => NMT_JOIN,
            Self::DownloadMgr { .. } => NMT_DOWNLOAD_MGR,
            Self::ActorChannelFailure { .. } => NMT_ACTOR_CHANNEL_FAILURE,
            Self::HandshakeStart { .. } => NMT_HANDSHAKE_START,
            Self::HandshakeChallenge { .. } => NMT_HANDSHAKE_CHALLENGE,
            Self::HandshakeResponse { .. } => NMT_HANDSHAKE_RESPONSE,
            Self::HandshakeComplete => NMT_HANDSHAKE_COMPLETE,
            Self::Redirect { .. } => NMT_REDIRECT,
            Self::ClientAuthRequest { .. } => NMT_CLIENT_AUTH_REQUEST,
            Self::ServerAuthRequest => NMT_SERVER_AUTH_REQUEST,
            Self::MarshalPackage { .. } => NMT_MARSHAL_PACKAGE,
            Self::PlayTime { .. } => NMT_PLAY_TIME,
            Self::MapLoaded => NMT_MAP_LOADED,
            Self::TimeLapse { .. } => NMT_TIME_LAPSE,
            Self::UsesOpt { .. } => NMT_USES_OPT,
            Self::UsesOptEx { .. } => NMT_USES_OPT_EX,
        }
    }

    /// Decodes a `NMT_MarshalPackage (0x27)` message with explicit reassembly state.
    pub fn decode_marshal_package_with_state(
        reader: &mut BitReader<'_>,
        is_start: bool,
    ) -> Result<Self, NetError> {
        let total_size = if is_start {
            Some(reader.read_int(0x80000)?)
        } else {
            None
        };
        let chunk_size = reader.read_int(0x200)? as usize;
        let chunk = reader.read_bytes(chunk_size)?;
        Ok(Self::MarshalPackage { total_size, chunk })
    }

    fn decode_from_reader(reader: &mut BitReader<'_>) -> Result<Self, NetError> {
        let opcode = reader.read_u8()?;
        match opcode {
            NMT_HELLO => Ok(Self::Hello {
                min_net_ver: reader.read_u32()?,
                net_ver: reader.read_u32()?,
                is_little_endian: reader.read_u32()?,
            }),
            NMT_WELCOME => Ok(Self::Welcome {
                level_name: reader.read_fstring()?,
                game_name: reader.read_fstring()?,
            }),
            NMT_UPGRADE => Ok(Self::Upgrade {
                remote_net_ver: reader.read_u32()?,
                remote_net_features: reader.read_u32()?,
            }),
            NMT_CHALLENGE => Ok(Self::Challenge {
                challenge_id: reader.read_u32()?,
                challenge: reader.read_fstring()?,
            }),
            NMT_NETSPEED => Ok(Self::NetSpeed {
                rate: reader.read_u32()?,
            }),
            NMT_LOGIN => Ok(Self::Login {
                client_response: reader.read_fstring()?,
                url: reader.read_fstring()?,
                unique_id: reader.read_u64()?,
                portal_id: reader.read_u64()?,
            }),
            NMT_FAILURE => Ok(Self::Failure {
                reason: reader.read_fstring()?,
            }),
            NMT_USES => Ok(Self::Uses {
                guid: read_guid(reader)?,
                package_name: reader.read_fstring()?,
                extension: reader.read_fstring()?,
                url: reader.read_fstring()?,
                package_flags: reader.read_u32()?,
                remote_generation: reader.read_u32()?,
                local_package_name: reader.read_fstring()?,
                loading_from_cache: reader.read_u8()?,
            }),
            NMT_HAVE => Ok(Self::Have {
                guid: read_guid(reader)?,
                generation: reader.read_i32()?,
            }),
            NMT_JOIN => Ok(Self::Join),
            NMT_DOWNLOAD_MGR => Ok(Self::DownloadMgr {
                class_name: reader.read_fstring()?,
                params: reader.read_fstring()?,
                compression: reader.read_u32()?,
            }),
            NMT_ACTOR_CHANNEL_FAILURE => Ok(Self::ActorChannelFailure {
                ch_index: reader.read_i32()?,
            }),
            NMT_HANDSHAKE_START => Ok(Self::HandshakeStart {
                platform_flag: reader.read_u32()?,
            }),
            NMT_HANDSHAKE_CHALLENGE => Ok(Self::HandshakeChallenge {
                challenge: reader.read_u32()?,
            }),
            NMT_HANDSHAKE_RESPONSE => Ok(Self::HandshakeResponse {
                crc_response: reader.read_u32()?,
            }),
            NMT_HANDSHAKE_COMPLETE => Ok(Self::HandshakeComplete),
            NMT_REDIRECT => Ok(Self::Redirect {
                redirect_addr: reader.read_fstring()?,
            }),
            NMT_CLIENT_AUTH_REQUEST => Ok(Self::ClientAuthRequest {
                server_steam_id: reader.read_u64()?,
                param_a: reader.read_u32()?,
                param_b: reader.read_u32()?,
                param_c: reader.read_u32()?,
                param_d: reader.read_u32()?,
            }),
            NMT_SERVER_AUTH_REQUEST => Ok(Self::ServerAuthRequest),
            NMT_MARSHAL_PACKAGE => Self::decode_marshal_package_auto(reader),
            NMT_PLAY_TIME => Ok(Self::PlayTime {
                play_time: reader.read_u32()?,
            }),
            NMT_MAP_LOADED => Ok(Self::MapLoaded),
            NMT_TIME_LAPSE => Ok(Self::TimeLapse {
                param_a: reader.read_u32()?,
                param_b: reader.read_u32()?,
            }),
            NMT_USES_OPT => Ok(Self::UsesOpt {
                guid: read_guid(reader)?,
                package_name: reader.read_fstring()?,
                package_flags: reader.read_u32()?,
                cached_ext_index: reader.read_i32()?,
            }),
            NMT_USES_OPT_EX => Ok(Self::UsesOptEx {
                guid: read_guid(reader)?,
                package_name: reader.read_fstring()?,
                package_flags: reader.read_u32()?,
                gen_or_flags: reader.read_i32()?,
                extension_or_parent: reader.read_fstring()?,
            }),
            other => Err(NetError::InvalidUdpPacket(format!(
                "Unknown Control Message opcode 0x{:02x}",
                other
            ))),
        }
    }

    fn decode_marshal_package_auto(reader: &mut BitReader<'_>) -> Result<Self, NetError> {
        let rem = reader.bits_left();
        if rem >= 28 && (rem % 8) == 4 {
            Self::decode_marshal_package_with_state(reader, true)
        } else if rem >= 9 && (rem % 8) == 1 {
            Self::decode_marshal_package_with_state(reader, false)
        } else {
            let mut probe_start = reader.clone();
            if rem >= 32 {
                if let Ok(Self::MarshalPackage { total_size, chunk }) =
                    Self::decode_marshal_package_with_state(&mut probe_start, true)
                {
                    if probe_start.bits_left() == 4 {
                        let _ = probe_start.read_bits(4)?;
                        *reader = probe_start;
                        return Ok(Self::MarshalPackage { total_size, chunk });
                    }
                }
            }
            let mut probe_cont = reader.clone();
            let msg = Self::decode_marshal_package_with_state(&mut probe_cont, false)?;
            if probe_cont.bits_left() == 7 {
                let _ = probe_cont.read_bits(7)?;
            }
            *reader = probe_cont;
            Ok(msg)
        }
    }

    /// Deserializes a single control message from byte-aligned payload bytes.
    pub fn decode(payload: &[u8]) -> Result<Self, NetError> {
        if payload.is_empty() {
            return Err(NetError::PacketTooSmall {
                expected: 1,
                actual: 0,
            });
        }
        let mut reader = BitReader::new(payload, payload.len() * 8)?;
        Self::decode_from_reader(&mut reader)
    }

    /// Deserializes all concatenated control messages packed inside a Channel 0 bunch.
    /// Returns `Ok(vec![])` when `num_bits == 0` (e.g. empty `bClose = true` bunch).
    pub fn decode_all(payload: &[u8], num_bits: usize) -> Result<Vec<Self>, NetError> {
        if num_bits == 0 {
            return Ok(Vec::new());
        }
        let mut reader = BitReader::new(payload, num_bits)?;
        let mut messages = Vec::new();
        while !reader.at_end() {
            messages.push(Self::decode_from_reader(&mut reader)?);
        }
        Ok(messages)
    }
}
