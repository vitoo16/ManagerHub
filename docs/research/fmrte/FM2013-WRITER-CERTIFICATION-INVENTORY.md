# FM2013 writer certification inventory

Target executable build `13.3.3f359652`. The experimental writer admits only a verified AFE v4 profile whose save metadata explicitly identifies that build and whose database layout is `0x774`. It also verifies the source fingerprint and incoming HMAC before applying edits. The production app provides Save As preview. Each field below remains **uncertified**.

Sources for field admission and serialization are [the draft transaction engine](../../../packages/domain/src/fm2013-offline/editor-transactions.ts), [the experimental writer](../../../packages/domain/src/fm2013-offline/writer.ts) and [the synthetic roundtrip tests](../../../packages/domain/src/fm2013-offline/writer.test.ts).

## Field inventory

All rows have decoded-read and draft support when the underlying record or applicable optional field exists. The fixed-width writer implements those same listed patches for the target build. This is domain-level coverage and does not imply every field has an individual UI control. All numeric ranges are inclusive. Dates use a signed little-endian 16-bit day of year followed by an unsigned little-endian 16-bit year. Scaled ratings use a byte containing five times the displayed rating.

| Entity | Field keys | Encoding and accepted values | Dependencies | Synthetic write and re-decode |
| --- | --- | --- | --- | --- |
| Player | `actualCa`, `potentialAbility` | signed 16-bit LE, 1–200 | Explicit separate fields. CA-only edits keep PA and stored market value unchanged. | Both asserted; CA increase, decrease and unedited controls also asserted. |
| Player | `homeReputation`, `currentReputation`, `worldReputation` | signed 16-bit LE, 1–10,000 | Existing playing record and field mapping | Every listed field asserted in the mixed synthetic batch. |
| Player | `morale` | byte, 1–20 | Existing playing record | Asserted. |
| Player | `marketValueGbp` | signed 32-bit LE, 0–1,500,000,000 | Existing playing record. The decoded value is the stored market value. FMRTE XML General/Price uses its asking-value calculation. | Direct synthetic write asserted; CA-only invariance asserted on synthetic data and observed in the real-save roundtrips. |
| Player | `heightCm`, `weightKg` | signed 16-bit LE; height 130–225, weight 45–135 | Existing playing record | Every listed field asserted in the mixed synthetic batch. |
| Player | `leftFoot`, `rightFoot` | scaled byte, 1–20 | Existing playing record | Every listed field asserted in the mixed synthetic batch. |
| Player | `intCaps`, `intGoals` | byte, 0–250 | Existing corresponding record mapping | Every listed field asserted in the mixed synthetic batch. |
| Player | `weeklyWageGbp`, `contractExpiresAt`, `squadNumber` | signed 32-bit LE, 0–10,000,000 GBP; date; byte, 1–99 | Active contract and matching field offsets | All three asserted. |
| Player | `positions.*` | byte, 1–20 | Existing playing record; see the position list below | All listed positions asserted in a bounded synthetic field batch. |
| Player | `attributes.*` | scaled byte, 1–20 | Existing playing record. `punching` and `tendencyToPunch` share one stored field. Conflicting values are rejected. | All visible attributes asserted; shared-alias conflict rejected, both aliases explicitly acknowledged for certification plans. |
| Player | `hiddenPlaying.*` | scaled byte, 1–20 | Existing playing record | All hidden playing traits asserted. |
| Player | `personality.*` | byte, 1–20 | Existing PERSON_DATA record | All personality fields asserted. |
| Staff | `staffCa`, `staffPa` | signed 16-bit LE, 1–200 | Existing non-playing record; separate fields | Both asserted. |
| Staff | `homeReputation`, `currentReputation`, `worldReputation` | signed 16-bit LE, 1–10,000 | Existing staff field mapping | Every listed field asserted in the mixed synthetic batch. |
| Staff | `weeklyWageGbp`, `contractExpiresAt` | signed 32-bit LE, 0–10,000,000 GBP; date | Applicable active contract field and offset | Every listed field asserted in the mixed synthetic batch. |
| Staff | `attributes.*` | byte, 1–20; raw or scaled as listed below | Existing NON_PLAYING_DATA record | All raw and scaled staff ratings asserted. |
| Club | `balanceGbp` | signed 32-bit LE, −1,000,000,000–1,500,000,000 | Basic or full finance record and field offset | Asserted. |
| Club | `transferBudgetGbp`, `transferBudgetSeasonGbp`, `weeklyWageBudgetGbp` | signed 32-bit LE; both transfer budgets 0–1,500,000,000, wage budget 0–50,000,000 | Full finance record and respective offsets | All three budgets asserted. |
| Club | `trainingFacilities`, `youthFacilities`, `youthCoaching`, `youthRecruitment` | byte, 1–20 | Existing club record | All four facilities asserted. |
| Club | `yearFounded` | unsigned 16-bit LE, 1800–2100 | Existing club record | Asserted in the mixed synthetic batch. |
| Stadium | `capacity`, `seatingCapacity`, `expansionCapacity` | signed 32-bit LE; capacity 100–500,000, seating and expansion 0–500,000 | Existing stadium. A capacity or seating change must keep seating at or below total capacity. | All three asserted. Invalid seating relation rejected. |

