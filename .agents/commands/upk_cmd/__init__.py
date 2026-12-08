# SPDX-License-Identifier: Apache-2.0
# Copyright (c) 2026 Arafat Zahan (@kuasha420)
# Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
# Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

"""
Modular components for the agyis upk inspection command.
"""

from upk_cmd.assembly import (
    ASSEMBLY_XOR_KEY,
    DEFAULT_HEX_LEN,
    DEFAULT_LIMIT,
    MAX_HEX_LEN,
    XOR_0X2A_TABLE,
    _build_utf16le_regex,
    _extract_ascii_context,
    _extract_utf16le_context,
    cmd_assembly,
    format_hex_dump,
    parse_hex_offset,
    read_assembly_hex_slice,
    search_assembly_file,
    xor_decode_bytes,
)
from upk_cmd.delegate import (
    DEFAULT_ASSEMBLY_DAT,
    DEFAULT_COOKED_DIR,
    build_upk_command,
    cmd_delegate,
    resolve_cooked_dir,
    resolve_package_path,
    resolve_upk_binary,
)

__all__ = [
    "ASSEMBLY_XOR_KEY",
    "DEFAULT_ASSEMBLY_DAT",
    "DEFAULT_COOKED_DIR",
    "DEFAULT_HEX_LEN",
    "DEFAULT_LIMIT",
    "MAX_HEX_LEN",
    "XOR_0X2A_TABLE",
    "_build_utf16le_regex",
    "_extract_ascii_context",
    "_extract_utf16le_context",
    "build_upk_command",
    "cmd_assembly",
    "cmd_delegate",
    "format_hex_dump",
    "parse_hex_offset",
    "read_assembly_hex_slice",
    "resolve_cooked_dir",
    "resolve_package_path",
    "resolve_upk_binary",
    "search_assembly_file",
    "xor_decode_bytes",
]
