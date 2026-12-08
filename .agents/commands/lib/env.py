# SPDX-License-Identifier: Apache-2.0
# Copyright (c) 2026 Arafat Zahan (@kuasha420)
# Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
# Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

"""
Centralized environment, path, port, and state-directory isolation resolution
for Immortal workspace CLI extensions (.agents/commands).
"""

import os
from pathlib import Path
import re
import sys
from typing import Any, Dict, List, Optional, Union

REPO_ROOT = Path(__file__).resolve().parent.parent.parent.parent

APP_ID = "444090"
BASE_ORACLE_PORT = 7000
BASE_GAME_PORT = 7777
BASE_AUTH_PORT = 9000

_LAUNCH_LOG_REL = Path(
    "pfx/drive_c/users/steamuser/Documents/My Games/Paladins/ChaosGame/Logs/Launch.log"
)


class PortConfig(dict):
    """Dictionary of isolated service ports with attribute access."""

    def __getattr__(self, name: str) -> int:
        try:
            return self[name]
        except KeyError as exc:
            raise AttributeError(name) from exc


def resolve_facade_attr(module_name: str, attr_name: str, fallback: Any) -> Any:
    """Reads an attribute from a loaded top-level command module if present."""
    mod = sys.modules.get(module_name)
    if mod is not None and hasattr(mod, attr_name):
        return getattr(mod, attr_name)
    return fallback


def resolve_dynamic_path(
    cli_override: Optional[Union[str, Path]],
    module_name: str,
    attr_name: str,
    initial_value: Path,
    dynamic_fn: Any,
) -> Path:
    """
    Resolves a path respecting explicit CLI overrides first, then unit-test
    module-attribute patches, then live environment/state resolution.
    """
    if cli_override is not None and str(cli_override).strip():
        return Path(cli_override).expanduser()
    facade_val = resolve_facade_attr(module_name, attr_name, initial_value)
    if Path(facade_val) != initial_value:
        return Path(facade_val)
    return Path(dynamic_fn())


def resolve_dirtyroom_root(repo_root: Optional[Path] = None) -> Path:
    """
    Resolves the dirtyroom root directory.
    Precedence: $IMMORTAL_DIRTYROOM > REPO_ROOT / '.dirtyroom'.
    """
    env_dirtyroom = os.environ.get("IMMORTAL_DIRTYROOM", "").strip()
    if env_dirtyroom:
        return Path(env_dirtyroom).expanduser()
    base_repo = Path(repo_root) if repo_root is not None else REPO_ROOT
    return base_repo / ".dirtyroom"


def resolve_state_dir(
    cli_state_dir: Optional[Union[str, Path]] = None,
    repo_root: Optional[Path] = None,
) -> Path:
    """
    Resolves the mutable runtime state directory isolating per-run PIDs, logs,
    capture ledgers, recorder state, and recordings.
    Precedence: --state-dir > $IMMORTAL_STATE_DIR > <dirtyroom_root>/state.
    """
    if cli_state_dir is not None and str(cli_state_dir).strip():
        return Path(cli_state_dir).expanduser()
    env_state = os.environ.get("IMMORTAL_STATE_DIR", "").strip()
    if env_state:
        return Path(env_state).expanduser()
    return resolve_dirtyroom_root(repo_root=repo_root) / "state"


def resolve_steam_root() -> Path:
    """Discovers the active Steam client root directory under $HOME."""
    env_steam = os.environ.get("STEAM_COMPAT_CLIENT_INSTALL_PATH", "").strip()
    if env_steam:
        return Path(env_steam).expanduser()

    home = Path.home()
    candidates = [
        home / ".local" / "share" / "Steam",
        home / ".steam" / "root",
        home / ".steam" / "steam",
        home / ".var" / "app" / "com.valvesoftware.Steam" / ".local" / "share" / "Steam",
    ]
    for cand in candidates:
        if cand.is_dir():
            return cand
    return candidates[0]


