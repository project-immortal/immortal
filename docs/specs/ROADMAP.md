<!-- SPDX-License-Identifier: Apache-2.0 -->
<!-- Copyright (c) 2026 Project Immortal Contributors -->
<!-- Governed by: Cleanroom Preservation Standard & Community IP Framework -->

# Project Immortal: Living Engineering Roadmap 🗺️🛡️

> *"I will not die, not yet, amigo!"* — Fernando (*Project Immortal*)

**Document Standard**: `SPEC-2026-IMMORTAL-ROADMAP-001`  
**Governing ADRs**: ADR-012 (Artifact-First Planning), ADR-014 (Product vs Project Bifurcation), ADR-015 (Clean-Room Verification), ADR-028 (Cleanroom Reconstruction)  
**Target Client**: *Paladins: Champions of the Realm* (UE3 64-bit `ShippingPC-ChaosGame.exe`, version `8.1.5839.0`)  
**Core Server Binary**: `crates/immortal-server` (Cleanroom Rust implementation on TCP 9000 & UDP 7777)

---

## 1. Executive Summary & Cleanroom Shield

Project Immortal is an independent, cleanroom game preservation suite and high-performance dedicated server emulator for *Paladins: Champions of the Realm*. The project decouples the unmaintained retail client from proprietary backend dependencies, ensuring long-term preservation, community hosting, and verifiable protocol determinism.

### The Cleanroom Boundary Invariant (INV-007)
All reverse engineering occurs in an isolated **Dirty Room** (`.dirtyroom/`), using automated Ghidra decompilation, REA inspection, and native `agyis re` / `agyis upk` / `agyis oracle` tooling. Zero proprietary game binaries, decompiled C++ snippets, or vendor assets are ever committed or tracked in the cleanroom repository. All server components are authored cleanly in Rust from typed specifications and validated via automated test gates (`cargo test --workspace`, `python3 scripts/ci/check_modularity.py`, `pytest .agents/commands/tests/`).

---

## 2. End-to-End Game Loop Architecture

The following macro topology defines the division of responsibility between the retail UE3 client and the cleanroom Rust server stack:

```mermaid
flowchart TD
    subgraph Client ["Client (ShippingPC-ChaosGame.exe - UE3)"]
        UI["Flash / Scaleform GFx UI (Main Menu, HUD, Loadouts)"]
        Engine["UE3 Simulation Core (PhysX, Animation Blending, Camera)"]
        CMcts["CMctsClient (MctsInterface.dll - Lobby State Machine)"]
        NetConn["UNetConnection (UDP Client Driver)"]
    end

    subgraph Server ["Server (immortal-server - Cleanroom Rust)"]
        Gateway["Auth Gateway (TCP 9000 - MCTS CMarshal Protocol)"]
        GameServer["Game Server Driver (UDP 7777 - CPack UDP Framing)"]
        Authority["Authoritative World & Actor Channel Replicator"]
    end

    UI -->|User Login / Menu Action| CMcts
    CMcts <-->|"TCP 9000: Handshake, OnLoginResponse, LaunchMapInstance"| Gateway
    CMcts -->|"Invokes UEngine::LoadMap (Travel)"| Engine
    Engine -->|"Spawns UNetConnection"| NetConn
    NetConn <-->|"UDP 7777: NMT_Hello / Challenge / Login / Welcome"| GameServer
    GameServer <-->|"Channel 2+ Bunches: Pawn Location, Velocity, Health"| Authority
    Authority <-->|"Replication Deltas & RPCs"| NetConn
    NetConn -->|"Authoritative Corrections"| Engine
    Engine -->|"Renders 3D World (Direct3D 11)"| UI
```

### Responsibility Matrix: Client vs. Server
| Domain | Client Responsibility | Server Responsibility (Cleanroom Authority) |
| :--- | :--- | :--- |
| **Presentation & UI** | Direct3D 11 rendering, Scaleform GFx menus, HUD, particle VFX, Vivox/Wwise audio. | Zero rendering. Pure protocol state machines and typed serialization. |
| **Input & Prediction** | Client-side input sampling (WASD/Mouse), immediate predictive motion, camera pitch/yaw. | Input validation, speed/bounds checking, authoritative position sync $(X, Y, Z)$. |
| **Lobby & Auth** | Manages Lobby States (`1 -> 2`); renders profile, champion masteries, and card loadouts. | Validates tickets on TCP 9000; transmits `OnLoginResponse`, inventory rowsets, and match tickets. |
| **Transport** | UE3 `UNetConnection` socket on UDP 7777; packs bunches and ACKs. | `CPack` framing, HMAC-SHA256 handshake verification, connection state tracking. |
| **World Simulation** | Local PhysX terrain collision, animation interpolation, ragdolls, sound dispatch. | Ultimate world authority: actor channels (Ch 2+), hitboxes, damage, cooldowns, projectile paths. |

---

## 3. Strategic Milestones & Chronological Timeline

