<!-- SPDX-License-Identifier: Apache-2.0 -->
<!-- Copyright (c) 2026 Arafat Zahan (@kuasha420) -->
<!-- Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL) -->
<!-- Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework) -->

# Modular Champion Integration Guide ⚔️🛡️

This handbook establishes the standardized process for community contributors and autonomous agents to integrate new playable champions into **Project Immortal** beyond Fernando (such as Viktor, Cassie, Ying, Androxus, or Barik).

Every champion integration involves asset discovery, package decompression, bulk data extraction, cleanroom data model registration, and network bunch handling.

---

## 1. Champion Asset Discovery

All champion assets in *Paladins: Champions of the Realm* reside in cooked Unreal Engine 3 package archives located within your local client installation:

```text
$PALADINS_INSTALL_PATH/ChaosGame/CookedPCConsole/
```

### Primary Champion Package Naming

Each champion has a dedicated asset package following the naming convention `<CHAMPION>_ASSETS_SF.upk`:

| Champion | Primary Package Name | Character Class | Primary Role |
| :--- | :--- | :--- | :--- |
| **Fernando** | `FERNANDO_ASSETS_SF.upk` | `TgPawn_Fernando` | Front Line |
| **Viktor** | `VIKTOR_ASSETS_SF.upk` | `TgPawn_Viktor` | Damage |
| **Cassie** | `CASSIE_ASSETS_SF.upk` | `TgPawn_Cassie` | Damage |
| **Ying** | `YING_ASSETS_SF.upk` | `TgPawn_Ying` | Support |

### Unreal Package (UPK) Binary Structure

Each champion package begins with the standard Unreal Engine package summary:

```text
+-------------------------------------------------------------------+
| Unreal Package Summary (FPackageFileSummary)                      |
|  - Tag: 0x9E2A83C1 (Unreal Signature)                             |
|  - FileVersion: >= 860                                            |
|  - PackageFlags: PKG_Cooked | PKG_Compressed (0x02000000)         |
|  - CompressionFlags: COMPRESS_LZO (0x02) or COMPRESS_ZLIB (0x01)  |
+-------------------------------------------------------------------+
| NameTable (FTableEntry)                                           |
|  - Array of FString names, referenced by 0-indexed NameIndex       |
+-------------------------------------------------------------------+
| ImportTable (FObjectImport)                                       |
|  - External references to Core, Engine, and ChaosGame classes     |
+-------------------------------------------------------------------+
| ExportTable (FObjectExport)                                       |
|  - SkeletalMesh, AnimSet, PhysicsAsset, MaterialInstanceConstant  |
+-------------------------------------------------------------------+
| Compressed Chunk Table (if PKG_Compressed)                        |
|  - Array of FCompressedChunkHeader (Uncompressed/Compressed Size) |
+-------------------------------------------------------------------+
```

---

## 2. Texture & Audio Bank Extraction

### 1. Bulk Data & Texture File Cache (`.tfc`)

Champion character textures (diffuse, normal, specular, mask maps) are rarely stored directly inside the UPK file itself. Instead, Unreal Engine cooks mipmaps into shared **Texture File Cache** files:

```text
ChaosGame/CookedPCConsole/CharNormals0.tfc
ChaosGame/CookedPCConsole/CharTextures0.tfc
ChaosGame/CookedPCConsole/Lighting0.tfc
ChaosGame/CookedPCConsole/Textures0.tfc
```

#### Resolving Mipmaps
When inspecting a `UTexture2D` object in the package:
1. Parse the `FTexture2DMipMap` array.
2. For each mip level, read the `FByteBulkData` descriptor.
3. Check the bulk data flags:
   - `BULKDATA_StoreInSeparateFile`: The texture data resides in the external `.tfc` container referenced by filename.
   - `BULKDATA_CompressedLZO` / `BULKDATA_CompressedZLIB`: Payload chunk must be decompressed before saving.
4. Extract the top mip level to standard `.dds` format using `immortal-extract`.

### 2. Audio Bank Preservation (Wwise `.pck` / `.bnk` / `.wem`)

Sound assets for champion voice lines, weapon fire effects, and ultimate abilities are packaged exclusively as Audiokinetic Wwise containers (`AKPK` v1 `.pck` archives containing `BKHD` v120 soundbanks and `0xFFFF` Wwise Vorbis `.wem` streams — there are no FMOD `.bank` files):

```text
ChaosGame/CookedPCConsole/Init.pck
ChaosGame/CookedPCConsole/WWB_PC_Knight.pck
ChaosGame/CookedPCConsole/WWB_ENV_Abyss.pck
```

#### Audio Extraction Pipeline
- Locate sound cue references (`SoundCue`, `AkAudioEvent`) within the champion's `ExportTable`.
- Extract `.wem` streams from the corresponding soundbank.
- Map the Sound Event ID to the champion's cleanroom ability trigger table.

