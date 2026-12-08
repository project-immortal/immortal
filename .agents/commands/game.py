#!/usr/bin/env python3
# Control and inspect Paladins game and server processes
# SPDX-License-Identifier: Apache-2.0
# Copyright (c) 2026 Arafat Zahan (@kuasha420)

import argparse
import os
from pathlib import Path
import subprocess
import sys
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
from lib.common import REPO_ROOT, find_game_and_server_processes, kill_game_and_server
from lib.env import (
    BASE_GAME_PORT,
    build_proton_env,
    resolve_paladins_install,
    resolve_ports,
    resolve_proton_bin,
    resolve_state_dir,
)


def _is_target_server_running(game_port: int, auth_port: int) -> bool:
    for proc in find_game_and_server_processes():
        cmdline = proc.get("cmdline", "")
        if "immortal-server" not in cmdline:
            continue
        if f"--game-port {game_port}" in cmdline or f"--auth-port {auth_port}" in cmdline:
            return True
        if game_port == BASE_GAME_PORT and "--game-port" not in cmdline:
            return True
    return False


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        prog="agyis game",
        description="Control and inspect Paladins game and server processes",
    )
    parser.add_argument(
        "action",
        choices=["status", "start", "kill", "logs", "client"],
        help="Action to perform",
    )
    parser.add_argument("target", nargs="?", default="client", help="Target component for logs (client/server)")
    parser.add_argument("--map", help="Target map URL to load")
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
    return parser


def main(argv=None):
    parser = build_parser()
    args = parser.parse_args(argv)
    state_dir = resolve_state_dir(args.state_dir)
    ports = resolve_ports(args.port_offset)
    game_port = ports["game"]
    auth_port = ports["auth"]
    port_offset = game_port - BASE_GAME_PORT

    action = args.action
    if action == "status":
        matches = find_game_and_server_processes()
        if matches:
            print("[*] Running game/server processes:")
            for m in matches:
                print(f"  {m['pid']} {m['cmdline']}")
        else:
            print("[*] No Paladins client or Immortal server processes running.")
        return 0

    elif action == "kill":
        kill_game_and_server()
        print("[*] Terminated all game and server processes.")
        return 0

    elif action == "logs":
        target = args.target or "client"
        log_file = state_dir / "logs" / f"{target}.log"
        if log_file.is_file():
            print(f"[*] Showing last 30 lines of {log_file}:")
            proc = subprocess.run(["tail", "-n", "30", str(log_file)], text=True, stdout=subprocess.PIPE)
            print(proc.stdout)
        else:
            print(f"[*] Log file not found: {log_file}")
        return 0

    elif action in ("start", "client"):
        server_bin = REPO_ROOT / "target" / "release" / "immortal-server"
        if not server_bin.is_file():
            server_bin = REPO_ROOT / "target" / "debug" / "immortal-server"

        if action == "start":
            if not _is_target_server_running(game_port, auth_port):
                if server_bin.is_file():
                    server_log = state_dir / "logs" / "server.log"
                    server_log.parent.mkdir(parents=True, exist_ok=True)
                    senv = os.environ.copy()
                    senv["RUST_LOG"] = "info,immortal_net=debug,immortal_server=debug"
                    senv["IMMORTAL_SKIP_MATCH_INVITE"] = "1"
                    senv["IMMORTAL_PORT_OFFSET"] = str(port_offset)
                    senv["IMMORTAL_GAME_PORT"] = str(game_port)
                    senv["IMMORTAL_AUTH_PORT"] = str(auth_port)
                    server_cmd = [
                        str(server_bin),
                        "--game-port",
                        str(game_port),
                        "--auth-port",
                        str(auth_port),
                    ]
                    with open(server_log, "a") as slog:
                        subprocess.Popen(
                            server_cmd,
                            env=senv,
                            stdout=slog,
                            stderr=subprocess.STDOUT,
                            start_new_session=True,
                        )
                    print(
                        f"[*] immortal-server daemon started (game={game_port}, auth={auth_port}, logging to {server_log})."
                    )
                    time.sleep(0.5)
                else:
                    print(f"[!] Warning: immortal-server binary not found at {server_bin}.")
            else:
                print(f"[*] immortal-server is already running on game={game_port}/auth={auth_port}.")

        default_map_url = (
            "Shootingrange_P?game=TgGame.TgGame_Paladins_ShootingRange"
            "?GameState=OGS_NoSession?GameMode=0?name=Player"
            "?map_instance_id=1282927737?Team=255"
        )
        map_arg = args.map
        if not map_arg and args.target and args.target not in ("client", "server"):
            map_arg = args.target

        chosen_map = default_map_url
        if map_arg:
            if map_arg in ("Shootingrange_P", "shootingrange", "ShootingRange"):
                chosen_map = default_map_url
            else:
                chosen_map = map_arg

        print(f"[*] Launching game client ({action} mode with map: {chosen_map}, auth=127.0.0.1:{auth_port})...")
        client_path = str(resolve_paladins_install() / "Binaries" / "Win64" / "ShippingPC-ChaosGame.exe")
        proton_bin_path = resolve_proton_bin()
        if proton_bin_path is None or not os.path.isfile(str(proton_bin_path)):
            print(
                "[!] Error: Proton binary not found (set $PROTON_BIN or install Steam Proton).",
                file=sys.stderr,
            )
            return 1

        env = build_proton_env()
        cmd_args = [str(proton_bin_path), "run", client_path]
        if action == "client" or map_arg:
            cmd_args.append(chosen_map)
        cmd_args.extend([
            "-steam",
            "-NoEAC",
            "-nomovie",
            f"-hostx=127.0.0.1:{auth_port}",
            "-tcp=1",
            "-dumpmar",
            "-dumpallmar",
            "-seekfreeloadingPCConsole",
        ])
        log_path = state_dir / "logs" / "client.log"
        log_path.parent.mkdir(parents=True, exist_ok=True)
        with open(log_path, "w") as log_file:
            subprocess.Popen(cmd_args, env=env, stdout=log_file, stderr=subprocess.STDOUT, start_new_session=True)
        print(f"[*] Paladins client process dispatched (logging to {log_path}).")
        return 0


if __name__ == "__main__":
    sys.exit(main())
