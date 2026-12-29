# Phase 11.1 engineering audit

Scope covers the Phase 11 merge 392a7e0 through the fixes in this branch. All measurements below identify the workload. See [testing](testing.md), [backup format](backup-format.md) and [dependency review](third-party.md) for reproduction, trust boundaries and notices.

## Findings by severity

| Severity | Finding | Treatment |
| --- | --- | --- |
| Critical | No confirmed critical defect in the reviewed flows | No assurance of absence, particularly outside the controlled fixtures |
| High | Phase 10 approval status borrowed a restoration outcome containing non-shareable macOS objects across an async boundary. The desktop command failed to compile. | Pass the next token and failure count by value. Test stale and repeated continuations. Keep native ownership rules intact. |
| High | A corrupt latest backup could pass the unchanged-file check and trigger retention of the wrong copy. Imported preferences could reduce retention over pre-existing history. | Verify bytes against the expected digest with bounded reads before skipping publication or pruning. Reject linked targets, protect existing quotas and pinned points. Test file replacement, registration failure and low space. |
| High | Bundled SQLite WAL advisory and Linux development D-Bus advisory | Updated the affected locks and bundled engine. No outstanding vulnerability matches in the two scans. Recheck at release. |
| Medium | Stale checkpoint work could finish after reconfiguration. Opening a manual recovery review moved the scheduler cutoff. | Invalidate workers by generation, serialize automatic backups and recheck authorization and report completeness before saving. Only an actual recovery hold consumes startup events. |
| Medium | Large archives repeated decoding under contention and sent every private resource to the import view. | Copy stable rows under the connection lock, perform export validation and encoding outside it, reuse internally validated data, send preview summaries and fetch resources for one selected entry on demand. Retain commit-time conflict checks and validate picker replacements. |
| Medium | Unverified macOS execution and large first-window variance | Move the Apple Silicon leg to standard macos-26. Separate builder and window setup from SQLite and render timings, record switcher show separately and use a recovered database in native smoke. Physical checks remain open. |
| Low | Directional text controls in executable paths, implicit form destination, duplicated icon runtime | Reject misleading locators, block form submissions in CSP and render cached Lucide SVG geometry with shared accessibility handling. |

## Integrity, recovery and authorization

- No schema change. Upgrade and unsupported-version tests, rollback of uncommitted child-process writes, SQLite page exhaustion, short writes, disappearing destination and registration failure passed. An interrupted registration can leave a complete untracked file. Preserve older registered copies. A flushed temporary file and atomic publication cannot guarantee survival of a volume failure. Cleanup must use a registered file and matching content. A concurrent local change between verification and unlink, or a hostile parent directory, remains a risk. Use an app-controlled private directory.
- Replayed 100 checkpoint reports with ten changes into one latest slot. Failed and incomplete work must preserve the valid checkpoint. Dirty recovery holds startup/login until a decision, manual review leaves future schedules intact. Disabled imported rules, explicit approval for launches, untrusted input bounds, cross-platform omission or relocation, pins and original-layout retention stay in force. A checksum detects damage and gives no author identity. Backups contain private paths and URLs in plaintext. Recovery excludes document internals.
- Reviewed capability scope, CSP, main-window caller checks, switcher action limits and user selection tokens. No new shell, filesystem or remote privileges. Restrict web resources to HTTP(S), revalidate paths and process ownership, keep Windows GUI executable and macOS bundle checks, and bind one-use approval to the current configuration. This does not attest publisher identity. Process permission revocation and monitor changes require live revalidation. Keep diagnostics aggregate only.
- Rust remains responsible for persistence, consent, mapping, cancellation and switch state. React owns editor drafts and confirmation UI. Synthetic and browser checks cover edited placements, stale revisions, manual priority, unsaved changes, duplicate dispatch, cancellation, undo after user movement and changed displays. Native probes now take the controlled fixture through export, clean import, dirty reopen and selective recovery before switch and undo. These checks do not simulate every concurrent OS event or prove a full personal-desktop workflow.

## Measurements

Linux cloud, Rust debug, synthetic inputs unless specified. Compare timings within each workload. No size or latency threshold changed.

| 500-resource history operation or 500-window checkpoint, median of five, ms | Phase 11 | Audit |
| --- | ---: | ---: |
| Create | 13.620 | 13.237 |
| List | 0.056 | 0.067 |
| Release and cleanup | 0.200 | 0.224 |
| Export and parse | 38.752 | 32.298 |
| Preview and revert | 54.560 | 57.236 |
| Checkpoint | 20.074 | 19.667 |

The focused run avoids concurrent suites. Export and parse reached 43.943 ms during the full suite. The small increases in list, cleanup and revert merit monitoring.

