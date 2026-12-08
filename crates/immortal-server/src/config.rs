// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! # Game Server Configuration & Loadout / Preset Resolution
//! Holds UDP daemon configuration, Steam/Oracle UPK directory auto-detection,
//! and clean `EffectiveKit` resolution from `BalancePreset` + `ActiveLoadout`.

use immortal_entities::{
    map_by_slug, maps::shooting_range, preset_by_slug, presets::retail_8_1, ActiveLoadout,
    BalancePresetSpec, ChampionSpec, EffectiveKit, MapSpec,
};
use immortal_net::{DEFAULT_GAME_PORT, DEFAULT_HMAC_KEY, DEFAULT_NET_SPEED};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};

/// Upper capacity bound for tracked UDP client sessions (`PSL-INV-011 §4`).
pub const MAX_SESSIONS: usize = 1024;

/// Environment variable overriding `GameServerConfig::default().upk_dir`.
pub const ENV_IMMORTAL_UPK_DIR: &str = "IMMORTAL_UPK_DIR";

/// Environment variable selecting the active gameplay balance preset slug.
pub const ENV_IMMORTAL_PRESET: &str = "IMMORTAL_PRESET";

/// Environment variable pointing to a Paladins installation root.
const ENV_PALADINS_INSTALL_PATH: &str = "PALADINS_INSTALL_PATH";

/// Default Shooting Range level name emitted in `NMT_Welcome (0x01)` (`#40`).
pub const DEFAULT_WELCOME_LEVEL: &str = "shootingrange_p";

/// Default game class emitted in `NMT_Welcome (0x01)` (`#40`).
pub const DEFAULT_WELCOME_GAME_CLASS: &str = "TgGame.TgGame_Paladins";

/// Dedicated-server (`?exudp>=1`) session handshake & replication policy parameters.
#[derive(Debug, Clone)]
pub struct SessionConfig {
    /// Optional 6-byte server cookie override for deterministic tests.
    /// When `None`, a fresh cookie is derived dynamically per session via SHA-256.
    pub server_cookie_override: Option<[u8; 6]>,
    /// Optional 24-byte challenge override for deterministic tests.
    /// When `None`, a fresh challenge is derived dynamically per session via SHA-256.
    pub challenge_override: Option<[u8; 24]>,
    /// Gates simulated placeholder `ReplicationPayload` emission in `SessionPhase::Replicating`.
    /// Defaults to `false` (Claim 16 / `UNK-UDP-004` hold invariant).
    pub enable_simulated_replication: bool,
    /// When `true` (default for Flight 037), spawns a playable Fernando (`ch=5`) and transitions
    /// `TgPlayerController` into `PlayerWalking` (`Hard(915)`). When `false`, stays in
    /// `CAP-04` `Spectating` (`Hard(920)`) mode.
    pub enable_playable_pawn: bool,
    /// Optional balance preset slug from `immortal-entities` (e.g., `"retail-8-1"` or
    /// `"jimhas-op-fernando"`). When `None`, defaults to retail `8.1.5839.0` (`"retail-8-1"`).
    pub balance_preset: Option<String>,
    /// Optional active talent/card/item loadout applied on top of base champion specs.
    pub active_loadout: Option<ActiveLoadout>,
    /// Map catalog slug (`immortal-entities`, defaults to `"shooting-range"`).
    pub map_slug: String,
}

impl SessionConfig {
    /// Resolves the configured `BalancePresetSpec`, defaulting to retail `8.1` (`"retail-8-1"`).
    pub fn resolved_preset(&self) -> &'static BalancePresetSpec {
        self.balance_preset
            .as_deref()
            .and_then(preset_by_slug)
            .unwrap_or(&retail_8_1::SPEC)
    }

    /// Resolves the configured `MapSpec`, defaulting to Shooting Range (`"shooting-range"`).
    pub fn resolved_map(&self) -> &'static MapSpec {
        map_by_slug(&self.map_slug).unwrap_or(&shooting_range::SPEC)
    }

    /// Resolves `EffectiveKit` for `champ` combining `active_loadout` and `resolved_preset()`.
    pub fn resolve_kit(&self, champ: &ChampionSpec) -> EffectiveKit {
        let preset = Some(self.resolved_preset());
        let Some(loadout) = self.active_loadout.as_ref() else {
            return EffectiveKit::resolve(champ, None, &[], &[], preset);
        };

        let talent = if loadout.champion_id == champ.id {
            loadout
                .talent_id
                .and_then(|tid| champ.talents.iter().find(|t| t.id == tid))
        } else {
            None
        };

        let cards: Vec<_> = if loadout.champion_id == champ.id {
            loadout
                .cards
                .iter()
                .filter_map(|&(cid, rank)| {
                    champ.cards.iter().find(|c| c.id == cid).map(|c| (c, rank))
                })
                .collect()
        } else {
            Vec::new()
        };

        let items: Vec<_> = loadout
            .items
            .iter()
            .filter_map(|&(iid, tier)| immortal_entities::item_by_id(iid).map(|it| (it, tier)))
            .collect();

        EffectiveKit::resolve(champ, talent, &cards, &items, preset)
    }
}

impl Default for SessionConfig {
    fn default() -> Self {
        Self {
            server_cookie_override: None,
            challenge_override: None,
            enable_simulated_replication: false,
            enable_playable_pawn: true,
            balance_preset: None,
            active_loadout: None,
            map_slug: shooting_range::SPEC.slug.to_string(),
        }
    }
}

