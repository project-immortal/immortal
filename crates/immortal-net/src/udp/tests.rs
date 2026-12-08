// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Unit tests for UE3 packets, bunches, and Channel 0 control messages.

use super::*;
use crate::bitstream::strip_stop_bit;
use crate::NetError;

const SYNTHETIC_PREFIX: [u8; 6] = [0x00, 0x0C, 0xCE, 0x31, 0xC6, 0xF6];

#[test]
fn test_flight034_packets_0_1_2_bit_exact_roundtrip() {
    let pkt0: &[u8] = &[
        0x00, 0x0C, 0xCE, 0x31, 0xC6, 0xF6, 0x00, 0x80, 0x05, 0x40, 0x00, 0x41, 0x01, 0x1A, 0x40,
        0x00, 0x00, 0x00, 0x01,
    ];
    let d0 = Ue3Packet::decode(pkt0).expect("decode Flight 034 pkt0");
    assert_eq!(d0.pcom_prefix, SYNTHETIC_PREFIX);
    assert_eq!(d0.packet_id, 0);
    assert!(d0.acks.is_empty());
    assert_eq!(d0.bunches.len(), 1);
    let b0 = &d0.bunches[0];
    assert!(b0.header.flags.b_open);
    assert!(!b0.header.flags.b_close);
    assert!(b0.header.flags.b_reliable);
    assert_eq!(b0.header.ch_index, CONTROL_CHANNEL_INDEX);
    assert_eq!(b0.header.ch_sequence, 1);
    assert_eq!(b0.header.ch_type, Ue3ChannelType::Control);
    assert_eq!(b0.num_bits, 40);
    let msgs0 = ControlMessage::decode_all(&b0.data, b0.num_bits).unwrap();
    assert_eq!(
        msgs0,
        vec![ControlMessage::HandshakeStart {
            platform_flag: 0x40
        }]
    );
    assert_eq!(d0.encode().unwrap(), pkt0);

    let pkt1: &[u8] = &[
        0x00, 0x0C, 0xCE, 0x31, 0xC6, 0xF6, 0x01, 0xC0, 0x00, 0xA0, 0x00, 0x70, 0x00, 0xD0, 0x00,
        0x10, 0x20, 0x00, 0x20,
    ];
    let d1 = Ue3Packet::decode(pkt1).expect("decode Flight 034 pkt1");
    assert_eq!(d1.packet_id, 1);
    assert_eq!(d1.acks, vec![1, 2, 3]);
    assert_eq!(d1.bunches.len(), 1);
    let b1 = &d1.bunches[0];
    assert!(!b1.header.flags.b_open);
    assert!(b1.header.flags.b_close);
    assert!(b1.header.flags.b_reliable);
    assert_eq!(b1.header.ch_index, CONTROL_CHANNEL_INDEX);
    assert_eq!(b1.header.ch_sequence, 2);
    assert_eq!(b1.header.ch_type, Ue3ChannelType::Control);
    assert_eq!(b1.num_bits, 0);
    assert!(ControlMessage::decode_all(&b1.data, b1.num_bits)
        .unwrap()
        .is_empty());
    assert_eq!(d1.encode().unwrap(), pkt1);

    let pkt2: &[u8] = &[
        0x00, 0x0C, 0xCE, 0x31, 0xC6, 0xF6, 0x02, 0xC0, 0x00, 0xA0, 0x00, 0x70, 0x00, 0x48, 0x00,
        0x2C, 0x00, 0x02,
    ];
    let d2 = Ue3Packet::decode(pkt2).expect("decode Flight 034 pkt2");
    assert_eq!(d2.packet_id, 2);
    assert_eq!(d2.acks, vec![1, 2, 3, 4, 5]);
    assert!(d2.bunches.is_empty());
    assert_eq!(d2.encode().unwrap(), pkt2);
}

