# Feature parity matrix

This matrix covers the 27 product modules on `origin/main` at the audited SHA. Each entry names the GPUI or Rust session code found during source review. Browser Playwright and Rust parity evidence apply to their own test surfaces. Module acceptance requires the installed Windows steps and a verified domain result from the same session.

| Module | Native source found | Remaining parity evidence |
| --- | --- | --- |
| MH-01 Save Manager / Reader | `ui.rs · inspection_library.rs` | Native picker, library, all lifecycle loops and cross-career isolation |
| MH-02 Database Explorer | `ui.rs · Workspace · SelectionSession` | Cross-entity links, exact game fields and independent keyboard run |
| MH-03 Advanced Editor | `draft_ui.rs · mass.rs · presets.rs` | Installed tests and certified Ctrl+S/Save As |
| MH-04 Historical observations | `historical_library.rs` | Verified historical lineage and migrated library |
| MH-05 Integrity / compatibility | `inspection_library.rs · recovery.rs · fm-save` | Independent build coverage, recovery test and exact build admission |
| MH-06 Player Intelligence | `development.rs · ability.rs` | Independent comparison and installed model workflow |
| MH-07 Tactical Lab | `squad/tactics.rs` | Installed drag/keyboard and baseline equivalence |
| MH-08 Tactical Advisor | `squad/tactics.rs` | Native UI and independent result |
| MH-09 Role Intelligence | `ui.rs · squad/tactics.rs` | Installed workflow and exact edition evidence |
| MH-10 Set Pieces | `squad/tactics.rs` | Independent routine check via native UI |
| MH-11 Squad Planner | `squad.rs · squad/rotation.rs` | Installed fixture runs and exact-output comparison |
| MH-12 Recruitment | `scout.rs · scout/library.rs` | Installed save UAT and joined finance consequence |
| MH-13 Transfer / Contracts | `club_planning.rs` | Native game comparison of wages/expiry/loans |
| MH-14 Youth | `club_planning.rs` | Verified development pathway and native UI |
| MH-15 Training | `matchday.rs · workbench.rs` | Availability/rotation journey and restart |
| MH-16 Opposition | `matchday/opposition.rs` | Installed selection and saved trial restore |
| MH-17 Matchday | `matchday.rs · squad/rotation.rs` | Installed contingencies and interaction tests |
| MH-18 Post-match review | `matchday/observations.rs` | Installed journey plus report equivalence |
| MH-19 Club DNA | `club_planning.rs` | Installed workflow and base policy coverage |
| MH-20 Leadership | `matchday.rs` | Native no-leak and captaincy persistence |
| MH-21 Boardroom | `club_planning.rs` | Installed workflow and exact totals |
| MH-22 Finance | `club_planning.rs` | Same-save FM source values and independent sums |
| MH-23 Dynasty | `club_planning.rs` | Native restart and leap/date/loan oracle |
| MH-24 Staff Advisor | `matchday.rs · staff_briefing.rs` | Installed report, modes and network observation |
| MH-25 What-if | `club_planning.rs · club_strategy.rs` | End-to-end tactical/transfer/finance interaction |
| MH-26 Dashboard / Reports | `reports.rs · matchday.rs` | Installed exports, complete catalogue report scope |
| MH-27 Settings | `appearance_backup.rs · artifact_archive.rs · workbench_archive.rs` | Installed migration, keyboard, storage and restart |

