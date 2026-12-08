// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Unified `CMarshalRowBuilder` and `CMarshalRowReader` for live MCTS `CMarshalRow` RPC frames.

use crate::error::NetError;

/// Encodes an IPv4 address and port into an 8-byte MCTS `sockaddr_in` wire payload.
pub fn encode_sockaddr_in(ip: [u8; 4], port: u16) -> [u8; 8] {
    [
        0x02,
        0x00,
        (port >> 8) as u8,
        (port & 0xff) as u8,
        ip[0],
        ip[1],
        ip[2],
        ip[3],
    ]
}

/// Wraps a serialized MCTS RPC payload in `[payload_len: u16 LE, flags: u16 LE]`.
pub fn frame_mcts_payload(payload: &[u8], flags: u16) -> Vec<u8> {
    let mut frame = Vec::with_capacity(4 + payload.len());
    frame.extend_from_slice(&(payload.len() as u16).to_le_bytes());
    frame.extend_from_slice(&flags.to_le_bytes());
    frame.extend_from_slice(payload);
    frame
}

/// Structured builder for MCTS `CMarshalRow` payloads and framed RPC packets.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CMarshalRowBuilder {
    bytes: Vec<(u16, u8)>,
    dwords: Vec<(u16, u32)>,
    qwords: Vec<(u16, [u8; 8])>,
    tables: Vec<(u16, Vec<CMarshalRowBuilder>)>,
    strings: Vec<(u16, String)>,
}

impl CMarshalRowBuilder {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn byte(mut self, token: u16, value: u8) -> Self {
        self.bytes.push((token, value));
        self
    }

    pub fn bool(self, token: u16, value: bool) -> Self {
        self.byte(token, u8::from(value))
    }

    pub fn dword(mut self, token: u16, value: u32) -> Self {
        self.dwords.push((token, value));
        self
    }

    pub fn qword(self, token: u16, value: u64) -> Self {
        self.qword_bytes(token, value.to_le_bytes())
    }

    pub fn qword_bytes(mut self, token: u16, value: [u8; 8]) -> Self {
        self.qwords.push((token, value));
        self
    }

    pub fn sockaddr_in(self, token: u16, ip: [u8; 4], port: u16) -> Self {
        self.qword_bytes(token, encode_sockaddr_in(ip, port))
    }

    pub fn table(mut self, token: u16, rows: Vec<CMarshalRowBuilder>) -> Self {
        self.tables.push((token, rows));
        self
    }

    pub fn string(mut self, token: u16, value: impl Into<String>) -> Self {
        self.strings.push((token, value.into()));
        self
    }

    pub fn total_fields(&self) -> u16 {
        (self.bytes.len()
            + self.dwords.len()
            + self.qwords.len()
            + self.tables.len()
            + self.strings.len()) as u16
    }

    pub fn encode_row_into(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.total_fields().to_le_bytes());

        if !self.bytes.is_empty() {
            out.extend_from_slice(&(0x1000 | self.bytes.len() as u16).to_le_bytes());
            for (tok, _) in &self.bytes {
                out.extend_from_slice(&tok.to_le_bytes());
            }
            for (_, val) in &self.bytes {
                out.push(*val);
            }
        }

        if !self.dwords.is_empty() {
            out.extend_from_slice(&(0x3000 | self.dwords.len() as u16).to_le_bytes());
            for (tok, _) in &self.dwords {
                out.extend_from_slice(&tok.to_le_bytes());
            }
            for (_, val) in &self.dwords {
                out.extend_from_slice(&val.to_le_bytes());
            }
        }

        if !self.qwords.is_empty() {
            out.extend_from_slice(&(0x4000 | self.qwords.len() as u16).to_le_bytes());
            for (tok, _) in &self.qwords {
                out.extend_from_slice(&tok.to_le_bytes());
            }
            for (_, val) in &self.qwords {
                out.extend_from_slice(val);
            }
        }

        if !self.tables.is_empty() {
            out.extend_from_slice(&(0x6000 | self.tables.len() as u16).to_le_bytes());
            for (tok, rows) in &self.tables {
                out.extend_from_slice(&tok.to_le_bytes());
                out.extend_from_slice(&(rows.len() as u16).to_le_bytes());
                for row in rows {
                    row.encode_row_into(out);
                }
            }
        }

