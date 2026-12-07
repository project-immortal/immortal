<!-- SPDX-License-Identifier: Apache-2.0 -->
<!-- Copyright (c) 2026 Project Immortal Contributors -->
<!-- Governed by: Cleanroom Preservation Standard & Community IP Framework -->

# Project Immortal: Living Engineering Roadmap 🗺️🛡️

The canonical living engineering roadmap for Project Immortal is maintained in the documentation book:

👉 **[Read the Full Living Engineering Roadmap](docs/specs/ROADMAP.md)** (or in mdBook format at [`docs/src/specs/ROADMAP.md`](docs/src/specs/ROADMAP.md))

---

## Strategic Milestone Overview

| Milestone | Title | Focus Area | Status | Target Timeline |
| :---: | :--- | :--- | :---: | :--- |
| **M0** | **Cleanroom Tooling & Binary Intelligence** | Headless Ghidra pipeline, SQLite index (356k functions), PCAP inspector | **Complete** | Completed |
| **M1** | **MCTS Auth & Retail Lobby Unfreeze** | TCP 9000 gateway, `OnLoginResponse`, retail main menu in 3D D3D11 | **Complete** | Completed |
| **M2** | **Map Orchestration & Sandbox Travel** | `0x15c61937` + Table `1583`, `ChangeMap` (`mapGameId 1615`), `0x07FE` framing; `LoadMap` & `Bringing World shootingrange_p.TheWorld up for play` verified in Flight 035 | **Complete** | Completed |
| **M3** | **UDP 7777 Protocol Handshake Driver** | `UNK-UDP-001`, `UNK-UDP-002`, `UNK-UDP-005` closed (`7a15b5d`); 7-stage bit-packed UE3 handshake -> `NMT_Welcome` (`24 ms`) verified in Flight 035; post-load opcode `0x2A` + `NMT_Join` next | **Complete (Post-Load `0x2A` -> M4)** | Completed |
| **M4** | **Retail Captures & Protocol Forensics** | CAP-00 to CAP-03 quarantined, Opcode `0x2A` (`NMT_MapLoaded`) & 10-byte dedicated framing proved | **Complete** | Completed |
| **M5** | **Dedicated-Server Codec & Actor Replication** | `UNK-CRYPTO-001` **Mathematically Bounded / Archived** (`RFC 5114` 2048-bit DH + `Salsa20`/`AES-MAC`); `OBL-UDP-003` & `OBL-UDP-004` **Verified Live in Flight 037 (`32de2e0`)** (`9` `UActorChannel` opens `ch=3, 4, 5, 45, 46, 57, 61, 80, 81` + `3` follow-ups with `0` errors, archway Fernando rendered, playable `PlayerWalking` (`Hard(915)`) Fernando streaming `465` live `ServerMove`s grounded at `(-224.0, 0.0, 195.0)`; `CAP-04` `3,898/3,898` decoded `0` errors); `OBL-PROP-001` combat/shop tracked in M6 | **Complete (Flight 037 Live Verified)** | Completed |
| **M6** | **Combat Authority, World SAT Collision & Retail Oracle** | Headless Wine oracle (`ADOPT-09`, `CAP-05` `45b442d`), `immortal-upk` CLI (`c73d9ea`, PR #4), SAT collision (`ADOPT-01`), hitboxes (`ADOPT-02`), physics (`ADOPT-03`). **Live-Flown**: Flight 038 (`5dbe054`), Flight 039 (`fef3599`: 12 `TgDevice` opens, `0x27` `SEND_INVENTORY`/`COMBAT_MESSAGE`, 1st-person Flame Lance), Flight 040 (`87bd5cd`: deferred `SEND_INVENTORY` -> all 5 `UIHudSkills` icons, live Flame Lance/Charge/Fireball firing & 100+ server-detected hits). **Implemented & Unit/Real-UPK Verified (226 Rust tests, pending live playtest)**: Flight 041a/041b (44B `COMBAT_MESSAGE`, unified damage/HP replication, Fireball/Charge hit wiring, Flame Lance ammo dedup & delayed regen, 2-bit `TG_REP_DEVICE_STATE`, Ultimate HUD & `E` Immortal `13008` + `RMB` Shield `11059` deployable spawn/teardown). Next: Flight 041 live playtest, `ServerPurchaseItem`/`m_CardDeck`, `ADOPT-04` NavMesh, & [`paladinscat.com`](https://paladinscat.com) G4/M6 metadata cross-ref (UPK/Oracle authoritative per `PSL-INV-012`) | **Active** | Month 2.5–3 |
| **M7** | **Client Enhancement, Meritocratic Progression & Eternal Preservation** | 100% de-monetized progression, neural Wwise voice restoration, `CAP-04` unencrypted Oracle blind-test matrix | **Scheduled** | Post-Gold |

For complete architectural diagrams, client vs. server responsibility matrices, and risk mitigation strategies, see [`docs/specs/ROADMAP.md`](docs/specs/ROADMAP.md).
