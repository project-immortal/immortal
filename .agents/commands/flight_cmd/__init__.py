# SPDX-License-Identifier: Apache-2.0
# Copyright (c) 2026 Arafat Zahan (@kuasha420)
# Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
# Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

"""
Modular components for the agyis flight verification runner.
"""

from flight_cmd.milestones import (
    DIAGNOSTIC_PATTERNS,
    FLIGHT_PATTERNS,
    FLIGHT_TARGET_MAP,
    MAX_DIAGNOSTICS,
    MILESTONE_ORDER,
    MILESTONE_SOURCES,
    LogTailer,
    compute_post_hold,
    create_milestones,
    get_flight_patterns,
    process_log_lines,
)
from flight_cmd.report import (
    build_summary_markdown,
    extract_keyframe,
    print_flight_report,
)
from flight_cmd.runner import (
    _monitor_flight_logs,
    launch_client,
    perform_flight_auto_accept,
    run_flight,
)

__all__ = [
    "DIAGNOSTIC_PATTERNS",
    "FLIGHT_PATTERNS",
    "FLIGHT_TARGET_MAP",
    "MAX_DIAGNOSTICS",
    "MILESTONE_ORDER",
    "MILESTONE_SOURCES",
    "LogTailer",
    "_monitor_flight_logs",
    "build_summary_markdown",
    "compute_post_hold",
    "create_milestones",
    "extract_keyframe",
    "get_flight_patterns",
    "launch_client",
    "perform_flight_auto_accept",
    "print_flight_report",
    "process_log_lines",
    "run_flight",
]
