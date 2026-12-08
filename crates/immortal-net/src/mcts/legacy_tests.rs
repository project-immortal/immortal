// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Unit tests for legacy `CMarshalMessage`, `RowSetCodec`, `LoginRequest`, and `LoginResponse`.

use super::*;
use crate::error::NetError;

#[test]
fn test_marshal_message_roundtrip() {
    let mut msg = CMarshalMessage::new(FUNCTION_ID_SEND_LOGIN);
    msg.add_integer(TOKEN_STATUS, 0);
    msg.add_integer(TOKEN_ACCOUNT_ID, 10001);
    msg.add_string(TOKEN_SESSION_TOKEN, "TEST-SESSION-12345");
    msg.add_blob(TOKEN_MATCH_TICKET, vec![1, 2, 3, 4, 5]);

    let encoded = msg.encode().unwrap();
    assert!(encoded.len() >= MIN_MARSHAL_LEN);

    let decoded = CMarshalMessage::decode(&encoded).unwrap();
    assert_eq!(decoded.function_id, FUNCTION_ID_SEND_LOGIN);
    assert_eq!(decoded.fields.len(), 4);
    assert_eq!(decoded.get_integer(TOKEN_STATUS), Some(0));
    assert_eq!(decoded.get_integer(TOKEN_ACCOUNT_ID), Some(10001));
    assert_eq!(
        decoded.get_string(TOKEN_SESSION_TOKEN),
        Some("TEST-SESSION-12345")
    );
    assert_eq!(
        decoded.get_blob(TOKEN_MATCH_TICKET),
        Some(&[1, 2, 3, 4, 5][..])
    );
}

#[test]
fn test_match_ticket_roundtrip() {
    let ticket = MatchTicket::new("127.0.0.1", 7777, "DEV-TICKET-ABC-XYZ");
    let bytes = ticket.to_bytes();
    let decoded = MatchTicket::from_bytes(&bytes).unwrap();
    assert_eq!(ticket, decoded);
}

#[test]
fn test_login_response_roundtrip() {
    let ticket = MatchTicket::new("127.0.0.1", 7777, "MOCK-ROUTING-TICKET");
    let response = LoginResponse::new(10001, "IMMORTAL-DEV-SESSION-TICKET", ticket);

    let encoded = response.to_bytes().unwrap();
    let decoded = LoginResponse::from_bytes(&encoded).unwrap();

    assert_eq!(response, decoded);
}

#[test]
fn test_login_request_roundtrip() {
    let req = LoginRequest::new("8.1.5839.0", "PLATFORM_TOKEN_DEV", "INT");
    let encoded = req.to_bytes().unwrap();
    let decoded = LoginRequest::from_bytes(&encoded).unwrap();

    assert_eq!(req.client_version, decoded.client_version);
    assert_eq!(req.platform_token, decoded.platform_token);
    assert_eq!(req.language, decoded.language);
}

#[test]
fn test_champion_roster_roundtrip() {
    let entries = vec![
        ChampionRosterEntry::new(CHAMPION_FERNANDO, true),
        ChampionRosterEntry::new(CHAMPION_CASSIE, true),
        ChampionRosterEntry::new(CHAMPION_VIKTOR, false),
        ChampionRosterEntry::new(9999, true),
    ];

    let bytes = ChampionRosterEntry::encode_row_set(&entries);
    let decoded = ChampionRosterEntry::decode_row_set(&bytes).unwrap();
    assert_eq!(entries, decoded);

    let single = ChampionRosterEntry::new(CHAMPION_FERNANDO, true);
    let single_bytes = single.to_bytes();
    assert_eq!(single_bytes.len(), 5);
    assert_eq!(
        ChampionRosterEntry::from_bytes(&single_bytes).unwrap(),
        single
    );

    let empty: Vec<ChampionRosterEntry> = Vec::new();
    let empty_bytes = ChampionRosterEntry::encode_row_set(&empty);
    assert_eq!(empty_bytes.len(), 4);
    assert_eq!(
        ChampionRosterEntry::decode_row_set(&empty_bytes).unwrap(),
        empty
    );
}

