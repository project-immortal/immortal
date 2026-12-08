# SPDX-License-Identifier: Apache-2.0
# Copyright (c) 2026 Arafat Zahan (@kuasha420)
# Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
# Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

"""
Detached loopback dumpcap capture lifecycle for the Oracle server.
"""

import argparse
from datetime import datetime, timezone
import hashlib
import json
import os
from pathlib import Path
import shutil
import signal
import subprocess
import sys
import time
from typing import List

from lib.common import get_launch_log_path, pid_is_running
from lib.env import resolve_facade_attr
from oracle_cmd.paths import (
    active_capture_log_file,
    active_capture_state_file,
    active_oracle_dir,
    active_pcaps_dir,
    active_ue3_launch_log,
    resolve_oracle_port,
)


def _pid_running(pid: int) -> bool:
    fn = resolve_facade_attr("oracle", "pid_is_running", pid_is_running)
    return bool(fn(pid))


def _compute_sha256(path: Path) -> str:
    """Returns SHA-256 hex digest of a file."""
    h = hashlib.sha256()
    with open(path, "rb") as f:
        while chunk := f.read(65536):
            h.update(chunk)
    return h.hexdigest()


def cmd_capture_start(args: argparse.Namespace) -> int:
    """Starts detached loopback dumpcap capture for unencrypted Oracle traffic."""
    dumpcap_bin = shutil.which("dumpcap")
    if not dumpcap_bin:
        print("[!] Error: 'dumpcap' binary not found on PATH.", file=sys.stderr)
        return 1

    cap_state_file = active_capture_state_file(args)
    if cap_state_file.is_file():
        try:
            state = json.loads(cap_state_file.read_text())
            active_pid = int(state.get("pid", 0))
            if active_pid > 0 and _pid_running(active_pid):
                print(
                    f"[!] Error: Oracle capture already running (PID {active_pid}, run_id={state.get('run_id')}).",
                    file=sys.stderr,
                )
                return 1
        except (ValueError, OSError, json.JSONDecodeError):
            pass
        cap_state_file.unlink(missing_ok=True)

    run_id = getattr(args, "run_id", None) or "CAP-05_oracle_shootingrange"
    port = resolve_oracle_port(args)

    oracle_dir = active_oracle_dir(args)
    pcaps_dir = active_pcaps_dir()
    cap_log_file = active_capture_log_file(args)

    oracle_dir.mkdir(parents=True, exist_ok=True)
    pcaps_dir.mkdir(parents=True, exist_ok=True)
    cap_state_file.parent.mkdir(parents=True, exist_ok=True)
    cap_log_file.parent.mkdir(parents=True, exist_ok=True)

    pcap_path = pcaps_dir / f"{run_id}.pcapng"
    pcap_path.unlink(missing_ok=True)

    cmd = [dumpcap_bin, "-i", "lo", "-f", f"udp port {port}", "-w", str(pcap_path)]
    with open(cap_log_file, "w") as cap_log:
        proc = subprocess.Popen(
            cmd,
            stdin=subprocess.DEVNULL,
            stdout=cap_log,
            stderr=subprocess.STDOUT,
            start_new_session=True,
        )

    time.sleep(0.5)
    if not _pid_running(proc.pid):
        print(f"[!] Error: dumpcap exited immediately. Check {cap_log_file}.", file=sys.stderr)
        return 1

    state = {
        "pid": proc.pid,
        "run_id": run_id,
        "port": port,
        "pcap_path": str(pcap_path),
        "started_at": datetime.now(timezone.utc).isoformat(),
    }
    cap_state_file.write_text(json.dumps(state, indent=2))
    print(f"[*] Oracle loopback capture started (PID: {proc.pid}, port: {port}) -> {pcap_path}")
    return 0


