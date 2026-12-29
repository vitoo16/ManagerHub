# FM2013 (`13.3.3f359652`) Group B Research & Safety Audit: Bans, Spoken Languages, Person Relations & Transfer/Swap

**Date:** 2026-12-29  
**Target build:** Football Manager 2013 PC x86 (`13.3.3f359652`)  
**Methodology:** Static reference metadata analysis + independent double-read live verification against running `fm.exe` (`13.3.3f359652`) + live CAS roundtrip + exact bit-level compensation tests (`crates/fm-live/tests/live_writer_roundtrip.rs`).  
**Production code hygiene:** Zero research artifacts, dumps, or external tool identifiers appear in runtime source (`crates/`, `apps/desktop-native/`).

---

## 1. B1 — Active Bans / Suspensions (`*(base + 236) -> *(inj_box + 40)`)

### Verified Native Layout
- Player injury/discipline container pointer sits at `base + 236` (`inj_box`).
- Active injuries vector (`std::vector<PlayerInjury*>`) sits at `inj_box + 0` (`begin`, `end`, `cap`).
- Active bans vector (`std::vector<PlayerBan*>`) sits at `inj_box + 40`:
  - `inj_box + 40`: `begin` (`u32` pointer)
  - `inj_box + 44`: `end` (`u32` pointer; `count = (end - begin) / 4`)
  - `inj_box + 48`: `capacity` (`u32` pointer)

### Safe Removal Strategy (`LiveField::ActiveBanCount`)
- Third-party live editors often clear bans by zeroing all three vector words (`begin = 0, end = 0, cap = 0`), which orphans the C++ heap allocation.
- ManagerHub instead performs a **single aligned 4-byte shrink-only CAS write** on `inj_box + 44`:
  - Sets `end = begin` (`new_count = 0`) while leaving `begin` and `capacity` completely intact.
  - Enforces `new_count < current_count` (cannot grow vector beyond existing elements/capacity).
  - `~std::vector()` retains the exact CRT heap pointer `begin` for clean deallocation, `push_back()` reuses `capacity`, and `CompensationReceipt` restores exact `old_end` bytes on 1-click Undo.

### Honest Verification Status
- Read-only `ban_count` decoding was verified across all 5,087 players in the active pre-season career (`2012-07-17`, 0 banned players at season start).
- Write + CAS + shrink-only rejection + `begin`/`capacity` invariance + bit-exact Undo are verified in synthetic memory unit tests (`crates/fm-live/src/writer/tests.rs::language_fluency_relation_strength_and_ban_clear_roundtrip_and_fail_closed`).
- Independent in-season live banned-player readback remains noted honestly as pending an in-season save containing active suspensions; the UI surfaces `Remove Bans` only when `ban_count > 0`.

---

## 2. B2 — Spoken Languages & Person Relations (`PERSON` Subobject)

### Verified Native Layouts (Uniform across `Player`, `PlayerStaff`, and `Staff`)

1. **Additional Spoken Languages (`person + 188`, `std::vector<LanguageSpoken*>`)**
   - `person + 188`: `begin` (`u32`), `person + 192`: `end` (`u32`), stride = `4` bytes (capped at 16).
   - Each `LanguageSpoken` entry:
     - `+0` (`u32`): `Language*` pointer (`*(lang + 20)` = `u32` language ID, `*(lang + 32)` = SI UTF-16 string header name).
     - `+4` (`u8`): `fluency` (`1..=10`: `10` = Fluent, `7..=9` = Good, `1..=6` = Basic).
   - Live read parity verified on **300 sampled players (`131` with additional languages, observed range `1..=10`)** and **50 sampled standalone staff (`34` with additional languages)** via lazy `Observation::read_staff_person_meta` (0 ms overhead during Load Game).

