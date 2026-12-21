# Phase 4.1 audit

## Findings in priority order

1. **High — cancellation and launch safety.** Separate busy and stop flags allowed an early cancel to be erased or a delayed cancel to interrupt a retry. Register one private stop flag per request and recheck it immediately before OS launch. The deadline now includes storage and preparation. Report Accessibility revocation during launch readiness instead of waiting for a timeout. Regression tests exercise early, overlapping, stale and current requests. No general execution capability was added.
2. **High — repeated native work.** Verification on macOS re-enumerated the entire process for each window. It now reads only the retained owner-checked AX element. Windows shares an initial process inventory per operation and removes a duplicate path query from each read. Fresh launch checks, PID and path checks remain. Neither restore adapter requests titles. The existing 120 ms AX messaging timeout and asynchronous Win32 placement remain. Process and snapshot handles close after use. AX Create and Copy results have scoped CF owners. A short counter trace cannot exclude a long-term leak.
3. **Medium — matching cost.** An indexed shortcut proves a complete one-to-one assignment or delegates to the original matcher. Ties remain unresolved. The old algorithm remains a test oracle. A shifted or dense group can still require quadratic work on the worker thread.
4. **Medium — SQLite synchronization.** Opening a migrated database requested a write reservation. A version probe now skips that lock for current installations. A test opens and reads the dashboard under a competing reserved writer. Upgrades still recheck and migrate atomically.
5. **Medium — bundle growth.** Only 989 bytes remained. A Vite module analysis before minification attributed about 654k rendered characters to React DOM, 56k to project source, 21k to React, 14k to Lucide, 11k to scheduler and 2k to Tauri. These are not independent gzip sizes. Named icon imports already tree-shake. CSS is 3.15 KB compressed. Shared rows, memoized cards, 48-card paging and lazy details avoid rendering every saved window. The single entry has no dynamically split imports. Removed the unused module-preload observer and selected two safe compression passes with build-only Terser (BSD-2-Clause). A trial on the previous JavaScript yielded 79,458 bytes in one pass and 79,270 in two. No runtime dependency changes or manual property mangling.
6. **Low — development overhead.** Restore a compatible pnpm store on lock changes and skip redundant ZIP compression of compressed installer payloads. Keep frozen installation, the single shared UI build, both Rust caches, exact-tree validation reuse, short artifact retention and downloaded installer verification. No new jobs. Build-only minification adds local build time.

## Measurements

Linux debug, same-process medians of five runs, 500 placements. The comparison test checks identical assignment vectors. Run instructions and interval definitions are in [testing](testing.md).

| Distribution | Reference ms | Current ms |
| --- | ---: | ---: |
| 50 groups of ten | 1.534 | 1.400 |
| One group, reversed distinct geometry | 43.720 | 0.515 |
| One group, indistinguishable missing bounds | 15.101 | 0.005 |
| One group, all shifted and same size | 43.709 | 43.269 |

The original scale workload measured 0.029, 0.048, 0.099 and 0.550 ms for 10, 50, 100 and 500 windows. A production Chromium sample with 1,000 preview records took 389 ms from navigation to 48 cards and 8.4 ms from search input to filtered DOM. Neither timing measures paint. Search and filtering use local data. One health request loads summaries and preferences. The full layout is fetched on demand. No evidence justified a state-management rewrite.

Five Linux debug runs gave these medians in ms. Reopen uses an existing file and another process. The WebView milestone includes host setup. Health entry is cumulative from Rust main.

| Database | Window setup | Health entry | SQLite | Dashboard query | React commit effect |
| --- | ---: | ---: | ---: | ---: | ---: |
| Fresh | 120.58 | 773.63 | 0.91 | 0.11 | 96 |
| Reopen | 102.08 | 763.71 | 0.43 | 0.46 | 102 |

First launch through exit took 1.305 s. Median fell from 1.229 s to 1.009 s versus Phase 4. Host RSS moved from 100.9 to 101.3 MiB and CPU stayed at 0.3%. Descendant RSS median was 153.99 MiB, including shared pages. SQLite alone cannot explain earlier startup fluctuations. These samples do not establish causality or simulate a cold OS boot.

Production JS and CSS decreased from 84,011 to 82,672 bytes gzipped. Keep the 85,000-byte ceiling and whole-output check. The remaining 2,328 bytes provide limited room. Reassess only with a measured change and a breakdown of startup and deferred costs.

## Remaining risks and readiness

See the linked PR validation for native cycle counters, installer results and physical-device exclusions. Keep the regression suite as the Phase 5 entry gate. Verify publisher identity assumptions, permission revocation, unsaved work, protected windows, mixed scales and unplugging on physical machines before production. The exact path or bundle is not a publisher signature. A single open window may represent a different document. Already queued OS actions can complete after cancellation. Longer soak tests with Windows resource tools and Instruments are needed to inspect retained objects, private memory and growth after warm-up.
