# SPDX-License-Identifier: Apache-2.0
# Copyright (c) 2026 Arafat Zahan (@kuasha420)
# Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
# Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

"""
Steam localconfig.vdf discovery and LaunchOptions slice wrapping helpers.
"""

import glob
import os
from pathlib import Path
import re
import subprocess
from typing import List, Optional

from lib.capture.isolation import SLICE_NAME
from lib.env import APP_ID, resolve_steam_root

STEAM_CONFIG_GLOB = os.path.expanduser("~/.local/share/Steam/userdata/*/config/localconfig.vdf")


def find_active_localconfig_vdf() -> Optional[Path]:
    """Finds the most recently modified Steam localconfig.vdf containing Paladins AppID 444090."""
    steam_glob = str(resolve_steam_root() / "userdata" / "*" / "config" / "localconfig.vdf")
    candidates = list(dict.fromkeys(glob.glob(steam_glob) + glob.glob(STEAM_CONFIG_GLOB)))
    matching: List[Path] = []
    for cand in candidates:
        p = Path(cand)
        if not p.is_file():
            continue
        try:
            content = p.read_text(encoding="utf-8", errors="replace")
            if f'"{APP_ID}"' in content:
                matching.append(p)
        except OSError:
            continue

    if not matching:
        return None
    matching.sort(key=lambda x: x.stat().st_mtime, reverse=True)
    return matching[0]


def parse_steam_launch_options(vdf_content: str) -> Optional[str]:
    """Extracts the LaunchOptions string for 444090 from Steam localconfig.vdf content."""
    m_block = re.search(rf'"{APP_ID}"\s*\{{([^}}]*)\}}', vdf_content, re.DOTALL)
    if not m_block:
        return None
    block_text = m_block.group(1)
    m_opts = re.search(r'"LaunchOptions"\s*"([^"]*)"', block_text)
    if m_opts:
        return m_opts.group(1)
    return None


def wrap_launch_options_with_slice(options: str, slice_name: str = SLICE_NAME) -> str:
    """
    Wraps existing Steam LaunchOptions inside the systemd slice runner with
    scope-escape prevention environment variables.
    """
    env_prefix = "PRESSURE_VESSEL_SYSTEMD_SCOPE=0 STEAM_LAUNCH_WRAPPER_SCOPE=0"
    runner = (
        f"{env_prefix} systemd-run --user --scope --slice={slice_name} "
        f"--setenv=PRESSURE_VESSEL_SYSTEMD_SCOPE=0 --setenv=STEAM_LAUNCH_WRAPPER_SCOPE=0 -- "
    )
    clean = unwrap_launch_options_from_slice(options.strip())
    if not clean or clean == "%command%":
        return f"{runner}%command%"
    return f"{runner}{clean}"


def unwrap_launch_options_from_slice(options: str) -> str:
    """Removes the systemd-run slice wrapper from Steam LaunchOptions."""
    clean = re.sub(
        r"^(?:PRESSURE_VESSEL_SYSTEMD_SCOPE=\d+\s+STEAM_LAUNCH_WRAPPER_SCOPE=\d+\s+)?systemd-run\s+--user\s+--scope\s+--slice=[^\s]+(?:\s+--setenv=[^\s]+)*\s+--\s*",
        "",
        options.strip(),
    ).strip()
    return clean


def update_steam_launch_options(vdf_content: str, new_options: str) -> str:
    """
    Updates or inserts the LaunchOptions field inside the 444090 app block.
    Preserves all other settings, indentation, and structure.
    """
    m_block = re.search(rf'("{APP_ID}"\s*\{{)([^}}]*)(\}})', vdf_content, re.DOTALL)
    if not m_block:
        raise ValueError(f'Could not find "{APP_ID}" app block in VDF content.')

    prefix_hdr = m_block.group(1)
    block_body = m_block.group(2)
    suffix_tail = m_block.group(3)

    if re.search(r'"LaunchOptions"\s*"[^"]*"', block_body):
        new_body = re.sub(
            r'"LaunchOptions"\s*"[^"]*"',
            lambda _: f'"LaunchOptions"\t\t"{new_options}"',
            block_body,
        )
    else:
        new_body = f'\n\t\t\t\t\t\t"LaunchOptions"\t\t"{new_options}"' + block_body

    return vdf_content[: m_block.start()] + prefix_hdr + new_body + suffix_tail + vdf_content[m_block.end() :]


def is_steam_running() -> bool:
    """Checks if any native steam process is running."""
    try:
        proc = subprocess.run(["pgrep", "-x", "steam"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        return proc.returncode == 0
    except OSError:
        return False
