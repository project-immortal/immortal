#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0
# Copyright (c) 2026 Arafat Zahan (@kuasha420)
# Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
# Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

"""
scripts/dirtyroom/patch_server_binary.py
ADOPT-09: Dedicated Server Binary Patcher (Assembly Loader & Offline Runtime).

Patches an isolated copy of ShippingPC-ChaosGame.exe to create
ShippingPC-ChaosGame-Server.exe inside a quarantined runtime directory
(.dirtyroom/oracle/runtime/Binaries/Win64/) so Steam's Binaries/Win64/
remains untouched.

Ground Truth Problem (Hi-Rez Bug):
  In Paladins UE3 64-bit, FEngineLoop::PreInit (FUN_140d18380) runs
  Engine.ServerCommandlet synchronously at 0x140d1ac13 and never returns to
  GuardedMain to run FEngineLoop::Init (0x140d16a30), where
  CTgAssemblyManager::LoadFile (VA 0x140ee2600) is normally invoked.
  As a result, ChaosGame/CookedPCConsole/assembly.dat is never mounted, causing
  LoadMap to fail immediately with:
    Critical error: Bad name index 2101657905/7555

Surgical Binary Patches (ImageBase 0x140000000, .text raw offset == VA - 0x140000000):
  1. SeekFree guard: VA 0x140d19c23 (File offset 0xD19C23, 7B, FEngineLoop::PreInit)
     Original: mov dword ptr [rip+0x2b4c5fa], r14d (44 89 35 fa c5 b4 02 -> GUseSeekFreeLoading = 0)
     Patched:  7x nop (90 90 90 90 90 90 90) so -seekfreeloadingpcconsole holds.
  2. Hook site: VA 0x140d1a9df (File offset 0xD1A9DF, 5B, FEngineLoop::PreInit)
     Original: call 0x14055bf30 (e8 4c 15 84 ff -> UGameEngine::StaticClass)
     Patched:  call 0x1424628a0 (e8 bc 7e 74 01) into 37B Cave at VA 0x1424628a0
     (File offset 0x24628A0): sets GRHIShaderPlatform (0x143991d9c) = 3, invokes
     CTgAssemblyManager::LoadFile(0x143d5b5f8, 1), and tail-calls UGameEngine::StaticClass.
  3. Bandwidth throttle & log suppression (FUN_140b24000):
     - VA 0x140b2401c (File offset 0xB2401C, 2B): jl 0x140b2405a -> jmp 0x140b2405a
     - VA 0x140b2406a (File offset 0xB2406A, 2B): jl 0x140b24096 -> jmp 0x140b24096
  4. Login row hook: VA 0x140d84687 (File offset 0xD84687, 7B, FUN_140d84610)
     Original: jne 0x140d84699; call 0x140d1ee20
     Patched:  nop; nop; call 0x1424628d0 into 107B Offline-row cave at VA 0x1424628d0
     (File offset 0x24628D0): populates static CMarshalRow 0x143d5abc8 with
     TASK_FORCE=1, NET_ACCESS_FLAGS=3, PLAYER_NAME=1001, PROFILE_ID=0x817 (Fernando).
  5. PlayerId hook: VA 0x1410c872d (File offset 0x10C872D, 7B, FUN_1410c8670)
     Assigns non-zero PlayerId = 1001 (mov ebx, 1001; jmp 0x1410c8741) when NetMode != 0.
  6. Fallback profile: VA 0x1410c66d2 (File offset 0x10C66D2, 8B, FUN_1410c6440)
     Changes built-in offline fallback ProfileId [rsp+0x74] from 0x82c to 0x817 (Fernando).
  7. Conn PlayerId hook: VA 0x140daa83a (File offset 0xDAA83A, 7B, active NMT_Login
     handler 0x140daa410, post sete r12b; dead switch branch 0x140854d82 left unmodified)
     Original: mov qword ptr [rdi+0x110], rax (48 89 87 10 01 00 00)
     Patched:  call 0x142462980; nop; nop (e8 41 81 6b 01 90 90) into 12B Conn PlayerId cave
     at VA 0x142462980 (File offset 0x2462980): mov qword ptr [rdi+0x110], 0x3e9; ret.
  8. UDP Marshal gate & SendMarshal MCTS bypass (UPComNetConnection::SendMarshal):
     - VA 0x140d5137e (File offset 0xD5137E, 6B): je 0x140d514b9 -> 6x nop
     - VA 0x140d51387 (File offset 0xD51387, 5B): jmp 0x140d513de (skip MCTS short-circuit)
  9. PRI UniqueId & ProfileId hook: VA 0x1410c8b48 (File offset 0x10C8B48, 13B, ATgGame::Login)
     Original: mov eax, [rsi+0x87c]; mov [r14+0x480], eax
     Patched:  call 0x142462990; 8x nop (e8 43 9e 39 01 + 8x 90) into 32B PRI UniqueId cave
     at VA 0x142462990 (File offset 0x2462990): sets PRI.r_nPlayerId ([r14+0x480]),
     PRI.UniqueId ([r14+0x304]), and PRI.r_nProfileId ([r14+0x1018] = 0x817).
  10. SpawnDevice Instigator hook: VA 0x140ea9791 (File offset 0xEA9791, 10B,
      ATgInventoryManager::SpawnDevice)
      Patched: call 0x142462960; 5x nop into 27B SpawnDevice Instigator cave at
      VA 0x142462960 (File offset 0x2462960): resolves Cast<APawn>(r14) into
      UWorld::SpawnActor Instigator ([rsp+0x48]) while keeping Owner=0 ([rsp+0x40]).
  11. SpawnDevice bReplicateInstigator: VA 0x140ea987f (File offset 0xEA987F, 10B,
      ATgInventoryManager::SpawnDevice)
      Original: or dword ptr [rdi+0xe4], 0x200000 (bNetDirty)
      Patched:  or dword ptr [rdi+0xe4], 0xa00000 (bNetDirty | bReplicateInstigator).
  12. Clear IMAGE_DLLCHARACTERISTICS_DYNAMIC_BASE (0x0040) so RIP/0x140... image
      base remains pinned at 0x140000000 under Wine.
"""

