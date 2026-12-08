// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Cleanroom `ClassNetCache` -> `ClassNetCacheView` schema loaders and hermetic UE3 v893 views.

mod hermetic_core_views;
mod hermetic_device_view;
mod hermetic_dsl;
mod hermetic_pawn_deploy;
mod hermetic_pri_gri_views;
mod upk_adapter;

use crate::replication::actors::{
    fernando_device_spec_for_channel, is_fernando_device_channel, DeviceArchetypeKind,
};
use crate::replication::{
    BOT_PRI_CHANNEL_INDEX, DEPLOY_SHIELD_FERNANDO_CLASS, DEVICE_CHARGE_FERNANDO_CLASS,
    DEVICE_EMOTE_CLASS, DEVICE_FERNANDO_IMMORTAL_CLASS, DEVICE_FERNANDO_INHAND_CLASS,
    DEVICE_MOUNT_CLASS, DEVICE_SPRAY_CLASS, EFFECT_MANAGER_CHANNEL_INDEX,
    ENEMY_TASK_FORCE_CHANNEL_INDEX, FERNANDO_PAWN_CLASS, GRI_CHANNEL_INDEX,
    INVENTORY_MANAGER_CHANNEL_INDEX, INVENTORY_MANAGER_PLAYER_CLASS,
    NET_INDEX_CLASS_TG_GAME_PALADINS, NET_INDEX_CLASS_TG_HUD,
    NET_INDEX_DEFAULT_TG_DEPLOY_SHIELD_FERNANDO, NET_INDEX_DEFAULT_TG_DEVICE,
    NET_INDEX_DEFAULT_TG_DEVICE_AUTO_HEALING2, NET_INDEX_DEFAULT_TG_DEVICE_CHARGE_FERNANDO,
    NET_INDEX_DEFAULT_TG_DEVICE_EMOTE, NET_INDEX_DEFAULT_TG_DEVICE_FERNANDO_IMMORTAL,
    NET_INDEX_DEFAULT_TG_DEVICE_FERNANDO_INHAND, NET_INDEX_DEFAULT_TG_DEVICE_FIREBALL,
    NET_INDEX_DEFAULT_TG_DEVICE_MOUNT, NET_INDEX_DEFAULT_TG_DEVICE_SHIELD_FERNANDO,
    NET_INDEX_DEFAULT_TG_DEVICE_SPRAY, NET_INDEX_DEFAULT_TG_EFFECT_MANAGER,
    NET_INDEX_DEFAULT_TG_INVENTORY_MANAGER_PLAYER, NET_INDEX_DEFAULT_TG_PAWN_FERNANDO,
    NET_INDEX_DEFAULT_TG_PLAYER_CONTROLLER, NET_INDEX_DEFAULT_TG_REP_INFO_DEPLOYABLE,
    NET_INDEX_DEFAULT_TG_REP_INFO_GAME, NET_INDEX_DEFAULT_TG_REP_INFO_PLAYER,
    NET_INDEX_DEFAULT_TG_REP_INFO_TASK_FORCE, PLAYABLE_EFFECT_MANAGER_CHANNEL_INDEX,
    PLAYABLE_PAWN_CHANNEL_INDEX, PLAYER_CONTROLLER_CHANNEL_INDEX, PLAYER_CONTROLLER_CLASS,
    PLAYER_PAWN_CHANNEL_INDEX, PRI_CHANNEL_INDEX, REP_INFO_DEPLOYABLE_CLASS,
    REP_INFO_EFFECT_MANAGER_CLASS, REP_INFO_GAME_CLASS, REP_INFO_PLAYER_CLASS,
    REP_INFO_TASK_FORCE_CLASS, TASK_FORCE_CHANNEL_INDEX,
};
use anyhow::{anyhow, Context, Result};
use immortal_core::MINIMAL_SHOOTING_RANGE_PACKAGES;
use immortal_extract::netcache::{NetCacheRegistry, PackageMapManifest};
use immortal_extract::{GenerationInfo, PackageSummary, UPK_MAGIC};
use immortal_net::{ActorSpawnLayout, ClassNetCacheView};
use std::path::Path;

use hermetic_core_views::{
    hermetic_effect_manager_view, hermetic_inventory_manager_view, hermetic_player_controller_view,
    hermetic_rep_info_task_force_view,
};
use hermetic_device_view::hermetic_device_fernando_inhand_view;
use hermetic_dsl::hermetic_rpc;
use hermetic_pawn_deploy::{
    hermetic_deploy_shield_fernando_view, hermetic_fernando_view, hermetic_rep_info_deployable_view,
};
use hermetic_pri_gri_views::{hermetic_rep_info_game_view, hermetic_rep_info_player_view};
use upk_adapter::{class_net_cache_to_view, resolve_tggame_archetypes};

