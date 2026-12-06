# SPDX-License-Identifier: Apache-2.0
# Copyright (c) 2026 Arafat Zahan (@kuasha420)
# Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
# Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

"""
Hermetic unit test suite for agyis upk workspace extension (.agents/commands/upk.py).
Tests run strictly inside tempfile.TemporaryDirectory() with zero host or dirtyroom side effects.
"""

import io
import json
import os
from pathlib import Path
import stat
import subprocess
import sys
import tempfile
import unittest
from contextlib import redirect_stderr, redirect_stdout

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

import upk


def xor_encode_0x2a(cleartext: bytes) -> bytes:
    """Encodes synthetic cleartext bytes with Paladins' 0x2A XOR mask."""
    return bytes(b ^ 0x2A for b in cleartext)


def make_executable(path: Path, content: str = "#!/bin/sh\nexit 0\n") -> Path:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(content, encoding="utf-8")
    path.chmod(path.stat().st_mode | stat.S_IXUSR | stat.S_IXGRP | stat.S_IXOTH)
    return path


class TestPackageResolutionAndDelegation(unittest.TestCase):
    """Hermetic tests for package path resolution, binary lookup, and CLI delegation."""

    def setUp(self):
        self.temp_dir = tempfile.TemporaryDirectory()
        self.root = Path(self.temp_dir.name)
        self.cooked = self.root / "oracle" / "runtime" / "ChaosGame" / "CookedPCConsole"
        self.cooked.mkdir(parents=True, exist_ok=True)
        self.tggame = self.cooked / "TgGame.upk"
        self.tggame.write_bytes(b"\xc1\x83\x2a\x9e")

    def tearDown(self):
        self.temp_dir.cleanup()

    def test_resolve_bare_package_name_and_stem(self):
        resolved = upk.resolve_package_path("TgGame.upk", cooked_dir=self.cooked)
        self.assertEqual(resolved, self.tggame)

        resolved_stem = upk.resolve_package_path("TgGame", cooked_dir=self.cooked)
        self.assertEqual(resolved_stem, self.tggame)

    def test_resolve_explicit_path_and_missing_error(self):
        explicit = self.root / "custom" / "LocalTest.upk"
        explicit.parent.mkdir(parents=True, exist_ok=True)
        explicit.write_bytes(b"\xc1\x83\x2a\x9e")

        self.assertEqual(
            upk.resolve_package_path(str(explicit), cooked_dir=self.cooked),
            explicit,
        )

        with self.assertRaises(FileNotFoundError):
            upk.resolve_package_path("MissingPkg.upk", cooked_dir=self.cooked)

        with self.assertRaises(FileNotFoundError):
            upk.resolve_package_path(str(self.root / "missing.upk"), cooked_dir=self.cooked)

    def test_resolve_upk_binary_prefers_release_then_debug_then_autobuild(self):
        repo = self.root / "repo"
        debug_bin = make_executable(repo / "target" / "debug" / "immortal-upk")
        self.assertEqual(upk.resolve_upk_binary(repo_root=repo), debug_bin)

        release_bin = make_executable(repo / "target" / "release" / "immortal-upk")
        self.assertEqual(upk.resolve_upk_binary(repo_root=repo), release_bin)

        # Auto-build fallback when neither binary exists
        empty_repo = self.root / "empty_repo"
        empty_repo.mkdir()
        recorded_cmds = []

        def fake_build(cmd, cwd=None, stdout=None):
            recorded_cmds.append((cmd, cwd))
            make_executable(empty_repo / "target" / "debug" / "immortal-upk")
            return subprocess.CompletedProcess(cmd, 0)

        stderr_buf = io.StringIO()
        with redirect_stderr(stderr_buf):
            built = upk.resolve_upk_binary(repo_root=empty_repo, runner=fake_build)
        self.assertEqual(built, empty_repo / "target" / "debug" / "immortal-upk")
        self.assertEqual(
            recorded_cmds,
            [(["cargo", "build", "-p", "immortal-extract", "--bin", "immortal-upk"], empty_repo)],
        )

    def test_build_upk_command_construction(self):
        parser = upk.build_parser()
        bin_path = Path("/fake/bin/immortal-upk")

        args_summary = parser.parse_args(["summary", "TgGame.upk", "--json"])
        self.assertEqual(
            upk.build_upk_command(bin_path, args_summary, self.tggame),
            ["/fake/bin/immortal-upk", "summary", str(self.tggame), "--json"],
        )

        args_exports = parser.parse_args(
            [
                "exports",
                "TgGame.upk",
                "--filter",
                "Default__TgDevice_Fernando",
                "--class",
                "TgDevice",
                "--limit",
                "5",
            ]
        )
        self.assertEqual(
            upk.build_upk_command(bin_path, args_exports, self.tggame),
            [
                "/fake/bin/immortal-upk",
                "exports",
                str(self.tggame),
                "--filter",
                "Default__TgDevice_Fernando",
                "--class",
                "TgDevice",
                "--limit",
                "5",
            ],
        )

        args_props = parser.parse_args(
            ["props", "TgGame.upk", "Default__TgDevice_FernandoInhand", "--limit", "20", "--json"]
        )
        self.assertEqual(
            upk.build_upk_command(bin_path, args_props, self.tggame),
            [
                "/fake/bin/immortal-upk",
                "props",
                str(self.tggame),
                "Default__TgDevice_FernandoInhand",
                "--limit",
                "20",
                "--json",
            ],
        )

        args_nc = parser.parse_args(
            ["netcache", "TgGame.upk", "--class", "TgPawn", "--limit", "10"]
        )
        self.assertEqual(
            upk.build_upk_command(bin_path, args_nc, self.tggame),
            [
                "/fake/bin/immortal-upk",
                "netcache",
                str(self.tggame),
                "--class",
                "TgPawn",
                "--limit",
                "10",
            ],
        )

    def test_delegation_propagates_nonzero_exit_and_build_failure(self):
        parser = upk.build_parser()
        repo = self.root / "repo_fail"
        make_executable(repo / "target" / "release" / "immortal-upk")
        args = parser.parse_args(["summary", "TgGame.upk"])

        # Subprocess returns non-zero code (e.g. 2)
        def failing_runner(cmd, **kwargs):
            return subprocess.CompletedProcess(cmd, 2)

        rc = upk.cmd_delegate(args, cooked_dir=self.cooked, repo_root=repo, runner=failing_runner)
        self.assertEqual(rc, 2)

        # Missing package returns non-zero
        args_missing = parser.parse_args(["summary", "NonExistent.upk"])
        stderr_buf = io.StringIO()
        with redirect_stderr(stderr_buf):
            rc_missing = upk.cmd_delegate(
                args_missing, cooked_dir=self.cooked, repo_root=repo, runner=failing_runner
            )
        self.assertEqual(rc_missing, 1)
        self.assertIn("not found", stderr_buf.getvalue())

        # Auto-build failure propagates non-zero
        empty_repo = self.root / "repo_build_fail"
        empty_repo.mkdir()

        def failing_build(cmd, cwd=None, stdout=None):
            return subprocess.CompletedProcess(cmd, 101)

        stderr_buf = io.StringIO()
        with redirect_stderr(stderr_buf):
            rc_build = upk.cmd_delegate(
                args, cooked_dir=self.cooked, repo_root=empty_repo, runner=failing_build
            )
        self.assertEqual(rc_build, 1)
        self.assertIn("Failed to build immortal-upk", stderr_buf.getvalue())


