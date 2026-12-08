// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Flame Lance (`ch=48`), Fireball (`ch=50`), Charge (`ch=51`), cooldown RPC, and delayed regen tests.

use crate::config::SessionConfig;
use crate::replication::writers::{find_rpc_param, rpc_item, rpc_param};
use crate::replication::*;
use crate::world::WorldCollisionScene;
use immortal_entities::presets::jimhas_op_fernando;
use immortal_net::{
    ActorBunch, ActorBunchCodec, ActorSpawnLayout, Bunch, NetValue, ObjectRef, ReplicatedItem,
    RpcParamValue,
};

fn send_device_rpc(
    session: &mut ReplicationSession,
    schemas: &ActorReplicationSchemas,
    world: &WorldCollisionScene,
    ch: u32,
    rpc_name: &str,
    params: Vec<RpcParamValue>,
) -> Vec<Bunch> {
    session
        .process_inbound_actor_bunch(
            ch,
            &ActorBunch {
                open_header: None,
                items: vec![rpc_item(&schemas.device_fernando_inhand, rpc_name, params).unwrap()],
            },
            schemas,
            world,
        )
        .unwrap()
}

fn assert_cooldown_bunch(bunch: &Bunch, schemas: &ActorReplicationSchemas, expected_secs: f32) {
    let dec = ActorBunchCodec::decode_bunch(bunch, &schemas.device_fernando_inhand, None).unwrap();
    assert!(dec.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Rpc { name, params, .. }
            if name == "ClientStartCooldown"
                && matches!(
                    find_rpc_param(params, "fCooldownTime"),
                    Some(NetValue::Float(v)) if (*v - expected_secs).abs() < 1e-4
                )
    )));
}

#[test]
fn test_client_start_cooldown_encodes_exact_40_bits_cap05() {
    let schemas = ActorReplicationSchemas::hermetic();
    let mut session = ReplicationSession::new();

    let b7 = session
        .encode_client_start_cooldown(50, &schemas, 7.0)
        .expect("encode 7.0s cooldown");
    assert_eq!(b7.num_bits, 40);
    assert_eq!(b7.data, vec![0xb0, 0x00, 0x00, 0xe0, 0x40]);

    let b10 = session
        .encode_client_start_cooldown(51, &schemas, 10.0)
        .expect("encode 10.0s cooldown");
    assert_eq!(b10.num_bits, 40);
    assert_eq!(b10.data, vec![0xb0, 0x00, 0x00, 0x20, 0x41]);
}

