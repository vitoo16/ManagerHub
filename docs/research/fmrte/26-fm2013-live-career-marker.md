# FM2013 save marker and read-only lifecycle

Windows 11 x64 build 26300, FM2013 `13.3.3f359652` x86 and FMRTE 13.3.3 beta
build 62, 2026-12-09. The executable digest matched the exact-build profile.
The Windows attach fix was pushed to draft PR #194 at
`235410383e7796653fc90748973c648b1601953e` before this follow-up.

## Runtime observations

In the baseline reproduction, career A and career B had the same in-game
calendar date, 17 July 2012. After natively loading B into the same process,
FMRTE reported a different save while ManagerHub's original heartbeat still
matched and kept the selected A player visible.

A local read-only probe compared the FMRTE status-bar save identifier with
aligned words in the two writable PE image sections, about 2.5 MiB total.
It verified the executable digest and the process's mapped path, image size
and module base. Two image-relative words matched in both careers and
followed A → B → A. After quitting A to the game's start screen, one word
was zero and the other still held A's value. At startup of a new process
the first word was zero and the second was nonzero. A full Ghidra xref
analysis timed out, so the assigning functions and load-generation semantics
remain unresolved.

## Reader retest

The runtime uses the two profile-relative words only as a read-only
invalidation signal. Initial admission requires nonzero agreement, a repeat
read, and the same marker after the bounded player scan. Refresh checks the
marker before scanning and the heartbeat brackets its date reads with marker
checks. A changed or unresolved marker clears the roster, the selected
object and the old refresh route. A later Load Game requests a new capture.

| Case | Windows result |
| --- | --- |
| FM closed | PASS. Load Game reported no running executable. |
| FM main menu after leaving A | PASS. Load Game reported no stable save marker without presenting player rows. |
| A → B → A in one process with the same date | PASS for both changes. Each heartbeat removed the old selection and rows and required a fresh Load Game. |
| A → A reload of the same file | FAIL for load-generation detection. The marker returned to its original value and ManagerHub's heartbeat retained the old snapshot. |
| Explicit capture of A and B | PASS for the two cohorts. A showed 4,036 Player and 22 PlayerStaff candidates. B showed 5,063 Player and 24 PlayerStaff candidates. FMRTE displayed 4,058 and 5,087 players respectively. Both native scans exhausted the selected mappings, with no rejected records, duplicates or chunk faults. |
| Game progression within the same date | PASS for the sampled two in-game hours on B. The marker remained stable and ManagerHub continued labeling its values as a snapshot. Actual calendar-day rollover remains to be retested on this build. |
| Process restart | PASS for fresh admission under a different PID. Windows reused the mapped image base. No new relocation case was observed. The synthetic stale-PID test rejects the old creation time before reading game data. |
| Save files | Both local audit copies matched the respective fixture hashes after the run. |

The two opt-in acquisitions before the marker wiring took approximately
4.4 seconds for A and 5.2 seconds for B in the native test harness. The
follow-up GPUI captures examined approximately 706 MiB and 713 MiB of
selected mappings. Scan bytes describe target data examined, separate
from ManagerHub process memory. One debug-process sample with a retained
A snapshot showed 78.3 MiB private memory and 91.8 MiB working set. No
memory or CPU budget was certified.

The Windows follow-up passed `cargo fmt --all -- --check`,
`cargo clippy --workspace --all-targets --locked -j 6 -- -D warnings`,
`cargo test --workspace --locked -j 6` (256 passed, three opt-in cases ignored),
`cargo build --release --locked -j 6 -p managerhub-desktop-native` and the
separate opt-in native observation after returning to A (4.46 seconds).

## Writer and open cases

The marker values can recur when reloading the same save, and the polling
interval can miss an intervening transition. Strong load-generation
identity and a verified game state for writes remain open. A and B counts
are reference cross-checks. Full FMRTE UID-set equality, standalone Staff,
Stadium, season rows and detailed contract semantics still need validation.

The Passing transaction is compiled only for synthetic tests. Eight cases
exercise authorization, compatible build and ordinary Player class, source
and field staleness, byte count, a separate post-write read and freshly
confirmed compensation. L5 remains open for the actual field codec and
game-side mutation, independent readback, unrelated-record checks and FM
Save Game persistence. The audit run only advanced the disposable B career
in the normal game flow and did not save that progression.

## P0 independent UID comparison QA

Added a QA-only integration test in `crates/fm-live/tests/uid_reference_comparison.rs`, with portable synthetic comparator tests. This does not change the native reader, offsets, process privileges or runtime dependencies. It has not been compiled or run in the current Linux authoring environment (Rust and Windows/FM2013 unavailable). The previous A/B observations remain historical, not a new acceptance run.

