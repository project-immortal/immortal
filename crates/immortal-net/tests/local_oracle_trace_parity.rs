// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! # Live Retail Oracle Trace Parity Tests (`PSL-INV-012`)
//! Reads `IMMORTAL_ORACLE_TRACE_PATH` when explicitly invoked (`#[ignore]`) and verifies
//! bit-exact decode + re-encode parity for Channel 0 control bunches and `UActorChannel`
//! bunches (`ch=3, 4, 5, 80, 81`). Zero proprietary dumps or local paths are checked in.

mod common;

use std::path::PathBuf;

use common::oracle_schemas::{
    schema_matinee_actor, schema_tg_pawn_fernando, schema_tg_player_controller,
    schema_tg_rep_info_game, schema_tg_rep_info_player,
};
use immortal_net::{
    ActorBunchCodec, ActorSpawnLayout, BitWriter, Bunch, BunchFlags, BunchHeader, ControlMessage,
    NetValue, ReplicatedItem, Ue3ChannelType,
};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct TraceRoot {
    events: Vec<TraceEvent>,
}

#[derive(Debug, Deserialize)]
struct TraceEvent {
    #[serde(default)]
    decoded: Option<TraceDecoded>,
}

#[derive(Debug, Deserialize)]
struct TraceDecoded {
    #[serde(default)]
    bunches: Vec<TraceBunch>,
}

#[derive(Debug, Deserialize)]
struct TraceBunch {
    ch_index: u32,
    ch_type: u8,
    b_open: bool,
    b_close: bool,
    b_reliable: bool,
    ch_sequence: u32,
    num_bits: usize,
    data_hex: String,
}

fn decode_hex(s: &str) -> Vec<u8> {
    assert!(s.len().is_multiple_of(2), "odd hex length");
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).expect("valid hex"))
        .collect()
}

fn to_wire_bunch(tb: &TraceBunch) -> Bunch {
    Bunch::with_bits(
        BunchHeader {
            ch_index: tb.ch_index,
            ch_type: Ue3ChannelType::from_u8(tb.ch_type).expect("valid channel type"),
            flags: BunchFlags {
                b_open: tb.b_open,
                b_close: tb.b_close,
                b_reliable: tb.b_reliable,
                b_partial: false,
            },
            ch_sequence: tb.ch_sequence,
        },
        tb.num_bits,
        decode_hex(&tb.data_hex),
    )
}

