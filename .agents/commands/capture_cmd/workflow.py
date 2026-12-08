# SPDX-License-Identifier: Apache-2.0
# Copyright (c) 2026 Arafat Zahan (@kuasha420)
# Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
# Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

"""
Process-isolated retail capture workflow subcommands (status, selftest, prep, run, archive, restore).
"""

import argparse
from datetime import datetime, timezone
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import time
from typing import Optional

from lib.capture_core import (
    NFT_TABLE_NAME,
    SLICE_NAME,
    analyze_launch_log,
    append_sha256sums,
    apply_nftables_rules,
    calculate_sha256,
    check_nftables_table_exists,
    clear_capture_state,
    find_active_localconfig_vdf,
    generate_bpf_filter,
    generate_nftables_rules,
    get_cgroup_paths,
    get_default_cap_dir,
    get_default_sdd_dir,
    get_egress_interface,
    get_qbittorrent_ports,
    inspect_sdd_status,
    is_steam_running,
    load_capture_state,
    parse_steam_launch_options,
    prep_sdd,
    quiesce_process,
    relaunch_process,
    restore_sdd,
    rotate_launch_log,
    save_capture_state,
    start_packet_capture,
    start_slice_holder,
    stop_packet_capture,
    stop_slice_holder,
    summarize_conversations,
    teardown_nftables,
)
from lib.common import (
    find_game_and_server_processes,
    get_launch_log_path,
    kill_game_and_server,
    pid_is_running,
)
from lib.env import APP_ID, get_capture_state_path, resolve_dirtyroom_root


def cmd_status(args: argparse.Namespace) -> int:
    """Displays comprehensive pre-flight status dashboard."""
    state_dir = getattr(args, "state_dir", None)
    dirtyroom_root = resolve_dirtyroom_root()
    state_path = get_capture_state_path(state_dir)

    print("=== Immortal Retail Network Capture Dashboard ===")
    print(f"Dirtyroom Root: {dirtyroom_root}")
    print(f"State Dir:      {state_path.parent}\n")

    dumpcap_bin = shutil.which("dumpcap")
    tshark_bin = shutil.which("tshark")
    systemd_run = shutil.which("systemd-run")

    print("Capture Engines & Toolchain:")
    print(f"  dumpcap:     {'[✓] ' + dumpcap_bin if dumpcap_bin else '[!] MISSING'}")
    print(f"  tshark:      {'[✓] ' + tshark_bin if tshark_bin else '[!] MISSING'}")
    print(f"  systemd-run: {'[✓] ' + systemd_run if systemd_run else '[!] MISSING'}")

    res_nft = subprocess.run(
        ["sudo", "-n", "nft", "list", "tables"],
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )
    can_sudo_nft = res_nft.returncode == 0
    print(f"  nftables:    {'[✓] Passwordless sudo available' if can_sudo_nft else '[!] Sudo authentication required'}")

    nft_active = check_nftables_table_exists(NFT_TABLE_NAME)
    _, abs_cgroup = get_cgroup_paths()
    cgroup_exists = abs_cgroup.exists()

    print("\nIsolation Stack (cgroup v2 + nftables NFLOG):")
    print(f"  Table '{NFT_TABLE_NAME}': {'[ARMED / ACTIVE]' if nft_active else '[INACTIVE]'}")
    print(f"  Slice Directory:         {abs_cgroup} ({'EXISTS' if cgroup_exists else 'NOT PRESENT'})")

    state = load_capture_state(state_dir=state_dir)
    holder_pid = state.get("holder_pid")
    holder_active = holder_pid and pid_is_running(holder_pid)
    print(f"  Slice Holder Scope:      {'PID ' + str(holder_pid) + ' (ACTIVE)' if holder_active else 'NONE'}")

    sdd_dir = Path(getattr(args, "sdd_dir", None) or get_default_sdd_dir())
    sdd_info = inspect_sdd_status(sdd_dir)
    print("\nService Discovery (.sdd) Configuration:")
    print(f"  Directory:    {sdd_dir}")
    print(f"  Current Mode: {sdd_info['current_mode'].upper()}")
    print(f"  Target SDD:   {sdd_info['target_sha256'] or 'NOT FOUND'} (8.1.5839.0-PC-402.sdd)")
    print(f"  Retail Orig:  {sdd_info['orig_sha256'] or 'NOT FOUND'} (.sdd.orig)")
    print(f"  Emulator BKP: {sdd_info['immortal_sha256'] or 'NONE'} (.sdd.immortal)")

    vdf_path = find_active_localconfig_vdf()
    print(f"\nSteam Launch Options (AppID {APP_ID}):")
    if vdf_path:
        print(f"  Active VDF:  {vdf_path}")
        try:
            vdf_text = vdf_path.read_text(encoding="utf-8", errors="replace")
            opts = parse_steam_launch_options(vdf_text) or ""
            is_wrapped = f"--slice={SLICE_NAME}" in opts
            print(f"  LaunchOpts:  {opts if opts else '(none)'}")
            print(f"  Slice Wrap:  {'[✓] INSTALLED' if is_wrapped else '[!] NOT INSTALLED'}")
        except OSError as e:
            print(f"  LaunchOpts:  Error reading VDF: {e}")
    else:
        print(f"  Active VDF:  [!] No Steam localconfig.vdf found with AppID {APP_ID}")
    print(f"  Steam Proc:  {'RUNNING' if is_steam_running() else 'STOPPED'}")

    print("\nLingering Game & Server Processes:")
    matches = find_game_and_server_processes()
    if matches:
        for m in matches:
            print(f"  [!] {m['pid']} {m['cmdline']}")
    else:
        print("  [✓] Zero lingering game/server processes.")

    log_path = Path(get_launch_log_path())
    print("\nClient Launch Log:")
    if log_path.is_file():
        sz_kb = round(log_path.stat().st_size / 1024, 1)
        mtime = datetime.fromtimestamp(log_path.stat().st_mtime).strftime("%Y-%m-%d %H:%M:%S")
        print(f"  Path: {log_path} ({sz_kb} KB, modified {mtime})")
    else:
        print(f"  Path: {log_path} (NOT FOUND)")

    print(f"\nCapture State Ledger ({state_path.name}):")
    if state:
        print(f"  Status:          {state.get('status', 'unknown')}")
        print(f"  Mode:            {state.get('mode', 'unknown')}")
        print(f"  Pre-Capture SDD: {state.get('pre_capture_sdd_mode', 'unknown')}")
        if state.get("run_id"):
            print(f"  Active Run ID:   {state.get('run_id')}")
    else:
        print("  State: [IDLE / CLEAN]")

    return 0