Nested fields:

- Player positions: `GK`, `SW`, `DL`, `DC`, `DR`, `DM`, `ML`, `MC`, `MR`, `AML`, `AMC`, `AMR`, `ST`, `WBL`, `WBR`.
- Player visible attributes: `crossing`, `dribbling`, `finishing`, `heading`, `longShots`, `marking`, `offTheBall`, `passing`, `penaltyTaking`, `tackling`, `vision`, `handling`, `aerialReach`, `commandOfArea`, `communication`, `kicking`, `throwing`, `anticipation`, `decisions`, `oneOnOnes`, `positioning`, `reflexes`, `firstTouch`, `technique`, `flair`, `corners`, `teamwork`, `workRate`, `longThrows`, `eccentricity`, `rushingOut`, `tendencyToPunch`, `punching`, `acceleration`, `freeKickTaking`, `strength`, `stamina`, `pace`, `jumpingReach`, `leadership`, `balance`, `bravery`, `aggression`, `agility`, `naturalFitness`, `determination`, `composure`, `concentration`.
- Player hidden traits: `dirtiness`, `consistency`, `importantMatches`, `injuryProneness`, `versatility`.
- Player personality: `adaptability`, `ambition`, `loyalty`, `pressure`, `professionalism`, `sportsmanship`, `temperament`, `controversy`.
- Staff raw ratings: `adaptability`, `levelOfDiscipline`, `workingWithYoungsters`. Staff scaled ratings: `determination`, `player`, `goalkeepers`, `judgingPlayerAbility`, `judgingPlayerPotential`, `manManagement`, `motivating`, `physiotherapy`, `tacticalKnowledge`, `attacking`, `defending`, `fitness`, `mental`, `technical`, `tactical`.

The current synthetic suite rejects out-of-range values, conflicting aliases, stale source digests, bad signing keys, unexpected fields and invalid build labels. These checks cover in-memory copy generation. The local certification CLI tests file publication separately from the in-memory writer.

## Independent readback and game reload

The historical one-player CA experiment recorded on the local research branch at `5349343` observed CA through FMRTE and game load, advance, Save As, exit and reopen. It ran on older code and a save with `13.3.3` metadata. CA persisted and PA stayed stable. The stored market value and unrelated decoded bytes stayed stable while FMRTE XML General/Price changed. The asking-value path is identified below.

Read-only inspection on Windows checked six local inputs, five unique by SHA-256. They were all AFE v4. Three unique inputs reported `13.3.3`, one reported `13.3`, and one had no summary version. None declared `13.3.3f359652`. The current writer rejected the authentic career save at its build gate before signing, and both the in-memory bytes and original file digest matched afterwards.

