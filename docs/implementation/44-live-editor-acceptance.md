# Live Editor — implementation and acceptance gates (L0–L7)

Date: 2026-12-08. Target: [ADR 43](43-live-editor-architecture-adr.md) and [P05 object UX](../product/05-live-object-profiles-ux.md). Existing D0–D6 evidence and PR #193 remain unchanged; this is a new gate plan, not evidence of a pass. All 27 modules and seven delivery phases continue. No production release until applicable gates are verified against the exact integrated commit and installed Windows candidate.

| Gate | Deliverable | Required evidence |
| --- | --- | --- |
| L0 | Architecture, inventory and data-source contract | Accepted primary live workflow; audit current Workspace/SelectionSession and source-bound usages; field family inventory from actual FM2013 UI with status/source/visibility and no new runtime capability. |
| L1 | Native connect/disconnect, exact-build identification, read-only | Real FM2013 running/loaded detection, not .fm picker. Known x86 profile, PID reuse/restart/hash/unsupported/no career/access-denied tests, multiple-process selection, clean attach/detach; least privilege and no writes. Mock/fake transport tests private/test only. |
| L2 | Bounded live reads and mapping | Independently validated ordinary + dual PlayerStaff, staff, club, team, stadium, nation/competition. Verify UID, links, values, season/competition, contract variants individually against same-game views (and forensic reference where applicable). Report completeness and missingness. No blind offsets or general claims from earlier one-career evidence. |
| L3 | Shared session and source migration | All 27 module requests use same current source/revision, no per-tab decode/scan, invalidation on game progress/new career/exit, managed club/viewed club distinction, no hidden leaks into Realism, preservation of existing saved plans/libraries and offline historical context. |
| L4 | Distinct object profiles and public stats | Actual four profile types and relevant additional types, native fields per P05, verified public season Goals/Assists/Apps/Minutes/Rating etc in both modes, detailed contracts incl. available clauses/bonuses/loans, custom column selector/filter/sort/persist/reset, real-game tab/field parity and Windows screenshots/interaction checks. |
| L5 | Certified live apply | First exact field single-record proof on disposable test career, explicit consent, real same-game effect without reload, fail-closed stale/partial/negative, before/after unrelated entities and game persistence via FM Save Game; independent career and class variants; then expand CA/PA/ordinary/hidden/staff/club/stadium/contract/preset/mass/Heal/Fitness/Morale per proven field + operation. No auto-match or bulk until separately admitted. |
| L6 | Resilience, performance, accessibility | Installed process lifecycle, repeated reconnect/refresh, cross-career isolation, cancellation, stale handles, recovery conflict states, memory/idle CPU/load budgets, 10k/50k/150k cohorts where supported, DPI keyboard/a11y, no regression in offline analysis or app data. |
| L7 | Production acceptance | Exact clean integrated commit, independent Windows installed UAT with FM2013 running and all applicable journeys, full 27 scope, security/signing/license, no unresolved release-blocking defects, reproducible receipt and owner review. Keep writer disabled on unknown fields/builds. |

Implementation in progress: [native process observation (L1 candidate)](46-native-live-process-reader.md). This does not admit a loaded career or mark L1 passed.

## Release scope (owner-approved 2026-12-12)

