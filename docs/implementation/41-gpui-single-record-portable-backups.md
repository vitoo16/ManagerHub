# D3 follow-up — portable single-record libraries (2026-12-08)

## Scope

Continues the reviewed portable archive work in
[38](38-gpui-portable-workbench-archives.md),
[39](39-gpui-workbench-browser-migration.md) and
[40](40-gpui-development-portable-archives.md). Baseline:
`4e636aa27753b9483d59af0ac9cfcfecbae6d946`.

The GPUI Squad Planner (MH-07), Tactical Lab (MH-07) and Scouting Shortlist
(MH-12) now expose shared **Export backup…** and **Review backup import…**
controls through explicit local file pickers. No renderer-dependent storage
key, second save parse, additional runtime dependency or original save write
is introduced.

The existing Browser/Tauri `managerhub.user-artifact-archive.v1` envelope
is used unchanged: `kind` is `squad_plans`, `tactical_scenarios` or
`scout_shortlist`; the raw v1 record is checked against its exact UTF-8
SHA-256. Existing source/club and source-only scope rules remain in place.
A checksummed backup is not proof of provenance. A Browser record is
portable only if the existing exact native-save binding and membership
rules accept it (not arbitrary external dataset scopes).

## Interaction and trust boundary

- Export only the explicitly read saved record; compare reviewed contents
  with the current canonical record. Use bounded, no-clobber output outside
  app-private storage. Reject existing output paths and unexpected file
  extensions.
- Review a chosen JSON locally, with byte ceilings of 24,512
  (squad/tactical) or 10,512 (scout) for the envelope and 12,000 or 5,000
  for the inner record. Strict recursive duplicate-key rejection precedes
  typed validation. Keep the canonical record and checksum in memory.
- Preview available, identical or conflicting status, UTC timestamp and
  checksum. Display squad A/B formation, active plan and constraint counts;
  tactical A/B formation and instructions; and the shortlist's bounded list
  of validated IDs. English and Vietnamese labels use the existing theme.
- Only available records can be confirmed. Bind confirmation to the
  selection revision, kind and derived destination path. Revalidate the
  frozen canonical record, check the destination is absent under the shared
  lock, atomically create without overwriting and never reread the source
  archive. Identical or conflicting previews cannot confirm; a stale
  destination or selection is rejected. Refresh/close clears the preview.
- Import does not restore or alter the working A/B plans, tactical
  geometry, shortlist, drafts or original save. The pre-existing explicit
  Restore action is a separate decision and still validates formation and
  scope. No automatic Browser profile, disk or localStorage scan.
- Native saves and reviewed deletes now perform compare-and-swap under
  the same advisory lock as the three archive imports and the existing
  Tauri mutation route. The legacy Tauri explicit replace/delete API
  retains its existing semantics (not a new reviewed CAS API); the lock
  coordinates participating updated hosts, not older executables or
  manual external file changes. Existing data remains authoritative.

## Verification

Implementation/test tree: `2a7eb0258a8ac7b3c2cea2a8ec5303737c7e1b09`.

- `cargo fmt --all -- --check`: pass.
- `cargo clippy -p managerhub-domain -p managerhub-fm-save -p managerhub-save-session -p managerhub-desktop-native --all-targets -- -D warnings`: pass.
- `cargo clippy -p managerhub-desktop-native --all-targets --target x86_64-pc-windows-msvc -- -D warnings` (LLVM 19 resource compiler): pass.
- `npm run lint`, `npm run check`: pass, 475 Vitest and 153 Node cases,
  typecheck, production Web build and bundle budget.
- The new dedicated `artifact_archive` regression builds its own synthetic
  FM2013 fixture, exports the three actual native records to the TypeScript
  codec and imports three TypeScript-generated checksummed backups in
  different property orders. Checks exact canonical identity, missing and
  conflicting destinations, duplicate-key/checksum/kind/scope/byte limits,
  stale export/review/confirm/delete, cross-host lock contention, changed
  source file after review, and untouched original save. Baseline
  differential cases and their existing oracle are unchanged.
- The native worker regression exercises all three request/response
  branches, no-clobber and private output rejection, read-only review,
  deletion of the archive before confirm, and no automatic restore/draft.
- No hosted CI dispatched.

The full selected Rust suite (`cargo test -p managerhub-domain -p managerhub-fm-save -p managerhub-save-session -p managerhub-desktop-native -- --test-threads=1`) passed 231 tests, zero failures, two ignored opt-in Release resource probes, including all 19 native adapter tests, 111 session unit tests, all 36 differential tests and the maximum historical projection regression. That run covered the new archive assertions together with the existing artifact regression. For the final source/test tree the new assertions were isolated in the independently generated synthetic `artifact_archive` test, and both that standalone test and the unchanged `native_artifacts_preserve_scope_and_survive_session_restart` regression passed separately. Thus the final test layout has 232 distinct covered Rust cases, without changing the implementation tested in the full run. Final-tree strict Clippy and lint were rerun.

## Open acceptance gates

Source-level preservation and synthetic differential evidence only. Actual
installed Windows interaction/accessibility/resource measurements and
installer/upgrade verification, independently authorized real-career
validation, certified source-save writing and full 27-module acceptance
are separate gates. No module or gate is promoted; no private save or
user data is included in this implementation batch.
