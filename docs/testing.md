# Validation

Run focused checks from the repository root, reusing a current dist directory for browser and embedded builds.

| Area | Commands | Evidence |
| --- | --- | --- |
| React | `pnpm test` | Readiness, error redaction and navigation in jsdom |
| Quality | `pnpm lint`, `pnpm format`, `pnpm exec tsc` | ESLint, Prettier and strict types |
| Web build | `pnpm build`, `pnpm budget` | TypeScript, Vite and compressed size |
| Browser | `pnpm exec playwright install chromium` once, then `pnpm e2e` | Chromium interaction at 400 and 1040 px, theme and overflow. In Cloud use `CHROMIUM_PATH=/usr/bin/chromium pnpm e2e` instead of downloading Chromium |
| SQLite only | `cargo test --locked --no-default-features --manifest-path src-tauri/Cargo.toml` | Migration, reopen, data retention and downgrade protection without WebKit |
| Rust | From src-tauri run `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked` | Native compilation, lint, unit and integration tests |

## Native and installer checks

With a current frontend build, run `cargo build --locked --manifest-path src-tauri/Cargo.toml --features tauri/custom-protocol` to embed it. Install psutil 7.2.2 in a Python environment and run `python scripts/smoke.py`. The debug-only smoke path requires successful native IPC, SQLite startup and a DOM click inside the actual WebView that displays Settings. A missing marker, crash, timeout or exceeded budget fails the check. This doesn't simulate physical input or test OS accessibility. For cloud setup see [development](development.md).

Run `pnpm tauri bundle --debug --bundles nsis --ci` on Windows or substitute dmg on macOS. CI compares the downloaded artifact byte for byte with its input, then silently installs NSIS and compares the executable byte for byte after applying only Tauri’s expected UNK to NSS bundle marker substitution and launches the installed WebView, or verifies and mounts the DMG and checks ARM64. A hosted Mac does not establish physical M1 behavior. Check hardware, OS prompts and signing before distribution.

## CI policy

PRs to main and main pushes trigger validation except ordinary documentation-only changes. Packaged notices and the dependency inventory trigger validation. Manual dispatch forces a run. New commits cancel superseded PR jobs. One Ubuntu job validates the frontend and shares dist. Standard Windows and macOS runners cache Rust dependencies and use only the pinned Tauri CLI for bundling. They reuse the debug build for smoke and packaging. Web and debug artifacts expire after one day.

After both targets pass, a seven-day PR marker records the tested Git tree. Main runs skip heavy work only on a matching marker from a successful PR workflow. Missing evidence, API failures and changed trees trigger validation. A lightweight push job is necessary to check this. No signing, deployment or release workflow runs. Keep future production publishing separate.

## Phase 1 regression checks

- Run `pnpm test` for selection, validation, large datasets, startup and rejected preference writes. Run `pnpm exec playwright test e2e/workspaces.spec.ts` with a current build for offline CRUD, confirmation, right-click actions, keyboard navigation, preferences on reload and bounded rendering. The browser suite uses disposable preview storage and disconnects after the page loads.
- From src-tauri run `cargo test --locked --no-default-features --test workspaces` for upgrade, rollback, validation, persistence, independent copies and scale. The storage test also checks refusal to downgrade.
- The native harness supplies a fresh temporary directory. The first debug WebView creates, duplicates, deletes, edits, favorites and saves preferences through real IPC. Python checks the SQLite row independently. A second process verifies the restored workspace and preferences through startup IPC and checks Settings navigation. The harness compares identities across launches. The installed Windows app uses a separate temporary database.
- Screenshots under docs/screenshots show records created through the browser testing UI. No records are seeded in the application.

## Phase 2 detection

Run `cargo test --locked --no-default-features --manifest-path src-tauri/Cargo.toml --test detection` for grouping, missing identities, self-exclusion, disappearing owners, duplicate tokens, filtering, coordinate conversion and repeated scans. Use `pnpm exec vitest run src/detection.test.tsx` for concurrency, stale responses, partial results, permission errors and filtering. After a production build, `pnpm exec playwright test e2e/detection.spec.ts` tests browser unavailability plus isolated synthetic IPC, keyboard expansion, layouts, state filters and refresh. Only synthetic Playwright contexts generate documentation images when DETECTION_SCREENSHOT=1. Never photograph real desktops or log detection payloads.

