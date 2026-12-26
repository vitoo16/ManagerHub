---
name: managerhub-release-qa
description: Use when running ManagerHub verification, Local CI release profiles, regression suites, Windows installed smoke tests, PR governance checks, or authoring evidence-based acceptance reports.
---

# ManagerHub Release QA & Governance

## Canonical references

- [Contract 26 — Section 12 Verification & Exact-SHA Release Gates](../../../docs/implementation/26-rust-desktop-feature-preservation.md)
- [Live Acceptance Gates L0–L7](../../../docs/implementation/44-live-editor-acceptance.md)
- [Feature Acceptance Ledger 05](../../../docs/implementation/05-feature-acceptance-ledger.md)
- [Local CI Pipeline Definition](../../../ci/local-pipeline.json) and [Runner](../../../scripts/local-ci.mjs)

## Canonical Local CI profiles (exact-SHA)

| Profile | Command | Scope |
| --- | --- | --- |
| `quick` | `node scripts/local-ci.mjs --profile quick` | Fast web/domain checks (`install`, `lint`, `format`, `typecheck`, `unit-and-node`, `build-budget`). Not release evidence. |
| `full` | `node scripts/local-ci.mjs --profile full` | Unchanged 13-stage shared regression baseline (web, Playwright E2E, `native-windows`, Rust toolchain/fmt/clippy/test). |
| `release-native` | `$env:MANAGERHUB_QA_INSTALL="1"; node scripts/local-ci.mjs --profile release-native` | Owner-approved GPUI native candidate verification (`full` + `gpui-installed-package-smoke`). Requires clean git tree and QA-owned Windows account with unlocked desktop. |
| `release-legacy` | `node scripts/local-ci.mjs --profile release-legacy` | Retained Tauri transition host verification (`full` + `desktop-package`, `desktop-smoke`, `stage-release`). |
| `release` | `node scripts/local-ci.mjs --profile release` | Historical combined profile preserved for reproduction/comparison. |

## Rust engineering verification commands

- Format check: `cargo fmt --all -- --check`
- Lint (strict): `cargo clippy --workspace --all-targets --locked -- -D warnings`
- Tests (standard / nextest): `cargo test --workspace --locked` or `cargo nextest run --workspace --locked`
- Coverage (dev/QA only): `cargo llvm-cov --workspace --locked`
- Supply-chain / license / advisory audit (dev/QA only): `cargo deny check`

## Strict governance & evidence rules

1. **Never report PASS without actual execution**: Record exact git SHA, branch, clean/dirty worktree status, environment/tool versions, exact commands run, observed pass/fail counts, resource measurements, and explicit `PASS / FAIL / BLOCKED / NOT TESTED / N/A` status with justification.
2. **Clean-source release gate**: All release profiles reject dirty worktrees at entry and fail closed if inputs change during execution. `acceptanceEligible: true` is automated candidate evidence only; `productionAccepted` remains `false` until independent installed Windows UAT, applicable D0–D6 / L0–L7 gates, and explicit owner review pass.
3. **No gate or budget relaxation**: Never skip tests, weaken resource budgets (`<= 200 MiB` stable / `<= 350 MiB` peak no-save; `4 GiB` = FAIL), waive D/L gates, or mark legacy failures (e.g. U51) as passed.
4. **No unauthorized merge or release**: Do not merge branches, tag releases, enable native writes, or enable Auto Match CA without explicit owner authorization.
5. **Privacy & repo cleanliness**: Store raw saves, private screenshots, ETW/WPR traces, and memory captures in excluded local storage, never in git or production code.
