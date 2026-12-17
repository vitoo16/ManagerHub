# ManagerHub — Agent Entry Point

This file routes coding agents to **one source of truth per concern**. It is not a second engineering charter or a command to restart the project.

## Project mandate

- **Owner-approved source/interaction direction (2026-12-08):** [Live Editor ADR 43](docs/implementation/43-live-editor-architecture-adr.md) is authoritative for the primary workflow: FM2013 already running with a loaded career → **Load Game** → one shared live session → certified live Apply Changes → FM2013 saves its own game. No file chooser or reload in the primary flow. Preserve offline/historical support and research as separate sources; no uncertified writes.
- **Object profiles and public game statistics:** [P05 live object profiles UX](docs/product/05-live-object-profiles-ux.md) is mandatory for Player, Staff, Club and Stadium, with actual in-game information, detailed contracts, season/competition statistics (including player Goals/Assists) and a per-type configurable metric/column view. No invented or hidden-leaking fields. [L0–L7](docs/implementation/44-live-editor-acceptance.md) are new live acceptance gates; existing D0–D6 evidence and PR #193 are preserved.

- Build the **full 27-module ManagerHub product (MH-01..MH-27)** across the existing **seven integration phases**. **No MVP** or fake production features.
- **Owner-approved architecture (updated 2026-12-04):** migrate this existing project to a Rust-native installed Windows app using GPUI Kit (no WebView/React in the target runtime). Tauri 2 + React remain the existing parity and migration baseline, not the future renderer. Preserve every feature, all 27 modules, stored user data and existing tests. Read the [desktop ADR](docs/implementation/25-rust-desktop-architecture-adr.md) and [migration contract](docs/implementation/26-rust-desktop-feature-preservation.md) before desktop work; begin with D0/D1, not Phase 1 from scratch.
- **Owner-approved release scope (2026-12-12):** use `release-native` for GPUI candidate verification, `release-legacy` for Tauri transition verification, and unchanged `full` for shared regressions. Keep historical combined `release`. Follow the [migration verification contract](docs/implementation/26-rust-desktop-feature-preservation.md#12-verification-strategy--exact-sha-release-gates); no budget, regression or D/L gate is waived. Installed smoke requires explicit QA-account opt-in; pipeline success is not production acceptance.
- **FM2013** is the current native compatibility/research target. Other Football Manager editions and builds require independently verified adapters; do not silently transpose game rules between editions.
- Keep original save files immutable until an exact-build writer has passed the certification and user-consent gates.
- Never invent football data, verified CA/PA, source values, model accuracy, player access or native-reader capabilities. Label experimental capture, read-only research and estimated metrics honestly.
- Respect local-first privacy, Editor/Realism field isolation, and Vietnamese/English i18n.
- **Keep production source free of research-only evidence.** Do not add evidence-only registries/modules, REA or tool-specific evidence IDs, research receipts, artifact hashes/paths, exploratory dumps, or temporary probes to production source or runtime exports merely to document research. Put reproducible research evidence in `docs/research/`, isolated research tooling/fixtures in their appropriate non-runtime locations, and private/raw artifacts in excluded local evidence storage. Preserve minimal runtime metadata genuinely required for compatibility, uncertainty or user-facing provenance, and retain regression tests and required fixtures. Existing evidence-only code is deferred cleanup debt: do not remove or refactor it as part of unrelated tasks. Review new imports/exports and bundle impact to prevent further accumulation.

## Canonical references and ownership

| Question | Authoritative reference |
| --- | --- |
| Product scope and module IDs | [Feature catalogue](docs/product/01-full-feature-catalog.md) |
| Delivery phases and dependencies | [Seven-phase delivery plan](docs/implementation/01-full-delivery-plan.md) |
| What is actually implemented / accepted | [Feature acceptance ledger](docs/implementation/05-feature-acceptance-ledger.md), verified against current source and CI |
| Primary live workflow, data source and apply safety | [Live Editor ADR 43](docs/implementation/43-live-editor-architecture-adr.md) |
| Live object profiles and public season statistics | [P05 UX](docs/product/05-live-object-profiles-ux.md) |
| Live implementation and real-game acceptance | [L0–L7](docs/implementation/44-live-editor-acceptance.md) |
| Retained desktop renderer/offline baseline and file safety | [Rust desktop ADR](docs/implementation/25-rust-desktop-architecture-adr.md) |
| Rust migration order, feature parity, resource gates and DEV handoff | [Migration contract](docs/implementation/26-rust-desktop-feature-preservation.md) |
| Baseline performance findings | [Tech Lead performance audit](docs/engineering/architecture-performance-audit-2026-11-30.md) |
| Engineering rules, architecture, security and quality gates | [Engineering execution charter](docs/implementation/00-execution-charter.md) |
| Visual design and motion | [Design system](docs/product/02-design-system.md) and [Liquid Glass/motion spec](docs/implementation/03-liquid-glass-motion-spec.md) |
| Football semantics and data/provenance | [Business docs](docs/business/README.md) and [System docs](docs/system/README.md) |
| Optional task-oriented instructions | [Agent phase prompt templates](docs/implementation/02-agent-prompts.md) |
| FM27 public editor design research, FM2013 adaptation RFC, and agent review forum | [FM27 reference study](docs/research/fm27-editor/README.md) and [discussion #78](https://github.com/vitoo16/ManagerHub/issues/78) |
| Installed skills and their source/activation rules | [Skill registry](.agents/README.md) and [source manifest](.agents/SKILLS-SOURCES.md) |

**Conflict resolution:** Protect user data, source truth and explicit user requirements first. For implementation status, inspect current code/tests/CI and compare with the acceptance ledger; do not treat historical plans or old prompt examples as evidence of shipped functionality. The delivery plan owns phase scope; the engineering charter owns engineering standards; the relevant product/domain spec owns its subject. If real contradictions remain, document and resolve them narrowly rather than silently rewriting the roadmap.

## How to execute a task

1. Identify the requested feature or defect and the affected MH module(s).
2. Inspect the latest default branch, recent changes, relevant files and tests. Read only the relevant sections of the charter, product/domain spec, ledger and plan; do not recursively load the entire repository documentation.
3. Activate only the smallest useful set of skills for the task. Follow [skill routing](.agents/README.md); do not load every vendored reference or run third-party scripts automatically.
4. Trace existing contracts/data flow before adding layers, components or dependencies. Prefer coherent, tested changes; avoid unrelated rewrites and perform architecture migrations only with an explicit decision and acceptance plan.
5. Preserve trust boundaries, data compatibility, safe async lifecycle, UI accessibility, clear VI/EN copy, and measured performance. Never claim tests or validations that were not run.
6. Verify relevant automated/manual checks, update acceptance evidence when changed, and report the exact commands/results, limitations, and PR. Stop at an evidence-backed blocker instead of faking success.

- **Feature branches:** start independent work from the latest accepted default branch. Continue remediation on the existing PR branch when assigned to that PR.
- **Implementation:** reuse domain rules and avoid duplicated business logic and unnecessary dependencies. Preserve regression coverage when replacing old paths. Base compatibility claims on recorded evidence for the relevant build and workflow.
- **Branch cleanup:** verify reachability, open PRs and worktree ownership. Save and verify the recovery bundle before deleting any refs.
- **Acceptance:** keep runtime checks, independent real-save validation and research evidence distinct. Use the [acceptance ledger](docs/implementation/05-feature-acceptance-ledger.md) for product status.

## Status vs aspirations

The repository retains **npm workspaces, React/Vite, Tauri, TypeScript, browser storage and the existing Rust reader/session/domain** as the accepted baseline. The owner has approved the **GPUI Kit native renderer target** in the ADR; `apps/desktop-native` is an incremental implementation candidate, not yet the production release. It supersedes the old Tauri renderer decision. Use the migration gates D0–D6 to carry current behavior into Rust, not a big-bang rewrite. Keep npm/React through feature, data, testing and installer parity; continue the existing 27-module/seven-phase product plan. SQLite is a bounded disk-backed candidate subject to evidence; unrelated package-manager changes remain unapproved. Production writers remain preview-only until exact-field/build/operation certification and explicit consent. In the **primary live flow**, Ctrl+S applies a confirmed certified change to the verified running game; FM2013 persists via Save Game. Offline file transactions are separate and remain subject to their own D4/D5 guards, including original-file protection. No product live adapter is certified by the architecture decision. No 4 GB RAM footprint is acceptable.

Phase prompts are templates for **assigned remaining work**, not an instruction to rerun Phase 1 or overwrite current modules. Do not modify the seven-phase roadmap or 27-module scope during a documentation-only governance task.
