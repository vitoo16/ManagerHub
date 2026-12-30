<div align="center">

<img src="apps/desktop-native/assets/brand/icon-256.png" alt="ManagerHub Radar Crest" width="96" height="96" />

# ManagerHub

**Native Rust Football Tactical & Live Studio for Football Manager 2013**

[![Release](https://img.shields.io/github/v/release/vitoo16/ManagerHub?color=10b981&label=Release&style=flat-square)](https://github.com/vitoo16/ManagerHub/releases/latest)
[![Platform](https://img.shields.io/badge/Platform-Windows%2010%2F11%20x64-0284c7?style=flat-square)](https://github.com/vitoo16/ManagerHub/releases/latest)
[![Stack](https://img.shields.io/badge/Rust%202024-GPUI%20Kit%200.12-f59e0b?style=flat-square)](#architecture)
[![Target](https://img.shields.io/badge/Target-FM2013%2013.3.3f359652-10b981?style=flat-square)](#compatibility--safety)
[![Languages](https://img.shields.io/badge/Languages-English%20%7C%20Ti%E1%BA%BFng%20Vi%E1%BB%87t-6366f1?style=flat-square)](#key-features)

<p>
  <a href="https://github.com/vitoo16/ManagerHub/releases/latest"><strong>Download Windows Installer (v0.1.0)</strong></a> ·
  <a href="#quick-start">Quick Start</a> ·
  <a href="#key-features">Features</a> ·
  <a href="#architecture">Architecture</a> ·
  <a href="docs/MASTER-MODULE-GUIDE.md">Module Guide (VI)</a>
</p>

</div>

---

**ManagerHub** is a pure-Rust, GPU-accelerated Windows desktop workstation built with **GPUI Kit** for Football Manager 2013 (`13.3.3f359652`). Attach to a running FM2013 career in one click to scout, analyze tactics, simulate player growth, and apply safe **Compare-and-Swap (CAS)** live edits with bit-exact multi-step Undo — without bloating RAM, embedding a browser engine, or touching your original `.fm` save files on disk.

> **Performance Snapshot (Windows x64, verified 5/5 Portable & 5/5 Installed Smoke):**
> **~80 MiB** steady RAM · **< 0.9s** p95 startup · **0%** idle CPU · **0** Electron/WebView2/Node.js runtime DLLs · **181** verified live-writable fields.

---

## Key Features

### Live FM2013 Editor & World Database (`181` Verified Fields)
- **CAS Safety & Multi-Step Bit-Exact Undo (`Ctrl+S` / `Ctrl+Z`):** Every live write verifies current in-game memory before writing, reads back immediately to confirm, and records exact original bytes inside the **Live Change History** slide-over drawer for 1-click reversal.
- **Players (`107` field families):** All 49 attributes, 15 positional familiarities + feet, CA/PA (mode-3 codec), realistic RCA-weighted **Peak CA = PA**, 51 **Traits (PPM)** organized into 6 disciplines with Positive/Style/Negative polarity & conflict alerts, 8-axis GPU Radar, inline Pitch Position Map, Injury Healing (including *Heal Injury Only*), Ban Removal, Spoken Languages, Person Relations, Contracts & Release Clauses, Player Clone, Freeze Stats/Fitness, and Custom JSON Presets.
- **Staff & Human Manager (`35` field families):** Full parity with Players — CA/PA, 3 Reputations, 18 `NON_PLAYING_DATA` ratings, 8 Personality traits, **10 Staff Roles (`1–20`)**, real contract Job Titles, 8 live Role Presets, plus dedicated **Manager & Career** editor for your own human manager profile.
- **Unified Club Workspace (`CLUB = SQUAD + STAFF + STADIUM + FINANCE`):** Every club in the world (managed or AI-controlled) shares the exact same unified Squad Table (`Pos ↑/↓ GK↔ST`, `Best Role`, `Cond/Sharp/Mor`, `CA/PA`, `G/A`, `Value`), bulk Staff Ops, embedded Home Stadium live editor, and **21 live Club fields** (Cash, Budgets, Max Wage, Facilities, Reputation, Sugar Daddy, Club Status, Chairman Status, Transfer Embargo, Club Debts/Loans with 1-click `Clear £0`, and clickable Parent/Feeder Affiliations).
- **World Entities:** **6** Stadium fields (Capacity, Seating, Expansion, Pitch Condition, Decay, Extras), **10** Nation fields (Development, Youth Rating, Economy, Game & League Importance, FA Financial Power & Patience, Years to Nationality, FIFA Rank & Points), and **2** Competition fields with real decoded **BGR → RGB** league colours.

### Football Intelligence, Scouting & Matchday Operations
- **Assistant Manager Hub:** 4-tab tactical command center for your managed club — *Action Briefing* (health KPIs, weakest XI slots, medical triage, expiring contracts & U23 heirs, top U21 gems), *Best XI & Depth* (with 6 Set-Piece specialist routines), *Transfer Targets* (budget-aware `+Δ Fit` upgrade scouting), and *9-Department Staff & Coaching Audit*.
- **Dynamic Custom Filter Builder & Persistent Library:** Filter across all 49 player attributes, all 51 PPM traits (Include `+` / Exclude `!`), multi-select 15 positions (Natural `≥18` / Accomplished `≥15`), Age/CA/PA/Value/Wage/Fit/Contract horizon — with persistent **★ Shortlists** and **Saved Filters** surviving restarts, plus global accent-insensitive **`Ctrl+K` Quick Search** and 1-click **`⇄` Player Compare** with dual 8-axis Radar.
- **Development Simulator & Career Growth Tracker:** Role/duty-driven 3-season attribute allocation simulator and local career snapshot tracker charting squad CA trends over time.
- **Compact Matchday HUD & Matchday Auto-Guard:** Focused pre-match squad strip sorted by urgency (Injured → Suspended → Tired → Fit) with colored Position badges, 1-click *Heal & Inspire Whole Squad*, and automatic fitness guard.

### Native Desktop Craft & Privacy
- **4 WCAG AA Studio Palettes + Native Themed TitleBar:** *Obsidian Pitch*, *Touchline Gold*, *European Night*, and *Editorial Slate* (Light) with bundled **Be Vietnam Pro** typography and instant **English / Vietnamese (EN/VI)** switching.
- **100% Local-First Privacy:** Zero background network traffic on startup, zero telemetry, 1-click **SHA-256 FM2013 Save Backup**, privacy-redacted **Diagnostics Export**, offline **Ed25519** commercial license verification, and opt-in HTTPS release checking (`Studio → Updates`).

---

## Quick Start

1. **Install:** Download `ManagerHub-Native-Setup.exe` from [GitHub Releases](https://github.com/vitoo16/ManagerHub/releases/latest) (verify against the published `SHA256SUMS.txt`) and run the per-user installer (`%LOCALAPPDATA%\Programs\ManagerHub Native\`).
2. **Connect:** Launch **Football Manager 2013** (`13.3.3f359652`) and load your career save, then open **ManagerHub** and click **Load Game**.
3. **Scout, Edit & Save Safely:** Use `Ctrl+K` to jump to any Player, Staff, Club, Stadium, Nation, or Competition. Stage edits and press **`Ctrl+S`** to review & apply via CAS (or **`Ctrl+Z`** / **History** to undo bit-for-bit). When satisfied, save your career inside FM2013 — ManagerHub never modifies `.fm` files on disk.

> **Keyboard Shortcuts:** `Ctrl+K` Quick Search · `Ctrl+S` Review & Apply · `Ctrl+Z` Undo Draft · `Ctrl+W` Close Tab · `Ctrl+Tab` Cycle Tabs · `Right-Click Tab` Context Menu · `Esc` Close Overlay.

---

## Compatibility & Safety

| Dimension | Supported Scope |
| --- | --- |
| **Operating System** | Windows 10 / Windows 11 (x64) |
| **Live Game Target** | Football Manager 2013 build `13.3.3f359652` (x86 WoW64, exact SHA-256 executable verification) |
| **Offline `.fm` Analysis** | Read-only FM2013 AFE v4 container & 51-table `game_db.dat` decoder (original `.fm` files stay strictly immutable) |
| **Code Signing Notice** | Current GitHub releases are **unsigned local/community candidates** until an OV/EV Authenticode certificate is provisioned. Windows SmartScreen may prompt *More info → Run anyway* — always verify the installer SHA-256 against `SHA256SUMS.txt`. |
| **Release Acceptance** | Automated Rust/Node/Smoke/CUA gates and 10/10 non-destructive live CAS roundtrip checks pass; formal L7 operator Save→Reload persistence sign-off on a disposable save remains tracked in the [Acceptance Ledger](docs/implementation/05-feature-acceptance-ledger.md). |

*Unofficial third-party companion tool. ManagerHub has no affiliation with Sports Interactive, SEGA, Football Manager, or FMRTE.*

---

## Architecture

ManagerHub follows a clean, modular **Rust 2024** workspace with **0** production `.rs` files ≥ 1,000 lines, workspace-wide `unsafe_code = "forbid"`, and only **15** narrowly audited Win32 `unsafe` blocks isolated inside `crates/fm-live/src/platform*.rs`.

```mermaid
flowchart LR
    UI["apps/desktop-native\nGPUI Kit 0.12 Native UI\n(Zero unsafe)"] --> WS["Workspace & Live Controls\nAsync Workers & CAS State"]
    WS --> LIVE["crates/fm-live\nFM2013 Reader, RegionCache\n& 181-Field CAS Writer"]
    WS --> DOM["crates/domain\nRCA, Roles, Squad, Tactics,\nPeak Growth & Ed25519 Licensing"]
    WS --> SESS["crates/save-session\nOffline Session, Libraries\n& Atomic Local Stores"]
    SESS --> SAVE["crates/fm-save\nOffline .fm AFE v4 Decoder"]
    LIVE -->|"ReadProcessMemory / WriteProcessMemory\n(Isolated in platform/*.rs)"| FM["FM2013 13.3.3f359652"]
```

| Crate / Workspace | Responsibility |
| --- | --- |
| [`apps/desktop-native`](apps/desktop-native) | Native Windows GPUI Kit 0.12 desktop application, branded NSIS v3.12 installer, Studio Center |
| [`crates/fm-live`](crates/fm-live) | Exact-build FM2013 process discovery, `RegionCache` scanner, entity decoders, 181-field typestate CAS writer |
| [`crates/domain`](crates/domain) | OS-independent football analytics (RCA, 28 roles, Best XI optimizer, tactical diagnostics, dev simulator, `mh-keygen` Ed25519 CLI) |
| [`crates/fm-save`](crates/fm-save) | Read-only offline `.fm` AFE v4 archive & 51-table `game_db.dat` / `lang_db.dat` decoder |
| [`crates/save-session`](crates/save-session) | Offline session state, portable JSON archives, atomic local libraries, CSV formula-safe exports |
| [`apps/web`](apps/web) · [`apps/desktop`](apps/desktop) · [`packages/*`](packages) | Retained TypeScript/React/Tauri parity & differential-oracle baseline (see [Legacy Cutover Plan](docs/implementation/56-legacy-retirement-cutover-plan.md)) |

---

## Building & Verifying From Source

**Prerequisites (Windows x64):** Rust toolchain pinned in [`rust-toolchain.toml`](rust-toolchain.toml), Visual Studio C++ Build Tools (MSVC + Windows SDK `rc.exe` / `dumpbin.exe`), Node.js 24, and NSIS 3.12 (for packaging).

```powershell
# Run the Rust GPUI native app in dev/release mode
cargo run --release -p managerhub-desktop-native --locked

# Full Rust formatting, strict Clippy (default + commercial-licensing), and test suite
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo clippy -p managerhub-desktop-native --features commercial-licensing --all-targets --locked -- -D warnings
cargo test --workspace --locked

# Stage a clean-source Windows NSIS installer + run 5/5 Portable & 5/5 Installed Smoke (QA account)
$env:MAKENSIS = "C:\path\to\makensis.exe"
$env:MANAGERHUB_QA_INSTALL = "1"
node scripts/gpui-stage-release.mjs --smoke --installed-smoke

# Run retained TypeScript differential-oracle & Local CI test suites
npm ci
npm run test
```

For commercial builds (`--features commercial-licensing`), offline Ed25519 license issuance (`mh-keygen`), and opt-in Windows Authenticode code signing (`signtool.exe`), see the **[Commercial Licensing & Signing Playbook](docs/release/COMMERCIAL-SIGNING-AND-LICENSING.md)**.

---

## Documentation Hub

| Document | Purpose |
| --- | --- |
| [MASTER-MODULE-GUIDE.md](docs/MASTER-MODULE-GUIDE.md) | Complete architecture & per-module engineering reference (What · Why · How, VI) |
| [Live Editor ADR 43](docs/implementation/43-live-editor-architecture-adr.md) | Primary live workflow, process admission, and CAS apply safety architecture |
| [Live Acceptance Gates L0–L7](docs/implementation/44-live-editor-acceptance.md) | Verification contract for read-only parity, transactions, resilience, and persistence |
| [Feature Acceptance Ledger](docs/implementation/05-feature-acceptance-ledger.md) | Chronological evidence ledger across all 27 product modules (`MH-01..MH-27`) |
| [Brand Guidelines](docs/BRAND-GUIDELINES.md) | *Tactical Radar Crest* identity, 4 WCAG AA studio palettes, and typography |
| [Commercial Signing & Licensing](docs/release/COMMERCIAL-SIGNING-AND-LICENSING.md) | Offline Ed25519 `mh-keygen` workflow, Authenticode signing, and release publishing |
| [Legacy Retirement & D6 Cutover Plan](docs/implementation/56-legacy-retirement-cutover-plan.md) | Governance plan for retiring legacy Web/Tauri packages after D6 closure |
| [AGENTS.md](AGENTS.md) & [`.agents/README.md`](.agents/README.md) | Coding agent entry point and project-local skill registry |