On Windows, use a disposable copy of each career separately. Pause game progression and do not reload between independent FMRTE enumeration and native capture. Use the same population and filters (include PlayerStaff, no paging omissions); record build, date, career fixture hash, filter settings, reference method, capture times and reference SHA-256 locally. Transcribe or export independently collected UID rows into a private UTF-8 TSV (no BOM); do not generate the reference from ManagerHub. Format:

```text
build	13.3.3f359652
date	2012-07-17
uid	kind
```

Append one row per reference object: decimal nonzero UID, tab, `Player`, `PlayerStaff` or `Unknown` if the independent reference cannot establish the native class. Do not silently deduplicate, omit or coerce records. The header alone must fail. The test compares exact sorted UID sets, detects duplicate/invalid input and output rows, reports missing/unexpected IDs, class mismatches and unknown classes, requires exhausted mappings and zero scan rejections/duplicates/faults, and checks the sampled observation after capture. Matching metadata and heartbeat do not prove load generation or correct reference scope; the operator must independently verify both collections correspond to the same unchanged game state. A matching UID test does not certify field coverage or classification of Unknown rows. Keep raw inputs and outputs private; never commit career data.

```powershell
$env:MANAGERHUB_QA_UID_REFERENCE = 'C:\\private-qa\\career-a.tsv'
cargo test --locked -p managerhub-fm-live --test uid_reference_comparison
cargo test --locked -p managerhub-fm-live --test uid_reference_comparison compares_running_fm2013_with_independent_reference -- --ignored --nocapture
```

Repeat on B and after independent fresh reloads. Report actual unique/missing/unexpected/duplicate/invalid/class counts and separately compare ordinary/hidden ratings, CA/PA, feet, positions, links and contract fields with units and missingness. No new field is admitted by UID equality. Exact UID equality and field-wide discrepancies remain **NOT TESTED**. A → A remains **FAIL**; strong generation and safe editing state remain **BLOCKED**; L5 native Passing remains **BLOCKED**, no authorization or write attempted. No current release performance measurements; previous 706/713 MiB are target bytes examined, not app RAM. No promotion of any gate.

## Windows P0 follow-up on 2026-12-09

The same two disposable copies were read on FM2013 retail x86
`13.3.3f359652` with FMRTE 13.3.3 Beta build 62, both at 2012-07-17.
The read-only adapter from `64c3052` admitted the restarted game with an
image base of `0xe0000` (previously `0x220000`). GPUI discarded the A
roster when FM loaded B in the same process. When FM loaded B again,
ManagerHub still showed the previously selected B player profile after
its heartbeat. The two marker words again contained B's value. In a
separate B → B attempt, a 16-second two-word sample around the load
recorded 514 observations, a maximum observed gap of 35.8 ms and no
distinct word pair. The sample does not exclude a shorter transition.
These observations rule out using a stable pair of these words as an
identifier for each load. The ManagerHub ticket still identifies only
its own capture. Object incarnation, game revision and a mutation-safe
state remain unverified.

After B → B, sorting the previous FMRTE search tab exposed implausible
ages, ratings and names. Reloading FMRTE's own game data and rerunning
the search restored normal values. The reference exports were taken
after fresh FMRTE admissions and that stale grid was excluded.

### Independent player data comparison

In FMRTE select **Players**, leave other filter fields at their defaults,
set age to 0–100, run the search and record both the result count and
the active save marker. Select all and export to XML in a fresh private
directory. Read each `Player/General/UID/@Value`, preserve the raw file
count and compare by UID with a same-career Editor Preview capture.
Parse the XML `GameDate` as day/month/year and `Born` as month/day/year
for this export. Join the exact attribute and positional names
case-insensitively. Count compared cells only for keys in both sources.

| Metric | A | B |
| --- | ---: | ---: |
| ManagerHub unique UIDs | 4,058 | 5,087 |
| ManagerHub Player / PlayerStaff | 4,036 / 22 | 5,063 / 24 |
| Native rejected / duplicate / read-fault counts | 0 / 0 / 0 | 0 / 0 / 0 |
| FMRTE Players search results | 4,058 | 5,087 |
| First XML files / unique reference UIDs | 4,029 / 4,029 | 5,043 / 5,043 |
| Invalid / duplicate XML rows in first export | 0 / 0 | 0 / 0 |
| Unique reference UIDs across fresh exports | 4,058 | 5,087 |
| Reference UIDs missing from ManagerHub | 0 | 0 |
| Native UIDs without a retained reference XML | 0 | 0 |
| Shared UID field cells compared | 263,770 | 330,655 |
| Field-value discrepancies on shared UIDs | 0 | 0 |

