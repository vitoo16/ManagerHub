# Rust desktop migration — D0/D1 implementation and D2 reader progression

**Date:** 2026-11-30  
**Accepted source baseline:** `main@8429a92e626ce3ba7711323c9955fe431d8dffab`, merge PR #136.  
**Candidate branch:** `feat/rust-desktop-d0-d1`. Candidate commit/tree identity is recorded on the pull request; this file describes the tested content, not a Windows release receipt.

## Gate status

| Gate | Implementation evidence | Acceptance status |
|---|---|---|
| D0 | Exact accepted source, scope/test inventory, Linux baseline, pinned toolchain | Partial: Windows baseline and browser execution blocked |
| D1 | Single-window Tauri 2 host, existing React renderer, native picker/menu, local assets, read-only metadata IPC, installer config | Implementation candidate; Windows cross-target compile passed, Windows installer and UI smoke not run |
| D2 | Rust AFE v4 reader, structural traversal of 51 game_db tables, session-owned repository of seven entity types, bounded filtered identity pages, language enrichment, managed-human reconciliation, Rust-owned mode/club, revisioned detail IPC, source name/contract relationships, indexed roster queries and public person list projections shared with native Player Lab | Partial: synthetic identity/person/organization/enrichment/context and roster differential passed; real-career storage acceptance and shared domain/module cutover pending |
| D3 | Native role-fit ranking and concrete-duty engine with a shared FM2013 role catalogue; legacy UI components reused | Partial: role parity verified in synthetic/renderer tests; native repository/storage, draft registry/history and remaining domain cutover pending |
| D4–D6 | Existing React and TS product retained | Pending; no native writer, independent certification, or production release |

No module is promoted to Complete. The previous branch for PR #135 was left unchanged; it is not part of accepted main.

## D0 — preserved inventory

