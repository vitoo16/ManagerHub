# Native live dual Staff facets and missing-type research tooling

Continuation of [50](50-native-live-club-contract-observation.md) and
[51](51-native-live-season-layouts.md). This is partial L2/L3 development,
not verified independent Staff discovery, a complete staff database,
a Stadium decoder or a certified editor.

## Staff facet of a shared person

The exact-build reader already observes two types, ordinary Player and
PlayerStaff (native RTTI `.?AVACTUAL_PLAYER_AND_NON_PLAYER@@`; see
[reference comparison](../research/fmrte/19-fm2013-reference-comparison.md)).
The source snapshot maintains a single address-free identity per
retained UID; ambiguous duplicate identities are excluded before
projection. It does not certify current job or employment.

`RosterObservation::staff` and `browse_staff` expose a typed, borrowed
`StaffFacet` only for retained dual-class people. The bounded name/UID
search uses the same snapshot and at most 100 rows per page. A normal
Player cannot become Staff through lookup or navigation. The facet
does not expose player ability/attributes/positions as staff data. It
shares only name, UID, the existing first-contract team-to-club link
(not employer classification), and the existing editor-restricted
biography and unclassified contract observation. The wrapper enforces
the mode before accessing editor data, also for inconsistent internal
projections. No extra scan, process read, raw address or second
person database.

The Staff (dual) explorer has independent search, selection, pagination
and a distinct profile. Player ↔ Staff links use the exact shared UID;
a Club link opens only the exactly matching nonconflicted Club index row.
Club linked-player rows can open the dual staff facet without asserting
staff membership.
Refresh, detach, change of observation mode and expiry clear selection
and unsaved statistics layout drafts. Staff has Overview, Coaching,
Contract, Career, Season Stats, Tactics and Editor (Editor Preview only)
tabs. Staff-specific coaching, employment, preferences, career values
and CA/PA remain explicitly not decoded, never substitute Player
attributes. Shared contract slots are labelled unclassified for both
facets, not separate staff contracts. Season Stats uses the Staff-only
custom column registry and persisted preference; there are still no
observed season rows.

No standalone Staff or Stadium class was proven in the available
reference docs; there is no Stadium explorer pretending to contain
identified records. Empty or filtered staff results never imply that
the game contains no staff.

## File-only RTTI inventory for the remaining types

The existing PE32 MSVC RTTI finder is extended with a bounded inventory
mode. It searches actual decorated class-name candidates in readable
nonexecutable sections by literal keyword, validates ASCII/name length,
aligned candidate descriptors, complete object locators with their
reported subobject displacement, mapped class hierarchy/self-base,
and three virtual function targets in executable sections. All
candidate vtables and subobject displacements are reported; ambiguous
results are not resolved by taking the first hit. A matched string
without a valid chain stays only a name candidate. The strict original
exact-name/exact-displacement finder and its existing evidence contract
are retained. Inventory is capped at 512 descriptors, locators and
vtables; overlimits and malformed PE layouts fail closed.

The research-only entry point uses the existing bounded opened-file
reader and exact SHA-256 + image-size profile before producing any
inventory:

```powershell
node scripts/fm2013-rtti-inventory.mjs --exe 'C:\Path\To\fm.exe'
```

Keywords are search terms, not asserted native type names: staff,
non-player, stadium, ground, season, statistic and competition families.
The output prints file-relative RTTI candidates only and explicitly
marks runtime, layout, live-read and writer verification false. No
target is executed or attached, no save is opened, and no
runtime profile is changed. No private binary or raw evidence is
committed. This is a research input to independent class/layout
validation, not a substitute for it. A missing result does not prove
that a type does not exist or is not used.

## Verification

Added a synthetic Rust test of Staff-only filtering, bounds, shared UID,
public-mode isolation and editor biography/contract gating; it has not
run because neither Cargo nor rustc is installed here. The actual
Windows FM2013 process and exact executable are also unavailable.
Existing PE tests plus four new inventory tests pass (8/8), including
multiple subobject offsets, unproven names, ambiguity, bounded inputs
and wrong-build rejection. Full regression commands passed: `npm run lint`, `npm run check`
(475 Vitest, 157 Node tests, typecheck, build and bundle budget),
`npm run format:check`, and `git diff --check`. These do not establish
native compilation or game acceptance.

No L0–L7/D0–D6 gate or field is promoted. Live writing and production
file writing remain disabled. Independent Windows evidence is required
for Staff/Stadium types, public season statistics and active-career
identification before adding offsets or claiming live Apply.
