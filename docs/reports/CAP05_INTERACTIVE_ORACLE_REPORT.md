<!-- SPDX-License-Identifier: Apache-2.0 -->
<!-- Copyright (c) 2026 Project Immortal Contributors -->
<!-- Governed by: Cleanroom Preservation Standard & ICARO-42/b Ordinance -->

# CAP-05 Interactive Oracle Capture Analysis & Flight 039 Delta Report (`OBL-PROP-001`)

- **Capture**: `.dirtyroom/pcaps/CAP-05_oracle_interactive.pcapng` (`1,766,564` bytes; SHA-256 `6e10316658e2b14c27cada03d0a178dba2cb6738e7591060a1915294c05c115d`; `14,122 / 14,131` packets decoded via `./agyis pcap decode`; `24,056` bunches: `276` Control bunches, `23,780` Actor bunches; `106` `UActorChannel`s opened)
- **Logs**:
  - `.dirtyroom/pcaps/CAP-05_oracle_interactive_Launch.log` (`1,842,893` bytes; SHA-256 `9cd5b23d5ce6a06966008f601ecdc81011746d7120306079e17abd5420072810`)
  - `.dirtyroom/pcaps/CAP-05_oracle_interactive_Server_Launch.log` (`399,425` bytes; SHA-256 `a19d6d60672b63c98827e6f49b9f2d81632ab5ecfbb3f73884638bb82627a098`)
- **Baseline**: `crates/immortal-server/src/` at HEAD `5dbe054` (Flight 038)

---

## 1. S->C `NMT_MarshalPackage (0x27)` Inventory & Missing Loadout/Talent/Item State

### 1.1 Wire Framing & Exact `0x27` Bit/Field Breakdown (`Seq 34, 35, 36` + Live Combat)

Every `NMT_MarshalPackage (0x27)` bunch on `Ch 0 (Control)` uses the LSB-first header:
- `opcode` (`8 bits`): `0x27`
- `total_size` (`19 bits`, `ReadInt(0x80000)` on start chunk)
- `chunk_size` (`9 bits`, `ReadInt(0x200)`)
- `chunk` (`chunk_size` bytes): `CMarshal` payload `[prefix: u8 = 0x00] [function_id: u32le] [CMarshalRow]`

Decoded against `fields.dat` (3,731 fields) and `functions.dat` (1,083 functions) (`114` total `CMarshal` messages across `73` `0x27` bunches, `0` leftover bytes):

| Direction | Ch 0 Seq | Time | Bits | Bytes | Function (`u32le`) | Decoded Payload |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| **S->C** | `34` | `9.022s` | `140` (`36 + 13*8`) | `13` | `UPDATE_GRAPH_DATA` (`0xfb16757e`) | `GRAPH_DATA_MEMBERS` (group `0x6001`, token `2008`?): `0` rows |
| **S->C** | `35` | `9.390s` | `3500` (`36 + 433*8`) | `433` | `SEND_INVENTORY` (`0x94cac4e2`) | `DATA_SET` (token `242`): `12` rows + `PAWN_ID` (token `807`): `174` (`0xae`) |
| **S->C** | `36` | `9.464s` | `3500` (`36 + 433*8`) | `433` | `SEND_INVENTORY` (`0x94cac4e2`) | Duplicate of `Seq 35` (`Server_Launch.log` `[0062.38]` & `[0062.45]` `SendMarshal is sending 12 inventory objects to player 1001 (1001)`, `Launch.log` `[0023.28]` & `[0023.32]` `ATgPawn::ReceiveInventoryData called`) |
| **S->C** | `37..97` | `58.06s..181.22s` | `508/1016/1524` | `59` ea (packed 1–3/bunch) | `COMBAT_MESSAGE` (`0xfc698645`) | `102` msgs; `BIN_BLOB` (`44B` raw combat telemetry: attacker `PAWN_ID=174`, target `PAWN_ID=105`, damage e.g. `35`/`40`/`5`, `ITEM_ID=10774` Flame Lance / `29030` / `0`) |
| **C->S** | `143..176` | `25.26s..185.29s` | `300` | `33` | `CLIENT_EOM_PERF` (`0xddf550e2`) | `9` msgs (every `20s`): `CPU_PROCESS=0`, `FPS_AVG=158..174`, `PING=10..13`, `MEM_WS=0`, `PLAYER_ID=0` |

