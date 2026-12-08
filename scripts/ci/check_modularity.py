#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0
# Copyright (c) 2026 Arafat Zahan (@kuasha420)
# Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
# Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

"""Enforce modularity LOC limits, host-path hygiene, and crate boundary invariants."""

from __future__ import annotations

import argparse
import re
import sys
import tomllib
from pathlib import Path

MAX_LOC = 600
_FORBIDDEN_HOST_PATHS = (
    "/" + "mnt/" + "fast_data",
    "/" + "home/" + "kuasha",
    "/" + "Users/",
)
_SKIP_DIR_NAMES = frozenset({"__pycache__", "target", "book"})
_SKIP_REL_FILES = frozenset({"docs/mermaid.min.js"})
_BINARY_EXTS = frozenset({".bin", ".png", ".jpg", ".jpeg", ".gif", ".ico", ".wasm", ".upk", ".pcap", ".pcapng"})
_SERVER_IMPORT_RE = re.compile(r"\b(?:crate|super)::(?:server|game_server)\b")


def _count_loc(path: Path) -> int:
    return len(path.read_text(encoding="utf-8").splitlines())


def _collect_loc_targets(root: Path, include_commands: bool) -> list[Path]:
    targets: list[Path] = []
    crates_dir = root / "crates"
    if crates_dir.is_dir():
        for crate in sorted(crates_dir.iterdir()):
            if not crate.is_dir():
                continue
            for sub in ("src", "tests"):
                sub_dir = crate / sub
                if sub_dir.is_dir():
                    targets.extend(sorted(sub_dir.rglob("*.rs")))
    if include_commands:
        cmd_dir = root / ".agents" / "commands"
        if cmd_dir.is_dir():
            targets.extend(
                p for p in sorted(cmd_dir.rglob("*.py")) if "__pycache__" not in p.parts
            )
    ci_dir = root / "scripts" / "ci"
    if ci_dir.is_dir():
        targets.extend(
            p for p in sorted(ci_dir.rglob("*.py")) if "__pycache__" not in p.parts
        )
    return targets


def _check_loc_limits(root: Path, include_commands: bool) -> list[str]:
    violations: list[str] = []
    for path in _collect_loc_targets(root, include_commands):
        loc = _count_loc(path)
        if loc > MAX_LOC:
            rel = path.relative_to(root).as_posix()
            violations.append(f"LOC limit exceeded ({loc} > {MAX_LOC}): {rel}")
    return violations


def _iter_leak_files(root: Path, crates_only: bool) -> list[Path]:
    if crates_only:
        roots = [
            root / "crates",
            root / ".agents" / "ledger",
            root / "scripts" / "ci",
            root / "docs" / "specs" / "CLEANROOM_LEDGER.md",
        ]
    else:
        roots = [
            root / "crates",
            root / ".agents" / "ledger",
            root / ".agents" / "commands",
            root / "scripts" / "ci",
            root / "docs",
        ]

    files: list[Path] = []
    for target in roots:
        if target.is_file():
            files.append(target)
        elif target.is_dir():
            for path in sorted(target.rglob("*")):
                if not path.is_file():
                    continue
                if any(part in _SKIP_DIR_NAMES for part in path.parts):
                    continue
                rel = path.relative_to(root).as_posix()
                if rel in _SKIP_REL_FILES or path.suffix.lower() in _BINARY_EXTS:
                    continue
                files.append(path)
    return files


def _check_host_path_leaks(root: Path, crates_only: bool) -> list[str]:
    violations: list[str] = []
    for path in _iter_leak_files(root, crates_only):
        raw = path.read_bytes()
        if b"\x00" in raw:
            continue
        text = raw.decode("utf-8", errors="replace")
        rel = path.relative_to(root).as_posix()
        for lineno, line in enumerate(text.splitlines(), 1):
            for pat in _FORBIDDEN_HOST_PATHS:
                if pat in line:
                    violations.append(f"Host path leak ({pat}) at {rel}:{lineno}")
    return violations


