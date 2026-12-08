// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! UDP `NMT_MarshalPackage (0x27)` cleanroom `CMarshal` encoders (`CAP-05` / Flight 039).

/// UDP `NMT_MarshalPackage (0x27)` `CMarshal` function ID for `SEND_INVENTORY` (`CAP-05` Seq 35).
pub const FUNCTION_ID_SEND_INVENTORY: u32 = 0x94CA_C4E2;

/// UDP `NMT_MarshalPackage (0x27)` `CMarshal` function ID for `COMBAT_MESSAGE` (`CAP-05` Seq 37-39).
pub const FUNCTION_ID_COMBAT_MESSAGE: u32 = 0xFC69_8645;

/// Single inventory row serialized inside `SEND_INVENTORY (0x94CA_C4E2)` `DATA_SET (0x00F2)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InventoryMarshalRow {
    pub item_id: u16,
    pub device_instance_id: u8,
    pub equipped_slot_value_id: u16,
    pub inventory_id: i64,
}

/// Encodes an unshifted `SEND_INVENTORY (0x94CA_C4E2)` `CMarshal` payload for `NMT_MarshalPackage (0x27)`.
pub fn encode_send_inventory_marshal(pawn_id: u8, rows: &[InventoryMarshalRow]) -> Vec<u8> {
    let mut payload = Vec::with_capacity(18 + rows.len() * 33);
    payload.push(0x00); // CMarshal packet flag
    payload.extend_from_slice(&FUNCTION_ID_SEND_INVENTORY.to_le_bytes());
    payload.extend_from_slice(&2u16.to_le_bytes()); // TopLevelFieldCount = 2

    // Field #1: count=1, group=0x60 (ROWSET), token=0x00f2 (DATA_SET)
    payload.extend_from_slice(&[0x01, 0x60, 0xf2, 0x00]);
    payload.extend_from_slice(&(rows.len() as u16).to_le_bytes());

    for row in rows {
        payload.extend_from_slice(&6u16.to_le_bytes()); // ColumnCount = 6

        if row.equipped_slot_value_id <= u8::MAX as u16 {
            // Group 0x10 (1B ints): 4 fields (INV_REPLICATION_STATE, INSTANCE_COUNT, EQUIPPED_SLOT_VALUE_ID, DEVICE_ID)
            payload.extend_from_slice(&[0x04, 0x10]);
            payload.extend_from_slice(&0x0261u16.to_le_bytes());
            payload.extend_from_slice(&0x0254u16.to_le_bytes());
            payload.extend_from_slice(&0x01eau16.to_le_bytes());
            payload.extend_from_slice(&0x01b4u16.to_le_bytes());
            payload.push(1);
            payload.push(1);
            payload.push(row.equipped_slot_value_id as u8);
            payload.push(row.device_instance_id);

            // Group 0x20 (2B ints): 1 field (ITEM_ID)
            payload.extend_from_slice(&[0x01, 0x20]);
            payload.extend_from_slice(&0x0268u16.to_le_bytes());
            payload.extend_from_slice(&row.item_id.to_le_bytes());
        } else {
            // Group 0x10 (1B ints): 3 fields (INV_REPLICATION_STATE, INSTANCE_COUNT, DEVICE_ID)
            payload.extend_from_slice(&[0x03, 0x10]);
            payload.extend_from_slice(&0x0261u16.to_le_bytes());
            payload.extend_from_slice(&0x0254u16.to_le_bytes());
            payload.extend_from_slice(&0x01b4u16.to_le_bytes());
            payload.push(1);
            payload.push(1);
            payload.push(row.device_instance_id);

            // Group 0x20 (2B ints): 2 fields (ITEM_ID, EQUIPPED_SLOT_VALUE_ID)
            payload.extend_from_slice(&[0x02, 0x20]);
            payload.extend_from_slice(&0x0268u16.to_le_bytes());
            payload.extend_from_slice(&0x01eau16.to_le_bytes());
            payload.extend_from_slice(&row.item_id.to_le_bytes());
            payload.extend_from_slice(&row.equipped_slot_value_id.to_le_bytes());
        }

        // Group 0x40 (8B ints): 1 field (INVENTORY_ID)
        payload.extend_from_slice(&[0x01, 0x40]);
        payload.extend_from_slice(&0x025eu16.to_le_bytes());
        payload.extend_from_slice(&row.inventory_id.to_le_bytes());
    }

    // Field #2: count=1, group=0x10 (1B), token=0x0327 (PAWN_ID), value=pawn_id
    payload.extend_from_slice(&[0x01, 0x10, 0x27, 0x03, pawn_id]);
    payload
}

