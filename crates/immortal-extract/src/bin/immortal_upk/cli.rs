// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Command-line argument parser and usage text for `immortal-upk`.

use std::path::PathBuf;

pub const DEFAULT_LIMIT: usize = 50;
pub const RAW_HEX_PREVIEW_BYTES: usize = 24;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CliAction {
    Help,
    Run(Command),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Summary {
        path: PathBuf,
        json: bool,
    },
    Exports {
        path: PathBuf,
        filter: Option<String>,
        class_filter: Option<String>,
        limit: usize,
        json: bool,
    },
    Props {
        path: PathBuf,
        selector: String,
        limit: usize,
        json: bool,
    },
    NetCache {
        path: PathBuf,
        class_filter: Option<String>,
        limit: usize,
        json: bool,
    },
}

pub fn usage() -> &'static str {
    "\
immortal-upk - Cleanroom Unreal Engine 3 (.upk) package inspector

USAGE:
  immortal-upk summary <pkg.upk> [--json]
  immortal-upk exports <pkg.upk> [--filter <substr>] [--class <substr>] [--limit N] [--json]
  immortal-upk props <pkg.upk> <export_filter_or_index> [--limit N] [--json]
  immortal-upk netcache <pkg.upk> [--class <substr>] [--limit N] [--json]

OPTIONS:
  --filter <substr>   Case-insensitive substring match on export path/name
  --class <substr>    Case-insensitive substring match on class name
  --limit <N>         Maximum items to emit (default: 50, must be >= 1)
  --json              Emit structured JSON output
  -h, --help          Show this help text"
}

fn parse_limit(val: &str) -> Result<usize, String> {
    let parsed: usize = val
        .parse()
        .map_err(|_| format!("Invalid --limit value '{val}': expected a positive integer"))?;
    if parsed == 0 {
        return Err("Invalid --limit value '0': must be >= 1".to_string());
    }
    Ok(parsed)
}

fn take_flag_value(args: &[String], idx: &mut usize, flag: &str) -> Result<String, String> {
    if let Some(rest) = args[*idx].strip_prefix(&format!("{flag}=")) {
        if rest.is_empty() {
            return Err(format!("Flag '{flag}' requires a non-empty value"));
        }
        return Ok(rest.to_string());
    }
    *idx += 1;
    if *idx >= args.len() {
        return Err(format!("Flag '{flag}' requires a value"));
    }
    Ok(args[*idx].clone())
}

pub fn parse_args(args: &[String]) -> Result<CliAction, String> {
    if args.is_empty() {
        return Err("Missing subcommand. Run with --help for usage.".to_string());
    }

    let sub = args[0].as_str();
    if sub == "-h" || sub == "--help" {
        return Ok(CliAction::Help);
    }

    let rest = &args[1..];
    if rest.iter().any(|a| a == "-h" || a == "--help") {
        return Ok(CliAction::Help);
    }

    match sub {
        "summary" => parse_summary_args(rest),
        "exports" => parse_exports_args(rest),
        "props" => parse_props_args(rest),
        "netcache" => parse_netcache_args(rest),
        other => Err(format!(
            "Unknown subcommand '{other}'. Expected one of: summary, exports, props, netcache"
        )),
    }
}

fn parse_summary_args(rest: &[String]) -> Result<CliAction, String> {
    let mut positional = Vec::new();
    let mut json = false;
    for arg in rest {
        match arg.as_str() {
            "--json" => json = true,
            s if s.starts_with('-') => {
                return Err(format!("Unknown flag '{s}' for subcommand 'summary'"));
            }
            _ => positional.push(arg.clone()),
        }
    }
    if positional.len() != 1 {
        return Err(format!(
            "Subcommand 'summary' expects exactly 1 argument (<pkg.upk>), got {}",
            positional.len()
        ));
    }
    Ok(CliAction::Run(Command::Summary {
        path: PathBuf::from(&positional[0]),
        json,
    }))
}

fn parse_exports_args(rest: &[String]) -> Result<CliAction, String> {
    let mut positional = Vec::new();
    let mut filter = None;
    let mut class_filter = None;
    let mut limit = DEFAULT_LIMIT;
    let mut json = false;
    let mut i = 0;
    while i < rest.len() {
        let arg = rest[i].as_str();
        if arg == "--json" {
            json = true;
        } else if arg == "--filter" || arg.starts_with("--filter=") {
            filter = Some(take_flag_value(rest, &mut i, "--filter")?);
        } else if arg == "--class" || arg.starts_with("--class=") {
            class_filter = Some(take_flag_value(rest, &mut i, "--class")?);
        } else if arg == "--limit" || arg.starts_with("--limit=") {
            let raw = take_flag_value(rest, &mut i, "--limit")?;
            limit = parse_limit(&raw)?;
        } else if arg.starts_with('-') {
            return Err(format!("Unknown flag '{arg}' for subcommand 'exports'"));
        } else {
            positional.push(rest[i].clone());
        }
        i += 1;
    }
    if positional.len() != 1 {
        return Err(format!(
            "Subcommand 'exports' expects exactly 1 positional argument (<pkg.upk>), got {}",
            positional.len()
        ));
    }
    Ok(CliAction::Run(Command::Exports {
        path: PathBuf::from(&positional[0]),
        filter,
        class_filter,
        limit,
        json,
    }))
}

