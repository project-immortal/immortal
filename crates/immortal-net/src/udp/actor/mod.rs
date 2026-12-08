// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Unreal Engine 3 `UActorChannel`, `UPackageMapLevel`, and `FClassNetCache` codec.

pub mod codec;
pub mod package_map;
pub mod schema;

#[cfg(test)]
mod tests;

pub use codec::*;
pub use package_map::*;
pub use schema::*;
