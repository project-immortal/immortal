# SPDX-License-Identifier: Apache-2.0
# Copyright (c) 2026 Arafat Zahan (@kuasha420)
# Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
# Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

"""
Hermetic unit tests verifying environment, path, state-dir, and port-offset isolation
across lib/env.py, lib/common.py, oracle, capture, flight, game, and record.
"""

import json
import os
from pathlib import Path
import subprocess
import sys
from unittest.mock import MagicMock, patch

COMMANDS_DIR = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(COMMANDS_DIR))

import capture
import flight
import game
from lib import common, env
import oracle
import record


_CLEAN_ENV_KEYS = (
    "IMMORTAL_STATE_DIR",
    "IMMORTAL_DIRTYROOM",
    "IMMORTAL_PORT_OFFSET",
    "PALADINS_INSTALL_PATH",
    "IMMORTAL_UPK_DIR",
    "PALADINS_COMPAT_DATA",
    "STEAM_COMPAT_DATA_PATH",
    "STEAM_COMPAT_CLIENT_INSTALL_PATH",
    "PROTON_BIN",
)


def _clean_env(extra: dict[str, str] | None = None, home: Path | None = None) -> dict[str, str]:
    base = {k: v for k, v in os.environ.items() if k not in _CLEAN_ENV_KEYS}
    if home is not None:
        base["HOME"] = str(home)
    if extra:
        base.update(extra)
    return base


def test_resolve_dirtyroom_and_state_dir_precedence(tmp_path: Path) -> None:
    cli_dir = tmp_path / "cli_state"
    env_dir = tmp_path / "env_state"
    dirty_dir = tmp_path / "custom_dirtyroom"

    with patch.dict(os.environ, _clean_env({"IMMORTAL_STATE_DIR": str(env_dir), "IMMORTAL_DIRTYROOM": str(dirty_dir)}), clear=True):
        assert env.resolve_dirtyroom_root() == dirty_dir
        assert env.resolve_state_dir(cli_dir) == cli_dir
        assert env.resolve_state_dir() == env_dir

    with patch.dict(os.environ, _clean_env({"IMMORTAL_DIRTYROOM": str(dirty_dir)}), clear=True):
        assert env.resolve_state_dir() == dirty_dir / "state"

    with patch.dict(os.environ, _clean_env(), clear=True):
        assert env.resolve_dirtyroom_root(repo_root=tmp_path) == tmp_path / ".dirtyroom"
        assert env.resolve_state_dir(repo_root=tmp_path) == tmp_path / ".dirtyroom" / "state"


def test_resolve_ports_offset_and_validation() -> None:
    with patch.dict(os.environ, _clean_env(), clear=True):
        assert env.resolve_ports() == {"oracle": 7000, "game": 7777, "auth": 9000}

    with patch.dict(os.environ, _clean_env({"IMMORTAL_PORT_OFFSET": "150"}), clear=True):
        ports = env.resolve_ports()
        assert ports == {"oracle": 7150, "game": 7927, "auth": 9150}
        assert ports.oracle == 7150
        assert ports.game == 7927
        assert ports.auth == 9150
        assert env.resolve_ports(200) == {"oracle": 7200, "game": 7977, "auth": 9200}
        assert env.resolve_ports(0) == {"oracle": 7000, "game": 7777, "auth": 9000}

    with patch.dict(os.environ, _clean_env({"IMMORTAL_PORT_OFFSET": "invalid"}), clear=True):
        try:
            env.resolve_ports()
            raise AssertionError("Expected ValueError for non-integer IMMORTAL_PORT_OFFSET")
        except ValueError as exc:
            assert "IMMORTAL_PORT_OFFSET" in str(exc)

    try:
        env.resolve_ports(-1)
        raise AssertionError("Expected ValueError for negative offset")
    except ValueError:
        pass


