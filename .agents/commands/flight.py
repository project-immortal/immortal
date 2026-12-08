#!/usr/bin/env python3
# Vector 4 automated flight test runner and watchdog
# SPDX-License-Identifier: Apache-2.0
# Copyright (c) 2026 Arafat Zahan (@kuasha420)

import argparse
from pathlib import Path
import subprocess  # noqa: F401
import sys
import time  # noqa: F401
from typing import List, Optional

sys.path.insert(0, str(Path(__file__).resolve().parent))
from flight_cmd import (  # noqa: F401
    DIAGNOSTIC_PATTERNS,
    FLIGHT_PATTERNS,
    FLIGHT_TARGET_MAP,
    MAX_DIAGNOSTICS,
    MILESTONE_ORDER,
    MILESTONE_SOURCES,
    LogTailer,
    _monitor_flight_logs,
    build_summary_markdown,
    compute_post_hold,
    create_milestones,
    extract_keyframe,
    get_flight_patterns,
    launch_client,
    perform_flight_auto_accept,
    print_flight_report,
    process_log_lines,
    run_flight,
)
from lib.capture_core import inspect_sdd_status  # noqa: F401
from lib.common import (  # noqa: F401
    DIRTYROOM_ROOT,
    RECORD_PID_FILE,
    REPO_ROOT,
    ensure_immortal_server_built,
    find_game_and_server_processes,
    get_launch_log_path,
    is_ydotoold_running,
    kill_game_and_server,
    start_recording,
    stop_recording,
)


def _parse_flight_args(argv: Optional[List[str]] = None) -> argparse.Namespace:
    """Parses CLI arguments for the Vector 4 flight harness."""
    parser = argparse.ArgumentParser(
        prog="agyis flight",
        description="Vector 4 automated flight test runner and watchdog",
    )
    parser.add_argument("--timeout", type=int, default=90, help="Max flight run duration in seconds (default: 90)")
    parser.add_argument(
        "--target",
        choices=list(FLIGHT_TARGET_MAP.keys()),
        default="map",
        help="Target milestone to reach (default: map)",
    )
    parser.add_argument(
        "--record",
        dest="record",
        action="store_true",
        default=True,
        help="Enable screen recording with agentic preset 480p 3fps (default: True)",
    )
    parser.add_argument("--no-record", dest="record", action="store_false", help="Disable screen recording")
    parser.add_argument(
        "--manual",
        action="store_true",
        help="Disable automated input/click interaction on match invite",
    )
    parser.add_argument(
        "--post-hold",
        type=float,
        default=None,
        help="Seconds to continue tailing logs after target milestone (default: 5.0 for world/actors/spawn, 0.5 otherwise)",
    )
    parser.add_argument(
        "--force-rebuild",
        action="store_true",
        help="Force release rebuild of immortal-server before starting flight",
    )
    parser.add_argument(
        "--state-dir",
        default=None,
        help="Isolated runtime state directory (overrides $IMMORTAL_STATE_DIR)",
    )
    parser.add_argument(
        "--port-offset",
        type=int,
        default=None,
        help="Port offset added to base game/auth ports (overrides $IMMORTAL_PORT_OFFSET)",
    )
    parser.add_argument("--json", action="store_true", help="Output flight test results as JSON")
    return parser.parse_args(argv)


def main(argv: Optional[List[str]] = None) -> int:
    """Entrypoint for agyis flight."""
    args = _parse_flight_args(argv)
    return run_flight(args)


if __name__ == "__main__":
    sys.exit(main())
