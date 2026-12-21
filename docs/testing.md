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

PRs to main and main pushes trigger validation except documentation-only changes. Manual dispatch forces a run. New commits cancel superseded PR jobs. One Ubuntu job validates the frontend and shares dist. Standard Windows and macOS runners cache Rust dependencies and use only the pinned Tauri CLI for bundling. They reuse the debug build for smoke and packaging. Web and debug artifacts expire after one day.

After both targets pass, a seven-day PR marker records the tested Git tree. Main runs skip heavy work only on a matching marker from a successful PR workflow. Missing evidence, API failures and changed trees trigger validation. A lightweight push job is necessary to check this. No signing, deployment or release workflow runs. Keep future production publishing separate.

## Phase 1 regression checks

- Run `pnpm test` for selection, validation, large datasets, startup and rejected preference writes. Run `pnpm exec playwright test e2e/workspaces.spec.ts` with a current build for offline CRUD, confirmation, right-click actions, keyboard navigation, preferences on reload and bounded rendering. The browser suite uses disposable preview storage and disconnects after the page loads.
- From src-tauri run `cargo test --locked --no-default-features --test workspaces` for upgrade, rollback, validation, persistence, independent copies and scale. The storage test also checks refusal to downgrade.
- The native harness supplies a fresh temporary directory. The first debug WebView creates, duplicates, deletes, edits, favorites and saves preferences through real IPC. Python checks the SQLite row independently. A second process verifies the restored workspace and preferences through startup IPC and checks Settings navigation. The harness compares identities across launches. The installed Windows app uses a separate temporary database.
- Screenshots under docs/screenshots show records created through the browser testing UI. No records are seeded in the application.

## Phase 2 detection

Run `cargo test --locked --no-default-features --manifest-path src-tauri/Cargo.toml --test detection` for grouping, missing identities, self-exclusion, disappearing owners, duplicate tokens, filtering, coordinate conversion and repeated scans. Use `pnpm exec vitest run src/detection.test.tsx` for concurrency, stale responses, partial results, permission errors and filtering. After a production build, `pnpm exec playwright test e2e/detection.spec.ts` tests browser unavailability plus isolated synthetic IPC, keyboard expansion, layouts, state filters and refresh. Only synthetic Playwright contexts generate documentation images when DETECTION_SCREENSHOT=1. Never photograph real desktops or log detection payloads.

On Windows and macOS the existing smoke script now starts a controlled external GUI fixture during the untimed restart. The first timed launch and idle sample remain independent. Windows uses PowerShell STA and WinForms with two visible forms including an untitled form and a hidden decoy. macOS uses swiftc and a temporary regular AppKit application. The test harness terminates only its fixture. The debug WebView invokes the real command. Rust checks the fixture PID, application identity, absence of self, exactly two windows, usable geometry and display association. Windows also checks captions, states and DPI. The smoke command rejects permission prompts. Only fixed test markers and capability mode are reported. A missing graphical session or failed fixture fails the check. Linux has no native detector and skips this fixture while retaining the existing smoke checks.

### Real-device checklist

1. On Windows x64 compare two instances, untitled, minimized, maximized, elevated, hidden and cloaked windows. Close an app while refreshing. Check that helper processes stay excluded and an inaccessible process does not suppress other groups.
2. On an Apple Silicon Mac start without Accessibility, explicitly authorize, refresh, revoke and refresh. Compare limited and AX results for regular apps, minimized and fullscreen windows, protected apps, Spaces and an unresponsive app. No Screen Recording prompt should occur.
3. On both targets arrange mixed-scale screens to the left and above primary. Inspect work areas, spanning windows, negative coordinates, scaling and unplug/replug after refresh. Check keyboard navigation, theme changes and a narrow window.
4. Leave Running Apps and verify no background enumeration. Reopen offline and verify that no real metadata was added to workspace storage, logs or test artifacts. Hosted limited-mode tests do not certify authorized AX behavior, physical M1 hardware or mixed-DPI layouts.