#### `SEND_INVENTORY (0x94cac4e2)` 12-Row `DATA_SET` Breakdown (`Seq 35 & 36`)
Each row in `DATA_SET` (`token 242`) encodes `6` fields via `CMarshalRow::StoreEntries` integer-width routing (`0x1000` 1B, `0x2000` 2B, `0x4000` 8B):
- `INV_REPLICATION_STATE` (`token 609`) = `1`
- `INSTANCE_COUNT` (`token 596`) = `1`
- `EQUIPPED_SLOT_VALUE_ID` (`token 490`) = slot enum (`198..221` in `0x1000`, `501..10924` in `0x2000`)
- `DEVICE_ID` (`token 436`) = `175..186` (sequential net instance IDs matching `r_nDeviceInstanceId` on `Ch 4, 6..16`)
- `ITEM_ID` (`token 616`) = static device/item ID (`u16` in `0x2000`)
- `INVENTORY_ID` (`token 606`) = `-140 .. -151` (`i64` in `0x4000`)

| Row | `ITEM_ID` (`616`) | `DEVICE_ID` (`436`) | `EQUIPPED_SLOT_VALUE_ID` (`490`) | `INVENTORY_ID` (`606`) | Mapped Actor Channel / Role |
| :---: | :---: | :---: | :---: | :---: | :--- |
| 0 | `13008` | `175` | `198` | `-140` | `Ch 6` — **E Immortal Ultimate** (`Default__TgDevice_FernandoImmortal`, `immortal-server ch=49`, `equipped_at=2`) |
| 1 | `10289` | `176` | `199` | `-141` | `Ch 8` — **F Charge** |
| 2 | `11481` | `177` | `200` | `-142` | `Ch 7` — **Q Fireball** |
| 3 | `23516` | `178` | `203` | `-143` | `Ch 9` — Passive / Mount / Ability aux |
| 4 | `10774` | `179` | `221` | `-144` | `Ch 4` — **LMB Flame Lance** (`TgDevice_FernandoInhand`) |
| 5 | `12433` | `180` | `501` | `-145` | `Ch 10` — Aux device |
| 6 | `13029` | `181` | `823` | `-146` | `Ch 11` — Aux device |
| 7 | `11059` | `182` | `996` | `-147` | `Ch 12` — **RMB Shield** (`Default__TgDevice_ShieldFernando`, `immortal-server ch=55`, `equipped_at=16`) |
| 8 | `23535` | `183` | `997` | `-148` | `Ch 13` — Aux device |
| 9 | `11512` | `184` | `1003` | `-149` | `Ch 14` — Aux device |
| 10 | `14319` | `185` | `1004` | `-150` | `Ch 15` — Aux device |
| 11 | `29030` | `186` | `10924` | `-151` | `Ch 16` — Aux device (not in `FERNANDO_EQUIP_DEVICES`) |

### 1.2 Why Base Stats + All 5 Abilities Worked While Talents, Loadout Cards, and Shop Items Were Absent

1. **Why base stats + all 5 abilities worked in `CAP-05`**:
   - The retail server opened all **12 `TgDevice` `UActorChannel`s (`Ch 4, 6..16`)** with `r_nDeviceId`, `r_nDeviceInstanceId` (`175..186`), and `r_eEquippedAt`, **and** delivered `NMT_MarshalPackage (0x27)` `SEND_INVENTORY` (`Seq 35/36`) with the matching 12 `ITEM_ID`s. This triggered `ATgPawn::ReceiveInventoryData` on the client, binding all 5 abilities (`LMB` `10774`, `RMB` `11059`, `Q` `11481`, `F` `10289`, `E` `13008`) to `UIHudSkills` and enabling `ServerStartFire` / `ServerProjectileFire` / `ServerStopFire` on each device channel.
   - Base pawn stats (`4600` HP, `100` ammo, `350` speed) come from `TgPawn_Fernando` (`Ch 5`) replicated properties and UPK defaults (`TgGame.upk`).
