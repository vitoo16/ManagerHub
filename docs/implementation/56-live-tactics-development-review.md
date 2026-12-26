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

## Role cards and seasonal development

Show each role once per position, with its best eligible duty score. Put the short VI/EN role explanation and supplemental duty choice on the same card. The selected duty drives evidence, strengths, gaps and training. Use the static formation map, no movement simulation. Keep the original web palette, focus visibility and seven rating tiers.

The three-season scenario starts from observed ratings. Each year's virtual CA is observed CA plus the change in the target position's advisory RCA since the initial snapshot. Refuse missing or dynamic PA, insufficient role coverage, invalid age or missing RCA. Stop at PA. Locks and unknown attributes cannot receive a gain. Manually entered values are goals only. One increment per attribute per season at most. Point budget spans all seasons. Fewer changes can be used when there is insufficient capacity.

The following thresholds are product assumptions for comparison. They have not been fitted to FM2013 saves. Annual capacity is 5 units at 15–21, 4 at 22–25, 2 at 26–29, 1 at 30–32 and maintenance from 33. Physical slots taper sooner and speed work ends at 29 in this scenario. At 16+ an increment costs two units. The plan never stacks strength with acceleration, agility or pace gains in one season. Already exceptional players keep their ratings. Strong, large profiles (strength 16+, height 185 cm+, weight 85 kg+) incur a higher speed workload. Height or weight does not alter injury proneness. At observed susceptibility 15+ reduce annual capacity by one and defer physical work in year one. Reserve one unit for first-season retraining below familiarity 10. Missing size or susceptibility limits physical slots. No inferred match minutes, diagnosis, automatic position increase or injury probability.

