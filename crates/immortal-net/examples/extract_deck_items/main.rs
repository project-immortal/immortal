// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! # CAP-03 Framing, Launch.log Correlation & Shannon Entropy Audit (`UNK-CRYPTO-001` / `UNK-PROP-001`)

mod pcap;

use immortal_net::bunch::{DedicatedControlFrame, SUBFLAG_SEQUENCED, SUBFLAG_UNSEQUENCED};
use pcap::{calculate_shannon_entropy, PcapExtractor, RawUdpPacket};
use std::path::PathBuf;

fn locate_capture_file() -> PathBuf {
    let args: Vec<String> = std::env::args().collect();
    for i in 1..args.len() {
        if args[i] == "--pcap" && i + 1 < args.len() {
            return PathBuf::from(&args[i + 1]);
        }
    }

    let candidates = [
        PathBuf::from(".dirtyroom/pcaps/CAP-03_custom_baseline_20261119.pcapng"),
        PathBuf::from("../../.dirtyroom/pcaps/CAP-03_custom_baseline_20261119.pcapng"),
        PathBuf::from("pcaps/CAP-03_custom_baseline_20261119.pcapng"),
    ];
    for candidate in &candidates {
        if candidate.exists() {
            return candidate.clone();
        }
    }
    PathBuf::from(".dirtyroom/pcaps/CAP-03_custom_baseline_20261119.pcapng")
}

fn hex_prefix(bytes: &[u8], limit: usize) -> String {
    bytes
        .iter()
        .take(limit)
        .map(|b| format!("{:02x}", b))
        .collect::<Vec<_>>()
        .join(" ")
}