fn parse_props_args(rest: &[String]) -> Result<CliAction, String> {
    let mut positional = Vec::new();
    let mut limit = DEFAULT_LIMIT;
    let mut json = false;
    let mut i = 0;
    while i < rest.len() {
        let arg = rest[i].as_str();
        if arg == "--json" {
            json = true;
        } else if arg == "--limit" || arg.starts_with("--limit=") {
            let raw = take_flag_value(rest, &mut i, "--limit")?;
            limit = parse_limit(&raw)?;
        } else if arg.starts_with('-') {
            return Err(format!("Unknown flag '{arg}' for subcommand 'props'"));
        } else {
            positional.push(rest[i].clone());
        }
        i += 1;
    }
    if positional.len() != 2 {
        return Err(format!(
            "Subcommand 'props' expects 2 positional arguments (<pkg.upk> <export_filter_or_index>), got {}",
            positional.len()
        ));
    }
    Ok(CliAction::Run(Command::Props {
        path: PathBuf::from(&positional[0]),
        selector: positional[1].clone(),
        limit,
        json,
    }))
}

fn parse_netcache_args(rest: &[String]) -> Result<CliAction, String> {
    let mut positional = Vec::new();
    let mut class_filter = None;
    let mut limit = DEFAULT_LIMIT;
    let mut json = false;
    let mut i = 0;
    while i < rest.len() {
        let arg = rest[i].as_str();
        if arg == "--json" {
            json = true;
        } else if arg == "--class" || arg.starts_with("--class=") {
            class_filter = Some(take_flag_value(rest, &mut i, "--class")?);
        } else if arg == "--limit" || arg.starts_with("--limit=") {
            let raw = take_flag_value(rest, &mut i, "--limit")?;
            limit = parse_limit(&raw)?;
        } else if arg.starts_with('-') {
            return Err(format!("Unknown flag '{arg}' for subcommand 'netcache'"));
        } else {
            positional.push(rest[i].clone());
        }
        i += 1;
    }
    if positional.len() != 1 {
        return Err(format!(
            "Subcommand 'netcache' expects exactly 1 positional argument (<pkg.upk>), got {}",
            positional.len()
        ));
    }
    Ok(CliAction::Run(Command::NetCache {
        path: PathBuf::from(&positional[0]),
        class_filter,
        limit,
        json,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(items: &[&str]) -> Vec<String> {
        items.iter().map(|v| (*v).to_string()).collect()
    }

    #[test]
    fn test_parse_args_valid_subcommands() {
        assert_eq!(parse_args(&s(&["--help"])), Ok(CliAction::Help));
        assert_eq!(parse_args(&s(&["summary", "-h"])), Ok(CliAction::Help));

        assert_eq!(
            parse_args(&s(&["summary", "TgGame.upk", "--json"])),
            Ok(CliAction::Run(Command::Summary {
                path: PathBuf::from("TgGame.upk"),
                json: true,
            }))
        );

        assert_eq!(
            parse_args(&s(&[
                "exports",
                "TgGame.upk",
                "--filter",
                "Fernando",
                "--class=TgDevice",
                "--limit",
                "12",
            ])),
            Ok(CliAction::Run(Command::Exports {
                path: PathBuf::from("TgGame.upk"),
                filter: Some("Fernando".to_string()),
                class_filter: Some("TgDevice".to_string()),
                limit: 12,
                json: false,
            }))
        );

        assert_eq!(
            parse_args(&s(&[
                "props",
                "TgGame.upk",
                "Default__TgDevice_FernandoInhand",
                "--limit=20",
                "--json"
            ])),
            Ok(CliAction::Run(Command::Props {
                path: PathBuf::from("TgGame.upk"),
                selector: "Default__TgDevice_FernandoInhand".to_string(),
                limit: 20,
                json: true,
            }))
        );

        assert_eq!(
            parse_args(&s(&["netcache", "TgGame.upk", "--class", "TgPawn"])),
            Ok(CliAction::Run(Command::NetCache {
                path: PathBuf::from("TgGame.upk"),
                class_filter: Some("TgPawn".to_string()),
                limit: DEFAULT_LIMIT,
                json: false,
            }))
        );
    }

    #[test]
    fn test_parse_args_errors() {
        assert!(parse_args(&[]).is_err());
        assert!(parse_args(&s(&["unknown"])).is_err());
        assert!(parse_args(&s(&["summary"])).is_err());
        assert!(parse_args(&s(&["exports", "a.upk", "--limit", "0"])).is_err());
        assert!(parse_args(&s(&["exports", "a.upk", "--limit", "abc"])).is_err());
        assert!(parse_args(&s(&["exports", "a.upk", "--bogus"])).is_err());
        assert!(parse_args(&s(&["props", "a.upk"])).is_err());
        assert!(parse_args(&s(&["netcache", "a.upk", "--class"])).is_err());
    }
}
