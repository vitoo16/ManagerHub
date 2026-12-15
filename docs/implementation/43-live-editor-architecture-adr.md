# ADR 43 — FM2013 live game session as the primary ManagerHub architecture

**Decision date:** 2026-12-08 (ICT). **Owner direction:** explicitly approved in the project conversation. **Baseline:** main `9198a54f00fe4ba87fd254eb4bc859db0abe8b84`; separate Windows acceptance draft PR #193 remains NO-GO.
**Status:** approved product direction; implementation and certification pending. This ADR supersedes only the primary source/commit workflow in [ADR 25](25-rust-desktop-architecture-adr.md) and [contract 26](26-rust-desktop-feature-preservation.md). GPUI Kit/Rust, all MH-01..27, seven integration phases, resource budgets, local privacy, original file safety and existing regression suites remain. See [object UX contract](../product/05-live-object-profiles-ux.md) and [live acceptance gates](44-live-editor-acceptance.md).

## 1. Primary user journey (non-negotiable)

1. User starts their local offline FM2013 career and loads it **in FM2013**.
2. ManagerHub starts independently. Primary action **Load Game / Kết nối game** detects the supported running FM2013 process and admits its already-loaded career; not a file picker, not an import/export/CSV step. If no loaded supported process exists, give a specific safe recovery state. Multiple candidates require explicit selection.
3. Read bounded, source-verified live objects into one active indexed session, then all modules query that same session/revision. The app may refresh selected records as play advances, never re-scan the complete process on every tab, modal, query or mode switch.
4. Explorer and object-specific profiles expose in-game public context and actual season/competition statistics where evidenced; Editor adds verified restricted fields and certified operations. They are not merely hidden-rating cheat pages.
5. Explicit reviewed **Apply Changes / Áp dụng vào game** (including Ctrl+S in the live editor) changes supported values in the current game process without closing FM or reloading the career. Independent readback and same-game observation establish success; a specific screen may need ordinary in-game UI refresh, not reload. Draft edits in ManagerHub alone are never presented as successful game changes.
6. FM2013 itself handles Save Game for persistence. Distinguish "Applied to running game" from "Persisted by FM2013"; no ManagerHub claim of disk persistence without verification. A separate offline import/analysis/research/rollback baseline may remain; do not require it for live usage, conflate it with current state, silently switch to it, or enable unsafe original-file writes while FM runs.

## 2. Reuse before creating boundaries

- Current native GPUI `apps/desktop-native` passes typed requests from `Workspace` to `SelectionSession`. Existing `crates/fm-save`, `crates/save-session`, `crates/domain` own offline entities, query/detail projections, role/optimizer/scenario/draft rules. Preserve and incrementally extract only source-neutral contracts required by both sources. Identify file fingerprints and original-path transaction assumptions before reusing them; do not pretend a live session has a file path or file SHA.
- Use a source discriminant (live game vs offline/historical) and one canonical entity key/field catalogue. A session identity contains source kind, opaque generation and revision, edition/build and verified process/career identity for live. Live keys include native kind + UID and source lineage. Do not equate a PID, UID, game date, filename or display name with career identity.
- A Windows process boundary owns local handles, discovery, exact-build admission, memory region checks, bounded reads and, later, certified field operations. GPUI and domain code never receive pointers, raw process handles, arbitrary address/byte writes or raw memory. Separate read capability from per-field/operation write capability. Use a reviewed Windows API boundary; prefer safe dependencies and preserve `unsafe_code = "forbid"` for the existing workspace. Any narrowly required OS FFI exception must be separately reviewed and limited to a small platform adapter with safety invariants; do not globally relax lints. No process injection, game binary patch, network multiplayer or platform-integrity bypass. Local user-authorized offline gameplay only.
- Do not create a speculative second engine, duplicate roster/database, new web runtime, Frida/REA runtime dependency or a PowerShell/Node process as production architecture. Research probes and raw captures remain separate. Use the existing field/provenance and validation interfaces where possible; add typed fields only with real evidence and regression coverage.
- Existing all-27 domain rules, VI/EN, typography, seven-tier palette, plans, reports, persistence and web/Tauri parity baseline remain. Use GPUI native data grids and bounded detail DTOs. SQLite candidate is only justified by measured need; not a second full resident mirror.

