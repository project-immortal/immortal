// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! `Flight 041b` deployable teardown, idempotency, re-activation (`ch=93..95`),
//! dynamic allocator wrap, and `jimhas-op-fernando` infinite shield / 0.0s cancel checks.

use super::shield_immortal_tests::{
    verify_flight041b_immortal_phase, verify_flight041b_shield_open_phase,
};
use crate::config::SessionConfig;
use crate::replication::writers::{find_rpc_param, rpc_item, rpc_param};
use crate::replication::*;
use crate::world::WorldCollisionScene;
use immortal_entities::presets::jimhas_op_fernando;
use immortal_net::{
    ActorBunch, ActorBunchCodec, ActorSpawnLayout, Bunch, NetValue, ObjectRef, ReplicatedItem,
    Ue3ChannelType,
};

pub(super) fn verify_flight041b_shield_and_immortal_with_schemas(
    schemas: &ActorReplicationSchemas,
) {
    let (mut session, world, _exp) = verify_flight041b_immortal_phase(schemas);
    verify_flight041b_shield_open_phase(schemas, &mut session, &world);

    // Duplicate ServerStartFire while shield is active is an idempotent no-op
    let dup_start = session
        .process_inbound_actor_bunch(
            55,
            &ActorBunch {
                open_header: None,
                items: vec![
                    rpc_item(&schemas.device_fernando_inhand, "ServerStartFire", vec![]).unwrap(),
                ],
            },
            schemas,
            &world,
        )
        .unwrap();
    assert!(dup_start.is_empty());

    // Packed teardown: OnCanceled + InterruptFiringServerOnly -> single idempotent teardown
    let sh_close = session
        .process_inbound_actor_bunch(
            55,
            &ActorBunch {
                open_header: None,
                items: vec![
                    rpc_item(&schemas.device_fernando_inhand, "OnCanceled", vec![]).unwrap(),
                    rpc_item(
                        &schemas.device_fernando_inhand,
                        "InterruptFiringServerOnly",
                        vec![],
                    )
                    .unwrap(),
                ],
            },
            schemas,
            &world,
        )
        .unwrap();
    assert!(session.active_shield_channels.is_none());
    assert!(session.shield_barrier.is_none());
    assert!(session.dynamic_channel_sequences.is_empty());
    assert_eq!(sh_close.len(), 7);

    let dec_ch55_close =
        ActorBunchCodec::decode_bunch(&sh_close[0], &schemas.device_fernando_inhand, None).unwrap();
    assert!(dec_ch55_close.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Rpc { name, params, .. }
            if name == "ClientStartCooldown"
                && find_rpc_param(params, "nMode").is_none()
                && matches!(find_rpc_param(params, "fCooldownTime"), Some(NetValue::Float(v)) if (*v - 0.5).abs() < 1e-4)
    )));
    assert!(dec_ch55_close.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Rpc { name, params, .. }
            if name == "ClientInterrupt"
                && matches!(find_rpc_param(params, "bServerFireFailed"), Some(NetValue::Bool(false)))
    )));
    assert!(dec_ch55_close.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property {
            name,
            value: NetValue::Object(ObjectRef::DynamicChannel(0)),
            ..
        } if name == "r_Deployable"
    )));

    let dec_ch5_close =
        ActorBunchCodec::decode_bunch(&sh_close[1], &schemas.pawn_fernando, None).unwrap();
    assert!(dec_ch5_close.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property {
            name,
            array_index: 16,
            value: NetValue::Enum(RDS_INACTIVE),
            ..
        } if name == "r_ReplicatedDeviceState"
    )));
    assert!(dec_ch5_close.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Int(0), .. }
            if name == "r_ShieldDisplayType"
    )));

    let dec_shield_destroy =
        ActorBunchCodec::decode_bunch(&sh_close[2], &schemas.deploy_shield_fernando, None).unwrap();
    assert!(dec_shield_destroy.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Bool(false), .. }
            if name == "bCollideActors"
    )));
    assert!(dec_shield_destroy.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Int(1), .. }
            if name == "r_nReplicateDestroyIt"
    )));

    // Reliable CLOSE bunches on 90, 91, 92 with wire round-trip verification
    for (idx, (expected_ch, expected_seq)) in [(90, 4), (91, 2), (92, 2)].into_iter().enumerate() {
        let b = &sh_close[3 + idx];
        assert_eq!(b.header.ch_index, expected_ch);
        assert_eq!(b.header.ch_type, Ue3ChannelType::Actor);
        assert!(!b.header.flags.b_open);
        assert!(b.header.flags.b_close);
        assert!(b.header.flags.b_reliable);
        assert_eq!(b.header.ch_sequence, expected_seq);
        assert_eq!(b.num_bits, 0);
        assert!(b.data.is_empty());
        let encoded = b.encode().unwrap();
        assert_eq!(Bunch::decode(&encoded).unwrap(), *b);
    }

    // Subsequent teardown RPCs are idempotent no-ops
    for extra_rpc in ["ServerStopFire", "ServerForceStopFire", "InterruptFiring"] {
        let params = if extra_rpc == "InterruptFiring" {
            vec![rpc_param(
                "bServerFireFailed",
                Some(vec![NetValue::Bool(false)]),
            )]
        } else {
            vec![]
        };
        let noop = session
            .process_inbound_actor_bunch(
                55,
                &ActorBunch {
                    open_header: None,
                    items: vec![
                        rpc_item(&schemas.device_fernando_inhand, extra_rpc, params).unwrap()
                    ],
                },
                schemas,
                &world,
            )
            .unwrap();
        assert!(noop.is_empty(), "{extra_rpc} must be idempotent");
    }

    // Re-activation allocates fresh channels (93, 94, 95) and unique_id = 189
    let sh_open_2 = session
        .process_inbound_actor_bunch(
            55,
            &ActorBunch {
                open_header: None,
                items: vec![
                    rpc_item(&schemas.device_fernando_inhand, "ServerStartFire", vec![]).unwrap(),
                ],
            },
            schemas,
            &world,
        )
        .unwrap();
    assert_eq!(session.active_shield_channels, Some((93, 94, 95)));
    let dec_dri_2 = ActorBunchCodec::decode_bunch(
        &sh_open_2[1],
        &schemas.rep_info_deployable,
        Some(ActorSpawnLayout {
            has_location: true,
            has_rotation: false,
            is_player_controller: false,
        }),
    )
    .unwrap();
    assert!(dec_dri_2.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Int(189), .. }
            if name == "r_nUniqueDeployableId"
    )));
}

