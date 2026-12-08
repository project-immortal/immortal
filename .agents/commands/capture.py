#!/usr/bin/env python3
# Process-isolated retail network capture and preservation workflow
# SPDX-License-Identifier: Apache-2.0
# Copyright (c) 2026 Arafat Zahan (@kuasha420)
# Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
# Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

"""
CLI entrypoint for immortal retail capture workflow (ADR-034).
Governed by SPEC-2026-IMMORTAL-CAPTURE-PLAN-001, PSL-INV-007, and PSL-INV-011.
"""

import argparse
from pathlib import Path
import sys
from typing import List, Optional

sys.path.insert(0, str(Path(__file__).resolve().parent))
from capture_cmd import (  # noqa: F401
    cmd_archive,
    cmd_prep,
    cmd_restore,
    cmd_run,
    cmd_selftest,
    cmd_status,
    cmd_steam_opts,
)
from lib.common import (  # noqa: F401
    DIRTYROOM_ROOT,
    find_game_and_server_processes,
    get_launch_log_path,
    kill_game_and_server,
    pid_is_running,
)
from lib.capture_core import (  # noqa: F401
    CAPTURE_STATE_PATH,
    DEFAULT_CAP_DIR,
    DEFAULT_SDD_DIR,
    NFT_TABLE_NAME,
    SLICE_NAME,
    STEAM_LAUNCH_BACKUP_PATH,
    analyze_launch_log,
    append_sha256sums,
    apply_nftables_rules,
    calculate_sha256,
    check_nftables_table_exists,
    clear_capture_state,
    find_active_localconfig_vdf,
    generate_bpf_filter,
    generate_nftables_rules,
    get_cgroup_paths,
    get_egress_interface,
    get_qbittorrent_ports,
    inspect_sdd_status,
    is_steam_running,
    load_capture_state,
    parse_steam_launch_options,
    prep_sdd,
    quiesce_process,
    relaunch_process,
    restore_sdd,
    rotate_launch_log,
    save_capture_state,
    start_packet_capture,
    start_slice_holder,
    stop_packet_capture,
    stop_slice_holder,
    summarize_conversations,
    teardown_nftables,
    unwrap_launch_options_from_slice,
    update_steam_launch_options,
    wrap_launch_options_with_slice,
)


def _add_state_dir_flag(parser: argparse.ArgumentParser, suppress_default: bool = False) -> None:
    default_val = argparse.SUPPRESS if suppress_default else None
    parser.add_argument(
        "--state-dir",
        default=default_val,
        help="Isolated runtime state directory (overrides $IMMORTAL_STATE_DIR)",
    )


def build_parser() -> argparse.ArgumentParser:
    shared_opts = argparse.ArgumentParser(add_help=False)
    _add_state_dir_flag(shared_opts, suppress_default=True)

    parser = argparse.ArgumentParser(
        prog="agyis capture",
        description="Process-isolated retail network capture and preservation workflow (ADR-034)",
    )
    _add_state_dir_flag(parser, suppress_default=False)
    subparsers = parser.add_subparsers(dest="subcommand", help="Capture subcommands")

    p_status = subparsers.add_parser("status", parents=[shared_opts], help="Read-only pre-flight status dashboard")
    p_status.add_argument("--sdd-dir", help="Service Discovery directory override")

    subparsers.add_parser("selftest", parents=[shared_opts], help="Live 2-second isolation stack verification")

    p_prep = subparsers.add_parser("prep", parents=[shared_opts], help="Idempotent pre-flight workspace preparation")
    p_prep.add_argument("--mode", choices=["cgroup", "host-bpf"], default="cgroup", help="Isolation mode")
    p_prep.add_argument("--quiesce", action="store_true", help="Gracefully stop heavy background apps")
    p_prep.add_argument("--no-rotate", action="store_true", help="Skip rotating client Launch.log")
    p_prep.add_argument("--sdd-dir", help="Service Discovery directory override")

    p_run = subparsers.add_parser("run", parents=[shared_opts], help="Single-command end-to-end capture session")
    p_run.add_argument("run_id", help="Single-domain run identifier (e.g. CAP-01_bot_siege)")
    p_run.add_argument("--mode", choices=["cgroup", "host-bpf"], default="cgroup", help="Isolation mode")
    p_run.add_argument("--preset", choices=["pf1", "retail"], default="pf1", help="Game flags preset")
    p_run.add_argument("--flags", help="Custom game flags override")
    p_run.add_argument("--launch", action="store_true", help="Automatically launch Paladins via steam -applaunch")
    p_run.add_argument("--watch-exit", action="store_true", help="Capture until game process exits")
    p_run.add_argument("--quiesce", action="store_true", help="Gracefully stop heavy background apps")
    p_run.add_argument("--no-restore", action="store_true", help="Skip automatic post-capture restoration")
    p_run.add_argument("--relaunch-apps", action="store_true", help="Relaunch quiesced apps on restore")
    p_run.add_argument("--cap-dir", help="Output pcaps directory override")

    p_arch = subparsers.add_parser("archive", parents=[shared_opts], help="Archive capture artifacts, analyze log and update manifest")
    p_arch.add_argument("run_id", help="Run identifier to archive")
    p_arch.add_argument("--pcap", help="Specific pcap file path override")
    p_arch.add_argument("--cap-dir", help="Output pcaps directory override")

    p_rest = subparsers.add_parser("restore", parents=[shared_opts], help="Idempotent teardown and restoration")
    p_rest.add_argument("--mode", choices=["auto", "immortal", "retail"], default="auto", help="SDD mode to restore")
    p_rest.add_argument("--relaunch-apps", action="store_true", help="Relaunch previously quiesced apps")
    p_rest.add_argument("--sdd-dir", help="Service Discovery directory override")

    p_steam = subparsers.add_parser("steam-opts", parents=[shared_opts], help="Inspect and manage Steam LaunchOptions for 444090")
    p_steam.add_argument("subaction", choices=["show", "install-slice", "set", "restore"], nargs="?", default="show")
    p_steam.add_argument("options", nargs="?", help="Options string for 'set' action")
    p_steam.add_argument("--force", action="store_true", help="Allow modifying VDF while Steam is running")
    p_steam.add_argument("--vdf", help="Path to localconfig.vdf override")
    return parser


def main(argv: Optional[List[str]] = None) -> int:
    parser = build_parser()
    args = parser.parse_args(argv)

    dispatch = {
        "status": cmd_status,
        "selftest": cmd_selftest,
        "prep": cmd_prep,
        "run": cmd_run,
        "archive": cmd_archive,
        "restore": cmd_restore,
        "steam-opts": cmd_steam_opts,
    }
    subcmd = args.subcommand or "status"
    return dispatch[subcmd](args)


if __name__ == "__main__":
    sys.exit(main())