On Windows and macOS the existing smoke script now starts a controlled external GUI fixture during the untimed restart. The first timed launch and idle sample remain independent. Windows uses a standalone C# WinForms executable built with the system Framework64 compiler with two visible forms including an untitled form and a hidden decoy. macOS uses swiftc and a temporary regular AppKit application. The controlled fixture exits itself on request. The debug WebView invokes the real command. Rust checks the fixture PID, application identity, absence of self, exactly two windows, usable geometry and display association. Windows also checks captions, states and DPI. The smoke command rejects permission prompts. Only fixed test markers and capability mode are reported. A missing graphical session or failed fixture fails the check. Linux has no native detector and skips this fixture while retaining the existing smoke checks.

### Real-device checklist

1. On Windows x64 compare two instances, untitled, minimized, maximized, elevated, hidden and cloaked windows. Close an app while refreshing. Check that helper processes stay excluded and an inaccessible process does not suppress other groups.
2. On an Apple Silicon Mac start without Accessibility, explicitly authorize, refresh, revoke and refresh. Compare limited and AX results for regular apps, minimized and fullscreen windows, protected apps, Spaces and an unresponsive app. No Screen Recording prompt should occur.
3. On both targets arrange mixed-scale screens to the left and above primary. Inspect work areas, spanning windows, negative coordinates, scaling and unplug/replug after refresh. Check keyboard navigation, theme changes and a narrow window.
4. Leave Running Apps and verify no background enumeration. Reopen offline and verify that no real metadata was added to workspace storage, logs or test artifacts. Hosted limited-mode tests do not certify authorized AX behavior, physical M1 hardware or mixed-DPI layouts.

## Capture regression coverage

Run `cargo test --locked --no-default-features --manifest-path src-tauri/Cargo.toml --lib capture` for the version 2 upgrade, new and existing workspace saves, selection validation, replay, expiry, privacy projection, instance links, mixed scales, limited access and rollback. The file-backed test closes SQLite, reopens it, then forces a payload failure with a trigger after the old arrangement has been removed inside the transaction. It also verifies stale replacement, independent duplication, explicit removal and cascade cleanup.

After building, run `pnpm e2e -g capture` for synthetic browser interactions. These exercise filtering, tri-state selection, review, Escape, confirmation, summary, saved details, removal and retry on a narrow dark layout. Set CAPTURE_SCREENSHOT=1 only with the synthetic Playwright fixture to regenerate documentation images.

The existing Windows and macOS smoke test checks the real two-window fixture and self-exclusion during a capture scan on an untimed restart. Debug smoke mode restricts selection to that fixture PID and referenced display geometry. It saves one window through IPC into the temporary test database, checks summary counts from Python, terminates the fixture, and starts another process to load its geometry, duplicate and clear the copy, delete it and reread the original. No permission prompts or real window titles enter storage. Linux exercises native startup and workspace persistence only.

On physical targets disconnect networking and open multiple disposable applications, including two instances with identical names. Place windows across different scales. Minimize one and capture a subset into a named workspace. After restart compare details to the preview, including missing properties. Check cancellation, confirmed replacement, duplicate independence and deletion. Repeat while disconnecting a display or closing an app after preview. The saved result must match the preview. On macOS revoke Accessibility before saving an authorized preview and verify a fresh limited scan is needed. Avoid publishing personal data in diagnostics.

## Restoration

Run `cargo test --locked --no-default-features --manifest-path src-tauri/Cargo.toml --lib restore` for matching, identity and schema validation, instance conflicts, geometry, ambiguity, missing windows, authorization failures, timeout, consent and cancellation. After a production build run `pnpm e2e e2e/restore.spec.ts` for synthetic UI coverage. RESTORE_SCREENSHOT=1 regenerates images only from the browser fixture. This cannot certify native placement.