#[test]
fn test_variable_width_length_lt_512_welcome_and_ge_512_login() {
    let welcome = ControlMessage::Welcome {
        level_name: DEFAULT_SHOOTING_RANGE_LEVEL.to_string(),
        game_name: DEFAULT_GAME_CLASS.to_string(),
    };
    let welcome_bytes = welcome.encode();
    assert_eq!(welcome_bytes.len() * 8, 496);
    let mut w_pkt = Ue3Packet::new(SYNTHETIC_PREFIX, 4);
    w_pkt.acks.push(4);
    w_pkt.bunches.push(Bunch::control(5, welcome_bytes));
    let wire_w = w_pkt.encode().unwrap();
    let bits_w = strip_stop_bit(&wire_w[PCOM_PREFIX_LEN..]).unwrap();
    assert_eq!(bits_w, 14 + 15 + 40 + 496);
    let dec_w = Ue3Packet::decode(&wire_w).unwrap();
    assert_eq!(dec_w, w_pkt);
    assert_eq!(
        ControlMessage::decode_all(&dec_w.bunches[0].data, dec_w.bunches[0].num_bits).unwrap(),
        vec![welcome]
    );

    let login = ControlMessage::Login {
        client_response: "0".to_string(),
        url: "Shootingrange_P?Name=Player?Team=0?game=TgGame.TgGame_Paladins_ShootingRange?GameState=OGS_NoSession?GameMode=0".to_string(),
        unique_id: 8_302_401,
        portal_id: 0x0186_0000_8246_2A8F,
    };
    let login_bytes = login.encode();
    let login_bits = login_bytes.len() * 8;
    assert!(login_bits >= 512, "Expected >=512 bits, got {}", login_bits);
    let mut l_pkt = Ue3Packet::new(SYNTHETIC_PREFIX, 5);
    l_pkt.bunches.push(Bunch::control(6, login_bytes));
    let wire_l = l_pkt.encode().unwrap();
    let bits_l = strip_stop_bit(&wire_l[PCOM_PREFIX_LEN..]).unwrap();
    assert_eq!(bits_l, 14 + 39 + login_bits);
    let dec_l = Ue3Packet::decode(&wire_l).unwrap();
    assert_eq!(dec_l, l_pkt);
    assert_eq!(
        ControlMessage::decode_all(&dec_l.bunches[0].data, dec_l.bunches[0].num_bits).unwrap(),
        vec![login]
    );
}

#[test]
fn test_exudp_3968_bit_roundtrip_and_multi_bunch_packet() {
    let netspeed = ControlMessage::NetSpeed { rate: 24000 };
    let login = ControlMessage::Login {
        client_response: "0".to_string(),
        url: "Shootingrange_P?Name=Player?Team=0".to_string(),
        unique_id: 42,
        portal_id: 99,
    };

    let mut pkt = Ue3Packet::new(SYNTHETIC_PREFIX, 4);
    pkt.acks.push(3);
    pkt.bunches.push(Bunch::control(5, netspeed.encode()));
    pkt.bunches.push(Bunch::control(6, login.encode()));

    let wire_std = pkt.encode().unwrap();
    let dec_std = Ue3Packet::decode(&wire_std).unwrap();
    assert_eq!(dec_std, pkt);
    assert_eq!(dec_std.bunches.len(), 2);

    let wire_ex = pkt.encode_with_max_bits(EXUDP_MAX_PACKET_BITS).unwrap();
    let dec_ex = Ue3Packet::decode_with_max_bits(&wire_ex, EXUDP_MAX_PACKET_BITS).unwrap();
    assert_eq!(dec_ex, pkt);
}

