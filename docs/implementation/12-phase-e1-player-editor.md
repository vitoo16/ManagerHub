# Phase E1 — Player Editor completion

**Status:** Draft acceptance candidate with review and Windows browser UAT recorded below. Exact-head Release evidence is tracked in PR #124. No native field is promoted to production write support. Based on accepted main `8f1e326b11c04fbf2f77a1f6e597582e6b01e813`, independently of the Phase D draft PR.

## Capability inventory

| Surface | Candidate behaviour |
| --- | --- |
| Identity and profile | UID, name, birth date, age, nation, club and loan parent are read-only. Missing values remain unknown; physical condition is not decoded. |
| Ability and reputation | CA, concrete PA and all three reputations are editable as drafts. A nonpositive stored PA code is displayed separately and excluded from PA edits and PA-dependent presets. No automatic CA/PA or RCA adjustment. |
| Attributes, hidden traits, personality, positions and feet | Existing decoded field groups, aliases and validators retained. Missing personality records remain unavailable. |
| Profile statistics | Known height, weight, international caps and goals can be edited as drafts. |
| Contract and morale | Known wage, expiry, squad number, morale and market value remain draft-editable; active contract club and join date are read-only. Missing fields cannot be fabricated by UI, mass edit or domain transactions. |
| Mass Edit | One scalar registry for single and bulk controls using domain ranges and availability. Squad number remains individual-only to avoid assigning duplicate shirt numbers in a bulk operation. Nested field support is retained. |
| Presets | Preview and explicitly confirm field-level differences before committing one reversible transaction. PA-dependent presets are unavailable for nonconcrete PA, unknown morale is skipped, unchanged goalkeeper position is not rewritten, expiry extension uses the later of observed expiry and valid game date, handles leap days, and does not synthesize an expiry. |
| Native save output | Existing preview-only production boundary is unchanged. All edits are local reversible draft transactions; Phase D field-specific and cross-career evidence is separate. |

The parity matrix is an implementation inventory, not a native write certification. Development used synthetic fixtures. Windows acceptance also imported a disposable recovery copy into the local production browser. The source copy SHA-256 matched before and after UAT.

## Development checks (Linux, Node 24.22.3)

- Lint, package formatting, TypeScript, and production build passed.
- Vitest: 47 files, 332 tests passed; five new player registry/preset tests cover shared ranges, unavailable source fields, transaction scope and reversal, invalid/missing preset inputs, and squad preset skipping.
- Node suites: 59 AFE + 76 FM2013 + 3 CI-provenance tests passed.
- Bundle budget: initial 449.2 KiB raw / 139.8 KiB gzip-sum (limits 450 / 150); every JS chunk and font budget passed.
- Playwright: 204 cases registered across desktop and mobile. Added profile/preset cancellation/reversal coverage and adapted existing preset roundtrip to require confirmation. Browser execution not performed here (no installed Chromium); no browser acceptance is claimed.
- No Windows Release receipt generated or reused. Run the required single final Release after implementation has stabilized on the exact reviewed commit; native UAT and Phase D release gates remain independent.

## Windows review and UAT

Review tightened keyboard number entry, focus on opening and dismissing preset confirmation, Vietnamese player field labels and draft CA/PA labelling. In the local production build, the disposable FM2013 copy exercised import, a confirmed draft and Undo/Redo. The browser showed Save As preview with disabled native download. Realism hid the row's edit action. Only the local browser session held the edits.

## Remaining gate

Independent review and browser/UAT of this candidate are required before accepting E1 and branching E2 from updated main. E2–E4, Development V3 and the wider roadmap are not marked complete. Do not release native writer on the basis of these synthetic or draft checks.