def _parse_libraryfolders_vdf(vdf_path: Path) -> tuple[List[Path], Optional[Path]]:
    """
    Extracts Steam library root paths from libraryfolders.vdf and identifies
    which library contains Paladins AppID 444090 when listed.
    """
    try:
        content = vdf_path.read_text(encoding="utf-8", errors="replace")
    except OSError:
        return [], None

    libs: List[Path] = []
    app_lib: Optional[Path] = None
    current_path: Optional[Path] = None
    in_apps = False
    depth = 0

    for raw_line in content.splitlines():
        line = raw_line.strip()
        if not line:
            continue
        if line == "{":
            depth += 1
            continue
        if line == "}":
            if in_apps and depth <= 3:
                in_apps = False
            if depth <= 2:
                current_path = None
            depth = max(0, depth - 1)
            continue

        m_path = re.match(r'^"path"\s+"([^"]+)"$', line, re.IGNORECASE)
        if m_path:
            current_path = Path(m_path.group(1).replace("\\\\", "\\")).expanduser()
            if current_path not in libs:
                libs.append(current_path)
            continue

        if re.match(r'^"apps"$', line, re.IGNORECASE):
            in_apps = True
            continue

        if in_apps and current_path is not None:
            m_app = re.match(r'^"(\d+)"\s+"[^"]*"$', line)
            if m_app and m_app.group(1) == APP_ID:
                app_lib = current_path

    return libs, app_lib


def discover_steam_library_folders(steam_root: Optional[Path] = None) -> List[Path]:
    """
    Returns ordered candidate Steam library roots, prioritizing the library
    containing AppID 444090 in libraryfolders.vdf.
    """
    root = steam_root or resolve_steam_root()
    vdf_candidates = [
        root / "config" / "libraryfolders.vdf",
        root / "steamapps" / "libraryfolders.vdf",
    ]

    ordered: List[Path] = []
    for vdf_path in vdf_candidates:
        if not vdf_path.is_file():
            continue
        libs, app_lib = _parse_libraryfolders_vdf(vdf_path)
        if app_lib is not None and app_lib not in ordered:
            ordered.append(app_lib)
        for lib in libs:
            if lib not in ordered:
                ordered.append(lib)

    if root not in ordered:
        ordered.append(root)
    return ordered


def resolve_paladins_install() -> Path:
    """
    Resolves the Paladins install root directory.
    Precedence:
      1. $PALADINS_INSTALL_PATH
      2. $IMMORTAL_UPK_DIR/../..
      3. Steam libraryfolders.vdf (AppID 444090 library first)
      4. $HOME/.local/share/Steam/steamapps/common/Paladins
    """
    env_install = os.environ.get("PALADINS_INSTALL_PATH", "").strip()
    if env_install:
        return Path(env_install).expanduser()

    env_upk = os.environ.get("IMMORTAL_UPK_DIR", "").strip()
    if env_upk:
        upk_norm = os.path.normpath(os.path.join(os.path.expanduser(env_upk), "..", ".."))
        return Path(upk_norm)

    for lib_root in discover_steam_library_folders():
        cand = lib_root / "steamapps" / "common" / "Paladins"
        if cand.is_dir():
            return cand

    return Path.home() / ".local" / "share" / "Steam" / "steamapps" / "common" / "Paladins"


def resolve_compat_data() -> Path:
    """
    Resolves Steam Proton compatdata prefix for Paladins (AppID 444090).
    Precedence:
      1. $PALADINS_COMPAT_DATA
      2. $STEAM_COMPAT_DATA_PATH
      3. Sibling compatdata/444090 of resolved Paladins install or libraryfolders.vdf
      4. $HOME/.local/share/Steam/steamapps/compatdata/444090
    """
    for var_name in ("PALADINS_COMPAT_DATA", "STEAM_COMPAT_DATA_PATH"):
        env_val = os.environ.get(var_name, "").strip()
        if env_val:
            return Path(env_val).expanduser()

    install = resolve_paladins_install()
    if install.parent.name == "common" and install.parent.parent.name == "steamapps":
        sibling_compat = install.parent.parent / "compatdata" / APP_ID
        if sibling_compat.is_dir():
            return sibling_compat

    for lib_root in discover_steam_library_folders():
        cand = lib_root / "steamapps" / "compatdata" / APP_ID
        if cand.is_dir():
            return cand

    return Path.home() / ".local" / "share" / "Steam" / "steamapps" / "compatdata" / APP_ID