The general experimental copy writer requires the exact build in the save metadata. The local workflow below admits one individually reviewed source through independent evidence of the producing executable. Real-game roundtrips cover a single CA increase, a single CA decrease and a two-player mixed batch on the enrolled source. FM2013 also opened a restored copy with the same SHA-256 as that source. Broader field and build compatibility remain open.

## Local CA certification workflow

A Windows Kernel/FileIO trace now attributes creation, writes and closure of a disposable AFE v4 file to the observed `13.3.3f359652` process. The game wrote `13.3.3` into the save summary and the database used layout `0x774`. The save and trace digests are retained in the private provenance receipt.

Use the [local CA certification command](../../../scripts/fm2013-ca-certification.mjs) on a reviewed source and its local trace. Provide `--source`, `--executable`, `--receipt`, `--trace`, a fresh `--output` path and one to four distinct `--player UID --ca VALUE` pairs. The repeated flags are paired by position. Review the displayed UID, CA change, PA and market value for every player, plus the output path, private backup path and preview digest. Add `--confirm` with that digest to publish the copy after user approval. The command verifies the receipt against the original source and raw trace digests. Before preview, enroll the independently reviewed source, receipt and trace SHA-256 values in the private Windows evidence store at `%LOCALAPPDATA%/ManagerHub/WriterCertification/reviewed-source.json`. The record has `schema: 1` and keys `sourceSha256`, `receiptSha256` and `traceSha256`. Enrollment is a trusted local operator action. The command cannot enroll a caller-supplied receipt. Neither artifact is included in production assets.

The certification entry point binds the exact executable and selected source, checks layout and HMAC, and allows one to four CA edits. The underlying writer checks non-CA database bytes and the re-decoded record set. The command verifies a backup in the private Windows evidence store, reopens and checks the staged output, then publishes it via an exclusive hard link. An existing destination causes failure. Keep the backup for recovery and discard the output if independent readback or game reload fails. Browser Save As remains preview-only in production. A successful local run is evidence for one field and one source, with game reload and independent readback recorded separately.

## 2026-11-29 authentic CA roundtrip on Windows

On writer commit `85e712002d2560486ab321160d5837a3661c707d`, the local CLI published a new copy of the enrolled save with one approved player CA change. FM2013 `13.3.3f359652` loaded the copy at 10:00 on 17 July 2012. The test accepted the default season expectations for the three managers, continued to 12:00, and saved a separate file. The FM2013 process exited fully. A new process reopened that file at 12:00.

| Observation | Source | Writer output before simulation | Game-resaved file after restart |
| --- | ---: | ---: | ---: |
| FMRTE 13.3.3.62 CA | 179 | 180 | 180 |
| FMRTE PA | 182 | 182 | 182 |
| FMRTE grid Value (EUR) | 30,341,549 | 30,341,549 | 30,341,549 |
| Stored market value read from the save (GBP) | 26,384,000 | 26,384,000 | 26,384,000 |
| FMRTE Potential Rating | 81.82 | 81.50 | 81.50 |

All three saves verified their HMAC-SHA512. Before game simulation, 773 of 774 archive members were byte-identical. The decompressed `game_db.dat` diff contained one changed CA byte and 64 integrity bytes. Its other bytes were identical. A separate decoded comparison verified CA, PA and stored market value for all 4,057 unedited players before simulation. The hashes of all three preexisting Phase D source files remained unchanged. Copying the private backup to a new local test file reproduced the enrolled source hash. A replay to the existing writer output failed and left that output byte-identical.

The independent observations cover the FMRTE grid. XML `General/Price` was not sampled in this run. The Potential Rating shift is an FMRTE display observation whose calculation was not verified. The roundtrip evidence is specific to this CA increase on this save and build. The production write capability remains pending the broader Phase D evidence.

## CA decrease, mixed batch and interruption coverage

