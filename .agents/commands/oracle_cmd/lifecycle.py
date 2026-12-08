# SPDX-License-Identifier: Apache-2.0
# Copyright (c) 2026 Arafat Zahan (@kuasha420)
# Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
# Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

"""
Headless Wine retail dedicated server oracle lifecycle control and live verification.
"""

import argparse
import inspect
import os
from pathlib import Path
import shutil
import signal
import subprocess
import sys
import time
from typing import Any, Dict, Optional

from lib.env import resolve_facade_attr
from oracle_cmd.paths import (
    DEFAULT_GAME,
    DEFAULT_MAP,
    DEFAULT_MULTIHOME,
    STARTUP_WAIT_SECONDS,
    active_log_file,
    active_oracle_dir,
    active_pid_file,
    active_ue3_launch_log,
    active_wine_prefix,
    apply_preset,
    format_extra_query,
    get_active_pid,
    get_process_rss_mb,
    is_udp_port_bound,
    pid_running,
    resolve_binary_and_dir,
    resolve_oracle_port,
    resolve_server_runner,
)


def _pid_running(pid: int) -> bool:
    return pid_running(pid)


def _call_stop(stop_fn: Any, args: Optional[argparse.Namespace]) -> int:
    """Calls stop_fn with args when accepted, preserving compatibility with 0-arg test mocks."""
    try:
        params = inspect.signature(stop_fn).parameters.values()
        if any(
            p.kind
            in (
                inspect.Parameter.POSITIONAL_ONLY,
                inspect.Parameter.POSITIONAL_OR_KEYWORD,
                inspect.Parameter.VAR_POSITIONAL,
            )
            for p in params
        ):
            return stop_fn(args)
    except (ValueError, TypeError):
        pass
    return stop_fn()


def cmd_status(args: argparse.Namespace) -> int:
    """Reports status, PID, memory, and UDP socket state of the server oracle."""
    pid_fn = resolve_facade_attr("oracle", "get_active_pid", get_active_pid)
    port_fn = resolve_facade_attr("oracle", "is_udp_port_bound", is_udp_port_bound)
    rss_fn = resolve_facade_attr("oracle", "get_process_rss_mb", get_process_rss_mb)

    pid = pid_fn(args) if pid_fn is get_active_pid else pid_fn()
    port = resolve_oracle_port(args)
    map_name = getattr(args, "map", DEFAULT_MAP)
    oracle_dir = active_oracle_dir(args)
    wine_prefix = active_wine_prefix(args)
    pid_file = active_pid_file(args)
    log_file = active_log_file(args)

    print("=== Headless Wine Retail Dedicated Server Oracle Status ===")
    print(f"Oracle Directory: {oracle_dir}")
    print(f"Wine Prefix:      {wine_prefix}")
    print(f"PID File:         {pid_file}")
    print(f"Log File:         {log_file}")
    print(f"Configured Port:  {port}")
    print(f"Configured Map:   {map_name}")

    if pid is not None:
        rss = rss_fn(pid)
        mem_str = f"{rss:.1f} MB" if rss else "N/A"
        print(f"State:            RUNNING (PID: {pid})")
        print(f"Memory RSS:       {mem_str}")
        if port_fn(port):
            print(f"UDP Port {port}:     LISTENING (bound to network)")
        else:
            print(f"UDP Port {port}:     INITIALIZING (UE3 engine load phase)")
        return 0

    if pid_file.is_file():
        try:
            stale_pid = pid_file.read_text().strip()
            print(f"State:            STOPPED (stale PID file {stale_pid} cleaned)")
            pid_file.unlink(missing_ok=True)
        except OSError:
            print("State:            STOPPED")
    else:
        print("State:            STOPPED")
    return 1


def cmd_stop(args: Optional[argparse.Namespace] = None) -> int:
    """Stops the server gracefully via SIGTERM, then SIGKILL and wineserver cleanup."""
    print("=== Stopping Headless Wine Retail Server Oracle ===")
    pid_fn = resolve_facade_attr("oracle", "get_active_pid", get_active_pid)
    pid = pid_fn(args) if pid_fn is get_active_pid else pid_fn()
    pid_file = active_pid_file(args)
    wine_prefix = active_wine_prefix(args)

    if pid is None:
        if pid_file.is_file():
            pid_file.unlink(missing_ok=True)
        print("Server is not running.")
        if shutil.which("wineserver"):
            env = os.environ.copy()
            env["WINEPREFIX"] = str(wine_prefix)
            subprocess.run(["wineserver", "-k"], env=env, stderr=subprocess.DEVNULL)
        return 0

    print(f"Sending SIGTERM to PID {pid}...")
    try:
        os.kill(pid, signal.SIGTERM)
    except OSError:
        pass

    waited = 0.0
    while _pid_running(pid) and waited < 5.0:
        time.sleep(0.5)
        waited += 0.5

    if _pid_running(pid):
        print(f"PID {pid} did not exit gracefully; sending SIGKILL...")
        try:
            os.kill(pid, signal.SIGKILL)
        except OSError:
            pass
        time.sleep(0.5)

    if shutil.which("wineserver"):
        env = os.environ.copy()
        env["WINEPREFIX"] = str(wine_prefix)
        subprocess.run(["wineserver", "-k"], env=env, stderr=subprocess.DEVNULL)

    pid_file.unlink(missing_ok=True)
    print(f"Server (PID {pid}) stopped successfully.")
    return 0


