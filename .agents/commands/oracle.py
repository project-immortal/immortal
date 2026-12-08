#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
# Copyright (c) 2026 Arafat Zahan (@kuasha420)
# Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
# Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

"""
Headless Wine retail dedicated server oracle control and live verification (ADOPT-09).
Provides management, lifecycle control, diagnostic telemetry, and client connection
for the authentic Paladins UE3 dedicated server running under Wine.
"""

import argparse
import os  # noqa: F401
from pathlib import Path
import shutil  # noqa: F401
import signal  # noqa: F401
import subprocess  # noqa: F401
import sys
import time  # noqa: F401
from typing import Optional

sys.path.insert(0, str(Path(__file__).resolve().parent))
from lib.common import (  # noqa: F401
    DIRTYROOM_ROOT,
    get_launch_log_path,
    pid_is_running,
)
from oracle_cmd import (  # noqa: F401
    CANDIDATE_BINS,
    CAPTURE_LOG_FILE,
    CAPTURE_STATE_FILE,
    DEFAULT_GAME,
    DEFAULT_MAP,
    DEFAULT_MULTIHOME,
    DEFAULT_PORT,
    LOG_FILE,
    ORACLE_DIR,
    ORACLE_RUNTIME_BIN,
    PCAPS_DIR,
    PID_FILE,
    PRESETS,
    STARTUP_WAIT_SECONDS,
    UE3_LAUNCH_LOG,
    WINE_PREFIX,
    _compute_sha256,
    cmd_capture_start,
    cmd_capture_status,
    cmd_capture_stop,
    cmd_client,
    cmd_logs,
    cmd_restart,
    cmd_start,
    cmd_status,
    cmd_stop,
    cmd_test,
    get_active_pid,
    get_process_rss_mb,
    is_udp_port_bound,
    resolve_binary_and_dir,
    resolve_oracle_port,
    resolve_server_runner,
)


def _add_isolation_flags(parser: argparse.ArgumentParser, suppress_defaults: bool = False) -> None:
    default_val = argparse.SUPPRESS if suppress_defaults else None
    parser.add_argument(
        "--state-dir",
        default=default_val,
        help="Isolated runtime state directory (overrides $IMMORTAL_STATE_DIR)",
    )
    parser.add_argument(
        "--port-offset",
        type=int,
        default=default_val,
        help="Port offset added to base ports (overrides $IMMORTAL_PORT_OFFSET)",
    )


def _add_server_launch_flags(p: argparse.ArgumentParser) -> None:
    p.add_argument("--map", default=DEFAULT_MAP, help=f"Map package name (default: {DEFAULT_MAP})")
    p.add_argument("--game", default=DEFAULT_GAME, help=f"GameInfo class (default: {DEFAULT_GAME})")
    p.add_argument("--team", default="", help="Optional URL ?Team=<N> parameter")
    p.add_argument("--extra-query", default="", help="Optional extra UE3 URL query parameters")
    p.add_argument("--preset", choices=sorted(PRESETS.keys()), default=None, help="Named preset (e.g. shootingrange)")
    p.add_argument("--wait", type=int, default=0, help="Wait up to N seconds for UDP port to bind")
    p.add_argument("--port", type=int, default=None, help=f"UDP port (default: {DEFAULT_PORT} + offset)")
    p.add_argument("--multihome", default=DEFAULT_MULTIHOME, help=f"Bind host/interface (default: {DEFAULT_MULTIHOME})")
    p.add_argument("--daemon", action="store_true", default=True, help="Run as background daemon (default)")


