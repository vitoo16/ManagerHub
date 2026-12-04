# D4 — Bounded asynchronous native recovery review worker

**Date:** 2026-12-04. **Scope:** MH-01/03/05/27; disposable synthetic D4 only. Not deployed host startup, production restore authority, D4 acceptance or D5 certification.

**Baseline:** merged PR #147, main `713ac31eb097fd1a70d4bed4dc22b64efa4272df`, tree `8570a0b7819a642373553839a319c3ad75e804ea`.

**Implementation:** [PR #148](https://github.com/vitoo16/ManagerHub/pull/148), code commit `a837454d6e29776cf8101899477930a6a0ce603a`, exact implementation tree `5b402afba5bbd90c71166ff7bcb7f4d7bdbe32d0`.

Canonical policy: [desktop ADR §4](25-rust-desktop-architecture-adr.md#4-desktop-direct-write-transaction), [feature preservation contract](26-rust-desktop-feature-preservation.md), [fixture startup discovery](32-rust-desktop-d4-startup-recovery.md), [durable catalogue](33-rust-desktop-d4-durable-recovery-catalogue.md) and [exact draft binding](34-rust-desktop-d4-session-catalogue-binding.md). The 27 modules, seven product phases and 16 combined Release stages remain unchanged.

## Worker ownership and lifecycle

- `writer_candidate/startup/durable/worker.rs` is compiled **only by the disposable test harness**, not the host. A worker takes ownership of an already verified `Catalogue`, not a caller-supplied filename; the catalogue's existing namespace/identity checks still apply when scan or restore starts. The native worker thread runs actual `Catalogue::scan`, owns the borrowed reviews in its own stack/heap, and uses the existing `CatalogueReview::restore` and transaction kernel. There is no duplicate hash, validation, restore implementation, arbitrary-path API or runtime IPC.
- `start` starts a scan asynchronously; `refresh` submits a new scan only when the preceding outcome is consumed. One native thread per owner, one in-flight request, command and outcome channels each capacity one, `try_send` and `try_recv` in the controller, no waiting on disk I/O in `poll`. Idle worker blocks on its command channel rather than polling the disk. The catalogue's existing limits apply (16 union entries, 16 entries per transaction, 1 GiB aggregate payload hashing, 256 MiB per file and 4 KiB metadata records). No extra full payload buffer or copy. Only restore-eligible handles are retained; blocked or other inspected entries release their handles.
- Reports contain only typed observed recovery states or bounded error codes; unknown names, paths, raw records, hashes, file identities and signing material do not cross the reporting boundary. Global failure is a failure, not an empty successful report; per-entry blocked states remain explicit. No row falsely suggests semantic success. Only `ReplacementBytesMatch` or `RestoreAvailable` receives a review ID. IDs are process-local, non-repeating scan generation plus row identity (checked overflow), not serialized, signed or authority outside this native owner. No renderer route exists. A future UI must also display the intended selected target and explicit consent, not use an opaque ID as authentication.
- Refresh invalidates all previous confirmation IDs immediately; a valid explicit confirmation consumes **all** IDs from that scan regardless of result. A foreign, stale or non-eligible row is rejected. The worker independently rechecks generation and eligible retained review before invoking the existing restore, which locks catalogue then transaction and revalidates exact inventory/registration/disk stamps. Fresh review needed after any failure, busy lock or mutation; no automatic retry, resume, restore, registration repair, backup eviction or cleanup.
- Cooperative cancellation is shared through the job's `AtomicBool`; scanning and streaming hash observe the existing token. A cancellation arriving after the scan reply is complete but before controller publication still discards the report and its authority. For a confirmed restore, cancellation before mutation follows the existing kernel; after replacement it cannot interrupt required verification or mask a verified outcome. A report or restore result is consumed once. The disconnection path clears pending authority; a worker error cannot claim success.
- `request_shutdown` cancels scanning, disconnects both bounded channels and returns without joining. It refuses ordinary close while a restore result is pending (even if the worker already completed I/O). The owner can poll `finished` and then drop; the blocking Drop fallback cancels, disconnects, and joins instead of detaching a worker/mutation. This is not a hard deadline: blocked operating-system file calls can delay termination. The future desktop host must open/verify the native private catalogue off the UI thread, own exactly one controller, reject close during in-flight restoration, request shutdown and observe completion off the UI loop, rather than rely on blocking Drop.

## Fault and lifecycle matrix

| Case | Required observed behavior |
| --- | --- |
| Empty catalogue; repeated refresh; idle and shutdown | No artifacts created, never busy-poll disk, no automatic action |
| Mixed incomplete, prepared, unknown and replacement entries | Explicit per-row status; only verified recoverable entry receives ID; unknown evidence retained |
| Old, forged row or another worker's review ID | StalePreview before mutation; fresh review required |
| Two eligible rows; first restore fails due changed source | Both IDs consumed; external source and backup preserved; other row may be freshly reviewed |
| Same-bytes record substituted after scan | RegistrationMismatch under restore; no mutation |
| Busy catalogue vs busy transaction | Whole-scan vs per-entry blocked result; no implicit retry after lock release |
| Cancel after worker reply but before publication | Report discarded; stale ID rejected; only fresh refresh works |
| Cancel after verified restore reply / close before reply collected | Verified outcome preserved, ordinary shutdown blocked until consumption |
| Cancel/shutdown while scan pending | No detached job or disk mutation; preserved evidence reopenable |
| Seventeenth transaction | Global StorageLimit, no partial success or evidence deletion |
| Missing source with verified backup | Only explicit current review can restore add-only |
| Actual prior `SelectionSession` subprocess exits before seal, after backup, after replacement | Fresh worker opens persisted namespace; missing registration or BackupReady yields no restore; recognized replacement needs fresh explicit restore |

The new worker subprocess test reuses the actual native draft-child executable (exit status 79), not a prebuilt pretend recovery report. Earlier 6 draft and 4 catalogue process cuts, independent TypeScript/Rust four-shape oracle, native admission and replacement fault tests remain unchanged. These are cooperative fixture tests, not physical Windows/power-loss or adversarial filesystem/record authentication certification.

## Verification

Environment: Linux x86_64, pinned Rust/Cargo 1.96.0, Node 24.22.3. Fresh clone of accepted tree, `npm ci` and locked Rust dependencies. All gates executed locally; hosted Actions manual-dispatch only.

| Gate | Result |
| --- | --- |
| `cargo fmt --all --check`; `cargo clippy --locked --workspace --exclude managerhub-desktop --all-targets -- -D warnings` | Pass. |
| `cargo test --locked -p managerhub-save-session --lib writer_candidate -- --test-threads=1`; same with `--release` | 70 passing each, 0 failed, 2 separately executed resource probes (Debug 18.57 s; Release 12.91 s). |
| `cargo test --locked --workspace --exclude managerhub-desktop -- --test-threads=1` | 160 passing, 0 failed; 2 separately executed ignored probes (20 suites including doc tests). |
| `cargo test --locked --release -p managerhub-save-session --lib streamed_transaction_resource_probe -- --ignored --nocapture` | PASS. 67,108,864-byte generic streamed transaction: open 72 ms, preview 495 ms, backup/commit 1,026 ms, restore 782 ms; Linux test VmHWM/VmRSS 3,108 KiB. Not the installed app or Windows. |
| `cargo test --locked --release -p managerhub-save-session --lib streamed_recovery_worker_resource_probe -- --ignored --nocapture` | PASS. 67,108,864-byte generic durable fixture (128 MiB source+backup payload inspected on Linux): dispatch 93 µs, scan 105 ms, immediate cooperative refresh cancel 1 ms, shutdown 1 ms; Linux test-process VmHWM/VmRSS 3,436 KiB. Single observation including test setup/worker; excludes installed desktop/WebView2; no hard cancellation latency claim. |
| `CARGO_TARGET_DIR=target/msvc-check cargo clippy --locked -p managerhub-save-session -p managerhub-windows-fixture-ops --tests --target x86_64-pc-windows-msvc -- -D warnings` | Pass, including tests; cross-source only. |
| `cargo check --locked --release -p managerhub-save-session --lib`; `cargo tree --locked -p managerhub-save-session --target x86_64-pc-windows-msvc -e normal,features` | PASS; normal runtime excludes writer-candidate feature and Windows fixture ops; no manifest/lockfile changes. |
| `npm ci`; `npm run lint`; `npm run format:check`; `npm run check` | Pass: 475 Vitest, 145 Node (59 + 81 + 5), typecheck, production web build and both bundle budgets. No renderer changes; browser E2E or installed Release not rerun. |

## Production handoff and outstanding acceptance

The worker exercises asynchronous ownership/confirmation using the real **fixture** catalogue; it must not be mounted as a production host command. No production catalogue exists yet. The production schema must bind the app-private native namespace/capability, actual user-selected original path, same-volume transaction placement and checked ACL/ownership, and distinguish read-only inventory from certified mutation authority. Do not scan an arbitrary user directory or treat a copied fixture marker as consent. No renderer-provided path or token alone may authorize restore; startup must not auto-restore, delete or resume. When production activation is possible, reuse the verified lifecycle and kernels rather than maintaining a second implementation; integrate typed IPC, VI/EN disclosure and actual target confirmation, writer/recovery serialization and bounded whole-app resource measurements.

Real D4 Windows execution remains required: `cargo test --locked -p managerhub-windows-fixture-ops` and `cargo test --locked -p managerhub-save-session --lib writer_candidate -- --test-threads=1` in Debug/Release on the exact accepted tree, separate probes as above, plus real native locked/open game files, access denied, quota/disk-full, aliases/reparse/long paths, ACL/alternate-stream preservation and actual process/power fault validation. D5 then needs authorized copied real Careers, exact build/field/HMAC and independent FM2013 load/advance/save/exit/reopen/restore. D6 needs verified session rebase/invalidation, installed Windows/WebView2 resource and full 16-stage Release/UAT. This environment lacks actual Windows/game runtime and authorized real save corpus. Keep original-write capability and Auto Match disabled, and do not promote acceptance.