#[test]
fn test_bunch_standalone_and_cpack_udp_roundtrip() {
    let ctrl = Bunch::control(1, ControlMessage::NetSpeed { rate: 24000 }.encode());
    assert!(!ctrl.header.flags.b_open);
    assert!(ctrl.header.flags.b_reliable);
    let enc = ctrl.encode().unwrap();
    let dec = Bunch::decode(&enc).unwrap();
    assert_eq!(dec, ctrl);

    let actor = Bunch::actor(1, true, vec![0xDE, 0xAD, 0xBE, 0xEF]);
    assert_eq!(actor.header.ch_index, ACTOR_CHANNEL_INDEX);
    assert_eq!(actor.header.ch_type, Ue3ChannelType::Actor);
    let udp_framed = actor.encode_cpack_udp().unwrap();
    assert_eq!(udp_framed[0], CPACK_OP_BUNCH);
    let dec_actor = Bunch::decode_cpack_udp(&udp_framed).unwrap();
    assert_eq!(dec_actor, actor);
}

#[test]
fn test_nmt_map_loaded_roundtrip() {
    let msg = ControlMessage::MapLoaded;
    assert_eq!(msg.opcode(), NMT_MAP_LOADED);
    let encoded = msg.encode();
    assert_eq!(encoded, vec![NMT_MAP_LOADED]);

    let decoded = ControlMessage::decode(&encoded).expect("decode MapLoaded");
    assert_eq!(decoded, ControlMessage::MapLoaded);
    assert_eq!(decoded.opcode(), NMT_MAP_LOADED);

    let msgs = ControlMessage::decode_all(&encoded, encoded.len() * 8).expect("decode_all");
    assert_eq!(msgs, vec![ControlMessage::MapLoaded]);
}

#[test]
fn test_dedicated_10byte_prefix_packet_roundtrip() {
    let dedicated_prefix: [u8; 10] = [0x01, 0x00, 0x00, 0x00, 0x12, 0x34, 0x56, 0x78, 0x00, 0x01];
    let mut pkt = Ue3Packet::new_with_prefix(PcomPrefix::from(dedicated_prefix), 42);
    pkt.acks.push(10);
    pkt.bunches
        .push(Bunch::control(1, ControlMessage::MapLoaded.encode()));

    let encoded = pkt.encode().expect("encode dedicated packet");
    assert!(encoded.len() >= 11);
    assert_eq!(&encoded[..10], &dedicated_prefix);

    let decoded = Ue3Packet::decode(&encoded).expect("decode dedicated packet");
    assert_eq!(decoded.pcom_prefix, PcomPrefix::from(dedicated_prefix));
    assert_eq!(decoded.pcom_prefix.len(), 10);
    assert_eq!(decoded.pcom_prefix.to_bytes().as_slice(), &dedicated_prefix);
    assert_eq!(decoded.packet_id, 42);
    assert_eq!(decoded.acks, vec![10]);
    assert_eq!(decoded.bunches.len(), 1);

    let msgs = ControlMessage::decode_all(&decoded.bunches[0].data, decoded.bunches[0].num_bits)
        .expect("decode control messages from bunch");
    assert_eq!(msgs, vec![ControlMessage::MapLoaded]);
    assert_eq!(decoded.encode().unwrap(), encoded);
}

#[test]
fn test_dedicated_10byte_prefix_unsequenced_0010_rejection() {
    let unseq_wire: [u8; 10] = [0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x10];
    let err = Ue3Packet::decode(&unseq_wire).unwrap_err();
    match err {
        NetError::UnsequencedControlFrame {
            magic,
            subflags,
            len,
        } => {
            assert_eq!(magic, [0x01, 0x00, 0x00, 0x00]);
            assert_eq!(subflags, 0x0010);
            assert_eq!(len, 10);
        }
        other => panic!("Expected UnsequencedControlFrame, got {:?}", other),
    }
}