#[test]
fn test_flight039_opens_all_12_tgdevice_channels_and_routes_abilities() {
    let schemas = ActorReplicationSchemas::hermetic();
    let world = WorldCollisionScene::hermetic();
    let mut session = ReplicationSession::new();
    let bunches = session.open_real_actor_channels(&schemas).unwrap();

    for spec in FERNANDO_DEVICE_SPECS {
        let b = bunches
            .iter()
            .find(|b| b.header.ch_index == spec.ch_index)
            .unwrap_or_else(|| panic!("missing open bunch for ch={}", spec.ch_index));
        assert!(b.header.flags.b_open);
        let decoded = ActorBunchCodec::decode_bunch(
            b,
            schemas.for_device_archetype(spec.archetype),
            Some(ActorSpawnLayout {
                has_location: true,
                has_rotation: false,
                is_player_controller: false,
            }),
        )
        .unwrap_or_else(|e| panic!("decode failed on ch={}: {}", spec.ch_index, e));

        assert!(decoded.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Enum(v), .. }
                if name == "r_eEquippedAt" && *v == spec.equipped_at
        )));
        assert!(decoded.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Property { name, value: NetValue::Int(v), .. }
                if name == "r_nDeviceInstanceId" && *v == spec.device_instance_id
        )));
        assert!(decoded.items.iter().any(|it| matches!(
            it,
            ReplicatedItem::Rpc { name, .. } if name == "ClientInterrupt"
        )));
    }

    let fb_prefire = send_device_rpc(
        &mut session,
        &schemas,
        &world,
        50,
        "ServerStartFire",
        vec![],
    );
    assert!(fb_prefire.is_empty());

    let fb_proj = send_device_rpc(
        &mut session,
        &schemas,
        &world,
        50,
        "ServerProjectileFire",
        vec![],
    );
    assert_eq!(fb_proj[0].num_bits, 40);
    assert_eq!(fb_proj[0].data, vec![0xb0, 0x00, 0x00, 0xe0, 0x40]);

    let fb_ack = send_device_rpc(
        &mut session,
        &schemas,
        &world,
        50,
        "ServerAckProjectileSpawn",
        vec![rpc_param(
            "ClientFireRequestId",
            Some(vec![NetValue::Int(11)]),
        )],
    );
    assert!(fb_ack.is_empty());

    let explode_params = vec![
        rpc_param("ClientFireRequestId", Some(vec![NetValue::Int(11)])),
        rpc_param(
            "Other",
            Some(vec![NetValue::Object(ObjectRef::DynamicChannel(
                PLAYER_PAWN_CHANNEL_INDEX,
            ))]),
        ),
    ];
    let fb_explode = send_device_rpc(
        &mut session,
        &schemas,
        &world,
        50,
        "ServerQueueProjectileExplode",
        explode_params.clone(),
    );
    assert_eq!(fb_explode.len(), 2);
    assert!((session.archway_pawn.health - 4150.0).abs() < 1e-3);

    let fb_dup = send_device_rpc(
        &mut session,
        &schemas,
        &world,
        50,
        "ServerQueueProjectileExplode",
        explode_params,
    );
    assert!(fb_dup.is_empty());

    let chg_replies = send_device_rpc(
        &mut session,
        &schemas,
        &world,
        51,
        "ServerStartFire",
        vec![],
    );
    assert_eq!(chg_replies[0].num_bits, 40);
    assert_eq!(chg_replies[0].data, vec![0xb0, 0x00, 0x00, 0x20, 0x41]);

    let sh_replies = send_device_rpc(
        &mut session,
        &schemas,
        &world,
        55,
        "ServerStartFire",
        vec![],
    );
    assert!(session.shield_barrier.is_some());
    assert!(session.active_shield_channels.is_some());
    assert_eq!(sh_replies.len(), 7);
    assert!(sh_replies[0].header.flags.b_open);

    send_device_rpc(
        &mut session,
        &schemas,
        &world,
        49,
        "ServerStartFire",
        vec![],
    );
    assert!(session.immortal_active);
}

