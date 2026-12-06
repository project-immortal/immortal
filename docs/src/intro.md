# Project Immortal 🔥🛡️
> *"I will not die, not yet, amigo!"* — Fernando, *Paladins: Champions of the Realm*

Project Immortal is an open-source, cleanroom game preservation initiative and server emulator designed for *Paladins: Champions of the Realm* (Unreal Engine 3 64-bit, target version `8.1.5839.0`).

## Mission & Purpose
The modern gaming landscape suffers from catastrophic server sunsets and live-service obsolescence. When central servers are powered off, multiplayer games are effectively erased from digital history.

Project Immortal guarantees permanent, decentralized playability by:
1. Re-implementing the server network daemon and auth gateway using high-performance, memory-safe Rust.
2. Automating the extraction of local client assets (models, textures, audio) without distributing proprietary assets.
3. Providing community server software that any player or gaming community can host locally or publicly under the GNU AGPLv3.

---

## Current Verified Status
- **Live Client Flight 037 (`Shootingrange_P` Playable Fernando, `32de2e0`) & Flight 038 (`5dbe054`)**: Retail `8.1.5839.0` client connects cleanly via MCTS TCP `9000` -> UDP `7777` `?exudp=0` (`NMT_UsesOpt` + `NMT_Have` gate + `NMT_MapLoaded` + `NMT_Join`), opens `9` bit-packed `UActorChannel`s (`ch=3, 4, 5, 45, 46, 57, 61, 80, 81`) + `3` follow-ups with `0` errors, renders archway Fernando (`ch=4`, full `CAP-04` parity), and possesses playable `PlayerWalking` (`Hard(915)`) Fernando (`ch=5`) streaming `465` live `ServerMove`s grounded at `(-224.0, 0.0, 195.0)` (`phys=1`, `0` corrections) via `WorldCollisionScene` SAT collision, with `+4600/4600` HP HUD, crosshair, and `500` credits (`OBL-UDP-003` & `OBL-UDP-004` satisfied). Flight 038 (`5dbe054`) landed 1st-person Flame Lance (`TgDevice` `10774`) weapon replication, `ServerStartFire` / `ServerStopFire` combat RPCs, and `ServerPurchaseItem` shop wiring.
- **Retail Oracle Ground Truth (`CAP-04` & `CAP-05` / `ADOPT-09`)**:
  - `CAP-04`: Local headless Wine retail dedicated server (`127.0.0.1:7000`, `?exudp=0`) captured and decoded **3,898 / 3,898** non-empty UDP datagrams (`0` errors), superseding historical `?exudp=2` captures (`UNK-CRYPTO-001` mathematically bounded).
  - `CAP-05` ([CAP-05 Interactive Oracle & Combat Protocol Report](reports/CAP05_INTERACTIVE_ORACLE_REPORT.md)): Live playable Fernando with 1st-person Flame Lance and all 5 base abilities (`LMB` `10774`, `RMB` `13008`, `Q` `11481`, `F` `10289`, `E` `11059`); decoded **14,122 / 14,131** plaintext packets, **24,056** bunches (`276` Control, `23,780` Actor), **106** `UActorChannel`s (`Ch 3..108`), and **114** `NMT_MarshalPackage (0x27)` `CMarshal` messages (`SEND_INVENTORY`, `COMBAT_MESSAGE`) with `0` leftover bytes, establishing the Flight 039 (`OBL-PROP-001`) parity roadmap.
- **Workspace Health**: `208` passing Rust workspace tests (`cargo test --workspace`), `69` passing CLI tests (`32` passing Oracle tests in `.agents/commands/tests/test_oracle.py`), and verified cleanroom specs & ledger (`agyis verify --spec`).

---

## Nominative Fair Use Notice
*Paladins* and *Paladins: Champions of the Realm* are registered trademarks of Hi-Rez Studios / Evil Mojo Games. Project Immortal is an independent community preservation project and is not affiliated with, endorsed by, or sponsored by Hi-Rez Studios or Evil Mojo Games.
