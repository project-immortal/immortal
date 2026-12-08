<!-- SPDX-License-Identifier: Apache-2.0 -->
<!-- Copyright (c) 2026 Arafat Zahan (@kuasha420) -->
<!-- Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL) -->
<!-- Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework) -->

# Shooting Range Developer Runbook 🎯🏹

This runbook documents the architecture, launch procedures, and troubleshooting steps for booting the official Paladins client directly into the 3D Shooting Range sandbox using the Project Immortal cleanroom server stack (`immortal-server`).

---

## 1. Architecture Overview: Client-Server Flow

Project Immortal connects to the unmodified *Paladins: Champions of the Realm* retail client via cleanroom protocol emulation across two network ports:

```text
┌────────────────────────────────────────────────────────┐
│             Paladins Client (ShippingPC-ChaosGame.exe) │
└───────────────────────┬────────────────────────────────┘
                        │
                        ▼ (1) TCP :9000 [MCTS Gateway]
  ┌─────────────────────────────────────────────────────┐
  │ - CPackCoder Framing (0xCBBC / 0xCBB0)              │
  │ - SendLogin (Platform token, Version 8.1.5839.0)    │
  │ - OnLoginResponse (Session ticket, Match ticket)    │
  │ - Inventory Rowsets:                                │
  │     Token 100: ChampionRoster (bOwned = true)       │
  │     Token 102: WeaponDevices (Device 10774)         │
  │     Token 105: DeckLoadouts (Deck 16379)            │
  └─────────────────────┬───────────────────────────────┘
                        │
                        ▼ (2) UDP :7777 [PComNetConn Game Server]
  ┌─────────────────────────────────────────────────────┐
  │ - 6-byte PComNetConn prefix [0x00, token[0..5]]     │
  │ - 14-bit PacketId, ACKs, & LSB-first UE3 FInBunch   │
  │ - 7-stage Control Channel 0 handshake -> NMT_Welcome│
  │ - NMT_Welcome Level URL Travel:                     │
  │   Shootingrange_P / TgGame_Paladins_ShootingRange   │
  │ - Trailing stop-bit termination marker              │
  └─────────────────────┬───────────────────────────────┘
                        │
                        ▼ (3) Level Travel & Live Replication (Flight 041+)
  ┌─────────────────────────────────────────────────────┐
  │ - Client loads Shootingrange_P.upk package          │
  │ - NMT_MapLoaded (0x2A) -> NMT_Join (0x09)           │
  │ - UNK-UDP-004 CLOSED: UActorChannel opens (ch=3..81 │
  │   + 12 TgDevice ch=48..56,58..60 + Shield deployable│
  │ - Deferred 0x27 SEND_INVENTORY + COMBAT_MESSAGE     │
  │ - Live Fernando combat, Mount, Burn DoT & Shop zone │
  └─────────────────────────────────────────────────────┘
```

---

## 2. Starting the Cleanroom Server Daemon

The `immortal-server` binary hosts both the MCTS TCP `9000` Auth Gateway and the UDP `7777` Game Server concurrently, driven by declarative map & balance presets from `immortal-entities` (`crates/immortal-entities/src/maps/shooting_range.rs` and `crates/immortal-entities/src/presets/{retail_8_1,jimhas_op_fernando}.rs`, adapted by `crates/immortal-server/src/runtime/maps/shooting_range.rs`).

### Run with Cargo

```bash
# Run server in debug mode with informative tracing (default preset: retail-8-1)
RUST_LOG=info cargo run -p immortal-server

# Run with opt-in sandbox preset or direct Shooting Range launch
RUST_LOG=info cargo run -p immortal-server -- --preset jimhas-op-fernando --skip-match-invite

# Isolate parallel swarm/worktree runs via custom ports or UPK path
RUST_LOG=info IMMORTAL_PORT_OFFSET=100 cargo run -p immortal-server -- --upk-dir "$IMMORTAL_UPK_DIR"
```

Expected log output confirming healthy daemon initialization:
```text
INFO immortal_server: 🔥 Starting Project Immortal Daemon
INFO immortal_server: 💬 Motto: "I will not die, not yet, amigo!"
INFO immortal_server: 🎯 Target Paladins Game Version: 8.1.5839.0
INFO immortal_server: 🌐 Auth Gateway listening on 127.0.0.1:9000
INFO immortal_server: 🎮 Game Server listening on UDP 0.0.0.0:7777
INFO immortal_server: 🚀 Cleanroom server services successfully started. Press Ctrl+C to terminate.
```

