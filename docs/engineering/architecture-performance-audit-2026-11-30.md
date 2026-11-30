# ManagerHub — Tech Lead Architecture & Performance Audit

> **Historical evidence snapshot:** This audit predates the owner-approved Rust-first decision. Its findings/benchmarks remain baseline evidence, not current Rust measurements. The [Desktop ADR](../implementation/25-rust-desktop-architecture-adr.md) and [migration contract](../implementation/26-rust-desktop-feature-preservation.md) supersede architecture and workflow recommendations where they differ; the performance/safety findings remain open until verified remediation.

**Date:** 2026-11-30 | **Scope:** full repository architecture and resource lifecycle; read-only review

**Reviewed source:** [`main @ 301a7aab8fa5d4bf2ebd81ea368df3eafc47afd1`](https://github.com/vitoo16/ManagerHub/commit/301a7aab8fa5d4bf2ebd81ea368df3eafc47afd1), merge PR #134.

**Decision:** **NO-GO for further feature expansion until critical resource-lifecycle remediation and runtime benchmark gates are passed.** This is not a claim that the application currently consumes 4 GB.

**Constraints:** one .fm import → one decode → shared canonical database → all 27 modules → safe certified Save As .fm. Preserve Editor/Realism isolation, full functionality, VI/EN, Be Vietnam Pro and seven attribute color tiers. No forced CSV, no gameplay-data invention, no arbitrary truncation, no weakened tests, no production research artifacts, no unrelated rewrite.

## 1. Executive assessment

The application has an appropriate modular-monolith foundation: npm workspaces, React/Vite/TypeScript, pure domain functions, shared UI, browser storage, web workers, edition-specific FM2013 adapter, immutable source and draft overlays. Keep that foundation. Its architecture currently optimizes **work avoidance and navigation speed**, but does not enforce bounded ownership/retention of datasets. A fast route switch is not acceptable if it retains every save and every workspace indefinitely.

The most serious technical debt is operational, not a demand to adopt a different framework: full-database residency grows with imports, structured-clone IPC duplicates a large graph, per-workspace projections and indexes are replicated, background-hidden component trees remain mounted, main-thread expensive work is unbounded by realistic latency/memory budgets, and undo stores complete accumulated sparse overlays rather than reversible deltas. Binary size limits do not bound inflated or decoded heap, and bundle/functional CI does not constitute performance certification.

### Existing controls worth preserving

- Single active session and all tab consumers use the same decoded save; normal tab navigation does not invoke the native decoder.
- Browser worker cancellation and 90 s decode timeout; immutable original .fm, schema + source fingerprint and exact-EOF constraints.
- Parser/linker uses Maps, bounded file/member/directory checks, selective array reuse when no edits; no need to rewrite tested binary semantics.
- Player-list virtualization, paginated Explorer, caps on record tabs (12) and search results (24), 50-player shortlist, lazy route/report modules, separate Plan A/B memoization.
- WeakMap roster-identity caches instead of a global permanent string-key cache; small package graph and no second optimizer.
- IndexedDB summaries separate from records, explicitly opt-in persistence; raw .fm not persisted. Production experimental writer remains disabled.
- Production Vite bundle gate, fonts with `font-display: swap`, translated i18n resources, reduced-motion and GSAP cleanup.

## 2. Current architecture and source audit

```mermaid
flowchart LR
  F[File] --> W[Decode Worker: inspect/hash/decrypt/inflate/parse]
  W -->|Full structured clone| A[App.tsx]
  A --> C[All opened decoded DBs + File handles]
  A --> S[Active session/base DB]
  S --> O[Draft overlay/history]
  O --> D[Working database]
  D --> P[Player Lab projection + search indexes]
  D --> Q[Squad projection + optimizer]
  D --> E[Explorer + Editor]
  D --> H[Other workspaces]
  C --> I[Opt-in IndexedDB monolithic records]
  A --> V[Visited workspaces remain mounted]
```

Findings below are directly observed at the fixed commit, with risk separated from measured impact.

| ID | Severity | Evidence and impact | Required remediation |
|---|---|---|---|
| PERF-01 | P0 | [App.tsx:161–162,307–337,370–374,722–753](https://github.com/vitoo16/ManagerHub/blob/301a7aab8fa5d4bf2ebd81ea368df3eafc47afd1/apps/web/src/App.tsx#L307-L337): `decodedSaves` retains every opened full object graph and `rawSaveFiles` retains File references; no count/byte bound on in-memory saves. Switching active source or clearing it by CSV import does not clear these maps. File handles are not necessarily full in-memory copies. This is predictable retention, not proof of GC leak. | One active full data store. Inactive sessions hold summaries/source handles and bounded optional cache, not complete graphs. Preserve imported-save switch UX via temporary IndexedDB backing/chunks or explicit budgeted reactivation. No re-decode on tab switch; no silently discard unsaved draft. Out-of-budget handling must be explicit. |
| PERF-02 | P0 | [save-decode.worker.ts:33–65](https://github.com/vitoo16/ManagerHub/blob/301a7aab8fa5d4bf2ebd81ea368df3eafc47afd1/apps/web/src/workers/save-decode.worker.ts#L33-L65), [decode-save-in-worker.ts:82–153](https://github.com/vitoo16/ManagerHub/blob/301a7aab8fa5d4bf2ebd81ea368df3eafc47afd1/apps/web/src/decode-save-in-worker.ts#L82-L153): full DB graph posted without transferable payload; structured clone duplicates graph transiently across worker/main; full validation on UI thread precedes termination. | Long-lived session-data worker as owner OR demonstrated more efficient transferable/compact representation. Send typed pages, IDs, query results and change deltas only. Validate at trust boundaries (do not remove validation). Terminate previous session/worker deterministically; validate cancellation and revision fencing. |
| PERF-03 | P0 | [App.tsx:199–241](https://github.com/vitoo16/ManagerHub/blob/301a7aab8fa5d4bf2ebd81ea368df3eafc47afd1/apps/web/src/App.tsx#L199-L241), [projection.ts:135–226](https://github.com/vitoo16/ManagerHub/blob/301a7aab8fa5d4bf2ebd81ea368df3eafc47afd1/packages/domain/src/fm2013-offline/projection.ts#L135-L226): root eagerly derives both PlayerDataset views even when tabs unvisited; they can both cover whole database. Each projection allocates row objects + copies positions; attributes remain shared (not a full deep copy). Any overlay revision rebuilds whole working array where edits exist; both views depend on active DB and draft, even if only staff/stadium changed. | Query-based, visibility-aware projections lazily scoped to active consumer; incremental invalidation by entity/field, saveId, revision, mode, filters. Stable row identity and bounded page cache. One canonical UID/club index. Keep separate user club filters, not duplicate authority. |
| PERF-04 | P0 | [App.tsx:842–963](https://github.com/vitoo16/ManagerHub/blob/301a7aab8fa5d4bf2ebd81ea368df3eafc47afd1/apps/web/src/App.tsx#L842-L963), [SquadWorkspace.tsx:165–178](https://github.com/vitoo16/ManagerHub/blob/301a7aab8fa5d4bf2ebd81ea368df3eafc47afd1/apps/web/src/SquadWorkspace.tsx#L165-L178), `useVisitedTabs.ts`, Matchday, Club Planning, Shortlist: lazy loading defers first mount only; visited panes stay mounted via hidden prop. Their state, indexes, derived values and effects survive and may update while invisible. | Active-only mount for expensive panes; preserve compact serialized UI state (IDs, filters, scroll, scenario inputs, drafts), not full component trees. No background compute for inactive panes. Keep accessible navigation and UX continuity; prove cleanup. |
| PERF-05 | P0 | [afe-container.ts:75–118,180–190,550–578](https://github.com/vitoo16/ManagerHub/blob/301a7aab8fa5d4bf2ebd81ea368df3eafc47afd1/packages/domain/src/fm2013-offline/afe-container.ts#L75-L118), [index.ts:40–50,85–129](https://github.com/vitoo16/ManagerHub/blob/301a7aab8fa5d4bf2ebd81ea368df3eafc47afd1/packages/domain/src/fm2013-offline/index.ts#L85-L129): whole-file SHA-256, duplicate inspect hash for files ≤64 MiB; ciphertext slice, decrypt output, copy and Blob, inflate chunks plus final buffer. Three members extracted concurrently. 256 MiB file and 200 MiB/member limits, 2M records/table parser and 500k entities/collection validator do not bound total heap or combined member allocations. Parser raw rows/maps coexist with canonical records during linking. | Pipeline memory preflight by directory totals/counts, one hash defined once (verified identity), sequential sizable members, preallocate exact bounded output or chunk/spool with checks, avoid unnecessary copies. Maintain validated offsets/EOF/HMAC. Add aggregate byte/record/expansion and active-job budgets before large allocations. Defer streaming AES/IPC redesign unless tests prove correctness. |
| PERF-06 | P1 | [editor-transactions.ts:465–521,565–617,624–746,749–758](https://github.com/vitoo16/ManagerHub/blob/301a7aab8fa5d4bf2ebd81ea368df3eafc47afd1/packages/domain/src/fm2013-offline/editor-transactions.ts#L565-L617): each commit builds four full maps then normalizes complete cumulative overlay and JSON serializes it twice for equality; past/future store full overlay versions (100-entry cap is not byte bound). Diff rebuilds full maps too. One edit to one row is not O(1). | Build one authoritative index per source revision; validate changed UIDs only with retained whole-overlay invariant, reversible field delta journal with byte budget / checkpoints; user-visible handling if undo limit reached (never silently lose draft). Run mass edit planning/diff in worker; paged preview. |
| PERF-07 | P1 | [SaveDatabaseExplorer.tsx:116–237](https://github.com/vitoo16/ManagerHub/blob/301a7aab8fa5d4bf2ebd81ea368df3eafc47afd1/apps/web/src/features/save-library/SaveDatabaseExplorer.tsx#L116-L150), [PlayerWorkspace.tsx:71–94](https://github.com/vitoo16/ManagerHub/blob/301a7aab8fa5d4bf2ebd81ea368df3eafc47afd1/apps/web/src/PlayerWorkspace.tsx#L71-L94), [editor-records.ts:52–88](https://github.com/vitoo16/ManagerHub/blob/301a7aab8fa5d4bf2ebd81ea368df3eafc47afd1/apps/web/src/features/save-session/editor-records.ts#L52-L88): pagination bounds DOM but still filters/sorts entire matching data in UI, normalizes duplicate search indexes, uses linear UID lookups. Repeated full club lists mounted as native option elements across toolbar/workspaces. `useDeferredValue` defers render work but does not offload computation. | Indexed query/page API and shared normalized search per dataset; UID lookup O(1), club UID → compact roster IDs; filtered/sorted page results and search-driven club picker with accessible keyboard navigation. Provide full result semantics, not arbitrary candidate cutoff. |
| PERF-08 | P1 | [useSquadPlannerModel.ts:19–34](https://github.com/vitoo16/ManagerHub/blob/301a7aab8fa5d4bf2ebd81ea368df3eafc47afd1/apps/web/src/features/squad-planner/hooks/useSquadPlannerModel.ts#L19-L34), [squad-optimizer.ts:279–355](https://github.com/vitoo16/ManagerHub/blob/301a7aab8fa5d4bf2ebd81ea368df3eafc47afd1/packages/domain/src/squad-optimizer.ts#L279-L355), [PinEditor.tsx:23–32](https://github.com/vitoo16/ManagerHub/blob/301a7aab8fa5d4bf2ebd81ea368df3eafc47afd1/apps/web/src/features/squad-planner/components/PinEditor.tsx#L23-L32): optimizer can process all players on UI thread; allocates per-slot x roster objects and cost matrices; Plan A/B computed independently but eagerly. Pin search calls candidate selection for all slots and sorts all matching items before slicing 50. Hidden planners continue computations after relevant changes. | Use existing domain algorithm in worker, cancel stale query, lazy requested plan, reuse role scores/positional indexes; numeric typed buffers where beneficial; exact top-k for candidate display only, no optimizer heuristic truncation without equivalence proof. Preserve pins and constraints, Plan A/B independent behavior. |
| PERF-09 | P1 | [storage/save-databases.ts:99–157](https://github.com/vitoo16/ManagerHub/blob/301a7aab8fa5d4bf2ebd81ea368df3eafc47afd1/packages/storage/src/save-databases.ts#L99-L157): each saved record contains whole DB, reads full object, validates, then App validates restored DB again. Eight-save disk limit is count-only, not byte quota. Monolithic serialization and reads can stall and duplicate memory. | Worker-side repository/storage adapter with atomic per-session schema/version manifest and chunked entity stores, migrations, quota estimate & explicit user consent for persistent cache. No auto-delete valuable saves; evict only ephemeral derived cache. Validate each chunk and source consistency. Preserve historic v1 records until migrated/recoverable. |
| PERF-10 | P1 | [App.tsx:484–519,527–572](https://github.com/vitoo16/ManagerHub/blob/301a7aab8fa5d4bf2ebd81ea368df3eafc47afd1/apps/web/src/App.tsx#L527-L572), [writer.ts:451–474,531–579](https://github.com/vitoo16/ManagerHub/blob/301a7aab8fa5d4bf2ebd81ea368df3eafc47afd1/packages/domain/src/fm2013-offline/writer.ts#L451-L474): lang_db decode on UI async path, dev-only authorization/save copy runs on main and retains input/game_db/patched output, repeated parse, full expected/verified object comparisons. Safety reparse is required; do not confuse with avoidable duplicate tab decode. | Separate bounded/cancellable writer worker/job, stage input/output and verification with short-lived buffers, keep immutable source checks, independent reparse and real-game load verification. Never enable experimental writer in production merely for performance. |
| PERF-11 | P1 | [App.tsx](https://github.com/vitoo16/ManagerHub/blob/301a7aab8fa5d4bf2ebd81ea368df3eafc47afd1/apps/web/src/App.tsx) 988 lines, root mixes navigation, theme, editor transaction orchestration, decoder, storage switch, derived data, experimental writer, modal and session state. Root state changes have wide render fan-out. Parser 2471 lines is a verified binary adapter; length alone is not a justification for splitting. | Extract session lifecycle/data ownership, use typed service/worker boundary, lightweight selector subscriptions by feature, separate view state from source and IO. No new frameworks solely to split files, no generic layers or duplicate hooks. Keep parser boundaries tied to format tables and test contracts. |
| PERF-12 | P0 | [ci/local-pipeline.json](https://github.com/vitoo16/ManagerHub/blob/301a7aab8fa5d4bf2ebd81ea368df3eafc47afd1/ci/local-pipeline.json) has typecheck, tests, build budgets, Playwright, native/staging; no runtime RAM/CPU/long-task/stress gate. The so-called large-list E2E uses 511 CSV records ([shell.spec.ts:1096–1117](https://github.com/vitoo16/ManagerHub/blob/301a7aab8fa5d4bf2ebd81ea368df3eafc47afd1/tests/e2e/shell.spec.ts#L1096-L1117)), not full .fm at scale. | Add dedicated production-build resource regression profile and require results in Release. Baselines on fixed hardware/browser, repeated measurements, actual process RAM plus JS/external allocation, DOM, worker counts, CPU/GPU and long tasks. Never use a bundle pass to replace runtime evidence. |
| PERF-13 | P2 | [WorkspaceAnimator.tsx](https://github.com/vitoo16/ManagerHub/blob/301a7aab8fa5d4bf2ebd81ea368df3eafc47afd1/apps/web/src/WorkspaceAnimator.tsx) and [styles.css:125](https://github.com/vitoo16/ManagerHub/blob/301a7aab8fa5d4bf2ebd81ea368df3eafc47afd1/packages/ui/src/styles.css#L125): GSAP transform animation and backdrop blur can add GPU/compositing costs. Existing reduced-motion and glass-off control are good. 69 KiB lazy animator chunk is still mounted immediately in main. | Profile GPU/CPU and startup without glass/animation, disable motion on inactive trees, keep style and accessibility settings. Only change GSAP/backdrop if measured impact warrants it. No mass memoization or dependency replacement. |

## 3. Reproduced evidence

Environment: Linux scratch, Node v24.22.3; no working Chromium executable present. `npm ci --ignore-scripts --no-audit --no-fund` succeeded; `npm run build` succeeded. Initial static JS+CSS 445.3/450 KiB raw (98.96%), 138.3/150 KiB gzip-sum, 6 fonts 234.4/256 KiB; all per-JS chunks pass. This is not process RAM. A browser download attempt via `npx playwright install chromium` failed with HTTP 403; the /usr/bin/chromium wrapper points at missing binary. No real Windows browser or FM2013 corpus available locally. Do not invent browser data. Windows Release check not run.

### 3.1 Synthetic domain microbenchmark (single run per size)

Node instrumentation used performance.now(), explicit GC before memory samples, and process.memoryUsage(); generated fixtures in a separate process to avoid contamination from the builder. Both use three synthetic clubs and two staff, compressed AFE, build 13.3.3f359652, unique player UIDs, a rotating position and attributes; intentionally not a realistic cross-league career or browser IPC test. 10k file 0.58 MiB / decoded game_db 5.95 MiB, 30k file 1.73 MiB / decoded game_db 17.83 MiB. Both pass deep validation. A previous 200-club synthetic attempt was rejected correctly: generator capacity formula 55,000 minus rowId × 15,000 makes capacity negative at rowId 4; not a defect in production validator. Expand synthetic generator in test-only scope for realistic multi-club workloads.

| Stage | 10k | 30k |
|---|---:|---:|
| Domain decode | 186.4 ms | 364.5 ms |
| Deep validation | 43.0 ms | 89.1 ms |
| structuredClone (Node analogue, not measured browser IPC) | 114.0 ms | 311.1 ms |
| Projection one, all players | 5.1 ms | 15.2 ms |
| Projection two, all players | 6.5 ms | 18.2 ms |
| Single-player transaction | 1.9 ms | 4.5 ms |
| Overlay application | 1.1 ms | 2.8 ms |
| Optimize XI, all players, first formation | 60.0 ms | 161.0 ms |

| Retained JS heap after GC | 10k MiB | 30k MiB |
|---|---:|---:|
| Baseline compressed input | 11.72 | 11.71 |
| Canonical DB | 26.59 | 52.56 |
| DB + structured clone | 42.38 | 101.09 |
| Plus one whole-roster projection | 47.83 | 117.37 |
| Plus second whole-roster projection | 53.24 | 133.62 |
| Plus single draft overlay | 53.35 | 133.89 |
| After optimize | 53.00 | 132.62 |

At 30k, second fully materialized projection costs another ~16.25 MiB heap; both projections add 32.53 MiB. Retaining a synthetic clone adds 48.53 MiB. Node structuredClone is not exact browser worker IPC. Node RSS after final optimizer: 405.73 MiB (10k 223.33 MiB); RSS includes allocator/runtime and sampling does not measure pipeline peak. No extrapolation to actual 4GB use.

### 3.2 Retention/mass edit experiment (separate Node process; 30k)

| Sample | Heap MiB | Observed |
|---|---:|---|
| Base | 52.39 | Full validated database |
| 1 mass transaction | 55.27 | 30,000 CA patches |
| 5 transactions | 66.78 | Current + prior normalized overlays |
| 10 transactions | 81.15 | 10 history entries; 30k current patches |
| 5 independently allocated DB graphs + history | 275.20 | 4 additional structured clones retained in array; RSS 511.42 MiB |

Ten mass commits 46.9–72.1 ms each, single runs. This deliberately reproduces retention rather than measuring React session memory. No test claims 100-history extrapolation or actual browser leak. Actual source has 100 undo entry limit, no byte bound.

### 3.3 Missing evidence

- Browser total renderer + worker + GPU private footprint/process working set at cold startup, idle after decode, long tasks, peak during decode/Save As, memory release after closing/switching, multi-save true UI stress.
- No dedicated production browser benchmark observed in local CI. Functional E2E loads dev server; its green results cannot establish runtime memory assurance.
- Representative owner-authorized real .fm of small/medium/large leagues and mature career saves; exact build and private fixture SHA recorded locally only. Ledger reports real-save functional validation historically, not current runtime performance.
- At this audit: build PASS, Node synthetic benchmark completed, browser/Windows release/UAT not executed; full functional suite not rerun. Git source remains unmodified.

## 4. Target architecture: evolve existing stack, do not restart

```mermaid
flowchart LR
  F[File and source handle] --> W[Bounded Save Session Worker]
  W --> B[Canonical immutable entity storage]
  B --> IDX[UID, club, name/position indexes]
  B --> TX[Revisioned sparse draft + delta undo]
  IDX --> Q[Typed Query / Page API]
  TX --> Q
  Q --> UI[React active workspace, small DTOs]
  Q --> A[Existing analysis engine in worker]
  B --> P[Optional chunked IndexedDB cache]
  TX --> WR[Separate bounded writer job]
  UI --> U[Light UI state: IDs / filters / scroll / inputs]
```

1. Maintain one active canonical source, authoritative identity = {saveId, schemaVersion, adapterVersion, revision, visibility}. Model immutable base and draft separately; reads resolve edits by UID. Do not persist dirty projection as base. Inactive ID only or explicitly budgeted cached page.
2. One data owner in worker, React holds only summary, bounded rows and view inputs. Define minimum typed protocol: open/save session, query entity page, get entity, apply transaction, undo/redo, compute requested analysis, cancel, dispose. Per-request IDs, revision and mode fencing, no stale data after switch/redaction. Use only transferables where ownership is explicit and there is measurable value. If worker-resident architecture is not justified on baseline, the minimal single-resident-store solution is acceptable only if same gates pass.
3. Reuse current pure domain logic and binary adapter. Extract repeated data indexing/query operations once. Incremental invalidation avoids re-running squad after stadium edit, reconstructing all player projections after club finance edit; mode changes invalidate sensitive Editor data and public DTO cache. Do not alter CA/PA or semantics to improve timings.
4. Render visible workspace only. Save small view-state snapshots per saveId/workspace. Suspend/abort heavy queries and timers on exit; cleanup subscriptions, workers, Blob URLs, caches. React Activity may preserve UI state and stop some effects but retains nodes/state; it is not a memory eviction solution for heavy panels.
5. Storage: opt-in immutable save snapshots, transactionally chunked entity tables; no raw game files or private artifacts in tracked code; maintain old records migration path and quota failure UX. Bound ephemeral cache by bytes, not record count. No unnecessary SQLite/native/Tauri migration. SQLite WASM/OPFS or native bridge only if profiling shows the current approach cannot meet accepted budgets.
6. Preserve exact save verification. One decode for normal exploration; independent reparse of exported output is necessary. Writer operates on isolated copy, checks stale source and validates changed/unrelated records; release requires existing build certification and real in-game load.
7. Avoid 27 microservices, redux migration, worker per feature, blanket memo/useMemo, giant caches, forced row truncation, removing tests or switching to a new framework without measurement.

## 5. Proposed enforceable resource budgets (not measured results)

Reference Windows x64, 8 GB RAM, SSD, 4 logical CPU minimum, Chromium version pinned, production build, clean profile/reduced distractions. Sample 5 cold/warm runs and calculate p50/p95 over repeated interactions (at least 20 samples; show max for peak tests). Also run while FM2013 is open separately to demonstrate coexistence and without attributing the game itself to ManagerHub. The following are provisional engineering targets to calibrate against authorized representative data; 4 GB application use is never acceptable. All RAM units MiB (2^20 bytes). Use process-attributed private memory/commit and working set, avoid double counting shared memory; isolate browser profile/process tree, report baseline and app-attributable delta. Report JS heap, external ArrayBuffers, process RSS/private committed memory, and GPU separately. Do not use JS heap as sole total-memory measure.

| Workload | Steady-state total incremental RAM target | Peak maximum |
|---|---:|---:|
| Cold launch no save; idle after 30s | ≤ 200 MiB | ≤ 350 MiB |
| Small save (10k players plus realistic related entities) | ≤ 350 MiB | ≤ 600 MiB |
| Typical career (~50k plus related entities) | ≤ 600 MiB | ≤ 1,024 MiB |
| Large career (~150k plus related entities; report actual composition) | ≤ 1,024 MiB | ≤ 1,536 MiB |
| Max supported input/complexity | budget adaptively with safe reject/controlled spill for unserviceable input | hard ≤ 2,048 MiB application-attributable; ≥4 GB is automatic fail |

These tiers are target envelopes, not claims that all allowed 256 MiB files have equivalent entity counts. Additional decoded DBs: one active full data owner; inactive summary/IDs and bounded ephemeral cache ≤64 MiB (adjust only with measurement). Cache/undo byte budgets themselves included in total; initial tuning ≤32 MiB undo journal, safe checkpoint policy; never delete committed draft or silently mutate source when history is bounded. Session close: after 30s + idle/GC diagnostic, heap in a bounded steady range (target ≤ baseline + 50 MiB in synthetic loop; OS allocator may retain reserved pages, record live heap and process working set separately). Fifty navigation loops and 10 open/switch/close cycles: no unbounded retained heap/DOM/workers; plateau after warmup; target retained growth ≤ 5% or 20 MiB, using the greater threshold.

| Responsiveness metric | Proposed gate |
|---|---|
| Cold app-shell ready p95 | ≤ 1.5 s local SSD |
| Warm navigation p95 | ≤ 150 ms (show async/loading state if data query in progress) |
| Keyboard/input feedback p95 | ≤ 100 ms |
| Exact search/pagination first page p95 | ≤ 250 ms typical / ≤ 500 ms large |
| Single edit feedback p95 | ≤ 150 ms + completion of validated commit; no stale results |
| Squad active plan compute p95 | ≤ 500 ms typical club; whole-world job ≤ 2 s typical dataset, cancellable |
| Decode p95 | small ≤3s / typical ≤8s / large ≤20s provisional; progress visible and cancellation UI responsive; correctness unchanged |
| Main thread | No data-root operation blocking >50ms in steady user interaction; trace and fix any >100ms tasks. Report long-task total during import; large operations in worker, not cosmetic spinner |
| Idle CPU | ≤1% of total CPU average after settling over 30s (also record per-core CPU-seconds) |
| Scrolling | p95 frame time ≤33ms on reference machine, bounded DOM and no repeated layout thrashing |
| Worker lifecycle | One data worker for active session; at most one heavy job at once unless measured headroom; deterministic cancellation and termination |
| Bundle | Preserve existing 450/150 KiB + 400/145 KiB chunk + fonts guard; seek ≤400 KiB startup by measured removal of eager resources; do not raise to mask regression |

## 6. Remediation roadmap / merge gates

| Gate | Scope | Required acceptance |
|---|---|---|
| P0-A Baseline | Record fixed build SHA, fixture size/counts, production-browser traces, process memory/time, current soak; implement perf profile using existing Local CI architecture. | Reproducible JSON + Markdown report; no fake evidence, no release status based on synthetic only. |
| P0-B Resource lifecycle | One active DB, bounded inactive cache, explicit dispose/cancel, active-only heavy workspace mount; small view-state stores. | One decode per import/source; no decode across 27-module tabs. Open 10 saves without full-DB accumulation, switch/restore intact; no lost scenario or dirty draft, mode isolation. Peak/steady resource budgets. |
| P0-C Decode and IPC | One source hash; bounded total preflight; reduce copies; validate worker-side canonical storage and small results; close/restart behavior. | Exact EOF and field parity, compressed/uncompressed AFE/FMF, malformed/bomb/timeout/cancel/races, private representative samples. No data drops. |
| P1-D Query & editor | Unified entity/index/query API; incremental invalidation; reversible delta undo, byte bound; UI active query. | One field edit updates every relevant consumer and not unrelated work; multi-entity mass edits, 100 undo/redo semantic equivalence where within budget, overflow/checkpoint UX, preview and original hash safety. |
| P1-E CPU & UI | Existing optimizer off thread, exact search, candidate top-k, club picker, selective memo and lazy i18n, GPU profiling. | Same algorithm outputs/tie-breaking, constraints and Plan A/B independence. Search/paging result completeness, keyboard/accessibility, latency and CPU gates. |
| P1-F Persistence & future writer | Chunked optional storage with migration/rollback/quota; isolate authorized writer preparation and reparse. | Cache reopen without unnecessary decode, disk bounds, dirty snapshot cannot replace base; preview-only production until independent exact-build writer certification; independent game load and SHA evidence for any real writing. |
| Final Release | Full existing Windows Local CI stages plus dedicated runtime performance gate on exact accepted SHA. | All existing tests pass; 27-module acceptance ledger scope preserved; representative real save UAT and resource envelope pass. No feature work resumes if critical gate fails. |

Each gate should be a small reviewable PR based on accepted main, with before/after profiles on identical workload and commands, test/evidence only in docs/implementation & excluded logs, no production benchmark hooks/fixtures, no temporary files. Avoid unnecessary package dependencies and duplicated logic. Do not arbitrarily raise old or new budgets. No hosted CI consumption required. Keep current 10 stages, add an explicit performance gate rather than cutting coverage.

## 7. Performance scenario matrix

- Cold open production build with no save, wait 30s; visit all workspaces twice; inspect bundle requests, main thread, total process and incremental memory.
- Open small, typical, large, biggest-supported/near-limit .fm (compressed and uncompressed). Record bytes, counts across all tables, decode phase times, peak process memory and workers; cancel or reject malformed inputs cleanly without exhausting RAM.
- On one decoded save, visit every feature and subtab; switch 50 times, search by name/UID/club; scroll pages; change club and Plan A/B; check no decode and no background work.
- Run full-world candidate search, compare player, shortlist, mass edit 1/100/10,000+ entities, undo/redo and discard; check partial scope and exactness.
- Reopen same source and 10 different saves; switch A/B with dirty pending change, cancel and confirm separately; cache persistent vs ephemeral; close all; confirm memory returns to bounded level, workers and Blob URLs released. Concurrent asynchronous open/abort/race cases.
- Realism→Editor→Realism, mode-aware query/caches; no hidden values leaked to Realism DOM/results/exports; no retained Editor DTO through active view.
- Storage quota, older valid IndexedDB migrations, corrupted data and reload; preserve immutable originals and existing user data.
- On supported authorized developer writer only, exact SHA/HMAC, independent reparse, output copy and real-game load, CPU/peak during writing, cleanup. Production remains preview-only until certified.
- Reference Windows 8GB test alongside FM2013; compare glass on/off, reduced motion, idle CPU/GPU. Record full machine details, temperatures/power policy, browser version, process counts, traces, repeated timing distributions.

## 8. Evidence reproducibility

The following scripts are temporary audit instrumentation; **do not add to production code**. To reproduce, clone exact commit, install Node 24, run commands from repository root. Save scripts under an ignored local audit folder or OS temp. Use Node 24 registerHooks to resolve extensionless TS domain imports. The scripts produce deterministic synthetic files only; delete temporary synthetic files when finished. Report platform and iterations; no claims of browser performance from these scripts.


### A. Domain generation + measurement

```js
import {registerHooks} from 'node:module';
import {pathToFileURL} from 'node:url';
import {resolve} from 'node:path';
import {performance} from 'node:perf_hooks';
import {writeFile} from 'node:fs/promises';
registerHooks({resolve(specifier,context,next){try{return next(specifier,context)}catch(e){if(specifier.startsWith('.')&& !specifier.endsWith('.ts'))return next(specifier+'.ts',context);throw e}}});
const domain = pathToFileURL(resolve('packages/domain/src')).href;
const {buildSyntheticFm2013Save}=await import(domain+'/fm2013-offline/synthetic.ts');
const {decodeFm2013Save,validateDecodedSaveDatabase,saveDatabaseToPlayerDataset,createEmptyEditorState,commitEditorTransaction,applyDraftOverlayToDatabase}=await import(domain+'/fm2013-offline/index.ts');
const {optimizeSquad,FORMATIONS}=await import(domain+'/squad-optimizer.ts');
const n=Number(process.argv[2]||10000);
const positions=['GK','DL','DC','DR','DM','MC','AML','AMR','AMC','ST'];
const clubCount=3;
const clubs=Array.from({length:clubCount},(_,i)=>({uid:1000+i,fullName:'Synthetic Club '+i,shortName:'Club '+i,nationRow:i%2,yearFounded:1900,balanceGbp:100000,transferBudgetGbp:100000,weeklyWageBudgetGbp:50000,reputation:1200}));
let specs=Array.from({length:n},(_,i)=>({uid:100000+i,firstName:'Synthetic'+i,lastName:'Player'+(i%1000),birthDoy:100,birthYear:1990,nationRow:i%2,clubRow:i%clubCount,ca:100,pa:140,rep:1200,wageGbp:3000,marketValueGbp:i*1000,heightCm:180,weightKg:75,squadNumber:i%50+1,positions:{[positions[Math.floor(i/clubCount)%positions.length]]:20},baseAttr:10+(i%5)}));
if(process.argv[3]==='generate'){const bytes=await buildSyntheticFm2013Save({clubs,players:specs,compressed:true,gameVersion:'13.3.3f359652'});await writeFile('/tmp/mh-'+n+'.fm',bytes);console.log('generated',bytes.length);process.exit(0)}
specs=null;
const {readFile}=await import('node:fs/promises');
let bytes=new Uint8Array(await readFile('/tmp/mh-'+n+'.fm'));
const readings=[];
const mb=x=>Math.round(x/2**20*100)/100;
function measure(stage){global.gc();const m=process.memoryUsage(); const row={stage,heapMiB:mb(m.heapUsed),rssMiB:mb(m.rss),arrayBuffersMiB:mb(m.arrayBuffers)}; readings.push(row);console.log(JSON.stringify(row))}
async function time(stage,fn){const t=performance.now(),r=await fn();console.log(JSON.stringify({stage,ms:Math.round((performance.now()-t)*10)/10}));return r}
console.log(JSON.stringify({n,clubs:clubCount,fileMB:mb(bytes.length),node:process.version}));
measure('baseline loaded compressed bytes');
const db=await time('decode',()=>decodeFm2013Save(bytes,{fileName:'synthetic.fm'}));
console.log(JSON.stringify({counts:db.counts,gameDbMiB:mb(db.source.gameDbBytes)}));bytes=null;
measure('decoded base');
await time('validation',()=>validateDecodedSaveDatabase(db));
let copy=await time('structuredClone',()=>structuredClone(db));measure('base + structured clone');
const ds=await time('all-player projection',()=>saveDatabaseToPlayerDataset(copy,'realism'));measure('base + cloned DB + one projection');
const ds2=await time('second all-player projection',()=>saveDatabaseToPlayerDataset(copy,'realism'));measure('base + cloned DB + two projections');
const state=createEmptyEditorState(db.source.saveId);
const next=await time('one-player transaction',()=>commitEditorTransaction(state,db,'editor','Test',current=>({...current,players:{[db.players[0].uid]:{actualCa:101}}})));
const draft=await time('overlay',()=>applyDraftOverlayToDatabase(db,next.present));measure('plus single draft overlay');
await time('optimize all players',()=>optimizeSquad(ds.players,Object.keys(FORMATIONS)[0]));
measure('after optimizer');
console.log(JSON.stringify({retain:[db.players.length,copy.players.length,ds.players.length,ds2.players.length,draft.players.length]}));
```

Commands (Linux):

```sh
for n in 10000 30000; do
  node --expose-gc --max-old-space-size=2500 /tmp/mh-domain-audit.mjs "$n" generate
  node --expose-gc /tmp/mh-domain-audit.mjs "$n"
done
```

### B. Mass-edit and retention experiment

```js
import {registerHooks} from 'node:module';
import {pathToFileURL} from 'node:url';
import {resolve} from 'node:path';
import {readFile} from 'node:fs/promises';
import {performance} from 'node:perf_hooks';
registerHooks({resolve(specifier,context,next){try{return next(specifier,context)}catch(e){if(specifier.startsWith('.')&&!specifier.endsWith('.ts'))return next(specifier+'.ts',context);throw e}}});
const d=pathToFileURL(resolve('packages/domain/src')).href;
const {decodeFm2013Save,createEmptyEditorState,commitEditorTransaction,validateDecodedSaveDatabase}=await import(d+'/fm2013-offline/index.ts');
const bytes=new Uint8Array(await readFile('/tmp/mh-30000.fm'));
const db=await decodeFm2013Save(bytes,{fileName:'synthetic.fm'});
validateDecodedSaveDatabase(db);
const mb=x=>Math.round(x/2**20*100)/100;
function measure(stage){global.gc();const m=process.memoryUsage();console.log(JSON.stringify({stage,heapMiB:mb(m.heapUsed),rssMiB:mb(m.rss)}))}
measure('base');
let state=createEmptyEditorState(db.source.saveId);
for(let i=1;i<=10;i++){
 const start=performance.now();
 state=commitEditorTransaction(state,db,'editor','synthetic mass change '+i,overlay=>({...overlay,players:Object.fromEntries(db.players.map(p=>[p.uid,{actualCa:100+i}]))}));
 console.log(JSON.stringify({run:i,ms:Math.round((performance.now()-start)*10)/10}));
 if(i===1||i===5||i===10)measure('after '+i+' 30k-player transactions');
}
console.log('retained history entries',state.past.length,'current keys',Object.keys(state.present.players).length);
const active=[db];
measure('before retaining other DBs');
for(let i=0;i<4;i++){const clone=structuredClone(db);active.push(clone);}
measure('five independently allocated 30k-player DBs + undo history');
console.log('retained databases',active.length);
```

Command: `node --expose-gc /tmp/mh-stress-audit.mjs`

**Final status:** read-only architecture audit complete. Production runtime acceptance is pending; no source edits, commits, pushes, feature removals or scope changes performed.