/// Game Server configuration parameters.
#[derive(Debug, Clone)]
pub struct GameServerConfig {
    pub bind_addr: SocketAddr,
    pub level_url: String,
    pub game_class: String,
    pub hmac_key: Vec<u8>,
    pub net_speed: u32,
    pub upk_dir: Option<PathBuf>,
    pub session: SessionConfig,
}

impl Default for GameServerConfig {
    fn default() -> Self {
        Self {
            bind_addr: SocketAddr::from(([0, 0, 0, 0], DEFAULT_GAME_PORT)),
            level_url: DEFAULT_WELCOME_LEVEL.to_string(),
            game_class: DEFAULT_WELCOME_GAME_CLASS.to_string(),
            hmac_key: DEFAULT_HMAC_KEY.to_vec(),
            net_speed: DEFAULT_NET_SPEED,
            upk_dir: detect_default_upk_dir(),
            session: SessionConfig::default(),
        }
    }
}

/// Auto-detects a local Paladins `CookedPCConsole` UPK directory from environment variables
/// (`IMMORTAL_UPK_DIR`, `PALADINS_INSTALL_PATH`), `.dirtyroom/oracle/runtime`, or Steam paths.
pub fn detect_default_upk_dir() -> Option<PathBuf> {
    if let Some(env_dir) = std::env::var_os(ENV_IMMORTAL_UPK_DIR) {
        if !env_dir.is_empty() {
            let p = PathBuf::from(env_dir);
            if p.exists() {
                return Some(p);
            }
        }
    }

    if let Some(install_root) = std::env::var_os(ENV_PALADINS_INSTALL_PATH) {
        if !install_root.is_empty() {
            let candidate = PathBuf::from(install_root)
                .join("ChaosGame")
                .join("CookedPCConsole");
            if has_tggame_upk(&candidate) {
                return Some(candidate);
            }
        }
    }

    let dirtyroom = Path::new(".dirtyroom/oracle/runtime/ChaosGame/CookedPCConsole");
    if has_tggame_upk(dirtyroom) {
        return Some(dirtyroom.to_path_buf());
    }

    for steam_root in candidate_steam_roots() {
        let direct = steam_root.join("steamapps/common/Paladins/ChaosGame/CookedPCConsole");
        if has_tggame_upk(&direct) {
            return Some(direct);
        }
        let vdf_path = steam_root.join("steamapps/libraryfolders.vdf");
        if let Ok(contents) = std::fs::read_to_string(&vdf_path) {
            for lib_root in parse_vdf_library_paths(&contents) {
                let candidate =
                    lib_root.join("steamapps/common/Paladins/ChaosGame/CookedPCConsole");
                if has_tggame_upk(&candidate) {
                    return Some(candidate);
                }
            }
        }
    }

    None
}

fn has_tggame_upk(dir: &Path) -> bool {
    dir.join("TgGame.upk").exists()
}

fn candidate_steam_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Some(xdg) = std::env::var_os("XDG_DATA_HOME").filter(|s| !s.is_empty()) {
        roots.push(PathBuf::from(xdg).join("Steam"));
    }
    if let Some(home) = std::env::var_os("HOME").filter(|s| !s.is_empty()) {
        roots.push(PathBuf::from(home).join(".local/share/Steam"));
    }
    roots
}

fn parse_vdf_library_paths(contents: &str) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    for line in contents.lines() {
        let trimmed = line.trim();
        let Some(rest) = trimmed.strip_prefix("\"path\"") else {
            continue;
        };
        let rest = rest.trim();
        if let Some(inner) = rest.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
            if !inner.is_empty() {
                paths.push(PathBuf::from(inner.replace("\\\\", "\\")));
            }
        }
    }
    paths
}

#[cfg(test)]
mod tests {
    use super::*;
    use immortal_entities::champions::fernando;

    #[test]
    fn test_session_config_defaults_and_presets() {
        let cfg = SessionConfig::default();
        assert_eq!(cfg.resolved_preset().slug, "retail-8-1");
        assert_eq!(cfg.resolved_map().slug, "shooting-range");

        let retail_kit = cfg.resolve_kit(&fernando::SPEC);
        assert_eq!(retail_kit.max_health, 4600.0);
        assert_eq!(retail_kit.ground_speed, 350.0);
        assert_eq!(retail_kit.ammo_capacity, 100);
        assert!(!retail_kit.infinite_shield);

        let op_cfg = SessionConfig {
            balance_preset: Some("jimhas-op-fernando".to_string()),
            ..Default::default()
        };
        let op_kit = op_cfg.resolve_kit(&fernando::SPEC);
        assert_eq!(op_kit.preset_slug, "jimhas-op-fernando");
        assert_eq!(op_kit.max_health, 10_000.0);
        assert_eq!(op_kit.ground_speed, 525.0);
        assert_eq!(op_kit.ammo_capacity, 500);
        assert_eq!(op_kit.shield_health, 40_000.0);
        assert!(op_kit.infinite_shield);
        assert!(op_kit.zero_cooldowns);
    }

    #[test]
    fn test_parse_vdf_library_paths_extracts_entries() {
        let sample = r#"
"libraryfolders"
{
    "0"
    {
        "path"		"/opt/steam_main"
    }
    "1"
    {
        "path"		"/srv/games/SteamLibrary"
    }
}
"#;
        let parsed = parse_vdf_library_paths(sample);
        assert_eq!(
            parsed,
            vec![
                PathBuf::from("/opt/steam_main"),
                PathBuf::from("/srv/games/SteamLibrary"),
            ]
        );
    }
}