def resolve_proton_bin() -> Optional[Path]:
    """
    Discovers the Proton runner binary.
    Precedence: $PROTON_BIN > Steam compatibilitytools.d / steamapps Proton installs.
    Returns None if no Proton runner is found.
    """
    env_proton = os.environ.get("PROTON_BIN", "").strip()
    if env_proton:
        return Path(env_proton).expanduser()

    steam_root = resolve_steam_root()
    compat_roots = [
        steam_root / "compatibilitytools.d",
        Path.home() / ".local" / "share" / "Steam" / "compatibilitytools.d",
        Path.home() / ".steam" / "root" / "compatibilitytools.d",
    ]
    preferred = ("GE-Proton9-15",)
    for compat_dir in compat_roots:
        if not compat_dir.is_dir():
            continue
        for name in preferred:
            cand = compat_dir / name / "proton"
            if cand.is_file():
                return cand
        for entry in sorted(compat_dir.iterdir(), reverse=True):
            cand = entry / "proton"
            if cand.is_file():
                return cand

    for lib_root in discover_steam_library_folders(steam_root):
        common_dir = lib_root / "steamapps" / "common"
        if not common_dir.is_dir():
            continue
        for entry in sorted(common_dir.glob("Proton*"), reverse=True):
            cand = entry / "proton"
            if cand.is_file():
                return cand

    return None


def resolve_ports(port_offset: Optional[int] = None) -> PortConfig:
    """
    Computes isolated service ports honoring explicit port_offset or $IMMORTAL_PORT_OFFSET.
    Base ports: oracle=7000, game=7777, auth=9000.
    """
    if port_offset is None:
        raw_offset = os.environ.get("IMMORTAL_PORT_OFFSET", "").strip()
        if raw_offset:
            try:
                offset = int(raw_offset, 10)
            except ValueError as exc:
                raise ValueError(f"Invalid IMMORTAL_PORT_OFFSET '{raw_offset}': must be an integer") from exc
        else:
            offset = 0
    else:
        offset = int(port_offset)

    if offset < 0:
        raise ValueError(f"Port offset must be >= 0, got {offset}")

    ports = {
        "oracle": BASE_ORACLE_PORT + offset,
        "game": BASE_GAME_PORT + offset,
        "auth": BASE_AUTH_PORT + offset,
    }
    for name, value in ports.items():
        if value < 1 or value > 65535:
            raise ValueError(f"Resolved {name} port {value} (offset {offset}) out of valid TCP/UDP range 1..65535")

    return PortConfig(ports)


def build_proton_env(
    compat_data: Optional[Path] = None,
    steam_root: Optional[Path] = None,
    base_env: Optional[Dict[str, str]] = None,
) -> Dict[str, str]:
    """Builds environment variables required to run Paladins under Proton."""
    env = dict(base_env if base_env is not None else os.environ)
    env["STEAM_COMPAT_CLIENT_INSTALL_PATH"] = str(steam_root or resolve_steam_root())
    env["STEAM_COMPAT_DATA_PATH"] = str(compat_data or resolve_compat_data())
    env["STEAM_COMPAT_APP_ID"] = APP_ID
    env["SteamAppId"] = APP_ID
    env["SteamGameId"] = APP_ID
    return env


def get_launch_log_path_from_compat(compat_data: Optional[Path] = None) -> str:
    """Returns the client Launch.log path inside the resolved Proton compatdata."""
    compat = compat_data or resolve_compat_data()
    return str(compat / _LAUNCH_LOG_REL)


def get_recorder_pid_file(
    cli_state_dir: Optional[Union[str, Path]] = None,
    repo_root: Optional[Path] = None,
) -> Path:
    """Returns the isolated recorder state JSON path inside state_dir."""
    return resolve_state_dir(cli_state_dir=cli_state_dir, repo_root=repo_root) / "immortal_recorder.json"


def get_recordings_dir(
    cli_state_dir: Optional[Union[str, Path]] = None,
    repo_root: Optional[Path] = None,
) -> Path:
    """Returns the isolated recordings directory inside state_dir."""
    return resolve_state_dir(cli_state_dir=cli_state_dir, repo_root=repo_root) / "recordings"


def get_flight_server_log(
    cli_state_dir: Optional[Union[str, Path]] = None,
    repo_root: Optional[Path] = None,
) -> Path:
    """Returns the isolated flight_server.log path inside state_dir."""
    return resolve_state_dir(cli_state_dir=cli_state_dir, repo_root=repo_root) / "flight_server.log"


def get_capture_state_path(
    cli_state_dir: Optional[Union[str, Path]] = None,
    repo_root: Optional[Path] = None,
) -> Path:
    """Returns the isolated capture_state.json path inside state_dir."""
    return resolve_state_dir(cli_state_dir=cli_state_dir, repo_root=repo_root) / "capture_state.json"
