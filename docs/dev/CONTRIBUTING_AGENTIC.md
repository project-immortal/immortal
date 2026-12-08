<!-- SPDX-License-Identifier: Apache-2.0 -->
<!-- Copyright (c) 2026 Arafat Zahan (@kuasha420) -->
<!-- Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL) -->
<!-- Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework) -->

# Agentic Cleanroom Contribution Guide 🛡️🤖

This guide establishes the mandatory cleanroom engineering standards, legal precedents, airlock boundaries, and autonomous subagent orchestration protocols for contributing to **Project Immortal**.

Whether you are a human systems engineer or an autonomous coding agent operating within the Agyis subagent ladder, strict adherence to these rules is legally and technically mandatory.

---

## 1. Cleanroom Legal Architecture & Judicial Precedents

Project Immortal is an independent, interoperable game preservation effort engineered to preserve *Paladins: Champions of the Realm* perpetually. The cleanroom methodology deployed in this repository is designed to conform to established landmark precedents in intellectual property law:

### 1. Fair Use for Interoperability
- **Sony Computer Entertainment, Inc. v. Connectix Corp.**, 203 F.3d 596 (9th Cir. 2000):
  The Ninth Circuit affirmed that reverse engineering copyrighted software (including intermediate copying of disassembly and BIOS routines) for the purpose of producing a non-infringing, functionally compatible competitive product constitutes protected fair use under 17 U.S.C. § 107.
- **Sega Enterprises Ltd. v. Accolade, Inc.**, 977 F.2d 1510 (9th Cir. 1992):
  Disassembly of copyrighted object code is protected fair use as a matter of law when it provides the only means of access to functional specifications, interface parameters, and protocol constraints necessary to build interoperable software.

### 2. The Abstraction-Filtration-Comparison (AFC) Test
- **Computer Associates International, Inc. v. Altai, Inc.**, 982 F.2d 693 (2d Cir. 1992):
  The Second Circuit's landmark three-step test governs software copyright analysis:
  1. **Abstraction**: Decompose the program into hierarchical functional layers (object code, algorithms, data structures, interface signatures, modular architecture).
  2. **Filtration**: Filter out non-protectable elements, including ideas, logic dictated purely by efficiency (*merger doctrine*), external compatibility constraints (*scenes à faire*), public standards, and game mechanics.
  3. **Comparison**: Compare the cleanroom implementation strictly against the remaining protectable expressive elements. Because cleanroom crates in Project Immortal are authored purely from filtered functional specifications without copying expression, no copyright infringement occurs.

---

## 2. Dirty Room vs. Clean Room Isolation (Airlock Architecture)

To guarantee legal invulnerability and maintain the integrity of the AFC defense, Project Immortal strictly enforces an **Airlock Architecture**:

```text
+---------------------------------------------------------------------------------+
|                                 DIRTY ROOM                                      |
|  - Tools: REA CLI (6.9.0+), Ghidra, Wireshark/TShark, agyis re/upk/oracle       |
|  - Targets: ShippingPC-ChaosGame.exe, UPK Packages, Network Captures            |
|  - Location: Isolated, strictly gitignored paths (.dirtyroom/, .rea/, captures/)|
|  - Role: [AGYIS-ROLE: investigator] on built-in `research` / `self`             |
+---------------------------------------------------------------------------------+
                                       |
                                       | [AIRLOCK FILTER: Formal RFCs / Specs]
                                       v
+---------------------------------------------------------------------------------+
|                       CLEANROOM SPECIFICATION LAYER                             |
|  - Location: docs/specs/**                                                      |
|  - Artifacts: Markdown protocol specs, byte layouts, data types, packet opcodes |
|  - Role: [AGYIS-ROLE: planner] on built-in `research` / `self`                  |
+---------------------------------------------------------------------------------+
                                       |
                                       | [MODULAR SLICES: .agents/ledger/slices/*.json]
                                       | [python3 scripts/ci/generate_ledger.py]
                                       v
+---------------------------------------------------------------------------------+
|                                 CLEAN ROOM                                      |
|  - Location: crates/** (immortal-{core,entities,extract,net,server})            |
|  - Implementation: Pure Rust, zero decompiled snippets, zero proprietary dumps  |
|  - Verification: cargo test, check_modularity.py, pytest, agyis verify          |
|  - Roles: [AGYIS-ROLE: builder | reviewer | custodian | auditor] (`self`/`research`)
+---------------------------------------------------------------------------------+
```

