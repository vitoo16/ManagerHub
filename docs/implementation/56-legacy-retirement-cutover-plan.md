# Legacy Web & Tauri Retirement Cutover Plan (D6)

**Status:** RFC / Readiness Inventory (2026-12-30)  
**Target Renderer:** `apps/desktop-native` (Rust + GPUI Kit `0.12.0`, 100% WebView-free)  
**Retained Parity Baseline:** `apps/web` (257 source files), `apps/desktop` (Tauri 2, 67 source files), `packages/*` (155 source files)

---

## 1. Governance Rule

Per [AGENTS.md](../../AGENTS.md) and [Contract 26](26-rust-desktop-feature-preservation.md), the legacy npm/React/Tauri surface **must not be deleted** until all migration gates `D0–D6` are formally closed and the owner approves retirement of the `release-legacy` / `full` web baselines. This document records the exact inventory of remaining coupling points so retirement can be executed cleanly in one auditable PR once `D6` passes.

## 2. Current Coupling Inventory

| Surface | Files | Remaining Dependency on Legacy | Cutover Status |
| --- | :---: | --- | --- |
| `apps/desktop-native` | 147 `.rs` | **Zero** runtime or build dependency on `apps/web`, `apps/desktop`, or `packages/*`. | Ready |
| `crates/fm-live`, `crates/domain`, `crates/fm-save`, `crates/save-session` | 100 `.rs` | Shared Rust crates; `save-session` differential tests compare against fixture oracles derived from `@managerhub/domain`. | Decouple fixture oracles to static JSON snapshots before deleting `packages/domain`. |
| `scripts/local-ci.mjs` (`full` & `release-legacy`) | 1 script | Runs `npm run lint`, `format:check`, `typecheck`, `test`, `test:e2e`, `desktop-package`. | Keep `release-native` independent (`gpui-stage-release.mjs`); drop `release-legacy` only after owner D6 sign-off. |
| `.github/workflows/ci.yml` | 1 workflow | Manual `workflow_dispatch` web/Playwright check; extended with `rust-native` job in Stage 2. | Ready to make `rust-native` primary once legacy retires. |
| User persisted data (`%LOCALAPPDATA%\ManagerHub`) | Local JSON | Native already stores `studio-settings.json`, `scout-library.json`, `custom-presets.json`, `live-stats-layouts.json`, and v1 archives directly on disk. | Verified zero IndexedDB dependency in GPUI runtime. |

## 3. Feature Parity Matrix (GPUI Native vs Legacy Web/Tauri)

- **Live FM2013 Editing (181 verified CAS fields + Undo):** GPUI Native **supersedes** Legacy (Legacy has no live process editor).
- **Offline `.fm` Reading & Analysis (Player/Squad/Tactics/Recruitment/Matchday/Development):** 100% migrated into Rust crates (`crates/fm-save`, `crates/save-session`, `crates/domain`) with differential oracle test parity.
- **Commercial Packaging & Branding:** NSIS v3.12 native installer (`~9.5 MiB`), 0 WebView2/Chromium/Node DLLs, ~76 MiB idle RAM (vs Tauri WebView2 baseline exceeding budget).

## 4. Exact Retirement Execution Steps (Post-D6 Owner Approval)

1. Snapshot any remaining TypeScript differential test inputs used by `crates/save-session/tests/*` as immutable JSON fixtures under `tests/fixtures/`.
2. Remove `apps/desktop/src-tauri` from `[workspace].members` in `Cargo.toml` and regenerate `Cargo.lock`.
3. Archive or remove `apps/web`, `apps/desktop`, `packages/*`, and Playwright E2E scripts in one dedicated PR.
4. Simplify `scripts/local-ci.mjs` so `full` maps directly to Rust `fmt` + dual `clippy` + `cargo test --workspace` + `gpui-release.test.mjs`, and `release` maps to `release-native`.
5. Update `AGENTS.md`, `05-feature-acceptance-ledger.md`, and `MASTER-MODULE-GUIDE.md` to declare GPUI Native the sole runtime.