def _ensure_display(env: Dict[str, str]) -> None:
    if env.get("DISPLAY"):
        return
    if os.environ.get("DISPLAY"):
        env["DISPLAY"] = os.environ["DISPLAY"]
    elif os.path.exists("/tmp/.X11-unix/X0"):
        env["DISPLAY"] = ":0"
    elif os.path.exists("/tmp/.X11-unix/X1"):
        env["DISPLAY"] = ":1"


def _wait_for_daemon_ready(
    proc: subprocess.Popen,
    pid_file: Path,
    log_file: Path,
    port: int,
    wait_seconds: int,
) -> int:
    startup_wait = float(resolve_facade_attr("oracle", "STARTUP_WAIT_SECONDS", STARTUP_WAIT_SECONDS))
    port_fn = resolve_facade_attr("oracle", "is_udp_port_bound", is_udp_port_bound)
    waited = 0.0
    step = 0.5
    while waited < startup_wait:
        time.sleep(step)
        waited += step
        if not _pid_running(proc.pid):
            pid_file.unlink(missing_ok=True)
            print(
                f"[!] Warning: Process {proc.pid} exited {waited:.1f}s after start. Check {log_file}.",
                file=sys.stderr,
            )
            return 1

    print(f"Process {proc.pid} confirmed active after {startup_wait:.1f}s.")
    if wait_seconds > 0:
        print(f"[*] Waiting up to {wait_seconds}s for UDP port {port} to bind...")
        for elapsed in range(1, wait_seconds + 1):
            if not _pid_running(proc.pid):
                pid_file.unlink(missing_ok=True)
                print(
                    f"[!] Error: Process {proc.pid} exited while waiting for port {port}. Check {log_file}.",
                    file=sys.stderr,
                )
                return 1
            if port_fn(port):
                print(f"[✓] UDP port {port} bound and listening after {elapsed}s.")
                return 0
            time.sleep(1.0)
        print(
            f"[!] Error: UDP port {port} did not bind within {wait_seconds}s. Check {log_file}.",
            file=sys.stderr,
        )
        return 1
    return 0


