# SPDX-License-Identifier: Apache-2.0
# Copyright (c) 2026 Arafat Zahan (@kuasha420)
# Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
# Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

"""
Host-BPF fallback primitives and dumpcap/tshark process lifecycle.
"""

import os
from pathlib import Path
import shutil
import signal
import subprocess
from typing import List, Optional, Union

from lib.capture.isolation import NFLOG_GROUP

DEFAULT_RETAIL_IP = "20.153.141.49"
QBIT_CONFIG_PATH = Path(os.path.expanduser("~/.config/qBittorrent/qBittorrent.conf"))


def get_egress_interface(target_ip: str = DEFAULT_RETAIL_IP) -> str:
    """Discovers the active network egress interface towards target_ip."""
    try:
        proc = subprocess.run(
            ["ip", "route", "get", target_ip],
            stdout=subprocess.PIPE,
            stderr=subprocess.DEVNULL,
            text=True,
        )
        if proc.returncode == 0 and proc.stdout:
            tokens = proc.stdout.split()
            for idx, token in enumerate(tokens):
                if token == "dev" and idx + 1 < len(tokens):
                    return tokens[idx + 1]
    except OSError:
        pass
    return "any"


def get_qbittorrent_ports(config_path: Optional[Union[str, Path]] = None) -> List[int]:
    """Reads configured listening ports from qBittorrent.conf."""
    path = Path(config_path or QBIT_CONFIG_PATH)
    ports: List[int] = []
    if not path.is_file():
        return ports

    try:
        with open(path, "r", encoding="utf-8", errors="replace") as f:
            for line in f:
                line = line.strip()
                if "Port=" in line:
                    parts = line.split("Port=")
                    if len(parts) == 2 and parts[1].strip().isdigit():
                        ports.append(int(parts[1].strip()))
    except OSError:
        pass
    return sorted(list(set(ports)))


def generate_bpf_filter(exclude_ports: Optional[List[int]] = None) -> str:
    """Generates the clean single-domain BPF filter matching RETAIL_CAPTURE_PLAN.md §1.4."""
    exclusions = ""
    if exclude_ports:
        exclusion_clauses = [f"and not port {p}" for p in exclude_ports]
        exclusions = " " + " ".join(exclusion_clauses)

    return f"""(
  (tcp port 9000) or
  (udp port 9002) or
  (udp port 6250) or
  (udp port 53 or tcp port 53) or
  (host 20.153.141.49 or host 20.153.141.80 or host 51.8.226.76 or host 85.236.98.253) or
  (udp and not broadcast and not multicast
    and not port 5353 and not port 1900 and not port 123 and not port 443
    and not portrange 137-138 and not portrange 19302-19350 and not portrange 27000-27060{exclusions})
)"""


def start_packet_capture(
    output_pcap: Union[str, Path],
    mode: str = "cgroup",
    iface: Optional[str] = None,
    bpf_filter: Optional[str] = None,
) -> subprocess.Popen:
    """
    Spawns the packet capture recorder (dumpcap or tshark).
    For mode 'cgroup': captures on unprivileged nflog:42.
    For mode 'host-bpf': captures on the specified interface with BPF filter.
    """
    out_path = str(Path(output_pcap).resolve())
    Path(out_path).parent.mkdir(parents=True, exist_ok=True)

    capture_bin = shutil.which("dumpcap") or shutil.which("tshark")
    if not capture_bin:
        raise RuntimeError("Neither dumpcap nor tshark found in PATH.")

    if mode == "cgroup":
        cmd = [capture_bin, "-i", f"nflog:{NFLOG_GROUP}", "-w", out_path]
    else:
        target_iface = iface or get_egress_interface()
        target_filter = bpf_filter or generate_bpf_filter()
        cmd = [capture_bin, "-i", target_iface, "-f", target_filter, "-w", out_path]

    proc = subprocess.Popen(
        cmd,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
        start_new_session=True,
    )
    return proc


def stop_packet_capture(proc: subprocess.Popen, timeout: float = 4.0) -> None:
    """
    Stops packet capture process cleanly via SIGINT so pcap headers/trailers are written.
    """
    if proc.poll() is not None:
        return
    try:
        proc.send_signal(signal.SIGINT)
        proc.wait(timeout=timeout)
    except (subprocess.TimeoutExpired, ProcessLookupError):
        try:
            proc.terminate()
            proc.wait(timeout=1.0)
        except (subprocess.TimeoutExpired, ProcessLookupError):
            try:
                proc.kill()
            except ProcessLookupError:
                pass
