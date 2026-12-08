# SPDX-License-Identifier: Apache-2.0
# Copyright (c) 2026 Arafat Zahan (@kuasha420)
# Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
# Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

"""
Path, binary, port, and state-directory resolution for agyis oracle.
"""

import argparse
import os
from pathlib import Path
import re
import shutil
import subprocess
from typing import Dict, List, Optional, Tuple

from lib.common import DIRTYROOM_ROOT, pid_is_running
from lib.env import (
    build_proton_env,
    resolve_dirtyroom_root,
    resolve_dynamic_path,
    resolve_facade_attr,
    resolve_paladins_install,
    resolve_ports,
    resolve_proton_bin,
    resolve_state_dir,
)

_INITIAL_DIRTYROOM_ROOT = DIRTYROOM_ROOT
ORACLE_DIR = DIRTYROOM_ROOT / "oracle"
_INITIAL_ORACLE_DIR = ORACLE_DIR

ORACLE_RUNTIME_BIN = ORACLE_DIR / "runtime" / "Binaries" / "Win64" / "ShippingPC-ChaosGame-Server.exe"
WINE_PREFIX = ORACLE_DIR / "prefix"
_INITIAL_WINE_PREFIX = WINE_PREFIX

_INITIAL_STATE_DIR = resolve_state_dir()
PID_FILE = _INITIAL_STATE_DIR / "retail_server.pid"
_INITIAL_PID_FILE = PID_FILE
LOG_FILE = _INITIAL_STATE_DIR / "retail_server.log"
_INITIAL_LOG_FILE = LOG_FILE
CAPTURE_STATE_FILE = _INITIAL_STATE_DIR / "oracle" / "capture_state.json"
_INITIAL_CAPTURE_STATE_FILE = CAPTURE_STATE_FILE
CAPTURE_LOG_FILE = _INITIAL_STATE_DIR / "oracle_dumpcap.log"
_INITIAL_CAPTURE_LOG_FILE = CAPTURE_LOG_FILE

PCAPS_DIR = DIRTYROOM_ROOT / "pcaps"
_INITIAL_PCAPS_DIR = PCAPS_DIR
UE3_LAUNCH_LOG = Path.home() / "Documents" / "My Games" / "Tempest" / "ChaosGame" / "Logs" / "Launch.log"
_INITIAL_UE3_LAUNCH_LOG = UE3_LAUNCH_LOG

DEFAULT_MAP = "SG_JaguarFalls_Rework_P"
DEFAULT_GAME = "TgGame.TgGame_Paladins"
DEFAULT_PORT = 7000
DEFAULT_MULTIHOME = "127.0.0.1"
STARTUP_WAIT_SECONDS = 5.0

PRESETS: Dict[str, Dict[str, str]] = {
    "shootingrange": {
        "map": "Shootingrange_P",
        "game": "TgGame.TgGame_Paladins_ShootingRange",
        "team": "1",
        "extra_query": "?quickstart=1?numplay=1",
    }
}


def build_candidate_bins(
    dirtyroom_root: Optional[Path] = None,
    paladins_install: Optional[Path] = None,
) -> List[Path]:
    """Builds ordered candidate server/client executables without hardcoded paths."""
    dr = dirtyroom_root or resolve_dirtyroom_root()
    install = paladins_install or resolve_paladins_install()
    o_dir = dr / "oracle"
    return [
        o_dir / "runtime" / "Binaries" / "Win64" / "ShippingPC-ChaosGame-Server.exe",
        o_dir / "bin" / "ShippingPC-ChaosGame-Server.exe",
        dr / "binaries" / "ShippingPC-ChaosGame-Server.exe",
        install / "Binaries" / "Win64" / "ShippingPC-ChaosGame-Server.exe",
        dr / "binaries" / "ShippingPC-ChaosGame.exe",
        install / "Binaries" / "Win64" / "ShippingPC-ChaosGame.exe",
    ]


CANDIDATE_BINS = build_candidate_bins()
_INITIAL_CANDIDATE_BINS = list(CANDIDATE_BINS)


def active_dirtyroom_root() -> Path:
    """Returns dirtyroom root honoring test patches on oracle.DIRTYROOM_ROOT."""
    return resolve_dynamic_path(
        None, "oracle", "DIRTYROOM_ROOT", _INITIAL_DIRTYROOM_ROOT, resolve_dirtyroom_root
    )


def active_state_dir(args: Optional[argparse.Namespace] = None) -> Path:
    """Returns isolated state_dir for oracle artifacts."""
    cli_state = getattr(args, "state_dir", None) if args is not None else None
    return resolve_state_dir(cli_state)