        for (tok, s) in &self.strings {
            let bytes = s.as_bytes();
            out.extend_from_slice(&0xa001u16.to_le_bytes());
            out.extend_from_slice(&tok.to_le_bytes());
            out.extend_from_slice(&(bytes.len() as u16).to_le_bytes());
            out.extend_from_slice(bytes);
        }
    }

    pub fn build_rpc_payload(&self, function_id: u32) -> Vec<u8> {
        let mut payload = Vec::with_capacity(64);
        payload.push(0x00);
        payload.extend_from_slice(&function_id.to_le_bytes());
        self.encode_row_into(&mut payload);
        payload
    }

    pub fn build_rpc_frame(&self, function_id: u32) -> Vec<u8> {
        let payload = self.build_rpc_payload(function_id);
        frame_mcts_payload(&payload, 0x0000)
    }
}

/// Decoded `CMarshalRow` container produced by [`CMarshalRowReader`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DecodedMarshalRow {
    pub total_fields: u16,
    pub bytes: Vec<(u16, u8)>,
    pub words: Vec<(u16, u16)>,
    pub dwords: Vec<(u16, u32)>,
    pub qwords: Vec<(u16, [u8; 8])>,
    pub tables: Vec<(u16, Vec<DecodedMarshalRow>)>,
    pub strings: Vec<(u16, String)>,
}

impl DecodedMarshalRow {
    pub fn get_u8(&self, token: u16) -> Option<u8> {
        self.bytes
            .iter()
            .find(|(t, _)| *t == token)
            .map(|(_, v)| *v)
    }

    pub fn get_bool(&self, token: u16) -> Option<bool> {
        self.get_u8(token).map(|v| v != 0)
    }

    pub fn get_u16(&self, token: u16) -> Option<u16> {
        self.words
            .iter()
            .find(|(t, _)| *t == token)
            .map(|(_, v)| *v)
    }

    pub fn get_u32(&self, token: u16) -> Option<u32> {
        self.dwords
            .iter()
            .find(|(t, _)| *t == token)
            .map(|(_, v)| *v)
    }

    pub fn get_bytes8(&self, token: u16) -> Option<[u8; 8]> {
        self.qwords
            .iter()
            .find(|(t, _)| *t == token)
            .map(|(_, v)| *v)
    }

    pub fn get_u64(&self, token: u16) -> Option<u64> {
        self.get_bytes8(token).map(u64::from_le_bytes)
    }

    pub fn get_str(&self, token: u16) -> Option<&str> {
        self.strings
            .iter()
            .find(|(t, _)| *t == token)
            .map(|(_, v)| v.as_str())
    }

    pub fn get_table(&self, token: u16) -> Option<&[DecodedMarshalRow]> {
        self.tables
            .iter()
            .find(|(t, _)| *t == token)
            .map(|(_, rows)| rows.as_slice())
    }

    pub fn has_token(&self, token: u16) -> bool {
        self.bytes.iter().any(|(t, _)| *t == token)
            || self.words.iter().any(|(t, _)| *t == token)
            || self.dwords.iter().any(|(t, _)| *t == token)
            || self.qwords.iter().any(|(t, _)| *t == token)
            || self.tables.iter().any(|(t, _)| *t == token)
            || self.strings.iter().any(|(t, _)| *t == token)
    }
}

/// Decoded unencrypted MCTS RPC payload (`0x00` + `function_id` + root `CMarshalRow`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedMctsRpc {
    pub function_id: u32,
    pub row: DecodedMarshalRow,
}

/// Decoded TCP-framed MCTS RPC (`[len: u16, flags: u16]` + [`DecodedMctsRpc`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedMctsFrame {
    pub length: u16,
    pub flags: u16,
    pub rpc: DecodedMctsRpc,
}

/// Structured reader for live MCTS `CMarshalRow` payloads and framed packets.
pub struct CMarshalRowReader;

impl CMarshalRowReader {
    pub fn decode_frame(frame: &[u8]) -> Result<DecodedMctsFrame, NetError> {
        if frame.len() < 4 {
            return Err(NetError::IncompleteData {
                needed: 4,
                available: frame.len(),
            });
        }
        let length = u16::from_le_bytes([frame[0], frame[1]]);
        let flags = u16::from_le_bytes([frame[2], frame[3]]);
        let expected = 4 + length as usize;
        if frame.len() < expected {
            return Err(NetError::IncompleteData {
                needed: expected,
                available: frame.len(),
            });
        }
        let rpc = Self::decode_rpc_payload(&frame[4..expected])?;
        Ok(DecodedMctsFrame { length, flags, rpc })
    }

