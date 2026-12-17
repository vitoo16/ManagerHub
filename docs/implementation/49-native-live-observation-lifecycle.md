# Native live observation lifecycle (L1/L3 development)

Extends [48](48-native-live-player-inspection.md). The UI still exposes a
point-in-time observation, never an admitted career or a writer.

The [Windows follow-up](../research/fmrte/26-fm2013-live-career-marker.md)
adds a provisional nonzero save marker to connect, refresh and heartbeat.
It records two same-date careers and rejects changed or unresolved markers
before showing a new observation. The original behavior below describes
the earlier implementation. A reliable per-load generation remains open.

## Connection, refresh and invalidation

- The read-only adapter issues an opaque process-local ticket after a
  successful bounded observation. It binds a unique generation, the original
  process creation FILETIME, selected read mode, observed date, admitted image
  path/base and monotonic capture start. It is not persisted, does not contain
  a heap address, and does not expose native coordinates or path in Debug.
- Workspace retains only the current ticket (not a duplicate roster). GPUI
  owns one address-free observation for browsing. The new **Refresh selected
  FM** action consumes the current matching ticket and re-runs full executable
  SHA, architecture, image, process-instance, date and bounded scan guards
  against that same selected process and mode. Refresh never automatically
  retargets a replacement PID or changes career. New generation releases old
  player selection; UID equality is not continuity evidence.
- After an observation, the GPUI watcher schedules a check every five seconds
  on the background executor. It uses the existing read-only OS adapter:
  creation time, architecture, canonical path, image base/size, stable
  date reads and a sampled save marker. It does not re-hash the file or scan player memory on
  a heartbeat. Full hash and scan happen only on explicit connection or
  refresh. No persistent process handle, background full scan or write.
- A changed date, unreadable or changed process, expired observation or
  other failed check drops all old player values and selection. Date changes
  (including backwards), changing date reads and expiry retain only the
  original ticket for an explicit same-process refresh. Other observed
  failures require selecting a process again.
- Each observation expires 120 seconds from capture start, even if every
  check matched. Monotonic time regression also expires it. Expiry is checked
  in rendering and in the watcher even when Workspace is busy. The heartbeat
  uses a nonblocking lock attempt; the five-second interval is a schedule,
  not a guarantee of OS-call latency. There is no roster scan on a tab or
  search change.
- The watcher has a cancellation flag and weak UI reference. Reconnect,
  refresh, clear, offline open, and app destruction cancel the old watcher.
  Delayed checks are ignored unless their exact generation/mode ticket is
  still displayed. Clearing also consumes all Workspace live candidates and
  the live ticket. No offline source, reports, drafts or settings are
  promoted or modified by a heartbeat.

## Honest scope

Process/date matches do **not** establish loaded-career identity, atomicity,
freshness of individual player fields, or that FM still displays the same
save. Same-process/same-day career reloads cannot yet be detected reliably.
The 120-second window bounds continued presentation of an old observation;
it is not a guarantee that values are current for that window. There is
no certified live source for the 27 modules yet and no live writer.
Do not infer employment, season statistics or manager visibility from
a successful check.

The new user-visible UI copy identifies the provisional state, the read
mode and process, stale/expiry reason, refresh and clear actions.
No file chooser in the live path; the separate offline path is retained.

## Verification

Portable Rust tests cover monotonic age, generation inequality, forward/
backward date changes, cancellation and ticket privacy, and the Windows
fixture checks an incorrect creation timestamp for the running test process
before a refresh/check could reach a game read. Workspace tests extend
non-Windows rejection and clear handling. The pinned Rust toolchain and
real Windows/FM2013 are unavailable in the authoring workspace; these tests
and GPUI compilation are **not run**. Existing npm regressions passed:
lint, typecheck, 475 Vitest tests, 153 Node tests, web build/bundle budgets
and manifest format. git diff --check passed. These are separate from native
verification and no actual game process was read or changed in this turn.

Required real-game cases: exit, relaunch, multiple instances, denied reads,
advancing game date, loading another career on the same day, manual refresh,
cancel/reconnect during a check, expired timer while busy, sustained
attached/idle resource budgets and no stale selected rows. The same-day
career case remains blocked by the missing independent career identity
signal. No L1/L3 or production gate is promoted. PR #193 stays unchanged.

## P0 follow-up — identity and acceptance boundary (2026-12-09)

