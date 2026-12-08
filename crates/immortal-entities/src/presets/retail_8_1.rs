// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Retail Paladins `8.1.5839.0` identity balance preset (default).

use crate::catalog::{BalancePresetSpec, DEFAULT_PRESET_SLUG};
use immortal_core::{PresetKind, StatModifiers};

/// Default retail `8.1.5839.0` identity tuning (`StatModifiers::identity()`).
pub const SPEC: BalancePresetSpec = BalancePresetSpec {
    slug: DEFAULT_PRESET_SLUG,
    name: "Retail 8.1 Baseline",
    kind: PresetKind::RetailBaseline,
    modifiers: StatModifiers::identity(),
    description: "Unmodified Paladins 8.1.5839.0 retail champion and ability stats.",
};