def test_resolve_paladins_install_compat_and_proton_precedence(tmp_path: Path) -> None:
    fake_home = tmp_path / "home"
    steam_root = fake_home / ".local" / "share" / "Steam"
    (steam_root / "config").mkdir(parents=True)
    lib2 = tmp_path / "SteamLib2"
    lib2_paladins = lib2 / "steamapps" / "common" / "Paladins"
    lib2_compat = lib2 / "steamapps" / "compatdata" / "444090"
    lib2_paladins.mkdir(parents=True)
    lib2_compat.mkdir(parents=True)
    proton_ge = steam_root / "compatibilitytools.d" / "GE-Proton9-15" / "proton"
    proton_ge.parent.mkdir(parents=True)
    proton_ge.write_text("#!/bin/sh\n", encoding="utf-8")

    vdf_text = f'''"libraryfolders"
{{
    "0"
    {{
        "path" "{steam_root}"
    }}
    "1"
    {{
        "path" "{lib2}"
        "apps"
        {{
            "444090" "12345"
        }}
    }}
}}
'''
    (steam_root / "config" / "libraryfolders.vdf").write_text(vdf_text, encoding="utf-8")

    # 1. libraryfolders.vdf discovery + Proton discovery
    with patch.dict(os.environ, _clean_env(home=fake_home), clear=True):
        assert env.resolve_paladins_install() == lib2_paladins
        assert env.resolve_compat_data() == lib2_compat
        assert env.resolve_proton_bin() == proton_ge

    # 2. $IMMORTAL_UPK_DIR/../.. fallback & $STEAM_COMPAT_DATA_PATH
    upk_dir = tmp_path / "upk_install" / "ChaosGame" / "CookedPCConsole"
    custom_compat = tmp_path / "steam_compat"
    with patch.dict(
        os.environ,
        _clean_env({"IMMORTAL_UPK_DIR": str(upk_dir), "STEAM_COMPAT_DATA_PATH": str(custom_compat)}, home=fake_home),
        clear=True,
    ):
        assert env.resolve_paladins_install() == tmp_path / "upk_install"
        assert env.resolve_compat_data() == custom_compat

    # 3. Explicit $PALADINS_INSTALL_PATH, $PALADINS_COMPAT_DATA, $PROTON_BIN take top precedence
    explicit_install = tmp_path / "explicit_paladins"
    explicit_compat = tmp_path / "explicit_compat"
    explicit_proton = tmp_path / "explicit_proton"
    with patch.dict(
        os.environ,
        _clean_env(
            {
                "PALADINS_INSTALL_PATH": str(explicit_install),
                "IMMORTAL_UPK_DIR": str(upk_dir),
                "PALADINS_COMPAT_DATA": str(explicit_compat),
                "STEAM_COMPAT_DATA_PATH": str(custom_compat),
                "PROTON_BIN": str(explicit_proton),
            },
            home=fake_home,
        ),
        clear=True,
    ):
        assert env.resolve_paladins_install() == explicit_install
        assert env.resolve_compat_data() == explicit_compat
        assert env.resolve_proton_bin() == explicit_proton

    # 4. Default home Steam fallback when no library exists
    empty_home = tmp_path / "empty_home"
    with patch.dict(os.environ, _clean_env(home=empty_home), clear=True):
        assert env.resolve_paladins_install() == empty_home / ".local" / "share" / "Steam" / "steamapps" / "common" / "Paladins"
        assert env.resolve_compat_data() == empty_home / ".local" / "share" / "Steam" / "steamapps" / "compatdata" / "444090"
        assert env.resolve_proton_bin() is None


def test_oracle_state_dir_and_port_offset_isolation(tmp_path: Path) -> None:
    state_dir = tmp_path / "oracle_state"
    bin_dir = tmp_path / "Binaries" / "Win64"
    bin_dir.mkdir(parents=True)
    server_exe = bin_dir / "ShippingPC-ChaosGame-Server.exe"
    server_exe.write_text("MZ", encoding="utf-8")
    mock_proc = MagicMock(pid=4321)

    with patch.dict(os.environ, _clean_env(), clear=True), \
         patch("oracle.resolve_binary_and_dir", return_value=(server_exe, bin_dir)), \
         patch("oracle.resolve_server_runner", return_value=("/usr/bin/wine", [], {})), \
         patch("oracle.pid_is_running", return_value=True), \
         patch("oracle.time.sleep"), \
         patch("oracle.subprocess.Popen", return_value=mock_proc) as mock_popen:
        rc = oracle.main(["start", "--state-dir", str(state_dir), "--port-offset", "120"])

    assert rc == 0
    cmd_sent = mock_popen.call_args[0][0]
    assert "-port=7120" in cmd_sent
    assert (state_dir / "retail_server.pid").read_text(encoding="utf-8") == "4321"
    assert (state_dir / "retail_server.log").is_file()


def test_capture_and_recorder_state_dir_isolation(tmp_path: Path) -> None:
    state_dir = tmp_path / "cap_state"
    sdd_dir = tmp_path / "sdd"
    sdd_dir.mkdir(parents=True)
    (sdd_dir / "8.1.5839.0-PC-402.sdd.orig").write_text("RETAIL", encoding="utf-8")
    (sdd_dir / "8.1.5839.0-PC-402.sdd").write_text("EMULATOR", encoding="utf-8")

    with patch.dict(os.environ, _clean_env({"IMMORTAL_STATE_DIR": str(state_dir)}), clear=True), \
         patch("capture_cmd.workflow.kill_game_and_server"):
        rc = capture.main(["prep", "--sdd-dir", str(sdd_dir), "--no-rotate"])
    assert rc == 0
    ledger_path = state_dir / "capture_state.json"
    assert ledger_path.is_file()
    assert json.loads(ledger_path.read_text(encoding="utf-8"))["status"] == "prepped"

    rec_proc = MagicMock(pid=9876)
    with patch.dict(os.environ, _clean_env(), clear=True), \
         patch("lib.common.check_dependencies"), \
         patch("lib.common.subprocess.Popen", return_value=rec_proc):
        rc_rec = common.start_recording(state_dir=state_dir)
    assert rc_rec == 0
    rec_json = state_dir / "immortal_recorder.json"
    assert rec_json.is_file()
    rec_data = json.loads(rec_json.read_text(encoding="utf-8"))
    assert rec_data["pid"] == 9876
    assert str(state_dir / "recordings") in rec_data["output_file"]

    with patch.dict(os.environ, _clean_env({"IMMORTAL_STATE_DIR": str(state_dir)}), clear=True), \
         patch("record.pid_is_running", return_value=True):
        assert record.main(["status"]) == 0


