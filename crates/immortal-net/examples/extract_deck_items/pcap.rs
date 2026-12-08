// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Minimal PCAP / PCAPNG (including NFLOG) UDP packet extractor and entropy helper.

use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::Path;

/// Extracted UDP Packet from PCAP / PCAPNG.
#[derive(Debug, Clone)]
pub struct RawUdpPacket {
    pub frame_number: usize,
    pub timestamp_sec: f64,
    pub src_ip: String,
    pub src_port: u16,
    pub dst_ip: String,
    pub dst_port: u16,
    pub payload: Vec<u8>,
}

/// Simple PCAP / PCAPNG (including NFLOG linktype 141) native reader.
pub struct PcapExtractor;

impl PcapExtractor {
    pub fn extract_packets<P: AsRef<Path>>(
        path: P,
        port_filter: Option<u16>,
    ) -> Result<Vec<RawUdpPacket>, Box<dyn std::error::Error>> {
        let file = File::open(path)?;
        let mut reader = BufReader::new(file);

        let mut magic = [0u8; 4];
        reader.read_exact(&mut magic)?;
        reader.seek(SeekFrom::Start(0))?;

        if &magic == b"\n\r\r\n" {
            Self::extract_pcapng(&mut reader, port_filter)
        } else if &magic == b"\xa1\xb2\xc3\xd4"
            || &magic == b"\xd4\xc3\xb2\xa1"
            || &magic == b"\xa1\xb2\x3c\x4d"
            || &magic == b"\x4d\x3c\xb2\xa1"
        {
            Self::extract_classic_pcap(&mut reader, port_filter)
        } else {
            Err(format!("Unsupported capture file format: magic {:?}", magic).into())
        }
    }

    fn extract_pcapng<R: Read + Seek>(
        reader: &mut R,
        port_filter: Option<u16>,
    ) -> Result<Vec<RawUdpPacket>, Box<dyn std::error::Error>> {
        let mut packets = Vec::new();
        let mut interfaces: Vec<u16> = Vec::new();
        let mut frame_number = 0usize;

        let mut hdr = [0u8; 8];
        while reader.read_exact(&mut hdr).is_ok() {
            let block_type = u32::from_le_bytes(hdr[0..4].try_into()?);
            let block_len = u32::from_le_bytes(hdr[4..8].try_into()?);
            if block_len < 8 {
                break;
            }
            let body_len = (block_len - 8) as usize;
            let mut body = vec![0u8; body_len];
            reader.read_exact(&mut body)?;

            match block_type {
                0x00000001 if body.len() >= 8 => {
                    let linktype = u16::from_le_bytes(body[0..2].try_into()?);
                    interfaces.push(linktype);
                }
                0x00000006 if body.len() >= 20 => {
                    let iface_id = u32::from_le_bytes(body[0..4].try_into()?) as usize;
                    let ts_high = u32::from_le_bytes(body[4..8].try_into()?);
                    let ts_low = u32::from_le_bytes(body[8..12].try_into()?);
                    let cap_len = u32::from_le_bytes(body[12..16].try_into()?) as usize;
                    let linktype = interfaces.get(iface_id).copied().unwrap_or(141);

                    let time_sec =
                        (((ts_high as u64) << 32) | (ts_low as u64)) as f64 / 1_000_000.0;
                    frame_number += 1;

                    if body.len() >= 20 + cap_len {
                        let packet_data = &body[20..20 + cap_len];
                        if let Some(pkt) = Self::parse_udp(
                            packet_data,
                            linktype,
                            frame_number,
                            time_sec,
                            port_filter,
                        ) {
                            packets.push(pkt);
                        }
                    }
                }
                0x00000003 if body.len() >= 4 => {
                    let orig_len = u32::from_le_bytes(body[0..4].try_into()?) as usize;
                    let linktype = interfaces.first().copied().unwrap_or(141);
                    frame_number += 1;
                    if body.len() >= 4 + orig_len {
                        let packet_data = &body[4..4 + orig_len];
                        if let Some(pkt) =
                            Self::parse_udp(packet_data, linktype, frame_number, 0.0, port_filter)
                        {
                            packets.push(pkt);
                        }
                    }
                }
                _ => {}
            }
        }

        Ok(packets)
    }

