# Phase E2 — Staff Editor

Implementation candidate stacked on the reviewed E1 head `f8a7834ead6fa3414fc22326a1b235a558331dad`. Intermediate acceptance and merge are deferred by the user.

- Separate profile, ability/reputation, active contract, coaching, mental/specialist and coaching estimate tabs.
- All six numeric draft fields share domain ranges and availability across individual and mass edit. Preserve stored nonconcrete PA codes, unavailable contracts and missing attributes.
- Contract expiry is editable only when decoded. Profile, raw job code and identity are read-only.
- Nine existing coaching estimates react to the current draft; the formula remains a community estimate, not independently verified native FM2013 parity. The inventory in [FMRTE parity research](../research/fmrte/FMRTE-FEATURE-PARITY-MATRIX.md) observes the training-rating feature, not reference numeric results. Exact parity requires independent observed FM2013 category outputs.
- No new native save-writing permission or source-file access. Shared numeric controls support keyboard entry, commit on blur/Enter and cancellation.

Development: typecheck and six focused Vitest cases passed in Linux. New Player Editor-derived registry tests cover all known staff fields, unavailable values, isolated transactions, estimates and undo/redo; a desktop/mobile Playwright scenario is added. Full aggregate verification is deferred to the end of this implementation batch. No Windows Release or real-save UAT is claimed for E2.
