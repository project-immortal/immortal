// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Auto-discovered map catalog (`build.rs` generated `ALL_MAPS`).

include!(concat!(env!("OUT_DIR"), "/maps_registry.rs"));

/// Alias to the compile-time sorted map registry.
pub const ALL: &[&crate::catalog::MapSpec] = ALL_MAPS;
