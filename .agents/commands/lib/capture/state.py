# SPDX-License-Identifier: Apache-2.0
# Copyright (c) 2026 Arafat Zahan (@kuasha420)
# Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
# Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

"""
Capture state ledger persistence and auxiliary process quiesce/relaunch helpers.
"""

import json
import os
from pathlib import Path
import signal
import subprocess
import sys
import time
from typing import Any, Dict, List, Optional, Union

from lib.common import DIRTYROOM_ROOT, pid_is_running
from lib.env import get_capture_state_path, resolve_dirtyroom_root, resolve_state_dir

DEFAULT_CAP_DIR = DIRTYROOM_ROOT / "pcaps"
CAPTURE_STATE_PATH = get_capture_state_path()
STEAM_LAUNCH_BACKUP_PATH = resolve_state_dir() / "steam_launch_options_backup.json"


def get_default_cap_dir() -> Path:
    """Dynamically resolves default pcap archive directory under dirtyroom root."""
    return resolve_dirtyroom_root() / "pcaps"


def get_steam_launch_backup_path(state_dir: Optional[Union[str, Path]] = None) -> Path:
    """Resolves isolated Steam LaunchOptions backup ledger inside state_dir."""
    return resolve_state_dir(state_dir) / "steam_launch_options_backup.json"


def load_capture_state(
    state_file: Optional[Union[str, Path]] = None,
    state_dir: Optional[Union[str, Path]] = None,
) -> Dict[str, Any]:
    """Loads runtime capture state from the isolated state ledger."""
    p = Path(state_file) if state_file else get_capture_state_path(state_dir)
    if not p.is_file():
        return {}
    try:
        with open(p, "r", encoding="utf-8") as f:
            return json.load(f)
    except (OSError, json.JSONDecodeError):
        return {}


def save_capture_state(
    state: Dict[str, Any],
    state_file: Optional[Union[str, Path]] = None,
    state_dir: Optional[Union[str, Path]] = None,
) -> None:
    """Atomically saves runtime capture state to the isolated state ledger."""
    p = Path(state_file) if state_file else get_capture_state_path(state_dir)
    p.parent.mkdir(parents=True, exist_ok=True)
    tmp_path = p.with_suffix(".json.tmp")
    with open(tmp_path, "w", encoding="utf-8") as f:
        json.dump(state, f, indent=2)
    os.replace(tmp_path, p)


def clear_capture_state(
    state_file: Optional[Union[str, Path]] = None,
    state_dir: Optional[Union[str, Path]] = None,
) -> None:
    """Cleans up the runtime capture state ledger."""
    p = Path(state_file) if state_file else get_capture_state_path(state_dir)
    if p.exists():
        try:
            p.unlink()
        except OSError as exc:
            print(f"[!] Warning: Could not remove capture state {p}: {exc}", file=sys.stderr)


def quiesce_process(name: str = "qbittorrent") -> Optional[int]:
    """
    Sends graceful SIGTERM to a named process.
    Waits up to 3 seconds for exit. Never uses SIGKILL.
    Returns the PID if terminated, or None.
    """
    try:
        proc = subprocess.run(["pgrep", "-x", name], stdout=subprocess.PIPE, text=True)
        pids = [int(p) for p in proc.stdout.splitlines() if p.strip().isdigit()]
        if not pids:
            return None
        target_pid = pids[0]
        os.kill(target_pid, signal.SIGTERM)

        start_t = time.time()
        while time.time() - start_t < 3.0:
            if not pid_is_running(target_pid):
                return target_pid
            time.sleep(0.1)
        return target_pid
    except (OSError, ProcessLookupError):
        return None


def relaunch_process(cmd: List[str]) -> None:
    """Relaunches a background application cleanly."""
    try:
        subprocess.Popen(cmd, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True)
    except OSError as e:
        print(f"[!] Warning: Failed to relaunch {' '.join(cmd)}: {e}", file=sys.stderr)
