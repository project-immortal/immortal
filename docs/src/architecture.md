# System Architecture & Crates 🏗️

The Project Immortal workspace is structured as a modular Rust workspace:

```text
crates/
├── immortal-core/       # [Apache-2.0 / MIT] Primitives, game IDs, champion enums
├── immortal-extract/    # [Apache-2.0 / MIT] Cooked UPK v893 parser, immortal-upk CLI, LZO/0x202 XOR decompressor, FPropertyTag (incl. RF_HAS_STACK), FClassNetCache, ADOPT-01 SAT & world-space collision, TFC/Wwise
├── immortal-net/        # [AGPL-3.0] UE3 bit-packed bunches, UPackageMapLevel, ActorBunchCodec, Channel 0 NMT_UsesOpt/NMT_Have/NMT_MarshalPackage (0x27), MCTS gateway
└── immortal-server/     # [AGPL-3.0] Tokio MCTS + UDP 7777 game daemon, live UActorChannel opens (core + 12 TgDevice + dynamic Shield deployables), world.rs SAT movement authority, ADOPT-02 combat, ADOPT-03 physics
```

## Protocol Overview
1. **Auth & Lobby Gateway Handshake (`127.0.0.1:9000`)**:
   - Client completes two-step MCTS handshake and receives session ticket, player GUID, queue status, champion roster, and `MAP_INSTANCE_ASSIGNED` (`0x15c61937`) routing to `127.0.0.1:7777`.
2. **Game Server UDP Bunch Protocol (`127.0.0.1:7777`, `?exudp=0`)**:
   - Control Channel 0 exchanges `NMT_HandshakeStart`..`NMT_Login` (`UniqueId=0`), `NMT_UsesOpt` package manifest, `NMT_DownloadMgr`, `NMT_Welcome`, `NMT_Have` acks, `NMT_MapLoaded` (`0x2A`), `NMT_Join` (`0x09`), and `NMT_MarshalPackage` (`0x27`) `CMarshal` payloads: deferred `SEND_INVENTORY` (`0x94cac4e2`, emitted post-possession + first `ServerMove` to trigger `ATgPawn::ReceiveInventoryData` and populate all 5 `UIHudSkills` icons) and 44-byte `COMBAT_MESSAGE` (`0xfc698645`) combat telemetry.
   - Actor Channels (`CHTYPE_Actor = 2`, `ChIndex >= 3`) replicate bit-packed:
     - **Core World & Pawn Channels (Flight 037 Verified Live)**: `TgPlayerController` (`ch=3`, `ClientSetHUD(TgHUD)`, `ClientGotoState(PlayerWalking)`), archway `TgPawn_Fernando` (`ch=4`, `ch=45` `TgEffectManager`, `ch=61` bot PRI), playable `TgPawn_Fernando` (`ch=5`, `ch=46` `TgEffectManager`, `ch=80` local PRI), `TgRepInfo_TaskForce` (`ch=57`), and `TgRepInfo_Game` (`ch=81`), plus live `ServerAcknowledgePossession` / `ServerMove` / `ClientAckGoodMove` / `ShortClientAdjustPosition` movement authority wired to `WorldCollisionScene`.
     - **12 `TgDevice` Ability Channels (Flights 039–040 Verified Live)**: `ch=48..56, 58..60` covering all 5 base Fernando abilities (`LMB` Flame Lance `10774` `ch=48`, `E` Immortal `13008` `ch=49` `equipped_at=2`, `Q` Fireball `11481` `ch=50`, `F` Charge `10289` `ch=51`, `RMB` Shield `11059` `ch=55` `equipped_at=16`) plus 7 auxiliary champion devices; live interactive playtest (`FLIGHT-040_immortal_interactive`) confirmed Flame Lance, Charge, and Fireball firing and server-side hit/collision detection.
     - **Dynamic Shield Deployable & Combat/Ultimate Replication (Flight 041a/041b — Implemented & Unit/Real-UPK Verified; Pending Live Client Playtest)**: unified archway damage replication (`ch=4` `Health(35)` + `r_CurrentPropValues[19](148)` + `ch=61` `r_nHealthCurrent(135)` + 44B `COMBAT_MESSAGE`), delayed Flame Lance ammo regen (`ServerValidateDelayedRegenAmmoTransaction (55)` -> `ClientValidateDelayedRegenAmmoResponse (56)`), `ch=80` Ultimate charge (`r_nRequiredUltimateCharge(66)=100`, `r_nUltimateCharge(67)=100`), `E` Immortal (`13008`) CC-immunity/speed/duration lifecycle, and dynamic `RMB` Shield (`11059`) deployable channels (`Default__TgDeploy_ShieldFernando` `NetIndex=22046`, `Default__TgRepInfo_Deployable` `NetIndex=54174`, `Default__TgEffectManager` `NetIndex=39558`) with idempotent reliable `CLOSE` teardown.
   - Historical `?exudp=2` encrypted captures (`UNK-CRYPTO-001`) are mathematically bounded (RFC 5114 2048-bit ephemeral DH + Salsa20/AES-MAC) and superseded by plaintext `?exudp=0` + local `ADOPT-09` Retail Dedicated Server Oracle (`CAP-04` & `CAP-05`).