#[test]
fn test_device_entry_roundtrip() {
    let entries = vec![
        DeviceEntry::new(DEVICE_FERNANDO_FLAME_LANCE, CHAMPION_FERNANDO),
        DeviceEntry::new(20001, CHAMPION_CASSIE),
    ];

    let bytes = DeviceEntry::encode_row_set(&entries);
    assert_eq!(DeviceEntry::decode_row_set(&bytes).unwrap(), entries);

    let single = DeviceEntry::new(DEVICE_FERNANDO_FLAME_LANCE, CHAMPION_FERNANDO);
    let single_bytes = single.to_bytes();
    assert_eq!(single_bytes.len(), 8);
    assert_eq!(DeviceEntry::from_bytes(&single_bytes).unwrap(), single);

    let empty: Vec<DeviceEntry> = Vec::new();
    let empty_bytes = DeviceEntry::encode_row_set(&empty);
    assert_eq!(empty_bytes.len(), 4);
    assert_eq!(DeviceEntry::decode_row_set(&empty_bytes).unwrap(), empty);
}

#[test]
fn test_deck_entry_roundtrip() {
    let entries = vec![
        DeckEntry::new(DECK_FERNANDO_STARTER, CHAMPION_FERNANDO),
        DeckEntry::new(30001, CHAMPION_VIKTOR),
    ];

    let bytes = DeckEntry::encode_row_set(&entries);
    assert_eq!(DeckEntry::decode_row_set(&bytes).unwrap(), entries);

    let single = DeckEntry::new(DECK_FERNANDO_STARTER, CHAMPION_FERNANDO);
    let single_bytes = single.to_bytes();
    assert_eq!(single_bytes.len(), 8);
    assert_eq!(DeckEntry::from_bytes(&single_bytes).unwrap(), single);

    let empty: Vec<DeckEntry> = Vec::new();
    let empty_bytes = DeckEntry::encode_row_set(&empty);
    assert_eq!(empty_bytes.len(), 4);
    assert_eq!(DeckEntry::decode_row_set(&empty_bytes).unwrap(), empty);
}

#[test]
fn test_default_inventory() {
    let (champions, devices, decks) = create_default_inventory();
    assert_eq!(champions.len(), 3);
    assert!(champions
        .iter()
        .any(|c| c.champion_id == CHAMPION_FERNANDO && c.owned));
    assert!(champions
        .iter()
        .any(|c| c.champion_id == CHAMPION_CASSIE && c.owned));
    assert!(champions
        .iter()
        .any(|c| c.champion_id == CHAMPION_VIKTOR && c.owned));

    assert_eq!(devices.len(), 1);
    assert_eq!(devices[0].device_id, DEVICE_FERNANDO_FLAME_LANCE);
    assert_eq!(devices[0].champion_id, CHAMPION_FERNANDO);

    assert_eq!(decks.len(), 1);
    assert_eq!(decks[0].deck_id, DECK_FERNANDO_STARTER);
    assert_eq!(decks[0].champion_id, CHAMPION_FERNANDO);
}

#[test]
fn test_inventory_response_roundtrip() {
    let inv = InventoryResponse::default_inventory();
    let encoded = inv.to_bytes().unwrap();
    assert_eq!(InventoryResponse::from_bytes(&encoded).unwrap(), inv);

    let empty_inv = InventoryResponse::new(Vec::new(), Vec::new(), Vec::new());
    let encoded_empty = empty_inv.to_bytes().unwrap();
    assert_eq!(
        InventoryResponse::from_bytes(&encoded_empty).unwrap(),
        empty_inv
    );
}

#[test]
fn test_login_response_backwards_compatibility() {
    let mut msg = CMarshalMessage::new(FUNCTION_ID_ON_LOGIN_RESPONSE);
    msg.add_integer(TOKEN_STATUS, 0);
    msg.add_integer(TOKEN_ACCOUNT_ID, 8302401);
    msg.add_string(TOKEN_SESSION_TOKEN, "LEGACY_SESSION");
    let ticket = MatchTicket::new("127.0.0.1", 7777, "LEGACY_TICKET");
    msg.add_blob(TOKEN_MATCH_TICKET, ticket.to_bytes());

    let encoded = msg.encode().unwrap();
    let decoded = LoginResponse::from_bytes(&encoded).unwrap();

    assert_eq!(decoded.status, 0);
    assert_eq!(decoded.account_id, 8302401);
    assert_eq!(decoded.session_token, "LEGACY_SESSION");
    assert_eq!(decoded.match_ticket, ticket);
    assert!(decoded.champion_roster.is_empty());
    assert!(decoded.weapon_devices.is_empty());
    assert!(decoded.deck_loadouts.is_empty());
}