Each shared UID contributed 47 ordinary ratings, both foot ratings,
15 positional values and birth date. FMRTE names each XML by display
name. Repeating the export in ascending and descending CA order
recovered the 29 missing A UIDs and 43 of the 44 missing B UIDs. The
final B UID came from an individual profile export, with all 65 values
also matching. Each of the three bulk exports per career contained
4,029 (A) or 5,043 (B) distinct UIDs. For the union, repeated exports
of the same UID in different directories are counted once. Exact UID
equality is **PASS** for A and B, including separate fresh native
captures with the repository's opt-in UID comparator (5.08 s on A and
5.17 s on B). FMRTE XML supplies no
independent Player/PlayerStaff class, linked-club UID or contract dates.
Native CA/PA, hidden and personality attributes are unavailable in this
live projection. Class comparison is **NOT TESTED**. In one independent
loan sample on B (UID 141933), FMRTE's player header and two contract
sections matched the native club labels for Santos FC and São Paulo FC
and the four start/expiry dates. The FMRTE search grid listed São Paulo
for that player while the profile header listed Santos. Full club/team
comparison and contract roles, wages, clauses and bonuses remain open.
Standalone staff, stadium, competition
and season rows still lack adequate evidence for admission. Both
disposable save file hashes matched their original audit fixture
copies after the run.

### Release process measurements

This single Windows run used the direct GPUI release executable built
from `64c3052`. Startup measures time from process launch to a nonzero
window handle. Memory counters are from ManagerHub's process.

| Measurement | Result |
| --- | --- |
| Startup to native window handle | 332 ms |
| Cold no-FM peak private memory | 73.59 MiB in an 8 s sample |
| No-FM idle | 72.16 MiB private / 91.55 MiB working set / 1.98% of one logical core over 6 s |
| A capture and settle | 78.15 MiB sampled peak private, 76.29 MiB private and 98.65 MiB working set at the end of the 8 s window |
| Optimized adapter acquisition | A 1,246 ms and B 1,445 ms, timed in a separate local harness |
| Bytes examined by that adapter | A 740,110,336 and B 746,143,744 bytes of game mappings |

CPU during the A capture and settle window averaged 22.21% of one
logical core. In the release build with the `a8aff25` cancellation fix,
six seconds of attached B idle showed 77.00 MiB private, 99.26 MiB working
set and 9.57% CPU on one logical core. After Clear observation the next
six-second sample showed 74.93 MiB private, 97.20 MiB working set and 4.66%
CPU. Repeated installed-release startup, full process-tree budgets,
profiler-based interaction timing and long-run resource growth remain
open. The point samples are below the no-save ADR memory thresholds
of 200 MiB stable and 350 MiB peak. PERF-01/02 remain open.

The Windows checkout incorporated the cancellation and UID test commits
through `a8aff25` and formatted their Rust sources. On that code,
`cargo fmt --all -- --check`,
`cargo clippy --workspace --all-targets --locked -j 6 -- -D warnings`,
`cargo build --release --locked -j 6 -p managerhub-desktop-native` and
`cargo test --workspace --locked -j 6` passed (261 passed, four opt-in
tests ignored). The separate `local_windows_observation` integration
test passed against B and A. The initial opt-in B UID comparison against
one bulk export failed with 44 native-only UIDs, then passed against
the completed reference. Both opt-in UID checks preserved unknown
reference class for every row.

## Windows P0/P1 follow-up — native incarnation roots and Editor Preview fields

Static `.text` xref inspection and live read-only inspection on FM2013 retail x86
`13.3.3f359652` (`ImageBase = 0x000E0000`, Career A at `2012-07-17`) resolved the
global singleton owning `activeRva` (`+0x34`) and `gameDate` (`+0x80`):

- `RVA 0x02488E98` (`38,309,528`): direct `.?AVGAME@@` singleton (`vtable RVA 0x01FD7794`),
  with `.?AVLOAD_UTILITY@SIOS@@` pointer at `+0x60` (`RVA 0x02488EF8`) and
  `.?AVSAVE_UTILITY@SIOS@@` pointer at `+0x64` (`RVA 0x02488EFC`).
- `RVA 0x02690188` (`40,436,104`): heap pointer to `.?AVDATABASE@@` (`vtable RVA 0x02074834`),
  with `.?AVPERSON_NAME@@` vector `(begin, end)` at `+0x010C`.
- `RVA 0x02691E08` (`40,443,400`): heap pointer to `.?AVDATABASE_SUMMARY@@` (`vtable RVA 0x01FC85E8`).
- `RVA 0x024869A4` (`38,300,068`): heap pointer to `.?AVGAME_COMP_MANAGER@@` (`vtable RVA 0x01FC99C4`).

### P0 incarnation and heartbeat optimization

`ObservationTicket` now privately captures a bounded `IncarnationSnapshot` (the
global `GAME` / `DATABASE` / `DATABASE_SUMMARY` / `GAME_COMP_MANAGER` / `LOAD_UTILITY`
roots plus up to 16 evenly distributed native `ObjectAnchor` records from the captured
roster). No native address or path is exposed via public API or `Debug`. Both
`observe_bound` and `check_observation` reject changes to any global root or sentinel
object anchor with `LiveError::CareerChanged`.

