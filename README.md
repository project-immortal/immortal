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
   - Binary disassembly, decompiler analysis (Ghidra, REA), and packet traces exist strictly in gitignored dirty-room sandboxes (`.rea/`, `dirty_room/`, `disassembly/`, `captures/`).
   - Cleanroom source code is authored exclusively by engineers implementing markdown specifications and protocol RFCs (`docs/specs/`).
3. **Typed Obligation Ledgers (`.agents/ledger/`)**:
   - Every protocol claim is tracked in `.agents/ledger/obligation_ledger.json` (and legacy `obligations.json` / `evidence_bundle.json`) backed by immutable SHA-256 digests of source binaries and captures. Verified via `./agyis verify`.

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
| [`crates/immortal-core`](crates/immortal-core) | **Apache-2.0 OR MIT** | Permissive dual license allows game constants, math primitives, and IDs to be used in any third-party tool or client. |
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
- **[G3] Baseline E2E Multiplayer Game (M6 Active — Flights 039–040 Live; Flight 041 Implemented)**:
  - Headless Wine retail server oracle (`ADOPT-09`), pure-Rust world-space SAT level collision (`ADOPT-01` + `WorldCollisionScene`), dual-stage hitboxes (`ADOPT-02`), and rooftop/heavy-wall physics (`ADOPT-03`).
  - **`CAP-05` Live Playable Retail Oracle (`45b442d`, [`docs/reports/CAP05_INTERACTIVE_ORACLE_REPORT.md`](docs/reports/CAP05_INTERACTIVE_ORACLE_REPORT.md))**: Captured live playable Fernando with 1st-person Flame Lance & all 5 base abilities (`LMB` `10774`, `RMB` `11059` `Default__TgDevice_ShieldFernando`, `Q` `11481`, `F` `10289`, `E` `13008` `Default__TgDevice_FernandoImmortal`), decoding `14,122 / 14,131` plaintext packets, `114` `NMT_MarshalPackage (0x27)` messages (`SEND_INVENTORY`, `COMBAT_MESSAGE`), and `106` `UActorChannel`s (`Ch 3..108`) with `0` leftover bytes.
  - **Flights 038–040 (Shipped & Live-Flown)**:
    - **Flight 038 (`5dbe054`)**: Initial 1st-person Flame Lance (`10774`) weapon replication, `ServerStartFire`/`ServerStopFire`, and item shop wiring (`ServerPurchaseItem`).
    - **Flight 039 (`fef3599`)**: All 12 `TgDevice` channel opens (`ch=48..56, 58..60`), `0x27` `NMT_MarshalPackage` `SEND_INVENTORY` (`0x94cac4e2`) & `COMBAT_MESSAGE` (`0xfc698645`) encoders, and live 1st-person Flame Lance in `Shootingrange_P`.
    - **Flight 040 (`87bd5cd`)**: Deferred `0x27` `SEND_INVENTORY` post-possession + first `ServerMove` triggering live `ATgPawn::ReceiveInventoryData` and all 5 `UIHudSkills` ability icons on pure-Rust `immortal-server`; live interactive playtest (`FLIGHT-040_immortal_interactive`, ~63k UDP 7777 packets archived) confirmed Flame Lance, Charge, and Fireball fire end-to-end with 100+ server-detected Flame Lance hits (`struck=true dmg=35.0`) and direct Fireball collisions (`ServerQueueProjectileExplode Other=DynamicChannel(4)`).
  - **Flight 041a/041b (Implemented & Unit/Real-UPK Verified — `226` Passing Rust Workspace Tests, `clippy -D warnings` Clean; Pending Live Client Playtest)**:
    - **Flight 041a**: Fixed 44-byte `COMBAT_MESSAGE` `BIN_BLOB` layout, unified archway damage replication (`Health(35)` + `r_CurrentPropValues[19](148)` + `ch=61 r_nHealthCurrent(135)` + `COMBAT_MESSAGE`), wired Fireball (`11481`, `rep=38`) & Charge (`10289`, `200.0` dmg), and added Flame Lance double-decrement/impact deduplication + delayed ammo regen (`0.55s`/`50ms`, RPCs `55`/`56`).
    - **Flight 041b**: Fixed 2-bit `TG_REP_DEVICE_STATE` enum serialization (`UByteProperty::NetSerializeItem` `0x1401f00f0` fixed-width `SerializeBits(appCeilLogTwo(Enum->Names.Num() - 1))` using raw `Enum->Names.Num()`: `TG_REP_DEVICE_STATE` `N=5 -> 2` fixed bits, `TG_EQUIP_POINT` `N=50 -> 6` fixed bits), replicated PRI Ultimate charge (`r_nRequiredUltimateCharge(66)=100`, `r_nUltimateCharge(67)=100`), wired `E` Immortal (`13008`, `ch=49`) buff/CC-immunity/4.0s expiry + recharge, and wired `RMB` Shield (`11059`, `ch=55`) deployable spawn (`TgDeploy_ShieldFernando`, `TgRepInfo_Deployable`, `TgEffectManager`) and idempotent teardown.
  - **Next**: Live interactive playtest of Flight 041a/041b, followed by `ServerPurchaseItem` (`Rep=165`) / `m_CardDeck` (`OBL-PROP-001`) and `ADOPT-04` Havok NavMesh.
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

    subgraph CleanroomSuite["Project Immortal Rust Workspace"]
        EXTRACT["crates/immortal-extract<br/>(LZO/Zlib UPK, TFC & Wwise Parser)"]
        CORE["crates/immortal-core<br/>(Types, Math, Champion Enums)"]
        NET["crates/immortal-net<br/>(UE3 Bunch Framing & Bitstream)"]
        SERVER["crates/immortal-server<br/>(Tokio Auth Gateway & UDP Game Daemon)"]
    end

    subgraph ClientRuntime["Paladins Client (Wine/Proton 9)"]
        CLIENT["ShippingPC-ChaosGame.exe"]
    end

    UPK --> EXTRACT
    TFC --> EXTRACT
    EXTRACT --> CORE
    CORE --> NET
    NET --> SERVER

    CLIENT -- "TCP/HTTP:9000 (Auth Handshake)" --> SERVER
    CLIENT -- "UDP:7777 (UE3 Bunches / Channel 0)" --> SERVER