#[test]
fn test_dedicated_1440b_mtu_roundtrip() {
    let dedicated_prefix: [u8; 10] = [0x01, 0x00, 0x00, 0x00, 0x2A, 0x00, 0x00, 0x00, 0x00, 0x01];
    let mut pkt = Ue3Packet::new_with_prefix(PcomPrefix::from(dedicated_prefix), 1337);
    pkt.acks.push(99);

    let large_payload = vec![0xA5; 1200];
    pkt.bunches
        .push(Bunch::actor(5, false, large_payload.clone()));

    let encoded = pkt
        .encode_with_max_bits(MAX_ALLOWED_PACKET_BITS)
        .expect("encode large dedicated packet");
    assert!(encoded.len() > 1200);
    assert_eq!(&encoded[..10], &dedicated_prefix);

    let err_default = Ue3Packet::decode(&encoded).unwrap_err();
    match err_default {
        NetError::PayloadTooLarge { length, max } => {
            assert!(length > max);
            assert_eq!(max, DEFAULT_MAX_PACKET_BITS / 8);
        }
        other => panic!("Expected PayloadTooLarge, got {:?}", other),
    }

    let decoded = Ue3Packet::decode_with_max_bits(&encoded, MAX_ALLOWED_PACKET_BITS)
        .expect("decode large dedicated packet with 11520 bits");
    assert_eq!(decoded.pcom_prefix, PcomPrefix::from(dedicated_prefix));
    assert_eq!(decoded.packet_id, 1337);
    assert_eq!(decoded.acks, vec![99]);
    assert_eq!(decoded.bunches.len(), 1);
    assert_eq!(decoded.bunches[0].data, large_payload);
    assert_eq!(
        decoded
            .encode_with_max_bits(MAX_ALLOWED_PACKET_BITS)
            .unwrap(),
        encoded
    );
}

#[test]
fn test_dedicated_sequenced_seq1_session_token_and_seq2_roundtrip() {
    let token = [0x78, 0x7E, 0x10, 0x7B, 0x9A, 0x8F];
    let mut pkt_seq1 =
        Ue3Packet::new_with_prefix(PcomPrefix::dedicated_sequenced(1, Some(token)), 100);
    pkt_seq1
        .bunches
        .push(Bunch::control(1, ControlMessage::MapLoaded.encode()));

    let enc_seq1 = pkt_seq1
        .encode_with_max_bits(EXUDP_MAX_PACKET_BITS)
        .expect("encode seq1");
    assert_eq!(
        &enc_seq1[..10],
        &[0x01, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x01]
    );
    assert_eq!(&enc_seq1[10..16], &token);

    let dec_seq1 =
        Ue3Packet::decode_with_max_bits(&enc_seq1, EXUDP_MAX_PACKET_BITS).expect("decode seq1");
    assert_eq!(
        dec_seq1.pcom_prefix,
        PcomPrefix::dedicated_sequenced(1, Some(token))
    );
    assert_eq!(dec_seq1.pcom_prefix.session_token(), Some(&token));
    assert_eq!(dec_seq1.pcom_prefix.sequence(), Some(1));
    assert_eq!(dec_seq1.packet_id, 100);
    assert_eq!(dec_seq1.bunches.len(), 1);
    assert_eq!(
        dec_seq1.encode_pcom(EXUDP_MAX_PACKET_BITS).unwrap(),
        enc_seq1
    );

    let mut pkt_seq2 = Ue3Packet::new_with_prefix(PcomPrefix::dedicated_sequenced(2, None), 101);
    pkt_seq2.acks.push(100);
    pkt_seq2
        .bunches
        .push(Bunch::control(2, ControlMessage::Join.encode()));

    let enc_seq2 = pkt_seq2
        .encode_with_max_bits(EXUDP_MAX_PACKET_BITS)
        .expect("encode seq2");
    assert_eq!(
        &enc_seq2[..10],
        &[0x01, 0x00, 0x00, 0x00, 0x02, 0x00, 0x00, 0x00, 0x00, 0x01]
    );

    let dec_seq2 =
        Ue3Packet::decode_with_max_bits(&enc_seq2, EXUDP_MAX_PACKET_BITS).expect("decode seq2");
    assert_eq!(
        dec_seq2.pcom_prefix,
        PcomPrefix::dedicated_sequenced(2, None)
    );
    assert_eq!(dec_seq2.pcom_prefix.session_token(), None);
    assert_eq!(dec_seq2.pcom_prefix.sequence(), Some(2));
    assert_eq!(dec_seq2.packet_id, 101);
    assert_eq!(dec_seq2.acks, vec![100]);
    assert_eq!(dec_seq2.bunches.len(), 1);
    assert_eq!(
        dec_seq2.encode_pcom(EXUDP_MAX_PACKET_BITS).unwrap(),
        enc_seq2
    );
}

