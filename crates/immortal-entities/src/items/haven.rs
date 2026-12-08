// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Haven item stub (sandbox defaults pending `OBL-PROP-001` UPK item extraction).

use crate::catalog::{ItemCategory, ItemSpec};
use immortal_core::{ItemId, StatModifiers};

/// Sandbox placeholder Haven specification pending UPK item-table extraction.
pub const SPEC: ItemSpec = ItemSpec {
    id: ItemId(9003),
    slug: "haven",
    name: "Haven",
    category: ItemCategory::Defense,
    tier_costs: [250, 500, 750],
    tier_modifiers: [
        StatModifiers {
            max_health_mult: 1.05,
            ..StatModifiers::identity()
        },
        StatModifiers {
            max_health_mult: 1.10,
            ..StatModifiers::identity()
        },
        StatModifiers {
            max_health_mult: 1.15,
            ..StatModifiers::identity()
        },
    ],
    is_sandbox_default: true,
    notes: "Sandbox default ItemId and EHP approximation tiers pending OBL-PROP-001 UPK item-table extraction.",
};
