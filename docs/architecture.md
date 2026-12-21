# Architecture

React renders a single native window. App loads the initial snapshot and applies its theme before mounting the dashboard. Shell owns navigation and committed data. WorkspaceDialog keeps unsaved edits local. The memoized WorkspaceCard displays the record and exposes its actions. The search selector works on the full snapshot. The UI initially renders 48 results and offers more in batches. CSS follows the OS in System mode. System fonts, SVG icons and assets are local.

## Storage and IPC

The frontend routes all native calls through src/native.ts. The health command initializes SQLite and returns the platform, smoke flag, records and preferences in one request. change_workspace accepts only the tagged create, edit, duplicate, favorite and delete operations. Each transaction returns its affected row or a successful deletion. save_preferences writes theme, view and sort together, preserving unrelated keys. The UI commits changes after success. The desktop keeps one connection behind a mutex accessed only from blocking worker tasks. Another running instance's changes require a reload. Browser preview is explicitly labeled and uses separate origin-local storage.

Migration 002 adds workspaces keyed by UUID v4, with UTC epoch milliseconds for creation and modification. Names are trimmed, limited to 80 Unicode scalar values and unique by lowercase key. Descriptions are trimmed and limited to 500 characters. Rust rejects invalid icon/color choices and control characters other than description line breaks. Copies preserve metadata including favorite status, receive fresh identities and use numbered copy suffixes truncated to fit. Snapshot summaries reference workspace IDs.

The main-window commands take no user paths, SQL or shell arguments. The app-local database is unencrypted. Do not store secrets here. Capabilities grant no plugin permissions. The CSP restricts scripts and styles to local resources and permits Tauri IPC. Smoke mode requires a debug executable, --smoke and an isolated directory supplied by the test harness.

## Extension points

- Extend the Rust workspace domain with snapshots and restore plans only in their respective phases. Keep persistence behind database functions. Append SQL to the ordered migration list. SQLite user_version advances within the same immediate transaction. Never rewrite a shipped migration.
- platform.rs selects Windows or macOS at compile time. Add separate window enumeration and placement, monitor topology and application launch interfaces as each gains a consumer. Keep native handles inside their adapters. Convert coordinates and per-monitor scale at the boundary.
- Keep shortcut registration and background service lifetimes in the native application. Future scheduling and recovery should invoke the same workspace operations with explicit cancellation and partial-failure reporting.
- Keep IPC contracts adjacent to src/native.ts and share domain types and utilities when multiple consumers need them. Avoid mirroring native mutable state in a second global store.

## Phase 2 detection

Opening Running Apps or selecting Refresh sends a parameterless detect_running command. The main local WebView alone may call it. The UI shares a pending request, discards abandoned responses and clears the previous report on refresh. A Rust try-lock rejects overlap. There is no startup enumeration, polling, database write, telemetry or persistent detection cache. The debug smoke harness explicitly exercises enumeration on its untimed restart. Search and state filtering are local.

The platform trait separates brief main-thread preparation from worker enumeration. The worker allows two seconds for main-thread dispatch. Rust groups instances before serialization. Each report owns its process list, window records, display list, access mode and a set of recoverable issues. Properties with insufficient evidence are optional. Raw window handles, AX objects and full paths stay on the native side. No window reference survives a scan. UI row indices and display indices are meaningful only in the current report.

### Windows

EnumWindows collects desktop top-level handles. Exclude the current process, invisible and DWM-cloaked windows, the shell desktop, taskbars, WorkerW, shell core windows, popup menus and tooltips. Exclude owned, tool and no-activate windows unless they explicitly request taskbar presence with WS_EX_APPWINDOW. Helper and background processes without qualifying windows do not become apps. Minimized and untitled windows remain eligible. Visible denotes the WS_VISIBLE flag, not freedom from occlusion. An unavailable cloak query produces partial results.

Group by exact full image path within the scan. Only the executable filename and stem leave Rust. OpenProcess requests limited query rights once per PID and closes the handle. Inaccessible images fall back to distinct PID groups with unavailable identity. PID checks before and after reading metadata reject vanished or reassigned windows. GetWindowTextW reads the cross-process caption with a fixed buffer, without sending control-text messages or reading process memory. No elevation is requested. Hosted or packaged apps sharing an executable can be grouped together. File renames and updates can change identity.

