// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Cauterize item stub (sandbox defaults pending `OBL-PROP-001` UPK item extraction).

use crate::catalog::{ItemCategory, ItemSpec};
use immortal_core::{ItemId, StatModifiers};

/// Sandbox placeholder Cauterize specification pending UPK item-table extraction.
pub const SPEC: ItemSpec = ItemSpec {
    id: ItemId(9001),
    slug: "cauterize",
    name: "Cauterize",
    category: ItemCategory::Offense,
    tier_costs: [250, 500, 750],
    tier_modifiers: [
        StatModifiers::identity(),
        StatModifiers::identity(),
        StatModifiers::identity(),
    ],
    is_sandbox_default: true,
    notes: "Sandbox default ItemId/tier costs; anti-heal effect pending OBL-PROP-001 ServerPurchaseItem & UPK item-table extraction.",
};