/// 44-byte `BIN_BLOB` payload carried inside `COMBAT_MESSAGE (0xFC69_8645)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CombatMessagePayload {
    pub combat_msg_type: u32,
    pub reserved_0: u32,
    pub loc_x: i16,
    pub loc_y: i16,
    pub instigator_pawn_id: i16,
    pub instigator_kind: u8,
    pub instigator_pad: u8,
    pub attacker_pawn_id: i16,
    pub attacker_kind: u8,
    pub attacker_pad: u8,
    pub target_pawn_id: i16,
    pub target_owner_pawn_id: i16,
    pub damage: i16,
    pub secondary_damage: i16,
    pub damage_flags: u8,
    pub sentinel: [u8; 3],
    pub device_id: u32,
    pub effect_id: u32,
    pub reserved_1: u32,
}

impl CombatMessagePayload {
    /// Constructs a `CombatMessagePayload` matching `CAP-05` hit telemetry defaults (`combat_msg_type=10963`, `effect_id=15207`).
    pub fn hit(
        loc_x: i16,
        loc_y: i16,
        source_pawn_id: i16,
        target_pawn_id: i16,
        damage: i16,
        device_id: u32,
    ) -> Self {
        Self {
            combat_msg_type: 10963,
            reserved_0: 0,
            loc_x,
            loc_y,
            instigator_pawn_id: source_pawn_id,
            instigator_kind: 0,
            instigator_pad: 0,
            attacker_pawn_id: source_pawn_id,
            attacker_kind: 0,
            attacker_pad: 0,
            target_pawn_id,
            target_owner_pawn_id: target_pawn_id,
            damage,
            secondary_damage: 0,
            damage_flags: 0,
            sentinel: [0xff, 0xff, 0xff],
            device_id,
            effect_id: 15207,
            reserved_1: 0,
        }
    }
}

