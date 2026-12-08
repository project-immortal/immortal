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
from pathlib import Path
import sys
from typing import List, Optional

# Support direct execution
sys.path.insert(0, str(Path(__file__).resolve().parent))
from lib.common import DIRTYROOM_ROOT, REPO_ROOT  # noqa: F401
from upk_cmd import (  # noqa: F401
    ASSEMBLY_XOR_KEY,
    DEFAULT_ASSEMBLY_DAT,
    DEFAULT_COOKED_DIR,
    DEFAULT_HEX_LEN,
    DEFAULT_LIMIT,
    MAX_HEX_LEN,
    XOR_0X2A_TABLE,
    _build_utf16le_regex,
    _extract_ascii_context,
    _extract_utf16le_context,
    build_upk_command,
    cmd_assembly,
    cmd_delegate,
    format_hex_dump,
    parse_hex_offset,
    read_assembly_hex_slice,
    resolve_cooked_dir,
    resolve_package_path,
    resolve_upk_binary,
    search_assembly_file,
    xor_decode_bytes,
)


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        prog="agyis upk",
        description="Inspect cooked UE3 .upk packages and XOR-0x2A assembly.dat",
    )
    subparsers = parser.add_subparsers(dest="subcommand", help="Available subcommands")

    p_summary = subparsers.add_parser(
        "summary", help="Show UPK package header, counts, and compression info"
    )
    p_summary.add_argument(
        "package", help="Bare UPK name (e.g. TgGame.upk) or explicit file path"
    )
    p_summary.add_argument("--json", action="store_true", help="Emit JSON output")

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