def cmd_capture_stop(args: argparse.Namespace) -> int:
    """Stops active loopback dumpcap capture, archives Launch.log + SHA-256, and verifies packet capture."""
    cap_state_file = active_capture_state_file(args)
    if not cap_state_file.is_file():
        print("[!] Error: No active Oracle capture state found.", file=sys.stderr)
        return 1

    try:
        state = json.loads(cap_state_file.read_text())
    except (OSError, json.JSONDecodeError) as e:
        cap_state_file.unlink(missing_ok=True)
        print(f"[!] Error: Failed to read capture state: {e}", file=sys.stderr)
        return 1

    pid = int(state.get("pid", 0))
    run_id = str(state.get("run_id", "CAP-05_oracle"))
    pcap_path = Path(str(state.get("pcap_path", "")))

    if pid > 0 and _pid_running(pid):
        try:
            os.kill(pid, signal.SIGINT)
        except OSError:
            pass
        waited = 0.0
        while _pid_running(pid) and waited < 5.0:
            time.sleep(0.25)
            waited += 0.25
        if _pid_running(pid):
            try:
                os.kill(pid, signal.SIGTERM)
            except OSError:
                pass
            time.sleep(0.5)

    cap_state_file.unlink(missing_ok=True)

    if not pcap_path.is_file():
        print(f"[!] Error: Capture file missing: {pcap_path}", file=sys.stderr)
        return 1

    pcap_size = pcap_path.stat().st_size
    if pcap_size <= 248:
        print(
            f"[!] Error: Capture file {pcap_path} contains no captured packets ({pcap_size} bytes).",
            file=sys.stderr,
        )
        return 1

    pcaps_dir = active_pcaps_dir()
    archived: List[Path] = [pcap_path]
    log_fn = resolve_facade_attr("oracle", "get_launch_log_path", get_launch_log_path)
    raw_client_log = log_fn()
    client_log = Path(raw_client_log) if raw_client_log else None
    if client_log and client_log.is_file():
        dst_client = pcaps_dir / f"{run_id}_Launch.log"
        shutil.copy2(client_log, dst_client)
        archived.append(dst_client)

    ue3_log = active_ue3_launch_log()
    if ue3_log.is_file():
        dst_server = pcaps_dir / f"{run_id}_Server_Launch.log"
        shutil.copy2(ue3_log, dst_server)
        archived.append(dst_server)

    sha_file = pcaps_dir / "SHA256SUMS.txt"
    with open(sha_file, "a", encoding="utf-8") as sf:
        for artifact in archived:
            digest = _compute_sha256(artifact)
            sf.write(f"{digest}  {artifact.name}\n")

    pkt_summary = ""
    if shutil.which("capinfos"):
        res = subprocess.run(
            ["capinfos", "-c", str(pcap_path)],
            stdout=subprocess.PIPE,
            stderr=subprocess.DEVNULL,
            text=True,
        )
        if res.returncode == 0 and res.stdout.strip():
            pkt_summary = " | " + res.stdout.strip().splitlines()[-1].strip()

    print(f"[✓] Oracle capture stopped and archived: {pcap_path} ({pcap_size:,} bytes{pkt_summary})")
    return 0


def cmd_capture_status(args: argparse.Namespace) -> int:
    """Reports active Oracle loopback capture status."""
    cap_state_file = active_capture_state_file(args)
    if not cap_state_file.is_file():
        print("Oracle Capture State: STOPPED")
        return 1

    try:
        state = json.loads(cap_state_file.read_text())
    except (OSError, json.JSONDecodeError):
        print("Oracle Capture State: STOPPED (corrupt state file)")
        return 1

    pid = int(state.get("pid", 0))
    pcap_path = Path(str(state.get("pcap_path", "")))
    running = pid > 0 and _pid_running(pid)
    size = pcap_path.stat().st_size if pcap_path.is_file() else 0
    print(f"Oracle Capture State: {'RUNNING' if running else 'EXITED'} (PID: {pid})")
    print(f"Run ID:               {state.get('run_id')}")
    print(f"UDP Port:             {state.get('port')}")
    print(f"Capture File:         {pcap_path} ({size:,} bytes)")
    return 0 if running else 1
