# Performance baseline

Phase 0, Debian 13 x64 cloud, Node 24.22.3 and Rust 1.100.1. The production Vite output measured **72,609 bytes** for individually gzipped JS and CSS combined. Run `pnpm build && pnpm budget`. Through Phase 6 the combined ceiling was 85,000 bytes. See Phase 7 for the multi-entry guards.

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

## Phase 2 detection

The production frontend measured **81,327 compressed bytes** against the unchanged 85,000-byte limit. That adds 2,392 bytes over Phase 1 and leaves 3,673 bytes of headroom. Detection does not run on normal startup or in the timed smoke launch.

| Linux debug median, five runs | Phase 1 | Phase 2 |
| --- | ---: | ---: |
| Launch through navigation and exit | 1.855 s | 1.006 s |
| Host RSS | 100.3 MiB | 100.6 MiB |
| Sampled idle CPU | 0.0% | 0.0% |

These cloud measurements include the workspace smoke operations, exclude WebView helper memory and vary with runner load. They do not establish a startup speedup or capture target OS scan latency.

| Synthetic windows | 100 Rust scans (ms) | 100 local filters (ms) | Expanded React render (ms) |
| ---: | ---: | ---: | ---: |
| 10 | 1.55 | 7.11 | 6.89 |
| 50 | 7.75 | 6.60 | 5.38 |
| 100 | 16.15 | 5.64 | 6.86 |
| 500 | 85.85 | 9.19 | 61.48 |

Run `cargo test --locked --no-default-features --manifest-path src-tauri/Cargo.toml --test detection repeated_processing -- --nocapture` for debug filtering, identity grouping, deduplication, display assignment and sorting from scratch 100 times. Each group has two instances and ten windows. Run `pnpm exec vitest run src/detection.test.tsx --reporter=verbose --silent=false` for filtering plus React static markup generation with every row expanded. The JS columns are medians from five runs including assertions and cold-start effects. Times exclude OS messaging, IPC and browser paint. UI tests separately exercise manual refresh and discarded stale results. Desktop tests use controlled windows during the untimed restart and stop the fixture before idle sampling.

## Phase 3

The production web assets total 83,380 gzipped bytes, up 2,053 from Phase 2 (81,327). The 85,000-byte limit and native thresholds are unchanged. Capture runs only on request. A single expiry timer lasts for the preview. Dashboard startup joins summary headers without decoding arrangements.

Run `cargo test --locked --no-default-features --manifest-path src-tauri/Cargo.toml --lib capture_scale -- --nocapture`. These Linux debug medians in milliseconds cover 11 synthetic samples per size, two instances of one app, two displays, one minimized window and no OS or IPC calls. Stages 0–3 follow table order. The SQLite stage includes validation of the workspace name, a new record, JSON checks, a summary and commit in memory. Disk synchronization costs are excluded.

| Windows | Project selection | Serialize | SQLite write | Load and decode |
| ---: | ---: | ---: | ---: | ---: |
| 10 | 0.022 | 0.246 | 0.489 | 0.147 |
| 50 | 0.051 | 0.786 | 0.435 | 0.455 |
| 100 | 0.081 | 1.065 | 0.307 | 0.637 |
| 500 | 0.453 | 5.721 | 1.047 | 3.263 |

Reading 1,000 workspace records with snapshots and preferences took 5.60 ms in the same run. This measures Rust dashboard loading alone. Timing variance is most visible at small sizes. Phase 2 measured detection without storage, so there is no earlier snapshot latency baseline.

Five Linux debug smoke samples passed. Launch through exit took 1.614 s on the first run, then 1.259, 1.048, 1.257 and 1.166 s. The median rose from 1.006 s in Phase 2 to 1.257 s. Idle host RSS was 100.9 MiB on the first run and at the median, up from 100.6 MiB. Median CPU remained 0.0%. The first-launch timer includes the new migration on a fresh database and the existing navigation and write checks. Host scheduling and WebView initialization vary across runs. These results warrant monitoring on target devices and do not isolate a cause.

## Phase 4

Production JS and CSS measure 84,011 bytes gzipped, up 631 from Phase 3 with 989 bytes left. No thresholds changed. The restore dialog mounts only on demand. Run `cargo test --locked --no-default-features --manifest-path src-tauri/Cargo.toml --lib planning_scale -- --nocapture`. Linux debug medians of five runs with one identity, reversed live order and distinct geometry follow. These measure reciprocal matching alone, excluding SQLite, OS calls and external startup.

