# SPDX-License-Identifier: Apache-2.0
# Copyright (c) 2026 Arafat Zahan (@kuasha420)
# Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
# Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

"""
Hermetic unit tests for scripts/dirtyroom/patch_server_binary.py.
"""

from pathlib import Path
import struct
import sys
import tempfile
import unittest

REPO_ROOT = Path(__file__).resolve().parent.parent.parent.parent
PATCHER_DIR = REPO_ROOT / "scripts" / "dirtyroom"
sys.path.insert(0, str(PATCHER_DIR))

import patch_server_binary as patcher


def _build_synthetic_pe(
    path: Path,
    dll_chars: int = 0x8160,
    hook_bytes: bytes = patcher.HOOK_ORIGINAL_BYTES,
    seekfree_bytes: bytes = patcher.SEEKFREE_ORIGINAL_BYTES,
    bw_throttle_bytes: bytes = patcher.BW_THROTTLE_ORIGINAL_BYTES,
    bw_log_bytes: bytes = patcher.BW_LOG_ORIGINAL_BYTES,
    login_row_bytes: bytes = patcher.LOGIN_ROW_HOOK_ORIGINAL_BYTES,
    player_id_bytes: bytes = patcher.PLAYER_ID_HOOK_ORIGINAL_BYTES,
    fallback_profile_bytes: bytes = patcher.FALLBACK_PROFILE_ORIGINAL_BYTES,
    conn_player_id_bytes: bytes = patcher.CONN_PLAYER_ID_ORIGINAL_BYTES,
    udp_marshal_gate_bytes: bytes = patcher.UDP_MARSHAL_GATE_ORIGINAL_BYTES,
    pri_uid_bytes: bytes = patcher.PRI_UID_HOOK_ORIGINAL_BYTES,
    sendmarshal_mcts_bytes: bytes = patcher.SENDMARSHAL_MCTS_ORIGINAL_BYTES,
    spawn_device_bytes: bytes = patcher.SPAWN_DEVICE_HOOK_ORIGINAL_BYTES,
    spawn_device_replicate_instigator_bytes: bytes = patcher.SPAWN_DEVICE_REPLICATE_INSTIGATOR_ORIGINAL_BYTES,
) -> None:
    """Writes a minimal valid PE64 sparse file with all hook sites and zeroed code caves."""
    total_size = patcher.MIN_BINARY_SIZE + 64
    pe_offset = 0x80
    dll_chars_offset = pe_offset + 24 + 70
    site_writes = (
        (0x854D82, b"\x48\x8b\x44\x24\x58"),
        (patcher.HOOK_OFFSET, hook_bytes),
        (patcher.SEEKFREE_OFFSET, seekfree_bytes),
        (patcher.BW_THROTTLE_OFFSET, bw_throttle_bytes),
        (patcher.BW_LOG_OFFSET, bw_log_bytes),
        (patcher.LOGIN_ROW_HOOK_OFFSET, login_row_bytes),
        (patcher.PLAYER_ID_HOOK_OFFSET, player_id_bytes),
        (patcher.FALLBACK_PROFILE_OFFSET, fallback_profile_bytes),
        (patcher.CONN_PLAYER_ID_OFFSET, conn_player_id_bytes),
        (patcher.UDP_MARSHAL_GATE_OFFSET, udp_marshal_gate_bytes),
        (patcher.PRI_UID_HOOK_OFFSET, pri_uid_bytes),
        (patcher.SENDMARSHAL_MCTS_OFFSET, sendmarshal_mcts_bytes),
        (patcher.SPAWN_DEVICE_HOOK_OFFSET, spawn_device_bytes),
        (patcher.SPAWN_DEVICE_REPLICATE_INSTIGATOR_OFFSET, spawn_device_replicate_instigator_bytes),
    )
    with open(path, "wb") as f:
        f.truncate(total_size)
        f.seek(0)
        f.write(b"MZ")
        f.seek(0x3C)
        f.write(struct.pack("<I", pe_offset))
        f.seek(pe_offset)
        f.write(b"PE\x00\x00")
        f.seek(dll_chars_offset)
        f.write(struct.pack("<H", dll_chars))
        for off, data in site_writes:
            f.seek(off)
            f.write(data)


