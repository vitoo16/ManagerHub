# ManagerHub — Rust desktop UI/UX research and native-renderer decision brief

**Date:** 2026-12-04 | **Reviewed baseline:** [main@2998b193b714a6d82acd1a92ffe1b59f15050ea0](https://github.com/vitoo16/ManagerHub/commit/2998b193b714a6d82acd1a92ffe1b59f15050ea0) (PR #148).  
**Status:** research and recommendation only. No dependencies, product code, existing skills, migration gates, ledger states, save permissions or approved architecture changed. No runtime benchmarks conducted here.  
**Owner clarification:** distinguish the existing Rust-first application from a possible fully Rust-authored, WebView-free GUI. The latter needs an explicit architecture decision, not an accidental expansion of the existing migration.

## Executive recommendation

The project is already Rust-based: native codec/session/domain crates and Tauri host are present. The renderer remains React/TypeScript by the approved architecture, deliberately preserving the existing 27-module UI and tests. Rust-first does not mean every UI file is Rust. A pure native UI is a legitimate alternative if the owner intends **no React, JavaScript or WebView in the installed app**. For that alternative, prioritize **Longbridge GPUI Kit** as the first candidate, **Slint** as the second, and benchmark both against the existing Tauri host. Do not restart ManagerHub or replace verified business logic. Do not interpret this research as permission to switch renderers, ship two GUIs, enable writing the original save, or pause the approved D4/D5 work.

## 1. Current repository evidence

| Source | Observed on main |
| --- | --- |
| [Cargo workspace](../../Cargo.toml) | Rust 2024, Rust 1.96 minimum, crates/fm-save, crates/save-session, crates/domain, apps/desktop/src-tauri, Windows file-operation tests |
| [desktop Cargo manifest](../../apps/desktop/src-tauri/Cargo.toml) | Tauri 2.13.0, dialog and opener plugins, native save-session dependency |
| [renderer manifest](../../apps/web/package.json) | React/React DOM 19.3.1, Vite build, GSAP 3.15.0, @gsap/react, i18next, existing local packages; no TanStack/Radix/React Aria directly declared |
| [UI components](../../packages/ui/src/index.tsx), [tokens](../../packages/ui/src/styles.css) | Shared semantic controls, SVG icon registry, attribute tiers, dark/light colors, bundled Be Vietnam Pro |
| [App](../../apps/web/src/App.tsx) | Lazy workspace loading, native overview/squad integrations and classic editor modal; legacy browser path retained |
| [skill registry](../../.agents/README.md), [source manifest](../../.agents/SKILLS-SOURCES.md) | 15 pinned project/third-party skills, including Taste app-screen, Impeccable, Vercel and GSAP; not all should be loaded together |
| [D0–D3 evidence](../implementation/27-rust-desktop-d0-d1.md), [ledger](../implementation/05-feature-acceptance-ledger.md) | Implementation is staged; not all modules accepted. PR #148 adds bounded recovery-worker evidence. PR #149 was open at research time. No independent Windows original-save writer certification asserted. |

Authority stays with [AGENTS.md](../../AGENTS.md), [engineering charter](../implementation/00-execution-charter.md), [desktop ADR](../implementation/25-rust-desktop-architecture-adr.md), [feature-preservation contract](../implementation/26-rust-desktop-feature-preservation.md), [design system](../product/02-design-system.md) and [motion spec](../implementation/03-liquid-glass-motion-spec.md). This brief is not another mandatory plan.

## 2. Framework options (qualitative assessment for this project, not measured performance)

| Candidate | UI authored in | Runtime/rendering | ManagerHub fit | Key due diligence | Decision |
| --- | --- | --- | --- | --- | --- |
| [Tauri 2](https://v2.tauri.app/concept/process-model/) + existing React | TSX/CSS, Rust host | Windows WebView2 system runtime | Maximum current reuse; UI already functional, established a11y/tests | Full process-tree memory, IPC page bounds, package cleanup | Approved current architecture / baseline |
| [GPUI Kit](https://gpui-kit.com/docs/) (formerly gpui-component upstream repository now redirects to gpui-kit) | Rust | GPUI native GPU UI; optional webview/JS extension features not required for native UI | Strongest native candidate: DataTable, workspace dock, tabs, input, dialog, menu, themes, focus, keybindings | Exact compatible release/API, driver/software fallback behavior, Windows x64/IME/DPI/Narrator, font load, packaging, dependency features/license | Priority 1 native feasibility benchmark |
| [Slint](https://github.com/slint-ui/slint) | .slint declarative DSL + Rust | Native configurable renderers incl. software, femtovg, Skia | Strong reactive design, visual preview, good separation of UI from service | Model/delegate for rich grid, editable cell and dock behavior, license selection, Windows accessibility | Priority 2 native candidate |
| [Iced](https://github.com/iced-rs/iced) | Rust | Native wgpu / tiny-skia, Elm-inspired state/update/view | Well-structured state and custom widgets | Upstream labels current project experimental; dense grid keyboard/accessibility, custom controls and chart effort | Reserve only |
| [egui/eframe](https://docs.rs/egui/latest/egui/) | Rust | Immediate-mode native UI | Convenient engineering/debug/diagnostic tools; virtual row option via egui_extras | Input, text, accessibility, high-density enterprise polish, idle and frame cost | Not primary UI |
| [Dioxus Desktop](https://docs.rs/crate/dioxus-desktop/latest) | Rust RSX with HTML/CSS semantics | Main desktop renderer is WebView-based; native alternatives are experimental per upstream | Rust authoring, potential CSS reuse, but React screen port required | Does not resolve desire to remove WebView by default | Not selected for WebView-free goal |

Do not equate native GPU rendering, small binary size, marketing FPS figures or Rust authorship with lower memory. Measure whole process tree, GPU resources, CPU and frame times on representative Windows hardware. GPUI Kit docs showed v0.12.0 as latest when consulted; pin and verify the exact release and MSRV, not main-branch snippets. GPUI Kit's software source is indicated as Apache-2.0 by upstream docs; check all actual transitive licenses and font/icon notices. Slint offers GPLv3, royalty-free and commercial licensing choices; review distribution conditions before adoption. No license acceptance is implied.

## 3. Native GUI skills worth adopting if the renderer changes

The key new discovery is that both GPUI Kit and Slint have upstream, framework-specific agent instructions. They are much better suited to native Rust implementation than generic web design skills.

| Priority | Skill / source | Contribution | Activation |
| --- | --- | --- | --- |
| P0 | [gpui-kit](https://github.com/longbridge/gpui-kit/blob/main/skills/gpui-kit/SKILL.md) | Official framework skill: ownership, entity state, RenderOnce, layout, focus, async, component APIs, testing | Only for GPUI evaluation/implementation; read exact version coding guides |
| P0 | [gpui-kit-design-guides](https://github.com/longbridge/gpui-kit/blob/main/AGENTS.md) ([guide](https://gpui-kit.com/docs/design-guides/)) | Official design rules, density, navigation, desktop interaction, typography, motion | Before visual GPUI work. Confirm exact skill files at the selected release; the direct file endpoint was not retrieved, but upstream AGENTS lists it and public guide is available. |
| P0 alternative | [Slint official plugins/skills](https://github.com/slint-ui/ai-plugins) | .slint layouts, host interop and framework-specific tooling; includes MCP integration | Only if Slint selected; review MCP permissions before enabling |
| P1 | [Rust idioms / migration skills](https://github.com/rewrite-rs/skills) or [rust-best-practices-skill](https://github.com/massimodeluisa/rust-best-practices-skill) | Community references for ownership, allocation, error handling and preserving behavior during ports | Optional; audit against existing project charter and official Rust docs; no blanket install |
| P2 | [Iced community skill](https://github.com/GooseOb/iced-skill) | State/message/update/view, widgets, layout and theme recipes | Only for Iced alternative; not first-party |
| P1 | Existing managerhub-data-ux and managerhub-save-safety | Source provenance, table-first, isolation, one session, safe edits | Keep independent of renderer |
| P1 | [Windows design guidelines](https://learn.microsoft.com/en-us/windows/apps/design/) and [GPUI design/coding guides](https://gpui-kit.com/docs/design-guides/) | Normative platform guidance; keyboard, title bar, layout, accessibility | Read reference; no runtime package |

Useful *design-only* supplementary skills (not reasons to introduce a web stack):
- [UI/UX Pro Max](https://github.com/nextlevelbuilder/ui-ux-pro-max-skill): research palette, information architecture, UI patterns and UX checklist. Its listed desktop framework targets did not include GPUI or Slint on the reviewed page; apply only aesthetic/UX concepts, not platform code generation. Keep existing brand tokens. Candidate, not installed.
- [Emil Kowalski skills](https://github.com/emilkowalski/skills): optional critique of timing, motion restraint, feedback and reduced-motion; do not import Motion React to a native UI. Existing motion skill largely overlaps.
- Existing Taste app-screen and Impeccable: visual reference/critique where transferable; browser scripts and CSS prescriptions are not automatically applicable to native widgets.
- If retaining Tauri/React, retain Vercel React/composition, GSAP, and current UI skills rather than load native-specific skills. [TanStack official package skills](https://tanstack.com/table/latest/docs/agent-skills) become useful with the selected package version. [shadcn official skill](https://ui.shadcn.com/docs/skills) only matters if adopting selected shadcn components; no automatic init/install.

Skill ingestion is a separate reviewed change: pin upstream commit/release and license, inspect scripts/references and network behavior, include only needed files, preserve local naming/routing and update .agents/skills-lock.json plus manifest together. Never run unreviewed installers or auto-fetch external skill scripts in production. No duplicate global instruction hierarchy. No skills installed by this brief.

## 4. Preferred native component mapping (GPUI Kit candidate)

Use one UI toolkit, not a custom general-purpose UI framework or overlapping stacks. Evaluate exact stable APIs in the chosen crate release. [GPUI DataTable](https://gpui-kit.com/docs/components/data-table/) documents virtual scrolling, column resizing/order/fixing, selection, context menus, keyboard operations and viewport callbacks. [Dock](https://gpui-kit.com/component/dock/) documents split layout, tabs and layout serialization. These are upstream capabilities, not tested ManagerHub behaviors.

| ManagerHub feature | GPUI approach to evaluate | Required constraints |
| --- | --- | --- |
| Main application shell | One native window, Sidebar, toolbar, status area | Original app brand, Windows title bar conventions, session/mode visible, no second webview |
| Player/Staff/Club/Stadium Explorer | DataTable with TableDelegate, stable UID selection; query sorted/filtered visible pages from Rust session | Large dataset not cloned into a Vec of render rows; bounded cache, overscan, revision-aware cancellation; virtual rendering alone does not bound data memory |
| Classic Editor | Sidebar or bounded subtab groups, Input, Select, Dialog, shared property row, exact numeric fields | Existing field permissions, compact CA/PA/RCA, seven tiers, draft/undo and explicit save diff; no direct writer enablement |
| Squad Planner / Tactical Lab | Native custom Element or painted pitch and positioned player nodes, standard controls for roles | Renderer only positions visual nodes; verified domain owns assignments; keyboard alternative to drag and drop |
| Compare / scouting | Small static table or DataTable where warranted, split detail panel | Shared metrics, consistent unit and missingness, limited pinned comparisons |
| Development / analytics | Existing Rust derived metrics; one toolkit chart facility or native custom chart where needed | No chart per attribute; accessible exact values/exports, no fabricated data |
| Recovery UI | Dialog / status / progress, async worker lifecycle | State truth and blocking reasons; no raw path control or restoration capability added by UI |
| Common UI | Theme, Action/KeyBinding, focus and accessibility behavior, i18n and bundled existing assets | Reuse native component behavior, semantic colors, font and shared copy; no speculative wrappers |

Prefer simple split panels before enabling drag-and-dock for every workspace; persisted layouts store metadata only. Do not enable gpui-shell / JS extensions or GPUI webview features without an actual approved requirement. For Slint, evaluate [StandardTableView](https://docs.slint.dev/latest/docs/slint/reference/std-widgets/views/standardtableview/) and custom bounded model before assuming rich grid parity.

### If existing React renderer stays

No design-system reset. Keep packages/ui, CSS tokens, i18next, GSAP only for meaningful orchestration and App lazy loading. Candidate dependency order:
1. [@tanstack/react-virtual](https://tanstack.com/virtual/latest/docs/introduction) for large visible row/column windows **only if** existing bounded list/page UX is insufficient. Reuse native query owner, never send entire DB.
2. [TanStack Table](https://tanstack.com/table/latest/docs/overview) when column control/selection actually requires shared headless table logic. Manually controlled native sorting/filtering/pagination, stable UID; do not repeat Rust queries in JS. Table and virtualization are distinct.
3. Prefer existing native HTML/form/focus primitives. If complex dialog/combobox/menu behavior fails tests, use a narrowly scoped [Radix primitive](https://www.radix-ui.com/primitives/docs/components/dialog) or [React Aria](https://react-aria.adobe.com/) but not both for the same behavior. Keep packages/ui styling; avoid bulk component kits/shadcn init/Tailwind reset.
4. [react-resizable-panels](https://github.com/bvaughn/react-resizable-panels) only if keyboard-operable panel resizing is missing and stable CSS splits are insufficient. Existing SVG icon registry and chart wrappers before new packages.
5. Existing Playwright + axe, screenshot comparisons and real installed Windows checks, not a redundant testing stack.

## 5. Original UI art direction (applies to either renderer)

Professional football desktop workstation, original design with feature parity to familiar editing workflows, **not a pixel-identical copy of FMRTE or another proprietary app**.
- App shell: compact navigation, top bar with current file, club, game edition, Editor/Realism, save/draft/backup state. Command/search shortcuts and status footer; no mandatory duplicate load/import per tab.
- Data canvas: dark graphite/navy, field-sage green accent, quiet border separation, restrained overlays, light and high contrast equivalents. Preserve established 7-tier attribute colors and Be Vietnam Pro; right aligned tabular figures; no forced CDN assets.
- Table-first: compact adjustable columns, pinned identity, sorting filter chips, selection and one detail inspector. Target 36–44 logical-pixel rows as current design contract; editor fields grouped into bounded Information / Technical / Mental / Physical / Goalkeeping / applicable role or contract sections rather than one huge tab. Preserve supported attributes and field visibility.
- Charts only for meaningful time trend, comparative role ranking, distribution, tactical spatial questions. Distinguish known fields from estimates and scenarios, unknown from zero.
- Motion: small state feedback and purposeful pitch transition; no full-screen blur, continuous shaders or animated decorative background. Provide reduced motion and no-glass option, preserve focus and interruptibility.
- Desktop interaction: Ctrl+F/search, logical Tab order, arrows for grid, Enter editor, Escape back/close, Ctrl+Z/Y draft actions only when safe, Ctrl+S gated by writer capability and explicit confirmation. Preserve native text input shortcuts, IME composition and mouse context menu. Native window resizing, 100/125/150/200% DPI, Vietnamese accent input and screen reader checks.

## 6. Evidence gate before approving a different renderer

Compare identical release-build workflows and dataset/revision on representative Windows x64 (existing ADR reference: 8 GB RAM, SSD, 4 logical CPUs). Measure cold/warm startup separately (time to responsive first view); app process tree private working set/commit and GPU memory; peak decode/analysis/write; idle CPU; p95 input/nav/search/edit/optimizer and frame times. Compare equivalent feature set, not empty hello-world binaries. Preserve privacy: synthetic data for repeatable measurements; authorized copies only for real-save validation.

| Workload | Stable incremental app memory target | Peak target |
| --- | ---: | ---: |
| No save | 200 MiB | 350 MiB |
| 10k players + related entities | 350 MiB | 600 MiB |
| 50k players + related entities | 600 MiB | 1,024 MiB |
| 150k players + related entities | 1,024 MiB | 1,536 MiB |
| Largest supported input | Bounded/adaptive store | <= 2,048 MiB target; 4 GB automatic FAIL |

Existing ADR latency thresholds remain: startup p95 <=1.5s, warm navigation <=150ms, input <=100ms, usual search <=250ms, single edit feedback <=150ms, usual-club optimization <=500ms, idle CPU <=1%. For the React renderer also retain actual [bundle checks](../../scripts/check-bundle-budget.mjs): initial JS+CSS <=450 KiB raw/150 KiB gzip; chunk <=400/145; fonts <=256 KiB. For native, record actual executable, installed footprint, dependencies/feature flags and startup/RAM instead of interpreting JS budget as RAM.

Test a substantive vertical slice, not an empty GUI:
- Shell + open/close synthetic session with existing Rust services and real bounded public queries.
- 10k/50k/150k player list with virtual rendering, native-backed filters, sort, stable UID selection, keyboard navigation.
- Selected-player inspector with 7-tier values, localized labels and permission-restricted hidden fields; draft edit/undo if the native transaction capability exists, otherwise disabled (no mock writes).
- Tactical pitch selection and accessible alternative; compact dialog, tooltip, resize, theme, focus restoration.
- VI/EN and Vietnamese IME, 200% scaling, keyboard-only, Narrator/accessibility tree, high contrast, reduced motion, GPU/driver fallback. No screen reader assumption from marketing.
- 50 navigation loops, 10 open/close cycles and rapid query cancellation; compare stable/peak RAM and release cross-platform/native tests.
- Compare screenshots at 1280x720, 1440x900, 1920x1080 plus high DPI; explicit visual/interaction defects, no approval based only on automated a11y.

If using GPUI, use official UI test harness plus real Windows installer/manual testing. If retaining React, use [Playwright a11y](https://playwright.dev/docs/accessibility-testing) with existing axe and manual accessibility; follow [WAI-ARIA grid](https://www.w3.org/WAI/ARIA/apg/patterns/grid/) for interactive rather than plain tables. Test on actual Windows, do not label web/browser-only or Linux cross-build as installed desktop acceptance. No output from the prototype should modify a real career.

## 7. Proposed next work order (not a second roadmap)

1. Resolve meaning of Rust-first vs 100% Rust/DSL-free native renderer with owner. Keep all 27 modules, current native gate order and direct-write certification intact.
2. If owner wants native GUI, create a bounded **isolated feasibility slice** from the then-current accepted main in a separate branch, GPUI first and Slint only if useful. Reuse crates/fm-save, save-session and domain; extract a host-independent interface only when proven necessary. No second canonical database, no duplicate scoring, no UI-thread I/O, no use of production game assets.
3. Compare release telemetry and UX parity to Tauri using same workflow and fixtures. Verify license, MSRV, dependency tree, Windows packaging, keyboard/input/IME/a11y. Document exact command/commit/results and blockers in Markdown.
4. If native passes and owner approves changed ADR, port incremental vertical slices: shell/preferences/session → explorer/record modal → other editor entities → tactical/scouting workspaces → planning/reporting → packaging. Preserve feature ledger behavior/test matrix. Do not start another product roadmap or erase working React UI before native equivalents are accepted. Retire redundant runtime/UI only after cutover; never maintain two production renderers long term.
5. If native fails, preserve Tauri baseline and address measured bottleneck rather than expand the codebase.

All research evidence belongs in docs, not compiled runtime. No skill installation, no code or dependency changes, no direct save enablement, no new CI triggered intentionally for benchmarking. Any application implementation claim requires actual exact-commit verification.

## Upstream primary references consulted (2026-12-04)

- [Tauri process model](https://v2.tauri.app/concept/process-model/) and [Windows installer](https://v2.tauri.app/distribute/windows-installer/)
- [GPUI Kit official source](https://github.com/longbridge/gpui-kit), [installation](https://gpui-kit.com/docs/installation/), [framework design guides](https://gpui-kit.com/docs/design-guides/), [DataTable](https://gpui-kit.com/docs/components/data-table/), [Dock](https://gpui-kit.com/component/dock/), [official skill](https://github.com/longbridge/gpui-kit/blob/main/skills/gpui-kit/SKILL.md), [skill routing](https://github.com/longbridge/gpui-kit/blob/main/AGENTS.md)
- [Slint repository and licensing](https://github.com/slint-ui/slint), [agent plugin](https://github.com/slint-ui/ai-plugins), [StandardTableView](https://docs.slint.dev/latest/docs/slint/reference/std-widgets/views/standardtableview/)
- [Iced](https://github.com/iced-rs/iced), [egui](https://docs.rs/egui/latest/egui/), [Dioxus source](https://github.com/DioxusLabs/dioxus), [Dioxus Desktop renderer](https://docs.rs/crate/dioxus-desktop/latest)
- [TanStack Virtual](https://tanstack.com/virtual/latest/docs/introduction), [Table virtualization](https://tanstack.com/table/latest/docs/framework/react/guide/virtualization), [package-versioned agent skills](https://tanstack.com/table/latest/docs/agent-skills)
- [Radix dialog](https://www.radix-ui.com/primitives/docs/components/dialog), [React Aria](https://react-aria.adobe.com/), [shadcn skills](https://ui.shadcn.com/docs/skills)
- [UI/UX Pro Max](https://github.com/nextlevelbuilder/ui-ux-pro-max-skill), [Emil design skills](https://github.com/emilkowalski/skills), [Windows app design](https://learn.microsoft.com/en-us/windows/apps/design/), [Playwright accessibility](https://playwright.dev/docs/accessibility-testing)
