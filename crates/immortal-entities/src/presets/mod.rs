// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Auto-discovered balance preset catalog (`build.rs` generated `ALL_PRESETS`).

include!(concat!(env!("OUT_DIR"), "/presets_registry.rs"));

/// Alias to the compile-time sorted balance preset registry.
pub const ALL: &[&crate::catalog::BalancePresetSpec] = ALL_PRESETS;
