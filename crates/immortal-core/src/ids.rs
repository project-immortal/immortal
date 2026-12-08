// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Typed newtype identifiers and empirically verified Paladins `8.1.5839.0` IDs.

use serde::{Deserialize, Serialize};
use std::fmt;

macro_rules! define_id_newtype {
    ($(#[$meta:meta])* $name:ident) => {
        $(#[$meta])*
        #[derive(
            Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
        )]
        #[repr(transparent)]
        pub struct $name(pub u32);

        impl $name {
            /// Wraps a raw `u32` identifier.
            #[inline]
            pub const fn new(raw: u32) -> Self {
                Self(raw)
            }

            /// Returns the underlying `u32` identifier.
            #[inline]
            pub const fn as_u32(self) -> u32 {
                self.0
            }
        }

        impl From<u32> for $name {
            #[inline]
            fn from(raw: u32) -> Self {
                Self(raw)
            }
        }

        impl From<$name> for u32 {
            #[inline]
            fn from(id: $name) -> Self {
                id.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{}", self.0)
            }
        }
    };
}

define_id_newtype!(
    /// Retail champion / profile identifier (`r_nProfileId` / `assembly.dat`).
    ChampionId
);
define_id_newtype!(
    /// Cleanroom ability specification identifier.
    AbilityId
);
define_id_newtype!(
    /// Retail `TgDevice` / inventory device identifier (`r_nDeviceId`).
    DeviceId
);
define_id_newtype!(
    /// MCTS / loadout deck identifier (`m_CardDeck`).
    DeckId
);
define_id_newtype!(
    /// Champion card identifier.
    CardId
);
define_id_newtype!(
    /// Champion talent identifier.
    TalentId
);
define_id_newtype!(
    /// In-match item shop identifier (`ServerPurchaseItem`).
    ItemId
);
define_id_newtype!(
    /// MCTS `mapGameId` map identifier.
    MapId
);
define_id_newtype!(
    /// MCTS matchmaking `QueueId`.
    QueueId
);
define_id_newtype!(
    /// Retail bot profile / template identifier (`r_nProfileId` / MCTS `BOT_ID`).
    BotTemplateId
);

/// Canonical retail Fernando bot profile ID (`r_nProfileId = 2071`, `CAP-04` Frame 714).
pub const FERNANDO_BOT_ID: u32 = 2071;

/// Canonical retail Viktor bot profile ID (`r_nProfileId = 2285`, `CAP-04` `TgPawn_Viktor`).
pub const VIKTOR_BOT_ID: u32 = 2285;

/// Preserved MCTS gateway bot ID (`2285`) emitted by `mcts_handshake.rs` / `gateway.rs`.
///
/// NOTE: `2285` collides with retail `VIKTOR_BOT_ID = 2285` (`TgPawn_Viktor`). Retained for
/// existing MCTS wire-byte parity pending live Wave 2/3 flight testing against retail `2071`.
pub const LEGACY_GATEWAY_FERNANDO_BOT_ID: u32 = 2285;

impl ChampionId {
    pub const UNKNOWN: Self = Self(0);

    // Empirically verified retail Champion / Profile IDs (`assembly.dat` / `CAP-01..05` / `UACTOR_CHANNEL_WIRE_SPEC.md`)
    pub const FERNANDO: Self = Self(2071);
    pub const CASSIE: Self = Self(2092);
    pub const EVIE: Self = Self(2094);
    pub const ANDROXUS: Self = Self(2205);
    pub const YING: Self = Self(2267);
    pub const VIKTOR: Self = Self(2285);
    pub const ASH: Self = Self(2404);
    pub const ATLAS: Self = Self(2512);

    // Legacy pre-capture MCTS inventory IDs (preserved for `marshal.rs` / `conformance_replay_test.rs`; fixes 1024/1025 swap)
    pub const LEGACY_CASSIE: Self = Self(1024);
    pub const LEGACY_VIKTOR: Self = Self(1025);
    pub const LEGACY_FERNANDO: Self = Self(1026);
    pub const LEGACY_YING: Self = Self(1027);
    pub const LEGACY_EVIE: Self = Self(1030);