```mermaid
timeline
    title Project Immortal Strategic Development Timeline (Target: 3-Month Standalone Drop-In + Long-Term Ascension)
    Milestone 0 : Cleanroom Tooling & Database : Headless Ghidra Pipeline : 356k Functions Indexed : Complete
    Milestone 1 : MCTS Auth & Lobby Unfreeze : TCP 9000 Gateway : Retail Main Menu Unblocked (Lobby State 2) : Complete
    Milestone 2 : Map Orchestration & Sandbox : 0x15c61937 + ChangeMap 1615 : LoadMap & Bringing World Shootingrange_P (Flight 035) : Complete
    Milestone 3 : UDP 7777 Protocol Driver : UNK-UDP-001/002/005 Closed : 7-Stage Bit-Packed Handshake & NMT_Welcome (24ms) : Complete
    Milestone 4 : Retail Captures & Protocol Analysis : CAP-00 to CAP-03 Quarantined : Opcode 0x2A & Dedicated 10-Byte Framing Solved : Complete
    Milestone 5 : Dedicated Server Codec & Replication : UNK-CRYPTO-001 Bounded/Archived : OBL-UDP-003/004 Verified Live in Flight 037 : Complete
    Milestone 6 : Combat, World SAT Collision & Oracle : CAP-05 Oracle & Flights 039-041 Live : Wave 1-4 Modularization Done & Flight 042 Next : Active
    Milestone 7 : Client Enhancement & Ascension : Meritocratic Progression : Neural Audio Restoration : Post-Gold
```

---

### Detailed Milestone Breakdown

#### Milestone 0: Cleanroom Tooling & Binary Intelligence ⚙️
- **Status**: **COMPLETE (Certified)**
- **Objectives**: Establish legal cleanroom barrier, index game symbols, and build non-invasive reverse engineering pipelines.
- **Key Deliverables**:
  - `scripts/dirtyroom/dirty`: Headless Ghidra decompilation, native `objdump` disassembler, SQLite indexer.
  - SQLite Database (`symbols/paladins_symbols.sqlite`): 356,819 functions, 817,179 strings, 848 RTTI classes indexed.
  - PCAP analysis tooling with non-interactive TShark extraction.
  - `CLEANROOM_LEDGER.md` & `DIRTYROOM_GUIDE.md` formal specifications.

#### Milestone 1: MCTS Authentication & Lobby Unfreeze 🔓
- **Status**: **COMPLETE (Verified on Live Retail Client)**
- **Objectives**: Emulate Hi-Rez MCTS TCP 9000 gateway to unfreeze the live retail client from the initial login screen into the 3D Main Menu.
- **Key Deliverables**:
  - `crates/immortal-net/src/mcts/gateway/`: Asynchronous Tokio TCP listener on port 9000.
  - `crates/immortal-net/src/mcts/{tokens.rs,wire.rs,blobs.rs,frames/}`: Authentic binary `CMarshalRow` encoder for `PLAYER_SVC_USER_LOGIN_RESPONSE` (`0x7a4036ab`).
  - Champion roster unlocking (Fernando, Cassie, Viktor) and weapon device inventories.
  - **Live Verification**: Retail client successfully logs in and renders the full interactive 3D Main Menu (`LobbyMapV4_P` in Direct3D 11 under GE-Proton9-15) with active "PLAY" button and unlocked champions.

#### Milestone 2: Map Instance Orchestration & Sandbox Travel 🏝️
- **Status**: **COMPLETE (Verified on Live Retail Client in Flight 035)**
- **Objectives**: Direct the live retail client from Lobby State 2 / Gazebo into the Shooting Range sandbox (`Shootingrange_P`) on UDP 7777.
- **Key Deliverables**:
  - `MAP_INSTANCE_ASSIGNED` (`0x15c61937` with Table `1583`, Token `2287`, Token `588`, Token `682 = 1615`, Token `685`), `LaunchMapInstance` (`0x4bee2ed8`), and `ChangeMap` (`0x847de68b`).
  - Post-login `0x07FE` (`2046`-byte) zero-length chunk framing in `crates/immortal-net/src/mcts/gateway/`.
  - **Flight 035 Verification (`7a15b5d`)**: Verified `LOBBY_MENU (+30.62s)` -> `GAZEBO (+35.22s)` -> `ReceiveChangeMap: mapGameId 1615` -> `Welcomed by server (Level: Shootingrange_P, Game: TgGame.TgGame_Paladins_ShootingRange)` -> `LoadMap: 0.0.0.0:7777/Shootingrange_P?...` -> `Bringing World shootingrange_p.TheWorld up for play (1143)` (`38.93s`, exit `0`, zero `NetComeGo: Close`).