def cmd_start(args: argparse.Namespace) -> int:
    """Launches the server headlessly under Wine."""
    apply_preset(args)
    oracle_dir = active_oracle_dir(args)
    wine_prefix = active_wine_prefix(args)
    pid_file = active_pid_file(args)
    log_file = active_log_file(args)

    oracle_dir.mkdir(parents=True, exist_ok=True)
    wine_prefix.mkdir(parents=True, exist_ok=True)
    pid_file.parent.mkdir(parents=True, exist_ok=True)
    log_file.parent.mkdir(parents=True, exist_ok=True)

    pid_fn = resolve_facade_attr("oracle", "get_active_pid", get_active_pid)
    existing_pid = pid_fn(args) if pid_fn is get_active_pid else pid_fn()
    if existing_pid is not None:
        print(f"Server is already running with PID {existing_pid}.")
        return 0

    bin_fn = resolve_facade_attr("oracle", "resolve_binary_and_dir", resolve_binary_and_dir)
    target_bin, bin_dir = bin_fn()
    if not target_bin or not target_bin.is_file():
        print("[!] Error: Could not locate ShippingPC-ChaosGame server binary at candidate paths.", file=sys.stderr)
        return 1

    runner_fn = resolve_facade_attr("oracle", "resolve_server_runner", resolve_server_runner)
    runner_bin, runner_prefix_args, runner_env = (
        runner_fn(args) if runner_fn is resolve_server_runner else runner_fn()
    )
    if not runner_bin:
        print("[!] Error: Neither system Wine nor Proton was found on this system.", file=sys.stderr)
        return 1

    eac_dir = bin_dir / "EasyAntiCheat"
    eac_renamed = bin_dir / "_EasyAntiCheat"
    if eac_dir.is_dir() and not eac_renamed.is_dir():
        print(f"Renaming {eac_dir} to {eac_renamed} for Wine bypass...")
        try:
            eac_dir.rename(eac_renamed)
        except OSError as e:
            print(f"[!] Warning: Failed to rename EasyAntiCheat: {e}", file=sys.stderr)

    env = os.environ.copy()
    env.update(runner_env)
    is_server_bin = "Server" in target_bin.name
    if is_server_bin:
        env.pop("DISPLAY", None)
        env.pop("WAYLAND_DISPLAY", None)
    else:
        _ensure_display(env)

    map_name = getattr(args, "map", None) or DEFAULT_MAP
    game_mode = getattr(args, "game", None) or DEFAULT_GAME
    team = str(getattr(args, "team", "") or "")
    extra_query = str(getattr(args, "extra_query", "") or "")
    port = resolve_oracle_port(args)
    multihome = getattr(args, "multihome", None) or DEFAULT_MULTIHOME
    is_daemon = getattr(args, "daemon", True)
    wait_seconds = int(getattr(args, "wait", 0) or 0)

    common_flags = [
        f"-port={port}",
        f"-multihome={multihome}",
        "-seekfreeloadingpcconsole",
        "-pid=402",
        "-eac-nop-loaded",
        "-homedir=Tempest",
        "-log",
    ]
    url_suffix = format_extra_query(team=team, extra_query=extra_query)
    if is_server_bin:
        map_query = f"{map_name}?game={game_mode}?maxplayers=2{url_suffix}"
        launch_tail = [str(target_bin), "server", map_query] + common_flags
    else:
        map_query = f"{map_name}?listen?game={game_mode}?maxplayers=2{url_suffix}"
        launch_tail = [str(target_bin), map_query] + common_flags

    server_args = [runner_bin] + runner_prefix_args + launch_tail

    print("=== Launching Headless Wine Retail Dedicated Server Oracle ===")
    print(f"Binary:        {target_bin}")
    print(f"Working Dir:   {bin_dir}")
    print(f"Runner:        {runner_bin} {' '.join(runner_prefix_args)}".strip())
    print(f"WINEPREFIX:    {wine_prefix}")
    print(f"Port:          {port}")
    print(f"Multihome:     {multihome}")
    print(f"Map:           {map_name}")
    print(f"Game Mode:     {game_mode}")
    print(f"Command:       {' '.join(server_args)}")
    print(f"Log:           {log_file}")

    if is_daemon:
        with open(log_file, "w") as log_out:
            proc = subprocess.Popen(
                server_args,
                cwd=str(bin_dir),
                env=env,
                stdout=log_out,
                stderr=subprocess.STDOUT,
                start_new_session=True,
            )
        pid_file.write_text(str(proc.pid))
        print(f"Server started as daemon with PID {proc.pid}.")
        return _wait_for_daemon_ready(proc, pid_file, log_file, port, wait_seconds)

    stop_fn = resolve_facade_attr("oracle", "cmd_stop", cmd_stop)
    try:
        with open(log_file, "a") as log_out:
            proc = subprocess.Popen(
                server_args,
                cwd=str(bin_dir),
                env=env,
                stdout=subprocess.PIPE,
                stderr=subprocess.STDOUT,
                text=True,
            )
            pid_file.write_text(str(proc.pid))
            if proc.stdout is not None:
                for line in proc.stdout:
                    sys.stdout.write(line)
                    log_out.write(line)
            proc.wait()
            return proc.returncode
    except KeyboardInterrupt:
        _call_stop(stop_fn, args)
        return 0


def cmd_restart(args: argparse.Namespace) -> int:
    """Restarts the server oracle."""
    stop_fn = resolve_facade_attr("oracle", "cmd_stop", cmd_stop)
    start_fn = resolve_facade_attr("oracle", "cmd_start", cmd_start)
    _call_stop(stop_fn, args)
    time.sleep(1.0)
    return start_fn(args)


def cmd_logs(args: argparse.Namespace) -> int:
    """Displays or follows server log outputs."""
    lines_count = getattr(args, "lines", 50)
    follow = getattr(args, "follow", False)
    log_file = active_log_file(args)
    ue3_log = active_ue3_launch_log()

    print(f"=== Console Output Log ({log_file}) ===")
    if log_file.is_file():
        subprocess.run(["tail", "-n", str(lines_count), str(log_file)])
    else:
        print("(none)")

    if ue3_log.is_file():
        print(f"\n=== UE3 Engine Launch Log ({ue3_log}) ===")
        subprocess.run(["tail", "-n", str(lines_count), str(ue3_log)])

    if follow:
        files_to_follow = [str(f) for f in [log_file, ue3_log] if f.is_file()]
        if files_to_follow:
            try:
                subprocess.run(["tail", "-n", str(lines_count), "-f"] + files_to_follow)
            except KeyboardInterrupt:
                return 0
    return 0


