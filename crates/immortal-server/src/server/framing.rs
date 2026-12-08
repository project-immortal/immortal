// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! UE3 wire packet framing, MTU bunch packing, sequence arithmetic, and control welcome helpers.

use super::session::ClientSession;
use anyhow::Result;
use immortal_extract::netcache::PackageMapManifest;
use immortal_net::{
    Bunch, ControlMessage, PcomPrefix, Ue3Packet, DEFAULT_MAX_PACKET_BITS, EXUDP_MAX_PACKET_BITS,
    MAX_CHSEQUENCE,
};
use std::collections::HashSet;

/// Modular 10-bit UE3 `MakeRelative(seq, reference, MAX_CHSEQUENCE)`.
pub(crate) fn make_relative_seq(seq: u16, reference: u16) -> i32 {
    let max = MAX_CHSEQUENCE as i32;
    let half = max / 2;
    let mut delta = (i32::from(seq) - i32::from(reference)).rem_euclid(max);
    if delta >= half {
        delta -= max;
    }
    delta
}

/// Exact bit width of UE3 `SerializeInt(value, value_max)`.
pub(crate) fn serialize_int_width(value: u32, value_max: u32) -> usize {
    let max_u64 = u64::from(value_max);
    let val_u64 = u64::from(value);
    let mut written: u64 = 0;
    let mut mask: u64 = 1;
    let mut bits = 0usize;
    if max_u64 > 1 {
        while written.saturating_add(mask) < max_u64 {
            if mask >= (1u64 << 32) {
                break;
            }
            if (val_u64 & mask) != 0 {
                written |= mask;
            }
            bits += 1;
            mask <<= 1;
        }
    }
    bits
}

/// Computes exact wire bit length of a single `Bunch` entry (including leading `IsAck = 0` bit).
pub(crate) fn bunch_wire_bits(bunch: &Bunch, max_packet_bits: usize) -> usize {
    let b_control = bunch.header.flags.is_control();
    let mut bits = 1 + 1; // IsAck + bControl
    if b_control {
        bits += 2; // bOpen + bClose
    }
    bits += 1; // bReliable
    bits += 11; // ChIndex (MAX_CHANNELS = 0x800)
    if bunch.header.flags.b_reliable {
        bits += 10; // ChSequence (MAX_CHSEQUENCE = 0x400)
    }
    if bunch.header.flags.b_reliable || bunch.header.flags.b_open {
        bits += 3; // ChType (CHTYPE_MAX = 8)
    }
    bits += serialize_int_width(bunch.num_bits as u32, max_packet_bits as u32);
    bits += bunch.num_bits;
    bits
}

pub(crate) fn session_reply_prefix(session: &mut ClientSession) -> PcomPrefix {
    if session.is_dedicated {
        let seq = session.next_dedicated_seq();
        let token = if seq == 1 {
            session.session_token
        } else {
            None
        };
        PcomPrefix::dedicated_sequenced(seq, token)
    } else {
        session.pcom_prefix.clone()
    }
}

/// Packs `ack_packet_id` + `reply_bunches` into one or more `Ue3Packet` datagrams,
/// splitting cleanly only when total bit count would reach maximum allowed bits.
pub(crate) fn pack_ue3_replies(
    session: &mut ClientSession,
    ack_packet_id: u16,
    reply_bunches: Vec<Bunch>,
) -> Result<Vec<Vec<u8>>> {
    pack_ue3_replies_opt_ack(session, Some(ack_packet_id), reply_bunches)
}

pub(crate) fn pack_ue3_replies_opt_ack(
    session: &mut ClientSession,
    ack_packet_id: Option<u16>,
    reply_bunches: Vec<Bunch>,
) -> Result<Vec<Vec<u8>>> {
    let max_packet_bits = if session.is_dedicated {
        EXUDP_MAX_PACKET_BITS
    } else {
        DEFAULT_MAX_PACKET_BITS
    };

    let mut encoded_packets = Vec::new();
    let prefix = session_reply_prefix(session);
    let mut current = Ue3Packet::new_with_prefix(prefix, session.next_packet_id());
    let mut current_bits = 14; // 14-bit PacketId
    if let Some(ack_id) = ack_packet_id {
        current.acks.push(ack_id);
        current_bits += 15; // 15-bit ACK
    }

    for bunch in reply_bunches {
        let b_bits = bunch_wire_bits(&bunch, max_packet_bits);
        if current_bits + b_bits >= max_packet_bits
            && (!current.bunches.is_empty() || !current.acks.is_empty())
        {
            encoded_packets.push(current.encode_with_max_bits(max_packet_bits)?);
            let next_prefix = session_reply_prefix(session);
            current = Ue3Packet::new_with_prefix(next_prefix, session.next_packet_id());
            current_bits = 14;
        }
        current_bits += b_bits;
        current.bunches.push(bunch);
    }

    encoded_packets.push(current.encode_with_max_bits(max_packet_bits)?);
    Ok(encoded_packets)
}

pub(crate) fn guid_bytes_to_u32s(guid: [u8; 16]) -> [u32; 4] {
    [
        u32::from_le_bytes(guid[0..4].try_into().expect("4 bytes")),
        u32::from_le_bytes(guid[4..8].try_into().expect("4 bytes")),
        u32::from_le_bytes(guid[8..12].try_into().expect("4 bytes")),
        u32::from_le_bytes(guid[12..16].try_into().expect("4 bytes")),
    ]
}

pub(crate) fn has_all_required_packages(
    manifest: &PackageMapManifest,
    acked_guids: &HashSet<[u32; 4]>,
) -> bool {
    !manifest.entries.is_empty()
        && manifest
            .entries
            .iter()
            .all(|entry| acked_guids.contains(&guid_bytes_to_u32s(entry.guid)))
}

pub(crate) fn extract_url_param<'a>(url: &'a str, key: &str) -> Option<&'a str> {
    for part in url.split('?').skip(1) {
        if let Some((k, v)) = part.split_once('=') {
            if k.eq_ignore_ascii_case(key) && !v.is_empty() {
                return Some(v);
            }
        }
    }
    None
}

pub(crate) fn build_login_welcome_sequence(
    manifest: &PackageMapManifest,
    level_url: &str,
    game_class: &str,
) -> Vec<ControlMessage> {
    let mut out = Vec::with_capacity(manifest.entries.len() + 2);
    for entry in &manifest.entries {
        out.push(ControlMessage::UsesOpt {
            guid: guid_bytes_to_u32s(entry.guid),
            package_name: entry.package_name.clone(),
            package_flags: entry.package_flags,
            cached_ext_index: -1,
        });
    }
    out.push(ControlMessage::DownloadMgr {
        class_name: "Engine.ChannelDownload".to_string(),
        params: "Enabled".to_string(),
        compression: 0,
    });
    out.push(ControlMessage::Welcome {
        level_name: level_url.to_string(),
        game_name: game_class.to_string(),
    });
    out
}