import argparse
import hashlib
import os
from pathlib import Path
import shutil
import stat
import struct
import sys
from typing import NamedTuple

REPO_ROOT = Path(__file__).resolve().parent.parent.parent


def _resolve_dirtyroom_root() -> Path:
    env_dir = os.environ.get("IMMORTAL_DIRTYROOM")
    if env_dir:
        return Path(env_dir)
    repo_dirty = REPO_ROOT / ".dirtyroom"
    if repo_dirty.exists():
        return repo_dirty.resolve()
    return repo_dirty


DIRTYROOM_ROOT = _resolve_dirtyroom_root()
DIRTYROOM_BIN = DIRTYROOM_ROOT / "binaries"
ORACLE_RUNTIME_DIR = DIRTYROOM_ROOT / "oracle" / "runtime"
STEAM_PALADINS_ROOT = Path(
    os.environ.get("PALADINS_INSTALL_PATH")
    or (Path.home() / ".steam" / "steam" / "steamapps" / "common" / "Paladins")
)
FALLBACK_STEAM_SRC = STEAM_PALADINS_ROOT / "Binaries" / "Win64" / "ShippingPC-ChaosGame.exe"
DEFAULT_SRC = DIRTYROOM_BIN / "ShippingPC-ChaosGame.exe"
DEFAULT_DST = ORACLE_RUNTIME_DIR / "Binaries" / "Win64" / "ShippingPC-ChaosGame-Server.exe"

# Verified offsets and payloads (ImageBase 0x140000000, .text raw diff 0x140000000)
HOOK_OFFSET = 0xD1A9DF
HOOK_VA = 0x140D1A9DF
HOOK_ORIGINAL_BYTES = b"\xe8\x4c\x15\x84\xff"  # call 0x14055bf30 (UGameEngine::StaticClass)
HOOK_PATCHED_BYTES = b"\xe8\xbc\x7e\x74\x01"   # call 0x1424628a0

# PreInit forces GUseSeekFreeLoading (DAT_143866224) to 0 for commandlet/server mode,
# skipping seek-free startup packages and crashing LoadMap on cooked maps (Bad name index).
SEEKFREE_OFFSET = 0xD19C23
SEEKFREE_VA = 0x140D19C23
SEEKFREE_ORIGINAL_BYTES = b"\x44\x89\x35\xfa\xc5\xb4\x02"  # mov dword ptr [0x143866224], r14d
SEEKFREE_PATCHED_BYTES = b"\x90" * 7                       # 7x nop (preserve -seekfreeloadingpcconsole)

CAVE_OFFSET = 0x24628A0
CAVE_VA = 0x1424628A0
DYNAMIC_BASE_FLAG = 0x0040

# UMarshalChannel bandwidth throttle & "Running Hot. Setting Bandwidth to %d" log spam suppression
# (inside FUN_140b24000): bypasses per-tick bandwidth halving and removes disk-thrashing log spam.
BW_THROTTLE_OFFSET = 0xB2401C
BW_THROTTLE_VA = 0x140B2401C
BW_THROTTLE_ORIGINAL_BYTES = b"\x7c\x3c"  # jl 0x140b2405a
BW_THROTTLE_PATCHED_BYTES = b"\xeb\x3c"   # jmp 0x140b2405a

BW_LOG_OFFSET = 0xB2406A
BW_LOG_VA = 0x140B2406A
BW_LOG_ORIGINAL_BYTES = b"\x7c\x2a"       # jl 0x140b24096
BW_LOG_PATCHED_BYTES = b"\xeb\x2a"        # jmp 0x140b24096