Suggested integration boundary (a logical map, not a mandate to create empty crates):
```mermaid
flowchart TD
  UI[GPUI native app: Load Game and object profiles] --> W[Typed Workspace]
  W --> S[One active source-aware session]
  S --> I[Bounded index and revision-scoped query API]
  S --> D[Existing domain and draft validators]
  S --> A[FM2013 live adapter]
  A --> R[Verified local process reader]
  A --> G[Field-specific certified apply coordinator]
  R --> P[Running FM2013 career]
  G --> P
  P --> F[FM2013's own Save Game]
  S -. optional separately identified .-> O[Preserved offline/historical adapter]
```

## 3. Source and lifecycle constraints

First target the researched retail FM2013 x86 build `13.3.3f359652` and known executable profile; Windows x64 ManagerHub must handle four-byte target pointers safely. Exact version label alone is not sufficient: check executable identity with build, architecture, trusted observed digest/module profile, process creation time, handle identity and image relocation. Verify supported object kind, bounds, UID and address derivation from profile; reject unsupported executables and inconclusive career detection. Do not carry heap addresses across attach, restart or career change. Treat live memory as untrusted, variable and potentially changing. Use bounded read jobs, checked arithmetic, quotas, cancellation, timeouts and handle cleanup. Do not read arbitrary unrelated process memory.

States: disconnected, detecting, no loaded career, unsupported/permission denied, attaching, ready (coverage/freshness shown), refreshing, stale/disconnected, error. Detect exit, PID reuse, new career in same process, date/record change, read fault and cancellation; invalidate revision-bound previews and old selected objects. If detection cannot establish continued identity, disable writes and reattach. Never relabel a stale/historical capture as live. Keep managed-club identity separate from viewed object. Actual timestamp, in-game date, competition/season, source kind and verified/unknown state accompany each data surface. Initial scan is bounded and cancelable; refresh by relevant object/page/changed scope, no persistent busy-loop. Process tree, reads, caches, idle CPU, cancellation and close/reopen are measurable.

## 4. Live edit safety and proof

Use the existing domain draft/field eligibility/range checks as appropriate; live codec/layout is independent from on-disk AFE offsets. Live read support, hidden display, write support and persistence are separate flags keyed by exact executable/build, entity class, field and operation. Never infer live layout from file offsets, or write eligibility from one reference comparison. Write path defaults disabled:
- Editor mode only, current selected career and entity, explicit exact-value diff and user consent, live state proven safe for tested operation. Prevent while game is progressing/loading or target identity/field stale. Never grant raw address writes. No implicit auto-CA/PA increase or simulation-to-game mutation.
- Re-read process/career generation, object identity, expected old raw value and dependent fields immediately before any admitted operation. Validate byte widths, checked region/writability, domain invariants, dependencies and limits. Serialize transactions and reject concurrent/stale attempts.
- Verify exact byte count, read back verified encoded and decoded values and invalidate/update relevant index and dependent computations. Show conflicts or partial/failure honestly; multiple writes are not atomic by assertion. Do not retry on stale/new object. Compensating undo is a new certified, conflict-checked operation with verified same live identity and expected current state; stop and report uncertain partial outcome rather than blind rollback.
- Qualify each field/operation on disposable copies of independently enrolled careers: before/after game visibility without reload, unrelated controls unchanged, game continue when safe, FM Save Game, exit/reload persistence if applicable, repeat across restarts, failures and independent reference. Never write a user's active real career in development/QA without explicit operation-specific consent.
- A certified file writer D5 does not establish live writer capability. The live release gates L0–L7 apply independently; offline D4/D5 evidence/gates stay historical and are not waived or reported PASS. The file writer is no longer a prerequisite for the proposed primary live journey, subject to reviewed release gate update; any separately advertised offline edits still need their existing certifications.

## 5. Evidence already available, not product support

