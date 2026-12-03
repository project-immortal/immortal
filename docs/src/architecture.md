# System Architecture & Crates 🏗️

The Project Immortal workspace is structured as a modular Rust workspace:

```text
crates/
├── immortal-core/       # [Apache-2.0 / MIT] Primitives, game IDs, champion enums
├── immortal-extract/    # [Apache-2.0 / MIT] Cooked UPK v893 parser, LZO/0x202 XOR decompressor, FPropertyTag (incl. RF_HAS_STACK), FClassNetCache, ADOPT-01 SAT & world-space collision, TFC/Wwise
├── immortal-net/        # [AGPL-3.0] UE3 bit-packed bunches, UPackageMapLevel, ActorBunchCodec, Channel 0 NMT_UsesOpt/NMT_Have, MCTS gateway
└── immortal-server/     # [AGPL-3.0] Tokio MCTS + UDP 7777 game daemon, live UActorChannel opens, world.rs SAT movement authority, ADOPT-02 combat, ADOPT-03 physics
```

## Protocol Overview
1. **Auth & Lobby Gateway Handshake (`127.0.0.1:9000`)**:
   - Client completes two-step MCTS handshake and receives session ticket, player GUID, queue status, champion roster, and `MAP_INSTANCE_ASSIGNED` (`0x15c61937`) routing to `127.0.0.1:7777`.
2. **Game Server UDP Bunch Protocol (`127.0.0.1:7777`, `?exudp=0`)**:
   - Control Channel 0 exchanges `NMT_HandshakeStart`..`NMT_Login` (`UniqueId=0`), `NMT_UsesOpt` package manifest, `NMT_DownloadMgr`, `NMT_Welcome`, `NMT_Have` acks, `NMT_MapLoaded` (`0x2A`), and `NMT_Join` (`0x09`).
   - Actor Channels (`CHTYPE_Actor = 2`, `ChIndex >= 3`) replicate bit-packed `TgPlayerController` (`ch=3`, `ClientSetHUD(TgHUD)`, `ClientGotoState(PlayerWalking)`), archway `TgPawn_Fernando` (`ch=4`, `ch=45` `TgEffectManager`, `ch=61` bot PRI), playable `TgPawn_Fernando` (`ch=5`, `ch=46` `TgEffectManager`, `ch=80` local PRI), `TgRepInfo_TaskForce` (`ch=57`), and `TgRepInfo_Game` (`ch=81`), plus live `ServerAcknowledgePossession` / `ServerMove` / `ClientAckGoodMove` / `ShortClientAdjustPosition` movement authority wired to `WorldCollisionScene` (`Flight 037 Verified Live`; Flight 038 1st-person `TgDevice` attachment, firing/combat RPCs, and `OBL-PROP-001` `ServerPurchaseItem` / `m_CardDeck` next).
   - Historical `?exudp=2` encrypted captures (`UNK-CRYPTO-001`) are mathematically bounded (RFC 5114 2048-bit ephemeral DH + Salsa20/AES-MAC) and superseded by plaintext `?exudp=0` + local `ADOPT-09` Retail Dedicated Server Oracle (`CAP-04`).
