# SPDX-License-Identifier: Apache-2.0
# Copyright (c) 2026 Arafat Zahan (@kuasha420)
# Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
# Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

"""
Vector 4 automated flight execution loop, client/server orchestration, and isolation wiring.
"""

import argparse
from datetime import datetime
import inspect
import json
import os
from pathlib import Path
import subprocess
import sys
import time
from typing import Any, Dict, List, Optional, Union

from flight_cmd.milestones import (
    FLIGHT_TARGET_MAP,
    LogTailer,
    compute_post_hold,
    create_milestones,
    get_flight_patterns,
    process_log_lines,
)
from flight_cmd.report import build_summary_markdown, extract_keyframe, print_flight_report
from lib.capture_core import inspect_sdd_status
from lib.common import (
    REPO_ROOT,
    button_to_hex,
    ensure_immortal_server_built,
    find_game_and_server_processes,
    get_launch_log_path,
    get_window_info,
    is_ydotoold_running,
    kill_game_and_server,
    run_ydotool,
    send_key,
    start_recording,
    stop_recording,
)
from lib.env import (
    BASE_GAME_PORT,
    build_proton_env,
    get_flight_server_log,
    get_recorder_pid_file,
    get_recordings_dir,
    resolve_facade_attr,
    resolve_paladins_install,
    resolve_ports,
    resolve_proton_bin,
    resolve_state_dir,
)


def perform_flight_auto_accept() -> None:
    """Auto-accepts match invite via xdotool window activation and ydotool input."""
    print("[*] [FLIGHT] MATCH_INVITE detected. Waiting 500ms before auto-accept...")
    time.sleep(0.5)
    win = get_window_info("Paladins")
    if win:
        subprocess.run(["xdotool", "windowactivate", "--sync", str(win["window_id"])], check=False)
        time.sleep(0.05)
        target_x = int(win["x"] + 0.5 * win["width"])
        target_y = int(win["y"] + 0.75 * win["height"])
        btn_hex = button_to_hex(1, state="click")
        run_ydotool("mousemove", "--absolute", str(target_x), str(target_y))
        time.sleep(0.02)
        run_ydotool("click", btn_hex)
        time.sleep(0.05)
        send_key("Return")
        print(f"[*] [FLIGHT] Auto-accepted match invite via click at ({target_x}, {target_y}) and Return.")
    else:
        send_key("Return")
        print("[*] [FLIGHT] Paladins window not found for xdotool; dispatched Return key via ydotool.")


def launch_client(
    auth_port: Optional[int] = None,
    state_dir: Optional[Union[str, Path]] = None,
) -> Optional[subprocess.Popen]:
    """Launches retail Paladins client connected to local immortal-server auth gateway."""
    client_path = str(resolve_paladins_install() / "Binaries" / "Win64" / "ShippingPC-ChaosGame.exe")
    proton_bin_path = resolve_proton_bin()
    if proton_bin_path is None:
        print("[!] Error: Proton binary not found (set $PROTON_BIN or install Steam Proton).", file=sys.stderr)
        return None

    repo_root = Path(resolve_facade_attr("flight", "REPO_ROOT", REPO_ROOT))
    resolved_state_dir = resolve_state_dir(state_dir, repo_root=repo_root)
    resolved_auth = auth_port if auth_port is not None else resolve_ports()["auth"]
    env = build_proton_env()

    cmd_args = [
        str(proton_bin_path),
        "run",
        client_path,
        "-steam",
        "-NoEAC",
        "-nomovie",
        f"-hostx=127.0.0.1:{resolved_auth}",
        "-tcp=1",
        "-dumpmar",
        "-dumpallmar",
        "-seekfreeloadingPCConsole",
    ]
    log_path = resolved_state_dir / "logs" / "client.log"
    log_path.parent.mkdir(parents=True, exist_ok=True)
    with open(log_path, "w") as log_file:
        proc = subprocess.Popen(cmd_args, env=env, stdout=log_file, stderr=subprocess.STDOUT, start_new_session=True)
    print(f"[*] Paladins client process dispatched (PID: {proc.pid}, logging to {log_path}).")
    return proc


def _call_launch_client(
    launch_fn: Any,
    auth_port: int,
    state_dir: Path,
) -> Optional[subprocess.Popen]:
    """Calls launch_client while preserving compatibility with 0-arg unit test mocks."""
    try:
        sig = inspect.signature(launch_fn)
        params = sig.parameters
        if "auth_port" in params or any(p.kind == inspect.Parameter.VAR_KEYWORD for p in params.values()):
            return launch_fn(auth_port=auth_port, state_dir=state_dir)
    except (ValueError, TypeError):
        pass
    return launch_fn()