def test_flight_and_game_port_offset_and_state_dir_wiring(tmp_path: Path) -> None:
    state_dir = tmp_path / "flight_iso"
    launch_log = tmp_path / "Launch.log"
    fake_server = tmp_path / "immortal-server"
    fake_server.write_text("ELF", encoding="utf-8")
    fake_proton = tmp_path / "proton"
    fake_proton.write_text("#!/bin/sh\n", encoding="utf-8")
    fake_install = tmp_path / "Paladins"
    (fake_install / "Binaries" / "Win64").mkdir(parents=True)
    (fake_install / "Binaries" / "Win64" / "ShippingPC-ChaosGame.exe").write_text("MZ", encoding="utf-8")

    # Verify flight launch_client honors auth port and state_dir
    client_proc = MagicMock(pid=3333)
    with patch.dict(
        os.environ,
        _clean_env(
            {
                "PALADINS_INSTALL_PATH": str(fake_install),
                "PROTON_BIN": str(fake_proton),
            }
        ),
        clear=True,
    ), patch("flight_cmd.runner.subprocess.Popen", return_value=client_proc) as mock_client_popen:
        flight.launch_client(auth_port=9250, state_dir=state_dir)
    client_cmd = mock_client_popen.call_args[0][0]
    assert "-hostx=127.0.0.1:9250" in client_cmd
    assert (state_dir / "logs" / "client.log").is_file()

    # Verify flight main passes --game-port/--auth-port, matches offset LoadMap, and logs to state_dir
    server_proc = MagicMock(pid=4444)
    server_proc.poll.return_value = None
    c_proc = MagicMock(pid=5555)
    c_proc.poll.return_value = None

    def fake_launch_client(auth_port=9000, state_dir=None):
        assert auth_port == 9250
        launch_log.write_text("LoadMap: 127.0.0.1:8027/Shootingrange_P\n", encoding="utf-8")
        return c_proc

    def fake_popen(cmd, **kwargs):
        (state_dir / "flight_server.log").write_text("NMT_MapLoaded 0x2A\n", encoding="utf-8")
        return server_proc

    argv = [
        "agyis flight",
        "--target",
        "range",
        "--no-record",
        "--manual",
        "--post-hold",
        "0",
        "--state-dir",
        str(state_dir),
        "--port-offset",
        "250",
        "--json",
    ]
    with patch.dict(os.environ, _clean_env(), clear=True), \
         patch.object(sys, "argv", argv), \
         patch.object(flight, "inspect_sdd_status", return_value={"current_mode": "immortal"}), \
         patch.object(flight, "kill_game_and_server"), \
         patch.object(flight, "ensure_immortal_server_built", return_value=str(fake_server)), \
         patch.object(flight, "get_launch_log_path", return_value=str(launch_log)), \
         patch.object(flight, "launch_client", side_effect=fake_launch_client), \
         patch.object(flight, "find_game_and_server_processes", return_value=[]), \
         patch.object(flight.subprocess, "Popen", side_effect=fake_popen) as mock_srv_popen, \
         patch.object(flight.time, "sleep"):
        rc = flight.main()

    assert rc == 0
    assert mock_srv_popen.call_args[0][0] == [str(fake_server), "--game-port", "8027", "--auth-port", "9250"]
    assert mock_srv_popen.call_args[1]["env"]["IMMORTAL_PORT_OFFSET"] == "250"
    assert (state_dir / "flight_server.log").is_file()
    assert list((state_dir / "recordings").glob("flight_summary_*.md"))

    # Verify game.py wires --state-dir and --port-offset
    game_state = tmp_path / "game_iso"
    fake_repo = tmp_path / "fake_repo"
    (fake_repo / "target" / "release").mkdir(parents=True)
    (fake_repo / "target" / "release" / "immortal-server").write_text("ELF", encoding="utf-8")
    with patch.dict(
        os.environ,
        _clean_env({"PALADINS_INSTALL_PATH": str(fake_install), "PROTON_BIN": str(fake_proton)}),
        clear=True,
    ), patch.object(game, "REPO_ROOT", fake_repo), \
         patch("game.find_game_and_server_processes", return_value=[]), \
         patch("game.time.sleep"), \
         patch("game.subprocess.Popen", return_value=MagicMock(pid=7777)) as mock_game_popen:
        rc_game = game.main(["start", "--state-dir", str(game_state), "--port-offset", "300"])

    assert rc_game == 0
    assert mock_game_popen.call_count == 2
    srv_call_cmd = mock_game_popen.call_args_list[0][0][0]
    cli_call_cmd = mock_game_popen.call_args_list[1][0][0]
    assert "--game-port" in srv_call_cmd and "8077" in srv_call_cmd
    assert "--auth-port" in srv_call_cmd and "9300" in srv_call_cmd
    assert "-hostx=127.0.0.1:9300" in cli_call_cmd
    assert (game_state / "logs" / "server.log").is_file()
    assert (game_state / "logs" / "client.log").is_file()