fn print_correlated_packet(label: &str, dir: &str, pnum: usize, pkt: &RawUdpPacket, note: &str) {
    let seq = u32::from_le_bytes(pkt.payload[4..8].try_into().unwrap());
    let entropy = calculate_shannon_entropy(&pkt.payload[10..]);
    println!("  • {label}:");
    println!(
        "    ├─ Packet Index:  Pkt #{pnum} (Frame {})",
        pkt.frame_number
    );
    println!(
        "    ├─ Endpoints:     {}:{} -> {}:{}",
        pkt.src_ip, pkt.src_port, pkt.dst_ip, pkt.dst_port
    );
    println!("    ├─ Outer Seq:     {dir} Monotonic Seq = {seq}");
    println!("    ├─ Timestamp:     ts = {:.3}s{note}", pkt.timestamp_sec);
    println!(
        "    ├─ Wire Length:   {} Bytes | Cipher Entropy: {:.4} bits/byte",
        pkt.payload.len(),
        entropy
    );
    println!("    └─ Prefix+Cipher: [{}]", hex_prefix(&pkt.payload, 24));
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("================================================================================");
    println!("🛡️  PROJECT IMMORTAL: CAP-03 LAUNCH.LOG CORRELATION & ENTROPY AUDIT");
    println!("    Cipher Boundary: UNK-CRYPTO-001 (?exudp=2) | Property Status: UNK-PROP-001 OPEN");
    println!("    Governing Standard: PSL-INV-012 (Anti-Guess, Absolute Truth & Zero-Facade)");
    println!("================================================================================\n");

    let pcap_path = locate_capture_file();
    println!("[*] Capture Target: {}", pcap_path.display());
    if !pcap_path.exists() {
        eprintln!(
            "[-] Error: Target capture file does not exist at {}",
            pcap_path.display()
        );
        eprintln!(
            "    Please specify path via: cargo run --example extract_deck_items -- --pcap <path>"
        );
        std::process::exit(1);
    }

    println!("[*] Ingesting UDP 9113 datagram stream (NFLOG / PCAPNG)...");
    let packets = PcapExtractor::extract_packets(&pcap_path, Some(9113))?;
    println!(
        "[+] Total UDP Port 9113 Packets Extracted: {}\n",
        packets.len()
    );

    let mut unsequenced_frames = 0usize;
    let mut sequenced_frames = 0usize;
    let mut server_challenge_cookie = None;
    let mut client_challenge_cookie = None;
    let mut session_token_seq1 = None;
    let mut welcome_frame = None;
    let mut map_loaded_frame = None;
    let mut actor_channel_open_pkt = None;
    let mut pawn_spawn_pkt = None;
    let mut weapon_spawn_pkt = None;
    let mut deck_equip_packet = None;
    let mut item_buy1_packet = None;
    let mut item_buy1_resp_packet = None;
    let mut item_buy2_packet = None;

    for (idx, pkt) in packets.iter().enumerate() {
        let pnum = idx + 1;
        let payload = &pkt.payload;
        if payload.len() < 10 {
            continue;
        }
        let seq = u32::from_le_bytes(payload[4..8].try_into().unwrap_or([0; 4]));
        let subflags = u16::from_be_bytes(payload[8..10].try_into().unwrap_or([0; 2]));

        if subflags == SUBFLAG_UNSEQUENCED {
            unsequenced_frames += 1;
            if let Some(DedicatedControlFrame::ServerChallenge {
                client_cookie,
                server_cookie,
                ..
            }) = DedicatedControlFrame::parse(payload)
            {
                client_challenge_cookie = Some(client_cookie);
                server_challenge_cookie = Some(server_cookie);
            }
        } else if subflags == SUBFLAG_SEQUENCED {
            sequenced_frames += 1;
            let is_client_to_server = pkt.src_port == 50427;

            if seq == 1 && session_token_seq1.is_none() && payload.len() >= 16 {
                let token: [u8; 6] = payload[10..16].try_into().unwrap();
                session_token_seq1 = Some((pkt.frame_number, pnum, token));
            }
            if seq == 18 && !is_client_to_server && welcome_frame.is_none() {
                welcome_frame = Some((pkt.frame_number, pnum, pkt.timestamp_sec));
            }
            if seq == 28 && !is_client_to_server && map_loaded_frame.is_none() {
                map_loaded_frame = Some((pkt.frame_number, pnum, pkt.timestamp_sec));
            }
            if !is_client_to_server {
                if seq == 51 && actor_channel_open_pkt.is_none() {
                    actor_channel_open_pkt = Some((pkt.frame_number, pnum, pkt.clone()));
                } else if seq == 52 && pawn_spawn_pkt.is_none() {
                    pawn_spawn_pkt = Some((pkt.frame_number, pnum, pkt.clone()));
                } else if seq == 53 && weapon_spawn_pkt.is_none() {
                    weapon_spawn_pkt = Some((pkt.frame_number, pnum, pkt.clone()));
                }
            }
            if pkt.frame_number == 17205 {
                deck_equip_packet = Some((pnum, pkt.clone()));
            }
            if pkt.frame_number == 19115 {
                item_buy1_packet = Some((pnum, pkt.clone()));
            }
            if pkt.frame_number == 19117 {
                item_buy1_resp_packet = Some((pnum, pkt.clone()));
            }
            if pkt.frame_number == 46685 {
                item_buy2_packet = Some((pnum, pkt.clone()));
            }
        }
    }

    println!("--- [PHASE 1: TRANSPORT FRAMING & CRYPTOGRAPHIC BARRIER] ---");
    println!("  • Unsequenced Control Frames (0x0010): {unsequenced_frames} frames");
    println!("  • Sequenced Gameplay Frames  (0x0001): {sequenced_frames} frames");
    if let (Some(cc), Some(sc)) = (client_challenge_cookie, server_challenge_cookie) {
        println!(
            "  • Handshake Challenge (Frame 14598): Client Cookie: [{}] | Server Cookie: [{}]",
            hex_prefix(&cc, cc.len()),
            hex_prefix(&sc, sc.len())
        );
    }
    if let Some((fnum, pnum, token)) = session_token_seq1 {
        println!(
            "  • Seq 1 Session Token Barrier: Pkt #{pnum} (Frame {fnum}) -> Token: [{}]",
            hex_prefix(&token, token.len())
        );
        assert_eq!(token, [0x78, 0x7E, 0x10, 0x7B, 0x9A, 0x8F]);
    }
    if let Some((fnum, pnum, ts)) = welcome_frame {
        println!("  • S->C Seq 18: Pkt #{pnum} (Frame {fnum}) at ts={ts:.3}s");
    }
    if let Some((fnum, pnum, ts)) = map_loaded_frame {
        println!("  • S->C Seq 28: Pkt #{pnum} (Frame {fnum}) at ts={ts:.3}s");
    }
    println!();

    println!(
        "--- [PHASE 2: SEQUENCED 0x0001 STREAM & SHANNON ENTROPY AUDIT (PACKETS #524–#560)] ---"
    );
    if let Some((fnum, pnum, ref pkt)) = actor_channel_open_pkt {
        let seq = u32::from_le_bytes(pkt.payload[4..8].try_into().unwrap());
        let entropy = calculate_shannon_entropy(&pkt.payload[10..]);
        println!("  • Packet #{pnum:<5} Frame {fnum:<5} | S->C Seq {seq:<3} | Len {:<4} B | Entropy: {entropy:.4}", pkt.payload.len());
    }
    for (label, entry) in [
        ("Pawn Spawn", pawn_spawn_pkt.as_ref()),
        ("Weapon Spawn", weapon_spawn_pkt.as_ref()),
    ] {
        if let Some((fnum, pnum, pkt)) = entry {
            let seq = u32::from_le_bytes(pkt.payload[4..8].try_into().unwrap());
            let entropy = calculate_shannon_entropy(&pkt.payload[10..]);
            println!("  • {label}: Pkt #{pnum} Frame {fnum} | Seq {seq} | Len {} B | Entropy: {entropy:.4}", pkt.payload.len());
        }
    }

    println!("--- [PHASE 3 & 4: LAUNCH.LOG CORRELATION (UNK-PROP-001 OPEN)] ---");
    if let Some((pnum, ref pkt)) = deck_equip_packet {
        print_correlated_packet(
            "Deck Equip Window",
            "Client",
            pnum,
            pkt,
            " (Launch.log [0225.57])",
        );
    }
    if let Some((pnum, ref pkt)) = item_buy1_packet {
        print_correlated_packet(
            "Round 1 Purchase C->S",
            "Client",
            pnum,
            pkt,
            " (Launch.log [0249.85])",
        );
    }
    if let Some((pnum, ref pkt)) = item_buy1_resp_packet {
        print_correlated_packet("Round 1 Purchase S->C", "Server", pnum, pkt, "");
    }
    if let Some((pnum, ref pkt)) = item_buy2_packet {
        print_correlated_packet(
            "Round 2 Purchase S->C",
            "Server",
            pnum,
            pkt,
            " (Launch.log [0547.10])",
        );
    }
    println!("\n✅ CAP-03 CORRELATION & ENTROPY VERIFICATION COMPLETE (UNK-PROP-001 STILL OPEN)");
    Ok(())
}