class TestAssemblyXorInspector(unittest.TestCase):
    """Hermetic tests for XOR-0x2A assembly.dat search, hex dump, and error handling."""

    def setUp(self):
        self.temp_dir = tempfile.TemporaryDirectory()
        self.root = Path(self.temp_dir.name)
        self.assembly_path = self.root / "assembly.dat"

        # Synthetic decoded payload containing both UTF-16LE and ASCII strings
        cleartext = (
            b"\x01\x02\x03\x04"
            + "Champion_Fernando_Tank".encode("utf-16-le")
            + b"\x00\x00\xff\xfe"
            + b"Weapon=fernando_flamelance;Dmg=35\x00"
            + b"\xaa\xbb"
            + "FERNANDO_SHIELD".encode("utf-16-le")
            + b"\x00\x00"
        )
        self.cleartext = cleartext
        self.assembly_path.write_bytes(xor_encode_0x2a(cleartext))

    def tearDown(self):
        self.temp_dir.cleanup()

    def test_search_finds_utf16le_and_ascii_and_respects_limit(self):
        res = upk.search_assembly_file(self.assembly_path, "Fernando", limit=10)
        self.assertEqual(res["returned_count"], 3)
        self.assertFalse(res["truncated"])
        encodings = [m["encoding"] for m in res["matches"]]
        self.assertEqual(encodings, ["utf16le", "ascii", "utf16le"])
        self.assertIn("Champion_Fernando_Tank", res["matches"][0]["context"])
        self.assertIn("fernando_flamelance", res["matches"][1]["context"])
        self.assertIn("FERNANDO_SHIELD", res["matches"][2]["context"])

        # Verify bounded --limit truncation
        bounded = upk.search_assembly_file(self.assembly_path, "Fernando", limit=2)
        self.assertEqual(bounded["returned_count"], 2)
        self.assertTrue(bounded["truncated"])

    def test_cmd_assembly_search_and_hex_dump_json(self):
        parser = upk.build_parser()

        # Search via CLI JSON
        args_search = parser.parse_args(
            ["assembly", "--file", str(self.assembly_path), "--search", "flamelance", "--limit", "5", "--json"]
        )
        stdout_buf = io.StringIO()
        with redirect_stdout(stdout_buf):
            rc = upk.cmd_assembly(args_search)
        self.assertEqual(rc, 0)
        payload = json.loads(stdout_buf.getvalue())
        self.assertEqual(payload["returned_count"], 1)
        self.assertEqual(payload["matches"][0]["encoding"], "ascii")

        # Hex-dump slice via CLI JSON
        args_hex = parser.parse_args(
            ["assembly", "--file", str(self.assembly_path), "--hex-offset", "0x04", "--len", "16", "--json"]
        )
        stdout_buf = io.StringIO()
        with redirect_stdout(stdout_buf):
            rc = upk.cmd_assembly(args_hex)
        self.assertEqual(rc, 0)
        hex_payload = json.loads(stdout_buf.getvalue())
        self.assertEqual(hex_payload["offset"], 4)
        self.assertEqual(hex_payload["length"], 16)
        self.assertEqual(bytes.fromhex(hex_payload["hex"]), self.cleartext[4:20])

    def test_cmd_assembly_nonzero_errors(self):
        parser = upk.build_parser()

        # Missing file
        args_missing = parser.parse_args(
            ["assembly", "--file", str(self.root / "missing.dat"), "--search", "Foo"]
        )
        stderr_buf = io.StringIO()
        with redirect_stderr(stderr_buf):
            self.assertEqual(upk.cmd_assembly(args_missing), 1)

        # Invalid hex offset
        args_bad_hex = parser.parse_args(
            ["assembly", "--file", str(self.assembly_path), "--hex-offset", "0xZZZZ"]
        )
        stderr_buf = io.StringIO()
        with redirect_stderr(stderr_buf):
            self.assertEqual(upk.cmd_assembly(args_bad_hex), 1)

        # Offset beyond EOF
        args_eof = parser.parse_args(
            ["assembly", "--file", str(self.assembly_path), "--hex-offset", "0xFFFF"]
        )
        stderr_buf = io.StringIO()
        with redirect_stderr(stderr_buf):
            self.assertEqual(upk.cmd_assembly(args_eof), 1)

        # Invalid limit
        args_bad_limit = parser.parse_args(
            ["assembly", "--file", str(self.assembly_path), "--search", "Fernando", "--limit", "0"]
        )
        stderr_buf = io.StringIO()
        with redirect_stderr(stderr_buf):
            self.assertEqual(upk.cmd_assembly(args_bad_limit), 1)


if __name__ == "__main__":
    unittest.main()