2. **Why talents, loadout cards, and item shop items were absent in `CAP-05`**:
   - The retail Shooting Range server was launched offline (`[RallyHereEvent] Failed to send POST with ResponseHttpCode [0]`) via `LobbyMapV4_P?...game=TgGame.TgGame_Paladins_ShootingRange?quickstart=1?numplay=1`, with no MCTS lobby match-setup/deck-loadout payload (`DECK_LOADOUTS` / `CHAMPION_ROSTER` / selected Talent). Consequently, `SEND_INVENTORY (0x94cac4e2)` contained only the 12 default champion devices (0 talent items, 0 loadout card items, 0 burn/shop items), and no `ServerPurchaseItem` (`TgPlayerController`) or `ServerRequestAddTempItem` RPCs were sent by the client.
   - In UE3/Paladins, **talents and loadout cards** are populated via:
     1. MCTS / `NMT_MarshalPackage (0x27)` `SEND_INVENTORY` rows (additional `ITEM_ID`s for the selected Talent + 5 Loadout Cards with `EQUIPPED_SLOT_VALUE_ID` + `INVENTORY_ID`),
     2. `TgRepInfo_Game` (`Ch 81`) gating flags (`r_eTalentsEnabled = 2`, `r_bLoadoutSelectionEnabled = true`),
     3. `TgRepInfo_Player` (`PRI`, `Ch 101` in CAP-05) replicated loadout/card/talent array & credits (`r_nCredits`, `r_nEarnedCredits`), and
     4. **Item Shop**: `TgPlayerController` C->S RPCs `ServerPurchaseItem` / `ServerRequestAddTempItem` (updating `PRI.r_nCredits` + emitting `SEND_INVENTORY` / `TgDevice` channel open for the purchased burn card).

---

## 2. Opened `UActorChannel` (`Ch 3+`) Catalog & Combat/Ability RPCs

### 2.1 Opened `UActorChannel` Catalog (`106` Channels: `Ch 3`–`Ch 108`)

