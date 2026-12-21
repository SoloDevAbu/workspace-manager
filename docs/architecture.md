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

Monitor records describe active desktop surfaces. Mirrored displays may appear as one surface. Mixed-scale conversion must be performed relative to each display.

## Phase 3 capture and storage

A main-window begin_capture request takes the existing scan lock and runs one fresh detection. The preview is independent of Running Apps. Rust keeps one report without titles behind a nonblocking session lock. A UUID v4 nonce expires after five minutes by monotonic clock. Cancellation, a superseding scan or success discards it. The UI also releases it on expiry. Only the originating token and valid, distinct app and window offsets can select rows. Filtered rows retain references to the original objects. An application without reported windows permits app-only capture. Empty selection is invalid. A save rechecks macOS Accessibility when the report used it. No save enumerates a second time. Closure or disconnection after detection leaves the original point-in-time arrangement unchanged.

Migration 003 adds two STRICT tables. The indexed snapshots header has one row per workspace, a unique snapshot UUID, UTC scan time in milliseconds and counts. The dashboard joins only these headers. The layouts primary key references the snapshot and holds schema version 1, typed JSON and a separate private JSON locator map. Foreign keys are enabled on every connection and cascade through both tables. An immediate transaction validates the expected snapshot UUID before replacement and commits the header, payload and workspace modification time together. New workspace creation shares that transaction. Copy creates independent rows under a fresh snapshot UUID. Child UUIDs are scoped to that snapshot. Deletion checks both IDs. load_layout selects and decodes only the supported public body on demand.

The body retains OS, units, access and issue codes, active desktop geometry including work areas, scale and primary status, selected applications and placements. Geometry follows Phase 2 conventions. Fresh UUIDs link placements to screens and distinguish windows and process instances within the snapshot. No runtime identifiers, titles or native display names are saved. Missing geometry, DPI, state or display remains null. Bundle IDs and exact Windows image paths are matching hints. Preserve path case to avoid merging distinct files, even if case variants occasionally split a group. A filename alone is ambiguous. A shared host or relocated executable needs additional validation before launch. Only Rust sees locator values. Protect the local database and backups as private data. No new capability or network access is required.

## Phase 4 restoration

Only the main local window can call restore_layout with a snapshot UUID and optional single-use approval nonce. cancel_restore requests cooperative cancellation. A process-wide guard excludes competing restores through worker completion. The existing scan lock excludes concurrent enumeration. Rust reads a bounded v1 body, counts and private locator map in one query, checks platform, units, geometry, IDs, references and locator syntax, then releases the database lock. Restoration never changes persistent data. A missing or incompatible snapshot fails before mutation. An unidentifiable app is reported and skipped.

The worker processes applications serially. Planning is pure within each identity group. Compare saved placements with current eligible windows. Exact geometry within four units outranks similar dimensions and known matching state. A pair must be the unique best choice in both directions. Conflicting instance mappings are discarded. A second pass uses established instance relationships to resolve remaining candidates. Unequal counts require exact geometry. PID equality is evidence only within a live group. A lone saved and lone live window can match after both position and size change. This cannot prove document identity. No title enters matching. Compute adaptive targets before reciprocal matching and use those same rectangles for placement. Fullscreen transitions and missing normal geometry are skipped. Re-read actual ownership and bounds before writing. Repeated restores verify already-correct windows without writing.

A missing application prompts for approval. A fresh scan on retry consumes a two-minute, snapshot-bound token limited to previously missing identities. No frontend path, argument or command is accepted. Inaccessible targets, mismatched paths and untrusted installations fail closed. Only the isolated debug smoke runner supplies an exact test location outside the installation roots. The worker waits up to five seconds per launch, sampling only during launch readiness, and checks cancellation between operations with a 45-second overall deadline. A pending native call can finish after cancellation. Already launched apps and completed moves remain in place. No process termination or snapshot overwrite is available.

### Windows x64

Tool Help process inspection detects exact image locations even without visible windows. The worker uses the existing Win32 window filter and per-monitor v2 coordinates. Launch requires a drive-qualified path, matching filename, canonical file in Program Files and GUI PE header. Keep the image open while calling CreateProcessW with a fixed application name, null command line and no handle inheritance or elevation. There is no shell fallback. HWNDs remain local to the worker. Check owner PID and executable again, use asynchronous show and positioning requests, avoid z-order changes and verify bounds and state. Maximized frame checks tolerate invisible borders. Windows can activate an app on maximize. A minimized record without normal bounds restores minimization only.

### macOS ARM64

AppKit screen preparation stays on the main thread. Running bundle queries include apps without windows. NSWorkspace resolves a unique application URL and NSBundle verifies the identifier and executable. Require a canonical local app in /Applications or /System/Applications. Launch without activation or a forced new instance. Accessibility must be authorized. Use retained AX elements with per-proxy timeouts, check owner PID and bundle again and require writable attributes for position, size and minimization. Work in logical points. Spaces, protected windows, fullscreen, app-controlled sizing and permission changes may prevent placement. Screen Recording is unnecessary. Neither platform proves publisher identity or handles a relocated executable automatically.

## Audit refinements

Each restore supplies a fresh run UUID for cancellation only. Register its stop flag and ownership together. Cancel messages can precede worker registration or arrive during a retry. Only the matching operation observes the stop flag. The UUID conveys no launch authority. The deadline begins before storage access. Launch rechecks cancellation at the OS boundary and permission loss stops the readiness wait.