class TestPatchServerBinary(unittest.TestCase):
    """Hermetic unit tests for scripts/dirtyroom/patch_server_binary.py."""

    def setUp(self):
        self.temp_dir = tempfile.TemporaryDirectory()
        self.base = Path(self.temp_dir.name)

    def tearDown(self):
        self.temp_dir.cleanup()

    def test_patch_and_verify_synthetic_pe(self):
        src = self.base / "ShippingPC-ChaosGame.exe"
        dst = self.base / "ShippingPC-ChaosGame-Server.exe"
        _build_synthetic_pe(src, dll_chars=0x8160, hook_bytes=patcher.HOOK_ORIGINAL_BYTES)

        rc = patcher.patch_binary(src, dst, force=True)
        self.assertEqual(rc, 0)
        self.assertTrue(patcher.verify_patch(dst))
        self.assertEqual(patcher.get_dll_characteristics(dst) & patcher.DYNAMIC_BASE_FLAG, 0)
        self.assertEqual(patcher.CONN_PLAYER_ID_OFFSET, 0xDAA83A)
        self.assertEqual(patcher.CONN_PLAYER_ID_CAVE_OFFSET, 0x2462980)
        self.assertEqual(patcher.PRI_UID_HOOK_OFFSET, 0x10C8B48)
        self.assertEqual(patcher.PRI_UID_CAVE_OFFSET, 0x2462990)
        self.assertEqual(patcher.SPAWN_DEVICE_REPLICATE_INSTIGATOR_OFFSET, 0xEA987F)
        self.assertTrue(all(site.offset != 0x854D82 for site in patcher.PATCH_SITES))
        self.assertEqual(len(patcher.CAVE_PAYLOAD), 37)
        self.assertEqual(len(patcher.OFFLINE_ROW_CAVE_PAYLOAD), 107)
        self.assertEqual(len(patcher.SPAWN_DEVICE_CAVE_PAYLOAD), 27)
        self.assertEqual(len(patcher.CONN_PLAYER_ID_CAVE_PAYLOAD), 12)
        self.assertEqual(len(patcher.PRI_UID_CAVE_PAYLOAD), 32)
        sites = sorted(patcher.PATCH_SITES, key=lambda s: s.offset)
        for idx in range(len(sites) - 1):
            self.assertLessEqual(sites[idx].offset + len(sites[idx].patched), sites[idx + 1].offset)
        caves = sorted(patcher.CODE_CAVES, key=lambda c: c.offset)
        for idx in range(len(caves) - 1):
            self.assertLessEqual(caves[idx].offset + len(caves[idx].payload), caves[idx + 1].offset)
        self.assertLessEqual(caves[-1].offset + len(caves[-1].payload), 0x2463000)

        with open(dst, "rb") as f:
            for site in patcher.PATCH_SITES:
                f.seek(site.offset)
                self.assertEqual(f.read(len(site.patched)), site.patched, site.label)
            for cave in patcher.CODE_CAVES:
                f.seek(cave.offset)
                self.assertEqual(f.read(len(cave.payload)), cave.payload, cave.label)
            f.seek(0x854D82)
            self.assertEqual(f.read(5), b"\x48\x8b\x44\x24\x58")
            f.seek(0x2462940)
            self.assertEqual(f.read(21), b"\x00" * 21)

        self.assertEqual(patcher.get_dll_characteristics(src) & patcher.DYNAMIC_BASE_FLAG, patcher.DYNAMIC_BASE_FLAG)
        self.assertFalse(patcher.verify_patch(src))

    def test_verify_patch_fails_if_dynamic_base_still_set(self):
        dst = self.base / "bad_aslr.exe"
        _build_synthetic_pe(
            dst,
            dll_chars=0x8160,
            hook_bytes=patcher.HOOK_PATCHED_BYTES,
            seekfree_bytes=patcher.SEEKFREE_PATCHED_BYTES,
            bw_throttle_bytes=patcher.BW_THROTTLE_PATCHED_BYTES,
            bw_log_bytes=patcher.BW_LOG_PATCHED_BYTES,
            login_row_bytes=patcher.LOGIN_ROW_HOOK_PATCHED_BYTES,
            player_id_bytes=patcher.PLAYER_ID_HOOK_PATCHED_BYTES,
            fallback_profile_bytes=patcher.FALLBACK_PROFILE_PATCHED_BYTES,
            conn_player_id_bytes=patcher.CONN_PLAYER_ID_PATCHED_BYTES,
            udp_marshal_gate_bytes=patcher.UDP_MARSHAL_GATE_PATCHED_BYTES,
            pri_uid_bytes=patcher.PRI_UID_HOOK_PATCHED_BYTES,
            sendmarshal_mcts_bytes=patcher.SENDMARSHAL_MCTS_PATCHED_BYTES,
            spawn_device_bytes=patcher.SPAWN_DEVICE_HOOK_PATCHED_BYTES,
            spawn_device_replicate_instigator_bytes=patcher.SPAWN_DEVICE_REPLICATE_INSTIGATOR_PATCHED_BYTES,
        )
        with open(dst, "r+b") as f:
            for cave in patcher.CODE_CAVES:
                f.seek(cave.offset)
                f.write(cave.payload)
        self.assertFalse(patcher.verify_patch(dst))
        self.assertTrue(patcher.clear_aslr_flag(dst))
        self.assertTrue(patcher.verify_patch(dst))

    def test_patch_fails_if_source_already_patched(self):
        src = self.base / "already_patched.exe"
        dst = self.base / "out.exe"
        _build_synthetic_pe(src, dll_chars=0x8120, hook_bytes=patcher.HOOK_PATCHED_BYTES)
        rc = patcher.patch_binary(src, dst, force=True)
        self.assertEqual(rc, 1)
        self.assertFalse(dst.exists())

    def test_patch_fails_if_cave_not_null_padding(self):
        src = self.base / "dirty_cave.exe"
        dst = self.base / "out.exe"
        _build_synthetic_pe(src, dll_chars=0x8160, hook_bytes=patcher.HOOK_ORIGINAL_BYTES)
        with open(src, "r+b") as f:
            f.seek(patcher.CAVE_OFFSET)
            f.write(b"\x90" * 4)
        rc = patcher.patch_binary(src, dst, force=True)
        self.assertEqual(rc, 1)

    def test_patch_fails_if_offline_cave_not_null_padding_or_login_hook_mismatch(self):
        src = self.base / "dirty_offline_cave.exe"
        dst = self.base / "out.exe"
        _build_synthetic_pe(src, dll_chars=0x8160)
        with open(src, "r+b") as f:
            f.seek(patcher.PRI_UID_CAVE_OFFSET)
            f.write(b"\x90" * 4)
        self.assertEqual(patcher.patch_binary(src, dst, force=True), 1)
        self.assertFalse(dst.exists())

        src_conn_cave = self.base / "dirty_conn_cave.exe"
        _build_synthetic_pe(src_conn_cave, dll_chars=0x8160)
        with open(src_conn_cave, "r+b") as f:
            f.seek(patcher.CONN_PLAYER_ID_CAVE_OFFSET)
            f.write(b"\x90" * 4)
        self.assertEqual(patcher.patch_binary(src_conn_cave, dst, force=True), 1)
        self.assertFalse(dst.exists())

        src2 = self.base / "bad_login_hook.exe"
        _build_synthetic_pe(src2, dll_chars=0x8160, sendmarshal_mcts_bytes=b"\x00" * len(patcher.SENDMARSHAL_MCTS_ORIGINAL_BYTES))
        self.assertEqual(patcher.patch_binary(src2, dst, force=True), 1)
        self.assertFalse(dst.exists())

        src3 = self.base / "bad_rep_instigator.exe"
        _build_synthetic_pe(
            src3,
            dll_chars=0x8160,
            spawn_device_replicate_instigator_bytes=b"\x00" * len(patcher.SPAWN_DEVICE_REPLICATE_INSTIGATOR_ORIGINAL_BYTES),
        )
        self.assertEqual(patcher.patch_binary(src3, dst, force=True), 1)
        self.assertFalse(dst.exists())

    def test_prepare_isolated_runtime_symlinks_without_copying_client(self):
        steam_root = self.base / "Steam" / "Paladins"
        win64 = steam_root / "Binaries" / "Win64"
        win64.mkdir(parents=True)
        (steam_root / "ChaosGame").mkdir()
        (steam_root / "Engine").mkdir()
        (win64 / "MctsInterface.dll").write_text("dll")
        src = win64 / "ShippingPC-ChaosGame.exe"
        _build_synthetic_pe(src)

        runtime_win64 = self.base / "oracle" / "runtime" / "Binaries" / "Win64"
        dst = runtime_win64 / "ShippingPC-ChaosGame-Server.exe"
        rc = patcher.patch_binary(src, dst, force=True)
        self.assertEqual(rc, 0)
        self.assertTrue((self.base / "oracle" / "runtime" / "ChaosGame").is_symlink())
        self.assertTrue((runtime_win64 / "MctsInterface.dll").is_symlink())
        self.assertFalse((runtime_win64 / "ShippingPC-ChaosGame.exe").exists())


if __name__ == "__main__":
    unittest.main()
