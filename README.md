# workspace-manager

Workspace Manager is a local-first desktop app for Windows x64 and Apple Silicon Macs, including M1. The goal is to capture and restore apps, windows, files, websites and monitor layouts with a shortcut.

Manage local workspace records from All Workspaces. Create a workspace, choose its icon and color, and give it an optional description. Click a card to see details, use the star to toggle a favorite, or open the actions menu to edit, duplicate or delete. Keyboard users can tab to actions and use Enter and Escape.

Search checks names and descriptions. Favorites filters the library. Sort by name (natural ascending), creation or modification (newest first). Settings remembers theme, layout and sorting. The native app uses SQLite offline. Browser preview keeps its own local test records. Capture, application launching and restoration remain future work.

![Light dashboard with temporary browser test records](docs/screenshots/grid.png)

## Running Apps

Open **Running Apps** in the Windows or macOS desktop application for a one-time inspection. Expand an app, search by title, app name, identity or PID, filter by state and use Refresh to recheck. Leaving the page discards the results. Nothing is attached to a saved workspace.

On macOS, limited mode lists regular apps and available on-screen window geometry. To inspect titles, minimized windows and fullscreen state, choose **Request Accessibility access**, review Workspace Manager in System Settings → Privacy & Security → Accessibility, then refresh. Screen Recording is unnecessary. Browser preview has no desktop access.

![Running Apps with synthetic test data](docs/screenshots/running-apps.png)

## Getting started

With [native prerequisites](docs/development.md) installed, run `pnpm install --frozen-lockfile` then `pnpm tauri dev`. Use `pnpm dev` for browser-only UI development.

- [Architecture](docs/architecture.md)
- [Development and cloud setup](docs/development.md)
- [Testing and CI](docs/testing.md)
- [Performance](docs/performance.md)
- [Roadmap](docs/roadmap.md)
- [Engineering rules](AGENTS.md)