def build_parser() -> tuple[argparse.ArgumentParser, argparse.ArgumentParser]:
    shared_opts = argparse.ArgumentParser(add_help=False)
    _add_isolation_flags(shared_opts, suppress_defaults=True)

    parser = argparse.ArgumentParser(
        prog="agyis oracle",
        description="Headless Wine retail dedicated server oracle control and live verification (ADOPT-09)",
    )
    _add_isolation_flags(parser, suppress_defaults=False)
    subparsers = parser.add_subparsers(dest="subcommand", help="Oracle action to perform")

    p_status = subparsers.add_parser("status", parents=[shared_opts], help="Check running server status, PID, and UDP port")
    p_status.add_argument("--port", type=int, default=None, help="Configured UDP port")
    p_status.add_argument("--map", default=DEFAULT_MAP, help="Configured map name")
    p_status.add_argument("--multihome", default=DEFAULT_MULTIHOME, help=f"Bound IP interface (default: {DEFAULT_MULTIHOME})")

    p_start = subparsers.add_parser("start", parents=[shared_opts], help="Start the headless dedicated server oracle")
    _add_server_launch_flags(p_start)
    p_start.add_argument("--foreground", dest="daemon", action="store_false", help="Run in foreground")

    subparsers.add_parser("stop", parents=[shared_opts], help="Stop the running dedicated server oracle and wineserver")

    p_restart = subparsers.add_parser("restart", parents=[shared_opts], help="Restart the dedicated server oracle")
    _add_server_launch_flags(p_restart)

    p_logs = subparsers.add_parser("logs", parents=[shared_opts], help="View recent server and UE3 logs")
    p_logs.add_argument("-n", "--lines", type=int, default=50, help="Number of log lines to show (default: 50)")
    p_logs.add_argument("-f", "--follow", action="store_true", help="Follow log output")

    p_test = subparsers.add_parser("test", parents=[shared_opts], help="Execute live server lifecycle test and milestone inspection")
    p_test.add_argument("--map", default=DEFAULT_MAP, help="Map package name")
    p_test.add_argument("--game", default=DEFAULT_GAME, help=f"GameInfo class (default: {DEFAULT_GAME})")
    p_test.add_argument("--port", type=int, default=None, help="UDP port")
    p_test.add_argument("--multihome", default=DEFAULT_MULTIHOME, help=f"Bind host/interface (default: {DEFAULT_MULTIHOME})")
    p_test.add_argument("--timeout", type=int, default=15, help="Observation timeout in seconds (default: 15)")

    p_client = subparsers.add_parser("client", parents=[shared_opts], help="Launch retail Paladins client connected to Oracle")
    p_client.add_argument("--host", default="127.0.0.1", help="Target server host (default: 127.0.0.1)")
    p_client.add_argument("--port", type=int, default=None, help=f"Target server UDP port (default: {DEFAULT_PORT} + offset)")
    p_client.add_argument("--game", default=DEFAULT_GAME, help=f"GameInfo class (default: {DEFAULT_GAME})")
    p_client.add_argument("--team", default="", help="Optional URL ?Team=<N> parameter")
    p_client.add_argument("--extra-query", default="", help="Optional extra UE3 URL query parameters")
    p_client.add_argument("--preset", choices=sorted(PRESETS.keys()), default=None, help="Named preset (e.g. shootingrange)")
    p_client.add_argument("--console-log", action="store_true", default=False, help="Enable external -log GUI console window")
    p_client.add_argument("--map", default="", help="Connection URL query string")

    p_capture = subparsers.add_parser("capture", parents=[shared_opts], help="Manage detached loopback dumpcap capture for Oracle")
    cap_sub = p_capture.add_subparsers(dest="cap_cmd", help="Capture action")
    p_cap_start = cap_sub.add_parser("start", parents=[shared_opts], help="Start detached loopback dumpcap capture")
    p_cap_start.add_argument("--run-id", default="CAP-05_oracle_shootingrange", help="Capture run identifier")
    p_cap_start.add_argument("--port", type=int, default=None, help=f"UDP port filter (default: {DEFAULT_PORT} + offset)")
    cap_sub.add_parser("stop", parents=[shared_opts], help="Stop capture, archive Launch.logs, and append SHA256SUMS.txt")
    cap_sub.add_parser("status", parents=[shared_opts], help="Show active Oracle capture status")
    return parser, p_capture


def main(argv: Optional[list[str]] = None) -> int:
    parser, p_capture = build_parser()
    args = parser.parse_args(argv)
    if not args.subcommand:
        parser.print_help()
        return 0

    if hasattr(args, "port") and args.port is None:
        args.port = resolve_oracle_port(args)

    if args.subcommand == "capture":
        cap_dispatch = {
            "start": cmd_capture_start,
            "stop": cmd_capture_stop,
            "status": cmd_capture_status,
        }
        cap_handler = cap_dispatch.get(getattr(args, "cap_cmd", None))
        if cap_handler:
            return cap_handler(args)
        p_capture.print_help()
        return 0

    dispatch = {
        "status": cmd_status,
        "start": cmd_start,
        "stop": cmd_stop,
        "restart": cmd_restart,
        "logs": cmd_logs,
        "test": cmd_test,
        "client": cmd_client,
    }
    handler = dispatch.get(args.subcommand)
    if handler:
        return handler(args)
    parser.print_help()
    return 1


if __name__ == "__main__":
    sys.exit(main())
