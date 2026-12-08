// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Legacy `CMarshalMessage` codec and generic `RowSetCodec`.

use crate::error::NetError;
use byteorder::{LittleEndian, ReadBytesExt, WriteBytesExt};
use std::io::{Cursor, Read};

pub const HEADER_PREFIX_LEN: usize = 0x34; // 52 bytes
pub const FUNCTION_ID_OFFSET: usize = 0x34;
pub const ROW_COUNT_OFFSET: usize = 0x38;
pub const MIN_MARSHAL_LEN: usize = 0x3C; // 60 bytes

// Standard Token Definitions per G2 Specification
pub const TOKEN_STATUS: u16 = 0x1A; // 26
pub const TOKEN_SESSION_TOKEN: u16 = 7;
pub const TOKEN_ACCOUNT_ID: u16 = 10;
pub const TOKEN_CHAMPION_ROSTER: u16 = 100;
pub const TOKEN_WEAPON_DEVICES: u16 = 102;
pub const TOKEN_DECK_LOADOUTS: u16 = 105;
pub const TOKEN_MATCH_TICKET: u16 = 500;

// Legacy Pre-Capture Champion & Device Constants (aligned with immortal-core)
pub const CHAMPION_CASSIE: u32 = immortal_core::ChampionId::LEGACY_CASSIE.as_u32();
pub const CHAMPION_VIKTOR: u32 = immortal_core::ChampionId::LEGACY_VIKTOR.as_u32();
pub const CHAMPION_FERNANDO: u32 = immortal_core::ChampionId::LEGACY_FERNANDO.as_u32();

pub const DEVICE_FERNANDO_FLAME_LANCE: u32 = immortal_core::DeviceId::FERNANDO_FLAME_LANCE.as_u32();
pub const DECK_FERNANDO_STARTER: u32 = immortal_core::DeckId::FERNANDO_STARTER.as_u32();

// Type Identifiers
pub const TYPE_INTEGER: u8 = 0x05;
pub const TYPE_ROWSET_BLOB: u8 = 0x0A;
pub const TYPE_WCHAR_STRING: u8 = 0x0C;

// Function IDs
pub const FUNCTION_ID_SEND_LOGIN: u32 = 1001;
pub const FUNCTION_ID_ON_LOGIN_RESPONSE: u32 = 1002;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FieldValue {
    Integer(i32),
    WCharString(String),
    Blob(Vec<u8>),
}