    fn extract_classic_pcap<R: Read + Seek>(
        reader: &mut R,
        port_filter: Option<u16>,
    ) -> Result<Vec<RawUdpPacket>, Box<dyn std::error::Error>> {
        let mut packets = Vec::new();
        let mut ghdr = [0u8; 24];
        reader.read_exact(&mut ghdr)?;
        let is_little =
            ghdr[0..4] == [0xd4, 0xc3, 0xb2, 0xa1] || ghdr[0..4] == [0x4d, 0x3c, 0xb2, 0xa1];
        let linktype = if is_little {
            u32::from_le_bytes(ghdr[20..24].try_into()?) as u16
        } else {
            u32::from_be_bytes(ghdr[20..24].try_into()?) as u16
        };

        let mut frame_number = 0usize;
        let mut phdr = [0u8; 16];
        while reader.read_exact(&mut phdr).is_ok() {
            let (ts_sec, ts_usec, cap_len) = if is_little {
                (
                    u32::from_le_bytes(phdr[0..4].try_into()?),
                    u32::from_le_bytes(phdr[4..8].try_into()?),
                    u32::from_le_bytes(phdr[8..12].try_into()?) as usize,
                )
            } else {
                (
                    u32::from_be_bytes(phdr[0..4].try_into()?),
                    u32::from_be_bytes(phdr[4..8].try_into()?),
                    u32::from_be_bytes(phdr[8..12].try_into()?) as usize,
                )
            };

            let time_sec = ts_sec as f64 + (ts_usec as f64 / 1_000_000.0);
            let mut packet_data = vec![0u8; cap_len];
            reader.read_exact(&mut packet_data)?;

            frame_number += 1;
            if let Some(pkt) =
                Self::parse_udp(&packet_data, linktype, frame_number, time_sec, port_filter)
            {
                packets.push(pkt);
            }
        }

        Ok(packets)
    }

    fn parse_udp(
        packet_data: &[u8],
        linktype: u16,
        frame_number: usize,
        time_sec: f64,
        port_filter: Option<u16>,
    ) -> Option<RawUdpPacket> {
        let ip_data = match linktype {
            141 | 239 => Self::parse_nflog(packet_data)?,
            1 => {
                if packet_data.len() >= 14 && packet_data[12..14] == [0x08, 0x00] {
                    &packet_data[14..]
                } else {
                    return None;
                }
            }
            113 => {
                if packet_data.len() >= 16 && packet_data[14..16] == [0x08, 0x00] {
                    &packet_data[16..]
                } else {
                    return None;
                }
            }
            12 | 101 => packet_data,
            _ => return None,
        };

        if ip_data.len() < 20 {
            return None;
        }

        let ver_ihl = ip_data[0];
        if (ver_ihl >> 4) != 4 {
            return None;
        }
        let ihl = ((ver_ihl & 0x0F) * 4) as usize;
        let proto = ip_data[9];
        if proto != 17 || ip_data.len() < ihl + 8 {
            return None;
        }

        let src_ip = format!(
            "{}.{}.{}.{}",
            ip_data[12], ip_data[13], ip_data[14], ip_data[15]
        );
        let dst_ip = format!(
            "{}.{}.{}.{}",
            ip_data[16], ip_data[17], ip_data[18], ip_data[19]
        );

        let udp_header = &ip_data[ihl..ihl + 8];
        let src_port = u16::from_be_bytes(udp_header[0..2].try_into().ok()?);
        let dst_port = u16::from_be_bytes(udp_header[2..4].try_into().ok()?);
        let udp_len = u16::from_be_bytes(udp_header[4..6].try_into().ok()?) as usize;

        if let Some(pf) = port_filter {
            if src_port != pf && dst_port != pf {
                return None;
            }
        }

        let payload_start = ihl + 8;
        let payload_end = (ihl + udp_len).min(ip_data.len());
        if payload_start > payload_end {
            return None;
        }

        Some(RawUdpPacket {
            frame_number,
            timestamp_sec: time_sec,
            src_ip,
            src_port,
            dst_ip,
            dst_port,
            payload: ip_data[payload_start..payload_end].to_vec(),
        })
    }

    fn parse_nflog(packet_data: &[u8]) -> Option<&[u8]> {
        if packet_data.len() < 4 {
            return None;
        }
        let mut offset = 4;
        while offset + 4 <= packet_data.len() {
            let tlv_len =
                u16::from_le_bytes(packet_data[offset..offset + 2].try_into().ok()?) as usize;
            let tlv_type =
                u16::from_le_bytes(packet_data[offset + 2..offset + 4].try_into().ok()?) & 0x7FFF;
            if tlv_len < 4 {
                break;
            }
            let val_len = tlv_len - 4;
            if tlv_type == 9 && offset + 4 + val_len <= packet_data.len() {
                return Some(&packet_data[offset + 4..offset + 4 + val_len]);
            }
            offset += (tlv_len + 3) & !3;
        }
        None
    }
}

/// Computes Shannon entropy (bits per byte) for empirical crypto boundary verification.
pub fn calculate_shannon_entropy(data: &[u8]) -> f64 {
    if data.is_empty() {
        return 0.0;
    }
    let mut freq = [0usize; 256];
    for &b in data {
        freq[b as usize] += 1;
    }
    let total = data.len() as f64;
    let mut entropy = 0.0;
    for &count in &freq {
        if count > 0 {
            let p = count as f64 / total;
            entropy -= p * p.log2();
        }
    }
    entropy
}
