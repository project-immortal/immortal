// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Map-specific runtime helpers wrapping `immortal_entities::maps`.

pub mod shooting_range;

use immortal_core::{MapId, Vector3};
use immortal_entities::MapSpec;

/// Returns `true` when `loc` lies inside the active map's spawn-room / item-shop bounds.
pub fn is_in_map_item_shop(map: &MapSpec, loc: [f32; 3]) -> bool {
    if map.id == MapId::SHOOTING_RANGE {
        shooting_range::is_in_shooting_range_item_shop(loc)
    } else {
        map.item_shop_bounds
            .contains(Vector3::new(loc[0], loc[1], loc[2]))
    }
}