---

## 3. Declarative Champion Registration in `immortal-entities` (1-File Workflow)

With Wave 1–3 modularization complete, adding a new champion requires **only 1 file** under `crates/immortal-entities/src/champions/<champ>.rs` — zero manual `mod.rs` registration or server boilerplate is required for declarative kits.

### Step 1: Create `crates/immortal-entities/src/champions/<champ>.rs`

Define `pub const SPEC: ChampionSpec = ChampionSpec { ... };` using typed newtypes (`ChampionId(<u32>)`, `AbilityId`, `DeviceId`, `BotTemplateId`, `TalentId`, `CardId`) from `immortal_core` (re-exported in `crates/immortal-core/src/ids.rs`, where shared named `pub const` IDs can also be added optionally).

```rust,ignore
use crate::abilities::{AbilityBehavior, ProjectileSpec};
use crate::catalog::{
    AbilitySlot, AbilitySpec, ChampionBaseStats, ChampionSpec,
};
use immortal_core::{AbilityId, BotTemplateId, ChampionId, DeviceId};

pub const ANDROXUS_ABILITIES: &[AbilitySpec] = &[AbilitySpec {
    id: AbilityId(22051),
    slug: "androxus-revolver",
    name: "Revolver",
    slot: AbilitySlot::Primary,
    device_id: DeviceId(0),
    cooldown_secs: 0.0,
    base_damage: 520.0,
    duration_secs: 0.0,
    range_uu: 3000.0,
    behavior: Some(AbilityBehavior::Projectile(ProjectileSpec {
        radius_uu: 12.0,
        velocity_uu_per_sec: 12000.0,
        base_damage: 520.0,
        pierce_bonus_ratio: 0.0,
        cooldown_secs: 0.36,
    })),
    description: "Semi-automatic cursed revolver.",
}];

/// Canonical Androxus `ChampionSpec` (auto-discovered by `build.rs`).
pub const SPEC: ChampionSpec = ChampionSpec {
    id: ChampionId::ANDROXUS,
    legacy_marshal_id: None,
    bot_template_id: BotTemplateId::ANDROXUS,
    slug: "androxus",
    name: "Androxus",
    pawn_class: "TgPawn_Androxus",
    pawn_archetype_net_index: None,
    default_skin_id: 0,
    default_weapon_skin_id: 0,
    voice_pref_id: None,
    physical_type: None,
    pacing_type: None,
    base_stats: ChampionBaseStats {
        max_health: 2100.0,
        ground_speed: 350.0,
        mount_ground_speed: 595.0,
        collision_radius: 45.0,
        collision_height: 180.0,
        head_radius: 20.0,
        ammo_capacity: 6,
        required_ult_charge: 100,
        power_pool_max: 100.0,
    },
    abilities: ANDROXUS_ABILITIES,
    devices: &[],
    talents: &[],
    cards: &[],
    is_playable_vertical_slice: false,
};
```

See `crates/immortal-entities/src/champions/fernando.rs` for the full playable vertical-slice reference (`12` `DeviceSpec` entries, `5` abilities, `AbilityBehavior` descriptors, and `TgGame.upk` `NetIndex` constants), and `crates/immortal-entities/src/champions/{cassie,evie,viktor,ying}.rs` for concise roster definitions.

### Step 2: Automatic `build.rs` Sorted Discovery & Duplicate-ID Guard

1. **Compile-Time Auto-Discovery (`crates/immortal-entities/build.rs`)**:
   - Scans `src/{champions,items,maps,presets}/*.rs` (excluding `mod.rs`), sorts stems lexicographically, and emits `ALL_CHAMPIONS`, `ALL_ITEMS`, `ALL_MAPS`, and `ALL_PRESETS` into `OUT_DIR`.
   - Registry lookups (`champion_by_id`, `champion_by_legacy_id`, `champion_by_slug`, `ChampionSpec::by_id`, `ChampionSpec::by_slug`) include your champion immediately.
2. **Duplicate-ID & Referential Integrity Guard (`validate_unique_ids()`)**:
   - Implemented in `crates/immortal-entities/src/resolve.rs` and enforced by `crates/immortal-entities/tests/catalog_tests.rs`.
   - Rejects duplicate `ChampionId`s, duplicate champion `slug`s, duplicate `legacy_marshal_id`s, colliding per-champion `DeviceId`s or UE3 `channel_index` values, duplicate `AbilityId`s / `slug`s, missing `device_id` references when `is_playable_vertical_slice: true`, and mismatched `TalentSpec` / `CardSpec` IDs or `champion_id` ownership.
