# System Architecture & Crates 🏗️

The Project Immortal workspace is structured as a modular 5-crate Rust workspace enforcing an acyclic dependency DAG (`immortal-core -> immortal-entities / immortal-extract / immortal-net -> immortal-server`):

```text
crates/
├── immortal-core/       # [Apache-2.0 OR MIT] Constants, typed newtype IDs, Vector3/Rotator math, StatModifiers & PresetKind
├── immortal-entities/   # [Apache-2.0 OR MIT] Declarative champions/items/maps/presets (build.rs sorted auto-discovery), validate_unique_ids(), EffectiveKit::resolve
├── immortal-extract/    # [Apache-2.0 OR MIT] Cooked UPK v893 parser, immortal-upk CLI, chunk/LZO/0x202 XOR, property tags, netcache/, collision/ (ADOPT-01 SAT), mesh/, tfc/, audio/
├── immortal-net/        # [AGPL-3.0] Modular UE3 bitstream/, mcts/ ({tokens,wire,blobs,frames,gateway}), and udp/ ({cpack_udp,handshake,packet,control_msg,marshal_pkg,actor/})
└── immortal-server/     # [AGPL-3.0] Tokio MCTS + UDP 7777 daemon: config/, combat/, physics, world SAT, replication/ ({actors,dispatch,session,shop,schemas,writers}), runtime/ ({champions,maps}), server/
```

```mermaid
flowchart LR
    CORE["immortal-core<br/>(Apache-2.0 OR MIT)"] --> ENTITIES["immortal-entities<br/>(Apache-2.0 OR MIT)"]
    CORE --> EXTRACT["immortal-extract<br/>(Apache-2.0 OR MIT)"]
    CORE --> NET["immortal-net<br/>(AGPL-3.0)"]
    ENTITIES --> NET
    CORE --> SERVER["immortal-server<br/>(AGPL-3.0)"]
    ENTITIES --> SERVER
    EXTRACT --> SERVER
    NET --> SERVER
```

Architectural boundaries and modular verification gates:
- **Crate DAG & Modularity Gate**: `python3 scripts/ci/check_modularity.py`
- **Cleanroom Ledger Generation & Verification**: `.agents/ledger/slices/*.json` -> `python3 scripts/ci/generate_ledger.py` -> `./agyis verify --spec && ./agyis verify`
- **Workspace Test Suites**: `cargo test --workspace` and `pytest .agents/commands/tests/`

## Protocol Overview
1. **Auth & Lobby Gateway Handshake (`127.0.0.1:9000`)**:
   - Client completes two-step MCTS handshake and receives session ticket, player GUID, queue status, champion roster, and `MAP_INSTANCE_ASSIGNED` (`0x15c61937`) routing to `127.0.0.1:7777`.
2. **Game Server UDP Bunch Protocol (`127.0.0.1:7777`, `?exudp=0`)**:
   - Control Channel 0 exchanges `NMT_HandshakeStart`..`NMT_Login` (`UniqueId=0`), `NMT_UsesOpt` package manifest, `NMT_DownloadMgr`, `NMT_Welcome`, `NMT_Have` acks, `NMT_MapLoaded` (`0x2A`), `NMT_Join` (`0x09`), and `NMT_MarshalPackage` (`0x27`) `CMarshal` payloads: deferred `SEND_INVENTORY` (`0x94cac4e2`, emitted post-possession + first `ServerMove` to trigger `ATgPawn::ReceiveInventoryData` and populate all 5 `UIHudSkills` icons) and 44-byte `COMBAT_MESSAGE` (`0xfc698645`) combat telemetry.
   - Actor Channels (`CHTYPE_Actor = 2`, `ChIndex >= 3`) replicate bit-packed:
     - **Core World & Pawn Channels (Flight 037 Verified Live)**: `TgPlayerController` (`ch=3`, `ClientSetHUD(TgHUD)`, `ClientGotoState(PlayerWalking)`), archway `TgPawn_Fernando` (`ch=4`, `ch=45` `TgEffectManager`, `ch=61` bot PRI), playable `TgPawn_Fernando` (`ch=5`, `ch=46` `TgEffectManager`, `ch=80` local PRI), `TgRepInfo_TaskForce` (`ch=57`), and `TgRepInfo_Game` (`ch=81`), plus live `ServerAcknowledgePossession` / `ServerMove` / `ClientAckGoodMove` / `ShortClientAdjustPosition` movement authority wired to `WorldCollisionScene`.
     - **12 `TgDevice` Ability Channels (Flights 039–040 Verified Live)**: `ch=48..56, 58..60` covering all 5 base Fernando abilities (`LMB` Flame Lance `10774` `ch=48`, `E` Immortal `13008` `ch=49` `equipped_at=2`, `Q` Fireball `11481` `ch=50`, `F` Charge `10289` `ch=51`, `RMB` Shield `11059` `ch=55` `equipped_at=16`) plus 7 auxiliary champion devices; live interactive playtest (`FLIGHT-040_immortal_interactive`) confirmed Flame Lance, Charge, and Fireball firing and server-side hit/collision detection.
     - **Dynamic Shield Deployable, Combat, Input & Ultimate Replication (Flight 041 `7836d9c` — Live-Verified)**: MCTS `QueueState` cache-breaker (`434 -> 435 -> 434`, `QueueState = 8`) unlocking full `WASD`/mouse/`ESC`, unified archway damage replication (`ch=4` `Health(35)` + `r_CurrentPropValues[19](148)` + `ch=61` `r_nHealthCurrent(135)` + 44B `COMBAT_MESSAGE` incl. `40` burn DoT ticks drained in `tick_active_sessions()`/`handle_datagram()`), delayed Flame Lance ammo regen (`ServerValidateDelayedRegenAmmoTransaction (55)` -> `ClientValidateDelayedRegenAmmoResponse (56)`), Fireball (`450`) & Charge (`200`), `ch=80` Ultimate charge + `ch=5` `r_CurrentPropValues[2]` (`PROP_IDX_POWER_POOL`) sync (`100.0 -> 0.0 -> 100.0`), `E` Immortal (`13008`) CC-immunity/speed/duration lifecycle, dynamic `RMB` Shield (`11059`) deployable channels (`Default__TgDeploy_ShieldFernando` `NetIndex=22046`, `Default__TgRepInfo_Deployable` `NetIndex=54174`, `Default__TgEffectManager` `NetIndex=39558`) with `ch=46` `TgEffectManager.r_ManagedEffectList[0]` (`rep=25`, `117` bits, `nEffectGroupID=64022`) & idempotent reliable `CLOSE` teardown, and live-match GRI (`r_bIsMission=false`, `r_eGameTimerState=3`, `r_bIntroPlayed=true`).
   - Historical `?exudp=2` encrypted captures (`UNK-CRYPTO-001`) are mathematically bounded (RFC 5114 2048-bit ephemeral DH + Salsa20/AES-MAC) and superseded by plaintext `?exudp=0` + local `ADOPT-09` Retail Dedicated Server Oracle (`CAP-04` & `CAP-05`).
