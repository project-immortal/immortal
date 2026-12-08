<!-- SPDX-License-Identifier: Apache-2.0 -->
<!-- Copyright (c) 2026 Project Immortal Contributors -->
<!-- Governed by: Cleanroom Preservation Standard & Community IP Framework -->

# The Critical Mass Horizon: When & How We Fan Out 🎯🤝

> *"I will not die, not yet, amigo!"* — Fernando (*Project Immortal*)

**Document Standard**: `SPEC-2026-IMMORTAL-COMMUNITY-SCALE-001`  
**Operational Regime**: Track C (Cockpit Flight Direction / Community Scaling Framework)  
**Governing ADRs**: ADR-012 (Artifact-First Planning), ADR-014 (Product vs Project Bifurcation), ADR-015 (Clean-Room Verification), ADR-028 (Cleanroom Reconstruction)

---

## 1. Executive Vision: The Soul of the Project

*Paladins: Champions of the Realm* holds a unique place in the hearts of competitive gamers, game preservationists, and the core engineering team. Having grown up playing the game together through youth and adulthood, the contributors share a deep, personal commitment to ensuring that *Paladins* remains perpetually playable, decentralized, and free from proprietary vendor obsolescence.

A frequent and natural question is:  
**"When do we hit critical mass — the inflection point where we can involve the entire team and open community for massive, repetitive, parallel development?"**

This document formalizes that roadmap transition: defining the exact technical preconditions for critical mass, decomposing the parallel workstreams, and establishing the mobilization protocol.

---

## 2. The Two-Phase Trajectory of Game Preservation

In cleanroom emulator and server preservation projects (such as Dolphin, TrinityCore, or City of Heroes), development follows a two-phase trajectory:

```text
[Phase 1: The Monolithic Pioneer Tunnel]  ──► [CRITICAL MASS] ──► [Phase 2: The Parallel Assembly Line]
 • 1-2 core architects                       "First Playable"       • 20+ core devs & community contributors
 • Reverse engineering opaque protocols      Fernando walks/shoots  • Modular Champion Factory (~59 heroes)
 • Unraveling crashes & bitstreams           in 3D sandbox          • Map extraction & Card databases
 • High risk of Brooks's Law bottleneck                             • Zero merge conflicts / High throughput
```