#[test]
fn test_extended_control_messages_roundtrip() {
    let messages = [
        ControlMessage::from(NmtUses {
            guid: [0x1122_3344, 0x5566_7788, 0x99AA_BBCC, 0xDDEE_FF00],
            package_name: "Shootingrange_P".to_string(),
            extension: "upk".to_string(),
            url: "Shootingrange_P?Name=Player".to_string(),
            package_flags: 0x0000_0001,
            remote_generation: 3,
            local_package_name: "Shootingrange_P".to_string(),
            loading_from_cache: 1,
        }),
        ControlMessage::from(NmtHave {
            guid: [0xAABB_CCDD, 0x1234_5678, 0x9ABC_DEF0, 0x0F1E_2D3C],
            generation: 42,
        }),
        ControlMessage::from(NmtDownloadMgr {
            class_name: "Engine.ChannelDownload".to_string(),
            params: "Enabled".to_string(),
            compression: 0,
        }),
        ControlMessage::MarshalPackage {
            total_size: Some(920),
            chunk: vec![0xDE, 0xAD, 0xBE, 0xEF, 0x01, 0x02],
        },
        ControlMessage::MarshalPackage {
            total_size: None,
            chunk: vec![0xCA, 0xFE, 0xBA, 0xBE],
        },
        ControlMessage::PlayTime { play_time: 123456 },
        ControlMessage::TimeLapse {
            param_a: 1000,
            param_b: 2000,
        },
        ControlMessage::from(NmtUsesOpt {
            guid: [1, 2, 3, 4],
            package_name: "TgClient".to_string(),
            package_flags: 0x40,
            cached_ext_index: -1,
        }),
        ControlMessage::from(NmtUsesOptEx {
            guid: [5, 6, 7, 8],
            package_name: "Startup".to_string(),
            package_flags: 0x80,
            gen_or_flags: 7,
            extension_or_parent: "upk".to_string(),
        }),
    ];

    for (idx, msg) in messages.iter().enumerate() {
        let encoded = msg.encode();
        assert_eq!(encoded[0], msg.opcode());
        let decoded = ControlMessage::decode(&encoded).unwrap_or_else(|e| {
            panic!(
                "Failed standalone decode for msg #{} ({:?}): {:?}",
                idx, msg, e
            )
        });
        assert_eq!(
            &decoded, msg,
            "Standalone roundtrip mismatch for msg #{}",
            idx
        );

        let (raw_bits, num_bits) = msg.try_encode_bits().unwrap();
        let mut pkt = Ue3Packet::new(SYNTHETIC_PREFIX, idx as u16);
        pkt.bunches.push(Bunch::with_bits(
            BunchHeader {
                ch_index: CONTROL_CHANNEL_INDEX,
                ch_type: Ue3ChannelType::Control,
                flags: BunchFlags {
                    b_open: false,
                    b_close: false,
                    b_reliable: true,
                    b_partial: false,
                },
                ch_sequence: (idx as u32) + 1,
            },
            num_bits,
            raw_bits,
        ));
        let wire = pkt.encode().unwrap();
        let dec_pkt = Ue3Packet::decode(&wire).unwrap();
        let dec_msgs =
            ControlMessage::decode_all(&dec_pkt.bunches[0].data, dec_pkt.bunches[0].num_bits)
                .unwrap();
        assert_eq!(dec_msgs, vec![msg.clone()]);
    }
}
