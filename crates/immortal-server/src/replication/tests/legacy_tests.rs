// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Legacy synthetic replication roundtrip, sequence wrap, and physics/combat hook tests.

use crate::replication::*;
use immortal_core::{ChampionId, Vector3};
use immortal_net::{
    ActorBunchCodec, FBitReader, FBitWriter, NetValue, ReplicatedItem, Ue3ChannelType,
    ACTOR_CHANNEL_INDEX, MAX_CHSEQUENCE,
};

#[test]
fn test_fernando_spawn_constants() {
    assert_eq!(FERNANDO_CHAMPION_ID, 1026);
    assert_eq!(FERNANDO_PAWN_CLASS, "TgPawn_Fernando");
    assert_eq!(FERNANDO_SPAWN_X, 0.0);
    assert_eq!(FERNANDO_SPAWN_Y, 0.0);
    assert_eq!(FERNANDO_SPAWN_Z, 100.0);
    assert_eq!(FERNANDO_BASE_HEALTH, 4600.0);
    assert_eq!(DEVICE_FERNANDO_FLAME_LANCE, 10774);
    assert_eq!(FERNANDO_DEFAULT_TEAM, 0);
    assert_eq!(DEVICE_FERNANDO_INHAND, "TgDevice_FernandoInhand_0");
}

#[test]
fn test_evie_bot_constants() {
    assert_eq!(EVIE_CHAMPION_ID, 1030);
    assert_eq!(EVIE_PAWN_CLASS, "TgPawn_Evie");
    assert_eq!(EVIE_BOT_CLASS, "TgBot_Evie");
    assert_eq!(EVIE_BASE_HEALTH, 1800.0);
    assert_eq!(EVIE_DEFAULT_TEAM, 1);
    assert_eq!(BOT_EVIE_NAME, "TgBot_Evie_0");
    assert_eq!(PAWN_EVIE_NAME, "TgPawn_Evie_0");
}

#[test]
fn test_open_channel_3_bunch() {
    let mut session = ReplicationSession::new();
    assert!(!session.channel_opened);

    let bunch = session.open_channel_3();
    assert!(session.channel_opened);
    assert_eq!(bunch.header.ch_index, ACTOR_CHANNEL_INDEX);
    assert_eq!(bunch.header.ch_index, 3);
    assert_eq!(bunch.header.ch_sequence, 1);
    assert!(bunch.header.flags.b_open);
    assert!(bunch.header.flags.b_reliable);
    assert_eq!(bunch.header.ch_type, Ue3ChannelType::Actor);

    let parsed = ReplicationPayload::decode(&bunch.data).unwrap();
    match parsed {
        ReplicationPayload::OpenChannel {
            actor_id,
            channel_index,
        } => {
            assert_eq!(actor_id, 10);
            assert_eq!(channel_index, ACTOR_CHANNEL_INDEX);
        }
        other => panic!("Expected OpenChannel, got {:?}", other),
    }
}

#[test]
fn test_possess_player_controller_bunch() {
    let mut session = ReplicationSession::new();
    let _ = session.open_channel_3();
    let possess_bunch = session.possess_player_controller();

    assert!(session.player_possessed);
    assert_eq!(possess_bunch.header.ch_index, ACTOR_CHANNEL_INDEX);
    assert_eq!(possess_bunch.header.ch_sequence, 2);
    assert!(!possess_bunch.header.flags.b_open);
    assert!(possess_bunch.header.flags.b_reliable);

    let parsed = ReplicationPayload::decode(&possess_bunch.data).unwrap();
    match parsed {
        ReplicationPayload::PossessPlayer {
            actor_id,
            controller_name,
            local_player_name,
        } => {
            assert_eq!(actor_id, 10);
            assert_eq!(controller_name, "TgPlayerController_1");
            assert_eq!(local_player_name, "TgLocalPlayer_0");
        }
        other => panic!("Expected PossessPlayer, got {:?}", other),
    }
}

