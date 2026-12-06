<!-- SPDX-License-Identifier: Apache-2.0 -->
<!-- Copyright (c) 2026 Arafat Zahan (@kuasha420) -->
<!-- Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL) -->
<!-- Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework) -->

# Network Capture Plan & Preservation Matrix (`CAPTURE-PLAN-001`)

> **Document Standard**: `SPEC-2026-IMMORTAL-CAPTURE-PLAN-001`  
> **Target Retail Build**: *Paladins: Champions of the Realm* `8.1.5839.0` (*Wekono's Wake*, Jan 29 2025; Steam AppID `444090`, BuildID `17224948`, Depot `444091`, Manifest `8375037790896893010`)  
> **Retail Operational Context**: Active development ceased **February 6, 2025** (maintenance mode); retail servers remain online with automated weekly maintenance. Because retail dedicated UDP (`?exudp=2`) and post-handshake MCTS TCP `9000` are permanently encrypted on the wire (`UNK-CRYPTO-001` Archived), **unencrypted (`?exudp=0`) captures from the local headless Wine Retail Oracle (`ADOPT-09`)** are the primary protocol authority, supplemented only by lightweight solo retail `Launch.log` + UI screenshot preservation runs.  
> **Evidence Authority**: Cross-verified cleanroom synthesis of (1) pre-analyzed `8.1.5839.0` binary/schema metadata (`mcts_field_schema.json` — 3,731 tokens; 20 `ATgGame_Paladins*` classes; 47 `CMcts*` interfaces; `.dirtyroom/pcaps/` inventory), (2) local `ChaosGame` configuration/localization/cooked map assets (`DefaultGame.ini`, `DefaultEngine.ini`, `TgClient.int`, `Lang_INT.dat`, `8.1.5839.0-PC-402.sdd.orig`, 71 persistent map `.upk` packages), and (3) local Retail Oracle (`ADOPT-09`) captures (`CAP-04`).  
> **Cleanroom Membrane (`PSL-INV-007`)**: This specification contains zero proprietary source code, zero disassembly/decompilation listings, and zero PII/credentials. Raw `.pcapng` traces and `Launch.log` pairs remain strictly quarantined in `.dirtyroom/pcaps/` (`.gitignore`).

---

## 1. Executive Capture Strategy & Verified Inventory

### 1.1 Strategic Pivot: Why Local Oracle (`?exudp=0`) Supersedes Encrypted Retail PCAPs
Empirical analysis of `CAP-00`, `CAP-01`, `CAP-03`, and `CAP-04` established three structural facts that govern all remaining capture work:

1. **Retail Dedicated UE3 UDP (`?exudp=2`) Is Permanently Encrypted (`UNK-CRYPTO-001` Archived)**: `CAP-01` (`46,252` UDP pkts) and `CAP-03` (`53,008` UDP pkts) proved the 10-byte outer framing and `0x0010` handshake structure, but sequenced `0x0001` payloads from `Seq 1` onward use RFC 5114 2048-bit ephemeral DH + identical TX/RX `Salsa20` + 16B `AES-MAC`. Offline decryption is mathematically impossible without runtime key capture (`CCryptopp::GenSession`). Further retail `.pcapng`s cannot reveal `UActorChannel` gameplay RPCs or properties.
2. **Retail MCTS TCP `9000` Is Encrypted Post-Handshake (`flags=0x0100`)**: `mcts_only.pcap` is plaintext only through Frame 4 (`0xb44c4107`); Frames 6–8 perform RSA/session key exchange (2048-bit RSA modulus in `8.1.5839.0-PC-402.sdd.orig`), and **Frame 10 onward is encrypted ciphertext**. In retail `8.1.5839.0` release builds, `-dumpallmar` does not emit raw per-RPC plaintext dumps to `Launch.log`, though it logs `UMarshalChannel::CacheBandwidthCap`, client rate `48000`, and MCTS lobby status events.
3. **Unencrypted Local Retail Oracle (`ADOPT-09`, `?exudp=0`) Unblocks Everything**: `CAP-04_oracle_shootingrange.pcapng` (`3,912` UDP 7000 packets, `3,898/3,898` decoded with `0` errors) and local cooked `.upk` / binary static RE provide 100% plaintext wire visibility for UE3 gameplay, while the client natively speaks plaintext MCTS TCP `9000` to `immortal-server`.

> **Workspace Cleanup Note**: Legacy unfiltered host capture `pcaps/paladins_live_session.pcap` (`218.1 MB`, `CAP-00-LEGACY`, `0` UE3 UDP packets, >98% host noise) has been deleted; clean MCTS fixtures (`mcts_only.pcap`, `mcts_stream_6761.raw`, `live_paladins_launch.log`) remain in `pcaps/`.

### 1.2 Verified Capture Inventory (`.dirtyroom/pcaps/`)

| File (`.dirtyroom/pcaps/`) | Size | Date | SHA-256 Digest | Verified Coverage & Role |
| :--- | ---: | :--- | :--- | :--- |
| `CAP-04_oracle_shootingrange.pcapng` | 402.8 KB | `2026-11-24` | `ad989914f5efca7edd938f608cc7fcb07a497ce45ae4786196fca1a99756a9e0` | **Unencrypted Local Retail Oracle Baseline (`?exudp=0`, `EV-PCAP-004`)**. `3,912` UDP 7000 pkts (`25.45s` on `Shootingrange_P`); `3,898/3,898` non-empty decoded, `91/91` S->C `UActorChannel`s (`ch=3..93`), `907/907` S->C & `2,785/2,785` C->S bunches (`0` errors). Stayed in `Spectating` (`Hard(920)`); no playable firing/shop RPCs. |
| `CAP-04_oracle_shootingrange_Launch.log` | 232.0 KB | `2026-11-24` | *Quarantined* | Paired 1:1 client log (`EV-LOG-007`) confirming `Welcomed by server (Level: shootingrange_p, Game: TgGame.TgGame_Paladins)`. |
| `CAP-01_bot_siege_20261119.pcapng` | 34.7 MB | `2026-11-19` | `4f21c120e39c74dedc7803a781b8bc24a7a0998d76cb204538f4738cf39deb5d` | **Golden Retail Bot Siege Trace (Dawnforge / cgroup isolated, `EV-NET-003`)**. `46,252` dedicated UE3 UDP pkts (`20.153.152.2:9222?exudp=2`) + `3,503` MCTS TCP 9000 pkts (`20.153.141.80:9000`); `10.05 min` full match (`s_celestialfortress_p`). Proves 10-byte outer framing & `0x0010` handshake sizes; Seq 1+ UDP encrypted (`UNK-CRYPTO-001`). |
| `CAP-01_bot_siege_20261119_Launch.log` | 693.9 KB | `2026-11-19` | `16376a1dd649d32e9c906e04d90cf7165998dffec6c8cc437f156537889c2463` | Paired 1:1 retail log (`EV-LOG-004`, `8,245` lines). Confirms `20.153.152.2:9222?exudp=2`, `s_celestialfortress_p`, `TgGame.TgGame_Paladins_Siege_Practice`, `UMarshalChannel::CacheBandwidthCap`, and HUD mount/unmount. |
| `CAP-03_custom_baseline_20261119.pcapng` | 20.3 MB | `2026-11-19` | `02a5fa92d0e7332e0e7a4ac26349366d6c20cab6e3e036e74351e6c055c92696` | **Golden Retail Custom Match Trace (Jaguar Falls / cgroup isolated, `EV-NET-005`)**. `53,008` dedicated UE3 UDP pkts (`20.33.35.9:9113?exudp=2`) + `3,102` MCTS TCP 9000 pkts; `9.74 min` 1v1 (`sg_jaguarfalls_rework_p`, human Fernando + bot Evie). Primary proof of `UNK-CRYPTO-001` TX/RX Salsa20 keystream reuse (Frames 14612/14613). |
| `CAP-03_custom_baseline_20261119_Launch.log` | 241.5 KB | `2026-11-19` | `a1c6c179ebba83e094cd5c0da4250fd1292dc51c1ea99957c71a7ca5eba3b567` | Paired 1:1 retail log (`EV-LOG-006`, `2,866` lines). Confirms `20.33.35.9:9113?exudp=2`, `sg_jaguarfalls_rework_p`, `TgGame.TgGame_Paladins_Siege_Ranked`, point capture, and scorecard exit. |
| `CAP-00_shooting_range_20261119.pcapng` | 4.1 MB | `2026-11-19` | `9b3b78b0f3b813ac206bf49efc7d672092c9ae1238aa225cfe1ae681fcf4ee13` | **Refreshed Shooting Range Baseline (cgroup isolated, `EV-NET-004`)**. `6,010` clean packets on `nflog:42` (zero host leak): MCTS TCP `9000` (`3,106` pkts), UDP `9002` ping (`16` pkts), Vivox SIP (`10` pkts), `0` UE3 UDP packets (`NM_Standalone`). |
| `CAP-00_shooting_range_20261119_Launch.log` | 156.1 KB | `2026-11-19` | `58009f20b948c15acd63668961d4775b7c9308ce63f7cacd5c729a87b2f0c294` | Paired 1:1 retail log (`EV-LOG-005`, `1,701` lines). Confirms `Shootingrange_P` loaded locally as `NM_Standalone (0)`. |

### 1.3 Verified Retail Network Topology & Ports (`8.1.5839.0`)

```mermaid
flowchart LR
    Client["Paladins Retail Client 8.1.5839.0 (PComNetDriver)"]
    Disc["discovery.hirez.net (TCP 443 TLS)"]
    MCTS["Hi-Rez MCTS Lobby: 20.153.141.49 / 20.153.141.80 (TCP 9000, Encrypted)"]
    Ping["Hi-Rez Regional Ping: 20.157.19.11 / 20.153.152.2 (UDP 9002, 16B 0xBEEF)"]
    GameSrv["Dedicated Match Server: 20.153.152.2:9222 (?exudp=2, 27 Hz PComNetConn)"]
    Vivox["Vivox Voice: hrpp.www.vivox.com (TCP 443) + hrpp.disp.vivox.com (UDP 6250 SIP + RTP)"]
    Aux["CDN / EAC / EOS / RallyHere Telemetry (TCP 443 TLS)"]

    Client --> Disc
    Client --> MCTS
    Client --> Ping
    Client --> GameSrv
    Client --> Vivox
    Client --> Aux
```

> [!IMPORTANT]
> **Critical Port & Framing Discovery (`DefaultEngine.ini` vs. `BaseEngine.ini`)**: While stock UE3 defaults `URL.Port=7777`, `ChaosGame/Config/DefaultEngine.ini` overrides `URL.Port=7000` (`NetDriver=PlatformCommon.PComNetDriver`, `NetConnection=PlatformCommon.PComNetConn`, `NetServerMaxTickRate=27`, `MaxClientRate=24000`).
> - **Dedicated Retail (`?exudp=2`)**: 10-byte outer prefix (`[01 00 00 00] [seq 4B LE] [sub_flags 2B]`: `0x0010` handshake/PMTU, `0x0001` encrypted gameplay).
> - **Local Oracle / Cleanroom (`?exudp=0`)**: 6-byte `PComNetConn` outer prefix (`PCOM_PREFIX_LEN = 6`), plaintext UE3 bitstream.

---

## 2. Active Capture Queue (Reorganized & Pruned)

### 2.1 Track A — Primary Protocol Authority (Unencrypted Local Oracle `?exudp=0`, `ADOPT-09`)

| Status | Run ID | Priority | Target | Protocol Surfaces & Purpose |
| :---: | :--- | :---: | :--- | :--- |
| `[x]` | **`CAP-04`** | **Baseline** | Local Retail Oracle (`Shootingrange_P`, `Spectating`) | Unencrypted `?exudp=0` join + `91/91` initial `UActorChannel` opens (`ch=3..93`, `0` errors). Verified in `UACTOR_CHANNEL_WIRE_SPEC.md` and Flight 037. |
| `[ ]` | **`CAP-05`** | **P0 (Next)** | Local Retail Oracle (`Shootingrange_P`, Interactive Playable Spawn) | Unblocks **`OBL-PROP-001` / Flight 039**: capture plaintext `?exudp=0` wire payloads for active pawn possession/input unlock, movement (`ServerMove`), 1st-person `TgDevice` firing & ability RPCs, `ServerPurchaseItem` (`Rep=165`), and `m_CardDeck`. |

### 2.2 Track B — Optional Live Retail Preservation Runs (`Launch.log` + Screenshots Only, Solo)

Because retail wire payloads are encrypted, remaining live retail runs are strictly **low-effort solo `Launch.log` + UI screenshot preservation** while maintenance-mode retail servers remain online (do **not** block `CAP-05` or Flight 039 on these):

| Status | Run ID | Priority | Scope & Deliverables | Actions |
| :---: | :--- | :---: | :--- | :--- |
| `[ ]` | **`RET-01`** | **Optional (Solo ~5m)** | **Solo Menu & UI Walkthrough** (`Launch.log` + UI screenshots) | Launch retail client with `-log -dumpallmar`. Visit Main Menu, **Custom → Create** (including all 24 `[CustomMutators]` & draft dropdowns), **Ranked** tab, **Store / Item Store**, and **Champions → Loadouts** tabs. Capture screenshots of layouts/options and archive `Launch.log`. |
| `[ ]` | **`RET-02`** | **Optional (Solo ~10m)** | **Short Solo Bot / Custom Mode `Launch.log` Reference** (Onslaught, TDM, KOTH, Payload) | Run short ~60s solo Bot or 1v1 Custom matches for `ATgGame_Paladins_Onslaught`, `ATgGame_Paladins_TeamDeathMatch`, `ATgGame_Paladins_CrazyKing` (KOTH), and `ATgGame_Paladins_Payload` purely for plaintext `Launch.log` reference (map URLs, `TgGame.*` class names, HUD scene mount/unmount transitions, and end-of-match/exit logs). |

> [!NOTE]
> **Pruned Legacy Retail Capture IDs**: Previously planned encrypted retail runs (`CAP-02` Casual Siege, old `CAP-04` Ranked Siege, `CAP-05`–`CAP-14` full-match/multi-account/MCTS retail captures) have been **removed** from this plan. Because `?exudp=2` and post-Frame-8 MCTS TCP `9000` are encrypted on retail, those runs cannot provide wire decodes, and all project milestones (`M0`–`M7`) remain unblocked via local `?exudp=0` Oracle (`ADOPT-09`), local cooked `.upk`s (`71` maps), and static RE of `ShippingPC-ChaosGame.exe` + `MctsInterface.dll`.

---

## 3. Capture Methodologies & Run Hygiene SOP

### 3.1 Method A: Process Cgroup v2 + Netfilter NFLOG (`--mode cgroup`, Recommended for `CAP-05`)

Because cloud/oracle sockets can bind across ports `7000–9999`, cgroup v2 socket matching isolates 100% of game traffic without host noise:

1. **Systemd Slice & Netfilter Queue**: Game and Proton/Wine processes run inside `immortalcapture.slice`, matched via `nftables` (`meta cgroup "immortalcapture.slice" counter log prefix "[immortal-capture] " group 42`) and recorded with `dumpcap -i nflog:42`.
2. **Valve Scope-Escape Mitigation**: Exporting `PRESSURE_VESSEL_SYSTEMD_SCOPE=0 STEAM_LAUNCH_WRAPPER_SCOPE=0` prevents `steam-launch-wrapper` from migrating processes out of `immortalcapture.slice`.
3. **Automated CLI Workflow (`agyis capture` / `agyis pcap`)**:
   ```bash
   # Start isolated capture daemon (e.g., CAP-05_oracle_interactive or RET-02_mode_logs)
   agyis capture start --mode cgroup --run-id CAP-05_oracle_interactive

   # Stop capture daemon, archive Launch.log, and compute SHA-256 manifests
   agyis capture stop

   # Convert NFLOG PCAPNG to DLT_RAW (101) or inspect UE3 packets directly
   agyis pcap convert <file.pcapng> -o <file_classic.pcap>
   agyis pcap decode <file.pcapng> -p 7000 -n 50
   ```

### 3.2 Method B: Network Interface BPF Filtering (`--mode filter`, Non-Root Fallback)

When `sudo` / cgroup netfilter is unavailable:

```bash
RUN_ID="RET-02_mode_logs"
STAMP="$(date -u +%Y%m%d)"
CAP_DIR="/mnt/fast_data/re_dirtyroom/paladins_8.1.5839.0/pcaps"
IFACE="$(ip route get 20.153.141.49 | awk '{for(i=1;i<=NF;i++) if($i=="dev"){print $(i+1); exit}}')"

BPF_FILTER='(
  (tcp port 9000) or
  (udp port 9002) or
  (udp port 6250) or
  (udp port 53 or tcp port 53) or
  (host 20.153.141.49 or host 20.153.141.80 or host 51.8.226.76 or host 85.236.98.253) or
  (udp and not broadcast and not multicast
    and not port 5353 and not port 1900 and not port 123 and not port 443
    and not portrange 137-138 and not portrange 19302-19350 and not portrange 27000-27060)
)'

tshark -i "$IFACE" -s 0 -f "$BPF_FILTER" -w "${CAP_DIR}/${RUN_ID}_${STAMP}.pcapng"
```

### 3.3 Standard Run Hygiene Invariants

1. **Logging Flags**: Launch with `-log -dumpallmar` (accepted without EAC kick in `PF-1`).
2. **Artifact Archival (`.dirtyroom/pcaps/`)**:
   - For **`CAP-05`** (and any `.pcapng` trace): archive the 4 paired artifacts (`<run_id>.pcapng`, `<run_id>_Launch.log`, `<run_id>_notes.md`, and `SHA256SUMS.txt` entry).
   - For **`RET-01` / `RET-02`**: archive `<run_id>_Launch.log`, screenshots, and `<run_id>_notes.md` (`.pcapng` optional).
3. **Zero-PII Cleanroom Boundary (`PSL-INV-007`)**: Never commit raw `.pcap`, `.pcapng`, `.raw`, screenshots with account PII, or `Launch.log` files to git. Scrub home IPs (`192.0.2.x`), Steam tickets, EOS tokens, and third-party names before citing evidence; record only immutable SHA-256 digests in `docs/specs/CLEANROOM_LEDGER.md`.

---

## 4. Verified Reference Appendix (Static Local Ground Truth)

### 4.1 Binary/Local-Asset vs. Online Wiki Discrepancies

| # | Subject | Online Wiki / Community Claim | Verified Binary / Local Asset / Pcap Evidence | Impact |
| :--- | :--- | :--- | :--- | :--- |
| **1** | **Shooting Range Hosting** | Runs on a dedicated online server. | `live_paladins_launch.log` + `CAP-00` prove solo Shooting Range (`mapGameId = 1615`) runs locally as **`NM_Standalone (0)`** (`0` UE3 UDP pkts). | Solo Shooting Range testing uses `immortal-server` / `ADOPT-09` Oracle (`CAP-04`/`CAP-05`). |
| **2** | **UE3 Match Server UDP Port** | Emulators & stock UE3 docs assume UDP `7777`. | `DefaultEngine.ini` overrides `URL.Port=7000` (`NetServerMaxTickRate=27`, `MaxClientRate=24000`), and cloud servers use dynamic ports. | Captures must target port `7000` (Oracle) / `7000–9999` (cloud), not `7777` only. |
| **3** | **Custom Game Mutators** | Vague "Health Scaling", "Damage Output", "Respawn Timer / Bot Fill". | `TgClient.int` `[CustomMutators]` proves **24 mutators across 6 categories**; no Health Scaling or Respawn Timer mutators exist (`UICustomGame` confirms `m_lsAddBot`). | Exact 24-mutator schema documented in Section 4.2. |
| **4** | **Ranked / Custom Draft Bans** | Ranked has 4/6/8 bans; Custom Draft labels ambiguous. | `TgClient.int` defines 5 labels (`Random Pick`, `Blind Pick`, `Draft Pick`, `Draft Pick (4 Bans)`, `Draft Pick (6 Bans)`) + `OPEN DRAFT` / `RANKED DRAFT`; `BANS_PER_TEAM` (`2720`) scales >6. | Custom/Ranked UI options logged optionally in `RET-01`; wire schemas live in static RE. |
| **5** | **Clans & Bounty Store** | Scrapped / removed in 2023. | `MctsInterface.dll` still exports 50 `CMctsClan` methods (`CLAN_*` tokens `1389–1397`). | Classified as dead/legacy SMITE-lineage code; excluded. |
| **6** | **KOTH / Wave Defense Maps** | 4 KOTH maps (incl. Magistrate's Archives) and 3 Wave Defense maps. | `CookedPCConsole/` has 4 `KOTH_*`/`KTM_KOTH*` UPKs (shares `ON_MAv2_MagistratesArchives_P`) and 4 `PvE_*` UPKs (`PvE_Marauders` + `_Hard`). | KOTH `mapGameId` / `Launch.log` behavior optionally verified in `RET-02`; all UPKs already local. |

### 4.2 Game Mode Taxonomy, 24 Custom Mutators & 71 Local Cooked Maps

Binary analysis recovered **20 `ATgGame_Paladins*` classes**, `DefaultGame.ini` defines **35 `TgGame.*` sections**, and `ChaosGame/CookedPCConsole/` already contains **71 persistent map `.upk` packages** locally on disk:

| Mode / Queue Family | Binary `ATgGame_*` Class / INI Section | Key Identifiers | Preservation / Reference Source |
| :--- | :--- | :--- | :--- |
| **Casual / Bot / Ranked Siege** | `ATgGame_Paladins_Siege` (`_Practice`, `_Ranked`) | `GAME_MODE_VALUE_ID` (`2417`), `MATCH_QUEUE_ID` (`703`), `nMapId` 1575–1907 | `CAP-01`, `CAP-03` (`Launch.log`s + `?exudp=2` baselines), 20 local `SG_*`/`S_*` UPKs |
| **Onslaught** | `ATgGame_Paladins_Onslaught` (`400` tickets, `+5`/kill, `+1`/s) | `m_mcOnslaught`, `nMapId` 1679–1896 | `RET-02` (optional `Launch.log`), 5 local `ON_*` UPKs |
| **Team Deathmatch (TDM)** | `ATgGame_Paladins_TeamDeathMatch` (`40` kills, 3s respawn) | `ATgRepInfo_Game_TeamDeathMatch`, `ALLOW_DUPLICATE_CHARACTERS` (`2891`) | `RET-02` (optional `Launch.log`), 11 local `TD_*`/`TDM_*` UPKs |
| **King of the Hill (KOTH)** | `ATgGame_Paladins_CrazyKing` (90s hill rotation) | `m_mcCrazyKing`, KOTH mutators | `RET-02` (optional `Launch.log`), 4 local `KOTH_*`/`KTM_KOTH*` UPKs |
| **Payload** | `ATgGame_Paladins_Payload` (2-round escort, 1000 credits) | `ATgRepInfo_Game_Payload`, `SpawnPayloadGhost`, `nMapId` 1667–1867 | `RET-02` (optional `Launch.log`), 3 local `FPM/IPM/TPM_P_v01` UPKs |
| **Shooting Range** | `ATgGame_Paladins_ShootingRange` (`9999` credits) | `mapGameId = 1615` (`Shootingrange_P`) | `CAP-00`, `CAP-04` (`?exudp=0`), **`CAP-05` (Next)** |
| **Wave Defense / Survival / Tutorial / Retired LTMs** | `WaveDefense`, `Survival`, `Tutorial`, `SiegeRedux`, `Flagball`, `HeavenAndHell`, `SiegeRemix`, `Test Maps` | `PvE_*`, `IAM/TAM_P_v01`, `FT_P_v01`, `SGB_*`, `FB_Dragon_Ruins`, `SG_T*` | 100% preserved locally in `CookedPCConsole/` + `DefaultGame.ini` + Ghidra |

#### All 24 Verified Custom Gameplay Mutators (`TgClient.int` `[CustomMutators]`)
- **Combat & Abilities (4)**: `Setting_BasicAttackDamage`, `Setting_GlobalCooldownReduction`, `Setting_UltCooldownReduction`, `Setting_DisableCauterizeScaling`
- **Physics & Movement (3)**: `Setting_GlobalMovementSpeed`, `Setting_GravityScale`, `Setting_JumpMultiplier`
- **Health (1)**: `Setting_DisableHealthRegen`
- **Economy / Credits (7)**: `Setting_StartingCredits`, `Setting_DisableCreditSpooling`, `Setting_CreditsToGivePerTick`, `Setting_TickCreditsFreq`, `Setting_CreditsForHoldingObjective`, `Setting_CreditsBonusPerContested`, `Setting_CreditsForHoldingPayload`
- **KOTH Scoring (3)**: `Setting_CreditsOnHillControl`, `Setting_TicketsOnHillControl`, `Setting_TicketsOnKill`
- **Items, Loadouts, Talents & Subclasses (6)**: `Setting_DisableItemStore`, `Setting_UsesItemStoreV2`, `Setting_DisableLoadouts`, `Setting_SetLoadoutCardLevels`, `Setting_EventTalentVendorId` (`1167` Standard / `11856` Removed), `Setting_UsesGenericPassives`

#### Local Cooked Map Inventory (`ChaosGame/CookedPCConsole/` — 71 Persistent Maps)

| Mode Group | UPK Prefix | Count | Active Venues / Notes |
| :--- | :--- | ---: | :--- |
| **Siege Core & Reworks** | `SG_*`, `S_*`, `SGA_*` | **20** | 15 active venues (16 w/ Stone Keep Day/Night; Serpent Beach `SG_SerpentBeach_RW_P`; Dawnforge `S_CelestialFortress_P`) |
| **Siege Beyond / Classic / Test** | `SGB_*` (4), `FMM/IMM/TMM*` (3), `SG_T*` (9) | **16** | Vaulted/LTM maps preserved locally as cooked `.upk` |
| **Onslaught & Legacy Arena/Survival** | `ON_*` (5), `BMO/IAM/TAM_P_v01` (3) | **8** | 5 active Onslaught maps + 3 Survival/Arena maps |
| **King of the Hill (KOTH)** | `KOTH_*`, `KTM_KOTH*` | **4** | 4 active KOTH maps |
| **Team Deathmatch & CTF** | `TD_*`, `TDM_*`, `KTM_TD*` (11), `TDM_StoneKeepCTF_P` (1) | **12** | 6 matchmaking TDM maps + *Throne* + 1 CTF LTM map |
| **Payload** | `FPM/IPM/TPM_P_v01` | **3** | *Greenwood Outpost*, *Frostbite Caverns*, *Hidden Temple* |
| **Wave Defense (PvE)** | `PvE_*` | **4** | *Brightmarsh*, *Primal Court*, *Marauder's Port* (+ `Hard` Champion Difficulty) |
| **Flagball / Training / Lobby** | `FB_Dragon_Ruins`, `FT_P_v01`, `Shootingrange_P`, `LobbyMapV4_P` | **4** | *Dragon's Call*, *Basic Tutorial*, *Shooting Range*, *Main Menu Lobby* |
| **TOTAL** | **All Persistent Maps** | **71** | **100% locally cooked in `ChaosGame/CookedPCConsole/`** |

### 4.3 Protocol & Obligation Coverage Status Matrix

| Protocol Layer / Unknown ID | Specific Wire Surface | Authority / Source | Status |
| :--- | :--- | :--- | :--- |
| **`UNK-MCTS-001`** | MCTS TCP `9000` 2-step Hello + RSA/Session Key Exchange (`0xb44c4107`) | `mcts_only.pcap` + Ghidra | **Closed / Captured** |
| **`UNK-MCTS-002`** | MCTS RPC Function Hash Map & Subsystem Rowsets (`1,084` fns / `3,731` tokens) | Offline `ShippingPC-ChaosGame.exe` + `MctsInterface.dll` RE | **Unblocked (Static RE)** |
| **`UNK-UDP-003`** | UE3 Post-`NMT_Join` `NMT_Uses*` (`0x07`/`0x2C`/`0x2D`), `NMT_Have`, `0x2A` | `ADOPT-09` Oracle (`CAP-04`) + Flight 037 | **Closed (`OBL-UDP-003` Satisfied)** |
| **`UNK-UDP-004`** | UE3 Ch3+ `UActorChannel::ReceivedBunch` Pawn Spawn, Property & Movement | `ADOPT-09` Oracle (`CAP-04`) + Flight 037 | **Closed (`OBL-UDP-004` Satisfied)** |
| **`UNK-PROP-001`** | Playable input/abilities, `TgDevice` 1st-person firing, `ServerPurchaseItem`, `m_CardDeck` | **`CAP-05` Local Oracle (`?exudp=0`)** + `TgGame.upk` RE | **Open (`OBL-PROP-001` — Flight 039)** |
| **`UNK-CRYPTO-001`** | Retail `?exudp=2` UDP Cipher (`DH` + identical TX/RX `Salsa20` + `AES-MAC`) | `CAP-01`/`CAP-03` + `0x1400dcac0` RE | **Archived / Superseded by `?exudp=0`** |