The existing desktop smoke job compiles a GUI executable with a unique temporary location, preserving the two-window detection checks and isolated database. It captures one window and restarts Workspace Manager. The fixture removes its other visible window, changes position and size and confirms both changes independently. A real restore and repeat must each verify one placement. The fixture compares its own WinForms Bounds or AppKit frame to its starting rectangle and exits. Another Workspace Manager process must request approval, launch the exact same test executable or bundle and restore the changed window again. Startup markers must show precisely two fixture processes across both runs. The operating system may deny this test. Missing Accessibility explicitly skips placement while retaining limited-mode detection and storage coverage. The installed Windows smoke uses a separate empty database.

On physical machines test offline with disposable instances, protected apps, duplicate geometry, minimized and maximized windows, mixed scales, monitor removal before restore and permission changes. Check that unsaved documents and unrelated windows remain untouched. Cancel during startup and retry. A queued OS request may finish. Check no duplicate starts and no changes to the original snapshot. Record only nonsensitive metrics.

## Phase 4.1 audit checks

Use the existing suite. Run `cargo test --locked --no-default-features --manifest-path src-tauri/Cargo.toml --lib compare_planners -- --nocapture --test-threads=1` for a same-process comparison. The run-ID race test is in the desktop binary and requires the desktop test command above. Run `pnpm e2e -g 'large library'` against production assets to measure navigation to the first 48 cards and input to the filtered DOM. These events precede presentation to the display.

The untimed fixture restart performs 12 isolated scans, transactional captures and idempotent restores before the existing independent movement, relaunch and duplicate prevention checks. Limited Accessibility still exercises storage and explicitly skips placement. Linux has no native desktop adapter. scripts/resources.py samples at restore boundaries only. It reports the first and last four medians, summed descendant RSS when readable, host CPU time divided by elapsed wall time, and host handle counts on Windows or file descriptors elsewhere. CPU sampling is coarse for short intervals. A missing descendant measurement is unavailable, never zero. No desktop identities are recorded.

The setup marker follows Tauri configured window creation. Health entry includes that setup, WebView document load and initial JS. SQLite open/migration and dashboard query are separately timed in Rust. React time spans the health response to the dashboard effect. These are overlapping milestones on different clocks, not additive phases. Fresh means a new database, reopen a second process using that database. OS caches are not flushed.

## Adaptive restoration

Run `cargo test --locked --no-default-features --lib capture:: -- --nocapture --test-threads=1` in src-tauri. Tests include 1/2/3/4/8 screens, 3,216 size and origin combinations, legacy JSON, mixed scale, portrait rotation, ambiguity, preview redaction, stale and out-of-range overrides, unplug rejection, repeated plans and SQLite reopening. The controlled native smoke passes the preview routes on its first authorized restore after restart. Subsequent calls exercise automatic routing. Limited macOS access cannot prove AX placement. The restore interaction spec checks manual IPC arguments, retry and cancellation using synthetic data. Set MONITOR_SCREENSHOT=1 to regenerate its screenshot.

On Windows x64 and Apple Silicon use only disposable fixture windows. Capture across three screens with different scale factors, one above or left of primary. Save independent OS geometry readings. Undock to one display, change taskbar or Dock and primary, and restore twice. Verify accessibility and no cumulative drift. Rotate a panel, switch ports, test duplicate models with manual destinations and disconnect during a slow restore. Check retry guidance. Reconnect the original arrangement, restart and restore without recapture. Compare with original readings and check the saved layout is unchanged. Include actual app minimum sizes and maximized windows. Hosted single-screen jobs cannot certify these hardware transitions.

## Resource configuration

Run `cargo test --locked --no-default-features --test resources -- --nocapture --test-threads=1` from src-tauri for migration, lifecycle, validation, relocation, cancellation, ordering and scale. The capture suite checks independence through replacement, duplication and clearing. The desktop binary tests consume approval tokens. Run `pnpm e2e resources.spec.ts` against the built UI. Set RESOURCE_SCREENSHOT=1 to regenerate both synthetic screenshots.

After the existing movement and relaunch checks the native smoke adds two identical application records pointing exclusively at the isolated test binary. It requires review, dispatches once, verifies captured geometry independently and repeats placement. Without Accessibility the Mac placement portion remains skipped. The smoke process rejects every resource except that fixture application.