#[test]
fn test_login_response_with_custom_inventory() {
    let ticket = MatchTicket::new("10.0.0.1", 7777, "CUSTOM_TICKET");
    let custom_champions = vec![ChampionRosterEntry::new(CHAMPION_FERNANDO, true)];
    let custom_devices = vec![DeviceEntry::new(
        DEVICE_FERNANDO_FLAME_LANCE,
        CHAMPION_FERNANDO,
    )];
    let custom_decks = vec![DeckEntry::new(DECK_FERNANDO_STARTER, CHAMPION_FERNANDO)];

    let response = LoginResponse::with_inventory(
        99999,
        "CUSTOM_SESSION",
        ticket,
        custom_champions.clone(),
        custom_devices.clone(),
        custom_decks.clone(),
    );

    let encoded = response.to_bytes().unwrap();
    let decoded = LoginResponse::from_bytes(&encoded).unwrap();

    assert_eq!(decoded.account_id, 99999);
    assert_eq!(decoded.session_token, "CUSTOM_SESSION");
    assert_eq!(decoded.champion_roster, custom_champions);
    assert_eq!(decoded.weapon_devices, custom_devices);
    assert_eq!(decoded.deck_loadouts, custom_decks);
}

#[test]
fn test_marshal_message_inventory_helpers() {
    let mut msg = CMarshalMessage::new(FUNCTION_ID_ON_LOGIN_RESPONSE);
    let (champions, devices, decks) = create_default_inventory();

    msg.add_champion_roster(&champions);
    msg.add_weapon_devices(&devices);
    msg.add_deck_loadouts(&decks);

    assert_eq!(msg.get_champion_roster().unwrap(), Some(champions));
    assert_eq!(msg.get_weapon_devices().unwrap(), Some(devices));
    assert_eq!(msg.get_deck_loadouts().unwrap(), Some(decks));
}

#[test]
fn test_corrupted_rowsets_handling() {
    assert!(ChampionRosterEntry::decode_row_set(&[0u8, 1u8]).is_err());
    assert!(DeviceEntry::decode_row_set(&[0u8, 1u8]).is_err());
    assert!(DeckEntry::decode_row_set(&[0u8, 1u8]).is_err());

    let count_one = 1u32.to_le_bytes();
    assert!(ChampionRosterEntry::decode_row_set(&count_one).is_err());
    assert!(DeviceEntry::decode_row_set(&count_one).is_err());
    assert!(DeckEntry::decode_row_set(&count_one).is_err());

    assert!(ChampionRosterEntry::from_bytes(&[1, 2, 3]).is_err());
    assert!(DeviceEntry::from_bytes(&[1, 2, 3, 4]).is_err());
    assert!(DeckEntry::from_bytes(&[1, 2, 3, 4]).is_err());
}

#[test]
fn test_rowset_malicious_u32_max_length_rejected_without_oom() {
    let mut evil_header = Vec::with_capacity(12);
    evil_header.extend_from_slice(&u32::MAX.to_le_bytes());
    evil_header.extend_from_slice(&[0xAA; 8]);

    assert!(matches!(
        ChampionRosterEntry::decode_row_set(&evil_header),
        Err(NetError::Marshal(_))
    ));
    assert!(matches!(
        DeviceEntry::decode_row_set(&evil_header),
        Err(NetError::Marshal(_))
    ));
    assert!(matches!(
        DeckEntry::decode_row_set(&evil_header),
        Err(NetError::Marshal(_))
    ));

    let mut small_payload = Vec::from(3u32.to_le_bytes());
    small_payload.extend_from_slice(&[0u8; 8]);
    assert!(matches!(
        ChampionRosterEntry::decode_row_set(&small_payload),
        Err(NetError::Marshal(_))
    ));
    assert!(matches!(
        DeviceEntry::decode_row_set(&small_payload),
        Err(NetError::Marshal(_))
    ));
    assert!(matches!(
        DeckEntry::decode_row_set(&small_payload),
        Err(NetError::Marshal(_))
    ));
}