#[test]
fn test_flight041a_archway_damage_charge_and_flame_lance_regen() {
    let schemas = ActorReplicationSchemas::hermetic();
    let world = WorldCollisionScene::hermetic();
    let mut session = ReplicationSession::new();
    session.open_real_actor_channels(&schemas).unwrap();

    // 1. Charge (ch=51) hitting archway Fernando
    let t = session.archway_pawn.location;
    let chg_replies = send_device_rpc(
        &mut session,
        &schemas,
        &world,
        51,
        "ServerStartFire",
        vec![
            rpc_param("StartTraceX", Some(vec![NetValue::Float(t.x - 300.0)])),
            rpc_param("StartTraceY", Some(vec![NetValue::Float(t.y)])),
            rpc_param("StartTraceZ", Some(vec![NetValue::Float(t.z)])),
            rpc_param("EndTraceX", Some(vec![NetValue::Float(t.x + 100.0)])),
            rpc_param("EndTraceY", Some(vec![NetValue::Float(t.y)])),
            rpc_param("EndTraceZ", Some(vec![NetValue::Float(t.z)])),
        ],
    );
    assert_eq!(chg_replies.len(), 3);
    assert!((session.archway_pawn.health - 4400.0).abs() < 1e-3);
    let decoded_ch4 =
        ActorBunchCodec::decode_bunch(&chg_replies[1], &schemas.pawn_fernando, None).unwrap();
    assert!(decoded_ch4.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Int(4400), .. } if name == "Health"
    )));
    assert!(decoded_ch4.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, array_index: 19, value: NetValue::Float(v), .. }
            if name == "r_CurrentPropValues" && (*v - 4400.0).abs() < 1e-3
    )));
    assert_eq!(session.take_pending_control_messages().len(), 1);

    // 2. Flame Lance (ch=48) single decrement (-2) & single impact per ClientFireRequestId
    let trace_params = vec![
        rpc_param("ClientFireRequestId", Some(vec![NetValue::Int(77)])),
        rpc_param(
            "MovementClientLoc",
            Some(vec![NetValue::Vector([t.x - 200.0, t.y, t.z])]),
        ),
        rpc_param("StartTraceX", Some(vec![NetValue::Float(t.x - 200.0)])),
        rpc_param("StartTraceY", Some(vec![NetValue::Float(t.y)])),
        rpc_param("EndTraceX", Some(vec![NetValue::Float(t.x)])),
        rpc_param("EndTraceY", Some(vec![NetValue::Float(t.y)])),
    ];
    let start_fire = rpc_item(
        &schemas.device_fernando_inhand,
        "ServerStartFire",
        trace_params.clone(),
    )
    .unwrap();
    let impact_rpc = rpc_item(
        &schemas.device_fernando_inhand,
        "ServerInstantFireSingleImpact",
        trace_params,
    )
    .unwrap();
    session
        .process_inbound_actor_bunch(
            48,
            &ActorBunch {
                open_header: None,
                items: vec![start_fire, impact_rpc],
            },
            &schemas,
            &world,
        )
        .unwrap();
    assert_eq!(session.flame_lance_ammo, 98);
    assert!((session.archway_pawn.health - 4365.0).abs() < 1e-3);

    // 3. Stop fire & delayed ammo regen after 0.55s + ServerValidateDelayedRegenAmmoTransaction
    send_device_rpc(&mut session, &schemas, &world, 48, "ServerStopFire", vec![]);
    let stop_t = session.flame_lance_stop_time_secs.unwrap();
    let pre_regen = session.tick_combat(stop_t + 0.40, &schemas).unwrap();
    assert!(!pre_regen
        .iter()
        .any(|b| b.header.ch_index == FLAME_LANCE_CHANNEL_INDEX));
    assert_eq!(session.flame_lance_ammo, 98);

    let tx_replies = send_device_rpc(
        &mut session,
        &schemas,
        &world,
        48,
        "ServerValidateDelayedRegenAmmoTransaction",
        vec![
            rpc_param("nTransactionID", Some(vec![NetValue::Int(1)])),
            rpc_param("nAmmoChanged", Some(vec![NetValue::Int(1)])),
            rpc_param(
                "bInitiateNewTransactionForRegen",
                Some(vec![NetValue::Bool(true)]),
            ),
        ],
    );
    assert_eq!(session.flame_lance_ammo, 99);
    assert_eq!(tx_replies.len(), 3);

    let regen_bunches = session.tick_combat(stop_t + 0.65, &schemas).unwrap();
    assert_eq!(regen_bunches.len(), 2);
    assert_eq!(session.flame_lance_ammo, 100);
}