    // Backwards-compatible PascalCase aliases mapped to canonical retail IDs.
    #[allow(non_upper_case_globals)]
    pub const Unknown: Self = Self::UNKNOWN;
    #[allow(non_upper_case_globals)]
    pub const Fernando: Self = Self::FERNANDO;
    #[allow(non_upper_case_globals)]
    pub const Cassie: Self = Self::CASSIE;
    #[allow(non_upper_case_globals)]
    pub const Evie: Self = Self::EVIE;
    #[allow(non_upper_case_globals)]
    pub const Androxus: Self = Self::ANDROXUS;
    #[allow(non_upper_case_globals)]
    pub const Ying: Self = Self::YING;
    #[allow(non_upper_case_globals)]
    pub const Viktor: Self = Self::VIKTOR;
    #[allow(non_upper_case_globals)]
    pub const Ash: Self = Self::ASH;
    #[allow(non_upper_case_globals)]
    pub const Atlas: Self = Self::ATLAS;

    /// Returns the human-readable champion name for retail or legacy MCTS IDs.
    pub const fn name(&self) -> &'static str {
        match self.0 {
            2071 | 1026 => "Fernando",
            2092 | 1024 => "Cassie",
            2094 | 1030 => "Evie",
            2205 => "Androxus",
            2267 | 1027 => "Ying",
            2285 | 1025 => "Viktor",
            2404 => "Ash",
            2512 => "Atlas",
            _ => "Unknown",
        }
    }

    /// Constructs a `ChampionId` from a raw `u32` identifier.
    pub const fn from_id(id: u32) -> Self {
        Self(id)
    }

    /// Maps a legacy pre-capture MCTS inventory ID (`1024..=1030`) to its retail `ChampionId`.
    pub const fn from_legacy_id(id: u32) -> Option<Self> {
        match id {
            1024 => Some(Self::CASSIE),
            1025 => Some(Self::VIKTOR),
            1026 => Some(Self::FERNANDO),
            1027 => Some(Self::YING),
            1030 => Some(Self::EVIE),
            _ => None,
        }
    }

    /// Returns the legacy pre-capture MCTS inventory ID if defined.
    pub const fn to_legacy_id(self) -> Option<u32> {
        match self.0 {
            2092 | 1024 => Some(1024),
            2285 | 1025 => Some(1025),
            2071 | 1026 => Some(1026),
            2267 | 1027 => Some(1027),
            2094 | 1030 => Some(1030),
            _ => None,
        }
    }

    /// Converts this `ChampionId` into the corresponding `BotTemplateId`.
    pub const fn as_bot_template(self) -> BotTemplateId {
        BotTemplateId(self.0)
    }
}

impl BotTemplateId {
    pub const FERNANDO: Self = Self(FERNANDO_BOT_ID);
    pub const CASSIE: Self = Self(2092);
    pub const EVIE: Self = Self(2094);
    pub const ANDROXUS: Self = Self(2205);
    pub const YING: Self = Self(2267);
    pub const VIKTOR: Self = Self(VIKTOR_BOT_ID);
    pub const ASH: Self = Self(2404);
    pub const ATLAS: Self = Self(2512);
    /// Preserved gateway bot ID (`2285`) pending live Wave 2/3 verification against retail `2071`.
    pub const LEGACY_GATEWAY_FERNANDO: Self = Self(LEGACY_GATEWAY_FERNANDO_BOT_ID);
}

impl DeviceId {
    pub const FERNANDO_FLAME_LANCE: Self = Self(10774);
    pub const FERNANDO_IMMORTAL: Self = Self(13008);
    pub const FERNANDO_FIREBALL: Self = Self(11481);
    pub const FERNANDO_CHARGE: Self = Self(10289);
    pub const FERNANDO_EMOTE: Self = Self(23516);
    pub const FERNANDO_AUTO_HEALING_2: Self = Self(12433);
    pub const FERNANDO_AUX_13029: Self = Self(13029);
    pub const FERNANDO_SHIELD: Self = Self(11059);
    pub const FERNANDO_SPRAY: Self = Self(23535);
    pub const FERNANDO_MOUNT: Self = Self(11512);
    pub const FERNANDO_AUX_14319: Self = Self(14319);
    pub const FERNANDO_AUX_29030: Self = Self(29030);
}

impl DeckId {
    pub const FERNANDO_STARTER: Self = Self(16379);
}

impl MapId {
    pub const SHOOTING_RANGE: Self = Self(1615);
}

impl QueueId {
    pub const SHOOTING_RANGE: Self = Self(434);
}
