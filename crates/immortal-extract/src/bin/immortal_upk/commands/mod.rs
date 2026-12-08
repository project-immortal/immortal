// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Subcommand dispatcher for `immortal-upk`.

pub mod exports;
pub mod netcache;
pub mod props;
pub mod summary;

use std::io::Write;

use crate::cli::Command;

pub fn execute_command(cmd: &Command, out: &mut dyn Write) -> Result<(), String> {
    match cmd {
        Command::Summary { path, json } => summary::run_summary(path, *json, out),
        Command::Exports {
            path,
            filter,
            class_filter,
            limit,
            json,
        } => exports::run_exports(
            path,
            filter.as_deref(),
            class_filter.as_deref(),
            *limit,
            *json,
            out,
        ),
        Command::Props {
            path,
            selector,
            limit,
            json,
        } => props::run_props(path, selector, *limit, *json, out),
        Command::NetCache {
            path,
            class_filter,
            limit,
            json,
        } => netcache::run_netcache(path, class_filter.as_deref(), *limit, *json, out),
    }
}
