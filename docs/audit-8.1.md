# Phase 8.1 audit

Scope covers the dashboard, capture, restore, display routing, resources, shortcuts, tray, switcher and editor. See [repeatable diagnostics](testing.md#phase-81-diagnostics) and the [Phase 4.1 audit](audit-4.1.md).

## Findings by severity

1. **High · Partial activation.** An approved resource sequence could start before a stale manual screen mapping failed. A shared revision and range check now runs before dispatch for combined manual routes. The placement check still runs after delays. Cancelled requests stop before planning or preparing another scan. Revocation during a window read is reported immediately and a readiness sleep cannot overrun its remaining wait budget by a full retry interval. Already submitted OS work can finish after cancellation.
2. **High · Switcher stalls.** Arrow Up from the first row mounted 2,004 options for 1,000 workspaces. Limit the list to the viewport with adjacent rows and the active descendant. Keyboard wrap, scrolling away from the selection, reopen and Enter are covered. A synthetic Chromium input-to-layout sample fell from 639.8 to 13.0 ms at 1,000 and 121.2 to 11.9 ms at 100. Only 25 options mounted in each case. The 46 CSS pixel row assumes the current fixed-size native palette.
3. **Medium · Editor overdraw.** Recomputing every neighboring edge, laying out translated boxes and painting overlapping windows amplified the cost of a drag. Cache unique stops per gesture and display, retain tie order, translate the moving box, isolate guides and skip exactly covered stationary boxes. Keep selected windows and the surface below them. Memoized layer rows receive stable labels and display numbers. Panning already uses one transform. Zoom and preset preview still update visible geometry. Multi-selection uses a set for membership. Undo retains at most 100 transitions with shared unchanged records.
4. **Medium · Storage and ownership.** Layout edits fetched private launch locators twice. Reuse the original JSON from the validated read in the same transaction. The existing rollback and reopen tests now also verify that a previous mapping fails, an edited rectangle maps to the expected position through 20 replans and reconnecting recovers the original coordinates. Preserve single-use launch approval, duplicate suppression, reciprocal window matching, per-run cancellation, owner checks and the Phase 4.1 database fast path.
5. **Medium · Bundle pressure.** Details, capture and Running Apps share one deferred entry. The small count formatter no longer pulls detection UI into the dashboard. Browser preview still preloads offline editing. No new dependency, permission, database version or production timer.
6. **Low · Diagnostic overhead.** Scope benchmark cleanup queries to the header and confirmation. Use locator waits and two settled frames before heap collection. Retaining Playwright handles in an early test made detached nodes appear to grow from 10,186 to 47,686. Removing those handles eliminated that trend on the original build. Long soaks are opt-in. CI retains one web build, frozen dependencies, caches, the two native jobs, one-day artifacts, installer round trips and exact-tree PR reuse. The explicit Cargo build reuses already built targets and guarantees a runnable binary. No new workflow or duplicate platform suite.

## Production Chromium measurements

Linux x64, same checkout and browser, single worker, three fresh opens per size before and after. Medians of the per-run measurements. Each drag has 40 updates, alternating snapping and bypass. Times include a forced layout read. Frame intervals come from animation callbacks. The maximum is the largest observed interval across all runs. These are synthetic samples under variable cloud load.

| Windows | Open ms | Drag median / p95 ms | Frame median / p95 / max ms | Open heap KiB |
| ---: | ---: | ---: | ---: | ---: |
| 10 | 145.0 → 228.6 | 0.7 / 2.7 → 0.6 / 3.5 | 16.7 / 16.8 / 16.8 → 16.7 / 16.8 / 16.8 | 3672 → 3671 |
| 50 | 122.7 → 161.3 | 0.8 / 2.2 → 0.6 / 2.4 | 16.7 / 16.8 / 16.8 → 16.7 / 16.8 / 33.3 | 4017 → 3967 |
| 100 | 184.1 → 169.1 | 1.0 / 3.9 → 0.6 / 3.4 | 16.7 / 16.8 / 83.2 → 16.7 / 16.8 / 16.8 | 4430 → 4315 |
| 500 | 322.4 → 297.6 | 2.4 / 8.1 → 0.6 / 2.0 | 33.3 / 50.0 / 66.7 → 16.7 / 16.8 / 33.3 | 7510 → 6947 |

The original Phase 8 single 500-window sample had 33.4 ms p95 and a 49.9 ms maximum. This rerun was slower at baseline. Small-layout opens got slower in the final sample, particularly at 10 windows (118–235 ms). At 500 the baseline spanned 298–877 ms and the final build 277–361 ms. Treat startup deltas cautiously. Median pointer cost improved across sizes.

The standard workload stacks windows across six exact positions. The separate 500-rectangle stress case offsets all positions slightly. With translation and snap caching but before isolating the scene and guides, one sample had 66.7 / 133.3 ms median / p95 frames. After isolation it reached 16.7 / 66.6 ms with 717 ms to open. Dense overlap remains costly. Neither test measures native compositor FPS.

In a 100-window, 30-cycle open/edit/discard soak, forced-GC counts at cycles 5 and 30 held at 2,686 DOM nodes and 445 listeners (original 2,686 and 443). JS heap rose 4,657 → 4,917 KiB versus 4,645 → 4,901 before. The batch including preset, group keys, undo, redo and fit changed from 48.4 / 284.8 ms median / max to 57.3 / 180.8 ms. This mixed batch did not improve at the median. At 0, 100, 200 and 300 single-window edits the heap measured 4,502 / 4,923 / 5,007 / 5,046 KiB. The test checks the undo cap, branching and reset. These totals include cached modules and the harness.

## Bundle

| Gzipped bytes | Phase 8 | Audit | Unchanged ceiling |
| --- | ---: | ---: | ---: |
| Main | 84,033 | 81,935 | 85,000 |
| Switcher | 77,691 | 77,717 | 80,000 |
| All outside editor | 93,940 | 93,330 | 94,000 |
| Deferred editor | 8,742 | 9,096 | 9,500 |
| Total | 102,682 | 102,426 | 103,500 |

The shared JS is 72,712 bytes. Its React, scheduler and DOM prefix alone compresses to about 68,372 bytes when measured separately. Compression contributions are not additive. The shared sheet is 2,802 bytes. The new details chunk is 6,885 bytes. Controls and smoke remain deferred. Named Lucide imports already tree-shake. Moving the detection UI recovered 2,098 startup bytes. Switcher windowing costs 26 bytes net and editor work costs 354. Keep every guard. Only 670 bytes remain outside the editor and 404 in the editor. Measure any future deferred boundary with the whole-output guard before revisiting limits.

## Native lifecycle and readiness

Linux x64 debug WebKit under Xvfb, five samples per build, desktop access disabled. The cloud environment resumed between builds. These are descriptive comparisons. Fresh means a new isolated database and process. Reopen uses another process with existing data. Neither simulates a cold OS boot.

| Median | Phase 8 fresh / reopen | Audit fresh / reopen |
| --- | ---: | ---: |
| Window ready ms | 259 / 245 | 249 / 305 |
| Cumulative health entry ms | 1390 / 1051 | 1050 / 1155 |
| SQLite ms | 2.05 / 0.49 | 1.51 / 0.39 |
| Dashboard query ms | 0.15 / 0.50 | 0.30 / 0.64 |
| React commit effect ms | 252 / 223 | 268 / 244 |

First launch through navigation and exit took 2.822 → 2.376 s, median 1.959 → 1.577 s. Idle median host CPU held at 0.0%, host RSS rose from 98.4 to 104.6 MiB and summed child RSS changed from 153.43 to 153.39 MiB. Reopen and host memory warrant repeat measurements on fixed hardware. The Phase 8 published Linux sample was 104.8 MiB. The first post-change React sample reached 453 ms.

Phase 8 hosted warm switcher medians were 29.28 ms on Windows x64 and 36.78 ms on macOS ARM64. See the [Phase 8.1 PR](https://github.com/SoloDevAbu/workspace-manager/pulls?q=is%3Apr+head%3Aphase-8.1%2Faudit) for target-specific test results and soak comparisons generated after this commit. Phase 9 readiness depends on both native fixture and installer jobs passing.

The quick WebView is intentionally retained after first use. Native dispatch replaces the event channel on connect. Main and quick channels live with their respective WebViews. Registration rollback and release on exit remain intact. Editor cleanup disconnects its ResizeObserver and removes the close listener. Win32 process handles and macOS AX objects have scoped owners. Counts and short JS samples cannot prove leak freedom. No always-on sampler was added.

Hosted runs cover controlled applications only. Physical key delivery, sleep and wake, hot unplug during placement, mixed-DPI and Retina docking, third-party minimum sizes, permission changes during an actual AX call, protected windows and hour-long private-memory or retained-object traces remain unverified. Review these on hardware with Instruments or Windows profiling tools. Preserve these regression gates before Phase 9. This audit introduces no switching policy.