impl FieldValue {
    pub fn type_id(&self) -> u8 {
        match self {
            Self::Integer(_) => TYPE_INTEGER,
            Self::Blob(_) => TYPE_ROWSET_BLOB,
            Self::WCharString(_) => TYPE_WCHAR_STRING,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarshalField {
    pub token_id: u16,
    pub value: FieldValue,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CMarshalMessage {
    pub header_prefix: [u8; HEADER_PREFIX_LEN],
    pub function_id: u32,
    pub fields: Vec<MarshalField>,
}

impl Default for CMarshalMessage {
    fn default() -> Self {
        Self {
            header_prefix: [0u8; HEADER_PREFIX_LEN],
            function_id: 0,
            fields: Vec::new(),
        }
    }
}

impl CMarshalMessage {
    pub fn new(function_id: u32) -> Self {
        Self {
            header_prefix: [0u8; HEADER_PREFIX_LEN],
            function_id,
            fields: Vec::new(),
        }
    }

    pub fn with_prefix(function_id: u32, header_prefix: [u8; HEADER_PREFIX_LEN]) -> Self {
        Self {
            header_prefix,
            function_id,
            fields: Vec::new(),
        }
    }

    pub fn add_field(&mut self, token_id: u16, value: FieldValue) {
        self.fields.push(MarshalField { token_id, value });
    }

    pub fn add_integer(&mut self, token_id: u16, value: i32) {
        self.add_field(token_id, FieldValue::Integer(value));
    }

    pub fn add_string(&mut self, token_id: u16, value: impl Into<String>) {
        self.add_field(token_id, FieldValue::WCharString(value.into()));
    }

    pub fn add_blob(&mut self, token_id: u16, value: Vec<u8>) {
        self.add_field(token_id, FieldValue::Blob(value));
    }

    pub fn get_field(&self, token_id: u16) -> Option<&MarshalField> {
        self.fields.iter().find(|f| f.token_id == token_id)
    }

    pub fn get_integer(&self, token_id: u16) -> Option<i32> {
        match self.get_field(token_id)?.value {
            FieldValue::Integer(val) => Some(val),
            _ => None,
        }
    }

    pub fn get_string(&self, token_id: u16) -> Option<&str> {
        match &self.get_field(token_id)?.value {
            FieldValue::WCharString(ref s) => Some(s.as_str()),
            _ => None,
        }
    }

    pub fn get_blob(&self, token_id: u16) -> Option<&[u8]> {
        match &self.get_field(token_id)?.value {
            FieldValue::Blob(ref b) => Some(b.as_slice()),
            _ => None,
        }
    }

    pub fn add_champion_roster(&mut self, entries: &[ChampionRosterEntry]) {
        self.add_field(TOKEN_CHAMPION_ROSTER, ChampionRosterEntry::to_blob(entries));
    }

    pub fn get_champion_roster(&self) -> Result<Option<Vec<ChampionRosterEntry>>, NetError> {
        match self.get_field(TOKEN_CHAMPION_ROSTER) {
            Some(field) => ChampionRosterEntry::from_blob(&field.value).map(Some),
            None => Ok(None),
        }
    }

    pub fn add_weapon_devices(&mut self, entries: &[DeviceEntry]) {
        self.add_field(TOKEN_WEAPON_DEVICES, DeviceEntry::to_blob(entries));
    }

    pub fn get_weapon_devices(&self) -> Result<Option<Vec<DeviceEntry>>, NetError> {
        match self.get_field(TOKEN_WEAPON_DEVICES) {
            Some(field) => DeviceEntry::from_blob(&field.value).map(Some),
            None => Ok(None),
        }
    }

    pub fn add_deck_loadouts(&mut self, entries: &[DeckEntry]) {
        self.add_field(TOKEN_DECK_LOADOUTS, DeckEntry::to_blob(entries));
    }

    pub fn get_deck_loadouts(&self) -> Result<Option<Vec<DeckEntry>>, NetError> {
        match self.get_field(TOKEN_DECK_LOADOUTS) {
            Some(field) => DeckEntry::from_blob(&field.value).map(Some),
            None => Ok(None),
        }
    }

    pub fn encode(&self) -> Result<Vec<u8>, NetError> {
        let mut out = Vec::with_capacity(MIN_MARSHAL_LEN + self.fields.len() * 16);
        out.extend_from_slice(&self.header_prefix);
        out.write_u32::<LittleEndian>(self.function_id)?;
        out.write_u32::<LittleEndian>(self.fields.len() as u32)?;

        for field in &self.fields {
            out.write_u16::<LittleEndian>(field.token_id)?;
            out.write_u8(field.value.type_id())?;
            match &field.value {
                FieldValue::Integer(val) => out.write_i32::<LittleEndian>(*val)?,
                FieldValue::WCharString(s) => {
                    let utf16_units: Vec<u16> = s.encode_utf16().collect();
                    out.write_u32::<LittleEndian>(utf16_units.len() as u32)?;
                    for unit in utf16_units {
                        out.write_u16::<LittleEndian>(unit)?;
                    }
                }
                FieldValue::Blob(blob) => {
                    out.write_u32::<LittleEndian>(blob.len() as u32)?;
                    out.extend_from_slice(blob);
                }
            }
        }
        Ok(out)
    }

    pub fn decode(data: &[u8]) -> Result<Self, NetError> {
        if data.len() < MIN_MARSHAL_LEN {
            return Err(NetError::Marshal(format!(
                "Data length {} is less than minimum marshal header size {}",
                data.len(),
                MIN_MARSHAL_LEN
            )));
        }

        let mut header_prefix = [0u8; HEADER_PREFIX_LEN];
        header_prefix.copy_from_slice(&data[..HEADER_PREFIX_LEN]);

        let remaining = &data[HEADER_PREFIX_LEN..];
        let mut cursor = Cursor::new(remaining);
        let function_id = cursor.read_u32::<LittleEndian>()?;
        let row_count = cursor.read_u32::<LittleEndian>()? as usize;

        if row_count > remaining.len() / 3 {
            return Err(NetError::Marshal(format!(
                "Invalid row_count {} for payload length {}",
                row_count,
                remaining.len()
            )));
        }

        let mut fields = Vec::with_capacity(row_count.min(1024));
        for _ in 0..row_count {
            let token_id = cursor.read_u16::<LittleEndian>()?;
            let type_id = cursor.read_u8()?;
            let value = match type_id {
                TYPE_INTEGER => FieldValue::Integer(cursor.read_i32::<LittleEndian>()?),
                TYPE_WCHAR_STRING => {
                    let char_count = cursor.read_u32::<LittleEndian>()? as usize;
                    let remaining_bytes =
                        (cursor.get_ref().len() as u64).saturating_sub(cursor.position()) as usize;
                    if char_count > 65535 || char_count * 2 > remaining_bytes {
                        return Err(NetError::Marshal(format!(
                            "Invalid char_count {} (remaining bytes {})",
                            char_count, remaining_bytes
                        )));
                    }
                    let mut utf16_units = Vec::with_capacity(char_count);
                    for _ in 0..char_count {
                        utf16_units.push(cursor.read_u16::<LittleEndian>()?);
                    }
                    let s = String::from_utf16(&utf16_units)
                        .map_err(|e| NetError::Marshal(format!("UTF-16 decoding error: {}", e)))?;
                    FieldValue::WCharString(s)
                }
                TYPE_ROWSET_BLOB => {
                    let blob_len = cursor.read_u32::<LittleEndian>()? as usize;
                    let remaining_bytes =
                        (cursor.get_ref().len() as u64).saturating_sub(cursor.position()) as usize;
                    if blob_len > remaining_bytes || blob_len > 1_000_000 {
                        return Err(NetError::Marshal(format!(
                            "Invalid blob_len {} (remaining bytes {})",
                            blob_len, remaining_bytes
                        )));
                    }
                    let mut blob = vec![0u8; blob_len];
                    cursor.read_exact(&mut blob)?;
                    FieldValue::Blob(blob)
                }
                other => {
                    return Err(NetError::UnexpectedFieldType {
                        expected: TYPE_INTEGER,
                        found: other,
                    });
                }
            };
            fields.push(MarshalField { token_id, value });
        }

        Ok(Self {
            header_prefix,
            function_id,
            fields,
        })
    }
}

/// Fixed-width rowset entry trait shared by [`RowSetCodec`].
pub trait RowSetEntry: Sized {
    const ENTRY_SIZE: usize;
    const LABEL: &'static str;

    fn write_entry(&self, out: &mut Vec<u8>);
    fn read_entry(data: &mut &[u8]) -> Result<Self, NetError>;
}

/// Generic codec eliminating duplicated encode/decode rowset loops.
pub struct RowSetCodec;

impl RowSetCodec {
    pub fn encode<T: RowSetEntry>(entries: &[T]) -> Vec<u8> {
        let mut buf = Vec::with_capacity(4 + entries.len() * T::ENTRY_SIZE);
        buf.extend_from_slice(&(entries.len() as u32).to_le_bytes());
        for entry in entries {
            entry.write_entry(&mut buf);
        }
        buf
    }

    pub fn decode<T: RowSetEntry>(mut data: &[u8]) -> Result<Vec<T>, NetError> {
        if data.len() < 4 {
            return Err(NetError::Marshal(format!(
                "{} rowset too short for count header",
                T::LABEL
            )));
        }
        let count = data.read_u32::<LittleEndian>()? as usize;
        let max_entries = data.len() / T::ENTRY_SIZE;
        if count > max_entries {
            return Err(NetError::Marshal(format!(
                "{} rowset count {} exceeds remaining payload capacity ({} bytes, max {} entries)",
                T::LABEL,
                count,
                data.len(),
                max_entries
            )));
        }
        let mut entries = Vec::with_capacity(count);
        for _ in 0..count {
            if data.len() < T::ENTRY_SIZE {
                return Err(NetError::Marshal(format!(
                    "{} rowset data truncated",
                    T::LABEL
                )));
            }
            entries.push(T::read_entry(&mut data)?);
        }
        Ok(entries)
    }

    pub fn to_blob<T: RowSetEntry>(entries: &[T]) -> FieldValue {
        FieldValue::Blob(Self::encode(entries))
    }

    pub fn from_blob<T: RowSetEntry>(value: &FieldValue) -> Result<Vec<T>, NetError> {
        match value {
            FieldValue::Blob(bytes) => Self::decode(bytes),
            _ => Err(NetError::UnexpectedFieldType {
                expected: TYPE_ROWSET_BLOB,
                found: value.type_id(),
            }),
        }
    }
}

/// Champion Roster Entry in `Token 100` (`ChampionRoster`).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ChampionRosterEntry {
    pub champion_id: u32,
    pub owned: bool,
}

impl RowSetEntry for ChampionRosterEntry {
    const ENTRY_SIZE: usize = 5;
    const LABEL: &'static str = "ChampionRoster";

    fn write_entry(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.champion_id.to_le_bytes());
        out.push(u8::from(self.owned));
    }

    fn read_entry(data: &mut &[u8]) -> Result<Self, NetError> {
        if data.len() < Self::ENTRY_SIZE {
            return Err(NetError::Marshal(
                "ChampionRosterEntry requires at least 5 bytes".into(),
            ));
        }
        let champion_id = data.read_u32::<LittleEndian>()?;
        let owned = data.read_u8()? != 0;
        Ok(Self { champion_id, owned })
    }
}

impl ChampionRosterEntry {
    pub fn new(champion_id: u32, owned: bool) -> Self {
        Self { champion_id, owned }
    }
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut buf = Vec::with_capacity(Self::ENTRY_SIZE);
        self.write_entry(&mut buf);
        buf
    }
    pub fn from_bytes(mut data: &[u8]) -> Result<Self, NetError> {
        Self::read_entry(&mut data)
    }
    pub fn encode_row_set(entries: &[Self]) -> Vec<u8> {
        RowSetCodec::encode(entries)
    }
    pub fn decode_row_set(data: &[u8]) -> Result<Vec<Self>, NetError> {
        RowSetCodec::decode(data)
    }
    pub fn to_blob(entries: &[Self]) -> FieldValue {
        RowSetCodec::to_blob(entries)
    }
    pub fn from_blob(value: &FieldValue) -> Result<Vec<Self>, NetError> {
        RowSetCodec::from_blob(value)
    }
}

/// Weapon Device Entry in `Token 102` (`WeaponDevices`).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DeviceEntry {
    pub device_id: u32,
    pub champion_id: u32,
}

