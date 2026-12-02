# Source-bound football workbench and manual review history

## Integration

On 2026-11-30, user-authorized development PRs #124–#134 were individually merged in dependency order. GitHub `main` at `301a7aab8fa5d4bf2ebd81ea368df3eafc47afd1` has the exact tree `df6359afdbc7de7e72b1f509f1f05e0ec8aecbd1` previously checked on the final integrated implementation branch. PR #123 (native writer evidence) remains separate. Merging development code does not certify a new native write capability or constitute final product acceptance.

## Scope (MH-15, MH-17–21, MH-23, MH-26)

The decision workflow is to explicitly save one set of manager-authored assumptions, inspect earlier records, restore one compatible record or remove a record after confirmation, with no changes to a source save. Five panels share one component and domain codec: Plan C absences/strategy, captain/vice proposal, training reference, succession/strategy constraints and manual post-match observations. Local review summaries group normalized date/opponent labels; repeated groups are ambiguous and excluded from score totals, missing scores never become zero. The summary is not a native fixture list, verified game result or full season record.

## Architecture and trust

- Same existing browser-local persistence pattern and SHA-256 roster binding; no dependency, new storage engine, external service, upload of user data, or source file persistence.
- A stable section library is scoped to decoded save fingerprint, selected club, Plan A/B (for exports, exact dataset fingerprint); record revision also binds visible roster inputs, save date/build, formation, constraints, current unique slot-to-player assignments and relevant contract observations. Mode-independent decoded source digest excludes hidden ratings and CA/PA. Older revisions can be explored in the current scope and removed, but not restored to a different visible revision.
- Store at most 12 snapshots per scope and kind, with a 96,000-character serialized cap, exact schema/record validation and unique IDs. Stored payload is only explicit assumptions or user notes, not a derived XI, names from the roster, attributes or native source bytes. A valid observation can be restored to the matching XI for the existing CSV exporter.
- Only explicit save/list/restore/remove actions access browser storage; the source binding is lazily computed and shared per feature context. Outdated async completions cannot update a changed or unmounted context. Storage is re-read before mutating or restoring; corrupted data is not silently replaced, and clearing damaged records requires a separate confirmation and revalidation.
- Shared structural/ISO timestamp validation is reused by squad, tactical, scouting and development libraries without changing their schemas. Match review normalization, contingency selection, continuity criteria and training benchmark validation are used by both domain calculation and persistence. All new UI copy is localized and checked for duplicate keys.

## Verification on the implementation tree

- TypeScript and lint (deny warnings): pass.
- Focused Vitest: **60/60** across football workbench, existing squad/tactical/development/shortlist libraries, club continuity, matchday, training/review and translation audit.
- Web build: pass; startup **445.3 / 450 KiB raw**, **138.2 / 150 KiB gzip-sum**; unchanged bundle constraints.
- Existing synthetic FM2013 E2E workflow extended for explicit persistence, same-source restore, match review history, Plan A/B isolation and confirmed removal; discovery **214 cases**. Actual browser execution not available: browser binaries are not installed (the system wrapper has no Chromium executable). Windows Release, real-career UAT and a final full integrated CI have not been run.
- No saved career, raw fixture dump, temporary log, generated build artifact, dependency or package lock change is tracked. `git diff --check` passes.

## Open boundaries

Snapshots are not native tactical instructions, recorded game events, medical data or verified seasonal results. Storage stays limited to this browser and the original source/club/plan; a different career or newly saved game fingerprint is a separate scope. Open the matching source with a complete XI to manage its snapshots. No multi-device synchronization or cross-career identity is asserted. Full native writer certification remains open; production Save As is still preview-only. Final integrated acceptance remains pending.

## Integration review (2026-12-03)

Reviewed PR #135 together with PR #123 against accepted main `8429a92e626ce3ba7711323c9955fe431d8dffab`. Both merge cleanly; the locally merged candidate before E2E locator remediation passed `npm run check`, lint and format (407 Vitest, 143 Node; initial 445.3/450 KiB raw and 138.2/150 KiB gzip-sum). Six targeted synthetic browser cases (desktop/mobile P0 SaveSession and experimental copy roundtrip, club planning, matchday with snapshot persistence) passed after correcting ambiguous or non-matching select/heading locators to exact accessible roles, preserving the business assertions. Initial system Chromium wrapper could not launch; external Chromium 131.0.6778.0 used, not the pinned Playwright browser. No native save writer or original-save mutation is enabled. This is integration evidence, not a new Windows Release or feature acceptance.
