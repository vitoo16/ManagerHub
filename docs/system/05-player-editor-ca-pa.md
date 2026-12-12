# S05 — CA/PA and advanced player editor (future gated)

> **2026-12-08:** primary editing now targets the running FM2013 session under [ADR 43](../implementation/43-live-editor-architecture-adr.md) and [L0–L7](../implementation/44-live-editor-acceptance.md). CA/PA, RCA and ordinary/hidden display remain distinct, explicit live operations are gated independently of offline writer D5, and public season statistics plus contracts are mandatory separate object detail UX in [P05](../product/05-live-object-profiles-ux.md). No write capability is promoted.

**Status:** reversible draft editing is implemented, experimental copy writer is not production-certified (see [ledger](../implementation/05-feature-acceptance-ledger.md)). The [Rust desktop ADR](../implementation/25-rust-desktop-architecture-adr.md) supersedes older copy-only target wording. The save contains proprietary binary structures; read-only decoder support does not automatically confer edit/write support. FMRTE live-game memory editing is a distinct pathway from static .fm file rewriting.

Display Actual CA/PA only when verified and authorized by edition/build adapter. Estimated CA and Role Fit are ManagerHub's calculations and not editable FM fields. `Role editing` may mean tactical selection, position familiarity, role-weight settings or hidden native data; model these separately.

## Transaction design
1. Select certified compatible exact game edition/build and an immutable snapshot.
2. Edit only authorized native fields; type/scale/range and dependent-field checks.
3. Preview old -> new values, related changes, uncertainty and compatibility.
4. Obtain explicit confirmation, create backup, verify file is not stale.
5. Write a **temporary new copy** in an isolated worker; original remains unchanged.
6. Reopen with an independent reader; validate data consistency and semantic diff.
7. Verify that the game can load the modified copy and expected field(s) appear.
8. For certified fields/builds and with explicit confirmation, publish via verified native replacement at the selected original path (Ctrl+S) or a distinct user-selected Save As path; retain verified backup and recovery journal. Follow [migration contract §5](../implementation/26-rust-desktop-feature-preservation.md) for failure checks and restore. The original stays unchanged up to the certified replacement step. On failure, refuse success and recover from verified backup as required.

No automatic memory patching or bypass of game's checks; separate explicit integration research required before any live editing. Never promise bulk edits without test coverage on all affected native records.

Acceptance: unsupported version disables editor; preview never mutates source; reject unexpected unrelated changes; rollback proven on fixture set; track audit log locally. See [save reader](04-save-reader-compatibility.md) and [quality](09-security-privacy-and-testing.md).

## Research evidence — 2026-10-30

[FMRTE13 write-path research](../research/fmrte/02-fmrte13-write-pipeline.md) identifies separate Int16 CA/PA setter paths ending at a managed `WriteProcessMemory` call site, plus signed-byte/conversion paths for Passing/Pace. This does not validate exact game offsets, safe ranges, normalization, transaction recovery or save persistence. [FMRTE26](../research/fmrte/02-fmrte26-write-pipeline.md) remains unresolved below delegate dispatch. No production editor or live-memory operation was added; all editing gates above remain required.

[Recovered arithmetic](../research/fmrte/14-fmrte13-field-transforms.md) now verifies the six CA/PA transforms and attribute multiplier conversion against CIL using mocked memory. Numeric inverse functions remain isolated research utilities. [Stream-source analysis](../research/fmrte/13-fmrte13-stream-source.md) does not establish file writeback. These findings do not satisfy entity identity, build, preview, confirmation, recovery or game-load gates.

[Subsequent REA runtime research](../research/fmrte/16-fm2013-live-readonly-record.md) executes a guarded, read-only probe on one matching user-named record. Independent Actual CA/PA ground truth and writer gates remain unsatisfied. The probe returns candidate/raw values and cannot write or certify an edit.