# Dedicated-server offline-spawn patches:
# 1. FUN_140d84610: bypass NetMode == 0 gate and populate static offline CMarshalRow (0x143d5abc8)
LOGIN_ROW_HOOK_OFFSET = 0xD84687
LOGIN_ROW_HOOK_VA = 0x140D84687
LOGIN_ROW_HOOK_ORIGINAL_BYTES = b"\x75\x10\xe8\x92\xa7\xf9\xff"  # jne 0x140d84699; call 0x140d1ee20
LOGIN_ROW_HOOK_PATCHED_BYTES = b"\x90\x90\xe8\x42\xe2\x6d\x01"   # nop; nop; call 0x1424628d0

# 2. 107-byte code cave at 0x1424628d0 (inside .text null padding after CAVE_PAYLOAD):
#    Populates 0x143d5abc8 once with TASK_FORCE=1, NET_ACCESS_FLAGS=3, PLAYER_NAME="1001",
#    and PROFILE_ID=0x817 (2071 Fernando) so GetProfile(0x817) resolves Fernando's pawn, skins,
#    default deck, and abilities instead of taking empty CMarshalRow key 0x357 = 0.
OFFLINE_ROW_CAVE_OFFSET = 0x24628D0
OFFLINE_ROW_CAVE_VA = 0x1424628D0
OFFLINE_ROW_CAVE_PAYLOAD = bytes([
    0x53,                                                        # 0x00: push rbx (16B stack align)
    0x48, 0x83, 0xEC, 0x20,                                      # 0x01: sub rsp, 0x20
    0x48, 0x8D, 0x1D, 0xEC, 0x82, 0x8F, 0x01,                    # 0x05: lea rbx, [rip+0x18f82ec] -> 0x143d5abc8
    0x83, 0x7B, 0x08, 0x00,                                      # 0x0c: cmp dword ptr [rbx+0x8], 0
    0x75, 0x4C,                                                  # 0x10: jne 0x14246292e (already populated)
    0x48, 0x89, 0xD9,                                            # 0x12: mov rcx, rbx
    0xBA, 0x44, 0x04, 0x00, 0x00,                                # 0x15: mov edx, 0x444 (TASK_FORCE)
    0x41, 0xB8, 0x01, 0x00, 0x00, 0x00,                          # 0x1a: mov r8d, 1
    0xE8, 0xBB, 0xAB, 0xBB, 0xFD,                                # 0x20: call 0x14001d4b0 (CMarshalRow::SetInt32)
    0x48, 0x89, 0xD9,                                            # 0x25: mov rcx, rbx
    0xBA, 0xFB, 0x02, 0x00, 0x00,                                # 0x28: mov edx, 0x2fb (NET_ACCESS_FLAGS)
    0x41, 0xB8, 0x03, 0x00, 0x00, 0x00,                          # 0x2d: mov r8d, 3
    0xE8, 0x68, 0xAC, 0xBB, 0xFD,                                # 0x33: call 0x14001d570 (CMarshalRow::SetUInt64)
    0x48, 0x89, 0xD9,                                            # 0x38: mov rcx, rbx
    0xBA, 0x3E, 0x03, 0x00, 0x00,                                # 0x3b: mov edx, 0x33e (PLAYER_NAME)
    0x41, 0xB8, 0xE9, 0x03, 0x00, 0x00,                          # 0x40: mov r8d, 1001 ("1001")
    0xE8, 0x55, 0xAC, 0xBB, 0xFD,                                # 0x46: call 0x14001d570 (CMarshalRow::SetUInt64)
    0x48, 0x89, 0xD9,                                            # 0x4b: mov rcx, rbx
    0xBA, 0x57, 0x03, 0x00, 0x00,                                # 0x4e: mov edx, 0x357 (PROFILE_ID)
    0x41, 0xB8, 0x17, 0x08, 0x00, 0x00,                          # 0x53: mov r8d, 0x817 (2071 Fernando)
    0xE8, 0x82, 0xAB, 0xBB, 0xFD,                                # 0x59: call 0x14001d4b0 (CMarshalRow::SetInt32)
    0x48, 0x8D, 0x83, 0x38, 0xFE, 0xFF, 0xFF,                    # 0x5e: lea rax, [rbx-0x1c8] -> 0x143d5aa00
    0x48, 0x83, 0xC4, 0x20,                                      # 0x65: add rsp, 0x20
    0x5B,                                                        # 0x69: pop rbx
    0xC3,                                                        # 0x6a: ret
])