| Windows | Match time (ms) |
| ---: | ---: |
| 10 | 0.039 |
| 50 | 0.439 |
| 100 | 1.614 |
| 500 | 43.980 |

The matcher uses two passes at most with quadratic comparisons within one application. Work stays off the UI thread. Native tests report time in the placement adapter including verification separately from the worker interval that includes launch readiness. Neither is a measure of time to user-visible paint.

Phase 3 startup investigation found that the capture fixture runs outside the first launch timer. That timer includes process and WebView startup, fresh database creation, workspace edits, navigation and exit. In a Linux microcheck with Python SQLite 3.53.1, 31 separate fresh file opens, immediate schema transactions, user_version updates and closes per variant took median 14.94 ms through 002 and 12.11 ms through 003. This did not reproduce a hundreds-of-milliseconds migration regression. It does not isolate WebView startup or match native runner hardware. Compare fixed-host cold and warm starts separately during the planned audit.

- [Phase 4.1 measurements, fixes and remaining risks](audit-4.1.md)

## Phase 5 display routing

Linux debug, single test thread. The adaptive_scale test times a fresh eight-to-three plan and all target calculations with synthetic inputs. It excludes OS enumeration, reciprocal matching and native writes.

| Windows | Median µs (21 samples) | Maximum µs |
| ---: | ---: | ---: |
| 10 | 20.6 | 179.8 |
| 50 | 33.0 | 102.9 |
| 100 | 52.0 | 197.7 |
| 500 | 221.6 | 631.0 |

In the same process the unchanged five-sample reciprocal matcher measured 0.481 ms distinct and 37.19 ms shifted at 500 windows. Phase 4.1 recorded 0.515 and 43.27 ms. Differences between runs do not establish a speedup. Source and target planning happens once per restore, outside candidate comparisons. The UI grew from 82,672 to 83,442 gzip bytes, leaving 1,558 under the unchanged 85,000 guard. One Linux debug WebView smoke took 1.671 s through navigation and exit, with idle host RSS 101.3 MiB, child RSS 154.25 MiB and host CPU 0.0%. This is a single shell sample and excludes physical display changes.

## Phase 6 ordered resources

Linux debug with desktop features, 21 iterations per size on one test thread. The load stage reads a single in-memory SQLite list, deserializes it and validates synthetic HTTPS targets. Planning filters disabled and duplicate requests. Measurements exclude picker, filesystem checks, IPC, startup delays and external applications.

| Entries | Load median / max (ms) | Plan median / max (ms) |
| ---: | ---: | ---: |
| 10 | 0.114 / 0.265 | 0.009 / 0.027 |
| 100 | 1.010 / 1.303 | 0.084 / 0.189 |
| 500 | 6.149 / 9.033 | 0.645 / 3.784 |

The focused no-default-features run measured 4.72 ms load and 0.534 ms planning at 500. The desktop run's 500-window adaptive plan measured 0.255 ms versus 0.222 ms in Phase 5. One Linux embedded WebView run took 1.417 s through navigation and exit with 101.5 MiB host RSS, 154.22 MiB child RSS and 0.0% sampled idle host CPU. Phase 5 measured 1.671 s, 101.3 MiB, 154.25 MiB and 0.0%. Single samples cannot establish a trend.

The production build reuses already imported icons, dialog controls and restore feedback. Compressed JS and CSS rose from 83,442 to 84,914 bytes. Only 86 bytes remain under the unchanged limit. Measure bundle composition before adding UI dependencies. No new startup IPC or polling was added.

## Phase 7 desktop access

Node production Vite build, individually gzipped JS and CSS, excluding HTML as before. Phase 6 used 84,914 bytes in a single entry. Only 86 bytes remained. The first multi-entry build still needed about 85.5 kB at startup. Shared React, symbols, theme and IPC code avoid shipping a second framework copy. Capture, editing, shortcut settings and debug smoke are deferred. Browser preview preloads editing before offering offline use.

| Asset set | Bytes | CI ceiling |
| --- | ---: | ---: |
| Main desktop startup | 83,929 | 85,000 |
| Switcher including shared assets | 77,623 | 80,000 |
| All shipped JS and CSS counted once | 93,566 | 94,000 |

