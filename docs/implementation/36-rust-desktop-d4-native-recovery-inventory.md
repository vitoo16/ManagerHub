# D4 — Native read-only startup recovery inventory

**Date:** 2026-12-04. **Scope:** MH-01/03/05/27; production-source startup/status observation only, not production transactional catalogue, restoration authority, D4 acceptance or D5 certification.

**Baseline:** merged PR #148, main `2998b193b714a6d82acd1a92ffe1b59f15050ea0`, tree `8a8031c25f2ce743fb1813120645d115db8962fb`.

**Implementation:** [PR #149](https://github.com/vitoo16/ManagerHub/pull/149), code commit `f216aec6b4bfeb34ef2756408b68ad552911392d`, matching locally tested code tree `cce858b1fcb2019a622d591461844dad4f2cb31d`.

Canonical policy: [desktop ADR §4](25-rust-desktop-architecture-adr.md#4-desktop-direct-write-transaction), [feature preservation contract](26-rust-desktop-feature-preservation.md) and [bounded fixture recovery worker](35-rust-desktop-d4-bounded-recovery-worker.md). Preserve all 27 modules, seven phases and 16 Release stages.

## Runtime boundary

- The Rust host resolves Tauri's native `app_local_data_dir()` and the core appends the fixed reserved child `save-recovery-v1`. The host does this on startup and explicit refresh off the main thread via its existing blocking executor. No renderer-supplied path, arbitrary directory picker, fixture marker parser, file content read, original save inspection, recursive traversal, writer or restore operation. The scan creates no directory, file, schema or journal and performs no cleanup.
- `RecoveryInventory` is a separate shared single-flight status owner; concurrent refreshes coalesce while an observation is active. Each job invalidates the old result at admission and publishes its result only on completion. A dropped unfinished job becomes explicitly interrupted; lock poisoning and path resolution failure are unavailable, never empty/safe. There is no long-lived restore authority, review token or recovery-candidate registration.
- The reserved namespace is checked ancestor-first (maximum 64 rooted ancestors); observed links/reparse points or non-directory ancestors are rejected, and Windows permits only disk/extended disk prefixes, not UNC or alternate stream syntax. At most 32 direct regular file/directory entries per pass; unsupported types/links, individual metadata failures and overflow fail closed. The two bounded sorted metadata observations (name, type, length, modified time) must agree, with a pinned and rechecked directory identity; the Windows identity handle uses backup-semantics and open-reparse-point flags. No file payload is opened or read.
- The check is cooperative and metadata-only: it is not an adversarial namespace/ACL proof, content digest, TOCTOU-free traversal, atomic filesystem snapshot, assurance of disk availability or proof that no external transaction exists. Filesystem metadata calls have no enforced wall-clock deadline. Unrecognized entries remain unverified evidence, not transaction records. An empty or missing root is not a safety decision. The separate disposable fixture catalogue and async restore worker remain test-only, and no fixture marker can grant production authorization.

## Typed host/renderer contract

Only the local main-window capability gains the two argument-free commands `native_recovery_status` (cached result) and `refresh_native_recovery` (admit a fresh observation or report current in-flight result). Build manifest, generated handler and main capability agree. No request includes a path, save ID, bytes, token or consent. Responses have only:

| State | Meaning |
| --- | --- |
| `not_checked`, `scanning` | No completed observation yet |
| `not_initialized` | Reserved namespace absent, no assertion about saves |
| `empty` | Regular directory observed with no direct entries |
| `attention_required`, entries 1–32 | Unverified direct entries observed; retain for future review |
| `blocked`, reason | Invalid namespace, unsupported entry, limit, changed observation, unavailable or interrupted |

The native session panel shows bilingual accessible status, explicit refresh and the permanent read-only warning. The strict renderer parser rejects extra keys (including path/authority), unknown states/reasons and invalid counts. Initial connection/refresh reads cached status at 500 ms intervals for up to 20 follow-up requests while scanning/not checked, then asks the user to check again; no recurring disk scan, timers after unmount or stale asynchronous publication. Web-only mode has no native panel. Selection, draft revision, source/read capability, backup exports and the original write gate remain unchanged. No auto-recovery or acknowledgement button exists.

## Verification

Linux x86_64, Rust/Cargo 1.96.0, Node 24.22.3. Locked dependencies; no Cargo manifest, dependency or lockfile changes. Local gates and matching source tree, not installed Windows/hosted Actions (workflow is manual dispatch).

- Nine final Rust inventory tests: missing namespace without creation, empty vs retained evidence, cap with evidence preserved, invalid path/root file, symlink ancestors/root/entry, changed metadata/root identity, FIFO refusal without opening payload, single-flight abandonment and bounded IPC serialization. One initial special-file test used a Unix socket, blocked by the local environment; replaced it with a real FIFO using the existing rustix dev dependency, all nine pass. The fixture writer/recovery tests are still independent.
- `cargo test --locked --workspace --exclude managerhub-desktop -- --test-threads=1`: 167 pass, 0 failed, 2 ignored probes on the initial seven-test inventory slice. After refining directory identity and special-entry coverage, reran the complete save-session library on the final tree: `cargo test --locked -p managerhub-save-session --lib -- --test-threads=1` — 104 pass, 0 failed, 2 ignored (40.50 s), replacing the initial 102 library passes. Other suites/fixtures unchanged, yielding 169 verified distinct core tests across these runs (not a second full workspace run). `cargo test --locked --release -p managerhub-save-session --lib recovery_inventory -- --test-threads=1`: 9 pass, 0 failed; `cargo check --locked --release -p managerhub-save-session --lib`: PASS. The two pre-existing 64 MiB ignored resource probes were not repeated; no installed runtime/resource measurement. Normal Windows runtime dependency tree still excludes writer-candidate and Windows fixture ops.
- `cargo fmt --all --check`; `cargo clippy --locked --workspace --exclude managerhub-desktop --all-targets -- -D warnings`: PASS. Strict Clippy of runtime core and test targets, and cross-source MSVC Clippy for core + Windows fixture ops and the actual Tauri desktop host. The first host check lacked `llvm-rc`; genuine Debian LLVM 19 resource compiler was extracted locally (no project dependency or build-script bypass), then host `cargo check` and strict Clippy passed. Resource compiler emitted GNU compiler unsupported-target warnings; no cross-link/install or execution claim.
- `npm run lint`, `npm run format:check`, `npm run check`: PASS on final implementation: 478 Vitest (73 files), 145 Node (59 + 81 + 5), typecheck and production build. Initial assets 440.9 KiB raw / 135.2 KiB gzip, largest JS 213.6 KiB raw / 65.9 KiB gzip, font 234.4 KiB. Both bundle budgets passed.
- Native renderer E2E adds startup scanning→missing, explicit refresh→unverified evidence, permanent disabled-write disclosure and no additional recovery action; other native mocks implement the new argument-free status commands. The browser harness could not launch: system Chromium wrapper had no binary, Playwright browser download returned 403, genuine Debian Chromium 156 extracted and invoked instead, but local sandbox denies Unix-domain socket creation (`Operation not permitted`) at Chromium startup. No browser E2E/visual/axe result claimed. Windows Release must run these assertions.

## Remaining work and acceptance

A production **transactional** catalogue is not initialized by this change: schema, authenticated user-selected source and transaction placement, ACL/ownership, exact durable registration, real-source reconciliation, native writer/recovery mutual exclusion and explicit confirmed restore remain unimplemented in runtime. Reuse the isolated candidate kernels only after these gates, not the fixture schema as production authority. Neither absence nor an unverified entry enables any operation.

Real Windows D4 fixture execution, locks/game-open, denial, disk pressure, aliases/reparse/long paths, ACL/alternate-stream preservation and crash/power-fault validation remain mandatory. D5 still needs independently verified exact-build fields and authorized copied Careers through FM2013 load/advance/save/exit/reopen/restore; D6 needs installed Windows/WebView2 resource, UAT, session rebase and full combined Release. Do not promote acceptance: original-save write and Auto Match stay disabled.