The same enrolled save was used for two in-memory checks. One player decreased from CA 180 to 179. A separate output increased one player from 158 to 159 and decreased another from 175 to 174 in a single write. A fresh decode of each output verified its HMAC. All 4,058 decoded player records matched the source after applying only the selected CA values. The enrolled source SHA-256 remained the same. These executions created no save files. A stale baseline CA was also rejected.

The Windows publication test forces a separate publisher process to exit after the staging write while verification is pending. The original is untouched and the destination is absent. A subsequent verified write to the intended destination succeeds. The interrupted process can leave a private staging directory, which is never used as the committed copy. Additional tests cover verification failure and two publishers racing to the same new destination. The tests use synthetic files and establish process-interruption behavior before the exclusive link. Machine power loss and recovery inside FM2013 remain outside this test.

## FMRTE General/Price source

File-backed inspection of FMRTE 13.3.3.62 identified build-local method `0x0600103c` (`Player.ExportToXML`). It appends XML values in this order, matching the adjacent elements in the retained exports: `PA`, `CA`, `Price`, `Height`. The respective getter calls occur at IL offsets `0x0452`, `0x048b`, `0x04c4` and `0x04fd`. The `Price` slot calls `Player.get_AskValue` (`0x06000fea`). That path delegates to a calculation that uses `Player.get_Value` as an input and also accesses player reputation, team reputation, contract or transfer state and clause values. `Player.get_Value` (`0x06000fe8`) is separately implemented and reads a value through the player's memory address.

The retained real exports show XML asking value changing from 104,753,773 to 105,363,110 in the historical CA experiment, while the stored market-value field and FMRTE grid Value were stable. The XML field is an asking-value output. The precise input contribution to that historical change and its currency semantics were not established. No XML asking-value field is exposed as a native writer target.

## Authenticated CA decrease and mixed-batch game roundtrips

Both approved local copies were written on commit `d61f17997e671c457305c651d6b00ef30c0bad01`. The initial outputs differed from the source by one CA byte in the decrease case and two in the mixed batch. In each case, 64 HMAC bytes changed and the remaining 773 archive members were byte-identical. A fresh decode preserved every unrelated player, staff, club and stadium record. All preexisting Phase D source hashes matched.

On build `13.3.3f359652`, FM2013 opened the byte-identical recovery copy at 10:00 on 17 July 2012. For each edited output, the test accepted the three managers' default season expectations, advanced from 10:00 to 12:00 and saved to a separate file. After the game fully exited, one new process reopened each resaved file at 12:00, with FMRTE 13.3.3.62 reattached for each readback.

| Scenario | Original CA | CA before simulation | CA after resave and restart | PA across reads |
| --- | ---: | ---: | ---: | ---: |
| Single decrease | 180 | 179 | 179 | 180 |
| Mixed batch, increase | 158 | 159 | 159 | 172 |
| Mixed batch, decrease | 175 | 174 | 174 | 178 |

FMRTE grid Value and the decoded stored market value for the three players agreed with their respective baselines across the observed stages. The other case's selected players served as controls in each resaved file. Both game-resaved files passed HMAC-SHA512 verification, and all three CA, PA and stored value records matched the expectations for their case. These results cover the tested CA scenarios on one Windows build and source. Wider field and source coverage remains pending.

## Remaining Phase D acceptance — consolidated scope (2026-11-29)

Reuse the completed evidence above; do not modify or reopen the previously enrolled career merely to replay it. This is a reduced manual verification plan, not a certification result, a change to writer permissions, a reduction of CI coverage, or a change to the 27-module product scope.