On disposable Windows and Apple Silicon desktops choose a system-wide editor, a trusted test project, a terminal folder, an example.org URL, a text document and a folder. Capture two windows. Restart, review, cancel, retry, verify order and the terminal directory, and compare the actual layout. Move the document, check the warning, relocate it, then verify the original and duplicate separately. Test disabled resources, a missing editor, a revoked Accessibility grant and cancellation during delay. Hosted smoke avoids opening personal editors, browsers, terminal profiles or default handlers.

## Phase 7 desktop access

Run `pnpm e2e access.spec.ts` with the current production assets. Set QUICK_SCREENSHOT=1 to refresh the two browser fixture images. The tests use synthetic Tauri channels for keyboard and mouse selection, reopening, search, settings, conflicting assignments and repeat requests during approval. Rust tests exercise key release, validation, storage reopen, orphan pruning, tray entries and display placement.

The existing Windows and macOS smoke command also runs an isolated debug process with WM_ACCESS_PROBE, its own singleton ID and a copy of the synthetic smoke database. Startup must register the saved Ctrl+Alt+Shift+9 switcher and Ctrl+Alt+Shift+8 restore bindings. The probe closes to tray, tests another process bringing it forward, toggles back to hidden, injects a registered press and release at the Rust dispatch boundary for 21 opens, waits for a WebView animation frame on each, dismisses, invokes direct restore from hidden and verifies that the main window shows the resource review dialog. The website fixture is never approved. The probe then verifies unregister and exit. It emits aggregate timings and process samples. No real user input or external app launch is needed for this probe. The normal native capture, approval and placement fixtures run separately.

On disposable hardware for both targets, record a direct binding, restart and hold each chord in another app. Verify one activation, focus and Escape, blur dismissal, tray menu clicks, deletion, duplicate launch, reserved combinations, keyboard layout and mixed-density pointer displays. With the main window hidden, restore a resource fixture, decline then approve and cancel during delay. Confirm recency only changes on success. Check Quit releases every chord and the tray icon. For a prolonged soak, compare idle host and WebView CPU, memory and handles after warmup and after an hour of hidden operation with periodic opens. Hosted probes cannot establish physical key delivery, OS focus policy, full-screen Spaces behavior, battery use or long-term stability.

Set `WM_TRAY_SOAK_SECONDS=3600` for an hour of hidden idle sampling during this test on either target. Values are capped at one hour. CI samples for 120 seconds on changes to the access, activation, switcher or sampler modules. The interval starts after repeated opens and ends before checking the direct restore shortcut. The same host CPU and RSS thresholds apply while hidden. This interval is exclusive to debug smoke. All builds retain the regular short probe and independent startup and idle checks.

## Phase 8 layout editor

Run `pnpm exec vitest run src/editor` for projection, mixed scales, snapping, eight handles, grouped moves, preset constraints and unsupported states. With current production assets, use `CHROMIUM_PATH=/usr/bin/chromium pnpm e2e editor.spec.ts` on the cloud machine. Set EDITOR_SCREENSHOT=1 for synthetic light and dark images. Browser tests use a simulated IPC boundary. They cover pointer and keyboard interaction, confirmation, preview, cancellation, precision fields, failed save recovery, save as new and four workload sizes.

Run `cargo test --locked --lib edit_preserves` from src-tauri. The SQLite test reopens storage, validates private identities through the restore decoder, checks resource copying, rejected fields and placements, stale snapshots, and forces a failed insert after deletion to verify rollback.

The existing controlled Windows and Mac smoke saves a 32-unit horizontal shift and 24-unit width increase through editor IPC after verifying resource restoration. The running test window must still have its original geometry immediately after save. A new app process opens the edited snapshot, approves only the isolated fixture, restores twice and exits. Independent WinForms and AppKit checks compare against the edited frame and count launches. On a Mac without Accessibility the placement portion remains skipped. Native tests cover persistence and actual placement, while browser interaction tests cover the gestures.

