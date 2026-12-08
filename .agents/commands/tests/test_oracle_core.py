# SPDX-License-Identifier: Apache-2.0
# Copyright (c) 2026 Arafat Zahan (@kuasha420)
# Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
# Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

"""
Hermetic unit tests for Oracle configuration, binary resolution, PID/port checks, and runner lookup.
"""

import os
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import MagicMock, patch

COMMANDS_DIR = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(COMMANDS_DIR))

import oracle


class TestOracleConfiguration(unittest.TestCase):
    """Hermetic unit tests for default configuration and constants."""

    def test_default_constants(self):
        self.assertEqual(oracle.DEFAULT_MAP, "SG_JaguarFalls_Rework_P")
        self.assertEqual(oracle.DEFAULT_PORT, 7000)
        self.assertEqual(oracle.DEFAULT_MULTIHOME, "127.0.0.1")

    def test_candidate_bins_priority(self):
        first_candidate = oracle.CANDIDATE_BINS[0]
        self.assertIn("ShippingPC-ChaosGame-Server.exe", str(first_candidate))


class TestOracleBinaryResolution(unittest.TestCase):
    """Hermetic unit tests for target binary and working directory discovery."""

    def setUp(self):
        self.temp_dir = tempfile.TemporaryDirectory()
        self.base = Path(self.temp_dir.name)

    def tearDown(self):
        self.temp_dir.cleanup()

    def test_resolve_binary_with_chaosgame_dir(self):
        bin_dir = self.base / "Binaries" / "Win64"
        bin_dir.mkdir(parents=True)
        (self.base / "ChaosGame").mkdir(parents=True)
        mock_bin = bin_dir / "ShippingPC-ChaosGame-Server.exe"
        mock_bin.write_text("MZ")

        with patch.object(oracle, "CANDIDATE_BINS", [mock_bin]):
            resolved_bin, resolved_dir = oracle.resolve_binary_and_dir()
            self.assertEqual(resolved_bin, mock_bin)
            self.assertEqual(resolved_dir, bin_dir)

    def test_resolve_binary_fallback_without_chaosgame_dir(self):
        bin_dir = self.base / "Other"
        bin_dir.mkdir(parents=True)
        mock_bin = bin_dir / "ShippingPC-ChaosGame.exe"
        mock_bin.write_text("MZ")

        with patch.object(oracle, "CANDIDATE_BINS", [mock_bin]):
            resolved_bin, resolved_dir = oracle.resolve_binary_and_dir()
            self.assertEqual(resolved_bin, mock_bin)
            self.assertEqual(resolved_dir, bin_dir)

    def test_resolve_binary_none_when_missing(self):
        non_existent = self.base / "nonexistent.exe"
        with patch.object(oracle, "CANDIDATE_BINS", [non_existent]):
            resolved_bin, resolved_dir = oracle.resolve_binary_and_dir()
            self.assertIsNone(resolved_bin)
            self.assertIsNone(resolved_dir)


class TestOraclePidAndPorts(unittest.TestCase):
    """Hermetic unit tests for PID handling and UDP port boundary detection."""

    def setUp(self):
        self.temp_dir = tempfile.TemporaryDirectory()
        self.pid_file = Path(self.temp_dir.name) / "retail_server.pid"

    def tearDown(self):
        self.temp_dir.cleanup()

    def test_get_active_pid_valid_and_running(self):
        self.pid_file.write_text("12345\n")
        with patch.object(oracle, "PID_FILE", self.pid_file):
            with patch("oracle.pid_is_running", return_value=True):
                self.assertEqual(oracle.get_active_pid(), 12345)

    def test_get_active_pid_not_running(self):
        self.pid_file.write_text("12345\n")
        with patch.object(oracle, "PID_FILE", self.pid_file):
            with patch("oracle.pid_is_running", return_value=False):
                self.assertIsNone(oracle.get_active_pid())

    def test_get_active_pid_corrupt(self):
        self.pid_file.write_text("not_a_number\n")
        with patch.object(oracle, "PID_FILE", self.pid_file):
            self.assertIsNone(oracle.get_active_pid())

    def test_is_udp_port_bound_exact_boundary(self):
        ss_out = "UNCONN 0 0 127.0.0.1:70000 0.0.0.0:*\nUNCONN 0 0 0.0.0.0:7777 0.0.0.0:*\n"
        with patch("oracle.subprocess.run", return_value=MagicMock(stdout=ss_out)):
            self.assertFalse(oracle.is_udp_port_bound(7000))
            self.assertTrue(oracle.is_udp_port_bound(7777))

        ss_out_eol = "UNCONN 0 0 127.0.0.1:7000"
        with patch("oracle.subprocess.run", return_value=MagicMock(stdout=ss_out_eol)):
            self.assertTrue(oracle.is_udp_port_bound(7000))


class TestOracleRunnerResolution(unittest.TestCase):
    """Hermetic unit tests for Wine / Proton runner resolution."""

    def test_resolve_server_runner_prefers_system_wine(self):
        with patch("oracle.shutil.which", return_value="/usr/bin/wine"), \
             patch("oracle.os.path.isfile", return_value=True), \
             patch("oracle.os.access", return_value=True):
            runner, prefix, env = oracle.resolve_server_runner()
            self.assertEqual(runner, "/usr/bin/wine")
            self.assertEqual(prefix, [])
            self.assertEqual(env["WINEPREFIX"], str(oracle.WINE_PREFIX))
            self.assertEqual(env["WINEDLLOVERRIDES"], "mscoree,mshtml=")

    def test_resolve_server_runner_falls_back_to_proton(self):
        fake_proton = Path("/opt/steam/compatibilitytools.d/GE-Proton9-15/proton")
        with patch("oracle.shutil.which", return_value=None), \
             patch("oracle.os.path.isfile", side_effect=lambda p: str(p) == str(fake_proton)), \
             patch("oracle.os.access", return_value=False), \
             patch("oracle_cmd.paths.resolve_proton_bin", return_value=fake_proton):
            runner, prefix, env = oracle.resolve_server_runner()
            self.assertTrue(runner.endswith("GE-Proton9-15/proton"))
            self.assertEqual(prefix, ["run"])
            self.assertEqual(env["SteamAppId"], "444090")

    def test_resolve_server_runner_none_available(self):
        with patch("oracle.shutil.which", return_value=None), \
             patch("oracle.os.path.isfile", return_value=False), \
             patch("oracle_cmd.paths.resolve_proton_bin", return_value=None):
            runner, prefix, env = oracle.resolve_server_runner()
            self.assertEqual(runner, "")
            self.assertEqual(prefix, [])
            self.assertEqual(env, {})


if __name__ == "__main__":
    unittest.main()
