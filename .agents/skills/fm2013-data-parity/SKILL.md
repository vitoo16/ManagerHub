---
name: fm2013-data-parity
description: Use when verifying FM2013 live or offline entity decoding, UID alignment, Player/Staff/Club/Stadium fields, contracts, season statistics, or Realism/Editor visibility parity across ManagerHub.
---

# FM2013 Data Parity & Provenance

## Canonical references

- [ADR 43 — Source & Lifecycle Constraints](../../../docs/implementation/43-live-editor-architecture-adr.md)
- [P05 — Live Object Profiles & Season Stats](../../../docs/product/05-live-object-profiles-ux.md)
- [Live Acceptance Gates L1/L2/L4 & DATA-01..DATA-04](../../../docs/implementation/44-live-editor-acceptance.md)
- [Feature Acceptance Ledger 05](../../../docs/implementation/05-feature-acceptance-ledger.md)

## Target & identity rules

1. **Exact edition/build**: Current native target is retail FM2013 x86 build `13.3.3f359652`. Never transpose FM26/FM27 or other edition rules/layouts onto FM2013, and never derive live memory offsets from offline AFE file offsets.
2. **Identity beyond PID/name**: Live career identity requires executable build/architecture/module profile, process creation time, handle identity, image relocation handling, and verified career/load generation (note ATT-05: same-file reload can retain markers; sampled agreement is not load-generation identity). Windows x64 ManagerHub must handle 32-bit target pointers with checked arithmetic.
3. **Entity classes (DATA-01 / DATA-02)**: Independently verify Player, dual `PlayerStaff`, Staff, Club, Team, Stadium, Nation, and Competition UIDs, links, and class-specific fields against same-game FM2013 views. Never hide staff facets on `PlayerStaff` or collapse distinct employment/loan contracts into a single record.
4. **Season statistics (DATA-03)**: Validate Apps (starts/subs), Minutes, Goals, Assists, Avg Rating, Player of Match, Yellow/Red cards, and GK stats field-by-field across current vs previous season, league vs cup/all, club vs international, and transfer/loan splits. Never double-count overlapping competition rows or conflate international totals with club season stats.
5. **Contracts (DATA-04)**: Verify full, loan, youth, free-agent, and staff contracts with wage units/currency/frequency, dates, squad/staff roles, bonuses, release clauses, and loan fees/contributions. Never treat unknown dates as expired or `0` as unknown.
6. **Zero vs unknown & provenance**: Preserve observed `0` distinctly from `unavailable`, `not_yet_played`, `restricted`, `unsupported`, and `stale`. Never fabricate CA/PA/RCA, xG, morale, or workload. Keep `Auto Match CA` disabled unless separately certified and authorized.
7. **Parity testing**: Use TypeScript/offline differential tests and synthetic fixtures for regression safety, and separate independent FM2013 same-game comparisons for live parity claims. Never promote a field to certified solely from one career sample or fake transport test.