#[test]
#[ignore = "requires IMMORTAL_ORACLE_TRACE_PATH"]
fn test_live_retail_oracle_trace_parity() {
    let trace_path = std::env::var("IMMORTAL_ORACLE_TRACE_PATH")
        .expect("IMMORTAL_ORACLE_TRACE_PATH must point to an oracle_probe_trace.json capture");
    let path = PathBuf::from(&trace_path);
    assert!(
        path.exists(),
        "IMMORTAL_ORACLE_TRACE_PATH does not exist: {}",
        path.display()
    );

    let raw = std::fs::read_to_string(&path).expect("read oracle probe trace");
    let trace: TraceRoot = serde_json::from_str(&raw).expect("parse oracle probe trace");

    let mut ch0_count = 0usize;
    let mut saw_download_mgr = false;
    let mut saw_uses_opt = false;
    let mut saw_uses_opt_ex = false;
    let mut saw_have = false;

    for ev in &trace.events {
        let Some(ref dec) = ev.decoded else { continue };
        for tb in &dec.bunches {
            if tb.ch_index != 0 {
                continue;
            }
            let raw_bytes = decode_hex(&tb.data_hex);
            let msgs = ControlMessage::decode_all(&raw_bytes, tb.num_bits).unwrap_or_else(|e| {
                panic!("ch=0 decode_all failed ({} bits): {:?}", tb.num_bits, e)
            });
            let mut re_writer = BitWriter::new();
            for m in &msgs {
                match m {
                    ControlMessage::DownloadMgr { .. } => saw_download_mgr = true,
                    ControlMessage::UsesOpt { .. } => saw_uses_opt = true,
                    ControlMessage::UsesOptEx { .. } => saw_uses_opt_ex = true,
                    ControlMessage::Have { .. } => saw_have = true,
                    _ => {}
                }
                m.encode_into(&mut re_writer).unwrap();
            }
            assert_eq!(re_writer.num_bits(), tb.num_bits);
            assert_eq!(re_writer.into_bytes(), raw_bytes);
            ch0_count += 1;
        }
    }
    assert!(ch0_count > 0);
    assert!(saw_download_mgr && saw_uses_opt && saw_uses_opt_ex && saw_have);

    let pc_cache = schema_tg_player_controller();
    let fernando_cache = schema_tg_pawn_fernando();
    let matinee_cache = schema_matinee_actor();
    let pri_cache = schema_tg_rep_info_player();
    let gri_cache = schema_tg_rep_info_game();

    let mut ch3_open_verified = false;
    let mut ch3_41bit_updates = 0usize;
    let mut ch4_open_verified = false;
    let mut ch5_open_verified = false;
    let mut ch80_open_verified = false;
    let mut ch81_open_verified = false;

    for ev in &trace.events {
        let Some(ref dec) = ev.decoded else { continue };
        for tb in &dec.bunches {
            let (cache, is_player_controller) = match tb.ch_index {
                3 => (&pc_cache, true),
                4 => (&fernando_cache, false),
                5 => (&matinee_cache, false),
                80 => (&pri_cache, false),
                81 => (&gri_cache, false),
                _ => continue,
            };
            let layout = ActorSpawnLayout {
                has_location: true,
                has_rotation: false,
                is_player_controller,
            };

            let bunch = to_wire_bunch(tb);
            let decoded = ActorBunchCodec::decode_bunch(&bunch, cache, Some(layout))
                .unwrap_or_else(|e| {
                    panic!(
                        "ActorBunchCodec decode failed on ch={} open={} bits={}: {:?}",
                        tb.ch_index, tb.b_open, tb.num_bits, e
                    )
                });
            let reencoded = ActorBunchCodec::encode_to_bunch(
                tb.ch_index,
                tb.ch_sequence,
                tb.b_reliable,
                cache,
                &decoded,
            )
            .unwrap();
            assert_eq!(
                reencoded.num_bits, bunch.num_bits,
                "bit length mismatch on ch={} open={}",
                tb.ch_index, tb.b_open
            );
            assert_eq!(
                reencoded.data, bunch.data,
                "bit-exact re-encode mismatch on ch={} open={} bits={}",
                tb.ch_index, tb.b_open, tb.num_bits
            );

            if tb.ch_index == 3 && tb.b_open {
                assert_eq!(tb.num_bits, 3203);
                let hdr = decoded.open_header.as_ref().unwrap();
                assert_eq!(hdr.location, Some([-224.0, 0.0, 203.0]));
                assert_eq!(hdr.net_player_index, Some(0));
                ch3_open_verified = true;
            } else if tb.ch_index == 3 && !tb.b_open && tb.num_bits == 41 {
                assert_eq!(decoded.items.len(), 1);
                match &decoded.items[0] {
                    ReplicatedItem::Property {
                        rep_index: 291,
                        name,
                        value: NetValue::Float(ts),
                        ..
                    } => {
                        assert_eq!(name, "r_fServerTimeStamp");
                        assert!(*ts > 180.0);
                    }
                    other => panic!("Unexpected 41-bit ch=3 item: {:?}", other),
                }
                ch3_41bit_updates += 1;
            } else if tb.ch_index == 4 && tb.b_open {
                assert_eq!(tb.num_bits, 2413);
                let health = decoded.items.iter().find_map(|it| match it {
                    ReplicatedItem::Property {
                        name,
                        value: NetValue::Int(v),
                        ..
                    } if name == "Health" => Some(*v),
                    _ => None,
                });
                assert_eq!(health, Some(4600));
                ch4_open_verified = true;
            } else if tb.ch_index == 5 && tb.b_open {
                assert_eq!(tb.num_bits, 160);
                ch5_open_verified = true;
            } else if tb.ch_index == 80 && tb.b_open {
                assert_eq!(tb.num_bits, 318);
                let pname = decoded.items.iter().find_map(|it| match it {
                    ReplicatedItem::Property {
                        name,
                        value: NetValue::Str(s),
                        ..
                    } if name == "PlayerName" => Some(s.as_str()),
                    _ => None,
                });
                assert_eq!(pname, Some("Player"));
                ch80_open_verified = true;
            } else if tb.ch_index == 81 && tb.b_open {
                assert_eq!(tb.num_bits, 1224);
                let gtype = decoded.items.iter().find_map(|it| match it {
                    ReplicatedItem::Property {
                        name,
                        value: NetValue::Enum(v),
                        ..
                    } if name == "r_GameType" => Some(*v),
                    _ => None,
                });
                assert_eq!(gtype, Some(7));
                ch81_open_verified = true;
            }
        }
    }

    assert!(ch3_open_verified);
    assert!(ch3_41bit_updates > 0);
    assert!(ch4_open_verified);
    assert!(ch5_open_verified);
    assert!(ch80_open_verified);
    assert!(ch81_open_verified);
}