#[test]
fn test_flight041a_delayed_regen_ammo_tx_monotonic_and_mid_fire_guard() {
    let schemas = ActorReplicationSchemas::hermetic();
    let world = WorldCollisionScene::hermetic();
    let mut session = ReplicationSession::new();
    session.open_real_actor_channels(&schemas).unwrap();

    let fire_bunch = |req_id: i32| ActorBunch {
        open_header: None,
        items: vec![rpc_item(
            &schemas.device_fernando_inhand,
            "ServerStartFire",
            vec![rpc_param(
                "ClientFireRequestId",
                Some(vec![NetValue::Int(req_id)]),
            )],
        )
        .unwrap()],
    };
    let stop_bunch = || ActorBunch {
        open_header: None,
        items: vec![rpc_item(&schemas.device_fernando_inhand, "ServerStopFire", vec![]).unwrap()],
    };
    let tx_bunch = |tx_id: i32, changed: i32, init: bool| ActorBunch {
        open_header: None,
        items: vec![rpc_item(
            &schemas.device_fernando_inhand,
            "ServerValidateDelayedRegenAmmoTransaction",
            vec![
                rpc_param("nTransactionID", Some(vec![NetValue::Int(tx_id)])),
                rpc_param("nAmmoChanged", Some(vec![NetValue::Int(changed)])),
                rpc_param(
                    "bInitiateNewTransactionForRegen",
                    Some(vec![NetValue::Bool(init)]),
                ),
            ],
        )
        .unwrap()],
    };

    session
        .process_inbound_actor_bunch(48, &fire_bunch(101), &schemas, &world)
        .unwrap();
    session
        .process_inbound_actor_bunch(48, &fire_bunch(102), &schemas, &world)
        .unwrap();
    assert_eq!(session.flame_lance_ammo, 96);

    session
        .process_inbound_actor_bunch(48, &stop_bunch(), &schemas, &world)
        .unwrap();
    let stop_t1 = session.flame_lance_stop_time_secs.unwrap();
    let full_regen = session.tick_combat(stop_t1 + 0.70, &schemas).unwrap();
    assert_eq!(full_regen.len(), 2);
    assert_eq!(session.flame_lance_ammo, 100);
    assert!(session.flame_lance_stop_time_secs.is_none());

    let late_tx = session
        .process_inbound_actor_bunch(48, &tx_bunch(11, 2, false), &schemas, &world)
        .unwrap();
    assert_eq!(session.flame_lance_ammo, 100);
    assert!(session.flame_lance_stop_time_secs.is_none());
    assert_eq!(session.flame_lance_regen_accum, 0.0);
    assert_eq!(late_tx.len(), 3);
    let late_ammo =
        ActorBunchCodec::decode_bunch(&late_tx[1], &schemas.device_fernando_inhand, None).unwrap();
    assert!(late_ammo.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Int(100), .. } if name == "r_nAmmoClipCount"
    )));

    session
        .process_inbound_actor_bunch(48, &fire_bunch(103), &schemas, &world)
        .unwrap();
    session
        .process_inbound_actor_bunch(48, &fire_bunch(104), &schemas, &world)
        .unwrap();
    session
        .process_inbound_actor_bunch(48, &stop_bunch(), &schemas, &world)
        .unwrap();
    session
        .process_inbound_actor_bunch(48, &fire_bunch(105), &schemas, &world)
        .unwrap();
    assert!(session.flame_lance_firing);
    assert_eq!(session.flame_lance_ammo, 94);

    let mid_fire_tx = session
        .process_inbound_actor_bunch(48, &tx_bunch(12, 4, true), &schemas, &world)
        .unwrap();
    assert_eq!(session.flame_lance_ammo, 94);
    assert_eq!(mid_fire_tx.len(), 1);
    let mid_fire_resp =
        ActorBunchCodec::decode_bunch(&mid_fire_tx[0], &schemas.device_fernando_inhand, None)
            .unwrap();
    assert!(mid_fire_resp.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Rpc { name, params, .. }
            if name == "ClientValidateDelayedRegenAmmoResponse"
                && matches!(find_rpc_param(params, "nTransactionID"), Some(NetValue::Int(12)))
                && matches!(find_rpc_param(params, "nAmmoChanged"), Some(NetValue::Int(0)))
    )));

    session
        .process_inbound_actor_bunch(48, &stop_bunch(), &schemas, &world)
        .unwrap();
    let stop_t2 = session.flame_lance_stop_time_secs.unwrap();
    assert!(session
        .tick_combat(stop_t2 + 0.555, &schemas)
        .unwrap()
        .is_empty());
    assert!(session.flame_lance_regen_accum > 0.0);

    let fill_tx = session
        .process_inbound_actor_bunch(48, &tx_bunch(13, 6, false), &schemas, &world)
        .unwrap();
    assert_eq!(session.flame_lance_ammo, 100);
    assert!(session.flame_lance_stop_time_secs.is_none());
    assert_eq!(session.flame_lance_regen_accum, 0.0);
    assert_eq!(fill_tx.len(), 3);
    let fill_resp =
        ActorBunchCodec::decode_bunch(&fill_tx[0], &schemas.device_fernando_inhand, None).unwrap();
    assert!(fill_resp.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Rpc { name, params, .. }
            if name == "ClientValidateDelayedRegenAmmoResponse"
                && matches!(find_rpc_param(params, "nTransactionID"), Some(NetValue::Int(13)))
                && matches!(find_rpc_param(params, "nAmmoChanged"), Some(NetValue::Int(6)))
    )));
}

