// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Local Paladins UPK schema-extraction and parity verification tests (opt-in via `IMMORTAL_UPK_DIR`).

use super::burn_fx_power_tests::{
    verify_flight041j_gri_and_flame_lance_burn, verify_flight041k_gri_and_shield_effect,
    verify_flight041l_power_pool_sync,
};
use super::deployable_close_tests::verify_flight041b_shield_and_immortal_with_schemas;
use super::enum_device_tests::verify_flight041c_device_subclass_schemas;
use super::mount_shop_tests::{
    verify_flight041h_ult_shield_mount_with_schemas, verify_item_shop_and_gri_ult_flags,
};
use super::schema_open_tests::verify_cap04_actor_channel_opens;
use crate::config::detect_default_upk_dir;
use crate::replication::writers::lookup_rep_index;
use crate::replication::*;
use immortal_net::{NetFieldKind, NetPropertyType};

#[test]
#[ignore = "requires local Paladins UPKs via IMMORTAL_UPK_DIR"]
fn test_real_uactor_channel_schemas_from_real_upks_if_present() {
    let upk_dir = detect_default_upk_dir()
        .expect("IMMORTAL_UPK_DIR / local Paladins UPK directory required for ignored test");
    assert!(
        upk_dir.join("TgGame.upk").exists(),
        "TgGame.upk not found in {}",
        upk_dir.display()
    );
    let schemas = ActorReplicationSchemas::from_upk_dir(&upk_dir)
        .expect("from_upk_dir must succeed on real CookedPCConsole");
    assert!(schemas.from_real_upk);
    assert_eq!(schemas.manifest.entries.len(), 9);
    assert_eq!(schemas.player_controller.max_index, 303);
    assert_eq!(schemas.pawn_fernando.max_index, 264);
    assert_eq!(schemas.rep_info_player.max_index, 150);
    assert_eq!(schemas.rep_info_game.max_index, 198);
    assert_eq!(schemas.rep_info_task_force.max_index, 42);
    assert_eq!(schemas.inventory_manager.max_index, 29);
    assert_eq!(schemas.device_fernando_inhand.max_index, 88);
    assert_eq!(schemas.device_fernando_immortal.max_index, 89);
    assert_eq!(schemas.device_charge_fernando.max_index, 89);
    assert_eq!(schemas.device_emote.max_index, 89);
    assert_eq!(schemas.device_spray.max_index, 90);
    assert_eq!(schemas.device_mount.max_index, 90);
    assert_eq!(schemas.deploy_shield_fernando.max_index, 46);
    assert_eq!(schemas.rep_info_deployable.max_index, 45);
    assert_eq!(
        lookup_rep_index(&schemas.device_fernando_inhand, "ClientGivenTo").unwrap(),
        26
    );
    assert_eq!(
        lookup_rep_index(&schemas.device_fernando_inhand, "ServerStopFire").unwrap(),
        27
    );
    assert_eq!(
        lookup_rep_index(&schemas.device_fernando_inhand, "InterruptFiring").unwrap(),
        30
    );
    assert_eq!(
        lookup_rep_index(&schemas.device_fernando_inhand, "InterruptFiringServerOnly").unwrap(),
        31
    );
    assert_eq!(
        lookup_rep_index(&schemas.device_fernando_inhand, "ClientInterrupt").unwrap(),
        33
    );
    assert_eq!(
        lookup_rep_index(
            &schemas.device_fernando_inhand,
            "ServerQueueProjectileExplode"
        )
        .unwrap(),
        38
    );
    assert_eq!(
        lookup_rep_index(&schemas.device_fernando_inhand, "ServerStartFire").unwrap(),
        41
    );
    assert_eq!(
        lookup_rep_index(&schemas.device_fernando_inhand, "ServerForceStopFire").unwrap(),
        42
    );
    assert_eq!(
        lookup_rep_index(
            &schemas.device_fernando_inhand,
            "ClientUpdateResetAmmoRegenCounter"
        )
        .unwrap(),
        47
    );
    assert_eq!(
        lookup_rep_index(
            &schemas.device_fernando_inhand,
            "ClientValidateDelayedRegenAmmoResponse"
        )
        .unwrap(),
        56
    );
    assert_eq!(
        lookup_rep_index(
            &schemas.device_fernando_inhand,
            "ClientSyncAmmoGivenFromServer"
        )
        .unwrap(),
        57
    );
    assert_eq!(
        lookup_rep_index(&schemas.device_fernando_inhand, "OnCanceled").unwrap(),
        63
    );
    assert_eq!(
        lookup_rep_index(&schemas.device_fernando_inhand, "r_Deployable").unwrap(),
        73
    );
    assert_eq!(
        lookup_rep_index(&schemas.device_fernando_inhand, "r_eEquippedAt").unwrap(),
        84
    );
    assert_eq!(
        lookup_rep_index(&schemas.device_fernando_inhand, "r_nDeviceId").unwrap(),
        87
    );
    assert_eq!(
        lookup_rep_index(&schemas.pawn_fernando, "InvManager").unwrap(),
        28
    );
    assert_eq!(
        lookup_rep_index(&schemas.pawn_fernando, "GroundSpeed").unwrap(),
        41
    );
    assert_eq!(
        lookup_rep_index(&schemas.pawn_fernando, "ClientOnCrowdControlBreak").unwrap(),
        63
    );
    assert_eq!(
        lookup_rep_index(&schemas.pawn_fernando, "ClientSetActiveWeapon").unwrap(),
        73
    );
    assert_eq!(
        lookup_rep_index(&schemas.pawn_fernando, "r_bIsCCImmune").unwrap(),
        105
    );
    assert_eq!(
        lookup_rep_index(&schemas.pawn_fernando, "r_ShieldDisplayType").unwrap(),
        263
    );
    assert_eq!(
        lookup_rep_index(&schemas.rep_info_player, "r_nRequiredUltimateCharge").unwrap(),
        66
    );
    assert_eq!(
        lookup_rep_index(&schemas.rep_info_player, "r_nUltimateCharge").unwrap(),
        67
    );
    assert_eq!(
        lookup_rep_index(&schemas.rep_info_player, "r_fUltReadyInSecs").unwrap(),
        68
    );
    assert_eq!(
        lookup_rep_index(&schemas.rep_info_player, "r_bUltimateIsReady").unwrap(),
        109
    );
    assert_eq!(
        lookup_rep_index(&schemas.pawn_fernando, "r_bIsMounted").unwrap(),
        117
    );
    assert_eq!(
        lookup_rep_index(&schemas.device_mount, "ClientGiveUpMounting").unwrap(),
        88
    );
    assert_eq!(
        lookup_rep_index(&schemas.device_mount, "ClientStartMount").unwrap(),
        89
    );
    assert!(matches!(
        schemas.pawn_fernando.get(146).map(|f| &f.kind),
        Some(NetFieldKind::Property {
            prop_type: NetPropertyType::Byte {
                enum_count: Some(5)
            },
            array_dim: 49,
        })
    ));
    assert_eq!(immortal_net::actor_channel::enum_wire_bit_width(5), 2);
    assert_eq!(
        lookup_rep_index(&schemas.rep_info_game, "r_nGlobalLoadoutChangeOverride").unwrap(),
        94
    );
    assert_eq!(
        lookup_rep_index(&schemas.rep_info_game, "r_nGlobalItemPurchaseOverride").unwrap(),
        95
    );
    assert_eq!(
        lookup_rep_index(&schemas.rep_info_game, "r_nMissionTimerStateChange").unwrap(),
        115
    );
    assert_eq!(
        lookup_rep_index(&schemas.rep_info_game, "r_bAllowPlayerMountingAlways").unwrap(),
        131
    );
    assert_eq!(
        lookup_rep_index(&schemas.rep_info_game, "r_bCanSpoolUlt").unwrap(),
        164
    );
    assert_eq!(
        lookup_rep_index(&schemas.rep_info_game, "r_bUltimatesLocked").unwrap(),
        165
    );
    assert_eq!(
        lookup_rep_index(&schemas.rep_info_game, "r_bIntroPlayed").unwrap(),
        167
    );
    assert_eq!(
        lookup_rep_index(&schemas.rep_info_game, "r_eGameTimerState").unwrap(),
        192
    );
    assert_eq!(
        lookup_rep_index(&schemas.rep_info_game, "r_bIsMission").unwrap(),
        181
    );
    assert_eq!(
        lookup_rep_index(&schemas.effect_manager, "r_ManagedEffectList").unwrap(),
        25
    );
    assert_eq!(
        lookup_rep_index(&schemas.player_controller, "ServerPurchaseItem").unwrap(),
        165
    );

    let tg_base = schemas.manifest.get("TgGame").unwrap().object_base;
    assert_eq!(schemas.archetypes.tg_hud, tg_base + 45_835);
    assert_eq!(schemas.archetypes.tg_game_paladins, tg_base + 42_511);
    assert_eq!(schemas.archetypes.tg_rep_info_task_force, tg_base + 54_909);
    assert_eq!(
        schemas.archetypes.tg_inventory_manager_player,
        tg_base + 46_006
    );
    assert_eq!(
        schemas.archetypes.tg_device_fernando_inhand,
        tg_base + 26_696
    );
    assert_eq!(
        schemas.archetypes.tg_deploy_shield_fernando,
        tg_base + 22_046
    );
    assert_eq!(schemas.archetypes.tg_rep_info_deployable, tg_base + 54_174);
    verify_cap04_actor_channel_opens(&schemas);
    verify_flight041b_shield_and_immortal_with_schemas(&schemas);
    verify_flight041c_device_subclass_schemas(&schemas);
    verify_flight041h_ult_shield_mount_with_schemas(&schemas);
    verify_item_shop_and_gri_ult_flags(&schemas);
    verify_flight041j_gri_and_flame_lance_burn(&schemas);
    verify_flight041k_gri_and_shield_effect(&schemas);
    verify_flight041l_power_pool_sync(&schemas);
}
