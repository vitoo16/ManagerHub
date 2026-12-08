# Performance benchmark report

Host observed on 2026-12-08 · Windows 11 Pro x64 build 26200, Intel Core i7-14700K, 28 logical processors, approximately 32 GiB physical RAM. This differs from the ADR reference of Windows x64, 4 logical processors, SSD and 8 GB RAM. No reference-equivalent or installed release performance acceptance has been established.

| Installed workload | Stable Private Bytes budget | Peak budget | Result |
| --- | ---: | ---: | --- |
| No save | 200 MiB | 350 MiB | BLOCKED by installed candidate environment |
| 10k players | 350 MiB | 600 MiB | BLOCKED by installed candidate and unrepresented corpus tier |
| 50k players | 600 MiB | 1,024 MiB | BLOCKED by installed candidate and unrepresented corpus tier |
| 150k players | 1,024 MiB | 1,536 MiB | BLOCKED by installed candidate and unrepresented corpus tier |
| Largest supported input | Bounded/adaptive | Goal 2,048 MiB | NOT TESTED |
| Installed candidate versus baseline on same host and conditions | Same game/save/workload | 4 GiB automatic failure | NOT TESTED |

The expected metrics include whole-process-tree Private Bytes and Working Set, GPU and disk/cache growth, cold/warm startup, time-to-input, navigation, player queries, draft/optimizer/analysis/report requests, idle CPU and post-close reclamation. Comparison and percentiles must use repeated samples under controlled conditions. See the [architecture ADR](../25-rust-desktop-architecture-adr.md#6-performance-targets-adopted-from-audit-provisional-not-benchmark-results).

The stock Rust example `read_benchmark` is a synthetic-fixture benchmark. On A and B it reached the sample club context update and exited with `InvalidQuery`. No performance sample from those failed runs is used.

## Windows core reader measurement

The optimized local probe linked the same Rust reader and session code as `72b5ccbeed87d68896528d1636020b0277186abe`. It measured read-only open, SHA-256, decode and indexing on the two authentic FM2013 sources under normal desktop activity. Each row uses five samples and a nearest-rank p95, which equals the maximum at this sample size.

| Fixture | Players | n | Minimum | Median | p95 / max |
| --- | ---: | ---: | ---: | ---: | ---: |
| A · compressed AFE, 19,724,442 bytes | 4,058 | 5 | 282.89 ms | 290.05 ms | 291.31 ms |
| B · compressed AFE, 19,512,952 bytes | 5,087 | 5 | 281.11 ms | 284.35 ms | 288.52 ms |

The probe executed 50 loops through seven bounded Rust entity query surfaces and ten source activations. These timings cover data operations. GPUI render, user input, GPU resources and installed process-tree budgets require their own measurements. Before/after installed performance remains unmeasured.

## Portable GPUI no-save smoke

Measured from the exact staged Windows x64 executable at `72b5ccbeed87d68896528d1636020b0277186abe`, using five launches and sampled application process-tree metrics from the repository smoke script.

| Metric | Result | No-save target |
| --- | ---: | ---: |
| Median scoreable startup | 318.04 ms | — |
| p95 startup (also maximum at n = 5) | 593.44 ms | ≤ 1,500 ms |
| Highest run mean Private Bytes | 74.89 MiB | ≤ 200 MiB |
| Sampled peak Private Bytes | 81.31 MiB | ≤ 350 MiB |
| Sampled peak Working Set | 73.68 MiB | Diagnostic |
| Mean idle CPU | 0.000% at test precision | ≤ 1% |

The first launch was slower than the four others (310.01–319.24 ms). The script observed no Node/browser child or listening TCP socket and all launches closed cleanly. The run shared the desktop with FM2013 and build activity. The script does not measure outbound network traffic, GPU memory or disk cache. Installed timings and a baseline/candidate comparison remain open.

## Local Tauri baseline diagnosis

Five launches of the same built baseline executable at `7732f89fda69dedf5c73d134222ccf0f2936d271`, using the canonical smoke with a fresh WebView2 profile on each attempt. The sample includes the Local CI invocation, three exact-script repeats and one repeat with process observation. Installed benchmark conditions were unavailable.

| No-save baseline metric | Measured |
| --- | ---: |
| Stable Private Bytes, range | 288.1–306.2 MiB |
| Sampled peak Private Bytes, maximum | 317.3 MiB |
| Sampled peak Working Set, maximum | 398.8 MiB |
| Startup median | 1,278.4 ms |
| Startup p95 / max, n = 5 | 1,782.2 ms |
| Baseline stable budget | 200 MiB |
| Smoke gate | FAIL in all five launches |

In an idle snapshot during the observed repeat the Rust host used 7.43 MiB Private Bytes, WebView2 GPU 197.83 MiB, renderer 40.51 MiB, browser 33.59 MiB and other child processes 23.01 MiB. The GPU-process figure is CPU process Private Bytes; dedicated GPU memory was not measured. The two renderers have different packaging/runtime conditions, and these local measurements do not establish installed performance parity.

## Patched GPUI candidate

Portable no-save smoke at exact code commit `06f2da6302e3cbead202454bce816f77adb5fa11` passed all five launches. Median startup was 328.35 ms, p95 496.06 ms, maximum mean Private Bytes 72.74 MiB, sampled peak Private Bytes 74.70 MiB, sampled peak Working Set 63.60 MiB, and observed mean idle CPU 0.000% at test resolution. Changes between the two GPUI smoke runs are observations from the active desktop. They do not establish a causal performance change or installed acceptance.

The final code candidate's required Tauri baseline smoke returned 307.6 MiB stable Private Bytes, 312.7 MiB sampled peak Private Bytes, 386.2 MiB sampled peak Working Set and 1,677.4 ms startup in its single final-profile invocation. This failed the unchanged baseline stable-memory gate. The standalone local GPUI receipt and Tauri result are linked by exact code SHA in the [Windows report](WINDOWS-FULL-ACCEPTANCE-REPORT.md).
