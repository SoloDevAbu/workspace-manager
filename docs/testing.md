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