# 3. FUN_1410c8670: assign non-zero PlayerId = 1001 when NetMode != 0
PLAYER_ID_HOOK_OFFSET = 0x10C872D
PLAYER_ID_HOOK_VA = 0x1410C872D
PLAYER_ID_HOOK_ORIGINAL_BYTES = b"\x75\x12\x48\x8b\x05\x1a\xa9"
PLAYER_ID_HOOK_PATCHED_BYTES = b"\xbb\xe9\x03\x00\x00\xeb\x0d"   # mov ebx, 1001; jmp 0x1410c8741

# 4. FUN_1410c6440: set built-in offline fallback ProfileId to 0x817 (2071 Fernando)
FALLBACK_PROFILE_OFFSET = 0x10C66D2
FALLBACK_PROFILE_VA = 0x1410C66D2
FALLBACK_PROFILE_ORIGINAL_BYTES = b"\xc7\x44\x24\x74\x2c\x08\x00\x00"  # mov dword ptr [rsp+0x74], 0x82c
FALLBACK_PROFILE_PATCHED_BYTES = b"\xc7\x44\x24\x74\x17\x08\x00\x00"   # mov dword ptr [rsp+0x74], 0x817

# 5. Active NMT_Login handler (0x140daa410 at 0x140daa83a -> 0x142462980, post sete r12b):
#    set Conn->PlayerId ([rdi+0x110]) = 0x3e9 (1001) so SpawnPlayActor preserves
#    PRI->UniqueId = 1001 and UPComNetDriver::SendMarshalToPlayer matches player_id 1001
#    to trigger UDP Marshal inventory delivery over Ch 0 (0x27).
#    (Replaces unreachable vanilla switch branch 0x140854d82.)
CONN_PLAYER_ID_OFFSET = 0xDAA83A
CONN_PLAYER_ID_VA = 0x140DAA83A
CONN_PLAYER_ID_ORIGINAL_BYTES = bytes.fromhex("48 89 87 10 01 00 00")  # mov qword ptr [rdi+0x110], rax
CONN_PLAYER_ID_PATCHED_BYTES = bytes.fromhex("e8 41 81 6b 01 90 90")   # call 0x142462980; nop; nop

CONN_PLAYER_ID_CAVE_OFFSET = 0x2462980
CONN_PLAYER_ID_CAVE_VA = 0x142462980
CONN_PLAYER_ID_CAVE_PAYLOAD = bytes.fromhex(
    "48 c7 87 10 01 00 00 e9 03 00 00"  # mov qword ptr [rdi+0x110], 0x3e9
    "c3"                                # ret
)

# 6. UPComNetConnection::SendMarshal: bypass PC+0x784 bit 0x10 gate so offline
#    dedicated server always falls back to Ch 0 (0x27) UDP Marshal delivery.
UDP_MARSHAL_GATE_OFFSET = 0xD5137E
UDP_MARSHAL_GATE_VA = 0x140D5137E
UDP_MARSHAL_GATE_ORIGINAL_BYTES = b"\x0f\x84\x35\x01\x00\x00"  # je 0x140d514b9
UDP_MARSHAL_GATE_PATCHED_BYTES = b"\x90" * 6                   # 6x nop

# 7. ATgGame::Login (0x1410c8b48 -> 0x142462990): write PRI.r_nPlayerId ([r14+0x480]),
#    PRI.UniqueId ([r14+0x304]) = 1001, and PRI.r_nProfileId ([r14+0x1018]) = 0x817
#    while r14 (CachedPRI) is unconditionally non-null.
PRI_UID_HOOK_OFFSET = 0x10C8B48
PRI_UID_HOOK_VA = 0x1410C8B48
PRI_UID_HOOK_ORIGINAL_BYTES = bytes.fromhex("8b 86 7c 08 00 00 41 89 86 80 04 00 00")
PRI_UID_HOOK_PATCHED_BYTES = bytes.fromhex("e8 43 9e 39 01 90 90 90 90 90 90 90 90")

PRI_UID_CAVE_OFFSET = 0x2462990
PRI_UID_CAVE_VA = 0x142462990
PRI_UID_CAVE_PAYLOAD = bytes.fromhex(
    "8b 86 7c 08 00 00"                 # mov eax, dword ptr [rsi+0x87c]
    "41 89 86 80 04 00 00"              # mov dword ptr [r14+0x480], eax
    "49 89 86 04 03 00 00"              # mov qword ptr [r14+0x304], rax
    "41 c7 86 18 10 00 00 17 08 00 00"  # mov dword ptr [r14+0x1018], 0x817
    "c3"                                # ret
)

# 8. UPComNetConnection::SendMarshal (0x140d51387): skip MCTS transport checks ([0x144443050]/
#    [0x144443058]) that otherwise short-circuit return 1 before UDP Marshal fallback/0x27 enqueue.
SENDMARSHAL_MCTS_OFFSET = 0xD51387
SENDMARSHAL_MCTS_VA = 0x140D51387
SENDMARSHAL_MCTS_ORIGINAL_BYTES = bytes.fromhex("488b0dc21c")
SENDMARSHAL_MCTS_PATCHED_BYTES = bytes.fromhex("e952000000")  # jmp 0x140d513de

