// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Legacy `LoginRequest`, `LoginResponse`, `InventoryResponse`, and `MatchTicket` codecs.

use crate::error::NetError;
use crate::mcts::legacy_marshal::{
    CMarshalMessage, ChampionRosterEntry, DeckEntry, DeviceEntry, CHAMPION_CASSIE,
    CHAMPION_FERNANDO, CHAMPION_VIKTOR, DECK_FERNANDO_STARTER, DEVICE_FERNANDO_FLAME_LANCE,
    FUNCTION_ID_ON_LOGIN_RESPONSE, FUNCTION_ID_SEND_LOGIN, TOKEN_ACCOUNT_ID, TOKEN_MATCH_TICKET,
    TOKEN_SESSION_TOKEN, TOKEN_STATUS,
};
use byteorder::{LittleEndian, ReadBytesExt, WriteBytesExt};

/// Dedicated Server Routing Ticket.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct MatchTicket {
    pub server_host: String,
    pub server_port: u16,
    pub ticket: String,
}

impl MatchTicket {
    pub fn new(
        server_host: impl Into<String>,
        server_port: u16,
        ticket: impl Into<String>,
    ) -> Self {
        Self {
            server_host: server_host.into(),
            server_port,
            ticket: ticket.into(),
        }
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut buf = Vec::new();
        let host_bytes = self.server_host.as_bytes();
        let _ = buf.write_u16::<LittleEndian>(host_bytes.len() as u16);
        buf.extend_from_slice(host_bytes);
        let _ = buf.write_u16::<LittleEndian>(self.server_port);
        let ticket_bytes = self.ticket.as_bytes();
        let _ = buf.write_u16::<LittleEndian>(ticket_bytes.len() as u16);
        buf.extend_from_slice(ticket_bytes);
        buf
    }

    pub fn from_bytes(mut data: &[u8]) -> Result<Self, NetError> {
        if data.len() < 2 {
            return Err(NetError::Marshal(
                "MatchTicket payload too short for host length".into(),
            ));
        }
        let host_len = data.read_u16::<LittleEndian>()? as usize;
        if data.len() < host_len + 2 {
            return Err(NetError::Marshal(
                "MatchTicket payload too short for host name".into(),
            ));
        }
        let server_host = String::from_utf8(data[..host_len].to_vec())
            .map_err(|e| NetError::Marshal(format!("Invalid UTF-8 in MatchTicket host: {}", e)))?;
        data = &data[host_len..];

        let server_port = data.read_u16::<LittleEndian>()?;
        if data.len() < 2 {
            return Err(NetError::Marshal(
                "MatchTicket payload too short for ticket length".into(),
            ));
        }
        let ticket_len = data.read_u16::<LittleEndian>()? as usize;
        if data.len() < ticket_len {
            return Err(NetError::Marshal(
                "MatchTicket payload too short for ticket string".into(),
            ));
        }
        let ticket = String::from_utf8(data[..ticket_len].to_vec()).map_err(|e| {
            NetError::Marshal(format!("Invalid UTF-8 in MatchTicket ticket: {}", e))
        })?;

        Ok(Self {
            server_host,
            server_port,
            ticket,
        })
    }
}

/// Cleanroom Login Request packet.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct LoginRequest {
    pub client_version: String,
    pub platform_token: String,
    pub language: String,
}

impl LoginRequest {
    pub fn new(
        client_version: impl Into<String>,
        platform_token: impl Into<String>,
        language: impl Into<String>,
    ) -> Self {
        Self {
            client_version: client_version.into(),
            platform_token: platform_token.into(),
            language: language.into(),
        }
    }

    pub fn to_marshal_message(&self) -> CMarshalMessage {
        let mut msg = CMarshalMessage::new(FUNCTION_ID_SEND_LOGIN);
        msg.add_string(1, &self.client_version);
        msg.add_string(2, &self.platform_token);
        msg.add_string(3, &self.language);
        msg
    }

    pub fn from_marshal_message(msg: &CMarshalMessage) -> Result<Self, NetError> {
        let client_version = msg.get_string(1).unwrap_or("8.1.5839.0").to_string();
        let platform_token = msg
            .get_string(2)
            .unwrap_or("DEV_OFFLINE_BYPASS")
            .to_string();
        let language = msg.get_string(3).unwrap_or("INT").to_string();
        Ok(Self {
            client_version,
            platform_token,
            language,
        })
    }

    pub fn to_bytes(&self) -> Result<Vec<u8>, NetError> {
        self.to_marshal_message().encode()
    }

    pub fn from_bytes(data: &[u8]) -> Result<Self, NetError> {
        Self::from_marshal_message(&CMarshalMessage::decode(data)?)
    }
}

/// Helper creating standard inventory rowsets with Fernando, Cassie, and Viktor unlocked.
pub fn create_default_inventory() -> (Vec<ChampionRosterEntry>, Vec<DeviceEntry>, Vec<DeckEntry>) {
    let champions = vec![
        ChampionRosterEntry::new(CHAMPION_FERNANDO, true),
        ChampionRosterEntry::new(CHAMPION_CASSIE, true),
        ChampionRosterEntry::new(CHAMPION_VIKTOR, true),
    ];
    let devices = vec![DeviceEntry::new(
        DEVICE_FERNANDO_FLAME_LANCE,
        CHAMPION_FERNANDO,
    )];
    let decks = vec![DeckEntry::new(DECK_FERNANDO_STARTER, CHAMPION_FERNANDO)];
    (champions, devices, decks)
}

