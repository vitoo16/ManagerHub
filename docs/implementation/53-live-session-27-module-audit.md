# Live Session Integration Audit — MH-01..MH-27

Source-verified status matrix of all 27 ManagerHub modules against the live FM2013
(`13.3.3f359652`) read-only architecture on branch `codex/live-editor-primary-object-profiles`.
Explorer visibility is **not** equated with full module integration. Native writes remain
disabled; offline and historical sources remain explicitly distinct.

| ID | Module | Current Rust/GPUI source | Live data available now | Missing live fields / blockers | Realism restrictions | Status |
| --- | --- | --- | --- | --- | --- | --- |
| MH-01 | Live Game Manager & Reader | `crates/fm-live`, `ui/live.rs` | Single-pass 7-family read-only capture, hardened `RootIncarnation` + 16 sentinel anchors, O(1) heartbeat, cancel/refresh/clear | Operator live `A → A` / `B → B` reload & mid-load transition verification | Public mode excludes all EditorPreview fields | **PARTIAL / BLOCKED (P0 reload)** |
| MH-02 | Object Database & Advanced Explorer | `ui/live.rs`, `ui/live/staff.rs`, `ui/live/graph.rs`, `ui/live_stats.rs` | Players (4,058), Staff (1,690), Linked Clubs, Teams (86,774), Stadiums (26,210), Nations (237), Comps (2,872), per-family `GraphDiagnostics`, custom stat column layouts | Public season stats (needs mid-season save), Staff coaching/CA/PA, Stadium capacity/facilities, Career B reference parity | Exact ratings/CA/PA/hidden/personality/bio/contracts gated to `EditorPreview` | **PARTIAL** |
| MH-03 | Advanced Live Editor | `crates/fm-live/src/transaction.rs` (synthetic test only), offline `draft_ui.rs` | Read-only `EditorPreview` values only | L5 certified field codec, live game-state proof, independent readback, undo/compensation | Live write disabled in both modes | **BLOCKED (L5)** |
| MH-04 | Development History | `ui/historical_library.rs`, `crates/save-session/src/historical_library.rs` | Offline/historical snapshot timeline | Multi-capture live snapshot persistence & chronology binding | No hidden leak in Realism | **NOT CONNECTED (offline only)** |
| MH-05 | Data Integrity & Compatibility | `crates/fm-live/src/lib.rs`, `platform.rs`, `roster.rs` | Exact SHA-256 + image size + RTTI vtables + `GraphDiagnostics` + `RootIncarnation` | Live reload-generation proof | Mode isolation enforced at decoder & UI | **PARTIAL** |
| MH-06 | Player Intelligence & eCA Engine | `crates/domain/src/rca.rs`, `roles.rs`, `ui/live/analysis.rs` | Live `EditorPreview` CA/PA, Remaining Potential, FM2013 Advisory RCA (`inspect_ability`), Top 3 Strengths/Weaknesses (GK vs Outfield), 7-tier attribute colors | Public/scouted eCA intervals, season performance percentiles | RCA & Strengths/Weaknesses gated to `EditorPreview`; Auto Match CA disabled | **PARTIAL (wired in Live EditorPreview)** |
| MH-07 | Tactical Lab | `ui/squad/tactics.rs`, `crates/domain/src/tactical.rs` | Offline/imported squad workbench | Live club-squad XI binding & live player role projection | Public attributes only for Realism | **NOT CONNECTED (offline/imported)** |
| MH-08 | AI Tactical Advisor | `crates/domain/src/tactical.rs`, `ui/squad/` | Offline/imported tactical diagnostics | Live squad roster + club DNA binding | No hidden attributes in Realism | **NOT CONNECTED (offline/imported)** |
| MH-09 | Tactical Role Intelligence | `crates/domain/src/roles.rs`, `development.rs`, `ui/live/analysis.rs` | Live Baseline Role Fit + Concrete `Position × Role × Duty` fit (distinguishing attribute-fit `/100` from familiarity `0–20`) | Multi-player live XI synergy & partnership diagnostics | Gated to `EditorPreview` until Realism visibility verified | **PARTIAL (single-player live)** |
| MH-10 | Set Piece Intelligence | `crates/domain/src/set_piece.rs`, `ui/squad/` | Offline/imported set-piece planner | Live squad subset + height/jumping/heading/corners/freekicks binding | Public mode hides exact ratings | **NOT CONNECTED (offline/imported)** |
| MH-11 | Squad Planner 2.0 | `ui/squad.rs`, `crates/domain/src/squad.rs` | Offline/imported squad planner | Live club/team membership verification (first team vs reserve/U18) | No hidden/PA in Realism | **NOT CONNECTED (offline/imported)** |
| MH-12 | Recruitment & Scouting Hub | `ui/scout.rs`, `ui/live/analysis.rs` | Live `EditorPreview` pinned side-by-side player comparison (CA/PA, Advisory RCA, attribute deltas), cleared on invalidation | Live shortlist persistence, wage/value/availability fields | Comparison gated to `EditorPreview`; no CA/PA/hidden in Realism | **PARTIAL (live comparison wired)** |
| MH-13 | Transfer & Contract Planner | `ui/club_planning.rs`, `crates/domain/src/club_planning.rs` | Live contract start/expiry dates (`EditorPreview`) | Verified wage, currency, contract type, clauses, loan fees | Contracts gated to `EditorPreview` | **BLOCKED (contract fields)** |
| MH-14 | Youth Development Centre | `ui/development.rs`, `ui/live/analysis.rs` | Live `EditorPreview` CA/PA, Remaining Potential, Advisory RCA, hypothetical development step projection (`development::evaluate`) | Live minutes/training load & youth cohort pipeline | PA/hidden withheld in Realism | **PARTIAL (live projection wired)** |
| MH-15 | Training & Performance Centre | `crates/domain/src/training.rs`, `ui/matchday.rs` | Offline/imported training review | Live condition, match sharpness, injury/availability | No hidden injury proneness in Realism | **NOT CONNECTED (missing live fields)** |
| MH-16 | Opposition Intelligence | `crates/domain/src/opposition.rs`, `ui/matchday.rs` | Offline/imported opposition trials | Live opponent club/team tactical & season stats | Observed public data only | **NOT CONNECTED (offline/imported)** |
| MH-17 | Matchday Manager | `ui/matchday.rs`, `crates/domain/src/matchday.rs` | Offline/imported matchday operations | Live squad fatigue, eligibility, leadership/captain | Public data only | **NOT CONNECTED (offline/imported)** |
| MH-18 | Post-Match Analysis | `crates/save-session/src/review_summary.rs` | Offline/manual match review | Live match/season statistics (needs mid-season save) | Public stats only | **BLOCKED (season/match stats)** |
| MH-19 | Club DNA & Philosophy | `crates/domain/src/club_strategy.rs`, `ui/club_planning.rs` | Offline/imported club strategy | Live club squad profile binding | Realism safe | **NOT CONNECTED (offline/imported)** |
| MH-20 | Dressing Room & Leadership | `crates/domain/src/matchday.rs` | Live `EditorPreview` personality & influence | Live morale, captaincy, squad hierarchy | Personality withheld in Realism | **NOT CONNECTED (missing morale)** |
| MH-21 | Boardroom & Club Strategy | `crates/domain/src/club_strategy.rs` | Offline/imported club planning | Live club expectations, finance, competition standings | Realism safe | **NOT CONNECTED (missing club finance)** |
| MH-22 | Football Finance | `crates/domain/src/club_planning.rs` | None live | Verified club balance, transfer/wage budgets, player wages | Currency/units provenance required | **BLOCKED (finance/wage fields)** |
| MH-23 | Dynasty & Succession | `crates/domain/src/club_strategy.rs` | Offline/imported succession plans | Multi-snapshot live club roster & verified contract expiry | No PA/hidden in Realism | **NOT CONNECTED (offline/imported)** |
| MH-24 | AI Sporting Director & Staff | Offline staff advisor (`crates/domain/`) | Live standalone Staff identity & club link | Staff coaching attributes, roles, live squad context | Never leak hidden fields in Realism | **NOT CONNECTED (staff coaching unread)** |
| MH-25 | What-if Scenario Simulator | `crates/domain/src/development.rs`, `ui/live/analysis.rs` | Live `EditorPreview` read-only what-if development tab (+1/+2/+3 step on priority role gaps via canonical `development::evaluate`) | Multi-player club/budget what-if scenarios | Realism/Editor mode separation; zero writes | **PARTIAL (single-player live wired)** |
| MH-26 | Management Dashboard & Reports | `ui/reports.rs`, `ui/live/analysis.rs` | Live source-bound Snapshot & Graph Coverage Dashboard (`LiveObject::Dashboard`: PID/build/date/mode, all 7 family diagnostics, `unique_persons`, relationship integrity) | Live season review & financial dashboard | Source & mode provenance required | **PARTIAL (live coverage dashboard wired)** |
| MH-27 | Integrations, Plugins & Personalization | `ui/appearance_backup.rs`, `ui/live_stats.rs`, `preferences.rs` | Live per-type stats column layouts persisted, VI/EN & Dark/Light preferences | Edition plugin registry beyond FM2013 `13.3.3f359652` | Local-first privacy preserved | **PARTIAL** |

## Preseason Data Blocker (Section C)

Local fixture inventory (`C:\Users\viett\ManagerHubWindowsAuditFiles` and
`C:\Users\viett\ManagerHub-QA-Local-029a9499`) contains only the two preseason `2012-07-17`
audit saves (`FM2013 audit A.fm`, `FM2013 lifecycle audit B.fm`, and their QA copies).
No mid-season or end-of-season FM2013 career exists in the local corpus. Public season
statistics (Goals, Assists, Appearances, Minutes, Ratings, Cards, Clean Sheets) remain
**BLOCKED** until a disposable mid-season/end-of-season FM2013 career and independent
reference are supplied.
