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

## Phase 1 workspace checks

The production bundle measured **78,935 compressed bytes** on Node 24.22.3. This adds 6,326 bytes over Phase 0 and leaves 6,065 bytes within the unchanged budget. No frontend dependencies were added.

From the project root run `pnpm exec vitest run src/model.test.tsx --reporter=verbose --silent=false` and `cargo test --locked --manifest-path src-tauri/Cargo.toml --no-default-features --test workspaces scale -- --nocapture`. The regular CI suites include both checks.

| Records | SQLite load | 50 duplicate, favorite and delete cycles | 100 search and filter pairs |
| ---: | ---: | ---: | ---: |
| 100 | 0.41 ms | 11.04 ms | 15.69 ms |
| 1,000 | 4.20 ms | 12.48 ms | 51.72 ms |

Single local debug measurements. Rust loads from in-memory SQLite and uses real transactions, excluding filesystem sync, IPC and rendering. Each JS pair searches by substring with newest modification first, then filters favorites and sorts naturally by name. Measurements include assertions. Gross failure guards are 2 s for loading, 5 s for the operation batch and 2 s for the JS batch. A Playwright test separately checks rendering in batches of 48 and finding the last record.

The native smoke timer now includes an isolated first migration, workspace mutations and preference writes before Settings navigation. A subsequent untimed process reopens the database to check identity and persisted settings. Idle sampling and Phase 0 thresholds are unchanged. Use the PR check notices for target observations.
