# Rust desktop migration — D0/D1 implementation and D2 reader progression

**Date:** 2026-11-30  
**Accepted source baseline:** `main@8429a92e626ce3ba7711323c9955fe431d8dffab`, merge PR #136.  
**Candidate branch:** `feat/rust-desktop-d0-d1`. Candidate commit/tree identity is recorded on the pull request; this file describes the tested content, not a Windows release receipt.

## Gate status

| Gate | Implementation evidence | Acceptance status |
|---|---|---|
| D0 | Exact accepted source, scope/test inventory, Linux baseline, pinned toolchain | Partial: Windows baseline and browser execution blocked |
| D1 | Single-window Tauri 2 host, existing React renderer, native picker/menu, local assets, read-only metadata IPC, installer config | Implementation candidate; Windows cross-target compile passed, Windows installer and UI smoke not run |
| D2 | Rust AFE v4 reader, structural traversal of 51 game_db tables, session-owned repository of seven entity types, bounded identity pages and public entity detail IPC | Partial: synthetic identity/person/organization-field differential passed; language DB, remaining person/name fields, authoritative storage, filters and module cutover pending |
| D3–D6 | Existing React and TS product retained | Pending; no native writer, independent certification, or production release |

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
