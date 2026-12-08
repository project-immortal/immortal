# SPDX-License-Identifier: Apache-2.0
# Copyright (c) 2026 Arafat Zahan (@kuasha420)
# Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
# Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

"""
Hermetic unit tests for lib/common.py process filtering and input.py error checks.
"""

import argparse
from pathlib import Path
import subprocess
import sys
import unittest
from unittest.mock import patch

COMMANDS_DIR = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(COMMANDS_DIR))

import input as agyis_input
from lib import common


class TestCommonProcessFilteringAndInput(unittest.TestCase):
    """Hermetic unit tests for common.py process safety and input.py error checks."""

    def test_process_filter_ignores_re_ghidra_and_matches_wine_server(self):
        self.assertFalse(
            common._is_game_or_server_cmdline(
                "java -jar ghidra.jar -process ShippingPC-ChaosGame.exe -postScript DecompileFunc.java"
            )
        )
        self.assertFalse(
            common._is_game_or_server_cmdline(
                "python3 /opt/user/.local/bin/agyis re decompile ShippingPC-ChaosGame.exe"
            )
        )
        self.assertTrue(
            common._is_game_or_server_cmdline(
                "Z:\\srv\\games\\ShippingPC-ChaosGame-Server.exe server SG_JaguarFalls_Rework_P"
            )
        )
        self.assertTrue(
            common._is_game_or_server_cmdline(
                "/usr/bin/wine /tmp/ShippingPC-ChaosGame-Server.exe server SG_JaguarFalls_Rework_P"
            )
        )
        self.assertTrue(
            common._is_game_or_server_cmdline("/srv/workspaces/immortal/target/release/immortal-server")
        )

    def test_input_no_subcommand_returns_zero(self):
        with patch.object(sys, "argv", ["agyis input"]):
            self.assertEqual(agyis_input.main(), 0)

    def test_input_click_checks_ydotool_exit_code(self):
        fail_res = subprocess.CompletedProcess(args=["ydotool"], returncode=1, stdout="", stderr="ydotoold not running")
        with patch("input.get_window_info", return_value=None), \
             patch("input.run_ydotool", return_value=fail_res):
            args = argparse.Namespace(x="100", y="200", relative=False, button=1, window_name="Paladins")
            self.assertEqual(agyis_input.cmd_click(args), 1)

    def test_input_console_checks_ydotool_exit_code(self):
        fail_res = subprocess.CompletedProcess(args=["ydotool"], returncode=1, stdout="", stderr="ydotoold not running")
        with patch("input.get_window_info", return_value=None), \
             patch("input.send_key", return_value=fail_res):
            args = argparse.Namespace(command="stat fps", window_name="Paladins")
            self.assertEqual(agyis_input.cmd_console(args), 1)


if __name__ == "__main__":
    unittest.main()
