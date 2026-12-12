# ManagerHub — Windows Desktop / Native Save Architecture Decision

> **2026-12-08 supersession — [ADR 43: Live Editor](43-live-editor-architecture-adr.md):** the owner now requires Load Game against the already-running FM2013 career, one shared live session and independently certified in-game Apply Changes without reloading the save. FM2013 itself persists via Save Game. The selected-file/closed-game Ctrl+S sections below now describe the retained offline-only path, not the primary user journey. GPUI/Rust, resource targets, feature parity and file safety still apply. New gates [L0–L7](44-live-editor-acceptance.md) complement preserved historical D0–D6 evidence; [object UX P05](../product/05-live-object-profiles-ux.md) is mandatory.

> **2026-12-12 owner-approved release scope:** GPUI is the sole target of new desktop production release acceptance. Tauri remains a transition/parity host with its own independent release result; it is not removed or certified by this decision. [Release verification contract](26-rust-desktop-feature-preservation.md#12-verification-strategy--exact-sha-release-gates) defines `release-native`, `release-legacy`, unchanged shared `full` and the retained historical combined `release`. All original tests, budgets and D0–D6/L0–L7 obligations remain. U51 remains FAIL for the legacy host. A native pipeline pass is necessary clean-source candidate evidence, never production approval.

**Date:** 2026-11-30
**Source baseline:** `main @ 301a7aab8fa5d4bf2ebd81ea368df3eafc47afd1` (PR #134)
**Decision (owner-approved target, updated 2026-12-04):** Rust-native locally installed Windows desktop application using GPUI Kit; no Tauri, React, WebView2 or JavaScript runtime in the target desktop process. Certified direct save-file editing remains at the selected original path rather than the browser import/download workflow. The 2026-11-30 Tauri/React decision is superseded only for the renderer and packaging; preserve the existing app as the migration/parity baseline until equivalent native acceptance.
**Status:** accepted product/architecture direction; first GPUI native vertical slice is implemented on a feature branch; installed Windows runtime, full feature parity, native resource gate and writer certification are pending. No actual career files changed. The [feature-preservation and migration contract](26-rust-desktop-feature-preservation.md) owns the detailed execution gates and behavior matrix.
**Scope:** all MH-01..MH-27 and existing seven-phase delivery plan retained. FM2013 first exact-build target. Follow AGENTS.md and execution charter. This is an explicit architecture change, not an MVP or product restart.

## 1. User contract

- Installed Windows application via signed/reproducible installer (EXE/MSI), with single main window and no local web server exposed.
- Open a .fm via native file picker, select recent file, optionally open with ManagerHub via file association. All bytes remain local. Retain a canonical capability-bound file identity/path, not browser-upload blobs.
- Read/decode once per session and use one authoritative database for all modules. No repeated native decode when switching tabs. External modification of the source invalidates the session and requires explicit reload (never silently overwrite external changes).
- Ctrl+S / Save Changes persists edits at the original selected path, after a visible diff and confirmation. Optional Save As makes a separate copy. No upload, no browser download, no forced CSV.
- During editing, overlay data updates instantly across all appropriate features; original stays intact until a certified commit. Undo/Redo within working session; after a successful commit, rebase to new source fingerprint. Preserve stable entity UIDs and logical career/workspace state, not stale content-hash-derived row identities.
- Backup before replacement and Restore Original/Recovery workflow. Do not patch game memory or write a file while FM is running/has open write handles in first certified release. Live memory editing is distinct scope, not implied by file editing.
- Unsupported version/build or fields remain read-only/preview; no fake write success. Realism never sees Editor-only fields.

## 2. Technology decision

**Renderer update:** All remaining references to Tauri IPC, WebView2, React build or browser benchmarking below describe the previous host and retained parity tests, not new GPUI runtime dependencies. Apply the same trust, lifecycle, memory and acceptance requirements to GPUI direct typed calls.

| Option | Tradeoff | Decision |
|---|---|---|
| **GPUI Kit + existing Rust core** | Native GPU-rendered widgets, direct typed session access, no system WebView; new UI/UX and accessibility parity work required. | Owner-selected 2026-12-04; measured Windows resource/visual/installer gates remain mandatory. |
| Tauri 2 + Rust + existing React/Vite renderer | Native OS access, uses system WebView2 on Windows; single renderer reused. Requires Rust toolchain and native IPC/security work. WebView2 processes still use memory. | Superseded target; retain as parity/fallback until native acceptance. |
| Electron | Easier Node integration but packages Chromium/Node; memory and installer overhead are unfavorable for this workload. | Not selected. |
| .NET native WPF/WinUI | Potentially lean native UI, but substantial rewrite of existing React features, UI primitives/i18n and tests. Performance benefits not assumed without measured prototype. | Keep as fallback only if desktop envelope demonstrably unattainable. |
| Browser File System Access only | Could support selected file writes in some browsers, but permissions and browser dependence conflict with requested installed app, direct integration, controlled native lifecycle. | Not product target. |

The target GPUI UI is a thin native presentation adapter over `managerhub-save-session`, `managerhub-fm-save` and `managerhub-domain`; the existing Rust core owns all I/O and football facts. Use GPUI Kit 0.12.0 with `gpui-pre`, components and assets, no WebView/terminal/shell feature. Native graphs, tables, forms, focus and navigation replace the React presentation incrementally; do not duplicate business logic or retain a second live full database. Existing Tauri/React remains a distinct transition executable and TS differential oracle, not embedded in the native executable. Retire it only after feature, user-data, a11y and installed-app parity. Keep Cargo/npm locks and existing tests during transition. See [native renderer slice and evidence](36-gpui-native-renderer.md).

**SQLite** is the selected candidate for disk-backed indexed working data when a full career is too large for the bounded in-memory store. Begin with a resource benchmark and a single typed repository boundary, then introduce SQLite if needed for the accepted dataset envelope; never store an additional full JS database and full Rust database merely to add SQLite. Keep source .fm as authoritative, not SQLite. Cache keys include content SHA, schema, adapter version and mode/revision; transactional migrations, quota and opt-in persistent cache.

## 3. Repository target (not current tree)

```text
ManagerHub/
  apps/
    desktop-native/      GPUI Kit native renderer; direct typed Rust session
    web/                 existing React/Vite migration baseline
    desktop/             temporary Tauri parity host and packaging
      src-tauri/          existing native commands; no new duplicate engine
  crates/
    fm-save/              exact-build container codec, reader, writer & validation
    save-session/         file identity/lifecycle, transaction/recovery, query facade
  packages/
    domain/               canonical football business logic, roles, optimizer, edit contracts
    storage/              existing browser adapter during migration; native adapter through typed IPC
    ui/                   existing shared components, typography, attribute tier colors
    motion/               existing selective animations
  tests/                  current tests + native IPC, fixture parity, recovery & desktop resource tests
  docs/implementation/    ADR, acceptance evidence and migration status
```

Only introduce each boundary when necessary; no empty packages, duplicate interfaces, unrelated dependency changes, research-only keys/offset evidence in runtime. Rust/TS IPC types generated or contract-tested from one schema. No duplicated UI, optimizer, role catalog or visibility model.

## 4. Desktop direct-write transaction

State machine:
```mermaid
flowchart TD
  A[Native file picker] --> B[Open selected local path read-only]
  B --> C[Fingerprint identity and exact-build decode]
  C --> D[Working DB and sparse draft]
  D --> E[Ctrl+S: field diff and user confirmation]
  E --> F{Certified build and field set?}
  F -->|No| X[Preview only; preserve source]
  F -->|Yes| G{Game closed; source unchanged; filesystem safe?}
  G -->|No| Y[Abort; require reload or close FM]
  G -->|Yes| H[Generate candidate in same volume]
  H --> I[Flush; verify checksum, HMAC, format and semantic diff]
  I --> J{Candidate valid?}
  J -->|No| Y
  J -->|Yes| K[Versioned backup and replacement transaction]
  K --> L[Verify disk output and backup identity]
  L --> M[Rebase session, clear committed draft]
```

At open:
- Canonicalize selected path; retain opaque session id, file id (Windows file identity), size, last write time, SHA-256, exact build/family. Never authorize raw paths coming from webview commands. Restrict operations to the opened capability/session; reject traversal, unsupported reparse/symlink targets or ambiguous paths.
- Decode member-by-member in native bounded execution. Use streaming hash and bounded allocations. Immutable source; edit overlays by stable UID.
- Detect external file changes with watcher + identity/hash verification. Watcher alone is not proof. Session revision and write lock prohibit stale IPC commands.

At save:
1. Diff changes, explicit user consent for writing that selected path; reject invalid ranges/CA-PA constraints, unsupported fields/builds, read-only mode, concurrent operations. Verify FM is closed for first release and acquire platform-appropriate file access/sharing. Detect concurrent external modification and recheck identity before replace. Avoid race assumptions.
2. Reuse certified codec semantics: verified version, sizes/EOF, HMAC, offsets, encryption/compression and preservation of unrelated members/gaps. Build candidate in same target directory using exclusive, collision-safe temporary name, limited I/O/memory, no original mutation at this stage.
3. Close/flush candidate; independently validate its container/member checksum/field diff, compare unchanged regions and entities. Certification requires independent real FM2013 in-game load/readback for supported fields; same-parser re-decode alone is insufficient.
4. Verify disk space and backup location on same volume. Use the Windows replacement API with a unique backup rather than truncate-in-place. Windows ReplaceFileW has distinct partial-failure outcomes; do not claim atomic durability solely from API choice. Journal pending transaction and expected SHA identities; ensure backup recoverability, inspect source/candidate/backup on ambiguous error or crash. Do not ignore ACL/merge errors by default. Never silently overwrite user's backup.
5. Reopen target, verify final SHA and semantic contract, verify original backup. On failure, fail closed, preserve evidence and show restore/retry instructions. Do not report success until disk verification passes. Restore only via explicit confirmed safe transaction; never overwrite unknown externally modified file.
6. Update active session source fingerprint/file identity (which changes after replacement); use stable logical session IDs and UID mapping for plans, shortlist, navigation while updating provenance and invalidating old content-addressed caches. Clear committed draft; Undo after commit uses explicit new compensating transaction or Restore, not stale overlay.

Existing exact-build limitation (observed at baseline):
- `packages/domain/src/fm2013-offline/types.ts`: experimental writer target `13.3.3f359652`.
- `writer.ts`: same-decoder output verification, original hash check, HMAC and field/members preservation. Not independently certified for in-place production.
- `App.tsx:527–572`: development-only writer and Blob/object URL download; normal production is preview-only.
- `index.ts:187`: `writeCapability: false`.
- Ledger MH-03 explicitly requires field-specific writer certification and independent game readback.
- During migration keep the above fail-closed. Change shared capability type/registry only with evidence for exact build + supported field + operation. Never set writeCapability true merely because desktop can access filesystem.

## 5. Native resource architecture (previous audit applies)

```text
GPUI native Windows host
  GPUI renderer (active view, small typed result pages)
    typed session calls (session + revision, not arbitrary filesystem)
  Rust core
    file service + cancellation + transaction coordinator
    one active dataset owner (indexed entities, sparse draft, optional disk-backed pages)
    bounded CPU jobs for heavy analyses
    writer/recovery (isolated serialized job)
  Disk
    original .fm, verified temporary candidate + backup, optional cache/metadata
```

- No total-DB clone over IPC. Query page IDs, small DTOs, aggregates and revisioned changes. One active full dataset; recently opened list contains metadata/path identities, not resident databases.
- Keep one shared index per source; reuse stable references and invalidate only affected projections. Avoid full array rebuild after one field edit. Use worker/native jobs for large search/sort/optimizer/mass edit, cancel stale requests. Preserve exact eligible candidate search and optimizer semantics.
- UI mount active workspace only; keep compact view state, selection, scenario parameters and draft. Unused lazy components and large arrays must not be retained.
- Stream file and hash, bounded decode buffers/table counts, preflight combined allocation worst case; memory-mapped file views only where lifetime genuinely bounded. Typed buffers, sequential large member processing, bounded page-cache and query size. Distinguish OS file/rust heap/WebView2 memory; no unbounded cache or global full-data state.
- Do not duplicate type/semantic authority across Rust and JS. During transition, a not-yet-ported TS business algorithm can run over small scoped input. Port the algorithms to Rust by dependency/feature slice with output-equivalence tests; retire duplicate production implementations after cutover.
- Backups consume disk, not RAM. Retention is explicit, display size and location, never automatically delete unique user recovery copy.
- Native IPC narrow allowlist; no arbitrary read/write, shell, HTTP, command execution or elevated access. Webview local assets only, CSP, capability and per-session/path validation. Do not store proprietary signing secrets, raw game data, or evidence in repository/bundle.

## 6. Performance targets adopted from audit (provisional, not benchmark results)

Reference machine: Windows x64, 8 GB RAM, SSD, 4 logical CPU; production installer + cold and warm test; consider Football Manager running independently for memory coexistence, write operation only when closed.

| Workload | Stable incremental process memory | Peak limit |
|---|---:|---:|
| No save | 200 MiB | 350 MiB |
| 10k players + realistic related entities | 350 MiB | 600 MiB |
| 50k players + related entities | 600 MiB | 1,024 MiB |
| 150k players + related entities | 1,024 MiB | 1,536 MiB |
| Biggest supported input | adaptive bounded working store | 2,048 MiB maximum target; 4 GB automatic failure |

Measure full application process tree including WebView2 renderer/GPU/private memory, Rust host/job memory, peak decode/write, idle CPU, disk use, latency and cleanup. No deceptive JS heap-only measurement. Keep prior bundle budget. p95 startup ≤1.5s, warm nav ≤150ms, input ≤100ms, usual search ≤250ms, single edit feedback ≤150ms, usual-club optimizer ≤500ms; idle CPU ≤1% average. No 4 GB steady/peak app footprint; keep large datasets functional, spill to disk rather than silently truncate. Reassess proposed 2GiB hard peak using representative authorized corpus; no budget relaxation to hide regression.

## 7. Delivery and acceptance plan (summary)

The [migration contract](26-rust-desktop-feature-preservation.md) is authoritative for detailed D0–D6 execution and feature-preservation acceptance. This is a summary, not another independent roadmap.

| Gate | Implementation scope | Explicit evidence |
|---|---|---|
| D0 — Architecture lock + baseline | Record migration ADR, exact main SHA and accepted Windows environment. Run browser/current-app baseline; establish pinned Rust/Tauri/WebView2 tooling. Measure native startup as soon as D1 shell is available. | Reproducible measurements, unchanged existing suite. |
| D1 — Desktop host | Windows installer + single native shell rendering existing app. Native open dialog, title/current file identity and menu; no localhost server in packaged app. One common session API. | Installer launches offline, exact native path selected, no browser download, accessibility and VI/EN parity; no privilege overreach. Real native build on Windows. |
| D2 — Native read/session | Move local I/O/decode/store ownership to Rust using exact verified adapter contract and differential fixtures against existing TS implementation. Keep one active source and query DTOs; cancel and release. | Cross-language entity/field equivalence across compressed/uncompressed supported AFE corpus, malformed/size bounds, stable safe session; all tabs same data, no full-DB IPC. |
| D3 — Draft and query | Shared typed indexes, page queries, delta history; active workspace lifecycle, no duplicate data graph. Migrate filesystem-backed preferences/cache through one adapter without dropping existing browser data. | All existing Editor/Realism and every module regression; 50 navigation loops, 10 open/close/switch runs; resource gate. |
| D4 — Native writer safety | Implement transaction/journal/recovery on synthetic temporary files only first; exact-build output format parity and independent reparse. Restrict first supported field set and save UI capability. | Real Windows locked-path/access-denied/disk-full/same-volume replacement, path changes, crash injection, backup/restore, no-op and wrong build; original hash unchanged on abort or recoverable backup. |
| D5 — Independent certification | On user-authorized copied real FM2013 careers, run writer in restricted candidate mode, load in actual game and check expected changed and unchanged records. Repeated save/load and restoration. | Field/build-specific acceptance matrix, evidence hashes private, actual FM load/re-save validation. Only then enable Ctrl+S direct overwrite for certified operation with per-save confirmation. |
| D6 — Product release | Package native app, keep 27 modules and new performance acceptance, Windows Local CI including Rust format/clippy/test, native IPC integration and installer smoke, browser UI regression if still used, real-game UAT. | Exact approved commit, all original test stages preserved plus native tests; memory/cpu benchmarks and backup/rollback pass. No throwaway benchmark/fixture/log in production. |

### Compatibility fallback / rollback

Maintain accepted main until a gate passes; work in small PRs on desktop migration branches. Do not flip public production write flags before D5. Preserve current read-only web flow during transition, not indefinitely force users to operate the browser. Final desktop is primary; remove obsolete browser file/download production code only after equivalent tested native behavior. Keep optional Save As as safety/export feature, not the default workflow. Rollback to last accepted binary and retain backups/old cache schema until migration verified.

## 8. Engineering implementation handoff

Start from latest accepted main, not old experimental branch. Read AGENTS.md, relevant docs and exact-source audit before editing. Use existing tests and adapters; no wholesale rewrite. Begin D0/D1 and no fake write button. Do not install unnecessary packages; pin dependency versions via existing lockfile + Cargo.lock. Treat platform validation unavailable as blocked, not passed. All benchmark, research proof and acceptance output in MD/docs or excluded logs; never add game binaries, saves, raw hashes/keys, probes or stale scripts to production. Do not introduce duplicate domain logic, unrelated UI changes or 27 new workspaces. Maintain the seven integration phases/feature ledger; report what remains incomplete.

Review exact scope before any real file mutation. No actual file write unless the user deliberately selects a save, confirms a certified transaction, and backups/recovery are ready.

**Baseline verification (at the reviewed source SHA, before this documentation commit):** native Rust toolchain (`rustc`, `cargo`) is absent in available Linux environment. Existing browser build and synthetic Node domain audit were successful in prior audit; do not mistake those for native Windows installer or writer certification. This document is the architecture decision and execution contract; no desktop migration code or .fm file changes claimed.

## References

- Repository [main baseline](https://github.com/vitoo16/ManagerHub/commit/301a7aab8fa5d4bf2ebd81ea368df3eafc47afd1)
- Repository [engineering charter](https://github.com/vitoo16/ManagerHub/blob/301a7aab8fa5d4bf2ebd81ea368df3eafc47afd1/docs/implementation/00-execution-charter.md) and [acceptance ledger](https://github.com/vitoo16/ManagerHub/blob/301a7aab8fa5d4bf2ebd81ea368df3eafc47afd1/docs/implementation/05-feature-acceptance-ledger.md)
- [Tauri process model](https://v2.tauri.app/concept/process-model/), [capabilities](https://v2.tauri.app/security/capabilities/), [Windows installer](https://v2.tauri.app/distribute/windows-installer/)
- [Microsoft ReplaceFileW API (including partial-failure cases)](https://learn.microsoft.com/windows/win32/api/winbase/nf-winbase-replacefilew)
- [SQLite PRAGMA cache_size and mmap_size](https://sqlite.org/pragma.html)
