# D3 follow-up — GPUI portable opposition trial archives (MH-11/16/17/27)

Complete the native Saved trials journey from PR #186. Read the scoped
opposition library, then export a new local JSON file or choose a JSON file
for review. The preview lists new assumptions with current/prior revision
labels and identical records skipped; Confirm import adds the reviewed
records only. Cancel, switching analysis/library tabs, plan, or session
drops the single-use review. No import automatically restores, compares,
applies or changes A/B; a fresh user restore still re-solves current inputs.

Reuse the existing `managerhub.football-workbench-archive.v1` envelope,
native storage tag, exact compact writer payload, SHA-256 integrity check,
12-record limit, bounded 600,000-byte file read, native path/reparse
validation and add-only export slot. Export refuses existing destinations
and paths in the app-private data root. SHA-256 detects corruption, not
authenticity; imported values remain manager assumptions, not verified
football facts. Only the same original source fingerprint, managed club
and A/B scope is allowed. A current new record must pass the same complete
canonical trial evaluator as an explicit save; prior records are historical
assumptions and cannot be restored until their exact revision is current.
The native-only typed preview owns a frozen candidate and consumes it at
confirmation after checking the current selection, revision and catalogue
token under the existing lock. Changing the selected file after preview
cannot change the accepted candidate. Identical record IDs/contents are
no-ops; conflicting IDs, malformed schema, duplicate/unknown keys, model
or opponent mismatch, missing current XI and capacity failures reject the
complete operation before any catalogue publication. No source path,
save bytes, hidden fields, derived lineups/results or new persistent
schema. No generic unreviewed opposition import or Browser migration.
No new dependencies, re-decoding of the source, writer or permission changes.

The GPUI view uses the shared native file dialog and standard buttons,
local VI/EN labels, compact list rows with explicit status, and a separate
inline confirmation view. The same bounded native session worker performs
the file/validation work. The existing restore, comparison and adoption
flows remain separate.

Verification (implementation/test tree
`9deed4edd7e4ae52f6b5b4c4a93e3eaa47c94988`): new decoded fixture
archive roundtrip, current/prior exact binding, canonical restored report,
preview/cancel, duplicate no-op, frozen bytes, changed catalogue, changed
revision and wrong A/B, correctly rehashed malformed/ambiguous schema,
hidden attribute, unknown model, own/incomplete opponent and size/record
limit, conflict and unchanged original checks pass. The native adapter
also exercises actual add-only export, refusal to overwrite or write
inside the private root, removing one record then reviewing/cancelling
and restoring that record without altering the other; comparison, restore,
adoption and undo continue to pass.

## Verification and remaining gates

This standalone acceptance evidence supersedes only the portable-opposition
archive gap in the preceding comparison slice; it does not advance the
27-module status or the writer certification. Only synthetic fixtures were
used in this verification; no private save or research data is included.

- Rust format and strict all-target Clippy for domain, fm-save,
  save-session and the native desktop on Linux; strict native desktop
  all-target Clippy for `x86_64-pc-windows-msvc` using LLVM resource compiler:
  pass (source checks, not a Windows executable run).
- 17 native adapter tests, three opposition library integration tests,
  all domain and fm-save default tests, and 111 save-session unit tests:
  pass. Two explicitly ignored Release resource probes were not run.
- All 36 save-session differential tests pass with `--test-threads=1`,
  including 4,294 Matchday results, 3,547 Club Planning results, 830
  Scout results, 48 opponent matchup reports and 336 priority requests.
  The first concurrent differential run was killed by the host (SIGKILL);
  the identical suite succeeded sequentially. This is not a desktop
  runtime memory measurement.
- `npm run lint` and `npm run check`: pass (475 Vitest, 153 Node,
  typecheck, production Web build and existing bundle budgets).
- No hosted CI was dispatched. Installed Windows UX (keyboard/focus,
  DPI, themes, accessibility, resource limits), independent actual-career
  verification, workload/availability evidence and certified original-save
  writer remain open.
