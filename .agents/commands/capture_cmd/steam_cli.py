# SPDX-License-Identifier: Apache-2.0
# Copyright (c) 2026 Arafat Zahan (@kuasha420)
# Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
# Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

"""
Steam localconfig.vdf LaunchOptions management CLI handler for Paladins (AppID 444090).
"""

import argparse
from datetime import datetime, timezone
import json
from pathlib import Path
import sys

from lib.capture_core import (
    SLICE_NAME,
    find_active_localconfig_vdf,
    get_steam_launch_backup_path,
    is_steam_running,
    parse_steam_launch_options,
    unwrap_launch_options_from_slice,
    update_steam_launch_options,
    wrap_launch_options_with_slice,
)
from lib.env import APP_ID


def cmd_steam_opts(args: argparse.Namespace) -> int:
    """Inspects and manages Steam LaunchOptions for Paladins (AppID 444090)."""
    subaction = args.subaction or "show"
    force = args.force
    custom_vdf = getattr(args, "vdf", None)
    backup_path = get_steam_launch_backup_path(getattr(args, "state_dir", None))

    vdf_path = Path(custom_vdf) if custom_vdf else find_active_localconfig_vdf()
    if not vdf_path or not vdf_path.is_file():
        print(f"[!] Error: No active Steam localconfig.vdf found with AppID {APP_ID}.", file=sys.stderr)
        return 1

    try:
        vdf_content = vdf_path.read_text(encoding="utf-8", errors="replace")
    except OSError as e:
        print(f"[!] Error reading {vdf_path}: {e}", file=sys.stderr)
        return 1

    current_opts = parse_steam_launch_options(vdf_content) or ""
    is_wrapped = f"--slice={SLICE_NAME}" in current_opts and "STEAM_LAUNCH_WRAPPER_SCOPE=0" in current_opts

    if subaction == "show":
        print(f"=== Steam AppID {APP_ID} Launch Options ===")
        print(f"Active VDF:       {vdf_path}")
        print(f"Current Options:  {current_opts if current_opts else '(none)'}")
        print(f"Slice Installed:  {'YES' if is_wrapped else 'NO'}")
        print(f"Steam Running:    {'YES' if is_steam_running() else 'NO'}")
        print("\nRecommended Wrapper:")
        print(f"  {wrap_launch_options_with_slice(current_opts)}")
        return 0

    if is_steam_running() and not force:
        print(
            "[!] Error: Steam is currently running. Steam overwrites localconfig.vdf on shutdown.",
            file=sys.stderr,
        )
        print("    Please exit Steam completely before modifying LaunchOptions, or pass --force.", file=sys.stderr)
        return 1

    if subaction == "install-slice":
        if is_wrapped:
            print("[*] immortalcapture.slice wrapper already installed.")
            return 0

        backup_path.parent.mkdir(parents=True, exist_ok=True)
        backup_data = {
            "vdf_path": str(vdf_path),
            "original_options": current_opts,
            "timestamp": datetime.now(timezone.utc).isoformat(),
        }
        backup_path.write_text(json.dumps(backup_data, indent=2), encoding="utf-8")

        new_opts = wrap_launch_options_with_slice(current_opts)
        updated_vdf = update_steam_launch_options(vdf_content, new_opts)
        vdf_path.write_text(updated_vdf, encoding="utf-8")
        print(f"[*] Installed slice wrapper -> {new_opts}")
        print(f"[*] Backed up original options to {backup_path}")
        return 0

    elif subaction == "set":
        if not args.options:
            print("[!] Error: 'set' requires an options string.", file=sys.stderr)
            return 1
        new_opts = args.options
        updated_vdf = update_steam_launch_options(vdf_content, new_opts)
        vdf_path.write_text(updated_vdf, encoding="utf-8")
        print(f"[*] Set LaunchOptions -> {new_opts}")
        return 0

    elif subaction == "restore":
        if backup_path.is_file():
            try:
                bdata = json.loads(backup_path.read_text(encoding="utf-8"))
                restored_opts = bdata.get("original_options", "")
            except (OSError, json.JSONDecodeError):
                restored_opts = unwrap_launch_options_from_slice(current_opts)
        else:
            restored_opts = unwrap_launch_options_from_slice(current_opts)

        updated_vdf = update_steam_launch_options(vdf_content, restored_opts)
        vdf_path.write_text(updated_vdf, encoding="utf-8")
        if backup_path.is_file():
            backup_path.unlink()
        print(f"[*] Restored LaunchOptions -> '{restored_opts}'")
        return 0

    return 0
