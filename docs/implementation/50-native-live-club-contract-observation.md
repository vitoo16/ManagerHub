# Native live Club and contract observation (L3 development)

Continuation of [48](48-native-live-player-inspection.md) and [49](49-native-live-observation-lifecycle.md).
The FM2013 Load Game path remains read-only and exact-build gated. The
observation is not a verified loaded career or an editable session.

## Club object view

- Build one address-free Club index after the bounded player scan and its
  duplicate-identity exclusion. Use only the existing Player → Team → Club
  link and PlayerStaff → first Contract → Team → Club link. Do not decode an
  independent Team identity or infer contract ownership, loan roles or squad
  membership.
- Group by positive observed Club UID and exact name. If the same UID has
  conflicting names, exclude that UID and every matching link from the index;
  count those conflicts separately from unresolved links. Retain only Club
  identity, player UIDs and link counts by relation type. Counts are a partial
  observed cohort, not league/squad/club-population totals.
- GPUI uses separate paginated Player and Linked Club lists, bounded name/UID
  search, typed selection, and links from a Player to the matching indexed
  Club and back to linked Players. No extra process reads on navigation.
  Club tabs distinguish Overview, Linked Players, Season Stats, Transfers
  & Contracts, Finance and Facilities. Fields without a decoder explicitly
  remain unknown; no fabricated manager, division, stadium or season rows.
- Both lists use the same observation and inherit its date/process check,
  expiry and reset behavior. The public view contains the existing observed
  club identity links, not hidden contract or exact player ratings.

## Player Contract detail

The exact-build layout research is recorded in
[FM2013 live snapshot contract](../research/fmrte/20-fm2013-live-snapshot-contract.md).
Normal Player vector location is supported by static analysis; the dual-class
first contract link and two dates were corroborated on one reference record.
This is insufficient for a certified contract decoder; additional vector slots
and normal Player date readings remain provisional.

In Editor Preview only, the reader now bounds the native pointer vector to
four distinct aligned slots, verifies each Contract.Person equals the candidate
Person, observes the Team → Club link where readable, and reads signed date
bytes using the established checked day-of-year/calendar decoder. It rereads
owner, team and date bytes and the whole vector before projecting the rows.
An unreadable/invalid/changed vector is unavailable; an observed empty vector
is not proof of free-agent status. Invalid or unreadable dates and links remain
unknown. The view presents individual contract slots with candidate start and
expiry dates and club links, not employment records or a current/expired
classification. No wage/currency/frequency, clauses, bonuses or role/status is
inferred; those fields are visibly unknown. Public inspection does not read
these contract date slots.

## Verification and limits

- Synthetic Rust regressions added: both native candidate kinds and two
  contract slots, valid/invalid dates, no contract-date reads in public mode,
  empty/oversized/duplicate/wrong-owner vectors, unavailable fields and
  changing dates; Club index conflict exclusion, search bounds and pagination.
  These tests have **not been executed** in the current environment: cargo,
  rustc and the Windows runtime are unavailable.
- Existing regression commands completed successfully:
  `npm run lint`, `npm run check` (typecheck, 475 Vitest tests, all Node
  suites, web build and bundle budgets), `npm run format:check`,
  and `git diff --check`. These are not GPUI/Win32 acceptance.
- No independent Staff or Stadium decoder, independently validated Team UID,
  real per-season Goals/Assists, custom statistics layout, or full contract
  semantics are implemented by this slice. Same-day career replacement remains
  an unresolved identity issue. L0–L7 and the existing D0–D6 gates are not
  promoted; neither a live writer nor an offline production writer is enabled.
