// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Nimble item stub (sandbox movement speed defaults pending `OBL-PROP-001`).

use crate::catalog::{ItemCategory, ItemSpec};
use immortal_core::{ItemId, StatModifiers};

/// Sandbox placeholder Nimble specification pending UPK item-table extraction.
pub const SPEC: ItemSpec = ItemSpec {
    id: ItemId(9004),
    slug: "nimble",
    name: "Nimble",
    category: ItemCategory::Utility,
    tier_costs: [150, 300, 450],
    tier_modifiers: [
        StatModifiers {
            ground_speed_mult: 1.07,
            ..StatModifiers::identity()
        },
        StatModifiers {
            ground_speed_mult: 1.14,
            ..StatModifiers::identity()
        },
        StatModifiers {
            ground_speed_mult: 1.21,
            ..StatModifiers::identity()
        },
    ],
    is_sandbox_default: true,
    notes: "Sandbox default ItemId and movement speed tiers pending OBL-PROP-001 UPK item-table extraction.",
};
