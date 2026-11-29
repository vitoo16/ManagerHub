# Phase F — Player Development V3

Audit: V1/V2 already provide role/duty selection, current/after fit, ranked priorities, manual growth, locks, A/B, saved scenarios, JSON import/export, source-bound rebase and advisory RCA. Preserve those implementations.

V3 completes a bounded, deterministic allocation of explicit hypothetical attribute increments (1–40). Recalculate remaining role-weighted gap after each point; exclude unknown, locked, non-role and already-at-reference fields; preview exact before/after and unused units, then explicitly apply only to the active hypothesis. This is not a CA budget, training prediction or save transaction.

A compact A/B CSV includes source identity, edition/build, mode, model, exact before/after assumptions, locks, coverage and limitations. Editor includes separately identified source/draft CA/PA and advisory RCA; Realism/export omit those fields entirely. Formula escaping is shared across existing CSV reports without changing prior behavior. UI uses existing tables and local download helpers. New strings load with the workbench, not startup.

Development: typecheck and 21 focused Vitest cases across development and existing report suites passed. Extended browser A/B regression for locked fields, allocation preview and report download. Aggregate Linux checks, Windows Release and browser UAT remain pending. No certified feasibility, automatic CA match, or native write capability is asserted.
