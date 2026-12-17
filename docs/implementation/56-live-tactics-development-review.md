# Live tactics and development review • PR #195

## Scope and source of truth

Read alongside 43, 44, 53 and 55. This review covers the paths changed by #195 and maps the rest of the product to the existing MH-01–27 ledger. These are design and verification requirements. No promotion of a D or L gate.

| Workspaces | Required behaviour |
| --- | --- |
| MH-01/02/03/05/27 | One live session. Keep separate tabs by object kind and UID. Search preserves pending drafts. Source change invalidates observations. Show preview, pending, rejected, verified and unknown outcomes separately. |
| MH-04/06/09/12 | Carry a role and duty into comparison and recruitment. Compare one player against their strongest other role for that position. Only offer cohort rankings with a named population, date, eligible count, complete read and comparable coverage. |
| MH-07/08/10/11/16/17/18 | Pitch selections explain receiving zones, supporting runs and tradeoffs. Keep XI optimisation and set pieces scoped to the existing bounded readers. A drawn run is an illustration. Telemetry and event maps require observed event data. |
| MH-14/15/25 | One development scenario per player and target. Separate training advice from editor requests. Compare the original and proposed profiles, keep locks and flag missing inputs or infeasible budgets. |
| MH-13/19/20/21/22/23/24/26 | Retain the original limits in 53. Never infer a staff attribute, renewal, budget, morale, stadium owner or squad recommendation from a preset. Show missing evidence and its source. |

## One selection across pitch, explanation and development

Use the current observation, UID, position, role ID and duty. Derive every view from that choice. The catalogue in packages/domain/src/fm2013-roles.json has 28 roles, 15 positions including SW, and 97 concrete position-role-duty combinations after excluding automatic. Use the edition resolver. Preserve the personalised role even if users change the benchmark.

Example acceptance task with UID 5108390 on a matching QA career. Select ST, compare Deep-Lying Forward on support against Advanced Forward on attack, then switch to AMC. Show the actual observed familiarity on a 20-point scale, the evidence coverage and the separate ManagerHub role score. Derive the score from crate roles.rs with duty-specific weights. Below 65% coverage show unavailable. Never fill an unknown with zero. Rank available choices and show measured attributes behind each hypothesis. For a player suited to receiving and distributing, show first touch and passing. For a runner, show off-ball movement and finishing. Explain the sacrifices when switching. A gap to the same player's next role is distinct from a league percentile. Never hardcode Rooney ratings.

## Development and conversion

1. Start with a same-snapshot baseline. Select a target position and duty. Present a conservative training route, a budgeted what-if and a separate explicit editor diff. Never equate a training cycle, a CA point and an attribute increment.
2. Use development.rs for allocation. Each step prioritises weight × remaining gap under the benchmark. Keep unknown values and locked skills untouched. Report unused points. Show which original-role strengths are at risk if proposing redistribution. Re-score both roles after each change. Preserve PA and current CA. Advisory RCA does not authorise writes. No promise of time to natural familiarity.
3. A useful next experiment is a pivot role, e.g. ST support to AMC playmaker. Compare shared demands, weak foot, coverage and the largest new deficits, then allow one or two priorities. Test the proposal against observed minutes and later dated snapshots. Require evidence before claiming improvement.
4. Training-load context comes from the [FM13 community guide](https://www.fmscout.com/a-individual-training-guide-fm13.html). The [later SI training manual](https://community.sports-interactive.com/sigames-manual/football-manager-2023-touch-and-console-edition/training-r4753/) provides UX context only. Neither establishes FM2013 engine probabilities or a certified CA model.

## Interaction and motion

The legacy packages/ui/src/styles.css and native palette already share the dark surfaces and mint accent. Preserve Be Vietnam Pro where available, tabular numbers, seven rating bands and visible focus. Use a single pitch with keyboard alternatives. Keep the inspector beside it when space permits and wrap on small widths. Use a scrubber, pause, replay and reduced motion. On other tabs use motion only for a named comparison, e.g. attribute changes, season timeline or comparison delta. No ornamental continuous rendering in the background. The separate browser motion study is a design prototype only. GPUI remains the target renderer.

## Live apply and no-reload acceptance

The unverified writer remains recoverable in the original PR history at c193b335162af42dc7d93449f8b1b88ef434705c. It is excluded from the candidate executable. The earlier implementation could return success with skipped fields, present all drafts as saved and clear local overrides as if undoing game edits. No field is certified in this revision.

Target journey: select player → stage diff → explicitly apply once → observe that same career without reopening it → refresh only affected projections and aggregate caches after verified readback. FM Save Game persists the career. A normal search must never discard pending changes. Do not confuse a synchronous UI return with verification. A change to the source or the expected previous value must reject the operation. Keep failures pending. Require a new verified transaction for reversal. No unsupported bulk apply, silent fallback, automatic retry, hidden CA adjustment or substitution of disk writes.

Before release run fmt, strict Clippy, workspace tests, release-native and actual Windows checks for A/B/C and C-Mid. Include min-size stadium scroll, ten tabs, VI/EN, both themes, keyboard navigation, real DPI, source changes in flight, retained fields after failed apply, and independent same-game verification on a disposable QA career per 44. An idle heartbeat alone cannot prove identity. L5 blocked, production NO-GO.
