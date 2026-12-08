# SPDX-License-Identifier: Apache-2.0
# Copyright (c) 2026 Arafat Zahan (@kuasha420)
# Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
# Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

"""
Flight telemetry report formatting and ffmpeg keyframe extraction.
"""

import argparse
import os
from pathlib import Path
import subprocess
from typing import Any, Dict, List, Optional

from flight_cmd.milestones import MAX_DIAGNOSTICS, MILESTONE_ORDER


def extract_keyframe(rec_file: str, timestamp_offset: float, output_img: str) -> Optional[str]:
    """Extracts a single JPEG keyframe from rec_file at timestamp_offset via ffmpeg."""
    if not rec_file or not os.path.exists(rec_file):
        return None
    offset_s = max(0.0, float(timestamp_offset))
    os.makedirs(os.path.dirname(output_img), exist_ok=True)
    cmd = [
        "ffmpeg",
        "-y",
        "-ss",
        f"{offset_s:.2f}",
        "-i",
        rec_file,
        "-vframes",
        "1",
        "-q:v",
        "2",
        output_img,
    ]
    res = subprocess.run(cmd, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    return output_img if res.returncode == 0 and os.path.exists(output_img) else None


def build_summary_markdown(
    ts_tag: str,
    target_key: str,
    passed: bool,
    total_flight_duration: float,
    timeout_sec: int,
    rec_file: Optional[str],
    rec_size_bytes: int,
    milestones: Dict[str, Dict[str, Any]],
    diagnostics: List[str],
) -> str:
    """Renders the markdown telemetry summary including milestones and bounded diagnostics."""
    summary_lines = [
        f"# Immortal Automated Flight Telemetry: {ts_tag}",
        f"- **Target Milestone**: `{target_key}`",
        f"- **Overall Result**: **{'PASS' if passed else 'FAIL / TIMEOUT'}**",
        f"- **Total Duration**: {total_flight_duration}s (timeout: {timeout_sec}s)",
        f"- **Video Recording**: `{rec_file or 'None'}` ({round(rec_size_bytes / 1024, 2)} KB)",
        "",
        "## Milestone Progression",
        "| Milestone | Detected | Elapsed (s) | Keyframe | Sample Log Line |",
        "| :--- | :---: | :---: | :--- | :--- |",
    ]
    for m_name in MILESTONE_ORDER:
        m_data = milestones[m_name]
        det = "✅ PASS" if m_data["detected"] else "❌"
        el = f"+{m_data['elapsed']}s" if m_data["detected"] else "-"
        kf = f"`{m_data['keyframe']}`" if m_data["keyframe"] else "-"
        ln = f"`{m_data['line'][:60]}...`" if m_data["line"] else "-"
        summary_lines.append(f"| **{m_name}** | {det} | {el} | {kf} | {ln} |")

    summary_lines.extend(["", f"## Diagnostics ({len(diagnostics)}/{MAX_DIAGNOSTICS} max)"])
    if diagnostics:
        summary_lines.extend(f"- `{diag}`" for diag in diagnostics)
    else:
        summary_lines.append("- None")
    return "\n".join(summary_lines)


def print_flight_report(
    args: argparse.Namespace,
    target_key: str,
    passed: bool,
    total_flight_duration: float,
    timeout_sec: int,
    rec_file: Optional[str],
    rec_size_bytes: int,
    summary_path: Path,
    milestones: Dict[str, Dict[str, Any]],
    extracted_keyframes: Dict[str, str],
    diagnostics: List[str],
) -> None:
    """Prints the human-readable post-flight telemetry summary."""
    print("\n============================================================")
    print("              IMMORTAL AUTOMATED FLIGHT REPORT              ")
    print("============================================================")
    print(f"  Flight Target:      {target_key} (target={args.target})")
    print(f"  Overall Result:     {'PASS' if passed else 'FAIL / TIMEOUT'}")
    print(f"  Total Duration:     {total_flight_duration}s / {timeout_sec}s max")
    print(f"  Recording:          {rec_file or 'None'} ({round(rec_size_bytes / 1024, 2)} KB)")
    print(f"  Telemetry Summary:  {summary_path}")
    print("\nMilestones:")
    for m_name in MILESTONE_ORDER:
        m_data = milestones[m_name]
        status_str = (
            f"[PASS]  {m_name:<18} (+{m_data['elapsed']}s)"
            if m_data["detected"]
            else f"[----]  {m_name:<18} (not reached)"
        )
        line_preview = f"  {m_data['line'][:70]}" if m_data["line"] else ""
        print(f"  {status_str}{line_preview}")

    if diagnostics:
        print(f"\nDiagnostics ({len(diagnostics)}/{MAX_DIAGNOSTICS} max):")
        for diag in diagnostics:
            print(f"  - {diag}")

    if extracted_keyframes:
        print("\nKeyframes:")
        for kf_name, kf_p in extracted_keyframes.items():
            print(f"  - {kf_name}: {kf_p}")
    print("============================================================\n")