#### Milestone 3: UDP 7777 Protocol Handshake & Connection Driver 📡
- **Status**: **COMPLETE (Verified in Flight 035 — `UNK-UDP-001`, `UNK-UDP-002`, `UNK-UDP-005` Closed)**
- **Objectives**: Establish cleanroom UE3 bit-packed network connection driver handling the complete Paladins UDP 7777 Control Channel handshake.
- **Key Deliverables**:
  - `crates/immortal-net/src/bitstream/`: Cleanroom LSB-first `BitReader`/`BitWriter` (`u64`-safe `SerializeInt`/`WriteIntWrapped` across `MAX_PACKET_BITS = 4608` 13b/12b boundaries, stop-bit framing, `FString`, and signed `i32` `%d` `ue3_handshake_crc` over UTF-16LE `0x04C11DB7`).
  - `crates/immortal-net/src/udp/`: Authentic `Ue3Packet`, `Bunch`, `Ue3ChannelType` (`1..=5`), `NMT_*` (`0x00..=0x20`), and 7-stage `ControlChannelHandshake` (`0x1A -> 0x1B -> 0x1C -> 0x1D -> 0x20 -> 0x1F(0) -> 0x00 -> 0x03 -> 0x04/0x05 -> 0x01 -> 0x09`).
  - `crates/immortal-server/src/server/`: Packet-atomic staged handshake driver with 10-bit modular `in_reliable_ctrl` ordering, ACK piggybacking, pure-ACK storm suppression, bounded session table (`MAX_SESSIONS = 1024`), and Flight 034 golden loopback integration tests (`cargo test --workspace` passing).
  - **Flight 035 Live Verification**: Entire 7-stage handshake completed in `24 ms` (`06:28:37.192Z -> .216Z`) with exact `appStrCrc` match (`3997711111`), 159-byte 12-bit `NMT_Login` decode, and bare `NMT_Welcome`.
  - **Carry-Forward Discovery to M4**: Post-`Bringing World`, the client emits Control Channel opcode `0x2A` prior to/alongside `NMT_Join`; visual 3D Shooting Range rendering awaits `0x2A` + `NMT_Join` + `UNK-UDP-004` (`UActorChannel` `PlayerController`/Pawn camera spawn) + post-`Bringing World` render settle in `flight.py`.

#### Milestone 4: Retail Capture Preservation & Protocol Forensics 🛡️
- **Status**: **COMPLETE (Verified against CAP-00 through CAP-03)**
- **Objectives**: Preserve live retail dedicated-server UDP & MCTS captures, isolate network traces via cgroup `nflog:42`, solve Opcode `0x2A` (`NMT_MapLoaded`), and prove the 10-byte framing protocol.
- **Key Deliverables**:
  - **Retail Preservation Captures Quarantined**: `CAP-00` (Shooting Range), `CAP-01` (Bot Siege on Celestial Fortress), and `CAP-03` (Custom 1v1 Baseline on Jaguar Falls) captured cleanly without host data leak.
  - **Opcode `0x2A` (`NMT_MapLoaded`) & Transport Forensics**: Formally documented in [`docs/reports/FLIGHT036_STATIC_RECONNAISSANCE_REPORT.md`](../reports/FLIGHT036_STATIC_RECONNAISSANCE_REPORT.md) and [`docs/reports/CAP03_FRAMING_INVESTIGATION_REPORT.md`](../reports/CAP03_FRAMING_INVESTIGATION_REPORT.md).
  - **Dedicated Server 10-Byte Outer Framing**: Proved Layer A (unsequenced `0x0010` handshake & PMTU) and Layer B (sequenced `0x0001` outer header; the earlier Seq 1 6-byte session token barrier claim was retracted under `PSL-INV-012` / `#42` after proving TX/RX Salsa20 keystream reuse over 6 zero bytes of `PComNetConn`).