Age trends and strength context are informed by [age and physical performance](https://pubmed.ncbi.nlm.nih.gov/41133575/) and [strength and sprint performance](https://pubmed.ncbi.nlm.nih.gov/23542878/). [Injury risk factors](https://pubmed.ncbi.nlm.nih.gov/39985321/) span multiple domains. None supplies the numerical game rules above. Validate the assumptions against independent season snapshots by age, position, minutes and time lost before treating them as predictions.

## Live apply and no-reload acceptance

The unverified writer remains recoverable in the original PR history at c193b335162af42dc7d93449f8b1b88ef434705c. It is excluded from the candidate executable. The earlier implementation could return success with skipped fields, present all drafts as saved and clear local overrides as if undoing game edits. No field is certified in this revision.

Target journey: select player → stage diff → explicitly apply once → observe that same career without reopening it → refresh only affected projections and aggregate caches after verified readback. FM Save Game persists the career. A normal search must never discard pending changes. Do not confuse a synchronous UI return with verification. A change to the source or the expected previous value must reject the operation. Keep failures pending. Require a new verified transaction for reversal. No unsupported bulk apply, silent fallback, automatic retry, hidden CA adjustment or substitution of disk writes.

Before release run fmt, strict Clippy, workspace tests, release-native and actual Windows checks for A/B/C and C-Mid. Include min-size stadium scroll, ten tabs, VI/EN, both themes, keyboard navigation, real DPI, source changes in flight, retained fields after failed apply, and independent same-game verification on a disposable QA career per 44. An idle heartbeat alone cannot prove identity. L5 blocked, production NO-GO.

## Development navigation and seasonal feedback

Within an Editor Preview observation, keep a plan per open player, position, role and concrete duty. Return to the last duty when revisiting a role. Selecting the active position again preserves locks and manual targets. Reset clears all plans for that player. Closing or evicting a player tab discards its plans. A change of observation or exit from preview clears every plan. These plans exist only in memory.

Each season displays the projected CA change from the previous season and role fit alongside attribute increments. The summary counts increments separately from workload units and CA. Distinguish missing measurements from observed injury proneness. Show when potential or training points are exhausted. Manual targets can remain unmet.

Pending Windows check — change a Support plan, switch to Attack, visit another player and return. Check both duties, the pitch, locks, budget and projection in both languages at minimum width. Repeat after closing the tab, opening an eleventh tab and changing career. Verify that no previous plan crosses the observation boundary.

## Native profile navigation

Use the web palette, Be Vietnam Pro and section underline for the native profile tabs. The current page contains up to three profiles in compact mode and five otherwise, within the existing ten-profile limit. Arrows switch pages. Ctrl+Page Up and Ctrl+Page Down cycle individual profiles. A wide tab shows the player's club or the object UID. Keep the full name and UID in the detail header. The last closed profile returns compact mode to the list. Eviction and explicit close both clear the matching selection and retire player plans while keeping pending editor drafts.

Compact profiles scroll the header with the data. Player and staff drafts also move the header into the scroll area. Staff presets belong to the Editor section in Editor Preview. Public mode has no preset actions. The stadium remains read-only and unknown values stay unavailable.

Pending Windows verification includes both themes and languages at 702 × 512 and a wide window. Check ten mixed profiles, keyboard wraparound, opening an eleventh profile, closing an inactive tab, last-tab return, long translated properties, pending edits, the final stadium row and role changes while scrolled. These changes carry no release or live-write certification.

## Dashboard and player finder

Dashboard previews four matches from the same source-bound player query used by the 25-row list. The order control switches between UID and name. The staff filter selects dual PlayerStaff records only. Bare input keeps the existing name or numerical UID behaviour. Use uid:5108390 for an exact lookup. Invalid explicit UIDs, empty results, work in progress and a failed search have different messages. Retry starts a new search without reloading the career.

Enter opens only a unique result. While a worker runs, the intent belongs to that request and workspace. Changing the search or filters, navigating away or invalidating the observation cancels it. Local editor drafts are grouped by UID on Dashboard, five profiles per page. Closing a profile leaves its editor drafts available within the same observation. Development scenarios have a separate lifetime. These changes do not write to FM.

Pending Windows checks include an accented name, exact UID, malformed UID, immediate Enter followed by replacement text, ambiguous results, filter changes during a search, opening the full list, a career switch during publication and reopening a closed draft. Check narrow VI and EN layouts and verify that Public mode has no draft list.

## Role comparison and training outcomes

In Editor Preview, pin one player under Compare. Select another player, choose a position, role and duty under Tactics and open Compare. Both players use the open player's target and observed ratings. Changing duty here also selects that duty's existing training plan. Manual targets, draft edits and forecast gains stay out of the comparison.

The domain joins by attribute key. A rating outside 1–20 or absent on either side removes that attribute from both scores. The shared coverage denominator includes all duty weights. The canonical 65% threshold applies to the pair, so an individual score can differ from the comparison score. Each card orders up to three advantages by absolute difference times duty weight. Familiarity is displayed independently. No league percentile or match outcome is inferred.

Tactics contrasts the active duty with the best fully observed duty of another role at the same position when both have complete evidence. Emphasis uses differences in the share of each attribute's weight, so a longer list of demands alone cannot increase its importance.

The seasonal summary compares observed ratings, projected ratings and the requested goal. Explicit goals override the global benchmark. Locked gaps remain visible. Unknown ratings are counted separately. The top three gaps are ordered by remaining distance times duty weight. Missing familiarity reserves first-year training time conservatively and stays unknown.

Pending checks include swapping the pinned player, switching between Support and Attack on Deep-Lying Forward, changing the position in Tactics, incomplete ratings, locked targets, career invalidation, compact VI/EN and Public mode. No Windows or release gate is advanced by this change.

## Finding replacements from Tactics

In Editor Preview, select a position, role and duty and choose Find replacements in this role. Review the duty, minimum familiarity (10, 15 by default, or 18 out of 20) and club filter before starting the ranking. The existing 4-3-3 slot search remains available. A verified source club is preferred for the outside-club filter. Its name is shown.

The replacement ranking excludes the source UID. It uses exact native positions and the same FM2013 duty weights and attribute aliases as Tactics. Only complete duty evidence qualifies so that all scores use identical demands. Familiarity is an eligibility threshold, not a score bonus. Missing ratings and unknown familiarity remain unavailable. Fees and willingness to move are outside the ranking. The existing cancellable projection fold and 25-row limit apply, with ties ordered by UID. No partial shortlist should appear after a batch failure or cancellation.

Compare with source pins the original player and opens the candidate under the exact duty. Existing plans for other duties remain separate. Back to shortlist returns the previous observation-bound ranking when the request still matches. Rerunning discards the previous list. Ordinary profile navigation and a new search remain available.

Pending Windows checks include a dual-duty striker, a wide position, another club, a missing required rating, a late-batch candidate on Career C, cancellation and career replacement during ranking, switching between two comparisons, both languages at minimum width and Public mode isolation. No build or release claim.

## Read-only preparation for Native Writes and Auto Match CA

Ctrl+S checks one ordinary Player in Editor Preview on FM2013 13.3.3f359652. The first numeric edit records its observed value. Later edits retain that value until the draft is reverted or discarded. The check rejects unsupported, mixed-UID, stale or text drafts as a whole. It prepares a single uncached RATINGS + ABILITY projection on the existing worker, compares the observed RCA inputs and keeps all pending edits. A single Passing draft reports its original, proposed and conflicting live values. No result grants permission to write. Changing a draft, canceling or retiring the observation invalidates the pending check.

The live overview keeps the original advisory RCA separate from the local preview. Ratings, both feet, position familiarity and explicit CA/PA edits feed a cloned input. A preview never copies advisory RCA into CA or raises PA. The embedded FM2013-research-v2 profile marks its formula INFERRED and certifiedForAutoMatch false. An accurate reread does not certify the model.

The shared person expiry preview uses a single linked record, its existing expiry, the career date and a checked calendar extension. It does not establish the contract type. No staff or contract write is available.

Pending verification on Windows
- In a disposable Editor Preview career, change Passing once and check the original, proposed and freshly read rating. Verify that no FM value changes and the draft remains. Repeat after changing the source value independently, moving to another player, canceling, reloading and closing FM.
- Check a second player's draft, a mixed preset, unknown ratings, dual PlayerStaff, dynamic PA, CA above PA, an ambiguous position, foot changes, absent contracts and February expiry dates. Confirm that controls and status text stay reachable at minimum size in VI and EN.
- L5 still needs independent career/load identity, a live field-specific mutation guard, explicit confirmation, verified post-write readback, persistence via FM Save Game and negative evidence per 44. The synthetic transaction is test-only. Auto Match CA additionally needs independently validated FM2013 calculations, an approved CA write path and separate admission. No gate is promoted here.

## 2026-12-21 preflight regression

- Preview and Ctrl+S share validation of the first observed values. A missing position differs from an observed zero. Raw rating changes that round to the same displayed value invalidate the comparison between the current projection and the fresh read. Only a digest is retained for that comparison. This does not establish career or load identity.
- The Rust and TypeScript draft decisions require certified weights and formula, supported compatibility, complete weighted inputs and positions, one natural position with no secondary accomplished position, and bounded CA/PA. The current profile remains inferred. No live mutation was attempted.
- Linux ran 104 passing Rust tests with one ignored across desktop-native, domain and fm-live. Windows MSVC cross-target Clippy passed with warnings denied for these packages plus fm-save and save-session. Vitest passed 479 tests, Node passed 165 with two skips, and four separate RCA validation tests passed on synthetic evidence.
- Installed Windows release-native, FM2013 UAT, persistence and recovery remain unverified on this candidate. Production remains NO-GO.