def _monitor_flight_logs(
    target_key: str,
    timeout_sec: int,
    post_hold_sec: float,
    manual: bool,
    launch_log: str,
    flight_server_log: Path,
    server_proc: subprocess.Popen,
    client_proc: Optional[subprocess.Popen],
    milestones: Dict[str, Dict[str, Any]],
    diagnostics: List[str],
    flight_start_time: float,
    game_port: int = BASE_GAME_PORT,
) -> None:
    """Tails both client Launch.log and server flight_server.log until target/hold or exit."""
    invite_handled = False
    client_seen_running = False
    target_reached_at: Optional[float] = None
    client_tailer = LogTailer(launch_log, "client")
    server_tailer = LogTailer(flight_server_log, "server")
    patterns = get_flight_patterns(game_port)

    find_procs_fn = resolve_facade_attr("flight", "find_game_and_server_processes", find_game_and_server_processes)
    auto_accept_fn = resolve_facade_attr("flight", "perform_flight_auto_accept", perform_flight_auto_accept)

    def handle_milestone(m_name: str) -> None:
        nonlocal invite_handled
        if m_name == "MATCH_INVITE" and not manual and not invite_handled:
            invite_handled = True
            auto_accept_fn()

    print(f"[*] [FLIGHT] Monitoring Launch.log and {flight_server_log.name} (timeout: {timeout_sec}s)...")
    try:
        while (time.time() - flight_start_time < timeout_sec) or (
            target_reached_at is not None and (time.time() - target_reached_at) < post_hold_sec
        ):
            process_log_lines(
                client_tailer.read_new_lines(),
                "client",
                milestones,
                diagnostics,
                flight_start_time,
                on_milestone=handle_milestone,
                patterns=patterns,
            )
            process_log_lines(
                server_tailer.read_new_lines(),
                "server",
                milestones,
                diagnostics,
                flight_start_time,
                on_milestone=handle_milestone,
                patterns=patterns,
            )

            if milestones[target_key]["detected"]:
                if target_reached_at is None:
                    target_reached_at = time.time()
                    print(
                        f"[+] [FLIGHT] Target milestone '{target_key}' reached! "
                        f"Holding {post_hold_sec:.2f}s before concluding..."
                    )
                if (time.time() - target_reached_at) >= post_hold_sec:
                    break

            if server_proc.poll() is not None:
                print(
                    f"[!] [FLIGHT] immortal-server exited unexpectedly (code={server_proc.returncode}). Aborting flight.",
                    file=sys.stderr,
                )
                break

            running_procs = find_procs_fn()
            client_active = any("shippingpc-chaosgame" in m["cmdline"].lower() for m in running_procs)
            if client_active:
                client_seen_running = True
            elif client_seen_running and (client_proc is None or client_proc.poll() is not None):
                print(
                    "[!] [FLIGHT] Paladins client process exited before concluding flight. Aborting flight.",
                    file=sys.stderr,
                )
                break
            elif (
                not client_seen_running
                and (time.time() - flight_start_time) > 10.0
                and client_proc is not None
                and client_proc.poll() is not None
            ):
                print(
                    f"[!] [FLIGHT] Client launcher exited early (code={client_proc.returncode}) without game process. Aborting flight.",
                    file=sys.stderr,
                )
                break

            time.sleep(0.2)
    finally:
        client_tailer.close()
        server_tailer.close()


def _prepare_client_launch_log(launch_log: str) -> None:
    if os.path.exists(launch_log):
        try:
            with open(launch_log, "w") as f:
                f.truncate(0)
            print(f"[*] [FLIGHT] Truncated client log: {launch_log}")
        except OSError as e:
            print(f"[!] Warning: Could not truncate {launch_log}: {e}", file=sys.stderr)
    else:
        os.makedirs(os.path.dirname(launch_log), exist_ok=True)
        try:
            open(launch_log, "w").close()
            print(f"[*] [FLIGHT] Initialized client log file: {launch_log}")
        except OSError as e:
            print(f"[!] Warning: Could not initialize {launch_log}: {e}", file=sys.stderr)