/// Encodes a 59-byte unshifted `COMBAT_MESSAGE (0xFC69_8645)` `CMarshal` payload (`15B` envelope + `44B` `BIN_BLOB`).
pub fn encode_combat_message_marshal(msg: &CombatMessagePayload) -> Vec<u8> {
    let mut payload = Vec::with_capacity(59);
    // 15B outer CMarshal envelope
    payload.push(0x00); // CMarshal packet flag
    payload.extend_from_slice(&FUNCTION_ID_COMBAT_MESSAGE.to_le_bytes());
    payload.extend_from_slice(&1u16.to_le_bytes()); // TopLevelFieldCount = 1
    payload.extend_from_slice(&[0x01, 0x80, 0x67, 0x00]); // count=1, group=0x80 (blob), token=0x0067 (BIN_BLOB)
    payload.extend_from_slice(&46u16.to_le_bytes()); // 2B subheader + 44B payload
    payload.extend_from_slice(&[0x01, 0x01]); // subheader / blob type flags

    // 44B BIN_BLOB
    payload.extend_from_slice(&msg.combat_msg_type.to_le_bytes());
    payload.extend_from_slice(&msg.reserved_0.to_le_bytes());
    payload.extend_from_slice(&msg.loc_x.to_le_bytes());
    payload.extend_from_slice(&msg.loc_y.to_le_bytes());
    payload.extend_from_slice(&msg.instigator_pawn_id.to_le_bytes());
    payload.push(msg.instigator_kind);
    payload.push(msg.instigator_pad);
    payload.extend_from_slice(&msg.attacker_pawn_id.to_le_bytes());
    payload.push(msg.attacker_kind);
    payload.push(msg.attacker_pad);
    payload.extend_from_slice(&msg.target_pawn_id.to_le_bytes());
    payload.extend_from_slice(&msg.target_owner_pawn_id.to_le_bytes());
    payload.extend_from_slice(&msg.damage.to_le_bytes());
    payload.extend_from_slice(&msg.secondary_damage.to_le_bytes());
    payload.push(msg.damage_flags);
    payload.extend_from_slice(&msg.sentinel);
    payload.extend_from_slice(&msg.device_id.to_le_bytes());
    payload.extend_from_slice(&msg.effect_id.to_le_bytes());
    payload.extend_from_slice(&msg.reserved_1.to_le_bytes());
    payload
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::udp::control_msg::ControlMessage;

    #[test]
    fn test_encode_send_inventory_marshal_matches_cap05_seq35() {
        const CAP05_SEQ35_UNSHIFTED: [u8; 433] = [
            0x00, 0xe2, 0xc4, 0xca, 0x94, 0x02, 0x00, 0x01, 0x60, 0xf2, 0x00, 0x0c, 0x00, 0x06,
            0x00, 0x04, 0x10, 0x61, 0x02, 0x54, 0x02, 0xea, 0x01, 0xb4, 0x01, 0x01, 0x01, 0xc6,
            0xaf, 0x01, 0x20, 0x68, 0x02, 0xd0, 0x32, 0x01, 0x40, 0x5e, 0x02, 0x74, 0xff, 0xff,
            0xff, 0xff, 0xff, 0xff, 0xff, 0x06, 0x00, 0x04, 0x10, 0x61, 0x02, 0x54, 0x02, 0xea,
            0x01, 0xb4, 0x01, 0x01, 0x01, 0xc7, 0xb0, 0x01, 0x20, 0x68, 0x02, 0x31, 0x28, 0x01,
            0x40, 0x5e, 0x02, 0x73, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x06, 0x00, 0x04,
            0x10, 0x61, 0x02, 0x54, 0x02, 0xea, 0x01, 0xb4, 0x01, 0x01, 0x01, 0xc8, 0xb1, 0x01,
            0x20, 0x68, 0x02, 0xd9, 0x2c, 0x01, 0x40, 0x5e, 0x02, 0x72, 0xff, 0xff, 0xff, 0xff,
            0xff, 0xff, 0xff, 0x06, 0x00, 0x04, 0x10, 0x61, 0x02, 0x54, 0x02, 0xea, 0x01, 0xb4,
            0x01, 0x01, 0x01, 0xcb, 0xb2, 0x01, 0x20, 0x68, 0x02, 0xdc, 0x5b, 0x01, 0x40, 0x5e,
            0x02, 0x71, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x06, 0x00, 0x04, 0x10, 0x61,
            0x02, 0x54, 0x02, 0xea, 0x01, 0xb4, 0x01, 0x01, 0x01, 0xdd, 0xb3, 0x01, 0x20, 0x68,
            0x02, 0x16, 0x2a, 0x01, 0x40, 0x5e, 0x02, 0x70, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
            0xff, 0x06, 0x00, 0x03, 0x10, 0x61, 0x02, 0x54, 0x02, 0xb4, 0x01, 0x01, 0x01, 0xb4,
            0x02, 0x20, 0x68, 0x02, 0xea, 0x01, 0x91, 0x30, 0xf5, 0x01, 0x01, 0x40, 0x5e, 0x02,
            0x6f, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x06, 0x00, 0x03, 0x10, 0x61, 0x02,
            0x54, 0x02, 0xb4, 0x01, 0x01, 0x01, 0xb5, 0x02, 0x20, 0x68, 0x02, 0xea, 0x01, 0xe5,
            0x32, 0x37, 0x03, 0x01, 0x40, 0x5e, 0x02, 0x6e, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
            0xff, 0x06, 0x00, 0x03, 0x10, 0x61, 0x02, 0x54, 0x02, 0xb4, 0x01, 0x01, 0x01, 0xb6,
            0x02, 0x20, 0x68, 0x02, 0xea, 0x01, 0x33, 0x2b, 0xe4, 0x03, 0x01, 0x40, 0x5e, 0x02,
            0x6d, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x06, 0x00, 0x03, 0x10, 0x61, 0x02,
            0x54, 0x02, 0xb4, 0x01, 0x01, 0x01, 0xb7, 0x02, 0x20, 0x68, 0x02, 0xea, 0x01, 0xef,
            0x5b, 0xe5, 0x03, 0x01, 0x40, 0x5e, 0x02, 0x6c, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
            0xff, 0x06, 0x00, 0x03, 0x10, 0x61, 0x02, 0x54, 0x02, 0xb4, 0x01, 0x01, 0x01, 0xb8,
            0x02, 0x20, 0x68, 0x02, 0xea, 0x01, 0xf8, 0x2c, 0xeb, 0x03, 0x01, 0x40, 0x5e, 0x02,
            0x6b, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x06, 0x00, 0x03, 0x10, 0x61, 0x02,
            0x54, 0x02, 0xb4, 0x01, 0x01, 0x01, 0xb9, 0x02, 0x20, 0x68, 0x02, 0xea, 0x01, 0xef,
            0x37, 0xec, 0x03, 0x01, 0x40, 0x5e, 0x02, 0x6a, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
            0xff, 0x06, 0x00, 0x03, 0x10, 0x61, 0x02, 0x54, 0x02, 0xb4, 0x01, 0x01, 0x01, 0xba,
            0x02, 0x20, 0x68, 0x02, 0xea, 0x01, 0x66, 0x71, 0xac, 0x2a, 0x01, 0x40, 0x5e, 0x02,
            0x69, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x01, 0x10, 0x27, 0x03, 0xae,
        ];

        const CAP05_12_ROWS: [InventoryMarshalRow; 12] = [
            InventoryMarshalRow {
                item_id: 13008,
                device_instance_id: 175,
                equipped_slot_value_id: 198,
                inventory_id: -140,
            },
            InventoryMarshalRow {
                item_id: 10289,
                device_instance_id: 176,
                equipped_slot_value_id: 199,
                inventory_id: -141,
            },
            InventoryMarshalRow {
                item_id: 11481,
                device_instance_id: 177,
                equipped_slot_value_id: 200,
                inventory_id: -142,
            },
            InventoryMarshalRow {
                item_id: 23516,
                device_instance_id: 178,
                equipped_slot_value_id: 203,
                inventory_id: -143,
            },
            InventoryMarshalRow {
                item_id: 10774,
                device_instance_id: 179,
                equipped_slot_value_id: 221,
                inventory_id: -144,
            },
            InventoryMarshalRow {
                item_id: 12433,
                device_instance_id: 180,
                equipped_slot_value_id: 501,
                inventory_id: -145,
            },
            InventoryMarshalRow {
                item_id: 13029,
                device_instance_id: 181,
                equipped_slot_value_id: 823,
                inventory_id: -146,
            },
            InventoryMarshalRow {
                item_id: 11059,
                device_instance_id: 182,
                equipped_slot_value_id: 996,
                inventory_id: -147,
            },
            InventoryMarshalRow {
                item_id: 23535,
                device_instance_id: 183,
                equipped_slot_value_id: 997,
                inventory_id: -148,
            },
            InventoryMarshalRow {
                item_id: 11512,
                device_instance_id: 184,
                equipped_slot_value_id: 1003,
                inventory_id: -149,
            },
            InventoryMarshalRow {
                item_id: 14319,
                device_instance_id: 185,
                equipped_slot_value_id: 1004,
                inventory_id: -150,
            },
            InventoryMarshalRow {
                item_id: 29030,
                device_instance_id: 186,
                equipped_slot_value_id: 10924,
                inventory_id: -151,
            },
        ];

        let encoded = encode_send_inventory_marshal(174, &CAP05_12_ROWS);
        assert_eq!(encoded.len(), 433);
        assert_eq!(encoded.as_slice(), &CAP05_SEQ35_UNSHIFTED);

        let (_bytes, num_bits) = ControlMessage::MarshalPackage {
            total_size: Some(433),
            chunk: encoded,
        }
        .try_encode_bits()
        .expect("encode MarshalPackage");
        assert_eq!(num_bits, 3500);
    }

    #[test]
    fn test_encode_combat_message_marshal_matches_cap05_seq37_and_seq38() {
        const CAP05_SEQ37_DMG35: [u8; 59] = [
            0x00, 0x45, 0x86, 0x69, 0xfc, 0x01, 0x00, 0x01, 0x80, 0x67, 0x00, 0x2e, 0x00, 0x01,
            0x01, 0xd3, 0x2a, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0xff, 0xc4, 0x0d, 0xae,
            0x00, 0x00, 0x00, 0xae, 0x00, 0x00, 0x00, 0x69, 0x00, 0x69, 0x00, 0x23, 0x00, 0x00,
            0x00, 0x00, 0xff, 0xff, 0xff, 0x16, 0x2a, 0x00, 0x00, 0x67, 0x3b, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00,
        ];
        const CAP05_SEQ38_DMG40: [u8; 59] = [
            0x00, 0x45, 0x86, 0x69, 0xfc, 0x01, 0x00, 0x01, 0x80, 0x67, 0x00, 0x2e, 0x00, 0x01,
            0x01, 0xd3, 0x2a, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xf1, 0xfe, 0x37, 0x0e, 0xae,
            0x00, 0x00, 0x00, 0xae, 0x00, 0x00, 0x00, 0x69, 0x00, 0x69, 0x00, 0x28, 0x00, 0x00,
            0x00, 0x00, 0xff, 0xff, 0xff, 0x16, 0x2a, 0x00, 0x00, 0x67, 0x3b, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00,
        ];

        let enc35 = encode_combat_message_marshal(&CombatMessagePayload::hit(
            -255, 3524, 174, 105, 35, 10774,
        ));
        assert_eq!(enc35.len(), 59);
        assert_eq!(enc35.as_slice(), &CAP05_SEQ37_DMG35);

        let enc40 = encode_combat_message_marshal(&CombatMessagePayload::hit(
            -271, 3639, 174, 105, 40, 10774,
        ));
        assert_eq!(enc40.len(), 59);
        assert_eq!(enc40.as_slice(), &CAP05_SEQ38_DMG40);

        let (_bytes, num_bits) = ControlMessage::MarshalPackage {
            total_size: Some(59),
            chunk: enc35,
        }
        .try_encode_bits()
        .expect("encode MarshalPackage");
        assert_eq!(num_bits, 508);
    }

    #[test]
    fn test_encode_combat_message_marshal_immortal_source_target_ids() {
        let enc = encode_combat_message_marshal(&CombatMessagePayload::hit(
            120, -340, 65, 64, 450, 11481,
        ));
        assert_eq!(enc.len(), 59);
        let blob = &enc[15..];
        assert_eq!(i16::from_le_bytes([blob[0x08], blob[0x09]]), 120);
        assert_eq!(i16::from_le_bytes([blob[0x0a], blob[0x0b]]), -340);
        assert_eq!(i16::from_le_bytes([blob[0x0c], blob[0x0d]]), 65);
        assert_eq!(i16::from_le_bytes([blob[0x10], blob[0x11]]), 65);
        assert_eq!(i16::from_le_bytes([blob[0x14], blob[0x15]]), 64);
        assert_eq!(i16::from_le_bytes([blob[0x16], blob[0x17]]), 64);
        assert_eq!(i16::from_le_bytes([blob[0x18], blob[0x19]]), 450);
        assert_eq!(
            u32::from_le_bytes([blob[0x20], blob[0x21], blob[0x22], blob[0x23]]),
            11481
        );
    }
}