To reduce attached-idle heartbeat overhead, `profile()` is cached in `OnceLock` and
`check_observation` uses O(1) `VirtualQueryEx` image-base verification instead of
`CreateToolhelp32Snapshot(TH32CS_SNAPMODULE)` and repeated `fs::canonicalize` calls.
On the live Career A process, `check_observation` completed in **812–828 µs** (~0.82 ms).
Live `A → A` and `B → B` same-career reload retests in FM2013 remain required before
promoting P0 lifecycle acceptance; synthetic unit tests cover replaced roots and
reallocated sentinel anchors.

### P1 Editor Preview player fields (Career A independent verification)

Against the completed Career A FMRTE XML union (4,058 unique UIDs: 4,036 `Player` +
22 `PlayerStaff`), independent read-only correlation matched **100%** with zero
discrepancies across both `Player` and `PlayerStaff`:

| Field group | Native location (exact build `13.3.3f359652`) | Career A match |
| --- | --- | ---: |
| `CA` / `PA` | `base + 336` / `base + 338` (`u16` Mode-3 transform → `i16`) | 4,058 / 4,058 |
| `Home` / `Current` / `WorldReputation` | `base + 330` / `+332` / `+334` (`i16`) | 4,058 / 4,058 |
| `Weight` / `Height` | `base + 340` / `+342` (`i16`, kg / cm) | 4,058 / 4,058 |
| `IntCaps` / `U21Caps` / `IntGoals` / `U21Goals` | `person + 328..332` (`u8`) | 4,058 / 4,058 |
| 5 Hidden attributes (`Dirtiness`, `Consistency`, `ImportantMatches`, `InjuryProneness`, `Versatility`) | `attr + 88, 91, 94, 95, 96` (`(raw + 2) / 5`, `raw <= 100`) | 4,058 / 4,058 |
| 8 Personality attributes (`Adaptability`..`Controversy`) | `*(person + 112) + 32..40` (`u8`, `1..=20`) | 4,058 / 4,058 |

All newly decoded fields are strictly gated to `ObservationMode::EditorPreview`;
`ObservationMode::Public` never reads those offsets.

### P1 Native Object Graph — Standalone Staff and Stadium (Career A)

File-derived RTTI (`pe32-rtti-vtables.mjs`) and live read-only scanning on Career A
(`13.3.3f359652`) verified two additional native object families in the same single
bounded scan pass (without competing with Player `max_records` or introducing extra
memory scans):

- **Standalone Staff (`.?AVACTUAL_NON_PLAYER@@`)**: `personOffset = 100`, `ctorDisp = 4`,
  `markerRva = 34,078,900` (`0x020800B4`). Career A returned **1,668** unique standalone
  staff (total **1,690** including 22 dual `PlayerStaff`). All 1,668 matched valid `Person`
  identity (`uid@+20 == uid2@+28`), UTF-16 first/last names, birth date (`+80`), primary
  nation (`+108`), personality (`*(+112)+32..40`), and contract vector at `person + 156`
  (1,247 valid club-linked contracts, 421 empty vectors, 0 malformed vectors). Coaching
  attributes, job roles and staff CA/PA remain unread.
- **Stadium (`.?AVSTADIUM@@`)**: `subobjectOffset = 0`, `ctorDisp = 0`,
  `markerRva = 34,368,020` (`0x020C6A14`). Career A returned **26,211** unique stadiums,
  all matching `uid@+20 == uid2@+28` and UTF-16 `name@*(+32)`. Capacity, seating, pitch
  and facilities remain explicitly unread until independently verified.
- **Nation (`.?AVNATION@@`)**: `subobjectOffset = 0`, `ctorDisp = 0`,
  `markerRva = 34,123,580` (`0x0208AF3C`). Career A returned **237** unique nations,
  all matching `uid@+20 == uid2@+28` and UTF-16 `name@*(+32)`.
- **Competition (`.?AVCOMP@@`)**: `subobjectOffset = 0`, `ctorDisp = 0`,
  `markerRva = 33,348,804` (`0x01FCDCC4`). Career A returned **2,880** unique competitions
  (`full_name@*(+88)` 2,872/2,880, `short_name@*(+96)` 2,867/2,880, `NATION*@+112` 2,696/2,880).
- **Team (`.?AVTEAM@@`)**: `subobjectOffset = 0`, `ctorDisp = 0`,
  `markerRva = 34,116,580` (`0x020893E4`). Career A returned **86,774** compact team records
  (`uid@+20 == uid2@+28`, `club_uid@*(+32)+20`, 8 bytes/record).
- **Load/Save Idle State Guard**: Both `.?AVLOAD_UTILITY@SIOS@@` (`*(GAME + 0x60)`) and
  `.?AVSAVE_UTILITY@SIOS@@` (`*(GAME + 0x64)`) hold the 4CC tag `0x4E4F4E45` (`"NONE"`)
  at `+0x30` when idle. `read_root_incarnation` now fails closed (`LiveError::NoStableCareer`)
  if either utility reports a non-`"NONE"` state. Live operator-driven `A → A` / `B → B`
  reload observation of this tag remains required to close P0.