Static review at `64c305228a32980fd7f33aab8e095f19951eaca1`: the observation ticket's incrementing generation is ManagerHub-local, not an FM load event. Process creation time distinguishes process instances; the sampled nonzero marker distinguishes some careers but not repeated loads. Date changes invalidate observations but are neither career changes nor revision proof. Object UID/class, cached address and equal values do not prove object incarnation. Actual game load generation, object incarnation, native revision and safe mutation state remain unverified. A matching heartbeat cannot resolve ABA transitions between checks. The existing two-minute expiry limits display duration, not stale-data correctness. No reliable A → A remediation is claimed; native writes stay disabled and no extra full scans are introduced.

Historical Windows evidence: A → A **FAIL**, sampled A → B → A, exit/menu/restart and same-date progression **PASS only for observed attempts**. B → B, rapid between-heartbeat reloads, reload during roster/refresh/open editor/pending draft, actual PID reuse, day rollover, disconnect/reconnect, cancellation and stale worker completion require repeated Windows evidence (**NOT TESTED** here). Pending native drafts/writer are not certified; no real write performed. Keep PR #194 draft. See the [QA reference comparison and evidence instructions](../research/fmrte/26-fm2013-live-career-marker.md#p0-independent-uid-comparison-qa).

## Late cancellation and request ownership (P0 follow-up)

Static review found a completion race: the native adapter may finish successfully before the user clicks Cancel, while GPUI has not yet received the result. The Workspace now rejects cancelled live admissions before retaining candidates/tickets. GPUI retains the exact request cancellation token across the worker handoff, ignores completions that no longer own the active request, and checks cancellation again at receipt. A cancelled live result is discarded and ForgetLive is serialized through the existing busy gate to clear Workspace candidates/ticket before another request can start. No additional scan, native offsets, write operation, or dependency is introduced. The new portable Workspace regression exercises cancellation at admission with synthetic responses; GPUI completion timing and real-game cancellation still require Windows testing. Native compilation/tests were not run in this authoring environment. This protects request ownership only: same-career A → A remains FAIL and actual game load generation remains unverified.

## Windows P0 lifecycle matrix

| Case | Result on FM2013 |
| --- | --- |
| A → A | **FAIL** in the prior Windows trial. The old observation survived a same-save reload. |
| B → B with a Player profile displayed | **FAIL** on follow-up. FM reloaded and GPUI retained the roster and selected player through a heartbeat. |
| A → B → A on the same date | **PASS** in the historical trial and the follow-up under a restarted process with a relocated image base. The B → A switch discarded an open B player profile. |
| Reload with pending native draft and transaction authorization | **N/A** for the read-only GPUI path, which issues neither. L5 stays **BLOCKED**. |
| Reload during acquisition / refresh | **NOT TESTED** with verified overlap. |
| Multiple reloads between two heartbeats | **NOT TESTED**. The sampled values can recur between checks. |
| Exit to menu and process exit / restart | **PASS** for prior observed attempts. Fresh admission under a new PID and relocated base also passed on follow-up. |
| Actual OS PID reuse | **NOT TESTED**. Creation-time rejection is covered by a controlled test. |
| Same-day time progression | **PASS** for the prior two-hour sample. |
| Calendar-day rollover | **NOT TESTED** on the marker build. |
| Cancel initial Load Game and explicit refresh | **PASS** for one attempt each on the release build with `a8aff25`. GPUI displayed the cancellation, left no roster and admitted B again on a fresh Load Game. |
| Disconnect and reconnect | **PASS** for the observed operations. Clear removed the roster and the selected-process refresh action. Fresh Load Game returned all 5,087 B candidates after both cancellation and Clear. |
| Cancellation after result handoff / stale worker after a new session | **NOT TESTED** at those Windows scheduling boundaries. Synthetic cancellation coverage remains separate. |

