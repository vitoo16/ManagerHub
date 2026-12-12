# ManagerHub

**Football Management Workstation & Live Editor** — kết nối phiên Football Manager 2013 đang chạy, khám phá hồ sơ đối tượng và thống kê thi đấu thực tế, phân tích bóng đá và chỉnh sửa live theo từng trường đã được chứng nhận.

**Project status (2026-11-30):** The current React/Vite implementation includes a unified offline FM2013 read session, Database Explorer, reversible editor drafts, and analysis/planning modules with explicit compatibility limits. Native writer is experimental and production remains preview-only. See the [acceptance ledger](docs/implementation/05-feature-acceptance-ledger.md) for current per-module status. No affiliation with Sports Interactive, SEGA, Football Manager or FMRTE.

**Owner-approved architecture (2026-12-08):** Rust-first Windows desktop using GPUI Kit, with FM2013 already running and a loaded career → **Load Game** → shared live session → independently certified **Apply Changes** without save reload. FM2013 persists its own game. All 27 modules and resource limits remain; offline file analysis and Tauri/React remain separate baseline paths. [Live Editor ADR](docs/implementation/43-live-editor-architecture-adr.md) · [Object profiles and customized in-game statistics](docs/product/05-live-object-profiles-ux.md) · [L0–L7 live acceptance](docs/implementation/44-live-editor-acceptance.md). This is the target direction, not a claim that live integration or a writer is already certified. Prior offline architecture and evidence: [ADR 25](docs/implementation/25-rust-desktop-architecture-adr.md) · [Migration contract](docs/implementation/26-rust-desktop-feature-preservation.md).

## Project documentation
- [Docs Home](docs/README.md) — Business, System, Product and Engineering.
- [Full catalogue: all 27 modules](docs/product/01-full-feature-catalog.md).
- [Player Intelligence: eCA, charts, role & scouting](docs/system/08-player-intelligence-engine.md) · [UX detail](docs/product/04-player-intelligence-ux.md).
- [Data-first ManagerHub UI/UX design system](docs/product/02-design-system.md).
- [Agent skills research and install guide](docs/engineering/agent-skills-research.md).
- [AGENTS.md](AGENTS.md) — instructions for coding agents.
- [Installed 15 Agent Skills](.agents/README.md) — Vercel, Taste, Impeccable, official GSAP, and four ManagerHub-specific skills.

## Agent Skills are installed directly in GitHub
**15 project-local skills are checked into `.agents/skills/` (11 pinned upstream + 4 original ManagerHub skills).** No installer is required to retrieve these skill files after cloning. See [installed skills and limitations](.agents/README.md), [upstream SHA lock](.agents/skills-lock.json) and [AGENTS.md](AGENTS.md). The external scripts were not executed, and Impeccable's optional engine/provider hooks require separate reviewed setup; application npm dependencies are not installed by simply cloning. The existing `scripts/install-agent-skills.ps1` is now an optional local refresh/agent-provider setup helper; it may replace vendored copies and should only be run deliberately.

## Windows release profiles (owner-approved 2026-12-12)

GPUI is the production target; Tauri remains a separate transition/parity host. On Windows x64 with Node 24, pinned Rust/MSVC and NSIS, use:

```powershell
# Shared regressions (no installation):
node scripts/local-ci.mjs --profile full
# GPUI packaging + portable and installed smoke, ONLY in a QA-owned Windows account:
$env:MANAGERHUB_QA_INSTALL = "1"
node scripts/local-ci.mjs --profile release-native
Remove-Item Env:MANAGERHUB_QA_INSTALL
# Retained legacy Tauri gates:
node scripts/local-ci.mjs --profile release-legacy
# Historical combined pipeline:
node scripts/local-ci.mjs --profile release
```

The native profile installs/upgrades its exact new candidate for testing and leaves it installed for UAT. No user-data migration or automatic uninstall. Both resource limits and all regression tests are preserved. Pipeline receipts are candidate evidence, not production approval; see [ADR 25](docs/implementation/25-rust-desktop-architecture-adr.md), [L0–L7](docs/implementation/44-live-editor-acceptance.md) and [Windows UAT](docs/implementation/54-windows-desktop-uat.md).

## Windows desktop candidate (historical D1/D2 transition baseline)

Use Windows x64 with Microsoft C++ Build Tools (MSVC and Windows SDK), WebView2, Node.js 24 and Rustup. The checked-in `rust-toolchain.toml`, `Cargo.lock` and `package-lock.json` pin the toolchain and dependency graph.