On physical hardware check pointer capture across window edges, Retina and mixed-DPI desktops, system theme changes, close and quit with a dirty draft, dock and menu bar changes, oversized app minimums and a monitor unplug between save and restore. Verify an explicit Restore after restart for both the original and a named copy. Hosted tests do not measure display compositor latency or guarantee that every third-party app accepts placements.

## Phase 8.1 diagnostics

Use a current production build once. For local Linux runs export CHROMIUM_PATH=/usr/bin/chromium. Run these sequentially with no other builds or previews running.

```sh
pnpm e2e editor.spec.ts -g benchmark --workers=1 --repeat-each=3
EDITOR_DISTINCT=1 pnpm e2e editor.spec.ts -g 'benchmark 500'
EDITOR_SOAK=30 pnpm e2e editor.spec.ts -g 'repeated editor|bounded undo' --workers=1
pnpm e2e access.spec.ts -g 'Quick search'
```

The distinct variant offsets each fixture rectangle to expose overdraw. The soak runs 10–100 open, preset, keyboard, undo, fit and discard cycles. CDP collects garbage after two frames before sampling at cycle 5 and at the end. Compare DOM nodes and listeners alongside JS heap. The history case checks 300 movements, the 100-step limit, redo invalidation and reset. These extended cases stay outside normal PR runs. The existing Validate workflow has an optional soak input for 50 cycles and a ten-minute native hidden tray sample. The usual 21 switcher opens, 12 authorized capture/restore cycles, platform installers and path-triggered two-minute tray sample remain in place.

Run `cargo test --locked --lib capture::` under src-tauri for stale consent, revocation, cancelled launch waits, resource/placement ownership, edited geometry after reopening, changed work areas and original-screen recovery. The platform fixtures remain isolated from personal data.

## Switching

Run the Rust `switching` tests and `pnpm e2e switching.spec` against current assets. The fake desktop covers exclusive membership, multiple windows, shared protection, overrides, exclusions, partial work, interrupted undo, changed identities, permissions and displays. Browser fixtures exercise the session UI, modal guard, previous activation, undo and palette routing. Set `SWITCH_SCREENSHOT=1` for synthetic screenshots.

The existing native move probe now checks the captured fixture through policy minimization and reversal, undoes the original move by IPC, reapplies the layout and checks repeat placement. Only the isolated move probe sets `WM_SWITCH_TEST`. Debug code requires the fixture path and verifies ownership, with no unrelated-window discovery. Native readback checks state, the fixture independently checks the final rectangle and instance count. macOS limited mode skips mutation. Never authorize a shared runner interactively.

On physical Windows and Apple Silicon, use disposable app instances. Switch A → B → A with two windows from one app and a second exclusive app. Test each policy, protected dialogs, exclusions, deliberate post-switch edits, a replaced process, mixed-DPI docking, interrupted approval, Accessibility revocation, physical shortcut delivery while hidden, and tray commands with an unsaved editor draft. Verify no unrelated mutations, no document closes and no undo after restart.

On an authorized Mac, the fixture also requires AppKit miniaturize and deminiaturize notifications. The hosted fixture showed a successful miniaturization despite a failed Accessibility acknowledgement. The adapter now submits one action to the verified standard minimize button (or a settable minimized attribute), then checks the resulting state with bounded reads. It never repeats the action to compensate for a lost reply. Ownership, permission and cancellation checks remain in the readback path.

## Phase 10 verification

- Run `cargo test --locked --features tauri/custom-protocol schedule::` and `cargo test --locked --features tauri/custom-protocol --bin workspace-manager automation::` from src-tauri. Tests use explicit New York and Los Angeles civil times (test-only chrono-tz), synthetic inventories and isolated SQLite files. Cover version 4 upgrade, pause, day claims, restart, deletion, locked sessions, simultaneous startup/login, stale tickets, wake, burst stabilization and channel shutdown.
- With the current production assets run `pnpm e2e automation.spec`. The mocked browser checks weekday Development, evening Personal, Desk on connection, pause, testing, automatic review, conflicting dialogs and deletion. Set AUTOMATION_SCREENSHOT=1 to regenerate the synthetic screenshots.
- The existing Windows and Mac access smoke installs and removes actual listeners and submits a synthetic startup request against the isolated review-only URL fixture when the native session is available. It must return an approval without launching. The test never writes login settings. Check CI notices for skipped non-interactive sessions.
- On dedicated Windows x64 and Apple Silicon devices, enable login voluntarily, sign out/in, check one activation and remove registration. Check OS startup permissions. Exercise sleep past a minute with and without catch-up, lock and fast user switch, change time zones, dock and undock including rapid hot-plug, and reconnect a saved display arrangement. Verify no replay, consent from a hidden main window, dirty editor protection, tray pause, cancellation and undo. Measure native idle with enabled rules and compare with disabled operation. Hosted simulations cannot certify these hardware and session transitions.