def active_oracle_dir(args: Optional[argparse.Namespace] = None) -> Path:
    """Returns oracle state directory (Launch.prev.log, etc.)."""
    cli_state = getattr(args, "state_dir", None) if args is not None else None
    if cli_state is not None and str(cli_state).strip():
        return resolve_state_dir(cli_state) / "oracle"
    patched = Path(resolve_facade_attr("oracle", "ORACLE_DIR", _INITIAL_ORACLE_DIR))
    if patched != _INITIAL_ORACLE_DIR:
        return patched
    if os.environ.get("IMMORTAL_STATE_DIR", "").strip():
        return resolve_state_dir() / "oracle"
    return resolve_dirtyroom_root() / "oracle"


def active_wine_prefix(args: Optional[argparse.Namespace] = None) -> Path:
    """Returns Wine prefix, isolated per state-dir when --state-dir/$IMMORTAL_STATE_DIR is set."""
    cli_state = getattr(args, "state_dir", None) if args is not None else None
    if cli_state is not None and str(cli_state).strip():
        return resolve_state_dir(cli_state) / "oracle" / "prefix"
    patched = Path(resolve_facade_attr("oracle", "WINE_PREFIX", _INITIAL_WINE_PREFIX))
    if patched != _INITIAL_WINE_PREFIX:
        return patched
    if os.environ.get("IMMORTAL_STATE_DIR", "").strip():
        return resolve_state_dir() / "oracle" / "prefix"
    return active_dirtyroom_root() / "oracle" / "prefix"


def active_pid_file(args: Optional[argparse.Namespace] = None) -> Path:
    """Returns retail_server.pid inside isolated state_dir unless patched."""
    cli_state = getattr(args, "state_dir", None) if args is not None else None
    return resolve_dynamic_path(
        None,
        "oracle",
        "PID_FILE",
        _INITIAL_PID_FILE,
        lambda: active_state_dir(args) / "retail_server.pid",
    ) if not cli_state else (resolve_state_dir(cli_state) / "retail_server.pid")


def active_log_file(args: Optional[argparse.Namespace] = None) -> Path:
    """Returns retail_server.log inside isolated state_dir unless patched."""
    cli_state = getattr(args, "state_dir", None) if args is not None else None
    if cli_state:
        return resolve_state_dir(cli_state) / "retail_server.log"
    return resolve_dynamic_path(
        None,
        "oracle",
        "LOG_FILE",
        _INITIAL_LOG_FILE,
        lambda: active_state_dir(args) / "retail_server.log",
    )


def active_capture_state_file(args: Optional[argparse.Namespace] = None) -> Path:
    """Returns oracle capture_state.json inside isolated state_dir unless patched."""
    cli_state = getattr(args, "state_dir", None) if args is not None else None
    if cli_state:
        return resolve_state_dir(cli_state) / "oracle" / "capture_state.json"
    return resolve_dynamic_path(
        None,
        "oracle",
        "CAPTURE_STATE_FILE",
        _INITIAL_CAPTURE_STATE_FILE,
        lambda: active_state_dir(args) / "oracle" / "capture_state.json",
    )


def active_capture_log_file(args: Optional[argparse.Namespace] = None) -> Path:
    """Returns oracle_dumpcap.log inside isolated state_dir unless patched."""
    cli_state = getattr(args, "state_dir", None) if args is not None else None
    if cli_state:
        return resolve_state_dir(cli_state) / "oracle_dumpcap.log"
    return resolve_dynamic_path(
        None,
        "oracle",
        "CAPTURE_LOG_FILE",
        _INITIAL_CAPTURE_LOG_FILE,
        lambda: active_state_dir(args) / "oracle_dumpcap.log",
    )


def active_pcaps_dir() -> Path:
    """Returns pcaps output directory honoring test patches."""
    return resolve_dynamic_path(
        None,
        "oracle",
        "PCAPS_DIR",
        _INITIAL_PCAPS_DIR,
        lambda: active_dirtyroom_root() / "pcaps",
    )


def active_ue3_launch_log() -> Path:
    """Returns UE3 server Launch.log path honoring test patches."""
    return Path(resolve_facade_attr("oracle", "UE3_LAUNCH_LOG", _INITIAL_UE3_LAUNCH_LOG))


def active_client_log(args: Optional[argparse.Namespace] = None) -> Path:
    """Returns oracle_client.log inside state_dir (or patched DIRTYROOM_ROOT/logs)."""
    cli_state = getattr(args, "state_dir", None) if args is not None else None
    if cli_state or os.environ.get("IMMORTAL_STATE_DIR", "").strip():
        return active_state_dir(args) / "oracle_client.log"
    dr = active_dirtyroom_root()
    if dr != _INITIAL_DIRTYROOM_ROOT:
        return dr / "logs" / "oracle_client.log"
    return active_state_dir(args) / "oracle_client.log"


def resolve_oracle_port(args: Optional[argparse.Namespace] = None) -> int:
    """Resolves oracle UDP port from --port, --port-offset, or $IMMORTAL_PORT_OFFSET."""
    explicit = getattr(args, "port", None) if args is not None else None
    if explicit is not None:
        return int(explicit)
    offset = getattr(args, "port_offset", None) if args is not None else None
    return resolve_ports(offset)["oracle"]


