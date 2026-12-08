# P05 — Live object profiles, public game data and customizable season statistics

**Owner requirement, 2026-12-08.** Applies to the GPUI native live workflow in [ADR 43](../implementation/43-live-editor-architecture-adr.md), extends P01/P02/P04 and preserves all 27 modules. Requirements and field candidates below are not claims every field exists, is decoded, visible to the manager or editable in FM2013. First inventory the actual FM2013 UI by object, tab, game state, role/competition and variant; classify supported, inaccessible, unsupported, not applicable, or unverified. No modern edition fields copied into FM2013. No copied FMRTE or Football Manager screen layout/assets; original ManagerHub design.

## 1. Navigation and surface design

- Global **Load Game / Kết nối game**; persistent connected/disconnected/stale status, verified edition/build, manager/active career, in-game date and last refresh. Primary action never opens a save chooser. Source/coverage and currentness indications are accessible, not color-only.
- Explorer uses type-aware lists for Player, Staff, Club, Stadium (plus existing Team, Nation, Competition). UID/search/filter/sort, table virtualization and custom columns retained. Double-click/Enter opens the corresponding detail workspace from the selected row; Back returns to the same list, filters, scroll and focus. Breadcrumbs and typed links among player, contract club/loan club, squad, staff, competition, stadium. Browsing must not change managed club.
- Detail view has a compact identity header, relevant summary strip, short object-specific tabs, dense two-column key/value groups or tables, visible mode and source. Use available panel width (large resizable inspector or full-width detail view) rather than compress every field into the current narrow generic flat property list. Focus and scroll remain stable when switching tabs/objects. Hide editor-only affordances in Realism; display actual public game information independently of hidden ability data.
- Optional compact ability strip in Player/Staff Editor only where verified: Actual CA, PA, advisory RCA (player), remaining potential; role score distinct. Display useful public performance and availability prominently even without any CA/PA. Never conflate public international totals with club-season stats. No duplicate RCA workspace. Short clear labels and field units in EN/VI, Be Vietnam Pro, seven-tier attribute colors with numeric meaning, dark/light consistency, keyboard access, no decorative charts or enormous KPI cards.
- Tabs or subsections depend on object and supported capability, not one flat universal dump. Each expected but unverified relevant section has explicit data availability reason and coverage, no placeholder fake values, misleading zero, or enabled write action. Render observed rows in meaningful groups; labels use football language and units rather than raw serialized paths. Unsupported fields are never inferred from labels, empty lists, memory or offline writer offsets.

## 2. Player profile (MH-02/03/04/06/12/13/14/15/18/26)

| Tab | Required in-game information inventory (verify per FM2013 source) |
| --- | --- |
| Overview / Tổng quan | UID, full/common name, age/DOB as of game date, nationalities, club, team, parent/loan club, position/foot, height/weight, condition, morale, availability, value with currency, squad number, international caps/goals (label explicitly), season summary |
| Attributes / Thuộc tính | Technical, Mental, Physical, Goalkeeping groups; verified ratings and source scale; separate positions/foot table or pitch with accessible numeric values |
| Positions / Vị trí | All verified FM2013 positional familiarity values, natural/accomplished and foot information, role/duty analysis clearly derived; no modern-only duty claims |
| Season Stats / Thống kê mùa | Actual observed apps (starts/subs if supported), minutes, goals, assists, average rating, player of match, yellow/red cards; competition/season/team splits; GK clean sheets, conceded, saves and available native performance metrics when evidenced; match detail where observed |
| Contract / Hợp đồng | Employer and current team, parent/loan club, contract type/status, role/squad status if shown, wage amount/currency/frequency, dates signed/joined/start/expiry, estimated or observed value separately, release clauses, bonuses, appearance/goal/unused-sub bonuses, options/extension and loan fees/contribution/duration where present. Distinguish contract missing, zero value, not decoded and not applicable. Render distinct employment and loan records; avoid flattening or silently choosing first contract. |
| Availability / Thể trạng | Condition/fitness, match sharpness where actually supported, injury type/date/expected return, suspension/eligibility, morale/happiness and reasons where visible. Do not infer health or bans from injury-proneness. |
| Career / Sự nghiệp | Club/season and international history, appearances and goals, transfers/loans, achievements and milestones where evidenced; compare same season/competition/club identities |
| Traits & Relations / Đặc điểm | Preferred moves, preferences, personality display, relationship links, happiness details, languages and other FM2013 observed tabs. Keep hidden exact values separate. |
| Editor / Chỉnh sửa | Verified CA/PA, reputation, hidden attributes/personality, exact editable field catalogue, preview, presets/mass edit, applied/live readback. Explicit separate per-field read and write statuses. |