```powershell
npm ci
npm run desktop:dev
# Installed desktop Release candidate (NSIS EXE and MSI):
npm run desktop:build
# Individual Rust checks without running the combined Release profile:
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

Build-time downloads are required for toolchain/installer dependencies; the packaged renderer uses bundled local assets and no Node.js runtime or localhost server. The native Open control/shortcut indexes identities and compact player, staff, club, team, stadium, nation and competition facts from the 51-table FM2013 game database in a read-only Rust session. It exposes bounded identity pages and mode-projected single-entity details without sending the binary or a full database through IPC. Rust owns the stable session, revision, Editor/Realism mode and global managed club. Native careers start in Realism; private source values are available only in the explicit Editor projection. The native Editor can stage sparse session-only Player, Staff, Club and Stadium field transactions using the shared FM2013 registry; preview, apply, review, Undo/Redo and confirmed discard never write the career file. Native drafts are bounded, revision-bound and isolated from Realism. Source profiles remain original-value projections; Editor role scores use staged public attributes. The native Editor also stages bounded, scoped Player/Staff/Club mass edits and ten shared player/club/squad presets through the same Rust transaction engine, with paged exact-field preview and matched/changed/unavailable/unchanged counts. Native player Editor diagnostics evaluate original, staged and exact-preview CA/PA/advisory RCA in Rust using the shared edition/build model; unknown values and unsupported builds remain explicit, and automatic CA/PA changes remain disabled. Native draft persistence and remaining domain consumers have not yet cut over. The native language-database picker resolves missing stadium/competition and linked city names by UID; managed-human identities, public name/UID search, club filtering and stable sorting use the same session. Player/staff source name parts, nation and club links, and active contract/loan relationships are projected from compact native facts. Club profiles and the managed club can open bounded player/staff/team rosters using the same query service; lazy row-index orders avoid scanning the full career for roster pages. Player Lab and the native save/editor browser share a public 50-row person projection with age, nation/club, position or job code, wage and contract expiry; single-record details are requested only when selected. Native Player Lab supports browsing and the existing attribute-based role ranking and FM2013 concrete-duty reference, scored in Rust against the current public player facts. The shared edition-aware role catalogue has one data source for both native and transitional browser consumers. Native Player Lab and Editor profiles now share the role-based Development workbench: bounded A/B hypotheses, manual overrides, locks and 1–40 hypothetical attribute increments are evaluated against the active Rust session, with Editor-only RCA. The existing scenario-library schema and renderer storage/import/export adapter remain in use pending native storage and file-dialog migration. Native Squad Planner now evaluates Plan A/B, unique-player assignments, hard pin/exclusion constraints, position coverage and comparison in Rust against the active career or managed club, using the shared formation and role catalogue. The renderer receives only two bounded solutions and explicitly requested candidate lists (up to 60 rows). Its responsive pitch, lineup, controls and CSV reports reuse the existing UI. Native plans retain their state within the active session; the existing Tactical Lab now also uses Rust for shape diagnostics, role partnerships and independent advisor adjustments against its validated XI, with source-bound tactical scenario storage and CSV. The six attack/defend Set Piece Planning routines now use the same validated native XI and public attribute projection, with fully observed specialist evidence, unique assignments and explicit manual preferences; the bounded response contains at most 30 candidates. Native Recruitment & Scouting now evaluates selected-player contribution, source-bound role comparisons and hypothetical club-group XI/depth trials in Rust over the same session and shared optimizer; a bounded 50-player shortlist stores only source-bound IDs in the existing versioned schema and exports CSV from validated native results. Native Squad Planner also saves/restores/explicitly forgets both plans and active selection in the existing bounded schema, scoped to exact save digest and managed club; Rust validates current membership, declared positions and non-conflicting constraints before storage/restore. Only constraints and binding metadata are stored, through the transitional WebView adapter. Native persistent storage and file-dialog migration and remaining domain consumers are pending. Existing browser workflows remain available after closing the native session. Shared domain/module cutover and real-career storage acceptance remain pending. The existing browser-decoder workflow remains available during the transition, but the desktop shell requires releasing its in-memory session before native Open (and closing native before browser import). Original files and persisted user libraries are retained. No true game-save writing is enabled. The historical combined and legacy release profiles retain the desktop package/smoke evidence. A cross-target Rust check is not an installer acceptance result; new GPUI candidate acceptance uses the native profile above.

## Run the current web implementation (migration baseline)
Requires Node.js 22.12+ and npm with registry access. CI uses Node.js 24 and `npm ci` against the committed root `package-lock.json` (npm workspaces); after changing declared dependencies, regenerate the lockfile with `npm install` and commit both the manifest and lockfile. Do not switch package managers solely to regenerate it.

```bash
git clone https://github.com/vitoo16/ManagerHub.git
cd ManagerHub
npm ci
npm run dev
# browse http://127.0.0.1:4173/
npm run lint
npm run format:check
npm run typecheck
npm run test
npm run build
npx playwright install chromium
npm run test:e2e
```

**Quality tooling:** The project pins `oxlint` and Prettier. `npm run lint` checks first-party application, package, test and research-script sources; `npm run format:check` currently checks workspace JSON manifests and formatter/linter configs, **not all legacy TypeScript/TSX/CSS/Markdown formatting**. TypeScript 7.0.2 currently conflicts with `typescript-eslint@8.72.1`'s declared peer ceiling below 6.1, so we did not force unsupported ESLint TypeScript parsing. That compatibility and broader format coverage remain open engineering tasks. Vendored `.agents/` source is excluded from application formatting.

The Save Library recognizes .fm container signatures, optional SHA-256 and an **experimental bounded listing of internal archive member names** when structurally available. You may explicitly save the resulting inspection metadata to this browser and restore it after reload; **the original .fm bytes are never persisted or uploaded**. **Player Lab** imports user-exported **HTML/CSV/TSV/TXT**, analyzes visible 1–20 attributes and displays provisional role-fit scores and charts. The historical Phase 1 inspection-only description has been superseded by the implemented offline FM2013 reader and draft editor implementation; see the [current ledger](docs/implementation/05-feature-acceptance-ledger.md) for field/build limits. The Tauri host and partial Rust reader are implemented as a desktop candidate. Use the [migration contract](docs/implementation/26-rust-desktop-feature-preservation.md) for the next implementation steps.

## Next implementation milestone
Continue D2 independent real-career validation and D3 of the [Rust Desktop migration contract](docs/implementation/26-rust-desktop-feature-preservation.md): full native field decoding, shared authoritative records and bounded module queries, preserving the existing feature set rather than restarting Phase 1. Continue remaining calibration, writer certification and product-scope work through the existing seven-phase plan.
## Full product implementation — no MVP
- [Full seven-phase plan](docs/implementation/01-full-delivery-plan.md)
- [Execution charter — clean code, DRY and no accepted known avoidable debt](docs/implementation/00-execution-charter.md)
- [Ready-to-paste coding agent prompts (master + phases 01–07)](docs/implementation/02-agent-prompts.md)
- [Apple-inspired Liquid Glass UI and GSAP motion](docs/implementation/03-liquid-glass-motion-spec.md)
- [Animation/transition skills and verified references](docs/implementation/04-motion-skills-and-references.md)

The project uses **7 production-grade integration phases**, not an MVP release strategy. The primary motion stack is official GSAP with React; translucency belongs mainly to navigation and controls, while football charts and data remain readable.

- [27-module acceptance ledger and status](docs/implementation/05-feature-acceptance-ledger.md)

## Player Lab (actual exported attributes)
Open `/#/players` and import your **native HTML printout** from Football Manager, or an exported **CSV/TSV** view with Name, Position and player attributes. The file stays in browser memory and is not uploaded. See [Player Lab implementation and limitations](docs/implementation/07-player-lab-and-export-import.md). Estimated scores are **not actual CA/PA or calibrated eCA**. For FM26 the native Print Screen / Web Page export can produce HTML without third-party plugin.