#### Milestone 5: Dedicated-Server Codec Convergence & Actor Replication ⚔️
- **Status**: **COMPLETE (Verified Live in Flight 037 — `OBL-UDP-003` & `OBL-UDP-004` Satisfied)** *(`UNK-CRYPTO-001` Mathematically Bounded / Archived; `OBL-PROP-001` combat progressed through M6 Flights 038–041, item shop/deck open)*
- **Objectives**: Extend UE3 bitstream codec with bit-exact `UActorChannel`, `UPackageMap`, and `FClassNetCache` serialization (`UACTOR_CHANNEL_WIRE_SPEC.md`), replace simulated actor replication in `crates/immortal-server`, and verify live 3D Shooting Range spawn, archway Fernando rendering, and playable `PlayerWalking` (`Hard(915)`) possession.
- **Key Deliverables**:
  - **Cleanroom Wire Specification (`UACTOR_CHANNEL_WIRE_SPEC.md`)**: Published [`docs/specs/UACTOR_CHANNEL_WIRE_SPEC.md`](UACTOR_CHANNEL_WIRE_SPEC.md) with `CAP-04` (`EV-PCAP-004`, `3,898/3,898` UDP 7000 packets, `91/91` S->C channels, `907/907` S->C & `2,785/2,785` C->S bunches, `0` errors) S->C HUD/state RPCs (`ClientSetHUD`, `ClientSetSecondaryHUD`, `ClientGotoState` FNames `920`/`915`) and C->S inbound RPCs (`ServerSetSpectatorLocation`, `ServerUpdateCamera`, `ServerViewSelf`, `ServerUpdateLevelVisibility`, `ServerAcknowledgePossession`, `ServerMove`, `DualServerMove`).
  - **Flight 037 Verified Live (`32de2e0`, `OBL-UDP-003` & `OBL-UDP-004` Satisfied)**: Cleanroom Rust `FClassNetCache` / `UActorChannel` codec (`immortal-extract` + `immortal-net` + `immortal-server`) verified live in `46.43s` (`0/50` diagnostics): `9` `UActorChannel` opens (`ch=3, 4, 5, 45, 46, 57, 61, 80, 81`) + `3` follow-ups accepted with `0` errors on retail `8.1.5839.0`; archway Fernando (`ch=4`, `ch=45` `TgEffectManager`, all `10` `r_CurrentPropValues`, all `11` `r_EquipDeviceInfo`, `ch=61` bot PRI) rendered visually; playable Fernando (`ch=5`) possessed in `PlayerWalking` (`Hard(915)`) via `ServerAcknowledgePossession(DynamicChannel(5))`, streaming `465` live `ServerMove`s grounded at `(-224.0, 0.0, 195.0)` (`phys=1`, `0` corrections) with `+4600/4600` HP HUD, crosshair, and `500` credits.
  - **`OBL-PROP-001` Narrowed to Shop/Deck**: `ServerMove` (`Rep=65`) was verified live in Flight 037; 1st-person `TgDevice` opens, `0x27` `SEND_INVENTORY`, and live ability firing were verified in M6 (`CAP-05` + Flights 038–040), Flight 041 (`7836d9c`) live-verified full MCTS input & 5-ability combat parity, and only `ServerPurchaseItem` (`Rep=165`) / `m_CardDeck` remain open.
  - **`UNK-CRYPTO-001` Mathematically Bounded / Archived (`#42`)**: Static RE (`ShippingPC-ChaosGame.exe`) proved `?exudp=2` (`CPackUdp`) uses RFC 5114 2048-bit ephemeral DH + identical TX/RX `Salsa20` + 16B `AES-MAC` (`CAP-03` Frame 14612 XOR Frame 14613 = `000000000000...`, retracting the false Seq 1 session token barrier claim). Offline decryption of `CAP-01`/`CAP-03` is mathematically impossible; superseded by plaintext `?exudp=0` + `ADOPT-09` local Retail Oracle.
  - **Obligation Ledger Realignment (`PSL-INV-012`)**: Updated [`docs/specs/CLEANROOM_LEDGER.md`](CLEANROOM_LEDGER.md) (`EV-PCAP-004` & `EV-LOG-007` registered; `OBL-UDP-003` / `OBL-UDP-004` Flight 036 Core Verified Live with M6 follow-ups explicitly tracked; `UNK-CRYPTO-001` Mathematically Bounded / Archived; `OBL-PROP-001` Open).
  - **Tempest Architectural Exploration**: Quarantined `LowRezStudio/Tempest` (GPL-3.0) and authored [`docs/reports/TEMPEST_COMPARATIVE_ARCHITECTURAL_REPORT.md`](../reports/TEMPEST_COMPARATIVE_ARCHITECTURAL_REPORT.md) and [`docs/specs/TEMPEST_ADOPTION_LEDGER.md`](TEMPEST_ADOPTION_LEDGER.md) with 12 adoption specifications (`ADOPT-01` to `ADOPT-12`).
  - **Rule Enforcement**: Codified `PSL-INV-012` (Anti-Guess, Absolute Truth & Zero-Facade Invariant) in `AGENTS.md`.

