// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Chronos item stub (sandbox cooldown reduction defaults pending `OBL-PROP-001`).

use crate::catalog::{ItemCategory, ItemSpec};
use immortal_core::{ItemId, StatModifiers};

/// Sandbox placeholder Chronos specification pending UPK item-table extraction.
pub const SPEC: ItemSpec = ItemSpec {
    id: ItemId(9002),
    slug: "chronos",
    name: "Chronos",
    category: ItemCategory::Utility,
    tier_costs: [300, 600, 900],
    tier_modifiers: [
        StatModifiers {
            cooldown_reduction: 0.10,
            ..StatModifiers::identity()
        },
        StatModifiers {
            cooldown_reduction: 0.20,
            ..StatModifiers::identity()
        },
        StatModifiers {
            cooldown_reduction: 0.30,
            ..StatModifiers::identity()
        },
    ],
    is_sandbox_default: true,
    notes: "Sandbox default ItemId and 10%/20%/30% CDR tiers pending OBL-PROP-001 UPK item-table extraction.",
};
