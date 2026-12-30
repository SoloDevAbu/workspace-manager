# Development

Use Node 24 and pnpm 11.25.0 (`npm install -g pnpm@11.25.0`), stable Rust via rustup with rustfmt and Clippy, and Git. Follow [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/). Windows x64 needs the MSVC C++ build tools, Windows SDK and WebView2. Apple Silicon needs Xcode command line tools and native ARM64 Rust. For candidate validation use Python 3.11+ and the [target WebView and OS versions](release-candidate.md). Confirm the host with `rustc -vV`.

Run from the checkout root.

```sh
pnpm install --frozen-lockfile
cargo fetch --locked --manifest-path src-tauri/Cargo.toml
pnpm tauri dev
```

The dev command starts Vite on 127.0.0.1 port 1420. Stop any independent Vite instance first. For frontend work alone run `pnpm dev`. SQLite opens on first native health check. No tokens, external services or .env files are needed. Toolchain and dependency downloads require network access during setup.

## Codex Cloud

From /workspace/workspace-manager on the Debian 13 x64 image with Node, pnpm, Chromium, Python with psutil 7.2.2 and build tools, run `bash scripts/cloud-setup.sh` on initial setup or dependency changes. It uses apt's signed package indexes and locally extracted development libraries without modifying system packages. Use a single setup process. Run `source scripts/linux-env.sh` in each Rust shell. The snapshot retains caches. No process needs to stay running.

For a Linux embedded WebView smoke check after a current `pnpm build`, run

```sh
pnpm tauri build --debug --no-bundle --config scripts/prebuilt.json --ci -- --locked
bash scripts/cloud-smoke.sh
```

The helper uses Xvfb, D-Bus and a read-only Bubblewrap overlay for Debian WebKit helpers. It requires user namespace support and permission to create a private mount namespace outside the restricted command sandbox. Expect WORKSPACE_SMOKE_OK. Linux is a development check only. Use the native CI jobs for both supported platforms.

## Phase 1 storage

Native startup applies migrations through 006 to local.sqlite in the app-local data directory for com.solodevabu.workspacemanager. Close the app before backing up this file. Keep a pre-upgrade copy if you need to run an older build. Downgrades are rejected.

Browser preview data is stored under workspace-preview-v1 in localStorage for the current origin. Clearing that key affects preview records only. Use the checked-in smoke scripts for native testing. They provide an isolated WM_SMOKE_DIR for debug --smoke launches. Normal runs need no environment variables.
