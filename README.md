# workspace-manager

Workspace Manager is a local-first desktop app for Windows x64 and Apple Silicon Macs, including M1. Capture a desktop, configure resources and restore the arrangement from the dashboard or quick switcher.

The [unpublished candidate checklist](docs/release-candidate.md) covers runtime requirements, verification and outstanding release blockers.

On first launch, choose an editable starter, capture a layout or skip the guide. Reopen it under **Settings → Getting started**. See the [visual walkthrough](docs/phase-12.md) and [interface refinements](docs/audit-13.1.md).

Manage local workspace records from All Workspaces. Create a workspace, choose its icon and color, and give it an optional description. Click a card to see details, use the star to toggle a favorite, or open the actions menu to edit, duplicate or delete. Keyboard users can tab to actions and use Enter and Escape.

Press Ctrl+F or ⌘F to search names and descriptions. Favorites shows starred workspaces. Recent shows recent desktop activations in order. Sort by name (natural ascending), creation or modification (newest first). Settings remembers theme, layout and sorting. The native app uses SQLite offline. Browser preview keeps its own local test records. Browser preview cannot restore desktop windows.

![Light dashboard with synthetic saved layouts](docs/screenshots/phase13.1/grid.png)

## Running Apps

Open **Running Apps** in the Windows or macOS desktop application for a one-time inspection. Expand an app, search by title, app name, identity or PID, filter by state and use Refresh to recheck. Leaving the page discards the results. Ordinary detection stays in memory.

On macOS, limited mode lists regular apps and available on-screen window geometry. To inspect titles, minimized windows and fullscreen state, choose **Request Accessibility access**, review Workspace Manager in System Settings → Privacy & Security → Accessibility, then refresh. Screen Recording is unnecessary. Browser preview has no desktop access.

![Running Apps with synthetic test data](docs/screenshots/phase12/running-apps.png)

## Getting started

With [native prerequisites](docs/development.md) installed, run `pnpm install --frozen-lockfile` then `pnpm tauri dev`. Use `pnpm dev` for browser-only UI development.

- [Architecture](docs/architecture.md)
- [Development and cloud setup](docs/development.md)
- [Testing and CI](docs/testing.md)
- [Performance](docs/performance.md)
- [Roadmap](docs/roadmap.md)
- [Engineering rules](AGENTS.md)

## Capture a desktop

Choose **Capture current desktop** on the dashboard or in Running Apps to create a workspace. To use an existing workspace, open its actions menu and choose **Capture** or **Update layout**. Expand an app to choose individual windows. A group checkbox affects matching rows, while **Select all** and **Deselect all** affect the whole scan. Review the selection and any partial results, then save. Cancel leaves the previous arrangement intact.

The preview reflects the instant you scanned. If an app closes or a screen changes, cancel and start again to include those changes. Open workspace details to inspect or delete the layout. Duplicating a workspace gives it an independent copy. Each workspace has one current arrangement. Previous versions are available from History & export.

Selected application identities (including available Windows executable paths), window placements and display geometry are stored in local, unencrypted SQLite. Window titles are for selection only. The app never records window contents. Browser preview cannot capture a desktop.

![Synthetic desktop selection](docs/screenshots/capture.png)

## Restore a workspace

Select **Restore** on a captured card or in its details. Workspace Manager checks the live desktop and reuses uniquely matched windows. Review missing apps before choosing **Allow launch and retry**. A retry checks the desktop again. Cancel stops pending work and leaves completed changes in place. Nothing is closed or written to the saved layout.

Windows uses the exact saved executable location. Automatic startup is restricted to verified GUI executable paths under Program Files. On macOS grant Accessibility in System Settings, then retry. Launch requires a unique installed bundle in Applications or System Applications. For portable, moved or inaccessible apps, open them yourself and retry or capture an updated layout. The app cannot reproduce documents, tabs or arbitrary extra windows. If identical windows cannot be distinguished, they are skipped.

![Restore with a synthetic desktop](docs/screenshots/restore.png)

## Restore on different displays

Choose **Restore** on the card for automatic mapping. In workspace details compare **Saved** with **Connected**. Expand a screen to check orientation, scale and usable bounds. Choose a destination beside a saved display to override Auto for that restore. If the dock changes, reopen details before using an override.

Normal windows adapt to usable space. When several occupied screens share one destination, each gets a region. Maximized windows use the whole work area. Reconnect the original displays and restore again to recover the saved coordinates without capturing again. Application limits and ambiguous window identities can prevent exact recovery.

![Display mapping with synthetic screen geometry](docs/screenshots/monitors.png)

## Configure a development workspace

Create a workspace or open an existing one in the desktop app. Choose **Resources** and then **Add Resource**. Expand a row to rename it, enter a URL, browse for a local target, set a delay or skip unavailable items. Use the checkboxes to enable items and the arrow buttons to reorder them. Choose **Save resources**, then **Restore** and review the actual targets before opening them. Updating or deleting a captured layout preserves this list.

For example, add a Visual Studio Code project directory, a terminal at the same directory, a documentation URL and a local README.md. Add a separate application entry if needed. Capture your editor and browser windows to include placement. Terminal opens the system terminal at the chosen folder. Your normal terminal profile and project settings apply. Only use trusted folders.