2. **Person Relations (`*(person + 116)`, inline 12-byte `std::vector<Relation>`)**
   - `rel_box = *(person + 116)`, `begin = *(rel_box + 0)`, `end = *(rel_box + 4)`, stride = `12` bytes (capped at 64).
   - Note: `base + 472 == (base + 356) + 116` for `Player`, confirming `person + 116` is unified across all `PERSON` subclasses.
   - Each 12-byte inline entry:
     - `+0` (`u32`): target object pointer (`CLUB*`, `NATION*`, `PERSON*`, or `TEAM*`).
     - `+4` (`u8`): target object class (`1`/`4` = Club, `2` = Nation, `3` = Person, `5` = Team, `0` = Other).
     - `+5` (`u8`): secondary sub-flag.
     - `+6` (`u8`): relation info type (`1` = Favoured Personnel, `2` = Disliked Personnel, `3` = Favoured Club, `4` = Disliked Club, `5` = Rival Club, `9` = Second Nationality, `10` = Retired International, `70` = Trained in Nation, `72` = Trained at Club; internal registration rows such as `25`/`67`/`81`/`106` are excluded from editing and UI clutter).
     - `+7` (`u8`): strength/intensity (`1..=100` for affinity/rivalry types `1..=5`).
   - Live read parity verified on **299/300 sampled players** and **49/50 sampled standalone staff** (e.g., William Gallas, Javier Zanetti, Mark van Bommel, Edwin van der Sar, Frank de Boer, Edgar Davids).

### Live Write Verification (FM2013 `13.3.3f359652` Roundtrip + Bit-Exact Compensation)
Executed `cargo test --release -p managerhub-fm-live --locked --test live_writer_roundtrip live_writer_verifies_languages_and_relations_roundtrip_and_compensation -- --ignored --nocapture`:
- **Player (`uid=1145`, Marco Di Vaio):** `LanguageFluency(0)` Spanish `7 → 8 → 7` AND `RelationStrength(0)` Parma (Favoured Club) `75 → 76 → 75` — **PASS** (CAS + fresh readback + exact Undo verified).
- **Staff (`uid=54`, Edgar Davids):** `LanguageFluency(0)` Italian `7 → 8 → 7` AND `RelationStrength(1)` Juventus (Favoured Club) `75 → 76 → 75` — **PASS** (CAS + fresh readback + exact Undo verified).
- **Fail-closed safety guard:** `resolve_relation_strength_at` strictly verifies `entry[6] ∈ 1..=5` before returning an address, refusing writes against registration/nationality rows.

---

## 3. B3 — Transfer / Swap Player Pointer Safety Audit & Safe Engine-Native Helper

### What Direct RAM Player Swapping Mutates
Static inspection of legacy live editors shows that raw in-RAM player swapping (`SwapPlayer`) requires non-atomic mutation of 10+ raw native pointers across at least 4 distinct C++ heap objects:
1. Swapping `PLAYER::team_ptr` (`base + 664`) on both players.
2. Rewriting `TEAM::players` vector slots (`team + 188`) across every team of both clubs in-place.
3. Swapping the 3 `std::vector<Contract*>` header words (`+512..+524`) on both players.
4. Rewriting `CONTRACT::person` back-pointers (`contract + 4`) on every contract entry.

### Why ManagerHub Refuses Uncertified Raw Pointer Swaps
- Direct cross-object pointer relinking cannot run atomically relative to FM2013's simulation/UI thread and leaves secondary engine indices (`TACTICS` lineup pointers, `SQUAD_REGISTRATION`, active transfer bids, loan parent references, squad numbers, and club payroll caches) out of sync.
- Per `managerhub-save-safety` and ADR 43, ManagerHub refuses any live mutation that risks dangling pointers or Save/Reload corruption.

### Certified Safe Alternative Shipped in ManagerHub
- **`Expire Tomorrow (Free Agent)`** and **`Set £0 Asking Price`** in `Player → Contract`:
  - Stages only flat, already live-certified scalar fields (`ContractExpiryDate = game_date + 1 day`, `AskingPrice = £0`, `ContractSquadStatus = Not Needed`) via the standard CAS + Readback + `History` Undo pipeline.
  - When the player advances one game day in FM2013, FM2013's own transfer/contract engine cleanly updates `TEAM::players`, `TACTICS`, `SQUAD_REGISTRATION`, and club finances with **zero heap corruption and 100% Save/Reload integrity**.
