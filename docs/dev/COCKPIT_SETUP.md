<!-- SPDX-License-Identifier: Apache-2.0 -->
<!-- Copyright (c) 2026 Arafat Zahan (@kuasha420) -->
<!-- Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL) -->
<!-- Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework) -->

# Workstation Setup & Cockpit Bootstrap Runbook 🚀🖥️

This runbook documents the complete local workstation setup, toolchain requirements, cleanroom verification workflow, and Bring Your Own Data (BYOD) asset extraction procedures for **Project Immortal**.

---

## 1. Quickstart: Single-Command Developer Bootstrap

On modern Linux workstations (Ubuntu 22.04+, Arch Linux, Fedora 40+), bootstrap your environment and verify the cleanroom toolchain in one pipeline:

```bash
# Clone the repository and enter the workspace
git clone https://github.com/project-immortal/immortal.git
cd immortal

# Verify toolchain and run workspace build, tests, and cleanroom verification
rustup update stable && cargo build --workspace && cargo test --workspace && ./agyis verify
```

For fully hermetic manual bootstrap, proceed through the prerequisite checklist below.

---

## 2. Prerequisites & Toolchain Checklist

Ensure your development workstation meets the required system specifications and runtime environments:

| Component | Minimum Version | Installation / Verification Command | Purpose |
| :--- | :--- | :--- | :--- |
| **Operating System** | Linux x86_64 (Kernel 6.1+) | `uname -srm` (Ubuntu 22.04+, Arch, Fedora) | Wayland / X11 native development |
| **Rust Toolchain** | Rust 1.80.0+ | `rustup update stable && rustc --version` | Compiler, standard library, and runtime |
| **Rust Components** | clippy, rustfmt | `rustup component add clippy rustfmt` | Strict linting (`-D warnings`) & formatting |
| **Node.js** | Node.js v24+ | `node --version && pnpm --version` | Documentation automation & harness tooling |
| **Java Runtime** | OpenJDK 21 | `java -version` | AST analysis, Ghidra integration & schemas |
| **REA CLI** | REA CLI v6.9.0+ | `rea --version` | Native cleanroom reverse engineering assistant |
| **mdBook Toolchain** | mdbook & mdbook-mermaid | `cargo install mdbook mdbook-mermaid` | Architectural documentation rendering |
| **Steam Paladins Path** | Paladins v8.1+ | See `PALADINS_INSTALL_PATH` below | BYOD asset extraction source |

### Setting Up the Steam Paladins Path

Project Immortal requires a valid, legally acquired installation of *Paladins: Champions of the Realm* via Steam. Define the installation directory in your environment:

```bash
# For default Steam library locations:
export PALADINS_INSTALL_PATH="$HOME/.steam/steam/steamapps/common/Paladins"

# For secondary or custom Steam library mounts:
# export PALADINS_INSTALL_PATH="/path/to/SteamLibrary/steamapps/common/Paladins"
# export IMMORTAL_UPK_DIR="$PALADINS_INSTALL_PATH/ChaosGame/CookedPCConsole"
# export IMMORTAL_DIRTYROOM="/path/to/dirtyroom/paladins_8.1.5839.0"
# export IMMORTAL_STATE_DIR=".dirtyroom/state"

# Verify the ChaosGame asset directory exists:
ls -d "$PALADINS_INSTALL_PATH/ChaosGame/CookedPCConsole"
```

You can persist this variable in your user profile (`~/.bashrc`, `~/.zshrc`) or workspace `.env` file.

---

## 3. Running the Test Suite Hermetically

Project Immortal adheres strictly to **PSL-INV-001 (Universal Automated Verification Standard)**: tests must execute as fast and hermetically as possible without untracked network calls or state leakage.

### Fast Workspace Unit & Integration Tests

```bash
# Execute entire test suite across all workspace crates (asserting sub-second execution)
cargo test --workspace

# Run tests with backtrace on failure
RUST_BACKTRACE=1 cargo test --workspace -- --nocapture
```

The workspace suite executes across all 5 crates (`immortal-core`, `immortal-entities`, `immortal-extract`, `immortal-net`, `immortal-server`), with unit tests completing in sub-second time and the full loopback integration suite completing in ~1–2s.

### Strict Quality, Modularity & Command Test Gates

```bash
# Strict clippy check with warnings treated as hard errors
cargo clippy --workspace --all-targets -- -D warnings

# Code formatting compliance
cargo fmt --all -- --check

# Verify crate DAG boundaries & modularity fitness
python3 scripts/ci/check_modularity.py

# Run hermetic Python workspace command tests
pytest .agents/commands/tests/
```

---

## 4. Running Cleanroom Verification

Before committing changes or submitting pull requests, run the automated cleanroom verification gates to assert compliance with legal airlocks and obligation ledgers:

```bash
# Verify cleanroom specifications against schema rules
agyis verify --spec

# Run full project cleanroom audit and evidence validation
agyis verify
```

### Ledger Validation

Author new claims in `.agents/ledger/slices/*.json` and compile unified ledger outputs before verifying:

```bash
python3 scripts/ci/generate_ledger.py
```

The verification runner checks the following generated files:
- `.agents/ledger/obligation_ledger.json`: Typed REA 6.9.0+ obligation ledger validated via `rea build-reconstruction-obligation-ledger` (alongside `obligations.json` / `manifest.json` / `evidence_bundle.json` and `docs/specs/CLEANROOM_LEDGER.md`).
- `.agents/ledger/evidence_bundle.json`: Confirms immutable SHA-256 cryptographic digests of dirty-room observations without storing copyrighted binaries in git.

---

## 5. Bring Your Own Data (BYOD) Asset Extraction Workflow

### The Inviolable BYOD Invariant

> [!IMPORTANT]
> **Zero Copyrighted Asset Distribution**: The Project Immortal repository contains zero proprietary meshes, textures, sound banks, or Unreal packages. All assets must be extracted locally from the developer's legally owned client.

### Extracting Local Assets

Run the extraction CLI (`immortal-upk` / `agyis upk`) and examples via `immortal-extract`:

```bash
# Inspect UPK packages and assembly.dat via the immortal-upk CLI or agyis upk
cargo run -p immortal-extract --bin immortal-upk -- summary "$IMMORTAL_UPK_DIR/TgGame.upk"

# Run UPK package inspection & extraction examples against local CookedPCConsole UPKs
cargo run -p immortal-extract --example smoke_extract_fernando
cargo run -p immortal-extract --example extract_weapon_flame_lance
```

Extracted assets are written directly to `assets/extracted/` which is ignored by `.gitignore`.

---

## 6. Building the Architectural Documentation

Build and preview the mdBook documentation locally:

```bash
# Build and test the static book (including Rust doc tests)
mdbook build docs && mdbook test docs

# Serve documentation with live reloading on http://localhost:3000
mdbook serve docs --open
```
