# Phase E3 — Club Editor

Stacked implementation candidate on E2. Intermediate acceptance and merge deferred.

- Finances, profile, facilities, related records and explicit preset preview. Source-bound club links open the existing record editor, with a 20-row page and open-record cap.
- All nine numeric draft fields share validation and availability with Mass Edit, including season transfer budget and founding year. Existing finance record type controls availability; missing facilities and budgets are never invented.
- Club reputation, professional status code, wage bill, identity and linked stadium are read-only. No debt, sponsorship, contract or speculative financial data is manufactured.
- Boost preset raises only known fields below its declared targets; unknown and unchanged records are skipped. Native save output remains preview-only in production.

Linux typecheck and 12 focused Vitest cases passed, including existing writer regressions. Added browser regression for linked records, season budget, and undo/redo. Browser/Windows/real-save acceptance deferred, not claimed.
