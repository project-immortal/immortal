#!/usr/bin/env python3
# Inspect cooked UE3 .upk packages and XOR-0x2A assembly.dat
# SPDX-License-Identifier: Apache-2.0
# Copyright (c) 2026 Arafat Zahan (@kuasha420)
# Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
# Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

"""
Agyis Extension CLI: Cleanroom UE3 .upk and XOR-0x2A assembly.dat inspector (ADR-034).

Subcommands:
  agyis upk summary <pkg.upk> [--json]
  agyis upk exports <pkg.upk> [--filter <substr>] [--class <substr>] [--limit N] [--json]
  agyis upk props <pkg.upk> <export_filter_or_index> [--limit N] [--json]
  agyis upk netcache <pkg.upk> [--class <substr>] [--limit N] [--json]
  agyis upk assembly [--file <path>] [--search <substr>] [--limit N] [--hex-offset <hex>] [--len N] [--json]
"""

import argparse
import json
import os
from pathlib import Path
import re
import subprocess
import sys
from typing import Any, Callable, Dict, List, Optional, Tuple, Union

# Support direct execution
sys.path.insert(0, str(Path(__file__).resolve().parent))
from lib.common import DIRTYROOM_ROOT, REPO_ROOT

DEFAULT_COOKED_DIR = DIRTYROOM_ROOT / "oracle" / "runtime" / "ChaosGame" / "CookedPCConsole"
DEFAULT_ASSEMBLY_DAT = DEFAULT_COOKED_DIR / "assembly.dat"
ASSEMBLY_XOR_KEY = 0x2A
XOR_0X2A_TABLE = bytes(b ^ ASSEMBLY_XOR_KEY for b in range(256))
DEFAULT_LIMIT = 50
DEFAULT_HEX_LEN = 256
MAX_HEX_LEN = 16384


def xor_decode_bytes(data: bytes) -> bytes:
    """Applies Paladins' byte-wise XOR-0x2A mask to decode assembly.dat cleartext."""
    return data.translate(XOR_0X2A_TABLE)


def resolve_package_path(pkg_arg: str, cooked_dir: Path = DEFAULT_COOKED_DIR) -> Path:
    """
    Resolves a bare UPK name (e.g. 'TgGame.upk' or 'Engine.upk') against cooked_dir,
    or validates an explicit filesystem path.
    """
    raw_path = Path(pkg_arg).expanduser()
    has_sep = ("/" in pkg_arg) or ("\\" in pkg_arg) or pkg_arg.startswith((".", "~"))

    if has_sep:
        if raw_path.is_file():
            return raw_path
        raise FileNotFoundError(f"UPK package not found: {raw_path}")

    if raw_path.is_file():
        return raw_path

    candidates = [cooked_dir / pkg_arg]
    if not pkg_arg.lower().endswith(".upk"):
        candidates.append(cooked_dir / f"{pkg_arg}.upk")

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


def parse_hex_offset(raw: str) -> int:
    """Parses a hexadecimal byte offset (with or without leading '0x')."""
    text = raw.strip()
    if not text:
        raise ValueError("Hex offset cannot be empty")
    if text.startswith("-"):
        raise ValueError(f"Hex offset must be non-negative: {raw}")
    try:
        value = int(text, 16)
    except ValueError as exc:
        raise ValueError(f"Invalid hexadecimal offset '{raw}'") from exc
    if value < 0:
        raise ValueError(f"Hex offset must be non-negative: {raw}")
    return value


def format_hex_dump(data: bytes, base_offset: int, width: int = 16) -> List[str]:
    """Formats decoded bytes into canonical offset + hex + printable ASCII lines."""
    lines: List[str] = []
    for rel in range(0, len(data), width):
        chunk = data[rel : rel + width]
        hex_part = " ".join(f"{b:02x}" for b in chunk)
        ascii_part = "".join(chr(b) if 0x20 <= b <= 0x7E else "." for b in chunk)
        lines.append(f"0x{base_offset + rel:08x}: {hex_part:<{width * 3 - 1}}  |{ascii_part}|")
    return lines