# 9. ATgInventoryManager::SpawnDevice (0x140ea9791 -> 0x142462960): resolve Cast<APawn>(r14)
#    into UWorld::SpawnActor Instigator ([rsp+0x48]) while keeping Owner=0 ([rsp+0x40]).
SPAWN_DEVICE_HOOK_OFFSET = 0xEA9791
SPAWN_DEVICE_HOOK_VA = 0x140EA9791
SPAWN_DEVICE_HOOK_ORIGINAL_BYTES = bytes.fromhex("4c896424484c89642440")
SPAWN_DEVICE_HOOK_PATCHED_BYTES = bytes.fromhex("e8ca915b019090909090")

SPAWN_DEVICE_CAVE_OFFSET = 0x2462960
SPAWN_DEVICE_CAVE_VA = 0x142462960
SPAWN_DEVICE_CAVE_PAYLOAD = bytes.fromhex(
    "4883ec28"          # sub rsp, 0x28
    "4c89642470"        # mov qword ptr [rsp+0x70], r12 (Owner = 0)
    "4c89f1"            # mov rcx, r14
    "e8df59dffd"        # call 0x140258350 (Cast<APawn>)
    "4889442478"        # mov qword ptr [rsp+0x78], rax (Instigator)
    "4883c428"          # add rsp, 0x28
    "c3"                # ret
)

# 10. ATgInventoryManager::SpawnDevice (0x140ea987f): set bReplicateInstigator (0x800000)
#     alongside bNetDirty (0x200000) so AActor::GetOptimizedRepList replicates Device->Instigator.
SPAWN_DEVICE_REPLICATE_INSTIGATOR_OFFSET = 0xEA987F
SPAWN_DEVICE_REPLICATE_INSTIGATOR_VA = 0x140EA987F
SPAWN_DEVICE_REPLICATE_INSTIGATOR_ORIGINAL_BYTES = bytes.fromhex("81 8f e4 00 00 00 00 00 20 00")  # or dword ptr [rdi+0xe4], 0x200000
SPAWN_DEVICE_REPLICATE_INSTIGATOR_PATCHED_BYTES = bytes.fromhex("81 8f e4 00 00 00 00 00 a0 00")   # or dword ptr [rdi+0xe4], 0xa00000

# 37-byte authentic assembly loader + shader cache skip code cave:
# Sets GRHIShaderPlatform (0x143991d9c) = 3 (unused platform <= 10) so cooked maps
# cleanly seek past SM3/SM5 shader caches under NullRHI, calls CTgAssemblyManager::LoadFile(0x143d5b5f8, 1),
# then tail-calls UGameEngine::StaticClass().
CAVE_PAYLOAD = bytes([
    0xC7, 0x05, 0xF2, 0xF4, 0x52, 0x01, 0x03, 0x00, 0x00, 0x00,  # 0x00: mov dword ptr [rip+0x152f4f2], 3 -> 0x143991d9c
    0x48, 0x83, 0xEC, 0x28,                                      # 0x0a: sub rsp, 0x28
    0xB2, 0x01,                                                  # 0x0e: mov dl, 1
    0x48, 0x8D, 0x0D, 0x41, 0x8D, 0x8F, 0x01,                    # 0x10: lea rcx, [rip + 0x18f8d41] -> 0x143d5b5f8
    0xE8, 0x44, 0xFD, 0xA7, 0xFE,                                # 0x17: call 0x140ee2600 (CTgAssemblyManager::LoadFile)
    0x48, 0x83, 0xC4, 0x28,                                      # 0x1c: add rsp, 0x28
    0xE9, 0x6B, 0x96, 0x0F, 0xFE,                                # 0x20: jmp 0x14055bf30 (UGameEngine::StaticClass)
])


class PatchSite(NamedTuple):
    label: str
    offset: int
    va: int
    original: bytes
    patched: bytes


class CodeCave(NamedTuple):
    label: str
    offset: int
    va: int
    payload: bytes


