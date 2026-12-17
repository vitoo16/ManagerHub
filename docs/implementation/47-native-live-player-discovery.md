# Native live Player / PlayerStaff discovery (L1/L2 development)

Scope: MH-01/MH-02, ADR 43. This extends the point-in-time observation from
[46](46-native-live-process-reader.md). It is not an accepted career session,
a database completeness claim, or edit certification.

## Runtime implementation

- The existing Load Game worker uses the same read-only process handle, file
  digest, build and relocated module checks as before. No save picker, injected
  agent, external script or arbitrary address API is introduced.
- The exact-build markers are the two RVAs corroborated by the prior
  [file-relative and dual-class research](../research/fmrte/19-fm2013-reference-comparison.md).
  Both markers must pass mapped-image RTTI signature, displacement, constructor
  displacement, descriptor name and executable-function mapping checks before
  a scan begins. This is structural validation, not full runtime image
  authentication or an exhaustive verification of the RTTI hierarchy.
- Scan committed private PAGE_READWRITE mappings, looking for aligned
  32-bit marker words in one pass. A fixed 64 KiB chunk, 1 GiB attempted
  scan-byte limit, 20-second elapsed scan budget, 10,000 retained-record cap
  and 20,000 matched-marker cap bound work. The additional narrow record
  reads are not counted in the scan-byte metric. Cancellation/deadline
  checks occur between operations, not inside OS calls.
- Read the candidate's positive matching UID/ID2, nonnegative SID, bounded
  UTF-16 names, and the same 49 ordinary-attribute and 15 position slots from
  the existing profile twice. Reject inconsistent identities, invalid pointers,
  invalid name data, unstable/range-invalid selected bytes and stale markers.
  The public candidate DTO contains only UID, display name and native kind;
  it does not contain addresses, raw attributes, CA/PA or inferred statistics.
- Exclude all records sharing an ambiguous UID, including cross-class duplicates.
  Report attempted scan bytes, marker matches, rejected records, discarded
  duplicate records, chunk faults and stop reason. Exhausted selected mappings
  are not evidence of career or full-database completeness; a failed query or
  scan cap is partial. Zero candidates is not an empty-career conclusion.
- Recheck the date and original process identity after scanning. Close all
  handles on return. A matching date is not an atomic snapshot or career
  identity. Display only counts and up to five observed names/UIDs in GPUI.
  The public database source, 27 modules, Realism/Editor access and Apply
  Changes remain unadmitted; offline support remains separate.

## Verification

Portable Rust fixtures exercise both layouts, valid identity, malformed
pointer/ID/attribute values and an attribute changing between reads. They have
not been executed: the authoring workspace has no Rust toolchain or Windows
FM2013 runtime. The independent existing Node FM2013 regression suite passed
81/81; this checks existing research/domain tooling, not the new Rust adapter.
Full existing npm regression checks passed: lint, typecheck, 475 Vitest,
153 Node tests (59 AFE, 81 FM2013, 13 CI), build/bundle budgets and manifest
format. git diff --check passed. No actual game read/write or user UAT is
claimed by this change.

Next development boundary: real Windows exact-build career identity and
lifecycle proof, observed roster coverage and independent in-game comparison,
then typed live fields, distinct object profiles, actual season statistics
and contract coverage. A field-specific live writer still requires L5
certification and consent. PR #193 remains historical NO-GO; PR #194 is draft.