| Work | Decision | Required evidence |
| --- | --- | --- |
| Single CA increase, decrease and two-player mixed edits on the enrolled career | Complete for the observed source; do not repeat | Existing independent FMRTE readback, game restart/reopen, authenticated copy, unchanged original and unrelated data |
| Backup recovery on the enrolled career | Complete for the observed source; do not repeat manually | Existing byte-identical restoration and successful game opening |
| Rejection, interrupted publication, verification failure and competing destination | Keep automated regression coverage; no additional manual destructive exercise | Existing tests remain mandatory in final CI |
| Independent-source CA validation | One consolidated case on a distinct career, not a resave, backup, renamed file or copy of the enrolled career | One mixed CA increase/decrease batch on independently enrolled AFE v4 layout `0x774`, exact producing executable `13.3.3f359652`, incoming HMAC, source SHA-256 and private receipt/trace binding |
| PA, attributes, contracts and other entity fields | Not a prerequisite for a **CA-only** acceptance decision | Individually verify each field/offset and applicable record variant before enabling it. Untested fields stay preview/draft-only. |
| Other editions, builds, formats, structural edits and live-memory writes | Out of scope for this CA candidate | Separate compatibility and safety evidence; do not extrapolate from the CA case |

### One remaining CA batch

1. Select one independent career created/saved by the exact target executable. Confirm its distinct lineage and content, layout, source authentication and enrollment against its own provenance receipt/trace; existing evidence for another career cannot authorize this one. No raw save, trace, executable, or private player identifiers belong in Git.
2. Preview a single mixed batch with distinct players, including at least one CA increase and one decrease. Prefer four suitable players if readily available, exercising the CLI's current four-target cap without another game cycle; otherwise two suffice for the mixed-case replication and the actual tested batch limit must be stated. Select valid non-boundary targets, preferably at different clubs, with no implicit PA or other field edits. Confirm the exact preview digest and a fresh destination once.
3. Reuse the existing copy/backup publication safety path. Verify a distinct backup with matching SHA-256, immutable source, incoming/output HMAC, exact selected CA changes, unchanged PA/stored market value and unrelated records/bytes before game simulation. Any mismatch stops publication/acceptance. Reopen a recovery copy manually only if recovery behavior changes or the backup verification fails.
4. Open the new copy in FM2013, independently read all edited players with FMRTE, advance once, resave separately, fully exit and reopen once, and independently read the same targets and controls again. Verify the resave HMAC and retained CA/PA/value observations; do not confuse derived FMRTE XML asking value with stored market value. Record one consolidated Markdown receipt with the actual results and limitations.

### Non-CA rollout and release boundary

The CA certification entry point currently accepts only CA; do not pass PA, attributes or contracts through it. After CA-only acceptance, validate explicitly admitted non-CA fields using the bounded local verification candidate below: PA first; then attributes/positions/traits and applicable contract fields; then staff, club and stadium fields. Group disjoint records and compatible field changes in shared output/game cycles, but compare every included field individually and preserve field-specific validation, optional record/offset checks, unrelated-byte invariance, consent, backup, and independent readback. Do not infer support for a whole field group from one representative offset. No requirement to manually test every possible numeric value when automated boundary and negative cases cover the relevant contract.

Keep production Save As preview-only until review and the actual independent-career CA evidence meet the exact-build safety gates and the production consent/backup/copy path is implemented and verified for the admitted scope. A later CA-only release must limit enabled fields, build, source compatibility and batch capacity to the accepted evidence; unsupported writes remain disabled. Preserve the existing field inventory and automatic regression/CI stages. Run one Windows Release CI on the final clean implementation candidate, not after every manual scenario; the earlier receipt belongs to its recorded commit. Do not mark PR #123 accepted or merge on this documentation change alone.

## Field-specific implementation candidate (2026-11-29)

PR #123 extends the existing local certification path to prepare the remaining field batches without enabling native writes in the production browser. The previously reviewed CA-only command remains available, with the same four-target maximum and exact preview confirmation. Both commands use one Windows enrollment, source authentication, backup, staging and exclusive-publication workflow.

### Local field verification command

Create a private plan file (never commit real values). Its schema is exactly `schema: 1`, `sourceSha256` (the enrolled source digest), and `targets`, a list of 1–64 explicitly reviewed scalar edits. Each target has `entityKind` (`player`, `staff`, `club`, `stadium`), `uid`, `field` (the draft field key or e.g. `attributes.finishing`), `before` (independently observed baseline), and `after` (requested value). Values must be different and known; a missing baseline, unsupported field, duplicate target, conflicting dependency, or unexpected normalized change aborts. `attributes.punching` and `attributes.tendencyToPunch` are two names for one physical field and must both be acknowledged with identical intended values when included. Do not derive other values or modify CA/PA implicitly. Example structure (illustrative placeholders, not real source evidence):

