# D4 — Exact draft receipt through durable fixture recovery catalogue

**Date:** 2026-12-04. **Scope:** MH-01/03/05/27, synthetic disposable D4 only. Neither D4 acceptance nor D5 certification; no production writer or original-career authorization.

**Baseline:** merged PR #146, main `6f2c12e7de273654fdfd32e25b6942af13eba3f1`, tree `10e08eaef1fcb1f63e035cc7d9c51ca8f8ddc7e7`.

**Implementation:** [PR #147](https://github.com/vitoo16/ManagerHub/pull/147), code commit `9a5d4f9381e75b2ae4dc0a0c3358c3466f0b8cb6`, implementation tree `e59ee2b70767750c4a6639e50bb4171f3df574a6`.

Canonical policy: [desktop ADR §4](25-rust-desktop-architecture-adr.md#4-desktop-direct-write-transaction), [migration contract](26-rust-desktop-feature-preservation.md), [draft admission](31-rust-desktop-d4-session-admission.md), [startup recovery](32-rust-desktop-d4-startup-recovery.md) and [durable catalogue](33-rust-desktop-d4-durable-recovery-catalogue.md). All 27 modules, seven phases and 16 Release stages remain unchanged.

## Unified confirmation boundary

- `BoundFixture` now requires a borrowed `Catalogue` plus its exact newly created fixture. Opening and in-memory preview check the existing catalogue namespace, direct member name, absent registration (any recognized-name record blocks, including corrupt), known non-aliased transaction inventory, pristine payload state, identity/size/digest/modified time of the source, and exact existing transaction lock identity. Recheck around the reader open and preview. The fixture lock is created and synced at catalogue fixture creation, not recreated during admission; unregistered evidence is preserved. A foreign catalogue, plain unmanaged fixture, missing or replaced lock or unexpected artifacts cannot authorize confirmation.
- The existing process-local receipt is consumed before any potentially failing operation; its exact draft change, session and revision, preview token, destination, backup, original and replacement byte sizes/SHA-256 are checked as previously. Staging and installed semantic verification still independently reparse the exact confirmed source/candidate and validate the one permitted synthetic Finishing change, build, HMAC, unrelated members and byte identity. The existing overlay and session are not cleared or rebased, and `write_capability` stays false. No caller-supplied edit or output path is admitted.
- Native draft confirmation has **one** path: `Catalogue::commit_bytes`. Acquire catalogue then existing transaction lock, recheck membership, prior registration and the captured lock ID, and verify recognized inventory before staging. Hold both locks through existing `prepare_bounded_locked`, candidate/journal publication, catalogue seal, backup, replacement, and independent installed verification. The prior generic fixture tests retain their lower-level `Prepared` path; there is no second replacement algorithm or new runtime entry point. Recheck prepared snapshot, record bytes/IDs and recognized inventory before and after sealing and at the existing backup/replacement checks. Cancellation before replacement aborts; after replacement final digest/semantic/registration checks are non-cancellable. Busy locks, quota preflight failure or any failed confirmation consume the receipt without implicit retry.
- Durable v1 registration remains schema-compatible and binds the **exact receipt-derived original/replacement digests and sizes**, namespace, journal, file/lock IDs. The receipt token, session/revision and signing key are **not serialized**: a registration is disk evidence, never persisted consent, a semantic success report or permission to rerun the edit. A fresh catalogue review can only explicitly restore known backup bytes via the existing exact-state checks. No auto-resume or cleanup, including after a lost record. No production host, IPC, UI, dependency or schema changes.

## Fault matrix

| Fault / checkpoint | Observed required behavior |
| --- | --- |
| Foreign catalogue / unmanaged fixture | Reject before admission; no lock/artifact created on unmanaged fixture |
| Busy catalogue or transaction lock | No staging; consume receipt; explicit new preview required |
| Missing or same-bytes replaced transaction lock | No recreation, no preparation, no registration or backup |
| Record collision / unknown artifact before confirmation | Preserve evidence, no candidate/journal/backup/source mutation |
| Two independently valid receipts on same fixture | First registration wins; second refused without overwrite |
| Lock probes during staging and backup | Both locks held at all observed space checks (at least five) |
| Record lost after backup / after replacement | No success; original or known candidate remains with exact backup; startup blocked by missing registration |
| Cancel after backup / after replacement | Abort before replacement or finish non-cancellable disk/semantic/catalogue verification, respectively |

In addition to the previous generic crash suite, the new real subprocess test opens a real `SelectionSession`, selects Editor context and applies the canonical draft, then exits with status 79 at six checkpoints. The separate parent process has no live receipt, session or confirmation state.

| Process exit | Fresh catalogue observation | Restore behavior |
| --- | --- | --- |
| Preview (candidate in memory only) | MissingRegistration; original only, no journal/candidate/backup | No restore/resume |
| Prepared (candidate and intent published) | MissingRegistration; original unchanged | No restore/resume |
| Sealed | Prepared | No restore/resume |
| Backup | BackupReady | No restore/resume |
| Replaced | ReplacementBytesMatch | Fresh explicit restore; original and backup verified |
| Verified (before return) | ReplacementBytesMatch, not semantic success receipt | Fresh explicit restore; original and backup verified |

All four prior archive shapes (plain/compressed, flat/nested) now commit via the durable path and are restored from a freshly opened catalogue. The retained independent TypeScript/Rust raw DB/HMAC/directory/envelope/gap oracle remains separate, green coverage; no actual-game compatibility inferred. The test harness remains cooperative and does not authenticate fully forged records, prevent file-ID reuse or eliminate adversarial races.

## Verification

Environment: Linux x86_64, restored pinned Rust/Cargo 1.96.0, Node 24.22.3. All checks local. Hosted Actions manual-dispatch only. Actual Windows and installed Release not run.

| Gate | Result |
| --- | --- |
| `cargo fmt --all --check`; `cargo clippy --locked --workspace --exclude managerhub-desktop --all-targets -- -D warnings` | Pass. |
| `cargo test --locked -p managerhub-save-session --lib writer_candidate -- --test-threads=1`; same with `--release` | 58 passing each, 0 failed, 1 separately run probe (Debug 15.63 s; Release 10.64 s). |
| `cargo test --locked --workspace --exclude managerhub-desktop -- --test-threads=1` | 148 passing, 0 failed; 1 explicitly separate resource probe (20 suites including doc tests). |
| `cargo test --locked --release -p managerhub-save-session --lib streamed_transaction_resource_probe -- --ignored --nocapture` | Pass. 67,108,864-byte generic streamed transaction: open 73 ms, preview 406 ms, backup/commit 873 ms, restore 666 ms; Linux Rust test process VmHWM/VmRSS 3,200 KiB. Not a session-bound encoder, startup, Windows or installed-app benchmark. |
| `CARGO_TARGET_DIR=target/msvc-check cargo clippy --locked -p managerhub-save-session -p managerhub-windows-fixture-ops --tests --target x86_64-pc-windows-msvc -- -D warnings` | Pass; cross-source only, not execution on Windows. |
| `cargo check --locked --release -p managerhub-save-session --lib`; `cargo tree --locked -p managerhub-save-session --target x86_64-pc-windows-msvc -e normal,features` | Pass; normal runtime excludes writer-candidate feature and Windows-fixture-ops; no dependency changes. |
| `npm run lint`; `npm run format:check`; `npm run check` | Pass: 475 Vitest + 145 Node (59 + 81 + 5), typecheck, production web build and both bundle budgets. Existing locked node_modules; no renderer changes; browser E2E and installed Release not rerun. |

Separate four-shape integrated Debug test invocation (exact test executable): PASS, elapsed 704 ms including Node fixture generation, sampled Rust-process VmHWM 7,400 KiB (5 ms polling of Linux proc status; excludes Node child). Tiny synthetic inputs, not a full process-tree, installed app or Windows workload benchmark.

## Remaining production work

Do not wire the disposable catalogue into the host. Production requires native-owned app-private catalogue and same-volume transaction placement, ACL/permission and game-closed enforcement, a bounded cancellable read-only startup worker with opaque review IDs, explicit restore confirmation, and no implicit resume. Real Windows D4 validation is still required (native replacement/identity, sharing, reparse/long paths, metadata/ACL/streams, real disk-full and failure/power cases). D5 needs authorized real-career copies, exact-build and exact-field certification, independent FM2013 load/advance/save/exit/reopen and restore; no real save corpus or Windows game runtime in this execution. D6 requires verified session rebase/invalidation and installed Windows Release resource/UAT. No original write, Auto Match, fake UI or acceptance promotion.
