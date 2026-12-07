# D3 follow-up — portable Player Development libraries (2026-12-07)

## Scope

Follow-up to the typed GPUI Player Development scenario library
(MH-06/MH-07) and the reviewed workbench archive migration in
[39](39-gpui-workbench-browser-migration.md). Baseline:
`792c8ef77100e2a28e69ba5d7ea11377f1e40e8d`.

The native library now offers **Export backup…** and **Review backup
import…** through explicit local file pickers. It keeps the same
`managerhub.development-library.v1` storage, exact source/player scope,
visible-source revision, record IDs, names, saved timestamps, role/position/
duty, benchmark, overrides and locked attributes. No storage-key or
scenario-model migration is necessary.

The portable file is the existing Browser/Tauri
`managerhub.user-artifact-archive.v1` envelope with
`kind: development_library`, raw v1 JSON and the SHA-256 of its exact UTF-8
bytes. Users can export an existing Browser or Tauri library with its current
backup control, then open the resulting JSON in GPUI for the same source
and player. GPUI output is consumable by the existing Browser/Tauri codec.
Legacy raw v1 JSON is also accepted, as in the baseline. No automatic
Browser profile or localStorage scan is performed.

## Data and interaction contract

- Bound archive input/output to 384,512 UTF-8 bytes; inner library to
  192,000 UTF-8 bytes and 64,000 UTF-16 code units; total records to 20.
  Reject empty import, duplicate object keys (including nested override
  keys), unexpected fields, wrong kind/scope, invalid models or assumptions,
  bad checksum, duplicate record IDs and over-capacity results.
- Review shows each incoming record, its ID and UTC timestamp, role,
  position, duty, benchmark, absolute targets, locks and revision status,
  plus the existing and incoming record counts. Both locales are supported.
  Current-revision assumptions are checked against the authoritative visible
  player inputs. Older records are retained unchanged; restore still requires
  the current revision or the existing explicit rebase workflow.
- Import prepends new records, preserving existing records and their order,
  matching the existing TypeScript policy. Even an identical existing ID
  rejects the entire import; it is not silently replaced or skipped.
- The session owns a frozen, bounded candidate and binds confirmation to
  selection ID, player UID, destination path, scope, revision and expected
  storage token. Review/cancel never writes; confirm does not reread the
  selected file. Existing library mutations including the Tauri bridge use
  the same shared advisory catalogue lock before token comparison and atomic
  persistence. It coordinates updated hosts, not independently modified
  files or older executables which do not take the lock.
- Export uses the existing bounded no-clobber file transaction outside the
  app-private data directory. The picker result is guarded against stale
  UI context. Review is discarded on cancel, successful refresh or hide. Status is shown
  only after a successful worker response.
- No automatic restore, application of an A/B assumption, draft creation,
  source save writes or private save bytes. User-authored names are included;
  checksum is integrity, not proof of provenance.

## Verification

Implementation/test tree: `0f2340cffbce5ab0846db976425518c11ed1b35b`.

- `cargo fmt --all -- --check`: pass.
- `cargo clippy -p managerhub-domain -p managerhub-fm-save -p managerhub-save-session -p managerhub-desktop-native --all-targets -- -D warnings`: pass.
- `cargo clippy -p managerhub-desktop-native --all-targets --target x86_64-pc-windows-msvc -- -D warnings` (LLVM 19 resource compiler): pass.
- The differential regression uses synthetic FM2013 fixtures and actual
  TypeScript codecs. It verifies native backup decoding, Browser export
  encoding, Rust import of that file, exact identities/revisions/values,
  legacy raw import, hash/kind/scope/duplicate-key rejection, frozen input,
  duplicate IDs, capacity, competing writes, stale selection, destination
  binding, add-only merge and unchanged source. The native workspace adapter
  exercises export, no-clobber/private destination rejection, review and
  explicit confirmation after the input file is removed; no draft or restore.
- `npm run lint` and `npm run check`: pass (475 Vitest, 153 Node,
  typecheck, production Web build and bundle budget).
- No hosted CI dispatched.

`cargo test -p managerhub-domain -p managerhub-fm-save -p managerhub-save-session -p managerhub-desktop-native -- --test-threads=1`: **230 passed, zero failed, two opt-in Release resource probes ignored**. All 18 native adapter tests, all 36 differential tests, 111 save-session unit tests and the maximum historical projection regression passed.

## Open acceptance gates

This evidence closes the source-level Player Development portable library
path only. The target remains a Windows GPUI application candidate; actual
installed Windows interaction (including keyboard/accessibility), resource
and installer gates, independently authorized real-career validation,
certified original-save writing and full 27-module preservation acceptance
remain separate. No module or migration gate is promoted. No private save,
user notes or independently acquired research data are part of this change.