### Airlock Rules
1. **Dirty Room Artifacts Never Enter Version Control**:
   Binary dumps, disassemblies, raw decompiled C++ code, Ghidra projects, and PCAP recordings must remain strictly inside gitignored folders (`.dirtyroom/` via `$IMMORTAL_DIRTYROOM`, `.rea/`, `dirty_room/`, `disassembly/`, `captures/`).
2. **Cleanroom Engineers Never View Dirty Code**:
   Cleanroom implementation engineers and builders working in `crates/**` author code solely by reading cleanroom specifications in `docs/specs/` and public standards. They never directly inspect decompiled proprietary source or reverse engineering workspaces.
3. **No Direct Copy-Pasting**:
   Direct copying of decompiled C++, UnrealScript snippets, or raw binary payloads into cleanroom source code, documentation, pull requests, or issues is grounds for immediate rejection and purging.

---

## 3. The Tool-Native Reverse Engineering Invariant (PSL-INV-004 §3)

When conducting dirty-room observation or analyzing binary structures, contributors and agents must comply with the **Tool-Native Primacy Invariant**:

### Native Tooling Primacy
- **Mandatory Native REA, `agyis re`, and `agyis upk` Usage**: All binary analysis, export table discovery, xref exploration, UPK inspection, and structural decompilation must be conducted using project-native `agyis re` / `agyis upk` (`immortal-upk`) and native `rea` CLI/MCP interfaces:
  - `agyis re find <term>` / `agyis re decompile <addr>` / `agyis upk props <upk> <obj>`
  - `rea analyze <binary>` / `rea decompile <address_or_function>` / `rea xrefs <symbol_or_address>` / `rea search <pattern>`
- **Strict Prohibition on Ad-Hoc Python Scrapers**:
  Contributors are strictly forbidden from writing disposable, ad-hoc Python scripts or custom one-off binary parsers to scrape UPK offsets or extract binary assets.
- **Rationale**:
  1. *Reproducibility Drift*: Ad-hoc Python scripts lack formal type safety, drift across runtime environments, and fail under edge-case endianness or bit alignment differences.
  2. *Accidental Copyright Leaks*: Unregulated scripts frequently dump unparsed proprietary blobs directly into workspace trees without attribution or hashing.
  3. *Auditability*: Native `rea` CLI operations emit structured, cryptographically hashed evidence records that integrate directly into the typed obligation ledger.

---

## 4. Obligation Ledger Governance (`.agents/ledger/slices/*.json` -> `.agents/ledger/`)

Every protocol reconstruction, packet parser, and asset extractor in Project Immortal must be substantiated by an entry in the typed obligation ledger.

### 1. Modular Slice Authoring & Ledger Generation
Author new or updated claims in domain-scoped slice files under `.agents/ledger/slices/*.json` rather than hand-editing generated monolithic ledger files. Regenerate the unified ledger artifacts under `.agents/ledger/` and `docs/specs/CLEANROOM_LEDGER.md` deterministically via:

```bash
python3 scripts/ci/generate_ledger.py
```

### 2. Generated Schema & Ledger Files
Each obligation record in the generated `.agents/ledger/obligations.json` and `.agents/ledger/obligation_ledger.json` defines:
- `id`: Unique obligation identifier (e.g. `OBL-G1-001`, `OBL-G2-002`).
- `subject`: The functional module or structure under investigation (e.g. `upk_package_header`, `mcts_tcp_framing`).
- `claim`: Clear, concise functional claim (e.g. `"CookedPCConsole packages start with magic 0x9E2A83C1 and specify file version 860+"`).
- `evidence_criteria`: The empirical verification criteria and source citation (e.g. `"Inspection of ChaosGame/CookedPCConsole package binary headers"`).
- `status`: Lifecycle state (`"open"`, `"investigating"`, `"satisfied"`, `"verified"`).

### 3. Immutable Evidence Bundles: `.agents/ledger/evidence_bundle.json`
Empirical observations are recorded in an immutable evidence bundle featuring cryptographic SHA-256 digests. This guarantees that technical claims are tethered to reproducible empirical facts without checking proprietary game binaries into git.

### 4. Manifest Clearance: `.agents/ledger/manifest.json`
The project manifest aggregates all completed milestones and asserts zero residual unproven claims before release tagging.

---

## 5. Agentic Subagent Orchestration (`1x`-Quota Built-Ins + `[AGYIS-ROLE: <role>]`)

Project Immortal uses built-in **`research`** (read-only) and **`self`** (`Workspace="share"` or `"branch"`) subagents pinned at Turn 0 with **`[AGYIS-ROLE: <role>]`** markers from the **`specialist-roles`** skill (`agyis agents` / `agyis agents prompt <role>`). Legacy custom `.agents/agents/*.md` agent definitions are **retired** (`antigravity-cli#1890`) to avoid the `2.6–4x` quota multiplier and keep role governance uniform at **`1x` standard quota**.

