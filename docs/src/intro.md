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
- **Live Client Flights 037–040 (`Shootingrange_P` Playable Fernando, 5-Ability HUD & Combat)**:
  - **Flight 037 (`32de2e0`) & Flight 038 (`5dbe054`)**: Retail `8.1.5839.0` client connects cleanly via MCTS TCP `9000` -> UDP `7777` `?exudp=0` (`NMT_UsesOpt` + `NMT_Have` gate + `NMT_MapLoaded` + `NMT_Join`), opens `9` base `UActorChannel`s (`ch=3, 4, 5, 45, 46, 57, 61, 80, 81`) + `3` follow-ups with `0` errors, renders archway Fernando (`ch=4`, full `CAP-04` parity), and possesses playable `PlayerWalking` (`Hard(915)`) Fernando (`ch=5`) streaming `465` live `ServerMove`s grounded at `(-224.0, 0.0, 195.0)` (`phys=1`, `0` corrections) via `WorldCollisionScene` SAT collision (`OBL-UDP-003` & `OBL-UDP-004` satisfied). Flight 038 landed initial 1st-person Flame Lance (`10774`), `ServerStartFire`/`ServerStopFire`, and `ServerPurchaseItem` shop wiring.
  - **PR #4 (`c73d9ea`, Closes #3)**: Shipped `immortal-upk` CLI + `agyis upk` workspace extension + updated Layer 3 RE skill.
  - **Flight 039 (`fef3599`, Live-Flown)**: Opened all 12 `TgDevice` channels (`ch=48..56, 58..60`), implemented `0x27` `NMT_MarshalPackage` `SEND_INVENTORY` (`0x94cac4e2`) & `COMBAT_MESSAGE` (`0xfc698645`) encoders, and verified live 1st-person Flame Lance in `Shootingrange_P`.
  - **Flight 040 (`87bd5cd`, Live-Flown)**: Deferred `0x27` `SEND_INVENTORY` post-possession + first `ServerMove`, triggering live `ATgPawn::ReceiveInventoryData` and rendering all 5 `UIHudSkills` ability icons on pure-Rust `immortal-server`; live interactive playtest (`FLIGHT-040_immortal_interactive`, ~63k UDP 7777 packets archived) confirmed Flame Lance (`10774`), Charge (`10289`), and Fireball (`11481`) fire end-to-end with 100+ server-detected Flame Lance hits (`struck=true dmg=35.0`) and direct Fireball collisions (`ServerQueueProjectileExplode Other=DynamicChannel(4)`).
- **Flight 041a/041b (Implemented & Unit/Real-UPK Verified; Pending Live Client Playtest)**:
  - **Flight 041a (Visible Damage & Ammo Regen)**: Fixed 44-byte `COMBAT_MESSAGE (0xFC69_8645)` `BIN_BLOB` layout (`CAP-05` + `ShippingPC-ChaosGame.exe` `FUN_140d813f0`, `FUN_141576bf0`, `FUN_141564fd0`, `FUN_141673a50`), unified archway damage replication (`ch=4` `Health(35)` + `r_CurrentPropValues[19](148)` + `ch=61` `r_nHealthCurrent(135)` + `COMBAT_MESSAGE`), wired Fireball (`ch=50`, `11481`, `rep=38`) & Charge (`ch=51`, `10289`, `200.0` dmg), and added Flame Lance (`ch=48`, `10774`) double-decrement/impact deduplication + delayed ammo regen (`0.55s`/`50ms`) & `ServerValidateDelayedRegenAmmoTransaction (55)` -> `ClientValidateDelayedRegenAmmoResponse (56)`.
  - **Flight 041b (Ultimate HUD, E Immortal & RMB Shield Visuals)**: Fixed 2-bit `TG_REP_DEVICE_STATE` enum serialization (`UByteProperty::NetSerializeItem` `0x1401f00f0` fixed-width `SerializeBits(appCeilLogTwo(Enum->Names.Num() - 1))` using raw `Enum->Names.Num()`: `TG_REP_DEVICE_STATE` `N=5 -> 2` fixed bits, `TG_EQUIP_POINT` `N=50 -> 6` fixed bits; zero CAP-04/CAP-05 regressions), replicated PRI Ultimate charge (`r_nRequiredUltimateCharge(66)=100`, `r_nUltimateCharge(67)=100`), wired `E` Immortal (`13008`, `ch=49`, `equipped_at=2`: `ClientOnCrowdControlBreak(63)`, `GroundSpeed(41)=175.0`, `r_ReplicatedDeviceState[2]=1`, `r_bIsCCImmune(105)=true`, `4.0s` expiry + passive/damage recharge), and wired `RMB` Shield (`11059`, `ch=55`, `equipped_at=16`) deployable spawn (`Default__TgDeploy_ShieldFernando`, `Default__TgRepInfo_Deployable`, `Default__TgEffectManager`, `r_Deployable(73)`, `r_ReplicatedDeviceState[16]=1`, `r_ShieldDisplayType(263)=1`) and idempotent teardown.
- **Retail Oracle Ground Truth (`CAP-04` & `CAP-05` / `ADOPT-09`)**:
  - `CAP-04`: Local headless Wine retail dedicated server (`127.0.0.1:7000`, `?exudp=0`) captured and decoded **3,898 / 3,898** non-empty UDP datagrams (`0` errors), superseding historical `?exudp=2` captures (`UNK-CRYPTO-001` mathematically bounded).
  - `CAP-05` (`45b442d`, [CAP-05 Interactive Oracle & Combat Protocol Report](reports/CAP05_INTERACTIVE_ORACLE_REPORT.md)): Live playable Fernando with 1st-person Flame Lance and all 5 base abilities (`LMB` `10774`, `RMB` `11059` `Default__TgDevice_ShieldFernando`, `Q` `11481`, `F` `10289`, `E` `13008` `Default__TgDevice_FernandoImmortal`); decoded **14,122 / 14,131** plaintext packets, **24,056** bunches (`276` Control, `23,780` Actor), **106** `UActorChannel`s (`Ch 3..108`), and **114** `NMT_MarshalPackage (0x27)` `CMarshal` messages (`SEND_INVENTORY`, `COMBAT_MESSAGE`) with `0` leftover bytes, driving Flights 039–041 (`OBL-PROP-001`).
- **Workspace Health**: **`228` passing Rust workspace tests** (`0` failed, `0` ignored — `immortal-core`: `3`, `immortal-extract`: `68` [`51` lib + `4` `immortal-upk` bin + `13` integration], `immortal-net`: `98` [`75` lib + `23` integration], `immortal-server`: `59` [`53` lib + `1` bin + `5` integration]), `cargo clippy --workspace --all-targets -- -D warnings` exit `0`, and verified cleanroom specs & ledger (`agyis verify --spec`).

---

## Nominative Fair Use Notice
*Paladins* and *Paladins: Champions of the Realm* are registered trademarks of Hi-Rez Studios / Evil Mojo Games. Project Immortal is an independent community preservation project and is not affiliated with, endorsed by, or sponsored by Hi-Rez Studios or Evil Mojo Games.
