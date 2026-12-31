<div align="center">

<a href="https://github.com/vitoo16/ManagerHub/releases/latest">
  <img src="docs/assets/managerhub-owerhappiness-banner.jpg" alt="ManagerHub — Multi-Edition Football Manager Tactical Studio" width="100%" />
</a>

<br />
<br />

<img src="apps/desktop-native/assets/brand/icon-256.png" alt="ManagerHub Radar Crest" width="72" height="72" />

# ManagerHub

**Multi-Edition Native Rust Tactical & Live Studio for Football Manager (`FM2013` · `FM2026` & Beyond)**

[![Release](https://img.shields.io/github/v/release/vitoo16/ManagerHub?color=10b981&label=Release&style=flat-square)](https://github.com/vitoo16/ManagerHub/releases/latest)
[![Editions](https://img.shields.io/badge/Multi--Edition-FM2013%20%7C%20FM2026-10b981?style=flat-square)](#supported-editions--compatibility)
[![Platform](https://img.shields.io/badge/Platform-Windows%2010%2F11%20x64-0284c7?style=flat-square)](https://github.com/vitoo16/ManagerHub/releases/latest)
[![Stack](https://img.shields.io/badge/Rust%202024-GPUI%20Kit%200.12-f59e0b?style=flat-square)](#architecture)
[![Languages](https://img.shields.io/badge/Languages-English%20%7C%20Ti%E1%BA%BFng%20Vi%E1%BB%87t-6366f1?style=flat-square)](#key-features)

<p>
  <a href="https://github.com/vitoo16/ManagerHub/releases/latest"><strong>Download Multi-Edition Installer (v0.3.1)</strong></a> ·
  <a href="#the-story">The Story</a> ·
  <a href="#supported-editions--compatibility">Supported Editions</a> ·
  <a href="#key-features">Features</a> ·
  <a href="#quick-start">Quick Start</a> ·
  <a href="docs/MASTER-MODULE-GUIDE.md">Module Guide (VI)</a>
</p>

</div>

---

## The Story

> *"One more match before bed."* — Every Football Manager player at 2:30 AM.

ManagerHub is built by a **lifelong Football Manager fanatic** — out of pure passion for the game.

From classic late-night saves in **Football Manager 2013** to building new dynasties in **Football Manager 26**, Football Manager has always been more than a game to me — it's an obsession with tactical puzzles, scouring South America for a 17-year-old wonderkid, nursing an injury crisis before a Champions League quarter-final, and watching a youth graduate lift a trophy ten seasons later.

I built **ManagerHub** out of that exact love for the game. For years, I wanted a companion studio that felt like it belonged beside a real football manager's touchline notebook:
- **Instant & featherlight** — pure native Rust + GPU rendering, zero sluggish browser wrappers, zero 4 GB RAM tax while your FM save is simulating.
- **Built for multiple FM eras in one place** — whether you're revisiting a legendary **FM2013** career or managing in the new **FM2026** Unity engine, one single installer detects your running game automatically and adapts its pitch model, attribute terminology, and tactical roles to match that edition.
- **Obsessively respectful of your save** — every live change runs through strict **Compare-and-Swap (CAS)** verification with instant bit-exact Undo (`Ctrl+Z`), and your `.fm` save files on disk are never silently mutated.

ManagerHub is my love letter to Football Manager and the community that still loses weekends to spreadsheets, touchline shouts, and 90+4' winners.

---

## Supported Editions & Compatibility

ManagerHub ships as a **single All-in-One Multi-Edition Windows desktop app**. Launch **FM2013**, **FM2026**, or even both side-by-side — click **Load Game**, and ManagerHub automatically identifies every running edition, verifies exact binary integrity, and enables edition-specific pitch rules and tactical systems.

| Edition | Verified Build | Engine / Arch | Live World Database | Live CAS Editor & Bit-Exact Undo | Tactical Role Engine |
| --- | --- | --- | --- | --- | --- |
| **Football Manager 26** | `26.3.2+2329565` | x64 Unity (`game_plugin.dll`) | **Direct `DATABASE_TABLE<T>` reader** — 49k+ Players, 24k+ Staff, 24k+ Stadiums, 4k+ Clubs, 7k+ Comps, 250 Nations, Active Human Manager & Live Finance (~0.5s release load) | **Full 64-bit CAS Writer & Undo** — Players (49 attrs, 14 positions, plain CA/PA, hidden, personality, vitals, dynamic, DOB, wage/expiry, PPM), Clubs (Cash, Budgets, Facilities, Rep), Staff (CA/PA, 18 ratings, Personality, Contract), Stadiums | **29 FM26 Dual-Phase Roles** (`In Possession` / `Out of Possession`), 14-position pitch (no Sweeper), FM26 attribute labels (*Vision*, *Leadership*, *Jumping Reach*, *Aerial Reach*) |
| **Football Manager 2013** | `13.3.3f359652` | x86 WoW64 (`fm.exe`) | **Full Live Reader + Offline `.fm` AFE v4 Decoder** — Players, Staff (+10 Job Roles), Clubs (+Debts & Affiliations), Stadiums, Nations, Comps (+BGR→RGB colours), Season Stats | **181 Verified Live Fields** — 107 Player, 21 Club, 35 Staff/Manager, 6 Stadium, 10 Nation, 2 Competition (10/10 live roundtrip verified) | **28 Classic FM2013 Roles** (`Attack` / `Support` / `Defend` / `Stopper` / `Cover`), 15-position pitch (with Sweeper `SW`), classic labels |
| **Future Editions** | Extensible `GameEdition` adapter | Isolated `platform::<edition>` | Clean per-edition JSON profile + `EditionCapabilities` contract (never silently transposing rules across editions) | Fail-closed exact SHA-256 build verification | Edition-isolated role & capability modules |

> **Performance Snapshot (Windows x64, Rust 2024 + GPUI Kit 0.12):**
> **~80 MiB** steady RAM · **< 0.9s** p95 cold startup · **0%** idle CPU · **0** Electron/WebView2/Node.js runtime DLLs · **100%** local-first privacy.

---

## Key Features

### Multi-Edition Live Editor & World Database
- **One-Click Multi-Edition Attach:** Automatically detects running **FM2013** and **FM2026** processes (with a clean edition picker if both are open simultaneously), verifies exact binary SHA-256 hashes, and stays live across in-game day transitions with soft auto-refresh.
- **CAS Safety & Multi-Step Bit-Exact Undo (`Ctrl+S` / `Ctrl+Z`):** Every live write verifies live in-game bytes before mutating, reads back immediately to confirm, and records exact original bytes inside the **Live Change History** drawer for 1-click reversal.
- **Edition-Adaptive Player Profiles & Visual Leap:** Local zero-injection **Facepack & Logopack** (`graphics/config.xml`) support, Studio Hero Header with CA/PA headroom badge, Top 3 Best Roles (`%`), Match-Engine **Meta Score** badge, and right-side 8-axis GPU Radar; full 49 attributes (auto-labeled for FM2013 vs FM2026), interactive Pitch Position Map (`14` positions on FM26 / `15` on FM2013), realistic position-weighted **Peak CA = PA**, **Peak CA Predictor & PA Trap Risk** detector, **Similar Players / Successor Finder** (Top 20 profile clones with 5 side-by-side diffs), **Player Dev Tracker** (dated CA/PA trend chart & attribute diffs), 51 **Traits (PPM)** grouped by discipline & polarity, Contracts, Freeze Stats/Fitness, and Custom JSON Presets.
- **Unified Club & Staff Command Center (`CLUB = SQUAD + STAFF + STADIUM + FINANCE`):** Every club shares a Studio Dashboard (3 GPU KPI Rings + 4 Financial KPI Cards), unified visual Squad Table (`Pos ↑/↓ GK↔ST`, `Best Role`, semantic Condition/Sharpness bars, Morale pills, persistent **`Columns (x/y)`** toggle), Staff bulk ops, embedded Home Stadium live editor, and live Club Finance & Facilities editor — plus instant 1-click **My Club** & **Manager & Career** access.

### Football Intelligence, Scouting & Matchday Operations
- **FM26 Dual-Phase & FM2013 Classic Tactical Roles + FM-Arena Meta Score:** Score every player across **In Possession (IP)** and **Out of Possession (OOP)** phases on FM26, or classic Role/Duty combinations on FM2013, alongside **FM-Arena Meta Score** (`Meta Monster`, `Overperformer`, `Balanced`, `CA Bloat`) in Scout Table & Player Hero.
- **Assistant Manager Hub (5 Workspaces):** *Club Doctor & Briefing* (`0–100` Health Grade Ring `S..C` + 4-category 1-click triage for Medical/Bans, Wages/Contracts, Dressing Room "Bad Apples", and Aging 31+ Succession), *Best XI & Depth* (with 6 Set-Piece routines), *Transfer Targets* (`+Δ Fit` budget-aware scouting), *5★ Coach Card Grid* (9-department 3×3 card grid with 4 attribute chips, backup coach, world recruitment, and 1-click `★ Boost 5★`), and *Pre-Match Opposition Scout* (Opponent Best XI, `0–100` Threat Ring & attribute-backed Pressing / Slow Defender / Card-Prone tactical exploits).
- **FMRTE-Style Smart Query & Dynamic Custom Filter Builder:** Type shorthand expressions directly into Player or Staff Search (e.g. `ST pace>=16 pa>165 age<=21 exp<=12m val<=15m` or `ca>=150 att>=16 free`) with live parsed preview chips, 1-click Quick Filter presets, arbitrary Min–Max rules across 49 attributes & 51 PPM traits, persistent **★ Shortlists** & **Saved Filters**, accent-insensitive **`Ctrl+K` Quick Search**, and 1-click **`⇄` Player Compare** with dual 8-axis Radar.
- **Compact Matchday HUD & Multi-Season Growth Trackers:** Urgent pre-match squad strip (Injured → Suspended → Tired → Fit) with 1-click *Heal & Inspire Whole Squad*, *Matchday Auto-Guard*, Club-wide Growth Tracker, and Per-Player **Dev Tracker** snapshots.

### Native Desktop Craft & Privacy
- **4 WCAG AA Studio Palettes + Native Themed TitleBar:** *Obsidian Pitch*, *Touchline Gold*, *European Night*, and *Editorial Slate* (Light) with bundled **Be Vietnam Pro** typography and instant **English / Vietnamese (EN/VI)** switching.
- **100% Local-First Privacy:** Zero background network traffic on startup, zero telemetry, 1-click **SHA-256 Multi-Edition Save Backup** (auto-discovers both `Football Manager 26\games` and `Football Manager 2013\games`), privacy-redacted **Diagnostics Export**, offline **Ed25519** licensing support, and strictly opt-in HTTPS release checking (`Studio → Updates`).

---

## Quick Start

1. **Install:** Download `ManagerHub-Native-Setup.exe` from [GitHub Releases](https://github.com/vitoo16/ManagerHub/releases/latest) (verify SHA-256 against `SHA256SUMS.txt`) and run the per-user Windows installer (`%LOCALAPPDATA%\Programs\ManagerHub Native\`).
2. **Launch Your Game:** Open **Football Manager 26** (`26.3.2+2329565`) or **Football Manager 2013** (`13.3.3f359652`) and load your career save.
3. **Connect & Manage:** Open **ManagerHub** and click **Load Game**. Jump to any Player, Staff, Club, Stadium, Nation, or Competition with **`Ctrl+K`**. Stage edits and press **`Ctrl+S`** to review & apply via CAS (or **`Ctrl+Z`** / **History** to undo bit-for-bit). Save your career inside Football Manager when ready — ManagerHub never modifies `.fm` files on disk.

> **Keyboard Shortcuts:** `Ctrl+K` Quick Search · `Ctrl+S` Review & Apply · `Ctrl+Z` Undo Draft · `Ctrl+W` Close Tab · `Ctrl+Tab` Cycle Tabs · `Right-Click Tab` Context Menu · `Esc` Close Overlay.

---

## Architecture

ManagerHub follows a modular **Rust 2024** workspace with **0** production `.rs` files ≥ 1,000 lines, workspace-wide `unsafe_code = "forbid"`, and strictly isolated, audited Win32 memory primitives inside `crates/fm-live/src/platform*`.

```mermaid
flowchart LR
    UI["apps/desktop-native\nGPUI Kit 0.12 Native UI\n(Zero unsafe)"] --> WS["Workspace & Live Controls\nMulti-Edition State & CAS Flow"]
    WS --> LIVE["crates/fm-live\nEdition Router (FM2013 & FM2026)\nReaders & Typestate CAS Writers"]
    WS --> DOM["crates/domain\nRCA, FM13/FM26 Roles, Squad,\nTactics, Peak Growth & Licensing"]
    WS --> SESS["crates/save-session\nOffline Session, Libraries\n& Atomic Local Stores"]
    SESS --> SAVE["crates/fm-save\nOffline .fm AFE v4 Decoder"]
    LIVE -->|"x86 WoW64 Exact-Build"| FM13["FM2013 13.3.3f359652"]
    LIVE -->|"x64 Direct DATABASE_TABLE<T>"| FM26["FM2026 26.3.2+2329565"]
```

| Crate / Directory | Responsibility |
| --- | --- |
| [`apps/desktop-native`](apps/desktop-native) | Multi-edition native Windows GPUI Kit 0.12 desktop application, branded NSIS v3.12 installer, Studio Center |
| [`crates/fm-live`](crates/fm-live) | Multi-edition process discovery (`edition.rs`), FM2013 x86 reader/181-field CAS writer, FM2026 x64 `DATABASE_TABLE<T>` reader & 64-bit CAS writer |
| [`crates/domain`](crates/domain) | OS-independent football analytics (RCA, 28 FM2013 roles + 29 FM2026 Dual-Phase roles, Best XI optimizer, tactical diagnostics, dev simulator, Ed25519 licensing) |
| [`crates/fm-save`](crates/fm-save) | Read-only offline `.fm` AFE v4 archive & 51-table `game_db.dat` / `lang_db.dat` decoder |
| [`crates/save-session`](crates/save-session) | Offline session state, portable JSON archives, atomic local libraries, CSV formula-safe exports |
| [`apps/web`](apps/web) · [`apps/desktop`](apps/desktop) · [`packages/*`](packages) | Retained TypeScript/React/Tauri parity & differential-oracle baseline |

---

## Safety & Transparency

- **Clean-Room & Exact-Build Verified:** Both FM2013 and FM2026 adapters verify exact binary SHA-256 hashes before reading or writing memory, and fail closed if a game patch changes binary layout.
- **Code Signing Notice:** Current GitHub releases are **unsigned community/local candidates** until an Authenticode certificate is provisioned. Windows SmartScreen may show *More info → Run anyway* — always verify `ManagerHub-Native-Setup.exe` against the release `SHA256SUMS.txt`.
- **Save File Immutability:** ManagerHub never writes to `.fm` files on disk. Live edits exist in game memory only until you save inside Football Manager, and every edit can be reversed bit-for-bit via Undo / History.

*Unofficial third-party companion project built with love for Football Manager. ManagerHub has no affiliation with Sports Interactive, SEGA, Football Manager, or FMRTE.*

---

## Building & Verifying From Source

**Prerequisites (Windows x64):** Rust toolchain pinned in [`rust-toolchain.toml`](rust-toolchain.toml), Visual Studio C++ Build Tools (MSVC + Windows SDK `rc.exe` / `dumpbin.exe`), Node.js 24, and NSIS 3.12 (for installer packaging).

```powershell
# Run the multi-edition Rust GPUI native app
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
```

---

## Documentation

- [**Master Architecture & Module Guide (Vietnamese)**](docs/MASTER-MODULE-GUIDE.md) — Every crate, module, and multi-edition design decision explained (*What · Why · How*).
- [**Brand Guidelines**](docs/BRAND-GUIDELINES.md) — Visual identity, Radar Crest geometry, typography, and WCAG AA Studio palettes.
- [**Live Editor Architecture ADR 43**](docs/implementation/43-live-editor-architecture-adr.md) & [**Acceptance Ledger**](docs/implementation/05-feature-acceptance-ledger.md) — Live session trust boundaries and verification evidence.
- [**Commercial Signing & Offline Licensing Runbook**](docs/release/COMMERCIAL-SIGNING-AND-LICENSING.md) — Authenticode & Ed25519 key lifecycle.