// Verified TgGame.upk NetIndex values for Default__ archetypes and Class exports (offset by TgGame ObjectBase=43503)
const HERMETIC_MINIMAL_NET_COUNTS: &[(&str, i32, u32)] = &[
    ("Core", 1562, 0xE2AA_0008),
    ("Engine", 35793, 0xE2AA_0008),
    ("GFxUI", 901, 0xE2AA_0009),
    ("GameFramework", 3838, 0xE2AA_0008),
    ("PlatformCommon", 1247, 0xE2AA_0009),
    ("Vivox", 64, 0xE2AA_0009),
    ("AkAudio", 98, 0xE2AA_0009),
    ("TgGame", 66967, 0xE2AA_0009),
    ("Shootingrange_P", 1038, 0xA28A_0009),
];

/// Global `UPackageMapLevel` static object indices for Shooting Range actor archetypes and classes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActorArchetypeRefs {
    pub tg_player_controller: u32,
    pub tg_pawn_fernando: u32,
    pub tg_rep_info_player: u32,
    pub tg_rep_info_game: u32,
    pub tg_rep_info_task_force: u32,
    pub tg_effect_manager: u32,
    pub tg_inventory_manager_player: u32,
    pub tg_device: u32,
    pub tg_device_fernando_inhand: u32,
    pub tg_device_fernando_immortal: u32,
    pub tg_device_fireball: u32,
    pub tg_device_charge_fernando: u32,
    pub tg_device_emote: u32,
    pub tg_device_auto_healing2: u32,
    pub tg_device_shield_fernando: u32,
    pub tg_device_spray: u32,
    pub tg_device_mount: u32,
    pub tg_deploy_shield_fernando: u32,
    pub tg_rep_info_deployable: u32,
    pub tg_hud: u32,
    pub tg_game_paladins: u32,
}

impl ActorArchetypeRefs {
    /// Resolves the static archetype `ObjectRef` index for a `DeviceArchetypeKind`.
    pub fn device_archetype(&self, kind: DeviceArchetypeKind) -> u32 {
        match kind {
            DeviceArchetypeKind::TgDevice => self.tg_device,
            DeviceArchetypeKind::FernandoInhand => self.tg_device_fernando_inhand,
            DeviceArchetypeKind::FernandoImmortal => self.tg_device_fernando_immortal,
            DeviceArchetypeKind::Fireball => self.tg_device_fireball,
            DeviceArchetypeKind::ChargeFernando => self.tg_device_charge_fernando,
            DeviceArchetypeKind::Emote => self.tg_device_emote,
            DeviceArchetypeKind::AutoHealing2 => self.tg_device_auto_healing2,
            DeviceArchetypeKind::ShieldFernando => self.tg_device_shield_fernando,
            DeviceArchetypeKind::Spray => self.tg_device_spray,
            DeviceArchetypeKind::Mount => self.tg_device_mount,
        }
    }
}

/// Loaded `PackageMapManifest` and `ClassNetCacheView` schemas driving bit-exact
/// `UActorChannel` replication (`ch=3, 4, 5, 45, 46, 47, 48, 57, 61, 70, 80, 81`).
#[derive(Debug, Clone)]
pub struct ActorReplicationSchemas {
    pub manifest: PackageMapManifest,
    pub archetypes: ActorArchetypeRefs,
    pub player_controller: ClassNetCacheView,
    pub pawn_fernando: ClassNetCacheView,
    pub rep_info_player: ClassNetCacheView,
    pub rep_info_game: ClassNetCacheView,
    pub rep_info_task_force: ClassNetCacheView,
    pub effect_manager: ClassNetCacheView,
    pub inventory_manager: ClassNetCacheView,
    pub device_fernando_inhand: ClassNetCacheView,
    pub device_fernando_immortal: ClassNetCacheView,
    pub device_charge_fernando: ClassNetCacheView,
    pub device_emote: ClassNetCacheView,
    pub device_spray: ClassNetCacheView,
    pub device_mount: ClassNetCacheView,
    pub deploy_shield_fernando: ClassNetCacheView,
    pub rep_info_deployable: ClassNetCacheView,
    pub from_real_upk: bool,
}