## Local Player Library and Squad Planner
Player Lab can now **opt-in save** a normalized export to IndexedDB, restore it across reloads and delete it from the browser. The connected **Squad Planner** (`/#/squad`) drafts complete 4-3-3 / 4-2-3-1 starting elevens only when visible export positions and role attributes meet hard data requirements; otherwise it reports which positions cannot be filled. These are transparent **heuristics**, not exact FM match-engine predictions, verified CA/PA, or an editor. [Details and privacy limits](docs/implementation/08-local-library-and-squad-planner.md).

### Plan A / Plan B in Squad Planner
In `/#/squad`, pin an eligible player to an exact position, exclude players or copy Plan A into Plan B. The engine recalculates the entire XI and refuses invalid duplicate or unsupported assignments. The same-formation comparison identifies roster changes and heuristic Role Fit differences; **this is not a validated prediction of match performance**. Plans are temporary in-page scenarios; only explicitly saved player exports persist in IndexedDB. [Implementation details](docs/implementation/08-local-library-and-squad-planner.md).

### Keep and export Squad Planner scenarios

The user journey is now designed around a repeatable browser-local workflow rather than requiring a new native memory adapter:

1. Import FM HTML/CSV/TSV into Player Lab, then explicitly choose **Save on this browser** to keep the normalized player list in IndexedDB.
2. Open Squad Planner and edit **Plan A** and **Plan B**. Choose **Save plans locally** to store the formation, position locks, exclusions and active plan, keyed to a SHA-256 of the exact source roster. No original save, raw export, player names or attributes are duplicated in the plan record.
3. On the next visit, open **Squad Planner** directly. Use **Open a saved player list**, then **Restore saved plans**. A different export or invalid plan record will not silently overwrite the current scenarios.
4. Choose **Export both plans as CSV** to download a locally generated report with role-fit *heuristics*, source warnings, position assignments and explicit incomplete lineup rows. CSV formula-like names are escaped. It does **not** contain game-save changes or verified CA/PA.