#[test]
fn test_spawn_fernando_and_weapon_bunch() {
    let mut session = ReplicationSession::new();
    let _ = session.open_channel_3();
    let spawn_bunch = session.spawn_fernando();
    let weapon_bunch = session.spawn_fernando_weapon();

    assert!(session.pawn_spawned);
    assert!(session.weapon_spawned);
    assert_eq!(spawn_bunch.header.ch_index, ACTOR_CHANNEL_INDEX);
    assert_eq!(weapon_bunch.header.ch_index, ACTOR_CHANNEL_INDEX);

    let spawn_parsed = ReplicationPayload::decode(&spawn_bunch.data).unwrap();
    match spawn_parsed {
        ReplicationPayload::SpawnActor {
            actor_id,
            champion_id,
            weapon_device_id,
            team,
            class_name,
            location,
            health,
            ..
        } => {
            assert_eq!(actor_id, 100);
            assert_eq!(champion_id, ChampionId::Fernando);
            assert_eq!(weapon_device_id, 10774);
            assert_eq!(team, 0);
            assert_eq!(class_name, "TgPawn_Fernando");
            assert_eq!(location.x, 0.0);
            assert_eq!(location.y, 0.0);
            assert_eq!(location.z, 100.0);
            assert_eq!(health, 4600.0);
        }
        other => panic!("Expected SpawnActor, got {:?}", other),
    }

    let weapon_parsed = ReplicationPayload::decode(&weapon_bunch.data).unwrap();
    match weapon_parsed {
        ReplicationPayload::SpawnDevice {
            device_id,
            device_name,
            owner_pawn_id,
        } => {
            assert_eq!(device_id, 10774);
            assert_eq!(device_name, "TgDevice_FernandoInhand_0");
            assert_eq!(owner_pawn_id, 100);
        }
        other => panic!("Expected SpawnDevice, got {:?}", other),
    }
}

#[test]
fn test_spawn_bot_opponent_bunch() {
    let mut session = ReplicationSession::new();
    let bot_bunch = session.spawn_bot_opponent();

    assert!(session.bot_spawned);
    assert_eq!(bot_bunch.header.ch_index, 4);
    assert!(bot_bunch.header.flags.b_open);
    assert!(bot_bunch.header.flags.b_reliable);
    assert_eq!(bot_bunch.header.ch_type, Ue3ChannelType::Actor);

    let parsed = ReplicationPayload::decode(&bot_bunch.data).unwrap();
    match parsed {
        ReplicationPayload::SpawnBot {
            bot_id,
            bot_name,
            pawn_name,
            champion_id,
            team,
            location,
            health,
        } => {
            assert_eq!(bot_id, 200);
            assert_eq!(bot_name, "TgBot_Evie_0");
            assert_eq!(pawn_name, "TgPawn_Evie_0");
            assert_eq!(champion_id, ChampionId::Evie);
            assert_eq!(team, 1);
            assert_eq!(location.x, 500.0);
            assert_eq!(health, 1800.0);
        }
        other => panic!("Expected SpawnBot, got {:?}", other),
    }

    let bot_bunch_2 = session.spawn_bot_opponent();
    assert_eq!(bot_bunch_2.header.ch_index, 4);
    assert!(!bot_bunch_2.header.flags.b_open);
    assert_eq!(bot_bunch_2.header.ch_sequence, 2);
}

#[test]
fn test_initial_replication_bunches_sequence() {
    let mut session = ReplicationSession::new();
    let bunches = session.initial_replication_bunches();
    assert_eq!(bunches.len(), 6);

    assert_eq!(bunches[0].header.ch_index, 3);
    assert!(bunches[0].header.flags.b_open);
    assert_eq!(bunches[0].header.ch_sequence, 1);

    assert_eq!(bunches[1].header.ch_index, 3);
    assert_eq!(bunches[1].header.ch_sequence, 2);

    assert_eq!(bunches[2].header.ch_index, 3);
    assert_eq!(bunches[2].header.ch_sequence, 3);

    assert_eq!(bunches[3].header.ch_index, 3);
    assert_eq!(bunches[3].header.ch_sequence, 4);

    assert_eq!(bunches[4].header.ch_index, 4);
    assert!(bunches[4].header.flags.b_open);

    assert_eq!(bunches[5].header.ch_index, 3);
    assert_eq!(bunches[5].header.ch_sequence, 5);
}

