<!-- Added by AGYIS-HARNESS -->

<!-- SPDX-License-Identifier: AGPL-3.0 -->

> Inherits universal invariants PSL-INV-001 through PSL-INV-008 from the active global Agyis plugin rules.

## Explicit Project Command Dictionary

_Explicit CLI palettes yield 10x lower human intervention rates:_

```bash
# ◆ Project Verification & Native Toolchain
cargo test                                     # Run complete project test suite
cargo build                                    # Build project artifacts
cargo clippy                                   # Code quality & linting checks
agyis capture                                  # Process-isolated retail network capture and preservation workflow
agyis flight                                   # Vector 4 automated flight test runner and watchdog
agyis game                                     # Control and inspect Paladins game and server processes
agyis input                                    # Game window and uinput automation via ydotoold + xdotool
agyis mcts                                     # Look up or calculate MCTS marshal tokens and group headers
agyis oracle                                   # Headless Wine retail dedicated server oracle control and live verification
agyis pcap                                     # Inspect and decode PCAP/PCAPNG network captures and UE3 datagrams
agyis record                                   # Hardware-accelerated screen recording and clipping via gpu-screen-recorder
agyis screenshot                               # Capture game window or desktop screenshot
agyis upk                                      # Inspect cooked UE3 .upk packages and XOR-0x2A assembly.dat

# ◆ Project Verification & Agyis Quality Gates
agyis test --diff                              # Run fast targeted tests for uncommitted changes
agyis test --full                              # Run complete project verification suite
agyis verify --spec                            # Verify cleanroom specifications in docs/specs/**
agyis verify --anti-synthetic                  # Audit test suite for anti-synthetic smells (SM001-SM006)
agyis verify                                   # Formally verify cleanroom obligations against evidence
agyis audit aff --tests                        # Audit architectural fitness, boundary & cycle compliance

# ◆ Environment Diagnostics, Auto-Healing & Hygiene
agyis doctor                                   # Audit 3-tier runtime matrix, hooks & DB port collisions
agyis status                                   # Print harness health, active hooks, horizon & telemetry
agyis clean [-f]                               # Clean stale checkpoints, dead worktrees & scratchpads

# ◆ Skills, Rules, Role Playbooks & Cockpit Routing
agyis skills                                   # List installed modular skills & stack triggers
agyis rules --lint                             # Lint workspace skills and rules for echoes
agyis agents                                   # List 9 built-in role-pinned playbooks (0 custom .md agents)
agyis agents prompt <role>                     # Print [AGYIS-ROLE: <role>] Turn-0 prompt for built-in self/research
agyis subagents --liveness                     # Inspect active subagents & heartbeat liveness
agyis cockpit status                           # Print flight deck status, runway tokens & git state
agyis cockpit route <workflow>                 # Display dynamic subagent router briefing & payload
agyis checkpoint status                        # Check pre-compaction state capture & horizon status
agyis summarize --checkpoint latest            # Summarize checkpoint & ranged trajectory steps
agyis crosstalk status                         # Check inbound crosstalk baton, active hops & surface
agyis crosstalk list                           # List Desktop & CLI peer conversations across projects

# ◆ Remote Operations & Empirical Telemetry
agyis remote exec <target> "<cmd>"             # Multiplexed SSH with login-shell promotion
agyis remote script <target> <file>            # Stdin script streaming (zero disk footprint)
agyis remote triage <target>                   # Compact (<2KB) multi-component health report
agyis sync                                     # Bi-directional telemetry synchronization
```

<!-- End AGYIS-HARNESS -->
