# D4 — Bounded fixture startup recovery and retained evidence

**Date:** 2026-12-04. **Scope:** MH-01/03/05/27; isolated synthetic D4 restart discovery only, not production recovery, D4 acceptance or D5 field certification.

**Baseline:** merged PR #144, main `7e39ecf48945fc2b6b0f714c4ba523fa0708ff6a`, tree `6a8b73d03a91eac8c49f25ed669797169b228b41`.

**Implementation:** [PR #145](https://github.com/vitoo16/ManagerHub/pull/145), commit `0f442bf9d394000e1987a5a2d1bc6383047529ee`, exact implementation tree `39b50641d2fef5f2f0641c66131c8971a6787cb4`.

Canonical policy: [desktop ADR §4](25-rust-desktop-architecture-adr.md#4-desktop-direct-write-transaction), [feature preservation contract](26-rust-desktop-feature-preservation.md), [D4 transaction](28-rust-desktop-d4-transaction.md), [Windows replacement](30-rust-desktop-d4-windows-replacement.md) and [session admission](31-rust-desktop-d4-session-admission.md). All 27 modules, seven phases and 16 combined Release stages remain unchanged.

## Restart discovery contract

- The new `writer_candidate/startup.rs` is compiled only inside the existing test harness. It owns a newly created private temporary namespace, with direct child fixtures named by a fixed prefix and random ASCII suffix. Child-process creation makes a new fixture, never opens a real career. Directory name alone is not authorization; this is not a production persisted directory or an arbitrary-path recovery API. A review borrows the enclosing namespace and never owns/deletes its attached transaction; only ordinary test-namespace teardown removes synthetic files.
- A scan enumerates direct entries deterministically (sorted names). It never recurses into unknown directories, opens an arbitrary destination, creates a missing lock, rewrites a journal, publishes a file, retries a write, or performs cleanup/restore. Acquire an **existing** transaction lock without create/truncate; report an active lock as busy. A missing lock is incomplete evidence, not permission to create one. An unexpected file (including abandoned partial staging) is surfaced by name and retained; any unknown evidence inside a transaction blocks its confirmation rather than guessing at ownership/content.
- Use strict expected names for source, candidate, independent backup, journal, lock and the two native displacements/restore stage. Reject linked/reparse entries and non-regular files; compare directory identity and an inventory of names, file identities, lengths and modification times before and after inspection. Reject aliased evidence even when its bytes match (including aliases among known lock/journal/payload names). The existing journal syntax/version/digest checks and full SHA-256 inspection determine disk state. A malformed or busy entry is reported individually so it cannot falsely certify another entry.
- Bound enumeration to 16 direct namespace entries and 16 entries per fixture (including unreviewed names). Share a 1 GiB payload hashing budget across one scan, charging each actual file length before streaming its fingerprint, while retaining the existing 256 MiB per-file bound and 4 KiB journal bound. Cancellation, exceeded budgets, unknown roots/entries and incomplete inspection fail closed; no implicit continuation if the namespace entry list changes. Budget and count limits are fixture policy, not agreed installed-app latency or production retention limits.
- Restore is a separate explicit, one-use review action available only for recognized replacement bytes or a missing source with verified backup. Reacquire the **same existing** lock, compare full inventory including lock/journal identity and file metadata, recompare the existing kernel's content/identity stamps under that lock, and reuse the existing verified backup/restore transaction. After restoration confirm recognized, non-aliased disk evidence again. A same-byte file replacement, new unreviewed artifact, directory swap or inconsistent journal/backup invalidates confirmation. No startup resume of prepared or backup-ready candidates, no automatic rebase or original-write privilege. `ReplacementBytesMatch` means bytes agree with journal, not an independently certified in-game commit or recovered success receipt.

## Abrupt-process and rejected-evidence tests

The child-process test now starts a separate executable in a new fixture namespace and exits with code 77, bypassing destructors so the parent discovers durable names from disk rather than retained paths or an in-memory prepared object.

| Interruption | Restart observation and explicit action |
| --- | --- |
| Intent durable, original still present | Prepared; no resume/restore, keep evidence |
| Backup durable, original still present | BackupReady; no resume/restore, keep backup |
| After forward replacement before verification | ReplacementBytesMatch; only explicit verified restore |
| Restore stage durable before replacement | ReplacementBytesMatch with intact restore stage; explicit restore can reuse it |
| Injected partial replacement with source removed | RestoreAvailable; explicit add-only restore from backup |
| During unpublished candidate streaming | Unreviewed orphan; report filename, retain orphan and original, no journal created |

Eight additional Linux tests exercise missing lock/unknown roots, mixed valid/busy/corrupt/orphan directories, changed source/journal/lock even with equal bytes, unknown artifacts added after review, aliases and unrecognized source bytes, total entry/hash bounds, shared scan budget, cancellation, review drop preserving evidence, symlink fixture/payload and directory swap. Two Unix-specific link/swap tests are not executed on Windows. All other cases cross-source-check on MSVC; no actual Windows process or physical power-loss evidence is asserted.

## Verification

Environment: Linux x86_64, Rust/Cargo 1.96.0, Node 24.22.3. Local-first CI; hosted workflow is manual-dispatch only.

| Gate | Result |
| --- | --- |
| `cargo fmt --all --check`; `cargo clippy --locked --workspace --exclude managerhub-desktop --all-targets -- -D warnings` | Pass; strict Clippy includes restart test harness. |
| `cargo test --locked -p managerhub-save-session --lib writer_candidate -- --test-threads=1`; same with `--release` | Debug 37 passing, 0 failures; Release 37 passing, 0 failures; explicit separate resource probe omitted. Four independent TS/Rust archive shapes and all existing admission/transaction fault cases retained. |
| `cargo test --locked --workspace --exclude managerhub-desktop -- --test-threads=1` | 127 passing, 0 failed; 1 explicitly separate 64 MiB probe. |
| `cargo test --locked --release -p managerhub-save-session --lib streamed_transaction_resource_probe -- --ignored --nocapture` | 1 pass; 67,108,864 bytes; open 69 ms, preview/stage 510 ms, backup/commit/readback 904 ms, restore 549 ms; Linux test process VmHWM/VmRSS 2,996 KiB. Existing streaming-transaction probe, not a startup/desktop/Windows memory benchmark. |
| `cargo clippy --locked -p managerhub-save-session -p managerhub-windows-fixture-ops --tests --target x86_64-pc-windows-msvc -- -D warnings` | Pass: Windows target source check, not native execution. |
| `cargo check --locked --release -p managerhub-save-session --lib`; `cargo tree --locked -p managerhub-save-session --target x86_64-pc-windows-msvc -e normal,features` | Pass; no candidate encoder feature or Windows FFI fixture crate in normal runtime graph; no new dependencies. |
| `npm ci`; `npm run lint`; `npm run format:check`; `npm run check` | Pass: typecheck, 475 Vitest, 145 Node (59 + 81 + 5), web build and bundle budgets. No renderer changes; browser E2E/installed Release not rerun. |

## Physical Windows verification handoff (not run here)

On an authorized Windows x64 host with the repository at this exact PR/merge tree, with FM closed and no real careers in the fixture namespace, run:

```powershell
git rev-parse HEAD 'HEAD^{tree}'
cargo test --locked -p managerhub-save-session --lib writer_candidate -- --test-threads=1
cargo test --locked --release -p managerhub-save-session --lib writer_candidate -- --test-threads=1
cargo test --locked --release -p managerhub-save-session --lib streamed_transaction_resource_probe -- --ignored --nocapture
```

Record actual Windows test names/counts, exit codes and environment in the acceptance evidence; do not substitute Linux behavior, injected partial failure or cross-target Clippy for native API execution. Keep real-career and game UAT separate. No changes to the existing 16-stage release pipeline.

## Remaining D4–D6 gates

The discovery namespace, lock/reconciliation and retention policy are disposable, cooperative fixture engineering; not a security boundary against adversarial races, arbitrary paths, externally linked files, on-disk journal forgery or OS file-ID reuse. Production needs an app-private durable transaction catalogue/capability binding and a reviewed path/volume/ACL and retention policy, worker/cancellation lifecycle, startup UI and explicit confirmation. Test actual Windows with real process/game closed, locked paths, access denial, NTFS and supported filesystem metadata/durability, long paths, real disk-full/quota and physical process/power cuts. D5 still requires independently confirmed authorized real-career copies (exact build, field, HMAC, actual FM load/advance/re-save/reopen/restore); then rebase/invalidation and installed Windows resource/UAT/Release. **Original-save writing and Auto Match remain disabled. No acceptance promotion.**