def test_oracle_test_state_dir_forwards_args_to_cmd_stop(tmp_path: Path) -> None:
    default_dirtyroom = tmp_path / "default_dirtyroom"
    default_pid_file = default_dirtyroom / "state" / "retail_server.pid"
    default_pid_file.parent.mkdir(parents=True)
    default_pid_file.write_text("99999", encoding="utf-8")

    state_dir = tmp_path / "isolated_oracle_test"
    state_dir.mkdir(parents=True)
    isolated_pid_file = state_dir / "retail_server.pid"
    isolated_pid_file.write_text("88881", encoding="utf-8")

    ue3_log = tmp_path / "Launch.log"
    server_exe = tmp_path / "ShippingPC-ChaosGame-Server.exe"
    server_exe.write_text("MZ", encoding="utf-8")

    alive_pids = {88881, 88882, 99999}
    killed_pids: list[int] = []
    wine_prefixes: list[str] = []

    def fake_kill(pid: int, _sig: int) -> None:
        killed_pids.append(pid)
        alive_pids.discard(pid)

    def fake_run(cmd, env=None, **_kwargs):
        if cmd[:2] == ["wineserver", "-k"]:
            wine_prefixes.append((env or {}).get("WINEPREFIX", ""))
        return subprocess.CompletedProcess(cmd, 0)

    def fake_start(start_args):
        assert start_args.state_dir == str(state_dir)
        isolated_pid_file.write_text("88882", encoding="utf-8")
        return 0

    with patch.dict(os.environ, _clean_env({"IMMORTAL_DIRTYROOM": str(default_dirtyroom)}), clear=True), \
         patch.object(oracle, "UE3_LAUNCH_LOG", ue3_log), \
         patch("oracle.resolve_binary_and_dir", return_value=(server_exe, tmp_path)), \
         patch("oracle.pid_is_running", side_effect=lambda pid: pid in alive_pids), \
         patch("oracle.is_udp_port_bound", side_effect=[False, True]), \
         patch("oracle.cmd_start", side_effect=fake_start), \
         patch("oracle_cmd.lifecycle.os.kill", side_effect=fake_kill), \
         patch("oracle_cmd.lifecycle.shutil.which", return_value="/usr/bin/wineserver"), \
         patch("oracle_cmd.lifecycle.subprocess.run", side_effect=fake_run), \
         patch("oracle_cmd.lifecycle.time.sleep"):
        rc = oracle.main(["test", "--state-dir", str(state_dir), "--timeout", "1"])

    assert rc == 0
    assert killed_pids == [88881, 88882]
    expected_prefix = str(state_dir / "oracle" / "prefix")
    assert wine_prefixes == [expected_prefix, expected_prefix]
    assert not isolated_pid_file.exists()
    assert default_pid_file.read_text(encoding="utf-8") == "99999"

    zero_arg_calls: list[str] = []
    with patch.dict(os.environ, _clean_env({"IMMORTAL_DIRTYROOM": str(default_dirtyroom)}), clear=True), \
         patch.object(oracle, "UE3_LAUNCH_LOG", ue3_log), \
         patch("oracle.cmd_stop", lambda: zero_arg_calls.append("stop") or 0), \
         patch("oracle.resolve_binary_and_dir", return_value=(server_exe, tmp_path)), \
         patch("oracle.get_active_pid", return_value=1234), \
         patch("oracle.pid_is_running", return_value=True), \
         patch("oracle.is_udp_port_bound", side_effect=[False, True]), \
         patch("oracle.cmd_start", return_value=0), \
         patch("oracle_cmd.lifecycle.time.sleep"):
        rc_zero_arg = oracle.main(["test", "--state-dir", str(state_dir), "--timeout", "1"])

    assert rc_zero_arg == 0
    assert zero_arg_calls == ["stop", "stop"]
