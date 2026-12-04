# D4 — Durable recovery catalogue and restart binding

**Date:** 2026-12-04. **Scope:** MH-01/03/05/27; disposable synthetic D4 transaction catalogue. Not a production writer, arbitrary-path recovery authority, D4 acceptance or D5 certification.

**Baseline:** merged PR #145, main `bd590b329e27e647641683886daed22f22ea37d6`, tree `73dcb7d3afa2a26073a7f7ec1e88906e2bb40e0f`.

**Implementation:** [PR #146](https://github.com/vitoo16/ManagerHub/pull/146), commit `4c445432433d0ebd09f9d4226a380fa522803c29`, exact implementation tree `37fc5754e51d289014b103386c807d614d09cb68`.

Canonical policy: [desktop ADR §4](25-rust-desktop-architecture-adr.md#4-desktop-direct-write-transaction), [feature preservation contract](26-rust-desktop-feature-preservation.md), [session admission](31-rust-desktop-d4-session-admission.md) and [startup recovery](32-rust-desktop-d4-startup-recovery.md). All 27 modules, seven integration phases and 16 combined Release stages remain unchanged.

## Durable namespace and immutable record

- The new `writer_candidate/startup/durable.rs` is **test-only**. An isolated, initially empty fixture root contains `namespace.json`, `catalogue.lock`, `records/` and `transactions/`. Only initialization creates these fixed names. Open verifies them without creating or repairing anything. Each fixture is a new random direct child of `transactions/`, never a caller-selected career. Retained fixture directories survive ordinary handler/fixture drop; only the enclosing test owner cleans up disposable fixture data after verification.
- A strict, versioned, bounded namespace marker captures identities of its root, records directory, transactions directory and catalogue lock. Directory/file identities are persisted losslessly as Unix device/inode or Windows volume serial and 128-bit file ID using the existing fixture-only `GetFileInformationByHandleEx` boundary. The helper exposes captured parts without adding another unsafe call or dependency. Reject symlink/reparse/non-regular entries, unknown version/fields, replaced roots/locks and a marker copied into another namespace. No record supplies an arbitrary path; only the fixed layout and exact transaction name are resolved from the owned fixture root.
- Once the candidate/journal are independently verified and the `Prepared` snapshot is current, publish `records/txn-<id>.json` add-only, with flush/readback, **before backup or native replacement**. It binds namespace, exact child directory, transaction lock, journal, original and candidate file identities, and the exact v1 intent (original and replacement sizes/SHA-256). No hidden overwrite of a prior registration. Use the existing bounded record writer and the existing transaction kernel, not a second replacement implementation. Lock order is catalogue then transaction. Hold both through registration and commit.
- Revalidate namespace, record bytes/identity, exact lock/journal anchor and recognized non-aliased inventory after sealing and again at the intent/backup checkpoints before replacement; the existing kernel independently rehashes payloads and rejects a changed source/candidate. After successful kernel verification, revalidate registration without cancellation; a lost/mismatched registration cannot turn a mutation into reported success. Preserve all evidence on failure. No registry deletion or retention eviction path.
- Startup scans the bounded union of record names and transaction names, not the filesystem at large. Missing registration, missing transaction, invalid record, a substituted directory/file, or unreviewed records are surfaced and retained. A namespace with unexpected record filenames blocks catalogue operations, including a partial unpublished record; individual malformed records with recognized names block only their own entries. At most 16 union entries, 4 KiB per record, the existing per-transaction entry and per-file caps, and a shared 1 GiB hash budget. A busy catalogue or transaction lock and cancellation fail closed. Never auto-resume a prepared/backup-ready commit even if registration is present.
- A fresh restart review checks registration against actual file identity and journal/digest state. A matching replacement source must have the registered candidate identity, not just equivalent bytes. Any still-present candidate or native displacement must match the registered identity. A restored original is a new file object; original bytes and backup evidence alone do not prove the original object's identity, and these states authorize no resume. Explicit one-use restore rechecks the catalogue record and namespace under the existing catalogue lock, then reuses the prior restart-review inventory/reacquired-transaction-lock/verified restore path. Recheck catalogue after restoration. A persisted registration is not a persisted user confirmation, signature, semantic success receipt or new production write capability.

## Restart and fault matrix

Twelve additional Linux tests extend the previous 37 D4 tests. The subprocess test starts a separate executable on a freshly opened fixture catalogue, exits with code 78 and reopens with no retained preview or catalogue object.

| Interruption or fault | Required observed result |
| --- | --- |
| Candidate/journal durable before registration | MissingRegistration; original unchanged, preserve all evidence |
| Registration durable before commit | Prepared; no resume or restore |
| Backup durable before replacement | BackupReady; no resume or restore |
| Replacement before verification | ReplacementBytesMatch; only fresh explicit verified restore |
| Journal replaced just after registration | No backup or source mutation |
| Registration lost after backup | Fail before replacement; original, candidate and backup retained |
| Registration lost after replacement | No success claim; replacement and independently verified backup retained |
| Replaced source with same bytes but different file identity; replaced record before review confirmation | Refuse recovery |
| Copied namespace, same-name transaction directory substitution, foreign prepared fixture | Reject binding; never attach or write |
| Missing transaction, missing/malformed registration, orphan registry artifact, missing/busy lock, capacity and cancellation | Explicit blocked/incomplete results; no repair, implicit resume or evidence cleanup |

The separate prior six-process-cut restart suite, session-bound admission, four-shape independent TS/Rust archive oracle, partial native-error cases and restore safeguards remain green. The catalogue is cooperative test-only engineering; it does not authenticate a fully forged namespace/record, prevent file-ID reuse or close adversarial filesystem races.

## Verification

Environment: Linux x86_64, Rust/Cargo 1.96.0, Node 24.22.3. Local-first CI; hosted workflow manual-dispatch only.

| Gate | Result |
| --- | --- |
| `cargo fmt --all --check`; `cargo clippy --locked --workspace --exclude managerhub-desktop --all-targets -- -D warnings` | Pass. |
| `cargo test --locked -p managerhub-save-session --lib writer_candidate -- --test-threads=1`; same with `--release` | 49 passing each, 0 failed, one separately run resource probe. |
| `cargo test --locked --workspace --exclude managerhub-desktop -- --test-threads=1` | 139 passing, 0 failed; 1 explicitly separate 64 MiB probe. |
| `cargo test --locked --release -p managerhub-save-session --lib streamed_transaction_resource_probe -- --ignored --nocapture` | 1 pass; 67,108,864 bytes; open 70 ms, preview/stage 397 ms, backup/commit/readback 801 ms, restore 847 ms; Linux test process VmHWM/VmRSS 3,032 KiB. Existing generic streamed transaction probe, not a catalogue startup, desktop process-tree or Windows benchmark. |
| `cargo clippy --locked -p managerhub-save-session -p managerhub-windows-fixture-ops --tests --target x86_64-pc-windows-msvc -- -D warnings` | Pass; target source check only. |
| `cargo check --locked --release -p managerhub-save-session --lib`; `cargo tree --locked -p managerhub-save-session --target x86_64-pc-windows-msvc -e normal,features` | Pass; normal runtime excludes candidate feature and Windows fixture ops; no dependency changes. |
| `npm ci`; `npm run lint`; `npm run format:check`; `npm run check` | Pass; 475 Vitest, 145 Node (59 + 81 + 5), typecheck, build and bundle budgets. No renderer changes; E2E/installed release not rerun. |

## Desktop integration boundary and remaining gates

The durable registry is a prerequisite, not a deployed catalogue. Do not put fixture paths/records or signing material in the production app. A future production catalogue must be native-owned under the app-private local data root, with reviewed ACLs and a versioned schema; ensure transaction artifacts and backup reside on the selected original's volume, even if the app data volume differs. Rehydrate authority from verified path/file/volume identity and the locally authorized capability, not a renderer path or a record supplied by the webview. An asynchronous bounded startup worker should report read-only inventory with opaque IDs, support cancellation and explicit restore confirmation; no overwrite/resume or cleanup on launch. Carry the exact session/draft receipt through the durable commit path before any certified writer activation, with semantic verification and explicit user confirmation separate from persisted record evidence.

Physical Windows validation remains required: native identity/metadata and replacement, actual quotas/disk-full, permission/ACL/alternate streams, long/alias/reparse paths, real process/power interruption and game-closed checks. Run the existing targeted Debug/Release tests (including the Win32-gated cases) on the exact tree as documented in PR #145; retain actual Windows results in MD. D5 independently certifies authorized copied real careers with exact FM2013 build/field/HMAC and real FM load/advance/save/exit/reopen/restore. D6 includes verified session rebase, installed Windows/WebView2 resource/UAT and Release. **No production UI, original-save writing or Auto Match enabled. No acceptance promotion.**
