# SPDX-License-Identifier: Apache-2.0
# Copyright (c) 2026 Arafat Zahan (@kuasha420)
# Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
# Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

"""
Read-only XOR-0x2A assembly.dat decoding, bounded UTF-16LE/ASCII search, and hex dump.
"""

import argparse
import json
from pathlib import Path
import re
import sys
from typing import Any, Dict, List, Tuple, Union

from upk_cmd.delegate import resolve_cooked_dir

ASSEMBLY_XOR_KEY = 0x2A
XOR_0X2A_TABLE = bytes(b ^ ASSEMBLY_XOR_KEY for b in range(256))
DEFAULT_LIMIT = 50
DEFAULT_HEX_LEN = 256
MAX_HEX_LEN = 16384


def xor_decode_bytes(data: bytes) -> bytes:
    """Applies Paladins' byte-wise XOR-0x2A mask to decode assembly.dat cleartext."""
    return data.translate(XOR_0X2A_TABLE)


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


def cmd_assembly(args: argparse.Namespace) -> int:
    """Inspects Paladins' XOR-0x2A assembly.dat via bounded search or hex dump."""
    file_path = Path(args.file).expanduser() if args.file else (resolve_cooked_dir() / "assembly.dat")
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
            print(f"  {hit['offset_hex']}  [{hit['encoding']:<7}]  {hit['context']!r}")
        return 0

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

    print(f"assembly.dat summary ({file_path}, size={file_size} B, xor=0x{ASSEMBLY_XOR_KEY:02X})")
    print("First 64 decoded bytes (use --search <substr> or --hex-offset <hex> --len <N>):")
    for line in dump_lines:
        print(line)
    return 0
