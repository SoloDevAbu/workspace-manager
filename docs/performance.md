# Performance baseline

Phase 0, Debian 13 x64 cloud, Node 24.22.3 and Rust 1.100.1. The production Vite output measured **72,609 bytes** for individually gzipped JS and CSS combined. Run `pnpm build && pnpm budget`. Missing or empty assets and totals above 85,000 bytes fail.

On Windows x64 and macOS ARM64, run `python scripts/smoke.py` with the embedded debug build described in [testing](testing.md). Record OS, hardware and build mode. Compare at least five runs on identical hardware using the median and report the first cold run separately. The timer starts before process creation and includes WebView initialization, migration, navigation and exit. It is an upper bound on startup, not time to first paint.

A second launch settles for five seconds before a three-second idle CPU sample and a resident memory snapshot. These measure the host process only. WebView helper and GPU memory need separate OS profiling before making end-user resource claims. CI uses initial gross regression limits of 20 seconds, 300 MiB RSS and 25% of one CPU core. Treat these as failure guards, not performance goals. Establish target-specific release baselines on real hardware before tightening. Avoid timers, network calls and polling during normal idle use.

## Cloud reproduction

Run `bash scripts/cloud-smoke.sh` against the embedded debug binary on the prepared cloud machine. This uses Xvfb, a session bus, a read-only WebKit overlay and psutil 7.2.2. Five consecutive checks passed.

| Sample | Launch through exit (s) | Idle host RSS (MiB) | CPU (%) |
| --- | ---: | ---: | ---: |
| First | 1.179 | 114.2 | 0.0 |
| 2 | 1.125 | 114.3 | 0.0 |
| 3 | 0.940 | 114.2 | 0.0 |
| 4 | 0.960 | 114.5 | 0.3 |
| 5 | 0.974 | 113.8 | 0.0 |
| Median | 0.974 | 114.2 | 0.0 |

These are local Linux debug observations with a previously initialized database. They exclude display setup and do not predict Windows or Mac performance. A rounded zero CPU sample does not imply zero background work.

## Target runner observations

[Run 50665767550](https://github.com/SoloDevAbu/workspace-manager/actions/runs/50665767550) produced these single debug samples before packaging. The Windows installer comparison subsequently failed because it did not account for Tauri's NSIS marker substitution. Both native smoke tests passed.

| Runner | Launch through exit (s) | Idle host RSS (MiB) | CPU (%) |
| --- | ---: | ---: | ---: |
| Windows x64 | 6.437 | 34.5 | 0.0 |
| macOS ARM64 | 2.795 | 78.1 | 1.1 |

Hosted runner variability and WebView processes outside host accounting limit comparisons. These are initial observations, not release targets.