### Phase 1: The Monolithic Pioneer Tunnel (Milestones 0 – 3)
During initial reverse engineering, adding dozens of contributors creates friction (Brooks's Law). The team must first decode obscure binary wire codecs, uncompress MCTS tables, parse custom UE3 bitstream bunches, and isolate crash dumps. Context must stay razor-focused.

### The Inflection Point: Critical Mass (Milestone 4)
The inflection point occurs the exact moment the server achieves **"First Playable"** in the 3D Shooting Range sandbox. Once one complete champion (Fernando) walks, shoots, and triggers abilities on authoritative server actor channels without crashing, the architecture shifts from **deep protocol pioneering** into **wide, modular implementation**.

### Phase 2: The Parallel Assembly Line (Milestones 5 – 6)
With the foundation locked and verified, the codebase fractures into independent, modular units. Contributors can claim individual champions, cards, or maps and deliver them in parallel without merge conflicts or protocol breakage.

---

## 3. The Three Preconditions for Critical Mass

We formally declare Critical Mass and initiate wide team mobilization when all three preconditions are satisfied:

```mermaid
flowchart LR
    A["1. Deterministic Sandbox Boot<br/>(Shootingrange_P on UDP 7777)"] --> D{"CRITICAL MASS<br/>ACHIEVED (Flight 041+)"}
    B["2. Modular Entity & Runtime Scaffold<br/>(immortal-entities + EffectiveKit)"] --> D
    C["3. Fernando Golden Reference<br/>(Walk, 5 Abilities, Mount, Burn DoT)"] --> D
    D --> E["Parallel Champion Factory<br/>& Community Mobilization"]
```

1. **Deterministic 3D Sandbox Boot (Achieved — Flights 035–041)**:
   Any engineer or community member can execute `cargo run -p immortal-server` (or pass `--preset`, `--game-port`, `--auth-port`, `--upk-dir`, `--skip-match-invite`, or `IMMORTAL_PORT_OFFSET`) and launch the retail `8.1.5839.0` client directly into `Shootingrange_P` on TCP `9000` / UDP `7777` without crashes or manual memory patching.
2. **Stabilized Entity & Runtime Scaffold (Achieved — Waves 1–3)**:
   Decoupled across the 5-crate DAG (`immortal-core -> immortal-entities / immortal-extract / immortal-net -> immortal-server`):
   - `crates/immortal-entities`: declarative `ChampionSpec`, `AbilitySpec` (`AbilityBehavior`), `DeviceSpec`, `TalentSpec`, `CardSpec`, `ItemSpec`, `MapSpec`, `BalancePresetSpec` (`retail-8-1` default & opt-in `jimhas-op-fernando`), `build.rs` 1-file sorted auto-discovery, `validate_unique_ids()`, and `EffectiveKit::resolve`.
   - Modularized `crates/immortal-extract` (`collision/`, `netcache/`, `tfc/`, `audio/`, `mesh/`, `immortal-upk`), `crates/immortal-net` (`bitstream/`, `mcts/`, `udp/`), and `crates/immortal-server` (`combat/`, `replication/`, `runtime/{champions,maps}/`, `server/`, `config.rs`).
3. **Fernando as the Golden Reference (Achieved — Flight 041 `7836d9c`)**:
   Fernando (`TgPawn_Fernando`) serves as the live-verified baseline: full `WASD`/mouse/`ESC` input, Flame Lance (`LMB`, burn DoT + delayed ammo regen), stationary & moving Shield (`RMB` deployable + `r_ManagedEffectList`), Fireball (`Q`), Charge (`F`), Mount (`Shift`), and CC-immune Immortal (`E` + `PowerPool` recharge).

---

## 4. The Four Massive Repetitive Parallel Tracks

Once Critical Mass is unlocked, work divides cleanly across four independent, high-throughput engineering tracks:

### Track 1: The Modular Champion Factory ⚔️
*Paladins* features **~59 Champions** spanning four distinct roles: Front Line, Damage, Support, and Flank.

Each champion is authored in **1 self-contained file** under `crates/immortal-entities/src/champions/<champ>.rs` (auto-discovered and lexicographically sorted at compile time by `crates/immortal-entities/build.rs`, with duplicate IDs/channels rejected by `validate_unique_ids()`):
```text
crates/immortal-entities/src/champions/
├── fernando.rs   <-- Golden reference vertical slice (+ optional runtime/champions/fernando/)
├── cassie.rs     <-- Contributor A (Bow, Dodge Roll, Disengage, Blast Shot, Scout)
├── evie.rs       <-- Contributor B (Ice Staff, Blink, Ice Block, Soar, Ice Storm)
├── viktor.rs     <-- Contributor C (Assault Rifle, Iron Sights, Frag Grenade, Hustle, Barrage)
├── ying.rs       <-- Contributor D (Illusory Mirror, Shatter, Dimensional Link, Illusion, Illusory Rift)
└── <champ>.rs    <-- New 1-file champion PRs (auto-registered into ALL_CHAMPIONS)
```

Champions requiring bespoke UE3 deployable or channel state hooks add an optional thin runtime handler under `crates/immortal-server/src/runtime/champions/<champ>/`.

Each champion contributor receives:
- Champion UPK asset & `NetCache` mappings extracted via `immortal-extract` (`immortal-upk` / `agyis upk`).
- `EffectiveKit::resolve` & `validate_unique_ids()` hermetic verification in `crates/immortal-entities/tests/catalog_tests.rs`.
- A standardized PR gate (`cargo test --workspace`, `python3 scripts/ci/check_modularity.py`, `agyis verify --spec`) verifying architectural boundaries and cleanroom slices.

### Track 2: The Item Shop, Talents & Card Data Engine 🃏
*Paladins* features a rich customization layer: 16 cards per champion, 3 talents per champion, and 16 universal in-match burn items (Cauterize, Wrecker, Haven, Nimble, Chronos, etc.).

This track is modeled as zero-runtime-drift declarative Rust specs in `crates/immortal-entities/src/{items,cards,presets}/` paired with deterministic `StatModifiers` composition in `EffectiveKit::resolve`:
- Defining shop items (`cauterize.rs`, `chronos.rs`, `haven.rs`, `nimble.rs`, `wrecker.rs`) with tier 1..3 costs and modifiers.
- Modeling champion card decks (`FERNANDO_STARTER_DECK` in `cards/mod.rs`) and ranked card scaling (`StatModifiers::scaled_by_rank`).
- Authoring balance presets (`presets/retail_8_1.rs` default baseline and opt-in sandbox presets like `presets/jimhas_op_fernando.rs`), selected via `immortal-server --preset <slug>` or `IMMORTAL_PRESET`.

### Track 3: Map Geometry & Collision Nav-Meshes 🗺️
Using `immortal-extract`, engineers process cooked UPKs across Shooting Range (`crates/immortal-entities/src/maps/shooting_range.rs`, runtime adapter `crates/immortal-server/src/runtime/maps/shooting_range.rs`) and classic Siege/Payload maps:
- *Jaguar Falls*, *Serpent Beach*, *Frog Isle*, *Stone Keep*, *Splitstone Quarry*.
- Extracting `UBrushComponent` / `URB_BodySetup` convex hulls (`crates/immortal-extract/src/collision/`, `ADOPT-01`) and queued Havok AI `TAG0` NavMesh geometry (`ADOPT-04`) alongside typed `MapSpec` spawn/shop bounds.

### Track 4: Synthetic Conformance & Adversarial Fuzzing 🧪
Developing property-based tests, loopback integration suites, and workspace command tests:
- Schema & golden capture replay (`crates/immortal-net/tests/{schema_conformance_test,golden_conformance_test,conformance_replay_test,dedicated_codec_test}.rs`).
- Server handshake, `UActorChannel`, and combat/shop loopback suites (`crates/immortal-server/tests/{handshake_loopback,uactor_opens_loopback,combat_shop_loopback}.rs`).
- Workspace RE/flight/oracle CLI unit tests (`pytest .agents/commands/tests/`).

---

## 5. Team Mobilization & Community Protocol

When Milestone 4 concludes and Critical Mass is unlocked:

1. **The "Claim a Champion" Issue Board**:
   - A dedicated GitHub Projects board will open with pre-scaffolded issue templates for all 59 champions.
   - Each template includes the champion's class ID, primary device hashes, ability animation names, and base stats.
   - Engineers self-assign by claiming the champion issue (e.g. `[Champion]: Implement Drogoz (ID: 2246)`).
2. **Standardized Champion Integration Guide**:
   - Every contributor follows [`docs/dev/CHAMPION_GUIDE.md`](CHAMPION_GUIDE.md) to author, extract, wire, and test their champion hermetically.
3. **Immortal Community Hackathons & Playtests**:
   - Community hackathons where pairs of engineers spend dedicated pairing sessions building and testing champion kits in local shooting range duels.
   - Regular community playtest milestones running on local Docker instances of `immortal-server`.

---

## 6. Current Progress Toward Critical Mass

| Milestone | Description | Status | Distance to Critical Mass |
| :---: | :--- | :---: | :--- |
| **M0** | Cleanroom Tooling & Binary Intelligence | **Done** | Complete |
| **M1** | MCTS Auth & 3D Main Menu Unfreeze | **Done** | Complete |
| **M2** | Map Instance Orchestration & Sandbox Travel | **Done** | MCTS `0x15c61937` / `ChangeMap 1615` / `0x07FE` + `LoadMap` verified (Flight 035) |
| **M3** | UDP 7777 Protocol Handshake Driver | **Done** | `UNK-UDP-001/002/005` resolved; 7-stage handshake -> `NMT_Welcome` (`24 ms`) verified |
| **M4** | Retail Captures & Protocol Forensics | **Done** | `CAP-00`, `CAP-01`, `CAP-03` quarantined; `0x2A` & 10-byte prefix proven |
| **M5** | Dedicated-Server Codec & Actor Replication | **Done** | `OBL-UDP-003/004` verified live in Flight 037 (`UNK-CRYPTO-001` bounded/archived) |
| **M6** | **Combat Authority, World SAT Collision, Retail Oracle & Modularization** | **Critical Mass Achieved (Flight 041+)** | `CAP-05` Oracle, 5-ability combat & MCTS input live; Waves 1–4 (`immortal-entities`, `EffectiveKit`, `retail-8-1` & `jimhas-op-fernando`, modularized crates, ledger slices) landed; Flight 042 audio/VFX/3P-ult & `OBL-PROP-001` shop/deck next |
| **M7** | Client Enhancement, Meritocratic Progression & Open-Source Client | **Post-Gold** | Community progression, neural audio restoration & open-source client |

Critical Mass ("First Playable Fernando" in `Shootingrange_P`) is achieved as of Flight 041 (`7836d9c`) and Wave 1–4 modularization (`immortal-core -> immortal-entities / immortal-extract / immortal-net -> immortal-server`), opening the **1-file Champion Factory** under `crates/immortal-entities/src/champions/<champ>.rs` alongside Flight 042 polish and `OBL-PROP-001` shop/deck completion.