The shared entry accounts for about 75.5 kB, the switcher's unique assets about 2.1 kB. Settings adds about 1.2 kB. Separate chunk compression and module boundaries add overhead. The original combined limit would allow less than one tenth of the switcher's unique cost even before shortcut settings and channel support. The revised total leaves 434 bytes while the unchanged main startup guard still catches eager imports. `pnpm budget` walks static imports and CSS from the Vite manifest, then independently counts all JS and CSS including deferred and debug chunks.

Linux Chromium with two Playwright workers, 20 repeated synthetic opens per size, median / maximum input to selected DOM match in ms measured 1.6 / 5.0 for 100 and 1.8 / 5.7 for 1,000. These timings exclude OS key delivery and paint. Native CI reports one cold and 20 warm dispatch-to-animation-frame samples in the embedded debug build. Compare warm medians to the 100 ms target. Read host and child memory separately, since the second WebView stays allocated after first use.

One Debian x64 debug Xvfb run with desktop access disabled measured 1.244 s through smoke exit, idle host 104.7 MiB, children 153.42 MiB and host CPU 0.3%. Phase 6 measured 101.5 MiB, 154.22 MiB and 0.0%. Separate samples and short runs cannot establish a leak or long-term tray cost.

The first hosted debug runs before adding the longer idle interval measured Windows x64 cold 390.20 ms and warm median / max 30.68 / 38.13 ms, macOS ARM64 cold 645.37 ms and warm 40.44 / 148.93 ms. A macOS retry triggered by a failed installer artifact download measured cold 521.92 ms and warm 38.23 / 92.24 ms. The warm median reached the target on both platforms, with a Mac outlier above it. These samples begin at Rust dispatch and end at a frame callback. They exclude physical keyboard input and compositor latency. Windows handles held at 374 while child RSS rose from 363.04 to 372.19 MiB. Mac descriptors held at 8 and separate child data was unavailable. See the [longer idle procedure](testing.md#phase-7-desktop-access) for checking growth after the burst.

## Phase 8 layout editor

Production Vite build with the Phase 7 per-file gzip method. The remaining 434 bytes could not cover the editor. Its isolated entry adds about 6.4 kB of JavaScript and 2.34 kB of CSS without a graphics dependency. The manifest check counts only that dynamic entry and its CSS against the new allowance. The old total ceiling still applies to every other asset, including editor integration. A separate overall cap prevents unbounded deferred growth.

| Asset set | Phase 7 bytes | Phase 8 bytes | CI ceiling |
| --- | ---: | ---: | ---: |
| Main startup | 83,929 | 84,033 | 85,000 |
| Quick switcher | 77,623 | 77,691 | 80,000 |
| Everything outside editor | 93,566 | 93,940 | 94,000 |
| Deferred editor | 0 | 8,742 | 9,500 |
| Total | 93,566 | 102,682 | 103,500 |

Run `CHROMIUM_PATH=/usr/bin/chromium pnpm e2e editor.spec.ts -g benchmark` against current production assets. Linux x64 headless Chromium, one worker, one fresh page per size. Opening runs from click in loaded details through the first frame after fitted tiles appear. Loading the module directly on demand and deferring tile creation until fit replaced an earlier Suspense implementation measuring 417 / 448 / 566 / 767 ms on the same sizes. Each drag samples 40 pointer updates with a forced layout read. Frame intervals are animation callback timings. Heap is Chromium JS after forced collection before opening, while open and after discard.

| Windows | Open ms | Move ms median / p95 / max | Frame ms median / p95 / max | Heap KiB before / open / closed |
| ---: | ---: | ---: | ---: | ---: |
| 10 | 98.9 | 1.0 / 2.2 / 2.4 | 16.7 / 16.8 / 16.8 | 2860 / 3675 / 3847 |
| 50 | 146.0 | 1.2 / 2.2 / 2.7 | 16.7 / 16.7 / 16.7 | 2990 / 4020 / 4091 |
| 100 | 108.4 | 1.6 / 2.7 / 4.6 | 16.7 / 16.7 / 16.8 | 3185 / 4433 / 4379 |
| 500 | 323.0 | 2.1 / 5.1 / 7.8 | 16.7 / 33.4 / 49.9 | 4486 / 7511 / 6534 |

The 500-window case drops frames. With two browser workers alongside native compilation its opening took 1666 ms and a frame reached 150 ms. CI guards median move cost below 16.67 ms and opening below 3 s to accommodate contention. The heap includes module caches and test code. These short samples cannot establish leak freedom or compositor FPS. A separate Linux debug Xvfb navigation smoke measured 1.936 s, 104.8 MiB host, 153.59 MiB child RSS and 1.3% host CPU with desktop access disabled. Check actual WebView interaction on both targets.

## Phase 8.1 audit

See the [audit measurements](audit-8.1.md) for the repeated Phase 8 comparison, the separate distinct-rectangle case, heap and lifecycle measurements and all five unchanged asset ceilings. The [diagnostic commands](testing.md#phase-81-diagnostics) use the current production build.

## Phase 9 switching

The production build measured 82,525 main, 77,552 quick, 93,772 non-editor, 9,098 deferred editor and 102,870 total gzipped JS + CSS bytes. Compared to [Phase 8.1](audit-8.1.md) the changes are +590, −165, +442, +2 and +444 bytes. All five limits are unchanged. An initial separate settings chunk measured 94,539 outside the editor and 103,636 overall before the extra fixture exercise. Controls now share the deferred details chunk and quick styles share the common sheet. This trades a slightly larger main stylesheet and details download for less duplicate compression overhead. Recheck the 228-byte non-editor margin before future changes.

Use `cargo test --locked --manifest-path src-tauri/Cargo.toml --features tauri/custom-protocol --lib switching_scale -- --nocapture --test-threads=1`. Each Linux debug size uses 11 fresh sessions, five windows per synthetic app and half the apps shared. Switch time starts with recording destination matches and includes policy filtering, fake minimization, verification and session commit. Undo includes lookup, identity checks and simulated placement. The fake scans an in-memory window vector. These measurements complement the existing reciprocal matching and monitor benchmarks. They exclude IPC, native discovery, external application startup and real OS movement. There is no previous switching-only baseline.

| Windows | Switch median / max ms | Undo median / max ms |
| ---: | ---: | ---: |
| 10 | 0.020 / 0.365 | 0.005 / 0.020 |
| 50 | 0.117 / 0.445 | 0.035 / 0.050 |
| 100 | 0.247 / 2.391 | 0.098 / 0.481 |
| 500 | 4.824 / 7.188 | 2.578 / 5.633 |

The shared cloud host showed scheduling outliers. An earlier run immediately after a large binary link reached 468.252 ms for one 500-window sample. Treat these as descriptive measurements, not latency guarantees. The two-worker Chromium regression run measured median input-to-selection of 2.3 ms at 100 and 2.4 ms at 1,000 workspaces.

## Phase 10 scheduling

Linux x64 debug, 11 in-process samples of varied synthetic weekly rules with a fixed New York clock. Run `cargo test --locked --features tauri/custom-protocol --lib scheduler_scale -- --nocapture --test-threads=1` in src-tauri. These times cover civil occurrence planning only.

| Rules | Median µs | Maximum µs |
| ---: | ---: | ---: |
| 10 | 22 | 32 |
| 100 | 363 | 494 |
| 1,000 | 2,635 | 2,974 |

The opt-in Linux test `cargo test --locked --features tauri/custom-protocol --bin workspace-manager scheduler_idle -- --ignored --nocapture --test-threads=1` samples the isolated test process for five seconds per case. Disabled RSS stayed at 5,112 KiB. With 1,000 rules and a future deadline it stayed at 5,940 KiB. Both registered zero process CPU ticks. The enabled waiter returned only when disconnected, with no timer expiry. SQLite fixture setup and allocator retention affect this comparison. This short test excludes WebViews and native OS listeners and cannot establish long-term stability or battery impact.

The first production build measured 97,090 bytes outside the editor, 106,187 total. Phase 9 had just 228 spare base bytes. Sharing the clock icon, using the existing check icon for readiness and simplifying the Settings glyph cut the initial integration cost. The final gzipped JS and CSS measurements include the later safety checks.

| Asset group | Phase 9 | Phase 10 | Ceiling |
| --- | ---: | ---: | ---: |
| Main | 82,525 | 82,641 | 85,000 |
| Quick | 77,552 | 77,579 | 80,000 |
| Base including shared code | 93,772 | 93,887 | 94,000 |
| Editor | 9,098 | 9,098 | 9,500 |
| Automation | — | 3,083 | 3,500 |
| Total | 102,870 | 106,068 | 107,000 |

The 3,500-byte addition covers only the dynamic Automation entry and CSS with 417 bytes of margin. The existing 103,500 allowance for everything else remains the sum of the original base and editor caps. All shared imports and event wiring count against the base. No frontend packages were added.

The isolated Linux WebKit debug smoke with no rules measured 1.475 s launch through navigation and exit, 105.6 MiB host RSS, 0.3% host CPU and 153.41 MiB child RSS. The Linux app has no native automation observer. Do not compare this host directly with the isolated scheduler test above.

## Phase 11 protection

Linux x64 debug, five fresh in-memory SQLite samples per size. Medians in milliseconds from `cargo test --locked --features tauri/custom-protocol --lib protection_scale -- --nocapture`. Each configuration has N synthetic website resources. Checkpoint projection and commit use a separate N-window report. History list reads two headers, cleanup releases a pin and evaluates quotas, backup includes serialize, checksum and parse, and restore includes preview and transactional replacement. Filesystem latency and OS scans are excluded.

| N | Create point | List | Cleanup | Backup | Restore | Checkpoint |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 10 | 0.658 | 0.034 | 0.255 | 1.422 | 2.362 | 0.629 |
| 100 | 3.589 | 0.042 | 0.168 | 8.506 | 12.067 | 3.715 |
| 500 | 13.620 | 0.056 | 0.200 | 38.752 | 54.560 | 20.074 |

Run `cargo test --locked --features tauri/custom-protocol --bin workspace-manager protection_idle -- --ignored --nocapture` alone on Linux. In one five-second sample per mode the process recorded zero CPU ticks, zero writes and no callback. RSS was 3,028 KiB with the timer disabled and reached 3,044 KiB with the worker sleeping until the five-minute deadline. The repeated identical checkpoint test asserts zero additional SQLite changes. These short measurements exclude native scan time, WebViews and long-term memory behavior.

The Linux WebKit debug smoke measured 1.276 s through navigation and exit, 106.6 MiB host RSS, 0.3% host CPU and 153.46 MiB child RSS. Fresh/reopened SQLite initialization took 3.77/0.52 ms. This is a single disabled-mode smoke sample. Measure actual checkpoint wake costs on both target platforms before drawing battery-life conclusions.

| Gzipped JS and CSS | Phase 10 | Phase 11 | Ceiling |
| --- | ---: | ---: | ---: |
| Main | 82,641 | 82,582 | 85,000 |
| Quick | 77,579 | 77,593 | 80,000 |
| Base including shared code | 93,887 | 93,904 | 94,000 |
| Editor | 9,098 | 9,090 | 9,500 |
| Automation | 3,083 | 3,083 | 3,500 |
| Protection | — | 4,300 | 4,800 |
| Total | 106,068 | 110,377 | 111,800 |

Phase 10 left 113 base bytes. The first build measured 98,527 including the new panel in base. Reusing icons and splitting only the dedicated dynamic module and CSS keeps the existing guards. The total adds the same 4,800-byte allowance to 107,000. No new frontend dependency. Only 96 base bytes remain, so profile shared code before further additions.

See the [Phase 11.1 audit](audit-11.1.md) for the archive, idle, editor, startup, switching and asset comparisons and limits of the measurements.

## Phase 12 desktop redesign

Production Vite build, Node 24.22.3 on Linux. `pnpm budget` sums individually gzipped JS and CSS assets. Main and quick include shared imports and overlap with base. Base plus the four named deferred entries equals total.

| Asset group | Phase 11.1 | Phase 12 | Guard |
| --- | ---: | ---: | ---: |
| Main startup | 81,719 | 83,797 | 85,000 |
| Quick switcher | 77,358 | 76,298 | 80,000 |
| Base | 92,970 | 97,637 | 98,500 |
| Editor | 9,095 | 9,164 | 9,500 |
| Automation | 3,076 | 3,138 | 3,500 |
| Protection | 4,393 | 4,615 | 4,800 |
| Getting started | — | 1,812 | 2,000 |
| Total | 109,534 | 116,366 | 117,500 |

The first redesign build measured 84,438 startup, 99,149 under the old base definition and 116,067 total. Moving detection styles to the shared details import dropped startup to 83,754 at a small cost to combined compression. The final build includes validation and shortcut feedback. Switcher styles are isolated, yielding a 1,060 byte improvement relative to Phase 11.1.

Under the old accounting, final base would be **99,449 / 94,000**. Giving the guide its own dynamic-entry check leaves **97,637** for the dashboard, shared and remaining assets. The additional 4,667 bytes over Phase 11.1 include responsive layouts, visible geometry previews, recent navigation, shortcut and focus handling and secondary screen styles. Shared code still counts toward base. Increase base to 98,500 and combined output from 111,800 to 117,500, leaving 863 and 1,134 bytes respectively. No new fonts, packages, images or runtime fetches from external services. Documentation screenshots are outside the app bundle.

One Linux debug WebKit smoke under Xvfb launched through navigation and exit in 3.002 s. Fresh builder, cumulative first window, cumulative health, SQLite, records and React were 14.43 / 553.04 / 2,207.97 / 1.60 / 0.14 / 184 ms. Idle host 107.0 MiB at 0.3% CPU and children 151.37 MiB, versus Phase 11.1 medians of 107.5 and 153.01 MiB. Elapsed startup exceeded the earlier 1.232 s median. Most elapsed time preceded the health call. Smoke opens the ordinary dashboard without the guide. This single sample establishes neither a startup trend nor long-term stability.

Two Chromium workers with concurrent Rust validation measured 873.8 ms to the first 48 of 1,000 workspaces, 24.4 ms to the filtered DOM and switcher input medians of 4.7 / 6.9 ms for 100 / 1,000 entries. These loaded-host samples are functional checks. Compare isolated measurements before inferring regressions. See the Phase 12 pull request for editor samples and target-runner results.

## Phase 13 candidate

All eight gzip limits remain unchanged. Package notices live outside the WebView assets.

| JS + CSS bytes | Phase 12 | RC1 | Limit |
| --- | ---: | ---: | ---: |
| Main | 83,797 | 83,800 | 85,000 |
| Switcher | 76,298 | 76,298 | 80,000 |
| Base | 97,637 | 97,639 | 98,500 |
| Editor | 9,164 | 9,177 | 9,500 |
| Automation | 3,138 | 3,139 | 3,500 |
| Protection | 4,615 | 4,617 | 4,800 |
| Guide | 1,812 | 1,812 | 2,000 |
| Total | 116,366 | 116,384 | 117,500 |

Only a single editable tile with handles prepares a transform layer. An alternating Chromium comparison on the same production page with 500 distinct placements, three samples per style, measured median open 264.4 → 224.4 ms, median of pointer p95 2.9 → 1.7 ms and frame p95 16.8 → 16.7 ms. Worst frame 33.3 → 16.8 ms. The separate final-build samples below show why these small samples cannot guarantee steady 60 FPS. One Chromium worker, three fresh runs per case, times in ms. Each p95 column reports the median of the three p95s.

| Layout | Open median | Pointer p95 | Frame p95 | Worst frame |
| --- | ---: | ---: | ---: | ---: |
| 10 stacked | 89.4 | 2.3 | 16.7 | 16.8 |
| 50 stacked | 99.1 | 1.4 | 16.7 | 16.8 |
| 100 stacked | 90.2 | 1.3 | 16.8 | 33.3 |
| 500 stacked | 156.0 | 1.8 | 16.8 | 16.8 |
| 500 distinct | 260.3 | 4.5 | 16.8 | 49.9 |

Linux x64 debug, one synthetic 63,228,441-byte archive round trip per revision. Encode took 20.35 → 21.77 s, parse and summarize 14.44 → 15.51 s and commit 2.70 → 2.72 s. Observed process high-water memory was about 323 MiB in both runs (sampled VmHWM before, process maximum RSS after). Per-entry encoding eliminates a second whole payload string. The complete in-memory test still holds input, fixture data and decoded records. Treat the timings as a possible cost and investigate near-limit memory on target systems. The main protection is limiting concurrent archive work and rejecting excessive lists early.

One Linux WebKit debug smoke with other checks running took 3.252 s through navigation and exit, including 2.54 ms SQLite. Host 107.1 MiB and 0% sampled idle CPU, children 151.18 MiB. Optimized fresh profiles took 1.305 s after a direct Cargo build and 1.633 s after a Tauri CLI build to reach a migrated database. The endpoints differ. Isolated five-second worker tests measured zero CPU ticks for both zero and 1,000 idle rules. Checkpointing off/on used 0/1 ticks, 6,780 KiB RSS unchanged and zero bytes written. These short Linux checks cannot certify target startup, hardware graphics or sustained background stability.

## Phase 13.1 UI refinement

Linux, Node 24.22.3 and a production Vite build. Gzipped JS and CSS, including shared imports for each entry. Main and quick overlap with base. The same manifests, loading boundaries, dependencies and eight guards remain in place.

| Group | Phase 13 | Phase 13.1 | Limit |
| --- | ---: | ---: | ---: |
| Main | 83,800 | 84,151 | 85,000 |
| Quick | 76,298 | 76,370 | 80,000 |
| Base | 97,639 | 98,226 | 98,500 |
| Editor | 9,177 | 9,238 | 9,500 |
| Automation | 3,139 | 3,251 | 3,500 |
| Protection | 4,617 | 4,669 | 4,800 |
| Guide | 1,812 | 1,820 | 2,000 |
| Total | 116,384 | 117,204 | 117,500 |

The changes add 351 bytes to main and 820 bytes overall. Base has 274 bytes left, protection 131 and total 296. Recheck all three before adding shared UI.

### Interactive measurements

Chromium 156 on Linux, one worker, synthetic production pages. Timings and WebKit smoke below were collected before the compact font adjustment. The size table includes that CSS adjustment. The ordinary editor run passed 12 stacked and three distinct samples. Frame p95 varied from 16.7 to 66.7 ms with a worst frame of 116.7 ms. To check the difference from the previous host, another run alternated builds of `21c9244` and Phase 13.1 on this machine with the same fixtures and reversed the order in round two. Three samples per build and size. Each cell shows Phase 13 → Phase 13.1 in ms, with the median opening time, medians of the per-run p95s and the single slowest frame.

| Windows | Open | Pointer p95 | Frame p95 | Worst frame |
| --- | ---: | ---: | ---: | ---: |
| 10 stacked | 176.8 → 149.5 | 6.9 → 2.3 | 16.8 → 16.7 | 66.8 → 16.8 |
| 50 stacked | 181.2 → 204.0 | 3.9 → 5.8 | 16.8 → 33.3 | 16.8 → 50.0 |
| 100 stacked | 253.1 → 259.5 | 4.4 → 6.2 | 16.8 → 33.3 | 33.4 → 33.4 |
| 500 stacked | 245.0 → 263.2 | 4.4 → 3.9 | 16.8 → 16.8 | 50.0 → 100.0 |
| 500 distinct | 662.7 → 640.1 | 4.6 → 7.1 | 16.7 → 33.4 | 50.0 → 50.1 |

All 30 alternating cases passed. The 500 distinct median JS heap after GC was 7,571 → 7,572 KiB open and 6,531 → 6,533 KiB after closing. Both builds had substantial latency variation. Every run had a median frame interval of 16.7 ms. The slower tail in three workloads warrants checking on real GPUs. The pointer path, snapping and scene transforms are unchanged.

A further probe used three alternating pairs of 200 pointer events each, moving back and forth across the same 500 distinct rectangles. Chromium DevTools Performance counters with thread ticks recorded 200 style recalculations and zero layout passes per run on both versions. Median aggregate style time was 205 → 185 ms per 200 events. Pointer p95 medians were 4.1 → 3.5 ms, frame p95 33.3 → 33.3 ms. The slowest frame was 83.4 → 233.4 ms, while the longest updated pointer sample was 11.7 ms. This test found no additional layout work and cannot rule out compositor stalls. Retain the short tests and recheck frame pacing on actual devices.

### Library, switcher and WebKit

The same alternating build setup ran three isolated trials per size with identical searches. With 1,000 synthetic records the median time to 48 dashboard cards was 672.8 → 432.5 ms and input to a filtered DOM took 21.6 → 12.3 ms. In the switcher, medians of 20-query run medians were 3.9 → 3.7 ms for 100 records and 4.7 → 3.2 ms for 1,000. A 164.2 ms maximum in the ordinary two-worker run did not recur in these trials. The largest isolated 1,000-record input took 16.2 → 14.9 ms. These measurements exclude the OS shortcut and native window opening. Sample counts and host variability limit comparisons.

One Linux x64 debug WebKit smoke under Xvfb took 2.633 s through navigation and exit. Fresh/reopen cumulative window readiness was 405/181 ms and health entry 1,487/1,165 ms. SQLite took 3.70/0.37 ms, record reads 0.73/0.61 ms and React 462/287 ms. Short idle sample of 108.4 MiB host RSS, 151.31 MiB child RSS and 0.7% host CPU. The earlier Phase 13 single run measured 107.1 and 151.18 MiB and 0% CPU with other checks running. Keep the longer tray checks and native WebView measurements separate.
