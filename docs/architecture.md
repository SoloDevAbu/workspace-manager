# Architecture

React renders a single native window. App owns the selected page and startup status. Dashboard and Preferences are presentation boundaries. A CSS token palette follows the OS unless overridden for this session. System fonts, local SVG icons and bundled assets require no web service.

The UI calls health once through src/native.ts. Browser mode explicitly identifies itself. In Tauri the command checks the main window, resolves the OS app-local data directory and moves blocking SQLite work off the UI thread. Only a platform label and debug smoke flag cross back. Failure leaves navigation available. The database lives in local.sqlite under the app identifier. It contains no secrets and is not encrypted. Use OS-backed secret storage if credentials become necessary.

No frontend command accepts user paths, SQL or shell arguments. The local main window receives no plugin permissions. The CSP restricts scripts and styles to local resources and permits Tauri IPC. Smoke completion can terminate only a debug launch with --smoke.

## Extension points

- Introduce a Rust workspace domain for identities, capture snapshots and restore plans when Phase 1 needs them. Keep persistence behind database functions. Append SQL to the ordered migration list. SQLite user_version advances within the same immediate transaction. Never rewrite a shipped migration.
- platform.rs selects Windows or macOS at compile time. Add separate window enumeration and placement, monitor topology and application launch interfaces as each gains a consumer. Keep native handles inside their adapters. Convert coordinates and per-monitor scale at the boundary.
- Keep shortcut registration and background service lifetimes in the native application. Future scheduling and recovery should invoke the same workspace operations with explicit cancellation and partial-failure reporting.
- Keep IPC contracts adjacent to src/native.ts and share domain types and utilities when multiple consumers need them. Avoid mirroring native mutable state in a second global store.
