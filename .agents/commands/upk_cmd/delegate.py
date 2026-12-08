# SPDX-License-Identifier: Apache-2.0
# Copyright (c) 2026 Arafat Zahan (@kuasha420)
# Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
# Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

"""
UE3 .upk package path resolution, Rust binary auto-build, and command delegation.
"""

import argparse
import os
from pathlib import Path
import subprocess
import sys
from typing import Callable, List, Optional

from lib.common import DIRTYROOM_ROOT, REPO_ROOT
from lib.env import resolve_dirtyroom_root, resolve_paladins_install


def resolve_cooked_dir() -> Path:
    """
    Resolves CookedPCConsole directory honoring:
      1. $IMMORTAL_UPK_DIR
      2. <dirtyroom_root>/oracle/runtime/ChaosGame/CookedPCConsole
      3. <paladins_install>/ChaosGame/CookedPCConsole (when present)
    """
    env_upk = os.environ.get("IMMORTAL_UPK_DIR", "").strip()
    if env_upk:
        return Path(env_upk).expanduser()
    runtime_cooked = resolve_dirtyroom_root() / "oracle" / "runtime" / "ChaosGame" / "CookedPCConsole"
    if runtime_cooked.is_dir():
        return runtime_cooked
    install_cooked = resolve_paladins_install() / "ChaosGame" / "CookedPCConsole"
    if install_cooked.is_dir():
        return install_cooked
    return runtime_cooked


DEFAULT_COOKED_DIR = DIRTYROOM_ROOT / "oracle" / "runtime" / "ChaosGame" / "CookedPCConsole"
DEFAULT_ASSEMBLY_DAT = DEFAULT_COOKED_DIR / "assembly.dat"


def resolve_package_path(pkg_arg: str, cooked_dir: Optional[Path] = None) -> Path:
    """
    Resolves a bare UPK name (e.g. 'TgGame.upk' or 'Engine.upk') against cooked_dir,
    or validates an explicit filesystem path.
    """
    active_cooked = cooked_dir if cooked_dir is not None else resolve_cooked_dir()
    raw_path = Path(pkg_arg).expanduser()
    has_sep = ("/" in pkg_arg) or ("\\" in pkg_arg) or pkg_arg.startswith((".", "~"))

    if has_sep:
        if raw_path.is_file():
            return raw_path
        raise FileNotFoundError(f"UPK package not found: {raw_path}")

    if raw_path.is_file():
        return raw_path

    candidates = [active_cooked / pkg_arg]
    if not pkg_arg.lower().endswith(".upk"):
        candidates.append(active_cooked / f"{pkg_arg}.upk")

    for candidate in candidates:
        if candidate.is_file():
            return candidate

    checked = ", ".join(str(c) for c in candidates)
    raise FileNotFoundError(
        f"UPK package '{pkg_arg}' not found (checked current directory and {checked})"
    )


def resolve_upk_binary(
    repo_root: Path = REPO_ROOT,
    runner: Callable[..., subprocess.CompletedProcess] = subprocess.run,
) -> Path:
    """
    Locates the compiled immortal-upk Rust binary, preferring target/release then
    target/debug, and auto-building via cargo if neither exists yet.
    """
    release_bin = repo_root / "target" / "release" / "immortal-upk"
    if release_bin.is_file() and os.access(release_bin, os.X_OK):
        return release_bin

    debug_bin = repo_root / "target" / "debug" / "immortal-upk"
    if debug_bin.is_file() and os.access(debug_bin, os.X_OK):
        return debug_bin

    build_cmd = ["cargo", "build", "-p", "immortal-extract", "--bin", "immortal-upk"]
    print(f"[*] Building immortal-upk ({' '.join(build_cmd)})...", file=sys.stderr)
    proc = runner(build_cmd, cwd=repo_root, stdout=sys.stderr)
    if proc.returncode != 0:
        raise RuntimeError(
            f"Failed to build immortal-upk (cargo exited with code {proc.returncode})"
        )

    if not debug_bin.is_file():
        raise FileNotFoundError(
            f"cargo build succeeded but binary was not found at {debug_bin}"
        )
    return debug_bin


def build_upk_command(
    bin_path: Path, args: argparse.Namespace, resolved_pkg: Path
) -> List[str]:
    """Constructs the delegated immortal-upk argv vector for UPK subcommands."""
    cmd = [str(bin_path), args.subcommand, str(resolved_pkg)]
    if args.subcommand == "exports":
        if args.filter is not None:
            cmd.extend(["--filter", args.filter])
        if args.class_filter is not None:
            cmd.extend(["--class", args.class_filter])
        if args.limit is not None:
            cmd.extend(["--limit", str(args.limit)])
    elif args.subcommand == "props":
        cmd.append(args.selector)
        if args.limit is not None:
            cmd.extend(["--limit", str(args.limit)])
    elif args.subcommand == "netcache":
        if args.class_filter is not None:
            cmd.extend(["--class", args.class_filter])
        if args.limit is not None:
            cmd.extend(["--limit", str(args.limit)])

    if getattr(args, "json", False):
        cmd.append("--json")
    return cmd


def cmd_delegate(
    args: argparse.Namespace,
    cooked_dir: Optional[Path] = None,
    repo_root: Path = REPO_ROOT,
    runner: Callable[..., subprocess.CompletedProcess] = subprocess.run,
) -> int:
    """Resolves package path and delegates UPK inspection to immortal-upk."""
    try:
        resolved_pkg = resolve_package_path(args.package, cooked_dir=cooked_dir)
    except FileNotFoundError as exc:
        print(f"[!] Error: {exc}", file=sys.stderr)
        return 1

    try:
        bin_path = resolve_upk_binary(repo_root=repo_root, runner=runner)
    except (RuntimeError, FileNotFoundError, OSError) as exc:
        print(f"[!] Error: {exc}", file=sys.stderr)
        return 1

    cmd = build_upk_command(bin_path, args, resolved_pkg)
    try:
        proc = runner(cmd)
    except OSError as exc:
        print(f"[!] Error executing '{bin_path}': {exc}", file=sys.stderr)
        return 1
    return int(proc.returncode)