3. **Stat & Loadout Composition (`EffectiveKit::resolve`)**:
   - `EffectiveKit::resolve(champ, talent, cards, items, preset)` composes `StatModifiers` across champion base stats, selected `TalentSpec`, ranked `CardSpec`s, shop `ItemSpec` tiers (`1..=3`), and active `BalancePresetSpec` (`retail-8-1` default or opt-in `jimhas-op-fernando`), clamping CDR at `MAX_COOLDOWN_REDUCTION` (`0.75`) unless `zero_cooldowns` is set.

### Step 3: Author Hermetic Unit Tests

Verify sorted discovery, duplicate-ID validation, and `EffectiveKit::resolve` behavior in `crates/immortal-entities/tests/catalog_tests.rs`:

```bash
cargo test -p immortal-entities
```

---

## 4. Network Bunch Handling & Optional Runtime Overrides

Declarative champion definitions in `immortal-entities` require no server code edits unless the champion uses custom stateful UE3 wire / deployable mechanics (such as directional deployable barriers, custom `TgEffectManager` state flags, or multi-stage projectile/channel lifecycles).

When a champion needs custom UE3 replication hooks:
- Add an optional thin wire runtime module under `crates/immortal-server/src/runtime/champions/<champ>/` and register it in `crates/immortal-server/src/runtime/champions/mod.rs`.
- Follow `crates/immortal-server/src/runtime/champions/fernando/{mod,abilities,flame_lance,shield}.rs` as the golden reference for routing `ServerStartFire`, `ServerStopFire`, deployable opens/closes, and `EffectiveKit` stat consumption (`SessionConfig::resolve_kit` in `crates/immortal-server/src/config.rs`).

When emulating matches in `immortal-server` and `immortal-net`, each champion actor replicates state to clients over Actor Channels (`CHTYPE_Actor = 2`, `ChIndex >= 3`):

```text
+------------------------------------------------------------------------+
| UNetConnection Channel 3+ (Actor Channel, CHTYPE_Actor = 2)            |
|  - Actor: TgPawn_<CHAMPION> (Spawned via ActorBunchCodec / NetIndex)   |
|  - Devices: TgDevice_* channels avoiding PRI/GRI/TaskForce (57,61,70,80,81)|
|  - Bunch Flags: BUNCH_Open | BUNCH_Reliable                            |
+------------------------------------------------------------------------+
| Replicated Properties & RPCs:                                          |
|  - Location (FVector: X, Y, Z packed) & Rotation (FRotator)            |
|  - Health / r_CurrentPropValues / PRI Ultimate & PowerPool             |
|  - TgDevice states (2-bit TG_REP_DEVICE_STATE) & TgEffectManager masks |
+------------------------------------------------------------------------+
```

---

## 5. Tool-Native Reverse Engineering Reminder

> [!CAUTION]
> **No Throwaway Python Scripts**: Inspecting package export tables, name tables, and property offsets must always be performed using `immortal-extract` (`immortal-upk` / `agyis upk`) or the native `agyis re` CLI (`agyis re find`, `agyis re decompile`). Never author ad-hoc Python scrapers, which risk copyright contamination and data drift.

```bash
# Inspect indexed binary symbols, strings, and RTTI natively via agyis re
./agyis re status
./agyis re find "TgPawn_" --type rtti

# Inspect cooked UPK properties, NetCache tables & assembly.dat natively via agyis upk
./agyis upk summary TgGame.upk
./agyis upk netcache TgGame.upk --class TgPawn_
./agyis upk assembly --search Fernando --limit 5

# Run immortal-extract tests
cargo test -p immortal-extract
```

---

## 6. Champion Contribution Checklist

Before submitting a champion integration PR, ensure every step is checked:

- [ ] **Asset Discovery**: Verified UPK and TFC locations in legally acquired client (`$IMMORTAL_UPK_DIR` / `$PALADINS_INSTALL_PATH`).
- [ ] **Native Inspection**: Export table / `NetCache` / symbols inspected via `agyis upk` and `agyis re`; findings recorded.
- [ ] **Obligations Ledger**: New slice added in `.agents/ledger/slices/<champ>.json` and compiled via `python3 scripts/ci/generate_ledger.py` (updating `.agents/ledger/` & `docs/specs/CLEANROOM_LEDGER.md`).
- [ ] **1-File Entity Registration**: `crates/immortal-entities/src/champions/<champ>.rs` added (`build.rs` auto-discovery, `validate_unique_ids()`, and `EffectiveKit` verified via `cargo test -p immortal-entities`).
- [ ] **Optional Runtime Override**: Thin wire module added under `crates/immortal-server/src/runtime/champions/<champ>/` only if custom UE3 deployable/channel state is needed.
- [ ] **Verification Gates**: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `python3 scripts/ci/check_modularity.py`, and `./agyis verify --spec && ./agyis verify` pass with exit code `0`.
- [ ] **DCO Sign-off**: Commit signed off with `git commit -s`.