    pub fn decode_rpc_payload(payload: &[u8]) -> Result<DecodedMctsRpc, NetError> {
        if payload.len() < 7 {
            return Err(NetError::IncompleteData {
                needed: 7,
                available: payload.len(),
            });
        }
        if payload[0] != 0x00 {
            return Err(NetError::Marshal(format!(
                "Expected CMarshalRow prefix 0x00, found 0x{:02x}",
                payload[0]
            )));
        }
        let function_id = u32::from_le_bytes([payload[1], payload[2], payload[3], payload[4]]);
        let mut cursor = &payload[5..];
        let row = Self::decode_row(&mut cursor)?;
        if !cursor.is_empty() {
            return Err(NetError::Marshal(format!(
                "Trailing {} unparsed bytes in CMarshalRow payload for 0x{:08x}",
                cursor.len(),
                function_id
            )));
        }
        Ok(DecodedMctsRpc { function_id, row })
    }

    pub fn decode_row(cursor: &mut &[u8]) -> Result<DecodedMarshalRow, NetError> {
        let total_fields = take_u16(cursor)?;
        let mut row = DecodedMarshalRow {
            total_fields,
            ..Default::default()
        };
        let mut parsed = 0usize;

        while parsed < total_fields as usize {
            let hdr = take_u16(cursor)?;
            let group_kind = hdr & 0xF000;
            let count = (hdr & 0x0FFF) as usize;
            if count == 0 || parsed + count > total_fields as usize {
                return Err(NetError::Marshal(format!(
                    "Invalid CMarshalRow group header 0x{:04x} (parsed={}, total={})",
                    hdr, parsed, total_fields
                )));
            }

            match group_kind {
                0x1000 => {
                    let tokens = take_tokens(cursor, count)?;
                    let vals = take_slice(cursor, count)?;
                    for (t, &v) in tokens.into_iter().zip(vals.iter()) {
                        row.bytes.push((t, v));
                    }
                }
                0x2000 => {
                    let tokens = take_tokens(cursor, count)?;
                    for t in tokens {
                        row.words.push((t, take_u16(cursor)?));
                    }
                }
                0x3000 => {
                    let tokens = take_tokens(cursor, count)?;
                    for t in tokens {
                        row.dwords.push((t, take_u32(cursor)?));
                    }
                }
                0x4000 => {
                    let tokens = take_tokens(cursor, count)?;
                    for t in tokens {
                        let s = take_slice(cursor, 8)?;
                        row.qwords.push((t, s.try_into().unwrap()));
                    }
                }
                0x6000 => {
                    for _ in 0..count {
                        let tbl_tok = take_u16(cursor)?;
                        let row_count = take_u16(cursor)? as usize;
                        let mut rows = Vec::with_capacity(row_count.min(1024));
                        for _ in 0..row_count {
                            rows.push(Self::decode_row(cursor)?);
                        }
                        row.tables.push((tbl_tok, rows));
                    }
                }
                0xa000 => {
                    let tokens = take_tokens(cursor, count)?;
                    for t in tokens {
                        let len = take_u16(cursor)? as usize;
                        let raw = take_slice(cursor, len)?;
                        let s = std::str::from_utf8(raw).map_err(|e| {
                            NetError::Marshal(format!("Invalid UTF-8 string: {}", e))
                        })?;
                        row.strings.push((t, s.to_string()));
                    }
                }
                _ => {
                    return Err(NetError::Marshal(format!(
                        "Unsupported CMarshalRow group 0x{:04x}",
                        hdr
                    )));
                }
            }
            parsed += count;
        }

        Ok(row)
    }

    pub fn decode_stream(mut data: &[u8]) -> Result<Vec<DecodedMctsFrame>, NetError> {
        let mut out = Vec::new();
        while !data.is_empty() {
            let frame = Self::decode_frame(data)?;
            let step = 4 + frame.length as usize;
            out.push(frame);
            data = &data[step..];
        }
        Ok(out)
    }
}

fn take_slice<'a>(cursor: &mut &'a [u8], len: usize) -> Result<&'a [u8], NetError> {
    if cursor.len() < len {
        return Err(NetError::IncompleteData {
            needed: len,
            available: cursor.len(),
        });
    }
    let (head, tail) = cursor.split_at(len);
    *cursor = tail;
    Ok(head)
}

fn take_u16(cursor: &mut &[u8]) -> Result<u16, NetError> {
    let b = take_slice(cursor, 2)?;
    Ok(u16::from_le_bytes([b[0], b[1]]))
}

fn take_u32(cursor: &mut &[u8]) -> Result<u32, NetError> {
    let b = take_slice(cursor, 4)?;
    Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn take_tokens(cursor: &mut &[u8], count: usize) -> Result<Vec<u16>, NetError> {
    let mut tokens = Vec::with_capacity(count);
    for _ in 0..count {
        tokens.push(take_u16(cursor)?);
    }
    Ok(tokens)
}