def resolve_binary_and_dir() -> Tuple[Optional[Path], Optional[Path]]:
    """Resolves target binary and working directory where ../../ChaosGame is accessible."""
    facade_cands = resolve_facade_attr("oracle", "CANDIDATE_BINS", _INITIAL_CANDIDATE_BINS)
    candidates = facade_cands if list(facade_cands) != _INITIAL_CANDIDATE_BINS else build_candidate_bins()

    for bin_path in candidates:
        if bin_path.is_file():
            bdir = bin_path.parent
            if (bdir / ".." / ".." / "ChaosGame").resolve().is_dir():
                return bin_path, bdir
            real_bin = bin_path.resolve()
            real_dir = real_bin.parent
            if (real_dir / ".." / ".." / "ChaosGame").resolve().is_dir():
                return real_bin, real_dir

    for bin_path in candidates:
        real_bin = bin_path.resolve()
        if real_bin.is_file():
            return real_bin, real_bin.parent

    return None, None


def pid_running(pid: int) -> bool:
    """Checks process liveness honoring test patches on oracle.pid_is_running."""
    fn = resolve_facade_attr("oracle", "pid_is_running", pid_is_running)
    return bool(fn(pid))


def get_active_pid(args: Optional[argparse.Namespace] = None) -> Optional[int]:
    """Reads PID file and verifies if process is actively executing."""
    pid_file = active_pid_file(args)
    if pid_file.is_file():
        try:
            pid = int(pid_file.read_text().strip())
            if pid_running(pid):
                return pid
        except (ValueError, OSError):
            pass
    return None


def is_udp_port_bound(port: int) -> bool:
    """Checks whether the specified UDP port is listening."""
    try:
        proc = subprocess.run(
            ["ss", "-ulnp"],
            stdout=subprocess.PIPE,
            stderr=subprocess.DEVNULL,
            text=True,
        )
        pattern = re.compile(rf":{port}(?:\s|$)")
        for line in proc.stdout.splitlines():
            if pattern.search(line):
                return True
    except (OSError, subprocess.SubprocessError):
        return False
    return False


def get_process_rss_mb(pid: int) -> Optional[float]:
    """Returns the RSS memory usage of the process in MB."""
    try:
        proc = subprocess.run(
            ["ps", "-o", "rss=", "-p", str(pid)],
            stdout=subprocess.PIPE,
            stderr=subprocess.DEVNULL,
            text=True,
        )
        out = proc.stdout.strip()
        if out:
            return float(out) / 1024.0
    except (OSError, subprocess.SubprocessError, ValueError):
        return None
    return None


def resolve_server_runner(args: Optional[argparse.Namespace] = None) -> Tuple[str, List[str], Dict[str, str]]:
    """
    Standardizes on headless system Wine (fast startup, lightweight, no GPU overhead).
    Falls back to Proton discovery ($PROTON_BIN > Steam) if system wine is absent.
    """
    wine_prefix = active_wine_prefix(args)
    wine_bin = shutil.which("wine") or "/usr/bin/wine"
    if os.path.isfile(wine_bin) and os.access(wine_bin, os.X_OK):
        env = {
            "WINEPREFIX": str(wine_prefix),
            "WINEDLLOVERRIDES": "mscoree,mshtml=",
            "WINEDEBUG": "-all",
            "OPENSSL_ia32cap": "~0x20000000",
        }
        return wine_bin, [], env

    proton_bin = resolve_proton_bin()
    if proton_bin is not None and os.path.isfile(str(proton_bin)):
        env = build_proton_env(compat_data=active_oracle_dir(args) / "compatdata", base_env={})
        env.update(
            {
                "OPENSSL_ia32cap": "~0x20000000",
                "WINEDLLOVERRIDES": "mscoree,mshtml=",
                "WINEDEBUG": "-all",
            }
        )
        return str(proton_bin), ["run"], env

    return "", [], {}


def apply_preset(args: argparse.Namespace, apply_map: bool = True) -> None:
    """Applies named preset defaults without overriding explicitly supplied custom flags."""
    preset_name = getattr(args, "preset", None)
    if not preset_name or preset_name not in PRESETS:
        return
    preset = PRESETS[preset_name]
    if apply_map and getattr(args, "map", None) in (None, "", DEFAULT_MAP):
        args.map = preset["map"]
    if getattr(args, "game", None) in (None, "", DEFAULT_GAME):
        args.game = preset["game"]
    if not getattr(args, "team", None):
        args.team = preset["team"]
    if not getattr(args, "extra_query", None):
        args.extra_query = preset["extra_query"]


def format_extra_query(team: str = "", extra_query: str = "") -> str:
    """Builds normalized UE3 URL query suffixes for Team and extra options."""
    suffix = ""
    if team:
        suffix += f"?Team={team}"
    if extra_query:
        suffix += extra_query if extra_query.startswith("?") else f"?{extra_query}"
    return suffix
