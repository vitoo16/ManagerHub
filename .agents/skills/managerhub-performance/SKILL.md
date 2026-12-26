---
name: managerhub-performance
description: Use when profiling, optimizing, benchmarking, or reviewing memory, CPU, startup, paging, cancellation, or large-cohort responsiveness in ManagerHub on Windows.
---

# ManagerHub Performance & Resource Governance

## Canonical references

- [ADR 25 — Resource Architecture](../../../docs/implementation/25-rust-desktop-architecture-adr.md)
- [Contract 26 — Resource & Query Requirements](../../../docs/implementation/26-rust-desktop-feature-preservation.md)
- [Live Acceptance Gates L6 / PERF-01 & PERF-02](../../../docs/implementation/44-live-editor-acceptance.md)
- [Tech Lead Performance Audit Baseline](../../../docs/engineering/architecture-performance-audit-2026-11-30.md)

## Existing acceptance thresholds (do not weaken or invent new ones)

- **No-save native baseline (PERF-01)**: stable `<= 200 MiB`, peak `<= 350 MiB` across the **entire application process tree**.
- **Absolute rejection**: any `4 GiB` footprint (even brief peak) is an immediate **FAIL**.
- **Attached live workloads (PERF-01 / PERF-02)**: measure and publish separately alongside the game baseline across real cohorts (`10k` / `50k` / `150k` where supported), covering read/index wall time, RAM, GPU, idle CPU, browse/search/detail/stats queries, custom columns, cancellation, repeated connect/disconnect, and post-close memory reclaim.

## Mandatory engineering patterns

1. **Bounded memory**: Maintain at most one active decoded dataset in RAM. Multi-save libraries store only metadata/path identities, never resident databases. Enforce explicit byte budgets / LRU limits on caches and sparse draft histories.
2. **Lazy loading & single decode**: Never preload all 27 modules at startup or keep hidden tabs mounted indefinitely. Decode or attach once per source revision; switching tabs, modes, search filters, or managed club must never trigger a full re-decode or full process rescan.
3. **Bounded, cancellable queries**: Use cursor/page queries with filter, sort, search debounce/coalescing, and deterministic tiebreaks (default page size `50`, max `200`, or existing bounded 100-row GPUI table page). Avoid N+1 per-row queries and full-DB clones.
4. **Responsive UI thread**: Run heavy decode, live scan, indexing, optimizer, and export work on bounded background workers with cooperative cancellation, backpressure, timeouts, and progress coalescing. Never block the GPUI render thread or hold locks across async/blocking waits. No persistent busy-loop polling against FM2013.
5. **Evidence-driven optimization**: Profile before optimizing. Use `wpr` (Windows Performance Recorder), `wpa` (Windows Performance Analyzer), and ManagerHub's smoke/resource harness to record exact before/after numbers on representative workloads. Never claim speedups or RAM savings without exact-SHA measurements.