def run_flight(args: argparse.Namespace) -> int:
    """Executes end-to-end Vector 4 flight verification with isolated state and ports."""
    target_key = FLIGHT_TARGET_MAP[args.target]
    timeout_sec = int(args.timeout)
    post_hold_sec = compute_post_hold(target_key, args.post_hold)

    repo_root = Path(resolve_facade_attr("flight", "REPO_ROOT", REPO_ROOT))
    cli_state_dir = getattr(args, "state_dir", None)
    state_dir = resolve_state_dir(cli_state_dir, repo_root=repo_root)
    state_dir.mkdir(parents=True, exist_ok=True)
    rec_pid_file = get_recorder_pid_file(cli_state_dir, repo_root=repo_root)
    recordings_dir = get_recordings_dir(cli_state_dir, repo_root=repo_root)
    flight_server_log = get_flight_server_log(cli_state_dir, repo_root=repo_root)

    ports = resolve_ports(getattr(args, "port_offset", None))
    game_port = ports["game"]
    auth_port = ports["auth"]
    port_offset = game_port - BASE_GAME_PORT

    sdd_fn = resolve_facade_attr("flight", "inspect_sdd_status", inspect_sdd_status)
    kill_fn = resolve_facade_attr("flight", "kill_game_and_server", kill_game_and_server)
    ydotool_fn = resolve_facade_attr("flight", "is_ydotoold_running", is_ydotoold_running)
    build_fn = resolve_facade_attr("flight", "ensure_immortal_server_built", ensure_immortal_server_built)
    launch_log_fn = resolve_facade_attr("flight", "get_launch_log_path", get_launch_log_path)
    client_fn = resolve_facade_attr("flight", "launch_client", launch_client)
    start_rec_fn = resolve_facade_attr("flight", "start_recording", start_recording)
    stop_rec_fn = resolve_facade_attr("flight", "stop_recording", stop_recording)
    keyframe_fn = resolve_facade_attr("flight", "extract_keyframe", extract_keyframe)

    print("============================================================")
    print("            IMMORTAL AUTOMATED FLIGHT RUNNER                ")
    print("============================================================")
    print(f"[*] Target Milestone:  {target_key} (option: {args.target})")
    print(f"[*] Timeout Limit:     {timeout_sec}s (post-hold: {post_hold_sec:.2f}s)")
    print(f"[*] State Directory:   {state_dir}")
    print(f"[*] Isolated Ports:    game={game_port}, auth={auth_port} (offset={port_offset})")
    print(f"[*] Screen Recording:  {'ENABLED (agent preset 480p 3fps)' if args.record else 'DISABLED'}")
    print(f"[*] Match Auto-Input:  {'DISABLED (manual mode)' if args.manual else 'ENABLED'}")
    print("============================================================")

    if not args.manual and not ydotool_fn():
        print(
            "[!] Warning: ydotoold does not appear to be running; match invite auto-accept may fail. "
            "Start ydotoold or pass --manual to disable automated input.",
            file=sys.stderr,
        )

    sdd_info = sdd_fn()
    if sdd_info.get("current_mode") == "retail":
        print(
            "[!] Error: Service Discovery (.sdd) is in RETAIL mode; "
            "restore to IMMORTAL mode ('agyis capture restore --mode immortal') before flight.",
            file=sys.stderr,
        )
        return 1
    print(f"[*] [FLIGHT] Service Discovery mode: {sdd_info.get('current_mode', 'unknown').upper()}")

    print("[*] [FLIGHT] Pre-flight cleanup: terminating lingering game & server processes...")
    kill_fn()
    if rec_pid_file.is_file():
        try:
            stop_rec_fn(state_dir=state_dir)
        except OSError as e:
            print(f"[!] Warning: Could not stop leftover recording: {e}", file=sys.stderr)

    server_bin = build_fn(force_rebuild=args.force_rebuild)
    if not server_bin or not os.path.isfile(server_bin):
        print("[!] Error: immortal-server binary unavailable. Cannot start flight.", file=sys.stderr)
        return 1

    launch_log = launch_log_fn()
    _prepare_client_launch_log(launch_log)

    senv = os.environ.copy()
    senv["RUST_LOG"] = "info,immortal_net=debug,immortal_server=debug"
    senv["IMMORTAL_PORT_OFFSET"] = str(port_offset)
    senv["IMMORTAL_GAME_PORT"] = str(game_port)
    senv["IMMORTAL_AUTH_PORT"] = str(auth_port)
    server_cmd = [str(server_bin), "--game-port", str(game_port), "--auth-port", str(auth_port)]
    with open(flight_server_log, "w") as slog:
        server_proc = subprocess.Popen(
            server_cmd, env=senv, stdout=slog, stderr=subprocess.STDOUT, start_new_session=True
        )
    print(f"[*] [FLIGHT] immortal-server daemon started (PID: {server_proc.pid}, logging to {flight_server_log}).")
    time.sleep(0.5)

    rec_file = None
    rec_start_time = None
    if args.record:
        rec_res = start_rec_fn(agent_preset=True, window="screen", state_dir=state_dir)
        if rec_res != 0:
            print(
                f"[!] Warning: Screen recording failed to start (code: {rec_res}); continuing without video.",
                file=sys.stderr,
            )
        elif rec_pid_file.is_file():
            try:
                rec_state = json.loads(rec_pid_file.read_text(encoding="utf-8"))
                rec_file = rec_state.get("output_file")
                rec_start_time = rec_state.get("start_time", time.time())
            except (OSError, json.JSONDecodeError) as e:
                print(f"[!] Warning: Failed to read recording state {rec_pid_file}: {e}", file=sys.stderr)

    print("[*] [FLIGHT] Launching Paladins game client...")
    client_proc = _call_launch_client(client_fn, auth_port=auth_port, state_dir=state_dir)

    milestones = create_milestones()
    diagnostics: List[str] = []
    flight_start_time = time.time()
    if rec_start_time is None:
        rec_start_time = flight_start_time

    _monitor_flight_logs(
        target_key=target_key,
        timeout_sec=timeout_sec,
        post_hold_sec=post_hold_sec,
        manual=args.manual,
        launch_log=launch_log,
        flight_server_log=flight_server_log,
        server_proc=server_proc,
        client_proc=client_proc,
        milestones=milestones,
        diagnostics=diagnostics,
        flight_start_time=flight_start_time,
        game_port=game_port,
    )

    total_flight_duration = round(time.time() - flight_start_time, 2)
    print("[*] [FLIGHT] Initiating post-flight shutdown and evidence extraction...")

    rec_size_bytes = 0
    if args.record:
        stop_rec_fn(state_dir=state_dir)
        if rec_file and os.path.exists(rec_file):
            rec_size_bytes = os.path.getsize(rec_file)

    ts_tag = datetime.now().strftime("%Y%m%d_%H%M%S")
    keyframes_dir = recordings_dir / f"keyframes_{ts_tag}"
    extracted_keyframes: Dict[str, str] = {}

    if rec_file and os.path.exists(rec_file):
        print(f"[*] [FLIGHT] Extracting milestone keyframes from {rec_file}...")
        for m_name, info in milestones.items():
            if info["detected"] and info["timestamp"] is not None:
                offset_in_rec = max(0.0, info["timestamp"] - rec_start_time)
                img_out = str(keyframes_dir / f"{m_name.lower()}.jpg")
                kf_path = keyframe_fn(rec_file, offset_in_rec, img_out)
                if kf_path:
                    info["keyframe"] = kf_path
                    extracted_keyframes[m_name] = kf_path

    kill_fn()

    passed = milestones[target_key]["detected"]
    summary_path = recordings_dir / f"flight_summary_{ts_tag}.md"
    summary_path.parent.mkdir(parents=True, exist_ok=True)
    summary_content = build_summary_markdown(
        ts_tag=ts_tag,
        target_key=target_key,
        passed=passed,
        total_flight_duration=total_flight_duration,
        timeout_sec=timeout_sec,
        rec_file=rec_file,
        rec_size_bytes=rec_size_bytes,
        milestones=milestones,
        diagnostics=diagnostics,
    )
    summary_path.write_text(summary_content, encoding="utf-8")
    print(f"[*] [FLIGHT] Flight telemetry summary saved to: {summary_path}")

    if args.json:
        report_data = {
            "target": target_key,
            "passed": passed,
            "duration": total_flight_duration,
            "post_hold": post_hold_sec,
            "state_dir": str(state_dir),
            "game_port": game_port,
            "auth_port": auth_port,
            "recording": rec_file,
            "recording_size_bytes": rec_size_bytes,
            "summary_file": str(summary_path),
            "milestones": milestones,
            "diagnostics": diagnostics,
        }
        print(json.dumps(report_data, indent=2))
        return 0 if passed else 1

    print_flight_report(
        args=args,
        target_key=target_key,
        passed=passed,
        total_flight_duration=total_flight_duration,
        timeout_sec=timeout_sec,
        rec_file=rec_file,
        rec_size_bytes=rec_size_bytes,
        summary_path=summary_path,
        milestones=milestones,
        extracted_keyframes=extracted_keyframes,
        diagnostics=diagnostics,
    )
    return 0 if passed else 1