Public stats belong on Overview/Season tabs in **both modes**, respecting the actual manager's visibility. Editor is additional controls and protected fields, not a requirement to view season results. PlayerStaff retains typed player and staff facets sharing identity; never hide staff details or duplicate/mutate the wrong record.

## 3. Staff profile (MH-02/03/04/15/19/24/26)

| Tab | Required inventory (verify) |
| --- | --- |
| Overview | Identity, age, nationality, club/employer, staff job(s), preferred roles, qualifications/badges if evidenced, reputation visibility per mode |
| Coaching / Năng lực | Coaching attributes by group, scouting/JPA/JPP, tactical knowledge, people management, discipline, motivating, working with youngsters, physiotherapy and other edition-specific values; distinguish public/hidden staff CA/PA |
| Contract | Role/job, club, salary/currency/frequency, start/join/expiry, terms, clauses, bonuses, multi-job records/loans where applicable; no player-only squad number assumption |
| Career & record | Employment history, achievements, manager matches managed/W/D/L/win ratio when evidenced, trophies/awards, coaching career by club/season/competition; do not assign player goals/assists to staff; inactive roles and missing statistics clearly differentiated |
| Tactics & preferences | Preferred formation, style, tactical tendencies, training, personality/relationships where FM2013 actually exposes and evidence supports them |
| Editor | Verified staff-specific ability, reputation, attributes and contract fields; same draft/apply guards, no game write on unsupported job/layout |

## 4. Club profile (MH-02/03/11–14/19–23/25/26)

| Tab | Required inventory (verify) |
| --- | --- |
| Overview | Full/short name, UID, nation/city, founded year, status, league/division, ground, reputation where allowed, current manager, summary standing and form |
| Squad | Actual first/reserve/youth teams and players, loan in/out, linked staff, roster counts and hierarchy; preserve team versus club scope |
| Season Stats | League/competition/season standings, P/W/D/L/GF/GA/GD/points, fixtures/results, form/home-away splits, team goals/assists leaders from observed summaries, attendance metrics only when present |
| Transfers & contracts | Actual transfers/loans and windows, fee/currency, wage commitments, expiry view, clauses and obligations, player/staff contracts; distinct observed/derived scenario data |
| Finance | Balance, transfer/wage budgets, income/expenditure, debts, sponsorships, fees, currency/period/units where verified; derived sums require labelled coverage, unknown != zero, no invented budget |
| Facilities | Stadium link, training/youth facilities, junior coaching, youth recruitment and other edition fields, quality scales and actual values |
| History & relations | Honours, competition placements, past seasons, affiliations, rivalries, club details and relevant relations exposed by FM2013 |
| Editor | Only club-specific certified fields/operations; no player CA/PA tab, roster/financial transactions require distinct proof |

## 5. Stadium profile (MH-02/03/05/22/26)