### Release benchmark on expanded 7-family object graph (`4aec7c9`)

Measured on the Windows direct GPUI release executable built from `4aec7c9`
(`cargo build --release --locked -j 6 -p managerhub-desktop-native`) and the
release `managerhub-fm-live` test harness against live Career A (`2012-07-17`):

| Measurement | Result (`4aec7c9`) |
| --- | --- |
| Startup to native window handle | 547 ms |
| Cold 8 s peak private memory | 81.96 MiB (ADR peak gate: 350 MiB) |
| No-FM idle 6 s private / working set / CPU | 75.12 MiB / 73.07 MiB / 2.08% of one logical core (ADR stable gate: 200 MiB) |
| Release `fm-live` Public full 7-family capture (121,841 objects) | ~1.75 s (`4,058` Players, `1,690` Staff, `26,210` Stadiums, `237` Nations, `2,872` Comps, `86,774` Teams) |
| Release `fm-live` EditorPreview full 7-family capture | 1,860 ms (all 4,058 with CA/PA, 5 hidden, 8 personality, vitals) |
| Release O(1) heartbeat (`check_observation` with roots + 16 anchors) | 553–773 µs |

### Hardened P0 RootIncarnation, Per-Family Diagnostics & Search Benchmarks

Static review findings on `RootIncarnation` were remediated in `validate_root_incarnation`:
all five required singleton/root pointers (`LOAD_UTILITY@SIOS`, `SAVE_UTILITY@SIOS`,
`DATABASE`, `DATABASE_SUMMARY`, `GAME_COMP_MANAGER`) are now mandatory, type-checked
against their exact-build RTTI vtables, and fail closed (`LiveError::NoStableCareer`) on
null, invalid, unreadable or mismatched pointers. `save_utility_ptr` is bound inside
`RootIncarnation`, and `DATABASE + 0x010C` (`PERSON_NAME` vector) rejects unreadable,
empty, inverted or unaligned ranges without any `(0, 0)` fallback.

Per-family `GraphDiagnostics` on Career A (`2012-07-17`) reconciles every encountered
marker with zero silent drops (`unique_persons = 5,726`, no double-counting of `PlayerStaff`):

| Family | Encountered | Accepted | Duplicates | Rejected | Limit reached |
| --- | ---: | ---: | ---: | ---: | --- |
| `Player` | 4,036 | 4,036 | 0 | 0 | false |
| `PlayerStaff` | 22 | 22 | 0 | 0 | false |
| `Standalone Staff` | 1,670 | 1,668 | 0 | 2 | false |
| `Team` | 86,774 | 86,774 | 0 | 0 | false |
| `Stadium` | 26,211 | 26,210 | 0 | 1 | false |
| `Nation` | 237 | 237 | 0 | 0 | false |
| `Competition` | 2,880 | 2,872 | 0 | 8 | false |

Unresolved links explicitly tracked: `unresolved_player_clubs = 328`,
`unresolved_staff_clubs = 421`, `unresolved_comp_nations = 183`.

Release query benchmarks (50 samples each, zero-allocation ASCII fast-path and sorted
two-way Staff merge, Career A 121,841-object graph):

| Query workload (page size 25) | Matches | Median | p95 | Max |
| --- | ---: | ---: | ---: | ---: |
| `browse("a")` (4,058 Players) | 3,403 | 91 µs | 142 µs | 298 µs |
| `browse_staff("a")` (1,690 Staff) | 1,345 | 40 µs | 55 µs | 122 µs |
| `browse_stadiums("arena")` (26,210 Stadiums) | 295 | 1,183 µs | 1,371 µs | 1,509 µs |
| `browse_teams("fc")` (86,774 Teams) | 118 | 1,076 µs | 1,252 µs | 1,262 µs |

Career B independent XML parity for the new player fields, standalone Staff coaching/CA/PA,
Stadium capacity/facilities, Club/Team hierarchy enrichment, public season statistics
(requires a mid/end-of-season career, not preseason `2012-07-17`), attached-idle UI CPU
profiling after live Load Game, live `A → A` / `B → B` reload retests, and L5 native writes
remain open. PR #194 stays Draft; no production gate is promoted.

## Controlled Release Regression & No-Game Resource Evidence (2026-12-10)

- **Integrated regression restored**: After restoring workspace dependencies via `npm ci`
  under Node `v24.22.3` (`@tauri-apps/api/core` resolved) and fixing Prettier formatting on
  `apps/desktop/src-tauri/tauri.conf.json`, `apps/desktop/src-tauri/capabilities/main.json`,
  and `ci/local-pipeline.json`:
  - `cargo fmt --all -- --check`: **PASS**
  - `cargo clippy --workspace --all-targets --locked -- -D warnings`: **PASS**
  - `cargo test --workspace --locked`: **270 passed, 0 failed, 5 ignored** (including
    `native_appearance_backup_roundtrips_browser_without_a_save` and adapter-level
    `build_rca_input` / `inspect_live_ability` / `LiveAnalysisState` / `LiveDevState` tests)
  - `npm run lint`, `npm run format:check`, `npm run check`: **PASS**