impl ActorReplicationSchemas {
    /// Loads the minimal Shooting Range package manifest and builds `ClassNetCacheView`
    /// schemas directly from cooked `.upk` packages in `upk_dir`.
    pub fn from_upk_dir(upk_dir: &Path) -> Result<Self> {
        for required in ["Core", "Engine", "TgGame", "Shootingrange_P"] {
            let p = upk_dir.join(format!("{required}.upk"));
            if !p.exists() {
                return Err(anyhow!(
                    "Required UPK package {} not found in {}",
                    p.display(),
                    upk_dir.display()
                ));
            }
        }

        let ordered_paths: Vec<_> = MINIMAL_SHOOTING_RANGE_PACKAGES
            .iter()
            .map(|stem| upk_dir.join(format!("{stem}.upk")))
            .filter(|p| p.exists())
            .collect();

        let manifest = PackageMapManifest::from_package_paths(&ordered_paths)
            .context("Failed to build PackageMapManifest from UPK directory")?;

        let mut registry = NetCacheRegistry::with_manifest(manifest.clone());
        for path in &ordered_paths {
            registry.load_package_file(path).with_context(|| {
                format!(
                    "Failed to load UPK into NetCacheRegistry: {}",
                    path.display()
                )
            })?;
        }

        let tg_game_path = upk_dir.join("TgGame.upk");
        let archetypes = resolve_tggame_archetypes(&tg_game_path, &manifest)?;

        Ok(Self {
            player_controller: class_net_cache_to_view(&mut registry, PLAYER_CONTROLLER_CLASS)?,
            pawn_fernando: class_net_cache_to_view(&mut registry, FERNANDO_PAWN_CLASS)?,
            rep_info_player: class_net_cache_to_view(&mut registry, REP_INFO_PLAYER_CLASS)?,
            rep_info_game: class_net_cache_to_view(&mut registry, REP_INFO_GAME_CLASS)?,
            rep_info_task_force: class_net_cache_to_view(&mut registry, REP_INFO_TASK_FORCE_CLASS)?,
            effect_manager: class_net_cache_to_view(&mut registry, REP_INFO_EFFECT_MANAGER_CLASS)?,
            inventory_manager: class_net_cache_to_view(
                &mut registry,
                INVENTORY_MANAGER_PLAYER_CLASS,
            )?,
            device_fernando_inhand: class_net_cache_to_view(
                &mut registry,
                DEVICE_FERNANDO_INHAND_CLASS,
            )?,
            device_fernando_immortal: class_net_cache_to_view(
                &mut registry,
                DEVICE_FERNANDO_IMMORTAL_CLASS,
            )?,
            device_charge_fernando: class_net_cache_to_view(
                &mut registry,
                DEVICE_CHARGE_FERNANDO_CLASS,
            )?,
            device_emote: class_net_cache_to_view(&mut registry, DEVICE_EMOTE_CLASS)?,
            device_spray: class_net_cache_to_view(&mut registry, DEVICE_SPRAY_CLASS)?,
            device_mount: class_net_cache_to_view(&mut registry, DEVICE_MOUNT_CLASS)?,
            deploy_shield_fernando: class_net_cache_to_view(
                &mut registry,
                DEPLOY_SHIELD_FERNANDO_CLASS,
            )?,
            rep_info_deployable: class_net_cache_to_view(&mut registry, REP_INFO_DEPLOYABLE_CLASS)?,
            manifest,
            archetypes,
            from_real_upk: true,
        })
    }