#[test]
fn test_jimhas_op_fernando_flame_lance_fireball_charge_overrides() {
    let schemas = ActorReplicationSchemas::hermetic();
    let world = WorldCollisionScene::hermetic();
    let cfg = SessionConfig {
        balance_preset: Some(jimhas_op_fernando::SPEC.slug.to_string()),
        ..Default::default()
    };
    let mut session = ReplicationSession::with_config(&cfg);
    session.open_real_actor_channels(&schemas).unwrap();
    assert_eq!(session.flame_lance_ammo, 500);

    // 1. Fireball: 0.0s cooldown & 3x (1350.0) damage
    let fb_proj = send_device_rpc(
        &mut session,
        &schemas,
        &world,
        50,
        "ServerProjectileFire",
        vec![],
    );
    assert_cooldown_bunch(&fb_proj[0], &schemas, 0.0);
    send_device_rpc(
        &mut session,
        &schemas,
        &world,
        50,
        "ServerQueueProjectileExplode",
        vec![
            rpc_param("ClientFireRequestId", Some(vec![NetValue::Int(1)])),
            rpc_param(
                "Other",
                Some(vec![NetValue::Object(ObjectRef::DynamicChannel(
                    PLAYER_PAWN_CHANNEL_INDEX,
                ))]),
            ),
        ],
    );
    assert!((session.archway_pawn.health - (4600.0 - 1350.0)).abs() < 1e-3);

    // 2. Charge: 0.0s cooldown & 3x (600.0) damage
    let target = session.archway_pawn.location;
    let chg = send_device_rpc(
        &mut session,
        &schemas,
        &world,
        51,
        "ServerStartFire",
        vec![
            rpc_param("StartTraceX", Some(vec![NetValue::Float(target.x - 200.0)])),
            rpc_param("StartTraceY", Some(vec![NetValue::Float(target.y)])),
            rpc_param("StartTraceZ", Some(vec![NetValue::Float(target.z)])),
            rpc_param("EndTraceX", Some(vec![NetValue::Float(target.x + 100.0)])),
            rpc_param("EndTraceY", Some(vec![NetValue::Float(target.y)])),
            rpc_param("EndTraceZ", Some(vec![NetValue::Float(target.z)])),
        ],
    );
    assert_cooldown_bunch(&chg[0], &schemas, 0.0);
    assert!((session.archway_pawn.health - (4600.0 - 1350.0 - 600.0)).abs() < 1e-3);

    // 3. Flame Lance: 3x (105.0) direct damage and 500 ammo pool
    send_device_rpc(
        &mut session,
        &schemas,
        &world,
        48,
        "ServerStartFire",
        vec![
            rpc_param("ClientFireRequestId", Some(vec![NetValue::Int(7)])),
            rpc_param(
                "MovementClientLoc",
                Some(vec![NetValue::Vector([
                    target.x - 200.0,
                    target.y,
                    target.z,
                ])]),
            ),
            rpc_param("StartTraceX", Some(vec![NetValue::Float(target.x - 200.0)])),
            rpc_param("StartTraceY", Some(vec![NetValue::Float(target.y)])),
            rpc_param("EndTraceX", Some(vec![NetValue::Float(target.x)])),
            rpc_param("EndTraceY", Some(vec![NetValue::Float(target.y)])),
        ],
    );
    assert_eq!(session.flame_lance_ammo, 498);
    assert!((session.archway_pawn.health - (4600.0 - 1350.0 - 600.0 - 105.0)).abs() < 1e-3);
}