def cmd_selftest(args: argparse.Namespace) -> int:
    """Executes a fast, live, end-to-end verification of the process-isolated capture stack."""
    print("[*] Running immortal capture selftest (<3s)...")
    if not shutil.which("tshark") and not shutil.which("dumpcap"):
        print("[!] Error: neither tshark nor dumpcap found in PATH.", file=sys.stderr)
        return 1

    with tempfile.NamedTemporaryFile(suffix=".pcapng", delete=False) as tf:
        temp_pcap = tf.name
    holder_pid: Optional[int] = None
    capture_proc: Optional[subprocess.Popen] = None

    try:
        holder_pid = start_slice_holder()
        print(f"[*] Pinned {SLICE_NAME} (holder PID: {holder_pid})")

        rules = generate_nftables_rules()
        apply_nftables_rules(rules)
        print(f"[*] Applied atomic nftables isolation rules ({NFT_TABLE_NAME})")

        capture_proc = start_packet_capture(temp_pcap, mode="cgroup")
        print(f"[*] Started packet recorder on nflog:42 -> {Path(temp_pcap).name}")
        time.sleep(0.8)

        slice_probe_cmd = [
            "systemd-run",
            "--user",
            "--scope",
            f"--slice={SLICE_NAME}",
            "--",
            "python3",
            "-c",
            "import socket; s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM); s.sendto(b'IMMORTAL_CGROUP_PROBE', ('198.51.100.42', 44441)); s.close()",
        ]
        res_probe = subprocess.run(slice_probe_cmd, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        if res_probe.returncode != 0:
            print(f"[!] Warning: systemd-run probe command exited with code {res_probe.returncode}", file=sys.stderr)

        host_probe_cmd = [
            "python3",
            "-c",
            "import socket; s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM); s.sendto(b'IMMORTAL_HOST_PROBE', ('198.51.100.99', 44442)); s.close()",
        ]
        subprocess.run(host_probe_cmd, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        time.sleep(0.5)
    finally:
        if capture_proc:
            stop_packet_capture(capture_proc)
        teardown_nftables()
        if holder_pid:
            stop_slice_holder(holder_pid)

    slice_packets = 0
    host_packets = 0
    if os.path.exists(temp_pcap):
        if os.path.getsize(temp_pcap) > 0:
            res_tshark = subprocess.run(["tshark", "-r", temp_pcap], capture_output=True, text=True)
            for line in res_tshark.stdout.splitlines():
                if "44441" in line:
                    slice_packets += 1
                if "44442" in line:
                    host_packets += 1
        try:
            os.remove(temp_pcap)
        except OSError:
            pass

    table_left = check_nftables_table_exists(NFT_TABLE_NAME)
    print("\n--- Selftest Results ---")
    print(f"  Slice Probe Packets Captured: {slice_packets} (expected >= 1)")
    print(f"  Host Leak Packets Captured:  {host_packets} (expected == 0)")
    print(f"  Residual nftables Table:     {'PRESENT [FAIL]' if table_left else 'CLEAN [OK]'}")

    if slice_packets >= 1 and host_packets == 0 and not table_left:
        print("\n[✓] Selftest passed: slice isolation active, 0 host leak, teardown clean.")
        return 0
    print("\n[!] Selftest FAILED.", file=sys.stderr)
    return 1


def cmd_prep(args: argparse.Namespace) -> int:
    """Prepares the workspace for capture idempotently."""
    mode = getattr(args, "mode", "cgroup") or "cgroup"
    sdd_dir = getattr(args, "sdd_dir", None)
    quiesce = getattr(args, "quiesce", False)
    no_rotate = getattr(args, "no_rotate", False)
    state_dir = getattr(args, "state_dir", None)

    print(f"[*] Preparing workspace for retail network capture ({mode} mode)...")

    state = load_capture_state(state_dir=state_dir)
    sdd_info = inspect_sdd_status(sdd_dir)

    if "pre_capture_sdd_mode" not in state:
        state["pre_capture_sdd_mode"] = sdd_info["current_mode"]

    try:
        prep_info = prep_sdd(sdd_dir)
        print(f"[*] Service Discovery configured to retail (SHA-256: {prep_info['target_sha256'][:16]}...)")
        if prep_info["immortal_created"]:
            print("[*] Backed up local emulator SDD -> 8.1.5839.0-PC-402.sdd.immortal")
    except FileNotFoundError as e:
        print(f"[!] Error preparing Service Discovery: {e}", file=sys.stderr)
        return 1

    kill_game_and_server()
    print("[*] Terminated any lingering Paladins or Immortal server processes.")

    if not no_rotate:
        archived_log = rotate_launch_log()
        if archived_log:
            print(f"[*] Rotated previous client log -> {archived_log}")
        else:
            print("[*] Client Launch.log was empty or absent; rotation skipped.")

    if quiesce:
        q_pid = quiesce_process("qbittorrent")
        if q_pid:
            print(f"[*] Quiesced qBittorrent (PID: {q_pid}) via graceful SIGTERM.")
            state["quiesced_apps"] = ["qbittorrent"]

    state["status"] = "prepped"
    state["mode"] = mode
    save_capture_state(state, state_dir=state_dir)

    print("[✓] Prep complete. Environment armed for capture.")
    return 0


def _wait_for_game_lifecycle(watch_exit: bool) -> None:
    if watch_exit:
        print("[*] Watching for Paladins client lifecycle (waiting up to 120s for Proton launch)...")
        appeared = False
        for _ in range(120):
            if any("shippingpc-chaosgame.exe" in m["cmdline"].lower() for m in find_game_and_server_processes()):
                appeared = True
                break
            time.sleep(1.0)

        if appeared:
            print("[*] Paladins process detected. Capturing until client exits...")
            while True:
                if not any("shippingpc-chaosgame.exe" in m["cmdline"].lower() for m in find_game_and_server_processes()):
                    print("[*] Paladins client exited cleanly.")
                    break
                time.sleep(1.0)
        else:
            print("[!] Paladins did not appear within 120s. Stopping capture.")
    else:
        print("[*] Capture active. Press Ctrl-C when match session is finished...")
        try:
            while True:
                time.sleep(1.0)
        except KeyboardInterrupt:
            print("\n[*] Capture stop requested by operator.")


def cmd_run(args: argparse.Namespace) -> int:
    """Executes single-command end-to-end capture session."""
    run_id = args.run_id
    mode = args.mode
    preset = args.preset
    custom_flags = args.flags
    should_launch = args.launch
    watch_exit = args.watch_exit
    no_restore = args.no_restore
    relaunch_apps = args.relaunch_apps
    state_dir = getattr(args, "state_dir", None)
    cap_dir = Path(args.cap_dir or get_default_cap_dir())

    stamp = datetime.now().strftime("%Y%m%d")
    output_pcap = cap_dir / f"{run_id}_{stamp}.pcapng"

    prep_args = argparse.Namespace(
        mode=mode,
        sdd_dir=None,
        quiesce=args.quiesce,
        no_rotate=False,
        state_dir=state_dir,
    )
    if cmd_prep(prep_args) != 0:
        return 1

    state = load_capture_state(state_dir=state_dir)
    holder_pid: Optional[int] = None
    capture_proc: Optional[subprocess.Popen] = None

    try:
        if mode == "cgroup":
            holder_pid = start_slice_holder()
            apply_nftables_rules(generate_nftables_rules())
            state["holder_pid"] = holder_pid
            capture_proc = start_packet_capture(output_pcap, mode="cgroup")
            print(f"[*] Isolation armed: slice {SLICE_NAME} pinned, nftables active.")
        else:
            qb_ports = get_qbittorrent_ports()
            bpf = generate_bpf_filter(qb_ports)
            iface = get_egress_interface()
            capture_proc = start_packet_capture(output_pcap, mode="host-bpf", iface=iface, bpf_filter=bpf)
            print(f"[*] Host-BPF capture armed on {iface} (excluding ports: {qb_ports}).")

        state["status"] = "capturing"
        state["run_id"] = run_id
        state["pcap_file"] = str(output_pcap)
        save_capture_state(state, state_dir=state_dir)

        print(f"[*] Capturing to: {output_pcap}")

        if custom_flags:
            flags = custom_flags
        elif preset == "pf1":
            flags = "-log -dumpallmar"
        else:
            flags = "-log"

        if should_launch:
            if mode == "cgroup":
                print(
                    f"[*] Launching Steam AppID {APP_ID} via xdg-open steam://run/{APP_ID} "
                    "(cgroup mode: bypassing steam -applaunch to preserve localconfig systemd slice wrapper)"
                )
                subprocess.run(["xdg-open", f"steam://run/{APP_ID}"])
            else:
                print(f"[*] Launching Steam AppID {APP_ID} with flags: {flags}")
                subprocess.run(["steam", "-applaunch", APP_ID, *flags.split()])
        else:
            print("\n[*] Paladins client ready for launch.")
            if mode == "cgroup":
                print(f"    Launch Command:  xdg-open steam://run/{APP_ID} (or launch from Steam library GUI)")
            else:
                print(f"    Launch Command:  steam -applaunch {APP_ID} {flags}")
            print(f"    Target Run:      {run_id}")

        _wait_for_game_lifecycle(watch_exit)

        if capture_proc:
            stop_packet_capture(capture_proc)
            capture_proc = None

        archive_args = argparse.Namespace(
            run_id=run_id,
            pcap=str(output_pcap),
            cap_dir=str(cap_dir),
            state_dir=state_dir,
        )
        cmd_archive(archive_args)
    finally:
        if capture_proc:
            stop_packet_capture(capture_proc)
        if not no_restore:
            restore_args = argparse.Namespace(
                mode="auto",
                relaunch_apps=relaunch_apps,
                sdd_dir=None,
                state_dir=state_dir,
            )
            cmd_restore(restore_args)

    return 0


def cmd_archive(args: argparse.Namespace) -> int:
    """Pairs capture artifacts, analyzes log, and updates SHA256SUMS.txt."""
    run_id = args.run_id
    state_dir = getattr(args, "state_dir", None)
    cap_dir = Path(args.cap_dir or get_default_cap_dir())
    cap_dir.mkdir(parents=True, exist_ok=True)
    stamp = datetime.now().strftime("%Y%m%d")

    if args.pcap:
        pcap_path = Path(args.pcap)
    else:
        pcap_path = cap_dir / f"{run_id}_{stamp}.pcapng"
        if not pcap_path.is_file():
            candidates = list(cap_dir.glob(f"{run_id}_*.pcapng"))
            if candidates:
                candidates.sort(key=lambda x: x.stat().st_mtime, reverse=True)
                pcap_path = candidates[0]

    if not pcap_path.is_file():
        print(f"[!] Warning: Capture file {pcap_path} not found for archiving.", file=sys.stderr)

    launch_log_src = Path(get_launch_log_path())
    paired_log_dst = cap_dir / f"{run_id}_{stamp}_Launch.log"
    if launch_log_src.is_file():
        try:
            shutil.copy2(launch_log_src, paired_log_dst)
            print(f"[*] Paired client log -> {paired_log_dst.name}")
        except OSError as e:
            print(f"[!] Warning: Failed to copy Launch.log: {e}", file=sys.stderr)

    log_analysis = analyze_launch_log(paired_log_dst if paired_log_dst.is_file() else launch_log_src)
    convs = summarize_conversations(pcap_path) if pcap_path.is_file() else {"udp": "N/A", "tcp": "N/A"}
    pcap_sha = calculate_sha256(pcap_path) if pcap_path.is_file() else "N/A"
    log_sha = calculate_sha256(paired_log_dst) if paired_log_dst.is_file() else "N/A"

    notes_file = cap_dir / f"{run_id}_{stamp}_notes.md"
    endpoints_str = (
        "\n".join([f"- `Browse: {ep}`" for ep in log_analysis["browse_endpoints"]])
        if log_analysis["browse_endpoints"]
        else "- None observed in log."
    )
    maps_str = ", ".join(log_analysis["maps"]) if log_analysis["maps"] else "None detected"

    state = load_capture_state(state_dir=state_dir)
    capture_mode = state.get("mode", "cgroup")

    notes_content = f"""# Capture Run Notes: {run_id}

- **Date / Timestamp**: {datetime.now(timezone.utc).strftime("%Y-%m-%d %H:%M:%SZ")}
- **Capture File**: `{pcap_path.name}` (SHA-256: `{pcap_sha}`)
- **Paired Log**: `{paired_log_dst.name}` (SHA-256: `{log_sha}`)
- **Isolation Mode**: `{capture_mode}`

## 1. Dedicated Server Routing & Observed Endpoints
{endpoints_str}

## 2. Protocol Analysis & PF-1 Marshal Status
- **PF-1 (-dumpallmar) Active**: {'YES (Decoded MCTS markers detected)' if log_analysis['dumpallmar_detected'] else 'NO / UNCONFIRMED'}
- **Maps / Game Modes Detected**: {maps_str}

## 3. Network Conversations (tshark)
### UDP Conversations
```
{convs['udp']}
```

### TCP Conversations
```
{convs['tcp']}
```

## 4. Operator Timeline & In-Match Actions
- [ ] Queue Selected:
- [ ] Gazebo Match Accept:
- [ ] Champion Selected:
- [ ] Map Loading:
- [ ] In-Match Actions (Abilities, Store Purchases, Combat):
- [ ] Match End / Scoreboard:
"""
    notes_file.write_text(notes_content, encoding="utf-8")
    print(f"[*] Generated operator notes scaffold -> {notes_file.name}")

    files_to_hash = [p for p in (pcap_path, paired_log_dst) if p and p.is_file()]
    manifest_file = cap_dir / "SHA256SUMS.txt"
    append_sha256sums(manifest_file, files_to_hash)
    print(f"[*] Updated cryptographic manifest -> {manifest_file.name}")

    return 0


def cmd_restore(args: argparse.Namespace) -> int:
    """Restores the capture environment and Service Discovery idempotently."""
    state_dir = getattr(args, "state_dir", None)
    state = load_capture_state(state_dir=state_dir)
    target_mode = getattr(args, "mode", "auto")
    pre_mode = state.get("pre_capture_sdd_mode")
    relaunch = getattr(args, "relaunch_apps", False)

    print("[*] Restoring environment state...")

    if not teardown_nftables():
        print(f"[!] Warning: Failed to cleanly tear down nftables table '{NFT_TABLE_NAME}'.", file=sys.stderr)

    holder_pid = state.get("holder_pid")
    if holder_pid:
        stop_slice_holder(holder_pid)

    try:
        proc = subprocess.run(
            ["pgrep", "-f", f"slice={SLICE_NAME}.*sleep infinity"],
            stdout=subprocess.PIPE,
            text=True,
        )
        for pid_s in proc.stdout.splitlines():
            if pid_s.strip().isdigit():
                stop_slice_holder(int(pid_s.strip()))
    except OSError:
        pass

    sdd_dir = getattr(args, "sdd_dir", None)
    restored_mode = restore_sdd(target_mode=target_mode, pre_capture_mode=pre_mode, sdd_dir=sdd_dir)
    print(f"[*] Service Discovery restored to: {restored_mode.upper()}")

    if relaunch:
        quiesced = state.get("quiesced_apps", [])
        if "qbittorrent" in quiesced:
            relaunch_process(["qbittorrent"])
            print("[*] Relaunched quiesced applications: qbittorrent")

    clear_capture_state(state_dir=state_dir)
    print("[✓] Restoration complete. Workspace returned to clean state.")
    return 0
