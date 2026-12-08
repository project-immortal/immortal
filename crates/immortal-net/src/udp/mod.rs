// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Unreal Engine 3 / `PComNetConn` UDP transport, bunch codec, handshake, and actor replication stack.

pub mod actor;
pub mod control_msg;
pub mod control_types;
pub mod cpack_udp;
pub mod crypto;
pub mod handshake;
pub mod marshal_pkg;
pub mod packet;
pub mod pcom_prefix;

#[cfg(test)]
mod tests;

pub use crate::bitstream::MAX_FSTRING_LEN;
pub use actor::*;
pub use control_msg::*;
pub use cpack_udp::*;
pub use crypto::{hmac_sha256, sha256};
pub use handshake::*;
pub use marshal_pkg::*;
pub use packet::*;
pub use pcom_prefix::*;
