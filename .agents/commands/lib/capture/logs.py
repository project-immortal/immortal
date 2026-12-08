# SPDX-License-Identifier: Apache-2.0
# Copyright (c) 2026 Arafat Zahan (@kuasha420)
# Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
# Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

"""
Client Launch.log rotation/analysis, tshark conversation summary, and SHA-256 manifests.
"""

from datetime import datetime
from pathlib import Path
import re
import shutil
import subprocess
import sys
from typing import Any, Dict, List, Optional, Union

from lib.capture.sdd import calculate_sha256
from lib.common import get_launch_log_path


def rotate_launch_log(launch_log_path: Optional[Union[str, Path]] = None) -> Optional[Path]:
    """
    Rotates active Launch.log (and any MCTS-*.log) to ChaosGame/Logs/archive/.
    Returns the archived Launch.log path if rotated, or None if file was absent/empty.
    """
    log_p = Path(launch_log_path or get_launch_log_path())
    if not log_p.is_file() or log_p.stat().st_size == 0:
        return None

    archive_dir = log_p.parent / "archive"
    archive_dir.mkdir(parents=True, exist_ok=True)
    ts = datetime.now().strftime("%Y%m%d_%H%M%S")
    archived_target = archive_dir / f"Launch_{ts}.log"

    try:
        shutil.move(str(log_p), str(archived_target))
    except OSError as e:
        print(f"[!] Warning: Could not rotate {log_p}: {e}", file=sys.stderr)
        return None

    for mcts_log in log_p.parent.glob("MCTS-*.log"):
        if mcts_log.is_file():
            try:
                shutil.move(str(mcts_log), str(archive_dir / f"{mcts_log.stem}_{ts}.log"))
            except OSError as e:
                print(f"[!] Warning: Could not rotate {mcts_log}: {e}", file=sys.stderr)

    return archived_target


def analyze_launch_log(log_path: Union[str, Path]) -> Dict[str, Any]:
    """
    Analyzes a Launch.log to extract dedicated server connection endpoints,
    map URLs, and verify PF-1 marshal dump (-dumpallmar) markers.
    """
    path = Path(log_path)
    if not path.is_file():
        return {
            "exists": False,
            "line_count": 0,
            "browse_endpoints": [],
            "dumpallmar_detected": False,
            "maps": [],
        }

    browse_endpoints: List[str] = []
    maps: List[str] = []
    dumpallmar_detected = False
    line_count = 0

    re_browse = re.compile(r"Browse:\s*([0-9]+\.[0-9]+\.[0-9]+\.[0-9]+:[0-9]+)")
    re_map = re.compile(r"mapGameId\s*=\s*([0-9]+)", re.IGNORECASE)

    try:
        with open(path, "r", encoding="utf-8", errors="replace") as f:
            for line in f:
                line_count += 1
                if "dumpallmar" in line.lower() or "tgmar" in line.lower() or "mcts frame" in line.lower():
                    dumpallmar_detected = True

                m_b = re_browse.search(line)
                if m_b:
                    endpoint = m_b.group(1)
                    if endpoint not in browse_endpoints:
                        browse_endpoints.append(endpoint)

                m_m = re_map.search(line)
                if m_m:
                    map_id = m_m.group(1)
                    if map_id not in maps:
                        maps.append(map_id)
    except OSError as e:
        print(f"[!] Warning: Could not read {path}: {e}", file=sys.stderr)

    return {
        "exists": True,
        "line_count": line_count,
        "browse_endpoints": browse_endpoints,
        "dumpallmar_detected": dumpallmar_detected,
        "maps": maps,
    }


def summarize_conversations(pcap_path: Union[str, Path]) -> Dict[str, str]:
    """Generates UDP and TCP conversation summaries via tshark."""
    path = Path(pcap_path)
    if not path.is_file():
        return {"udp": "PCAP not found.", "tcp": "PCAP not found."}

    udp_res = subprocess.run(
        ["tshark", "-r", str(path), "-q", "-z", "conv,udp"],
        capture_output=True,
        text=True,
    )
    tcp_res = subprocess.run(
        ["tshark", "-r", str(path), "-q", "-z", "conv,tcp"],
        capture_output=True,
        text=True,
    )

    return {
        "udp": udp_res.stdout.strip() or "No UDP conversations detected.",
        "tcp": tcp_res.stdout.strip() or "No TCP conversations detected.",
    }


def append_sha256sums(manifest_path: Union[str, Path], file_paths: List[Union[str, Path]]) -> None:
    """
    Appends SHA-256 digests of the given files to SHA256SUMS.txt.
    Idempotent: prevents duplicate lines for identical hash + basename pairs.
    """
    mpath = Path(manifest_path)
    existing_entries: set = set()
    if mpath.is_file():
        try:
            with open(mpath, "r", encoding="utf-8", errors="replace") as f:
                for line in f:
                    line_s = line.strip()
                    if line_s:
                        existing_entries.add(line_s)
        except OSError as e:
            print(f"[!] Warning: Could not read {mpath}: {e}", file=sys.stderr)

    new_lines: List[str] = []
    for fp in file_paths:
        p = Path(fp)
        if p.is_file():
            h = calculate_sha256(p)
            entry = f"{h}  {p.name}"
            if entry not in existing_entries:
                existing_entries.add(entry)
                new_lines.append(entry)

    if new_lines:
        mpath.parent.mkdir(parents=True, exist_ok=True)
        with open(mpath, "a", encoding="utf-8") as f:
            for line_entry in new_lines:
                f.write(line_entry + "\n")