The opt-in near-limit test uses 31 groups of 500 synthetic URL resources, 63,228,441 encoded bytes, two isolated in-memory databases and one run per build. Export went from 33.618 to 21.164 s, parse and summary from 17.596 to 15.922 s, commit from 12.661 to 3.922 s. Peak test process RSS fell from 341,212 to 330,216 KiB. This excludes WebView, picker and real disk throughput. Large imports can still consume hundreds of MiB and hold the writer during commit. Test low-memory machines, genuine disk exhaustion and abrupt power loss before release.

- 1,000 summary rows loaded in 5.107 ms. Capture at 500 windows took 0.717 / 8.937 / 1.072 / 4.931 ms for projection / serialization / write / read. A hundred 500-window processing passes took 102.384 ms. At 500 placements, eight displays down to three took 0.278 ms. Switching and undo measured 3.904 / 2.351 ms. Loading and planning 500 resources took 5.628 / 0.650 ms.
- Same-process reference / current matching medians for 500 windows in ms were 2.020 / 1.972 at ten per app, 50.989 / 0.641 reversed distinct, 20.126 / 0.005 tied and 57.144 / 58.653 shifted. The shifted worst case stays quadratic to protect reciprocal matching. No external startup time included.
- Scheduling 1,000 rules measured 3.239 ms median and 42.931 ms max. In separate five-second blocked waits, zero and 1,000 rules used zero CPU ticks, RSS increased 64 and 0 KiB. Disabled and five-minute checkpoint waits used one and zero ticks, zero disk bytes written, RSS increased 0 and 64 KiB. No timer callbacks due. These do not measure system wake-ups or actual battery consumption.
- Linux debug WebKit under Xvfb, three fresh processes and reopens. Median launch through navigation and exit 1.232 s (prior single sample 1.276 s), range 1.231–1.864 s. Idle host 107.5 MiB median and 0–0.3% CPU, children 153.01 MiB median (prior 106.6 / 153.46 MiB). Fresh / reopen median builder 2.40 / 1.66 ms, cumulative window ready 173.79 / 125.18 ms, cumulative health entry 968.04 / 814.43 ms, SQLite 2.68 / 0.74 ms, records 0.26 / 1.05 ms, React 119 / 127 ms. These intervals overlap. Fresh process does not imply cold OS cache.
- Phase 11 hosted Windows job 161774016246 reached first window at 5,695 ms and health at 5,809 ms with SQLite 53.37 ms and React 91 ms. Reopen setup was about 360 ms. Investigate runner/WebView initialization before optimizing queries. Warm switcher median 30.82 ms, maximum 32.49 ms. In 120 s hidden, host CPU 0%, host 36.43 to 31.19 MiB, handles 376 to 370, children 372.24 to 334.95 MiB. New show timing separates host delay from frame latency for macOS outliers. No assumption of leak freedom or macOS equivalence.

### Production Chromium

Two-worker dashboard sample at 1,000 workspaces reached 48 cards in 180.2 ms and reflected search in 16.6 ms. Switcher input median 1.9 ms at 100 and 2.3 ms at 1,000, max 7.3 ms at 1,000 with 25 mounted.

Editor, single worker, three fresh samples of 40 events per size. Median opening and median of p95 intervals, worst frame across samples, ms before → after.

| Windows | Open | Pointer p95 | Frame p95 | Worst frame |
| --- | ---: | ---: | ---: | ---: |
| 10 | 94.0 → 79.5 | 1.6 → 1.5 | 16.8 → 16.7 | 16.8 → 16.8 |
| 50 | 77.4 → 64.2 | 1.4 → 1.5 | 16.7 → 16.7 | 16.8 → 16.8 |
| 100 | 78.6 → 85.6 | 1.4 → 1.2 | 16.8 → 16.8 | 16.8 → 16.8 |
| 500 stacked | 166.4 → 183.9 | 2.5 → 1.7 | 16.8 → 16.8 | 16.8 → 16.8 |
| 500 distinct | 305.6 → 319.8 | 2.9 → 2.5 | 16.8 → 16.8 | 33.2 → 16.8 |

Distinct opens ranged 280–403.4 ms after changes. A brief focused Rust test overlapped the first distinct sample. Opening cost remains material. Earlier frame outliers did not reproduce reliably enough to justify another renderer. At forced GC after 5 and 50 cycles the DOM count stayed 2,693, listeners 447 and heap rose 4,635 to 5,011 KiB. At 0/100/200/300 edits heap measured 4,509/4,929/5,013/5,047 KiB. Confirm with production WebViews and longer sessions.

### Assets and workflow

| Gzip bytes | Phase 11 | Audit | Ceiling |
| --- | ---: | ---: | ---: |
| Main | 82,582 | 81,719 | 85,000 |
| Switcher | 77,593 | 77,358 | 80,000 |
| Base | 93,904 | 92,970 | 94,000 |
| Editor | 9,090 | 9,095 | 9,500 |
| Automation | 3,083 | 3,076 | 3,500 |
| Protection | 4,300 | 4,393 | 4,800 |
| Total | 110,377 | 109,534 | 111,800 |