| Built-In Role Pin (`[AGYIS-ROLE: ...]`) | Primary Focus | Boundary / Airlock Plane | Key Responsibilities |
| :--- | :--- | :--- | :--- |
| **`investigator`** (`research` / `self`) | Observation & Reverse Engineering | Dirty Room (`.dirtyroom/`, `.rea/`) | Disassembles binaries via `agyis re` / `rea`, inspects UPKs via `agyis upk`, records SHA-256 evidence. |
| **`planner`** (`research` / `self`) | Cleanroom Specification Authoring | Airlock Boundary (`docs/specs/`) | Converts observations into typed RFC specs; authors claims in `.agents/ledger/slices/*.json`. |
| **`builder`** (`self`, `share`/`branch`) | Cleanroom Implementation | Clean Room (`crates/**`) | Authors idiomatic Rust in `crates/**`, runs `cargo test`, `check_modularity.py`, and `pytest`. |
| **`reviewer`** (`research`) | Code Quality & Airlock Audit | Independent Gatekeeper | Audits diffs (`Author != Verifier`) for cleanroom leaks, DAG boundaries, and `PSL-INV-*` compliance. |
| **`custodian`** (`self`) | Git Commit Gate & DCO Hygiene | Git History Gatekeeper | Verifies DCO 1.1 sign-offs, `generate_ledger.py` sync, and atomic commits. |
| **`auditor`** (`research` / `self`) | Release & Ledger Certification | Verification Authority | Runs `agyis verify --spec`, `agyis verify`, `agyis audit aff --tests`, certifies manifest clearance. |

### Parallel Swarm Isolation (`--state-dir` / `--port-offset`)
When running multiple worker subagents or parallel flights simultaneously across shared worktrees:
- **State Directory Isolation**: Pass `--state-dir <path>` (or set `IMMORTAL_STATE_DIR`) on workspace CLI invocations (`agyis game`, `agyis flight`, `agyis oracle`, `agyis record`) so each worker writes logs, PIDs, recordings, and transient artifacts to its own isolated directory instead of colliding inside `.dirtyroom/`.
- **Port Offset Isolation**: Pass `--port-offset <offset>` (or set `IMMORTAL_PORT_OFFSET`, or pass `--game-port` / `--auth-port` directly to `immortal-server`) so concurrent server/oracle/flight workers bind disjoint TCP/UDP ports without colliding on `9000`, `7777`, or `7000`.

### Subagent Execution Invariants
- **Context Runway Discipline**: Keep active work focused and checkpoint cleanly before compaction boundaries (`agyis checkpoint status`).
- **Reactive Wait Invariant**: Never poll background task or subagent statuses in tight loops; await reactive wakeup.
- **Verification Gate**: Never declare a task complete without executing `cargo test --workspace`, `python3 scripts/ci/check_modularity.py`, `pytest .agents/commands/tests/`, and `agyis verify --spec` (for spec/ledger changes) and observing exit code `0`.

---

## 6. Developer Certificate of Origin (DCO)

All contributions to Project Immortal—whether submitted by human developers or autonomous agents—must include a Developer Certificate of Origin sign-off in every commit message (`git commit -s`).

### DCO 1.1 Text
```text
Developer Certificate of Origin
Version 1.1

Copyright (C) 2004, 2006 The Linux Foundation and its contributors.

By making a contribution to this project, I certify that:

(a) The contribution was created in whole or in part by me and I
    have the right to submit it under the open source license
    indicated in the file; or

(b) The contribution is based upon previous work that, to the best
    of my knowledge, is covered under an appropriate open source
    license and I have the right under that license to submit that
    work with modifications, whether created in whole or in part
    by me, under the same open source license (unless I am
    permitted to submit under a different license), as indicated
    in the file; or

(c) The contribution was provided directly to me by some other
    person who certified (a), (b) or (c) and I have not modified
    it; and

(d) I understand and agree that this project and the contribution
    are public and that a record of the contribution (including all
    personal information I submit with it, including my sign-off) is
    maintained indefinitely and may be redistributed consistent with
    this project or the open source license(s) involved.
```

### Commit Sign-off Format
```bash
git commit -s -m "feat(core): implement champion enum for Viktor and Cassie"
```
Which appends the trailer:
```text
Signed-off-by: Developer Name <developer@example.com>
```
Contributions without a valid DCO sign-off will be rejected by the automated CI gate.