---

## 3. Launching Paladins Client

Launch the retail game client with CLI switches redirecting networking to the local loopback server without altering DLLs or hosts files.

### Standard Steam Client Launch

In the Steam Library:
1. Right-click **Paladins** -> **Properties** -> **General** -> **Launch Options**.
2. Paste the following launch parameters:

```text
-nosteam -host=127.0.0.1 -tcp=9000 -servicediscoveryhost=127.0.0.1:9000
```

### Direct Linux / Proton CLI Launch

To launch directly via terminal or custom scripts under Proton on Linux:

```bash
export STEAM_COMPAT_CLIENT_INSTALL_PATH="$HOME/.steam/root"
export STEAM_COMPAT_DATA_PATH="$HOME/.steam/root/steamapps/compatdata/444090"
export PROTON_DIST_PATH="$HOME/.steam/root/steamapps/common/Proton - Experimental"

"$PROTON_DIST_PATH/proton" run \
  "$PALADINS_INSTALL_PATH/Binaries/Win64/ShippingPC-ChaosGame.exe" \
  -nosteam \
  -host=127.0.0.1 \
  -tcp=9000 \
  -servicediscoveryhost=127.0.0.1:9000
```

---

## 4. Verification Checklist & Automated Flight Gate

Run the automated flight harness to execute end-to-end verification against the cleanroom daemon:
```bash
agyis flight --target range --timeout 120
```

Verified Flight 035–041+ live progression (`UNK-UDP-004` closed; `OBL-UDP-003` & `OBL-UDP-004` satisfied):
1. **TCP Port 9000 Connection & MCTS Input Unlock (`89d4a60`, Verified)**:
   - Daemon logs `Accepted MCTS connection from 127.0.0.1:<port>` and handles `0x07FE` (`2046`-byte) post-login chunk framing (`field0 == 0`).
   - Gateway delivers `OnLoginResponse`, `OnQueryServers` (`0xaf434825`), `MATCH_STATUS` State 10, `MAP_INSTANCE_ASSIGNED` (`0x15c61937` with Table `1583` & Token `2287`), `LaunchMapInstance` (`0x4bee2ed8`), `ChangeMap` (`0x847de68b`), and the post-`ChangeMap` `QueueState` cache-breaker (`434 -> 435 -> 434`, `QueueState = 8`), unlocking full `WASD`/mouse/`ESC` input under normal MCTS (`agyis game start`).
   - Retail client logs `Match composition cached [96E3D70]` and `ReceiveChangeMap: mapGameId 1615`.
2. **UDP Port 7777 Handshake & Map Travel (Verified in Flight 035)**:
   - `UNK-UDP-001`, `UNK-UDP-002`, and `UNK-UDP-005` are resolved (`Claim 15` & `Claim 16`).
   - The 7-stage Channel 0 handshake completes in `24 ms` through `NMT_Welcome` (`Shootingrange_P`, `TgGame.TgGame_Paladins_ShootingRange`), and the client logs `LoadMap: 0.0.0.0:7777/Shootingrange_P` -> `Bringing World shootingrange_p.TheWorld up for play`.
3. **In-Game 3D Viewport, Possession & SAT World Collision (Verified in Flight 037 `32de2e0`, `UNK-UDP-004` Closed)**:
   - Post-`Bringing World`, the client sends `0x2A` (`NMT_MapLoaded`) followed by `NMT_Join (0x09)`.
   - `9` core `UActorChannel`s (`ch=3, 4, 5, 45, 46, 57, 61, 80, 81`) open with `0` errors; archway Fernando (`ch=4`, `ch=45`, `ch=61`) renders alongside playable `PlayerWalking` (`Hard(915)`) Fernando possession (`ch=5`, `ch=46`, `ch=80`), `+4600/4600` HP HUD, and `465` live `ServerMove`s grounded at `(-224.0, 0.0, 195.0)` against `WorldCollisionScene` SAT geometry (`0` corrections).
