# Phase 13.1 interface audit

Starting point was the merged Phase 13 candidate at `21c9244`. Changes are confined to presentation, keyboard behavior, tests and documentation. No new libraries, permissions, startup requests, timers, database changes or release steps.

## What changed

- **Identifying workspaces.** The Restore button used to reserve space in the name row. At 1040 × 700 even “Development” was truncated. The card now lays out metadata and Restore together in an independent footer. All six fixture names and both rows fit. Narrow cards use a smaller badge and 14 px heading to accommodate wider fonts. At 425 px or below, paired header actions keep the full labels and drop their decorative icons. Both themes passed the grid and header checks with the default cloud font and DejaVu Sans. The list keeps its column alignment. Focus outlines follow the whole clickable card.
- **Working in narrow windows.** Connection status shares the branding row, Capture and Create stay together, capture selection controls wrap, and the editor retains Select all editable. The editor reduces canvas height only in compact windows. Full shortcuts can wrap in the sidebar.
- **Keyboard interaction.** A second click closes the same actions menu. Clearing an empty search focuses the search field. The native HTML dialog opens on mount and closes before removal so the browser can restore focus to its opener. Resources keeps the opener focusable during loading and opens with enabled controls. Returning from the editor's discard prompt puts focus on the canvas. Enter during composition or key repeat cannot submit a copy.
- **Reversible and destructive actions.** Workspace details groups Resources and History. Replacement confirmation starts on Cancel. Deletion explains the effect on history. Resource and rule removal use the destructive style. Restoration reports announce errors, separate individual results and keep consent explicit. History feedback stays visible while scrolling.
- **Everyday feedback.** Consistent checkbox sizes, higher placeholder contrast, aligned weekday buttons, fewer misleading empty-state controls and clearer storage failure guidance. The quick switcher hides action hints when no option is available.

## Before and after

These images use synthetic local records. Platform labels are fixture data. Select an image for the original size.

| Phase 13 | Phase 13.1 |
| --- | --- |
| ![Original grid with abbreviated names](screenshots/phase13.1/before-grid.png) | ![Revised grid with two complete rows](screenshots/phase13.1/grid.png) |
| ![Original compact view with staggered actions](screenshots/phase13.1/before-narrow.png) | ![Compact view with grouped actions](screenshots/phase13.1/narrow.png) |

| Light | Dark |
| --- | --- |
| ![Saved and connected displays](screenshots/phase13.1/displays.png) | ![List and active workspace](screenshots/phase13.1/list.png) |
| ![Launch sequence](screenshots/phase13.1/resources.png) | ![Capture selection](screenshots/phase13.1/capture.png) |
| ![Compact layout editor](screenshots/phase13.1/editor.png) | ![Version confirmation](screenshots/phase13.1/history.png) |
| ![Weekly rule](screenshots/phase13.1/automation.png) | ![Quick switcher](screenshots/phase13.1/switcher.png) |

## Review and verification

The local visual pass produced 206 Chromium images across light and dark color schemes. Main views used 1040 × 700 and 400 × 520, the switcher 560 × 440 and the context menu 1280 × 720. This includes repeated states in both schemes. The visual pass forced color schemes for comparison. The regular tests also change the real theme preference and exercise reduced motion.

Reviewed onboarding, grid and list, favorites and recent navigation, search, menus, validation, workspace details, Running Apps and limited access, capture and replacement, monitor mapping, resources, launch approvals and results, editing and presets, switcher, shortcuts, switching policies, automation, history, recovery, retention, export and import. The temporary visual harness checked horizontal overflow. The permanent [interaction tests](testing.md#phase-131-interface-checks) cover the observed regressions.

- **Passed locally.** Strict TypeScript, lint, formatting, 19 unit tests, production build, all eight size checks and offline candidate configuration. Of 28 browser interaction tests, the first run passed 27 and exposed the Resources focus race. Its focused rerun passed after the fix. All 25 extended visual scenarios then passed. Linux debug WebKit passed startup, navigation, persistence and reopen. See [performance measurements](performance.md#phase-131-ui-refinement).
- **Unverified on this revision.** Windows WebView2, Apple Silicon WKWebView, actual tray and permission dialogs, platform fonts, screen readers, high contrast, mixed display scaling, native fixtures and installers. No release was created. Keep the [candidate checklist](release-candidate.md) open.
