// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Auto-discovered champion catalog (`build.rs` generated `ALL_CHAMPIONS`).

include!(concat!(env!("OUT_DIR"), "/champions_registry.rs"));

/// Alias to the compile-time sorted champion registry.
pub const ALL: &[&crate::catalog::ChampionSpec] = ALL_CHAMPIONS;