def _strip_rust_comments(source: str) -> str:
    # Remove block comments and // line comments while preserving string literals roughly.
    out: list[str] = []
    i = 0
    n = len(source)
    in_str = False
    while i < n:
        ch = source[i]
        nxt = source[i + 1] if i + 1 < n else ""
        if in_str:
            out.append(ch)
            if ch == "\\" and i + 1 < n:
                out.append(nxt)
                i += 2
                continue
            if ch == '"':
                in_str = False
            i += 1
        elif ch == '"':
            in_str = True
            out.append(ch)
            i += 1
        elif ch == "/" and nxt == "/":
            while i < n and source[i] != "\n":
                i += 1
        elif ch == "/" and nxt == "*":
            depth = 1
            i += 2
            while i < n and depth > 0:
                if source[i : i + 2] == "/*":
                    depth += 1
                    i += 2
                elif source[i : i + 2] == "*/":
                    depth -= 1
                    i += 2
                else:
                    if source[i] == "\n":
                        out.append("\n")
                    i += 1
        else:
            out.append(ch)
            i += 1
    return "".join(out)


def _check_extract_cargo_deps(cargo_path: Path) -> list[str]:
    if not cargo_path.is_file():
        return [f"Missing expected crate manifest: {cargo_path}"]
    data = tomllib.loads(cargo_path.read_text(encoding="utf-8"))
    dep_tables: list[tuple[str, dict]] = []
    for section in ("dependencies", "dev-dependencies", "build-dependencies"):
        if isinstance(data.get(section), dict):
            dep_tables.append((section, data[section]))
    target_tbl = data.get("target")
    if isinstance(target_tbl, dict):
        for tname, tval in target_tbl.items():
            if isinstance(tval, dict):
                for section in ("dependencies", "dev-dependencies", "build-dependencies"):
                    if isinstance(tval.get(section), dict):
                        dep_tables.append((f"target.{tname}.{section}", tval[section]))

    violations: list[str] = []
    for section, table in dep_tables:
        for name, spec in table.items():
            pkg = spec.get("package") if isinstance(spec, dict) else None
            if name in ("immortal-net", "immortal_net") or pkg in ("immortal-net", "immortal_net"):
                violations.append(
                    f"Boundary violation: {cargo_path.name} [{section}] must not depend on immortal-net"
                )
    return violations


def _check_world_imports(world_path: Path) -> list[str]:
    if not world_path.is_file():
        return [f"Missing expected module: {world_path}"]
    stripped = _strip_rust_comments(world_path.read_text(encoding="utf-8"))
    violations: list[str] = []
    for lineno, line in enumerate(stripped.splitlines(), 1):
        m = _SERVER_IMPORT_RE.search(line)
        if m:
            violations.append(
                f"Boundary violation: crates/immortal-server/src/world.rs:{lineno} imports {m.group(0)}"
            )
    return violations


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Verify modularity, host-path hygiene, and crate boundaries.")
    parser.add_argument("--root", type=Path, default=Path(__file__).resolve().parents[2])
    parser.add_argument(
        "--skip-commands-loc",
        action="store_true",
        help="Skip 600-LOC check on .agents/commands/**/*.py (for pre-Wave-4B branches).",
    )
    parser.add_argument(
        "--crates-only",
        action="store_true",
        help="Scope LOC/leak checks to crates/, .agents/ledger/, scripts/ci/, and CLEANROOM_LEDGER.md.",
    )
    args = parser.parse_args(argv)

    root = args.root.resolve()
    include_commands = not (args.skip_commands_loc or args.crates_only)

    loc_violations = _check_loc_limits(root, include_commands=include_commands)
    leak_violations = _check_host_path_leaks(root, crates_only=args.crates_only)
    boundary_violations = _check_extract_cargo_deps(root / "crates" / "immortal-extract" / "Cargo.toml")
    boundary_violations.extend(_check_world_imports(root / "crates" / "immortal-server" / "src" / "world.rs"))

    all_violations = loc_violations + leak_violations + boundary_violations
    if all_violations:
        for item in all_violations:
            print(f"FAIL: {item}", file=sys.stderr)
        print(f"Modularity check failed with {len(all_violations)} violation(s).", file=sys.stderr)
        return 1

    checked_files = len(_collect_loc_targets(root, include_commands=include_commands))
    scope = "crates-only" if args.crates_only else ("skip-commands-loc" if args.skip_commands_loc else "full")
    print(
        f"OK: Modularity gate passed ({scope} scope, {checked_files} source/test files <= {MAX_LOC} LOC, "
        "0 host-path leaks, boundary invariants clean)."
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