    /// Builds a deterministic, hermetic manifest and `ClassNetCacheView` registry for
    /// tests/environments where Paladins `.upk` files are absent (`PSL-INV-001`).
    pub fn hermetic() -> Self {
        let summaries: Vec<(&str, PackageSummary)> = HERMETIC_MINIMAL_NET_COUNTS
            .iter()
            .enumerate()
            .map(|(idx, (name, net_count, flags))| {
                let mut guid = [0u8; 16];
                guid[0..4].copy_from_slice(&((idx as u32) + 1).to_le_bytes());
                guid[4..8].copy_from_slice(&0x494D_4D4Fu32.to_le_bytes());
                let summary = PackageSummary {
                    tag: UPK_MAGIC,
                    file_version: 893,
                    licensee_version: 0,
                    total_header_size: 0,
                    folder_name: "None".to_string(),
                    package_flags: *flags,
                    name_count: 0,
                    name_offset: 0,
                    export_count: 0,
                    export_offset: 0,
                    import_count: 0,
                    import_offset: 0,
                    depends_offset: 0,
                    import_export_guids_offset: 0,
                    import_guids_count: 0,
                    export_guids_count: 0,
                    thumbnail_table_offset: 0,
                    guid,
                    generations: vec![GenerationInfo {
                        export_count: 0,
                        name_count: 0,
                        net_object_count: *net_count,
                    }],
                    engine_version: 10897,
                    cooker_version: 393358,
                    compression_flags: 0,
                    compressed_chunks: Vec::new(),
                };
                (*name, summary)
            })
            .collect();

        let manifest = PackageMapManifest::from_summaries(
            summaries.iter().map(|(name, summary)| (*name, summary)),
        )
        .expect("Hermetic PackageMapManifest must never overflow");

        let idx = |net_idx: i32| {
            manifest
                .resolve_global_index("TgGame", net_idx)
                .expect("Hermetic TgGame NetIndex must be in range")
        };
        let archetypes = ActorArchetypeRefs {
            tg_player_controller: idx(NET_INDEX_DEFAULT_TG_PLAYER_CONTROLLER),
            tg_pawn_fernando: idx(NET_INDEX_DEFAULT_TG_PAWN_FERNANDO),
            tg_rep_info_player: idx(NET_INDEX_DEFAULT_TG_REP_INFO_PLAYER),
            tg_rep_info_game: idx(NET_INDEX_DEFAULT_TG_REP_INFO_GAME),
            tg_rep_info_task_force: idx(NET_INDEX_DEFAULT_TG_REP_INFO_TASK_FORCE),
            tg_effect_manager: idx(NET_INDEX_DEFAULT_TG_EFFECT_MANAGER),
            tg_inventory_manager_player: idx(NET_INDEX_DEFAULT_TG_INVENTORY_MANAGER_PLAYER),
            tg_device: idx(NET_INDEX_DEFAULT_TG_DEVICE),
            tg_device_fernando_inhand: idx(NET_INDEX_DEFAULT_TG_DEVICE_FERNANDO_INHAND),
            tg_device_fernando_immortal: idx(NET_INDEX_DEFAULT_TG_DEVICE_FERNANDO_IMMORTAL),
            tg_device_fireball: idx(NET_INDEX_DEFAULT_TG_DEVICE_FIREBALL),
            tg_device_charge_fernando: idx(NET_INDEX_DEFAULT_TG_DEVICE_CHARGE_FERNANDO),
            tg_device_emote: idx(NET_INDEX_DEFAULT_TG_DEVICE_EMOTE),
            tg_device_auto_healing2: idx(NET_INDEX_DEFAULT_TG_DEVICE_AUTO_HEALING2),
            tg_device_shield_fernando: idx(NET_INDEX_DEFAULT_TG_DEVICE_SHIELD_FERNANDO),
            tg_device_spray: idx(NET_INDEX_DEFAULT_TG_DEVICE_SPRAY),
            tg_device_mount: idx(NET_INDEX_DEFAULT_TG_DEVICE_MOUNT),
            tg_deploy_shield_fernando: idx(NET_INDEX_DEFAULT_TG_DEPLOY_SHIELD_FERNANDO),
            tg_rep_info_deployable: idx(NET_INDEX_DEFAULT_TG_REP_INFO_DEPLOYABLE),
            tg_hud: idx(NET_INDEX_CLASS_TG_HUD),
            tg_game_paladins: idx(NET_INDEX_CLASS_TG_GAME_PALADINS),
        };

        let device_fernando_inhand = hermetic_device_fernando_inhand_view();
        let hermetic_device_subclass = |class_name: &str, max_index: u32| {
            let mut v = device_fernando_inhand.clone();
            v.class_name = class_name.to_string();
            v.max_index = max_index;
            v
        };
        let device_mount = hermetic_device_subclass(DEVICE_MOUNT_CLASS, 90)
            .with_fields([
                hermetic_rpc(88, "TgDevice_Mount", "ClientGiveUpMounting", vec![]),
                hermetic_rpc(89, "TgDevice_Mount", "ClientStartMount", vec![]),
            ])
            .expect("Hermetic TgDevice_Mount ClassNetCacheView");

        Self {
            manifest,
            archetypes,
            player_controller: hermetic_player_controller_view(),
            pawn_fernando: hermetic_fernando_view(),
            rep_info_player: hermetic_rep_info_player_view(),
            rep_info_game: hermetic_rep_info_game_view(),
            rep_info_task_force: hermetic_rep_info_task_force_view(),
            effect_manager: hermetic_effect_manager_view(),
            inventory_manager: hermetic_inventory_manager_view(),
            device_fernando_immortal: hermetic_device_subclass(DEVICE_FERNANDO_IMMORTAL_CLASS, 89),
            device_charge_fernando: hermetic_device_subclass(DEVICE_CHARGE_FERNANDO_CLASS, 89),
            device_emote: hermetic_device_subclass(DEVICE_EMOTE_CLASS, 89),
            device_spray: hermetic_device_subclass(DEVICE_SPRAY_CLASS, 90),
            device_mount,
            device_fernando_inhand,
            deploy_shield_fernando: hermetic_deploy_shield_fernando_view(),
            rep_info_deployable: hermetic_rep_info_deployable_view(),
            from_real_upk: false,
        }
    }

