# Live Editor development — native process observation (L1 candidate)

Date: 2026-12-08. Scope: MH-01/MH-02, ADR 43, L1. This is implementation before real-game acceptance, not a release or a certification receipt. Prior D0–D6 and PR #193 evidence remain unchanged.

## Working source path

The new `managerhub-fm-live` Rust crate and GPUI Workspace implement a real Windows process observation, not a .fm file import or a historical capture replay:

1. Start FM2013 and load a career in FM. ManagerHub starts at the Live Editor entry surface. **Load Game / Kết nối game** runs a cancellable worker, with no file chooser or external scripting process.
2. The native adapter enumerates running `fm.exe` candidates. Zero matches produce a no-process state. A single match is inspected automatically; multiple matches require explicit selection, including the case where another matching process cannot be queried.
3. The worker verifies the selected process creation FILETIME at full precision, x86 on Windows x64, fixed-drive image path, bounded executable SHA-256 and relocated module size using the existing exact-build profile. It checks that the original process handle is still live. It reads the four-byte date only after these checks, within a committed readable image region, and rejects a short or changing read.
4. The resulting PID, build and provisional game date are a point-in-time observation, **not a loaded career/session**. A valid date cannot prove database membership, loaded-career identity or freshness after the observation. No object rows, hidden values, active live source, fake roster, draft writer or save persistence are admitted. The original offline flow remains separate and is explicitly labeled; no old offline selection can be considered a newly loaded live source.
5. The worker owns and closes all process/snapshot/file handles before returning. There is no polling thread or persistent process attachment at this stage. Restart/recheck is a fresh discovery. Multiple-choice candidates are one-use in the Workspace and process identity is checked again before any read.

The backend consumes only the build/digest/date location from the existing versioned profile in `packages/domain/src/fm2013-live-profile.json`. It does not include raw research evidence, FMRTE code, private saves, injected scripts, Node, PowerShell or Frida in the runtime.

## Restricted OS-boundary source review

The existing workspace continues to forbid unsafe code. The isolated crate uses `unsafe_code = "deny"` and function-local exceptions only in `platform.rs`. No pointer, HANDLE, offset or arbitrary memory-read/write API is exposed across the crate boundary. The only remote memory read in this slice is the fixed profile date field. This is an author source review of a proposed FFI exception; independent native review and Windows execution remain required before accepting it for production.

| Boundary | Invariant reviewed |
| --- | --- |
| Toolhelp snapshots | Valid handles transferred once to OwnedHandle; initialized structs with exact dwSize; cancellation and hard enumeration caps; error versus end-of-list distinguished. |
| Process instance | Query-only discovery, read/query/synchronize rights for selected observation, no privilege adjustment/injection/suspend/VM operation/VM write rights. Full creation ticks compare before and after; zero-timeout exit detection on the same owned process handle. |
| Image | Bounded path buffer; reject non-fixed-drive syntax and incompatible canonical names, length and digest; file opened read-only with read sharing; relocated module match by path and size. File identity is not cryptographic authentication of the mapped image. |
| Region/read | Checked offset + length, image allocation base, committed readable protection only, returned region bounds and size, local fixed 4-byte buffer, exact read count. No local dereference of a process address. Repeated date values and strict calendar validation; no loaded-career assertion from date. |
| Presentation | Candidate-only status and provisional date; no renderer input addresses; no active database or writer flag. Existing offline selection cannot be reused as a live selection. |