```json
{
  "schema": 1,
  "sourceSha256": "REPLACE_WITH_ENROLLED_SOURCE_SHA256",
  "targets": [
    { "entityKind": "player", "uid": 12345, "field": "potentialAbility", "before": 170, "after": 171 },
    { "entityKind": "player", "uid": 12346, "field": "attributes.finishing", "before": 14, "after": 15 }
  ]
}
```

On the authorized Windows machine, run the local command from the repository root:

```powershell
node scripts/fm2013-field-certification.mjs --source $source --executable $fmExe --receipt $receipt --trace $trace --plan $plan --output $newOutput
```

Review the exact displayed before/after changes and output/backup paths. Append `--confirm $previewDigest` only after approving this precise plan. The command refuses unreviewed sources, invalid executable fingerprints, unsupported layout, stale baseline, existing destination, or changed staged copy. It returns `certified: false` even on successful publication; game/FMRTE readback is separate. Use the CA-specific command for the remaining CA-only mixed batch. After that, use grouped non-CA plans to minimize game open/advance/resave/restart cycles while preserving individual field evidence.

### Implementation safeguards

- `FixedWidthPatch` stages only explicit little-endian scalar edits in a separate copy, rejects invalid bounds, overlapping/duplicate offsets and writes into the integrity trailer. The shared punching alias is written once. Final raw member verification and all-domain decoded comparisons still run.
- The writer derives from an owned source snapshot (including mutable in-memory byte inputs). Both the experimental UI and writer require the exact layout as well as the declared build. Coarse summary versions remain rejected by the browser writer; only the enrolled local path can admit the traced `13.3.3` summary. The exact executable hash is checked at preview and write.
- The local certification plan calls the existing canonical draft validators/normalizer, not a separate set of field rules. An exact normalized diff is required to match every explicitly reviewed before/after target. No new format offsets or writer fields were invented.
- Production code contains only necessary format and compatibility contracts. The production build did not contain the local certification admission/writer implementation; the production Save As UI remains preview-only. No Auto Match or automatic PA change is enabled.

### Development verification (Linux; not Windows Release)

The worktree started on PR #123 `a22a9f71a2ae47692f977fd0d92b0ab2459a8bf8`, based on accepted `main` `8f1e326b11c04fbf2f77a1f6e597582e6b01e813` (PRs #120–#122 integrated). Reused the installed dependency tree for the identical lockfile. No private save, executable or trace was available or touched.

| Check | Observed result |
| --- | --- |
| Lint and format | PASS |
| TypeScript | PASS after correcting the mutable-input test's Node-only type usage |
| Vitest | 340/340, across 48 test files; targeted final field suite 8/8 after the test-only correction |
| Node AFE / FM2013 / CI | 59/59 + 81/81 + 3/3 = 143/143 |
| Production build | PASS, unchanged budgets; initial 449.0 KiB raw / 139.7 KiB gzip, 234.4 KiB fonts |
| Playwright | 202 cases registered across desktop/mobile; browser runtime not executed |

Synthetic coverage now includes a 41-field mixed roundtrip across all four entity types (with no implicit CA edit), all listed nested visible/hidden/personality/position/staff ratings in bounded batches, safe byte encoding, overlaps, trailer protection, mutable source snapshot, stale baseline and alias admission, mismatched layouts, exact executable rejection and command selection boundaries. These are implementation/synthetic results only. The real-career evidence recorded above concerns prior commits; it is preserved and does not become a receipt for the new candidate. The independent career, review, game reload for newly admitted fields, production writer consent/backup admission, and exact final Windows Release gate remain outstanding. No acceptance ledger promotion or merge is implied.