impl RowSetEntry for DeviceEntry {
    const ENTRY_SIZE: usize = 8;
    const LABEL: &'static str = "WeaponDevices";

    fn write_entry(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.device_id.to_le_bytes());
        out.extend_from_slice(&self.champion_id.to_le_bytes());
    }

    fn read_entry(data: &mut &[u8]) -> Result<Self, NetError> {
        if data.len() < Self::ENTRY_SIZE {
            return Err(NetError::Marshal(
                "DeviceEntry requires at least 8 bytes".into(),
            ));
        }
        Ok(Self {
            device_id: data.read_u32::<LittleEndian>()?,
            champion_id: data.read_u32::<LittleEndian>()?,
        })
    }
}

impl DeviceEntry {
    pub fn new(device_id: u32, champion_id: u32) -> Self {
        Self {
            device_id,
            champion_id,
        }
    }
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut buf = Vec::with_capacity(Self::ENTRY_SIZE);
        self.write_entry(&mut buf);
        buf
    }
    pub fn from_bytes(mut data: &[u8]) -> Result<Self, NetError> {
        Self::read_entry(&mut data)
    }
    pub fn encode_row_set(entries: &[Self]) -> Vec<u8> {
        RowSetCodec::encode(entries)
    }
    pub fn decode_row_set(data: &[u8]) -> Result<Vec<Self>, NetError> {
        RowSetCodec::decode(data)
    }
    pub fn to_blob(entries: &[Self]) -> FieldValue {
        RowSetCodec::to_blob(entries)
    }
    pub fn from_blob(value: &FieldValue) -> Result<Vec<Self>, NetError> {
        RowSetCodec::from_blob(value)
    }
}