PATCH_SITES: tuple[PatchSite, ...] = (
    PatchSite("Hook site", HOOK_OFFSET, HOOK_VA, HOOK_ORIGINAL_BYTES, HOOK_PATCHED_BYTES),
    PatchSite("SeekFree guard", SEEKFREE_OFFSET, SEEKFREE_VA, SEEKFREE_ORIGINAL_BYTES, SEEKFREE_PATCHED_BYTES),
    PatchSite("Bandwidth throttle", BW_THROTTLE_OFFSET, BW_THROTTLE_VA, BW_THROTTLE_ORIGINAL_BYTES, BW_THROTTLE_PATCHED_BYTES),
    PatchSite("Bandwidth log", BW_LOG_OFFSET, BW_LOG_VA, BW_LOG_ORIGINAL_BYTES, BW_LOG_PATCHED_BYTES),
    PatchSite("Login row hook", LOGIN_ROW_HOOK_OFFSET, LOGIN_ROW_HOOK_VA, LOGIN_ROW_HOOK_ORIGINAL_BYTES, LOGIN_ROW_HOOK_PATCHED_BYTES),
    PatchSite("PlayerId hook", PLAYER_ID_HOOK_OFFSET, PLAYER_ID_HOOK_VA, PLAYER_ID_HOOK_ORIGINAL_BYTES, PLAYER_ID_HOOK_PATCHED_BYTES),
    PatchSite("Fallback profile", FALLBACK_PROFILE_OFFSET, FALLBACK_PROFILE_VA, FALLBACK_PROFILE_ORIGINAL_BYTES, FALLBACK_PROFILE_PATCHED_BYTES),
    PatchSite("Conn PlayerId hook", CONN_PLAYER_ID_OFFSET, CONN_PLAYER_ID_VA, CONN_PLAYER_ID_ORIGINAL_BYTES, CONN_PLAYER_ID_PATCHED_BYTES),
    PatchSite("UDP Marshal gate", UDP_MARSHAL_GATE_OFFSET, UDP_MARSHAL_GATE_VA, UDP_MARSHAL_GATE_ORIGINAL_BYTES, UDP_MARSHAL_GATE_PATCHED_BYTES),
    PatchSite("PRI UniqueId hook", PRI_UID_HOOK_OFFSET, PRI_UID_HOOK_VA, PRI_UID_HOOK_ORIGINAL_BYTES, PRI_UID_HOOK_PATCHED_BYTES),
    PatchSite("SendMarshal MCTS bypass", SENDMARSHAL_MCTS_OFFSET, SENDMARSHAL_MCTS_VA, SENDMARSHAL_MCTS_ORIGINAL_BYTES, SENDMARSHAL_MCTS_PATCHED_BYTES),
    PatchSite("SpawnDevice Instigator hook", SPAWN_DEVICE_HOOK_OFFSET, SPAWN_DEVICE_HOOK_VA, SPAWN_DEVICE_HOOK_ORIGINAL_BYTES, SPAWN_DEVICE_HOOK_PATCHED_BYTES),
    PatchSite(
        "SpawnDevice bReplicateInstigator",
        SPAWN_DEVICE_REPLICATE_INSTIGATOR_OFFSET,
        SPAWN_DEVICE_REPLICATE_INSTIGATOR_VA,
        SPAWN_DEVICE_REPLICATE_INSTIGATOR_ORIGINAL_BYTES,
        SPAWN_DEVICE_REPLICATE_INSTIGATOR_PATCHED_BYTES,
    ),
)

CODE_CAVES: tuple[CodeCave, ...] = (
    CodeCave("Cave", CAVE_OFFSET, CAVE_VA, CAVE_PAYLOAD),
    CodeCave("Offline-row cave", OFFLINE_ROW_CAVE_OFFSET, OFFLINE_ROW_CAVE_VA, OFFLINE_ROW_CAVE_PAYLOAD),
    CodeCave("SpawnDevice Instigator cave", SPAWN_DEVICE_CAVE_OFFSET, SPAWN_DEVICE_CAVE_VA, SPAWN_DEVICE_CAVE_PAYLOAD),
    CodeCave("Conn PlayerId cave", CONN_PLAYER_ID_CAVE_OFFSET, CONN_PLAYER_ID_CAVE_VA, CONN_PLAYER_ID_CAVE_PAYLOAD),
    CodeCave("PRI UniqueId cave", PRI_UID_CAVE_OFFSET, PRI_UID_CAVE_VA, PRI_UID_CAVE_PAYLOAD),
)

MIN_BINARY_SIZE = max(cave.offset + len(cave.payload) for cave in CODE_CAVES)


def compute_sha256(path: Path) -> str:
    """Calculates SHA-256 of file."""
    h = hashlib.sha256()
    with open(path, "rb") as f:
        while chunk := f.read(65536):
            h.update(chunk)
    return h.hexdigest()


def _dll_characteristics_offset(f) -> int | None:
    """Returns file offset of PE OptionalHeader.DllCharacteristics, or None if invalid."""
    f.seek(0)
    if f.read(2) != b"MZ":
        return None
    f.seek(0x3C)
    raw_pe = f.read(4)
    if len(raw_pe) < 4:
        return None
    pe_offset = struct.unpack("<I", raw_pe)[0]
    f.seek(pe_offset)
    if f.read(4) != b"PE\x00\x00":
        return None
    dll_chars_offset = pe_offset + 24 + 70
    f.seek(0, os.SEEK_END)
    if dll_chars_offset + 2 > f.tell():
        return None
    return dll_chars_offset


