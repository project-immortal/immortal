// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Staged Channel 0 Handshake State Machine (7-Stage Paladins Cadence).

use crate::bitstream::ue3_handshake_crc;
use crate::error::NetError;
use crate::udp::control_msg::ControlMessage;
use immortal_entities::maps::shooting_range::SPEC as SHOOTING_RANGE_MAP_SPEC;
use immortal_entities::MapSpec;

/// Engine minimum network version (`GEngineMinNetVersion = 9189`).
pub const DEFAULT_ENGINE_MIN_NET_VERSION: u32 = 9189;

/// Engine network version (`GEngineVersion = 10897`).
pub const DEFAULT_ENGINE_NET_VERSION: u32 = 10897;

/// Default deterministic challenge nonce for `NMT_HandshakeChallenge (0x1B)`.
pub const DEFAULT_HANDSHAKE_CHALLENGE: u32 = 0x1234_5678;

/// Default negotiated network speed in bytes/sec.
pub const DEFAULT_NET_SPEED: u32 = 24000;

/// Bare map level name sent in `NMT_Welcome (0x01)` (`PersistentLevel->GetOutermost()->GetName()`).
pub const DEFAULT_SHOOTING_RANGE_LEVEL: &str = SHOOTING_RANGE_MAP_SPEC.package_name;

/// Local Shooting Range reference travel URL (`Team=0` safe player spawn per G2 §5.5).
pub const DEFAULT_SHOOTING_RANGE_MAP: &str =
    "Shootingrange_P?game=TgGame.TgGame_Paladins_ShootingRange?GameState=OGS_NoSession?GameMode=0?Team=0";

/// Shooting Range GameInfo class path sent in `NMT_Welcome (0x01)`.
pub const DEFAULT_GAME_CLASS: &str = SHOOTING_RANGE_MAP_SPEC.game_class;

/// Staged Paladins Control Channel handshake lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandshakePhase {
    AwaitingHandshakeStart,
    ChallengeSent,
    HandshakeComplete,
    AuthRequested,
    AwaitingLogin,
    Welcomed,
    Joined,
}

/// State machine driving the complete 7-stage Paladins UE3 Channel 0 handshake:
/// `0x1A -> 0x1B -> 0x1C (CRC) -> 0x1D -> 0x20 -> 0x1F(0) -> 0x00 -> 0x03 -> 0x04/0x05 -> 0x01 -> 0x09`.
#[derive(Debug, Clone)]
pub struct ControlChannelHandshake {
    pub phase: HandshakePhase,
    pub level_name: String,
    pub game_name: String,
    pub net_speed: u32,
    pub handshake_challenge: u32,
    pub platform_flag: u32,
    pub client_min_net_version: u32,
    pub client_net_version: u32,
    pub client_is_little_endian: u32,
    pub client_login_url: String,
    pub client_unique_id: u64,
    pub client_portal_id: u64,
}

impl Default for ControlChannelHandshake {
    fn default() -> Self {
        Self {
            phase: HandshakePhase::AwaitingHandshakeStart,
            level_name: DEFAULT_SHOOTING_RANGE_LEVEL.to_string(),
            game_name: DEFAULT_GAME_CLASS.to_string(),
            net_speed: DEFAULT_NET_SPEED,
            handshake_challenge: DEFAULT_HANDSHAKE_CHALLENGE,
            platform_flag: 0,
            client_min_net_version: 0,
            client_net_version: 0,
            client_is_little_endian: 1,
            client_login_url: String::new(),
            client_unique_id: 0,
            client_portal_id: 0,
        }
    }
}

impl ControlChannelHandshake {
    /// Creates a new handshake state machine with optional overrides over Shooting Range defaults.
    pub fn new(level_name: Option<&str>, game_name: Option<&str>, net_speed: Option<u32>) -> Self {
        Self {
            level_name: level_name
                .unwrap_or(DEFAULT_SHOOTING_RANGE_LEVEL)
                .to_string(),
            game_name: game_name.unwrap_or(DEFAULT_GAME_CLASS).to_string(),
            net_speed: net_speed.unwrap_or(DEFAULT_NET_SPEED),
            ..Self::default()
        }
    }

    /// Creates a handshake state machine parameterized by a [`MapSpec`] from `immortal-entities`.
    pub fn from_map_spec(map: &MapSpec, net_speed: Option<u32>) -> Self {
        Self::new(Some(map.package_name), Some(map.game_class), net_speed)
    }

    /// Overrides the welcome level/game class from a [`MapSpec`].
    pub fn with_map_spec(mut self, map: &MapSpec) -> Self {
        self.level_name = map.package_name.to_string();
        self.game_name = map.game_class.to_string();
        self
    }

    /// Overrides the handshake challenge nonce used in `NMT_HandshakeChallenge (0x1B)`.
    pub fn with_challenge(mut self, challenge: u32) -> Self {
        self.handshake_challenge = challenge;
        self
    }