Documents support TXT, MD, LOG, CSV and JSON through a text editor or VS Code. Projects require the system-wide VS Code installation. Terminal requires Microsoft Windows Terminal or macOS Terminal. See [platform limits](docs/architecture.md#resource-launch-sequence). Local SQLite stores paths, labels and URLs unencrypted. Avoid including secrets in URLs.

![Launch sequence using synthetic targets](docs/screenshots/resources.png)

## Quick switching

Keep the desktop app running and press **Ctrl+Alt+Space** (Control+Option+Space on Mac). Search by name, use ↑ and ↓, then Enter to restore. Escape or clicking away dismisses the switcher. Type `edit` and a workspace name to change it. Search for Create, Capture, Running Apps or Settings to run a command. A workspace needs a layout or resources for restoration.

![Switcher showing synthetic workspaces](docs/screenshots/quick.png)

**Ctrl+Alt+C** opens the capture preview. **Ctrl+Alt+W** shows or hides the main window. In Settings, select an action or workspace, click Record and press a combination with at least two modifiers and a physical letter, digit or Space. Remove clears one assignment. Reset shortcuts restores the three defaults and clears workspace bindings. If a combination is reserved or used by another app, choose another.

Enable **Keep running** in Settings to close to the Windows tray or Mac menu bar. Use its menu for favorites, recent workspaces, commands and Quit. Opening a second copy shows the original window. Every restore uses the same progress, cancellation and launch review dialogs. Browser preview has no system shortcuts, tray or native switching.

## Edit a captured layout

Open a workspace with a captured arrangement, then choose **Edit layout**. The canvas shows the displays saved at capture time, including their usable work areas. Colored initials identify applications without storing titles, screenshots or app artwork. Window numbers distinguish windows with the same label.

![Light editor with synthetic windows](docs/screenshots/editor-light.png)

- Drag a window or use the Display menu. Resize with the eight handles, or enter exact X, Y, width and height values. Positions are signed desktop coordinates. macOS uses points and Windows uses pixels.
- Shift-click windows in the list or on the canvas to select a group. Use arrow keys to move, Shift with arrows to resize, and Control or Command for steps of ten. Toggle snapping or hold Alt during a drag for free movement.
- Choose a preset to preview the selection on the first selected display. Adjust the gap and choose **Apply**. Center and Fill take one window. Columns and Rows divide the work area equally. For asymmetric splits select the larger window first.
- Scroll to zoom around the pointer. Drag the background to pan, use the Pan tool over a window, or use Alt and the arrow keys on the canvas. **Fit** returns to the complete saved desktop.
- Undo and Redo work within the draft. **Reset** brings back the stored positions. **Cancel** lets you discard changes. **Save as new workspace** creates an independent copy including resources. **Save** updates the original. Use **Restore** separately to affect real windows.

Windows without geometry and minimized, maximized, fullscreen or unknown states are read-only. Capture them in the normal state to edit their rectangles. Monitor overrides in workspace details still apply only to a single restore.

![Dark editor with synthetic windows](docs/screenshots/editor-dark.png)

## Switching and undo

Restore a workspace from a card, shortcut, the quick switcher or the tray. The dashboard marks the active workspace and identifies partial results. **Switch to Previous Workspace** runs the previous destination normally, including any required launch reviews. **Undo Last Switch** reverses verified window changes only. Apps, files, sites and unsaved edits stay open. Both actions are available from the dashboard, palette and tray when applicable. Assign shortcuts in Settings.

Under **Settings → Workspace switching**, choose global defaults or select a destination to override them. **Use defaults** removes the override.

- Other windows stay as they are by default.
- **Previous** minimizes unchanged, verified windows from apps exclusive to the last workspace.
- **Others** additionally allows unrelated eligible single windows to be minimized. Exclude apps across both policies with comma-separated executable names on Windows or bundle IDs on macOS.
- Shared running apps normally use the destination layout. Select **Keep shared apps in place** to leave their windows where they are. The app never identifies a document by its title.
- Shared files, URLs and directories already dispatched for the active workspace are reused by default. Enable reopening to request a fresh launch review, for example after closing a document manually.

Undo requires the same displays and unchanged window state. Reconnect a missing monitor before trying again. Manual moves, closed windows and access changes can prevent reversal. Quitting clears the active and previous assignments and the single undo record.

![Switching policies with synthetic workspace names](docs/screenshots/switch-rules.png)

## Automation

Open **Automation → Add rule** on Windows or macOS. Choose a workspace with a layout or resources, then select a local time or system event. For example, schedule Development at 09:00 Monday through Friday, Personal at 18:30, and Desk when a display connects. **Test** always asks first. A test can really switch workspaces if you accept it.

By default, a request appears in the app for 90 seconds. If the app is hidden, use **Review automation request** in the tray or menu bar. Opt in separately on each rule to switch automatically. Launch approvals, window policies, cancellation and **Undo Last Switch** still apply. Review the destination's minimization policy before enabling unattended switches.

Rules need the application running. Enable close-to-tray in Settings to keep it available. **Launch Workspace Manager at login** is a separate per-user opt-in and takes effect at the next sign-in. The Sign in trigger requires this option. Pause all rules on the Automation page or in the tray. Paused occurrences are discarded. Missed times are skipped after the scheduled minute unless you enable catch-up for less than 24 hours.

![Three rules for synthetic workspaces](docs/screenshots/automation.png)

## History, recovery and backups

Open workspace details → **History & export** to name a restore point, preview previous layouts and resources, restore a version or create a separate workspace. Replacing a layout or resource list saves the previous configuration. Deleting a workspace also deletes its local history, including named points. Export first if you need an independent copy.

In **Settings → Recovery & backups** turn on remembering successful activations and, optionally, periodic checkpoints. After an interruption, review the last workspace or select individual windows to save as a recovered workspace and restore. App launches still require approval. Checkpoints can recover arrangements only. Save documents normally.

Use **Backups** to choose a local folder, enable automatic files or export selected workspaces or all settings. Keep these unencrypted files private. Open a backup to preview conflicts and relocate paths. Review imported rules before enabling them. See the [format and recovery guide](docs/backup-format.md).