- **Release GPUI no-game benchmark** (`target/release/managerhub-desktop-native.exe`, 3 trials
  + 6 s idle window after 2 s warm-up):
  - Cold/warm startup to window handle: `517 ms`, `186 ms`, `201 ms` (median `201 ms`)
  - No-game idle Private RAM: `72.46 MiB` (36.2% of 200 MiB gate); Peak Private RAM:
    `72.52 MiB` (20.7% of 350 MiB gate)
  - No-game idle CPU (6 s window): `1.53%` of one logical core
- **Contract reference note**: Existing local FMRTE `.pxml` exports in `fmrte-a`/`fmrte-b`
  contain only `[Name, Attributes, Positions, PPMs]` and no contract/wage XML nodes.
  Independent wage, currency, period, role, and clause verification therefore requires a
  running FM2013 session with live FM2013/FMRTE contract views; no unverified wage offsets
  have been admitted.

## Mid-Season Career A Live Findings (2026-12-10, Game Date `2012-11-14`)

1. **Two P0 post-save/progression false-positive rejections discovered and fixed**:
   - After saving in-game, `SAVE_UTILITY + 0x30` retains `0x5341_5645` (`"SAVE"`) while idle
     (`+0x34 == 0`), rather than resetting to `"NONE"`. `validate_root_incarnation` now requires
     `SAVE_UTILITY + 0x34 == 0` alongside `UTILITY_STATE_NONE` or `UTILITY_STATE_SAVE` on
     `SAVE_UTILITY` (failing closed on nonzero or unreadable `+0x34`), while still requiring
     `UTILITY_STATE_NONE` on `LOAD_UTILITY`.
   - After advancing and saving in-game, `careerMarker.active` (`0x0062_098D`) and
     `careerMarker.mirror` (`0xB089_722D`) diverge while both remain nonzero and stable across
     repeated reads. `stable_career_marker` now binds the stable nonzero pair
     `(active, mirror)` rather than requiring `active == mirror`.
2. **Public Season Statistics (`PLAYER_STATS_INFO` / `PLAYER_STATS`)**:
   - Verified on live FM2013 `13.3.3f359652` (`2012-11-14`): `base + 252` points to
     `.?AVPLAYER_STATS_INFO@@` (vtable RVA `0x01FC_DBB8`), with 6 `.?AVPLAYER_STATS@@`
     (vtable RVA `0x01FC_DBA0`) scope pointers: `+0x2C` Friendlies, `+0x30` League, `+0x34`
     Domestic Cup, `+0x38` Continental, `+0x3C` International (current season), `+0x40`
     Competitive Club Total.
   - Across `4,058/4,058` players (`local_windows_observation --release -- --ignored`):
     `2,977` with competitive apps, `1,426` with nonzero goals, `1,580` with nonzero assists,
     `244` GKs with nonzero clean sheets (`0` non-GK clean sheets, `0` penalty invariant
     violations), full 7-family + EditorPreview + Season Stats + Contract Wage (`3,768`
     players, `K+16` native GBP/week) scan in `1,690 ms`, heartbeat `444–696 µs`.