#[test]
fn test_bitwriter_fbitwriter_roundtrip() {
    let payload = ReplicationPayload::PossessPlayer {
        actor_id: 10,
        controller_name: "TgPlayerController_1".to_string(),
        local_player_name: "TgLocalPlayer_0".to_string(),
    };

    let mut writer = FBitWriter::with_capacity_bits(128);
    payload.encode_bits(&mut writer).unwrap();
    let bytes = writer.into_bytes();

    let mut reader = FBitReader::new(&bytes, bytes.len() * 8).unwrap();
    let decoded = ReplicationPayload::decode_bits(&mut reader).unwrap();
    assert_eq!(decoded, payload);
}

#[test]
fn test_movement_delta_streaming() {
    let mut session = ReplicationSession::new();
    let _ = session.open_channel_2();
    let _ = session.spawn_fernando();

    let move_bunch = session.apply_movement_delta(50.0, 20.0, 0.0, None);
    assert_eq!(session.pawn.location.x, 50.0);
    assert_eq!(session.pawn.location.y, 20.0);
    assert_eq!(session.pawn.location.z, 100.0);

    let parsed = ReplicationPayload::decode(&move_bunch.data).unwrap();
    match parsed {
        ReplicationPayload::UpdateTransform { location, .. } => {
            assert_eq!(location.x, 50.0);
            assert_eq!(location.y, 20.0);
            assert_eq!(location.z, 100.0);
        }
        other => panic!("Expected UpdateTransform, got {:?}", other),
    }
}

#[test]
fn test_actor_sequence_wraps_mod_max_chsequence() {
    let mut session = ReplicationSession::new();
    session.actor_sequence = MAX_CHSEQUENCE - 1;

    let b_last = session.stream_baseline_delta(0.016);
    assert_eq!(b_last.header.ch_sequence, MAX_CHSEQUENCE - 1);
    assert_eq!(session.actor_sequence, 0);

    let b_wrap = session.stream_baseline_delta(0.016);
    assert_eq!(b_wrap.header.ch_sequence, 0);
    assert_eq!(session.actor_sequence, 1);

    let b_next = session.stream_baseline_delta(0.016);
    assert_eq!(b_next.header.ch_sequence, 1);
    assert_eq!(session.actor_sequence, 2);
}

#[test]
fn test_physics_and_combat_replication_hooks() {
    let schemas = ActorReplicationSchemas::hermetic();
    let mut session = ReplicationSession::new();
    session.pawn.velocity = Vector3::new(300.0, 0.0, -200.0);

    let move_bunch = session
        .step_physics_movement(&schemas, [0.0, 0.0, 1.0], true, 0.5)
        .unwrap();
    let decoded_move =
        ActorBunchCodec::decode_bunch(&move_bunch, &schemas.pawn_fernando, None).unwrap();
    assert!(decoded_move.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Vector(v), .. }
            if name == "Location" && (v[0] - 150.0).abs() < 1.0 && (v[2] - 100.0).abs() < 1.0
    )));

    let hit = session.evaluate_pawn_hit([-200.0, 0.0, 260.0], [1.0, 0.0, 0.0], 160.0);
    assert!(hit.struck);
    assert!(hit.is_headshot);

    // Immortal aura clamps Fernando's health at IMMORTAL_MIN_HEALTH_FLOOR (1500)
    let (_dmg, hp_bunch) = session
        .apply_combat_damage(&schemas, 10_000.0, true)
        .unwrap();
    let decoded_hp =
        ActorBunchCodec::decode_bunch(&hp_bunch, &schemas.pawn_fernando, None).unwrap();
    assert!(decoded_hp.items.iter().any(|it| matches!(
        it,
        ReplicatedItem::Property { name, value: NetValue::Int(1500), .. } if name == "Health"
    )));
}
