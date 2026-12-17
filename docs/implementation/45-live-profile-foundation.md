# Live migration — object profile presentation foundation

Date: 2026-12-08. Scope: MH-02/MH-03/MH-05. Continues [ADR 43](43-live-editor-architecture-adr.md) and [P05](../product/05-live-object-profiles-ux.md). Source baseline `9198a54` plus the Live Editor documentation commits. This is not live data acquisition, full P05 acceptance or writer certification.

## Implemented source slice

The GPUI inspector previously flattened nearly every field of the current typed `SessionEntityDetail` into Info and grouped positions with attributes. `apps/desktop-native/src/profile.rs` now groups the existing source-qualified projection by entity and field family; `ui.rs` uses these groups for relevant tabs. The projection still uses the same `Workspace`/`SelectionSession` and permission boundary. There is no second DB, new dependency, live attach, data write, new field mapping or synthetic production value. Existing role/ability, draft and preset controls remain. New key labels in the grouped families use EN/VI and explicit known currency/frequency. Null is displayed as unknown, not zero. Restricted data is omitted in the Realism presentation as a defense in depth; domain-level filtering remains authoritative.

| Object | Grouped fields already delivered by the existing offline typed projection | Remaining live/UX evidence |
| --- | --- | --- |
| Player | Attributes; positions/feet; contract and parent/loan club; international caps/goals; existing Editor data when permitted | Actual season/competition Goals, Assists, Apps, Minutes, Rating and other observed stats; custom columns; contract clauses/bonuses/multiple records, availability, history, relationships, full validated live source |
| Staff | Staff ratings (Coaching); contract; restricted Editor fields | Exact role/jobs, employment history, season manager/coaching records, contract terms, full live profile |
| Club | Source roster counts, existing finance values and facilities | Actual roster navigation, competition results, season standings, transfers, debts/sponsorship, other in-game fields |
| Stadium | Capacity/seating/expansion; location | Tenant/ownership and detailed facilities, fixture use, attendance by season, other supported in-game fields |

International caps and goals are explicitly labelled as international career totals. They must **not** be reused as club season Goals/Assists. The current `PlayerDetail` in `crates/fm-save/src/game_db/person_data.rs` has no verified club-season statistics collection; `ContractDetail` contains only club, weekly GBP wage, dates, loan/job/squad number. `ClubDetail` and `StadiumDetail` in `crates/fm-save/src/game_db/entity_data.rs` likewise have no independently verified season event/attendance collections. These are mapping/verification gaps to close against the actual FM2013 views, not permission to invent values or a fake Season Stats tab. The profile classification is a bounded transitional presentation adaptation, not a new canonical schema or a substitute for typed live queries and the P05 metric registry.

## Next implementation gate

L1 exact-build, read-only native process admission: map the existing local research (`docs/research/fmrte/19-fm2013-reference-comparison.md`, `20-fm2013-live-snapshot-contract.md`, `24-fm2013-local-session-lifecycle.md`) to a reviewed Windows native boundary, reuse source-neutral domain query contracts, then L2 independent live field inventory. Add actual season/competition stats and custom columns only from an admitted data source. L5 writes remain disabled. Do not merge this candidate merely because the documentation or existing web regression passes.

## Verification status

Existing baseline checks in this checkout: `npm ci --no-audit --no-fund`, `npm run lint`, `npm run check` (475 Vitest passed, Node suites passed, typecheck, build and bundle budgets), `npm run format:check`, `git diff --check`; all successful. The initial Node run before dependency installation failed because Vite was not installed; the full rerun passed after `npm ci`. These checks do not execute the native Rust UI.

Two added Rust projection tests exercise object-specific grouping, localization of known contract/international labels, observed zero versus unknown, and refusal to present restricted fields in Realism. These are synthetic unit cases, not evidence of native live data. A clean Windows build, `cargo fmt --all -- --check`, native Clippy and Rust tests, and installed GPUI interaction/screenshots remain required. This authoring environment has no Rust toolchain or Windows FM2013 process; retrieval of the pinned Rust toolchain timed out. No live adapter, actual game edit, native build or visual acceptance is claimed. Existing Windows NO-GO PR #193 remains untouched.
