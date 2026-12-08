// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Hermetic catalog, registry auto-discovery, and `EffectiveKit::resolve` tests.

use immortal_core::{
    ChampionId, DeviceId, ItemId, MapId, PresetKind, QueueId, StatModifiers, Vector3,
};
use immortal_entities::cards::FERNANDO_STARTER_DECK;
use immortal_entities::champions::fernando::{
    FERNANDO_ABILITIES, FERNANDO_CARDS, FERNANDO_DEVICES, FERNANDO_TALENTS,
};
use immortal_entities::maps::shooting_range::is_in_shooting_range_item_shop;
use immortal_entities::{
    champion_by_id, champion_by_legacy_id, champion_by_slug, item_by_id, item_by_slug, map_by_id,
    map_by_slug, preset_by_slug, validate_unique_ids, AbilitySlot, BalancePresetSpec, ChampionSpec,
    EffectiveKit, ItemCategory, ItemSpec, MapSpec, ALL_CHAMPIONS, ALL_ITEMS, ALL_MAPS, ALL_PRESETS,
    DEFAULT_PRESET_SLUG, MAX_COOLDOWN_REDUCTION,
};

#[test]
fn test_validate_unique_ids_and_sorted_registries() {
    validate_unique_ids().expect("compiled entity catalog must have unique IDs and valid refs");

    let champ_slugs: Vec<_> = ALL_CHAMPIONS.iter().map(|c| c.slug).collect();
    assert_eq!(
        champ_slugs,
        ["cassie", "evie", "fernando", "viktor", "ying"]
    );

    let item_slugs: Vec<_> = ALL_ITEMS.iter().map(|i| i.slug).collect();
    assert_eq!(
        item_slugs,
        ["cauterize", "chronos", "haven", "nimble", "wrecker"]
    );

    let map_slugs: Vec<_> = ALL_MAPS.iter().map(|m| m.slug).collect();
    assert_eq!(map_slugs, ["shooting-range"]);

    let preset_slugs: Vec<_> = ALL_PRESETS.iter().map(|p| p.slug).collect();
    assert_eq!(preset_slugs, ["jimhas-op-fernando", "retail-8-1"]);
}

#[test]
fn test_registry_lookups_and_reconciled_ids() {
    let fernando = champion_by_id(ChampionId::FERNANDO).expect("Fernando present");
    assert_eq!(fernando.slug, "fernando");
    assert_eq!(fernando.id.as_u32(), 2071);
    assert_eq!(fernando.legacy_marshal_id, Some(1026));
    assert_eq!(ChampionSpec::by_slug("fernando"), Some(fernando));
    assert_eq!(champion_by_legacy_id(1026), Some(fernando));
    assert_eq!(fernando.devices.len(), 12);
    assert_eq!(fernando.abilities.len(), 5);
    assert_eq!(FERNANDO_STARTER_DECK.deck_id.as_u32(), 16379);

    // Reconciled 1024/1025 swap: Cassie = 1024, Viktor = 1025
    let cassie = champion_by_legacy_id(1024).expect("legacy 1024 is Cassie");
    assert_eq!(cassie.id, ChampionId::CASSIE);
    assert_eq!(cassie.id.as_u32(), 2092);

    let viktor = champion_by_legacy_id(1025).expect("legacy 1025 is Viktor");
    assert_eq!(viktor.id, ChampionId::VIKTOR);
    assert_eq!(viktor.id.as_u32(), 2285);

    assert_eq!(
        champion_by_slug("ying").map(|c| c.id),
        Some(ChampionId::YING)
    );
    assert_eq!(
        champion_by_slug("evie").map(|c| c.id),
        Some(ChampionId::EVIE)
    );

    let chronos = item_by_slug("chronos").expect("Chronos present");
    assert_eq!(chronos.category, ItemCategory::Utility);
    assert!(chronos.is_sandbox_default);
    assert_eq!(ItemSpec::by_id(chronos.id), Some(chronos));
    assert!(item_by_id(ItemId(99999)).is_none());

    let range = map_by_id(MapId::SHOOTING_RANGE).expect("Shooting Range present");
    assert_eq!(map_by_slug("shooting-range"), Some(range));
    assert_eq!(MapSpec::by_slug("shooting-range"), Some(range));
    assert_eq!(range.package_name, "Shootingrange_P");
    assert_eq!(range.default_queue_id, QueueId::SHOOTING_RANGE);
    assert_eq!(range.sublevels.len(), 9);
    assert!(is_in_shooting_range_item_shop([-224.0, 0.0, 259.0]));
    assert!(!is_in_shooting_range_item_shop([-224.0, 192.0, 259.0]));
    assert!(range
        .item_shop_bounds
        .contains(Vector3::new(-224.0, 0.0, 259.0)));
    assert!(!range
        .item_shop_bounds
        .contains(Vector3::new(-224.0, 192.0, 259.0)));

    let archway = range
        .bot_fixtures
        .iter()
        .find(|b| b.name == "Fernando")
        .expect("Archway Fernando fixture present");
    assert_eq!(archway.location, Vector3::new(1890.0, 239.0, 259.0));
    assert_eq!(archway.rotation.yaw, 64512);
    assert_eq!(archway.skin_id, 12203);

    // Ensure all 12 Fernando device channels avoid GRI/PRI/TaskForce channels (57, 61, 70, 80, 81)
    for dev in FERNANDO_DEVICES {
        assert!(!matches!(dev.channel_index, 57 | 61 | 70 | 80 | 81));
    }
    assert_eq!(
        FERNANDO_ABILITIES[0].device_id,
        DeviceId::FERNANDO_FLAME_LANCE
    );
}

