# Club planning — sporting department implementation

This candidate extends Squad Planner on the selected club of the same decoded save. No new import or save mutation. A CSV or an all-players selection cannot establish complete club finance context and therefore receives an explicit unavailable state.

- Contract runway: observed contract dates relative to the save's game date, known wage subtotal (not the wage bill), missingness, and expiry windows. The known native wage bill can be multiplied over explicit horizons (13–156 weeks). This is a flat-wage scenario, not projected cash.
- Transfer/renewal/loan/keep: require player membership and explicit fee/club wage assumptions; blank means unknown. Model one fee, club cash, marginal weekly wages, and purchase budget only when available. Do not assume board allocation, income, bonuses, registrations, loan terms, or expiry. Loaned-in players cannot be sold. Show changed XI on the selected formation using visible role-fit attributes; distinguish incomplete XI from valid score differences.
- Youth pipeline: observed age threshold, role eligibility and coverage, comparison with the current unconstrained XI, and direct navigation to Player Lab. No inferred development, minutes, hidden ability or future success.

MH-13/14/22/25 advance without declaring full acceptance. Unit cases cover known/unknown finance, contracts, invalid membership, youth, and immutable roster changes; browser regression registered for shared-save navigation. Exact native data coverage and Windows/UAT remain separate release gates.
