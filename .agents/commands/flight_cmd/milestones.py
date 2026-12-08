# SPDX-License-Identifier: Apache-2.0
# Copyright (c) 2026 Arafat Zahan (@kuasha420)
# Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
# Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

"""
Flight milestone state machine, dual-log tailer, and bounded diagnostics collector.
"""

import os
import sys
import time
from typing import Any, Callable, Dict, List, Optional

MILESTONE_ORDER = [
    "LOBBY_MENU",
    "MATCH_INVITE",
    "GAZEBO",
    "MAP_CHANGE",
    "BROWSE_RANGE",
    "WELCOMED",
    "WORLD_READY",
    "MAP_LOADED",
    "ACTORS_REPLICATED",
]

MILESTONE_SOURCES = {
    "LOBBY_MENU": "client",
    "MATCH_INVITE": "client",
    "GAZEBO": "client",
    "MAP_CHANGE": "client",
    "BROWSE_RANGE": "client",
    "WELCOMED": "client",
    "WORLD_READY": "client",
    "MAP_LOADED": "server",
    "ACTORS_REPLICATED": "server",
}

FLIGHT_TARGET_MAP = {
    "menu": "LOBBY_MENU",
    "invite": "MATCH_INVITE",
    "gazebo": "GAZEBO",
    "map": "MAP_CHANGE",
    "range": "BROWSE_RANGE",
    "welcome": "WELCOMED",
    "world": "WORLD_READY",
    "actors": "ACTORS_REPLICATED",
    "spawn": "ACTORS_REPLICATED",
}


def get_flight_patterns(game_port: int = 7777) -> Dict[str, List[str]]:
    """Returns milestone patterns bound to the resolved UDP game port."""
    return {
        "LOBBY_MENU": ["Changing lobby state from 1 to 2."],
        "MATCH_INVITE": [
            "Sending event 0x3af4",
            "MATCH READY",
            "PopMatchInviteDialog",
        ],
        "GAZEBO": ["Changing lobby state from 2 to 3"],
        "MAP_CHANGE": ["ReceiveChangeMap: mapGameId 1615"],
        "BROWSE_RANGE": [
            "Browse: Shootingrange_P",
            f"LoadMap: 0.0.0.0:{game_port}/Shootingrange_P",
            f"LoadMap: 127.0.0.1:{game_port}/Shootingrange_P",
        ],
        "WELCOMED": ["DevNet: Welcomed by server"],
        "WORLD_READY": [
            "Bringing World shootingrange_p.TheWorld up for play",
            "Bringing World Shootingrange_P.TheWorld up for play",
        ],
        "MAP_LOADED": ["NMT_MapLoaded 0x2A"],
        "ACTORS_REPLICATED": ["emitting UActorChannel opens"],
    }


FLIGHT_PATTERNS = get_flight_patterns(7777)

DIAGNOSTIC_PATTERNS = (
    "Bunch",
    "Overflow",
    "Validation failed",
    "NMT_Failure",
    "Error processing datagram",
)
MAX_DIAGNOSTICS = 50


class LogTailer:
    """Non-blocking file tailer handling log creation, truncation, and rotation."""

    def __init__(self, path: Any, source: str):
        self.path = str(path)
        self.source = source
        self.handle = None
        self.ino: Optional[int] = None
        self.pos: int = 0
        self.warned: bool = False

    def read_new_lines(self) -> List[str]:
        """Reads newly appended lines since the last poll."""
        if not os.path.exists(self.path):
            return []
        try:
            st = os.stat(self.path)
            if self.handle is None or st.st_ino != self.ino or st.st_size < self.pos:
                self.close()
                self.handle = open(self.path, "r", encoding="utf-8", errors="replace")
                self.ino = st.st_ino
                self.pos = 0
            lines = self.handle.readlines()
            if lines:
                self.pos = self.handle.tell()
            return lines
        except OSError as exc:
            if not self.warned:
                print(f"[!] Warning: Error reading {self.path}: {exc}", file=sys.stderr)
                self.warned = True
            return []

    def close(self) -> None:
        """Closes the open file handle if present."""
        if self.handle is not None:
            try:
                self.handle.close()
            except OSError:
                pass
            self.handle = None


def create_milestones() -> Dict[str, Dict[str, Any]]:
    """Creates a fresh milestone tracking dictionary in canonical progression order."""
    return {
        m: {"detected": False, "timestamp": None, "elapsed": None, "line": None, "keyframe": None}
        for m in MILESTONE_ORDER
    }


def compute_post_hold(target_key: str, post_hold_arg: Optional[float]) -> float:
    """Returns post-target hold duration, defaulting to 5.0s for late-stage targets."""
    if post_hold_arg is not None:
        return max(0.0, float(post_hold_arg))
    return 5.0 if target_key in ("WORLD_READY", "ACTORS_REPLICATED") else 0.5


def process_log_lines(
    lines: List[str],
    source: str,
    milestones: Dict[str, Dict[str, Any]],
    diagnostics: List[str],
    flight_start_time: float,
    now_fn: Callable[[], float] = time.time,
    on_milestone: Optional[Callable[[str], None]] = None,
    patterns: Optional[Dict[str, List[str]]] = None,
) -> None:
    """Matches source-specific milestone patterns and captures bounded error diagnostics."""
    active_patterns = patterns or FLIGHT_PATTERNS
    for raw_line in lines:
        clean_line = raw_line.strip()
        if not clean_line:
            continue

        for m_name in MILESTONE_ORDER:
            if MILESTONE_SOURCES.get(m_name) != source or milestones[m_name]["detected"]:
                continue
            for pat in active_patterns[m_name]:
                if pat in clean_line:
                    now = now_fn()
                    elapsed = now - flight_start_time
                    milestones[m_name]["detected"] = True
                    milestones[m_name]["timestamp"] = now
                    milestones[m_name]["elapsed"] = round(elapsed, 2)
                    milestones[m_name]["line"] = clean_line
                    print(f"[+] [FLIGHT] Milestone REACHED: {m_name} (+{elapsed:.2f}s)")
                    if on_milestone is not None:
                        on_milestone(m_name)
                    break

        if len(diagnostics) < MAX_DIAGNOSTICS and any(pat in clean_line for pat in DIAGNOSTIC_PATTERNS):
            diagnostics.append(f"[{source}] {clean_line}")
