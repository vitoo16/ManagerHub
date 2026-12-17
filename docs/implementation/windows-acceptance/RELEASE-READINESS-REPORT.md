# Release readiness report

**Decision: NOT READY for production** on the audited `origin/main` (`9198a54f00fe4ba87fd254eb4bc859db0abe8b84`). Keep the React/Tauri baseline available during migration. The packaged GPUI code candidate `06f2da6302e3cbead202454bce816f77adb5fa11` qualifies for internal testing only. Its portable smoke passed five Windows launches. The retained Tauri baseline failed its stable-memory smoke. No MH module was promoted to complete.

| Gate | Status | Evidence and release impact |
| --- | --- | --- |
| D0 · Baseline | Partial | Exact main, all 27 modules inventoried, Windows baseline regression tests, first local Release receipt. Installed comparison and complete Windows acceptance open. |
| D1 · Native shell and packaging | Partial | Windows x64 GPUI candidate built with NSIS 3.12. PE/runtime dependency list and payload hashes are in its local manifest. Clean account install/upgrade and offline installed launch open. |
| D2 · Shared reader/session | Partial | Two FM2013 copies with parity of counts, 10 Rust activations, 50 query loops, one independent same-save player comparison and unchanged source hashes. Installed module navigation, complete lifecycle and more builds/careers open. |
| D3 · Domain/storage parity | Open | Browser and Rust evidence covers the tested contracts. Full installed VI/EN, keyboard, Realism isolation, source-backed exports, portable data and state migration still need verification. |
| D4 · Writer transactions | Open | Synthetic transaction and recovery test coverage does not establish production consent/replace/recovery behavior for authentic saves. |
| D5 · Independent writer certification | Blocked | Earlier exact-build research covers one career's tested CA operations. Current independent-career and field certification stays open. |
| D6 · Cutover | Blocked | Installed acceptance, parity, reference-machine resource measurements, the Release baseline smoke memory failure and signing/license disposition stay open. |

The seven integration phases and MH-01–27 scope continue to apply. Reports are linked in the [Windows acceptance report](WINDOWS-FULL-ACCEPTANCE-REPORT.md).

Release blocking conditions include unresolved installed/runtime UAT, data migration, independent field coverage, production writer certification for advertised editing, and full installed performance. A passing narrow test or staged installer cannot resolve those gates.

The final Release receipt ended with 14 PASS, 1 FAIL, 2 NOT TESTED and `acceptanceEligible: false`. The source was clean before and after. The failing gate was Tauri baseline memory (307.6 MiB stable against 200 MiB). Independent GPUI packaging and portable smoke passed. Clean installed UAT, independent D5, and complete feature/data/resource parity still gate release.