4. **Full 5-Ability Combat, Burn DoT, Mount, Shop Zone & Ultimate Loop (Verified in Flights 038–041 `7836d9c`)**:
   - All `12` `TgDevice` channels (`ch=48..56, 58..60`) open; deferred `0x27` `SEND_INVENTORY` populates all `5` `UIHudSkills` icons.
   - Replicated live combat & state: Flame Lance (`10774`, `35`/tick + `-2` ammo + delayed regen `0.55s`/`50ms` + `40` burn DoT ticks every `0.4s` for `1.6s` via `COMBAT_MESSAGE`), Fireball (`11481`, `450` dmg), Charge (`10289`, `200` dmg), dynamic `RMB` Shield (`11059`) deployable (`ch=46` `TgEffectManager.r_ManagedEffectList[0]` stationary lock & idempotent reliable `CLOSE`), `Shift` Mount/dismount (`ch=58`, `11512`), `E` Immortal (`13008`, `ch=49`, `PowerPool` `100.0 -> 0.0 -> 100.0` + CC-immune aura), and spawn-room item-shop alcove tracking (`r_bIsInItemShop` via `SHOOTING_RANGE_ITEM_SHOP_BOUNDS` in `crates/immortal-entities/src/maps/shooting_range.rs`).
5. **Entity & Preset Sources (`immortal-entities`)**:
   - Map fixtures (`PLAYER_SPAWN`, `SHOOTING_RANGE_ITEM_SHOP_BOUNDS`, `SHOOTING_RANGE_BOTS`: Fernando, Viktor, Ying) live in `crates/immortal-entities/src/maps/shooting_range.rs` and `crates/immortal-server/src/runtime/maps/shooting_range.rs`.
   - Balance presets live in `crates/immortal-entities/src/presets/retail_8_1.rs` (default `retail-8-1`) and `crates/immortal-entities/src/presets/jimhas_op_fernando.rs` (opt-in `jimhas-op-fernando`), resolved into `EffectiveKit` by `SessionConfig::resolve_kit` in `crates/immortal-server/src/config.rs`.

---

## 5. Troubleshooting Guide

### 5.1 Spawn Autokill Fix (`Accessed None 'KillerPawn'`)
- **Symptom**: The client loads into the Shooting Range, but the screen instantly turns grayscale, plays a death sound, or displays death camera spectator view. Client log records: `Accessed None 'KillerPawn'` or kill volume triggers.
- **Root Cause**: The level URL was provided with `Team=255` (Spectator/Neutral) or missing team assignment, causing the engine to place the pawn inside the pavilion containment kill volume.
- **Fix**: Ensure the `level_url` in `immortal-net` / `immortal-server` contains `Team=0`:
  ```text
  Shootingrange_P?game=TgGame.TgGame_Paladins_ShootingRange?GameState=OGS_NoSession?GameMode=0?Team=0
  ```
  `Team=0` designates the Order team (friendly player team) which bypasses the kill volume.

### 5.2 Empty Champion Select / Missing Inventory Fix
- **Symptom**: In-game HUD or champion selection displays an empty grid with zero selectable champions or abilities.
- **Root Cause**: The Scaleform Flash interface (`UIHudChampionSelect`) requires serialized inventory tables from MCTS during the TCP 9000 handshake.
- **Fix**: Verify `OnLoginResponse` includes the inventory rowsets:
  - **Token 100 (`ChampionRoster`)**: Unlocks champion IDs (`bOwned: bool`).
  - **Token 102 (`WeaponDevices`)**: Unlocks weapon devices (e.g., Device `10774` Flame Lance).
  - **Token 105 (`DeckLoadouts`)**: Sets loadouts (e.g., Deck `16379` Fernando Starter).

### 5.3 Proton & RADV GPU Environment Variables (Linux)
On Linux workstations using AMD / Mesa RADV or Intel graphics:
- If experiencing shader compilation stutters or crashes during map loading:
  ```bash
  # Enable Mesa RADV graphics pipeline library
  export RADV_PERFTEST=gpl
  # Force DX11 backend
  export PROTON_USE_WINED3D=0
  export DXVK_ASYNC=1
  ```
- If the game hangs on a black window:
  - Add `-nomovie` to client launch options to skip pre-rendered Bink video playback.
