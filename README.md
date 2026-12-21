# workspace-manager

Workspace Manager is a local-first desktop app for Windows x64 and Apple Silicon Macs, including M1. The goal is to capture and restore apps, windows, files, websites and monitor layouts with a shortcut.

Phase 0 delivers an offline Tauri 2 shell. Switch between Workspaces and Settings, try system, light and dark themes, and check local storage readiness. Capture and restoration are future work.

With [native prerequisites](docs/development.md) installed, run `pnpm install --frozen-lockfile` then `pnpm tauri dev`. Use `pnpm dev` for browser-only UI development.

- [Architecture](docs/architecture.md)
- [Development and cloud setup](docs/development.md)
- [Testing and CI](docs/testing.md)
- [Performance](docs/performance.md)
- [Roadmap](docs/roadmap.md)
- [Engineering rules](AGENTS.md)
