# Matchday operations (MH-16, MH-17, MH-20)

Base: PR #130, remote commit `d58f6c5`. User-directed continuation without interim acceptance. All views use the source/context already open in Squad Planner; no native write, extra import, or external provider.

- **Plan C:** manual absence assumptions for 1–3 distinct starters; direct replacements preserve every unaffected slot, and reorganization preserves unaffected user pins. Both respect exclusions and use the canonical optimizer. Infeasible results remain incomplete; no substitute is invented. The existing scenario-comparison model supplies like-for-like changes. A/B configurations are unchanged. Temporary controls survive navigation within the same lineup, reset on source/club/plan/lineup change.
- **Leadership:** complete XI validation, observed Leadership then Teamwork ordering, distinct captain and vice proposals. Missing inputs remain unranked. No inferred morale, hierarchy, fitness, availability or behavior.
- **Opposition:** bounded, deferred club search in the same decoded save; project the selected opponent into Realism using the existing canonical projection, reuse the optimizer and lineup/coverage components. Selected formation is explicitly hypothetical; match tactics, match events and outcomes remain unknown.
- **DRY:** a shared complete-XI resolver now serves matchday and set pieces; one translation-bundle registration function replaces four duplicate registrars while preserving lazy loading and existing translations. No new package, global store, decoder or writer path.

Focused tests and a shared-save Playwright regression were added. Exact final aggregate verification remains separate; no browser execution or Windows Release certification claimed by this document.