def read_assembly_hex_slice(
    file_path: Path, offset: int, length: int
) -> Tuple[int, bytes]:
    """Reads and XOR-0x2A-decodes a bounded byte slice from assembly.dat."""
    if length <= 0 or length > MAX_HEX_LEN:
        raise ValueError(f"--len must be between 1 and {MAX_HEX_LEN}, got {length}")
    file_size = file_path.stat().st_size
    if file_size == 0:
        raise ValueError(f"Assembly file is empty: {file_path}")
    if offset >= file_size:
        raise ValueError(
            f"Offset 0x{offset:x} ({offset}) is beyond EOF ({file_size} bytes)"
        )
    read_len = min(length, file_size - offset)
    with open(file_path, "rb") as handle:
        handle.seek(offset)
        raw = handle.read(read_len)
    return file_size, xor_decode_bytes(raw)


def _build_utf16le_regex(query: str) -> bytes:
    """Builds a case-insensitive byte regex matching query encoded as UTF-16LE."""
    parts: List[bytes] = []
    for ch in query:
        lo = ch.lower().encode("utf-16-le")
        hi = ch.upper().encode("utf-16-le")
        if lo == hi:
            parts.append(re.escape(lo))
        elif len(lo) == 2 and len(hi) == 2 and lo[1] == hi[1]:
            parts.append(
                b"[" + re.escape(lo[0:1]) + re.escape(hi[0:1]) + b"]" + re.escape(lo[1:2])
            )
        else:
            parts.append(b"(?:" + re.escape(lo) + b"|" + re.escape(hi) + b")")
    return b"".join(parts)


def _extract_utf16le_context(
    buf: Union[bytes, bytearray], start: int, end: int, radius: int = 40
) -> str:
    """Extracts surrounding printable UTF-16LE text around [start, end)."""
    lo = start
    steps = 0
    while lo >= 2 and steps < radius:
        code = buf[lo - 2] | (buf[lo - 1] << 8)
        if 0x20 <= code <= 0x7E:
            lo -= 2
            steps += 1
        else:
            break

    hi = end
    steps = 0
    while hi + 2 <= len(buf) and steps < radius:
        code = buf[hi] | (buf[hi + 1] << 8)
        if 0x20 <= code <= 0x7E:
            hi += 2
            steps += 1
        else:
            break

    return buf[lo:hi].decode("utf-16-le", errors="replace")


def _extract_ascii_context(
    buf: Union[bytes, bytearray], start: int, end: int, radius: int = 48
) -> str:
    """Extracts surrounding printable ASCII text around [start, end)."""
    lo = start
    steps = 0
    while lo > 0 and steps < radius and 0x20 <= buf[lo - 1] <= 0x7E:
        lo -= 1
        steps += 1

    hi = end
    steps = 0
    while hi < len(buf) and steps < radius and 0x20 <= buf[hi] <= 0x7E:
        hi += 1
        steps += 1

    return buf[lo:hi].decode("ascii", errors="replace")


def search_assembly_file(
    file_path: Path, query: str, limit: int = DEFAULT_LIMIT
) -> Dict[str, Any]:
    """
    Searches XOR-0x2A decoded assembly.dat for case-insensitive UTF-16LE and
    ASCII matches, returning bounded match records.
    """
    if not query:
        raise ValueError("--search query must be non-empty")
    if limit <= 0:
        raise ValueError(f"--limit must be >= 1, got {limit}")

    file_size = file_path.stat().st_size
    decoded = bytearray(file_size)
    with open(file_path, "rb") as handle:
        view = memoryview(decoded)
        read_offset = 0
        while read_offset < file_size:
            n = handle.readinto(view[read_offset:])
            if not n:
                del view
                del decoded[read_offset:]
                break
            read_offset += n
        else:
            del view

    chunk_size = 1024 * 1024
    for pos in range(0, len(decoded), chunk_size):
        end_pos = min(pos + chunk_size, len(decoded))
        decoded[pos:end_pos] = decoded[pos:end_pos].translate(XOR_0X2A_TABLE)

    utf16_pattern = re.compile(_build_utf16le_regex(query))
    ascii_pattern = re.compile(re.escape(query.encode("utf-8")), re.IGNORECASE)

    # Collect up to (limit + 1) from each encoding so we can merge by offset and detect truncation
    raw_hits: List[Tuple[int, str, int, str]] = []
    truncated = False

    utf16_count = 0
    utf16_offsets = set()
    for match in utf16_pattern.finditer(decoded):
        if utf16_count >= limit:
            truncated = True
            break
        start, end = match.start(), match.end()
        utf16_offsets.add(start)
        ctx = _extract_utf16le_context(decoded, start, end)
        raw_hits.append((start, "utf16le", end - start, ctx))
        utf16_count += 1

    ascii_count = 0
    for match in ascii_pattern.finditer(decoded):
        start, end = match.start(), match.end()
        if start in utf16_offsets:
            continue
        if ascii_count >= limit:
            truncated = True
            break
        ctx = _extract_ascii_context(decoded, start, end)
        raw_hits.append((start, "ascii", end - start, ctx))
        ascii_count += 1

    raw_hits.sort(key=lambda item: (item[0], 0 if item[1] == "utf16le" else 1))
    if len(raw_hits) > limit:
        truncated = True
        raw_hits = raw_hits[:limit]

    matches: List[Dict[str, Any]] = []
    for offset, encoding, match_len, context in raw_hits:
        preview = decoded[offset : offset + 16]
        matches.append(
            {
                "offset": offset,
                "offset_hex": f"0x{offset:08x}",
                "encoding": encoding,
                "match_bytes": match_len,
                "context": context,
                "hex_preview": preview.hex(),
            }
        )

    return {
        "file": str(file_path),
        "file_size": len(decoded),
        "xor_key": f"0x{ASSEMBLY_XOR_KEY:02X}",
        "query": query,
        "limit": limit,
        "returned_count": len(matches),
        "truncated": truncated,
        "matches": matches,
    }


