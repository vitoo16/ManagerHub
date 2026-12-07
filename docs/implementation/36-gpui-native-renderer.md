# GPUI native Windows renderer — first implementation batch

**Decision:** owner-approved 2026-12-04; supersedes Tauri/React as the target UI, not the 27-module product or the D0–D6 acceptance plan. Baseline: `main@2998b193b714a6d82acd1a92ffe1b59f15050ea0`. The existing web/Tauri app remains the feature/data/installer parity baseline. No direct-save certification is implied.

## Dependencies and guidance

- GPUI Kit `=0.12.0`, upstream [v0.12.0](https://github.com/longbridge/gpui-kit/tree/v0.12.0) (`7fa360ad951364126c9d76b4842e2765b054c19f`), `default-features = false`, `gpui-pre`, `component`, `assets`. Use the [coding skill](https://github.com/longbridge/gpui-kit/tree/v0.12.0/skills/gpui-kit) and [design guides](https://github.com/longbridge/gpui-kit/tree/v0.12.0/skills/gpui-kit-design-guides) at the matching version. Reviewed their instructions; no unreviewed scripts executed or remote skills installed.
- Pins the workspace toolchain to **stable Rust 1.100.1**: GPUI upstream uses `trim_prefix` and `DropGuard`, which are unstable on the former 1.96.0. No vendored/patched GPUI crate or bootstrap flag. Existing locked package versions remain present; the expanded lock includes GPUI's platform/rendering dependencies. The selected Windows *normal* dependency graph contains GPUI Kit/GPUI Pre/GPUI Component, no Tauri/Wry/WebView2/GPUI WebView/terminal. Existing source gets only mechanical compiler compatibility updates and bounded typed squad getters.
- Locally bundled Be Vietnam Pro regular, medium, semibold and bold TTF weights from the public font upstream, with OFL and exact revision in `apps/desktop-native/assets/fonts/`. Theme palette mirrors the existing UI semantic colors; seven attribute tiers use the same thresholds and colors. Fonts, layout, contrast and DPI still require installed Windows visual/a11y validation.

## Code and behavior

`apps/desktop-native` is a real executable using the existing production reader, session and domain crates. It is **not** a new database or demo app. Native UI owns only one Selection metadata projection, a 100-row page, one selected record/derived property projection, one bounded two-XI comparison and input state. The Rust session is the sole retained dataset owner. Each request is revision-scoped, serialized on a background worker, with busy/error states; native file chooser and cooperative cancellation on opening `.fm` or attaching `.dat`. The renderer does not copy a full database, read game memory or write the selected save.

| Implemented native entry point | Scope / retained capability |
|---|---|
| Open/close career | Native file chooser; source summary, file/version/date, attached language and managed club labels. Pending draft/history blocks replacement, closing and window exit. |
| Database | All seven entity kinds, bounded virtual table, name/UID search, UID/name sort and page controls; selected record via button or double-click. |
| Session context | Realism starts by default; Rust-owned Editor/Realism and managed-club selection; language database attachment; revision invalidates stale detail/preview. |
| Player intelligence | Selected entity information and attribute values; native role fits and coverage, Editor-only source/applied-draft CA/PA/advisory RCA (no auto-match). |
| Classic draft editor | Registry-authorized fields for player/staff/club/stadium; numeric/date input, exact diff preview and explicit apply, Undo/Redo/confirmed discard. Bounded field paging. No direct save button or writer route. |
| Squad Planner | Select a managed club and compare unconstrained 4-3-3 and 4-2-3-1 best XI using the existing optimizer, role coverage and incomplete-lineup states. No invented players or forecasts. |
| UI shell | Native GPUI table/button/input, bilingual EN/VI shell and principal actions, theme toggle, semantic tint/attribute palette and registered font. Field-name and role localization is not yet complete. |

On a Windows development machine with MSVC build tools and pin available:

```powershell
cargo run --locked -p managerhub-desktop-native
```

This is a development invocation, not a distributable installer. Non-Windows runs provide a clear Windows-target notice; pure adapter tests run on Linux. Existing desktop:dev and desktop:build continue to run the Tauri baseline until GPUI installed-release acceptance.

## Acceptance and outstanding work (same canonical gates)

- **D0/D1:** renderer target implemented incrementally. Windows link/launch, native packaging, shortcuts, file association/recent saves, persisted VI/EN/theme preferences, zoom/DPI, accessibility, full visual acceptance and installed offline scenario remain open.
- **D2:** this UI exposes bounded direct typed session access and all seven entity reads. Person-specific richer filters, source/career libraries, canonical metadata semantics and full real-save acceptance remain open.
- **D3:** expose existing Rust domain and artifact services in GPUI in dependency order from the contract: full classic editor (mass edit, canonical draft field localization/grouping and presets implemented in the follow-ups below; full editor parity still requires installed validation and certified write), Player Lab development, full Squad Planner constraints/persisted plans, tactical/set-piece workbench, scouting/recruitment, contracts/finance/youth, matchday/opposition/leadership, continuity/training/review/staff advisor and reporting/import/export. Preserve existing user data through verified storage migration; no rewriting formulas that already exist in Rust.
- **D4:** writer/recovery catalogue work continues independently under existing constraints. Candidate machinery stays unreachable from production UI until exact-field/build authorization and safe workflow are certified. No unauthorized merging of open recovery PRs.
- **D5:** requires independently observed FM2013 load/edit/save/reload/restore on authorized disposable copies. No real save or game runtime was used here. No Ctrl+S writer enablement or RCA promotion.
- **D6:** all 27 modules, existing seven-phase behavior and native resource budgets (including entire process tree, 10k/50k/150k/large career and repeated open/close/analysis) must reach parity before retiring Tauri/React; no RAM reduction claims without measurements.

## Verification

Local environment: Linux x86_64, Rust/Cargo 1.100.1, Node 24.22.3, MSVC target std and LLVM resource compiler 19. No hosted workflow dispatched. Linux cross-target compilation and Clippy are source checks only; neither is a linked/executed Windows binary. Synthetic fixture tests are not independent FM certification.


| Check | Result |
|---|---|
| `cargo fmt --all -- --check` | Pass |
| `cargo clippy --locked -p managerhub-desktop-native --all-targets --target x86_64-pc-windows-msvc -- -D warnings` | Pass, including native renderer and test source |
| `cargo clippy --locked -j 1 -p managerhub-desktop-native -p managerhub-save-session -p managerhub-fm-save -p managerhub-domain --all-targets -- -D warnings` | Pass on Linux |
| `cargo test --locked -p managerhub-desktop-native` (included in core run) | 3/3: no-selection/cancellation, tier boundaries, actual synthetic career round trip with all entity kinds, permission isolation, language attachment, club context, both formations, preview/apply/undo/redo/discard and original byte equality |
| `npm ci --no-audit --no-fund` then `npm run check` | Pass: TypeScript check, 475 Vitest, 145 Node tests, Vite build and bundle budgets |
| Existing Tauri host cross-target source check | Inconclusive: `windows` v0.62.2 compiler process SIGKILL, repeated with one build job; no claim of new host acceptance |
| Windows launch, EXE/MSI, actual visual/screen-reader and memory/resource tests | Not run: Linux-only execution environment, no Windows GUI/game runtime |
| D5 writer certification | Not run / blocked on independent authorized game validation |

The first parallel Rust test run hit a transient existing player-library capacity test conflict; the isolated retry and subsequent serial run passed that test. An earlier sequential differential run before npm install lacked workspace symlinks; npm ci resolved the dependency. The final full core run from the initial batch is not claimed here; see the fresh follow-up checks below. Existing ignored resource probes are not skipped acceptance obligations. Artifact symlink and timestamp unit tests rerun after the mechanical compiler-lint cleanup passed 2/2.


## D3 follow-up — GPUI preset editor (MH-03/27, 2026-12-05)

All ten existing FM2013 presets are available in a dedicated Editor-only inspector tab:
six player, one club and three squad operations. The catalogue supplies the target and
English label; the renderer adds Vietnamese labels without duplicating rule definitions.
The selected entity UID and scope are shown before preview. Core validation computes the
record counts (matched, changed, unavailable, unchanged), exact before/after field changes
and revision-bound token. Each preview renders at most 12 field changes per page and
explicitly confirms the complete transaction count; no-op results cannot be applied.
Changing the section/selection or starting another request clears the old UI preview.
Manual edits share the same bounded preview component and apply path. Undo/Redo and
discard use the existing atomic draft history. No writer, auto-match RCA, new database,
dependency or original save modification is introduced.

Verification: all 21 desktop-native/domain tests passed (3 adapter and 18 domain tests,
including the expanded synthetic read/edit/preview/undo/redo/discard flow and exact original
byte equality). The Windows MSVC source check passed with Clippy `-D warnings` on all
native targets. Linux all-target Clippy for desktop-native, domain, save-session and fm-save also passed.
The serial core run also passed all 100 fm-save/save-session unit tests (two opt-in Release resource probes remain ignored) and all 34 save-session differential tests, including preset equivalence and source-byte preservation.
This is not a linked Windows executable or visual acceptance. Mass Edit
and complete field localization remain open; no full module or migration gate is promoted.


## D3 follow-up — GPUI Mass Edit, draft review and field grouping (MH-03/27, 2026-12-05)

The Editor-only navigation provides a dedicated Mass Edit workspace and a separate
applied-draft review. Quick player CA/morale supports either or both fields; the
registry-owned numeric mass fields for player, staff and club are grouped and named
in Vietnamese and English. A filtered scope requires search and/or a valid club UID;
the all-records choice is explicit and excludes name/club filters. Player maximum
age is optional; managed club UID is a convenient explicit scope input. Whole-number
inputs use the canonical field ranges, and aliases, squad number and non-mass
fields are not offered. The authoritative session performs the complete scope and
transaction validation and rejects overflow above its existing 2,048-field limit.
There is no per-record mutation before explicit preview confirmation. The existing
12-field shared preview shows exact changed values and batch counts; no-op and
stale previews cannot apply. Form changes invalidate the displayed preview.

The single-record editor now uses 128 canonical field labels obtained from the
existing browser labels and VI translations, with position abbreviations and
semantic groups. The same presentation catalogue is used for single edit, mass edit,
preset preview and applied draft review. Labels are presentation data only: the
domain registry remains the single admission authority. The review requests only
25 applied changes at a time, showing original → staged. Undo/Redo refresh the page;
mass application stays in the same editor and does not decode the save again.
The only manifest addition is a direct reference to the already-locked workspace
serde dependency for typed UI labels. No new transitive library, database, writer,
or original-file mutation.

Verification: 6/6 native adapter/form/label tests, the existing Mass Edit differential
test (scoped, atomic, no-op and limit invariants), formatting and all-target Clippy
on Linux and Windows MSVC target pass. The synthetic adapter test covers the actual
session mass transaction, original/staged diff, mode isolation, undo/redo/discard and
original byte equality. Previous full 164-test Rust regression was on the preset
merge tree; core rules are unchanged in this batch. Windows link/run, accessibility,
resource measurements, broader editor navigation and certified save acceptance remain open.

## D3 follow-up — GPUI Player Development A/B (MH-06/07, 2026-12-05)

The native player inspector opens a dedicated read-only Player Development
workspace using the existing Rust selection's visible or staged public inputs.
Two independently editable what-if scenarios choose the position, concrete role
and duty from the canonical FM2013 catalogue (including existing VI role labels).
The 1–20 reference level, role score and coverage, familiarity, weight × gap
priorities and bounded per-attribute overrides/locks use the domain's original
rules. Attributes absent from the source cannot be filled in. The 1–40 point
allocator previews exact changes and unused points; applying the proposal only
updates the active hypothesis. Advisory RCA, weights and PA warning appear only
in Editor; none is certified or a feasible CA/training prediction. Results bind
to the selection revision and UID. No scenario action creates a draft, accesses
a writer or re-decodes the active save. The scenario view is cleared on selection
revision changes.

Verification: native adapter tests cover catalogue validity, VI label coverage,
Realism/Editor isolation, allocation totals and original byte equality. The
existing development differential regression verifies staged-public input and
no transactions. Linux and Windows MSVC target Clippy pass. Saved scenario
library, revision-aware restoration/rebase, legacy migration, installed Windows
interaction/visual/resource acceptance and further D3 modules remain open.

## D3 follow-up — GPUI saved development scenarios (MH-06/07, 2026-12-05)

The native development panel now reads the existing source/player-scoped
`managerhub.development-library.v1` records from the same Tauri private
`com.managerhub.desktop/artifacts-v1` directory. The session validates each record,
mode-visible revision, path, size and CAS token. The renderer exposes explicit
named save, restore into A/B, rename, duplicate and confirmed delete (20-record
limit). Restore re-reads the selected record and refuses a stale revision or
changed library. No automatic application or source save mutation. The original
browser schema remains unchanged; typed Rust accessors reuse the canonical
envelope, validation and atomic persistence path.

For an older source revision, the session reviews absolute attribute targets
against the actual present values. Already satisfied targets are removed, higher
targets remain, locks use the current observed values and missing inputs block
a rebased copy. The UI displays the review before allowing an explicitly named
new copy; it never replaces the prior record. The implementation ports the
existing browser absolute-target behavior and does not assume the old baseline.
The existing chrono and dirs packages are referenced directly with locked
versions; the lockfile adds no transitive packages.

Verification: six adapter tests exercise the real request path, named local
storage, conflict rejection, explicit restoration, rename/duplicate/delete,
no draft creation and source byte equality. A rebase unit test covers retained,
satisfied, locked and missing states; the existing native v1 differential test
checks revision and browser-wire compatibility. Linux and Windows-target source
Clippy pass. Browser localStorage import/export, full cross-process installed
storage interoperability, Windows visual/runtime checks and remaining D3 parity
are still unaccepted.

## D3 follow-up — GPUI Squad Planner constraints and saved A/B (MH-11, 2026-12-05)

The native managed-club workspace now exposes independent A/B hypotheses and
the two canonical formations. The user can pin an eligible player to a slot,
unlock, exclude/include a player, reset constraints and switch formation
(explicitly clearing only slot locks). Candidate search requests at most the
existing 60 bounded matches per roster/slot, shown ten at a time. Slot coverage
shows scored/eligible counts; incomplete solutions do not invent assignments.
Same-formation, complete-XI comparisons use the domain comparison result;
different formations are not scored against one another as equivalent roles.
The session validates current-revision club membership and saved-plan shape
before solving. Renderer never supplies player ratings. The accepted A/B inputs
are retained across navigation and same-club mode revisions; changing source or
managed club resets in-memory plans. Revision changes invalidate candidates and
library snapshots, and invalidated constraints can be explicitly cleared.

The saved-plan panel reads, saves or explicitly restores the existing
`managerhub.squad-plans.v1` record with the active A/B key and constraints.
No auto-restore or autosave. Typed accessors use the existing scope digest,
artifact path, canonical validation, atomic file replacement, and a reviewed
raw-record comparison under the session lock. Confirmed Forget deletes only
that saved artifact; the current hypotheses and original save remain unchanged.
Invalid old records fail closed rather than being overwritten. No additional
dependencies, full roster copies, game drafts or writer access.

Verification: 6/6 native adapter tests (slot search, lock and exclude constraints,
forged membership rejection, v1 save/read/restore/forget and conflict handling,
source bytes unchanged); existing native squad projection, staged-position and
saved membership differential tests, and the artifact scope/restart/browser
schema differential test pass. Linux and MSVC-target source Clippy pass.
Installed Windows interaction, cross-process storage interoperability, legacy
migration, tactical/set-piece workbench and remaining D3/D4–D6 acceptance stay open.

## D3 follow-up — GPUI Tactical Lab and Set Piece workbench (MH-07/08/09/10, 2026-12-05)

The managed-club Squad Planner opens a dedicated two-tab tactical workbench
bound to its actual current-revision A/B solutions. Each formation supports
independent possession/defending placements, a native pitch with drag/drop and
accessible slot selection/nudge controls on the canonical 1–19 coordinate
grid, width, tempo, pressing and defensive-line choices. Invalid coordinates
and slots are rejected by the canonical Scenario. The source session validates
every member of a complete XI before the analyzer may emit collective shape and
role findings. An incomplete XI permits manual geometry only, not fictional
diagnostics. The same domain alternatives show exact geometry/instruction
changes, remaining/resolved/introduced cautions, and apply only to the selected
hypothesis; per-plan bounded undo (20 actions) never changes a game draft.
A/B geometry is retained across navigation; formation change resets only the
affected geometry and history.

The six existing corner/free-kick/throw-in attack/defend routines use only
validated XI outfield members and complete observed role evidence. Each of the
three specialist roles has a bounded ranked candidate list, attribute weight
evidence, current assignment and an explicit preferred/automatic choice; the
domain prevents duplicate specialists. Preferences are scoped to plan/routine
and invalidated when a player leaves the XI. The tactical library reuses
`managerhub.tactical-scenarios.v1` in the established source/club filesystem
store; explicit Read/Save/Restore/Forget, reviewed-record comparison under the
session lock, and formation-matching restore. Existing artifacts and original
FM files are never implicitly replaced. No new dependencies.

Verification: 6/6 native tests including canonical point validation, all six
routine requests, forged-XI rejection, incomplete-XI gate, exact v1
save/restore/forget, storage-conflict and formation-mismatch checks, original
byte equality. Tactical and set-piece differential regressions pass. Linux and
MSVC-target all-target Clippy pass. Full core regression was started separately;
installed Windows drag/drop, focus/DPI/visual acceptance, portable artifact
migration/export, persistent specialist preferences, independent real-career
checks and the rest of D3–D6 remain open.

## D3 follow-up — GPUI scouting and recruitment (MH-12, 2026-12-05)

The native career workspace now offers a shortlist of at most 50 canonical
player IDs added from the existing inspected player, with duplicate prevention,
removal, and ten-row paging (including candidate/reference selection). Four
VI/EN sections reuse the selected revision's existing typed scouting service:
observed role coverage, baseline role comparison with optional reference and
weighted/missing attribute evidence, XI contribution by explicit managed-club
or whole-career scope, and managed-club slot need including incumbent,
internal depth, candidate eligibility, hypothetical before/after XI and
candidate depth sensitivity. Missing values stay unknown. Mode or revision
changes invalidate results and refresh the shortlist; new source clears it.
No second save parse, new dependency, hidden Realism data, inferred budget,
or save edit is introduced.

The shortlist library reuses the validated `managerhub.scout-shortlist.v1`
source-bound artifact store. Explicit read/save/replace/restore/confirmed
forget operate on IDs only, with reviewed-content comparison in the serialized
native worker. Cross-process CAS and Browser migration are not yet certified.
Tests exercise all four requests, duplicate/forged ID handling, exact
save/restore, stale save/forget refusal, and original-save byte equality.

Verification: 6/6 native adapter tests; 2/2 scouting differential tests
including 830 decoded comparisons with the TypeScript oracle and staged
public attribute/Realism isolation; v1 artifact scope/restart differential
test; Linux and MSVC-target all-target Clippy. The preceding tactical slice's
full Rust core regression finished with 162 passing and two explicitly ignored
Release resource probes. Installed Windows visual/interaction checks, whole
process resource evidence, independent real careers and remaining D3–D6 gates
remain open.

## D3 follow-up — GPUI Club Planning (MH-13/14/19/21/22/23, 2026-12-05)

A managed-club-only native workbench exposes the four existing Rust planning
models with typed session responses, not JSON reconstruction or a second
career index. Contract runway uses 15 rows per page, observed finance source
level, explicit GBP units, 13/26/52/104/156-week flat wage horizons, known
player wage subtotal versus complete total, missingness, expiry/loan status
and direct canonical player inspection. Transfer scenarios support buy, sell,
renew, loan out and keep, validated candidate search (24 maximum, 8 visible),
bounded numeric fee/wage assumptions with blank distinct from zero, budget
status and before/after XI assignments; no automatic transactions. Youth
pipeline uses observed ages 16–23, two formations, ten-row paging, observed
eligible role/coverage, incumbent gap and direct player profile/development
navigation. Succession and strategy carry the current Squad Planner A/B
constraints into the 1/3/5-year continuity model, with explicit age, optional
wage maximum, role-fit goal, retention reasons, released pins, successor,
future XI and wage missingness. No assumed growth, renewed contracts,
negotiated fee, board reaction or hidden values. Revision/source/club changes
close the workbench; Editor staged values are labeled. No new dependencies.

Verification: 6/6 native adapter tests exercise each of the five typed
requests, invalid offsets/forged candidates and immutable original bytes.
2/2 dual-runtime differential tests cover 3,547 decoded cases (116 runway,
607 search, 1,208 transfer, 692 youth, 924 continuity) and Editor-only staged
finance/contract isolation. Linux and Windows MSVC-target all-target Clippy,
format and diff checks pass. Installed Windows interaction/focus/DPI,
independent real careers, portable planning artifacts, full application
resource measurement and remaining D3–D6 gates stay open.

## D3 follow-up — GPUI Matchday, staff and saved workbench assumptions (MH-15/16/17/18/20/23/24/26, 2026-12-05)

The native managed-club workspace uses the selected actual Squad Planner A/B
constraints and revision for six distinct VI/EN sections. Temporary Plan C
chooses one to three starters from a complete XI, preserves slots or
reorganizes using the canonical engine, and reports incoming players, released
pins, coverage and comparable score delta. Leadership ranks visible
leadership/teamwork and lets the manager choose distinct local captain/vice;
incomplete evidence is shown separately. Training uses a 1–20 benchmark,
paginated team role-gap ranking, individual observed attribute priorities with
the existing seven-tier palette and a link to the player profile. Opposition
search is bounded to 24 clubs (8 per page), excludes the managed club, and
always evaluates the original Realism projection in the selected formation.
The deterministic offline four-perspective staff brief uses actual current
Tactical Lab geometry when available, otherwise explicitly labeled canonical
default geometry; it summarizes cautions, squad depth, youth and contracts.
No predicted fitness, injury, reaction, negotiated result, actual tactics or
match-event decoding is attributed to these models.

Post-match separates the canonical intended XI and provisional save/build
provenance from explicit manual opponent/date/score/shots/possession and
manager notes. Blank numeric fields remain unknown; paired score, range,
calendar and UTF-16 note bounds reuse the existing v1 validation. Preview is
required before saving. The typed native adapter reuses the five existing
`managerhub.football-workbench.v1` record kinds: Plan C, leadership, training,
continuity and review. Each library is limited to 12 snapshots; save is
add-only and token/revision bound under the existing cross-process catalogue
lock. Current records can be explicitly restored, old revisions remain visible
but cannot be restored, and deletion requires explicit confirmation. Restore
recomputes the current plan, not a remembered solution. Continuity criteria
are accessible from Club Planning. New source/revision/club closes the view,
no original-save or automatic draft mutation, no new dependency.

Verification: 7/7 native adapter tests (including the new complete-XI
matchday fixture, every typed request, forged/duplicate absence rejection,
manual review validation, all five library types, exact typed roundtrip,
prior-revision visibility, stale token and mismatched-kind refusal, original
byte equality). Two Matchday differential tests cover 4,294 decoded oracle
comparisons (1,008 contingency, 308 leadership, 288 opponent, 226 search,
1,232 training, 616 review and 616 briefing); one staff briefing and one
workbench scope/revision/token/backup differential test also pass. Linux and
Windows MSVC-target source Clippy, format and diff checks pass. The two
previously ignored Release kernel probes run on 64 MiB disposable fixtures
and pass (not whole-app resource measurements). Native CSV/report export,
portable UI archive migration, season aggregate, actual Windows interaction,
independent real-career validation and remaining D3–D6 gates are open.

## D3 follow-up — GPUI native report CSV export (MH-07/09/10/11/12/20/26/27, 2026-12-05)

Six workbenches now have a shared explicit native save dialog: Squad A/B,
Tactical Lab, Scout shortlist, Development scenarios, Staff Briefing and
manual Match Review. The worker recomputes each bounded report from the exact
current session revision and canonical domain model, with original/staged
provenance and no second career decode. Realism development reports omit
CA/PA fields; Editor reports include their observed availability status.
Incomplete lineups and unobserved values remain blank. Manual observations
are separately labeled, never parsed match events. Native tactical diagnostics
use canonical identifiers, not identical browser presentation prose.

UTF-8 BOM, quoted RFC-style cells, doubled quotes, CRLF and protection from
spreadsheet formula prefixes reuse the browser safety contract. Output is
bounded to 1 MiB and 1,000 rows. The existing staged add-only export service
rejects occupied destinations, non-CSV paths, private application storage,
symlinks and stale revisions; cancelling the picker creates no file. A
successful export reports its row count; no original save write or new
dependency.

Verification: 8/8 native adapter tests, including all six executed export
requests on a complete-XI decoded fixture, UTF-8/row shape, Realism/Editor
isolation, no-clobber and original byte equality. The focused CSV encoding
unit test passes. Linux and Windows MSVC-target all-target Clippy, format
and diff checks pass. Installed Windows save-dialog behavior, physical
Windows visual/resource checks, independent real careers and D3–D6 gates
remain open. No acceptance promotion.

## D3 follow-up — GPUI durable appearance preferences (MH-27, 2026-12-05)

The native app reads the existing `settings-v1/preferences.json` store on a
background worker at startup, before enabling the theme/language controls.
Dark/Light and EN/VI changes are acknowledged before the UI applies them,
including table headings, and survive reopening the app. The existing
Tauri-compatible glass field is preserved without claiming native blur
support. Absent stores use local defaults without writing; conflicts,
malformed records and link failures leave the prior values intact and expose
a reload action. The shared core now takes a fixed-name advisory lock across
cooperating GPUI and Tauri processes in addition to value CAS, so neither
host overwrites a stale preference snapshot. No save selection, decode,
draft transaction or new dependency.

Verification: three focused core preference tests (including cross-host
lock, invalid/link protection and isolation) and nine native adapter tests
including restart with a fresh workspace, malformed/CAS rejection and no
save selection. Linux and Windows MSVC-target all-target Clippy, format
and diff checks pass. Physical Windows theme switching/focus/DPI remains
untested; no module acceptance promotion.

## D3 follow-up — GPUI Save Library and portable inspection archive (MH-01/27, 2026-12-05)

An app-global native Save Library is available with or without an active
career. It uses the existing Tauri-compatible `library-v1` catalogue and
renders ten compact summaries per page with explicit details and confirmed
metadata removal. A user-initiated save captures the already-observed
fingerprint, filename, size, original header and modification timestamp from
the exact selected decode, not a fresh decode or an original file copy.
The additional source header evidence remains internal to Rust (not added
to the existing serialized source DTO). No source paths, draft values or
career records are generated into inspection metadata; historical evidence
does not establish present file validity.

The explicit native JSON picker exports the versioned inspection archive
using the existing staged bounded add-only file service. Import reads only
a bounded regular local JSON file, checks the exact schema and record SHA-256,
reviews new/identical records, refuses conflicting IDs and quota breaches,
and applies only on explicit confirmation with the matching catalogue
token under the existing cross-process lock. Cancel never publishes.
The archive review retains at most one bounded pending archive; does not
change the active session. Existing browser IndexedDB needs an explicit
archive export rather than silent migration.

Verification: 10/10 native adapter tests, including native decoded metadata,
exact header and byte provenance, export no-clobber, cancel, duplicate,
stale token, archive tampering, delete/reimport without a selected save
and original equality; six core inspection library tests pass. The
updated Rust/TypeScript archive integration oracle validates both import
and native-generated export, including Unicode and checksum; read-only
selection regression passes. Linux and Windows MSVC-target strict Clippy,
format and diff checks pass. Installed Windows picker/interaction checks,
real-career validation and the remaining D3–D6 gates remain open. No
acceptance promotion.

## D3 follow-up — GPUI manual Match Review summary (MH-20/26, 2026-12-05)

Reading or modifying the saved Review library now computes a bounded Rust
summary across the twelve available manual snapshots for the same source,
club and Plan A/B, including prior revisions. The result reports distinct
date/opponent groups, ambiguous duplicates, missing scores, scored groups,
wins/draws/losses and goal totals. Entire repeated groups are excluded,
rather than arbitrarily choosing a snapshot; null totals are shown when
nothing is scored. Case, whitespace and NFKC folding follow the existing
TypeScript contract, using the already locked ICU normalizer package with
compiled data (one direct dependency edge, no new locked package or network).
The VI/EN panel is explicitly not a verified season result or match-event
decoder. No read of the original file, auto-created drafts or writer.

Verification: one Rust focused summary test, eight actual TypeScript oracle
cases covering Unicode/full-width, Vietnamese combining marks, Greek case,
invalid dates, ambiguous and missing scores, and 10/10 native adapter tests
including summary after save and across an earlier plan revision. Windows
MSVC-target all-target Clippy, format/diff checks pass. Physical Windows
interaction and all independent career and release acceptance gates remain.

## D3 follow-up — GPUI Player Export Library (MH-03/07/11/27, 2026-12-05)

The global Save Library navigation now includes a distinct Player Export
Library. It opens the existing `player-library-v1` manifest (20 roster
maximum, 20,000 players / 48 MiB per roster) and loads only one explicitly
selected imported roster. The single decoded representation lives in the
worker; 50-row pages, submitted name/club/id search and selected detail
contain only observed export fields and the existing seven attribute tiers.
Close or session changes release it. No CA/PA, private fields, career
merge, edit transaction or implicit CSV requirement. Direct native CSV/HTML
parsing and imported-roster planning remain beyond this slice.

Portable single-roster JSON import checks the typed existing v1 payload,
exact browser-compatible compact envelope and SHA-256, then previews new
or identical metadata; explicit add-only confirmation checks the original
catalogue token. Conflicting records fail closed. Export verifies the exact
stored payload and writes a staged no-clobber JSON archive; no reserialization
changes the existing fingerprint. A legacy incomplete migration stays visible
and blocked until the previous desktop completes it or a user confirms
keeping only copied rosters. Removal requires confirmation. The existing
native JSON/CSV open/save picker logic is now shared, as is bounded regular
JSON reading. No new dependency.

Verification: 11/11 native adapter tests (archive preview/cancel/confirm,
duplicate and stale conflict, Unicode search and 48 attributes, exact
native export, no-clobber, pending migration resolution, close and no
career), 10/10 core player library tests (including 50/50/23 row bound,
retained selected payload, compact archive and corruption/maximum roster
checks), two Rust/TypeScript oracle tests preserving exact archive bytes
and the roster fingerprint, Linux/MSVC-target strict Clippy, format and
diff checks pass. The complete Rust core regression on the prior
`eaad245` merge tree passed 165 tests, two opt-in Release probes ignored
(the latter had previously passed separately). No actual Windows application
resource/interaction or independent career/real writer acceptance.

## D3 follow-up — GPUI Historical Snapshots (MH-03/11/23/27, 2026-12-05)

The Save Library now links to the existing offline FM2013 Historical
Snapshots catalogue. Realism is the initial view, with explicit Editor
selection permitted only with no active career or an Editor career.
Changing the career, closing the panel or changing visibility releases the
worker's selected projection and pending archive; no cross-career player
identity matching or game process access is introduced. Each mode lists up
to ten snapshots, uses a single validated payload plus a small player offset
index (at most 10,000 records), and exposes 50-row name/club/native-ID
searches, selected observed attributes/positions and missing/redacted values.
No actual CA/PA, game-state or roster-completeness claims are made.

Portable archives are exact existing browser v1 bytes (bounded 192 MiB
projection plus envelope). The importer checks the mode-specific header
before the remaining payload, compact JSON, strict record structure,
fingerprint and optimistic catalogue token. Editor previews stream the
stored Realism companion hash; the atomic stage/commit revalidates the
exact paired projection, with the reviewed payload released first. Explicit
preview/confirm adds only; existing records cannot be overwritten. Export
uses the validated existing bytes and no-clobber staging. Uninitialized
mode and incomplete legacy migration require explicit initialization or
partial-finish consent; older browser storage is untouched. Confirmed
removal explicitly describes deletion of both saved mode projections (if
present), never the original source. The compact JSON check is shared with
the previously merged Player Export Library; no new dependencies.

Verification: 12/12 native adapter tests, including active-career Realism
guard, original-byte equality, search/detail, exact export, no-clobber,
cancel/confirm, partial migration and pair removal. Six core historical
integration tests include the maximum projection, actual TypeScript
archive oracle, strict mode/privacy and native indexed archive round trip;
ten focused player library tests and both TypeScript oracle tests still pass. Strict Linux and
Windows MSVC-target Clippy, formatting and diff checks pass. Native raw
capture parsing and historical multi-snapshot comparison are not provided
by this slice, and Windows installed/resource and independent career/writer
acceptance remain open.

## D1 follow-up — local GPUI Windows release build gate (MH-01/27, 2026-12-05)

A separate native candidate stage now selects the locked x64 MSVC Release
Cargo artifact from actual build messages, requires a clean unchanged git
commit/tree and lock/toolchain identities, checks PE32+ GUI headers and
MSVC DLL dependencies, and rejects embedded WebView/Tauri runtime packages.
It stages binary and installer fingerprints, exact manifest, dependency
license inventory and the bundled font OFL; no external publish or signing.
The existing native normal dependency graph contains 378 unique package
versions (including four workspace packages); no Tauri/Wry/WebView2 package.

Build-only NSIS 3.12 is pinned, based on the official
[NSIS reference and release notes](https://nsis.sourceforge.io/Docs/).
The separate per-user installer uses the existing icon, fixed Programs
directory and distinct Windows shortcut/uninstall key. It stages the entire
payload before switching directories, retains the prior payload on failed
promotion, refuses pre-existing unknown/staged/reparse locations, and
never recursively deletes directories or touches the shared career data
root. No file association, elevated execution, forced termination or
automatic installer execution. A failed registration or leftover stage is
an explicit recovery/inspection case, not a successful release. Actual
Windows install/upgrade/uninstall, clean machine DLL availability and
distribution license/signing review remain mandatory.

The Windows smoke validates the outer receipt/manifest/payload hashes and
optionally the exact installed version. It checks the accessible enabled
Open save control, observes process-tree private/working-set samples,
startup p95 estimate, average idle CPU, no browser/Node children or
listening TCP sockets, and graceful process exit. Existing no-save budgets
(1.5 s p95, 200 MiB stable, 350 MiB peak, 1% idle CPU) apply. This is sampled
no-save evidence only, not a comprehensive resource benchmark or proof
of all offline network behavior. The Local CI release profile preserves
all existing stages and adds the native candidate + portable smoke;
actual installed smoke is deliberately separate.

Verification in this Linux workspace: eight new Node tests (PE/DLL
validation, selected graph, exact Cargo artifact receipt, dependency notices,
source stability, installer static scope and non-Windows fail-closed guard),
five existing CI provenance tests, strict targeted lint and manifest format
pass. The actual selected locked Windows normal graph was checked. NSIS,
Windows PowerShell and a linked/running Windows GPUI binary are not present;
the NSIS and smoke sources are **not execution-verified**, and the native
stage correctly returns BLOCKED here. No EXE was staged, shipped or
installed; no resource, accessibility or installer acceptance result.

## D3 follow-up — direct GPUI player file import (MH-03/07/11/27, 2026-12-05)

The native Player Export Library now also accepts explicit regular local
UTF-8 .csv/.tsv and FM-style .html/.htm print exports. Header identity and
attribute aliases are shared with the existing TypeScript parser; CSV
handles BOM, comma/semicolon/tab selection, escaped quotes, embedded
newlines, duplicate columns and masked/invalid observations. HTML uses
the already locked html5ever 0.27 tokenizer in an inert, non-DOM
table reader: no JS, rendering, link/image load or network access. It
selects the largest table (first tie), handles omitted cell/row closing
tags and character entities; active/resource/control content is ignored.
Nested tables and malformed/oversize inputs are rejected rather than
guessed. No Windows browser/WebView is involved in the native import.

Rows normalize as they arrive, with one completed candidate and current
table at most for HTML. Limits: 12 million UTF-16 units / 36 million
UTF-8 bytes, 20,000 players, 160 columns, 64 KiB cell bound, existing
4,096-unit observed text fields and 48 MiB bounded canonical roster
serialization. Input is explicitly selected, identity/size/modification
checked and otherwise untouched. Missing values remain unavailable;
CA/PA-like columns are warned about and never promoted. In addition to
metadata, the VI/EN import preview shows parsed warning counts. The
existing add-only confirm/cancel and catalogue token guard retain the
exact reviewed normalized bytes, not an implicit second source read.
Save/reopen/export use the same portable roster schema, separate from any
selected career. There is one direct dependency edge to an already locked
GPUI dependency; actual native Windows normal package/versions/declared
licenses graph is unchanged at 378 package versions.

Verification: 13 native adapter tests, four player-library integration
tests (five normalized datasets match the actual TypeScript CSV parser;
both HTML datasets also match the actual TypeScript DOMParser in
Chromium; original and native-exported archive round trips; malformed and
20,000/20,001 row bounds), and ten focused player-library core tests.
The Local CI full/release Rust test stage now enables the actual browser
HTML differential on its already installed Chromium. Full web regression:
475 Vitest and 153 Node tests, strict typecheck/lint, formatting and
bundle budgets pass; Linux and MSVC-target Clippy pass. Invalid encoding,
nested and oversized tables fail closed; comprehensive arbitrary HTML
browser-repair behavior is not claimed. Imported-roster analysis beyond
browsing and installed Windows interaction/acceptance remain open.

### D3 follow-up — explicit GPUI historical observation comparison (MH-04)

A selected snapshot-local player may now be kept as a compact validated
observation while the worker releases its full projection before opening
the second snapshot. The second snapshot must be distinct in both ID and
source hash, and compatible with the first mode and fixed FM2013
build/reader/binary profile. The operator explicitly selects a second
player (not an automatic UID join) and confirms both snapshot IDs and
player IDs against the current catalogue token. Changing a selection,
browsing, leaving the panel or changing mode/career invalidates the
comparison. Catalogue changes reject stale confirmations. Nothing is
persisted by the comparison.

The VI/EN panel presents both independently selected records and the
caller-declared career and capture labels, warns about differing career
labels, and states that identity, lineage, chronology and actual player
development are unverified. Attributes and positions show the signed
second-minus-first differences, comparable counts and em dashes for
unknown/redacted fields (including zero-valued position familiarity as
a valid observation). Realism never reveals Editor values. TypeScript
domain oracle differentials cover explicit independent UIDs, same-UID
manual pairing, positive/negative/zero differences, missing positions,
and complete Realism redaction. No raw capture reader, game writer,
installed Windows or actual career acceptance is claimed by this slice.

A concurrent historical integration run also exposed a transient
close-only catalogue lock conflict while other tests spawned Node
fixture generators. The shared lock now explicitly unlocks before
descriptor close (the isolated fixture writer already used this
pattern); a deterministic Unix duplicated-descriptor regression
proves release while an inherited descriptor remains open, with
separately opened competing writers still rejected. No writer gate
or storage conflict/CAS rule was relaxed.

### D3 follow-up — GPUI imported roster role ranking and evidence (MH-09/12)

Baseline `main@0780b7a9aecfd2d3ffc37f7cbf6fa546ffc920ac`. The Player
Export Library now offers an explicit role ranking across all matches in
one selected imported roster. The existing ten baseline role profiles and
`managerhub-domain::roles::{baseline_role_fit, analyze_roles}` are the
single scoring authority; no new model or scoring dependencies. Sorting is
score descending, weighted coverage descending, then original source row;
unknown scores remain visible after scored players (not a zero score).
Search, clear ranking, pagination and selection stay on the same validated
roster. The worker retains just one order of at most 20,000 row indices and
compact scores for the current normalized query/role; a changed query, role,
plain browsing, catalogue token, roster or career releases the order. No
second dataset or extra source read is needed. Each response exposes at
most 50 rows, and the selected detail exposes only ten role results.

The VI/EN native detail separates Attributes from Role Analysis. A role's
explanation presents the observed 1–20 values, model weights, and missing
attributes, using the existing labels. The reference weights are explicitly
FM2013; a local export does not verify the source edition, native position
familiarity, eligibility, actual CA/PA, or match outcomes. The 65% weighted
coverage threshold is enforced by the existing engine. No role-based
analysis changes the source, applies edits, joins imported identities to
a decoded career or produces transfer advice. No storage/schema/lockfile
changes. The catalogue CAS boundary still rejects stale selections; the
native view drops stale rankings when the worker reports conflict/staleness.

Verification (Linux x86_64, Rust/Cargo 1.100.1, Node 24.22.3; implementation
and test tree before this documentation update
`67d2982ac23ea7b3ce016241eb6d0c30cee6f575`): strict Linux and Windows MSVC
target Clippy, format/diff checks, 475 Vitest and 153 Node tests, Vite build
and bundle budgets pass. Added tests for all ten role scores, evidence,
missingness and ranking against the actual TypeScript role engine (full and
partial observations), 123-row tie/unknown pagination, empty searches,
invalid role/offset, cleared rank, 20,000 fully observed rows and sparse
20,000-row imports, adapter details and stale catalogue rejection. Source
bytes and portable archive export remain unchanged.

A temporary Debug core-only synthetic probe with 20,000 rows and all seven
advanced-forward input attributes (values 1–20) measured a plain 50-row
page at 0.53 ms, first ranked page at 58.0 ms, cached last page at 0.029 ms,
and clearing ranking at 0.25 ms. Sampled Linux process RSS was 29,748 KiB
at all four points after opening the roster. This is one local observation,
not p95, peak memory, representative career decode, or the installed-app
D6 budget. The transient probe was removed; no production evidence code.
Windows GUI/keyboard/DPI/theme verification, installed release/upgrade,
independent game certification and other imported-roster planning parity
remain open. No module, stage or writer acceptance is promoted.

The full serial regression command
`cargo test --locked -j 2 -p managerhub-desktop-native -p managerhub-save-session -p managerhub-fm-save -p managerhub-domain -- --test-threads=1`
completed successfully (exit 0) on the implementation/test tree above;
14 native adapter and 102 save-session library tests passed, with the two
pre-existing opt-in resource probes ignored. All integration and domain
suites also completed successfully; no independent Windows run was made.

### D4 follow-up — GPUI read-only startup recovery inventory (MH-01/03/05/27)

Baseline `main@89353b4cad2b3cab11340e8fc36b6223a74870c1`.
Port the existing reviewed read-only observation core from PR #149
(`9994703f1d09de2953c130da9d122066fbdf28c5`) to the owner-selected GPUI
host; do not merge its outdated Tauri host changes. The native workspace
derives the reserved `save-recovery-v1` namespace from the existing
app-local artifact root, not a renderer parameter. A single app-global
monitor starts on window creation; its metadata observation runs on the
background executor, independently of the career workspace lock and the
preference read. The Save Library displays localized VI/EN status and a
single-flight manual refresh, including interrupted/blocked, missing,
empty and unverified retained evidence. It explicitly warns that absence
of entries cannot prove the original save is safe.

The observer never creates the namespace, reads payloads, traverses entry
directories, deletes evidence, opens a transaction, interprets recovery
authority, or restores/writes an original. It bounds ancestor inspection
to 64 and direct entries to 32, rejects links/reparse points and special
entries, and checks two sorted metadata snapshots plus directory identity.
Only status, bounded count or typed failure reason reaches the renderer;
no filenames or paths are shown. This is a best-effort filesystem
observation, not a race-proof security boundary, guaranteed deadline for
OS metadata calls, durable catalogue, or recovery certification. The
test-only candidate/transaction/restore gates remain unchanged; no new
dependencies, storage format, or runtime writer are introduced.

Verification on Linux x86_64, pinned Rust 1.100.1, implementation/test
tree `1e7e3e2eb56881f4917cce7b6a8f115fc71cdb81`: 111 save-session
library tests passed, two pre-existing opt-in probes ignored, including
nine inventory tests (absence without creation, empty/retained evidence,
entry limit, malformed namespace, links and special entries, changed
metadata/root identity, single-flight/drop, bounded path-free status).
All 14 native adapter tests passed. Strict Linux four-crate and Windows
MSVC native all-target Clippy, format and diff checks pass. No Windows execution, installed UI,
app-private namespace ACL, real-save recovery or resource certification.
No D4/D5 acceptance or production writer enablement.

### D3 follow-up — GPUI same-export XI planning and recruitment trial (MH-11/12)

Baseline `main@a7858f2c1ffa80d30f7ab3a248776a2a6defe48f`. Player
Export Library now separates the Players and XI Planning sections. Inspect
an imported player and explicitly compare the best XI of the entire
selected export with and without that player (4-3-3 or 4-2-3-1). The
operator can instead choose an exact observed Club group from an inspected
record, select an outside candidate from that same export and explicitly
reoptimize the club XI before/after adding them. This is observed-string
grouping, not a native club identity, membership/transfer authorization
or a verified complete roster. An unknown club, already-in-group player,
incomplete XI, insufficient attributes and unsupported declared positions
are handled without invented values.

Both calculations use the existing Rust `squad::Optimizer`,
`declared_positions`, shared formation/role catalogues and
`recruitment::{contribution, club_scenario}`; no new formulas or duplicate
scoring model. Each optimizer receives references to existing observations,
keeps only transient scored rows and is dropped before the second solve.
The response has at most 22 assignments, 22 slot coverage diagnostics and
compact summaries. The VI/EN panel shows selected candidate, scenario,
formation, status, comparative average role-fit points and changed slots
only where the canonical comparison provides them. A complete solution
uses each player at most once and at least 65% weighted role coverage.
An incomplete solution shows scored/declared-position counts by slot,
not an invented partial XI. No match prediction, CA/PA, fees, wages,
fitness or registration claims; no source writes. The native worker
checks roster ID, catalogue token and current explicitly inspected player,
then rechecks the token after computation. Browsing, switching candidate,
formation/club, closing, leaving the planning section or changing the
source invalidates the result; no extra persistence or schema changes.

Verification on Linux x86_64, Rust/Cargo 1.100.1, implementation/test
tree `8688808124aa9c10ad0ede0e2554d58201faaae9`: 18 scenarios through
real portable archives exactly match existing TypeScript recruitment and
XI results (identity, assignment, coverage to 1e-12, nulls, reason, status,
same-export grouping and both formations). Max 20,000-row fixture with
48 attributes exercises both unique-XI solutions, bounded result
(<16 KiB for fixture names), and unchanged source. Portable archives
remain byte-identical. Adapter regression covers stale token, invalid or
changed selection, closed roster and external catalogue modification. All 15 native adapter,
111 save-session library and seven player-library integration tests passed;
two existing opt-in resource probes remain ignored. Strict Linux four-crate/native all-target Windows MSVC Clippy, format and
diff, web typecheck/lint/build/bundle budgets and 475 Vitest + 153 Node
tests pass. A temporary Debug core-only probe on the max full fixture
measured two sequential XI solves in 361 ms after opening the roster.
Sampled Linux process RSS 128,216 KiB before and 128,228 KiB afterward
(+12 KiB), not peak memory nor an installed app budget. Probe removed.
Installed GPUI Windows UI/keyboard/DPI, real-career acceptance,
shortlist storage/migration, per-slot external candidate/depth comparison
and other imported-roster planning parity remain open. No D3/D5/D6
acceptance promotion, no runtime writer, no paid hosted CI.

### D3 follow-up — GPUI imported scouting shortlist and portable backup (MH-12)

Baseline `main@784562893bb099f7466a8b61e38dad1ef5d624cc`.
Player Export Library now has a third, VI/EN Scouting Shortlist section.
An inspected player can be added or removed from Players or Shortlist.
The worker owns at most 50 ordered unique row IDs, scoped to exactly the
opened roster and catalogue token. The shortlist displays identity, declared
position/club and best observed FM2013 baseline role, score and coverage.
Compare all candidates in one chosen baseline role with an optional
same-export reference (including a non-shortlisted player). Score/coverage
and stable shortlist-order ties reuse the existing role engine; weighted
coverage below 65% suppresses score, and both sides need a score for
a signed point difference. Candidate and reference evidence and missing
attributes are visible. Lists are paged ten rows at a time. No CA/PA,
transfer fee, wage, native positional familiarity or signing verdict
is inferred from export attributes.

Explicit Save, Restore and two-step Forget use the existing compact
`managerhub.scout-shortlist.v1` inner contract; only roster SHA-256,
timestamp and row IDs are persisted in a separate
`artifacts-v1/scout-export-<digest>.json` scope. The browser-compatible
hash is calculated from borrowed original compact JSON fields, with a
24,000,000-byte payload limit. New direct CSV/TSV/HTML imports stream
attribute keys in header order so the same browser-normalized dataset
has the same fingerprint. Existing stored roster/archive bytes are
never rewritten; earlier native-import archives with sorted attribute
keys retain their original identity and may differ from a separate
browser import of the original file. Noncompact legacy or oversized
fingerprint payloads support temporary shortlist and CSV only, with
persistence explicitly disabled rather than guessing source binding.
No automatic restoration, no fallback write on corrupt storage.

The user can export a provisional formula-safe quoted CSV with BOM,
and export the exact saved v1 shortlist backup for browser portability.
Backup review validates envelope, SHA-256, schema, time, exact roster
binding, unique membership and bounded size. Review distinguishes
available, identical and conflicting local records. Explicit confirmation
uses the reviewed hash and add-only publication; a concurrent save,
wrong hash, cancellation, stale catalogue or another worker roster action
invalidates or rejects confirmation. Import creates only the saved
record; Restore is a separate operation. CAS checks protect Save and
Forget. The bounded file export helper refuses existing destinations and
managed private paths. There is no duplication of the decoded roster,
no save-file or Editor mutation, and no new dependency or hosted CI.

Verification on Linux x86_64, implementation/test tree
`04a5e33e1acf5547fd10cf21415a73ab1f0bcff8`: three imported-shortlist integration tests (including
53-row TypeScript oracle, exact v1 record/CSV/backup/score evidence,
direct-file hash, 50 cap, invalid IDs, duplicate/backups, conflicts,
concurrent save, corruption, stale source, noncompact legacy fallback),
seven player-library integration tests, 111 save-session library tests
(two existing opt-in probes ignored), and 15 native adapter tests pass.
Direct import oracle now also compares exact browser dataset property
order for all five input fixtures. Strict Linux four-crate and Windows
MSVC native all-target Clippy, Rust format and diff checks, web lint,
typecheck, 475 Vitest + 153 Node tests, build and bundle budgets pass.
The pre-existing needless spread in the planning oracle was removed
to satisfy strict lint without changing its fixture data. Installed
Windows UI/keyboard/DPI/resource acceptance, independent real-career
certification, same-export slot/depth external-candidate comparison
and broader imported-roster planning parity remain open; no D3/D5/D6
or module acceptance promotion, and no runtime writer.

### D3 follow-up — GPUI imported shortlist slot need and depth (MH-12)

Baseline `main@9d26116e94ee345c9eb5acf86b52d497f37a42bb`.
The existing imported roster Scouting Shortlist now has two compact
subsections: Shortlist & Roles and Slot & Depth. Select an observed club
from an inspected player in the same export, a supported formation
(4-3-3 or 4-2-3-1), and one canonical formation slot. Compare current
shortlist members (at most 50 unique IDs) against that slot's incumbent.
The worker obtains membership from the exact observed Club string,
checks declared-position eligibility and applies the shared FM2013
baseline role weighting at ≥65% weighted attribute coverage. Unknown
club/position, already-in-club, unsupported position, missing attributes
and missing club are explicit states; missing fields are not imputed.
Candidate evidence and missing fields are collapsible. Native score
ties use the existing deterministic name/ID ordering, not JS host-locale
collation (these may differ in display order only).

The worker computes a best observed club XI, the best XI excluding
the baseline slot incumbent, and (for one eligible shortlisted outside
candidate only) the best XI with that candidate and the **same** incumbent
excluded. Three solves run sequentially over borrowed player records;
the existing Rust optimizer enforces one player per slot, unique
assignments and declared eligibility. The scope-specific adapter shares
slot eligibility, scoring and evidence projection with decoded-career
scouting; both reuse the domain slot-depth, candidate-depth and
comparison functions. Incomplete baseline: no incumbent, incumbent
delta or depth trial. Incomplete internal XI: the candidate may complete
the XI, but no numeric improvement or changed-slot count is claimed.
Complete internal and trial XIs: differences use the same formation,
average role-fit points and actual changed slots. A versatile candidate
can be selected in a different slot after full-XI reoptimization.
This is a hypothetical attribute-only model, not verified club needs,
actual CA/PA, transfer eligibility, fees, wages, availability or a
recommendation to sign.

The VI/EN screen exposes the club group, formation, slot, baseline,
incumbent, internal replacement, candidate assignment, all comparison
statuses and metrics, optional XI/slot coverage details, and candidates
paged ten at a time. A trial must reference a current shortlist ID;
invalid slot, blank club, out-of-shortlist trial or stale catalogue
token fails closed. Input changes, other roster actions, shortlist
mutations, tab/source changes and close invalidate the result. There is
no additional persistent data, no source duplication, no file mutation,
no new dependency or career/Editor access.

Verification on Linux x86_64, implementation/test tree
`2f9c5a00d4dd0f552352804792f4bba70289ab4c`: 16 actual Rust imported
slot/depth scenarios match the TypeScript oracle (identity, score,
coverage to 1e-12, statuses, nulls, evidence, full assignments, diagnostics
and point deltas). Covers 50-candidate cap, complete baseline in both
formations, empty shortlist, missing club, incomplete XIs, wrong
position, sparse attributes, ties, excluded incumbent and versatile
candidate reassignment to another slot. Seven player-library and three
shortlist integration tests, one slot-depth integration test, 111
save-session library tests (two existing opt-in probes ignored),
15 native adapter tests and two decoded scouting differential tests
(830 synthetic decoded fixture outputs, not an independent real-career
corpus) pass. Strict Linux four-crate and native Windows MSVC all-target
Clippy, Rust format/diff, web lint/typecheck, 475 Vitest + 153 Node tests,
build and bundle budgets pass. No paid hosted CI.

The 20,000-player / 48-attribute fixture verifies three complete unique
XIs (19,999 observed club members plus one outside candidate), incumbent
excluded in both depth XIs and unchanged source. A temporary Debug
core-only Linux probe measured 876.6 ms for the complete shortlist-depth
action after opening the roster, with sampled process RSS 122,744 KiB
before and after, and 12,191-byte serialized slot result. This is one
fixture sample, not peak memory, installed-app startup or Windows
resource acceptance. The temporary probe was removed. Installed Windows
UI/keyboard/DPI/visual/resource acceptance, independent real-career
certification and broader imported planning/27-module parity remain
open. No D3/D5/D6 or full module acceptance promotion and no runtime writer.

### D3 follow-up — GPUI imported constrained Squad A/B and saved plans (MH-11)

Baseline `main@4c39d6096ae984fd6e34e76b54d369afd8b933d8`.
The imported Player Library now has a separate VI/EN Squad A/B section.
Both independent drafts use the entire observed export, not inferred
current-club membership or decoded career data. Choose 4-3-3 or 4-2-3-1
per draft; inspect a player in Players (search/paged ranking) and select
a canonical formation slot to pin them. Declared-position mismatch
disables the pin and explains why; the selected slot's role score and
coverage expose missingness. Moving a pin removes that player's earlier
pin/exclusion; excluding removes a pin. Unpin, include again, clear
active constraints and switch plans independently. Changing formation
clears only that draft's pins; exclusions remain. Exclusion rows are
paged 20 at a time. Editing either plan invalidates the current result.
The worker validates both plans' bounded IDs, membership, unique pins,
exclusion conflicts and canonical slots under the original catalogue
token/lock, then invokes the existing domain optimizer twice sequentially
over the same borrowed roster. Results contain up to 11 unique
assignments per XI, coverage and scored/eligible counts; incomplete
solutions contain diagnostics but no fabricated partial XI. Same complete
formation only: B−A role fit, changed slots and incoming players; across
formations display separate selection/coverage without like-for-like deltas.
No CA/PA, transfer value, fitness or expected-match-performance claim.

Explicit save/update, restore and confirmed forget now use the existing
`managerhub.squad-plans.v1` record and exact browser imported-dataset
SHA-256 (reuse the opened roster's existing fingerprint; no reserialization
or second decoded roster). Private `squad-export-{digest}.json` separates
imported plans from native career artifacts. Record stores only formation,
IDs, active draft and timestamp; no copied players, attributes or save
bytes. Read status does not auto-restore; restore replaces both drafts
and projects names only for constrained IDs, then requires reoptimization.
Forget leaves current drafts untouched. Saved records use the existing
12,000-byte bound, strict scope/position/ID/timestamp validation and atomic
app-private replacement with compare-and-swap against the reviewed raw
record. A corrupt, stale or foreign record cannot be overwritten or
restored; the save is unavailable when the source exceeds the existing
24,000,000-byte digest limit. Infeasible but structurally valid (e.g.
sparse-attribute) drafts remain saveable. UI describes unsaved draft
loss on close and shows blocked storage states. No runtime save writer,
new dependency, alternate optimizer or paid hosted CI.

Verification on Linux x86_64, implementation/test tree
`91e521a1e142e8de5752000c184d334650e49559`: twelve actual Rust constrained
A/B cases match the canonical TypeScript optimizer/comparison (coverage
tolerance 1e-12 only), including both formations, same/different
formations, pins, exclusion, sparse or undeclared position, and
incomplete XIs. Invalid/duplicate/foreign IDs, stale slots, pin/exclusion
conflicts, stale catalogue, and 20,000 exclusions are rejected or
handled explicitly as appropriate. The real native v1 saved A/B record
is accepted by the browser codec and rejected on a different dataset.
Tests cover explicit restore, active draft, name projection, stale
compare-and-swap, a corrupt record left unchanged, and confirmed forget.
The existing 20,000-player / 48-attribute fixture additionally verifies
two complete unique XIs with the requested pin/exclusion, both fully
excluded XIs incomplete, bounded serialized results (<16 KiB), and
unchanged source/archive. Seven player-library integration tests, 111
save-session library tests (two pre-existing opt-in probes ignored),
three imported-shortlist and one slot-depth integrations, three decoded
squad differential tests and one native artifact differential test,
15 native adapter tests, strict four-crate Linux and Windows MSVC
all-target Clippy, Rust format/diff, web lint/typecheck, 475 Vitest and
153 Node tests, build and bundle budgets pass. The source checks are not
a live installed Windows UI/DPI/keyboard/resource measurement or
independent real-career certification. Portable imported-plan backup/CSV,
in-slot candidate discovery, observed-club A/B scope, rotation/match
constraints and remaining 27-module parity are open. No D3/D5/D6 or
full-module acceptance promotion.

### D3 follow-up — GPUI imported Squad A/B portable files and slot candidates (MH-11)

Baseline `main@e6d126411ea57b6c2eba00e1dddf598f89cb9ab5`.
The same-export A/B workbench now exposes direct slot-candidate discovery
without changing the shared dataset or requiring a trip to Players.
Select a canonical formation slot, expand the compact candidate section,
and search the observed name, club, position or source-row ID. Candidates
require declared position eligibility and at least 65% weighted role
attribute coverage under the existing FM2013 role model. The worker uses
the original catalogue guard and the same domain candidate scorer as
decoded squads; it scans the borrowed roster and maintains at most 60
ordered candidates (score descending, deterministic name/ID tie order;
host-locale JS display ties may differ). Report declared-position and
scored-match totals separately. UI pages ten rows, labels coverage and
current constraints, and pins/moves/includes via the existing plan
mutation; inactive formation/slot/source results are invalidated.
An unscored player is not assigned a fabricated score. No candidate
lookup narrows the optimizer's entire-export player pool.

The explicit Export A/B CSV dialog captures both current plans and
rechecks the roster ID/token and constraints, then solves both XIs under
the catalogue guard. Both imported and decoded reports share the exact
22-row CSV formatter and formula neutralization (BOM, CRLF, escaped
cells). Incomplete XIs have slots but no fabricated player/score/coverage.
Source is labelled game_export (provisional); only observed attributes,
not CA/PA, hidden fields, or predicted match outcomes. Export remains
available when the dataset cannot produce a portable fingerprint. The
existing add-only file writer denies app-private destinations and
existing targets.

Explicit export of the saved A/B preferences creates the canonical
`managerhub.user-artifact-archive.v1` squad_plans envelope with SHA-256
over the exact reviewed v1 record. This shares the envelope codec and
file writer with imported scouting and review codec with decoded
artifacts. Backups contain only the saved preference record and are
bounded to 24,512 bytes. Review validates envelope kind/hash, dataset
fingerprint, constraints and timestamp, and shows active draft, saved
time, pin/exclusion counts and available/identical/conflict status.
Only available reviews can be confirmed; confirmation consumes the
exact reviewed bytes, acquires catalogue then private artifact lock,
and creates a missing record atomically (never overwrites). All other
worker actions cancel the pending review; edits and tab changes hide it.
Import does not replace unsaved A/B drafts: Restore both plans remains
explicit. Malformed, foreign, cancelled, stale and blocked records
fail closed. No career reader/writer, duplicated optimization model or
new dependency.

Verification on Linux x86_64, implementation/test tree
`0045509f250a5c3c3ddae5101ff957e6559ff9fb`: ten actual Rust slot candidate
search outputs match the TypeScript oracle (coverage tolerance 1e-12),
including both formations, observed club and position matching, sparse
and unsupported positions, no results and formula-like name. A complete/
incomplete A/B report matches the browser CSV byte-for-byte and neutralizes
a formula-like player name. Native backup accepted by the browser
envelope and exact-dataset codec, browser archive reviewed and imported
in Rust, including identical/conflict, stale SHA, corrupt hash, foreign
scope, cancellation, create-between-review-and-confirm, add-only file
export, and ignored unrelated-action review. The existing full-attribute
20,000-player fixture verifies a bounded top-60 projection with explicit
total and <32 KiB serialized candidate response on that fixture.
Seven player-library integration tests, three imported-shortlist, one
imported slot-depth, 111 save-session library tests (two existing opt-in
probes ignored), three decoded squad differential and one native artifact
differential test, 15 adapter tests, strict four-crate Linux and Windows
MSVC all-target Clippy, Rust format/diff, web lint/typecheck, 475 Vitest
and 153 Node tests, build and bundle budgets pass. No paid hosted CI.
Observed-club A/B scope, rotation/match constraints, installed Windows
interaction/DPI/performance acceptance and independent real-career
verification remain open. No D3/D5/D6 or full-module acceptance promotion.

## D3 follow-up — GPUI imported Squad A/B observed club scope (MH-11)

The imported A/B workspace can use the entire export or the inspected player's
exact observed Club field. The same two formations, independent A/B constraints,
role-fit scoring and in-slot candidate search operate over that scope. A filtered
iterator reuses the opened Rust roster; no secondary player store, cloned dataset,
or club membership/transfer inference. Invalid/unknown club labels and pins or
exclusions outside the current group are rejected before either XI is solved.
Sparse and incomplete XIs still carry no fabricated lineup or comparable score.
The worker's source/catalogue token and UI's result/candidate scope guards remain
in effect.

A small, independently tested draft model parks the whole-export pair and restores
it when returning from a club. The most recent club pair is temporary and can be
resumed; switching to a different club explicitly replaces that temporary pair,
with a visible VI/EN warning. Scope changes clear old results, selections and
backup review. The existing v1 browser-compatible saved preference/backup remains
whole-export only, with no format change and no implicit save from a club.
Club A/B CSV uses the shared report exporter with the exact scope and provisional
observed-membership disclaimer. The file picker rechecks both the plans and scope;
the original file is never edited and existing output files are never overwritten.

Verification: implementation/test tree
`bfc6a12183a8d1201965446442f219a961480c35`. Sixteen A/B and fifteen slot-candidate
TypeScript differential cases (including four scoped A/B and five scoped search
cases), club CSV byte parity apart from the explicit scope/disclaimer, unchanged
whole-export CSV/portable v1 record, and validation of foreign pins/exclusions,
case-sensitive/absent/blank scope. The full-attribute 20,000-player fixture
also verifies the exact 19,999-player Home group, outsider exclusion rejection,
a valid constrained unique XI and bounded candidate projection. The headless
draft-model test and scoped workspace adapter checks run on Linux.
Seven player-library, three shortlist, one slot-depth, 111 save-session library
tests (two opt-in probes ignored), 16 desktop adapter/model tests, three decoded
squad and one artifact differential test pass. An initial concurrent all-34
differential run was stopped by the host (SIGKILL); the relevant four cases were
rerun sequentially and passed instead. Strict Linux and Windows MSVC all-target
Clippy, formatting/diff, web lint/typecheck, 475 Vitest and 153 Node tests, build
and bundle budgets pass. No hosted CI. Rotation/match constraints, installed
Windows UI/runtime/DPI/performance and independent real-career/writer
certification remain open. No full module or migration gate is promoted.

## D3 follow-up — GPUI explicit whole-XI rest scenario (MH-11)

Both native decoded-career and imported Squad Planner surfaces share a localized
"Rest all XI A starters in B" action. It accepts only a complete unique source XI,
shows the number of additional B exclusions, adds only missing IDs from A, keeps
A unchanged and preserves B's formation, existing exclusions and compatible pins.
If any A starter is pinned in B, if the source XI is incomplete/non-unique, or if
the union exceeds the existing exclusion limit, the action is disabled with a
specific explanation. Neither constraints nor incomplete results are relaxed.
An already excluded XI is a no-op. The existing canonical Rust plan validation
and optimizer re-evaluate both scenarios on the same source; imported club scope
is preserved. No new storage or IPC format, roster copy, save mutation or inference
of fitness, medical status, workload, registration or opponent availability.
This is an explicit full-turnover hypothetical, not scheduled rotation minutes
or a prediction of match performance.

Verification on implementation/test tree
`da26ca970b13d40b920b440b7649c2ce6d9369bf`: three new Rust domain scenarios
cover disjoint complete XIs with 22 players, insufficient depth, retained locks
and prior exclusions, repeat/no-op, conflicting pins, incomplete/duplicate source,
exact capacity boundary and retained target formation. Actual imported roster
tests exercise full-export disjoint alternatives and an incomplete exact-club
alternative; 16 A/B, 15 candidate and 18 contribution/trial oracles remain
unchanged, plus 20,000-player fixture. Existing full optimizer TypeScript parity,
16 native adapter/model tests, seven player-library tests, three decoded squad
differential tests, Linux and Windows MSVC
all-target Clippy, formatting/diff pass. No hosted CI; final Windows interaction,
match-specific availability/registration, opponent/scheduled rotation constraints,
and independent real-career certification remain pending; no acceptance promotion.

## D3 follow-up — GPUI reserve depth and distinct simultaneous cover (MH-11/17)

A new read-only Reserve Depth view is available for the selected Matchday A/B
plan of the managed decoded club and for imported whole-export/exact-observed-
club A/B drafts. The imported report opens as a focused subview, not another
long section below the two XIs. Both reuse one localized GPUI panel and the
same Rust computation. A fresh complete XI from the canonical optimizer is
required. Exclude all its starters and explicit plan exclusions before scoring;
slot eligibility and the existing FM2013 role-fit/coverage rule are unchanged.
Each of eleven rows displays the starter, declared-position count, scored
reserve count, and up to three ranked reserve IDs/names with score and observed
attribute coverage. If the XI is incomplete, report no depth rather than a
fabricated baseline. Editor uses applied visible values; Realism uses source.

Independent slot rankings are not a simultaneous bench selection: one
versatile player may appear in several rows. The report distinguishes
distinct eligible/scored reserve identities, slots with any scored option,
and exact maximum simultaneous coverage with no duplicated player. A streaming
builder retains at most eleven ranked edges per slot for maximum-cardinality
matching, then returns only three options per row. This truncation is exact for
cardinality: with at most eleven slots, a discarded edge in any feasible
matching can be replaced by a retained player not occupying the other ten
slots. Tie ordering is score descending then name/ID. The actual roster is
borrowed, not cloned; the builder uses at most 121 scored candidates plus the
eleven starters and existing exclusion references. No persistent bench/team,
record format, data writer, external dependency, fitness/healthy/registration
claim, or substitution outcome forecast is introduced. Formation/plan/scope
changes and stale catalogue/session revisions invalidate reports.

Verification (implementation/test tree
`dfb724bed56f6d7a68bafc5b36610ee451194dc7`):
four new domain tests (including 64 independent exhaustive-mask oracle graphs,
20,000 versatile candidates, distinct maximum coverage, sparse/missing fields,
incomplete/stale baseline and reallocation), 32 actual Rust imported A/B
reserve reports matching browser role fit and independent exact-mask reference,
20,000-player observed club fixture and <16 KiB serialized report on that fixture.
Existing 16 A/B, 15 slot-candidate, 18 contribution/trial, imported portfolio and
portable codecs pass. Seven imported library, three shortlist, one slot-depth,
111 save-session unit tests (two opt-in ignored), 16 desktop adapters, optimizer
parity and three rotation tests pass. Both decoded Matchday differential cases
pass (4,294 existing oracle outputs, plus staged reserve position reallocation,
stale revision rejection, undo, Realism isolation, and exact original bytes).
Linux and Windows MSVC all-target Clippy, format/diff checks, 475 Vitest +
153 Node, web lint/typecheck/build/bundle budgets pass. No paid hosted CI.
Installed Windows UI/accessibility/resource and real-career acceptance remain
open; manager-selected substitute preview, verified fatigue/registration,
opposition-aware scheduling and certified original-save writer remain pending.
No module or migration acceptance is promoted.

### D3 follow-up — GPUI direct reserve substitution trial (MH-11/17)

From a scored reserve option in the native Matchday Reserve Depth or imported
Squad A/B focused view, a VI/EN "Try replacement" action obtains a fresh
source-bound baseline, temporarily excludes the outgoing starter, pins the
chosen reserve to that exact slot and retains the other ten assignments.
The shared Rust optimizer re-evaluates the XI, then the existing contingency
comparison supplies the outgoing/incoming identities, changed-slot count,
mean role-fit difference, any temporarily released pin, and complete XI.
Back returns to the same depth report. Plan A/B drafts and saved records remain
unchanged; the action is a read-only trial, not a confirmed substitution.

The decoded session uses the current revision, managed-club identity and
Realism/Editor projection. Imported planning validates catalogue token,
exact dataset, active plan and observed club scope. Both reject unknown or
foreign identities, starters, explicit exclusions, unscored or position-
ineligible candidates, invalid slots, and impossible temporary constraints.
An incomplete baseline yields no trial, not a fabricated lineup; source or
plan transitions discard stale results. No additional roster store, file
format, writer, dependencies, actual registration/fitness evidence, match
events, or outcome predictions are introduced.

Verification (implementation/test tree `08aa59faf97636376672561d2ea82fafef24cf3e`): two new domain tests
cover both formations, exactly one slot, original-plan preservation, malformed
or incompatible baselines and exclusion overflow. All 236 direct reserve
trials for the 32 imported depth cases match independently reconstructed
TypeScript optimized plans, complete reports and exact identities; invalid
scope, candidate, stale catalogue and incomplete adapter paths are tested.
Decoded Matchday tests cover revision rejection, draft preview/apply,
Realism restoration, Undo, released pins and original SHA preservation;
the existing 4,294-result TypeScript Matchday differential still passes.
Seven player-library, 111 save-session unit (two opt-in ignored), three
shortlist, one slot-depth, 16 desktop adapter tests, four reserve-depth,
three rotation and one squad optimizer parity test pass. Strict Linux and
Windows MSVC all-target Clippy passes. npm lint, check (475 Vitest + 153 Node tests, web build and bundle budgets) pass. Installed Windows UI/resource checks,
verified real-career/registration/availability acceptance, broader workload
and opponent planning, and full MH-11/17 acceptance remain open; no acceptance
promotion or original-save writer activation.

### D3 follow-up — GPUI hypothetical opposition lane comparisons (MH-11/16/17)

B02, B03, B04 and B08: compare the selected managed-club A/B plan with an
explicitly chosen 4-3-3 or 4-2-3-1 hypothesis for another observed club.
Both XIs use the shared FM2013 role/position optimizer, unique canonical
assignments and exact club identity. The opponent has no invented instructions
or match selection: its lineup and attribute evidence always use the original
public projection even if Editor drafts affect the managed XI.

The bounded Rust comparison uses seven fixed spatial hypotheses:
own LW versus opponent RB, own RW versus opponent LB, own ST versus two
opponent CBs, central midfield (LCM/CM/RCM or LDM/RDM/AM), and the three mirrored
opponent attacking lanes. The same five observed 1–20 attributes per lane
are displayed for each player; the two group means and own-minus-opponent
difference use only like-for-like attributes, with a mean absent if any
member's value is missing/invalid. No composite matchup score, guessed
opponent formation, actual marking assignment, match probability or
workload/registration inference. The report is withheld if either XI is
incomplete or identities/slots are invalid or duplicated.

The VI/EN native panel keeps lane evidence, own XI and the existing opponent
XI/slot coverage in separate compact subtabs. A/B and formation changes
invalidate output; leadership is loaded only when the relevant Matchday tab
needs it. Selection/club/revision guards remain shared; no full roster copy,
new file record or writer. The original opponent request and browser wire
shape remain unchanged for migration parity.

Verification (implementation/test tree `79fa3660b3fe53a52f977e2c45af692524716dfe`):
three Rust domain tests for all four formation pairs, mirrored lanes,
missingness/invalid ratings, duplicate identities and malformed baselines;
48 actual decoded synthetic reports match the independent TypeScript
optimizer/slot-attribute reference (16 complete, 32 incomplete), including
A/B constraints. Separate assertions isolate the opponent original values
from both own and opponent applied drafts, verify preview/Realism/Undo/Discard,
stale/no-club/foreign-constraint rejection, and unchanged original SHA.
Two existing Matchday differential tests (4,294 legacy transport/oracle cases),
16 desktop adapter tests, 111 save-session units (two opt-in ignored), seven
player-library, three shortlist, one slot-depth, four reserve-depth, two
reserve-trial, three rotation and optimizer parity tests pass. Strict Linux
four-crate and Windows MSVC all-target Clippy; npm lint/check (475 Vitest,
153 Node, web build and bundle budgets) pass. No hosted paid CI. Installed
Windows UI/resource acceptance, independent real-career evidence, observed
opponent tactics/fixtures/availability, and opponent-weighted XI optimization
remain open. No MH-11/16/17 acceptance promotion.

### D3 follow-up — GPUI selective rest and two-plan start overlap (MH-11/15/17)

B04/B07/B08: choose a group of one to eleven actual starters in the current
source-bound XI A, add only those not already excluded to B, and re-evaluate
through the existing full-XI optimizer. B's formation, unrelated exclusions
and compatible pins remain unchanged; a selected pinned player is blocked
until explicitly unpinned. Empty, duplicate, forged and non-starter
selections, malformed/incomplete XI A and exclusion overflow fail closed.
The previous full-XI rest action delegates to this same rule. Canonical
complete unique-XI validation is shared with direct reserve trials and
opposition comparisons.

A separate identity-overlap report for two complete A/B XIs, including two
different formations, counts starters in both, A only, B only, and all distinct
selected players. This describes two hypothetical planned starts, never
actual appearances, minutes, fixture congestion, medical/fitness/registration
availability or a forecast. When either XI is incomplete, the overlap report
is absent. Role-fit comparisons retain their existing same-formation
restriction. No schedule, condition or workload is imputed.

The shared VI/EN GPUI rotation panel provides a compact overlap summary and
a collapsible bounded 11-player selection list. It marks B starters, pinned
and previously excluded identities; manual rest of a group and full-XI rest
both use the same constraint action. Decoded sessions use current selection
revision, and imported plans use exact current dataset/catalogue/club scope.
Selection-only UI state is discarded when results are replaced, and closing
the list clears selections. No roster copy, plan-record format change,
external dependency, paid CI or save-file mutation.

Verification (implementation/test tree `7f158d8420c6318962f6bea443c62cf290c37f75`):
six rotation tests (three new: selective rest, pin/exclusion preservation
and rejection, identity overlap across formations including incomplete cases),
one new platform-neutral desktop selection-state test, actual synthetic decoded
selective rest on two formations, displayed source pin and original SHA
preservation, stale revision and cross-club validation. Existing raw optimizer
semantics retain an incomplete XI for impossible foreign pins; saved-plan
membership validation rejects foreign references. Actual imported whole-export
and exact-club tests cover selective and full-XI rest, including insufficient
depth and unchanged A. Existing reserve trial/depth/squad parity/opposition
tests, 48 opposition oracle cases, three decoded squad/library membership
differential tests, 4,294 existing Matchday wire/oracle results, 17 desktop
adapter/model tests, 111 save-session units (two opt-in ignored), seven player
library, three shortlist and one slot-depth tests, strict Linux and Windows
MSVC all-target Clippy and npm lint/check (475 Vitest, 153 Node, web build and
budgets) pass. Installed Windows UI/resource acceptance, verified schedules,
actual workload/availability and independent real-career evidence remain open;
no full MH-11/15/17 acceptance promotion.

### D3 follow-up — GPUI explicit opponent lane priority trial (MH-11/16/17)

B03/B04, S07 and MH-11/16/17: choose a hypothetical opposition XI and
managed Plan A/B, examine the seven fixed lane comparisons, explicitly
choose one of that lane's five public attributes, and preview an alternative
complete XI. Both initial XIs and all selected-attribute observations from
both sides must be complete before a trial is shown. Missing data is never
read as zero. The opponent stays the original public source projection even
in Editor; only the managed club uses the current authorized working view.
This is FM2013 catalogue-based planning, not a measured opponent weakness or
a learned model of match tactics.

The opt-in `hypothetical-lane-priority-v1` heuristic maximizes the sum of
the ordinary role scores (0–100) across 11 slots plus
`20 × (attribute − 1) / 19` for each slot in the selected own lane. This
fixed maximum 20-point bonus is a provisional, explainable implementation
choice, not a measured or calibrated weight. Integer-scaled costs use the
same deterministic rectangular Hungarian solver; the ordinary optimizer
and its score/coverage values remain unchanged. Unique players, declared
position eligibility, >=65% role-attribute coverage, existing pins and
exclusions remain hard constraints; target slots also require the selected
attribute in 1–20. The attribute is validated against the canonical lane
catalogue (no arbitrary or hidden-field objective). Non-target slots
receive no bonus. The baseline and trial use one shared indexed club scan,
with transient score rows and no second retained roster. The opponent
lineup is not reoptimized for a hypothetical reaction.

The VI/EN interface offers the action only for fully observed comparisons,
then shows baseline/trial attribute means and the unchanged opponent mean,
mean difference, ordinary role fit before/after, player/slot changes and the
full alternative XI with scores and coverage. Return to comparison and view
last trial reuse the current bounded report; no extra scan for navigation.
Changing plan/opponent/formation or revision invalidates results.
No automatic identification of a weak lane, actual medical/registration/
schedule data, match outcome prediction, A/B edit, new saved record or save
mutation. The trial is read-only, not a new permanent squad plan.

Verification (implementation/test tree `d54ef1131560f4117d837f521b1d80ec20777114`):
two new native domain tests covering 168 exhaustive assignment scenarios
(7 lanes × 2 formations × 12 seeds), including multi-position tradeoffs,
pinned/excluded/ineligible candidates, missing priority evidence, rejection
of invalid/hidden keys and insertion-order determinism. Independent browser
decode + TypeScript role scorer + exhaustive unique assignment oracle:
336 trial requests (112 complete optimal, 224 unavailable), all four
formation pairs, A/B constraints and seven lanes, alongside the previous 48
baseline matchup oracle cases. Source-mode and revision checks include
pending preview, applied own pace vs original opponent pace/position,
Realism, Undo/Discard, stale/no-club requests and unchanged original SHA.
Existing 4,294 Matchday differential results, scenario/source isolation,
squad parity, rotation and reserve tests, 111 save-session unit tests
(two opt-in ignored), 17 desktop adapter/model tests, strict Linux and
Windows MSVC Clippy and npm lint/check (475 Vitest, 153 Node, web build and
bundle budgets) pass. Windows source compilation is not installed runtime
or DPI/accessibility acceptance. Real-career independent validation,
calibrated/data-backed opponent/workload analysis, verified fixtures and
availability remain open; no full MH-11/16/17 acceptance promotion.

### D3 follow-up — GPUI saved opponent priority trials (MH-11/16/17/27)

The explicit v1 opponent-lane trial is now reusable through the shared
source/club/Plan A/B-bound workbench library. Opposition has separate
Analysis and Saved trials subtabs, with the selected trial summary, explicit
read/save, current/prior revision indicators, restore and confirmed delete.
The library can be read before selecting/searching for an opponent, provided
the current managed XI is complete. After a successful restore, the
opponent identity and formation are selected from the authoritative report
and the view returns to the trial; the result and selected-club label do
not depend on a prior search.

A new native-only `opposition` workbench kind uses the existing
`managerhub.football-workbench.v1` envelope, bounded 12-record catalogue,
source/club/plan visible-revision hash, atomic record persistence, and
expected storage token checks. Its value contains only the opponent UID and
validated original public name, hypothetical formation, selected lane and
public attribute, and the canonical priority model version. No derived
score, selected player list, hidden attribute, observed match or source
bytes are persisted. The native session validates the exact key set, model,
lane attribute catalogue and source opponent membership. Each new save
re-solves the current trial and refuses incomplete evidence. Existing
library reads validate record structure and source identity without
re-solving every historical record.

Restore is a typed request by record ID, expected plan revision and
reviewed library token. It reads the exact current scoped library and
recomputes the trial through the same matchday engine; the cached renderer
payload is not authoritative. Prior-revision records remain inspectable
and removable but cannot be restored. Managed public draft changes make
the old revision stale, while opponent-only staged public edits are
ignored by the source-isolated model. Realism uses original public values.
No new roster/store, dependency, plan mutation, file writer, automatic
opponent weakness inference or match prediction. Use the original five
Browser-compatible workbench kinds unchanged; the new native-only kind
does not advertise Browser migration or portable archive import/export.

Verification (implementation/test tree `01974c823c50011221967b2efce2a9b91cf60865`):
fresh decoded fixture integration covers canonical input-only JSON,
own/unknown/incomplete opponent, false name, invalid model/lane/hidden
attribute/additional fields, exact scope and A/B/club separation, stale
plan/selection/token, reopen and exact restored report, storage limit
and explicit removal, corrupt on-disk record rejection, Editor pending
preview, own/opponent draft isolation, Realism and discard, unchanged
original source bytes. Existing desktop adapter exercises all six native
kinds and the typed restore route. Legacy Browser v1 five-kind migration
and manual review-summary differential tests remain unchanged. Linux and
Windows MSVC strict Clippy, domain optimizer/opposition tests, existing
Matchday and opposition decoded oracle, native adapter/unit and npm
lint/check pass. Installed Windows rendering, DPI/accessibility/resource
acceptance, actual fixtures/workload/availability, applying a trial into
an A/B tactical plan, portable archive support for new kind and independent
real-career validation remain open. No entire-module acceptance promotion.

### D3 follow-up — GPUI explicit adoption of an opponent trial into A/B (MH-07/11/16/17)

Continue the native saved-opposition trial from PR #184. A complete current
trial (including one recomputed from the saved-trial catalogue) now offers
an explicit confirmation for the exact selected A or B plan. Adoption pins
all eleven starters to their reviewed slots, preserving the formation,
existing pins, exclusions, the other A/B plan and its separately authored
tactical scenario. The UI describes the consequence before confirmation;
the fully pinned case has no new action. Existing Squad Planner and
Tactical Lab consume the result. The one-step undo restores the previous
working-plan constraints using the normal validated squad request and is
available until another plan or career revision change. The existing
set-piece eligibility refresh still removes preferences for ineligible
players when Tactical Lab is next opened; the undo is for the plan
constraints, not a separate transaction over all tactical tool state.

The native session creates an opaque, non-serializable, bounded adoption
value only from a complete authoritative trial. The typed adapter checks
the current selection revision, mode, club, target-plan equality and
preservation of existing pins. It validates both plans and invokes the
shared normal squad solver; only a complete result matching every reviewed
slot is returned. No renderer-supplied substitute XI, new weighting rule,
new store or re-decode is introduced. Report schemas and Browser contracts
are unchanged. Adoption does not persist either plan or alter source bytes,
drafts or existing library records. Explicit A/B library persistence
remains separate; saved trial assumptions on the prior plan become stale
under the new plan revision.

Verification (implementation/test tree
`051422534e8a20afc076ac2a5200ab17a5f9057f`): decoded fixture integration
checks A adoption, exact alternative, untouched B and constraints, stale
plan/revision/mode, an invalid other-plan member, incomplete and already
fully pinned trials, restoration and adoption from saved record, unchanged
catalogue token and original bytes. Native adapter covers B adoption from
restored trial and exact baseline after undo via the normal squad route.
Linux and Windows MSVC strict Clippy, Rust formatting, native adapter,
save-session library, Browser legacy migration/manual summary, domain
optimizer/opposition/squad parity, existing Matchday/opposition decoded
oracles and npm lint/check pass. These are local automated checks, not
installed Windows interaction, DPI/accessibility/performance acceptance or
independent real-career/writer evidence. Comparison of multiple saved
trials and portable archive support remain open. No entire-module
acceptance promotion.

### D3 follow-up — GPUI comparison of saved opposition trials (MH-11/16/17/27)

The saved trials subtab now permits choosing two or three distinct current
records, in the user's selection order. Records must have the same source,
managed club, active A/B plan revision, opponent UID, hypothetical opponent
formation and canonical priority model. Separate assumptions may choose
different public lane attributes. The comparison page presents one common
baseline, each alternative XI and its unweighted mean role fit (0–100),
changed slots and players versus the baseline, and each selected lane's
attribute difference (own minus opponent on the original 1–20 attribute
scale) across every XI. Each starter row shows the slot, player and original
role fit. Missing evidence remains unavailable. No cross-objective ranking,
composite matchup score, implied outcome, or inferred opponent tactic is
introduced.

The session's typed compare route reuses the restore record-identification
and revision/token checks, reads the bounded catalogue once, and rejects
duplicate, missing, prior-revision, mixed-context and out-of-bound requests.
After validating the workbench binding, the existing single-trial path
and new compare path share the same evaluator: one original opponent solve
and a shared managed-club scan with the normal baseline and up to three
weighted solvers. It recomputes every alternative's complete public lane
evidence; the single-trial serialized contract and the original optimizer
objective are unchanged. The comparator returns only bounded DTOs, never
writes the save, plans, draft, or catalogue and does not decode the save
again. The VI/EN UI uses a compact side-by-side table on a separate page
within Saved trials. Selection/results clear on plan/tab/library changes;
returning to the library preserves the chosen IDs until changed. Users
restore an individual trial using the existing reviewed restore route
before deciding to adopt it. No new dependency or persistent schema.

Verification (implementation/test tree
`2cbf90cbd4632c20061aaaee43a83be46cba6c3c`): decoded fixture coverage
checks two and three different assumptions, exact order and full XI/
comparison equality against individually restored trials, all seven lane
reports against the independently re-solved pinned XI, mixed opponent
formation, duplicate/missing/invalid/oversized selection, A/B separation,
prior revision, stale selection/catalogue, removed record, Editor opponent
source isolation and immutable original bytes/catalogue. Native adapter
covers typed two-record compare and existing restore/adoption/undo.
Rust fmt, strict Linux and Windows MSVC Clippy, domain parity, two opposition
library tests, 17 native adapter tests, 111 save-session unit tests
(two optional resource probes ignored), legacy/manual-summary tests,
48 lane reports, 336 priority queries and 4,294 Matchday decoded oracle
results pass. npm lint/check includes 475 Vitest and 153 Node tests plus
production web build/bundle budgets. Installed Windows interaction,
DPI/accessibility/resource and independent real career/writer acceptance
remain open; portable opposition archives remain open. No module status
promotion.