    /// Ingests an incoming Channel 0 `ControlMessage` and returns the ordered server replies.
    pub fn handle_control_message(
        &mut self,
        msg: &ControlMessage,
    ) -> Result<Vec<ControlMessage>, NetError> {
        match msg {
            ControlMessage::HandshakeStart { platform_flag } => {
                self.platform_flag = *platform_flag;
                self.phase = HandshakePhase::ChallengeSent;
                Ok(vec![ControlMessage::HandshakeChallenge {
                    challenge: self.handshake_challenge,
                }])
            }
            ControlMessage::HandshakeResponse { crc_response } => {
                let expected = ue3_handshake_crc(self.handshake_challenge);
                if *crc_response != expected {
                    return Err(NetError::BunchError(format!(
                        "NMT_HandshakeResponse CRC mismatch: expected 0x{:08x}, got 0x{:08x}",
                        expected, crc_response
                    )));
                }
                self.phase = HandshakePhase::HandshakeComplete;
                Ok(vec![ControlMessage::HandshakeComplete])
            }
            ControlMessage::ServerAuthRequest => {
                self.phase = HandshakePhase::AuthRequested;
                Ok(vec![ControlMessage::client_auth_request_bypass()])
            }
            ControlMessage::Hello {
                min_net_ver,
                net_ver,
                is_little_endian,
            } => {
                self.client_min_net_version = *min_net_ver;
                self.client_net_version = *net_ver;
                self.client_is_little_endian = *is_little_endian;
                self.phase = HandshakePhase::AwaitingLogin;
                Ok(vec![ControlMessage::Challenge {
                    challenge_id: 0,
                    challenge: "IMMORTAL".to_string(),
                }])
            }
            ControlMessage::NetSpeed { rate } => {
                self.net_speed = *rate;
                Ok(Vec::new())
            }
            ControlMessage::Login {
                client_response: _,
                url,
                unique_id,
                portal_id,
            } => {
                self.client_login_url = url.clone();
                self.client_unique_id = *unique_id;
                self.client_portal_id = *portal_id;
                self.phase = HandshakePhase::Welcomed;
                Ok(vec![ControlMessage::Welcome {
                    level_name: self.level_name.clone(),
                    game_name: self.game_name.clone(),
                }])
            }
            ControlMessage::Join => {
                self.phase = HandshakePhase::Joined;
                Ok(Vec::new())
            }
            _ => Ok(Vec::new()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_full_seven_stage_handshake_and_crc_rejection() {
        let challenge = 0xDEAD_BEEF;
        let mut hs = ControlChannelHandshake::from_map_spec(&SHOOTING_RANGE_MAP_SPEC, None)
            .with_challenge(challenge);
        assert_eq!(hs.phase, HandshakePhase::AwaitingHandshakeStart);

        let r1 = hs
            .handle_control_message(&ControlMessage::HandshakeStart {
                platform_flag: 0x40,
            })
            .unwrap();
        assert_eq!(hs.phase, HandshakePhase::ChallengeSent);
        assert_eq!(r1, vec![ControlMessage::HandshakeChallenge { challenge }]);

        let bad = hs.handle_control_message(&ControlMessage::HandshakeResponse {
            crc_response: ue3_handshake_crc(challenge) ^ 1,
        });
        assert!(bad.is_err());
        assert_eq!(hs.phase, HandshakePhase::ChallengeSent);

        let r2 = hs
            .handle_control_message(&ControlMessage::HandshakeResponse {
                crc_response: ue3_handshake_crc(challenge),
            })
            .unwrap();
        assert_eq!(hs.phase, HandshakePhase::HandshakeComplete);
        assert_eq!(r2, vec![ControlMessage::HandshakeComplete]);

        let r3 = hs
            .handle_control_message(&ControlMessage::ServerAuthRequest)
            .unwrap();
        assert_eq!(hs.phase, HandshakePhase::AuthRequested);
        assert_eq!(r3, vec![ControlMessage::client_auth_request_bypass()]);

        let r4 = hs
            .handle_control_message(&ControlMessage::Hello {
                min_net_ver: DEFAULT_ENGINE_MIN_NET_VERSION,
                net_ver: DEFAULT_ENGINE_NET_VERSION,
                is_little_endian: 1,
            })
            .unwrap();
        assert_eq!(hs.phase, HandshakePhase::AwaitingLogin);
        assert_eq!(
            r4,
            vec![ControlMessage::Challenge {
                challenge_id: 0,
                challenge: "IMMORTAL".to_string(),
            }]
        );

        let r5 = hs
            .handle_control_message(&ControlMessage::NetSpeed { rate: 48000 })
            .unwrap();
        assert!(r5.is_empty());
        assert_eq!(hs.net_speed, 48000);

        let r6 = hs
            .handle_control_message(&ControlMessage::Login {
                client_response: "0".to_string(),
                url: "Shootingrange_P?Name=Player".to_string(),
                unique_id: 10001,
                portal_id: 20002,
            })
            .unwrap();
        assert_eq!(hs.phase, HandshakePhase::Welcomed);
        assert_eq!(
            r6,
            vec![ControlMessage::Welcome {
                level_name: DEFAULT_SHOOTING_RANGE_LEVEL.to_string(),
                game_name: DEFAULT_GAME_CLASS.to_string(),
            }]
        );

        let r7 = hs.handle_control_message(&ControlMessage::Join).unwrap();
        assert_eq!(hs.phase, HandshakePhase::Joined);
        assert!(r7.is_empty());
    }
}