Windows shares one short-lived process inventory across identity lookups, with fresh lookups before and following launches. Verification uses the path read during the same owner-checked inspection. macOS re-reads attributes directly on the retained, PID-checked element. Both adapters omit titles on restore. An up-to-date SQLite database opens without a writer reservation. Migrations recheck user_version after acquiring the immediate transaction.

For groups of at least 16 placements the planner can prove a unique complete geometry assignment with an X-sorted index. Close rectangles outrank every non-close pair. Require unique candidates, distinct destinations and consistent instance relationships. Identical live evidence in a group of multiple windows cannot yield any unique first choice. Other cases, including dense columns, use the existing reciprocal ranking. See the [audit](audit-4.1.md).

## Adaptive display routing

Capture stores an optional SHA-256 hint on each version 1 screen. Missing fields decode as unknown. SQLite schema, placement links and layout version stay unchanged. Windows hashes the case-normalized PnP monitor interface path from EnumDisplayDevicesW. Ports and docks can change this association. macOS hashes the Core Graphics vendor, model and serial tuple when a usable serial exists. These hashes are correlatable local metadata, not secrets. Neither the hint nor its input is returned by layout details. RustCrypto sha2 (MIT or Apache-2.0) was already locked.

The monitor planner prioritizes unique shared hints, then nonconflicting geometry, then unmatched pairs. Within each tier exact bounds, resolution, orientation, scale, signed position, usable dimensions and primary status contribute in decreasing order. A greedy one-to-one pass breaks score ties spatially. Duplicate hints cannot establish identity. Overflow goes to a least-used screen, favoring primary on ties. This heuristic cannot distinguish every identical panel or mirrored surface. Manual choices replace only the selected routes. Their ordered indices are valid solely with the digest of that snapshot key and live inventory. Rust checks revision, length and index bounds. The UI supplies no native identifiers or geometry.

Occupied sources sharing a destination get nonoverlapping zones in spatial order. Normal windows map relative offsets and sizes independently between work areas, with nominal shrink floors of 300 by 200 capped by original size and available space. No extra backing-scale multiplication occurs. Unchanged usable geometry preserves accessible spanning windows. Maximized windows use the full work area. Minimized and fullscreen policies are unchanged. Applications can impose larger minima or reject placement. Repeated plans start from the immutable snapshot.

Details query screens on demand. Restore uses the initial native inventory and rechecks screens before the first planned change, reusing a successful check for up to 100 ms during a burst. AppKit stays on the main thread. A mismatch or failed check blocks remaining planned moves and asks for retry. A hot unplug inside that interval or during a native call can still race placement. Completed moves are retained. No listener, idle scan, workspace rewrite or new permission is involved.

## Resource launch sequence

Migration 004 adds one ordered JSON array per configured workspace, with a stored count for the dashboard, a workspace foreign key with cascading deletion, and limits of 500 entries and 4 MiB. A single transaction saves the array and advances the modification time. An empty list removes the row. Duplication copies both the list and the independent layout. Captures and placement never modify the list. Preview mode has no launch or picker access.

Opening the editor checks local targets on a worker. No startup path checks, URL probes or watchers run. Rust rejects unknown fields, malformed paths, credentials in URL authorities, non-HTTP(S) schemes, unrecognized document types and unsupported option combinations. The review shows actual targets even when labels are customized. Consent is single-use for two minutes and bound to the ordered configuration, workspace and optional snapshot. An extra captured launch approval resumes with the resource results, avoiding a second dispatch. A new restore requires new resource approval. No new WebView capability is needed.

Dispatch preserves list order and collapses identical enabled requests. Each delay is 0–30 seconds before dispatch and counts against the existing 45-second run deadline. Cancellation stops pending requests. An OS call already underway can finish. Skip reports unavailable entries without counting them as failures. Other errors are isolated. The worker then prepares the live desktop for Phase 5 placement. A manually requested app identity or VS Code target reserves that identity against a duplicate captured launch and can wait up to five seconds for windows. The reciprocal matcher still skips ambiguous matches. An open request cannot prove that an external app loaded a particular document, URL or terminal session.

| Resource | Windows x64 | macOS ARM64 |
| --- | --- | --- |
| Application | Canonical Program Files GUI PE image, pinned during process creation | Unique bundle under /Applications or /System/Applications |
| File | System Notepad or system-wide VS Code | TextEdit or VS Code |
| Folder and website | Explore a directory or open HTTP(S) through Windows associations | NSWorkspace and the registered handler |
| Project | Program Files/Microsoft VS Code/Code.exe | /Applications/Visual Studio Code.app |
| Terminal | Registered Microsoft Windows Terminal package, fixed -d directory argument | Open a directory with system Terminal |

VS Code accepts an optional project directory as a positional target and a structured new-window request. A running Mac app may ignore startup-only arguments. The terminal working folder is the only terminal option. No command text, generic argument vector, shell interpreter or elevation request is accepted. The application process does not inherit an arbitrary project directory as its executable search directory. Local targets must resolve to their canonical location. Windows requires a fixed drive. Use Browse to relocate moved resources. Applications, user profiles, configured URL handlers and trusted project content remain outside Workspace Manager's control. No tab or document deduplication is attempted across separate restores.

Native selection uses rfd 0.17 (MIT, target-specific with default features disabled). URL parsing uses the previously locked url crate (MIT or Apache-2.0).