#[test]
fn test_flight041b_ultimate_hud_immortal_and_rmb_shield_hermetic() {
    let schemas = ActorReplicationSchemas::hermetic();
    assert_eq!(schemas.deploy_shield_fernando.max_index, 46);
    assert_eq!(schemas.rep_info_deployable.max_index, 45);
    verify_flight041b_shield_and_immortal_with_schemas(&schemas);

    let mut session = ReplicationSession::new();
    session.next_dynamic_channel_index = DYNAMIC_CHANNEL_MAX_EXCL - 1;
    assert_eq!(session.allocate_dynamic_channel(), 899);
    assert_eq!(session.allocate_dynamic_channel(), 90);
    assert_eq!(session.allocate_dynamic_channel(), 91);
}

#[test]
fn test_jimhas_op_fernando_shield_infinite_absorb_and_zero_cancel_cooldown() {
    let schemas = ActorReplicationSchemas::hermetic();
    let world = WorldCollisionScene::hermetic();
    let cfg = SessionConfig {
        balance_preset: Some(jimhas_op_fernando::SPEC.slug.to_string()),
        ..Default::default()
    };
    let mut session = ReplicationSession::with_config(&cfg);
    session.open_real_actor_channels(&schemas).unwrap();

    session
        .process_inbound_actor_bunch(
            SHIELD_DEVICE_CHANNEL_INDEX,
            &ActorBunch {
                open_header: None,
                items: vec![
                    rpc_item(&schemas.device_fernando_inhand, "ServerStartFire", vec![]).unwrap(),
                ],
            },
            &schemas,
            &world,
        )
        .unwrap();

    let barrier = session.shield_barrier.as_mut().unwrap();
    let center = barrier.center;
    let intercept = barrier.intercept_ray(
        [center[0] + barrier.forward[0] * 100.0, center[1], center[2]],
        [-barrier.forward[0], 0.0, 0.0],
        9999.0,
    );
    assert!(intercept.intercepted);
    assert!((intercept.absorbed_damage - 9999.0).abs() < 1e-3);
    assert!((intercept.remaining_shield_hp - 40_000.0).abs() < 1e-3);
    assert!(!intercept.shield_broken);

    let close = session
        .process_inbound_actor_bunch(
            SHIELD_DEVICE_CHANNEL_INDEX,
            &ActorBunch {
                open_header: None,
                items: vec![
                    rpc_item(&schemas.device_fernando_inhand, "OnCanceled", vec![]).unwrap(),
                ],
            },
            &schemas,
            &world,
        )
        .unwrap();
    let dec_cd =
        ActorBunchCodec::decode_bunch(&close[0], &schemas.device_fernando_inhand, None).unwrap();
    assert!(dec_cd.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Rpc { name, params, .. }
            if name == "ClientStartCooldown"
                && matches!(find_rpc_param(params, "fCooldownTime"), Some(NetValue::Float(v)) if v.abs() < 1e-4)
    )));
}
