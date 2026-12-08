// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! # Immortal Server Daemon
//! High-performance cleanroom game server and auth gateway emulator for Project Immortal.

use anyhow::{anyhow, bail, Result};
use immortal_core::{PROJECT_MOTTO, PROJECT_NAME, TARGET_GAME_VERSION};
use immortal_entities::{preset_by_slug, ALL_PRESETS, DEFAULT_PRESET_SLUG};
use immortal_net::{AuthGateway, AuthGatewayConfig, DEFAULT_AUTH_PORT, DEFAULT_GAME_PORT};
use immortal_server::{GameServer, GameServerConfig, SessionConfig, ENV_IMMORTAL_PRESET};
use std::net::SocketAddr;
use std::path::PathBuf;
use tracing::info;

#[derive(Debug, Clone, PartialEq, Eq)]
struct CliOptions {
    preset_slug: String,
    skip_match_invite: bool,
    upk_dir: Option<PathBuf>,
    game_port: u16,
    auth_port: u16,
    show_help: bool,
}

#[derive(Debug, Default, Clone, Copy)]
struct EnvCliConfig<'a> {
    preset: Option<&'a str>,
    skip_match_invite: bool,
    game_port: Option<&'a str>,
    auth_port: Option<&'a str>,
    port_offset: Option<&'a str>,
}

fn parse_opt_u16(raw: Option<&str>, label: &str) -> Result<Option<u16>> {
    match raw.map(str::trim).filter(|s| !s.is_empty()) {
        Some(s) => s
            .parse::<u16>()
            .map(Some)
            .map_err(|_| anyhow!("Invalid {} value '{}'", label, s)),
        None => Ok(None),
    }
}

fn resolve_default_port(
    base_default: u16,
    offset: u16,
    explicit_env: Option<&str>,
    env_name: &str,
) -> Result<u16> {
    if let Some(port) = parse_opt_u16(explicit_env, env_name)? {
        return Ok(port);
    }
    base_default.checked_add(offset).ok_or_else(|| {
        anyhow!(
            "{} ({}) + IMMORTAL_PORT_OFFSET ({}) overflows u16",
            env_name,
            base_default,
            offset
        )
    })
}

fn parse_cli_args<I>(args: I, env: EnvCliConfig<'_>) -> Result<CliOptions>
where
    I: Iterator<Item = String>,
{
    let mut preset_slug = env
        .preset
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(DEFAULT_PRESET_SLUG)
        .to_string();
    let mut skip_match_invite = env.skip_match_invite;
    let mut upk_dir = None;
    let port_offset = parse_opt_u16(env.port_offset, "IMMORTAL_PORT_OFFSET")?.unwrap_or(0);
    let mut game_port = resolve_default_port(
        DEFAULT_GAME_PORT,
        port_offset,
        env.game_port,
        "IMMORTAL_GAME_PORT",
    )?;
    let mut auth_port = resolve_default_port(
        DEFAULT_AUTH_PORT,
        port_offset,
        env.auth_port,
        "IMMORTAL_AUTH_PORT",
    )?;
    let mut show_help = false;

    let mut iter = args.skip(1);
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "-h" | "--help" => {
                show_help = true;
            }
            "--skip-match-invite" => {
                skip_match_invite = true;
            }
            "--preset" => {
                let val = iter
                    .next()
                    .ok_or_else(|| anyhow!("--preset requires a <slug> argument"))?;
                preset_slug = val;
            }
            "--upk-dir" => {
                let val = iter
                    .next()
                    .ok_or_else(|| anyhow!("--upk-dir requires a <path> argument"))?;
                upk_dir = Some(PathBuf::from(val));
            }
            "--game-port" => {
                let val = iter
                    .next()
                    .ok_or_else(|| anyhow!("--game-port requires a <u16> argument"))?;
                game_port = val
                    .parse::<u16>()
                    .map_err(|_| anyhow!("Invalid --game-port '{}'", val))?;
            }
            "--auth-port" => {
                let val = iter
                    .next()
                    .ok_or_else(|| anyhow!("--auth-port requires a <u16> argument"))?;
                auth_port = val
                    .parse::<u16>()
                    .map_err(|_| anyhow!("Invalid --auth-port '{}'", val))?;
            }
            other => {
                bail!("Unknown argument '{}'. Run with --help for usage.", other);
            }
        }
    }

    if !show_help && preset_by_slug(&preset_slug).is_none() {
        let valid: Vec<&str> = ALL_PRESETS.iter().map(|p| p.slug).collect();
        bail!(
            "Unknown balance preset '{}'. Valid presets: {}",
            preset_slug,
            valid.join(", ")
        );
    }

    Ok(CliOptions {
        preset_slug,
        skip_match_invite,
        upk_dir,
        game_port,
        auth_port,
        show_help,
    })
}

