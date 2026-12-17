# D3 follow-up — reviewed Browser workbench migration (MH-15/17/18/19/20/21/23/27)

Based on accepted main `b56cecd3c176f7281955230b841c7b6bc56e7810`,
extend the shared local GPUI file-import journey from PR #188 to the
five existing Browser-format workbench archives: contingency,
leadership, training, continuity and manual post-match review.
The native-only opposition archive path is unchanged.

## User journey and data contract

From the current managed club and A/B plan, read the relevant library,
choose the explicit **Review import** file picker, then select a
ManagerHub v1 archive exported by the earlier Browser application.
The existing envelope and SHA-256 check identify its storage scheme;
the Rust session independently reconstructs the original Browser
scope and revision from the current decoded source, visible public
values, plan and unique XI, using the existing streamed legacy oracle.
A native archive follows the existing native review path.

The localized VI/EN preview labels Browser migration separately.
It shows the exact new typed values, prior-revision records not copied,
and identical records skipped. Only records matching the independently
reconstructed exact Browser revision are rebound to the current native
revision. An older record cannot be presented as a verified current
assumption; the old archive remains the recovery source. If nothing
is eligible, the confirmation button is disabled with an explicit empty
state. Copy is opt-in, add-only and never automatically restores a
scenario, changes an A/B plan, applies a draft or deletes Browser data.

The shared typed review freezes the candidate. Confirm checks selection,
kind, storage path, native scope/revision, independently recomputed
Browser scope/revision and catalogue CAS token. It does not reread the
selected file. Existing IDs and values are preserved; conflicts reject
the whole operation. Incoming and merged values use the authoritative
workbench validator. A valid SHA-256 is integrity, not authenticity.
A wrong source or club, mismatched schema, unsupported storage/kind,
malformed/duplicate JSON keys, invalid identifiers or capacity overflow
cannot publish the candidate. No implicit profile scraping, source
save writes, new dependency or persistent schema. The previous direct
Tauri migration continues to use the same legacy binding/filter
contract without changing the wire format.

Browser property ordering differs from the native compact writer.
The reviewed Browser decoder uses the existing recursive duplicate-key
validator, extracted unchanged from historical validation into the
shared portable-JSON module. Reviewed native archives still require
the exact native writer representation. Legacy records from other
revisions are explicitly counted, not deleted or silently rebound.
Archive size (600,000 bytes), local record size (96,000 UTF-16 units)
and 12-record limits remain unchanged.

This evidence closes only reviewed Browser-style file import for these
five libraries. Browser-origin IndexedDB/localStorage exports through
other libraries, independently authorized actual-save checks, D5
writer certification, installed Windows UAT/resource/installer acceptance
and the full 27-module status remain separate gates. No private save,
user notes or research data is included in this change.

## Verification

Implementation/test tree: `e7938f0047303946588a3adaf7e47af39ffd3c0c`.

- `cargo fmt --all -- --check`: pass.
- `cargo clippy -p managerhub-domain -p managerhub-fm-save -p managerhub-save-session -p managerhub-desktop-native --all-targets -- -D warnings`: pass.
- `cargo clippy -p managerhub-desktop-native --all-targets --target x86_64-pc-windows-msvc -- -D warnings` (LLVM 19 resource compiler): pass.
- `cargo test -p managerhub-domain -p managerhub-fm-save -p managerhub-save-session -p managerhub-desktop-native -- --test-threads=1`: 230 passed, zero failed, two explicitly ignored Release resource probes. Includes 18 native adapter tests, 111 save-session unit tests, all 36 differential tests and the historical maximum-projection regression.
- The independent TypeScript fixture oracle now checks 61 Browser-to-native
  cases through both the existing direct migration and reviewed file paths;
  exact native bytes/tokens, original record IDs/timestamps/values, current
  revision only, no mutation on cancel, frozen candidate, duplicates,
  all-prior archives, wrong scope/path/kind, collision and stale token,
  checksummed duplicate and escaped-equivalent keys, competing writes,
  Browser opposition rejection, and unchanged original source bytes.
  Fixtures cover two clubs, both plans, plain/compressed/no-summary
  sources and staged Editor input. The native adapter separately exercises
  all five kinds through actual workspace requests and preserves the
  selected archive, manual review summary and source.
- Existing native workbench/opposition archive regressions pass.
- `npm run lint` and `npm run check`: pass (475 Vitest, 153 Node,
  typecheck, production Web build and bundle budget).
- No hosted CI dispatched. This is source-level Windows MSVC checking
  and synthetic fixture evidence, not an installed Windows UI, resource
  or independently authorized real-career acceptance run.
