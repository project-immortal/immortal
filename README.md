<!-- SPDX-License-Identifier: Apache-2.0 -->
<!-- Copyright (c) 2026 Project Immortal Contributors -->
<!-- Governed by: Cleanroom Preservation Standard & ICARO-42/b Ordinance -->

# Project Immortal 🔥🛡️
> *"I will not die, not yet, amigo!"* — Fernando, *Paladins: Champions of the Realm*

[![CI Verification](https://github.com/project-immortal/immortal/actions/workflows/ci.yml/badge.svg)](https://github.com/project-immortal/immortal/actions/workflows/ci.yml)
[![Live Documentation (mdBook)](https://img.shields.io/badge/Docs-mdBook-blue.svg)](https://project-immortal.github.io/immortal/)
[![License: AGPL-3.0](https://img.shields.io/badge/License-AGPL_3.0-blue.svg)](LICENSE-AGPL)
[![License: Apache-2.0 / MIT](https://img.shields.io/badge/License-Apache_2.0_|_MIT-green.svg)](LICENSE-APACHE)
[![Rust: 1.80+](https://img.shields.io/badge/Rust-1.80+-orange.svg)](https://www.rust-lang.org)

**Project Immortal** is an open-source, cleanroom game preservation suite, server emulator, and community runtime for *Paladins: Champions of the Realm* (target engine: Unreal Engine 3 64-bit `ChaosGame`, target version: `8.1.5839.0`).

Our mission is to ensure that *Paladins* remains perpetually playable, archivable, and verifiable by the community, completely insulated from server shutdowns, unmaintained upstream dependencies, and proprietary lock-in.

---

## ⚖️ Legal Shield & Cleanroom Precedents

Project Immortal operates under strict cleanroom engineering standards supported by binding legal precedent:
- ***Sony Computer Entertainment, Inc. v. Connectix Corp.*** (203 F.3d 596, 9th Cir. 2000): Reverse engineering software to create a compatible, non-infringing product is protected fair use.
- ***Sega Enterprises Ltd. v. Accolade, Inc.*** (977 F.2d 1510, 9th Cir. 1992): Disassembly of copyrighted object code is fair use when necessary to understand functional and interoperability elements.
- ***Computer Associates Int'l, Inc. v. Altai, Inc.*** (982 F.2d 693, 2d Cir. 1992): Functional and efficiency elements of software are excluded from copyright protection.

### 🏛️ The Three Cleanroom Invariants

1. **The BYOD ("Bring Your Own Data") Principle (ADR-028)**:
   - This repository contains **ZERO** copyrighted game assets (no models, textures, audio banks, maps, or binaries).
   - All extraction occurs locally and privately on the user's personal machine using their legally purchased Steam game files via `immortal-extract`.
2. **Dirty Room / Clean Room Airlock Isolation**:
   - Binary disassembly, decompiler analysis (Ghidra, REA), and packet traces exist strictly in gitignored dirty-room sandboxes (`.dirtyroom/` via `$IMMORTAL_DIRTYROOM`, `.rea/`, `dirty_room/`, `disassembly/`, `captures/`).
   - Cleanroom source code is authored exclusively by engineers implementing markdown specifications and protocol RFCs (`docs/specs/`).
3. **Typed Obligation Ledgers (`.agents/ledger/slices/*.json` -> `.agents/ledger/`)**:
   - Every protocol claim is authored in modular `.agents/ledger/slices/*.json` files and compiled via `python3 scripts/ci/generate_ledger.py` into `.agents/ledger/{obligation_ledger,obligations,evidence_bundle,manifest}.json` and `docs/specs/CLEANROOM_LEDGER.md` backed by immutable SHA-256 digests. Verified via `./agyis verify --spec` and `./agyis verify`.

> [!IMPORTANT]
> **Nominative Fair Use & Trademark Disclaimer**:  
> *Paladins* and *Paladins: Champions of the Realm* are registered trademarks of Hi-Rez Studios and Evil Mojo Games. **Project Immortal is an independent, non-commercial game preservation project and is NOT affiliated with, endorsed by, sponsored by, or associated with Hi-Rez Studios or Evil Mojo Games in any manner.** All references to *Paladins* are made strictly under nominative fair use for compatibility, archival, and interoperability description.

---

## 📜 Split Licensing Architecture

To foster widespread archival tool adoption while preventing proprietary rogue servers from exploiting the preservation community, Project Immortal enforces a split licensing model:

| Crate / Component | License | Purpose & Rationale |
| :--- | :--- | :--- |
| [`crates/immortal-server`](crates/immortal-server) | **AGPL-3.0** | Network copyleft ensures any server host offering public multiplayer must release source improvements back to the community. |
| [`crates/immortal-net`](crates/immortal-net) | **AGPL-3.0** | Network copyleft covers UE3 bunch framing, protocol encoders, and auth gateway state machines. |
| [`crates/immortal-core`](crates/immortal-core) | **Apache-2.0 OR MIT** | Permissive dual license allows game constants, typed IDs, math primitives, and stat modifiers to be used in any third-party tool or client. |
| [`crates/immortal-entities`](crates/immortal-entities) | **Apache-2.0 OR MIT** | Permissive dual license covers declarative champion, ability, item, map, and balance preset catalogs (`build.rs` auto-discovery & `EffectiveKit`). |
| [`crates/immortal-extract`](crates/immortal-extract) | **Apache-2.0 OR MIT** | Permissive dual license allows game preservationists, 3D modders, and external engines (Bevy, Godot, Blender) to freely reuse UPK/TFC extraction. |

---

## 🗺️ Macro Roadmap (G1–G6)

```text
[G1: Asset Extraction] ──▶ [G2: MVP Auth & Range] ──▶ [G3: E2E Multiplayer]
          │                                                    │
          ▼                                                    ▼
[G6: Open-Source Client] ◀── [G5: Client Enhancements] ◀── [G4: Community Store]
```

- **[G1] Complete Asset Preservation Automation**:
  - Cleanroom extractor (`crates/immortal-extract` + `immortal-upk` CLI / `agyis upk`, PR #4 `c73d9ea`) for CookedPCConsole Unreal Packages (`.upk`, UE3 `v893`), Texture File Caches (`.tfc`), and Audiokinetic Wwise containers (`.pck` / `.bnk` / `.wem`).
  - Converts cooked structures and geometry to open standards (`.gltf`, `.dds`, `.wav`), including `FPropertyTag` / `RF_HAS_STACK`, `UBrushComponent` / `URB_BodySetup` SAT world collision (`413` convex hulls across 6 real UPKs), and `FClassNetCache` `NetIndex` extraction (`0` `UnknownExport_` across core UPKs). *(Full `USkeletalMesh` / `UTexture2D` UPK payload parsers are actively being expanded; see [`docs/specs/ROADMAP.md`](docs/specs/ROADMAP.md)).*
- **[G2] MVP Server Protocol & Offline Range (M0–M5 Complete)**:
  - MCTS TCP 9000 auth gateway and UE3 UDP 7777 handshake (`NMT_Hello` -> `NMT_Welcome` -> `LoadMap` -> `NMT_UsesOpt`/`NMT_Have`/`0x2A`/`NMT_Join`) are verified live on `Shootingrange_P`.
  - `?exudp=2` cipher (`UNK-CRYPTO-001`) is **Mathematically Bounded / Archived** (RFC 5114 2048-bit ephemeral DH + Salsa20/AES-MAC; superseded by plaintext `?exudp=0` + `ADOPT-09` local Retail Oracle). `OBL-UDP-003` & `OBL-UDP-004` (`UActorChannel`) are **Verified Live in Flight 037 (`32de2e0`)** ([`docs/specs/UACTOR_CHANNEL_WIRE_SPEC.md`](docs/specs/UACTOR_CHANNEL_WIRE_SPEC.md)): `9` `UActorChannel`s open with `0` errors, archway Fernando renders, and playable `PlayerWalking` Fernando streams `465` live `ServerMove`s grounded at `(-224.0, 0.0, 195.0)` against world-space SAT collision.
- **[G3] Baseline E2E Multiplayer Game (M6 Active — Flights 039–041 Live-Verified)**:
  - Headless Wine retail server oracle (`ADOPT-09`), pure-Rust world-space SAT level collision (`ADOPT-01` + `WorldCollisionScene`), dual-stage hitboxes (`ADOPT-02`), and rooftop/heavy-wall physics (`ADOPT-03`).
  - **`CAP-05` Live Playable Retail Oracle (`45b442d`, [`docs/reports/CAP05_INTERACTIVE_ORACLE_REPORT.md`](docs/reports/CAP05_INTERACTIVE_ORACLE_REPORT.md))**: Captured live playable Fernando with 1st-person Flame Lance & all 5 base abilities (`LMB` `10774`, `RMB` `11059` `Default__TgDevice_ShieldFernando`, `Q` `11481`, `F` `10289`, `E` `13008` `Default__TgDevice_FernandoImmortal`), decoding `14,122 / 14,131` plaintext packets, `114` `NMT_MarshalPackage (0x27)` messages (`SEND_INVENTORY`, `COMBAT_MESSAGE`), and `106` `UActorChannel`s (`Ch 3..108`) with `0` leftover bytes.
  - **Flights 038–041 + Wave 1–4 Modularization (`240` Passing Rust Workspace Tests + `84` Python Command Tests, `clippy -D warnings` Clean — Live-Verified)**:
    - **Flight 038 (`5dbe054`)**: Initial 1st-person Flame Lance (`10774`) weapon replication, `ServerStartFire`/`ServerStopFire`, and item shop wiring (`ServerPurchaseItem`).
    - **Flight 039 (`fef3599`)**: All 12 `TgDevice` channel opens (`ch=48..56, 58..60`), `0x27` `NMT_MarshalPackage` `SEND_INVENTORY` (`0x94cac4e2`) & `COMBAT_MESSAGE` (`0xfc698645`) encoders, and live 1st-person Flame Lance in `Shootingrange_P`.
    - **Flight 040 (`87bd5cd`)**: Deferred `0x27` `SEND_INVENTORY` post-possession + first `ServerMove` triggering live `ATgPawn::ReceiveInventoryData` and all 5 `UIHudSkills` ability icons on pure-Rust `immortal-server`; live interactive playtest (`FLIGHT-040_immortal_interactive`, ~63k UDP 7777 packets archived) confirmed Flame Lance, Charge, and Fireball fire end-to-end with 100+ server-detected Flame Lance hits (`struck=true dmg=35.0`) and direct Fireball collisions (`ServerQueueProjectileExplode Other=DynamicChannel(4)`).
    - **Flight 041 (`7836d9c`, Live-Verified)**:
      - **41a–41b**: Fixed 44-byte `COMBAT_MESSAGE` `BIN_BLOB` layout, unified archway damage replication (`Health(35)` + `r_CurrentPropValues[19](148)` + `ch=61 r_nHealthCurrent(135)` + `COMBAT_MESSAGE`), Fireball (`11481`, `450` dmg, `rep=38`) & Charge (`10289`, `200.0` dmg), Flame Lance ammo dedup + delayed regen (`0.55s`/`50ms`, RPCs `55`/`56`), 2-bit `TG_REP_DEVICE_STATE` (`UByteProperty::NetSerializeItem` `0x1401f00f0` fixed-width `SerializeBits(appCeilLogTwo(Enum->Names.Num() - 1))` using raw `Enum->Names.Num()`: `N=5 -> 2` bits, `TG_EQUIP_POINT` `N=50 -> 6` bits), PRI Ultimate charge (`66`/`67`), `E` Immortal (`13008`, `ch=49`), and `RMB` Shield (`11059`, `ch=55`) deployable spawn & idempotent teardown.
      - **41i (`89d4a60`)**: MCTS Input Unlock via post-`ChangeMap` `QueueState` cache-breaker `434 -> 435 -> 434` (`QueueState = 8` exiting `{7, 9}` in `UTgPlayerInput::IsInputTypeAllowed` `0x14117b510`), unlocking full `WASD`/mouse/`ESC` under normal MCTS (`agyis game start`), plus dynamic `ch=5` `r_bIsInItemShop` (`rep=109`) & GRI `r_bCanSpoolUlt`/`r_bUltimatesLocked`.
      - **41j (`5fe5ff3`)**: Retail `40` burn DoT every `0.4s` for `1.6s` (`4` ticks = `160` burn) via Channel 0 `0x27` `COMBAT_MESSAGE` drained in `tick_active_sessions()` and `handle_datagram()`, plus live-match GRI (`r_eGameTimerState=3`, `r_nMissionTimerStateChange=7`, `r_bIntroPlayed=true`, `r_bAllowPlayerMountingAlways=true`, `r_fMissionTime=14400.0`, `r_fMissionRemainingTime=14400.0`).
      - **41k (`ef4f3f3`)**: Cleared GRI `r_bIsMission=false` (`rep=181`, `ATgRepInfo_Game + 0x31a & 1`), set `r_nGlobalLoadoutChangeOverride=1` (`rep=94`) & `r_nGlobalItemPurchaseOverride=1` (`rep=95`), and replicated `ch=46` `TgEffectManager.r_ManagedEffectList[0]` (`rep=25`, `117` bits, `nEffectGroupID=64022`) on Shield start/stop/Mount-cancel so stationary Shield stays locked forward.
      - **41l (`7836d9c`)**: Synchronized `ch=5` `r_CurrentPropValues[2]` (`PROP_IDX_POWER_POOL`, read by `ATgPawn::GetPowerPool()` `0x14121d180` against `GetMaxPowerPool()` `r_CurrentPropValues[1]=100.0` and `GetCost()=100.0`) with `ch=80` `PRI.r_nUltimateCharge` on spawn (`100.0`), Immortal cast (`0.0`), and passive/damage recharge (`0.0 -> 100.0`).
      - **Live Gameplay Confirmed**: Full `WASD`/mouse/`ESC` under normal MCTS, Flame Lance (`35`/tick + `-2` ammo + delayed regen + `40` burn DoT), Fireball (`450`), Charge (`200`), floating damage & dummy HP drain/respawn, stationary & moving `RMB` Shield + Mount cancel, `Shift` Mount/dismount, and `E` Immortal (`100% -> 0%` + AoE ring + CC-immune glow + recharge).
  - **Landed (Waves 1–4)**: 5-crate DAG (`immortal-core -> immortal-entities / immortal-extract / immortal-net -> immortal-server`), 1-file `immortal-entities` champion auto-discovery + `EffectiveKit` + `retail-8-1`/`jimhas-op-fernando` presets, modularized `immortal-extract`/`immortal-net`/`immortal-server`, `.agents/ledger/slices/*.json` + `generate_ledger.py`, `check_modularity.py`, and `--state-dir`/`--port-offset` swarm isolation.
  - **Next**: Flight 042 (Combat Audio, VFX, Voice Lines, 3P Ult & Portrait Polish), `ServerPurchaseItem` (`Rep=165`) / `m_CardDeck` (`OBL-PROP-001`), and `ADOPT-04` Havok NavMesh.
- **[G4] Community Store & Ecosystem Runtime**:
  - Decentralized local/community inventory server replacing proprietary microtransactions with unlocked champions, cosmetics, and card loadouts.
- **[G5] Modern Client Enhancements**:
  - Custom launcher, FOV unlockers, ultrawide fixes, and modern Vulkan translation shims.
- **[G6] Open-Source Client Replacement**:
  - Community-owned native client (Bevy/Rust or Godot 4) consuming G1 extracted assets and speaking G2/G3 networking.

---

## 🏗️ Architecture & Workspace Structure

```mermaid
graph TD
    subgraph SteamData["Local BYOD Storage (Private/Untracked)"]
        UPK["ChaosGame/CookedPCConsole/*.upk"]
        TFC["ChaosGame/CookedPCConsole/*.tfc"]
        EXE["Binaries/Win64/ShippingPC-ChaosGame.exe"]
    end

    subgraph CleanroomSuite["Project Immortal Rust Workspace (Acyclic 5-Crate DAG)"]
        CORE["crates/immortal-core<br/>(Typed IDs, Constants, Math, StatModifiers)"]
        ENTITIES["crates/immortal-entities<br/>(1-File Champions, Items, Maps, Presets, EffectiveKit)"]
        EXTRACT["crates/immortal-extract<br/>(UPK/TFC/Wwise, SAT Collision, immortal-upk)"]
        NET["crates/immortal-net<br/>(bitstream/, mcts/, udp/ ActorBunchCodec)"]
        SERVER["crates/immortal-server<br/>(combat/, replication/, runtime/, server/)"]
    end

    subgraph ClientRuntime["Paladins Client (Wine/Proton 9)"]
        CLIENT["ShippingPC-ChaosGame.exe"]
    end

    UPK --> EXTRACT
    TFC --> EXTRACT
    CORE --> ENTITIES
    CORE --> EXTRACT
    CORE --> NET
    ENTITIES --> NET
    CORE --> SERVER
    ENTITIES --> SERVER
    EXTRACT --> SERVER
    NET --> SERVER

    CLIENT -- "TCP/HTTP:9000 (Auth Handshake)" --> SERVER
    CLIENT -- "UDP:7777 (UE3 Bunches / Channel 0)" --> SERVER
```

- [`crates/immortal-core`](crates/immortal-core): Shared typed IDs (`ids.rs`), game constants (`constants.rs`), math primitives (`math.rs`), and composable `StatModifiers` / `PresetKind` (`modifiers.rs`).
- [`crates/immortal-entities`](crates/immortal-entities): Declarative champions, items, maps, and balance presets (`build.rs` compile-time sorted auto-discovery, `validate_unique_ids()`, `EffectiveKit::resolve`).
- [`crates/immortal-extract`](crates/immortal-extract): Cleanroom UPK parser, `immortal-upk` CLI (`bin/immortal_upk/`), LZO/Zlib/XOR decompressor, `netcache/`, `collision/` SAT, `mesh/`, `tfc/`, and `audio/`.
- [`crates/immortal-net`](crates/immortal-net): Modular UE3 `bitstream/`, MCTS TCP `mcts/` (`tokens.rs`, `wire.rs`, `blobs.rs`, `frames/`, `gateway/`), and UDP `udp/` (`cpack_udp.rs`, `handshake.rs`, `packet.rs`, `control_msg.rs`, `marshal_pkg.rs`, `actor/`).
- [`crates/immortal-server`](crates/immortal-server): High-performance async game server daemon (`config.rs`, `combat/`, `physics.rs`, `world.rs`, `replication/`, `runtime/{champions,maps}/`, `server/`).
- [`scripts/dirtyroom`](scripts/dirtyroom): Isolated dirty-room reverse engineering & oracle scripts (used behind `agyis re` and `agyis oracle`).
- [`docs/dev/DIRTYROOM_GUIDE.md`](docs/dev/DIRTYROOM_GUIDE.md): BYOD Dirty-Room scaffolding & setup guide.
- [`docs/specs/CLEANROOM_LEDGER.md`](docs/specs/CLEANROOM_LEDGER.md): Generated Cleanroom Obligation Ledger compiled from `.agents/ledger/slices/*.json` via `python3 scripts/ci/generate_ledger.py`.
- [`docs/specs`](docs/specs): Formal markdown cleanroom specifications.

---

## ⚡ Verification & Toolchain Commands

All contributions and builds must satisfy project-native hermetic verification:

```bash
# 🧪 Run full Rust workspace & Python command test suites
cargo test --workspace
pytest .agents/commands/tests/

# 🩺 Code quality, formatting & crate DAG modularity gates
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all -- --check
python3 scripts/ci/check_modularity.py

# 📚 Build & test architectural documentation
mdbook build docs && mdbook test docs

# 🛡️ Regenerate & verify cleanroom specifications & typed obligation slices
python3 scripts/ci/generate_ledger.py
./agyis verify --spec
./agyis verify
```

---

## 🤝 Contributing & Community Governance

Project Immortal welcomes community contributions! To preserve our legal standing and cleanroom airlock:
1. All commits must be signed off (`git commit -s`) under the [Developer Certificate of Origin (DCO)](CONTRIBUTING.md#developer-certificate-of-origin-dco).
2. Contributors must sign the [Cleanroom Contributor Agreement](CONTRIBUTING.md#cleanroom-contributor-attestation) affirming zero access to leaked or proprietary source code.
3. Follow the [Code of Conduct](CODE_OF_CONDUCT.md) and [Contributing Guide](CONTRIBUTING.md).

For vulnerability disclosure, please see [SECURITY.md](SECURITY.md).