def get_dll_characteristics(path: Path) -> int | None:
    """Reads PE DllCharacteristics field, or returns None if not a valid PE."""
    if not path.is_file():
        return None
    with open(path, "rb") as f:
        off = _dll_characteristics_offset(f)
        if off is None:
            return None
        f.seek(off)
        return struct.unpack("<H", f.read(2))[0]


def verify_patch(path: Path) -> bool:
    """Checks if a binary contains all ADOPT-09 server patches, code caves, and cleared DYNAMIC_BASE."""
    if not path.is_file() or path.stat().st_size < MIN_BINARY_SIZE:
        return False
    dll_chars = get_dll_characteristics(path)
    if dll_chars is None or (dll_chars & DYNAMIC_BASE_FLAG) != 0:
        return False
    with open(path, "rb") as f:
        for site in PATCH_SITES:
            f.seek(site.offset)
            if f.read(len(site.patched)) != site.patched:
                return False
        for cave in CODE_CAVES:
            f.seek(cave.offset)
            if f.read(len(cave.payload)) != cave.payload:
                return False
    return True


def clear_aslr_flag(dst: Path) -> bool:
    """Clears IMAGE_DLLCHARACTERISTICS_DYNAMIC_BASE (0x0040) from PE header."""
    with open(dst, "r+b") as f:
        dll_chars_offset = _dll_characteristics_offset(f)
        if dll_chars_offset is None:
            raise ValueError(f"Invalid PE header in {dst}")
        f.seek(dll_chars_offset)
        chars = struct.unpack("<H", f.read(2))[0]
        if chars & DYNAMIC_BASE_FLAG:
            chars &= ~DYNAMIC_BASE_FLAG
            f.seek(dll_chars_offset)
            f.write(struct.pack("<H", chars))
            return True
    return False


def prepare_isolated_runtime(src: Path, dst: Path) -> None:
    """
    Populates a quarantined runtime tree (e.g. .dirtyroom/oracle/runtime/) so
    Wine resolves all Win64 DLLs and ../../ChaosGame, ../../Engine without
    writing patched binaries into Steam's Binaries/Win64/ directory.
    """
    src_real = src.resolve()
    src_win64 = src_real.parent
    src_binaries = src_win64.parent
    src_root = src_binaries.parent

    if not (src_root / "ChaosGame").is_dir():
        return

    dst_win64 = dst.parent
    dst_binaries = dst_win64.parent
    dst_root = dst_binaries.parent

    # Only prepare runtime tree when dst follows .../Binaries/Win64/<exe> layout
    if dst_win64.name != "Win64" or dst_binaries.name != "Binaries":
        return

    dst_win64.mkdir(parents=True, exist_ok=True)
    (dst_binaries / "Logs").mkdir(parents=True, exist_ok=True)

    # Symlink top-level ChaosGame and Engine directories
    for top_dir in ("ChaosGame", "Engine"):
        src_item = src_root / top_dir
        dst_item = dst_root / top_dir
        if src_item.exists() and not dst_item.exists() and not dst_item.is_symlink():
            dst_item.symlink_to(src_item)

    # Symlink Binaries/* helpers (except Win64, Logs, EasyAntiCheat)
    for entry in src_binaries.iterdir():
        if entry.name in ("Win64", "Logs", "EasyAntiCheat", "_EasyAntiCheat"):
            continue
        link_path = dst_binaries / entry.name
        if not link_path.exists() and not link_path.is_symlink():
            link_path.symlink_to(entry)

    # Symlink DLLs and support dirs in Binaries/Win64/ (never link/touch client exe or EAC)
    skip_names = {
        "ShippingPC-ChaosGame.exe",
        "ShippingPC-ChaosGame-Server.exe",
        "EasyAntiCheat",
        "_EasyAntiCheat",
        dst.name,
    }
    for entry in src_win64.iterdir():
        if entry.name in skip_names:
            continue
        link_path = dst_win64 / entry.name
        if not link_path.exists() and not link_path.is_symlink():
            link_path.symlink_to(entry)