## Phase 11 verification

- In src-tauri run `cargo test --locked --features tauri/custom-protocol protection`, `cargo test --locked --features tauri/custom-protocol --test storage` and the Phase 10 automation tests. A child process exits inside an uncommitted deletion. The parent opens the database, confirms the last committed image survived, rejects duplicate selections and recovers one window. Other tests cover version 5 upgrade, previous-version rollback, retention boundaries, corrupt and recomputed malicious input, stale conflicts, clean imports, disabled rules, cross-platform relocation requirements and file publication.
- With current dist run `pnpm e2e protection.spec`. Set PROTECTION_SCREENSHOT=1 to update synthetic screenshots. The mocked browser tests verify recovery confirmation, competing offers, normal launch review, search, stale history and per-entry decisions.
- The existing Windows x64 and macOS ARM64 native smoke requires RECOVERY_FIXTURE_OK after filtering the scan to the two-window test process. It exports the selected placement, imports into a clean isolated database, creates a point, simulates a dirty restart, recovers a selected window and validates it through the restoration reader. The existing real movement tests remain separate. The same job requires Phase 10 listener setup and teardown, plus review-only startup on interactive sessions. Non-interactive review skips must be reported. No shared runner sets login preferences.
- On a dedicated device with synthetic work only, opt in to checkpoints, confirm two intervals on an unchanged desktop, move a fixture, wait for commit, interrupt the app, then relaunch with login/startup rules. Check no duplicate or unattended activation. Dismiss, reopen and select a single window. Decline launch, retry, then approve only the fixture and verify placement. Repeat after reboot and permission changes. Check native pickers, read-only and full volumes, removable media and imports on the other OS. Delete the synthetic files and turn off recovery afterwards.

## Phase 11.1 audit

Use a current production dist for browser diagnostics. Run the Phase 8.1 commands with three single-worker repeats for both original and distinct workloads, then EDITOR_SOAK=50. From src-tauri run the normal suite with `cargo test --locked --features tauri/custom-protocol -- --nocapture --test-threads=1` for aggregate stage counters. For isolated Linux diagnostics, run these separately on an idle host.

```sh
cargo test --locked --features tauri/custom-protocol --bin workspace-manager _idle -- --ignored --nocapture --test-threads=1
cargo test --locked --no-default-features --lib large_archive -- --ignored --nocapture
```

For peak RSS measure the compiled test process separately from Cargo. The near-limit test allocates hundreds of MiB and stays out of normal CI. History, rollback, destination loss, SQLite page exhaustion, injected short publication, manifest failure, symlink and replacement checks, retention floors, scheduler cutoff and repeated checkpoint tests remain in the ordinary suite. No real volume is filled.

The native probe now creates a new directory under the temporary test root, exports and reads a real file, imports into a clean SQLite file, closes and reopens it with a pending checkpoint and selects a single fixture placement. The movement, minimization and undo process runs from this recovered database. Independent geometry and start counters remain mandatory where placement is supported. Original resource and edited-layout relaunch stages still use the original isolated database. Keep the Phase 10 observer and review-only startup probe, including explicit noninteractive skips. Never enable OS login or enumerate personal desktops for these tests.

Both matrix legs use standard runners. macos-26 is a standard Apple Silicon label. Check Rust host output, Accessibility mode, listener and consent markers, recovered fixture, downloaded DMG verification and ARM64 inspection separately. A runner-acquisition cancellation gives no execution evidence. Retry just that job. Keep exact-tree validation dependent on both platforms.

