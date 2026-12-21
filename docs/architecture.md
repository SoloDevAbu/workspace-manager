# Architecture

React renders a single native window. App loads the initial snapshot and applies its theme before mounting the dashboard. Shell owns navigation and committed data. WorkspaceDialog keeps unsaved edits local. The memoized WorkspaceCard displays the record and exposes its actions. The search selector works on the full snapshot. The UI initially renders 48 results and offers more in batches. CSS follows the OS in System mode. System fonts, SVG icons and assets are local.

## Storage and IPC

The frontend routes all native calls through src/native.ts. The health command initializes SQLite and returns the platform, smoke flag, records and preferences in one request. change_workspace accepts only the tagged create, edit, duplicate, favorite and delete operations. Each transaction returns its affected row or a successful deletion. save_preferences writes theme, view and sort together, preserving unrelated keys. The UI commits changes after success. The desktop keeps one connection behind a mutex accessed only from blocking worker tasks. Another running instance's changes require a reload. Browser preview is explicitly labeled and uses separate origin-local storage.

Migration 002 adds workspaces keyed by UUID v4, with UTC epoch milliseconds for creation and modification. Names are trimmed, limited to 80 Unicode scalar values and unique by lowercase key. Descriptions are trimmed and limited to 500 characters. Rust rejects invalid icon/color choices and control characters other than description line breaks. Copies preserve metadata including favorite status, receive fresh identities and use numbered copy suffixes truncated to fit. Future snapshot and layout tables can reference workspace IDs.

The main-window commands take no user paths, SQL or shell arguments. The app-local database is unencrypted. Do not store secrets here. Capabilities grant no plugin permissions. The CSP restricts scripts and styles to local resources and permits Tauri IPC. Smoke mode requires a debug executable, --smoke and an isolated directory supplied by the test harness.

## Extension points

- Extend the Rust workspace domain with snapshots and restore plans only in their respective phases. Keep persistence behind database functions. Append SQL to the ordered migration list. SQLite user_version advances within the same immediate transaction. Never rewrite a shipped migration.
- platform.rs selects Windows or macOS at compile time. Add separate window enumeration and placement, monitor topology and application launch interfaces as each gains a consumer. Keep native handles inside their adapters. Convert coordinates and per-monitor scale at the boundary.
- Keep shortcut registration and background service lifetimes in the native application. Future scheduling and recovery should invoke the same workspace operations with explicit cancellation and partial-failure reporting.
- Keep IPC contracts adjacent to src/native.ts and share domain types and utilities when multiple consumers need them. Avoid mirroring native mutable state in a second global store.
