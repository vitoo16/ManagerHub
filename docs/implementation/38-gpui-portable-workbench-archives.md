# D3 follow-up — GPUI portable workbench archives (MH-15/16/17/18/19/20/21/23/27)

Starting from accepted main `6843763b6e1f21cc5294418bfb25b44f8d450cf7`,
extend the native opposition archive journey to the five existing
workbench libraries: absence contingency, leadership, training benchmark,
manual post-match review and club continuity criteria. One shared GPUI
toolbar and review panel serves all six. Read the current library, choose
an explicit local JSON export destination or import file, review actual
new inputs and counts of current/prior revisions and identical duplicates,
then confirm or cancel. Manual notes are displayed as user assumptions,
not match evidence. Historical entries remain visible and non-restorable
unless their exact revision becomes current. No import automatically
restores a record, changes an A/B plan, applies a draft or edits a source.

The existing native envelope `managerhub.football-workbench-archive.v1`,
native storage tag, SHA-256 integrity (not authenticity), exact compact
writer representation, 12-record cap, 96,000 UTF-16 code-unit library
limit and bounded 600,000-byte archive read remain unchanged. Export is
explicit, add-only and refuses an existing output or the app-private root.
Only user assumptions and existing scope/revision metadata are exported;
no source paths, save bytes, hidden fields or calculated lineup/report.
An exported manual review can contain user-entered notes, so the owner
should keep the local archive private unless deliberately sharing it.

The typed native review runs on the same bounded session worker and uses
the existing per-kind value validator. Current opposition additions still
require the complete canonical trial evaluator. Both incoming and existing
catalogues must use the exact writer representation, rejecting ambiguous
nested duplicate keys and avoiding silent normalization of a local file.
Confirm consumes the frozen candidate without rereading the chosen file,
after checking the selection, kind, catalogue path, source/club/A/B scope,
revision and token under the existing lock. This explicitly prevents a
review for one kind or storage path from being applied to another, even
when both catalogues are empty. Identical records are skipped; collisions,
stale reviews, invalid input and capacity failures reject the operation.
No new schema or dependencies. The five existing Tauri import and Browser
migration contracts remain available and unchanged; opposition retains
its native reviewed-only restriction.

Scope: this standalone evidence supersedes the remaining portable
workbench-archive gap in the D3 renderer follow-up only. It does not
promote the 27-module product acceptance status, certify the native writer,
or replace independent real-save evidence. No private research or save
data is included; verification uses synthetic fixtures only.

## Verification

Implementation/test tree: `6f60cad873a09295f6b2e6857108a185fe53f080`.

- `cargo fmt --all -- --check`: pass.
- `cargo clippy -p managerhub-domain -p managerhub-fm-save -p managerhub-save-session -p managerhub-desktop-native --all-targets -- -D warnings`: pass.
- `cargo clippy -p managerhub-desktop-native --all-targets --target x86_64-pc-windows-msvc -- -D warnings` (LLVM 19 resource compiler): pass.
- `cargo test -p managerhub-domain -p managerhub-fm-save -p managerhub-save-session -p managerhub-desktop-native -- --test-threads=1`: 229 passed, zero failed, two explicitly ignored Release resource probes. Includes 17 native adapter tests, 111 save-session unit tests and all 36 differential tests.
- New decoded-fixture test exercises all five newly portable libraries:
  typed value roundtrip, review/cancel, frozen file, kind/path isolation
  on empty catalogues, duplicate no-op, historical revision preserved,
  correctly rehashed ambiguous JSON rejection and unchanged source bytes.
  The three existing opposition library tests and exact five-kind Browser
  v1 migration oracle pass. The native adapter now tests export, refusal
  to overwrite, removal, preview/cancel and confirm for every kind,
  including manual summary restoration; prior opposition comparison,
  restore, adoption and private-root rejection continue to pass.
- `npm run lint` and `npm run check`: pass (475 Vitest, 153 Node,
  typecheck, production Web build and bundle budget).
- No hosted CI was dispatched. Windows MSVC checking is not an installed
  Windows execution or UX acceptance. Keyboard/focus, DPI, themes,
  accessibility, resource/Release probes, independent actual-career
  verification, observed workload/availability and certified original-save
  writing remain separate open gates.