The shared React-heavy JS chunk remains about 72.5 kB gzip. Use the Lucide data package at the existing version, retain deferred views and remeasure the manifest when adding shared imports. Base headroom increased from 96 to 1,030 bytes. Keep all guards. Reuse the installed store, Cargo target and one production web build, exact-tree validation and downloaded installer checks. Extended archive, idle and heap tests remain opt-in. No extra matrix leg or paid infrastructure.

## Verification and readiness

- **Passed locally** — lint, formatting, strict build, budgets, 19 Vitest, 28 browser checks plus distinct and soak variants, 72 regular Rust tests plus three opt-in diagnostics, Clippy, Linux debug build and three smoke runs. Cross-target ARM64 library/test Clippy passed on Linux and provides no platform execution evidence.
- **First PR revision** — [Windows](https://github.com/SoloDevAbu/workspace-manager/actions/runs/52318005152/job/161805803343) passed automation consent, the recovered fixture and downloaded NSIS install. First window 7,415 ms after a 7 ms builder, SQLite 24 ms, reopens 453 and 602 ms. Warm switcher median 28.94 ms, max 42.50 ms including 1.82 ms host opening for that sample. Hidden host CPU 0.00% over 120 s, RSS 36.70 → 31.20 MiB, handles 376 → 370, children 386.03 → 344.55 MiB. Across twelve cycles, first and last four median restores took 4 ms. [macOS retry](https://github.com/SoloDevAbu/workspace-manager/actions/runs/52318005152/job/161967063379) acquired a runner but failed native validation with exit 101. Raw logs unavailable. Cross-checking the desktop binary reproduced the approval compile failure. After fixing it the full target Rust check and five focused Linux automation tests passed. Linux cross-check used DOCS_RS for the Objective-C helper and system SQLite metadata, with no linking or execution. Separate CI steps now identify compile, test and build failures without additional compilation.
- **Infrastructure blocked on main** — [Phase 11 merge run](https://github.com/SoloDevAbu/workspace-manager/actions/runs/52314861164) passed web and Windows. Job 161795295784 never acquired a macOS runner. The dependent validation marker skipped. See the [Phase 11.1 pull request](https://github.com/SoloDevAbu/workspace-manager/pull/15) for current native execution, installer results, retries and skips recorded after submission.
- **Unexecuted physical checks** — real login, global hotkeys under conflicts, multi-hour tray and backup activity, suspend through DST, locked session, live permission revocation, Spaces, dock hot-plug, Retina and mixed DPI, low-memory recovery and real disk faults. Never grant Accessibility or change login settings automatically in hosted CI.
- **Decision** — suitable for UI refinement once native regressions are cleared. Production remains gated on native and hardware evidence, near-limit memory and durability review, supported dependency maintenance and [distribution notices and source obligations](third-party.md). No production signing or release work here.

## Hosted follow-up on 754a258

- **Passed** — [Windows](https://github.com/SoloDevAbu/workspace-manager/actions/runs/52367988990/job/161977530482) including automation, recovery and downloaded NSIS. Fresh window 10.26 s, reopens 456–469 ms, SQLite 48 ms. Warm switcher median 28.78 ms, max 38.65 ms. Windows cold startup remains unresolved.
- **Passed** — [macOS 26 ARM64](https://github.com/SoloDevAbu/workspace-manager/actions/runs/52367988990/job/161989877274) desktop Clippy, Rust tests, native build, listener registration and cleanup, launch consent, backup and recovered fixture, placement, resource and edited-layout smoke. First window 1.55 s, SQLite 10.74 ms, React 75 ms. Switcher 498 ms cold, 42.25 ms warm median, max 70.84 ms with 0.51 ms host opening. Hidden 120 s host 0.02% CPU, 111.38 → 96.02 MiB, eight file descriptors stable. Child RSS unavailable. Twelve cycles measured early / late restore medians 5.5 / 6 ms. A second Mac also passed these stages with 42.91 ms warm median and 61.36 ms maximum. Earlier macOS outliers remain a physical-device check.
- **Medium, CI reliability** — the first DMG upload was initially unavailable by name. On [retry](https://github.com/SoloDevAbu/workspace-manager/actions/runs/52367988990/job/161994148187) the byte check rejected a different image. Two same-name artifacts existed with different digests. Use attempt-specific names and the exact upload ID, with one bounded transport retry. An exhausted retry, byte mismatch, failed image verification or architecture mismatch blocks validation. See [PR 15](https://github.com/SoloDevAbu/workspace-manager/pull/15) for the final installer result.
