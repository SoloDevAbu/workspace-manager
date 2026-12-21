# workspace-manager

Workspace Manager is a local-first desktop app for Windows x64 and Apple Silicon Macs, including M1. The goal is to capture and restore apps, windows, files, websites and monitor layouts with a shortcut.

Phase 1 manages local workspace records. Create a workspace, choose its icon and color, and give it an optional description. Click a card to see details, use the star to toggle a favorite, or open the actions menu to edit, duplicate or delete. Keyboard users can tab to actions and use Enter and Escape.

Search checks names and descriptions. Favorites filters the library. Sort by name (natural ascending), creation or modification (newest first). Settings remembers theme, layout and sorting. The native app uses SQLite offline. Browser preview keeps its own local test records. Capture, application launching and restoration remain future work.

![Light dashboard with temporary browser test records](docs/screenshots/grid.png)

With [native prerequisites](docs/development.md) installed, run `pnpm install --frozen-lockfile` then `pnpm tauri dev`. Use `pnpm dev` for browser-only UI development.

- [Architecture](docs/architecture.md)
- [Development and cloud setup](docs/development.md)
- [Testing and CI](docs/testing.md)
- [Performance](docs/performance.md)
- [Roadmap](docs/roadmap.md)
- [Engineering rules](AGENTS.md)
