# SPDX-License-Identifier: Apache-2.0
# Copyright (c) 2026 Arafat Zahan (@kuasha420)
# Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
# Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

"""
Hermetic unit tests exercising oracle.main(), cmd_start, cmd_stop, cmd_test,
cmd_client, and detached loopback dumpcap capture lifecycle.
"""

import argparse
import os
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import MagicMock, patch

COMMANDS_DIR = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(COMMANDS_DIR))

import oracle


class TestOracleMainAndCommands(unittest.TestCase):
    """Hermetic unit tests exercising oracle.main(), cmd_start, cmd_stop, cmd_test."""

    def setUp(self):
        self.temp_dir = tempfile.TemporaryDirectory()
        self.base = Path(self.temp_dir.name)
        self.oracle_dir = self.base / "oracle"
        self.wine_prefix = self.oracle_dir / "prefix"
        self.pid_file = self.oracle_dir / "retail_server.pid"
        self.log_file = self.oracle_dir / "retail_server.log"
        self.ue3_log = self.base / "Launch.log"

    def tearDown(self):
        self.temp_dir.cleanup()

    def test_main_no_subcommand_prints_help(self):
        with patch.object(sys, "argv", ["agyis oracle"]):
            rc = oracle.main()
            self.assertEqual(rc, 0)

    def test_main_dispatches_subcommands(self):
        with patch.object(sys, "argv", ["agyis oracle", "status", "--port", "7005"]), \
             patch("oracle.cmd_status", return_value=0) as mock_status:
            rc = oracle.main()
            self.assertEqual(rc, 0)
            args = mock_status.call_args[0][0]
            self.assertEqual(args.port, 7005)

        with patch.object(sys, "argv", ["agyis oracle", "start", "--map", "SG_FrogIsle_P", "--port", "7002", "--foreground"]), \
             patch("oracle.cmd_start", return_value=0) as mock_start:
            rc = oracle.main()
            self.assertEqual(rc, 0)
            args = mock_start.call_args[0][0]
            self.assertEqual(args.map, "SG_FrogIsle_P")
            self.assertEqual(args.port, 7002)
            self.assertFalse(args.daemon)

        with patch.object(sys, "argv", ["agyis oracle", "test", "--timeout", "30", "--port", "7001"]), \
             patch("oracle.cmd_test", return_value=0) as mock_test:
            rc = oracle.main()
            self.assertEqual(rc, 0)
            args = mock_test.call_args[0][0]
            self.assertEqual(args.timeout, 30)
            self.assertEqual(args.port, 7001)

    def test_cmd_start_server_mode_strips_display_and_uses_server_commandlet(self):
        bin_dir = self.base / "Binaries" / "Win64"
        bin_dir.mkdir(parents=True)
        server_exe = bin_dir / "ShippingPC-ChaosGame-Server.exe"
        server_exe.write_text("MZ")

        mock_proc = MagicMock(pid=4242)
        with patch.object(oracle, "ORACLE_DIR", self.oracle_dir), \
             patch.object(oracle, "WINE_PREFIX", self.wine_prefix), \
             patch.object(oracle, "PID_FILE", self.pid_file), \
             patch.object(oracle, "LOG_FILE", self.log_file), \
             patch.object(oracle, "STARTUP_WAIT_SECONDS", 0.5), \
             patch("oracle.resolve_binary_and_dir", return_value=(server_exe, bin_dir)), \
             patch("oracle.resolve_server_runner", return_value=("/usr/bin/wine", [], {"WINEPREFIX": str(self.wine_prefix)})), \
             patch("oracle.pid_is_running", side_effect=[True]), \
             patch("oracle.time.sleep"), \
             patch.dict(os.environ, {"DISPLAY": ":0", "WAYLAND_DISPLAY": "wayland-0"}, clear=False), \
             patch("oracle.subprocess.Popen", return_value=mock_proc) as mock_popen:
            args = argparse.Namespace(map="SG_JaguarFalls_Rework_P", port=7000, multihome="127.0.0.1", daemon=True)
            rc = oracle.cmd_start(args)
            self.assertEqual(rc, 0)
            cmd_sent = mock_popen.call_args[0][0]
            env_sent = mock_popen.call_args[1]["env"]
            self.assertEqual(cmd_sent[1], str(server_exe))
            self.assertEqual(cmd_sent[2], "server")
            self.assertEqual(cmd_sent[3], "SG_JaguarFalls_Rework_P?game=TgGame.TgGame_Paladins?maxplayers=2")
            self.assertNotIn("DISPLAY", env_sent)
            self.assertNotIn("WAYLAND_DISPLAY", env_sent)
            self.assertEqual(self.pid_file.read_text(), "4242")

    def test_cmd_start_client_fallback_uses_listen_and_display(self):
        bin_dir = self.base / "Binaries" / "Win64"
        bin_dir.mkdir(parents=True)
        client_exe = bin_dir / "ShippingPC-ChaosGame.exe"
        client_exe.write_text("MZ")

        mock_proc = MagicMock(pid=5151)
        with patch.object(oracle, "ORACLE_DIR", self.oracle_dir), \
             patch.object(oracle, "WINE_PREFIX", self.wine_prefix), \
             patch.object(oracle, "PID_FILE", self.pid_file), \
             patch.object(oracle, "LOG_FILE", self.log_file), \
             patch.object(oracle, "STARTUP_WAIT_SECONDS", 0.5), \
             patch("oracle.resolve_binary_and_dir", return_value=(client_exe, bin_dir)), \
             patch("oracle.resolve_server_runner", return_value=("/usr/bin/wine", [], {"WINEPREFIX": str(self.wine_prefix)})), \
             patch("oracle.pid_is_running", return_value=True), \
             patch("oracle.time.sleep"), \
             patch.dict(os.environ, {"DISPLAY": ":0"}, clear=False), \
             patch("oracle.subprocess.Popen", return_value=mock_proc) as mock_popen:
            args = argparse.Namespace(map="SG_JaguarFalls_Rework_P", port=7000, multihome="127.0.0.1", daemon=True)
            rc = oracle.cmd_start(args)
            self.assertEqual(rc, 0)
            cmd_sent = mock_popen.call_args[0][0]
            env_sent = mock_popen.call_args[1]["env"]
            self.assertEqual(cmd_sent[2], "SG_JaguarFalls_Rework_P?listen?game=TgGame.TgGame_Paladins?maxplayers=2")
            self.assertEqual(env_sent["DISPLAY"], ":0")

    def test_cmd_start_cleans_pid_when_process_dies_during_startup_wait(self):
        bin_dir = self.base / "Binaries" / "Win64"
        bin_dir.mkdir(parents=True)
        server_exe = bin_dir / "ShippingPC-ChaosGame-Server.exe"
        server_exe.write_text("MZ")

        mock_proc = MagicMock(pid=9999)
        with patch.object(oracle, "ORACLE_DIR", self.oracle_dir), \
             patch.object(oracle, "WINE_PREFIX", self.wine_prefix), \
             patch.object(oracle, "PID_FILE", self.pid_file), \
             patch.object(oracle, "LOG_FILE", self.log_file), \
             patch("oracle.resolve_binary_and_dir", return_value=(server_exe, bin_dir)), \
             patch("oracle.resolve_server_runner", return_value=("/usr/bin/wine", [], {})), \
             patch("oracle.pid_is_running", side_effect=[True, True, False]), \
             patch("oracle.time.sleep"), \
             patch("oracle.subprocess.Popen", return_value=mock_proc):
            args = argparse.Namespace(map="SG_JaguarFalls_Rework_P", port=7000, multihome="127.0.0.1", daemon=True)
            rc = oracle.cmd_start(args)
            self.assertEqual(rc, 1)
            self.assertFalse(self.pid_file.exists())

    def test_cmd_stop_sigterm_then_sigkill_and_wineserver_cleanup(self):
        self.oracle_dir.mkdir(parents=True)
        self.pid_file.write_text("77777")
        with patch.object(oracle, "PID_FILE", self.pid_file), \
             patch.object(oracle, "WINE_PREFIX", self.wine_prefix), \
             patch("oracle.get_active_pid", return_value=77777), \
             patch("oracle.os.kill") as mock_kill, \
             patch("oracle.pid_is_running", return_value=True), \
             patch("oracle.time.sleep"), \
             patch("oracle.shutil.which", return_value="/usr/bin/wineserver"), \
             patch("oracle.subprocess.run") as mock_run:
            rc = oracle.cmd_stop()
            self.assertEqual(rc, 0)
            self.assertEqual(mock_kill.call_args_list[0][0], (77777, oracle.signal.SIGTERM))
            self.assertEqual(mock_kill.call_args_list[-1][0], (77777, oracle.signal.SIGKILL))
            mock_run.assert_called_once()
            self.assertFalse(self.pid_file.exists())

    def test_cmd_test_truncates_stale_launch_log_and_checks_configured_port_only(self):
        self.oracle_dir.mkdir(parents=True)
        self.ue3_log.write_text("WinSock: stale old crash from yesterday\n")
        server_exe = self.base / "ShippingPC-ChaosGame-Server.exe"
        server_exe.write_text("MZ")

        def fake_start(start_args):
            self.pid_file.write_text("1234")
            return 0

        def fake_port_bound(p):
            return p == 7777

        with patch.object(oracle, "ORACLE_DIR", self.oracle_dir), \
             patch.object(oracle, "PID_FILE", self.pid_file), \
             patch.object(oracle, "LOG_FILE", self.log_file), \
             patch.object(oracle, "UE3_LAUNCH_LOG", self.ue3_log), \
             patch("oracle.cmd_stop", return_value=0), \
             patch("oracle.cmd_start", side_effect=fake_start), \
             patch("oracle.resolve_binary_and_dir", return_value=(server_exe, self.base)), \
             patch("oracle.get_active_pid", return_value=1234), \
             patch("oracle.pid_is_running", side_effect=[True, False]), \
             patch("oracle.is_udp_port_bound", side_effect=fake_port_bound), \
             patch("oracle.time.sleep"):
            args = argparse.Namespace(map="SG_JaguarFalls_Rework_P", port=7000, multihome="127.0.0.1", timeout=5)
            rc = oracle.cmd_test(args)
            self.assertEqual(rc, 1)
            self.assertTrue((self.oracle_dir / "Launch.prev.log").is_file())
            self.assertIn("stale old crash", (self.oracle_dir / "Launch.prev.log").read_text())
            self.assertEqual(self.ue3_log.read_text(), "")

    def test_cmd_test_passes_when_configured_port_binds(self):
        self.oracle_dir.mkdir(parents=True)
        server_exe = self.base / "ShippingPC-ChaosGame-Server.exe"
        server_exe.write_text("MZ")

        def fake_start(start_args):
            self.ue3_log.write_text(
                "WinSock: I am\nAssembly Loaded Version: 8.1\nInitializing Game Engine\nBrowse: SG_JaguarFalls_Rework_P\n"
            )
            return 0

        with patch.object(oracle, "ORACLE_DIR", self.oracle_dir), \
             patch.object(oracle, "PID_FILE", self.pid_file), \
             patch.object(oracle, "LOG_FILE", self.log_file), \
             patch.object(oracle, "UE3_LAUNCH_LOG", self.ue3_log), \
             patch("oracle.cmd_stop", return_value=0), \
             patch("oracle.cmd_start", side_effect=fake_start), \
             patch("oracle.resolve_binary_and_dir", return_value=(server_exe, self.base)), \
             patch("oracle.get_active_pid", return_value=1234), \
             patch("oracle.pid_is_running", return_value=True), \
             patch("oracle.is_udp_port_bound", side_effect=[False, True]), \
             patch("oracle.time.sleep"):
            args = argparse.Namespace(map="SG_JaguarFalls_Rework_P", port=7000, multihome="127.0.0.1", timeout=5)
            rc = oracle.cmd_test(args)
            self.assertEqual(rc, 0)

    def test_cmd_start_and_client_custom_game_mode(self):
        bin_dir = self.base / "Binaries" / "Win64"
        bin_dir.mkdir(parents=True)
        server_exe = bin_dir / "ShippingPC-ChaosGame-Server.exe"
        server_exe.write_text("MZ")

        mock_proc = MagicMock(pid=6161)
        with patch.object(oracle, "ORACLE_DIR", self.oracle_dir), \
             patch.object(oracle, "WINE_PREFIX", self.wine_prefix), \
             patch.object(oracle, "PID_FILE", self.pid_file), \
             patch.object(oracle, "LOG_FILE", self.log_file), \
             patch.object(oracle, "STARTUP_WAIT_SECONDS", 0.5), \
             patch("oracle.resolve_binary_and_dir", return_value=(server_exe, bin_dir)), \
             patch("oracle.resolve_server_runner", return_value=("/usr/bin/wine", [], {})), \
             patch("oracle.pid_is_running", return_value=True), \
             patch("oracle.time.sleep"), \
             patch("oracle.subprocess.Popen", return_value=mock_proc) as mock_popen:
            args = argparse.Namespace(
                map="Shootingrange_P",
                game="TgGame.TgGame_Paladins_ShootingRange",
                port=7000,
                multihome="127.0.0.1",
                daemon=True,
            )
            rc = oracle.cmd_start(args)
            self.assertEqual(rc, 0)
            cmd_sent = mock_popen.call_args[0][0]
            self.assertEqual(
                cmd_sent[3],
                "Shootingrange_P?game=TgGame.TgGame_Paladins_ShootingRange?maxplayers=2",
            )

        fake_proton = self.base / "proton"
        with patch.object(oracle, "DIRTYROOM_ROOT", self.base), \
             patch("oracle_cmd.client.resolve_proton_bin", return_value=fake_proton), \
             patch("oracle.os.path.isfile", return_value=True), \
             patch("oracle.subprocess.Popen", return_value=mock_proc) as mock_client_popen:
            client_args = argparse.Namespace(
                host="127.0.0.1",
                port=7000,
                game="TgGame.TgGame_Paladins_ShootingRange",
                map="",
                state_dir=str(self.base),
            )
            rc = oracle.cmd_client(client_args)
            self.assertEqual(rc, 0)
            client_cmd = mock_client_popen.call_args[0][0]
            self.assertIn(
                "127.0.0.1:7000?game=TgGame.TgGame_Paladins_ShootingRange?name=Player",
                client_cmd,
            )
            self.assertNotIn("-log", client_cmd)
            self.assertIn("-dumpallmar", client_cmd)

    def test_preset_shootingrange_and_wait_and_capture_lifecycle(self):
        bin_dir = self.base / "Binaries" / "Win64"
        bin_dir.mkdir(parents=True)
        server_exe = bin_dir / "ShippingPC-ChaosGame-Server.exe"
        server_exe.write_text("MZ")
        cap_state = self.oracle_dir / "capture_state.json"
        pcaps_dir = self.base / "pcaps"
        cap_log = self.base / "logs" / "oracle_dumpcap.log"
        client_log = self.base / "ClientLaunch.log"
        server_log = self.base / "ServerLaunch.log"
        client_log.write_text("client launch log")
        server_log.write_text("server launch log")

        mock_proc = MagicMock(pid=7171)
        with patch.object(oracle, "ORACLE_DIR", self.oracle_dir), \
             patch.object(oracle, "WINE_PREFIX", self.wine_prefix), \
             patch.object(oracle, "PID_FILE", self.pid_file), \
             patch.object(oracle, "LOG_FILE", self.log_file), \
             patch.object(oracle, "STARTUP_WAIT_SECONDS", 0.5), \
             patch("oracle.resolve_binary_and_dir", return_value=(server_exe, bin_dir)), \
             patch("oracle.resolve_server_runner", return_value=("/usr/bin/wine", [], {})), \
             patch("oracle.pid_is_running", return_value=True), \
             patch("oracle.is_udp_port_bound", side_effect=[False, True]), \
             patch("oracle.time.sleep"), \
             patch("oracle.subprocess.Popen", return_value=mock_proc) as mock_popen:
            args = argparse.Namespace(preset="shootingrange", port=7000, multihome="127.0.0.1", daemon=True, wait=5)
            rc = oracle.cmd_start(args)
            self.assertEqual(rc, 0)
            cmd_sent = mock_popen.call_args[0][0]
            self.assertEqual(
                cmd_sent[3],
                "Shootingrange_P?game=TgGame.TgGame_Paladins_ShootingRange?maxplayers=2?Team=1?quickstart=1?numplay=1",
            )

        fake_proton = self.base / "proton"
        with patch.object(oracle, "DIRTYROOM_ROOT", self.base), \
             patch("oracle_cmd.client.resolve_proton_bin", return_value=fake_proton), \
             patch("oracle.os.path.isfile", return_value=True), \
             patch("oracle.subprocess.Popen", return_value=mock_proc) as mock_client_popen:
            client_args = argparse.Namespace(
                preset="shootingrange", host="127.0.0.1", port=7000, map="", state_dir=str(self.base)
            )
            rc = oracle.cmd_client(client_args)
            self.assertEqual(rc, 0)
            client_cmd = mock_client_popen.call_args[0][0]
            self.assertIn(
                "127.0.0.1:7000?game=TgGame.TgGame_Paladins_ShootingRange?name=Player?Team=1?quickstart=1?numplay=1",
                client_cmd,
            )

        cap_proc = MagicMock(pid=8282)
        with patch.object(oracle, "ORACLE_DIR", self.oracle_dir), \
             patch.object(oracle, "PCAPS_DIR", pcaps_dir), \
             patch.object(oracle, "CAPTURE_STATE_FILE", cap_state), \
             patch.object(oracle, "CAPTURE_LOG_FILE", cap_log), \
             patch.object(oracle, "UE3_LAUNCH_LOG", server_log), \
             patch("oracle.shutil.which", side_effect=lambda b: "/usr/bin/dumpcap" if b == "dumpcap" else None), \
             patch("oracle.get_launch_log_path", return_value=client_log), \
             patch("oracle.pid_is_running", return_value=True), \
             patch("oracle.time.sleep"), \
             patch("oracle.subprocess.Popen", return_value=cap_proc):
            rc = oracle.cmd_capture_start(argparse.Namespace(run_id="CAP-05_test", port=7000))
            self.assertEqual(rc, 0)
            self.assertTrue(cap_state.is_file())
            rc_status = oracle.cmd_capture_status(argparse.Namespace())
            self.assertEqual(rc_status, 0)

        pcap_file = pcaps_dir / "CAP-05_test.pcapng"
        pcap_file.write_bytes(b"\x00" * 512)
        with patch.object(oracle, "PCAPS_DIR", pcaps_dir), \
             patch.object(oracle, "CAPTURE_STATE_FILE", cap_state), \
             patch.object(oracle, "UE3_LAUNCH_LOG", server_log), \
             patch("oracle.shutil.which", return_value=None), \
             patch("oracle.get_launch_log_path", return_value=str(client_log)), \
             patch("oracle.pid_is_running", side_effect=[True, False, False]), \
             patch("oracle.os.kill") as mock_kill, \
             patch("oracle.time.sleep"):
            rc_stop = oracle.cmd_capture_stop(argparse.Namespace())
            self.assertEqual(rc_stop, 0)
            mock_kill.assert_called_once()
            self.assertFalse(cap_state.exists())
            self.assertTrue((pcaps_dir / "CAP-05_test_Launch.log").is_file())
            self.assertTrue((pcaps_dir / "CAP-05_test_Server_Launch.log").is_file())
            self.assertTrue((pcaps_dir / "SHA256SUMS.txt").is_file())


if __name__ == "__main__":
    unittest.main()