#### Milestone 6: Combat Authority, World SAT Collision & Retail Oracle 🏆
- **Status**: **ACTIVE (Current Milestone — Target: Month 2.5–3)**
- **Objectives**: Implement authoritative combat mechanics for Fernando, extract pure-Rust SAT collision from UPK levels (`ADOPT-01`), deploy the Headless Wine Retail Dedicated Server Oracle (`ADOPT-09`), and implement dual-stage hitboxes (`ADOPT-02`, `ADOPT-03`).
- **Landed M6 Foundations**:
  - **ADOPT-09: Headless Wine Dedicated Server Oracle**: `scripts/dirtyroom/patch_server_binary.py` (`SEEKFREE_OFFSET = 0xD19C23`, `HOOK_OFFSET = 0xD1A9DF`, `CAVE_OFFSET = 0x24628A0` setting `GRHIShaderPlatform = 3` and calling `CTgAssemblyManager::LoadFile`, `DYNAMIC_BASE = 0`) + `.agents/commands/oracle.py` (`unset DISPLAY`, isolated `.dirtyroom/oracle/runtime/Binaries/Win64/ShippingPC-ChaosGame-Server.exe`). Verified live via `agyis oracle test` (`6/6` milestones, UDP `127.0.0.1:7000` bound in `13.5s` on `SG_JaguarFalls_Rework_P` and `14.5s` on `Shootingrange_P`; `pytest .agents/commands/tests/`: `77 passed`).
  - **ADOPT-01: Server Physical World Collision Extractor**: Fixed `ObjectExport` `TArray<i32>` `generation_net_object_count` desync (`0` `UnknownExport_` across `FERNANDO_ASSETS_SF.upk`, `DEVICE10774_ASSETS_SF.upk`, `Shootingrange_Collision.upk`, `SG_JaguarFalls_Rework_P.upk`, `SG_StoneKeep_P.upk`), implemented `FPropertyTag` deserialization in `crates/immortal-extract/src/property.rs`, and implemented `UBrushComponent` / `URB_BodySetup` `ConvexHull` + pure-Rust SAT `raycast` / `sphere_sweep` / `contains_point` in `crates/immortal-extract/src/collision/` (`413` convex hulls across 6 real UPKs pass `validate_closure(0.1)`).
  - **ADOPT-02 / ADOPT-03: Dual-Stage Hitboxes & Rooftop/Heavy-Wall Physics**: Implemented `crates/immortal-server/src/combat/` (`hitbox.rs`, `abilities.rs`: `CylinderHitbox`, `HeadHitbox` `b_head`, `normalize_head_to_cylinder`, Fernando Flame Lance cone, 4000 HP `ShieldBarrier`, Fireball, Charge, Immortal aura clamp) and `crates/immortal-server/src/physics.rs` (`SurfaceInteraction`, `STEEP_SURFACE_COS_45`, `m_bCanBaseOn` heavy-wall invariant), exported from `immortal-server`.
  - **Flight 037 Live World-Space Collision & Movement Authority (`32de2e0`)**: Added `RF_HAS_STACK` `FStateFrame` skipping (`crates/immortal-extract/src/property.rs`), `extract_world_collision` translating `90/90` `Shootingrange_Collision.upk` `BlockingVolume` hulls by outer actor `Location` (`crates/immortal-extract/src/collision/`), and `WorldCollisionScene` (`crates/immortal-server/src/world.rs`) wiring `resolve_player_move` (`ADOPT-01`/`ADOPT-03`) and `evaluate_flame_lance_attack` (`ADOPT-02`) into the live `ServerMove` / `ClientAckGoodMove` / `ShortClientAdjustPosition` loop (`465` live `ServerMove`s grounded at `(-224.0, 0.0, 195.0)`, `0` corrections).
  - **PR #4 (`c73d9ea`, Closes #3) — `immortal-upk` CLI & `agyis upk`**: Added standalone `immortal-upk` inspection CLI in `crates/immortal-extract`, `agyis upk` workspace extension, and updated the Layer 3 RE skill.
  - **Flight 038 (`5dbe054`) & `CAP-05` Live Playable Retail Oracle (`45b442d`, [`docs/reports/CAP05_INTERACTIVE_ORACLE_REPORT.md`](../reports/CAP05_INTERACTIVE_ORACLE_REPORT.md))**: Flight 038 landed initial 1st-person Flame Lance (`TgDevice` `10774`) weapon replication, live combat RPCs (`ServerStartFire` / `ServerStopFire`), and `ServerPurchaseItem` shop wiring. Subsequently, `CAP-05` captured live playable Fernando with 1st-person Flame Lance and all 5 base abilities (`LMB` `10774`, `RMB` `11059` `Default__TgDevice_ShieldFernando`, `Q` `11481`, `F` `10289`, `E` `13008` `Default__TgDevice_FernandoImmortal`) on the Retail Oracle (`14,122 / 14,131` decoded plaintext packets, `24,056` bunches, `106` `UActorChannel`s `Ch 3..108`, and `114` `NMT_MarshalPackage (0x27)` messages including `SEND_INVENTORY (0x94cac4e2)` and `102` `COMBAT_MESSAGE (0xfc698645)` packets with `0` leftover bytes) and deployed the mdBook.
  - **Flight 039 (`fef3599`) & Flight 040 (`87bd5cd`) — Live-Flown 5-Ability HUD & Combat Verification**: Flight 039 opened all 12 `TgDevice` channels (`ch=48..56, 58..60`), implemented `0x27` `NMT_MarshalPackage` `SEND_INVENTORY` (`0x94cac4e2`) & `COMBAT_MESSAGE` (`0xfc698645`) encoders, and verified live 1st-person Flame Lance in `Shootingrange_P`. Flight 040 deferred `0x27` `SEND_INVENTORY` post-possession + first `ServerMove`, triggering live `ATgPawn::ReceiveInventoryData` and rendering all 5 `UIHudSkills` ability icons on pure-Rust `immortal-server`; live interactive playtest (`FLIGHT-040_immortal_interactive`, ~63k UDP 7777 packets archived) confirmed Flame Lance (`10774`), Charge (`10289`), and Fireball (`11481`) fire end-to-end with 100+ server-detected Flame Lance hits (`struck=true dmg=35.0`) and direct Fireball collisions (`ServerQueueProjectileExplode Other=DynamicChannel(4)`).
  - **Flight 041 (`7836d9c`) — Live-Verified Full MCTS Input, Burn DoT, Stationary Shield & `E` Immortal**:
    - *Flight 041a–041b (Damage, Ammo Regen, Ultimate HUD, `E` Immortal & `RMB` Shield)*: Fixed 44-byte `COMBAT_MESSAGE (0xFC69_8645)` `BIN_BLOB` layout (`CAP-05` + `ShippingPC-ChaosGame.exe` `FUN_140d813f0`, `FUN_141576bf0`, `FUN_141564fd0`, `FUN_141673a50`), unified archway damage replication (`ch=4` `Health(35)` + `r_CurrentPropValues[19](148)` + `ch=61` `r_nHealthCurrent(135)` + `COMBAT_MESSAGE`), wired Fireball (`ch=50`, `11481`, `450` dmg, `rep=38`) & Charge (`ch=51`, `10289`, `200.0` dmg), deduplicated Flame Lance (`ch=48`, `10774`) ammo/impact + delayed ammo regen (`0.55s`/`50ms`, RPCs `55`/`56`), fixed 2-bit `TG_REP_DEVICE_STATE` (`UByteProperty::NetSerializeItem` `0x1401f00f0` fixed-width `SerializeBits(appCeilLogTwo(Enum->Names.Num() - 1))` using raw `Enum->Names.Num()`: `N=5 -> 2` fixed bits, `TG_EQUIP_POINT` `N=50 -> 6` fixed bits), replicated PRI Ultimate charge (`66`/`67`), and wired `E` Immortal (`13008`, `ch=49`) & `RMB` Shield (`11059`, `ch=55`) deployables (`Default__TgDeploy_ShieldFernando`, `Default__TgRepInfo_Deployable`, `Default__TgEffectManager`, idempotent reliable `CLOSE` teardown).
    - *Flight 041i (`89d4a60`, MCTS Input Unlock)*: Post-`ChangeMap` `QueueState` cache-breaker `434 -> 435 -> 434` (`QueueState = 8` exiting `{7, 9}` in `UTgPlayerInput::IsInputTypeAllowed` `0x14117b510`), unlocking full `WASD`/mouse/`ESC` under normal MCTS (`agyis game start`), plus dynamic `ch=5` `r_bIsInItemShop` (`rep=109`) & GRI `r_bCanSpoolUlt`/`r_bUltimatesLocked`.
    - *Flight 041j (`5fe5ff3`, Burn DoT & Live-Match GRI)*: Retail `40` burn DoT every `0.4s` for `1.6s` (`4` ticks = `160` burn) via Channel 0 `0x27` `COMBAT_MESSAGE` drained in both `tick_active_sessions()` and `handle_datagram()`, plus GRI `r_eGameTimerState=3`, `r_nMissionTimerStateChange=7`, `r_bIntroPlayed=true`, `r_bAllowPlayerMountingAlways=true`, `r_fMissionTime=14400.0`, `r_fMissionRemainingTime=14400.0`.
    - *Flight 041k (`ef4f3f3`, GRI `r_bIsMission=false` & Stationary Shield Fix)*: Cleared `r_bIsMission` (`rep=181`, `ATgRepInfo_Game + 0x31a & 1`), set `r_nGlobalLoadoutChangeOverride=1` (`rep=94`) & `r_nGlobalItemPurchaseOverride=1` (`rep=95`), and replicated `ch=46` `TgEffectManager.r_ManagedEffectList[0]` (`rep=25`, `117` bits, `nEffectGroupID=64022`) on Shield start/stop/Mount-cancel so stationary Shield stays locked forward.
    - *Flight 041l (`7836d9c`, `E` Immortal `PowerPool` Unlock & Recharge)*: Synchronized `ch=5` `r_CurrentPropValues[2]` (`PROP_IDX_POWER_POOL`, read by `ATgPawn::GetPowerPool()` `0x14121d180` against `GetMaxPowerPool()` `r_CurrentPropValues[1]=100.0` and `GetCost()=100.0`) with `ch=80` `PRI.r_nUltimateCharge` on spawn (`100.0`), Immortal cast (`0.0`), and passive/damage recharge (`0.0 -> 100.0`).
    - *Live-Verified Gameplay*: Normal MCTS boot with full `WASD`/mouse/`ESC`, Flame Lance (`35`/tick + `-2` ammo + delayed regen + `40` burn DoT), Fireball (`450`), Charge (`200`), floating damage numbers & dummy HP drain/respawn, stationary & moving `RMB` Shield + Mount cancel, `Shift` Mount/dismount, and `E` Immortal cast (`100% -> 0%` + AoE ring + CC-immune glow + recharge via damage/passive).