```

- [`crates/immortal-core`](crates/immortal-core): Shared game types, champion IDs, math primitives, and constants.
- [`crates/immortal-extract`](crates/immortal-extract): Cleanroom UPK package parser and LZO/Zlib chunk decompressor.
- [`crates/immortal-net`](crates/immortal-net): UE3 bitstream parser, bunch serializer, MCTS two-step handshake, and auth gateway.
- [`crates/immortal-server`](crates/immortal-server): High-performance async game server daemon (Tokio).
- [`scripts/dirtyroom`](scripts/dirtyroom): Isolated dirty-room reverse engineering pipeline (`dirty` CLI, headless Ghidra pre-analysis, SQLite symbol/string/RTTI indexer).
- [`docs/dev/DIRTYROOM_GUIDE.md`](docs/dev/DIRTYROOM_GUIDE.md): BYOD Dirty-Room scaffolding & setup guide.
- [`docs/specs/CLEANROOM_LEDGER.md`](docs/specs/CLEANROOM_LEDGER.md): Cleanroom Obligation Ledger linking claims to immutable cryptographic evidence.
- [`docs/specs`](docs/specs): Formal markdown cleanroom specifications.

---

## ⚡ Verification & Toolchain Commands

All contributions and builds must satisfy project-native hermetic verification:

```bash
# 🧪 Run full workspace test suite
cargo test

# 🩺 Code quality & linting checks
cargo clippy
cargo fmt --check

# 🛡️ Formally verify cleanroom specifications & typed obligation ledgers
agyis verify --spec
agyis verify
```

---

## 🤝 Contributing & Community Governance

Project Immortal welcomes community contributions! To preserve our legal standing and cleanroom airlock:
1. All commits must be signed off (`git commit -s`) under the [Developer Certificate of Origin (DCO)](CONTRIBUTING.md#developer-certificate-of-origin-dco).
2. Contributors must sign the [Cleanroom Contributor Agreement](CONTRIBUTING.md#cleanroom-contributor-attestation) affirming zero access to leaked or proprietary source code.
3. Follow the [Code of Conduct](CODE_OF_CONDUCT.md) and [Contributing Guide](CONTRIBUTING.md).

For vulnerability disclosure, please see [SECURITY.md](SECURITY.md).