All persistence is opt-in and local to that browser profile; users can delete the saved player export in Player Lab and **Forget saved plans** separately. The Save/Restore controls are not cloud synchronization or a certified FM2013 live reader.

**Integration evidence:** PR #91 and the targeted CSV lint fix #92 are merged. The repository owner reported a clean Windows Node24/.NET10 Release 10/10 with 114/114 Playwright cases on main `6aaa914aad28b74f4d4b261105a3f665e09eacfb`. Game-memory player reading, Actual CA/PA and save writing remain uncertified.

### Resume from the Overview dashboard

The Overview screen now prioritizes **real product actions**: import a local player export, continue with an active roster, or open one of the three most recently saved browser-local rosters directly in Squad Planner. This list is read from the same IndexedDB library as Player Lab. Opening a different saved roster while a roster is already active requires explicit confirmation; the existing local saved data is not deleted. A plan remains opt-in and must be restored separately. The screen does not imply a verified `.fm` player decoder or live game reader.

### Scouting shortlist from imported data

In **Player Lab**, select a player from the imported list and choose **Add selected player to shortlist**. Up to 50 players from the **same source export** can be shortlisted. The shortlist is useful for comparing player reports and organizing a provisional recruitment list; it is **not** a verified signing recommendation or price estimate. Unsaved shortlist selections remain available while navigating between Player Lab and Squad Planner in the same tab, and reset when a different source roster replaces the current one; browser reload still requires explicit prior saving.

- **Save shortlist locally** is an explicit user action. Only the schema, SHA-256 of the full imported roster, selected import-local player IDs and timestamp go into browser localStorage. Names/attributes remain in the original in-memory or opt-in IndexedDB player export, not duplicated in this shortlist.
- **Restore saved shortlist** validates the exact source roster and player IDs. An altered roster, invalid schema or extra fields fails closed without overwriting the current shortlist. Re-importing identical data remains supported.
- **Forget saved shortlist** requires confirmation and removes the stored selection. **Export shortlist CSV** downloads the selected player names and observed role-fit heuristics with an explicit provenance disclaimer. Spreadsheet formula-like values are neutralized, and the game save is never changed.
- To persist the underlying player export across browser restarts, separately choose **Save on this browser** in Player Lab. Shortlist storage alone does not contain the underlying players.

This is an incremental MH-12 product capability; verified fees, wages, registration, player linkage across careers and Buy/Pass recommendations remain **unsupported** until source evidence exists. Full Windows Local CI and browser verification are required at the PR head before release.

## Languages and player-facing help
ManagerHub supports **Vietnamese / English (VI/EN)** with immediate language switching from the top bar and stored preference across reloads. Player Lab includes a plain-language guide distinguishing CA, PA, RCA and ManagerHub's role-fit scoring. See [i18n and content guidelines](docs/engineering/i18n-guidelines.md) and [FM Scout CA/PA research](docs/domain/ca-pa-rca-research.md).


The Player Lab **Recruitment** tab compares the best-fit starting XI with and without a selected player from the same imported roster. It is a squad-sensitivity preview, not a transfer recommendation or match prediction. See [the contribution-preview design](docs/implementation/08-local-library-and-squad-planner.md) and [performance architecture and bundle budgets](docs/implementation/09-performance-architecture.md).