The [27-module catalogue](../product/01-full-feature-catalog.md), [acceptance ledger](05-feature-acceptance-ledger.md) and [migration contract §6](26-rust-desktop-feature-preservation.md#6-phạm-vi-27-module-feature-preservation-matrix) are the authoritative full feature inventory, not duplicated here. Verified baseline routes and owners:

| Module IDs | Existing source/behavior retained | Evidence |
|---|---|---|
| MH-01, MH-02, MH-05 | `App.tsx`, `features/save-library/`, `fm2013-offline/{index,afe-container,binary-reader,game-db-parser,lang-db,projection,validation}.ts`; worker decode, Save Library, Explorer, mode/source safety | Existing offline-decoder/admission and save-inspection tests; new native selection/codec tests for MH-01/05 |
| MH-03 | `features/save-session/`, `editor-transactions.ts`, `writer.ts`; player/staff/club/stadium editing, CA/PA, mass/presets, draft, Undo/Redo and Save As preview | Existing writer/transaction/scalar/preset/navigation tests unchanged; no new writer path |
| MH-04 | `features/historical-snapshots/`, historical capture/validation/storage | Existing historical snapshot tests and E2E unchanged |
| MH-06, MH-09, MH-14, MH-15 | Player Lab, shared role registry, development/ability/training engines | Existing domain/workbench/react tests unchanged |
| MH-07, MH-08, MH-10, MH-11, MH-16, MH-17, MH-20 | Squad Workspace, tactics, diagnostics/advisor, set pieces, optimizer and Matchday | Existing optimizer/tactics/set-piece/matchday/regression tests unchanged |
| MH-12, MH-13, MH-19, MH-21, MH-22, MH-23, MH-25 | Recruitment, shortlist, club planning, finance/contract/continuity scenarios | Existing domain/report/scouting/planning tests unchanged |
| MH-18, MH-24, MH-26 | Match review, offline staff perspectives and source-aware reports | Existing training/match review/staff briefing tests unchanged |
| MH-27 | Existing shared assets, language, settings, IndexedDB and artifact libraries | Existing tests; added native host, typed IPC, VI/EN, lock-provenance and staging checks |

Baseline source contains **58** TypeScript test files (384 Vitest tests), **24** Node test files (138 tests: 59 AFE, 76 FM2013, 3 CI), and **4** Playwright spec files (214 registered cases). Exact paths are reproducible via `git ls-tree -r --name-only 8429a92` filtered by `.test.ts`, `.test.mjs`, and `.spec.ts`. Node 24.22.3 on Linux x86_64 ran the unmodified baseline lint/format/typecheck, all 384+138 tests, and build/budget successfully. Startup assets 445.3 KiB raw / 138.3 KiB gzip-sum; 234.4 KiB fonts. This is not Windows acceptance.

## First implementation slice — D1/D2 changed ownership

- Root Cargo workspace, pinned Rust **1.96.0**, Tauri/CLI/API **2.13.0**, locked Cargo/npm graphs. `apps/desktop/src-tauri` is a Windows host built from the existing Vite renderer. The packaged custom protocol is local; the Vite server is development only. Source includes NSIS + MSI configuration with an offline WebView2 installer mode; distribution builds/signature/installation remain unverified.
- `crates/fm-save`: bounded recursive AFE directory, strict UTF-16, exact zlib stream consumption, non-overlap/extent guards, streaming decrypt/inflate into a caller-bounded sink, optional signing-context HMAC verification and summary metadata. No embedded game key. The reader does not infer edition support or fully decoded football records from metadata.
- `crates/save-session`: dialog-supplied absolute path, .fm/regular file/size/reparse and ADS guards, canonicalization, read-only Windows sharing while inspecting, SHA-256 streamed in 64 KiB blocks, same-file handle identity + size/mtime recheck, cancellation, one current metadata selection and stale-close rejection. Read handles released after inspection. The future D2 authoritative source capability/database lifecycle (including retained file identity, external watcher, revisioned queries) is not claimed.
- `apps/desktop/src-tauri/src/main.rs` and `capabilities/main.json`: main window only, native File / Ctrl+O dialog, constrained four application commands, no renderer-supplied paths, no FS/shell/write permissions, local navigation/CSP, allowlisted reference links opened externally. No renderer source bytes or full object graph transferred. Only bounded metadata returned. Async blocking work admits one operation and can cancel without replacing previous selection.
- `apps/web/src/features/native-desktop`: native-only lazy panel + typed/runtime-validated JSON contract, VI/EN status/errors, native file title/path and clear "metadata only" copy. Existing Save Library remains the full legacy fallback. No rewritten/removed screens or domain rules. Existing browser data is untouched; migration of browser data into native storage is pending D3.
- `tests/native` generates synthetic inputs via the existing TS oracle, with actual Rust serializer-to-TS wire validation. `crates/save-session/tests/differential.rs` checks 21 cases (10 baseline AFE build labels × compressed/uncompressed, plus omitted summary), all root member byte SHA-256, source SHA, directory metadata, summary and HMAC against existing TS code. This is container parity only, not the seven game_db schema variants, all entity fields or independent in-game verification. Rust negative tests cover corrupt/truncated/oversized directory/member inputs, nested/overlap/unsafe labels, expansion/trailing bytes, missing summary, wrong key and byte tamper, invalid/symlink path, stale close and cancellation. No game or private save used.
- `ci/local-pipeline.json`, `scripts/local-ci.mjs`, `local-stage-release.mjs`, `desktop-smoke.ps1`: all original 10 Release stages remain, now 16 stages. Adds Rust toolchain/fmt/clippy/test, locked Tauri package, startup/UIA and sampled full-process-tree memory/CPU smoke; fails on runtime Node/listening TCP port, unavailable WebView2, resource budget violation, or lingering isolated WebView2 processes. New provenance hashes Cargo.lock and rust-toolchain.toml and stages only the current installer version; tests reject stale/ambiguous installers. Full profile adds the four Rust stages. Quick remains development-only. Windows script and actual packager have not run here.

## First-slice verification

| Command (candidate, Linux unless noted) | Result |
|---|---|
| `npm run lint`, `npm run format:check`, `npm run typecheck` | PASS |
| `npm test` | PASS: 387/387 Vitest (59 files), 140/140 Node (59 AFE + 76 FM2013 + 5 CI) |
| `npm run build` | PASS: 445.8/450 KiB raw, 138.4/150 KiB gzip-sum, font/chunk gates pass |
| `npx playwright test --list` | 214 registered in 4 files; no browser run |
| `npx playwright install chromium` | BLOCKED: CDN HTTP 403; system Chromium launcher has no binary |
| `cargo fmt --all -- --check` | PASS |
| `cargo test --locked -p managerhub-fm-save -p managerhub-save-session` | PASS: 6 tests including 21 synthetic differential cases; 0 failures |
| `cargo clippy --locked -p managerhub-fm-save -p managerhub-save-session --all-targets -- -D warnings` | PASS |
| `cargo clippy --target x86_64-pc-windows-msvc --workspace --all-targets --locked -- -D warnings` | PASS cross-target check, including host test source |
| `cargo check --target x86_64-pc-windows-msvc --release --locked -p managerhub-desktop --features custom-protocol` | PASS cross-target release compile/typecheck with built local frontend assets |
| `cargo build --release --locked -p managerhub-save-session --example read_benchmark` | PASS native core benchmark executable |
| `node scripts/local-ci.mjs --profile release --list` | 16 stages registered; combined Release deliberately NOT RUN |

The initial Windows cross-check needed an actual `llvm-rc` resource compiler; after installing the Debian LLVM-19 tool locally, cross-target checks passed with GNU-host/MSVC-target warnings. No Windows executable link, installer, installed WebView2 runtime, native UI/IPC end-to-end, p95 latency, real game or release acceptance claim is made. Two Windows host unit tests are cross-target compiled, not executed.

## First-slice resource measurements (partial, not desktop acceptance)

Used the existing synthetic generation/measurement script from the [architecture performance audit](../engineering/architecture-performance-audit-2026-11-30.md#appendix-reproducible-synthetic-benchmarks) with temporary paths. Node baseline run includes full decoded graphs/projections:

| Synthetic players | Decode | RSS decoded base | RSS base + structured clone + 2 projections | RSS after optimizer |
|---|---:|---:|---:|---:|
| 10,000 | 328.3 ms | 153.84 MiB | 189.47 MiB | 212.24 MiB |
| 30,000 | 421.6 ms | 273.19 MiB | 351.30 MiB | 402.79 MiB |

Native benchmark command: build the release example as above, run `target/release/examples/read_benchmark <synthetic.fm>` three times per fixture; Linux child `resource.getrusage(RUSAGE_CHILDREN)` collected peak RSS and user+system CPU per invocation. The example reads SHA/identity/metadata then measures archive+streaming game_db extraction into a sink. The generator is excluded from each measured child invocation.

| Synthetic players | Full source bytes / game_db bytes | Inspection range | Archive + member streaming range | Child peak RSS reported | Child CPU user+system |
|---|---|---:|---:|---:|---:|
| 10,000 | 613,272 / 6,240,113 | 0.58–1.27 ms | 3.75–3.84 ms | 8,448 KiB (8.25 MiB) | 0.0052–0.0064 s |
| 30,000 | 1,814,680 / 18,695,713 | 1.39–2.08 ms | 11.49–12.29 ms | 8,448 KiB (8.25 MiB) | 0.0139–0.0155 s |

**Not an apples-to-apples speedup:** the Rust stream does not parse/link/materialize the football database or render a WebView2 interface. The POSIX child's RSS reading can include launch overhead. No 10k/50k/150k loaded database budget, 2 GiB ceiling compliance, 200/350 MiB startup budget, native idle CPU or Windows process-tree result is certified. The required full acceptance runs await the actual Windows product and native database. All temporary generated fixtures used for benchmarks were removed.

## First-slice debt and next dependency

This slice removes a potential full compressed/plaintext duplication from the Rust archive primitive, validates source identity and strict stream bounds, and provides one constrained native transport. It does not pretend the legacy browser fallback is resource-compliant. The original `PERF-01..07` full-database residency/worker cloning/eager projections/hidden workspace/undo/index issues remain until the D2/D3 cutover. No additional SQLite mirror, second role engine, experimental writer, runtime Node, research registry, or empty crates introduced.

Next is porting the established `game-db-parser.ts` 51-table parser and exact schema/field contracts into Rust, proving semantic parity on all observed schema versions and the authorized corpus, then an owning session + bounded paged query/draft API consumed by the existing UI. Do not turn on native direct save or unrestricted Save As. D4 synthetic transaction/recovery and D5 independent career/build+field certification must precede any actual write. Keep all 27 modules and seven phases. Do not merge as accepted or run final release solely based on these checks.


## D2 — identity index and session query slice (PR #137)

This second implementation slice follows the existing candidate on accepted baseline `main@8429a92`, branch `feat/rust-desktop-d0-d1`. It is not an acceptance or release gate promotion.

### Ownership and affected modules

- **MH-01/MH-05:** `crates/fm-save/src/game_db/` traverses all 51 tables and tail to the expected end using the seven observed schema versions (0x757, 0x75f, 0x763, 0x765, 0x76e, 0x773, 0x774), shared binary primitives, bounded allocations and strict lengths, counts and recursion. Unsupported versions/layouts, invalid duplicate identity keys and malformed/truncated data fail closed. Optional HMAC verification uses the existing canonical primitive; the native application does not possess a verified key and reports structural-only verification.
- **MH-02:** `crates/save-session/src/lib.rs` retains a compact, sorted, read-only identity projection (UID, row ID, optional name/club UID) of players, staff, clubs, teams, stadiums, nations and competitions, with 15 aggregate counts. On successful open it drops the temporary raw member buffer, rechecks the source and atomically replaces the prior session. Failed or cancelled open keeps the previous successful session. Bounded UID-sorted pages (max 100) and binary-search lookup reuse the index without decoding/reopening the file. Cap the game_db member at 200 MiB, indexed records at 2 million, accountable identity text at 96 MiB and projected names at 1 KiB each.
- **MH-27:** `apps/desktop/src-tauri/` adds one allowlisted narrow query command, guarded by the current selection token; `apps/web/src/features/native-desktop/` validates the runtime DTO and displays a lazily mounted VI/EN identity preview (50 rows/page), with stale result rejection, unmount cleanup and explicit read-only/checksum labels. Only bounded metadata and selected identity pages cross IPC. Shared formatting/schema exports no longer load the legacy decoder chunk in the native Open panel (verified Vite manifest). Existing Save Library and all workspaces remain available during migration; no actual game write, permission promotion or browser-data deletion.
- **Shared quality:** `tests/native/`, `crates/save-session/tests/differential.rs` and test-only `packages/domain/src/fm2013-offline/synthetic.ts` reuse the TypeScript oracle. Geometric fixture buffers and insertion-ordered maps remove quadratic fixture-generation work; all 35 prior/new generated inputs have identical complete byte SHA-256 and oracle output. No runtime dependencies, experimental dumps or parallel domain engines added.

### Parity and safety boundary

The differential test covers **35 synthetic AFE inputs**: 21 legacy container/profile cases (including no summary), plus 14 plain/compressed cases across all seven observed game_db schemas. It compares source/member bytes by SHA-256, metadata/summary/HMAC, counts and all seven identity categories against the existing TS oracle, and validates actual Rust DTOs in TS. Negative tests cover truncated/corrupt tables, invalid footer/recursion/size/path, stale selection and bounded paging. A 10,000-player synthetic test exercises 200 paginated requests after the source has been moved, plus club navigation; verifies no source re-open and bounded JSON pages. Existing behavioral checks are retained.

This is **structural reader and identity parity**, not certification of private attributes, contracts, CA/PA, all entity fields, language database joining or real independently validated careers. The native index is not yet the authoritative full football database. Legacy TS full-domain decoding remains temporarily available; do not treat simultaneously loaded fallback data as budget-compliant or remove the baseline before parity/cutover. No module status or product phase is promoted.

### Current-slice verification

| Command | Actual result |
|---|---|
| `cargo fmt --all -- --check` | PASS |
| `cargo clippy --locked -p managerhub-fm-save -p managerhub-save-session --all-targets -- -D warnings` | PASS |
| `cargo test --locked -p managerhub-fm-save -p managerhub-save-session` | PASS: 3 unit + 6 integration tests, including 35 differential fixtures |
| `cargo clippy --target x86_64-pc-windows-msvc --workspace --all-targets --locked -- -D warnings` | PASS cross-target (GNU/MSVC environment warnings) |
| `cargo check --target x86_64-pc-windows-msvc --release --locked -p managerhub-desktop --features custom-protocol` | PASS cross-target compilation/typecheck |
| `cargo build --release --locked -p managerhub-save-session --example read_benchmark` | PASS |
| `npm run format:check`, `npm run lint`, `npm run typecheck`, `npm test` | PASS: 388/388 Vitest (59 files), 140/140 Node (59 AFE + 76 FM2013 + 5 CI) |
| `npm run build` | PASS: 445.9/450 KiB raw, 138.5/150 KiB gzip-sum, font/chunk gates pass |
| `node scripts/local-ci.mjs --profile release --list` | 16 stages retained; combined Release not run |

### Current-slice performance measurements

Linux x64, release Rust core only. Generate synthetic fixtures via `node --max-old-space-size=2500 tests/native/generate-benchmark.mjs <players> <temporary.fm>`, then execute `target/release/examples/read_benchmark <temporary.fm>` three times per size. Open includes source hashing, archive extraction, all-table structural traversal and identity linking; 1,000 50-record queries follow. VmRSS and VmHWM come from /proc/self/status; child CPU is user+system via getrusage. Input generation is excluded; temporary files removed.

| Players | Compressed source bytes | Open (ms) | Mean page (µs) | Post-query RSS (KiB) | Peak RSS (KiB) | CPU (s) |
|---:|---:|---:|---:|---:|---:|---:|
| 10,000 | 613,272 | 13.84–16.46 | 1.80–2.38 | 3,112 | 10,424–10,540 | 0.0168–0.0203 |
| 50,000 | 3,024,892 | 64.94–72.66 | 1.77–1.96 | 7,980 | 44,692–44,804 | 0.0685–0.0765 |
| 150,000 | 9,107,738 | 216.44–305.22 | 1.73–1.96 | 22,680–22,684 | 135,288–135,452 | 0.2213–0.2944 |

These are identity-index measurements, **not full loaded football database or Windows desktop process-tree metrics**. No memory-budget acceptance, p95 UI latency, idle CPU, installer or real-save performance claim. D0/D1 Windows UI/startup verification remains pending; Playwright browser install was blocked in this environment. Run the Windows release pipeline once the implementation and independent certification are complete.

### Outstanding migration work

D2 still needs full semantic field/language/relationship mapping, authoritative storage choice after full-size data measurement, source revision and filtered/sorted detail and draft APIs, and consumption by existing modules. Release memory/CPU regression must measure the full process tree including WebView2. D3 domain/role/optimizer parity and cutover (then remove duplicate TS production implementations), D4 safe transactional writer, D5 independent certification/consent and D6 Windows integration remain open. No writer or source replacement is enabled.


## D2 — native person records and public detail query (PR #137)

Third implementation slice on candidate `feat/rust-desktop-d0-d1`, parent `28c339e4`. The exact tested tree/commit is attached to PR #137. No acceptance status changes.

### Code and module scope

- **MH-01/02/05:** `crates/fm-save/src/game_db/{layout/person.rs,layout/human.rs,person_data.rs,reader.rs,tables.rs,mod.rs}` now reads player/staff/person data from T25–T28 in the existing single structural pass. Retains compact per-UID fact columns aligned to the sorted identity columns; temporary maps released before ordering, no second full database or retained game_db member. Existing identity ordering, bounded archive limits, strict EOF/HMAC and cancellation remain. T02 city and T20 team links resolved by row ID. Person body, international caps/goals, DOB and derived Gregorian calendar age (summary date takes precedence), nation/city/team/club UIDs, team type, market value, physical fields, positions/familiarity, 48 attribute keys (including punching alias), feet, CA/PA, reputations, five hidden playing and eight personality fields follow the TS adapter semantics. Staff includes human manager/dual player-staff tags, 18 staff coaching/scouting/medical attributes and private ability/reputation values. Signed PA and zero are retained; out-of-range dimensions, absent person/staff rows and unavailable contract values remain null. Active-loan/full/first contract precedence, loaned status, parent club UID, wage, expiry/joined dates, job type and squad number are ported from the existing reader. This is not yet the complete normalized TS player/staff DTO (e.g. full names/translated names, all linked labels and remaining metadata are pending).
- **MH-27 / MH-02:** `crates/save-session/src/lib.rs`, `apps/desktop/src-tauri/`, `apps/web/src/features/native-desktop/` add one token-scoped, single-record command `query_native_person`. Runtime detail is a Realism projection only; IPC accepts no mode, access level, source path or arbitrary field selector. Editor projection is callable by trusted Rust core tests only in this application slice. Private fields are absent from the public DTO and TypeScript rejects widened/stale responses, including a private:null member. The preview shows public bio, contract, playing/staff attributes and positions using existing attribute groups, labels, seven-tier UI and shared currency formatter. Only one open record; closing or changing pages/kind drops it, stale updates cannot set the new record, closing returns keyboard focus to the trigger. No duplicate editor/workspace added. No actual writer or mode permission promoted.
- **Parity:** `tests/native/generate-fixtures.mjs`, `crates/save-session/tests/differential.rs`, `tests/native/validate-ipc.mjs` compare all 35 previous synthetic inputs plus one targeted person-boundary input. Includes plain/compressed across all seven schemas, 492 player and 73 staff record comparisons under both core mode projections (staff comparison covers existing TS staff fields; additional team/city/joined/squad fields are native candidate only). Boundary fixture exercises signed PA, zero/negative values, invalid DOB and dimensions, position fallback, varying raw attribute bytes including signed staff encoding, missing personality/non-playing data, dual tag 3 and loan data from default cases. Validate actual Rust public wire in TS, reject stale/mismatched/private payloads and invalid entity kind. 10,000-player regression now reads 200 pages and public profiles after the synthetic source is moved; responses below 8 KiB for profiles and 16 KiB for pages in this fixture, original hash unchanged and closed/stale selection rejected. No test was removed; test-only fixture inputs do not add dependencies or raw game data.

### Actual developer checks

| Command | Result |
|---|---|
| `cargo fmt --all -- --check` | PASS |
| `cargo clippy --locked -p managerhub-fm-save -p managerhub-save-session --all-targets -- -D warnings` | PASS |
| `cargo test --locked -p managerhub-fm-save -p managerhub-save-session` | PASS: 4 unit + 6 integration tests, 36 fixture comparisons |
| `npm run format:check`, `npm run lint`, `npm run typecheck`, `npm test` | PASS: 389 Vitest (59 files), 140 Node (59 AFE + 76 FM2013 + 5 CI) |
| `npm run build` | PASS: startup 446.0/450 KiB raw, 138.5/150 KiB gzip-sum, fonts 234.4/256 KiB; manifest confirms native startup does not import legacy decoder |
| `cargo clippy --target x86_64-pc-windows-msvc --workspace --all-targets --locked -- -D warnings` | PASS cross-target (GNU-host/MSVC warnings) |
| `cargo check --target x86_64-pc-windows-msvc --release --locked -p managerhub-desktop --features custom-protocol` | PASS cross-target; no Windows executable link |
| `cargo build --release --locked -p managerhub-save-session --example read_benchmark` | PASS |
| `node scripts/local-ci.mjs --profile release --list` | All 16 stages retained; combined Release intentionally not run |

### Resource measurements after retaining person facts

Same Linux release benchmark and synthetic fixture sizes as the prior slice. Three runs per size, source open includes hash, decryption, structural traversal and compact person-fact linking; 1,000 50-record identity pages plus 1,000 public player detail DTO constructions after open. Generator excluded; process RSS/HWM from /proc/self/status, user+system CPU from getrusage, temporary files removed.

| Players | Source bytes | Open (ms) | Mean page (µs) | Mean public DTO (µs) | RSS (KiB) | Peak (KiB) | CPU (s) |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 10,000 | 613,272 | 18.35–22.71 | 1.84–2.30 | 3.30–3.88 | 4,708–4,716 | 15,256–15,276 | 0.0251–0.0296 |
| 50,000 | 3,024,892 | 101.81–120.13 | 1.77–2.48 | 2.88–4.06 | 15,392–15,396 | 66,984–67,080 | 0.1083–0.1371 |
| 150,000 | 9,107,738 | 382.81–576.48 | 1.75–2.06 | 2.96–3.11 | 51,124–51,128 | 209,232–209,348 | 0.3938–0.5890 |

The larger footprint than the identity-only slice is expected because actual person facts are retained. At 150k this is approximately 50 MiB resident, 204.4 MiB peak for the Rust-only fixture process. No IPC transport, Windows process-tree, full football database, p95 latency, independent real-save or desktop resource-budget acceptance claim.

### Remaining

D2 must still implement club/stadium/team/nation/competition semantic fields, optional language database/managed human reconciliation, search/filter/sort, a complete mode-owned session, and existing module consumers. No production full-database duplicate is added by this slice, but the legacy web decoder still remains available until verified cutover; opening both paths does not meet the one-authoritative-database acceptance contract. D0/D1 actual Windows install/smoke and browser UAT remain unverified here. D3 domain/role/optimizer migration, native draft/undo, D4 writer implementation, D5 independent certification/consent, and D6 release remain open; production writing remains disabled.

## D2 — native organization records and shared detail query (PR #137)

Fourth implementation slice, candidate `feat/rust-desktop-d0-d1`, parent `0a1ac08e`. Exact candidate commit and tree identity are recorded on PR #137. D2 remains incomplete.

### Code and module scope

- **MH-01/02/05:** `crates/fm-save/src/game_db/{entity_data.rs,layout/club.rs,layout/mod.rs,tables.rs,reader.rs,mod.rs,person_data.rs}` extends the existing structural pass with T03 club names, facilities, status, foundation year and signed basic/full finance fields; T17 stadium capacity, seating/expansion, owner, city and finite coordinates; T20 team type, reputation, stadium, competition and manager links; T10 nation names/counts and T04 competition provenance/counts/samples. Resolves links by source row ID into UID, aggregates player/staff/club membership during indexing, selects the lowest team type (first on ties), excludes national teams from club/competition aggregation, retains at most six unique display-name samples in source order. Missing references and invalid ratings/year/coordinates stay null; zero and signed sums stay observed. Both people and organizational records now share a single UID-sorted `IndexedFacts<T>` implementation. No full-data serialization, additional dependency, second retained database, repeated source decode, or per-person additional manager map: the temporary manager map tracks only referenced manager rows. Linked club/nation names and competition samples are resolved from the same retained index on demand. Existing limits, identity order, duplicate checks, cancellation and read-only file safeguards remain.
- **MH-02/27:** `crates/save-session/src/lib.rs`, `apps/desktop/src-tauri/{src/main.rs,build.rs,capabilities/main.json}` and `apps/web/src/features/native-desktop/` replace the transitional person-only command with one `query_native_detail` command for all seven kinds, not a second session or transport. The single-record request is revision-token/UID/kind scoped; renderer cannot supply path, mode, private field selection or writer capability. Existing private person projection remains unavailable from IPC. Runtime TypeScript contracts reuse existing decoded-domain types and shared envelope validation; reject extra fields, invalid signed ranges, inconsistent finance/name provenance, stale IDs and oversized/duplicate samples. The existing lazy identity preview opens one selected record, shares profile lifecycle, focus return, currency format and VI/EN labels, retains person attributes and shows organization facts. Locale audit keeps each translation key in one bundle. No new editor or workspace.
- **Tests:** `tests/native/{generate-fixtures.mjs,validate-ipc.mjs}`, `crates/save-session/tests/differential.rs`, `packages/domain/src/fm2013-offline/synthetic.ts`, native transport tests compare all 38 synthetic inputs (36 existing cases plus two organization cases): **520 players, 77 staff, 84 clubs, 86 teams, 84 stadiums, 76 nations, 38 competitions**. Organization DTO comparisons cover every baseline field except external language-db names, which are not yet resolved. Cases explicitly cover basic/full/no finances, negative balance/budget, zero values, missing/custom/whitespace names, invalid facility/year/NaN/out-of-range coordinates, national teams, duplicate club display names, six-sample cap and same-type team tie order. JSON coordinates compare as exact numeric values rather than integral/floating representation. Actual Rust wire validation covers all seven kinds and rejects stale/widened/private responses. 10k regression queries detached synthetic source and checks bounded page/detail DTOs. No real game/save files or raw dumps added.

### Actual developer checks

| Command | Result |
|---|---|
| `cargo fmt --all -- --check` | PASS |
| `cargo clippy --locked -p managerhub-fm-save -p managerhub-save-session --all-targets -- -D warnings` | PASS |
| `cargo test --locked -p managerhub-fm-save -p managerhub-save-session` | PASS: 4 unit + 6 integration tests; 38 synthetic fixture comparisons |
| `npm run format:check`, `npm run lint`, `npm run typecheck`, `npm test` | PASS: 390 Vitest (59 files), 140 Node (59 AFE + 76 FM2013 + 5 CI) |
| `npm run build` | PASS: startup 446.0/450 KiB raw, 138.5/150 KiB gzip; fonts 234.4/256 KiB |
| `cargo clippy --target x86_64-pc-windows-msvc --workspace --all-targets --locked -- -D warnings` | PASS cross-target after restoring Rust 1.96.0 and LLVM resource tools; GNU-host/MSVC warnings |
| `cargo check --target x86_64-pc-windows-msvc --release --locked -p managerhub-desktop --features custom-protocol` | PASS cross-target, not a linked/installed Windows executable |
| `cargo build --release --locked -p managerhub-save-session --example read_benchmark` | PASS |
| `node scripts/local-ci.mjs --profile release --list` | All 16 stages retained; combined Release intentionally not run |

### Resource measurements with organization facts

Same Linux x64 synthetic source profiles and three runs per size. Open includes source hashing, AFE decoding, complete structural traversal and person/organization fact linking. After open, 1,000 50-record identity pages, 1,000 public player DTOs and 1,000 club DTOs are constructed. Resident and high-water values sampled from `/proc/self/status`; child CPU = user + system measured via Python `getrusage`. Fixture generation excluded; temporary generated saves removed.

| Players | Source bytes | Open (ms) | Mean page (µs) | Mean player DTO (µs) | Mean club DTO (µs) | RSS (KiB) | Peak (KiB) | CPU (s) |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 10,000 | 613,272 | 29.48–72.36 | 2.07–2.29 | 3.96–4.42 | 0.13–0.19 | 4,796–4,812 | 15,296–15,320 | 0.0388–0.0810 |
| 50,000 | 3,024,892 | 121.98–405.12 | 2.17–2.37 | 4.09–5.24 | 0.13–0.14 | 15,484 | 67,040–67,136 | 0.1315–0.4012 |
| 150,000 | 9,107,738 | 480.66–557.87 | 1.91–2.40 | 3.53–4.82 | 0.13–0.14 | 51,212–51,220 | 209,376–209,388 | 0.4943–0.5707 |

At 150k this is approximately 50.0 MiB resident and 204.5 MiB peak in the **Rust-only synthetic process**. The fixture scales people, not all dimensions of a real database. Wall-clock measurements fluctuate on the shared Linux host and do not establish an optimization, p95 UI latency or Windows resource-budget pass. WebView2, GPU, helpers, IPC transport, installed runtime and real careers still need measurement.

### Remaining

Language database and managed-human resolution, remaining person DTO fields, native search/filter/sort and shared module consumers, source revision, mode ownership and authoritative bounded storage remain D2 work. Legacy TS decoding is retained as the baseline until verified cutover; it is not a second authoritative production engine. D0/D1 Windows smoke/installer and D2 full process-tree acceptance remain open. D3 domain/role/optimizer migration and draft transactions, D4 safe writer, D5 exact-build/field independent certification and consent and D6 installed release remain pending. No writer, source replacement, or module/phase acceptance status changed.

## D2 — native language enrichment, managed humans and bounded search (PR #137)

Fifth implementation slice, target branch `feat/rust-desktop-d0-d1`, parent `b0e0576ce2c53f009e2f19f28881a0edbf62ac5e`. Exact published commit and tested tree recorded on PR #137. No gate or module acceptance is promoted.

### Code and parity

- **MH-01/02/05:** `crates/fm-save/src/lang_db.rs` reads supported SI language databases with a 128 MiB file cap, at most 128 ordered unique language entries, 20 MiB decompression cap, 250,000 rows per table, bounded retained names, cancellation and exact zlib/table consumption. Selects English ID 8 or first available block; traverses all 15 tables, retains only the city/stadium/competition names needed by current profiles. `game_db/{mod,entity_data,person_data}.rs` links by UID; save-inline names take precedence, null remains unknown, external names have separate provenance, competition short name has full/short fallback. Replacing an attachment discards prior external names and invalidates affected lazy name indices, without decoding the career again or changing either file. Only referenced city names retained. Other language tables are structurally traversed, not yet migrated as retained facts.
- **MH-01/02/05:** `summary.rs` and `save-session/src/lib.rs` reconcile up to 256 managed humans using optional summary/row IDs and existing staff/club identities; missing member and unresolved rows preserve summary/fallback labels rather than inventing person UIDs. A malformed present humans member fails closed (stricter than the legacy optional-member fallback). Source revisions invalidate stale reads on successful language attachment; failures preserve the current session.
- **MH-02/27:** `game_db/query.rs` supports public name/UID search, club UID filtering for player/staff/team, and ascending/descending UID or case-insensitive name order. Max 100 records/page, 512 UTF-8 bytes search, fixed lazy per-kind name-order index (one u32 per identity), deterministic UID tie-break, no result cache or full-database serialization. ASCII fast path retains Unicode lowercase fallback; searches are accent-sensitive, not locale collation. `apps/desktop/src-tauri/` reuses native dialog/publish safeguards, allows only one in-flight identity query, runs scan/sort off the main thread, rejects stale and invalid requests, and adds a native-only language picker. `apps/web/src/features/native-desktop/` adds attach/replace, public search/filter/sort, shared query validation, managed-human summary and linked name display with VI/EN localization. User-selected local files stay read-only; no path/field/mode/writer capability from the renderer. No new dependency or independent renderer database added.
- **Regression:** `tests/native/generate-fixtures.mjs`, `crates/save-session/tests/differential.rs`, synthetic builder and native transport tests preserve all 38 previous fixtures and add missing/unresolved humans (40 careers). TS oracle covers managed-human resolution and fresh enrichment for two synthetic attachments, one with all 15 tables populated and two directory languages (English second). Actual Rust-to-TS DTOs checked before/after enrichment, inline provenance, stale revisions, malformed language directory, truncation, trailing bytes, size bounds, cancellation, missing links, Unicode filtering, query echo, all seven kinds and name/UID ordering. Detached 10k source regression exercises pages, details and filtered results under existing wire-size bounds. Both files' hashes are preserved. All fixtures generated in temporary directories; no real saves, raw evidence or binaries committed.

### Developer verification

| Command | Actual result |
|---|---|
| `cargo fmt --all -- --check` | PASS |
| `cargo clippy --locked -p managerhub-fm-save -p managerhub-save-session --all-targets -- -D warnings` | PASS |
| `cargo test --locked -p managerhub-fm-save -p managerhub-save-session` | PASS: 5 unit + 9 integration tests; 40 synthetic differential careers |
| `npm run format:check`, `npm run lint`, `npm run typecheck`, `npm test` | PASS: 390 Vitest (59 files) + 140 Node (59 AFE + 76 FM2013 + 5 CI) |
| `npm run build` | PASS: 446.0/450 KiB initial raw, 138.5/150 KiB gzip; 234.4/256 KiB fonts |
| `cargo clippy --target x86_64-pc-windows-msvc --workspace --all-targets --locked -- -D warnings` | PASS cross-target, GNU-host/MSVC warning |
| `cargo check --target x86_64-pc-windows-msvc --release --locked -p managerhub-desktop --features custom-protocol` | PASS cross-target, not Windows installer/runtime |
| `cargo build --release --locked -p managerhub-save-session --example read_benchmark` | PASS |
| `node scripts/local-ci.mjs --profile release --list` | All 16 stages retained; combined Release not run per owner |

### Measured native-core resource envelope

Same Linux x64 synthetic fixture series, three runs each. Added cold name-order construction, 1,000 warm name pages, and 20 name+club-filtered queries to prior benchmark. Generation excluded. Source hash/decode/index included in open. RSS/HWM sampled via /proc; CPU user + system via child getrusage. Values below are observed minima–maxima, not p95.

| Players | Open ms | Cold name ms | Warm name page µs | Filter ms | RSS KiB | Peak KiB | CPU s |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 10,000 | 28.30–84.30 | 3.80–16.80 | 1.95–3.77 | 0.19–0.29 | 4,804–4,808 | 15,304–15,412 | 0.0637–0.1024 |
| 50,000 | 130.01–150.79 | 22.22–27.69 | 1.96–2.11 | 0.80–1.26 | 15,488–15,492 | 67,120–67,240 | 0.1846–0.2043 |
| 150,000 | 457.08–764.65 | 72.29–93.27 | 1.74–2.42 | 2.21–3.61 | 51,220–51,224 | 209,368–209,380 | 0.5928–0.9096 |

The initial allocation-free Unicode comparator measured 885.46–1006.27 ms cold name sort for identical 150k ASCII fixtures. The final ASCII-aware comparator measured 72.29–93.27 ms; Unicode cases still covered functionally. Shared-host timing varies; this is evidence only for this synthetic core workload, not Windows UI latency or real multilingual data. At 150k, approximately 50.0 MiB RSS / 204.5 MiB peak in the Rust process only. No language attachment included in the scale benchmark; real language/career combination and WebView2/GPU/helper totals still require Windows process-tree measurement. The fixture generator scales player count, not all real DB dimensions.

### Remaining

D2 still needs remaining person/metadata fields, canonical native session and mode ownership, bounded authoritative storage decision and shared module consumers. Legacy TS path retained as behavioral oracle/transitional implementation until verified cutover; no second authoritative production database is accepted. D0/D1 installed Windows verification, D3 domain/role/optimizer and drafts, D4 safe writer, D5 independent exact-build and field-specific game certification/consent, D6 Windows release and full resource acceptance remain open. Production writes disabled.

## D2 — Rust-owned session context and exclusive source lifecycle (PR #137)

Sixth implementation slice on candidate branch `feat/rust-desktop-d0-d1`, parent `a7c6dac4faaf350e2d04ccba4ab92f11d74309f4`. Exact published commit/tree recorded on PR #137. This is implementation progression, not production writer or module acceptance.

### Scope and implementation

- **MH-01/02/05/27:** `crates/save-session/src/lib.rs` now separates a stable career session ID from the monotonically increasing revision token used for all reads and mutations. The Rust-owned context contains display mode and a compact managed-club summary. New careers start in Realism. The default club matches the existing TS rule (first resolved human with linked players); explicit club selection validates UID and positive player count against the native index. Context changes are atomic, stale/invalid changes preserve the previous context, no-op changes preserve revision, and language replacement preserves session ID/mode/club. The independent Explorer query is not silently filtered by global managed club. No source reread or second retained index for context changes.
- **MH-02/03/27:** `crates/fm-save/src/game_db/{entity_data,person_data}.rs` exposes one mode-aware detail projection and the eligible club summary. Editor displays source CA/PA, raw reputations, hidden playing/personality for players and staff ability/reputation from the existing retained facts; signed PA/zero and raw personality bytes are preserved. Realism JSON omits the private member entirely. Detail requests accept only revision, kind and UID; mode is resolved from the Rust session, not from a per-record renderer override. `apps/desktop/src-tauri/` registers a narrow `set_native_context` command, reuses the one-operation admission/cancellation/publish guard and runs context changes off the UI thread. No mode can activate actual editing or writing; `writeCapability` remains false. Structural-only source values remain labeled as unverified checksum, not newly certified by Editor mode.
- **MH-02/27:** `apps/web/src/App.tsx` holds only native session metadata at shell level. The existing native browser is shown in Save Library and Classic Editor (read-only); it is unmounted on other routes. Explicit mode/club changes invalidate old detail views and unmount private data during the request. `features/native-desktop/` validates mode/revision/session/UID, exact Editor private keys and ranges, public rejection of any private member, and context membership bounds; it reconciles with native authority after a lost/malformed mutation response and blocks new source opening if that authority cannot be established. Shared VI/EN labels, attribute groups and seven-tier display remain in use. No new editor or parallel data path.
- **MH-01/02/27:** During migration, the shell prevents simultaneous active legacy/imported and native sources. A browser decode/cache or exported dataset must be explicitly unloaded before native Open; no destructive storage API is called. Existing dirty-draft confirmation is retained; ephemeral workbench state is reset using the existing source-switch semantics, original source files and saved browser library records remain untouched. Initial native hydration and in-flight source operations are guarded, including asynchronous browser dataset completion. While native is active, legacy Save Library ingestion is unmounted and other browser-only workflows cannot activate a second source. User can close native to access them; they are not yet native consumers. Inactive workspace mounting is curtailed for native sessions; ordinary browser navigation retains its existing behavior. Native modal/draft/undo and domain calculations remain pending, not simulated.
- **Storage decision for this slice:** retain the existing bounded in-memory native facts/index. Synthetic measurements do not justify an additional SQLite mirror. Disk-backed candidate and cache quotas must be revisited on complete real-career/Windows process-tree evidence, especially wider real tables and transient source replacement. No persistence schema or user-data storage migration is claimed here.

### Verification

`crates/save-session/tests/differential.rs` preserves all existing cases and adds default managed-club comparison across all 40 synthetic careers, mode/club/no-op/stale/invalid revision checks, independent query scope, language replacement preserving context, new career isolation and context changes after detaching the fixture file. Actual Rust-to-TS wire validation covers all seven kinds in both modes, rejects wrong-mode/stale/private/widened payloads. Original synthetic source SHA/bytes remain unchanged. `tests/e2e/native-session.spec.ts` tests renderer lifecycle with mocked native IPC: explicit mode changes and removal of old private DOM, signed PA, global managed club, route unmount, mutual exclusion, malformed response recovery and persisted browser database survival. It is not a Tauri/Windows runtime test. The previous complete offline browser save workflow was also exercised.

| Command | Actual result |
|---|---|
| `cargo fmt --all -- --check` | PASS |
| `cargo test --locked -p managerhub-fm-save -p managerhub-save-session` | PASS: 5 unit + 10 integration tests, 40 synthetic differential careers |
| `cargo clippy --locked -p managerhub-fm-save -p managerhub-save-session --all-targets -- -D warnings` | PASS |
| `npm run typecheck`, `npm run lint`, `npm run format:check`, `npm test` | PASS: 390 Vitest (59 files), 140 Node tests (59 AFE + 76 FM2013 + 5 CI) |
| `npm run build` | PASS: 447.8/450 KiB initial JS/CSS raw, 138.9/150 KiB gzip, 234.4/256 KiB fonts |
| `playwright test --grep 'native shell shares mode\|complete offline FM2013 save workflow'` (temporary Linux config, desktop/mobile, external Chromium 158.0.8127.0) | PASS: 4/4 targeted cases; final native renderer retest 2/2. Default browser unavailable and Playwright CDN blocked; used a temporary Chromium extraction outside repository, no dependency changes. |
| `cargo clippy --target x86_64-pc-windows-msvc --workspace --all-targets --locked -- -D warnings` | PASS cross-target, GNU-host/MSVC warnings |
| `cargo check --target x86_64-pc-windows-msvc --release --locked -p managerhub-desktop --features custom-protocol` | PASS cross-target; not installed Windows runtime |
| `cargo build --release --locked -p managerhub-save-session --example read_benchmark` | PASS |
| `node scripts/local-ci.mjs --profile release --list` | All 16 stages retained. Combined Release intentionally deferred until implementation completion. |

### Measured resource envelope

Same 10k/50k/150k synthetic career series, three runs each on Linux x64. Includes prior open/read/name-query benchmark plus 1,000 alternating Editor/Realism context revisions and corresponding single player DTO constructions. No IPC transport, renderer, GPU or language attachment workload. Fixture generation excluded; RSS/HWM sampled via /proc, CPU user + system via child getrusage. Observed minima–maxima:

| Players | Open ms | Mean context + profile µs | RSS KiB | Peak KiB | CPU s |
|---:|---:|---:|---:|---:|---:|
| 10,000 | 22.92–25.10 | 3.74–3.92 | 4,808–4,812 | 15,308–15,436 | 0.0427–0.0449 |
| 50,000 | 113.05–201.67 | 3.87–3.97 | 15,492–15,496 | 67,188–67,248 | 0.1647–0.2511 |
| 150,000 | 379.82–455.71 | 3.87–4.26 | 51,224–51,228 | 209,344–209,500 | 0.5079–0.5971 |

150k: approximately 50.0 MiB resident and 204.6 MiB peak for the Rust-only synthetic process after the context-switch workload. This does not establish a full Windows budget pass, startup memory, real-career peak, p95 UI latency or memory plateau across native career switches. No optimization claim beyond measured workload.

### Remaining and acceptance

D2 still needs remaining observed person/name metadata and full module consumers on the native authoritative query layer; storage/career-switch/process-tree acceptance remains pending. D0/D1 actual Windows package/launch, D3 canonical domain/role/optimizer and sparse draft transaction migration, legacy artifact migration, D4 writer implementation, D5 independent exact-build/field game certification and explicit consent, and D6 full Windows Release remain open. No changes to all 27 modules/seven phases' acceptance status; no real save modified.

## D2 — Native person metadata and indexed club rosters (PR #137)

Seventh implementation slice (2026-12-01), continued on candidate branch `feat/rust-desktop-d0-d1` from `f9b296dd3a7b6219407e79e8cad4f1655c4ae078`. Exact published SHA/tree recorded on PR #137. This is implementation progress, not gate acceptance.

- **MH-01/02/03/05:** `crates/fm-save/src/game_db/{mod,person_data,entity_data}.rs` now retains source person tag, first/last/common/full-name semantics (full name for players), primary nation and short/full club names, parent-club names for loaned players, and current-club identity/name in active-contract projections. Names use reference-counted immutable source dictionary entries and one shared set of name parts for dual player/staff records; raw full-name text is retained only when different from the display fallback. Parse-only dictionaries are released at open completion; name components are bounded by the existing identity text cap. Relation names are resolved from indexed organizations when projecting one entity rather than copied into every player or staff row. The active contract club follows the existing player decoder's current-club projection; this does not certify separate contract ownership or citizenship. Realism still omits all private ability/personality fields; no new writer permission. `crates/save-session/src/lib.rs` boxes the largest detail variant without changing the JSON envelope.
- **MH-02/27:** `game_db/query.rs` makes club roster reads for players, staff and teams use at most two lazy row-index orders (UID and name, each an unsigned 32-bit index per linked row) over the existing entity columns. Lookup partitions by club then pages directly for empty searches, or scans only that club slice for name/UID search with a stable UID tie-break. Unknown clubs do not allocate per-club caches; disallowed entity kinds/offsets/limits remain rejected. No second DB, raw save buffer, query-result cache, additional IPC command or dependency. The existing off-main-thread bounded query transport is reused.
- **MH-02/03/27:** `apps/web/src/features/native-desktop/` displays the source names, linked club/primary nation, loan parent, joining date, raw staff job code/human flag and morale in compact read-only sections. Club profile buttons browse its players, staff or teams; global managed club can open its players with one action. These actions reuse the existing paged browser/query and keep the filter independent from the Rust-owned managed club. `i18n/{vi,historical-vi,native-desktop-vi}.ts` shares the existing first/last-name strings via the common bundle instead of duplicating translations. Primary-nation link is not labelled as citizenship.
- **Regression:** `packages/domain/src/fm2013-offline/synthetic.ts`, `tests/native/generate-fixtures.mjs`, `crates/save-session/tests/differential.rs` extend the existing 40-career differential matrix to compare new player and staff fields with the TS decoder oracle, including a dual-role player with Unicode and padded common name, distinct full name, loan relationship, missing/empty name fallback and null/zero boundaries. All four sort orders and club scopes are checked against reference-filtered identities for players, staff and teams, including missing club, empty end page and invalid offset. Native IPC tests reject inconsistent club or nation links, unknown person tags, inconsistent human flags and private fields in Realism. Existing desktop/mobile mock IPC workflow now covers related roster navigation, names, managed-club quick filter and filter reset without changing managed club. The original-file immutability and detached-source regressions remain intact.

### Developer verification

| Command | Actual result |
|---|---|
| `cargo fmt --all -- --check` | PASS |
| `cargo test --locked -p managerhub-fm-save -p managerhub-save-session` | PASS: 5 unit + 10 integration tests; 40 synthetic career comparisons |
| `cargo clippy --locked -p managerhub-fm-save -p managerhub-save-session --all-targets -- -D warnings` | PASS |
| `npm run typecheck`, `npm run lint`, `npm run format:check`, `npm test` | PASS: 390 Vitest (59 files) + 140 Node (59 AFE + 76 FM2013 + 5 CI) |
| `npm run build` | PASS: 447.8/450 KiB raw initial assets, 138.9/150 KiB gzip, 234.4/256 KiB font assets |
| `playwright test --grep 'native shell shares mode\|complete offline FM2013 save workflow'` | PASS: 4 desktop/mobile tests on Linux, using an external temporary Chromium 131.0.6778.0 executable/config; native shell uses mocked transport, not a native Windows runtime; final native mock workflow retest 2/2 after final labels |
| `cargo clippy --target x86_64-pc-windows-msvc --workspace --all-targets --locked -- -D warnings` | PASS cross-target after restoring Rust 1.96.0 and LLVM 19 resource tools, GNU-host/MSVC warning |
| `cargo check --target x86_64-pc-windows-msvc --release --locked -p managerhub-desktop --features custom-protocol` | PASS cross-target, not a linked/installed Windows runtime |
| `cargo build --release --locked -p managerhub-save-session --example read_benchmark` | PASS |
| `node scripts/local-ci.mjs --profile release --list` | All 16 stages retained; combined Release remains deferred to implementation completion |

### Same-workload native-core performance

Linux x64, Rust 1.96.0 Release. Same fixture bytes generated with the existing benchmark generator for 10k/50k/150k players split across three synthetic clubs. Baseline compiled from the exact parent commit in a temporary directory using the **same updated benchmark example**, and both binaries ran three alternating runs per size. The workload includes opening/hash/decode/linking, global identity and detail queries, global name order, first name-sorted club roster page, 1,000 repeated 50-record club roster pages, 20 search+club-filter requests, and 1,000 mode/context+detail reads. Fixture generation excluded. CPU user+system via child getrusage, RSS/HWM via /proc; ranges are observed minima/maxima, not confidence intervals.

| Players | Variant | Open (ms) | First club roster (ms) | Warm 50-row roster (µs) | Search+club (ms) | RSS (KiB) | HWM (KiB) | CPU (s) |
|---:|---|---:|---:|---:|---:|---:|---:|---:|
| 10,000 | Parent | 20.64–23.76 | 0.02–0.04 | 20.12–21.22 | 0.14–0.16 | 4,848–4,876 | 15,344–15,424 | 0.0614–0.0697 |
| 10,000 | Updated | 24.43–29.91 | 4.68–5.14 | 1.90–2.04 | 0.12–0.13 | 5,784–5,828 | 15,728–15,836 | 0.0534–0.0598 |
| 50,000 | Parent | 117.54–171.26 | 0.12 | 107.16–116.16 | 0.70–0.73 | 15,508–15,512 | 67,176–67,196 | 0.2755–0.3377 |
| 50,000 | Updated | 118.73–246.24 | 23.63–26.15 | 1.93–2.04 | 0.71–0.76 | 21,760–21,792 | 70,000–70,052 | 0.2021–0.3252 |
| 150,000 | Parent | 482.55–583.57 | 0.36–0.55 | 356.47–393.66 | 2.21–2.59 | 51,284–51,292 | 209,396–209,400 | 0.9914–1.0842 |
| 150,000 | Updated | 444.92–531.95 | 79.68–96.85 | 1.90–4.77 | 2.02–3.89 | 62,340–62,364 | 214,636–214,700 | 0.7196–0.7650 |

Trade-off: the first club-name order incurs a bounded sort; subsequent club pages avoid full-career scans. At 150k the expanded name facts and lazy order cost approximately 11 MiB additional stable RSS and 5 MiB peak relative to the parent, reaching ~60.9 MiB stable/~209.7 MiB peak core-only. Repeated roster latency improves substantially on this workload, but search+club and opening do not demonstrate a consistent speedup on the shared host. These are not WebView2/GPU/IPC or full-process-tree measurements; no Windows resource gate or representative real-career compatibility is accepted.

### Remaining boundaries

D2 continues: native shared consumers (notably role intelligence, squad optimizer, recruitment, planning), real-career/language coverage, storage budget and persistent artifact migration. SQLite remains a candidate, not a duplicate mirror added on speculation; process-tree and real-career storage measurements still decide. Decoder-supported person metadata coverage progresses but native domain/transaction/parity, unsupported raw fields, and independent writer certification remain outstanding. Existing browser-only workflows still require closing native session; do not count them as migrated. D3–D6 and the seven product phases are not replaced or promoted. No actual game file write, release installer launch, or independent FM2013 certification performed.


## D2 — Public person pages and native Player Lab browsing (PR #137)

Eighth implementation slice (2026-12-01), based on published candidate `184a3e21da11fa16e05140f892f545a1eb73da12` on `feat/rust-desktop-d0-d1`. Exact candidate commit/tree and acceptance status are recorded on PR #137. This slice does not close D2.

- **MH-01/02/03/05/06/27:** `crates/fm-save/src/game_db/{person_data,query,mod}.rs`, `crates/fm-save/src/lib.rs` project owned player/staff list rows from the existing bounded identity query and indexed canonical person/organization/contract facts. Both visibility modes use the same public list schema (identity, age, primary nation and club links, wage/expiry, player position summary, market value, squad number, loan/parent club or staff human flag/job code). Age, position formatting, market value and source relations reuse the existing domain rules; no per-row profile construction, private attributes, re-decoding, second database or list cache. Unknown person kind, limit, filter, offset and stale revision are rejected. Native IPC hard cap remains 100 records; UI uses 50.
- **MH-02/03/06/27:** `crates/save-session/src/lib.rs`, `apps/desktop/src-tauri/{src/main.rs,build.rs,capabilities/main.json}` expose one revisioned `query_native_people` command through the same bounded off-main-thread query executor and app-only allowlist. Generic page envelopes preserve the existing identity command contract. No write/path/binary privileges added.
- **MH-02/03/06/27:** `apps/web/src/features/native-desktop/{native-contract,native-person-contract,native-transport,NativeIdentityPreview,NativeSaveSelection}.*`, `App.tsx`, `i18n/native-desktop-vi.ts` share the strict page validation, existing native browser and table formatters. Private fields are not injected into the React database. Native Player Lab renders only player pages; the full person detail is requested only on explicit row selection, and existing mode/revision disposal remains enforced. The native player browser is unmounted on other workspace views. Existing Player Lab is available after closing the native session; role fit, development, recruitment and other domain consumers have **not** migrated. No feature acceptance promoted.
- **Tests:** `tests/native/{generate-fixtures,validate-ipc}.mjs`, `crates/save-session/tests/differential.rs`, `apps/web/src/features/native-desktop/native-transport.test.ts` compare all 40 synthetic career person-list projections to the TypeScript oracle and reject private/widened, wrong-kind, inconsistent-club and stale responses. Detached 10k career regression checks a serialized 50-person response stays below 40 KiB and remains unchanged between Editor/Realism, without accessing the source again. `tests/e2e/native-session.spec.ts` exercises the shared Player Lab route using a mocked Tauri bridge, exact mode/club conservation, list columns, browser isolation and persisted browser restoration. Existing tests are retained. No new dependencies or private/raw artifacts.

### Developer verification

| Command | Actual result |
|---|---|
| `cargo fmt --all -- --check` | PASS |
| `cargo test --locked -p managerhub-fm-save -p managerhub-save-session` | PASS: 5 unit + 11 differential/integration tests (40 synthetic careers, actual Rust-to-TS IPC projections in both modes) |
| `cargo clippy --locked -p managerhub-fm-save -p managerhub-save-session --all-targets -- -D warnings` | PASS |
| `npm run typecheck`, `npm run lint`, `npm run format:check`, `npm test` | PASS: 391 Vitest (59 files) + 140 Node (59 AFE + 76 FM2013 + 5 CI) |
| `npm run build` | PASS: 448.1/450 KiB initial raw JS/CSS, 139.0/150 KiB gzip, 234.4/256 KiB fonts |
| `playwright test --grep 'native shell shares mode\|complete offline FM2013 save workflow'` | PASS 4/4 desktop/mobile with temporary Linux config and external Chromium 131.0.6778.0. Not installed Windows host. No repo dependency/config change. |
| `cargo clippy --target x86_64-pc-windows-msvc --workspace --all-targets --locked -- -D warnings` | PASS cross-target, GNU-host/MSVC warnings |
| `cargo check --target x86_64-pc-windows-msvc --release --locked -p managerhub-desktop --features custom-protocol` | PASS cross-target |
| `cargo build --release --locked -p managerhub-save-session --example read_benchmark` | PASS |

Combined Windows Local CI Release is deferred until implementation completion per owner direction; no stages removed or weakened.

### Measured Rust resource envelope

`tests/native/generate-benchmark.mjs`, `crates/save-session/examples/read_benchmark.rs`: 3 Linux x64 Release runs at each size. Existing open/index/name/roster/profile/context benchmark plus 1,000 public 50-person projections and one serialized person page. CPU = child user + system time, peak/stable sampled via /proc, fixture generation excluded. Other build/test jobs were running concurrently; timing and allocator variation are not a controlled before/after performance comparison. Results are Rust-only (not WebView2, GPU, frontend or end-to-end IPC).

| Players | Open ms | Mean person page µs | JSON bytes (50 rows) | RSS KiB | Peak KiB | CPU s |
|---:|---:|---:|---:|---:|---:|---:|
| 10,000 | 23.17–44.74 | 76.81–149.59 | 19,306 | 5,876–5,900 | 15,868–15,924 | 0.1307–0.2341 |
| 50,000 | 135.01–183.95 | 72.06–107.38 | 19,440 | 21,796–21,820 | 69,612–70,076 | 0.2790–0.3486 |
| 150,000 | 551.72–885.87 | 69.00–131.36 | 19,611 | 62,400–62,408 | 214,584–214,736 | 0.8309–1.2398 |

150k maximum observed native RSS 60.95 MiB, HWM 209.70 MiB, 50-row JSON 19.15 KiB. This does not prove full Windows process-tree budget, real-career peak, latency or repeated-career memory plateau. The measured list payload is bounded by page size; not a universal byte guarantee for every possible source name. Remaining gates: actual installed Windows D0/D1/D6, D2 native module queries and real-career storage, D3 domain/role/optimizer and draft/storage cutover, D4 safe writer, D5 independent build/field validation plus explicit write consent. No real save changed and no true direct write enabled.

## D3 — Shared role catalogue and native role-fit analysis (PR #137)

Ninth implementation slice (2026-12-01), based on published candidate `862bb6fdbdc4bbc701d9cb9052cf27f4f9392c7e` on `feat/rust-desktop-d0-d1`. Exact candidate commit/tree recorded in PR #137. Independent domain work while D2 real-career/Windows acceptance remains pending; does not close either gate.

- **MH-06/09:** one canonical `packages/domain/src/fm2013-roles.json` catalogue extracted from the existing 28 FM2013 reference roles. `football-role-registry.ts` continues to expose the same TS API and reference provenance. An exact deep comparison with the previous committed registry returned all 28 unchanged including the ten baseline profiles, role IDs, ordering, positions, duties and importance. `crates/domain/{Cargo.toml,src/lib.rs,src/roles.rs}` consumes the same embedded JSON; ordered requirements retain JS floating-point accumulation and override order. New Cargo workspace member; only existing locked serde, serde_json and test tempfile crates reused. No new third-party dependency or duplicate catalogue.
- **B02/B03/B04/B13, MH-06/09:** preserve existing `managerhub-role-importance-v1` attribute-fit heuristic. Inputs are source-visible 1–20 attributes from `DatabaseIndex`; each requirement contributes its 1–3 ManagerHub-authored weight; weighted coverage below 65% suppresses score; score 0–100, exact old rounding, stable tie ordering, explainable inputs/weights/missing keys. No CA/PA, hidden traits, estimated match probability, tactical synergy or native positional eligibility consumed. Concrete role/duty requires compatible FM2013 position and duty, unknown edition/id/duty rejected; automatic duty has no numeric result without choosing a concrete duty. Positional familiarity remains a separate decoded read value; community-reference role availability is not exact-build native menu certification.
- **MH-02/05/06/09/27:** `fm-save/src/game_db/person_data.rs` projects the existing public field registry. `save-session/src/lib.rs` + Tauri `query_native_role_fits` resolve by authoritative session revision and player UID, optional concrete target, no renderer-supplied attribute vector or mode permission. The same bounded query executor and main-window ACL are used. Rust returns only 10 rankings or one duty result; no database-shaped IPC, role-result caches or writes. TS runtime validates exact envelope, player/target/catalogue/weights, evidence partition, coverage and score range; forged/widened/stale results rejected. Both Editor and Realism get identical public results.
- **MH-06/09/27:** native profile lazily opens `NativeRoleAnalysis` with the existing `RoleRanking`, `RoleExplorerContent`, `RoleEvidence`, `RoleTargetSelector`, VI/EN copy and existing player-workspace CSS. The browser path retains the same score model as the migration oracle/fallback until all its consumers are verified in Rust. Native role UI does not invoke TS scoring or mount a legacy player dataset. Closing the panel releases the role DTO, no hidden mounted role workspaces. Recruitment, development, RCA, optimizer and other domain paths have not migrated.
- **MH-27 / debt resolved:** initial bundle would have increased to 451.6 KiB with the shared JSON. Extracted only the existing lightweight squad-plan initializer and types into `packages/domain/src/squad-plan-state.ts` (re-exported by the existing `squad-scenarios.ts` contract); app startup now bypasses eager optimizer and catalogue loading. Same default plans and scenario behavior, no budget/test waiver.
- **Regression:** `crates/domain/tests/role_parity.rs` and `tests/native/generate-role-fixtures.mjs` compare all ten baseline results and 97 concrete role/position/duty combinations across 16 deterministic attribute vectors (1,712 result comparisons, including missing/invalid observations, pure 1/20, tie ranks, unknown edition and incompatible targets). Exact score, order, input weights/values and missing keys; coverage compared to machine epsilon to normalize JSON integer/float representation. `save-session/tests/differential.rs` and `tests/native/validate-ipc.mjs` compare actual Rust native player ranking/duty to decoded TS profile, both modes, reject stale revision and invalid target and preserve original-source immutability. `native-transport.test.ts` rejects malformed/stale/widened/incorrect-weight responses. Renderer E2E tests native profile ranking/evidence, concrete and automatic duty, continued browser workflow and existing legacy role selector. No real game validation implied.

### Developer verification

| Command | Actual result |
|---|---|
| `cargo fmt --all -- --check` | PASS |
| `cargo test --locked -p managerhub-fm-save -p managerhub-domain -p managerhub-save-session` | PASS 19 tests: 5 reader unit + 12 session integration + 2 role parity |
| `cargo clippy --locked -p managerhub-domain -p managerhub-fm-save -p managerhub-save-session --all-targets -- -D warnings` | PASS |
| `npm run typecheck`, `npm run lint`, `npm run format:check`, `npm test` | PASS: 392 Vitest (59 files) + 140 Node |
| `npm run build` | PASS 423.0/450 KiB initial raw, 130.4/150 KiB gzip, 234.4/256 KiB fonts; 25.1 KiB lower raw startup than preceding slice |
| `playwright test --grep 'native shell shares mode\|complete offline FM2013 save workflow'` and `--grep 'FM2013 role reference filters'` | PASS 6/6 desktop/mobile Chromium 131 Linux, temporary config; native IPC mocked, actual IPC serialization separately Rust-tested. |
| `cargo clippy --target x86_64-pc-windows-msvc --workspace --all-targets --locked -- -D warnings` | PASS cross-target, GNU-host/MSVC warnings |
| `cargo check --target x86_64-pc-windows-msvc --release --locked -p managerhub-desktop --features custom-protocol` | PASS cross-target |
| `cargo build --release --locked -p managerhub-save-session --example read_benchmark` | PASS, all three fixture sizes |

Combined Windows Local CI Release remains deferred until implementation completion; all 16 stages retained (workspace Rust test includes new crate).

### Measured Rust resource envelope

Same Linux x64 synthetic careers as prior slice, three Release runs at each size. Previous workload plus 1,000 selected-player baseline ranking projections and one serialized ranking. CPU = child user + system; VmRSS/HWM sampled via /proc. Timings include no renderer, IPC transport or GPU; concurrent jobs/allocator variation preclude any full-tree or controlled speedup claim.

| Players | Open ms | Mean ranking µs | JSON bytes (10 scores) | RSS KiB | Peak KiB | CPU s |
|---:|---:|---:|---:|---:|---:|---:|
| 10,000 | 24.60–31.59 | 5.15–7.65 | 4,538 | 6,048–6,072 | 15,952–16,040 | 0.1365–0.1627 |
| 50,000 | 146.94–228.72 | 5.13–6.13 | 4,538 | 21,992–22,004 | 69,988–70,120 | 0.3115–0.4178 |
| 150,000 | 493.36–597.80 | 5.09–5.38 | 4,538 | 62,536–62,564 | 214,756–214,908 | 0.8383–1.1118 |

150k core-only max RSS 61.10 MiB, HWM 209.87 MiB. Native role result is bounded independently of career size, 4.43 KiB measured. Full Windows resource budgets, real-career storage and all other D3 domains remain pending. MH-06/09/27 remain in their existing acceptance status; no save file modified, writer still disabled.

## D3 — Native Editor draft transaction foundation (PR #137)

Implementation slice based on exact preceding candidate `c3a2d77533261ee30a46586a1932432d3c8076a4`, accepted main `8429a92e626ce3ba7711323c9955fe431d8dffab`. Target PR head branch `feat/rust-desktop-d0-d1`. **Implementation evidence only**; no D3 acceptance or writer promotion.

- MH-01/03/05/06/27: one Rust-owned draft book per career, sparse original/value deltas, monotonic revision and preview tokens; preview never mutates the overlay until the matching token is consumed. New previews, context/language changes and history actions invalidate old previews. Missing entities/fields, unknown PA, unavailable contract/personality, invalid integers/dates, conflicting shared-byte aliases and inconsistent stadium seating/capacity are rejected atomically.
- Canonical `packages/domain/src/fm2013-draft-fields.json`: 129 registered IDs (92 player, 25 staff, 9 club, 3 stadium), 128 canonical fields + punching alias. Each has a runtime DTO path and allowed type/range. Both the existing transitional TS validators and Rust use this registry; reused existing Editor field labels including the extracted stadium scalar metadata. Registry presence is a **draft permission**, not proof of a writable binary field. Actual source availability is enforced separately.
- Native Editor field query for one selected record, explicit queue/preview/apply, paged global change review, Undo/Redo, confirmed discard, close/reopen guards and VI/EN copy. Strict IPC validates revision, entity, canonical keys, requested proposed values, token, page and status. Realism receives only a generic pending flag for lifecycle safety, no draft values, private registry projection, counts or history; public role scores use source attributes. Editor role scores use staged public attributes; profile/roster facts and positional familiarity remain explicitly source-based.
- Bounded memory: 2,048 fields per transaction, 20,000 changed fields, at most 100 undo/redo transactions and 50,000 retained history deltas; oldest history can be released while staged values remain, with visible truncation status. One pending prepared transaction, one temporary entity DTO at a time, no second database or full-database IPC. Field pages at most one entity; change pages at most 100 (renderer 50).
- Changed paths: `crates/domain/src/drafts.rs`, its regression test, `crates/save-session/src/{lib,drafts}.rs`, benchmark and differential test, Tauri command/permission manifest and host, shared field registry and legacy validators, native renderer contract/transport and draft panels, shared Editor label/scalar extraction, translations, E2E and wire validator. Existing dependency `serde_json` moves from test-only to runtime use in session; lockfiles/dependency set unchanged.
- Native drafts are **session-only**, not persisted on restart. Multi-entity atomic transactions are tested in core; existing native UI queues multiple fields on one record; legacy mass edit, presets, CA/PA/RCA diagnostics, all other domain modules and persistent draft scenarios still require native feature-preserving cutover. No direct-save command, backup replacement, Ctrl+S writer or certified Save As is enabled. Original save hash is unchanged in the integration test. No real-save or Windows installed-runtime certification claimed.

### Verification (implementation checks, not combined CI)

| Command | Actual result |
|---|---|
| `cargo test --locked -p managerhub-domain -p managerhub-fm-save -p managerhub-save-session` | PASS 24 tests (3 new draft unit/stress, 2 role parity, 5 reader unit, 14 session integration/differential). Existing 40-career synthetic matrix preserved. New cases check sparse no-op, alias/dates/ranges, capacity, bounded history/overlay, stale tokens/revisions, four-entity transactions, unavailable/unknown PA/personality, source SHA-256 and Realism isolation. Actual Rust field envelopes compared to the source DTO and parsed by TS. |
| `cargo fmt --all -- --check`, strict core Clippy | PASS |
| `npm run check`, `npm run lint`, `npm run format:check` | PASS 393 Vitest (59 files), 140 Node; TypeScript, translations, lint, formatting, build and existing browser tests preserved. |
| `npm run build` (also part of check) | PASS 423.1/450 KiB initial raw; 130.5/150 KiB gzip; 234.4/256 KiB fonts. |
| `playwright test --grep 'native shell shares mode'` and `--grep 'complete offline FM2013 save workflow'` on both desktop/mobile | PASS 4/4 targeted cases. Linux Chromium 131 fallback via temporary local configuration (native IPC mocked); run each project/case separately after single-process browser reuse failed to launch the second test. Windows runtime is not tested by this. |
| `cargo clippy --target x86_64-pc-windows-msvc --workspace --all-targets --locked -- -D warnings` | PASS cross-target with Rust 1.96.0/LLVM 19 resource tools; GNU-host/MSVC warnings. |
| `cargo check --target x86_64-pc-windows-msvc --release --locked -p managerhub-desktop --features custom-protocol` | PASS cross-target, not a linked installer or installed runtime acceptance. |
| `node scripts/local-ci.mjs --profile release --list` | Existing 16 stages intact. Combined Windows Release remains deferred to implementation completion. |
| `cargo build --release --locked -p managerhub-save-session --example read_benchmark` | PASS. |

### Rust-only resource measurements

Three Linux x64 Release runs at each synthetic career size, prior benchmark workload extended by one 1,000-player CA transaction (1,000 actual changed fields), apply, undo/redo, and 1,000 selected-player field projections. `tests/native/generate-benchmark.mjs` fixture generation excluded from measurement. RSS/HWM from /proc/self/status; child CPU from getrusage (user+system). Concurrent work caused timing variation (particularly one 10k run), so ranges are observations, not controlled speedup or full-process-tree measurements.

| Players | Open ms | Preview 1k ms | Apply 1k ms | Undo+redo ms | Mean draft field query µs | Fields JSON bytes | RSS KiB | HWM KiB | CPU s |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 10,000 | 73.40–170.93 | 22.54–94.03 | 0.12–0.19 | 0.15–0.18 | 45.39–243.56 | 7,805 | 6,556–6,616 | 15,880–15,996 | 0.2688–1.0159 |
| 50,000 | 156.08–323.05 | 18.60–20.52 | 0.14–0.22 | 0.14–0.17 | 44.64–62.32 | 7,807 | 22,496–22,544 | 70,100–70,172 | 0.3857–0.6191 |
| 150,000 | 434.75–648.61 | 19.70–33.55 | 0.13–0.26 | 0.15 | 47.32–56.03 | 7,809 | 63,040–63,100 | 214,848–214,864 | 0.8148–1.2413 |

At 150k, core max RSS 61.62 MiB, HWM 209.83 MiB, including the 1,000 changed fields and history. This does **not** establish Windows/WebView2/GPU/full-tree startup or loaded-memory budget compliance; those measurements, real-career storage/semantic acceptance, remaining domain parity and exact-build/field writer certification remain pending. No private saves, backups, binaries, temporary browser configuration or generated benchmark fixtures are committed.

## D3 — Native Mass Edit and Presets (PR #137)

Implementation slice on preceding candidate `ed0203b47eae8b8f39e785e753574f1c96d140ad`, accepted main `8429a92e626ce3ba7711323c9955fe431d8dffab`, target `feat/rust-desktop-d0-d1`. No gate/feature acceptance promotion.

- **MH-01/03/05/27:** Rust plans quick CA/morale and registry-scoped numeric Player/Staff/Club edits inside the authoritative session. Explicit all-record opt-in or name/UID/club/nation search and/or club filter; quick age filter uses the effective game date and excludes unknown age. Indexed club traversal reuses the existing roster order. Canonical registry excludes alias, date and squad-number bulk assignment. Multi-field quick changes require both source fields; missing fields skip that record, no-ops skip unchanged fields. Actual proposed changes must fit the existing 2,048-field atomic transaction limit; overflow rejects the entire preview, never truncates. The existing 20,000-field overlay/history bounds remain.
- **MH-03/05/27:** one ten-preset declarative catalogue at `packages/domain/src/fm2013-draft-presets.json` covers six player presets, three squad presets and club finance/facilities. Native Rust interprets rules against staged values, shares record validation and transactional history, guards non-concrete PA and GK familiarity, does not lower raise-only values, skips unavailable data, and validates date extension. Legacy browser Editor uses the same catalogue and preserves its tested behavior during migration; the browser path is not a second native source or production Rust call path. The registry now also supplies bulk eligibility.
- `crates/save-session/src/batch_drafts.rs`, `crates/domain/src/draft_presets.rs`, `crates/fm-save/src/game_db/{person_data,entity_data}.rs`: one record projection at a time, one bounded pending preview, same Editor-only permission and revision/token lifecycle. Renderer receives counts and up to 2,048 exact changes, not a full database. The common quick CA/morale scan reads just two facts from the same decoded player body; changed fields still pass the canonical preview validator. No new cache, dependency or database. Rust mode projection remains fail-closed.
- Tauri command/ACL and TypeScript transport validate exact batch response, counts, unique changed entities/fields, allowed target/value and revision. `NativeMassEdit`, `NativeDraftEditor` and shared `NativeDraftPreview` use existing field labels, VI/EN, tabs and pagination (25 preview fields per page); empty/no-op states distinguish changed, unavailable and unchanged. Pending mass/preset preview is consumed through the existing apply command, Undo/Redo and confirmed discard; Realism cannot enter those paths.
- Profile/roster views still designate source values, while transaction planning and Editor scoring use applicable staged values. Browser features remain available when the native session is closed. Persistent drafts, live draft propagation through all modules, RCA/other diagnostics, optimizer and remaining domain cutover are not complete. No actual writer, backup replacement or native Save As has been certified/enabled. Source files remain unchanged.

### Verification (implementation checks, not combined CI)

| Command | Actual result |
|---|---|
| `cargo test --locked -p managerhub-domain -p managerhub-fm-save -p managerhub-save-session` | PASS 26 tests (3 draft, 2 role, 5 reader, 16 session). 3,640 preset comparisons across the 40 synthetic career fixtures using the transitional TS Editor's normalized changes; compare exact fields/values, apply, undo, redo, discard and source SHA-256. Mass regression covers explicit scope, exact UID, club and age, unavailable/out-of-range and prohibited field, stale token, no-op, staff/club targets, quick CA/morale values, 10k limit rejection, immutable source and actual Rust batch wire JSON parsed by TS. |
| `cargo fmt --all -- --check`; strict core Clippy | PASS |
| `npm run check`, `npm run lint`, `npm run format:check` | PASS 394 Vitest, 140 Node, typecheck, lint, formatting and build; initial assets 423.1/450 KiB raw, 130.5/150 KiB gzip-sum. |
| Targeted Playwright native shell on desktop/mobile, legacy CA-only mass edit, club mass edit, player preset preview | PASS 5/5 Linux Chromium 131 fallback; native IPC mocked for renderer coverage, separate sessions. Not Windows/WebView2 or FM2013 game validation. |
| `cargo clippy --target x86_64-pc-windows-msvc --workspace --all-targets --locked -- -D warnings`; `cargo check --target x86_64-pc-windows-msvc --release --locked -p managerhub-desktop --features custom-protocol` | PASS cross-target (Rust 1.96.0/LLVM 19; GNU-host/MSVC resource warnings). Not linked package or installed Windows runtime. |
| `cargo build --release --locked -p managerhub-save-session --example read_benchmark` | PASS. |
| `node scripts/local-ci.mjs --profile release --list` | 16 existing stages retained; combined release deferred to implementation completion. |

### Rust-only resource measurements

Linux x64 Release, one observation per size before/after optimizing the quick scan, same generated careers (generation excluded), existing benchmark actions plus all-record CA=100 no-op, all-record CA=200 rejection at 2,049 changed fields, and bounded name-search preview CA=200. RSS/HWM from /proc/self/status at end; shell CPU user+system across entire core benchmark. These are point observations, not controlled p50/p95 or Windows process-tree acceptance.

| Players | CA no-op before ms | CA no-op after ms | Over-limit reject ms | Name search+preview ms / matches | RSS KiB | HWM KiB | CPU s |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 10,000 | 200.75 | 1.25 | 0.29 | 2.65 / 11 | 6,680 | 15,952 | 0.197 |
| 50,000 | 1,023.22 | 6.64 | 0.31 | 16.86 / 111 | 22,588 | 70,132 | 0.415 |
| 150,000 | 3,031.94 | 21.62 | 0.33 | 59.21 / 1,111 | 63,268 | 214,824 | 1.030 |

Core-only 150k RSS 61.79 MiB and HWM 209.79 MiB. Quick no-op avoids the temporary full detail DTO per candidate; generic fields continue to use a bounded single-record source projection. These measurements do not include WebView2, GPU, independent helpers or Windows startup and therefore do not establish the whole-app budget. No real game save, raw dump, benchmark output or temporary browser configuration is committed. Independent real-career storage coverage, whole-tree measurements, remaining D3–D6 gates and exact-build/field writer certification remain pending.

## D3 — Native CA/PA and advisory RCA diagnostics (PR #137)

Implementation on `feat/rust-desktop-d0-d1`, continuing `5254fa31fa0b3b1c78cff0559f6ca64da76a9a7b` (accepted main `8429a92e626ce3ba7711323c9955fe431d8dffab`). Affected MH-03, MH-05, MH-06, MH-27; MH-09 continues to use the separate role-demand engine, not RCA cost weights. No acceptance or product-phase status promotion.

- `packages/domain/src/rca-model.json` is the single edition/build profile, archetype/attribute/foot weight and historical affine coefficient catalogue. TS adapters preserve prior public exports; `crates/domain/src/rca.rs` evaluates the same FM2013 advisory rule set including explicit unavailable states, observed-weight coverage, highest natural-position cost, fallback/provenance, uncertain feet, signed differences and known CA/PA. The historical WB/wide-midfield coefficients are universal historical values, not separate independently fitted models. FM2026 remains reference-only; no certification or new calibration is inferred. The synthetic receipt is retained unchanged as historical evidence; its numeric results must still match and the updated source fingerprint includes the shared JSON as a model input. Current TS RCA model source SHA-256: `1e7110b4af16618e2d1d67a39bf2e0b085c88b4c5d31236b234fc89e70fa10a8`.
- `crates/save-session/src/ability.rs` resolves a single selected player through the authoritative source and canonical draft registry, projects staged fields and exact-token prepared changes (including attributes, position familiarity and feet), and suppresses absent/redundant proposal snapshots. No full database IPC, new cache, duplicate database, dependency or second decode. The existing Editor-only boundary, revision and preview token govern the read-only command. Unknown PA/CA and unknown/incompatible build remain explicit; Realism/stale revision/stale token are rejected.
- `apps/desktop/src-tauri` exposes one narrowly allowlisted read-only command; `native-ability-contract.ts` rejects malformed or write-capable results. `NativeDraftEditor` reuses the presentation-only `AbilityBudgetView` for original/current/proposed comparison and model disclosure, with localized loading/errors and disabled Auto Match. The browser reference continues using TS during Development and other consumer migration. Native production no longer invokes the TS RCA calculation. Retire the transitional calculation only after the remaining browser/Development consumers have verified native equivalents.
- The draft workflow and existing limits are unchanged. Advisory RCA is not Recommended CA/eCA or a certified engine; no automatic CA write or PA raise, no original save write, no backup/replacement operation. No raw research evidence, game files, private saves, generated benchmark fixtures, or temporary configuration committed.

### Verification (implementation checks, not combined Release CI)

| Command | Actual result |
|---|---|
| `cargo test --locked -p managerhub-domain -p managerhub-fm-save -p managerhub-save-session` | PASS 28 tests (3 draft, 2 role, 1 RCA, 5 reader, 17 session). 462 complete RCA reports including boundary, partial, natural/explicit/wide/GK/unsupported edition/build/position cases, 735 position/attribute reference weights, and 548 source player snapshots across the 40 synthetic careers. Source and proposed native wire payloads run through the actual TS contract parser and TS oracle. Exact preview, staged fields, unknown PA, stale token/revision, Undo/Redo, Realism denial and unchanged source SHA-256 covered. |
| `cargo fmt --all -- --check`, core strict Clippy | PASS. |
| `npm run check`, `npm run lint`, `npm run format:check` | PASS 395 Vitest, 140 Node, typecheck, build, lint, formatting. Initial static assets 423.2/450 KiB raw, 130.5/150 KiB gzip-sum. Existing synthetic RCA receipt remains unchanged; a separate current model-source fingerprint is verified against this Markdown evidence. |
| Targeted Linux Chromium 131 Playwright (native shell desktop/mobile; compact RCA/manual development desktop/mobile; Player Lab Development Realism desktop) | PASS 5/5; native renderer uses mocked IPC, actual Rust JSON independently checked by differential tests. Not actual Windows/WebView2/game validation. |
| `cargo clippy --target x86_64-pc-windows-msvc --workspace --all-targets --locked -- -D warnings`; `cargo check --target x86_64-pc-windows-msvc --release --locked -p managerhub-desktop --features custom-protocol` | PASS cross-target (Rust 1.96.0/LLVM 19; GNU-host/MSVC resource warnings). No installer or Windows execution claimed. |
| `cargo build --release --locked -p managerhub-save-session --example read_benchmark` | PASS. |
| `node scripts/local-ci.mjs --profile release --list` | Existing 16 stages retained; combined CI deferred until implementation completion. |

### Rust-only resource measurements

Linux x64 Release, synthetic careers generated outside measurement. 1,000 selected-player diagnostics with no pending token and 1,000 with validated CA preview, in addition to existing reader/session/role/draft/mass benchmark actions. Payload lengths from actual Rust JSON (not WebView IPC RTT); shell user+system CPU for the whole core benchmark; RSS/HWM from /proc/self/status at end. Single observations, not controlled percentile or whole-app measurements.

| Players | Source mean µs / bytes | Preview mean µs / bytes | RSS KiB | HWM KiB | CPU s |
|---:|---:|---:|---:|---:|---:|
| 10,000 | 106.31 / 598 | 146.09 / 1,106 | 6,888 | 16,076 | 0.561 |
| 50,000 | 76.64 / 599 | 96.68 / 1,108 | 22,824 | 70,240 | 0.627 |
| 150,000 | 68.60 / 598 | 79.16 / 1,106 | 63,472 | 214,796 | 1.078 |

150k core-only RSS 61.98 MiB and HWM 209.76 MiB. These measurements include prior benchmark work and exclude WebView2, GPU, helper processes, installer, actual game and Windows startup. They do not establish whole-process-tree budget acceptance. D2 independent real-career/storage acceptance, D3 Development V1/V2/V3 and remaining domain cutover (Recruitment, tactical/optimizer, plans, persistence and more), D4 safe writer, D5 exact-build/field independent FM2013 validation and consent, D6 installed Windows release and process-tree tests remain outstanding.

## D3 — Native Player Development V1–V3 (PR #137)

Implementation continuing `d095ba2ac0466bf7b638cd480924c0f65479942c` on `feat/rust-desktop-d0-d1`; accepted main remains `8429a92e626ce3ba7711323c9955fe431d8dffab`. Affected MH-03/05/06/09/27. The existing 27 modules and seven product phases are retained. This is implementation evidence, not acceptance promotion.

- `crates/domain/src/development.rs` uses the shared ordered role-duty catalogue and score engine, plus the existing edition-aware RCA engine. Preserves the user-selected benchmark, priority = remaining gap × role demand, observed coverage, original/projected Role Fit, exact locks and manual increments, deterministic per-unit priority allocation (1–40), exact unused units and ordered changes. Allocation is a hypothetical attribute plan, not training prediction, certified CA cost or a draft/save action. Unknown inputs are not filled. Unsupported roles/editions, malformed scenarios and stale revisions are rejected; no automatic CA/PA changes.
- `crates/save-session/src/development.rs` supplies one selected player's visible working facts and bounded A/B evaluations from the same session/registry. Editor uses applied draft values (not the pending transaction); Realism uses only source public values and omits all RCA/ability payload fields. Source hash/build/UID bind the existing scenario library. No second database, unbounded cache, new dependency, raw save or writer. Source bytes remain immutable. Shared RCA summary and role-duty resolution remove duplicated native rule paths.
- Tauri manifest/ACL permits only two additional read-only commands. `native-development-contract.ts` validates revision, player/mode, canonical attributes/role, scenario constraints, rows/coverage/priority, RCA compatibility and exact allocation. Stale async results cannot replace the selected scenario or an active revision.
- Native player profile adds Profile/Development navigation, lazy mounting only the active panel (including unmounting the native draft editor while planning). Shared `PlayerDevelopmentPanel` renders a compact A/B workbench, metric strip, styled responsive position/role/duty/reference controls, seven-tier attribute values, paged eight-row exact assumptions, named scroll regions and sticky first column for horizontal overflow, explicit locks and preview, source-bound saved scenario controls and A/B report. Existing form styles extracted once into `editor-form.css`; no duplicate native workbench or gratuitous chart. Verified VI/EN and dark/light with actual browser screenshots and accessibility checks. No screenshots or raw evidence committed.
- V2 retains the established bounded (20 records per source/player) library schema, same-source visible-input revision, explicit restore/rebase and sanitized JSON/CSV adapters; report formatting consumes validated native results rather than recomputing in TS. Persisting hypotheses does not store private ability or source bytes. The current library uses existing renderer localStorage and browser download adapter in the desktop WebView; native persistent storage, cross-origin user-data migration and native file dialogs remain D3 work. Browser-only calculation remains transitional until all consumers and user-data migration have passed. No claim of Windows installed-runtime or real-career certification.

### Verification (implementation checks, not combined Release CI)

| Command | Result |
|---|---|
| `cargo test --locked -p managerhub-domain -p managerhub-fm-save -p managerhub-save-session` | PASS 31 Rust tests (3 draft, 2 role, 1 RCA, 2 development, 5 reader, 18 session). 388 full evaluation and allocation pairs (97 concrete FM2013 position/role/duty combinations × 4 vectors; role score/coverage, exact priority and allocation, partial/missing, capped, locked, edition/build and Editor/Realism). Numeric comparisons tolerance 1e-10, integer/enum/shape exact. Native wire JSON validated by TS parser and oracle; source/staged input, pending preview exclusion, stale revision, Undo, Realism and immutable source hash covered. |
| `cargo fmt --all -- --check`, core Clippy `--all-targets -- -D warnings` | PASS. |
| `npm run check`, `npm run lint`, `npm run format:check` | PASS 398 Vitest, 140 Node; typecheck, build, lint, formatting. Initial static assets 423.2/450 KiB raw, 130.5/150 KiB gzip-sum. |
| `cargo clippy --target x86_64-pc-windows-msvc --workspace --all-targets --locked -- -D warnings`; `cargo check --target x86_64-pc-windows-msvc --release --locked -p managerhub-desktop --features custom-protocol` | PASS cross-target (Rust 1.96.0/LLVM 19; existing GNU-host/MSVC resource warnings). No installed package/real Windows run claimed. |
| Targeted Linux Chromium 131 Playwright desktop/mobile native shell plus legacy editor manual scenario, stale library rebase and Player Lab Realism desktop/mobile | PASS 6/6. Native IPC mock verified A/B, allocation preview/apply, locks, saved JSON restore/export, public CSV contents, staged CA disclosure, mode isolation, dark/EN and light/VI; scoped Axe WCAG A/AA 0 violations in both themes on desktop and mobile. Reviewed actual renderer screenshots (local only). Rust-generated wire payload independently validated in differential tests. One parallel-run trace artifact collision was rerun sequentially; final cases passed. |
| `cargo build --release --locked -p managerhub-save-session --example read_benchmark` | PASS. |
| `node scripts/local-ci.mjs --profile release --list` | Existing 16 stages retained; combined Release deferred until implementation completion. |

### Rust-only resource measurements

Linux x64 Release, synthetic careers generated outside timing. 1,000 native Editor A/B evaluations and 1,000 A/B evaluations with 40-point allocation; mean core timings (not WebView latency), selected-record source and results serialized once for payload size; existing earlier reader/session/role/mass/ability benchmark retained. Single observations; RSS/HWM from /proc/self/status at end, CPU user+system for full benchmark.

| Players | A/B mean µs | Allocation mean µs | A/B bytes / allocation bytes | RSS KiB | HWM KiB | CPU s |
|---:|---:|---:|---:|---:|---:|---:|
| 10,000 | 171.85 | 126.40 | 4,392 / 5,075 | 6,996 | 16,184 | 0.713 |
| 50,000 | 125.15 | 136.84 | 4,392 / 5,075 | 22,968 | 70,368 | 0.828 |
| 150,000 | 160.64 | 132.84 | 4,392 / 5,075 | 63,620 | 215,068 | 1.387 |

Selected-player source 1,738–1,739 bytes (including Editor ability disclosure). 150k core-only RSS 62.13 MiB, HWM 210.03 MiB. No whole-process-tree measurement, WebView2/GPU/helper/startup evidence, independent career validation or writer certification. Remaining D3 recruitment, optimizer, tactical/planning, contracts/finance, matchday/training, historical/storage/report consumers; D4 safe writer, D5 certification and D6 installed release remain pending.

## D3 — Native shared optimizer and Squad Planner (PR #137)

Continuation from `c17c923e93cb81cd223a2b4cc69e0bce6aa2f140` on `feat/rust-desktop-d0-d1`; accepted main remains `8429a92e626ce3ba7711323c9955fe431d8dffab`. Primary MH-11; shared role/player infrastructure MH-06/09 and MH-27 report behavior. No phase or module removed or promoted to Complete.

- `packages/domain/src/squad-formations.json` defines the two existing formations once. `crates/domain/src/squad.rs` implements an exact deterministic bounded Hungarian assignment using the common role-fit measure, source UID ordering, familiarity, minimum observed role coverage (65%), hard slot pins and exclusions, unique-player assignments, blocker counts and position coverage. Native A/B comparison preserves the existing comparable/infeasible/different-formation rules and avoids duplicate optimization when identical plans are requested. The transitional browser optimizer is retained for pre-cutover browser workflows and as a differential oracle; it is not the native production scoring path.
- `crates/fm-save/src/game_db/person_data.rs`, `crates/save-session/src/squad.rs` and sparse draft lookup project borrowed football facts from the same decoded career. One candidate scan for A/B, compact 11-slot score rows, no expensive full player clones, extra database or retained optimizer cache. The global managed club scopes optimization; session ID/revision/mode bind query and results. Only applied public drafts affect Editor; Realism reads original facts. Neither route changes a draft or writes a save.
- Tauri manifest and ACL add exactly two read-only commands; `native-squad-contract.ts` checks revision, mode/club context, constraints, bounded candidates, coverage, slot identity, uniqueness and comparison structure. The renderer receives at most two compact XI solutions or 60 candidates per explicit search. Stale responses are ignored. No ability values are sent to these workspaces.
- `NativeSquadWorkspace` reuses the existing pitch, lineup, summary, A/B comparison, coverage and report components; `useSquadPlanActions` shares scenario mutations with browser mode. Only the active workspace/tab mounts. Native Plan A/B state survives view and mode changes and resets on session or managed-club change. Responsive pitch edges, typography (Be Vietnam Pro), dark/light and VI/EN controls, explicit candidate search, lock/exclude controls and paged exclusions were checked in Chromium screenshots. No screenshots, private career or research dumps committed.
- Native session plans are in-memory, not newly persisted to disk. Existing browser saved-plan library remains intact and available after closing the native session; native persistence/migration, native file dialogs and remaining plan-library parity are open. CSV uses the existing adapter and validated public solution, not renderer-side native score recomputation. Tactical Lab collective diagnostics, recruitment/contribution preview, rotation/availability/match-aware optimizer rules and other consumers remain subsequent D3 work. No direct writer is enabled.

### Verification (implementation checks, not combined Release CI)

| Command | Result |
|---|---|
| `cargo test --locked -p managerhub-domain -p managerhub-fm-save -p managerhub-save-session` | PASS 34 Rust tests; 798 full XI differential comparisons (219 complete, 579 infeasible), 798 A/B comparison checks, 1,320 slot-candidate comparisons, 238 decoded synthetic career/managed-club XI comparisons. Native actual wire JSON validated by TS contract; draft mode, Undo, stale revision, and immutable source hash verified. |
| `cargo fmt --all -- --check`; core Clippy all targets with warnings denied | PASS. |
| `npm run check`, `npm run lint`, `npm run format:check` | PASS 398 Vitest, 140 Node, TS typecheck/build/lint/format. Initial static assets 423.9/450 KiB raw, 130.7/150 KiB gzip-sum. |
| `cargo clippy --target x86_64-pc-windows-msvc --workspace --all-targets --locked -- -D warnings`; `cargo check --target x86_64-pc-windows-msvc --release --locked -p managerhub-desktop --features custom-protocol` | PASS cross-target (Rust 1.96.0, GNU-host/MSVC resource warnings); not a Windows package or installed runtime test. |
| Targeted Chromium desktop/mobile Playwright native squad, native session and three legacy Squad Planner cases | PASS 10/10 (native UI using mock IPC, actual Rust wire independently tested). Pin/exclude, unique XI, comparable and different-formation A/B, mode transition, public CSV, existing saved-plan lifecycle, responsive screenshots; scoped Axe WCAG A/AA checks found no violations in both themes. |
| `cargo build --release --locked -p managerhub-save-session --example read_benchmark` | PASS. |
| `node scripts/local-ci.mjs --profile release --list` | All existing 16 stages retained; aggregate Release CI deferred until implementation completion. |

### Rust-only resource measurements

Linux x64 Release core benchmark, three iterations per scenario on each synthetic player count, after shared borrowed-player projection; means in ms and actual serialized Rust JSON bytes. CPU is user + system for the full benchmark, including preceding reader/session/domain checks. RSS/HWM are from /proc/self/status at the end. Single run per size, not controlled percentile measurements or IPC roundtrip latency.

| Players | A/B mean ms / bytes | Candidate mean ms / bytes | Managed-club A/B mean ms | RSS KiB | HWM KiB | CPU s |
|---:|---:|---:|---:|---:|---:|---:|
| 10,000 | 15.19 / 7,796 | 8.03 / 6,700 | 5.87 | 13,224 | 16,280 | 0.672 |
| 50,000 | 105.46 / 7,820 | 30.24 / 6,762 | 31.19 | 56,880 | 70,344 | 1.460 |
| 150,000 | 312.44 / 7,865 | 86.81 / 6,823 | 86.33 | 102,232 | 215,072 | 3.166 |

Prior development observation at 150k before eliminating temporary attribute-map allocations: 853.90 ms A/B, 826.47 ms candidate search and 129,352 KiB RSS. Observations were not made in controlled identical-load conditions, so no formal speedup ratio claimed. Final 150k core RSS 99.84 MiB, HWM 210.03 MiB. Entire Windows process tree (Rust, WebView2, GPU and helpers), startup, installed Windows package, SQLite/storage decision and independent real-career acceptance are not established. D4 safe writer, D5 independent exact-build/field certification and consent, D6 release remain open.

## D3 — Native Tactical Lab, Role Partnerships and Advisor (PR #137)

Continuation from the locally committed optimizer tree `f6d5c9084343836c585c783ddfedf88b09f85525` (accepted main `8429a92e626ce3ba7711323c9955fe431d8dffab`). MH-07/08/09, MH-11 and MH-27. Preserve all 27 modules and seven integration phases; no acceptance promotion.

- `crates/domain/src/tactical.rs` owns the existing deterministic four shape diagnostics, five role-interaction IDs, their exact targeted adjustments and independent advisor alternative ordering. Reuses the shared formation catalogue and the same role assignments; not match-engine behavior, a tactical prediction or native game tactic editing. Incomplete XI suppresses all collective cautions and alternatives. The transitional TypeScript implementation remains solely for legacy browser operation and independent differential tests.
- One narrow `query_native_tactical` command, manifest and capability; `SelectionSession::tactical` accepts a bounded manager-authored scenario and eleven source-bound slot/player IDs (empty for infeasible XI). It validates exact unique assignments, current revision, native club scope, position eligibility and 65% visible role coverage using the existing public football projection. Applied Editor drafts participate, pending previews do not, Realism sees original public facts. No new full-record arrays, dataset, decode, cache, dependency, save mutation or private fields in the tactical payload.
- `native-tactical-contract.ts` checks the revision/mode/club envelope, exact report keys, complete/incomplete shape, slot IDs, distinct findings, bounded alternatives, canonical scenario validation and caution-delta consistency; text and player names are assembled from the existing presentation catalogue and validated XI. A revision/scenario/solution-bound debounced query rejects stale completions and can retry busy operations. Export uses the validated Rust findings rather than running diagnostics again in TS.
- Native Squad Planner lazily mounts the same Tactical Lab with possession/defending keyboard, mouse and touch controls, A/B independent geometry, assumptions, shape and role reports, advisor, explicit adjustment and one-step independent Undo. Compact scenario/history state persists across workspace/mode navigation and resets with session/managed-club or formation changes. Existing responsive dark/light VI/EN pitch and panels reused; consistent marker width prevents avoidable name clipping. No duplicate large workspace or new chart package.
- Save/Restore/Forget and CSV reuse the existing bounded tactical record schema; the native binding is a compact SHA-256 of exact save digest and selected club UID, not a serialized roster. Browser libraries remain untouched. The native WebView localStorage and download adapters are transitional; disk-native storage, migration of old browser libraries and native save/export dialogs remain pending. No game .fm writes, no native instruction/outcome claims, no remote services in the runtime.

### Verification (implementation checks, not combined Release CI)

| Command | Actual result |
|---|---|
| `cargo test --locked -p managerhub-domain -p managerhub-fm-save -p managerhub-save-session` | PASS 37 tests, including 492 exact tactical reports and 176 alternative comparisons across both formations, complete/incomplete XI, boundary/partial/default points, exact adjustment scope and ordering. 798 optimizer cases (219 complete, 579 infeasible), 1,320 slot candidate comparisons and 238 decoded-career/club XI comparisons retained. Actual Rust tactical IPC responses evaluated through TS contract and reference oracle, stale revision/duplicate/wrong-source/ineligible XI rejection, applied position draft vs pending/Realism and immutable source hash. |
| `cargo fmt --all -- --check`; strict core Clippy `--all-targets -- -D warnings` | PASS. |
| `npm run check`; `npm run lint`; `npm run format:check` | PASS 399 Vitest, 140 Node, typecheck, build and budgets, lint/JSON formatting. Initial static assets 424.3/450 KiB raw and 130.8/150 KiB gzip-sum. |
| Targeted Playwright native squad plus browser Tactical Lab/diagnostics/role regression (desktop/mobile) | PASS 12/12 using Linux Chromium 131 fallback (configured Playwright download denied). Native renderer commands are mocked and independently parity-tested with actual Rust IPC. Both themes/VI/EN, native A/B, guided adjustments, navigation/Undo, saved scenario, CSV and scoped Axe WCAG A/AA (0 violations). Actual screenshots reviewed; local only. Two intermediate test-selector failures were corrected (phase selection and ambiguous advisor label). Existing GSAP warnings about absent animation targets were observed on renderer startup; no animation system rewrite in this slice. Not installed Windows/WebView2. |
| `cargo clippy --target x86_64-pc-windows-msvc --workspace --all-targets --locked -- -D warnings`; `cargo check --target x86_64-pc-windows-msvc --release --locked -p managerhub-desktop --features custom-protocol` | PASS cross-target. Restored pinned Rust target and temporarily extracted LLVM/Clang 19.1.7 resource tools outside the repo after the missing llvm-rc failure. No linked or installed Windows application asserted. |
| `cargo build --release --locked -p managerhub-save-session --example read_benchmark` | PASS. |
| `node scripts/local-ci.mjs --profile release --list` | 16 stages unchanged; full combined Release deferred until implementation completion. |

### Rust-only resource observations

Synthetic 10k/50k/150k careers with existing benchmark. 1,000 tactical reports including complete-XI validation and independently evaluated alternatives after managed-club A/B optimization. Mean timings; serialized result size, end RSS, process HWM and shell CPU (user + system). Some fixture generation/build work overlapped; these are point observations, not a controlled percentile or entire app measurement.

| Players | Tactical mean µs | Report bytes | Club A/B mean ms | RSS KiB | HWM KiB | CPU s |
|---:|---:|---:|---:|---:|---:|---:|
| 10,000 | 50.88 | 5,603 | 4.77 | 13,376 | 16,456 | 0.704 |
| 50,000 | 57.11 | 5,603 | 42.08 | 56,968 | 70,524 | 1.999 |
| 150,000 | 51.77 | 5,603 | 98.41 | 102,288 | 215,020 | 4.420 |

150k core-only end RSS 99.89 MiB, HWM 209.98 MiB. Includes previous optimizer/reader/session operations, not WebView2/GPU, installed Windows startup, IPC round-trip or entire process-tree acceptance. D2 independent real-career/storage, D3 set pieces, recruitment, contracts/finance, opposition, matchday/training, other remaining native workbench consumers and persisted user-data migration; D4 safe writer, D5 independent exact-build/field game validation and consent and D6 installed Windows package/process-tree gates remain outstanding. The native original-file writer remains disabled.

## D3 — Native Set Piece Planning (PR #137)

Continuation from remote `23433245b51efa0a0d405885abeaa96644d4f528` (exact local tree `b9a590a784ff1d1902bb8aa0c17bd81fb268eb95`), accepted main `8429a92e626ce3ba7711323c9955fe431d8dffab`. Primary MH-10, reusing MH-06/07/11. No scope or acceptance status promotion.

- `packages/domain/src/set-piece-roles.json` is the sole specialist catalogue (nine roles, six routines, ordered weights). Both the Rust domain and transitional browser reference use it. Rust reuses the public role-fit calculation in `roles.rs`; full observed role weight coverage is mandatory (1–20 values, no imputation). Exact bounded three-role assignment maximizes filled roles, then combined 0–100 attribute-fit index with deterministic source-ID tie order. Explicit eligible preferences reserve their players; ineligible preferences stay unfilled. No goalkeeper, duplicate assignment, hidden ability, game outcome probability or match instruction claim.
- `save-session/src/squad.rs` now shares one validated XI projection with Tactical Lab. Checks include live revision, source-prefixed player ID, managed club, uniqueness, canonical slot, position suitability and minimum 65% visible lineup role coverage; specialist scoring requires 100% observed specialist demands. Read-only planning uses only applied public Editor drafts, Realism reads source. Empty XI produces no plan; partial malformed XI, unknown routine/role, out-of-XI/goalkeeper/duplicate preferences fail closed. Original file hash stays unchanged.
- One read-only Tauri command with narrow manifest/capability and strict TS response parser checks revision/mode/club/formation/routine/preferences, bounded 3 × 10 public candidates, evidence attributes/weights/ranges/order, XI identities, unique assignments and completion. Only candidate evidence plus assignment IDs cross IPC, not a roster, hidden data or extra DB. No additional decode or runtime dependency.
- The existing Set Piece Planner is shared (no second workspace). Responsive three-card specialist UI, scores and evidence rows, automatic/manual selection, reset, six routines, VI/EN and dark/light. Native queries are debounced, ignore stale results and only execute while the tab is visible. Stable candidates for the same revision/XI/routine keep controls usable while new assignment results are pending; stale assignments are suppressed. Temporary choices persist across section navigation, reset on routine/Plan A/B/formation/XI/revision changes. Browser reference remains available; no persistent set-piece library previously existed. Opponent-specific matchup data, actual placements and native routine instructions remain unimplemented and are not claimed.

### Verification (implementation, not combined Release CI)

| Command | Result |
|---|---|
| `cargo test --locked -p managerhub-domain -p managerhub-fm-save -p managerhub-save-session` | PASS 39 tests (864 exact set-piece reports including 204 incomplete, both formations, 6 routines, ties, missing facts, explicit selections; 22 decoded session differential tests including malformed XI/role/preferences, wrong club/source, stale revision, source vs pending/applied Editor changes vs Realism, immutable source, actual IPC parser). Previous optimizer/tactical and other parity retained. |
| `cargo fmt --all -- --check`; strict core Clippy all targets with warnings denied | PASS. |
| `npm run check`; `npm run lint`; `npm run format:check` | PASS 399 Vitest, 140 Node, TS typecheck/build/lint/JSON formatting and bundle budgets. Initial assets 424.3/450 KiB raw, 130.8/150 KiB gzip-sum. |
| Targeted Playwright native squad/set pieces + browser immutable-cache and club-planning regression, desktop/mobile | PASS 6/6 targeted unique cases across separate runs using Linux Chromium 131 fallback (system launcher had no binary; temporary extracted browser needed system fontconfig and single-process flags; browser context reuse failed, affected cases reran separately). Native renderer mock independently validated by actual Rust IPC/parity; manual selection, navigation, A/B reset, late routine response ignored, VI/EN and both themes; scoped Axe WCAG A/AA 0 violations. Desktop/mobile screenshots reviewed after padding/long-label polish. Fixed existing cache test missing navigation/tabs declaration and exact transfer-player locator by accessible role; no test removed. Not installed Windows/WebView2. |
| `cargo clippy --target x86_64-pc-windows-msvc --workspace --all-targets --locked -- -D warnings`; `cargo check --target x86_64-pc-windows-msvc --release --locked -p managerhub-desktop --features custom-protocol` | PASS cross-target; restored pinned Rust/toolchain and temporary LLVM 19.1.7 resource utilities outside repo. Not a linked/installed Windows application. |
| `cargo build --release --locked -p managerhub-save-session --example read_benchmark` | PASS. |
| `node scripts/local-ci.mjs --profile release --list` | All 16 stages retained; combined Release deferred. |

### Rust-only benchmark

One Linux x64 Release run per synthetic career size, extending the existing reader/session/optimizer/tactical benchmark by 1,000 set-piece plans cycling six routines, including XI validation and visible role evidence. Max bytes is largest serialized response among six routines; CPU = user + system for the entire Rust benchmark. Concurrent build/browser work means these are point observations, not controlled before/after or IPC/whole-app latency. Fixture generation excluded.

| Players | Set piece mean µs | Max response bytes | RSS KiB | HWM KiB | CPU s |
|---:|---:|---:|---:|---:|---:|
| 10,000 | 33.79 | 8,919 | 13,452 | 16,372 | 0.980 |
| 50,000 | 33.43 | 8,919 | 57,080 | 70,520 | 1.712 |
| 150,000 | 34.20 | 8,919 | 102,428 | 215,216 | 4.009 |

150k Rust-only end RSS 100.03 MiB, HWM 210.17 MiB. No WebView2/GPU, startup or whole-process-tree measurement. Independent real careers and storage (D2), recruitment/scouting and remaining native workbench consumers/storage (D3), safe writer (D4), independent exact-build certification/consent (D5) and installed Windows resource/package acceptance (D6) remain pending. Direct writer remains disabled.

## D3 — native Recruitment and Scouting (PR #137)

- MH-12 selected-player recruitment contribution, bounded shortlist, role comparison/reference and club-group/slot trial now run in Rust. Four tagged read-only requests (`shortlist`, `roles`, `contribution`, `club`) use one revisioned selection with exact source-prefixed IDs and at most 50 unique candidates. Managed-club or whole-career contribution uses the same optimizer and two-plan scan. A club trial validates the selected club UID and candidate membership, considers only the observed source group, and evaluates an outside candidate without importing another career or writing a draft. No duplicate full roster, decode or new runtime dependency.
- `crates/domain/src/recruitment.rs` and the native session adapter reuse canonical formation/role slots, role evidence, complete/incomplete XI, unique assignments, actual role-fit delta and internal/candidate depth. Applied public Editor attributes affect the shared native projection; pending preview does not, and Realism never evaluates staged values or private CA/PA. Unknown inputs and infeasible XI remain explicit. No verified fees, wages, registration, fitness, acquisition recommendation or predicted match outcome.
- One Tauri command, narrowly allowlisted; strict renderer contract validates the request echo, revision/mode, exact keys, source IDs, role evidence, solution/slot structure and comparison consistency. UI suppresses stale results and allows retry. Existing Recruitment Preview, Scouting Shortlist, role comparison and club scenario UI are reused, with ID-based native club paging/search, shared editor/Player Lab report navigation, VI/EN and responsive layout; no client-side career optimizer for a native selected save.
- Shortlist storage keeps the existing bounded schema and CSV safety, with a separate native WebView localStorage key for the exact full save SHA-256. Stores only IDs, source digest and metadata, no player attributes, private data or original binary. Existing browser records remain untouched. Native filesystem persistence, file dialogs and migration of pre-existing browser libraries are pending. No original .fm write; all 27 modules remain tracked and no acceptance state is promoted.

### Verification (implementation, not combined Release CI)

The preceding interrupted worktree was not published and was removed by the transient environment. This implementation was reconstructed from the previous implementation context on parent `75ef258`; the following are fresh checks on the reconstructed code, not reused test results.

| Command | Actual result |
|---|---|
| `cargo test --locked -p managerhub-domain -p managerhub-fm-save -p managerhub-save-session` | PASS 41 tests, including 24 decoded session differential tests. 670 decoded native scout results matched the TypeScript baseline and strict wire parser; invalid/duplicate/over-limit IDs, unknown roles/clubs, stale selection, staged attributes vs pending/Realism isolation and original-file integrity exercised. Previous optimizer, tactical, set-piece and draft parity retained. |
| `cargo fmt --all -- --check`; core Clippy `--all-targets -- -D warnings` | PASS. |
| `npm run check`; `npm run lint`; `npm run format:check` | PASS 399 Vitest, 140 Node, typecheck/build, lint and formatting. Initial static assets 424.4/450 KiB raw, 130.9/150 KiB gzip-sum. |
| Targeted Playwright native session desktop/mobile and three browser shortlist regression cases | PASS 5/5, Linux Chromium 131 extracted fallback, native renderer mock with independent actual Rust/TS parity. Includes contribution scope, shortlist save/restore/CSV, reference comparison, existing-member trial rejection, legacy outside-candidate trial and old-source disposal. Desktop/mobile screenshots reviewed. Installed Windows/WebView2 is not established. |
| `cargo clippy --target x86_64-pc-windows-msvc --workspace --all-targets --locked -- -D warnings`; `cargo check --target x86_64-pc-windows-msvc --release --locked -p managerhub-desktop --features custom-protocol` | PASS after publishing the exact reconstruction tree `521198838b8451e7132d28655ed114d89626056d`; cross-target only, not a linked/installed Windows build. |
| `cargo build --release --locked -p managerhub-save-session --example read_benchmark` | PASS. |
| `node scripts/local-ci.mjs --profile release --list` | All 16 stages retained. Combined release remains deferred. |

### Rust-only benchmark

One Linux x64 Release run for each synthetic career size. 100 repetitions of 50-player shortlist and fixed-role/reference comparisons; three repetitions each of whole-career contribution and club trial incl. depth. Mean core time in ms; RSS/HWM from /proc/self/status, CPU user+system of the entire benchmark. Concurrent validation work means these are observations, not controlled before/after, installed application or IPC latency.

| Players | Shortlist ms | Role comparison ms | Contribution all ms | Club trial ms | RSS KiB | HWM KiB | CPU s |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 10,000 | 0.373 | 0.063 | 18.643 | 10.173 | 13,508 | 16,264 | 1.292 |
| 50,000 | 0.310 | 0.099 | 161.333 | 55.221 | 59,280 | 70,660 | 2.266 |
| 150,000 | 0.221 | 0.140 | 337.048 | 185.157 | 106,428 | 215,324 | 5.683 |

150k serialized responses: shortlist 10,745 bytes, roles 31,506, contribution 7,762, club 33,700. Real-career and native storage acceptance (D2), saved lineup library/remaining D3 consumers, safe writer (D4), exact-build certification and explicit consent (D5), installed Windows/resource/package acceptance (D6) remain pending.

## D3 — native saved lineup library (PR #137)

- MH-11/27: shared Save/Restore/Forget controls now support native Plan A/B and active tab using the existing `managerhub.squad-plans.v1` record and 12,000-character bound. Compact SHA-256 binding of exact source digest + managed club UID (or all clubs) is mode independent and shared with Tactical Lab. No extraction, serialization or hashing of the full native roster. Existing browser export keys and tactical binding remain compatible. Separate native WebView key; only constraints, active plan, binding and saved time stored.
- `SelectionSession::validate_squad_plans` checks the current revision, canonical source-prefixed players, current club membership, canonical formation slots, current public declared positions, conflicting/duplicate references and instruction bounds directly against the existing index. Both plans are validated independently as one request without executing the lineup optimizer; a valid but infeasible lineup is still saveable. Applied Editor position edits are considered only in Editor; pending drafts and Realism use source. Read-only Tauri capability and exact request echo validation ensure the renderer cannot restore a partial, malformed, stale or mismatched response.
- Shared UI retains explicit save/restore/confirmed forget, mode-independent save identity and localized responsive actions. Restore discarded if the source revision or active plan changed while validation was pending; controls disabled during lineup recalculation. No silent load, deletion of legacy records, persisted roster or save writing. Native on-disk storage, migration of existing browser user data and file dialogs are still pending; this is the transitional desktop WebView adapter.

### Verification (implementation, not combined Release CI)

The preceding plan-library commit `8982d26` was not synchronized and the transient worktree was pruned. Reconstructed from implementation context on published parent `ffecff6` after owner approval to push this slice to draft PR #137. Fresh checks below are for the reconstructed source tree, not inherited claims.

| Command | Actual result |
|---|---|
| `cargo test --locked -p managerhub-domain -p managerhub-fm-save -p managerhub-save-session` | PASS 42 Rust tests including 25 decoded session differential tests; native plan validation accepts independent A/B constraints and rejects unknown source/player/slot, incompatible position, duplicate/excluded pin, oversized and cross-club/revision requests; staged positions vs Realism and immutable source. Actual Rust validation echo passed TS parser; seven malformed echoes rejected. Prior 670 scouting, optimizer/tactical/set-piece and draft checks retained. |
| `cargo fmt --all -- --check`; strict core Clippy all targets | PASS. |
| `npm run check`; `npm run lint`; `npm run format:check` | PASS 400 Vitest, 140 Node, typecheck/build/lint/format and bundle budgets. Initial static assets 424.5/450 KiB raw, 130.9/150 KiB gzip-sum. |
| Targeted native Squad Planner desktop/mobile and existing browser Plan A/B persistence | PASS 3/3 Linux Chromium 131 fallback; native save/restore both plans, active B, lock and formation, mode switch, invalid player rejection without partial update, confirmed forget and missing record; legacy reload, export, foreign source and forget retained. Screenshots reviewed. Existing scoped Axe checks for constraints, tactics and set pieces pass. |
| `cargo clippy --target x86_64-pc-windows-msvc --workspace --all-targets --locked -- -D warnings`; `cargo check --target x86_64-pc-windows-msvc --release --locked -p managerhub-desktop --features custom-protocol` | PASS on reconstructed source tree `e1e99e57e6bfb9a166837b08f660ed48f1900d7b` (release check completed after publishing). Cross-target only, not installed Windows acceptance. |
| `cargo build --release --locked -p managerhub-save-session --example read_benchmark` | PASS. Combined Release deferred; all 16 stages retained. |

### Rust-only benchmark

1,000 repeated validations of two plans with 11 pinned club members each (22 references), in the existing synthetic career benchmark. No disk/WebView/IPC roundtrip included. One observation per size; total end RSS/HWM given for the full shared benchmark. The current tests and cross-target build ran concurrently, so timings below are not controlled before/after comparisons.

| Players | Mean validation µs | Response bytes | RSS KiB | HWM KiB |
|---:|---:|---:|---:|---:|
| 10,000 | 24.68 | 779 | 13,544 | 16,352 |
| 50,000 | 28.94 | 779 | 59,956 | 70,576 |
| 150,000 | 56.92 | 779 | 106,440 | 215,284 |

After browser/build jobs ended, a second Release run on the same files yielded 14.38 / 38.49 / 14.78 µs at 10k / 50k / 150k players respectively; each response was 779 bytes. 150k end RSS 106,440 KiB, HWM 215,284 KiB. The environment is shared; measurements are point observations rather than a guaranteed latency or controlled Windows resource result.

No installed Windows or independent real-career acceptance inferred. Remaining D3 finance/contracts, club continuity, matchday/training/staff and storage work remains open. D4–D6 safety and release gates unchanged; all 27 modules remain tracked.

## D3 — native contract runway, finance and transfer what-if (PR #137)

Baseline: published draft parent `1a811e2396d413fe076818c00708127e097d1ae0`; accepted main remains `8429a92e626ce3ba7711323c9955fe431d8dffab`. MH-13/27 advance the existing selected-club planning features; MH-11 supplies the shared optimizer. MH-14 youth pipeline and club continuity/succession are the next increments, not implemented by this slice. No module/phase acceptance status changes.

- `crates/domain/src/club_planning.rs` owns strict Gregorian days, five explicit decisions (buy/sell/renew/loan/keep), GBP fees and weekly wage assumptions, signed cash movement, flat horizon cost and known/unknown budget margins. Loan-in eligibility and decision-specific bounds are enforced. Missing terms remain unknown; negative known margins take precedence over unknown margins. No revenue/registration/bonus/board/expiry forecast, automatic deal recommendation, save edit or claim about game-engine transfer behavior.
- `SelectionSession::club_planning` serves the current managed club, revision and mode from the one existing native index. Compact observed contract/finance projections and sparse registered draft overlays; Editor sees applied wage/expiry/club finance drafts; Realism always reads original facts. Runway scans only linked club membership and retains compact date/UID sort keys; response contains at most 15 rows and aggregate counts. Search scans eligible public identities, deterministic UID order, at most 24 records, 2–128 Unicode code points; no whole-roster/profile DTO over IPC. Transfer comparison uses the same current-formation optimizer for unconstrained before/after XI (one solve for keep/renew, one shared scan for purchase/departure), not Plan A/B mutation. Stale revision, no club, invalid player/decision/horizon, and out-of-range offset reject. Native original save immutable.
- Native Squad Planner's existing Club planning section lazily reuses the browser contract/transfer components with exact-request, revision-bound IPC parsing, shared bounded read retry, no background queries for hidden tabs and no display of old scenario results. Common scoped responsive styling uses existing theme tokens, compact finance grids, keyboard-focusable scroll tables and localized status/copy. Canonical Player translation moved to common VI bundle so native pages do not depend on loading Historical first. Browser planning, youth and succession remain intact until their native cutover.

### Verification (implementation, not combined Release CI)

| Command | Actual result |
|---|---|
| `cargo test --locked --workspace --exclude managerhub-desktop` | PASS 46 Rust tests (27 decoded session differential tests). 1,449 exact runway/search/transfer result comparisons against existing TypeScript model and actual native IPC parser over 41 synthetic careers, including full/basic/no finance, missing wages, loan-in, paged large squad, capped search, both formations and all five decisions with explicit/unknown amounts. Corrupt echo/public-wire leak attempts rejected. Separate staged contract/wage/finance, preview/apply, Undo, mode/revision/no-club/invalid query and immutable source checks pass. Prior 690 decoded scouting comparisons and other native domain/reader tests retained. |
| `cargo fmt --all -- --check`; strict core Clippy all targets | PASS. |
| `npm run check`; `npm run lint`; `npm run format:check` | PASS 400 Vitest + 140 Node, typecheck/build/lint/format/translation and bundle budgets. Initial static assets 424.7/450 KiB raw, 131.0/150 KiB gzip-sum. |
| Targeted Playwright native club planning, existing browser club planning (desktop/mobile), and native session/scouting regression (desktop) | PASS 5/5 Linux Chromium 131 extracted fallback, separate browser launches. Actual Rust IPC independently differential-tested; renderer uses mock native command. Runway and horizon, buy assumptions, delayed earlier response ignored, XI/finance report, VI/EN light/dark, scoped Axe WCAG A/AA zero violations. Shared read-hook regression includes native session and scouting with unchanged source/mode lifecycle. Screenshot QA found missing lazy table styling/padding, corrected with shared scoped styles; keyboard-scroll accessibility corrected; reruns passed. Existing GSAP missing-target warning unchanged. Not installed Windows/WebView2. |
| `cargo clippy --target x86_64-pc-windows-msvc --workspace --all-targets --locked -- -D warnings`; `cargo check --target x86_64-pc-windows-msvc --release --locked -p managerhub-desktop --features custom-protocol` | PASS, Windows cross-target compile and lint on Linux; no installed Windows or real-game runtime test. |
| `cargo build --release --locked -p managerhub-save-session --example read_benchmark` | PASS; three synthetic sizes below. Combined Release deferred; all 16 stages retained. |

### Rust-only resource evidence

One Linux x64 Release run per synthetic 10k/50k/150k-player career (three equally sized clubs); 20 repeats of 15-row runway, capped 24-row buy search and absent-name full eligible scan; three repeats of one buy what-if including two XI solves. Time is mean core time, not IPC/WebView end-to-end. Byte sizes are actual serialized response lengths (runway/search hit/search miss/buy). End RSS/HWM for the full shared benchmark from /proc/self/status; CPU user + system includes preceding reader/domain checks. Fixture generation excluded; validation ran concurrently, so no controlled percentile or before/after claim.

| Career players | Runway ms | Search hit ms | Search miss ms | Buy + XI ms | Response bytes (runway/hit/miss/buy) | RSS KiB | HWM KiB | CPU sec |
|---:|---:|---:|---:|---:|---|---:|---:|---:|
| 10,000 | 0.550 | 0.011 | 1.068 | 15.844 | 2,592 / 3,179 / 133 / 7,963 | 13,580 | 16,476 | 1.100 |
| 50,000 | 6.967 | 0.027 | 7.672 | 35.182 | 2,593 / 3,179 / 133 / 8,009 | 59,992 | 70,580 | 2.727 |
| 150,000 | 12.308 | 0.009 | 21.316 | 112.394 | 2,595 / 3,179 / 133 / 8,009 | 106,420 | 215,344 | 8.299 |

Remaining: youth pipeline, succession/retention and continuity, matchday/opposition/training/staff, historical and native storage/user-data/file dialogs, independent real-career verification, installed Windows full process-tree/Release acceptance, D4–D5 exact-build writer certification. Original save writer and Auto Match remain disabled.

## D3 — native youth pipeline and club continuity (PR #137)

Baseline: published draft parent `c340860f3d5a9cc8159aa582e2a4ab85d0860a26`; accepted main remains `8429a92e626ce3ba7711323c9955fe431d8dffab`. MH-14 (Youth Development), MH-23 (Dynasty/Succession) and MH-27 advance native existing functionality using MH-11's optimizer and MH-13's observed contract/wage projection. All 27 module statuses and phase acceptance remain unchanged.

- Shared Rust calendar validates Gregorian dates and completed years, including Feb 29 carried to Mar 1 when needed. Youth builds the current unconstrained formation XI and compact eligible prospect ordering in one managed-club scan; only ten rows per request receive full role/incumbent/contract evidence. Same-age ordering is now deterministic in both Rust and TS: lowercase UTF-16 lexical name, numeric native UID, then ID, rather than locale-dependent English collation (accent/case ties can reorder). Age filters and role-fit semantics otherwise retained. Missing ages counted separately; unknown attributes never invented. No growth, guaranteed playing time, CA/PA disclosure, or automated promotion/loan recommendation.
- Continuity uses selected Plan A/B, the exact career/club/revision, and explicit 1/3/5-year horizon, age ceiling, optional per-player weekly wage ceiling and role-fit goal. In one managed-club scan, current and filtered future optimizers serve the same visible working attributes. Loan-in, expiry at/before horizon, unknown expiry/age, wage constraint/unknown wage and excluded players are ineligible; only ineligible pins are released in the hypothetical future, never in the actual plan. Eleven current rows, future XI, observed wage subtotals and missing counts, and role-fit delta are compact projections. If current XI or date is unavailable, no continuity report. No future contract renewal, growth, cash, fitness or transfer predictions. Realism uses source facts; Editor uses applied supported drafts only. Preview alone never changes analysis; Undo restores it.
- Existing browser and native Club Planning now share one lazy four-tab panel rather than two nearly identical shells. Existing exact-context IPC is extended, with response bounds, role/slot/UID, issue, horizon, pin and comparison validation; hidden tabs issue no requests, stale responses are ignored. Compact grids, wrapped labels and keyboard-focusable scroll tables use shared theme tokens and existing VI/EN translations. Youth's Player Lab action opens the exact source-bound player UID in the same native session, not another decode or browser source. No additional IPC capability, package dependency, mirrored save database, new storage, draft transaction or original file writer.

### Verification (implementation, not combined Release CI)

| Command | Actual result |
|---|---|
| `cargo test --locked --workspace --exclude managerhub-desktop` | PASS 48 Rust tests (27 session differential tests). 2,685 exact Club Planning Rust/TS projections via actual strict IPC parser across 41 synthetic careers: runway 84, search 457, transfer 908, youth 504, continuity 732. Youth filter and 10-row pagination, both formations, current pins and exclusions, 1/3/5-year scenarios, partial wages and incomplete XI; forged references, invalid limits/pages and malformed/private wire fields reject. Applied wage/expiry drafts release only the appropriate future pin, Realism/preview keep source, Undo restores baseline; original hashes unchanged. Prior 690 scouting results and other tests retained. |
| `cargo fmt --all -- --check`; strict core Clippy all targets | PASS. |
| `npm run check`; `npm run lint`; `npm run format:check`; final `npm run build` | PASS 400 Vitest, 140 Node, typecheck, format/lint/build and bundle budgets. Initial 424.8/450 KiB raw, 131.0/150 KiB gzip-sum. |
| `cargo clippy --target x86_64-pc-windows-msvc --workspace --all-targets --locked -- -D warnings`; `cargo check --target x86_64-pc-windows-msvc --release --locked -p managerhub-desktop --features custom-protocol` | PASS (cross-target source/type check, not Windows installed runtime). |
| Native Club Planning desktop/mobile and existing browser Club Planning | PASS 3/3 (Linux Chromium 131 fallback; renderer mock plus actual native IPC independently checked above). Native age filter, horizon and wage constraints, direct source UID Player Lab navigation, delayed transfer and exact context, EN dark/VI light and scoped Axe checks (0 A/AA violations); original browser transfer/youth/set-piece workflow preserved. Final rerun after correcting bilingual test locator and allowing 90 seconds for concurrent jobs. Screenshots reviewed. |
| `cargo build --release --locked -p managerhub-save-session --example read_benchmark` | PASS. |

### Rust-only benchmark

One synthetic career per size, selected roster one-third of all players. Three repetitions per report on warmed shared native session; response bytes include the revision/request envelope. End RSS/HWM refer to the entire Rust benchmark, not to an individual report or an installed Windows process tree. Compilation/browser jobs shared the environment, so measurements are point observations, not controlled before/after trends.

| Career players | Youth mean ms | Youth bytes | Continuity mean ms | Continuity bytes | End RSS KiB | HWM KiB |
|---:|---:|---:|---:|---:|---:|---:|
| 10,000 | 4.726 | 3,301 | 6.174 | 9,578 | 13,640 | 16,484 |
| 50,000 | 25.776 | 3,309 | 33.629 | 9,602 | 57,868 | 70,740 |
| 150,000 | 88.866 | 3,318 | 207.748 | 9,602 | 101,840 | 215,312 |

Remaining D3: matchday manager, training/staff and remaining workbench consumers, native user-data/file-dialog/storage migration. D2 independent real careers/storage, D4 safe writer, D5 independent exact-build certification/consent, D6 installed Windows/process-tree/resource/packaging acceptance are still open. All 16 combined Release stages remain intact and deferred. Original save writer and Auto Match remain disabled.

## D3 — native Matchday Manager, leadership and opposition (PR #137)

Implementation slice based on `9a9aa7ac4af4e058ef01f0c2bf304ddddb5e9cea`. MH-16/17/20/27 advance the existing three Matchday operations using the selected MH-11 A/B lineup and one authoritative native save session. Training focus and post-match review remain browser reference consumers; the native migration of those two panels and staff briefing is still outstanding. This is not an acceptance-status promotion.

- Plan C recomputes the authoritative baseline from the active plan, then runs the same formation-constrained optimizer for one to three explicitly absent starters under preserve-slots or reorganize. Only affected pins are released; existing exclusions and unaffected pins are preserved. Reports contain the compact alternative XI, incoming/absent rows, changes, fit delta and released pins; incomplete baseline returns no report. No mutation of Plan A/B or source, and no inference of fitness, registration, tactical behavior or match outcomes.
- Leadership orders observed XI candidates by Leadership, then Teamwork and stable source player ID. Missing evidence is counted and never fabricated; distinct captain and vice recommendations are explicit, temporary UI choices, not in-game captaincy or hierarchy. Same-score browser ordering uses deterministic source-ID lexical order, not locale-dependent collation; exact ties can reorder.
- Bounded opponent search returns at most 24 other clubs ordered by numeric source UID (browser reference now has this same deterministic order rather than source iteration order). Selected opponent report uses source-only Realism even in Editor, with an observed roster count, hypothetical XI and coverage/blockers. No opponent attributes from staged Editor drafts, lineup history, real tactics or match result predictions.
- Four request variants (contingency, leadership, opponent search and opponent report) use revision/mode/managed-club-bound IPC. Native host rejects invalid IDs, requests, duplicate absences, non-starters, self-opposition, forged scope and stale revisions; TypeScript validates compact result shape, echoes and source-bound comparisons before rendering. The shared football projection/optimizer accesses the same database, without a second decode or full-roster DTO. Existing Club Planning command had been registered in the Tauri handler but omitted from the build command manifest and main capability; both Club Planning and the new Matchday read permission are now declared, with no writer capability.
- Shared responsive Matchday workspace, three native and five browser subtabs, existing VI/EN translations and theme tokens. Loading/error states are scoped, hidden panels do not issue queries, delayed replies are ignored, and local temporary Plan C state is preserved when navigating within the same active lineup context. Source/mode/plan revision changes invalidate old context. Horizontal tables remain keyboard-focusable on narrow screens; no new persistence dependency or game transaction.

### Verification (implementation, not combined Release CI)

| Command | Actual result |
|---|---|
| `cargo test --locked --workspace --exclude managerhub-desktop` | PASS 51 Rust tests (29 session differential). 1,830 exact native Matchday projections via real strict TS IPC parsing on 42 synthetic careers: 1,008 contingency, 308 leadership, 226 opponent search, 288 opponent reports. Complete/incomplete XI, both formations and absences (1–3), both strategies, ties/missing attributes, invalid scope/requests/private fields/echo, bounded search, applied drafts vs Realism, opponent source-only projection, Undo and source hash checked. Prior 3,547 Club Planning and 830 scouting comparisons retained. |
| `cargo fmt --all -- --check`; strict core Clippy all targets | PASS. |
| `npm run check`; `npm run lint`; `npm run format:check` | PASS 400 Vitest, 140 Node, typecheck, lint, format and production build/bundle budgets (initial 424.9/450 KiB raw and 131.0/150 KiB gzip-sum). |
| MSVC cross-target strict Clippy all targets and `cargo check --target x86_64-pc-windows-msvc --release --locked -p managerhub-desktop --features custom-protocol` | PASS, not installed Windows runtime. |
| Native Matchday desktop/mobile | PASS 2/2 on Linux Chromium 131 fallback (renderer mock and actual Rust wire independently tested). Three-absence cap, delayed response rejection, both strategies, distinct leadership choices, opponent coverage, Plan C retained on navigation, VI/EN dark/light. Scoped Axe 0 A/AA violations and screenshots reviewed. Corrected select test locators to accessible combobox roles without relaxing assertions. |
| Existing browser Matchday desktop/mobile | PASS 2/2. All five original tabs, retained temporary absence, opposition coverage, training, post-match CSV, club continuity and staff briefing CSV; no unsaved edits. Corrected select/coverage locators to accessible roles and scoped the dossier heading; assertions retained. |
| `cargo build --release --locked -p managerhub-save-session --example read_benchmark` | PASS. |

### Rust-only benchmark

Synthetic careers with one-third of all players in each of three clubs, warmed shared session, three repetitions per report and 100 for search. Mean milliseconds and serialized response bytes include revision/request envelope; search at or below 0.001 ms at this timer resolution. End RSS/HWM are for the entire Rust benchmark process, not additional per-report allocation, installed Windows or a process tree. Point results, not controlled before/after measurements.

| Career players | Plan C ms / bytes | Leadership ms / bytes | Opponent search ms / bytes | Opponent ms / bytes | End RSS KiB | HWM KiB |
|---:|---:|---:|---:|---:|---:|---:|
| 10,000 | 12.863 / 4,570 | 5.798 / 2,603 | 0.000 / 277 | 5.662 / 3,920 | 13,708 | 16,516 |
| 50,000 | 94.441 / 4,592 | 23.794 / 2,603 | 0.000 / 279 | 16.976 / 3,943 | 57,948 | 70,576 |
| 150,000 | 244.174 / 4,592 | 117.519 / 2,603 | 0.001 / 279 | 107.508 / 3,943 | 101,908 | 215,240 |

Remaining D3: native training focus, post-match review and staff briefing, remaining workbench consumers, native user-data/storage/file dialogs. D2 independent real-career/storage, D4 safe writer, D5 independent exact-build certification and consent, D6 installed Windows packaging/process-tree/resource acceptance remain open. All 16 combined Release stages retained and deferred. Original save writer and Auto Match remain disabled.

## D3 — native Training Focus and Post-match Review (PR #137)

Implementation slice from `3fd4c63ab6204093a634bed598bd6bcd12b9eb03`. MH-15/18/27 now consume the existing native career and MH-11/17 selected Plan A/B; all five Matchday tabs are available for native and browser sources. No acceptance promotion.

- Training recomputes the exact authoritative plan with the shared formation optimizer, then obtains public role observations for its eleven assigned players. It reuses the Rust baseline role catalogue and Player Development's weighted gap function for explicit integer reference 1–20. Team and individual reports include only demanded observed attributes, positive weighted gaps, affected/observed/missing counts and bounded native UID links; missing values remain unknown. Ranking ties use deterministic attribute-key order in both implementations. No invented fatigue, injury, condition, workload, schedule, CA/PA or improvement.
- Same revision/mode/managed-club-bound Matchday IPC now supports `training` and `review` variants. Invalid reference, forged constraint or active plan key, additional private/request fields, stale selection, and missing managed-club scope are rejected; incomplete XI returns no report. Applied supported Editor drafts alter observed training gaps, Preview alone and Realism do not, and Undo restores baseline. The frontend checks exact XI, source UID, known role/weights, positive priority calculation, ordering, team aggregates and total missing counts before displaying content.
- Post-match Review uses Rust's exact XI with current filename, edition/build, game date and managed-club name. Native reader verification is conservatively `provisional` (checksum or synthetic parity is not independent semantic certification). The request contains only plan/active key, not notes or metrics. The strict renderer parser checks every source field and intended slot/name against the already validated selection and baseline. The existing browser context builder and native context use the same manual-input validator and CSV encoder: valid Gregorian date, required opponent/at least one actual user observation, paired scores, bounded optional metrics/notes, null unknown values, formula-injection protection and path-safe names. No match events, actual XI, xG or PPDA claimed. Manual notes never cross IPC, remain session-local, are not silently persisted, and cannot carry over to another XI/plan/revision. Export remains an explicit local CSV action (existing WebView download adapter; native file-dialog/storage migration pending).
- Shared five-subtab UI retains visible context, VI/EN and dark/light themes, compact horizontally scrollable keyboard-focusable tables, a responsive notes grid and per-player accessible Player Lab navigation. No full roster DTO, second decode/database, new dependency, new permission, draft transaction or save writer.

### Verification (implementation, not combined Release CI)

| Command | Actual result |
|---|---|
| `cargo test --locked --workspace --exclude managerhub-desktop` | PASS 51 Rust tests (29 decoded session differential), 3,678 exact Matchday Rust/TS reports via actual strict IPC parser across 42 synthetic careers: 1,232 training and 616 review newly added, 1,830 prior Matchday retained. Both formations, Plan A/B, pinned/excluded/incomplete XIs, references 1/8/15/20, missing/known inputs, malformed/private fields, bad aggregates and source echoes, invalid bounds/plan keys/forged UIDs, source immutability, applied Editor vs preview/Realism/Undo. 3,547 Club Planning and 830 scouting comparisons retained. |
| `cargo fmt --all -- --check`; strict core Clippy all targets | PASS. |
| `npm run check`; `npm run lint`; `npm run format:check` | PASS 400 Vitest, 140 Node, typecheck, build/bundle, lint/format. Initial assets 424.9/450 KiB raw, 131.0/150 KiB gzip-sum. |
| Strict MSVC cross-target Clippy all targets; `cargo check --target x86_64-pc-windows-msvc --release --locked -p managerhub-desktop --features custom-protocol` | PASS source/type checks on Linux; cross-toolchain build script warned GNU compiler is unsupported for MSVC, so not an installed Windows or linker/package acceptance. |
| Native Matchday desktop/mobile and existing browser Matchday desktop/mobile | PASS 4/4 on Linux Chromium 131 fallback. Renderer mock separate from actual native wire tests. Delayed training response rejected, reference reset, team/individual rows, scoped Axe 0 A/AA violations (including training dark EN, review light VI), screenshots reviewed. CSV content/filename/11 intended players, formula escaping and provenance checked; user notes do not cross IPC and survive tab changes but not Plan A/B changes; exact native UID opens Player Lab. Re-ran both native cases after adding Plan B isolation. Existing five-tab browser behavior and training/review/staff CSV unchanged. |
| `cargo build --release --locked -p managerhub-save-session --example read_benchmark` | PASS. |

### Rust-only benchmark

Synthetic careers, selected club one-third of all players, warmed native session, three repetitions per report (training benchmark 20 and review plan A). Mean latency includes the baseline plan optimization. Serialized result bytes include revision/request envelope. End RSS/HWM include the whole benchmark process. Browser/compiler/test jobs shared the environment; these are point measurements rather than an independently controlled before/after trend or installed Windows whole-process-tree measurements.

| Career players | Training ms / bytes | Review ms / bytes | End RSS KiB | HWM KiB |
|---:|---:|---:|---:|---:|
| 10,000 | 8.915 / 8,745 | 8.767 / 856 | 13,748 | 16,484 |
| 50,000 | 47.594 / 8,745 | 50.107 / 856 | 57,992 | 70,840 |
| 150,000 | 49.491 / 8,745 | 51.671 / 857 | 101,936 | 215,440 |

Remaining D3: native Staff Advisor/briefing, remaining workbench consumers, user-data migration/native storage/file dialogs. D2 independent real-career/storage, D4 safe writer, D5 independent exact-build certification and consent, D6 installed Windows packaging/process-tree/resource acceptance remain open. All 16 combined Release stages remain intact and deferred. Original save writer and Auto Match remain disabled.

## D3 — native Staff Advisor and briefing (PR #137)

Implementation slice based on `e2b006fe94f85c7dfe8572accf9377d8d5b2b3d5`. MH-08/24/26/27 advance the four offline staff perspectives on the existing selected career and managed-club Plan A/B. All five Matchday sections and Staff Briefing are native-connected. No acceptance-status promotion.

- Native Staff Briefing recomputes the exact active formation and constraints, validates source/club membership, and observes the managed-club roster as part of the same optimizer scan. It reuses tactical shape/instruction caution rules without generating counterfactual alternatives, actual slot coverage counts, the existing youth age (21 or younger, inclusive) and visible role-fit predicate, and the shared Gregorian contract totals accumulator. Contract runway now uses this same accumulator without changing its public report schema. No second database, roster DTO, duplicate decode, AI service or new inference model.
- The twelve existing metrics retain their definitions: current cautions and assigned XI (unknown when the lineup is incomplete); zero/one scored-candidate slots; prospects, prospects with visible fit, and unknown age; expiring within 365 days (inclusive), expired, missing expiry, known weekly GBP wage sum, and missing wages. Unknown wage/expiry/age are counted explicitly rather than imputed. Missing or incomplete XI does not suppress the other three perspectives. The selected club's source full name and provisional native reader provenance are retained in CSV.
- Existing read-only `query_native_matchday` permission carries a bounded `briefing` request containing the exact Plan A/B key, plan and canonical tactical scenario. Rust rejects invalid scope, plan constraints, placements, active key and stale revisions. Applied Editor fields affect only that mode; Preview, Realism and Undo preserve/restore source evidence. Strict client validation checks exact envelope and metrics, baseline coverage, count partitions, wage bounds, date/expiry consistency and prohibits extra/private fields. Late/malformed responses cannot render or export an unrelated report.
- The native and browser surfaces share a report composer, compact four-card responsive layout, translated labels, limitations and existing path-safe formula-safe CSV. Each staff perspective links to the existing supporting Tactical Lab, Coverage or Club Planning module, rather than duplicating an engine or route. Source is read-only; no native writer, real-world prediction, external AI, new dependency or permission. CSV remains an explicit local WebView download pending the native storage/file-dialog slice.

### Verification (implementation, not combined Release CI)

| Command | Actual result |
|---|---|
| `npm run check`; `npm run lint`; `npm run format:check` | PASS 400 Vitest, 140 Node, typecheck, build/bundle, lint and format. Initial static assets 424.9/450 KiB raw, 131.0/150 KiB gzip-sum. |
| 52 Rust tests | PASS across core workspace and session differential runs (22 core tests, 30 differential). Focused staff test used a permitted known-wage draft and switched GK to unsupported SW rather than relying on position-summary fallback. Repeated the differential run serially after one concurrent run was resource-killed. |
| Decoded native differential and strict IPC parser | 4,294 exact Matchday reports across 42 synthetic careers, including 616 new briefing cases (308 plans × two tactical scenarios); 3,547 Club Planning and 830 scouting comparisons retained. Complete/incomplete and A/B, youth/missing ages and wages, applied Editor vs Preview/Realism/Undo, forged constraints/invalid scope, malformed/private data, stale revisions and immutable original checked. |
| Native Staff Briefing renderer desktop/mobile | PASS 2/2 Chromium 131 fallback. Separate from actual Rust wire tests. Four perspectives, stale/malformed result rejection and Retry, exact CSV content/filename, Coverage navigation, incomplete XI, dark EN/light VI, scoped Axe 0 A/AA violations, screenshots reviewed. |
| Native Matchday and existing browser Matchday desktop/mobile | PASS 4/4 Chromium 131 fallback, retained training/review/opposition/leadership/Plan C and Staff Briefing CSV. Browser regression was rerun in separate processes after fallback-browser context initialization timed out. |
| Strict core Clippy all targets; `cargo fmt --all -- --check` | PASS. |
| Strict MSVC cross-target Clippy all targets; `cargo check --target x86_64-pc-windows-msvc --release --locked -p managerhub-desktop --features custom-protocol` | PASS Linux cross-target source/type checks. Build script warns GNU compiler unsupported for MSVC; not Windows linker, installer or installed-runtime acceptance. |
| `cargo build --release --locked -p managerhub-save-session --example read_benchmark` | PASS. |

### Rust-only benchmark

Synthetic careers, selected club one-third of all players, warmed native session, three repetitions per report. Latency includes exact-plan optimization, youth-role observation and contract aggregation; serialized response includes revision/request envelope. End RSS/HWM include the entire benchmark process, not merely this report. Shared environment point observations, not an independent controlled before/after trend or installed Windows whole-process-tree measurements.

| Career players | Staff Briefing mean ms | Response bytes | End RSS KiB | HWM KiB |
|---:|---:|---:|---:|---:|
| 10,000 | 4.284 | 591 | 13,756 | 16,668 |
| 50,000 | 24.366 | 591 | 58,008 | 70,676 |
| 150,000 | 95.921 | 592 | 107,700 | 215,448 |

Remaining D3: native user-data migration/storage/file dialogs and remaining workbench consumers. D2 independent real-career/storage, D4 safe writer, D5 independent exact-build certification and consent, D6 installed Windows packaging/process-tree/resource acceptance remain open. All 16 combined Release stages remain intact and deferred. Original save writer and Auto Match remain disabled.

## D3 — native scoped user artifacts, part 1 (PR #137)

Implementation based on `574c0d5f7653a227e001118bae457d57febc8d50`. MH-07/11/12/27 advance the three already source-bound Native Squad/Tactical/Scouting libraries without changing the underlying football models or module acceptance. This is the first scoped storage cutover, not complete legacy migration.

- Rust owns persisted v1 squad plans (A/B constraints and active key), tactical scenarios (both formations, placements and instructions), and scouting shortlist (at most 50 source-bound player IDs). The app chooses its private local-data `artifacts-v1` directory; the renderer passes only revision, allowlisted artifact kind and bounded JSON, never filesystem path or storage key. Squad/tactical binding is the existing SHA-256 of canonical native source + managed-club UID (including all-clubs null), shortlist is exact source fingerprint across clubs, all deliberately mode-independent. No raw save bytes, player names/attributes, CA/PA, roster DTO, game draft, second database/index, third-party storage service or writer capability is introduced.
- The existing v1 JSON schemas and timestamps are preserved; Rust strictly deserializes exact fields, validates known formation/slot/coordinate/instruction values, source-bound pins/exclusions against current visible position eligibility and membership with the existing validator, shortlist IDs against the same index without running role scoring. Both read and write fail closed on invalid shape/scope/stale revision. An existing malformed or incompatible native record is not silently overwritten. Explicit confirmed Forget removes only the specific native record and never changes in-session plans or removes a legacy copy. No globally accessible file read/write permission.
- Each record is a small JSON file (12,000 bytes squad/tactical, 5,000 bytes shortlist); at most 2,048 directory entries for new records, no automatic eviction or retained roster in storage. Validated canonical bytes are written in a same-directory temporary file, flushed and persisted, read back and compared before reporting success; import uses no-clobber persistence, ordinary explicit Save replaces an existing validated record. Regular-file and directory checks reject direct symlinks/reparse points. Unix additionally syncs the directory. An orphaned temporary file is not a published record and is left alone; Windows power-loss durability, installation/restart under actual WebView2 and simultaneous-process writes are not claimed on the basis of this source-level check.
- Preserve the browser adapter and original keys. Explicit Restore first reads the native record; only if it does not exist, inspect the previous **same WebView origin** record for the exact scope, validate it with the current client schema and show a VI/EN confirmation before a no-clobber native write. Decline, malformed record, native I/O error, stale selection or conflict does not overwrite, delete or restore anything. Legacy records are never removed automatically; copying a record does not imply a different browser origin was migrated. Save and Forget use the Rust command without writing browser localStorage. The user must explicitly confirm reimport if an old browser copy remains after forgetting its native counterpart. Ordinary browser use retains the existing storage behavior.
- This avoids the earlier two-step UI validate/write race and unnecessary shortlist role calculation for persistence. The host validates membership and persists within the same revision-scoped operation, using bounded busy-retry only before an operation has started; ambiguous I/O errors are not retried. The renderer rechecks source/context before applying restored values and leaves current plans intact on malformed/late responses.

### Verification (implementation, not combined Release CI)

| Command | Actual result |
|---|---|
| `cargo test --locked --workspace --exclude managerhub-desktop -- --test-threads=3` | PASS 55 Rust tests (31 session differential). Actual new store writes/readbacks for three v1 artifacts accepted by existing TS schemas; session restart, mode/club/source isolation, exact timestamp and binding, no-clobber import, forged pins/IDs, duplicate shortlist IDs, invalid geometry/private fields, size/invalid dates, corrupted native file preservation, direct symlink rejection, orphan temp, explicit Forget and original source hash invariance. 4,294 Matchday, 3,547 Club Planning and 830 scouting comparisons retained. |
| `npm run check`; `npm run lint`; `npm run format:check` | PASS 407 Vitest (7 new adapter tests), 140 Node, typecheck, build/bundle, lint and format. Confirmed migration, conflict, decline, malformed/error without fallback, stale/oversized request and no localStorage mutation. Final copy-only change also passed typecheck/build/lint/format; initial assets 425.0/450 KiB raw, 131.1/150 KiB gzip-sum. |
| Native Squad and Native Session desktop/mobile | PASS 4/4 Chromium 131 fallback; native commands mocked in renderer separately from actual Rust store tests. Save/Restore/Forget and old record declined/accepted, legacy retained, forged pin rejected, native save does not create old browser key, both tactical formations, shortlist scope, existing CSV/export, native editor context and navigation. Scoped existing Axe A/AA checks passed in tested dark/light VI/EN panels; screenshots reviewed. |
| Existing browser shortlist, Plan A/B, Tactical Lab desktop/mobile | PASS 6/6 Chromium 131 fallback. Unchanged browser Save/Restore, per-source binding, A/B/phase and explicit Forget semantics. |
| Strict core Clippy all targets; `cargo fmt --all -- --check` | PASS. |
| Strict MSVC cross-target Clippy all targets; `cargo check --target x86_64-pc-windows-msvc --release --locked -p managerhub-desktop --features custom-protocol` | PASS Linux cross-target source/type checks. GNU compiler unsupported warning; not installed Windows, native linking/packaging or power-loss acceptance. |

No acceptance status promotion. D3 remaining storage: native Development Scenario library (explicit records/revision/rebase), preferences/settings and all applicable IndexedDB user-owned artifacts/history, versioned cross-origin export/preview/import/backup and native report/JSON file dialogs; cache rebuild only from verified original. Remaining workbench consumers and independent migration/restart/recovery/installed Windows testing stay open. D2 independent real careers/storage, D4 writer, D5 certification and informed consent, D6 actual Windows Release/install/process-tree acceptance remain pending; all 16 combined Release stages retained and deferred. Original save writer and Auto Match remain disabled.

## D3 — native Development Scenario storage (PR #137)

Implementation based on `41c6b2254e46235f8dcc950f6e57f1679bdbb96b`. MH-03/05/06/09/27 advance persisted user-authored Development V1–V3 assumptions. This is a scoped storage cutover, not an acceptance upgrade or full legacy migration.

- Reuse the native private app-local `artifacts-v1` directory and same-directory temporary-file flush/replacement/readback helper. The host derives a development-library filename from the active source fingerprint, stable player UID, edition and build; no renderer-supplied path, filename, player projection or filesystem permission. Existing v1 scope is preserved exactly, across managed clubs and mode; the visible revision includes age, canonical public attribute and position ratings and two foot ratings. CA/PA, reputation, hidden details, player names and prior baseline values are excluded from the record/binding. The selected session revision is independently checked for every operation.
- Preserve `managerhub.development-library.v1` and existing model/importance labels, record IDs, names, timestamps, locks, role/duty and absolute targets. At most twenty scenarios per source/player, 64,000 UTF-16 code units/192,000 UTF-8 bytes at the boundary, and the existing 2,048-entry directory cap with no eviction. The Rust domain reuses the canonical FM2013 role/duty vocabulary and validates structural membership, benchmark/target bounds, unique IDs and locks, no overlapping lock/override, exact fields, and current-revision visible values. Older revisions are retained structurally for review, not auto-restored. Ordinary canonical UTC timestamps use the existing native validator (years 1001–2999); incompatible/malformed legacy data fails closed, is not modified and is not silently discarded.
- The read command returns a bounded canonical library and SHA-256 compare-and-swap token for its content, distinct from the visible revision. Write checks active selection, exact player-visible revision and expected token under the host session lock before replacement; the missing-record token uses no-clobber creation. Malformed existing files and stale/conflicting writes fail closed. The renderer validates both binding and token and verifies that the canonical response contains exactly the supplied assumptions, while guarding late/unmounted actions. Busy retry occurs only before an operation begins; no ambiguous I/O retry. Simultaneous-process writes and Windows power-loss durability are not claimed.
- Shared browser workbench keeps its original localStorage keys and compare-before-write behavior. On explicit library open, native reads device storage first, and only if absent presents the exact same-WebView-origin legacy record count and a confirmation button. Native creation/import is blocked until that available legacy library is explicitly copied; declining performs no write; no old browser data is deleted or overwritten. This does not migrate another browser origin or IndexedDB. Current-revision records are validated against observed inputs, stale records are preserved for review. Existing JSON import preview/confirm, explicit restore into A/B, rename, duplicate, delete, export and rebase remain in the shared UI. Rebase reviews absolute targets and saves a distinct new record without changing the previous one or creating a game draft. Delete the final record persists an empty library, so the prior browser copy cannot be reimported silently.
- Preserve existing visual system and localized copy. The list gives scenario names more horizontal space (60% of the two-column table) and aligns buttons to the start; no workspace redesign, added domain calculation, another decode, new dependency, CA/PA automation or original-save writer. JSON/CSV file handling is still the transitional browser adapter.

### Verification (implementation, not combined Release CI)

| Command | Actual result |
|---|---|
| `cargo test --locked --workspace --exclude managerhub-desktop -- --test-threads=3` | PASS 56 Rust tests (32 session differential). New actual decoded-source storage test checks saved/reopened records, independent player scope, stale session/visible revision, compare-and-swap conflict, invalid fields/role/lock/override/name/date/count/size, preservation of corrupt record and original source hash, mode switch and applied/undone visible draft. Node oracle checks actual Rust v1 scope/revision/token, exact restore, stale blocking and separate rebase semantics against existing TypeScript. Prior 4,294 Matchday, 3,547 Club Planning and 830 scouting comparisons retained. |
| `npm run check`; `npm run lint`; `npm run format:check` | PASS 413 Vitest (6 new native storage adapter tests), 140 Node, typecheck/build/bundle/i18n/lint/format. Stale/malformed replies, absent vs corrupt records, conflict/no retry, exact binding/token and canonical write-response checks. Initial assets 426.8/450 KiB raw, 131.4/150 KiB gzip-sum. |
| Native Session renderer desktop/mobile; existing browser Development A/B, library management, stale rebase, Realism projection desktop/mobile | PASS 10 targeted Chromium 131 fallback cases (2 native mocked IPC + 8 browser baseline). Native declined/confirmed same-origin migration, preserved legacy, restore, stale rebase, rename, duplicate/delete, explicit JSON preview/import/export and reopened Editor library without auto-restore. Actual Rust boundary independently exercised above. Open-library scoped Axe 0 A/AA violations in dark/EN and light/VI, desktop and mobile screenshots reviewed. |
| Strict core Clippy all targets; `cargo fmt --all -- --check` | PASS. |
| Strict MSVC cross-target Clippy all targets; `cargo check --target x86_64-pc-windows-msvc --release --locked -p managerhub-desktop --features custom-protocol` | PASS Linux cross-target source/type checks after installing missing llvm-rc; GNU compiler unsupported warning, not native Windows linkage/installation. |

No acceptance status promotion. D3 remaining: preferences/settings, applicable IndexedDB user-owned library and historical snapshots, versioned cross-origin export/preview/import/backup, native report/JSON file dialogs, remaining workbench consumers; independent migration/restart/crash-recovery and installed Windows tests pending. D2 independent real careers/storage, D4 writer, D5 independent exact-build certification and informed consent, D6 installed Windows Release/whole-process-tree acceptance remain open. All sixteen combined Release stages retained/deferred. Original save writer and Auto Match remain disabled.

## D3 — native appearance preferences (PR #137)

Implementation based on `9f284fd3edd8815017a367627dd2a3551dc4e625`. MH-27 advances app-level appearance storage. This does not migrate decoded facts, historical records or other browser libraries.

- Rust owns a fixed private `settings-v1/preferences.json` path distinct from save-bound artifacts and sessions. The exact `managerhub.preferences.v1` record contains only `theme` (dark/light), `glass` (on/off) and `locale` (en/vi); 1 KiB read bound, strict schema/enum and unknown/duplicate-field rejection. No arbitrary path, raw save, user roster, or general filesystem permission. Reuses existing symlink/reparse checks, same-directory temporary flush/replacement/readback, no-clobber creation and directory cap.
- Host serializes preference reads/writes on a dedicated lock, independent of selection/decoder/query ownership. Writes compare the exact last observed snapshot, including absence, and return the stored typed value. No selection required; malformed disk records are preserved, not treated as missing. Compare-and-write is serialized within this host instance; independent concurrent-process and power-loss recovery are not certified.
- Before first React render, the renderer reads the native record and applies the acknowledged theme/glass/language. Existing device settings never even read the old browser preference keys. Only if native storage is absent, the same-origin browser keys are validated and presented as a preview; controls wait for explicit Copy or Keep defaults. Both choices write a fresh value without changing the legacy keys. With no valid legacy keys, defaults are in-memory until explicit preference action. No automatic startup persistence.
- User preference changes apply immediately in memory, queue native writes in order with the last acknowledged snapshot, and stop persistence after any conflict/invalid acknowledgement/I/O failure. The localized session-only notification tells the user to reopen the app to load the device state; it never retries an ambiguous write or falls back to browser persistence on desktop. Browser app retains actual browser storage and reload behavior.
- No source save writes, no new decode/index, no Auto Match, no acceptance upgrade. The inventory checkpoint in [feature preservation §9.1](26-rust-desktop-feature-preservation.md#91-data-migration-inventory) records the remaining IndexedDB stores and classifies cached decoded facts separately from user-owned records.

### Verification (synthetic/private temporary files and renderer mock, not an installed Windows runtime)

| Command | Actual result |
|---|---|
| `cargo test --locked --workspace --exclude managerhub-desktop -- --test-threads=3` | PASS 59 Rust (32 session differential + 3 native preference tests): absence, typed roundtrip, isolation from artifact directory, stale compare/swap, no-clobber creation, idempotent write, strict schema/enum/duplicate/oversized/empty records, preservation of corrupt bytes, linked record/root rejection. All earlier decoded parity tests retained. |
| `npm run check`; `npm run lint`; `npm run format:check` | PASS 413 Vitest, 140 Node, typecheck, build, lint and formatting. Initial asset budget 431.2/450 KiB raw and 132.7/150 KiB gzip-sum. |
| Native Preferences, Session, Squad, Matchday, Club Planning and Staff Briefing, desktop/mobile | PASS 28/28 Chromium 131 fallback; 18 new preference/browser cases and ten prior regression cases. Separate mocked IPC audit verifies no startup write, native precedence without reading old keys, explicit copy/defaults, failed copy, fresh first change, serialized acknowledged writes and reload, invalid/read failure, write conflict stops queue, no legacy mutation, browser reload. Scoped migration-notice Axe WCAG A/AA passes on both sizes; desktop/mobile dark/EN and post-copy light/VI screenshots inspected. |
| Strict core Clippy all targets; `cargo fmt --all -- --check` | PASS. |
| Strict MSVC cross-target Clippy all targets; `cargo check --target x86_64-pc-windows-msvc --release --locked -p managerhub-desktop --features custom-protocol` | PASS Linux cross-target source/type checks; GNU compiler unsupported warning, not Windows linking/packaging, installed runtime, or recovery acceptance. |

D3 remaining: versioned cross-origin preview/import/export/backup, user-owned IndexedDB export and inspection metadata, Realism/Editor historical snapshots, verified-original-only cache rebuild and native report/file dialogs; remaining workbench and independent migration, restart, concurrent-process, crash/power-loss recovery tests. D2 independent real-career and storage, D4 writer, D5 certification and consent, D6 installed Windows Release/whole-process-tree acceptance remain pending. All 16 combined Release stages retained/deferred.

## D3 — native Save Library inspection metadata (PR #137)

Implementation based on `aa8465f516aa9e64cbffab4149b0e208b2cf3c99`. MH-01/27 advance device-local persistence of opt-in Save Library inspections independently of the active save and mode. This is the metadata catalogue only, not player-export or historical-snapshot migration and not a new career database.

- Rust owns `library-v1/save-inspections.json` with explicit `managerhub.save-inspections.v1` schema, at most 50 records and 16 MiB serialized. Strict validation covers exact fields, timestamps, fingerprints, signature/family, file sizes, bounded archive member extents/counts, groups, warnings, and duplicate identities. The app selects the private root; IPC accepts an expected content SHA-256 token and a typed copy/save/remove operation, never a filesystem path. Host serialization and an advisory fixed-name writer lock coordinate cooperating hosts. Temporary-file replacement with readback, no-clobber creation, compare-and-swap, rejection of linked/reparse roots or records, and preservation of malformed existing records prevent silent fallback or overwrites. No original bytes, payload probes, decoded players, or new dependency are stored.
- Native-first read: only an absent device catalogue triggers a same-WebView-origin read-only IndexedDB probe, which does not create or upgrade the database. Preview lists the previous metadata names and sizes. The user explicitly copies the records or starts an empty device catalogue; the original store and other object stores are left intact. Empty catalogues are persisted to prevent reimport. New records are opt-in; deletion removes just a metadata record. A failed or conflicted read/write blocks mutation until explicit retry, and response validation checks the actual requested operation. Browser-only users retain the existing IndexedDB behavior. Other browser-store owners are still transitional and may independently upgrade their database.
- Persisted inspection metadata is historical evidence only. Restoring or copying a previously decoded record does not recreate a current decoded database or assert verification of the original `.fm`. Reopening the original is required for current verification. Native source selection and current session facts remain separate, authoritative and read-only. No new original-save write capability or Auto Match. Legacy records that cannot satisfy the strict native shape or bounds remain in the original store; no silent truncation or conversion. This slice does not access other browser origins.

### Verification (implementation, not installed Windows certification)

| Command | Actual result |
|---|---|
| `cargo test --locked --workspace --exclude managerhub-desktop -- --test-threads=3` | PASS 64 Rust (32 session differential and five new metadata tests). Bounded native catalogue roundtrip, explicit copy/empty marker, upsert/remove, conflict/no-clobber, separate writer handles, validation, size/count limits, corrupt record and linked-path rejection. Prior domain parity tests retained. |
| `npm run check`; `npm run lint`; `npm run format:check` | PASS 413 Vitest, 140 Node, typecheck/build/lint/format. Initial static assets 433.2/450 KiB raw, 133.1/150 KiB gzip-sum. |
| Native inspection and regression renderer desktop/mobile | PASS 12 new + 28 regression Chromium 131 fallback cases (mock IPC; actual Rust tested separately). Explicit legacy preview/copy/start-empty, saved metadata only, fresh absent store probe, no schema mutation by probe, removal/reload, corrupt read, conflict/retry and wrong acknowledgement rejection. Scoped migration notice Axe A/AA 0 violations on both sizes. |
| Existing browser Save Library desktop/mobile | PASS 14 targeted Chromium 131 fallback cases: AFE header/archive/error handling, opt-in persistence, incompatible metadata recovery, existing v2 database upgrade and preserved other stores. |
| Strict core Clippy all targets and `cargo fmt --all -- --check` | PASS. |
| Strict MSVC cross-target Clippy all targets; `cargo check --target x86_64-pc-windows-msvc --release --locked -p managerhub-desktop --features custom-protocol` | PASS Linux cross-target source/type checks; build-script GNU compiler unsupported warning. Not Windows linkage/installation. |

D3 remaining: player-export IndexedDB library (bounded per-roster storage rather than loading every roster), Realism/Editor historical snapshots, versioned cross-origin export/preview/import/backup, verified-original-only cache rebuild, native report/JSON file dialogs, remaining workbench consumers, and independent installed-runtime migration/concurrency/power-loss recovery. D2 independent real-career/storage, D4 safe writer, D5 independent exact-build certification and consent, D6 installed Windows Release/whole-process-tree acceptance remain open. All 16 combined Release stages retained/deferred; no acceptance-status promotion.

## D3 — native Player Export Library (PR #137)

Implementation based on `bafbd5be24677c23f6b3d8b8537da5e3b312d31e`. MH-03/07/11/27 advance explicitly saved, user-owned provisional import rosters (HTML/CSV/TSV), independently of a native career. Overview, Player Lab and Squad Planner share the native library without duplicating the active application roster or calculating a second career database.

- Rust owns the app-private `player-library-v1` directory: a versioned `managerhub.player-library.v1` catalogue (256 KiB ceiling, at most 20 items including pending copies) and individual `roster-<SHA-256 of ID>.json` payloads, each bounded to 48 MiB and 20,000 players. The renderer cannot supply paths. List/read returns only compact summaries and migration status; explicit open reads only the selected roster, verifies its content SHA-256 and derived summary, and returns exact original normalized JSON, preserving player/roster IDs, dates, attribute/property order, and the existing dataset/Plan A/B fingerprint. Rust validates the exact provisional export schema, supported attribute keys/values, nullable public facts, unique identities and metadata. No hidden fields, verified CA/PA, decoded-save projection, raw HTML/CSV or .fm bytes are stored. No new dependency or model.
- Native-first reads distinguish absent, invalid and existing state. Only absent native state probes same-WebView-origin IndexedDB using existing read-only opener without schema creation/upgrade. Preview reads bounded summaries and keys, not bulk roster payloads. On explicit copy, a no-clobber manifest records the approved summaries, then copies and validates one roster at a time. Each acknowledged copy advances the manifest and removes that ID from pending; reload resumes only pending records. The user can explicitly start empty or finish a partial copy and leave the rest in the browser. No legacy record or unrelated store is mutated. An incompatible initial summary or failed native read blocks rather than inventing a compatible copy. Incompatible payloads remain pending until retry or explicit partial finish; data outside the native envelope is retained in the browser, never silently truncated. This is not cross-origin migration.
- Catalogue operations use content CAS, separate host mutex and cooperating-process advisory lock. New payloads are flushed/replaced/read back before publishing their catalogue entries; the initial empty catalogue precedes the first payload so a missing catalogue with surviving roster files is fail-closed, not fresh use. Removal commits the catalogue before unlinking only its named roster. Subsequent authorized writes clean only unpublished managed orphan files under the same lock, never unrelated files or linked/reparse paths. Malformed existing manifest/record is not overwritten. Renderer validates exact acknowledgements, stops on conflict/ambiguous failure until explicit retry, and holds only summary state in one shared external store even when several visited views remain mounted. Only the chosen roster passes IPC; the existing shared browser export parser and football consumers retain their behavior. No original-save mutation, source verification claim, new writer or Auto Match.
- Compact shared migration notice includes a collapsed file/count preview, progress, resume/start-empty/partial-finish decisions, localized device labels and retry. Full-size and narrow bilingual screen states retain the existing light/dark design and opt-in save/delete semantics. Active roster/source replacement still goes through the existing app session gate. Browser continues actual IndexedDB CRUD and restore, including existing plan and tactical bindings.

### Verification (implementation, not installed Windows acceptance)

| Command / gate | Actual result |
|---|---|
| `cargo test --locked --workspace --exclude managerhub-desktop -- --test-threads=3` | PASS 72 Rust (32 prior session differential + seven native roster tests + one actual Rust/TS roster oracle added). Capacity, 20,000 players with all attributes, exact reopen, corruption/hidden/invalid metadata, missing manifest, advisory contention, stale CAS, restart/resume, partial finish, orphan recovery and linked records. The Node oracle uses the existing real TS export parser, all exported attribute keys, original order, actual Rust bytes and summary, and exact `squadDatasetSha256` equality. Earlier domain parity retained. |
| `npm run check`; `npm run lint`; `npm run format:check` | PASS 414 Vitest, 140 Node, typecheck/build/lint/format. Initial static assets 436.0/450 KiB raw, 133.7/150 KiB gzip-sum. |
| Native player library desktop/mobile | PASS 16 Chromium 131 fallback cases (mock IPC; actual Rust boundary tested above): preview summary-only, one record at a time, legacy keys/schema/records untouched, read-error no fallback, copy/resume/empty/partial finish, stale/wrong write acknowledgement, forged private field rejection without replacing active roster, no new schema on fresh probe, explicit save/delete/reload and shared Overview/Player Lab/Squad picker. Scoped Axe A/AA 0 violations dark EN and light VI, light VI desktop/mobile migration screenshots inspected. |
| Existing native and browser regressions | PASS 40 native desktop/mobile and 18 browser desktop/mobile Chromium 131 fallback: previous preferences/inspection/session/squad/club/matchday/staff cases; browser export library, overview resume/replacement, Plan A/B and Tactical Lab persistence and IndexedDB v1-v4 migration/other store preservation. |
| Strict core Clippy all targets; `cargo fmt --all -- --check` | PASS. |
| Strict MSVC cross-target Clippy all targets; `cargo check --target x86_64-pc-windows-msvc --release --locked -p managerhub-desktop --features custom-protocol` | PASS Linux cross-target source/type checks; build script GNU compiler unsupported warning, not Windows linkage/installer/runtime acceptance. |

Synthetic maximum-roster debug test direct process: 20,000 players × all 48 recognized attributes, save/readback/reopen and <1 KiB catalogue response; elapsed 8.412 s and max child RSS 174,988 KiB (Python `resource.getrusage`, Linux; includes fixture creation, serialization, validation and other test overhead). This is a bounded point observation, not a release-mode benchmark, full application/WebView2 process-tree memory measurement or proof of Windows resource acceptance. No separate in-memory cache or bulk loading of saved rosters is introduced.

D3 remaining: independent Realism/Editor historical snapshot record/summary pairs, mode-specific queries and atomic pair migration, versioned cross-origin export/preview/import/backup, verified-original-only cache rebuild, native report/JSON file dialogs, remaining workbench consumers and independent installed migration/restart/lock/crash recovery. D2 independent actual career/storage, D4 writer, D5 exact-build/game certification and consent, D6 installed Windows Release/process-tree acceptance remain open; all 16 combined Release stages retained/deferred. No feature acceptance status promotion.

## D3 — Historical Snapshots native storage foundation (PR #137)

Implementation starts from `9c276988a2f1e264e8c80e3408b2f3362177270f`. MH-04/27 advance the Rust storage boundary for explicitly saved offline FM2013 historical observations, separately from a career, selection, player export or live process. This slice is intentionally a storage foundation: **the existing IndexedDB browser and desktop renderer paths remain unchanged**. No newly registered IPC or automatic migration is enabled before the same-origin mode-specific consent and consumer cutover are implemented and tested.

- `managerhub-save-session::historical_library` defines a versioned private catalogue, a monotonic revision/content-token CAS, cooperating-host lock and a per-mode summary/read API. There are at most ten saved projections per mode; the compact catalogue has a 128 KiB ceiling. Records are identified by mode and content SHA-256, and opens verify the strict record, derived summary and digest. No arbitrary paths, career DB or source capture bytes are accepted by the API.
- The validator uses the existing shared FM2013 research profile (attribute keys/source names, position/native codes, edition/build, binary identity, limits). Exact schema, duplicate JSON keys, native IDs, timestamps, evidence source/verification/missing reasons, coverage consistency, status, and provisional-only provenance are checked. Realism cannot include Editor-only attributes, positions, birth date, derived calendar age, nation or CA/PA. Actual CA/PA and contract facts remain unsupported even in Editor. This is validation of address-free normalized data, not authentication of the original capture, process or save.
- Borrowed raw JSON is bounded to 192 MiB per projection, at most 10,000 players and at most 64 KiB per player and header field. Only one player is expanded at a time, and each mode has one unpublished staging slot. A pair commits only after validating both records against the same catalogue token, exact canonical metadata and ordered native identities/game date. Records are flushed/verified before the single atomic manifest replacement; failed and interrupted staging cannot expose half a pair. An Editor reimport aligned by the existing TypeScript function can add a missing projection without rewriting the stored Realism bytes. Source duplicates return the existing same-mode summary. A successful commit consumes staging slots; explicit abort and orphan reclamation are bounded to managed storage names. Missing/corrupt catalogues fail closed rather than being treated as empty. Mode-visible deletion removes both projections from the catalogue.
- Tests use the actual existing TypeScript capture parser, summary generator, and alignment function. They compare exact Rust-reopened JSON against both original projections and the TypeScript summary, check same-mode isolation even when complete valid Editor evidence is inserted into Realism, reject malformed metadata/coverage/duplicate IDs and keys, verify no partial publication, preserve the existing redacted bytes during upgrade, deduplicate, enforce capacity and reject stale CAS/corrupt records/missing manifests. A separate synthetic test exercises the 10,000-player boundary and a sub-1 KiB mode-specific summary response: exact stage/commit/reopen of 132,005,050 bytes passed in 91.47 s in an unoptimized Linux test process while workspace regression ran concurrently. This is not an installed Windows or release performance result; IPC latency and process-tree memory are still acceptance gates.
- The storage foundation does not change process memory, original saves, CA/PA decoding, verified-original cache rebuild, current career authority, or any writer privilege. Pair publication is not acceptance of installed Windows recovery or a guarantee against hostile modification of app-private local files.

Verification: the targeted pair/upgrade, invalid-record, quota/abort and maximum-projection tests pass; TypeScript typecheck, 414 Vitest, 140 Node tests, web build/bundle budget, lint, format, strict core Clippy and Rust formatting pass.

Remaining: wire the mode-specific host IPC and renderer adapter to every history open/list/compare/save/delete consumer, implement explicit/resumable same-WebView-origin migration per mode with existing Realism alignment, protect against stale mode/selection responses, check localized migration/retry/accessibility, and run actual Windows IPC/WebView2 memory, crash/restart and storage recovery acceptance. Cross-origin archives, verified-original cache rebuild, native file dialogs, D2 actual career evidence, and D4–D6 remain gated. No feature acceptance promotion.

## D3 — native Historical Snapshots and consent migration (PR #137)

Implementation starts from `0e622c86118438888d4a9c4e64b39bc871e33e52`. MH-04/27 now cut the existing History workspace over to the native storage foundation on the desktop; the web build retains actual IndexedDB behavior. This is not a new capture workflow, game process connection, career identity verification, or save writer.

- The seven typed, local-main-window IPC commands (read/control/open/stage/commit/abort/remove) run on the blocking app-store worker in an independently locked `historical-library-v1` directory chosen by Rust. The renderer cannot provide paths. List, open, saved mode switching and comparison use one mode-specific backend adapter; no desktop error falls back to legacy IndexedDB, and invalid or wrong-mode IPC replies cannot publish a UI record. Native save/delete acknowledgements are validated against the expected summaries and catalogue state. Both projections remain an atomic pair; a Realism-only source can be upgraded by reusing the existing alignment rule without writing existing redacted bytes.
- Each mode owns a separate durable initialized flag and pending summary list in the catalogue. A same-origin probe reads only the selected mode's bounded summary rows and data keys with no creation/schema upgrade or payload read. Copy/keep requires explicit consent when legacy rows exist; a fresh empty probe creates no catalogue until an explicit save/delete. During copy, verify each original record against its saved summary and planned entry, stage one projection per IPC; Editor reads its redacted sibling only after the user consents to the Editor copy, or uses existing canonical Realism. Each copy/duplicate and pending-list advance is one atomic manifest transition with CAS. A Realism sibling added from an Editor import does not implicitly initialize the Realism migration. Restart, resume, explicit finish-partial, duplicates and capacity preserve prior native and IndexedDB data. Corrupt/incompatible metadata fails closed and offers retry, not destructive desktop library clearing.
- History reuses the existing mode, provenance, source/unknown fields, comparison, pagination and delete-confirmation UX. Compact bilingual migration card previews filenames/counts, current device count, remaining copy, resume/keep and retained-original notice. It wraps long VI labels within the desktop sidebar and takes full available action width on narrow devices. Mode switching, action generations, cross-tab metadata-only notifications and summary guards prevent late/wrong-mode data display and conflicting in-flight mutations. Browser historical CRUD and clear-recovery remain on their existing path.
- The strict shared-profile validator, 10 projections/mode, 192 MiB/projection, 10,000-player ceiling and compact list remain in force. A committed stage is rechecked by exact content SHA-256 under the existing catalogue lock, avoiding a redundant full per-player validation during publication. No bulk library payload cache, extra career decode, raw wire JSON storage or original-file access. Very large normalized projection IPC serialization and full WebView2 process-tree resource usage still require installed Windows measurement; the 192 MiB limit is a storage validation ceiling, not a measured application peak.

### Verification (implementation evidence only)

| Gate | Result |
|---|---|
| `cargo test --locked --workspace --exclude managerhub-desktop -- --test-threads=3` | PASS 76 Rust tests (32 existing session differential, four historical library tests including the 10,000-player test). New migration test verifies per-mode plans, lack of consent, stale/incorrect planned entry, no half pair, duplicate consumption, restart, partial finish and exact existing Realism preservation. Additional targeted run checks an aligned Editor legacy upgrade with different declared metadata. |
| `npm run check`; `npm run lint`; `npm run format:check`; final web build | PASS 414 Vitest, 140 Node, typecheck/build/lint/format; initial assets 436.0/450 KiB raw, 133.7/150 KiB gzip-sum. |
| Historical browser and native renderer regressions | PASS 52/52 desktop/mobile Chromium 131 fallback cases: 38 actual browser cases, 14 mocked native IPC cases. Summary/key preview isolation, explicit copy and skip, resume, first explicit save, duplicate and aligned upgrade, pair staging, comparison and mode switch, paired deletion, wrong-mode payload, forged acknowledgement and native error/no fallback verified. Initial fallback single-process Chromium context failures were resolved by multiprocess configuration; local fallback config not part of product. |
| Visual/a11y | PASS final two desktop/mobile VI light migration screenshot/overflow checks, scoped Axe WCAG 2/2.1 A/AA zero violations; screenshots inspected and long desktop label wrapping corrected. Existing browser narrow/reduced-motion/accessibility tests pass. |
| `cargo fmt --all -- --check`; strict core Clippy all targets | PASS. |
| Strict MSVC cross-target Clippy and `cargo check --locked --target x86_64-pc-windows-msvc --release -p managerhub-desktop --features custom-protocol` | PASS Linux cross-target source/type checks, with GNU compiler unsupported warning from build script; not Windows link/installer/runtime acceptance. |

Remaining D3: versioned cross-origin archive export/preview/import/backup, verified-original-only native cache rebuild, native report/JSON file dialogs, remaining workbench consumers, and independent installed historical migration/restart/crash recovery with maximum-sized actual IPC and process-tree memory. D2 actual-career evidence, D4 certified writer, D5 exact-build verification and user consent, D6 installed Windows release gates remain open. No feature acceptance promotion; all combined Release stages retained.

## D3 — portable Save Library inspection metadata archive (PR #137)

Implementation starts from `b2b020d61dc961dc77218f3e79e8529b11f46707`. Implementation commit `b43111f489d82f986f68c2949024154b1556eab4`, exact verified implementation tree `2bdd1f8d153d7ff32f2424da0ab70cc47511b4de` (identical to locally tested tree). MH-01/27 advance explicit cross-origin backup and restore of **saved inspection metadata only**. This is an add-only archive, not a backup of a game career, player export, historical projection, draft or verified cache.

- The versioned compact JSON `managerhub.inspection-archive.v1` contains validated persisted inspection records and SHA-256 of the exact UTF-8 encoded record array. The browser rejects unsupported versions, noncanonical/duplicate JSON keys, invalid metadata, duplicate IDs, corrupt checksums, over 50 records and files larger than 16 MiB. The checksum detects accidental corruption, not authenticity or verification of a game source. No raw save bytes, ephemeral binary probes, private projections or arbitrary paths are included. The existing persisted-record validator, canonical projection and local hash helper are reused.
- Preview labels additions, exact duplicates and conflicts, shows counts and blocks conflicting/over-capacity/stale plans before confirmation. Import never replaces a current row: exact duplicates are no-ops, any differing same-ID record rejects the whole merge. The browser revalidates checksum before entering one IndexedDB transaction, checks the reviewed catalogue inside that transaction and uses add-only requests. The Rust store independently parses the raw record array, checks the digest, strict native schema, unique IDs and capacity, then reuses its CAS token, cooperating-host lock, atomic persistence/readback and fixed private path. Native acknowledgement must contain the complete expected catalogue; native errors do not fall back or automatically retry. The existing same-origin consent path remains separate and unchanged. Browser data, existing native records and original .fm sources remain untouched.
- Reuse Save Library, existing responsive surfaces, buttons, VI/EN translation and renderer file import/download adapter. Preview/confirm is user initiated; no automatic data transfer or network. The backup only represents the saved catalogue, not transient inspection/session state. A record restored from an archive remains previously inspected metadata, never evidence of accessible or decoded original save. Native Windows file dialog/export, installed-runtime verification, and archive transport for the other user stores are still pending. Native validation may reject a legacy browser record that does not meet the stricter existing native schema; the archive and source library remain intact. No new dependency, capability or writer.

### Verification (implementation evidence, not combined Windows Release)

| Gate | Result |
|---|---|
| `npm run check`; `npm run lint`; `npm run format:check` | PASS 418 Vitest (4 added), 140 Node (59 + 76 + 5), typecheck, production bundle and JSON format/lint. Initial assets 436.0/450 KiB raw and 133.7/150 KiB gzip-sum. |
| `cargo test --locked -p managerhub-save-session --test inspection_archive -- --nocapture`; `cargo test --locked -p managerhub-save-session inspection_library::tests --lib` | PASS 1 actual cross-language integration and 6 inspection store unit tests. Unicode/nested groups and legacy unhashed IDs, independent Node SHA-256, actual Rust native import/reopen and TypeScript re-export equality, exact duplicate/CAS/conflict/corruption/lock and no-clobber checks. |
| `npx playwright test … native-inspections.spec.ts` | PASS 26/26 targeted Chromium 131 fallback desktop/mobile (12 existing native cases and 14 archive cases; actual IndexedDB plus native mock with actual Rust independently tested). Explicit confirmation, export/reopen, duplicates, conflicts and checksum rejection without request, external tab change, stale native token, incomplete acknowledgement/retry, retained legacy records, light VI layout and scoped Axe WCAG 2/2.1 A/AA zero violations. Desktop/mobile VI-light screenshots visually inspected; no horizontal overflow. The locked Playwright Chromium 156 download was unavailable; fallback launcher was outside the repository. |
| `cargo fmt --all -- --check`; core strict Clippy all targets | PASS. |
| `cargo check --locked --target x86_64-pc-windows-msvc --release -p managerhub-desktop --features custom-protocol` | PASS Linux cross-target source/type check (GNU compiler unsupported warning; restored llvm-rc externally, no repo dependencies changed). Not native Windows link/installer/runtime acceptance. |
| Full final Rust workspace regression and strict MSVC cross-target Clippy | PASS after restoring the environment and cloning the exact remote head `fd57be3640d41b50eb80b019593a806b9b9897ef` (only Markdown differs from the verified implementation tree). `cargo test --locked --workspace --exclude managerhub-desktop -- --test-threads=3`: 78/78 Rust tests, including 32 session differential cases, the maximum-size historical projection and actual Unicode Rust/TypeScript archive oracle. `cargo clippy --locked --target x86_64-pc-windows-msvc --workspace --all-targets -- -D warnings`: exit 0, 2m12s; GNU compiler unsupported warning from build script, not a native Windows link or runtime receipt. The initial execution environment refreshed during push consent; the complete rerun replaces the previously unavailable terminal receipts. |

No acceptance promotion. D3 remaining: archive/backup for other applicable user-owned stores (including mode-isolated history), native report/JSON file dialogs, verified-original-only native cache rebuild and remaining workbench consumers. D2 independent real careers/storage, D4 writer, D5 exact-field/build certification with informed consent, D6 installed Windows Release, process-tree performance and crash/recovery remain open. All 16 combined Release stages retained/deferred per owner; original-save writes and Auto Match remain disabled.

## D3 — Portable Player Export Library archive (2026-12-02)

**Implementation commit:** `32dd073f61d3e7b8cca3c0b0bd73b068043f9ed4` (tree `28fdcaff9bcf2246445a414105cc85339317fa2c`, based on `bcf29f93c0a5b3112ec18658ce7cb1c5b67c690b`). This adds a portable, single-roster archive without new stores, dependencies, broader IPC capabilities, or original-save writes.

- The compact `managerhub.player-export-archive.v1` JSON envelope carries exactly one existing native-compatible provisional game-export record plus its SHA-256. IDs, saved/imported timestamps, file name, original attribute/property order and the existing squad dataset fingerprint are preserved. Only existing public export fields are allowed; neither hidden CA/PA nor source .fm bytes are included. The digest checks content integrity, not source authenticity.
- Limits: 48 MiB UTF-8 roster, 48 MiB + 256 bytes envelope, existing 20,000-player and 20-roster ceilings. Export opens only the selected roster; duplicate preview reads only its matching saved roster rather than the catalogue's payloads. Archive bytes are transient and never written into the original game path.
- The shared React panel is collapsed by default and provides explicit file selection, new/identical/conflicting/full preview, confirmation and retry in VI/EN. Preview does not persist or open a roster. Identical means the same summary **and** exact bytes/hash; same-summary changed attributes are a conflict. Unsupported/corrupt/oversize archives fail closed. Stale preview is refused.
- Browser uses its existing IndexedDB schema and an atomic add-only record+summary transaction comparing current bounded metadata and keys with the reviewed catalogue. Desktop reuses the existing `save_native_player_export` command with an optional digest; Rust checks that digest independently and uses the same locked, CAS/no-clobber storage transaction. Pending legacy migration remains a separate explicit operation; import cannot use the legacy branch. No storage fallback after Rust errors. Mutation acknowledgement must contain the complete expected catalogue; an ambiguous commit requires authoritative retry before another import. Existing library records and active Player Lab/Squad selection remain unchanged.
- Existing browser records outside the stricter native schema cannot be archived as v1; the existing data is retained. The UI uses the existing browser/WebView download/file-input helper. Native file dialogs and installed Windows download behavior remain to be verified, not claimed here.

### Verification (source and renderer evidence, not installed Windows acceptance)

| Command / gate | Actual result |
|---|---|
| `npm run check`; `npm run lint`; `npm run format:check` | PASS: 422 Vitest (4 added), 140 Node (59 + 76 + 5), typecheck, production build and JSON format/lint. Initial 436.0/450 KiB raw, 133.7/150 KiB gzip-sum; unchanged initial budget. No new package dependency or database version. |
| `cargo test --locked -p managerhub-save-session --test player_library` | PASS 2/2 actual Rust/TypeScript roundtrips. Real CSV parser with Unicode and all supported attribute columns, exact native reopen bytes and summary, unchanged squad SHA-256, and identical archive re-export. One new Rust unit case covers digest rejection, duplicate attributes, stale CAS, same-ID/no-clobber, and independent second record. |
| `npx playwright test … native-player-library.spec.ts --workers=2` | PASS 28/28 (16 retained migration/native cases + 12 new archive cases) on Chromium 131 fallback desktop/mobile; real IndexedDB and mocked native boundary, with actual Rust verified separately. Exact download bytes, preview before persistence, current roster unchanged, duplicate/conflict/corrupt hash refusal, cross-connection stale catalogue, wrong acknowledgement/retry and untouched browser records. Scoped Axe WCAG 2/2.1 A/AA zero violations, VI light desktop/mobile screenshots visually inspected and no horizontal overflow. Fallback browser launcher outside repository, reused because the locked Chromium 156 download was unavailable in prior validation; not a pinned-browser receipt. |
| `cargo fmt --all -- --check`; core strict Clippy all targets | PASS. |
| `cargo check --locked --target x86_64-pc-windows-msvc --release -p managerhub-desktop --features custom-protocol` | PASS Linux cross-target source/type check (2m21s); build-script GNU compiler unsupported warning. Not a Windows link, installer or runtime receipt. |
| `cargo test --locked --workspace --exclude managerhub-desktop -- --test-threads=3` | PASS 80/80 on exact implementation tree; all 32 native session differential tests and four historical storage tests (including maximum-size projection), both Rust/TypeScript roster roundtrips and all library-unit cases. |
| `cargo clippy --locked --target x86_64-pc-windows-msvc --workspace --all-targets -- -D warnings` | PASS exit 0 (2m12s), Linux cross-target check; same GNU build-script warning, no native Windows acceptance. |
| `npx playwright test … native-inspections.spec.ts --workers=2` | PASS 26/26 retained Save Library native/portable archive cases on the same Chromium fallback, confirming the shared hashing helper does not regress previous import/export, migration and failure recovery. |

No acceptance promotion. D3 remaining: mode-isolated historical snapshot archive/backup and remaining applicable user-owned stores, native report/JSON file dialogs, verified-original-only native cache rebuild and outstanding workbench consumers. D2 independent real careers/storage, D4 writer, D5 exact-field/build certification and informed consent, D6 installed Windows Release and process-tree RAM/crash-recovery evidence remain open. The per-roster/storage bounds and bundle budget are not a 4 GB process-tree memory certification. All 27 modules and all 16 combined Release stages remain retained/deferred per owner; original-save writes and Auto Match remain disabled.

## D3 — Mode-isolated Historical Snapshot Library archives (2026-12-02)

**Implementation commits:** `570fc5f697571a6f2a0f46f994d4d30f9c883b80` and strict-Clippy remediation `5586030d3fd80db96319ce4c4745b34f6c178ea4` (final code tree `62104bae6c5ed8af0c6b9a5c17a6fd61bb181501`, based on `e080267e690544529d4399c2359a336d8aee5a5e`).

- Portable `managerhub.historical-projection-archive.v1` compact JSON carries **one** existing validated projection, mode and exact SHA-256. Editor exports also bind the SHA-256 of their separately stored Realism companion. File limits: 192 MiB UTF-8 projection and 192 MiB + 256 bytes envelope; existing 10 snapshots per mode and 10,000-player profile ceiling remain unchanged. No raw capture wire, binary save, game-process access or new storage schema. Hashes bind content integrity, not the authenticity of the underlying observations.
- Restore Realism first, then Editor using its own archive, in the corresponding UI mode. A Realism restore reads only Realism stores; the bounded header rejects a declared Editor archive before reading its payload. Strict existing record validation rejects hidden fields in a Realism payload even if its envelope claims Realism. An Editor archive is private, with explicit warning that it contains exact observed ratings; no Editor record is opened from Realism.
- Historical capture worker handles archive-file validation with a 90-second ceiling, terminates after each request and receives abort on panel disposal. Preview transfers summary, compact pair identity and digest only; the selected file is retained, not its expanded record. Confirmation rereads the same file and verifies the preview binding; native stage/commit uses existing commands and a small optional archive binding inside a typed, deny-unknown-fields commit DTO. The bundled renderer and host use this same request envelope for ordinary saves, migration and archive restore. No permission additions or new dependencies. Export reads one selected projection, with companion digest calculated before opening Editor; no full pair is concatenated into one archive. Browser import verifies the selected payload and the existing redacted companion and compares exact companion bytes again under the same transaction; Rust independently validates staged payload, catalogue token, same source/identity and companion digest. Both paths are add-only, do not align to other IDs, modify a companion, open a newly restored record, or fall back to browser after a native failure.
- Compact VI/EN backup panel presents new, identical, conflicting, full and companion-required states. Exact duplicates are no-ops; ID or source collisions are refused. Missing/corrupt companion, mismatched acknowledgement or stale catalogue requires review/retry rather than silent write. Previous legacy data, active snapshot, and other libraries remain unchanged. Editor/Realism archive pairs are intentionally two files and ordered restores, not a bulk atomic all-library backup. Use existing browser/WebView download UX; native report/JSON file dialogs remain pending.

### Verification (implementation evidence, not combined Windows Release)

| Command / gate | Actual result |
|---|---|
| `npm run check`; `npm run lint`; `npm run format:check` | PASS 426 Vitest (4 added), 140 Node (59 + 76 + 5), typecheck, build and JSON format/lint. Initial 436.0/450 KiB raw, 133.7/150 KiB gzip-sum, unchanged. No new dependency. |
| `cargo test --locked --workspace --exclude managerhub-desktop -- --test-threads=3` | PASS 81/81 Rust on both the initial implementation and final commit-DTO code tree; 32 native session differential cases and five historical library cases. Actual parser-generated Editor and Realism fixture archives match independent Node SHA-256, Rust staged restore/reopen and TypeScript exact-byte re-export. New archive test covers missing companion, wrong mode/digest, stale CAS, same source/ID, conflicting metadata and unchanged old records. Existing maximum-projection case now restores 10,000 players with bounded staged archive transaction and compact catalogue. The strict DTO additionally rejects unknown fields or combining archive and legacy/paired-stage authorization. |
| `npx playwright test … native-historical-library.spec.ts historical-snapshots.spec.ts --workers=4` | PASS 62/62 after the worker change (24 native/portable library cases including 10 new archive cases; 38 original capture/UX cases); after the commit DTO remediation reran all 24/24 native/portable cases against the new request envelope. The DTO does not change the ordinary browser capture route. Actual browser IndexedDB plus mocked native boundary, actual Rust independently tested. Mode/header refusal, companion-required, explicit confirmation, same-source conflict, external change, mismatched acknowledgement/retry, exact download, existing record retained, old capture worker unaffected. Scoped VI-light archive Axe WCAG 2/2.1 A/AA zero violations and no horizontal overflow, desktop/mobile screenshots inspected. Chromium 131 fallback external to repo (locked Chromium download unavailable in prior validation); not a pinned-browser receipt. |
| `cargo fmt --all -- --check`; core strict Clippy all targets | PASS. |
| Strict MSVC cross-target Clippy and `cargo check --locked --target x86_64-pc-windows-msvc --release -p managerhub-desktop --features custom-protocol` | PASS final code tree, 3.77s and 6.96s respectively. Initial Clippy flagged the expanded eight-argument host command; the typed commit request removed the violation without suppressing the lint or adding dependencies. Linux cross-target checks only; GNU compiler unsupported warning from build script, no Windows link, installer or runtime acceptance. |
| `npx playwright test … native-player-library.spec.ts native-inspections.spec.ts --workers=4` | PASS 54/54 existing Player Export and Save Library migration/archive cases on the same fallback browser, including exact download, explicit restore, stale catalogue and acknowledgement recovery. Shared Blob download helper remains compatible with existing string callers. Total unique scoped renderer cases: 116/116. |

No acceptance promotion. D3 remaining: native report/JSON file dialogs, backup for remaining applicable user-owned stores, verified-original-only native cache rebuild and outstanding workbench consumers. D2 independent real careers/storage, D4 certified writer, D5 exact-field/build certification and informed consent, and D6 installed Windows Release and process-tree RAM/crash/recovery are still open. The worker and single-projection bound reduce avoidable allocations; restoring/parsing the bounded projection still consumes memory and the present evidence does not certify peak process-tree RAM below 4 GB. All 27 modules and 16 combined Release stages remain retained/deferred per owner. Original-save writes and Auto Match stay disabled.