def patch_binary(src: Path, dst: Path, force: bool = False) -> int:
    """Creates patched dedicated server binary."""
    print("=== Paladins UE3 Headless Server Binary Patcher (ADOPT-09) ===")
    print(f"Source: {src}")
    print(f"Target: {dst}")

    # Resolve source binary (never mutate or overwrite Steam's source binary)
    actual_src = src
    if not actual_src.is_file():
        if FALLBACK_STEAM_SRC.is_file():
            print(f"[*] Source {actual_src} not found; reading clean Steam source: {FALLBACK_STEAM_SRC}")
            actual_src = FALLBACK_STEAM_SRC
        else:
            print(f"[!] Error: Source binary not found at {src} or fallback {FALLBACK_STEAM_SRC}", file=sys.stderr)
            return 1

    if actual_src.resolve() == dst.resolve():
        print("[!] Error: Source and target resolve to the same file; refusing in-place patch.", file=sys.stderr)
        return 1

    src_size = actual_src.stat().st_size
    print(f"[*] Source binary size: {src_size:,} bytes")

    if src_size < MIN_BINARY_SIZE:
        print(
            f"[!] Error: Source binary too small ({src_size} bytes) for code caves up to 0x{MIN_BINARY_SIZE:X}.",
            file=sys.stderr,
        )
        return 1

    # Check if target already patched
    if dst.is_file() and not force:
        if verify_patch(dst):
            prepare_isolated_runtime(actual_src, dst)
            print(f"[✓] Target binary {dst} already exists and has verified patch signatures.")
            print(f"    SHA-256: {compute_sha256(dst)}")
            return 0
        print("[*] Target exists but patch signature not detected. Overwriting...")

    # Validate hook sites and null-padded caves in source before copying
    with open(actual_src, "rb") as f:
        actual_sites = []
        for site in PATCH_SITES:
            f.seek(site.offset)
            actual_sites.append((site, f.read(len(site.original))))
        actual_caves = []
        for cave in CODE_CAVES:
            f.seek(cave.offset)
            actual_caves.append((cave, f.read(len(cave.payload))))

    if any(actual == site.patched for site, actual in actual_sites):
        print(
            f"[!] Error: Source binary {actual_src} is already patched!",
            file=sys.stderr,
        )
        return 1

    for site, actual in actual_sites:
        if actual != site.original:
            print(
                f"[!] Error: {site.label} byte mismatch at 0x{site.offset:X} (VA 0x{site.va:x})!\n"
                f"    Expected: {site.original.hex()}\n"
                f"    Actual:   {actual.hex()}",
                file=sys.stderr,
            )
            return 1

    for cave, actual in actual_caves:
        if actual != b"\x00" * len(cave.payload):
            print(
                f"[!] Error: {cave.label} area at 0x{cave.offset:X} (VA 0x{cave.va:x}) is not pure null padding!\n"
                f"    Actual: {actual[:16].hex()}...",
                file=sys.stderr,
            )
            return 1

    print(f"[*] Copying source {actual_src.name} -> {dst}...")
    dst.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy2(actual_src, dst)
    prepare_isolated_runtime(actual_src, dst)

    print("[*] Writing code caves and hook patches...")
    with open(dst, "r+b") as f:
        for cave in CODE_CAVES:
            print(
                f"[*] Writing {len(cave.payload)}-byte {cave.label.lower()} at offset "
                f"0x{cave.offset:X} (VA 0x{cave.va:x})..."
            )
            f.seek(cave.offset)
            f.write(cave.payload)
        for site in PATCH_SITES:
            print(
                f"[*] Writing {len(site.patched)}-byte {site.label.lower()} at offset "
                f"0x{site.offset:X} (VA 0x{site.va:x})..."
            )
            f.seek(site.offset)
            f.write(site.patched)

    print("[*] Clearing IMAGE_DLLCHARACTERISTICS_DYNAMIC_BASE (ASLR) in PE header...")
    clear_aslr_flag(dst)

    # Make executable
    st = os.stat(dst)
    os.chmod(dst, st.st_mode | stat.S_IXUSR | stat.S_IXGRP | stat.S_IXOTH)

    # Verification
    if verify_patch(dst):
        sha = compute_sha256(dst)
        print("[✓] SUCCESS: Dedicated server binary patched and verified!")
        print(f"    Path:    {dst}")
        print(f"    Size:    {dst.stat().st_size:,} bytes")
        print(f"    SHA-256: {sha}")
        return 0
    print("[!] Error: Verification after patching failed!", file=sys.stderr)
    return 1


def main() -> int:
    parser = argparse.ArgumentParser(
        description="Patch ShippingPC-ChaosGame.exe to mount assembly.dat in dedicated server mode (ADOPT-09)"
    )
    parser.add_argument("--src", type=Path, default=DEFAULT_SRC, help=f"Source binary (default: {DEFAULT_SRC})")
    parser.add_argument("--dst", type=Path, default=DEFAULT_DST, help=f"Target server binary (default: {DEFAULT_DST})")
    parser.add_argument("--check", action="store_true", help="Only verify existing target binary")
    parser.add_argument("--force", "-f", action="store_true", help="Overwrite existing target even if verified")

    args = parser.parse_args()

    if args.check:
        if verify_patch(args.dst):
            print(f"[✓] Verified: {args.dst} contains valid ADOPT-09 server hook.")
            print(f"    SHA-256: {compute_sha256(args.dst)}")
            return 0
        print(f"[✗] Unverified: {args.dst} is not patched or does not exist.")
        return 1

    return patch_binary(args.src, args.dst, force=args.force)


if __name__ == "__main__":
    sys.exit(main())