/// Cleanroom Inventory Response payload.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct InventoryResponse {
    pub champion_roster: Vec<ChampionRosterEntry>,
    pub weapon_devices: Vec<DeviceEntry>,
    pub deck_loadouts: Vec<DeckEntry>,
}

impl Default for InventoryResponse {
    fn default() -> Self {
        Self::default_inventory()
    }
}

impl InventoryResponse {
    pub fn new(
        champion_roster: Vec<ChampionRosterEntry>,
        weapon_devices: Vec<DeviceEntry>,
        deck_loadouts: Vec<DeckEntry>,
    ) -> Self {
        Self {
            champion_roster,
            weapon_devices,
            deck_loadouts,
        }
    }

    pub fn default_inventory() -> Self {
        let (champion_roster, weapon_devices, deck_loadouts) = create_default_inventory();
        Self {
            champion_roster,
            weapon_devices,
            deck_loadouts,
        }
    }

    pub fn to_marshal_message(&self) -> CMarshalMessage {
        let mut msg = CMarshalMessage::new(FUNCTION_ID_ON_LOGIN_RESPONSE);
        msg.add_champion_roster(&self.champion_roster);
        msg.add_weapon_devices(&self.weapon_devices);
        msg.add_deck_loadouts(&self.deck_loadouts);
        msg
    }

    pub fn from_marshal_message(msg: &CMarshalMessage) -> Result<Self, NetError> {
        Ok(Self {
            champion_roster: msg.get_champion_roster()?.unwrap_or_default(),
            weapon_devices: msg.get_weapon_devices()?.unwrap_or_default(),
            deck_loadouts: msg.get_deck_loadouts()?.unwrap_or_default(),
        })
    }

    pub fn to_bytes(&self) -> Result<Vec<u8>, NetError> {
        self.to_marshal_message().encode()
    }

    pub fn from_bytes(data: &[u8]) -> Result<Self, NetError> {
        Self::from_marshal_message(&CMarshalMessage::decode(data)?)
    }
}

/// Cleanroom Login Response packet (`OnLoginResponse`).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct LoginResponse {
    pub status: i32,
    pub account_id: i32,
    pub session_token: String,
    pub match_ticket: MatchTicket,
    pub champion_roster: Vec<ChampionRosterEntry>,
    pub weapon_devices: Vec<DeviceEntry>,
    pub deck_loadouts: Vec<DeckEntry>,
}

impl LoginResponse {
    pub fn new(
        account_id: i32,
        session_token: impl Into<String>,
        match_ticket: MatchTicket,
    ) -> Self {
        let (champion_roster, weapon_devices, deck_loadouts) = create_default_inventory();
        Self {
            status: 0,
            account_id,
            session_token: session_token.into(),
            match_ticket,
            champion_roster,
            weapon_devices,
            deck_loadouts,
        }
    }

    pub fn with_inventory(
        account_id: i32,
        session_token: impl Into<String>,
        match_ticket: MatchTicket,
        champion_roster: Vec<ChampionRosterEntry>,
        weapon_devices: Vec<DeviceEntry>,
        deck_loadouts: Vec<DeckEntry>,
    ) -> Self {
        Self {
            status: 0,
            account_id,
            session_token: session_token.into(),
            match_ticket,
            champion_roster,
            weapon_devices,
            deck_loadouts,
        }
    }

    pub fn to_marshal_message(&self) -> CMarshalMessage {
        let mut msg = CMarshalMessage::new(FUNCTION_ID_ON_LOGIN_RESPONSE);
        msg.add_integer(TOKEN_STATUS, self.status);
        msg.add_integer(TOKEN_ACCOUNT_ID, self.account_id);
        msg.add_string(TOKEN_SESSION_TOKEN, &self.session_token);
        msg.add_blob(TOKEN_MATCH_TICKET, self.match_ticket.to_bytes());
        msg.add_champion_roster(&self.champion_roster);
        msg.add_weapon_devices(&self.weapon_devices);
        msg.add_deck_loadouts(&self.deck_loadouts);
        msg
    }

    pub fn from_marshal_message(msg: &CMarshalMessage) -> Result<Self, NetError> {
        let status = msg
            .get_integer(TOKEN_STATUS)
            .ok_or_else(|| NetError::Marshal("Missing Status token in LoginResponse".into()))?;
        let account_id = msg
            .get_integer(TOKEN_ACCOUNT_ID)
            .ok_or_else(|| NetError::Marshal("Missing AccountId token in LoginResponse".into()))?;
        let session_token = msg
            .get_string(TOKEN_SESSION_TOKEN)
            .ok_or_else(|| NetError::Marshal("Missing SessionToken token in LoginResponse".into()))?
            .to_string();
        let ticket_blob = msg.get_blob(TOKEN_MATCH_TICKET).ok_or_else(|| {
            NetError::Marshal("Missing MatchTicket token in LoginResponse".into())
        })?;
        let match_ticket = MatchTicket::from_bytes(ticket_blob)?;

        Ok(Self {
            status,
            account_id,
            session_token,
            match_ticket,
            champion_roster: msg.get_champion_roster()?.unwrap_or_default(),
            weapon_devices: msg.get_weapon_devices()?.unwrap_or_default(),
            deck_loadouts: msg.get_deck_loadouts()?.unwrap_or_default(),
        })
    }

    pub fn to_bytes(&self) -> Result<Vec<u8>, NetError> {
        self.to_marshal_message().encode()
    }

    pub fn from_bytes(data: &[u8]) -> Result<Self, NetError> {
        Self::from_marshal_message(&CMarshalMessage::decode(data)?)
    }
}