Installer names include the run attempt. Always fetch the exact artifact ID output by the current upload. GitHub can expose an earlier artifact during a rerun. Allow one download retry after five seconds on transport failure. Every attempt must pass byte comparison against the local build and the platform-specific checks before earning the reuse marker.

## Phase 12 interface checks

Run `pnpm e2e experience.spec.ts welcome.spec.ts workspaces.spec.ts` against production assets. The browser checks exercise guide dismissal across reloads, reopening in Settings, editable starters, explicit permission requests, form error focus, keyboard menus, Recent, search and both themes. The library fixture checks visible SVG geometry, batches, cache reuse, no full snapshot fetch, title clipping and card bounds from 400 to 1920 CSS pixels. Rust tests cover projection, clipping, density limits, invalid and stale IDs, privacy and idempotent completion.

To refresh the [visual review](phase-12.md), use a built dist and synthetic fixtures only. The following optional run also exercises the secondary interfaces.

```sh
LIBRARY_SHOTS=after WELCOME_SCREENSHOT=1 QUICK_SCREENSHOT=1 \
EDITOR_SCREENSHOT=1 RESTORE_SCREENSHOT=1 MONITOR_SCREENSHOT=1 \
PROTECTION_SCREENSHOT=1 RESOURCE_SCREENSHOT=1 AUTOMATION_SCREENSHOT=1 SWITCH_SCREENSHOT=1 \
DETECTION_SCREENSHOT=1 CAPTURE_SCREENSHOT=1 pnpm e2e --grep-invert 'Editor benchmark'
```

Inspect the light and dark grid, compact list, narrow navigation, focus rings, guide, selection counts and approval wording. Keep the before images pinned to Phase 11.1. Browser fixtures simulate native commands. Check high contrast, screen readers, actual platform fonts, tray focus, permission prompts and fractional scaling on target hardware separately.

## Unpublished candidate checks

See the [candidate checklist](release-candidate.md). Run `python3 scripts/candidate.py` offline for configuration, policy, versions, reviewed lockfiles and notice coverage. Notice and inventory changes now trigger validation even under docs. Normal PRs still use the existing shared frontend build, native matrix, verified debug installers and exact-tree reuse.

For a disposable hosted run, select the Validate workflow and enable **candidate** on the reviewed branch. This additionally builds optimized installers from the existing web output and verifies them on each target before the debug smoke uses the profile. The candidate step collects failures independently so the existing debug checks can continue. Failure still fails the job. Expect some cache warming during this optional run. Use ordinary validation for comparable cold starts. The optimized package stays on the ephemeral machine. Existing debug artifacts retain the one-day policy.

For Linux development only, with a current dist and the cloud toolchain, run the following from the checkout root.

```sh
source scripts/linux-env.sh
pnpm tauri build --config scripts/prebuilt.json --no-bundle --ci -- --locked --offline
bash scripts/cloud-smoke.sh --candidate
```

The optimized smoke uses a disposable profile. It checks notice copies, runs with the debug flag, waits for a fresh migrated database with no workspaces, verifies integrity and checks the app stays alive without creating a smoke fixture. This is an initialization check. The debug WebView test separately exercises interaction, restart and navigation.

## Phase 13.1 interface checks

Run the existing Playwright suite against a production build. For a focused pass, use `pnpm e2e --grep-invert 'Editor benchmark'` and sample the editor separately on an idle host. The two library tests check the grid at 400, 641, 768, 821, 1040 and 1920 CSS pixels with reduced motion. At 1040 the six fixture names must fit. At 400 the status must fit beside branding and both header actions must share a row.

Check keyboard entry, Escape and return focus in workspace details, capture, launch sequence and automation. Check that switching to the history confirmation focuses Cancel. Clear an empty search, toggle a card menu twice and recover from an empty quick search. Try the editor's layer selection at 400 × 520 and keep editing after opening the discard prompt. See the [review with synthetic screenshots](audit-13.1.md). Platform-native dialogs, keyboard registration, accessibility tools and compositor behavior need a separate target run.
