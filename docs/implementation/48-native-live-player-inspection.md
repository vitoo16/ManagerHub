# Native live player inspection (L2/L4 development)

Extends [47](47-native-live-player-discovery.md) in the GPUI live entry
surface. It is a read-only development observation, not an admitted career
or an active session. The native reader still uses the exact-build local
process checks, bounded scan, read-only rights and final date/instance checks.

## Typed projection and supported coverage

- Choose the default public observation or explicitly choose Editor preview
  when connecting. The process-choice token binds the mode. Public projection
  contains UID, name, native kind and optional linked club; no exact ratings,
  position values, birth date or nation data enter its DTO. Ordinary and
  position bytes are still checked transiently for structural corroboration.
- Editor preview contains the same identity and club plus provisional 49
  ordinary ratings (reference scale max(1, round(raw/5))), 15 positional
  familiarity ratings (0–20, preserve zero), optional birth date and primary
  nation link. It retains only typed values and a single catalogue per
  observation, no raw data/addresses. Negative or greater-than-100 ordinary
  bytes and positions outside 0–20 are conservatively rejected. The
  Debug implementation does not print exact editor values.
- Use the shared exact-build profile and documented research
  [additional layouts](../research/fmrte/20-fm2013-live-snapshot-contract.md).
  Player links via team; PlayerStaff links through the first bounded
  contract vector entry, verifying the person relation. Re-read object
  link, UID, name and pointer chain; unresolved or changing optional fields
  stay unknown. These links establish neither employment nor loan status.
  Calendar age uses completed Gregorian years as of the observed game date,
  not FM's own age getter. Primary nation is a linked entity, not proof of
  citizenship or international eligibility.
- Existing source-neutral UI label and seven-tier palette are reused, with
  specific FM2013-era labels where the general field catalogue differs.
- The observation can be browsed by UID/name, with bounded 25-row pages and
  a player detail workspace. Overview, Attributes and Positions use the
  observed projection; Season Stats and Contract explicitly show unadmitted
  fields. No CA/PA, writable controls, manufactured contract fields, goals
  or assists are published. PlayerStaff has only its decoded player facet;
  standalone staff/club/stadium detail readers remain open.
- Selection, searches and tabs use the existing observation in memory, not
  a new process scan or file import. Explicit reconnect replaces it;
  clearing or opening an offline save releases the UI observation and
  selection. Observations do not enter the offline selection, draft,
  persistence, report or Realism pipelines. There is no active live source,
  no manager-visibility proof and no automated lifecycle refresh yet.

## Verification and limits

Added Rust synthetic checks for both layouts, stable club relations, invalid
contract person links, optional missing biography/club, calendar-age policy,
provisional scale/zero familiarity, invalid and changing bytes, public-mode
redaction and bounded roster queries. These were **not executed**: the
authoring workspace lacks the pinned Rust toolchain and a Windows FM2013
process. Existing npm lint, typecheck, 475 Vitest and 153 Node tests,
build/bundle budgets, manifest format and git diff --check passed. They are
regression checks, not verification of this new Rust code. No real game
process was read or modified in this development turn.

Still unadmitted: independently verified loaded-career identity and
lifecycle, complete database and club/staff/stadium readers, actual
season/competition data and full contract terms, customization against real
metrics, all 27 module live source migration and per-field L5 apply. No
acceptance gate or production status is promoted. PR #193 is unchanged.
