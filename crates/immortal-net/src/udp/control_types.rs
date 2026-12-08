// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! UE3 / Paladins Channel 0 Control Message IDs and standalone payload structs.

use crate::udp::control_msg::ControlMessage;

pub const NMT_HELLO: u8 = 0x00;
pub const NMT_WELCOME: u8 = 0x01;
pub const NMT_UPGRADE: u8 = 0x02;
pub const NMT_CHALLENGE: u8 = 0x03;
pub const NMT_NETSPEED: u8 = 0x04;
pub const NMT_LOGIN: u8 = 0x05;
pub const NMT_FAILURE: u8 = 0x06;
pub const NMT_USES: u8 = 0x07;
pub const NMT_HAVE: u8 = 0x08;
pub const NMT_JOIN: u8 = 0x09;
pub const NMT_JOIN_SPLIT: u8 = 0x0A;
pub const NMT_DOWNLOAD_MGR: u8 = 0x0B;
pub const NMT_ACTOR_CHANNEL_FAILURE: u8 = 0x10;
pub const NMT_HANDSHAKE_START: u8 = 0x1A;
pub const NMT_HANDSHAKE_CHALLENGE: u8 = 0x1B;
pub const NMT_HANDSHAKE_RESPONSE: u8 = 0x1C;
pub const NMT_HANDSHAKE_COMPLETE: u8 = 0x1D;
pub const NMT_REDIRECT: u8 = 0x1E;
pub const NMT_CLIENT_AUTH_REQUEST: u8 = 0x1F;
pub const NMT_SERVER_AUTH_REQUEST: u8 = 0x20;
pub const NMT_MARSHAL_PACKAGE: u8 = 0x27;
pub const NMT_PLAY_TIME: u8 = 0x29;
pub const NMT_MAP_LOADED: u8 = 0x2A;
pub const NMT_TIME_LAPSE: u8 = 0x2B;
pub const NMT_USES_OPT: u8 = 0x2C;
pub const NMT_USES_OPT_EX: u8 = 0x2D;

/// Standalone wire payload struct for `NMT_Uses (0x07)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NmtUses {
    pub guid: [u32; 4],
    pub package_name: String,
    pub extension: String,
    pub url: String,
    pub package_flags: u32,
    pub remote_generation: u32,
    pub local_package_name: String,
    pub loading_from_cache: u8,
}

impl From<NmtUses> for ControlMessage {
    fn from(v: NmtUses) -> Self {
        Self::Uses {
            guid: v.guid,
            package_name: v.package_name,
            extension: v.extension,
            url: v.url,
            package_flags: v.package_flags,
            remote_generation: v.remote_generation,
            local_package_name: v.local_package_name,
            loading_from_cache: v.loading_from_cache,
        }
    }
}

/// Standalone wire payload struct for `NMT_Have (0x08)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NmtHave {
    pub guid: [u32; 4],
    pub generation: i32,
}

impl From<NmtHave> for ControlMessage {
    fn from(v: NmtHave) -> Self {
        Self::Have {
            guid: v.guid,
            generation: v.generation,
        }
    }
}

/// Standalone wire payload struct for `NMT_DownloadMgr (0x0B)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NmtDownloadMgr {
    pub class_name: String,
    pub params: String,
    pub compression: u32,
}

impl From<NmtDownloadMgr> for ControlMessage {
    fn from(v: NmtDownloadMgr) -> Self {
        Self::DownloadMgr {
            class_name: v.class_name,
            params: v.params,
            compression: v.compression,
        }
    }
}

/// Standalone wire payload struct for `NMT_UsesOpt (0x2C)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NmtUsesOpt {
    pub guid: [u32; 4],
    pub package_name: String,
    pub package_flags: u32,
    pub cached_ext_index: i32,
}

impl From<NmtUsesOpt> for ControlMessage {
    fn from(v: NmtUsesOpt) -> Self {
        Self::UsesOpt {
            guid: v.guid,
            package_name: v.package_name,
            package_flags: v.package_flags,
            cached_ext_index: v.cached_ext_index,
        }
    }
}

/// Standalone wire payload struct for `NMT_UsesOptEx (0x2D)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NmtUsesOptEx {
    pub guid: [u32; 4],
    pub package_name: String,
    pub package_flags: u32,
    pub gen_or_flags: i32,
    pub extension_or_parent: String,
}

impl From<NmtUsesOptEx> for ControlMessage {
    fn from(v: NmtUsesOptEx) -> Self {
        Self::UsesOptEx {
            guid: v.guid,
            package_name: v.package_name,
            package_flags: v.package_flags,
            gen_or_flags: v.gen_or_flags,
            extension_or_parent: v.extension_or_parent,
        }
    }
}