- [FM2013 live snapshot contract](../research/fmrte/20-fm2013-live-snapshot-contract.md): 4,058 provisional records, 49 ordinary ratings, 15 position values; restricted Realism projection. No certified product adapter or writes.
- [FM2013 reference comparison](../research/fmrte/19-fm2013-reference-comparison.md): 147 ordinary + six CA/PA matched values on three identified player records, two verified native layouts and relocation observations. Not cohort-wide certification.
- [FM2013 write pipeline](../research/fmrte/02-fmrte13-write-pipeline.md), [field transforms](../research/fmrte/14-fmrte13-field-transforms.md) and [local session lifecycle](../research/fmrte/24-fm2013-local-session-lifecycle.md): review evidence and limitations; do not directly copy research probe or proprietary implementation.
- [FM27 adaptation verification](../research/fm27-editor/03-delivery-verification.md): useful negative tests and independent gates, not FM2013 profile authority.
- Existing PR #193 Windows report is accurate for its tested offline/GPUI source SHA. Leave it draft and unchanged. GPUI portable acceptance is not installed or new live-path acceptance.

## 6. Scope and implementation order

L0 architecture and object information inventory; L1 exact-build connect/disconnect/read-only admission; L2 bounded live object reading and independent comparisons; L3 source-neutral shared session and all 27 module parity; L4 object-specific detail UX and observed statistics/customization; L5 separately certified live field transactions and bulk workflows; L6 lifecycle, memory, accessibility, interoperability and recovery; L7 installed Windows real-game acceptance. See [acceptance contract](44-live-editor-acceptance.md). Source-based work may interleave when interfaces are stable; no demo release or new repo. Do not classify all product features as live-editable: analytics/planning/simulation remain distinct, and unavailable data must be clearly identified.

## 7. Live player identity indexing and field queries

The GPUI live reader validates the executable and career before building a shared, UID-ordered identity index. The existing exact-build roots and sampled incarnation fingerprint identify the observed career. The reviewed FM2013 layouts provide no independently verified game-owned enumeration for this player population. The native-only reader therefore discovers candidates in selected private mappings, validates each bounded buffer's candidates, and publishes the address-free index after revalidating its source. The 1 GiB and 20-second scan bounds still apply. The ordinary and dual player families have separate identity and candidate limits, and hitting those limits leaves other families eligible for discovery. Legacy snapshot format limits remain part of that format.

Identity rows contain a verified UID, class, name and observed club link. The native reader retains locators privately. Exact lookup uses the UID order and returns explicit observed/partial outcomes. Name search runs against the same index on a cancellable worker, and pagination reuses its match order. The empty UID-ordered query pages directly into the index. Players without matching verified identities remain unobserved.

GPUI requests biography, ability, ratings and familiarity, personality, contracts, competitive statistics or the supported season scopes when their consumers need them. Overview also requests the ratings used by advisory RCA. Compare reads its pair as one request. Club views take their linked UIDs from the canonical club index and reduce sequential batches of at most 256 detail rows across the entire linked cohort. Contracts and finances retain totals and eight upcoming expiries. Season leaders retain five rows per metric. The canonical XI optimizer retains role-score rows to preserve its assignment and tie rules. Youth retains ten summary rows and separately counts unknown ages and incomplete ratings. Set pieces read only the selected XI's ten outfield players and publish routines with verified assignments to all three roles. [Native lifecycle](49-native-live-observation-lifecycle.md), [Module audit](53-live-session-27-module-audit.md)

Live Recruitment uses the same index and ticket in Editor Preview. The user chooses a canonical formation slot and can narrow the index to verified club links or to players verified at a different club. The worker reads ratings and positional familiarity, scores qualified candidates with the canonical role engine and retains 25 results. Unknown links, unavailable rating inputs and known position ineligibility have separate counts. The shortlist describes observed role fit. Transfer terms and availability still require independent evidence.

The exact Windows run exercised the read-only ticket across sampled same-file and cross-career transitions. Bounded diagnostics use existing reader APIs and run from an opt-in integration test. [Installed evidence and limits](54-windows-desktop-uat.md#integrated-windows-acceptance-on-ba711cb--2026-12-15-ict)

The compact live header retains the current source, mode, observed player total and incomplete-index warning. Detailed scan counters remain on the Dashboard. Observed Player Season lines include the decoder's penalty scored/taken counters, with empty scopes preserving appearances-only and unavailable states.