def cmd_delegate(
    args: argparse.Namespace,
    cooked_dir: Path = DEFAULT_COOKED_DIR,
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


def cmd_assembly(args: argparse.Namespace) -> int:
    """Inspects Paladins' XOR-0x2A assembly.dat via bounded search or hex dump."""
    file_path = Path(args.file).expanduser() if args.file else DEFAULT_ASSEMBLY_DAT
    if not file_path.is_file():
        print(f"[!] Error: assembly.dat not found: {file_path}", file=sys.stderr)
        return 1

    if args.hex_offset is not None:
        try:
            offset = parse_hex_offset(args.hex_offset)
            file_size, decoded = read_assembly_hex_slice(file_path, offset, args.length)
        except (ValueError, OSError) as exc:
            print(f"[!] Error: {exc}", file=sys.stderr)
            return 1

        dump_lines = format_hex_dump(decoded, offset)
        if args.json:
            payload = {
                "file": str(file_path),
                "file_size": file_size,
                "xor_key": f"0x{ASSEMBLY_XOR_KEY:02X}",
                "offset": offset,
                "offset_hex": f"0x{offset:08x}",
                "length": len(decoded),
                "hex": decoded.hex(),
                "lines": dump_lines,
            }
            print(json.dumps(payload, indent=2))
            return 0

        print(
            f"assembly.dat hex dump ({file_path}, size={file_size} B, "
            f"xor=0x{ASSEMBLY_XOR_KEY:02X}, offset=0x{offset:08x}, len={len(decoded)} B)"
        )
        for line in dump_lines:
            print(line)
        return 0

    if args.search is not None:
        try:
            result = search_assembly_file(file_path, args.search, limit=args.limit)
        except (ValueError, OSError) as exc:
            print(f"[!] Error: {exc}", file=sys.stderr)
            return 1

        if args.json:
            print(json.dumps(result, indent=2))
            return 0

        trunc_suffix = " (truncated)" if result["truncated"] else ""
        print(
            f"assembly.dat search ({result['file']}, size={result['file_size']} B, "
            f"xor={result['xor_key']}, query={result['query']!r}): "
            f"{result['returned_count']} hit(s){trunc_suffix}"
        )
        if not result["matches"]:
            print("  (no matches found)")
            return 0

        for hit in result["matches"]:
            print(
                f"  {hit['offset_hex']}  [{hit['encoding']:<7}]  {hit['context']!r}"
            )
        return 0

    # Default bounded summary when neither --search nor --hex-offset is specified
    try:
        file_size, head = read_assembly_hex_slice(file_path, 0, min(64, args.length))
    except (ValueError, OSError) as exc:
        print(f"[!] Error: {exc}", file=sys.stderr)
        return 1

    dump_lines = format_hex_dump(head, 0)
    if args.json:
        print(
            json.dumps(
                {
                    "file": str(file_path),
                    "file_size": file_size,
                    "xor_key": f"0x{ASSEMBLY_XOR_KEY:02X}",
                    "preview_bytes": len(head),
                    "lines": dump_lines,
                },
                indent=2,
            )
        )
        return 0

    print(
        f"assembly.dat summary ({file_path}, size={file_size} B, xor=0x{ASSEMBLY_XOR_KEY:02X})"
    )
    print("First 64 decoded bytes (use --search <substr> or --hex-offset <hex> --len <N>):")
    for line in dump_lines:
        print(line)
    return 0


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        prog="agyis upk",
        description="Inspect cooked UE3 .upk packages and XOR-0x2A assembly.dat",
    )
    subparsers = parser.add_subparsers(dest="subcommand", help="Available subcommands")

    # summary
    p_summary = subparsers.add_parser(
        "summary", help="Show UPK package header, counts, and compression info"
    )
    p_summary.add_argument(
        "package", help="Bare UPK name (e.g. TgGame.upk) or explicit file path"
    )
    p_summary.add_argument("--json", action="store_true", help="Emit JSON output")

    # exports
    p_exports = subparsers.add_parser(
        "exports", help="List and filter UPK exports with offsets, sizes, and flags"
    )
    p_exports.add_argument(
        "package", help="Bare UPK name (e.g. TgGame.upk) or explicit file path"
    )
    p_exports.add_argument(
        "--filter", default=None, help="Case-insensitive substring match on object path/name"
    )
    p_exports.add_argument(
        "--class",
        dest="class_filter",
        default=None,
        help="Case-insensitive substring match on class name",
    )
    p_exports.add_argument(
        "--limit",
        type=int,
        default=DEFAULT_LIMIT,
        help=f"Maximum matching exports to show (default: {DEFAULT_LIMIT})",
    )
    p_exports.add_argument("--json", action="store_true", help="Emit JSON output")

    # props
    p_props = subparsers.add_parser(
        "props", help="Inspect tagged FPropertyTag properties for matching export(s)"
    )
    p_props.add_argument(
        "package", help="Bare UPK name (e.g. TgGame.upk) or explicit file path"
    )
    p_props.add_argument(
        "selector",
        help="Export name/path substring or 1-based export index (e.g. Default__TgDevice_FernandoInhand)",
    )
    p_props.add_argument(
        "--limit",
        type=int,
        default=DEFAULT_LIMIT,
        help=f"Maximum properties/exports to show (default: {DEFAULT_LIMIT})",
    )
    p_props.add_argument("--json", action="store_true", help="Emit JSON output")

    # netcache
    p_netcache = subparsers.add_parser(
        "netcache", help="Inspect replicated fields and RPC metadata via NetCacheRegistry"
    )
    p_netcache.add_argument(
        "package", help="Bare UPK name (e.g. TgGame.upk) or explicit file path"
    )
    p_netcache.add_argument(
        "--class",
        dest="class_filter",
        default=None,
        help="Case-insensitive substring match on class name",
    )
    p_netcache.add_argument(
        "--limit",
        type=int,
        default=DEFAULT_LIMIT,
        help=f"Maximum replicated fields to show (default: {DEFAULT_LIMIT})",
    )
    p_netcache.add_argument("--json", action="store_true", help="Emit JSON output")

    # assembly
    p_assembly = subparsers.add_parser(
        "assembly", help="Read-only XOR-0x2A search and hex dump for Paladins assembly.dat"
    )
    p_assembly.add_argument(
        "--file",
        default=None,
        help=f"Path to assembly.dat (default: {DEFAULT_ASSEMBLY_DAT})",
    )
    p_assembly.add_argument(
        "--search",
        default=None,
        help="Case-insensitive UTF-16LE and ASCII substring search in decoded assembly.dat",
    )
    p_assembly.add_argument(
        "--limit",
        type=int,
        default=DEFAULT_LIMIT,
        help=f"Maximum search hits to display (default: {DEFAULT_LIMIT})",
    )
    p_assembly.add_argument(
        "--hex-offset",
        default=None,
        help="Hexadecimal byte offset to decode and dump (e.g. 0x100 or 100)",
    )
    p_assembly.add_argument(
        "--len",
        dest="length",
        type=int,
        default=DEFAULT_HEX_LEN,
        help=f"Byte length for --hex-offset dump (default: {DEFAULT_HEX_LEN}, max: {MAX_HEX_LEN})",
    )
    p_assembly.add_argument("--json", action="store_true", help="Emit JSON output")

    return parser


def main(argv: Optional[List[str]] = None) -> int:
    parser = build_parser()
    args = parser.parse_args(argv)

    if args.subcommand in ("summary", "exports", "props", "netcache"):
        return cmd_delegate(args)
    if args.subcommand == "assembly":
        return cmd_assembly(args)

    parser.print_help()
    return 1


if __name__ == "__main__":
    sys.exit(main())
