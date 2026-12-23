# Windows desktop UAT — 2026-12-12 (ICT)

**Release decision: NO-GO.** Draft [PR #194](https://github.com/vitoo16/ManagerHub/pull/194). This is partial interactive acceptance of the Windows desktop build. L2, L3, L4, L5, L6 and L7 retain their independent release requirements.

| Provenance | Value |
| --- | --- |
| Synced starting commit | `357af2b7ebfabe27dbc6d0eff1e83458460e52c4` |
| Rebuilt and interactively verified code commit | `b1d5b5a408d7c57a78765911c04c408f155480a2` |
| Clean release-tooling regression commit | `278cc4854d22033c6f85c56b2a1edf359379b78f` |
| Release-tooling follow-up installer SHA-256 | `8ee158db8282be4663f3ec08a56d0e06c49592fdf071b70cc5c6076c724425d6`. Same GPUI payload SHA-256 as the first installed build. |
| Live search and pay-copy candidate | `3c6a1005597de9b49abd9c5064e4750e7b69858a` |
| Direct search and contract copy retest executable SHA-256 | `82ef543c3eb6a8ac163c7e88356ae6e3bc3897d75d484d9afdb938d928a9ae23` |
| Live search and pay-copy package payload SHA-256 | `ed9ee936d6dd6e20bb9e955567db6689faa3eff448847b3176779c65e8298dba` |
| Live search and pay-copy installer SHA-256 | `a52845b01e42b489b0a4cfcbd49bf2d39afb2a917037c512e53dedd11a3a1fcb` |
| Clean source of final installed candidate | `f131996749121c54635e1dd03d0938b095f60500` |
| Final installed executable SHA-256 | `d84077364e741b78d655ab017dd085105bec51e96242531d784f5935e9018266` |
| Final installer SHA-256 | `59ebba31b625dde3203dc4e2e23c4a2a666f4946ff3aa4f454e026081ceeae59` |
| Starting release SHA-256 | `a97cd683043812ff3917fb5ef840e49e319f1bfb349396df36fee615d339d871` |
| Rebuilt release SHA-256 | `c8c2f3372aa0f1d0ad936741fc24f087f50d0526c099f14cac5900022f910792` |
| Staged NSIS payload SHA-256 | `25ff26bd2a532e1b3e88f32555a7efd420544e0abf4bc77e15941b07243b04b5` |
| Staged installer SHA-256 | `2559fc44c9abb60f9ea143c61bb82a18c5f720a5f85371c1003bed487b986480` |
| Reference | `fm.exe` 13.3.3f359652, SHA-256 `df45cde67cb7361867e7afc9808dacab8bf53bd972f48145f6f881ff55d08871`, and FMRTE 13.3.3 build 62 |
| Career copies | A, 2012-11-14. B, 2012-07-17. Both loaded from a same-byte copy in the FM game chooser. Original SHA-256 hashes matched on recheck. |
| Tools | Codex Windows Computer Use with UI Automation for GPUI and screenshot-relative input for FM2013. PowerShell for process identity, save hashing and sampling. Node 24 and a local Windows SDK for build/test recovery. |
| Private evidence | `%USERPROFILE%\.codex\managerhub-uat\2026-12-12` on the test machine. The table names the screenshot and log stems. |

The [QA driver](../../scripts/qa/README.md) uses the existing Codex Windows runtime. Microsoft WinApp's UIA commands and pywinauto's UIA/Win32 backends are alternatives for native controls, but the game surface required visual input even when the Win32 frame was available. PyAutoGUI would add another screenshot/mouse stack without supplying the GPUI selectors. PowerShell was used for executable-bound telemetry and existing packaging gates. GPUI unit tests cover in-process state and are counted as regression evidence. [Microsoft WinApp UI Automation](https://learn.microsoft.com/en-us/windows/apps/dev-tools/winapp-cli/ui-automation) · [pywinauto](https://pywinauto.readthedocs.io/en/latest/) · [PyAutoGUI](https://pyautogui.readthedocs.io/en/latest/).

## Interactive cases

Each row is one acceptance case. PASS confirms the scope described in that row. Full original brief coverage remains open. Automation interruptions are recorded separately from product defects.

**52 cases** · 38 PASS · 4 FAIL (two fixed behaviors retested in U06 and U52) · 1 BLOCKED · 8 NOT TESTED · 1 N/A.

| Case | Result | Observable result and evidence stem |
| --- | --- | --- |
| U01 ManagerHub smoke | PASS | Detected, foregrounded, switched Dark→Light through UIA and restored. `mgr-light`, `mgr-restored-dark` |
| U02 FM2013 smoke | PASS | Detected, foregrounded, opened the game chooser via screenshot-relative input and closed it. `fm-main-menu`, `fm-load-dialog`, `fm-restored-menu` |
| U03 Career A public admission | PASS | Build and date agreed with FM2013. Public showed 4,042 Player and 22 PlayerStaff, 2,008 staff including dual records, 86,778 teams, 26,210 stadiums, 237 nations and 2,872 competitions. Coverage is the observed population. `a-public-roster`, `fm-career-a` |
| U04 Editor Preview admission and display | PASS | Same build/date/population with provisional CA/PA and contract access. `a-buffon-overview`, `fix-a-editor` |
| U05 Live toolbar before fix | FAIL | Seen while a verified roster was visible. Toolbar showed “No active career” and “No active mode”. `a-public-roster` |
| U06 Live toolbar after fix | PASS | Live observation and mode display in Public, Editor Preview and Vietnamese. Detached and stale sessions had no active mode. `fix-a-public`, `fix-a-editor`, `fix-a-public-vi`, `lifecycle-aa-managerhub-foreground` |
| U07 Exact UID and name search | PASS | UID `11133` selected one player. `Rooney` matched three distinct UIDs and opened the intended player. `a-uid-focused`, `a-rooney-overview` |
| U08 Player profile tabs | PASS | Opened all eight. Overview displayed identity, ability, potential, advisory RCA, physical data and reputation. Position readout showed GK familiarity 20/20. `a-buffon-*` |
| U09 Full attribute/hidden/personality values and seven color tiers | NOT TESTED | Opened Attributes and Positions. Full scrolling inventory and seven-tier comparison were not completed. |
| U10 Role Fit | PASS | Buffon showed concrete GK Role × Duty and baseline scores, with positional familiarity separate. `a-buffon-role` |
| U11 Comparison and self-comparison | PASS | Pinned Buffon, saw same-player guard, opened Rooney and verified CA/PA/RCA and attribute deltas. `a-buffon-pinned-self`, `a-buffon-rooney-comparison` |
| U12 Comparison clear and reload cleanup | PASS | Explicit clear removed the pin. Reopening Rooney after B→A showed no retained B baseline. Pinning across a mode switch remains open. `a-comparison-explicit-clear`, `ba-comparison-cleared` |
| U13 Development with GK and outfield, allocate/reset | PASS | Opened both player profiles, selected a budget, allocated and reset Rooney's targets. Allocation moved Role Fit 76→80 and advisory RCA 177→183, with an advisory RCA over PA warning and 5/20 early stop. `a-buffon-development`, `a-rooney-development`, `a-simulator-*` |
| U14 Development individual controls | NOT TESTED | Position, role, duty, retraining, lock/unlock, manual targets and benchmark selection need dedicated assertions. |
| U15 Writer and Auto Match CA boundary | PASS | Dashboard displayed “Disabled (L5 blocked)” and simulator displayed disabled Auto Match CA and native writes. `fix-a-dashboard`, `a-rooney-development` |
| U16 Club navigation and relationship categories | PASS | Player→Manchester United and PlayerStaff→Barnet. Barnet showed five direct links and one first-contract link with bounded roster wording. `a-man-united-overview`, `lifecycle-ab-club-before` |
| U17 Best XI and incomplete coverage | PASS | United showed 11/11 in both formations. Barnet showed incomplete coverage and empty defensive slots. No completeness or eligibility claims about the actual club roster. `a-man-united-433`, `a-man-united-4231`, `a-barnet-incomplete-xi` |
| U18 Live set pieces and mode isolation | PASS | Watford showed no squad or set-piece projections in Public. Editor Preview showed the eligible outfield specialists for the observed XI, including named corner taker, cover, screen and outlet. `final-live-watford-squad`, `final-live-watford-set-pieces` |
| U19 Club season leaders and contract/finance scope | PASS | United's linked leaders warned about cross-club totals. The wage panel scoped its sum to unambiguous current contracts, showed 22 invalid contracts and left club financial amounts unavailable. `a-man-united-season`, `a-man-united-expiry`, `a-man-united-finance` |
| U20 Club expiry/wage/loan edge-case variants | NOT TESTED | Present/invalid states observed. Expired, future, ambiguous, missing and zero-wage cases need representative fixtures. |
| U21 PlayerStaff and standalone Staff | PASS | Public suppressed exact data, dual Staff facet opened, standalone Staff displayed unavailable coaching fields. `fix-a-public-player`, `fix-a-playerstaff-facet`, `fix-a-standalone-staff`, `fix-a-staff-coaching` |
| U22 Stadium, Team, Nation and Competition profiles | PASS | Opened all four. Checked Team next page, Stadium missing capacity, Nation competition count and Competition nation link. `fix-a-stadium-profile`, `fix-a-team-*`, `fix-a-nation-profile`, `fix-a-competition-profile` |
| U23 Full object search, pagination and relationship cross-navigation matrix | NOT TESTED | Profile and Team pagination samples exercised. Other per-type combinations remain open. |
| U24 A→A with PlayerStaff profile open | PASS | FM restarted the same copy on 2012-11-14. ManagerHub reported save marker changed, removed roster/profile and reacquired A. One sample. `lifecycle-aa-*`, foreground ManagerHub capture |
| U25 A→B with Club profile open | PASS | Reloaded via FM menu. Barnet and the previous roster were removed, then B showed 5,087 observed players and agreed with FM on 2012-07-17. `lifecycle-ab-*`, `lifecycle-b-game` |
| U26 B→B and B→A | PASS | Same-career B reload removed the active simulator and its edited targets. B→A removed the old roster and pin, then the A date and values returned. One trial each. `bb-mh-after`, `bb-rooney-simulator-reset`, `ba-mh-after`, `ba-comparison-cleared` |
| U27 Rapid between-heartbeat transitions and repeated reloads | NOT TESTED | Needs timed repeated trials and before/after assertions. |
| U28 Reload during acquisition or refresh | NOT TESTED | Requires verified overlap. |
| U29 Cancel acquisition and cancel refresh | PASS | Both clicks occurred while Cancel was available and left no roster with a visible cancellation notification. `b-acquisition-cancelled`, `b-refresh-cancelled` |
| U30 Refresh | PASS | Three repeat Career B UI trials restored the Editor Preview roster. `actions.jsonl` |
| U31 Explicit Clear and reconnect | PASS | After two concurrent-input interruptions, Clear removed the roster and refresh action. A new Editor Preview acquisition succeeded. `actions.jsonl` |
| U32 Quit to Start Screen and exit FM2013 | PASS | The roster cleared after the heartbeat on return to the start screen. After process exit, Load Game reported that no `fm.exe` was running. `a-fm-start-screen`, `a-mh-start-screen-settled`, `a-mh-no-fm-process` |
| U33 English, Vietnamese, Light and Dark | PASS | Both themes and both languages were observed. Dark and EN restored after the toggles. `mgr-light`, `mgr-restored-dark`, `fix-a-public-vi`, `fix-a-public-en-restored` |
| U34 DPI/resizing/focus/modal exhaustive matrix | NOT TESTED | Exercised 1,442 × 892 and 1,920 × 1,032 window samples and normal UIA/field focus. DPI, modal and full resize traversal remain open. |
| U35 Season layout customization and persistence | PASS | Canceled an edit, then moved Club/team before Season and saved. Restarted, attached to A and saw the saved order on a different PlayerStaff record. Reset and saved the default order. `installed-layout-saved`, `installed-layout-persisted` |
| U36 Independent Rooney public starts, goals, assists and related counts | PASS | Same player, date, scope and displayed values as shown below. `a-rooney-stats`, `fm-a-wayne-open`, `fm-a-wayne-view-stats` |
| U37 Independent Rooney FMRTE CA/PA, identity, reputation and contract dates | PASS | Same UID and terms below. Opened FMRTE through Current Screen on the same game. `fmrte-a-rooney-reference`, `fmrte-a-rooney-contract` |
| U38 Full multi-player and same-currency independent certification | NOT TESTED | Rooney, Buffon and Amos were sampled in A, with Career B youth and loan samples below. Same-currency wages, transferred players and remaining fields/scopes require more matched UI evidence. |
| U39 Career A strict bulk parity | BLOCKED | Comparison rejected its `GameDate` provenance. 12,087/12,087 export files reported a mismatch. No field mismatch from this run is counted as a product failure. `native-opt-in-a-sdk.log` |
| U40 Career B strict bulk parity | PASS | 5,087 UIDs and 122,088/122,088 cells matched across 24 fields. No missing, extra or date mismatches. `native-opt-in-b-sdk.log` |
| U41 GPUI resource samples | PASS | Captured bounded PID/executable samples, including an 84.75 s installed attached-idle trace and the five installed no-game launches. Uninterrupted endurance beyond the configured expiry and cold-cache startup remain open. |
| U42 Exercising a pending authorized live write | N/A | L5 unavailable. Excluded by the read-only task. |
| U43 FM2013 same-day progression and Save Game | PASS | Continue moved A from 00:00 to 06:00. FM's Save Game changed the disposable copy's file hash. The originals passed SHA-256 recheck. `a-qa-continue`, `a-qa-save-complete` |
| U44 Calendar-day rollover | FAIL | FM advanced the disposable A copy from 14 November 21:45 to 15 November 00:00. ManagerHub retained the previous day's date, including after a manual Refresh. By 16 November 10:15 the heartbeat cleared the old roster on a marker change and reacquisition still showed 14 November. After FM's Save Game, fresh acquisition showed 16 November. `rollover-mh-manual-refresh-settled`, `rollover-fm-post-midnight`, `rollover-mh-after-second-day`, `rollover-mh-reacquired`, `final-installed-after-fm-save` |
| U45 Installed no-save startup and resource smoke | PASS | Five launches from each verified installed payload. The final package reached startup p95 of 603.94 ms, max mean private RAM of 72.99 MiB and sampled peak of 74.81 MiB. `gpui-installed-smoke.log`, `gpui-installed-copy-fix-smoke.log`, `gpui-installed-offline-expiry-fix-smoke.log` |
| U46 FM restart and installed live reconnect | PASS | FM exited, relaunched under PID 28492 and loaded the saved copy showing 06:00. The installed candidate attached to that process and displayed A's date and observed roster. `fm-restarted-career-a`, `installed-restart-public` |
| U47 Zero-appearance profile | PASS | Amos, UID `28000902`, showed zero appearances in FM2013's competitive club overview. ManagerHub omitted the unplayed competitive scopes and showed a distinct Friendlies row. `fm-amos-profile`, `installed-amos-stats` |
| U48 Installed offline B workflows | PASS | Verified Watford and the 2012-07-17 source date, recalculated training gaps and succession, loaded the intended XI, switched Tactical Lab phases and saw the set-piece specialist rows. Saved a historical inspection and verified it after closing the source. `installed-offline-training-result`, `installed-offline-postmatch-loaded`, `installed-offline-tactical-out-of-possession`, `installed-offline-set-pieces`, `installed-offline-succession-calculated`, `installed-offline-library-persisted` |
| U49 Offline contract runway date handling | FAIL | The Watford youth pipeline and runway showed `1900-01-02` for current source records and counted 20 as expired. FM2013 showed a youth contract expiring in 2014 for Jakubiak and 2013 for Bevans. `installed-offline-club-planning`, `installed-offline-youth-verified`, `offline-date-reference-jakubiak-profile`, `offline-date-reference-bevans-profile` |
| U50 Live language and pay-copy retest | PASS | The rebuilt release showed Staff/Player labels in English and Vietnamese. Rooney's Editor Preview showed a provisional £180,000 weekly value and a separate unavailable verified-terms row. The installed `3c6a100` payload attached in Public and retested VI→EN for the Player field. `copy-fix-staff-en`, `copy-fix-staff-vi`, `copy-fix-rooney-contract`, `final-installed-player-vi`, `final-installed-player-en` |
| U51 Legacy Tauri no-save smoke | FAIL | Both isolated runs exposed the startup control and passed peak private memory and idle CPU. Stable private memory was 308.0 MiB and 299.4 MiB against the 200 MiB limit, across two six-process WebView2 trees. `release-pipeline-278-final.log`, `tauri-isolated-budget-retest.log` |
| U52 Impossible offline expiry rejected | PASS | The final installed payload moved 20 Watford rows from expired to missing expiry and kept the 32 within one year. The Youth Pipeline and Jakubiak's dossier showed unknown expiry, with his £55 wage preserved. A valid Chalobah loan expiry was retained. Actual youth expiry decoding remains open. `expiry-fix-watford-runway`, `expiry-fix-watford-youth`, `expiry-fix-jakubiak-contract`, `expiry-fix-chalobah-offline-contract` |

## Independent field results

Wayne Rooney, UID `5108390`, Career A on `2012-11-14`. The FM2013 competitive table identifies English Premier Division and European Champions Cup. ManagerHub groups the same values under League and Continental.

| Field | Competitive / League / Continental | Result |
| --- | --- | --- |
| Starts and substitute appearances | 11 (0) / 8 (0) / 3 (0). ManagerHub omits the zero-in-parentheses display. | PASS for starts. Zero substitutes observed in FM; ManagerHub does not render the zero separately. |
| Goals | 11 / 8 / 3 | PASS |
| Assists | 1 / 1 / 0 | PASS |
| Minutes | Competitive 958. Scope-level minutes not captured in FM2013. | PASS / UNAVAILABLE / UNAVAILABLE |
| Displayed average rating | 7.67 / 7.65 / 7.73 | PASS. Rounding rule outside these samples unavailable. |
| Yellow cards | 3 / 2 / 1 | PASS |
| Red cards | 1 / 1 / 0 | PASS |
| Player of the Match | 3 / 2 / 1 | PASS |
| Domestic cup, friendlies | No comparable same-scope row was captured. | UNAVAILABLE |
| Penalties | FM2013 competitive 0/0. ManagerHub summary did not show the scored/taken split. | UNAVAILABLE |
| Clean sheets and goals conceded | See the matched Buffon goalkeeper sample below. | UNAVAILABLE for Rooney |
| International season | FM2013 overview and ManagerHub both show 5 appearances, 2 goals, 1 YC, 1 RC and 7.54. | PASS for those fields |
| CA/PA and reputation | FMRTE and ManagerHub both show 179/182, current 8877, home 8877, world 8714. | PASS |
| Identity and vitals | UID 5108390, date of birth 1985-10-24, 178 cm, 77 kg. | PASS |
| Club, start, expiry | Manchester United, 2010-10-22, 2015-06-30 in FMRTE and ManagerHub. | PASS |
| Payment period | Weekly in FM2013, FMRTE and ManagerHub. | PASS |
| Wage amount and currency | ManagerHub £180,000/wk, FM2013 $300K/wk, FMRTE €207,000/wk at observed display settings. | UNAVAILABLE for same-currency certification |
| Contract type and parent/loan | FMRTE Full Time Contract, no transfer/loan status. ManagerHub leaves type and parent/loan unavailable. | UNAVAILABLE |

Gianluigi Buffon, UID `11133`, Career A on `2012-11-14`. FM2013's Continental competition row and ManagerHub's Continental summary both show 4 starts, 2 clean sheets, 2 goals conceded, 0 goals, 0 assists, 0 cards, 0 Player of the Match and 6.97 displayed average rating. FM2013 displayed 0 substitutes in that row, whereas ManagerHub does not render the trailing zero. In the profile overview, competitive/league/international appearances (13/9/5), goals conceded (10/8/6) and average ratings (7.19/7.29/6.88) matched. The detailed FM2013 “Overall” table for this unmanaged player only includes two displayed competitions and was excluded from the broader competitive club comparison. `fm-buffon-profile`, `fm-buffon-stats`, `a-buffon-stats`.

Ben Amos, UID `28000902`, Career A on `2012-11-14`. FM2013 listed him in Manchester United Reserves, contracted to Manchester United and available for loan. The competitive, league and international overview showed zero appearances and no rating. ManagerHub displayed only a Friendlies row with 6 starts, 1 substitute appearance and 523 minutes. The comparison covers the omitted unplayed scopes. Independent friendly parity remains open. `fm-amos-profile`, `installed-amos-profile`, `installed-amos-stats`.

Career B on `2012-07-17`. FM2013 showed Watford youth contract expiry on `2014-06-30` for Alex Jakubiak (`29105425`) and `2013-06-30` for Matt Bevans (`28059856`). The baseline offline reader surfaced `1900-01-02` for both. The final build rejects an expiry earlier than a known birth date and reports those dates as unavailable. Nathaniel Chalobah (`28058513`) matched at Watford on loan from Chelsea, with FM2013 showing a January 2013 loan expiry and ManagerHub retaining `2013-01-02`. Day-level loan expiry and parent-contract amount require separate comparison. `offline-date-reference-chalobah-loan`, `expiry-fix-chalobah-offline-contract`.

## Module acceptance

The normative capability limits remain in the [27-module audit](53-live-session-27-module-audit.md). This matrix records the actual entry points tried and applies the acceptance result to the observed slice of the module.

| ID | Entry point and evidence | UAT status |
| --- | --- | --- |
| MH-01 | Load Game, Refresh, native admission, cancel and sampled reloads | Partial |
| MH-02 | Live Explorer and all eight object types, public stats sample | Partial |
| MH-03 | Editor Preview and Dashboard read-only state | Blocked by L5 |
| MH-04 | Save Library retained the B inspection after closing the source | Offline only, partial |
| MH-05 | Exact build, both dates, reference provenance rejection, graph diagnostics | Partial |
| MH-06 | Player Overview, Attributes, CA/PA and RCA | Partial |
| MH-07 | Club → Squad & Set Pieces formations and coverage | Partial |
| MH-08 | Offline Tactical Lab phase switching on Watford's source | Offline only, partial |
| MH-09 | Player → Role Fit, GK baseline and concrete duties | Partial |
| MH-10 | Watford set-piece specialists in live Editor Preview and offline Squad Planner. The live estimates were withheld in Public. | Partial |
| MH-11 | Club → Squad & Set Pieces, complete and incomplete linked XI. Offline Squad Planner showed both complete Watford plans. | Partial |
| MH-12 | Player → Compare and search | Partial |
| MH-13 | Player → Contract and Club → Transfers & contracts | Partial |
| MH-14 | Player → Development and offline Watford Youth Pipeline showed 38 named prospects | Partial |
| MH-15 | Offline Matchday training review calculated role gaps | Offline only, partial |
| MH-16 | Offline Matchday opposition review opened and described B's source rules. Opponent calculation remains open. | Offline only, navigation sampled |
| MH-17 | Offline Matchday showed Plan C starters and loaded the intended XI into post-match review | Offline only, partial |
| MH-18 | Player → Season Stats and Club → Season Stats | Partial, aggregate only |
| MH-19 | Offline Club Planning contract runway, youth and dossier rejected impossible expiry dates. Actual youth term decoding remains open. | Offline only, partial |
| MH-20 | Offline Matchday leadership ranked Watford's XI and exposed captain/vice selections. Profile personality remains open. | Offline only verified, partial |
| MH-21 | Offline Club Planning strategy calculated a three-year Watford scenario | Offline only, partial |
| MH-22 | Club → Finance scoped provisional wages. Offline contract finance displayed Watford totals. | Partial |
| MH-23 | Offline succession calculated the 2015-07-17 horizon with 63 roster entries and 3 retained. Broader inputs and retention parity remain open. | Offline only, partial |
| MH-24 | Staff profile and coaching unavailability, plus offline Staff Briefing entry point | Partial |
| MH-25 | Player → Development allocation and reset | Partial |
| MH-26 | Live Explorer → Dashboard | Partial |
| MH-27 | Toolbar VI/EN and Dark/Light, saved Season Stats column order across restart and profiles | Partial |

## UI findings and regression status

- Fixed the contradictory live toolbar labels and verified the rebuilt release in Public and Editor Preview plus the Vietnamese Public state. The live status clears on invalidation. The release binary stayed read-only.
- The live search fields now follow the active locale. The pay panel identifies the provisional native amount and the availability of verified terms separately. English/Vietnamese Staff and Player labels and Rooney's contract passed the release retest. The season-layout preview still clips the last default header at 1,442 pixels. All headers were visible at 1,920 pixels. Live date freshness (U44) and exact offline youth expiration remain open.
- `cargo fmt --all -- --check`, strict Clippy, `cargo test --workspace --locked` with Node 24 and the Windows SDK, `npm run lint`, `npm run format:check`, `npm run check` and `git diff --check` passed in the stated runs. The baseline Rust tally was 274 passed, 0 failed, 6 ignored, including 31/31 GPUI tests. The baseline local Release run passed 340 Playwright cases and the Windows native protocol stage. Its first strict Clippy attempt lacked Windows SDK headers/libraries. Later SDK-backed strict Clippy passed.
- `cargo build --release --locked -p managerhub-desktop-native` produced the fixed executable above. The initial Rust workspace rerun failed 17 fixture-generating tests under Node 26. Running with the repository's Node 24 recovered those tests. Keep test results as separate receipts for the specific builds and commands.
- The second local Release run passed Playwright and strict Rust checks, then Tauri 2.13 rejected `CI=1` while parsing its Boolean flag. The launcher now supplies `CI=true`, covered by the clean-source fixture. The direct Tauri retry built both installers. The two Tauri dependency entries now use the manifest shape the CLI writes, with identical pinned versions and features. The native smoke script now checks for the active bilingual Load Game control.
- The clean release-tooling rerun passed all 340 Playwright cases, native Windows protocol, Rust fmt, strict workspace Clippy, the Rust workspace suite and both legacy Windows installers. The pipeline then stopped at U51. An earlier interrupted run had one mobile preference startup timeout that passed on retry. All 65 cases in a five-repeat isolated mobile preference run passed. The separate GPUI portable smoke passed 5 launches from the same staged payload hash as the installed test, at 554.78 ms startup p95 and 75.24 MiB sampled peak private memory. The live search/copy follow-up passed strict package Clippy and 31/31 GPUI tests.
- The NSIS installer compiler was provisioned from the portable 3.12 archive after automatic approval review rejected silent installation of the compiler. The resulting GPUI test installer was built from the clean `b1d5b5a` tree and the installed executable matched its exact manifest. [NSIS 3.12 files](https://sourceforge.net/projects/nsis/files/NSIS%203/3.12/).
- The final `f131996` installer updated the QA-owned installation. Installed executable, manifest and installer hashes matched the clean-source receipt. `gpui-installed-offline-expiry-fix-smoke.log` records five launches and clean process-tree exits. The historical inspection created during U48 remains in the local Library.
- Final candidate checks passed `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings` and `cargo test --workspace --locked`. The final Rust tally was 275 passed, 0 failed and 6 ignored, including 31/31 GPUI tests and the new offline expiry regression. `offline-expiry-workspace-clippy.log`, `offline-expiry-workspace-test.log`.
- The QA driver now spaces long polling deadlines to fit the desktop transport request cap. A deliberate eight-second missing-control assertion returned the expected timeout and retained a screenshot. `actions.jsonl`, `driver-deadline-self-test-failure`.

## Performance samples

These values were collected from the GPUI release process. Target memory scanned is a different measurement. Median/p95 use nearest-rank sample indices.

| Workload / metric | n | Median | p95 | Max |
| --- | ---: | ---: | ---: | ---: |
| Warm launch request → readable toolbar, with FM running | 1 | 2,298 ms | 2,298 ms | 2,298 ms |
| Installed no-game process start → enabled Load Game | 5 | 278.93 ms | 499.98 ms | 499.98 ms |
| Installed no-game mean private RAM per launch | 5 | 73.06 MiB | 73.37 MiB | 73.37 MiB |
| Installed no-game peak private RAM per launch | 5 | 74.58 MiB | 74.94 MiB | 74.94 MiB |
| Installed no-game peak working set per launch | 5 | 64.08 MiB | 64.27 MiB | 64.27 MiB |
| Installed no-game machine-normalized idle CPU per launch | 5 | 0.000% | 0.000% | 0.000% |
| Final installed no-save process start → enabled Load Game | 5 | 292.14 ms | 603.94 ms | 603.94 ms |
| Final installed no-save mean private RAM per launch | 5 | 72.72 MiB | 72.99 MiB | 72.99 MiB |
| Final installed no-save peak private RAM per launch | 5 | 74.49 MiB | 74.81 MiB | 74.81 MiB |
| Final installed no-save peak working set per launch | 5 | 87.39 MiB | 91.07 MiB | 91.07 MiB |
| Final installed no-save machine-normalized idle CPU per launch | 5 | 0.000% | 0.000% | 0.000% |
| B Editor Preview refresh → ready UIA roster, 1 s polling resolution | 3 | 2,216 ms | 2,222 ms | 2,222 ms |
| Editor Preview reacquisition after Clear or reload, 1 s polling resolution | 3 | 2,220 ms | 2,223 ms | 2,223 ms |
| Clear → roster and selected refresh control absent | 1 | 230 ms | 230 ms | 230 ms |
| Installed Career A public Load Game → ready UIA roster, 1 s polling resolution | 1 | 2,188 ms | 2,188 ms | 2,188 ms |
| Installed Career A exact UID search → UIA result | 1 | 91.52 ms | 91.52 ms | 91.52 ms |
| Installed attached-idle private RAM, 84.75 s after initial settling | 321 | 80.76 MiB | 80.80 MiB | 81.47 MiB |
| Installed attached-idle working set, same trace | 321 | 78.80 MiB | 78.84 MiB | 79.45 MiB |
| Window process private RAM, starting build mixed A activity/expiry over 179.8 s | 681 | 79.0 MiB | 84.9 MiB | 92.8 MiB |
| Same sample, process working set | 681 | 78.9 MiB | 85.0 MiB | 92.7 MiB |
| Window process private RAM, rebuilt B interactions over 109.2 s captured | 961 | 79.3 MiB | 86.4 MiB | 95.1 MiB |
| Same sample, process working set | 961 | 75.5 MiB | 82.5 MiB | 91.0 MiB |

Mean process CPU was 4.20% of a single logical core in the mixed A trace, 11.06% in the B trace and 2.53% in the installed attached-idle trace. The roster remained attached at the end of the measured idle window. The product later expired the capture at its configured two-minute limit and Refresh restored it. The five installed no-game launches passed the 200 MiB stable and 350 MiB peak private RAM gates. The first launch was 499.98 ms with normal OS caching. Native debug opt-in capture was 11,304 ms on A and 10,852 ms on B. The A/B release roster headings showed around 729–754 MiB of target scan volume. Cold-cache startup, broader per-action timing, reclamation and sustained refresh endurance remain open.

## Remediation & verification follow-up — 2026-12-12

Historical case results (`U01`–`U52`) above remain unchanged. The following targeted fixes and investigations were completed under feature freeze (native writes and Auto Match CA remain disabled; PR #194 remains Draft):

- **P0-01 (`U44` live simulation date fix):** Live read-only memory and RTTI inspection of `fm.exe` `13.3.3f359652` confirmed that `profile.game_date.rva` (`0x0248_8F18`, `GAME + 0x80`) holds the last-loaded / last-saved `SI_SHORT_DATE` and does not advance until FM2013 saves. The authoritative live simulation date is `AUTOMATIC_SINGLETON<CURRENT_DATE>` at `ImageBase + 0x0269_0D7C` → heap `.?AVCURRENT_DATE@@` (vtable RVA `0x01FC_6C38`) → `+0x04` heap `.?AVSI_DATE@@` (vtable RVA `0x01FC_6BF8`) → `+0x04` (`u16 day_of_year, u16 year`). Added fail-closed `read_live_simulation_date` in `crates/fm-live/src/lib.rs` (rejecting null pointers, wrong vtables, changing pointers/dates, `0/0` sentinels, and unreadable memory) and wired it into both `observe_bound` and `check_observation` in `crates/fm-live/src/platform.rs`. Verified via unit tests (`live_simulation_date_reads_current_date_singleton_and_fails_closed`) and live Windows opt-in tests on Career B (`date=2012-07-17`, heartbeat `571–609 µs`). **Defect status:** code fix landed and live-read verified; **interactive `U44` desktop retest across an unsaved midnight calendar-day rollover in FM2013 UI remains pending operator execution.**
- **P0-02 (`U51` release-pipeline separation proposal — awaiting owner approval):** Per ADR 25, GPUI is the production desktop target (~73 MiB stable / ~75 MiB peak private RAM across five installed smoke runs), while the legacy Tauri/WebView2 host (299.4–308.0 MiB stable private RAM across six WebView2 processes) is the transition/fallback baseline. Proposed separation in `ci/local-pipeline.json` (not applied pending explicit owner authorization):
  - `full`: shared regressions (`install`, `lint`, `format`, `typecheck`, `unit-and-node`, `build-budget`, `playwright-install`, `desktop-mobile-e2e`, `native-windows`, `rust-toolchain`, `rust-format`, `rust-clippy`, `rust-test`).
  - `release-native`: `full` + `gpui-package-smoke` (normative GPUI production release gate).
  - `release-legacy`: `full` + `desktop-package` + `desktop-smoke` + `stage-release` (retained transition/fallback gate; preserves `U51` evidence without raising the 200 MiB memory limit or removing the legacy host).
- **P1-01 (`U34` clipped statistics header fix & remaining interactive GUI cases):** Updated `live-stat-header-preview` in `apps/desktop-native/src/ui/live_stats.rs` from fixed-width horizontal scrolling (`w(px(136.))`) to responsive flex-wrap (`flex_1().min_w(px(108.))`) so all default statistics headers remain visible at 1,442 px and narrower widths. Interactive desktop retest of `U34`, the remaining `NOT TESTED` cases (`U09`, `U14`, `U20`, `U23`, `U27`, `U28`, `U38`), `U39` (fresh same-date FMRTE Career A export), and P1-02 same-currency GBP/weekly UI spot-checks require the Codex `@oai/sky` Windows Computer Use driver or direct operator desktop interaction (unavailable in this session).
- **P1-03 (offline youth contract expiry investigation):** Direct read-only inspection of decrypted `game_db.dat` from `ManagerHub-UAT-20261212-B.fm` confirmed that both Alex Jakubiak (`29105425`) and Matt Bevans (`28059856`) store SI's unset sentinel date `01 00 6c 07` (`day=1, year=1900`, `1900-01-02`) with youth contract type byte `0x05`, and neither `2014-06-30` (`b4 00 de 07`) nor `2013-06-30` (`b4 00 dd 07`) exists in their stored person/contract records (unlike Chalobah's loan expiry `2013-01-02` and adult expiry `2014-06-30`). Youth expiry is not inferred from age or duration; `RawContract::expiry_for_person` in `crates/fm-save/src/game_db/person_data.rs` was hardened to reject `year <= 1900` sentinels even when `birth_date` is absent, with unit regression tests covering sentinel, loan, and adult dates.
- **Integrated verification receipts (exact tree):**
  - `cargo fmt --all -- --check`: PASS.
  - `cargo clippy --workspace --all-targets --locked -- -D warnings`: PASS (0 warnings).
  - `cargo test --workspace --locked`: **276 passed, 0 failed, 6 ignored** (including 31/31 GPUI tests and 29/29 `fm-live` unit tests).
  - `cargo test --release --locked -p managerhub-fm-live --test local_windows_observation -- --ignored --nocapture --test-threads=1`: PASS on Career B (`date=2012-07-17`, `5,087` players, `2,508` staff, `25,523` stadiums, `237` nations, `2,812` comps, `81,064` teams).
  - `npm run lint && npm run format:check && npm run typecheck && npm run test && npm run build` (Node `v24.22.3`): PASS (0 lint/format errors, all unit/Node tests and bundle budgets passed).
  - `target/release/managerhub-desktop-native.exe` SHA-256: `e2f2367803f24db646307fe3b7c716d1faa557a0a059d7a836573b4c41b56511`.
  - Original audit save SHA-256 verification: `ManagerHub-UAT-20261212-A.fm` = `aff2de4c422257c66bed078119b9822e2d1aa4df8a58358062aec73decdf5359`; `ManagerHub-UAT-20261212-B.fm` = `B - FM2013 Retail tutorial.fm` = `679dcfbfd848ad65a7a29043dfb77adf3f2276b002aaef47e46585245bc3d5ab` (unchanged).

## Owner decision — separate native and legacy release gates (2026-12-12)

The owner approved the split while retaining all resource budgets and regression tests. The proposal above is historical. The implemented `release-native` uses the same shared full profile plus the exact native installer, portable smoke and explicitly opted-in installed smoke; `release-legacy` retains the Tauri package/smoke/staging gate. The old combined `release` remains intact for reproduction. The prior U51 Tauri results (299.4–308.0 MiB against 200 MiB stable) remain FAIL; they do not gate the separate GPUI candidate. All D0–D6/L0–L7 evidence requirements and the NO-GO decision remain. The new native pipeline and installed smoke must be executed on a QA-owned Windows account; this policy change is not a new UAT or resource measurement. See [migration contract](26-rust-desktop-feature-preservation.md#12-verification-strategy--exact-sha-release-gates).

### Approved `release-native` Clean-Source Execution — 2026-12-12

Executed `node scripts/local-ci.mjs --profile release-native` on the clean committed tree (`a2ee4857e7afd1eb7a0e88bd2012e1995b31bbd1`) under Node `v24.22.3`, MSVC `14.51.36231`, Windows SDK `10.0.26100.0`, NSIS `3.12`, and explicit QA opt-in (`MANAGERHUB_QA_INSTALL=1`, removed afterward; `NO_PROXY=127.0.0.1,localhost` and clean `PSModulePath` for child Windows PowerShell 5.1):

- **Pipeline result:** **14 / 14 stages PASSED** (`success: true`, `acceptanceEligible: true`, `productionAccepted: false`, `cleanAtStart: true`, `cleanAtEnd: true`, `sameGitHeadAtEnd: true`, `sameInputsAtEnd: true`). Evidence: `.local-ci/runs/2026-12-12T08-32-29-898Z-release-native/summary.json`.
- **Staged native candidate:** `.local-ci/gpui-releases/a2ee4857e7af-qJ2av3/candidate-receipt.json`
  - Source commit / tree: `a2ee4857e7afd1eb7a0e88bd2012e1995b31bbd1` / `0f57204af199028d1745f66711e91f5e5851d3a4`
  - `managerhub-desktop-native.exe` SHA-256: `6829d78ee8c52a210e64a7cc1887816ba0ae54cb1c67cf46ff31328ba2a64eb3`
  - `ManagerHub-Native-Setup.exe` (`8,633,074` bytes) SHA-256: `3a458f0e4b8a32af397494517b6a81340d144efcf1f43871aeb03699a04c9716`
  - `release-manifest.json` SHA-256: `bb9a51ef6bebcf48ea2aef0bb2a4ae032b9e8c9fea4991724207528715219ddf`
- **Portable no-save smoke (5 runs):** `passedNoSaveSmoke: true`, `p95StartupMs = 1,134.7 ms`, `maxMeanPrivateMiB = 72.95 MiB`, `sampledPeakPrivateMiB = 74.48 MiB`, `meanIdleCpuPercent = 0%`.
- **Installed no-save smoke (5 runs, exact QA installation):** `passedNoSaveSmoke: true`, `p95StartupMs = 730.34 ms`, `maxMeanPrivateMiB = 72.72 MiB`, `sampledPeakPrivateMiB = 74.63 MiB`, `meanIdleCpuPercent = 0%`.
- **Remaining interactive UAT scope:** The Codex `@oai/sky` Windows Computer Use session is not available in this runtime. Interactive desktop execution of `U44` (unsaved midnight rollover on the newly installed `a2ee485` candidate), `U09`, `U14`, `U20`, `U23`, `U27`, `U28`, `U34`, `U38`, `U39`, and attached endurance profiling remains open and **NO-GO** stands until completed. Legacy `U51` remains **FAIL** (unchanged).

## Installed candidate interactive retest — 2026-12-12 to 2026-12-13 ICT

Used Windows Computer Use (`@oai/sky` and `scripts/qa/windows-desktop.mjs`) on the installed GPUI candidate from `a2ee4857e7afd1eb7a0e88bd2012e1995b31bbd1` and FM2013 `13.3.3f359652`. Recomputed the installed executable and manifest SHA-256 and staged installer SHA-256. All three matched the receipt above. The approved 14/14 release-native run and both five-launch smoke receipts remain the automated evidence for this candidate. Original A and B, the private comparison copies, and both working UAT saves matched their pre-run SHA-256 values. The retest used byte-identical disposable careers and did not save in FM2013. Private screenshot stems, timed action records, and telemetry below refer to the local `final-interactive-f0e3c5d` run. The raw screenshots and FMRTE exports remain private.

| Case | Result on this candidate | Expected result, observations and evidence |
| --- | --- | --- |
| U44 | **PASS — unsaved date rollover and reacquisition** | FM and ManagerHub initially agreed on 14 November 2012. At the first rollover, FM showed 15 November 00:00 and ManagerHub cleared the previous profile and roster with `Game date changed: 2012-11-15`. Refresh admitted the 15th. The open comparison pin and edited Development Simulator scenario were cleared. At the second rollover, FM reached 16 November 10:15 and ManagerHub cleared the old snapshot on a changed marker. Fresh Load Game reported the 16th. Scholes (born 16 November 1974) was age 38 on the 16th and 37 when the original 14 November date was re-admitted after a backward reload. The prior snapshot had already expired before the backward reload and Refresh then rejected the changed marker. The new snapshot drove the dated development and club contract views. No contract crossed a classification boundary within 14–16 November. See `u44-fm-before-midnight`, `u44-fm-midnight-one`, `u44-mh-invalidated-one`, `u44-fifteenth-comparison-cleared`, `u44-fifteenth-scenario-cleared`, `u44-fm-midnight-two-progress`, `u44-mh-admitted-sixteenth`, `u44-sixteenth-club-contracts`, and both `u44-scholes-*` age receipts. |
| U09 | **PASS for sampled Editor/Public profile and palette** | Scholes displayed technical, mental, physical, goalkeeper, five hidden and eight personality attributes in Editor Preview. Positional familiarity included MC 20, DM 14, AMC 13 and DL/DC 1. The visible sample spans all seven color bands, including ratings 2, 7, 10, 12, 15, 17 and 20. Public inspection of the same UID rendered the redaction message in Attributes. See `u09-scholes-editor-*`, `u09-scholes-familiarity`, `u09-scholes-personality` and `u09-scholes-public-attributes`. U39 independently covers the Editor comparison cohort and its 24-field reference contract. |
| U14 | **PASS — installed simulator controls** | On Scholes the UI accepted ST retraining (familiarity 1/20), the Deep-Lying Forward role, Attack duty, target 18 and +20 points. Strength +1 changed advisory RCA from 147 to 148, −1 reversed it, and Lock disabled the per-attribute adjustment until Unlock. Allocate changed Role Fit 81→91 and advisory RCA 147→167. Reset restored MC, support duty, benchmark 16, +10 budget and the unmodified RCA 143→143. See `u14-striker-retraining-confirmed`, `u14-duty-benchmark-budget`, `u14-manual-*`, `u14-locked-strength`, `u14-unlocked-strength`, `u14-allocate-twenty` and `u14-reset-verified`. These are read-only calculations. |
| U20 | **PARTIAL** | Manchester United on 16 November showed 47 current and 22 invalid contracts, expiry buckets 13/10/24/0 and provisional linked wages of £1,577,548/week. Watford on 17 July showed 29 current, 20 invalid and 14 ambiguous/loan, expiry buckets 18/8/3/0 and £82,398/week. Watford's table limited the reported sum to unambiguous current contracts. Representative live examples of expired, future, missing, unverified and zero-wage variants remain open. See `u44-sixteenth-club-contracts` and `u20-b-watford-runway`. |
| U23 | **PASS for all seven shipped live families and sampled decoded links** | Player, Staff, Linked Club, Team, Stadium, Nation and Competition each had a verified filter result and Next/Previous pagination controls. Installed links exercised Player → Club, Club → Player, reciprocal Player/Staff facets, Staff → Club, Team → Club and Competition → Nation. The Stadium and Nation sample profiles exposed their identity without an outbound relationship control. See `u23-*` and `endurance-formation-*`. Full graph completeness remains a separate acceptance requirement. |
| U27 | **PASS for repeated same-career reloads; rapid boundary open** | Two fresh A → A UI reloads from the same 14 November copy cleared the observation on a changed marker. On the first, the loading screen was captured approximately 3.13 seconds from the Select action. These trials do not bound two completed reloads within one five-second heartbeat. See `u27-a-repeat-1-*`, `u27-a-repeat-2-picker` and `u28-acquisition-mh-foreground`. |
| U28 | **PASS for sampled acquisition/refresh overlaps** | FM reload was issued approximately 477 ms after starting A → A acquisition, 441 ms after starting A → B refresh and 473 ms after starting B → A acquisition. The candidate exposed Cancel before each reload. The same-career run cleared on a changed marker. Both cross-career runs reported a date change during reading and cleared the roster. Fresh loads admitted B (17 July, 5,087 players) and A (14 November, 4,064 players). See `u28-acquisition-armed`, `u28-acquisition-mh-foreground`, `u28-refresh-armed`, `u28-refresh-mh-foreground`, `u28-refresh-b-admitted`, `u28-acquisition-b-to-a-*` and timed `actions.jsonl`. |
| U34 | **PASS for the exercised layouts, keyboard and native dialog; 200% open** | All eight Player headers were reachable at the 1,102 × 892 narrow window, 1,442 × 892 baseline and 1,920 × 1,032 maximized window, and at Windows 100%, 125%, and 150% on the same display. The narrow and 150% samples wrapped. On the installed 125% sample, Tab reached Add from the metric search. Enter added Starts, Shift+Tab reached Earlier and Enter reordered it. Cancel discarded the draft. Escape sent to the actual offline file picker closed it and re-enabled the owner without selecting a file. The monitor's direct presets stopped at 175%. A 200% test that requires custom scaling and signing out or suitable alternate hardware remains open. The original 100% setting was restored. See `u34-rooney-1102-wrapped`, `u34-installed-1920-maximized-stats`, `u34-installed-dpi-150-wrapped`, `u34-installed-*-125`, `u34-installed-actual-file-dialog-125-escaped` and `u34-windows-scale-restored-100`. |
| U38 | **PASS for four GBP weekly wage samples and matched season-stat fields; broader certification open** | On 14 November, both tools agreed on Scholes (£30,000/week, expiry 30 June 2013) and Rooney (£180,000/week, expiry 30 June 2015). On 17 July the Watford view and FM2013 agreed on Chris Iwelumo (£6,000/week) and Fitz Hall (£10,000/week), both expiring 30 June 2013. Scholes's 4 (4) competitive appearances, 0 goals, 0 assists, 309 minutes, average 6.77 and 1 yellow card matched. Rooney's 11 competitive starts, 11 goals, 1 assist, 958 minutes, average 7.67, cards 3/1 and 3 PoM matched. League and continental starts/substitutions, goals, assists, average ratings and cards matched for both. Transferred defender Paul Robinson (UID 106585) matched his FM senior summary at 5 appearances, 1 goal, cards 1/0 and average 7.07. FM's dedicated Stats view for his current reserve squad instead reported 4 appearances, 0 goals, 1 assist and 310 minutes under English Reserves Group 2. The reserve-only row has no corresponding decoded ManagerHub competition row, so it was excluded from parity. The native Friendlies total was kept separate. Earlier Buffon and Amos receipts remain above. See `u38-a-*`, `u38-b-fm-*`, `u20-b-watford-runway`, `u38-fm-paul-robinson-*`, `u38-installed-paul-robinson-stats` and `u34-stats-1442`. |
| U39 | **PASS — fresh, strict Career A bulk parity** | Read-only FMRTE search returned 4,064 players on 14 November. Export filenames collide for identical display names. Three orderings and a separately exported Birmingham Paul Robinson (UID 106585) yielded all 4,064 distinct UIDs. The existing opt-in comparison checked 12,106 source XML files and 97,536 cells over 24 fields, with zero name/UID cardinality gaps, zero cell mismatches, zero malformed records and zero conflicting duplicates. 8,042 duplicate records agreed. The first single-order result covered 4,035 UIDs and remains in the private evidence. See `u39-reference-first.log`, `u39-reference-complete.log`, `u39-corpus-sha256.tsv`, `u39-a-all-results` and `u39-paul-robinson-birmingham-selected`. |

The targeted reference command was `cargo test --release --locked -p managerhub-fm-live --test local_windows_observation compares_expanded_editor_preview_fields_against_fmrte_pxml_dir -- --ignored --nocapture --test-threads=1` with the private corpus location supplied via `MANAGERHUB_FMRTE_PXML_DIR`. The comparator was run with both readers on the same unchanged in-memory career date. The aggregate corpus manifest SHA-256 is `41c38f868dfd1df9059faf0ea74fef611bcc41d0df65310943bf18980a987156`.

### Attached process telemetry

`scripts/qa/sample-windows-process.ps1` tracked the same installed process (PID 44560) through attached and expired windows across four bounded captures. All memory values are MiB. CPU is the trace-average share of one logical core calculated from cumulative process time and elapsed wall time.

| Private trace | Samples | Seconds | Private median / p95 / max | Working set median / p95 / max | First → last private | Avg CPU |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `endurance.jsonl` | 2,272 | 599.93 | 81.35 / 87.61 / 95.37 | 106.58 / 112.80 / 120.30 | 86.88 → 81.08 | 2.96% |
| `endurance-repeat.jsonl` | 2,044 | 539.86 | 86.26 / 87.22 / 95.12 | 111.36 / 112.30 / 120.07 | 81.02 → 81.34 | 3.05% |
| `endurance-active.jsonl` | 704 | 359.80 | 81.21 / 86.28 / 87.87 | 106.33 / 111.38 / 112.94 | 81.35 → 81.09 | 2.25% |
| `endurance-day2.jsonl` | 700 | 359.54 | 81.52 / 87.21 / 96.82 | 60.75 / 66.90 / 76.15 | 86.51 → 87.40 | 4.05% |

The workload included natural expiry, refresh and reconnect, player profile and simulator navigation, switching the Club squad to 4-3-3 and 4-2-3-1, clearing the observation, and same- and cross-career reloads. The first trace ended 5.80 MiB below its starting private memory and the four traces ended between 81.08 and 87.40 MiB. These bounded measurements include periods in other foreground windows and do not establish long-run leak freedom. The candidate retained the five-second heartbeat and two-minute expiry.

### Current release disposition

The historical stale-date failure and legacy U51 failure remain recorded above. U44 passed on the later installed candidate. Open dimensions include live contract edge fixtures, two reloads inside one heartbeat, 200% DPI and unverified statistics scopes. These and the applicable D0–D6 and L0–L7 gates keep the GPUI release **NO-GO**. Native writers and Auto Match CA remain disabled. U51 remains **FAIL** under `release-legacy`.

The automation accessibility tree initially kept reporting the Name / UID field after Tab. Reviewing the baseline focus ring and re-running on the installed executable showed actual keyboard movement and successful reorder. The experimental keyboard change was dropped. Its local release-native verification attempts are historical only. The first stopped on Clippy's test-module placement rule after Playwright reported 339 initial passes and one test retried successfully (`2026-12-12T21-59-20-463Z-release-native`). The second passed through Clippy and was stopped before packaging when the installed UI disproved the suspected keyboard regression (`2026-12-12T22-05-26-094Z-release-native`). The original candidate is still installed and its exact-source 14/14 receipt above governs this report.

## Acceptance gap follow-up — 2026-12-13 ICT

The installed executable, both installed notice files, manifest and staged installer matched the approved candidate and each of the six original, private and working-career checks matched its baseline. The manifest inventories 379 dependency graph entries and records `distributionLicenseReview=false`. Authenticode reported `NotSigned` on the installed executable and the staged installer. The exact candidate and the 14/14 `release-native` receipt remain applicable. No new application build or installation was required for this follow-up.

| Case | Current disposition and additional evidence | Remaining blocker |
| --- | --- | --- |
| U27 | The historical installed same-career trial recorded a **loading screen** about 3.13 seconds after Select. It supplied neither a completed reload duration nor a pair of completed reloads between installed heartbeat checks. The exact FM file's bounded static inspection traced two utility constructor callers and the cleanup vtable entry. | Fresh timed desktop trial and durable game-owned load-generation verification. Another foreground application prevented the FM2013 activation after one rediscovery and retry (`failed to activate captured window`). [Static results](../research/fmrte/26-fm2013-live-career-marker.md#bounded-static-load-generation-follow-up--2026-12-13-ict) |
| U20 | Installed samples above retain Manchester United's 47 current/22 invalid and Watford's 29 current/20 invalid/14 ambiguous-or-loan. Watford's £82,398 is scoped to 29 positive current amounts; its 18/8/3 expiry buckets reconcile to those 29 current linked contracts. FM independently shows Iwelumo and Hall as active; the older Chalobah comparison is offline loan evidence. The Rust classifier also has controlled coverage of expiry, future, unknown and zero-wage inputs. | A representative live row and independent FM contract evidence for expired, future, missing, unverified, zero and unavailable. Invalid and ambiguous aggregates need per-row reference identities. A real expiration or start-date boundary with before/after club classification remains unobserved. |
| U38 | Retained screens were rechecked for Paul Robinson, UID 106585, Career A, 14 November. Senior overview matches the installed summary on 5 appearances (2 starts and 3 substitute appearances in ManagerHub), 1 goal, cards 1/0 and 7.07. The FM Stats screen scoped to English Reserves Group 2 shows 4 starts, 0 subs, 0 goals, 1 assist, 310 minutes, cards 5/2, 1 PoM and 6.97. The installed Friendlies row shows 7 starts, 1 substitute appearance, 0 goals, 1 assist, 537 minutes, cards 6/2, 1 PoM and 7.00. These two rows differ in games and minutes. The existing decoder has six aggregate buckets and no competition/team key for either row. | Keep the reserve row outside senior totals and leave the Friendlies scope uncertified. Independently reconcile the player's fixture/competition assignments, plus domestic cup, international missing fields, penalties, goalkeeper, loan and zero/unavailable samples. Penalties taken/scored are checked in the decoder but were not displayed by the candidate's public summary. |
| U34 | The original 100/125/150% receipts remain intact. The previous Windows monitor preset list topped out at 175%. Current user permissions did not allow querying Hyper-V guests for an independent Windows desktop. | A 200%-capable Windows QA display or an already available independent guest. Retest Player/Club sections, statistics controls, simulator, keyboard, scrolling, dialogs, layout and locale/theme there. |

The [consolidated D0–D6, L0–L7 and MH-01..MH-27 matrix](55-current-release-gate-matrix.md) records the tested source, evidence, current scope, missing functionality, independent verification and minimum next action. Production remains **NO-GO**. Security closure, signing, distribution review and isolated installer/data migration gates remain open. The prior Tauri U51 failure retains its separate release-legacy scope.

## Laptop acceptance follow-up — 2026-12-13 ICT

The laptop checkout started clean at the handoff `5c4ead65ef1935f81ff04f3fa97fc3f7e3034a64`. The QA ZIP SHA-256 matched `d00efc86cdcef56e7ecf8e37602e5c1ce801ee9a753b7950ce18346d8f780e5d` before extraction, and all 27,766 manifest entries matched their sizes and SHA-256 values. The original QA candidate `a2ee4857e7afd1eb7a0e88bd2012e1995b31bbd1` was installed per user using the verified setup. Its installed executable and manifest matched the receipt above. The bundled 14/14 and two five-launch smoke receipts continue to apply to that executable. The laptop FM2013 binary matched `13.3.3f359652` and its approved hash above. FMRTE build 62 loaded the same build and reported the Career B cohort of 5,087 players. Only disposable working copies were loaded in FM2013. Both verified copies and both working copies matched their hashes after the trials.

| Case | Laptop evidence on the original installed candidate | Remaining evidence |
| --- | --- | --- |
| U27 | A→A showed Loading Game in three frames. The last loading image was written 6.630 s after the first loading image and the first completed-career image 7.751 s after the first. The tool's capture limit stopped that sampling call before its action timestamp was written. A→B sent the input during 0–0.259 s, still showed Loading Game in the capture requested at 5.107 s (returned at 8.240 s), and showed B in the capture requested at 8.506 s (returned at 10.326 s). Times are relative to input dispatch for A→B and bound visual observations. The old roster and profile controls disappeared on both transitions. After A→A, a new observation and explicit reopening showed Compare unpinned and the simulator reset from an altered 105→116 RCA to 105→105. FMRTE emitted a reload notice during A→B. | The installed UI exposes the initial matched status and stale transition, with no timestamp for each successful heartbeat. The runs did not place both reloads within an observed adjacent-heartbeat pair. The UI timings and FMRTE notice leave game-owned load generation open. |
| U20 | On B (2012-07-17), Watford's 63 linked players split into 29 current, 20 invalid-date and 14 ambiguous/loan, with £82,398/week from the 29 positive eligible wages and expiry buckets 18/8/3/0. FM2013 independently confirmed Chalobah (`28058513`) on loan from Chelsea to Watford. FMRTE confirmed both ranges against ManagerHub (Chelsea 2012-01-05 to 2014-06-30 and Watford 2012-07-17 to 2013-01-02). The loan is excluded by the multiple-club rule. The three displays used GBP, USD and EUR, so the loan pay amounts were outside the comparison. On B, live Jakubiak (`29105425`) showed the unset expiry `1900-01-02` despite FM2013 showing 2014-06-30. On A, FM2013 showed Craig Gordon (`5200647`) without a club or salary and ManagerHub showed an empty contract vector with no club link. Anderson's purported future PSG move was an enquiry in FM2013. | A linked missing-contract row, live expired/future/unverified cases, live eligible zero and missing wages, independent reconciliation of every included wage, and a same-career date-boundary sample remain open. Watford payroll refers to the observed eligible cohort. |
| U34 | The laptop's 1920 × 1080 display exposed direct Scale presets of 100%, 125%, 150% and 175%. The original 100% was confirmed after closing the selector. | Direct 200% remains blocked on this display. The existing 100/125/150% Player and statistics controls evidence remains applicable to the original candidate. |
| U38 | On A (2012-11-14), Anderson (`320552`) matched Capital One Cup after deselecting the reserve competition in FM2013. One start, 120 minutes, 7.10 and zeros for goals, assists, yellow/red cards and PoM matched. FM's substitute count was zero and its penalties scored/taken were 0/0. Paul Robinson (`106585`) matched FM's senior overview and the shared fields of FM Non Competitive versus ManagerHub Friendlies (7 starts, 1 substitute appearance, 0 goals, 1 assist, cards 6/2, 1 PoM and 7.00). English Reserves Group 2 was a separate 4 starts and 310 minutes at 6.97. The Form view was unavailable for this player. On B, Chalobah's preseason FM overview showed zero appearances with blank derivative fields. ManagerHub showed zero total appearances and left the competition row table unavailable. | ManagerHub does not show the scored/taken penalty split. The matched Non Competitive fields do not resolve its match composition or the FM reserve competition table, or independently match the 537-minute ManagerHub Friendlies value. Retain the prior scoped Rooney international and Buffon goalkeeper comparisons and keep wider scope certification open. |

Private screenshots and timed observations were saved outside the checkout with `@oai/sky` and `scripts/qa/windows-desktop.mjs`.

A separate B→B trial ran while the laptop was compiling and running browser tests. The 22.116–25.707 s capture still showed loading. The first completed-career capture was requested at 41.860 s and returned at 45.323 s, with the old observation already cleared in the intervening ManagerHub capture. This establishes the sampled limits under that workload.

A private bounded contract probe reused the exact-build read-only roster path to find comparison candidates on the two stationary saves. It was used as a search aid and to recompute Watford's 29/20/14 split, £82,398/week, and nearest eligible expiry of 2013-06-30. A fresh probe found 4,064 players and B found 5,087. No linked missing, expired, future, unverified, or eligible zero/unknown wage sample was found in the examined B roster. Career A's James Chambers (`120537`) independently showed `$0` and blank expiry in FM2013. The live probe saw zero with an unset expiry, outside eligible payroll. Craig Gordon's missing wage belongs to an unattached player. The retained career dates supplied no nearby eligible Watford expiry for a before/after trial.

### Corrected candidate and release check

Commit `7c0c6b499b386f5b4bee4d7662785d09c9f381e3` applies the FM2013 unset date rule to the live contract label and excludes such dates from payroll eligibility. The regression covers the exact `1900-01-02` placeholder, a missing date, a valid expiry, and exclusion when an unset value appears on either side of the contract. Commit `f3fae93a2992aa855693bbceb98ff02017401a11` also makes the mobile Plan A/B test wait for the new source before Restore. The previous run reproduced a timing failure in both the first attempt and its retry. The synchronized case passed three isolated mobile runs and the full suite passed 340/340.

On exact clean commit `f3fae93a2992aa855693bbceb98ff02017401a11` (tree `284a03ea21105d99ea0c6033fd79edf85bf5ae2c`), `release-native` completed 13/14 stages, including strict Clippy and 277 Rust tests (6 opt-in tests ignored). The last stage built and staged the candidate. Windows PowerShell 5.1 rejected `gpui-smoke.ps1` under the laptop's execution policy. The saved pipeline summary has `acceptanceEligible=false`. The same unmodified smoke script completed separately under the available PowerShell 7 with its existing `RemoteSigned` policy, using the same staged candidate and budgets. The exact hash-verified setup completed the per-user install before the installed smoke.

| Artifact or smoke | Verified result |
| --- | --- |
| Installer SHA-256 | `56a6d4a27586f3c35439593765ba43ee57166acf10de9c8eb7edbe0d4f839f4a` |
| Installed EXE SHA-256 | `2613739cb36d1b235c3956440d606b8cff81620c52d0e2d21cfd7638daf2661b` |
| Installed manifest SHA-256 | `212ae70a377899fd72c0d4702cb74e2dd329cbe931ad65fb098aa175c45f031a` |
| Separate portable no-save smoke | **PASS, 5 launches**. Startup p95 909.55 ms, max mean private 94.70 MiB, sampled peak private 96.17 MiB, sampled mean idle CPU 0%. |
| Separate installed no-save smoke | **PASS, 5 launches**. Startup p95 923.49 ms, max mean private 94.59 MiB, sampled peak private 96.69 MiB, sampled mean idle CPU 0%. |

**Installed U20 defect retest passed** on the corrected candidate at Career B's 2012-07-17 date. Jakubiak's expiry showed `Not decoded`, while his 2012-07-01 start and provisional £55/week remained visible. Chalobah's two contract ranges remained intact. Watford still showed 29 current, 20 invalid dates, 14 ambiguous/loan, and £82,398/week from the 29 positive current wages. The actual FM youth expiry still requires a verified decoder source. The new executable and installer are unsigned. GPUI remains **NO-GO**. L5 remains **BLOCKED**, Auto Match CA is disabled, and U51 retains its separate legacy failure.

## Release host and acceptance matrix execution — 2026-12-14 ICT

### Exact clean-source receipts

The Windows test used Node 24.22.3, pinned Rust/MSVC and NSIS 3.12. Native staging selected the local PowerShell 7.7.0 executable explicitly. The effective policy was `RemoteSigned` from `LocalMachine`. `MachinePolicy`, `UserPolicy`, `Process` and `CurrentUser` were `Undefined`. The candidate receipt and both mode receipts record the exact executable path and host evidence. The child reconstructs its normal module paths and keeps the inherited execution policy settings. Preflight executes the actual script and verifies the required CIM, TCP inventory and UI Automation facilities before packaging. Windows PowerShell 5.1.26100.9818 parsed the script and its existing `Restricted` policy rejected execution in the deliberate negative check. [Microsoft module-path behavior](https://learn.microsoft.com/en-us/powershell/module/microsoft.powershell.core/about/about_psmodulepath) · [Microsoft execution policies](https://learn.microsoft.com/en-us/powershell/module/microsoft.powershell.core/about/about_execution_policies)

| Run | Exact clean source | Integrated result | Portable and installed no-save smoke |
| --- | --- | --- | --- |
| Host correction | `a6926177394263a7674b0baea01f3a347a3fc4d6` | **14/14 PASS**, `2026-12-13T21-21-25-093Z-release-native`. EXE SHA-256 matched W byte-for-byte. | Portable 5/5, p95 1225.44 ms, stable 94.88 MiB, peak 96.42 MiB, idle CPU 0%. Installed 5/5, p95 1403.50 ms, stable 94.90 MiB, peak 96.27 MiB, idle CPU 0%. |
| Wage and statistics corrections | `a21b60d823e6d0d8da8d8769463e31ac8427818c` | **14/14 PASS**, `2026-12-13T21-58-54-317Z-release-native`, 340 Playwright and 278 Rust tests (six opt-in cases ignored). `acceptanceEligible=true`; `productionAccepted=false`. The start/end source and pinned inputs matched. | Portable 5/5, p95 1259.15 ms, stable 94.95 MiB, peak 96.40 MiB, idle CPU 0%. Installed 5/5, p95 1374.44 ms, stable 94.86 MiB, peak 96.26 MiB, idle CPU 0%. |

The exact `a692617` installer SHA-256 was `6b5dd6bcaaef15c27268d5f76fff6978b3d27099e5889f6d75531695cf0e5f92` and installed manifest SHA-256 was `d514711eace518967b4cb95963c61a75ef259451fe11178c72a38b8715219ddf`. The `265c66d` development attempt was interrupted after a focused Rust check found a missing test import. The corrected focused Live Club suite passed 5/5. The `f3fae93` historical 13/14 and its separate smoke results remain recorded above.

| Final candidate artifact | SHA-256 |
| --- | --- |
| Staged setup | `874d304f2b0b4905f3b82573bb3de9d8be7479ff6480571e9dba97fea0c56a57` |
| Installed EXE | `241feccf9379890b312684005effba51e50cefa8a82568bb5b3550865b31f21e` |
| Installed release manifest | `28f10cfc820c86caba362caba0096d7d53632bc8e07560ba0e84d30f201b95d7` |

### Installed data and accessibility

| Case | Verified observation | Remaining gate |
| --- | --- | --- |
| U20 | FM2013 `13.3.3f359652` on disposable Career C, 2014-10-21, showed Nathan Eccleston (`28011399`) on trial with Leyton Orient and a blank salary. FMRTE build 62 showed the same link and 2014-10-13 to 2014-10-27 dates. Its contract screen showed €0/week and labeled the slot Youth Contract. On `a692617`, ManagerHub showed £0/week and counted one zero in the nine-player Leyton Orient linked cohort. The six positive date-current rows totaled £12,190/week. The corrected projection keeps the stored zero visible with applicability unverified and outside payroll; an unavailable wage stays distinct. On 2014-11-20 in the next same-career save, FM showed no club or salary and fresh FMRTE showed the same UID as a free player with no Contract tab. ManagerHub hit its 10,000-player record limit on that capture and did not list the UID. Joel Castro Pereira (`28085583`) showed blank youth expiry in both FM and ManagerHub at 2014-10-21. | FM and FMRTE independently show the trial transition. An in-cohort expired or future employment row, a verified payable zero, eligible missing wage, full youth expiry provenance, validated loan liability and complete payroll reconciliation still need fixtures. |
| U38 | Van Persie (`142525`) matched the isolated European Champions Cup row (2 starts, 4 goals, 0 assists, 180 minutes, 8.90, 1 PoM and 0 cards). A bounded raw decode matched FM's explicit 1 scored / 1 taken. His separate FM International overview and ManagerHub season scope matched 8 starts, 5 goals, 1 assist and 7.47. The English Community Shield row matched the domestic cup overview on 1 start, 0 goals, 0 assists and 5.30. FM's Qualifying-only row had 2 starts and 3 goals. Fauré's FM league overview showed Pens `1(0)`; the bounded decoder returned 0 scored / 1 taken along with 12 starts and 6 goals. His detail page did not provide a competition row. Amos (`28000902`) matched FM Non Competitive 6 starts + 1 sub, 8 conceded, 1 clean sheet and 6.80. FM English Reserves Group 1 remained separately 3 starts, 270 minutes, 3 conceded, 1 clean sheet and 6.77. Pereira matched the 5 starts + 1 sub, 5 conceded, 2 clean sheets and 6.90 Non Competitive aggregate while his FM club squad was Under 18s. Eccleston matched 0 starts + 1 sub, 0 goals/assists/cards/PoM and unavailable rating in League. FM's 0-appearance international scope left match metrics blank. The corrected UI uses Non-competitive aggregate and shows a completely empty decoded scope with appearances only. | Product-level penalty display, decoded per-team/per-competition and reserve/youth rows, friendly membership, transfer/loan attribution and unobserved minutes remain open. Reserve and youth match composition requires its own evidence. |
| U27 | C→C-Mid cleared the active observation during loading. Both independent FMRTE views showed the same savegame number across the two calendar snapshots. FMRTE's old profile still showed the trial until a fresh load. The exact-build file-only trace distinguished utility construction and lookup from a proven per-load publication. | No game-owned generation is qualified. Keep the measured reload timing brackets above and omit another rapid-pair trial until a viable observed heartbeat measurement exists. |
| U34 | On the W executable, the direct Windows 175% sample exercised Player, Club and live stats controls, scrolled the simulator and changed Tackling by +1 in a disposable scenario, used the actual offline picker with Enter, scrolled an offline table, and used Tab/Enter to add Starts to a column draft then cancelled. VI/EN and Dark/Light worked and were restored. Screenshot sizes were about 1,091 × 617 restored and 1,097 × 569 maximized. Windows was restored to 100%. | The current 1,100 × 640 logical minimum prevented a separate narrow-width trial on this display. Real 200% remains blocked. |

On the final installed `a21b60d` at 175%, Eccleston displayed a recorded 0 with wage applicability unverified. His League line retained 0 starts + 1 sub, 0 goals/assists and no rating, while the empty international row displayed only 0 appearances. Ben Amos displayed Non-competitive aggregate with the independently matched goalkeeper totals. Leyton Orient's new bounded sample had 14 linked records, 13 current by date and one ambiguous. Twelve positive wages totaled £26,292/week, one recorded zero had unverified applicability and none were unavailable. A separate bounded recomputation agreed with that cohort and total. The earlier nine-player sample and its £12,190 total have their own coverage. The 2014-11-20 search on the final build again could not reach the Eccleston UID within its 10,000-player observation. Direct 175% startup could leave the restored title partly offscreen, and the longer finance classification line extended past its narrow viewport. Keyboard maximize restored the frame. Windows was restored to 100% after the retest.

### Installation, distribution and independently executed matrix work

The locked native graph contained 379 name/version rows (374 third-party declarations and five workspace packages). All 374 third-party entries had notice headers. Fifteen had no top-level notice text, including GPUI Kit 0.12.0, several AccessKit crates and Rust I18n crates. The extracted Be Vietnam Pro OFL text matched the vendored notice byte-for-byte and is included beside the EXE. The graph included `option-ext@0.2.0` (MPL-2.0) via `dirs-sys` and the app's `dirs@7`. The package included its license text. The cached MPL crate archive matched the Cargo.lock checksum. The distribution review still needs a recipient-facing corresponding-source route for any distributed covered code and resolution of the fifteen notice entries. NSIS 3.12 was checked separately from Cargo. The setup uses its LZMA stub, which NSIS lists under CPL 1.0. The pinned tool's COPYING is available for the installer-specific redistribution review. [MPL 2.0 §3.2](https://www.mozilla.org/en-US/MPL/2.0/) · [SIL OFL](https://openfontlicense.org/) · [NSIS licensing](https://nsis.sourceforge.io/License)

Authenticode returned `NotSigned` for the final setup and installed EXE. The available user and machine stores supplied no code-signing certificate with a private key. The project's trusted signature and timestamp gate requires an already authorized signing identity and verification; it remains blocked at zero cost in the available environment. The laptop runs Windows 11 Home Single Language, has no Windows Sandbox executable, and the current account is non-elevated. No disposable QA account or authorized Windows guest was available. Clean install, network-disconnected startup, locked EXE, interruption and rollback, uninstall/reinstall and isolated retention remain **BLOCKED**. [Microsoft SignTool prerequisites](https://learn.microsoft.com/en-us/windows/win32/seccrypto/using-signtool-to-sign-a-file) · [Windows Sandbox editions](https://learn.microsoft.com/en-us/windows/security/application-security/application-isolation/windows-sandbox/#windows-edition-and-licensing-requirements)

The programs directory and uninstall key are GPUI-specific. The compatibility stores deliberately share `com.managerhub.desktop/settings-v1` and `artifacts-v1` with Tauri. NSIS limits installer and uninstaller paths to the GPUI program directory, shortcut and registration. Full application-data isolation is an open compatibility decision because the migration contract also preserves earlier artifacts. An isolated acceptance trial must verify the shared stores, the Tauri-specific runtime state and the GPUI installation independently. For the per-user update on this test laptop, both sampled settings files retained their SHA-256 values across installation. Earlier installed UAT and this check supply same-account evidence.

D4's opt-in Windows Release probe passed on a generated 64 MiB fixture. Open 192 ms, preview 519 ms, commit 1,082 ms and restore 968 ms. It checked backup and restored digests and did not use a game save. The integrated suite exercised immutable offline open, v1 browser/native archive migrations across five kinds, preference conflicts, corrupt inputs, source/mode boundaries, canonical squad, tactical, development and scouting logic, and Matchday differential behavior. The [42-row matrix](55-current-release-gate-matrix.md) records the remaining acceptance work by type with implementation packages.

Both handoff saves and all three C originals and disposable copies matched their hashes after the trials. Raw screenshots, manifests, logs and save material are private laptop evidence. **GPUI remains NO-GO. L5 remains BLOCKED. Native writes and Auto Match CA remain disabled.**

## Lazy player index and query acceptance

### Exact Windows candidate

Source `6a16fd1d20eeeb97a329c4663637f24406b825f3` passed all 14 `release-native` stages with clean, unchanged source. The run included 340 Playwright cases, 279 Rust tests and five launches in each smoke mode. The first run on `6b3b6e9` stopped at Rust formatting after ten passed stages. The follow-up fixed formatting and moved comparator XML preparation before discovery so corpus I/O cannot consume the live observation window.

| Artifact | SHA-256 |
| --- | --- |
| NSIS installer | `eb6fd8d3e3fe5d93d72ccf9a979e95d3d0090f6cf60be2780ebe086d0992bcd4` |
| GPUI executable | `e0fb02895cdea6c182f6955567c02ff8f30220d8a17c702e5cf2fb121700372a` |
| Release manifest | `abf62bc851d0fab5c49ed61bebf0e17739112ea38cb385461ac26c10e6f5477b` |

The installed EXE and manifest matched the candidate. Portable no-save p95 startup was 1,226.21 ms with 94.86 MiB maximum mean private and 96.32 MiB sampled peak private. Installed p95 startup was 1,318.73 ms with 94.90 MiB maximum mean private and 96.10 MiB sampled peak private. Both met the 1,500 ms, 200 MiB stable and 350 MiB peak gates. Both smoke modes used PowerShell 7.7.0 under the existing RemoteSigned policy. The local unsigned candidate still requires isolated installer and distribution acceptance.

### Exact-build native reader and independent parity

FM2013 `13.3.3f359652` ran the disposable Career C copies. Both runs exhausted their selected mappings with zero chunk read faults. The byte counts describe target mappings inspected.

| Career date | Indexed players | Connection | Index construction | First useful reader page | Contract cold / cache hit |
| --- | ---: | ---: | ---: | ---: | ---: |
| 2014-10-21 | 17,912 | 43 ms | 5,149 ms | 5,210 ms | 2.230 / 1.653 ms |
| 2014-11-20 | 17,910 | 46 ms | 4,480 ms | 4,540 ms | 1.717 / 1.448 ms |

The timed cache hit rechecked the source and object identity. UID 28011399 was found on both dates. The first state showed a Leyton Orient link, a slot from 13 to 27 October and recorded zero with wage applicability unverified. The second showed an empty contract vector and no resolved club link. The independent FM and FMRTE samples from the earlier Career C run establish trial and free-player context. The empty vector retains its own narrower meaning in the installed UI.

The strict changed-reader comparator passed against 16,302 Career A reference files at 14 November 2012 and 15,131 Career B reference files at 17 July 2012. It matched all 4,064 A UIDs and 97,536 cells, and all 5,087 B UIDs and 122,088 cells across the same 24 fields. There were zero missing UIDs, unexpected UIDs, date mismatches, conflicting duplicates or missing comparison cells. FMRTE bulk exports use display names as filenames. Supplementary orderings and UID-specific exports recovered collisions. This evidence covers the compared player scope and field list. The original A/B receipts remain valid for their own builds. All sampled originals and working copies matched their recorded SHA-256 values.

### Installed Career C interaction

- Editor Preview displayed pages 1–25 and 26–50 of the 17,912-player index. Exact UID and mixed-case name queries worked. The later 17,910-player view showed the expected post-trial contract and missing club link. A missing UID was labeled as unobserved in the index. The measured C-Mid Editor click-to-ready upper bound was 5.64 s. The first Editor trial used a UI Automation predicate for static text that timed out, then the visual check confirmed the loaded page.
- Nathan's lazy Overview, Contract, Season and Development views loaded. Development accepted a budget change. Compare paired Carlos Arias Chicón with Nathan and displayed same-observation deltas. The prior comparison pin was absent on the new observation. Public reacquisition withheld Carlos's exact ratings and biography and continued to show supported season statistics.
- Leyton Orient displayed 16 observed links. Finance reported 13 positive eligible wages, one unverified zero and £27,292/week over those positive wages. One observed record had invalid dates and one was ambiguous under the existing classifier. The 4-3-3 optimizer filled 11 slots for the observed cohort. The click-through-screenshot upper bounds were approximately 258 ms for Finance and 270 ms for Squad. These are end-to-end visual bounds and the prior independent finance reconciliation applies to its earlier, smaller cohort.
- Natural expiry and explicit Clear released the displayed roster and analysis. A subsequent connection returned only the new source. The sampled C→C-Mid sequence surfaced a stable-source rejection before successful reacquisition. The FM Select action was logged 10.03 s after the ManagerHub Refresh action. The sequence did not establish overlap with the indexing worker. Attempts to activate Cancel from a separate desktop action arrived after indexing had finished.

The initial 240-second installed-process trace had 1,104 samples and a sampled peak of 118.63 MiB private. The 425-sample attached interval had 107.23 MiB median and 108.88 MiB peak private. The 175-sample no-observation baseline had 94.92 MiB median private. In a separate 75-second Clear and reconnect trace, the brief pre-Clear median was 108.45 MiB and the first post-Clear median was 101.39 MiB. The post-Clear working process includes the renderer and allocator.

### Synthetic scale and remaining evidence

The release-mode Windows benchmark uses address-free synthetic identities. Index construction includes fixture construction. First-page and cached page times measure the in-memory query, and the search is a normalized mixed-language scan. Lookup and cached-page columns are per-operation averages in the stated run.

| Identities | Index construction | First page | Exact UID | Name search | Cached page | Pre-cancelled query | Drop index/result |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 10,000 | 3.607 ms | 5 µs | 52 ns | 2.176 ms | 208 ns | 1 µs | 0.408 ms |
| 50,000 | 17.707 ms | 7 µs | 536 ns | 11.400 ms | 224 ns | 1 µs | 2.801 ms |
| 150,000 | 57.194 ms | 16 µs | 858 ns | 32.855 ms | 113 ns | 1 µs | 8.449 ms |

A separate sampled run through all three synthetic sizes peaked at 60.51 MiB private in the benchmark process. The real career for this run held about 18,000 players. A real 50,000–150,000-player source, per-size attached memory and analytical latency, forced detail-cache eviction, mid-projection reload, mid-query cancellation, and two measured reloads across adjacent heartbeats remain open. The source can measure per-batch revalidation and expiry. It has no independently verified same-file generation signal. Global live recruitment and full 27-module acceptance remain open. Raw screenshots, XML and logs stay in private laptop evidence.

**GPUI remains NO-GO. L5 remains BLOCKED. Native writes and Auto Match CA remain disabled.** [Current release matrix](55-current-release-gate-matrix.md)

## Bounded query and compact desktop follow-up

The Windows workspace advanced through the bounded summary increment `afbdd4d`, club analytics `f02eb70`, query lifecycle and scanner timing `d3cbe51`, and recruitment and compact layout `fd0e61073c8a0ae1082bdfc45b83ae46d00071ef`. Strict Clippy passed at each increment. The final workspace run passed 290 Rust tests with zero failures and eight opt-in tests ignored. The local x86-64 MSVC Release executable used for this follow-up had SHA-256 `93adbd0efa7a125dc5c629639f166aa54a9d9e8c612776415b7b9141a609c6ea`.

- On the 20 November 2014 disposable Career C copy, Release GPUI connected to the 17,910-player observation. Ten exact UID queries across Nathan Eccleston and Carlos Arias Chicón produced the expected row through the real GPUI search flow. UI Automation supplied the text. Median submit-to-publication was 3.49 ms, all samples were between 2.65 and 5.24 ms, and the worker median was 5.5 μs. Two name-query samples took 216.58 and 217.50 ms including the name-search debounce. These intervals use the in-app instrumentation and exclude input dispatch and screen paint.
- Global Editor Preview recruitment processed all 17,910 identities for the goalkeeper slot, scored 1,857 and marked 16,053 ineligible by position. The Top 25 was available. Cancel removed the result and offered Retry. Retry republished results for the same observation within a 13.52 s input-through-capture bound. Filtering to verified links outside Boca Juniors excluded 18 players at the selected club and 2,414 without a verified link, processed all 15,478 requested identities and scored 1,596.
- At a window width of about 960 physical pixels, the compact layout opened and returned from the Nathan profile, retained the UID query and displayed the verified empty contract vector. The Development Simulator controls were reachable. Boca Juniors processed all 18 linked players, filled 11 slots, showed all six set-piece routines for the selected players and identified seven youth candidates. The set-piece and youth sections were reached by scrolling. Natural expiry and explicit Clear both removed the active results. The run used the local Release binary and left the existing installation and display scaling in place.

Same-file reload during projection, adjacent-heartbeat reload timing, an independent renewed A/B comparison, full DPI 200% behavior and the integrated installed release gates remain open for this increment. **GPUI remains NO-GO. L5 remains BLOCKED. Native writes and Auto Match CA remain disabled.** [Current release matrix](55-current-release-gate-matrix.md)

### Portable no-save smoke on the bounded-query candidate

On 15 December 2026 ICT, Windows staged the unsigned candidate from clean source `64470eb98e36bcabf6c3c7fc1d44b3ad1c3f4e1d`. The staged EXE matched the SHA-256 of the local Release binary used in the desktop checks above. The installer SHA-256 is `7b1418ac2e37daf6c42ce8f82e93778cc8fbf3c2af986adbcb2db37affb3d6f3`. The manifest SHA-256 is `2309b1c5d0e6fa0dfe24d4d52e5a8590abeccd0ce01ffea6e91bca5823b81559`.

The first smoke attempt stopped at the isolation check because an existing ManagerHub window was open. With the idle window closed, the same staged candidate passed the five-launch portable smoke under PowerShell 7.7.0 with `RemoteSigned`. Startup p95 was 1,108.39 ms, maximum mean private memory was 95.23 MiB, sampled peak private memory was 96.46 MiB and mean idle CPU was 0.0%. All four measures met their current budgets. The existing installation was reopened after the test. This receipt covers portable startup and idle operation. Installed smoke and integrated `release-native` for this candidate remain open.

## Integrated Windows acceptance on `ba711cb` — 2026-12-15 ICT

**GPUI production remains NO-GO. L5 remains BLOCKED.** [Draft PR #194](https://github.com/vitoo16/ManagerHub/pull/194)

The exact clean source was `ba711cbeb89798f48c9b3565e8f766283944269b`, tree `71a8e068c12cc36ff7230a5aa4705d530ae74f42`. Standalone fmt, strict Clippy, workspace tests and `git diff --check` passed. The single integrated `release-native` run passed 14/14, including 340 Playwright cases and 290 Rust tests with eight opt-in cases ignored. The QA process scoped and removed the installer opt-in. The explicit smoke host was PowerShell 7.7.0 with `RemoteSigned`.

| Artifact | SHA-256 |
| --- | --- |
| Portable and installed EXE | `93adbd0efa7a125dc5c629639f166aa54a9d9e8c612776415b7b9141a609c6ea` |
| Staged installer | `d7cb328603ffb150b083645ab0314920b0f9b9af072aae581953b536c2c8c713` |
| Staged and installed release manifest | `e97b3cf87eba3085fb0dac1e21c3fcb96060ca8f2f0674d6a297885398032629` |

| Five-launch smoke | Startup p95 (ms) | Max mean private (MiB) | Sampled peak private (MiB) | Mean idle CPU | Result |
| --- | ---: | ---: | ---: | ---: | --- |
| Portable | 1,184.52 | 94.90 | 96.27 | 0.00% | PASS |
| Installed | 1,135.95 | 94.90 | 96.13 | 0.00% | PASS |

The installed EXE and manifest hashes matched the receipts. Authenticode reported `NotSigned` on the EXE and installer. The existing appearance preferences file retained its SHA-256 across the same-account installation. Pipeline summary, candidate and smoke receipts, action logs and raw evidence remain in private laptop storage.

### Career scope

FM2013 `13.3.3f359652` loaded the disposable copies. The opt-in comparator on the candidate source reused the independent same-date FMRTE 13.3.3 build 62 exports. Multiple export orders recovered filename collisions. Repeated records agreed and the distinct comparison sets contained zero missing, extra, malformed or invalid UIDs, zero conflicting duplicates and zero date mismatches.

Post-run SHA-256 checks matched the recorded originals, loaded copies and separate verified copies for A, B, C and C-Mid.

| Career | Date | Distinct UID equality | Strict matches across 24 fields |
| --- | --- | ---: | ---: |
| A | 2012-11-14 | 4,064 | 97,536 / 97,536 |
| B | 2012-07-17 | 5,087 | 122,088 / 122,088 |

| Status | Installed journey or gate | Observation |
| --- | --- | --- |
| PASS | Nathan Eccleston trial boundary, UID 28011399 | FM showed the Leyton Orient trial and blank salary on 2014-10-21 and no club or Contract tab on 2014-11-20. The installed preview showed one observed slot dated 13–27 October with a recorded zero and unverified wage applicability. The later view showed an empty vector and no linked club. Both exact-source reader probes passed with 17,912 and 17,910 player identities. |
| PASS | Scoped Club Finance, Contracts, Season, Squad and Youth | Watford processed 63/63 observed links, with 29 positive date-current rows, 20 invalid and 14 ambiguous/loan. The provisional sum was £82,398/week. Boca processed 18/18, with zero rejected, unavailable or unprocessed rows for the sampled views. It displayed £132,133/week from positive date-current rows, five-player leader lists, an 11/11 advisory XI, six selected-XI set-piece routines and seven youth candidates. Boca senior FM samples agreed on Lucas Viatri (9 goals, 19 apps), Gonzalo Bergessio (6, 16 starts + 2 subs) and Juan Manuel Martínez (2, 9). |
| PASS | Bounded recruitment and mode restriction | Career C-Mid ranked the complete 17,910 observed identities in the goalkeeper run. It scored 1,857 and marked 16,053 position-ineligible, with zero unavailable, rejected or unprocessed rows. The installed Public mode withheld ranking and displayed the Editor Preview requirement. |
| PASS | Sampled source invalidation | Installed A→A, A→B→A, B→B, C→C-Mid and C-Mid→C removed the outgoing roster, selection or aggregate. The C→C-Mid retest opened the same UID on a fresh observation and verified both the missing comparison baseline and simulator allocation reset. On A→A and B→B the rejected UI was observed within 10.40 and 15.19 s of the FM Select action, respectively. These are screenshot upper bounds and do not locate matched heartbeat boundaries. |
| FAIL | Player list at the declared minimum | At 100%, Windows clamped the app to a captured 702 × 512 physical frame including decorations. An exact search reported one UID but hid its only row, and a scroll attempt did not reveal it. At actual 175%, the compact session also hid the row and an accessibility click did not open it. Expanding restored access. |
| PASS, sampled | Supported display presets | Windows 100%, 125%, 150% and 175% were observed directly. At 125% coverage was limited to the compact live shell. At 150% Appearance opened and closed. At 175% the expanded VI/Light view opened Player Season and Simulator, scrolled to column configuration, and cancelled the draft. The session restored Windows to 100% and ManagerHub to EN/Dark. |
| BLOCKED | Actual 200%, adjacent-heartbeat reload and isolated distribution | The 1920 × 1080 display offered direct presets through 175%. No custom scale or sign-out was used. Standalone FM samples with FMRTE closed bracketed C completion at 10.28–15.03 s and C-Mid at 18.67–23.39 s. These exceeded the five-second watcher interval, so the rapid pair was not attempted on this setup. Isolated installation, signing, licensing and owner release gates remain open. |
| NOT TESTED | Remaining evidence | Exact desktop overlap with indexing, a field batch, or recruitment, GPUI cancellation immediately before publication, full profile/DPI/keyboard coverage, full Career C FMRTE parity and independent parity across the remaining object families. |

The Boca FM Senior, Reserve and U20 lists are separately selectable. The single-club linked cohort contains examples from those scopes, including a reserve player whom FM marks on loan and whose ManagerHub row has a positive date-current wage. The sampled aggregate establishes observed record eligibility, with liability unresolved. FM separately exposed La Bombonera capacity 49,000 (19,857 seated) and facilities grades, which the installed Club Facilities screen leaves undecoded. Those reference screens support future field verification.

### Timing and isolated diagnostics

The source-level reader recorded 5.10 and 15.54 s of indexing on the Career C dates and 1.96 and 4.77 ms for a cold one-player contract projection. The slower sample overlapped workspace regression work. A separate bounded reader probe on C-Mid measured one 4.29 s index, ten 256-row rating projections and five complete 512-player reductions. Whole fold median was 67.59 ms and nearest-rank p95/max were 70.67 ms. The count-only reducer was below microsecond resolution. The private probe logged eight matching heartbeats before rejecting C-Mid during a switch to A. The cancellation request at the last reducer callback was acknowledged after 33 µs and withheld the reducer output. The observation was dropped on rejection. These timings identify a ManagerHub-local ticket and reader validation stages.

The installed search trace recorded six exact UID publications during the C-Mid run, with a 3.25 ms median and 6.91 ms nearest-rank p95/max for dispatch through publication. This interval excludes input delivery and display paint. The completed 17,910-player recruitment result was confirmed within 9.69 s of Rank input. That ceiling includes desktop sampling overhead.

| Installed private memory segment | Samples | p50 (MiB) | p95 (MiB) | Max (MiB) |
| --- | ---: | ---: | ---: | ---: |
| Before the first attach | 53 | 94.93 | 94.95 | 94.95 |
| Attached during recruitment and Club views | 280 | 108.93 | 110.54 | 114.93 |
| After Clear and before public reacquisition | 18 | 102.66 | 102.79 | 102.79 |

Clear removed displayed data. The observed decline in private memory describes this sampled process only. Independent FM-owned load generations, atomic snapshots and complete ABA detection remain unverified.

### Follow-up fixes and restart blocker

The installed application rejected its Public observation after FM returned to the start screen. After FM exited, starting a new discovery displayed “No running fm.exe found.” The same verified FM executable then failed to open through its registered Windows launcher and a direct process launch. Windows Application Error events recorded `helper.dll` exception `0xc0000005` for three attempts. Reconnecting to a new FM process and retesting the compact and penalty changes against a real career require FM to reopen.

The independent offline retest opened the verified B working copy in Realism through the native picker at the minimum frame. Player, Staff, Club and Stadium tables rendered, and the Stadium inspector retained explicit unknown owner and missing name provenance. The copy retained its exact hash after closing.

The follow-up moves verbose scan counters and scan totals to the Dashboard when the live workspace is compact. The compact header retains the build, date, observation mode, observed player total and partial-index warning. Live Player Season now displays the existing decoded penalty counts in scored/taken order in EN and VI. It preserves unavailable scopes and the appearances-only display for the wholly empty line. Historical independent comparisons include Van Persie's 1 scored from 1 attempt and Fauré's 0 scored from 1 attempt. [U38 reference comparisons](#release-host-and-acceptance-matrix-execution--2026-12-14-ict)

Follow-up fmt, strict Clippy, Release compilation, `git diff --check` and the workspace suite passed with 291 Rust tests, zero failures and nine opt-in cases ignored. The synthetic debug squad and youth run took 18.82, 7.88, 7.93 and 30.04 ms at 255, 256, 257 and 1,000 identities. The Top-K reducer retained 25 rows from 10,000, 50,000 and 150,000 synthetic scores in 6.60, 43.21 and 114.41 ms. These are individual timings for the bounded test workloads.

### Exact follow-up release receipt

Clean commit `720303d7412a07ed3c206b528134bee321d043ea`, tree `e0f1bc956ee82022284cd54a0e05e218fcc55edc`, passed all 14 `release-native` stages with PowerShell 7.7.0 under `RemoteSigned`. The run retained the 340 Playwright cases and the 291 passing Rust tests. The QA installation opt-in was scoped to the pipeline and removed afterward. Staged and installed hashes matched the following receipt.

| Artifact | SHA-256 |
| --- | --- |
| Portable and installed EXE | `12cb606f68523152c81d8a6ec8d3b33e3c34838f7943e237215f86237894e78c` |
| Staged installer | `d6c97f5c851995cd68ff254f3222b21cd94f75cc2c609b4f39c62097425b8483` |
| Staged and installed manifest | `f1d76d71f4a91619a33a762ed2704f3110d5c57c7312003b800d8d905a9bd769` |

| Five-launch smoke | Startup p95 (ms) | Max mean private (MiB) | Sampled peak private (MiB) | Mean idle CPU | Result |
| --- | ---: | ---: | ---: | ---: | --- |
| Portable | 989.48 | 94.56 | 96.22 | 0.00% | PASS |
| Installed | 1128.43 | 94.75 | 96.59 | 0.00% | PASS |

Both binaries checked for Authenticode were unsigned. These smoke receipts cover the exact package with no save loaded. The reproduced FM2013 launch failure initially blocked the live minimum-window and penalty retests. The earlier installed career evidence remains bound to `ba711cb`. Production remains **NO-GO**, L5 is **BLOCKED**, and native writes and Auto Match CA are disabled.

## Installed reconnect and pending retests — 2026-12-16 ICT

The installed EXE and manifest matched `720303d`. The owner reopened FM2013. ManagerHub refused the start-screen source until the A working copy had loaded, then admitted 4,064 player identities from the new process for 14 November 2012.

| Test and scope | Result |
| --- | --- |
| Minimum live frame, Windows 100%, Dark | **PASS** in EN on `720303d`. At 702 × 512 captured outer pixels, `uid:142525` showed Van Persie within the frame. Tab outlined the row and Enter opened it. **FAIL** in VI in the same frame. The count showed 1–1 / 1 but the localized header and navigation hid the row. The fix removes the duplicate attached-state heading in compact mode and keeps live source details. |
| U38 penalty split, Career C on 21 October 2014 | **PASS** for two samples on `720303d`. Van Persie, UID 142525, displayed Continental 1 scored / 1 taken, with 2 starts, 4 goals and 180 minutes. Fauré, UID 144248, displayed League 0 scored / 1 taken, with 12 starts and 6 goals, in EN and VI. These agree with the same-date FM evidence. Empty scopes displayed appearances only. Named competition rows, reserve/youth scopes and loan or transfer attribution remain separate. |
| Career C Editor Preview recruitment | **PASS** on `720303d` for the GK result. The reducer processed 17,912 of 17,912 identities, scored 1,857 and excluded 16,055 as ineligible. Rejected, unavailable and unprocessed counts were zero. The attempt to cancel lost to completion. |
| C → C-Mid during a bounded ratings fold | **PASS** in the opt-in Windows reader probe. The first 256 rows completed at 6,128 ms. With that fold held open, a fresh check detected the source change at 14,750 ms and the old fold failed with `NoStableCareer` at 14,752 ms. No aggregate was returned from the 257 inputs. This is test-controlled overlap between field batches. Installed GPUI publication timing and a game-owned load generation remain open. |
| Cancel or replace immediately before projection publication | **PASS** in the deterministic GPUI state test. The exact active worker token can publish. Cancel, clear, a different request and an identical replacement invalidate the older worker. Both detail and analytical publication use the same check. Physical timing at that boundary remains unverified. |

Formatting, strict workspace Clippy, `git diff --check` and the locked workspace suite passed with 292 Rust tests, zero failures and ten opt-in cases ignored. The controlled Windows field-fold probe passed separately. Raw action logs, screenshots and probe timings are retained outside the checkout. The five-second heartbeat and the 256-player batch ceiling are unchanged. The measured FM load brackets still preclude an adjacent-heartbeat rapid pair on this laptop. A direct 200% scale preset and isolated release validation remain open.

### PR #195 Windows read-only checks — 2026-12-22 ICT

On source `bd30ea5`, FM2013 13.3.3f359652 loaded disposable copies of two local UAT careers. Both passed the two opt-in `reads_` tests in `managerhub-fm-live` / `local_windows_observation`. The dates agreed with the game UI. These checks exercised the Windows reader independently of the installer.

- Manchester United, 14 November 2012, 4,064 observed players. The available A exports were dated 17 July 2012. The date guard rejected them. No bulk parity claim for A.
- Watford, 17 July 2012, 5,087 observed players. The first sorted export omitted 44 identities and failed the coverage guard. Running `compares_expanded_editor_preview_fields_against_fmrte_pxml_dir` over the full B reference directory admitted 15,130 files with 10,043 non-conflicting duplicates, 5,087 unique UIDs and 122,088/122,088 matching values across 24 fields, including CA and PA. No missing or extra identities.
- The Windows GPUI suite exposed a test expecting unknown ST familiarity for a zero-filled position entry. The corrected regression distinguishes known zero from missing and retains the retraining warning. All 57 desktop binary tests passed locally after correction.

The RCA empirical input reported `missing-corpus`. Matching observed CA/PA does not validate predicted ability. No native write, compensating write, save persistence or Auto Match CA was certified. L5 and L7 remain blocked.

On `8a7f6ca`, Windows `release-native` passed 14/14 with both five-launch smoke modes. Installed EXE SHA-256 was `306b80559a6f098ec52d07be8113c6bb22394440c33201ba979f949d59386245`. Load Game and Editor preview both observed 5,087 players on 17 July 2012. On UID 66, the Passing 14 → 15 draft passed the read-only check via the button, but Ctrl+S after using the stepper did not show the result. A local optimized build with a window-scoped keystroke observer repeated the same interaction successfully via Ctrl+S, retained the draft, showed advisory RCA 143 → 144 and explicitly reported no write. The new shortcut regression excludes unmodified S, Ctrl+Shift+S, Ctrl+Alt+S and Ctrl+O. The desktop binary suite passed 58/58. The earlier installed receipt belongs only to `8a7f6ca`.

### PR #195 — installed shortcut retest and L5 assessment (2026-12-22 ICT)

On `b6f6d0ba1e0d30c592076f835c610b807996c269`, `node scripts/local-ci.mjs --profile release-native` passed 14/14. Portable and installed five-launch no-save smokes matched EXE SHA-256 `cd9b50c2f34975aba9fd83900cc97921c9100d72182acdc44839f4311407ad99`. The installed candidate repeated the UID 66 Passing 14 → 15 stepper trial. Ctrl+S showed a fresh match and explicitly reported no write. Clearing the local override removed the draft. All three selected Windows read-only checks passed on B, including 122,088 of 122,088 reference values. These receipts apply only to this commit.

Follow-up test-only changes on this base, Windows FM2013 13.3.3f359652, Watford B, 17 July 2012:

- Run `cargo test --locked -p managerhub-desktop-native --bin managerhub-desktop-native live_rca_diagnostic -- --ignored --nocapture` only with the disposable career loaded. All 5,087 observed players yielded a comparison. Removing CA and PA from each input left every advisory RCA unchanged. Auto Match returned no recommendation. Against current CA, 375 matched exactly and 1,089 were within one point inclusive. Mean absolute difference was 4.717, p95 was 13 and maximum was 37. Advisory RCA exceeded known PA in 95 cases. Current CA is a cross-sectional comparison, not a verified post-edit engine target. This single career supplies neither independent holdout evidence nor formula certification.
- `cargo test --locked -p managerhub-fm-live --lib transaction::` passed 11 synthetic tests. They check original encoded values through compensation even when rounded values coincide, reject ambiguous revision changes, and exercise unverified readback without retry. The one-step revision and encoding are fixture assumptions. No real transfer or undo took place.
- **NO-GO.** The observer's local generation and sampled save marker do not prove a game-owned load generation, object revision or safe edit state. L5 still needs those guarantees plus independently verified field encoding, same-game effect, compensation, unrelated-object checks and FM-owned persistence. The executable remains read-only. L7 and Auto Match CA remain blocked.
- The opt-in Windows lifecycle probe completed five 512-player queries, acknowledged cancellation, and matched all nine heartbeats in a stable session. No reload was induced in this probe.

Follow-up on Watford B with refresh continuity checks:

- Refresh now checks the previous sampled players against the new roster and rechecks the old anchors after scanning. A legitimate sampled departure can require Load Game. A reload reusing all observed identities remains unproven.
- With MANAGERHUB_QA_LIFECYCLE=1, run `cargo test --locked -p managerhub-fm-live --test windows_lifecycle_probe settled_unchanged_career_preserves_read_paths -- --ignored --nocapture`. The stable control passed on 5,087 players. After 60 seconds the heartbeat matched, the previously prepared read succeeded and refresh succeeded.
- For `settled_reload_invalidates_previous_read_paths`, reload the same disposable copy during the announced gap and independently confirm completion. On 3627393, after foreground access resumed, the operator observed Loading Game and the Watford dashboard returning on 17 July 2012. The same-copy B to B test passed in 79.83 s. The PID, date and 5,087-player count were unchanged. A fresh read succeeded while the old heartbeat, prepared read and refresh all returned CareerChanged before ticket expiry. This single run does not establish a universal load identifier.
- With the same opt-in, run `watford_passing_is_stable_across_fresh_reads` on unedited B. Both fresh projections of UID 66 returned Passing 14 and matched on underlying rating inputs. The ticket remained valid. No live write, post-write readback or rollback was attempted.
- Sweeper uses borrowed central defender weights. Both implementations restrict fallback mappings to advisory output even with full coverage. The profile remains uncertified.

With MANAGERHUB_QA_LIFECYCLE=1, run `cargo test --locked -p managerhub-fm-live --lib watford_passing_capture -- --ignored --nocapture`. The B copy and source had equal SHA-256 before capture. Two live reads observed Player UID 66 with raw Passing 70 (14) and matching rating inputs. Only the original byte was copied into the synthetic transaction fixture. Its 14 → 15 → 14 replay restored 70 exactly. No live mutation or post-write verification occurred. QA consent is recorded in the L5 acceptance contract. Live edit-state and revision evidence are still missing.

Ctrl+S review now compares two uncached reads of one Player, with independently checked ticket and object anchors around each read. The rating and position fingerprint and decoded CA/PA must be present and equal. On the unchanged Watford B copy, `watford_passing_is_stable_across_fresh_reads` passed twice within one run (two review calls, four projections, both results Passing 14). Equal samples cannot distinguish an intervening change followed by restoration or prove the engine is idle. No native write is authorized by this result.

For the negative case, set MANAGERHUB_QA_LIFECYCLE=1 and run `cargo test --locked -p managerhub-fm-live --test windows_lifecycle_probe watford_review_rejects_reload -- --ignored --nocapture`. Reload the same disposable Watford B copy at the reload-now event. Require a rejected review, a successful review on a newly acquired ticket, and CareerChanged on the queued review before expiry. Verify the actual reload independently in FM.

On `b504970`, `watford_review_rejects_reload` passed in 41.18 s on FM2013 13.3.3f359652. The first review succeeded while the FM Load Game chooser was open. After selecting MH195-QA-B the first rejection was NoStableCareer at 9.580 s from the start of polling (not latency from the click). Watford returned on 17 July 2012 with the same PID and 5,087 players. A new ticket reviewed UID 66 successfully and the queued old review failed with CareerChanged before expiry. This exercised the reader used by Ctrl+S, not the installed shortcut.

The post-reload `watford_passing_capture_and_offline_replay` passed in 9.54 s. Live Passing was still 70 (14), and both save files retained the previous matching SHA-256. Only the fixture changed. A successful review with the chooser open demonstrates that the review alone cannot distinguish the normal dashboard from a pending load. No edit-state signal, independent record revision, live change, readback after write or compensation was established.

## Watford B live Passing trial

2026-12-22, Windows, FM2013 13.3.3f359652. The operator loaded MH195-QA-B from the games directory, verified the Watford home screen on 17 July 2012 at 10:00 and observed 5,087 players. Consent covers one supervised trial on this disposable copy only. No FM Save Game or Continue was performed.

- **Guard checks.** The Load Game chooser is rendered inside the main window. Initial calibration returned Unknown, which blocks the trial. After correcting a sample on a dropdown, three modal samples and three dashboard samples matched their respective operator-confirmed scenes. Two intentional negative invocations of the roundtrip test terminated before acquiring write access, one for an invalid enrollment and one with the chooser open. The harness reports these as failed assertions by design.
- **Live result.** After closing the chooser and renewing read-only enrollment, the ignored Windows unit test `platform::watford_qa::watford_passing_roundtrip` passed in 11.82 s. For Player UID 66, Windows reported one byte transferred for 70 → 75, then one for 75 → 70. Separate read handles through the existing review decoder confirmed Passing 15 and 14 in the same running career. The other 68 bytes in the sampled block, CA/PA and one unrelated player's sampled projection were unchanged. A delayed comparison matched the original. A separate `watford_passing_is_stable_across_fresh_reads` acquisition returned 14 twice. SHA-256 checks of both the copy and its source matched their pre-trial values.
- **Scope.** This confirms live memory readback. The in-game attribute panel was not inspected at 15. The fixture does not establish game persistence, recalculation after progression, a different career or build, a game-owned monotonic revision, or exclusion of concurrent engine changes. No production admission, Auto Match CA, bulk editing or installed Ctrl+S mutation follows. L5 and L7 remain blocked.

### QA isolation and FFI review

At the time of the trial, only the Windows unit-test build included the ignored trial. See the separate debug Editor integration below. The guard only samples ten fixed points in the verified foreground client (1920 × 1009, observed skin), checks ownership, focus, responsiveness, capture and input epoch, and rejects unknown layouts. No images are saved. A screen signature is a veto for this fixture, not proof that a game engine is idle.

The operator must independently verify the loaded copy. Its exclusive read lock and hash alone cannot identify the loaded file. The read-only enrollment binds a session fingerprint to the process lifetime, sampled career roots, object anchors, input epoch and observed contents. Keep it local. It is not a security credential or a globally unique revision. The test never accepts a caller-specified address, UID or value. Each transfer rechecks the bound process, object, input block and a committed private read/write region. The non-inheritable transfer handle is dropped before readback. No page protection changes or retries. This cannot make a remote read and write atomic. On ambiguous transfer or a failed compensation check, stop, do not save, and discard the disposable session. Never infer restoration from a failed test.

## Watford debug Editor integration

The normal installed Editor remains read-only. Ctrl+S rechecks the source, Ctrl+Z undoes the selected record's latest local change, and the 32-entry history is discarded on session invalidation. The local CA estimate is an explicit what-if action. It requires a complete eligible projection with no existing CA or PA overrides and never adjusts PA. The automatic recommendation still requires a certified profile.

The opt-in Windows debug feature `watford-qa` shares the supervised trial with the Editor. Neither the default build nor a standard release build includes this capability. After independently verifying the disposable copy, the operator must enroll the foreground Watford dashboard using the read-only `watford_enroll` test built with that feature. Keep the editor enrollment local. It is distinct from the unit-test enrollment because the operator must switch to the Editor to confirm. The game input epoch is pinned again on return to FM. The prior test-only result is not a GPUI interaction receipt.

A single reviewed UID 66 Passing change from 14 to 15 can offer confirmation for the paired operation. Confirmation expires after 30 seconds or earlier on ticket expiry, cancellation or draft changes. The operator has up to 12 seconds to return to the dashboard. The worker rechecks the session and contents, verifies 15 and immediately verifies compensation back to 14. Never save the trial. The draft remains local. Ctrl+Z has no process write authority. On uncertain outcome discard the QA session without saving. This workflow cannot establish in-game display at 15 or saved persistence.

Targeted checks passed for shortcut separation, record-specific grouped undo, cancellation, CA estimate eligibility and rejection of different QA targets or changes. Debug QA build and Clippy passed. The previous full 14-stage receipt belongs to `3a9af23` only.

### Supervised Editor result on 50b57a6

On 2026-12-22 the operator confirmed MH195-QA-B and the foreground Watford home screen showed 17 July 2012, 10:00. Read-only enrollment succeeded. In the Windows debug Editor Preview (FM2013 13.3.3f359652, 5,087 players), Massimo Ambrosini, UID 66, showed Passing 14, CA 144, PA 168 and estimated RCA 143. Increasing only Passing to 15 moved the draft RCA to 144. Ctrl+S reported matching inputs and no write. The operator confirmed the displayed 14 → 15 → 14 trial and returned to the FM dashboard.

The Editor worker reported two successful one-byte transfers, 70 → 75 and 75 → 70, with fresh readbacks of 15 and 14 respectively. The remaining sampled bytes, ability and control player stayed unchanged. The Editor displayed both verified results. Ctrl+Z then removed the single local draft. The debug application was closed. Source and disposable file hashes both matched the pre-trial baseline. No Save Game, Continue or reload occurred. No independent in-game view of 15, persistent edit, manual process undo or second-career proof follows.

The separate unsigned default build at this commit passed staged and installed startup smoke (five launches each, p95 629.50 and 481.72 ms, sampled peak private 74.80 and 74.94 MiB). Built and installed executable hashes matched. Both imported ReadProcessMemory and neither imported WriteProcessMemory. The debug QA executable imported both. This is a candidate-only result. A subsequent debug-only label change addresses the low contrast of the trial warning observed in light mode.

### Optional Watford inspection before restoration

The separate Windows debug QA operation `MH195-QA-B/66/14-inspect15-14` needs specific operator consent. Set it before read-only enrollment and use the matching Editor enrollment for that session. The immediate trial continues to use `MH195-QA-B/66/14-15-14`. Enrollments are distinct. Both are confined to UID 66 on the same locked disposable copy. No other field, value, process, career or installed build is authorized.

1. Confirm the Watford dashboard and a route to the correct profile first. Open a fresh Editor Preview. At least 70 seconds must remain on the original observation through the final check before applying. Only confirm the inspection button after reviewing the single change with Ctrl+S.
2. Return to the dashboard within 12 seconds. Wait for the independent readback of 15 and the inspection-ready message in the local worker output. View the player's Passing in FM and return to the Watford dashboard within 45 seconds. Do not save, continue, reload, switch games or exit the Editor.
3. After leaving the dashboard and returning, keep it idle. The worker requires a steady input epoch for at least 1.6 seconds and rechecks the original ticket, anchor, control and expected post-image before compensation. No transfer handle is held during inspection. If no departure was detected the worker can restore on a stable dashboard at 50 seconds. The worker stops waiting after 60 seconds. A modal veto, stale session, lost target or uncertain result requires discarding the disposable session without saving. Never assume restoration on timeout.
4. Check the final verified 14 in the Editor and the original file hashes. The worker does not infer a successful visual inspection from a screen change. Record the independent in-game observation separately.

The CA draft action uses the same evaluation as its preview. Subsequent edits invalidate a derived CA for that player while preserving manually entered CA. Undo restores the draft values and their provenance together. A reason is shown for an existing match, unsupported position approximation, multiple positions or incomplete inputs. RCA above PA is informational. No automatic CA or PA write is authorized.

Targeted Windows checks passed for the idle-dashboard timing, draft CA eligibility and PA preservation, grouped undo and invalidation of a previous estimate. Strict Clippy passed for the QA feature. These checks cover code behavior only. The supervised result on `50b57a6` used immediate compensation and did not establish in-game presentation of 15.

### Watford in-game Passing inspection on 6b9a616

On 2026-12-23 ICT, FM2013 13.3.3f359652 loaded the disposable MH195-QA-B career. The search screen identified the save by name. Watford home showed John Smith and 17 July 2012 at 10:00. The Windows debug Editor observed 5,087 players. For the inspection operation above, read-only enrollment passed with `cargo test --locked -p managerhub-fm-live --lib --features watford-qa watford_enroll -- --ignored --nocapture`. The supervised write was triggered separately through the Editor.

| Point | FM2013 display for Massimo Ambrosini, AC Milan, ID 66 | Editor evidence |
| --- | --- | --- |
| Before | Profile showed Passing 14. | CA 144, PA 168, estimated RCA 143. Ctrl+S reviewed one Passing change from 14 to 15 and reported matching inputs. |
| After confirmation | Back initially returned to Profile showing 14. Selecting Overview → Attributes showed Passing **15** under Technical. | The worker reported one byte transferred from 70 to 75 and read back Passing 15 before the visual check. |
| After returning to Watford home | Reopening Attributes showed Passing **14**. | One byte transferred from 75 to 70. Fresh readback and the Editor confirmed restoration to 14. Ctrl+Z cleared the remaining local draft. |

Use the Attributes tab for the visual comparison. The initial Profile view alone did not reflect the change. This observation does not establish the cause of the discrepancy. Both checks reported unchanged neighboring bytes, ability and control player. The draft RCA moved to 144 and the multi-position notice required manual CA review. Auto Match remained off and neither CA nor PA was edited.

The original and QA copy had matching unchanged SHA-256 values before and after the trial. No Save Game, Continue or reload occurred between application and recovery. This establishes in-session visibility for one player and field on this copy only. Saved persistence, another independent career, general engine-state detection, manual live undo and production certification remain open.

### Per-field Editor review on 2e239a4

Windows, 2026-12-23 ICT. Ctrl+S checks the selected player's supported numeric drafts against an uncached read. The review shows all edited fields with missing or changed values first. Matching displayed values are insufficient when unrounded ratings, positions or ability inputs differ. The draft survives a failed comparison. Editing or dismissing the review cannot lift the estimate restriction, which is scoped to the affected player and session. Discard uses the local edit history. It does not overwrite FM or adopt the fresh value as a new baseline.

- `cargo test --locked -p managerhub-desktop-native --features watford-qa --bin managerhub-desktop-native -- live_review:: preflight::` passed 8 focused checks. Coverage includes seven edits, another player's draft, unavailable data, a conflict where FM equals the draft, and invalidation despite equal display values.
- `cargo clippy --locked -p managerhub-desktop-native --features watford-qa --all-targets -- -D warnings` and `cargo clippy --locked -p managerhub-desktop-native --bin managerhub-desktop-native -- -D warnings` passed.
- `MANAGERHUB_QA_INSTALL=1` with `node scripts/gpui-stage-release.mjs --smoke --installed-smoke` built the default unsigned candidate and upgraded the QA account. Five launches per mode passed. Portable and installed startup P95 were 521.81 and 459.79 ms. Sampled peak private memory was 76.1 and 74.8 MiB respectively. Mean idle CPU was 0% in both samples.

The installed Editor Preview observed FM2013 13.3.3f359652, 17 July 2012, 5,087 players. For UID 66 the original / draft / FM columns showed Corners 4 / 5 / 4 and Crossing 11 / 12 / 11. Discarding Corners kept Crossing, then Ctrl+Z restored both drafts. With UID 66 still marked for two edits, UID 1145 offered estimated draft CA 136 → 143 after a left foot change from 5 to 6. Ctrl+S displayed only UID 1145, with CA 136 / 143 / 136 and left foot 5 / 6 / 5. PA remained 150. Discarding the foot edit also cleared the dependent CA draft. Both checks reported matching inputs and no write. The app was closed without saving. No live conflict was induced. This checks draft behavior only. It does not validate the RCA formula or extend the Watford write trial.

### Watford QA launcher and draft Auto Match CA

The initial launcher on cc15eb7 used a separate **ManagerHub QA - Native Writer** shortcut. The inspection instructions below now apply only with the optional `-InspectPassing` switch. For the current shortcut see [single-field Watford checks](#single-field-watford-checks). This local debug package is excluded from installer staging and distribution. It uses the existing Watford inspection protocol. No enrollment or reusable native session key is stored in the shortcut.

- Choose **No** for draft-only operation. In Editor preview, edit a rating for a player with eligible inputs. Choose **Enable Auto Match CA · estimated draft** to follow the estimate for that player. The button is available only for a complete supported single-role estimate within known potential. A higher RCA remains advisory. Tracking re-evaluates on each eligible rating, foot or position edit. An explicit CA or PA override, missing inputs, loss of eligibility or clearing the draft ends tracking. Ctrl+Z restores the previous input and estimate together. PA and game CA are never adjusted by this operation.
- Choose **Yes** only with the confirmed disposable MH195-QA-B copy open at Watford home on 17 July 2012. Bring FM to the foreground within eight seconds and keep the dashboard idle until ManagerHub opens. The launcher runs only the exact read-only enrollment test and supplies its challenge to the debug Editor. Wrong file, layout, version, or unstable inputs prevent enrollment.
- To review the single authorized operation, open Editor preview, select Massimo Ambrosini (UID 66), make Passing 14 → 15 the only draft change and press Ctrl+S. Confirmation is separate. After confirming, return to Watford home within 12 seconds. Inspect Attributes, then return home within 45 seconds for the guarded restoration to 14. Do not save or advance the game. If restoration is uncertain discard the disposable session without saving. No live operation is triggered by opening the shortcut or pressing Ctrl+S.

Local assembly uses `cargo build --locked -p managerhub-desktop-native --features watford-qa` and the executable reported by `cargo test --locked -p managerhub-fm-live --lib --features watford-qa --no-run --message-format=json`. Place the debug editor, the latter executable renamed to `watford-check.exe`, and `scripts/qa/watford-editor.ps1` in their own directory. The local `qa-files.json` contains `editor` and `reader` SHA-256 values for those two executables. Start the script under PowerShell 7 with STA. Its `-CheckOnly` mode verified both binaries, exact enrollment selection and the fixture hash on 2026-12-23 without accessing FM.

The focused Windows command `cargo test --locked -p managerhub-desktop-native --features watford-qa --bin managerhub-desktop-native -- live_review:: preflight::` passed 9 tests. Clippy passed with warnings denied for both the default binary and all Watford QA targets. The test results cover grouped undo, player isolation, already-matched CA and preservation of manual ability drafts. They do not certify the formula, live CA changes, persistence or production writes.

### Single-field Watford checks

2026-12-23 ICT. The FM2013 menu displayed MH195-QA-B as the last career. Load Last Game opened John Smith’s Watford home, 17 July 2012 at 10:00. The original shortcut failed to enroll when FM lost focus. Repeating the read-only enrollment with FM in front succeeded. The QA Editor was launched directly with that enrollment. The operator used Ctrl+S and the separate confirmation for Passing. With the dashboard held idle the inspection path verified 15 and restored 14. In a separate local draft for UID 1145, left foot 5 → 6 and then Finishing 17 → 18 moved estimated CA from 143 to 145. Fresh review returned game CA 136, foot 5 and Finishing 17. PA remained 150.

The updated local launcher defaults to one named rating or position on UID 66 in the disposable copy. Select Yes only with that career open. Return to the dashboard, click a blank area and leave FM foreground. Enrollment can wait an extra 15 seconds for focus, with no transfer retries. In Editor preview, change one rating, press Ctrl+S, inspect the field and values, then confirm only the authorized trial. Return to Watford home within 12 seconds and stay idle until the Editor verifies restoration. Do not save or advance. A new trial needs a new enrollment. The previous inspection mode remains bound to Passing 14 → 15 → 14. The launcher and challenge are separate from the normal installer.

- Windows `cargo test --locked -p managerhub-fm-live --lib --features watford-qa -- watford_qa::` passed four tests with three explicit operator tests skipped. Clippy passed on both crates with `--all-targets -- -D warnings` in default and Watford QA configurations. The local package passed `watford-editor.ps1 -CheckOnly`.
- The updated enrollment executable ran `--ignored --exact platform::watford_qa::watford_enroll --nocapture` on the same live fixture. All 64 named fields had eligible read-only plans. Each proposal is bounded to its field type and restoration preserves the exact original value. The Editor was started with the verified enrollment via the command line. The revised interactive PowerShell prompt was not retested end to end.
- Ctrl+S offered Corners 4 → 5 → 4. Ctrl+Z cancelled that draft without writing. The revised single-field path then applied Passing 14 → 15, verified and restored 14. Both readbacks checked the complete rating and position block against the expected image, ability summary and a second player. Ctrl+S after success offered review without another transfer. Both QA file hashes matched the pre-test values. No FM save or Continue occurred.
- Other field writes, direct CA/PA changes, game persistence, other player/career coverage, engine-owned safe-state and generation detection, and production readiness are not established. Automatic tracking remains an experimental local estimate with no independent RCA labels.

### Watford remaining 63 round trips

On 2026-12-23 ICT the owner authorized a no-save trial on MH195-QA-B, Watford, 2012-07-17, FM2013 13.3.3f359652, UID 66. The Windows test harness exercised the same transition as the single-field Editor. The session challenge covered the ordered field plans and baseline. Passing was excluded.

- `cargo test --locked -p managerhub-fm-live --lib --features watford-qa -- watford_qa::` passed four checks with four operator tests ignored.
- On the approved fixture the test executable ran `--ignored --exact platform::watford_qa::watford_enroll --nocapture` followed by `--ignored --exact platform::watford_qa::watford_remaining_roundtrips --nocapture`. Both passed. The latter took 47.21 s.
- All 48 remaining attributes and 15 position or foot fields completed one change and exact restoration each. Each of 126 one-byte transfers had a fresh readback checking the 69-byte block, decoded values, ability summary and control player. Each restoration also matched the baseline after 600 ms. Passing stayed at 14. CA and PA were unchanged. Both QA save file hashes were unchanged. No Continue or Save Game occurred.
- Together with the earlier Passing inspection, this covers 64 individual memory round trips on one player. Only Passing was inspected visually in FM. This trial establishes neither persistence nor a general transaction across players, careers or engine states. Production L5 remains blocked.