See the [Windows P0 evidence](../research/fmrte/26-fm2013-live-career-marker.md#windows-p0-follow-up-on-2026-12-09) for the native baseline, comparison scope and release measurements. Same-career invalidation, independently identified per-load generation and certified game mutation remain open.

## Interactive Windows follow-up — 2026-12-12

| Trial | Observed result |
| --- | --- |
| A → A, same date and PlayerStaff profile open | PASS for one UI-driven reload. ManagerHub reported a changed save marker, removed the roster and profile, then reacquired `2012-11-14`. |
| A → B, Club profile open | PASS for one UI-driven reload. ManagerHub removed the roster and club profile, then reacquired B on `2012-07-17` with 5,087 observed players. |
| B → B, Development Simulator with edited targets | PASS in one UI reload. Removing the old roster and reopening the same UID after reacquiring B restored default targets and zero adjustment. |
| B → A, pinned comparison | PASS in one UI reload. After invalidation and reacquisition, Rooney's A profile displayed A values and no B comparison pin. |
| Cancel acquisition and Cancel refresh | PASS for one UI trial each on B. Both removed the active roster and surfaced the cancellation message. |
| Three ordinary refreshes on B | PASS with the roster visible again in Editor Preview. |
| Exit to FM start screen and process exit | PASS. The old roster was gone after a heartbeat in the main menu. On FM process exit, Load Game reported the missing process. |
| Restart and installed reattach | PASS for one restart. FM reopened the saved QA copy under a new PID and the installed GPUI candidate admitted it. |
| Same-day progression and Save Game | FM2013 advanced the disposable A copy from 00:00 to 06:00 on the same day and saved it. Original hashes matched. |
| Calendar rollover and reacquisition | FAIL. After FM advanced from 14 November to 15 November at midnight, both the live observation and a manual refresh showed 14 November. By 16 November 10:15 the roster cleared on a marker change, but reacquisition still reported 14 November. FM's subsequent Save Game advanced the candidate date to 16 November on fresh acquisition. |

The [interactive acceptance report](54-windows-desktop-uat.md) names the before/after evidence and reports its limits. A matching heartbeat can still miss load transitions between samples. Repeated and overlapped reloads, and broader derived state invalidation beyond the installed sample, require separate trials.

## Installed candidate retest — 2026-12-12 to 2026-12-13 ICT

| Trial | Observed result on `a2ee485` |
| --- | --- |
| Unsaved forward rollover | **PASS** across two boundaries. At 15 November 00:00 ManagerHub invalidated with the changed date. At 16 November 10:15 the marker invalidated the old observation. Refresh or Load Game admitted the corresponding FM dates. |
| Backward reload | **PASS** for 16 → 14 November. The old observation had expired, Refresh rejected the marker and Load Game admitted the 14th. Scholes's age returned from 38 to 37. |
| Source-bound state on invalidation | **PASS** for the sampled profile, comparison pin and Development Simulator overrides. Reopened views used the newly admitted observation. A date-sensitive contract eligibility boundary remains untested. |
| Repeated same-career reload | **PASS** for two A → A reloads at the 14 November baseline. Two complete reloads inside one heartbeat remain unverified. |
| Reload during acquisition and refresh | **PASS** for the observed trials. Acquisition was armed before A → A and cleared on a changed marker. Refresh during A → B and fresh acquisition during B → A both reported a date change during reading with no roster admitted. Fresh Load Game admitted each resulting career. |
| Expiry, Clear and reconnect under sampling | **PASS** for the exercised transitions on one installed process. Attached and expired windows, peak private memory, reclamation and workload limitations are in report 54. |

The [installed retest and evidence index](54-windows-desktop-uat.md#installed-candidate-interactive-retest--2026-12-12-to-2026-12-13-ict) supersedes the stale-date result for this candidate while retaining the historical failure. L5 remains blocked and there is no change to the heartbeat, expiry or certified write policy.

The [bounded exact-build follow-up](../research/fmrte/26-fm2013-live-career-marker.md#bounded-static-load-generation-follow-up--2026-12-13-ict) traced load-utility construction separately from cleanup. The trial with a loading screen roughly 3.13 seconds after Select does not time completion. U27 still needs start/completion bounds for both reloads, the adjacent heartbeat observations, and an assertion that selection, comparison and simulator state cannot be reused on the obsolete observation. The current capture generation remains ManagerHub-owned. [Current release gates](55-current-release-gate-matrix.md#live-editor)

## Laptop reload evidence — 2026-12-13 ICT

Laptop trials reloaded A→A, A→B and B→B on `a2ee485`. Same-career trials cleared the old roster on an unstable save marker. The cross-career trial cleared the roster on a changed marker. After re-admitting A, the old comparison pin and the altered development scenario were absent. The timing brackets cover visible loading and completion frames. The application exposes the first match and invalidation states. Later successful heartbeat timestamps are unavailable, so the paired rapid-reload requirement remains open. FMRTE's A→B reload notification supplies a cross-career observation. A durable game-owned generation remains unverified. [Laptop U27 evidence](54-windows-desktop-uat.md#laptop-acceptance-follow-up--2026-12-13-ict)

## Bounded Windows and file-only follow-up — 2026-12-14 ICT

The October and November snapshots from Career C shared the same FM creation date and consecutive save counters. During C→C-Mid, the installed `a692617` observation was cleared with an unstable-marker message. The newly admitted observation reported 2014-11-20. FMRTE displayed the same savegame number for both snapshots. Its older contract page still showed Leyton Orient until a fresh Load Game and reopening, when it showed the same UID as a free player. The trial provides a normal multi-snapshot transition without timestamps for adjacent successful heartbeats.

Bounded disassembly of the hash-verified FM2013 image followed the two adjacent utility allocations, the game-object lookup after the wrapper and the subsequent property-tag call. The lookup returns an existing object's field through a nullable branch. The call path left successful-load publication and generation semantics unproven. No new live-read path or heartbeat frequency was introduced. Continue using the measured single-load brackets above. The rapid pair remains open until two completions and their adjacent heartbeat observations can be measured. L5 remains **BLOCKED**. [Follow-up evidence](54-windows-desktop-uat.md#release-host-and-acceptance-matrix-execution--2026-12-14-ict)

## Lazy player query lifecycle

Each query uses the current observation's generation and mode. The projection worker checks the exact-build admission context, process creation time, mapped image, career markers, roots and game date before and after a batch. Each object must also match its native identity signature and address-free indexed name and club relation. The worker bounds reads to a maximum of 256 identities and two seconds of object reads. Public mode masks restricted groups before projection.

One worker serializes field requests. Navigation cancels superseded requests and clears the active projection. Result publication checks the ticket, selected query and exact active worker token. This blocks an older worker after cancellation or replacement with the same query. The detail cache retains up to 256 rows under a 16 MiB payload budget. A cached one- or two-player batch can be reused within five seconds only after source and object checks. Its sampling time and the observation expiry are carried forward. Club analyses stream batches of at most 256 players. The search worker checks cancellation between 1,024-row chunks following its 200 ms debounce. Clear, expiry and source changes release the old result, cache, selection and index.

Club reducers use the same ticket for every batch and verify it again before publication. A rejected batch discards the aggregate and leaves processed, rejected and unprocessed counts. Fields missing on verified identities remain unavailable within an otherwise processed batch. Compact XI scores can outlive individual batches on the worker. Set pieces verify the selected outfield identities in a separate bounded read after optimization.

The view represents pending, available, partially available, unavailable, cancelled and failed reads explicitly. Expiry and stale-source rejections stay in the observation lifecycle. Cancel signals the worker and leaves the request cancelled until the user retries or changes selection. Retry is available for cancellation and transient read failures. Cache entries retain explicit row and byte costs. Insertion evicts least recently used entries as needed, and clearing drops both the cache and active projection.

These observations retain the existing five-second heartbeat and 120-second expiry. The current markers still leave same-file transitions between checks and same-date changes outside the validated sample as open boundaries. [Windows evidence](54-windows-desktop-uat.md#lazy-player-index-and-query-acceptance)

The bounded QA follow-up uses an ignored, opt-in Windows integration test to record reader admission and local generation, ten bounded field batches, five folds, cancellation at the final reducer callback, heartbeat outcomes and release. In the observed C-Mid→A switch the last matching heartbeat was at 39.683 s and rejection at 44.684 s from probe start. The installed app independently cleared the old C-Mid UI. On C→C-Mid the selected profile disappeared, and reopening the same UID showed neither the prior comparison baseline nor the allocated development scenario. Successful sampled same-file reloads leave the adjacent-heartbeat ABA case open. [Probe invocation](../../scripts/qa/README.md#bounded-reader-lifecycle-diagnostics) · [Windows retests](54-windows-desktop-uat.md#integrated-windows-acceptance-on-ba711cb--2026-12-15-ict)

On 16 December, a second opt-in probe held a 257-player ratings fold open after its first 256-player batch. During the observed C→C-Mid switch, the old ticket failed with `NoStableCareer` before the second batch. The caller received no aggregate. An independent GPUI state test covers the final publication gate on cancel, clear and replacement. The reader test and state test exercise controlled races. The timing of the final installed GPUI publication during a live FM transition remains open. [Controlled reader and publication results](54-windows-desktop-uat.md#installed-reconnect-and-pending-retests--2026-12-16-ict)
