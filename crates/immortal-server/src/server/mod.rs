// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! # Cleanroom Game Server Daemon (`Port 7777`)
//! Asynchronous UDP server handling UE3 / `PComNetConn` bit-packed datagrams (`Ue3Packet`),
//! the 7-stage Paladins Channel 0 Control Handshake, bounded session management (`MAX_SESSIONS`),
//! and legacy `CPackUdp` dispatch.

pub mod framing;
pub mod pcom;
pub mod runtime;
pub mod session;
pub mod upk_cache;

#[cfg(test)]
mod tests;

pub use crate::config::{
    detect_default_upk_dir, GameServerConfig, SessionConfig, DEFAULT_WELCOME_GAME_CLASS,
    DEFAULT_WELCOME_LEVEL, ENV_IMMORTAL_PRESET, ENV_IMMORTAL_UPK_DIR, MAX_SESSIONS,
};
pub use runtime::{GameServer, GameServerHandle};
pub use session::{ClientSession, SessionPhase};
