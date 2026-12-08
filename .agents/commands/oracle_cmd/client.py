# SPDX-License-Identifier: Apache-2.0
# Copyright (c) 2026 Arafat Zahan (@kuasha420)
# Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
# Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

"""
Retail Paladins client launcher targeting the local Wine oracle server.
"""

import argparse
import os
import subprocess
import sys

from lib.env import build_proton_env, resolve_paladins_install, resolve_proton_bin
from oracle_cmd.paths import (
    DEFAULT_GAME,
    active_client_log,
    apply_preset,
    format_extra_query,
    resolve_oracle_port,
)


def cmd_client(args: argparse.Namespace) -> int:
    """Launches the retail Paladins game client connected to the oracle server."""
    apply_preset(args, apply_map=False)
    host = getattr(args, "host", "127.0.0.1")
    port = resolve_oracle_port(args)
    game_mode = getattr(args, "game", None) or DEFAULT_GAME
    team = str(getattr(args, "team", "") or "")
    extra_query = str(getattr(args, "extra_query", "") or "")
    url_suffix = format_extra_query(team=team, extra_query=extra_query)
    map_query = getattr(args, "map", "") or f"?game={game_mode}?name=Player{url_suffix}"

    connect_url = f"{host}:{port}{map_query}"
    print(f"[*] Launching Paladins client connected to Oracle ({connect_url})...")

    client_path = str(resolve_paladins_install() / "Binaries" / "Win64" / "ShippingPC-ChaosGame.exe")
    proton_bin_path = resolve_proton_bin()
    proton_bin = str(proton_bin_path) if proton_bin_path is not None else ""

    if not os.path.isfile(client_path):
        print(f"[!] Error: Client binary not found at {client_path}", file=sys.stderr)
        return 1
    if not proton_bin or not os.path.isfile(proton_bin):
        print(
            f"[!] Error: Proton binary not found (checked $PROTON_BIN and Steam Proton installs): {proton_bin}",
            file=sys.stderr,
        )
        return 1

    env = build_proton_env()
    cmd_args = [
        proton_bin,
        "run",
        client_path,
        connect_url,
        "-steam",
        "-NoEAC",
        "-nomovie",
        "-seekfreeloadingPCConsole",
        "-dumpallmar",
    ]
    if getattr(args, "console_log", False):
        cmd_args.append("-log")

    client_log = active_client_log(args)
    client_log.parent.mkdir(parents=True, exist_ok=True)
    with open(client_log, "w") as log_file:
        proc = subprocess.Popen(cmd_args, env=env, stdout=log_file, stderr=subprocess.STDOUT, start_new_session=True)
        print(f"[*] Paladins client process dispatched (PID: {proc.pid}, logging to {client_log}).")
    return 0
