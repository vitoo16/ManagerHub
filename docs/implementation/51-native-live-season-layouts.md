# Native live season statistics layout preferences (L3 development)

Continuation of [50](50-native-live-club-contract-observation.md).
This implements the configuration portion of [P05 §6](../product/05-live-object-profiles-ux.md),
not a season-statistics decoder or a live write capability.

## User workflow

On the Player or linked Club profile, select **Season Stats → Customize
columns**. The current layout is loaded from app-private settings on the
first visit. The panel presents a horizontal header-only preview in the
actual selected order, available column names grouped by purpose, VI/EN
labels and units, a bounded bilingual search, and an explicit not-decoded
availability label. Add/remove, Earlier/Later (keyboard-focusable
buttons), Reset defaults, Save layout and Cancel operate on a dialog-local
draft. Cancel, profile navigation, source refresh and invalidation discard
an unsaved draft. Successful Save layout changes the preference only;
there is no FM memory write, save file operation, extra scan or new source.
The preview distinguishes defaults, saved columns and an unsaved draft.

Player default: season, club/team, competition, appearances, minutes,
goals, assists, average rating. Candidates include starts/sub appearances,
player of the match, discipline and goalkeeper stats.
Club default: season, competition, played, wins, draws, losses, goals
for/against, points and position. Other candidate columns include goal
difference and attendance; fixtures/results remain separately marked
not decoded. Staff has its own career/manager results layout; Stadium
has its own hosted matches/attendance layout. Those two layout records
and registries are implemented, but their native live object profiles
and UI entry points still require independent object decoders.

No synthetic match, season, team, competition, tally, zero, average or
calculated win/occupancy rate is produced. The current evidence does not
establish season table offsets for the admitted FM2013 executable.
The configured headers are requested presentation fields and do not
establish field existence, visibility, read or write support. The
header-only preview is identical in both observation modes; hidden
abilities and other editor-only fields cannot enter this public catalogue.
Filters, sorting and scope aggregation will be enabled only against
independently verified observed rows.

## Settings and boundaries

The save-session `live_stats` module owns the public candidate column
catalogue and versioned `managerhub.liveStatsLayouts.v1` settings. It
validates at most 16 distinct columns per type, at least one column,
known stable IDs and correct object type. Unknown fields, hidden IDs,
unsupported schema, malformed JSON and over-limit files fail closed.
Draft methods enforce the same constraints and only replace their
specific type. Both read and write enforce them independently of the UI.

Workspace resolves `settings-v1/live-stats-layouts.json` in its existing
app-private settings root. No UI-supplied paths. It reuses the safe
bounded read, cross-process catalogue lock, expected-value comparison
(including absence), and atomic record replacement primitives that are
used for appearance preferences. Concurrent changes conflict instead of
silently overwriting. On failure the panel clearly shows the default
preview, disables editing until a successful reload, and does not
replace an invalid file. The record contains only schema and ordered
column IDs, no live data, IDs of game entities, pointers, paths, or
mode-specific values. Settings requests are independent of live tickets,
selected save, library views and the existing portable appearance backup.

## Verification and next evidence

Added Rust tests for default coverage, bilingual search, object type
constraints, invalid/duplicate/empty/oversized layouts, draft
cancel/reorder/reset/apply, version and corrupt-record preservation,
roundtrip/concurrent conflict, and Workspace persistence without any
selected save or live ticket. They were not executed here:
`cargo test --locked -p managerhub-save-session -p managerhub-desktop-native live_stats`
returned command not found. A Windows native build/UI run is also not
available in this environment.

Executed PASS: `npm run lint`, `npm run check` (475 Vitest, 153 Node tests,
typecheck, web build/bundle budgets), `npm run format:check`, and
`git diff --check`. None of these is GPUI or actual live game acceptance.

Next evidence needed: inventory same-game season/competition objects for
ordinary and dual players, goalkeepers, loans, current and historical
seasons; independently map scope and fields against the game UI. Staff
and Stadium require separate identity/relationship decoders. No
L0–L7 or D0–D6 gate promoted; no writer enabled.
