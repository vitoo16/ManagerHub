# FM2013 save marker and read-only lifecycle

Windows 11 x64 build 26300, FM2013 `13.3.3f359652` x86 and FMRTE 13.3.3 beta
build 62, 2026-12-09. The executable digest matched the exact-build profile.
The Windows attach fix was pushed to draft PR #194 at
`235410383e7796653fc90748973c648b1601953e` before this follow-up.

## Runtime observations

In the baseline reproduction, career A and career B had the same in-game
calendar date, 17 July 2012. After natively loading B into the same process,
FMRTE reported a different save while ManagerHub's original heartbeat still
matched and kept the selected A player visible.

A local read-only probe compared the FMRTE status-bar save identifier with
aligned words in the two writable PE image sections, about 2.5 MiB total.
It verified the executable digest and the process's mapped path, image size
and module base. Two image-relative words matched in both careers and
followed A → B → A. After quitting A to the game's start screen, one word
was zero and the other still held A's value. At startup of a new process
the first word was zero and the second was nonzero. A full Ghidra xref
analysis timed out, so the assigning functions and load-generation semantics
remain unresolved.

## Reader retest

The runtime uses the two profile-relative words only as a read-only
invalidation signal. Initial admission requires nonzero agreement, a repeat
read, and the same marker after the bounded player scan. Refresh checks the
marker before scanning and the heartbeat brackets its date reads with marker
checks. A changed or unresolved marker clears the roster, the selected
object and the old refresh route. A later Load Game requests a new capture.

| Case | Windows result |
| --- | --- |
| FM closed | PASS. Load Game reported no running executable. |
| FM main menu after leaving A | PASS. Load Game reported no stable save marker without presenting player rows. |
| A → B → A in one process with the same date | PASS for both changes. Each heartbeat removed the old selection and rows and required a fresh Load Game. |
| A → A reload of the same file | FAIL for load-generation detection. The marker returned to its original value and ManagerHub's heartbeat retained the old snapshot. |
| Explicit capture of A and B | PASS for the two cohorts. A showed 4,036 Player and 22 PlayerStaff candidates. B showed 5,063 Player and 24 PlayerStaff candidates. FMRTE displayed 4,058 and 5,087 players respectively. Both native scans exhausted the selected mappings, with no rejected records, duplicates or chunk faults. |
| Game progression within the same date | PASS for the sampled two in-game hours on B. The marker remained stable and ManagerHub continued labeling its values as a snapshot. Actual calendar-day rollover remains to be retested on this build. |
| Process restart | PASS for fresh admission under a different PID. Windows reused the mapped image base. No new relocation case was observed. The synthetic stale-PID test rejects the old creation time before reading game data. |
| Save files | Both local audit copies matched the respective fixture hashes after the run. |

The two opt-in acquisitions before the marker wiring took approximately
4.4 seconds for A and 5.2 seconds for B in the native test harness. The
follow-up GPUI captures examined approximately 706 MiB and 713 MiB of
selected mappings. Scan bytes describe target data examined, separate
from ManagerHub process memory. One debug-process sample with a retained
A snapshot showed 78.3 MiB private memory and 91.8 MiB working set. No
memory or CPU budget was certified.

The Windows follow-up passed `cargo fmt --all -- --check`,
`cargo clippy --workspace --all-targets --locked -j 6 -- -D warnings`,
`cargo test --workspace --locked -j 6` (256 passed, three opt-in cases ignored),
`cargo build --release --locked -j 6 -p managerhub-desktop-native` and the
separate opt-in native observation after returning to A (4.46 seconds).

## Writer and open cases

The marker values can recur when reloading the same save, and the polling
interval can miss an intervening transition. Strong load-generation
identity and a verified game state for writes remain open. A and B counts
are reference cross-checks. Full FMRTE UID-set equality, standalone Staff,
Stadium, season rows and detailed contract semantics still need validation.

The Passing transaction is compiled only for synthetic tests. Eight cases
exercise authorization, compatible build and ordinary Player class, source
and field staleness, byte count, a separate post-write read and freshly
confirmed compensation. L5 remains open for the actual field codec and
game-side mutation, independent readback, unrelated-record checks and FM
Save Game persistence. The audit run only advanced the disposable B career
in the normal game flow and did not save that progression.

## P0 independent UID comparison QA

Added a QA-only integration test in `crates/fm-live/tests/uid_reference_comparison.rs`, with portable synthetic comparator tests. This does not change the native reader, offsets, process privileges or runtime dependencies. It has not been compiled or run in the current Linux authoring environment (Rust and Windows/FM2013 unavailable). The previous A/B observations remain historical, not a new acceptance run.

On Windows, use a disposable copy of each career separately. Pause game progression and do not reload between independent FMRTE enumeration and native capture. Use the same population and filters (include PlayerStaff, no paging omissions); record build, date, career fixture hash, filter settings, reference method, capture times and reference SHA-256 locally. Transcribe or export independently collected UID rows into a private UTF-8 TSV (no BOM); do not generate the reference from ManagerHub. Format:

```text
build	13.3.3f359652
date	2012-07-17
uid	kind
```

Append one row per reference object: decimal nonzero UID, tab, `Player`, `PlayerStaff` or `Unknown` if the independent reference cannot establish the native class. Do not silently deduplicate, omit or coerce records. The header alone must fail. The test compares exact sorted UID sets, detects duplicate/invalid input and output rows, reports missing/unexpected IDs, class mismatches and unknown classes, requires exhausted mappings and zero scan rejections/duplicates/faults, and checks the sampled observation after capture. Matching metadata and heartbeat do not prove load generation or correct reference scope; the operator must independently verify both collections correspond to the same unchanged game state. A matching UID test does not certify field coverage or classification of Unknown rows. Keep raw inputs and outputs private; never commit career data.

```powershell
$env:MANAGERHUB_QA_UID_REFERENCE = 'C:\\private-qa\\career-a.tsv'
cargo test --locked -p managerhub-fm-live --test uid_reference_comparison
cargo test --locked -p managerhub-fm-live --test uid_reference_comparison compares_running_fm2013_with_independent_reference -- --ignored --nocapture
```

Repeat on B and after independent fresh reloads. Report actual unique/missing/unexpected/duplicate/invalid/class counts and separately compare ordinary/hidden ratings, CA/PA, feet, positions, links and contract fields with units and missingness. No new field is admitted by UID equality. Exact UID equality and field-wide discrepancies remain **NOT TESTED**. A → A remains **FAIL**; strong generation and safe editing state remain **BLOCKED**; L5 native Passing remains **BLOCKED**, no authorization or write attempted. No current release performance measurements; previous 706/713 MiB are target bytes examined, not app RAM. No promotion of any gate.