- **Remaining M6 & G4 Targets (Medium Resolution)**:
  - **Landed Waves 1–4 — Core File Modularization, Entity Catalog & Cleanroom Automation (`PSL-INV-008`)**:
    - *Wave 1 (`immortal-core` + `immortal-entities`)*: Modularized `crates/immortal-core/src/{constants,ids,math,modifiers}.rs` (`StatModifiers`, `PresetKind`, typed newtype IDs) and introduced `crates/immortal-entities` with `build.rs` compile-time sorted auto-discovery (`champions/`, `items/`, `maps/`, `presets/`), `validate_unique_ids()`, `EffectiveKit::resolve`, `retail-8-1` default baseline, and opt-in `jimhas-op-fernando` preset stub.
    - *Wave 2 (`immortal-extract` + `immortal-net`)*: Split `immortal-extract` into `collision/`, `netcache/`, `mesh/`, `tfc/`, `audio/`, `bin/immortal_upk/` and `immortal-net` into `bitstream/`, `mcts/{tokens,wire,blobs,frames,gateway}`, and `udp/{actor,control_msg,control_types,cpack_udp,crypto,handshake,marshal_pkg,packet,pcom_prefix}`.
    - *Wave 3 (`immortal-server`)*: Split `immortal-server` into `config.rs` (`SessionConfig::resolve_kit`), `combat/`, `replication/{actors,dispatch,legacy,session,shop,schemas,writers,tests}`, `runtime/{champions/fernando,maps/shooting_range}`, and `server/{framing,pcom,runtime,session,upk_cache}` (`240` passing Rust workspace tests, `9` local BYOD-gated ignored).
    - *Wave 4 (Ledger Slices, Modularity Gate, Swarm Isolation & Docs)*: Modularized `.agents/ledger/slices/*.json` + `python3 scripts/ci/generate_ledger.py`, added `python3 scripts/ci/check_modularity.py`, added `--state-dir`/`--port-offset` swarm isolation across `.agents/commands/` (`pytest .agents/commands/tests/`), and scrubbed host paths.
  - **Flight 042 — Combat Audio, VFX, Voice Lines, 3P Ult & Portrait Polish**: Replicate Immortal 3rd-person camera/animation + voice line (`ch=46` `TgEffectManager.r_ManagedEffectList` + pawn flash/VO), damage hit-confirm audio & Fireball/Charge collision SFX/VFX (`r_nFlashEvent`/`r_vFlashLocation`/`r_pFlashTarget`), bottom-left HUD portrait (`TgRepInfo_TaskForce`), and VGS menu exit handling.
  - **Opt-In "Jimha's OP Fernando" Balance Preset (`--preset jimhas-op-fernando`)**: Declarative preset definition (`crates/immortal-entities/src/presets/jimhas_op_fernando.rs`), `EffectiveKit` scaling (`+5400` HP, `1.5x` speed, `0.75` CDR, `3.0x` damage/burn, `400` bonus ammo, `40,000` shield HP, `infinite_shield`, `zero_cooldowns`), and `--preset` / `IMMORTAL_PRESET` CLI wiring landed in Wave 1/3 (preserving `retail-8-1` parity by default); live-match shield reflect / extended runtime tuning integrates with Flight 042+.
  - **`OBL-PROP-001` Shop/Deck Completion & `ADOPT-04` Havok NavMesh**: Capture/wire `ServerPurchaseItem` (`Rep=165`) and talent/loadout card `SEND_INVENTORY` rows (`m_CardDeck`), parse `TAG0` NavMesh from `Shootingrange_P.upk` / `SG_JaguarFalls_Rework_P.upk` / `SG_StoneKeep_P.upk` (`crates/immortal-extract/src/navmesh.rs`), and add bot pathfinding (`crates/immortal-server/src/ai.rs`).
  - **G4/M6 Metadata Cross-Reference (`https://paladinscat.com`)**: Use [`https://paladinscat.com`](https://paladinscat.com) as the primary community reference for updated Paladins champion, card, item, and balance data during G4 catalog construction and M6 gameplay tuning. Under `PSL-INV-012`, **local UPK and Retail Oracle (`ADOPT-09`) binary ground truth remains authoritative** whenever community documentation diverges from the shipped `8.1.5839.0` assets or server behavior.

#### Milestone 7: Client Enhancement, Meritocratic Progression & Eternal Preservation 🌟
- **Status**: **LONG-TERM VISION (Post-Drop-in Server / Ascension Phase)**
- **Objectives**: Elevate Project Immortal beyond dedicated server preservation into an enhanced, completely de-monetized, community-governed master edition of *Paladins: Champions of the Realm*.
- **Key Deliverables**:
  - **7.1 100% De-Monetized Meritocratic Progression Architecture**:
    - **Liberation from Predatory Microtransactions**: Complete eradication of loot chests, battle passes, crystal currencies, and FOMO monetization models.
    - **100% Cosmetic Catalog Availability**: All 60+ champions, hundreds of skins (Obsidian, Cosmic, Mastery, Event, and Crossover variants), weapon models, mounts, announcer packs, sprays, avatars, loading frames, and titles are unlockable exclusively through in-game gameplay, champion mastery tiers (Levels 1–100+), account prestige, and skill achievements.
    - **Cleanroom MCTS Inventory Emulation**: Cleanroom emulation of MCTS inventory tokens (`PLAYER_SVC_USER_LOGIN_RESPONSE`, `INVENTORY_ROWSET`, `0x7a4036ab`) driven by a local SQLite progression profile. The client natively unlocks and displays equipment without client binary patching.
  - **7.2 Neural Audio Restoration & Missing Voice Line Synthesis**:
    - **The Legacy Audio Void**: Retail client execution reveals persistent `AkAudioDevice` warning logs (`AkEvent: Knight_TR_BehindUs_Play failed to post`) where older champion skins and legacy voice packs lack audio assets for newer VGS commands (e.g. `[VB*]` series: *"Enemies behind us!"*), directed death/taunt reactions, or contextual map pings.
    - **Zero-Shot / Few-Shot Neural Voice Pipeline**: Utilizing cleanroom-extracted Wwise acoustic datasets (`.wem` / `.bnk` in UPKs) as authentic voice models, generate the missing voice lines matching the exact timbre, resonance, accent, and dramatic cadence of the original voice actors (e.g., Fernando, Cassie, Evie, Mal'Damba).
    - **Non-Invasive SoundBank Injection**: Package synthesized lines into cleanroom drop-in Wwise SoundBanks (`.bnk` / `.pck`) without touching game executables, delivering 100% complete voice coverage for every champion skin and announcer in the game.
  - **7.3 `CAP-04` Unencrypted Oracle Blind-Test Matrix**:
    - Formal ground-truth validation benchmark using unencrypted `?exudp=0` captures from the local headless Wine Retail Oracle (`ADOPT-09`, superseding encrypted `?exudp=2` `CAP-03` payloads archived under `UNK-CRYPTO-001`):
      - **Blind Test 1 (Fernando Talent Identification)**: Cleanroom `ActorBunchCodec` must deterministically identify the selected Talent from unencrypted `UActorChannel` replication bunches.
      - **Blind Test 2 (In-Match Economy & Item Upgrades)**: Exact deduction of item purchases (`ServerPurchaseItem`) and credit costs from unencrypted replication bunches and RPCs (`OBL-PROP-001`).
      - **Blind Test 3 (Custom Room Parameters & Passwords)**: Deterministic extraction of custom match configuration parameters from MCTS TCP `MLS_CustomLobby` payloads (room password, spectator password, draft style, bot difficulty, region routing).
  - **7.4 Community Sovereignty & Custom Content**:
    - Native offline play support and LAN peer discovery.
    - Community server hosting with custom balance patch definitions, mutator presets, and map rotation governance.
    - Built-in replay streaming and match analysis integration.

---

## 4. Technical Roadblocks & De-risking Matrix

Cross-referenced with [`docs/specs/TECHNICAL_ROADBLOCKS.md`](TECHNICAL_ROADBLOCKS.md):

| Risk ID | Technical Challenge | Likelihood | Impact | Concrete De-risking Strategy |
| :--- | :--- | :---: | :---: | :--- |
| **RB-01** | Cryptographic Session Validation | Low | High | **Resolved**: Handshake bypass verified; session tickets validated locally via HMAC-SHA256. |
| **RB-02** | MCTS Packet Framing & Desync | Medium | High | **Resolved**: Header size checks and uncompressed CMarshal row parsing implemented. |
| **RB-03** | Actor Bunch Bitstream Packing | High | Critical | Synthetic bitstream conformance suite (`crates/immortal-net/tests/conformance_replay_test.rs`). |
| **RB-04** | Scaleform UI Travel Callbacks | Medium | Medium | Automated UI event probing and MCTS dispatch simulation in dirtyroom. |
| **RB-05** | Movement Jitter & Latency Desync | High | Medium | Standard client prediction with server error-decay smoothing and snapshot interpolation. |
| **RB-06** | UPK Skeletal Mesh / Texture Format | Medium | Medium | **Open / Partial**: UPK headers/chunks, `FPropertyTag` (`property.rs`), `UBrushComponent`/`URB_BodySetup` SAT collision (`collision/`), and glTF 2.0 writer exist, but real UE3 `USkeletalMesh` (`FStaticLODModel`) and `UTexture2D` UPK payload parsing remain incomplete. |

---

## 5. Living Governance & Verification Standard

Every milestone and pull request must satisfy the project's **Universal Automated Verification Standard** before landing:
1. **Automated Verification Contract (INV-001)**: `cargo test --workspace`, `python3 scripts/ci/check_modularity.py`, and `pytest .agents/commands/tests/` must exit `0`.
2. **Formatting & Linter Hygiene**: `cargo fmt --all -- --check` and `cargo clippy --workspace --all-targets -- -D warnings` must succeed with zero diagnostics.
3. **Documentation Sync**: `mdbook build docs && mdbook test docs` must succeed without broken includes, broken local hrefs, or failing doc tests.
4. **End-to-End Flight & Cleanroom Dual-Auditor Gate (INV-008)**: Automated flight validation (`agyis flight --target range --timeout 120`), `python3 scripts/ci/generate_ledger.py`, `agyis verify --spec`, `agyis verify`, `agyis audit aff --tests`, and independent verification by `1x`-quota built-in `[AGYIS-ROLE: reviewer]` and `[AGYIS-ROLE: auditor]` (`research`/`self`) prior to release.