### macOS

Main-thread NSWorkspace supplies regular, nonterminated applications including those with no reported windows. Bundle ID groups instances with a PID-only fallback. NSScreen supplies monitor metadata. No Objective-C objects cross to the worker. AXIsProcessTrusted checks without prompting. Only the separate user action invokes AXIsProcessTrustedWithOptions with prompting enabled. Every refresh checks authorization. Revocation detected during enumeration discards privileged rows before fallback. Already displayed data is a point-in-time view until refresh or navigation.

Authorized detection reads AXWindows and batches each window's title, position, size, minimized and fullscreen attributes. AX proxies use 120 ms messaging timeouts. Further queries stop after a 450 ms per-app budget and a five-second scan budget checked between calls. A slow or disappearing app can fall back to Quartz. Create/Copy references use owned Core Foundation wrappers. Limited mode uses CGWindowListCopyWindowInfo for on-screen layer-zero bounds and owner IDs of eligible apps. It never reads Quartz names, requests screen images or asks for Screen Recording. Avoid mixing AX and Quartz rows for the same process.

Other Spaces, fullscreen transitions, protected windows, hidden apps and incomplete AX implementations can omit windows or attributes. An unknown state is distinct from normal. Quartz fallback cannot establish minimized or fullscreen state. The inventory can change during a scan. Neither platform treats a PID, caption, display ID or a native handle as a durable restoration key.

### Geometry

All rectangles are signed desktop coordinates measured from the primary display's upper left. X increases rightward, Y downward. Origins may be negative. The rectangle holds position plus width and height, with no global scale multiplication.

- Windows uses physical desktop pixels on a per-monitor-aware worker. GetWindowRect may include invisible resize borders. Minimized bounds are omitted to avoid shell sentinel positions. MonitorFromWindow selects the associated display. Monitor scale is effective DPI divided by 96. Window DPI depends on the owning app's awareness.
- macOS uses logical points. AX and Quartz already use top-left coordinates. For both AppKit frame and visibleFrame use primary height minus the original Y and height. Backing scale describes local conversion to pixels. Determine the associated display by greatest positive overlap. A fully off-desktop window can have no association.

Monitor records describe active desktop surfaces. Mirrored displays may appear as one surface. Mixed-scale conversion must be performed relative to each display. No placement or restoration is implemented.

## Phase 3 capture and storage

A main-window begin_capture request takes the existing scan lock and runs one fresh detection. The preview is independent of Running Apps. Rust keeps one report without titles behind a nonblocking session lock. A UUID v4 nonce expires after five minutes by monotonic clock. Cancellation, a superseding scan or success discards it. The UI also releases it on expiry. Only the originating token and valid, distinct app and window offsets can select rows. Filtered rows retain references to the original objects. An application without reported windows permits app-only capture. Empty selection is invalid. A save rechecks macOS Accessibility when the report used it. No save enumerates a second time. Closure or disconnection after detection leaves the original point-in-time arrangement unchanged.

Migration 003 adds two STRICT tables. The indexed snapshots header has one row per workspace, a unique snapshot UUID, UTC scan time in milliseconds and counts. The dashboard joins only these headers. The layouts primary key references the snapshot and holds schema version 1, typed JSON and a separate private JSON locator map. Foreign keys are enabled on every connection and cascade through both tables. An immediate transaction validates the expected snapshot UUID before replacement and commits the header, payload and workspace modification time together. New workspace creation shares that transaction. Copy creates independent rows under a fresh snapshot UUID. Child UUIDs are scoped to that snapshot. Deletion checks both IDs. load_layout selects and decodes only the supported public body on demand.

The body retains OS, units, access and issue codes, active desktop geometry including work areas, scale and primary status, selected applications and placements. Geometry follows Phase 2 conventions. Fresh UUIDs link placements to screens and distinguish windows and process instances within the snapshot. No runtime identifiers, titles or native display names are saved. Missing geometry, DPI, state or display remains null. Bundle IDs and exact Windows image paths are matching hints. Preserve path case to avoid merging distinct files, even if case variants occasionally split a group. A filename alone is ambiguous. A shared host or relocated executable needs additional validation before any future launch. Only Rust sees locator values. Protect the local database and backups as private data. No new capability or network access is required.
