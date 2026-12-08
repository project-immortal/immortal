// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Auto-discovered shop item catalog (`build.rs` generated `ALL_ITEMS`).

include!(concat!(env!("OUT_DIR"), "/items_registry.rs"));

/// Alias to the compile-time sorted shop item registry.
pub const ALL: &[&crate::catalog::ItemSpec] = ALL_ITEMS;