In `CAP-05`, `NMT_UsesOpt` / `NMT_UsesOptEx` registered `281` packages, placing `TgGame` at `ObjectBase = 43701` (vs `43503` in `immortal-server`'s minimal 9-package manifest, delta `+198`).

| Channel(s) | Class / Archetype | Static `ObjectRef` | Direction Counts | Role |
| :--- | :--- | :--- | :--- | :--- |
| `Ch 3` | `Default__TgPlayerController` | `62665` (`43701 + 18964`) | `S->C: 5451`, `C->S: 8459` | Local `TgPlayerController` (`ServerMove`, `DualServerMove`, `ServerUpdateCamera`, level visibility, etc.) |
| `Ch 4` | `Default__TgDevice_FernandoInhand` | `70397` (`43701 + 26696`) | `S->C: 147`, `C->S: 123` | **LMB Flame Lance** (`r_nDeviceId = 10774`) |
| `Ch 5` | `Default__TgPawn_Fernando` | `92990` (`43701 + 49289`) | `S->C: 590`, `C->S: 3` | Local player `TgPawn_Fernando` |
| `Ch 6` | `Default__TgDevice_FernandoImmortal` | `TgGame` device archetype | `S->C: 9`, `C->S: 1` | **E Immortal Ultimate** (`r_nDeviceId = 13008`, `immortal-server ch=49`, `equipped_at=2`) |
| `Ch 7` | `TgDevice` | `TgGame` device archetype | `S->C: 15`, `C->S: 6` | **Q Fireball** (`r_nDeviceId = 11481`) |
| `Ch 8` | `TgDevice` | `TgGame` device archetype | `S->C: 11`, `C->S: 2` | **F Charge** (`r_nDeviceId = 10289`) |
| `Ch 9–11, 13–16` | `TgDevice` | `TgGame` device archetypes | `S->C: 8–12`, `C->S: 0` | Remaining 7 base devices (`23516, 12433, 13029, 23535, 11512, 14319, 29030`) |
| `Ch 12` | `Default__TgDevice_ShieldFernando` | `TgGame` device archetype | `S->C: 12`, `C->S: 2` | **RMB Shield** (`r_nDeviceId = 11059`, `immortal-server ch=55`, `equipped_at=16`) |
| `Ch 17` | `Default__TgPawn_Fernando` | `92990` | `S->C` only | Friendly/Target Fernando bot pawn |
| `Ch 18` | `Default__TgInventoryManager_Player` | `89707` (`43701 + 46006`) | `S->C: 8`, `C->S: 1` | `TgInventoryManager_Player` (`Rep=27 ServerSetInventoryDirty`) |
| `Ch 19` | `Default__TgEffectManager` | `83259` (`43701 + 39558`) | `S->C: 1`, `C->S: 0` | `TgEffectManager` |
| `Ch 20–26` | World/Target/Effect actors | `21843` | `S->C` only | Shooting Range static/bot auxiliary actors |
| `Ch 27, 41–48` | World/Target actors | `50696`, etc. | `S->C` only | Shooting Range targets/level actors |
| `Ch 55–56, 88` | `TgRepInfo_TaskForce` / Bot | — | `S->C` only | Team/TaskForce replication |
| `Ch 80, 89, 97, 102` | `Default__TgRepInfo_Player` | `98429` (`43701 + 54728`) | `S->C` only | Bot `TgRepInfo_Player`s |
| `Ch 81` | `TgRepInfo_Game` (ShootingRange) | `97913` | `S->C` only | GameReplicationInfo (`bits=183`) |
| `Ch 101` | `Default__TgRepInfo_Player` | `98429` (`43701 + 54728`) | `S->C: 42`, `C->S: 7` | **Local Player PRI** (`bits=4148` open, `Rep=26 ServerUpdateRemoteUserData`, `Rep=149`) |
| `Ch 103–108` | Bot `TgPawn_*` | `92990` (Ch 103) / Viktor etc. | `S->C` only | Shooting Range target/bot pawns |

### 2.2 Observed Combat & Ability RPC Payloads (`LMB`, `RMB`, `Q`, `F`, `E`)

| Ability | Channel (`DeviceId`) | Observed C->S RPCs (`RepIndex`, Bits, Sample Hex) | Observed S->C RPCs / Effects |
| :--- | :--- | :--- | :--- |
| **LMB Flame Lance** | `Ch 4` (`10774`) | • `Rep=41` `TgDevice::ServerStartFire` (`25x`, `1210–1226 bits`, e.g. `t=45.713s seq=35`: `69e5470aa17efcaa...`)<br>• `Rep=40` continuous-fire/tick RPC (`67x`, `1195–1229 bits`, `t=16.727s..43.576s`, ~10 Hz)<br>• `Rep=55` (`4x`, `73 bits`, `77010000803a00000001`)<br>• `Rep=27` `Weapon::ServerStopFire` (`27x`, `6 bits`: `1b`) | `Ch 0` (`0x27`) `COMBAT_MESSAGE` (`0xfc698645`) with `ITEM_ID=10774`, `PAWN_ID=174 -> 105`, damage `35`/`40` |
| **E Immortal Ultimate** | `Ch 6` (`13008`) | • `Rep=41` `TgDevice::ServerStartFire` (`1x`, `462 bits`, `t=171.207s seq=1`: `695c5491a1ce65b7f60c009897c07199...`) | Immortal state/buff replication on `Ch 6` / `Ch 5` (`Default__TgDevice_FernandoImmortal`, `equipped_at=2`) |
| **Q Fireball** | `Ch 7` (`11481`) | • `Rep=41` `TgDevice::ServerStartFire` (`2x`, `395 bits`, `t=166.248s seq=4`: `e99ada8e2117cf09...`)<br>• `Rep=46` `TgDevice::ServerProjectileFire` (`2x`, `451 bits`, `t=166.547s seq=5`: `6eb7018f2117cf09...`)<br>• `Rep=39` (`2x`, `39 bits`, `t=166.561s seq=6`: `671f000000`) | `Rep=48` `TgDevice::ClientStartCooldown` (`40 bits`: `b00000e040` -> `7.0s` cooldown at `t=54.132s`, `166.626s`) |
| **F Charge** | `Ch 8` (`10289`) | • `Rep=41` `TgDevice::ServerStartFire` (`2x`, `447 bits`, `t=167.929s seq=2`: `69eeb08fa1def369...`) | `Rep=48` `TgDevice::ClientStartCooldown` (`40 bits`: `b000002041` -> `10.0s` cooldown at `t=48.095s`, `168.627s`) |
| **RMB Shield** | `Ch 12` (`11059`) | • `Rep=41` `TgDevice::ServerStartFire` (`1x`, `398 bits`, `t=169.157s seq=1`: `690c4f9021d90b84...`)<br>• `Rep=63` (`1x`, `12 bits`, `t=170.798s seq=2`: `ff07`) | Shield deployable spawn/teardown (`Default__TgDevice_ShieldFernando`, `equipped_at=16`); `Rep=48` `TgDevice::ClientStartCooldown` (`47 bits`: `b00000003f21` -> `0.5s` + packed `Rep=33` `ClientInterrupt` at `t=170.811s`); `Ch 0` (`0x27`) `COMBAT_MESSAGE` (`t=181.219s`) |

Additional non-movement C->S RPCs observed on `Ch 3 (TgPlayerController)`: `Rep=78` (`45x`, `41 bits`, ~4s ping/time sync), `Rep=173` (`1x`, `8 bits`), `Rep=186` (`1x`, `1992 bits` — `ServerUpdateLevelVisibility` with `shootingrange_lighting`, `shootingrange_collision`, `trm_courtyard_abc`), `Rep=199` (`3x`, `41/226 bits`), `Rep=204` (`6x`, `9 bits` bool toggle), `Rep=243` (`2x`, `8 bits`), `Rep=248` (`2x`, `8 bits`).

---

## 3. Prioritized Cleanroom Delta Table & Flights 039–041 Completion Tracker (`OBL-PROP-001`)

> **ID-Swap Correction (`TgGame.upk` + `CAP-05`)**: Earlier revisions of this report swapped `13008` and `11059`. Verified ground truth: `13008` (`CAP-05 Ch 6`, `immortal-server ch=49`, `Default__TgDevice_FernandoImmortal`, `equipped_at=2`) = **E Immortal Ultimate**, and `11059` (`CAP-05 Ch 12`, `immortal-server ch=55`, `Default__TgDevice_ShieldFernando`, `equipped_at=16`) = **RMB Shield**.

| Priority | Component (`crates/immortal-server/src/`) | Flight 038 (`5dbe054`) State | Retail `CAP-05` Truth | Flights 039–041 Status (`OBL-PROP-001`) |
| :---: | :--- | :--- | :--- | :--- |
| **P0** | `replication.rs` / `game_server.rs` (`Ch 0` `0x27` `SEND_INVENTORY`) | **Not emitted.** Server never sends `NMT_MarshalPackage (0x27)` on `Ch 0`. | `Seq 35/36` sends `SEND_INVENTORY (0x94cac4e2)` (`433B`, `12` items + `PAWN_ID`), triggering `ATgPawn::ReceiveInventoryData`. | **Live-Flown (Flight 039 `fef3599` + Flight 040 `87bd5cd`)**: Encoder implemented in Flight 039 and deferred post-possession + first `ServerMove` in Flight 040, triggering live `ATgPawn::ReceiveInventoryData` and rendering all 5 `UIHudSkills` icons. Optional Talent/Loadout/Shop `ITEM_ID` rows remain pending. |
| **P0** | `replication.rs` (`TgDevice` channels `Ch 4, 6..16`) | Only **1** `TgDevice` (`Ch 48`, `10774` Flame Lance) is opened; `handle_incoming_actor_bunch` only matches `FLAME_LANCE_CHANNEL_INDEX`. | **12** `TgDevice` channels opened (`Ch 4, 6..16`), with active C->S RPCs on `10774` (`LMB`), `11059` (`RMB`), `11481` (`Q`), `10289` (`F`), `13008` (`E`). | **Live-Flown (Flights 039–040) + Completed in Flight 041a/041b (Pending Live Playtest)**: All 12 `TgDevice` channels (`ch=48..56, 58..60`) live in Flights 039–040 with live Flame Lance, Charge, and Fireball firing (`FLIGHT-040_immortal_interactive`). Flight 041a/041b wired Fireball (`rep=38`) & Charge (`200.0` dmg) damage, Flame Lance ammo dedup + delayed regen, 2-bit `TG_REP_DEVICE_STATE`, `E` Immortal (`13008`, `ch=49`), and `RMB` Shield (`11059`, `ch=55`) deployable spawn (`TgDeploy_ShieldFernando`, `TgRepInfo_Deployable`, `TgEffectManager`) & idempotent teardown (unit/real-UPK verified; live playtest next). |
| **P1** | `replication.rs` (`TgDevice::ClientStartCooldown` `Rep=48`) | `hermetic_device_fernando_inhand_view` defines `nMode` as `Int` (32 bits -> `71` bits total). | Wire `ClientStartCooldown` is `40` bits (`7b` Rep=48 + `1b` flag + `32b` `fCooldownTime`), e.g. `7.0s` (Fireball), `10.0s` (Charge), `0.5s` (RMB Shield). | **Implemented & Unit/Real-UPK Verified (Flights 039–041b; Pending Flight 041 Live Playtest)**: `40b` schema aligned and emitted for `Q` Fireball (`7.0s`), `F` Charge (`10.0s`), and `RMB` Shield teardown (`0.5s` + `ClientInterrupt(false)`). |
| **P1** | `replication.rs` (`Ch 0` `0x27` `COMBAT_MESSAGE`) | Not emitted; damage is only logged/applied internally in `combat.rs`. | `Seq 37..97` emits `COMBAT_MESSAGE (0xfc698645)` (`59B`, `44B` `BIN_BLOB`) per damage/ability tick. | **Encoder Live (Flight 039) + 44B Layout Fixed in Flight 041a (Pending Live Playtest)**: 44-byte `BIN_BLOB` offsets verified via `CAP-05` + `ShippingPC-ChaosGame.exe` (`FUN_140d813f0`, `FUN_141576bf0`, `FUN_141564fd0`, `FUN_141673a50`: `+0x08/+0x0a` world XY, `+0x0c/+0x10` instigator/attacker, `+0x14/+0x16` target/target_owner `65 -> 64`) and unified with `ch=4` `Health(35)` + `r_CurrentPropValues[19](148)` + `ch=61` `r_nHealthCurrent(135)`. |
| **P2** | `replication.rs` (`TgDevice` `38, 39, 40, 55, 63` & `TgPlayerController` RPCs) | `Rep=78, 186, 199, 204, 243, 248` on `Ch 3` and `Rep=40` on `Ch 4` are unmapped in `hermetic_*_view()` (logged as unhandled/dropped). | `Ch 3` sends `Rep=78` (4s keepalive/ping), `Rep=186` (`ServerUpdateLevelVisibility`), `Rep=204` (bool), etc.; `Ch 4` sends `Rep=40` (`67x`, continuous fire). | **Partial — Core Combat RPCs Wired (Flights 040–041; Pending Flight 041 Live Playtest)**: Wired `ServerQueueProjectileExplode (38)`, Flame Lance `ServerRestartFireLoop` + `ServerInstantFireSingleImpact` deduplication, `ServerValidateDelayedRegenAmmoTransaction (55)` -> `ClientValidateDelayedRegenAmmoResponse (56)`, `TgPawn::ClientOnCrowdControlBreak (63)`, and Shield cancel/interrupt RPCs (`TgDevice::OnCanceled (63)` / `InterruptFiringServerOnly` / `ServerStopFire`). |
| **P2** | `replication.rs` (`FERNANDO_EQUIP_DEVICES` & `PRI` `4148b` open) | `FERNANDO_EQUIP_DEVICES` lists 11 items (missing `29030`); `PRI` open is minimal. | `SEND_INVENTORY` has `12` items (including `29030`); local `PRI` (`Ch 101`) opens with `4148` bits including device/deck array. | **Partial (Flight 039 + Flight 041b)**: 12-device set (`+29030`) and local PRI `r_nRequiredUltimateCharge (66)=100` / `r_nUltimateCharge (67)=100` implemented (`221` Rust workspace tests passing); `m_CardDeck` / talent / `ServerPurchaseItem` (`Rep=165`) wire capture remains open. |

**Next Step**: Execute the live interactive client playtest for **Flight 041a/041b** (implemented & unit/real-UPK verified with `221/221` Rust workspace tests and `cargo clippy --workspace --all-targets -- -D warnings` clean) to confirm visible damage numbers, archway HP drain, delayed ammo regen, Ultimate HUD & `E` Immortal (`13008`), and `RMB` Shield (`11059`) visuals in retail `8.1.5839.0`.
