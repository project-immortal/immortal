// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Shared champion mount device and movement speed specification.

use crate::catalog::{DeviceKind, DeviceSpec};
use immortal_core::DeviceId;
use serde::{Deserialize, Serialize};

/// Parameters for spawn-room / out-of-combat mounting (`TgDevice_Mount`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MountSpec {
    pub ground_speed: f32,
    pub device_id: DeviceId,
    pub channel_index: u32,
    pub equipped_at: u32,
}

/// Verified `TgDevice_Mount` (`11512`, `ch=58`, `equipped_at=23`) specification (`CAP-05`).
pub const MOUNT_DEVICE_SPEC: DeviceSpec = DeviceSpec {
    device_id: DeviceId::FERNANDO_MOUNT,
    name: "Mount",
    archetype_class: "TgDevice_Mount",
    default_object_net_index: 28_937,
    kind: DeviceKind::Mount,
    channel_index: 58,
    device_instance_id: 184,
    equipped_at: 23,
    inventory_id: -149,
    recoil_seed: 1727,
    equipped_slot_value_id: 1003,
    is_ability: false,
    is_inhand_weapon: false,
};