Read the [feature catalogue](../../product/01-full-feature-catalog.md), [acceptance ledger](../05-feature-acceptance-ledger.md) and [preservation contract](../26-rust-desktop-feature-preservation.md#6-phạm-vi-27-module-feature-preservation-matrix) for detailed scope. The [Windows report](WINDOWS-FULL-ACCEPTANCE-REPORT.md) records installed acceptance separately.

## FMRTE 13.3.3.62

The locally running FMRTE executable reports `13.3.3.62`. Its publisher lists the retail game executable `13.3.3.359652` and describes build-specific game support. The local UI exposed the editor shell and was at its unloaded screen. Earlier source and real-game observations remain tied to the cases in the [FMRTE13 inventory](../../research/fmrte/26-fmrte13-complete-parity-matrix.md). [Publisher release notes](https://www.fmrte.com/files/file/13-fmrte-13).

| Capability | ManagerHub assessment | Acceptance limit |
| --- | --- | --- |
| Player identity, names, nation, club and links | Partially supported | Local archive read and installed profile parity require separate evidence. Optional static language database affects names. |
| Player playing attributes, foot and positions | Preview only for edits | Existing draft field catalogue and transactions are present. Field-by-field independent write certification is open. |
| Hidden and personality fields, Actual CA/PA | Preview only for edits | Editor permission and field provenance apply. Realism must redact restricted data. |
| Staff coaching/scouting, reputation and CA/PA | Preview only for edits | Use exact supported mapped fields. Validate availability and Realism projections independently. |
| Club finances and facilities, stadium capacity fields | Preview only for edits | Canonical numeric controls exist for supported fields. Structural relations and arbitrary fields require evidence. |
| Mass Edit, scoped counts, exact staged diff, built-in presets, Undo/Redo/Discard | Partially supported | Existing Rust and GPUI surfaces require installed UAT for single and bulk scope, skipped/matched/changed counts and confirmation. |
| Arbitrary FMRTE custom XML preset import | Missing | Native presets use ManagerHub's canonical catalogue. |
| Auto-match CA | Missing as a production action | RCA remains advisory. Certified model, field and operation are prerequisites for an automatic write. |
| Freeze / clone live records, mini-editor overlay and runtime match intervention | Outside current offline-save architecture | These need distinct live-process capabilities and review. |
| Production writes to unsupported editions or unverified exact builds | Unsupported by exact build | Field coverage from another build or edition cannot confer write permission. |

No FMRTE editing capability has a new production certification in this audit. The [writer matrix](WRITER-CERTIFICATION-MATRIX.md) records earlier independent evidence and currently open gates.

### Field and workflow detail

| FMRTE13 family | Capability | Native ManagerHub classification | Evidence boundary |
| --- | --- | --- | --- |
| Global | Browse from one active dataset, switch sources | Partially supported | Observed GPUI A → B → A, exact source/roster change and explicit close. Full installed-cycle gate open. |
| Global | UID search and public player identity/club | Supported and verified for the observed read | One exact-match search returned one player. The same-sample FM2013 profile and roster matched. |
| Global | Mode and protected values | Partially supported | GPUI switched Realism → Editor → Realism on A and hid the protected controls again. No full export or cache acceptance. |
| Global | Semantic diff, Undo/Redo, confirmation and discard | Preview only | A single real-save draft and RCA update were exercised. Binary production writes remain gated. |
| Global | Mass Edit players, staff and clubs | Preview only | Exact Rust batch scope, preview and atomic history exist. Installed controls, limits, exclusions and out-of-scope tests pending. |
| Global | Built-in presets and export | Partially supported | Canonical built-in presets and reports exist. FMRTE XML import and independent preset parity are missing. |
| Player | Birth date and age | Partially supported | Same-save FM2013 birthday and displayed age match one Rust/GPUI record. No production birth-date edit. |
| Player | Actual ability and reputations | Preview only for edits | Editor separates saved CA/PA and advisory RCA. Additional independent field readback and D5 are open. |
| Player | Morale, market value, caps/goals, height and weight | Preview only for supported edits | Preserve field ranges and unit labels. Independent field-specific tests remain open. |
| Player | Weekly wage, expiry, squad number and loan | Partially supported | Known values are read, and mapped fields have drafts. Ordinary expiry matched. Youth expiry requires further decoder evidence. |
| Player | Preferred foot and positions | Preview only for edits | Dominant foot category and declared playing positions matched one read sample. Exact familiarity/ratings need further reference rows. |
| Player | Technical, mental, physical and goalkeeper | Preview only for edits | Five ordinary attributes matched one read sample. One technical attribute draft was applied and discarded. |
| Player | Hidden playing attributes and personality | Preview only for edits | Native source-gated draft scope is available only in Editor. Field-by-field certification remains open. |
| Player | Preferred moves, relationships, happiness details, clauses and bonuses | Missing for production editing | Structural field reads/writes cannot be inferred from fixed-width draft support. |
| Player | Heal runtime injuries, fitness and active bans | Outside current offline-save architecture | Persisted draft morale and injury-proneness fields are separate from live state. |
| Player | Freeze, clone and live swap | Outside current offline-save architecture | Requires independent live-process semantics and permissions. |
| Staff | Identity, club, role and human manager | Partially supported | Rust projects identities and linked data. Same-save independent staff entity validation is open. |
| Staff | Ability, reputation, contract and 18 attributes | Preview only for mapped edits | Staff support requires applicable mappings and visible mode. Installed exact scope and independent checks are open. |
| Staff | Tactical preferences | Missing | No verified production editor for these settings. |
| Club/team | Names, ownership, teams and roster | Partially supported | Source-specific links and managed-club views worked for A and B. Full installed relationship consistency is open. |
| Club | Balance, budgets, wage and facilities | Preview only for mapped edits | Current planning uses source units and optional values. Independent amounts and D5 are open. |
| Club | Affiliations, kits/colors, sponsors, debts and structural transfer data | Missing | No certified structural editor. |
| Stadium | Capacity, seating and expansion, static properties | Preview only for mapped capacity edits | Static identity and exact field semantics remain subject to independent readback. |
| Nation / competition | Identity, relationships and reputation | Partially supported | Bounded source-scoped query/paging worked in the Rust probe. Independent field and GPUI acceptance are open. |
| Game | Runtime fixture changes, match control and MiniFMRTE overlay | Outside current offline-save architecture | No equivalence claimed from tactical scenarios or match notes. |
| Other builds | Copy/writer operations | Unsupported by exact build | Separate field, adapter, game-run and operation-specific evidence required. |