fn print_help() {
    println!(
        "immortal-server — Cleanroom Paladins 8.1 Game Server & Auth Gateway\n\
         \n\
         USAGE:\n\
         \timmortal-server [OPTIONS]\n\
         \n\
         OPTIONS:\n\
         \t--preset <slug>        Balance preset slug (default: retail-8-1; env: IMMORTAL_PRESET)\n\
         \t--skip-match-invite    Direct Shooting Range launch (env: IMMORTAL_SKIP_MATCH_INVITE=1)\n\
         \t--upk-dir <path>       Override CookedPCConsole UPK directory (env: IMMORTAL_UPK_DIR)\n\
         \t--game-port <u16>      UDP Game Server port (default: 7777; env: IMMORTAL_GAME_PORT / IMMORTAL_PORT_OFFSET)\n\
         \t--auth-port <u16>      TCP MCTS Auth Gateway port (default: 9000; env: IMMORTAL_AUTH_PORT / IMMORTAL_PORT_OFFSET)\n\
         \t-h, --help             Print this help message"
    );
}

fn build_auth_config(opts: &CliOptions) -> AuthGatewayConfig {
    AuthGatewayConfig {
        bind_addr: SocketAddr::from(([127, 0, 0, 1], opts.auth_port)),
        game_server_port: opts.game_port,
        skip_match_invite: opts.skip_match_invite,
        ..Default::default()
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    let env_preset = std::env::var(ENV_IMMORTAL_PRESET).ok();
    let env_game_port = std::env::var("IMMORTAL_GAME_PORT").ok();
    let env_auth_port = std::env::var("IMMORTAL_AUTH_PORT").ok();
    let env_port_offset = std::env::var("IMMORTAL_PORT_OFFSET").ok();
    let env_skip = matches!(
        std::env::var("IMMORTAL_SKIP_MATCH_INVITE").as_deref(),
        Ok("1" | "true" | "TRUE")
    );
    let opts = parse_cli_args(
        std::env::args(),
        EnvCliConfig {
            preset: env_preset.as_deref(),
            skip_match_invite: env_skip,
            game_port: env_game_port.as_deref(),
            auth_port: env_auth_port.as_deref(),
            port_offset: env_port_offset.as_deref(),
        },
    )?;
    if opts.show_help {
        print_help();
        return Ok(());
    }

    tracing_subscriber::fmt::init();

    info!("🔥 Starting {} Daemon", PROJECT_NAME);
    info!("💬 Motto: \"{}\"", PROJECT_MOTTO);
    info!("🎯 Target Paladins Game Version: {}", TARGET_GAME_VERSION);
    if opts.preset_slug != DEFAULT_PRESET_SLUG {
        info!("⚡ Active balance preset: {}", opts.preset_slug);
    }

    // 1. Initialize MCTS TCP Auth Gateway (default port 9000)
    if opts.skip_match_invite {
        info!("🎯 Direct Shooting Range skip-invite mode enabled (IMMORTAL_SKIP_MATCH_INVITE)");
    }
    let auth_config = build_auth_config(&opts);
    let auth_gateway = AuthGateway::bind_with_config(auth_config).await?;
    let auth_handle = auth_gateway.spawn()?;
    info!("🌐 Auth Gateway listening on {}", auth_handle.local_addr());

    // 2. Initialize UDP Game Server (default port 7777)
    let mut game_config = GameServerConfig {
        bind_addr: SocketAddr::from(([0, 0, 0, 0], opts.game_port)),
        session: SessionConfig {
            balance_preset: Some(opts.preset_slug),
            ..Default::default()
        },
        ..Default::default()
    };
    if let Some(dir) = opts.upk_dir {
        game_config.upk_dir = Some(dir);
    }
    let game_handle = GameServer::start(game_config)?;
    info!(
        "🎮 Game Server listening on UDP {}",
        game_handle.local_addr()
    );

    info!("🚀 Cleanroom server services successfully started. Press Ctrl+C to terminate.");

    tokio::signal::ctrl_c().await?;
    info!("🛑 Shutdown signal received, terminating daemons...");

    if let Err(e) = game_handle.shutdown().await {
        tracing::error!("Error shutting down game server: {}", e);
    }
    if let Err(e) = auth_handle.shutdown().await {
        tracing::error!("Error shutting down auth gateway: {}", e);
    }
    info!("👋 Immortal Daemon exited cleanly.");

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_server_smoketest_and_cli_defaults() {
        assert_eq!(DEFAULT_GAME_PORT, 7777);
        let opts = parse_cli_args(
            ["immortal-server".to_string()].into_iter(),
            EnvCliConfig::default(),
        )
        .unwrap();
        assert_eq!(opts.preset_slug, "retail-8-1");
        assert_eq!(opts.game_port, 7777);
        assert_eq!(opts.auth_port, 9000);
        assert!(!opts.skip_match_invite);
        assert!(opts.upk_dir.is_none());
    }

    #[test]
    fn test_cli_flags_and_invalid_preset_rejection() {
        let args = [
            "immortal-server",
            "--preset",
            "jimhas-op-fernando",
            "--skip-match-invite",
            "--game-port",
            "7778",
            "--auth-port",
            "9001",
            "--upk-dir",
            "/tmp/upks",
        ]
        .into_iter()
        .map(str::to_string);
        let opts = parse_cli_args(
            args,
            EnvCliConfig {
                preset: Some("retail-8-1"),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(opts.preset_slug, "jimhas-op-fernando");
        assert!(opts.skip_match_invite);
        assert_eq!(opts.game_port, 7778);
        assert_eq!(opts.auth_port, 9001);
        assert_eq!(opts.upk_dir, Some(PathBuf::from("/tmp/upks")));

        let bad = parse_cli_args(
            ["immortal-server", "--preset", "nonexistent-preset"]
                .into_iter()
                .map(str::to_string),
            EnvCliConfig::default(),
        );
        assert!(bad.is_err());
    }

    #[test]
    fn test_port_env_offset_and_cli_precedence() {
        let offset_only = parse_cli_args(
            ["immortal-server".to_string()].into_iter(),
            EnvCliConfig {
                port_offset: Some("100"),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(offset_only.game_port, 7877);
        assert_eq!(offset_only.auth_port, 9100);
        let auth_cfg_offset = build_auth_config(&offset_only);
        assert_eq!(auth_cfg_offset.game_server_port, 7877);
        assert_eq!(auth_cfg_offset.bind_addr.port(), 9100);

        let env_plus_cli = parse_cli_args(
            ["immortal-server", "--auth-port", "19500"]
                .into_iter()
                .map(str::to_string),
            EnvCliConfig {
                port_offset: Some("100"),
                game_port: Some("17777"),
                auth_port: Some("19000"),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(env_plus_cli.game_port, 17777);
        assert_eq!(env_plus_cli.auth_port, 19500);
        let auth_cfg_cli = build_auth_config(&env_plus_cli);
        assert_eq!(auth_cfg_cli.game_server_port, 17777);
        assert_eq!(auth_cfg_cli.bind_addr.port(), 19500);

        let cli_game_override = parse_cli_args(
            ["immortal-server", "--game-port", "17888"]
                .into_iter()
                .map(str::to_string),
            EnvCliConfig {
                port_offset: Some("100"),
                game_port: Some("17777"),
                ..Default::default()
            },
        )
        .unwrap();
        let auth_cfg_game = build_auth_config(&cli_game_override);
        assert_eq!(auth_cfg_game.game_server_port, 17888);
        assert_eq!(auth_cfg_game.bind_addr.port(), 9100);

        let overflow = parse_cli_args(
            ["immortal-server".to_string()].into_iter(),
            EnvCliConfig {
                port_offset: Some("60000"),
                ..Default::default()
            },
        );
        assert!(overflow.is_err());
    }
}