3. **Live `A → A`, `A → B` Reload Evidence & Career B Independent Parity (2026-12-10, PID `29496`)**:
   - **`A → A` same-career reload** (`FM2013 audit A.fm`, `2012-11-14` → `2012-11-14`):
     - `COMP_MANAGER`: `0x3B0E32F8` → `0x34133008` (detected by `RootIncarnation`)
     - `careerMarker.mirror`: `0xB089722D` → `0x5796FA9C` (detected by `CareerMarker` pair)
     - `SAVE_UTILITY + 0x30`: `'SAVE'` → `'NONE'`
     - Post-reload re-acquisition succeeded in `1,675 ms` (`4,064` players, `4,064/4,064` season stats).
   - **`A → B` career switch** (`FM2013 audit A.fm` → `FM2013 lifecycle audit B.fm`, `2012-07-17`):
     - `COMP_MANAGER`: `0x34133008` → `0x5A47D010`
     - `careerMarker`: `(0x0062098D, 0x5796FA9C)` → `(0x004A60BF, 0x004A60BF)`
     - Career B acquisition: `5,087` players, `2,508` staff, `25,523` stadiums, `237` nations, `2,812` comps, `81,064` teams, `7,571` unique persons (`1,664 ms`, heartbeat `418–492 µs`).
   - **Independent Career B Expanded Field Parity** (`compares_expanded_editor_preview_fields_against_fmrte_pxml_dir` against `fmrte-b`, `15,130` `.pxml` files, `GameDate == 2012-07-17`):
     - **Bidirectional exact UID set equality**: `5,087 / 5,087` unique UIDs (`0` missing in live, `0` unexpected in live, `0` malformed, `0` invalid UIDs, `0` date mismatches, `10,043` duplicate files with `0` conflicting duplicates).
     - **Full 24-field parity**: **`122,088 / 122,088` field cells matched, `0` mismatches, `0` missing** (after mapping FMRTE's exact `.pxml` tag spellings `<InjuryProness>` and `<Professional>`, accounting for the `10,174` cells omitted in the earlier `111,914`-cell run).
   - **Season stats revalidation hardening**: `decode_season_stats` now fails closed on any corrupt/tearing non-null scope pointer (distinguishing absent `0` from invalid) and re-reads both `info_slot` and the full `0x4C` `PLAYER_STATS_INFO` header after decoding.
   - **`B → B` same-career reload** (`FM2013 lifecycle audit B.fm`, `2012-07-17` → `2012-07-17`, PID `29496`):
     - `careerMarker`: `(0x004A60BF, 0x004A60BF)` → `(0x004A60BF, 0x004A60BF)` (**unchanged** — confirming the legacy save-marker pair alone cannot detect `B → B`).
     - `COMP_MANAGER`: `0x5A47D010` → **`0x39E63010`** (**replaced** — detected immediately by `RootIncarnation` → `ObservationCheck::CareerChanged`).
     - `LOAD_UTILITY`: `+0x30 = 'NONE', +0x34 = 0`; `SAVE_UTILITY`: `+0x30 = 'NONE', +0x34 = 0`.
     - Post-reload re-acquisition succeeded cleanly (`5,087` players, `2,508` staff, `25,523` stadiums, `237` nations, `2,812` comps, `81,064` teams, `7,571` unique persons, heartbeat `534 µs`).
   - Note: Observed `A → A`, `A → B`, and `B → B` detections prove `RootIncarnation` + `CareerMarker` catch all three sampled reload/switch transitions; sampled reload passes do not universally prove continuous game load-generation identity, and native writes remain **BLOCKED** pending full L5 certification. Independent FM2013 UI spot-checks for Season Stats & Contract Wages remain open.

## Feature-Freeze Release Provenance & Club Edge-Case Verification (2026-12-11)

- **Club workflow edge-case hardening (`apps/desktop-native/src/ui/live/club_modules.rs`)**:
  - `classify_club_contract` now separates `Current`, `Expired`, `Future`, `UnverifiedValidity` (missing start or expiry), `InvalidDates` (`expiry < start`), `Missing`, and `AmbiguousOrLoan` (multiple matching rows, other-club rows, or any unresolved `club == None` row), excluding all non-verified/ambiguous liabilities from `provisional_weekly_wage_gbp`.
  - `native_pos_to_exact_squad_slot` restricts Best XI eligibility to exact FM2013 position aliases (`DL→LB`, `DC→CB`, `DR→RB`, `AML→LW`, `AMC→AM`, `AMR→RW`, `GK`, `DM`, `MC→CM`, `ST`) and does not silently equate adjacent positions (`WBL`, `WBR`, `SW`, `ML`, `MR`).
- **Exact-head verification**:
  - `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`: **PASS**
  - `cargo test --workspace --locked`: **274 passed, 0 failed, 6 ignored** (`managerhub-desktop-native`: **31/31 PASS**)
  - `npm run lint`, `npm run format:check`, `npm run check`: **PASS**
- **Release GPUI executable provenance & telemetry** (`target/release/managerhub-desktop-native.exe`, SHA-256 `A97CD683043812FF3917FB5EF840E49E319F1BFB349396DF36FEE615D339D871`):
  - Window handle startup (3 trials): `290 ms`, `156 ms`, `156 ms` (median `156 ms`)
  - No-game idle (6 s window after 2 s warm-up): Private RAM `72.18 MiB` (peak `72.24 MiB`, vs 200/350 MiB gates), Working Set `60.57 MiB` (peak `60.62 MiB`), CPU `1.77%` of one logical core.
  - Note: Interactive GUI click-through UAT (Sections 4–8) and attached GPUI window profiling require direct desktop UI interaction (no headless GUI automation driver is attached to GPUI windows); interactive UAT remains **NOT TESTED** until operator walkthrough.

## Windows interactive follow-up — 2026-12-12

The [Windows desktop UAT](../../implementation/54-windows-desktop-uat.md#independent-field-results) records a same-career, same-date three-window comparison on A (`2012-11-14`). FM2013's Rooney screen matched the GPUI competitive, league and continental goals, assists, cards, Player of the Match and visible average ratings. FMRTE showed the same CA/PA, reputation and contract dates. All three showed weekly pay, with different display currencies, so wage amount/currency certification remains open. The GPUI and FM2013 Buffon screens matched the sampled Continental goalkeeper statistics. Amos provided a separate zero-appearance scope check.

Re-running the existing native opt-in tests on disposable copies yielded two passing A reader tests and rejected the local `fmrte-a` bulk reference on date provenance (12,087 files), with no attribution of cell differences to the decoder. The B suite passed all three tests and matched `122,088 / 122,088` cells across 5,087 UIDs and 24 fields, with zero date mismatches. A→A and A→B cleared ManagerHub's old roster and visible profile in sampled live UI trials. That independently observed transition does not establish continuous load-generation coverage.

Career A exposed a separate date-freshness limit. The candidate read by the current image-relative profile remained `2012-11-14` through a fresh observation when FM showed `2012-11-16 10:15`. A marker change cleared the old roster earlier. After FM's Save Game, a fresh observation read `2012-11-16` from the same process. This bounds one observed stale interval. The exact semantics of the image-relative date word and a separately verified live calendar source remain open. See the [rollover evidence](../../implementation/54-windows-desktop-uat.md#interactive-cases).

### Live Simulation Date Singleton (`CURRENT_DATE`) Resolution (2026-12-12)

Read-only RTTI and pointer-chain inspection on live `fm.exe` `13.3.3f359652` (PID `28104`, Career B `2012-07-17`) established the semantic distinction:

- `ImageBase + 0x0248_8F18` (`profile.game_date.rva`, `GAME + 0x80`): `.?AVSI_SHORT_DATE@@` field inside `GAME` that retains the last-loaded / last-saved date until FM2013 performs a Save Game.
- `ImageBase + 0x0269_0D7C`: `AUTOMATIC_SINGLETON<CURRENT_DATE>` global pointer → heap `.?AVCURRENT_DATE@@` (vtable RVA `0x01FC_6C38`) → `+0x04` heap `.?AVSI_DATE@@` (vtable RVA `0x01FC_6BF8`) → `+0x04` (`u16 day_of_year, u16 year`, live simulation date; `+0x08` time-of-day).

`crates/fm-live` now reads the live simulation date via fail-closed `read_live_simulation_date` (validating both vtables, double-reading pointer and date word, rejecting null pointers, sentinel `0/0`, mid-transition changes, and unreadable memory) in both `observe_bound` and `check_observation`. Unit tests and live Windows opt-in tests on Career B passed (`date=2012-07-17`, heartbeat `571–609 µs`); unsaved midnight calendar-day rollover retest (`U44`) in the FM2013 desktop UI remains pending operator execution.

## Bounded static load-generation follow-up — 2026-12-13 ICT

Inspected the local `13.3.3f359652` retail PE32 file (SHA-256 `df45cde67cb7361867e7afc9808dacab8bf53bd972f48145f6f881ff55d08871`). The preferred image base was `0x00400000`. Read file-backed PE section and HIGHLOW relocation data and used MSVC Dumpbin on bounded VA ranges. No game process access was required. Private receipts are `pe-relocated-load-references.log`, `utility-vtable-entry-disassembly.log`, `utility-init-disassembly.log` and `utility-followups-disassembly.log` in the gap-closure run.

| Observation | Implication |
| --- | --- |
| Among 358,830 executable-section HIGHLOW operands, the two absolute addresses for the load/save utility slots had zero literal matches. The `GAME` object and competition manager had 422 and 58 respectively. | A literal xref to either utility slot cannot serve as the starting point for this sample. Follow typed object-relative accesses. Relocation counting does not resolve indirect accesses or provide instruction-boundary proof. |
| Load utility vtable starts at RVA `0x020E6D40`. Its first entry (preferred VA `0x01912620`) restores the class vtable, calls cleanup and conditionally releases the object. | The first virtual entry is an object-lifetime path. It supplies no durable reload-commit evidence. |
| A verified call at preferred VA `0x007CFC1A` reaches `0x019125F0`, which installs the load utility vtable. Its caller stores the result at `[esi+0x60]`. The base initializer at `0x01912800` zeroes its `+0x8C` field. A second direct constructor call is present at `0x00D15996`. | Utility construction has at least two static callers. The initialized field's purpose remains unknown. Construction, zero initialization and `LOAD_UTILITY` idle state alone earn no per-load epoch claim. |

The current GPUI ticket's generation belongs to ManagerHub. The career marker, root addresses and sentinel anchors can detect changes on a sampled read. A game-owned load marker must persist through the next sample and change on every successful same-file load, while remaining stable under ordinary simulation, UI navigation and saving. Candidate selection now starts from game-owned root publication after successful load, with init and abort paths traced separately. The next bounded check pairs successful and cancelled reload boundaries with a small set of semantically traced fields. A candidate needs independent A→A, B→B, A→B→A, cancellation and same-career progression controls before any product use. No polling interval, runtime source or writer policy changed.