#[test]
fn test_effective_kit_retail_vs_op_preset_and_cdr_clamping() {
    let fernando = champion_by_id(ChampionId::FERNANDO).unwrap();
    let retail = preset_by_slug(DEFAULT_PRESET_SLUG).expect("retail-8-1 preset present");
    assert_eq!(retail.kind, PresetKind::RetailBaseline);

    // 1. Retail 8.1 baseline
    let base_kit = EffectiveKit::resolve(fernando, None, &[], &[], Some(retail));
    assert_eq!(base_kit.preset_slug, "retail-8-1");
    assert_eq!(base_kit.max_health, 4600.0);
    assert_eq!(base_kit.ground_speed, 350.0);
    assert_eq!(base_kit.mount_ground_speed, 595.0);
    assert_eq!(base_kit.ammo_capacity, 100);
    assert_eq!(base_kit.shield_health, 4000.0);
    assert!(!base_kit.infinite_shield);
    assert!(!base_kit.zero_cooldowns);

    let fireball = base_kit
        .abilities
        .iter()
        .find(|a| a.slot == AbilitySlot::Ability1)
        .unwrap();
    assert!((fireball.cooldown_secs - 7.0).abs() < 1e-5);
    assert!((fireball.damage - 450.0).abs() < 1e-5);

    // 2. Opt-in OP preset
    let op = BalancePresetSpec::by_slug("jimhas-op-fernando").expect("jimhas-op-fernando present");
    assert_eq!(op.kind, PresetKind::SandboxOverpowered);
    let op_kit = EffectiveKit::resolve(fernando, None, &[], &[], Some(op));
    assert_eq!(op_kit.preset_slug, "jimhas-op-fernando");
    assert_eq!(op_kit.max_health, 10000.0);
    assert!((op_kit.ground_speed - 525.0).abs() < 1e-4);
    assert_eq!(op_kit.ammo_capacity, 500);
    assert_eq!(op_kit.shield_health, 40000.0);
    assert!(op_kit.infinite_shield);
    assert!(op_kit.zero_cooldowns);
    let op_fireball = op_kit
        .abilities
        .iter()
        .find(|a| a.slot == AbilitySlot::Ability1)
        .unwrap();
    assert_eq!(op_fireball.cooldown_secs, 0.0);
    assert!((op_fireball.damage - 1350.0).abs() < 1e-4);

    // 3. Item + card + talent composition & CDR clamping
    let chronos = item_by_slug("chronos").unwrap();
    let haven = item_by_slug("haven").unwrap();
    let nimble = item_by_slug("nimble").unwrap();
    let card = &FERNANDO_CARDS[0];
    let talent = &FERNANDO_TALENTS[0];
    let stacked = EffectiveKit::resolve(
        fernando,
        Some(talent),
        &[(card, 5)],
        &[(chronos, 3), (haven, 3), (nimble, 3)],
        None,
    );
    assert!((stacked.max_health - ((4600.0 + 750.0) * 1.15)).abs() < 1e-3);
    assert!((stacked.ground_speed - (350.0 * 1.21)).abs() < 1e-3);
    assert!((stacked.effective_cdr - 0.30).abs() < 1e-5);
    let stacked_charge = stacked
        .abilities
        .iter()
        .find(|a| a.slot == AbilitySlot::Movement)
        .unwrap();
    assert!((stacked_charge.cooldown_secs - 7.0).abs() < 1e-4);

    // Extreme CDR (> 75%) clamps at MAX_COOLDOWN_REDUCTION
    let extreme_preset = BalancePresetSpec {
        slug: "extreme-cdr-test",
        name: "Extreme CDR",
        kind: PresetKind::Custom,
        modifiers: StatModifiers {
            cooldown_reduction: 0.95,
            ..StatModifiers::identity()
        },
        description: "Verifies CDR cap clamping",
    };
    let clamped =
        EffectiveKit::resolve(fernando, None, &[], &[(chronos, 3)], Some(&extreme_preset));
    assert!((clamped.effective_cdr - MAX_COOLDOWN_REDUCTION).abs() < 1e-5);
    let clamped_charge = clamped
        .abilities
        .iter()
        .find(|a| a.slot == AbilitySlot::Movement)
        .unwrap();
    assert!((clamped_charge.cooldown_secs - 2.5).abs() < 1e-4);

    // Negative multipliers clamp cleanly to 0.0
    let negative_preset = BalancePresetSpec {
        slug: "negative-mult-test",
        name: "Negative Mult",
        kind: PresetKind::Custom,
        modifiers: StatModifiers {
            damage_mult: -2.0,
            burn_damage_mult: -1.0,
            ult_charge_rate_mult: -0.5,
            ..StatModifiers::identity()
        },
        description: "Verifies negative multiplier clamping",
    };
    let non_neg = EffectiveKit::resolve(fernando, None, &[], &[], Some(&negative_preset));
    assert_eq!(non_neg.damage_mult, 0.0);
    assert_eq!(non_neg.burn_damage_mult, 0.0);
    assert_eq!(non_neg.ult_charge_rate_mult, 0.0);
    assert!(non_neg.abilities.iter().all(|a| a.damage == 0.0));

    // Cross-champion talent/card guard + zero base_shield_hp on non-barrier champions
    let viktor = champion_by_id(ChampionId::VIKTOR).unwrap();
    let viktor_kit = EffectiveKit::resolve(viktor, Some(talent), &[(card, 5)], &[], None);
    assert_eq!(viktor_kit.max_health, 2200.0);
    assert_eq!(viktor_kit.shield_health, 0.0);
}
