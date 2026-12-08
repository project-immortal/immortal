# SPDX-License-Identifier: Apache-2.0
# Copyright (c) 2026 Arafat Zahan (@kuasha420)
# Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
# Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

"""
cgroup v2 and nftables NFLOG process-isolation primitives for retail capture.
"""

import os
from pathlib import Path
import signal
import subprocess
import time
from typing import Optional, Tuple

from lib.common import pid_is_running

SLICE_NAME = "immortalcapture.slice"
NFT_TABLE_NAME = "immortal_capture"
NFLOG_GROUP = 42
CT_MARK = "0x4242"


def get_cgroup_paths(uid: Optional[int] = None) -> Tuple[str, Path]:
    """
    Returns (relative_cgroup_path_for_nft, absolute_sys_fs_cgroup_path).
    Slice name immortalcapture.slice has depth 4:
    user.slice/user-<UID>.slice/user@<UID>.service/immortalcapture.slice
    """
    u = os.getuid() if uid is None else uid
    rel = f"user.slice/user-{u}.slice/user@{u}.service/{SLICE_NAME}"
    sys_fs = Path(f"/sys/fs/cgroup/{rel}")
    return rel, sys_fs


def generate_nftables_rules(uid: Optional[int] = None) -> str:
    """
    Generates the complete, atomic, idempotent nftables ruleset for process isolation.
    Uses 'queue-threshold 1' on nflog statements to prevent netlink queue delay.
    """
    rel, _ = get_cgroup_paths(uid)
    return f"""table inet {NFT_TABLE_NAME}
delete table inet {NFT_TABLE_NAME}
table inet {NFT_TABLE_NAME} {{
    chain output {{
        type filter hook output priority mangle - 10; policy accept;
        socket cgroupv2 level 4 "{rel}" ct mark set {CT_MARK};
        ct mark {CT_MARK} log group {NFLOG_GROUP} queue-threshold 1 snaplen 65535;
    }}
    chain input {{
        type filter hook input priority mangle - 10; policy accept;
        iifname != "lo" ct mark {CT_MARK} log group {NFLOG_GROUP} queue-threshold 1 snaplen 65535;
        iifname != "lo" socket cgroupv2 level 4 "{rel}" ct mark != {CT_MARK} log group {NFLOG_GROUP} queue-threshold 1 snaplen 65535;
    }}
}}
"""


def generate_nftables_teardown() -> str:
    """Generates the idempotent teardown script for immortal_capture table."""
    return f"""table inet {NFT_TABLE_NAME}
delete table inet {NFT_TABLE_NAME}
"""


def check_nftables_table_exists(table_name: str = NFT_TABLE_NAME) -> bool:
    """Checks whether the given nftables table currently exists."""
    proc = subprocess.run(
        ["sudo", "-n", "nft", "list", "table", "inet", table_name],
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )
    return proc.returncode == 0


def apply_nftables_rules(rules: str) -> None:
    """Atomically loads nftables rules via sudo -n nft -f -."""
    proc = subprocess.run(
        ["sudo", "-n", "nft", "-f", "-"],
        input=rules,
        text=True,
        capture_output=True,
    )
    if proc.returncode != 0:
        raise RuntimeError(
            f"Failed to apply nftables rules (code {proc.returncode}): {proc.stderr.strip()}"
        )


def teardown_nftables() -> bool:
    """Idempotently tears down the immortal_capture nftables table."""
    script = generate_nftables_teardown()
    proc = subprocess.run(
        ["sudo", "-n", "nft", "-f", "-"],
        input=script,
        text=True,
        capture_output=True,
    )
    return proc.returncode == 0


def start_slice_holder(slice_name: str = SLICE_NAME, timeout: float = 2.0) -> int:
    """
    Pins the systemd slice open by spawning a background sleep infinity scope.
    Waits for the sysfs cgroup directory to appear before returning holder PID.
    """
    _, abs_cgroup = get_cgroup_paths()
    cmd = [
        "systemd-run",
        "--user",
        "--scope",
        f"--slice={slice_name}",
        "--",
        "sleep",
        "infinity",
    ]
    proc = subprocess.Popen(
        cmd,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
        start_new_session=True,
    )

    start_t = time.time()
    while time.time() - start_t < timeout:
        if abs_cgroup.exists():
            return proc.pid
        time.sleep(0.05)

    stop_slice_holder(proc.pid)
    raise TimeoutError(f"Cgroup directory {abs_cgroup} did not appear within {timeout}s")


def stop_slice_holder(holder_pid: int) -> None:
    """Gracefully terminates the background slice holder scope."""
    if not pid_is_running(holder_pid):
        return
    try:
        os.kill(holder_pid, signal.SIGTERM)
    except (OSError, ProcessLookupError):
        return

    start_t = time.time()
    while time.time() - start_t < 1.5:
        if not pid_is_running(holder_pid):
            return
        time.sleep(0.05)

    try:
        os.kill(holder_pid, signal.SIGKILL)
    except (OSError, ProcessLookupError):
        pass