    /// Returns the `ClassNetCacheView` for a given `DeviceArchetypeKind`.
    pub fn for_device_archetype(&self, archetype: DeviceArchetypeKind) -> &ClassNetCacheView {
        match archetype {
            DeviceArchetypeKind::FernandoImmortal => &self.device_fernando_immortal,
            DeviceArchetypeKind::ChargeFernando => &self.device_charge_fernando,
            DeviceArchetypeKind::Emote => &self.device_emote,
            DeviceArchetypeKind::Spray => &self.device_spray,
            DeviceArchetypeKind::Mount => &self.device_mount,
            DeviceArchetypeKind::FernandoInhand
            | DeviceArchetypeKind::Fireball
            | DeviceArchetypeKind::AutoHealing2
            | DeviceArchetypeKind::TgDevice
            | DeviceArchetypeKind::ShieldFernando => &self.device_fernando_inhand,
        }
    }

    /// Returns the `ClassNetCacheView` for a supported actor class name.
    pub fn for_class(&self, class_name: &str) -> Option<&ClassNetCacheView> {
        match class_name {
            PLAYER_CONTROLLER_CLASS => Some(&self.player_controller),
            FERNANDO_PAWN_CLASS => Some(&self.pawn_fernando),
            REP_INFO_PLAYER_CLASS => Some(&self.rep_info_player),
            REP_INFO_GAME_CLASS => Some(&self.rep_info_game),
            REP_INFO_TASK_FORCE_CLASS => Some(&self.rep_info_task_force),
            REP_INFO_EFFECT_MANAGER_CLASS => Some(&self.effect_manager),
            INVENTORY_MANAGER_PLAYER_CLASS => Some(&self.inventory_manager),
            DEVICE_FERNANDO_INHAND_CLASS => Some(&self.device_fernando_inhand),
            DEVICE_FERNANDO_IMMORTAL_CLASS => Some(&self.device_fernando_immortal),
            DEVICE_CHARGE_FERNANDO_CLASS => Some(&self.device_charge_fernando),
            DEVICE_EMOTE_CLASS => Some(&self.device_emote),
            DEVICE_SPRAY_CLASS => Some(&self.device_spray),
            DEVICE_MOUNT_CLASS => Some(&self.device_mount),
            DEPLOY_SHIELD_FERNANDO_CLASS => Some(&self.deploy_shield_fernando),
            REP_INFO_DEPLOYABLE_CLASS => Some(&self.rep_info_deployable),
            _ => None,
        }
    }

    /// Returns `(ClassNetCacheView, ActorSpawnLayout)` for the standard Shooting Range channels.
    pub fn for_channel(&self, ch_index: u32) -> Option<(&ClassNetCacheView, ActorSpawnLayout)> {
        let non_pc_layout = ActorSpawnLayout {
            has_location: true,
            has_rotation: false,
            is_player_controller: false,
        };
        match ch_index {
            PLAYER_CONTROLLER_CHANNEL_INDEX => Some((
                &self.player_controller,
                ActorSpawnLayout {
                    has_location: true,
                    has_rotation: false,
                    is_player_controller: true,
                },
            )),
            PLAYER_PAWN_CHANNEL_INDEX | PLAYABLE_PAWN_CHANNEL_INDEX => {
                Some((&self.pawn_fernando, non_pc_layout))
            }
            EFFECT_MANAGER_CHANNEL_INDEX | PLAYABLE_EFFECT_MANAGER_CHANNEL_INDEX => {
                Some((&self.effect_manager, non_pc_layout))
            }
            INVENTORY_MANAGER_CHANNEL_INDEX => Some((&self.inventory_manager, non_pc_layout)),
            ch if is_fernando_device_channel(ch) => {
                let spec = fernando_device_spec_for_channel(ch)?;
                Some((self.for_device_archetype(spec.archetype), non_pc_layout))
            }
            TASK_FORCE_CHANNEL_INDEX | ENEMY_TASK_FORCE_CHANNEL_INDEX => {
                Some((&self.rep_info_task_force, non_pc_layout))
            }
            BOT_PRI_CHANNEL_INDEX | PRI_CHANNEL_INDEX => {
                Some((&self.rep_info_player, non_pc_layout))
            }
            GRI_CHANNEL_INDEX => Some((&self.rep_info_game, non_pc_layout)),
            _ => None,
        }
    }
}