/// Deck Loadout Entry in `Token 105` (`DeckLoadouts`).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DeckEntry {
    pub deck_id: u32,
    pub champion_id: u32,
}

impl RowSetEntry for DeckEntry {
    const ENTRY_SIZE: usize = 8;
    const LABEL: &'static str = "DeckLoadouts";

    fn write_entry(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.deck_id.to_le_bytes());
        out.extend_from_slice(&self.champion_id.to_le_bytes());
    }

    fn read_entry(data: &mut &[u8]) -> Result<Self, NetError> {
        if data.len() < Self::ENTRY_SIZE {
            return Err(NetError::Marshal(
                "DeckEntry requires at least 8 bytes".into(),
            ));
        }
        Ok(Self {
            deck_id: data.read_u32::<LittleEndian>()?,
            champion_id: data.read_u32::<LittleEndian>()?,
        })
    }
}

impl DeckEntry {
    pub fn new(deck_id: u32, champion_id: u32) -> Self {
        Self {
            deck_id,
            champion_id,
        }
    }
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut buf = Vec::with_capacity(Self::ENTRY_SIZE);
        self.write_entry(&mut buf);
        buf
    }
    pub fn from_bytes(mut data: &[u8]) -> Result<Self, NetError> {
        Self::read_entry(&mut data)
    }
    pub fn encode_row_set(entries: &[Self]) -> Vec<u8> {
        RowSetCodec::encode(entries)
    }
    pub fn decode_row_set(data: &[u8]) -> Result<Vec<Self>, NetError> {
        RowSetCodec::decode(data)
    }
    pub fn to_blob(entries: &[Self]) -> FieldValue {
        RowSetCodec::to_blob(entries)
    }
    pub fn from_blob(value: &FieldValue) -> Result<Vec<Self>, NetError> {
        RowSetCodec::from_blob(value)
    }
}
