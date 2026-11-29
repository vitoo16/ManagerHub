# Production continuation batch — 2026-11-29

Scope: extend the established draft stack after `d58f6c5` (set-piece intelligence); no main merge, release, or additional native writer authorization. The feature ledger tracks all 27 workstreams; an implemented slice is not a production acceptance claim.

| Implementation slice | Module coverage | Branch |
| --- | --- | --- |
| Same-save opposition, contingency Plan C and leadership | MH-16/17/20 | feat/matchday-operations |
| 1/3/5-year retention, goals and succession | MH-19/21/23 | feat/club-continuity-strategy |
| Reversible rule-based tactical alternatives and four staff perspectives | MH-08/24/26 | feat/offline-staff-advisor |
| Observed training gaps and manual post-match report | MH-15/18 | feat/training-match-review |

## Architecture and hygiene

- Shared structure validation, source/plan-scoped XI resolution, role weighted gaps, date validation/anniversary, optimizer, comparison, CSV encoding/download/filename and lazy visited-tab state. No second optimizer, duplicated report encoder, additional persistence engine, external service, runtime dependency or native save format implementation.
- One resource-bundle registration path, including historical snapshots. Shared translation keys consolidated; finance cash balance and matchday absence separated from different meanings of the same English terms. A test rejects duplicate keys across eight translation bundles. Shell-only messages stay eager; database and tactical resources load with selected workspaces.
- Production startup bundle gate stays unchanged: the first build surfaced 473.6 KiB raw, then feature-level resources were split and duplicate translations removed. The final build passes at **445.3 / 450 KiB raw**, **138.3 / 150 KiB gzip-sum**; six font files total 234.4 / 256 KiB. Per-chunk limits pass.
- Only intentional source, tests and implementation Markdown changes are tracked; no game save, backup, report output, dependency lock change, generated assets or temporary logs added. `git diff --check` passes.

## Local verification of the final integrated tree

| Check | Result |
| --- | --- |
| Lint (deny warnings), format, TypeScript | Pass |
| Vitest | 384/384 across 58 files |
| Node AFE / FM2013 / local CI provenance | 59/59 + 76/76 + 3/3 = 138/138 |
| Web production build and bundle budgets | Pass |
| Playwright test discovery | 214 cases registered (4 spec files, desktop/mobile projects); **not executed** |
| GitHub Actions / Windows Release / real-career UAT | Not run in this batch |

The local browser executables and Windows/FM2013 runtime are not present. Focused local checks were used during implementation; no remote Release CI was dispatched. Browser and Windows acceptance remain pending for the final integration pass. The first-party native writer remains preview-only in production. Independent compatible career/build validation and field-specific readback are required before writer expansion. No real save was opened, altered or shared. Native match events, fitness/workload, actual tactical instructions, multi-season persistence, calibrated predictions, complete plugin/desktop integration and several other acceptance criteria remain open; see the ledger for precise gaps.