| Tab | Required inventory (verify) |
| --- | --- |
| Overview | UID, name, city, nation, owner and tenants/clubs, opening/year built, location, name provenance |
| Capacity & facilities | Total/seated capacity, expansion capacity, pitch dimensions/surface and condition, roof/undersoil heating, facilities where game exposes; unit and distinctions explicit |
| Usage & attendance | Tenant teams, competitions, fixtures hosted, current/season attendance, average/max/occupancy only if period and source are verified; zero-capacity divides are not valid |
| History / relations | Ground changes, linked teams, construction/expansion and relevant records where supported |
| Editor | Certified stadium-specific fields, guard capacity/seating/expansion invariants; do not assign club finances or generic CA/PA |

Team/Nation/Competition retain their distinct explorer/detail types and verified relation navigation; no regressions from the four priority profiles.

## 6. Custom season statistics and user-visible customization

- **Customize / Tùy chỉnh chỉ số** on performance tab and optionally list columns. Default compact Player columns: Season, Club, Competition, Apps, Minutes, Goals, Assists, Avg Rating. Expand only supported observed metrics, with category groups (General, Attacking, Passing, Defending, Discipline, GK) and explicit availability/meaning. Staff/Club/Stadium use their own metric registry and scope; no player metrics on unrelated object. Default visible columns may include an unknown indicator when adapter does not yet cover a required metric; never display fabricated values.
- User can search field names; add/remove, reorder, reset to defaults, apply/cancel. Keyboard controls for reordering; labels, units, availability state and sample size visible. Store only stable column/metric IDs, order, filters, sort and versioned layout preference per object type/workspace; do not persist hidden live values as a preference. A settings change in one object must not corrupt another.
- Season selector defaults to current game season per competition/club, not computer year. Competition, club/team, home/away (if supported) and current/all seasons filters work on observed source rows, not synthetic estimates. Show exact scope and last refresh. Separate competition subtotals and defensible overall totals: no duplicate counting across team changes, overlapping competitions or aggregated all-competition rows; weighted averages only where valid numerator/denominator exist, otherwise unknown. International stats and club career cumulative totals are separate. Do not claim xG/event data, ratings or percentages unless verified native support or explicitly derived from adequate raw counts.
- Numeric 0 is valid only when observed; distinguish unavailable, not yet played, restricted, unsupported and stale. Sorting/filtering nulls is deterministic; never substitute a zero. If per90 exists, document denominator, minimum sample and no zero-minute division. Realism protection occurs before table, export, compare, chart, caching and AI contexts. Any custom layout requesting restricted metrics gets a safe unavailable/omitted result, not a bypass.
- Use paged/virtualized actual tables and lazy load expensive detail queries, compact custom dialog with live preview of selected supported columns and cancel semantics. Chart optional only for meaningful comparable observed samples and accessible table equivalent.

## 7. Interaction and data contract

A profile request is source/session revision + entity kind/UID + selected tab/scope; a statistics request adds season/competition/team and bounded page fields from canonical registry. Every value carries definition, units, source, observation/game date, coverage, verification/visibility, missingness where relevant. Same shared domain facts, not a second UI-owned DB. Raw pointers/bytes and undocumented field keys remain outside renderer. Typed relationship navigation validates same source and target kinds. Live editor control uses explicit proposed/current values, per-field capabilities, visible diff, context lock, apply receipt/readback, and game-persistence status. Never write public season statistics just because a value is visible.

Test with same-game object screenshots and an independent field checklist for multiple players (outfield, GK, youth, free agent, loan, PlayerStaff), staff (manager/coaching/scout), clubs (managed/unmanaged, multiple teams), stadiums (shared/owned). Inventory every actual FM2013 in-game tab and field with current edition/build, file/private evidence reference, semantic units and Realism visibility. Unknown/missing rows become explicit engineering/verification tasks, not claims of completeness. Verify VI/EN, dark/light, 100/125/150/200% DPI, keyboard and screen-reader focus, long names, empty/mixed coverage, stale/detached and errors, native performance. See [live acceptance](../implementation/44-live-editor-acceptance.md). No module acceptance until evidence and functional UI both pass.