Relevant primary API contracts: [process access rights](https://learn.microsoft.com/en-us/windows/win32/procthread/process-security-and-access-rights), [Toolhelp snapshots](https://learn.microsoft.com/en-us/windows/win32/api/tlhelp32/nf-tlhelp32-createtoolhelp32snapshot), [creation ticks](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-getprocesstimes), [VirtualQueryEx](https://learn.microsoft.com/en-us/windows/win32/api/memoryapi/nf-memoryapi-virtualqueryex), [ReadProcessMemory](https://learn.microsoft.com/en-us/windows/win32/api/memoryapi/nf-memoryapi-readprocessmemory).

Limits: Windows 10 1709+/Windows 11 x64 target (IsWow64Process2); unavailable/denied OS calls fail closed. Capped enumeration and streaming executable hash check cancellation between calls, not hard OS-call interruption or a guarantee against every filesystem redirection. File and module metadata do not prove runtime image authenticity. Repeated date + process identity do not prove unchanged career or safe editing state. Date read failure is not definitive proof of a main menu. No live writer or raw memory scan is supplied.

## Tests and development handoff

Added portable synthetic tests for profile bounds, hash/length mismatch, cancellation, invalid/changing date, leap-year handling and unsupported platform, and Windows-only self-process rejection/stale creation ticks. Workspace test asserts that non-Windows discovery never creates a selection. Windows actual FM2013 capture, main menu vs loaded career, multiple processes, denied/exit cases and memory budget still await the Windows development machine. The current Linux authoring environment does not provide cargo/rustc, so the newly authored Rust tests and Windows UI were **not executed**. No actual game or save was modified. The existing Node/web regression commands `npm run lint`, `npm run check` (475 Vitest tests plus all Node suites, typecheck, build and bundle budgets) and `npm run format:check` passed. TOML workspace/lock structure and `git diff --check` passed; these are not a substitute for Cargo dependency resolution, compilation, native tests or formatting.

Next implementation: prove an exact-build loaded-career/database identity and lifecycle guard; integrate bounded Player/PlayerStaff identities and typed reads into the shared session, then extend to Staff/Club/Stadium and the actual season/contract fields from P05; only admit individual live edit operations once their source and game-effect behavior are proven. Do not equate this observation with L1 PASS or a working end-to-end Live Editor.

## Windows retest on 2026-12-09

Tested PR #194 base `bde19859241aa40f94066b9e3dd1b036e9c0a37e` and the
local module-enumeration fix on Windows 11 x64 build 26300 with Rust 1.100.1,
MSVC 14.51, Windows SDK 10.0.26100.0 and FM2013 `13.3.3f359652` x86. The
installed executable's SHA-256 matched the exact-build profile. The test used
one loaded audit career and FMRTE 13.3.3 beta build 62 for read-only comparison.

| Check | Result |
| --- | --- |
| Baseline Load Game | FAIL. GPUI reported a verification error and the native test returned `ImageUnavailable`. The x86-only Toolhelp snapshot returned no modules after the executable digest passed. |
| Retest with combined Toolhelp flags | PASS for this process. The combined snapshot reported `fm.exe` twice at the same base, path and size. The reader accepts identical mappings and rejects conflicting ones. |
| Read-only roster and search | PASS for the sampled career. GPUI showed 17 July 2012, 4,036 Player and 22 PlayerStaff candidates, with zero rejected records, duplicates or chunk faults. FMRTE showed 4,058 players. Searching UID 5108390 opened Wayne Rooney and showed Manchester United, UID 680, consistent with the FM2013 and FMRTE displays. |
| Observation expiry and refresh | PASS on the same process with the career open. GPUI removed the old rows on expiry and explicitly refreshing restored 4,058 candidates from the selected process. |
| Editor Preview fields | PASS for the sampled values. Eleven visible technical attributes matched FM2013 and FMRTE, including Finishing 16, First Touch 16 and Passing 16. The displayed birth date matched both references, and the candidate expiry date of 30 June 2015 matched FM2013. |
| Field research | The existing file-only RTTI inventory returned 181 type-name candidates and 361 vtable candidates for the installed image. Live class and field semantics require independent validation. |
| Remaining acceptance | L1 and L2 remain open for lifecycle, loaded-career identity, coverage and independent career cases. Season rows and standalone Staff and Stadium remain undecoded. L5 requires per-field certification, independent in-game readback and persistence testing with explicit consent. This run performed no edits or Save Game. |

Commands that passed after enabling the local MSVC linker and SDK and running
`npm ci` for the desktop-to-web fixture check.

```powershell
cargo build --locked -j 6 -p managerhub-desktop-native
cargo test --locked -j 6 -p managerhub-fm-live -p managerhub-desktop-native
cargo test --locked -p managerhub-fm-live --test local_windows_observation -- --ignored --nocapture
node scripts/fm2013-rtti-inventory.mjs --exe 'C:\Path\To\fm.exe'
```

The native suite passed 36 tests and the opt-in Windows observation passed
against the loaded career in about seven seconds.

The PR follow-up passed `cargo fmt --all -- --check`,
`cargo clippy --workspace --all-targets --locked -j 6 -- -D warnings`,
`cargo test --workspace --locked -j 6` (247 passed, three opt-in cases ignored)
and `cargo build --release --locked -j 6 -p managerhub-desktop-native`.
The workspace tests used Node 24.22.3 for the TypeScript fixtures. The opt-in
FM2013 observation passed separately on the same career.