def _prepare_fresh_logs(args: Optional[argparse.Namespace] = None) -> None:
    """Archives and truncates stale UE3 Launch.log before a live verification run."""
    ue3_log = active_ue3_launch_log()
    oracle_dir = active_oracle_dir(args)
    if ue3_log.is_file():
        try:
            if ue3_log.stat().st_size > 0:
                oracle_dir.mkdir(parents=True, exist_ok=True)
                shutil.copy2(ue3_log, oracle_dir / "Launch.prev.log")
            with open(ue3_log, "w", encoding="utf-8") as f:
                f.truncate(0)
        except OSError as e:
            print(f"[!] Warning: Could not archive/truncate {ue3_log}: {e}", file=sys.stderr)


def cmd_test(args: argparse.Namespace) -> int:
    """Runs a live verification flight: starts server, observes telemetry/UDP socket, stops cleanly."""
    timeout = getattr(args, "timeout", 15)
    port = resolve_oracle_port(args)
    map_name = getattr(args, "map", DEFAULT_MAP)
    multihome = getattr(args, "multihome", DEFAULT_MULTIHOME)
    state_dir = getattr(args, "state_dir", None)
    port_offset = getattr(args, "port_offset", None)

    stop_fn = resolve_facade_attr("oracle", "cmd_stop", cmd_stop)
    start_fn = resolve_facade_attr("oracle", "cmd_start", cmd_start)
    port_fn = resolve_facade_attr("oracle", "is_udp_port_bound", is_udp_port_bound)
    bin_fn = resolve_facade_attr("oracle", "resolve_binary_and_dir", resolve_binary_and_dir)
    pid_fn = resolve_facade_attr("oracle", "get_active_pid", get_active_pid)

    print(f"[*] Starting live test of Retail Dedicated Server Oracle on port {port} (timeout {timeout}s)...")
    _call_stop(stop_fn, args)
    time.sleep(0.5)
    _prepare_fresh_logs(args)

    if port_fn(port):
        print(f"[!] Test failed: UDP port {port} is already bound before oracle start.", file=sys.stderr)
        return 1

    target_bin, _ = bin_fn()
    is_server_bin = bool(target_bin and "Server" in target_bin.name)
    candidate_ports = [port] if (is_server_bin or port == 7777) else [port, 7777]

    game_mode = getattr(args, "game", DEFAULT_GAME)
    start_args = argparse.Namespace(
        map=map_name,
        game=game_mode,
        port=port,
        multihome=multihome,
        daemon=True,
        state_dir=state_dir,
        port_offset=port_offset,
    )
    if start_fn(start_args) != 0:
        print("[!] Test failed: Server process failed to stay active during startup.", file=sys.stderr)
        return 1

    pid = pid_fn(args) if pid_fn is get_active_pid else pid_fn()
    if pid is None:
        print("[!] Test failed: PID not recorded or process exited immediately.", file=sys.stderr)
        return 1

    print(f"[*] Server active (PID: {pid}). Monitoring initialization for {timeout}s (ports {candidate_ports})...")
    bound_port = None
    start_time = time.time()
    while time.time() - start_time < timeout:
        if not _pid_running(pid):
            print(f"[*] Process {pid} completed or exited after {time.time() - start_time:.1f}s.")
            break
        for p in candidate_ports:
            if port_fn(p):
                print(f"[✓] SUCCESS: UDP port {p} bound and listening after {time.time() - start_time:.1f}s!")
                bound_port = p
                break
        if bound_port is not None:
            break
        time.sleep(1.0)

    print("[*] Diagnostic log extraction:")
    combined_log = ""
    for log_path in (active_log_file(args), active_ue3_launch_log()):
        if log_path.is_file():
            try:
                combined_log += log_path.read_text(errors="replace") + "\n"
            except OSError as e:
                print(f"    - Warning: failed to read {log_path}: {e}", file=sys.stderr)

    test_milestones = [
        "WinSock:",
        "Assembly Loaded Version:",
        "Initializing Game Engine",
        "Browse:",
        "LoadMap:",
        "[FSocketWin::Bind]",
    ]
    milestones_reached = 0
    for milestone in test_milestones:
        found = milestone in combined_log
        if found:
            milestones_reached += 1
        print(f"    - Milestone '{milestone}': {'FOUND' if found else 'NOT REACHED'}")

    _call_stop(stop_fn, args)

    if bound_port is not None:
        print(
            f"[✓] Live test complete: UDP port {bound_port} bound, "
            f"{milestones_reached}/{len(test_milestones)} milestones reached."
        )
        return 0
    print(
        f"[!] Live test finished without UDP port bound "
        f"({milestones_reached}/{len(test_milestones)} milestones reached).",
        file=sys.stderr,
    )
    return 1