Use `release-native` for the GPUI candidate and `release-legacy` for the retained Tauri transition host. Both include the unchanged shared `full` regression profile; the historical combined `release` remains reproducible. See [migration verification contract](26-rust-desktop-feature-preservation.md#12-verification-strategy--exact-sha-release-gates). The native automated candidate gate requires locked packaging, exact installer and manifest provenance and portable plus installed no-save smoke at the same resource limits. Its clean-source receipt does not establish any L0–L7 gate by itself. U51 remains failed for legacy. U44 and the strict Career A Editor comparison passed on the installed `a2ee485` candidate. The GPUI release remains NO-GO pending remaining interactive cases, wider independent field and lifecycle coverage, and applicable release gates. Native writes and Auto Match CA remain disabled. See the [installed candidate retest](54-windows-desktop-uat.md#installed-candidate-interactive-retest--2026-12-12-to-2026-12-13-ict).

## Minimum acceptance case inventory

The [current release-gate matrix](55-current-release-gate-matrix.md#live-editor) reconciles candidate evidence and remaining blockers for each L gate alongside the independent desktop migration and module requirements. L5 remains **BLOCKED** pending safety evidence and separate explicit owner authorization.

| Case | Action & expected result |
| --- | --- |
| ATT-01 | FM closed: Load Game returns no-process with recovery. |
| ATT-02 | At main menu/no career: no active DB, no writes. |
| ATT-03 | FM2013 career running: Load Game detects and indexes current session without any file picker/CSV or reload. |
| ATT-04 | Wrong build/hash/architecture, access denied, multiple candidates: explicit safe state, no mistaken attach. |
| ATT-05 | Exit/restart/image relocation/PID reuse; same process loads different career or advances date: old tokens, selections and drafts invalidated or safely refreshed only when identity proven. |
| DATA-01 | Player/PlayerStaff exact UID, identity, links, ordinary/hidden/foot/position fields compared under respective modes; reference comparison does not establish graph completeness. |
| DATA-02 | Staff, club, team, stadium, nation and competition identities/links and all required field families verified separately, unsupported items counted. |
| DATA-03 | Season stats field-by-field: compare goals, assists, appearances, minutes, avg rating, disciplinary, GK and available other native metrics in FM2013; current vs previous, league vs cup/all, international vs club, transfer/loan season; observed zero vs unknown. |
| DATA-04 | Contract full/loan/youth/free agent/staff/multiple contract types; wage units, dates, role, bonuses, clauses, fee/contribution; no false-expired unknown dates. |
| UI-01 | Four distinct object detail profiles and appropriate tabs; follow object links and back preserving source/search/scroll; restricted values not generic properties in Realism. |
| UI-02 | Customize season/list columns add/remove/reorder/search/reset/apply/cancel; per-type preference survives restart, unknown/restricted values cannot bypass permission; accurate sort/filter and scope. |
| UI-03 | VI/EN, dark/light, keyboard/table focus, 100–200% DPI, long names, zero, empty/partial/loading/stale error, narrow/wide inspector. |
| UI-04 | All MH-01..27 navigation and source-backed functionality; no repeated full scan when selecting another module. |
| EDIT-01 | Read-only, unsupported key/build, Realism, stale expected-old, wrong UID/class and unsafe game state reject; no permission escalation or arbitrary address mutation. |
| EDIT-02 | Explicit confirmed single-field live edit on disposable career; verify exact byte count, independent readback and actual in-game value without save reload, unchanged unrelated fields, new revision and dependent module update. |
| EDIT-03 | CA/PA, ordinary, staff, club, stadium, contracts and other operations individually certified; dependent rules and safe source state verified. No capability promotion merely from a fake transport test. |
| EDIT-04 | Mass Edit/preset scope and counts; failure/short write, game mutation, cancellation/exit mid-transaction and rollback conflict; show truthful partial status; Undo as fresh certified compensation. |
| EDIT-05 | Game continue and FM Save Game, close/reload in FM for persistence verification; ordinary application does not require reload; source backup/test hashes preserved if game did not save. |
| PERF-01 | On installed native app, repeated no-game and attached-idle measurements including whole app process tree; retain existing ADR resource gates (no-save stable 200 MiB/peak 350 MiB, no 4 GiB footprint); publish attached live workloads and game baseline separately. |
| PERF-02 | Real cohorts, bounded read/index wall time, memory/GPU/CPU, browse/search/details/stats query and custom columns, tab navigation, cancellation, repeated connect/disconnect, post-close reclaim. No hidden full mirror or active busy-scans. |
| RELEASE-01 | Clean Windows account/VM installer, upgrade, uninstall, offline local operation, settings and prior user data, signed/distribution review and exact SHA receipts. |

## Execution and evidence rules

- First work item after L0: connect/read-only capability and process identity on Windows, using existing research as hypotheses. Use independently implemented verified transport, not commercial editor code or a shipped probe. Do not set capability flags or inject code while researching.
- UI vertical slices use real verified data from same session. Public stats and contract detail are required product outcomes, not optional visual ornament. An unverified field/tab is a tracked research gap rather than a fabricated placeholder, and field admission is independent of editing.
- Record exact commit, environment, game build, object/mode, step, expected/actual, PASS/FAIL/BLOCKED/NOT TESTED/N/A with justification, redacted evidence, defect ID and retest SHA. Use private local evidence storage for raw saves, screenshots containing private information, memory and binary artifacts; do not commit proprietary assets/raw memory.
- Existing [Windows acceptance report](https://github.com/vitoo16/ManagerHub/blob/87408b49a5ba026f3d1f501810924a8e64978277/docs/implementation/windows-acceptance/WINDOWS-FULL-ACCEPTANCE-REPORT.md) is on draft PR #193, not assumed merged into this branch. Prior Windows coverage is not evidence for the new live flow. Preserve prior tests/gates and historical reports; separate live certification from file-write certification, and review changes to release profile only after measured/source-backed replacement evidence. No module marked complete by this plan.

## P0 hold — 2026-12-09

ATT-05/L1/L3/L6 remain open: same-file reload can retain the marker; sampled agreement is not load-generation identity. DATA-01 requires independent exact UID sets for both careers and class/field comparisons, not just counts. A QA-only comparator is described in [research 26](../research/fmrte/26-fm2013-live-career-marker.md#p0-independent-uid-comparison-qa); no new real-game results are claimed. L5 and L7 remain blocked; all native writes disabled, no production readiness claim. Keep PR #194 draft. Windows release resource gates remain no-save stable 200 MiB / peak 350 MiB. Prior measurements are not exact-head installed release certification.

The Windows follow-up reproduced the same-career defect on B with a
profile open. Fresh native observations and independent FMRTE exports
matched exactly all 4,058 A UIDs and all 5,087 B UIDs, with zero
discrepancies in 65 fields per UID. The UID comparisons passed as opt-in
Windows tests. DATA-01 remains open pending independent class and
remaining field comparisons.
L5 native Passing, Apply Changes, FM Save Game persistence and separate
Undo certification remain **BLOCKED**. PERF-01/02 and RELEASE-01 remain
open. [Windows P0 evidence](../research/fmrte/26-fm2013-live-career-marker.md#windows-p0-follow-up-on-2026-12-09).

## Laptop acceptance evidence — 2026-12-13 ICT

The laptop repeated same-career and cross-career invalidation on `a2ee485`. The tested A reload cleared the selected profile, comparison baseline and development scenario. The rapid pair and a game-owned load generation remain open. The laptop also provided an independently confirmed dual-club loan, a youth expiry sentinel, a domestic cup comparison and a distinct reserve comparison. Windows exposed direct scaling through 175%. L5 remains blocked, Auto Match CA remains disabled, and GPUI release remains **NO-GO**. [Laptop evidence and candidate scope](54-windows-desktop-uat.md#laptop-acceptance-follow-up--2026-12-13-ict)

## Windows release tooling and current acceptance — 2026-12-14 ICT

The explicit smoke host produced an integrated 14/14 receipt on `a692617` with PowerShell 7.7.0 and unchanged resource and integrity checks. The final exact clean-source candidate `a21b60d823e6d0d8da8d8769463e31ac8427818c` also passed 14/14, with 340 Playwright cases, 278 Rust tests, and five launches per smoke mode. Career C adds an independent U20 trial and missing-expiry reference, an after-trial free-player comparison and U38 same-date competition, goalkeeper, substitution, penalty and international evidence. The 10,000-player bound prevented the post-trial ManagerHub profile comparison. The directly supported 175% Windows preset received interactive coverage. A real 200% display and a disposable installer environment are still required. L5 stays **BLOCKED** and Auto Match CA stays disabled. [Exact receipts, retests and limits](54-windows-desktop-uat.md#release-host-and-acceptance-matrix-execution--2026-12-14-ict) · [Current matrix](55-current-release-gate-matrix.md)

## Lazy player queries — 2026-12-14 ICT

The exact-build reader resolved Nathan Eccleston (UID 28011399) on both disposable Career C states. The 21 October 2014 sample shows a contract expiring 27 October with recorded raw wage 0. The 20 November sample shows the same UID with an empty contract vector and no club link. Independent FM and FMRTE evidence from the prior run supplies the trial and free-player context. The changed reader passed the strict 24-field comparisons for 4,064 Career A UIDs and 5,087 Career B UIDs.

These results close the sampled 10,000-player lookup failure. L2, L3, L4 and L6 retain the broader mapping, consistency and workload cases. L5 remains **BLOCKED**, Auto Match CA remains disabled, and GPUI remains **NO-GO**. [Exact Windows evidence](54-windows-desktop-uat.md#lazy-player-index-and-query-acceptance)

## Integrated Windows acceptance — 2026-12-15 ICT

Exact `ba711cb` passed 14/14 and both five-launch smokes. Its installed binary repeated the trial transition, completed the sampled roster/Club/Recruitment journeys, and cleared source-bound UI during A→A, A→B→A, B→B and C→C-Mid. The same-source reader repeated strict A/B parity. The actual DPI samples exposed a minimum-window roster defect. Full DPI, exact work-overlap timing, game-owned load generation, isolated installation and reviewed signed distribution are still required. L5 remains **BLOCKED**, native writes and Auto Match CA stay disabled, and release remains **NO-GO**. [Exact receipts, desktop cases and limitations](54-windows-desktop-uat.md#integrated-windows-acceptance-on-ba711cb--2026-12-15-ict)

On 16 December, the installed `720303d` reattached to a new FM process. Its live season summary matched two independently recorded penalty splits. Minimum-window UID results passed in EN and were hidden in VI. The compact layout correction addresses that failure. Controlled Windows reader and GPUI state tests cover a cross-career change between field batches and rejection of an obsolete projection worker at publication. Actual 200% and the adjacent-heartbeat transition remain open. [Candidate retests](54-windows-desktop-uat.md#installed-reconnect-and-pending-retests--2026-12-16-ict)

### Owner-authorized QA trial on the Watford B copy

The owner separately authorizes an isolated pre-certification trial on MH195-QA-B, FM2013 13.3.3f359652, Player UID 66, Passing 14 → 15, independent readback and restoration of the exact original value. This trial may precede L5 certification. Keep the original save immutable and exclude trial code from release binaries. Recheck the live identity, class, safe edit state and original value before mutation. Stop on ambiguity, including before compensation. Record observed results separately from simulations. Production writes, bulk edits and automatic CA changes still require their respective approvals and evidence.

An advisory RCA above PA is informational. It does not by itself invalidate a player or a draft, establish a model error, or authorize a CA or PA change.

On 2026-12-23 the owner extended the [isolated QA trial](54-windows-desktop-uat.md#watford-remaining-63-round-trips) to the remaining 48 attributes and 15 position or foot fields of the same player on that copy. Read back and restore each field before proceeding. No saving, CA/PA changes or production authorization is included in this extension.
