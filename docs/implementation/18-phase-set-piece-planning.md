# Set piece planning candidate

Squad Planner uses its active complete XI, without changing the squad plan or save. Six routine views cover attacking and defending corners, free kicks and throw-ins. Attacking roles differentiate taker, target/receiver and cover; defending roles use aerial marker, screen and outlet. This is a role assignment heuristic, not an on-pitch routine engine; defending templates intentionally share the same model until matchup data is available.

Score via the common visible attribute role engine, requiring all role weights to have known values. Select distinct outfield players by maximum filled roles, then maximum combined fit. Explicit selection reserves that player, reassigning other roles where possible; show missing assignments rather than inventing evidence. Choices are temporary and scoped to the current XI/routine. Report each assignment's attribute values and weights; no hidden ability, expected goals or native instruction writes.

Four focused unit tests exercise six routines, nonduplicate assignments, selection, missing evidence and invalid lineups. The shared-save E2E includes defensive routine selection. MH-10 remains in progress: no opponent-specific matchups, placement or native settings claimed.

## Native desktop migration

D3 ports the existing heuristic (not an FM match model) into the shared Rust domain, reads public attributes through the active revisioned session and consumes the existing validated XI. The nine specialist role definitions and six routine labels/orders are shared from one declarative catalogue; the browser implementation remains the transitional consumer and differential reference. See [D3 native set piece evidence](27-rust-desktop-d0-d1.md#d3--native-set-piece-planning-pr-137). No new source fields, opponent data or native writer capability.
