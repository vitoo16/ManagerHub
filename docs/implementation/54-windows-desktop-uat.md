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
