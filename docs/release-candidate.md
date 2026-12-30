# Workspace Manager 0.1.0 RC1

**Internal verification only. Distribution is blocked.** RC1 is an engineering designation. Package versions remain 0.1.0, with macOS build number 1. Identify each test build by Git commit and installer SHA-256. No production certificate, notarization, tag, updater, release upload or publishing job is part of this candidate.

## Scope and compatibility

- Based on the Phase 12 merge a4afaf6. Keep com.solodevabu.workspacemanager, SQLite schema 6, migrations 001–006 and .wmb format 1. No dependency changes.
- Windows x64 uses per-user NSIS with downgrades disabled. Require WebView2 123.0.2420.53 or later. Provision a current patched WebView2 before offline installation. Bootstrap and runtime updates may require connectivity.
- Apple Silicon uses a native ARM64 DMG. Set the minimum to macOS 14.5. These runtime floors reflect existing CSS light-dark() support. Validate both minimum and current versions on hardware.
- Rust optimized builds strip symbols and retain overflow checks. The candidate confines top-level navigation to the appropriate bundled page, disables main-window file drops and denies frames, workers, forms, media and objects. Review [storage and IPC boundaries](architecture.md), [backup safeguards](backup-format.md) and [notices](third-party.md).

## Local evidence

| Check | Status | Evidence |
| --- | --- | --- |
| Static checks | Passed | ESLint, Prettier, strict TypeScript, Rustfmt, Clippy, candidate policy and eight gzip guards |
| Frontend | Passed | 19 unit tests, 28 Chromium interactions, 12 stacked and 3 distinct editor samples |
| Rust on Linux | Passed | 81 regular tests plus one focused decoder boundary test and three opt-in diagnostics |
| Embedded Linux WebKit | Passed | Debug navigation, persistence and idle smoke. Optimized boot, profile integrity, notice copies and disabled smoke override |
| Cross-target Clippy | Passed with limited scope | macOS ARM64 desktop and tests, Windows x64 core and tests without desktop. Used host SQLite metadata and DOCS_RS. No target linking or execution |
| Windows x64 and macOS ARM64 | Unexecuted locally | Require a candidate run on the exact revision and physical review |
| Dependencies | Review open | Both advisory scans found zero known vulnerabilities. Five Rust maintenance warnings, unsupported ESLint 9 and redistribution checks remain |

See [measurements](performance.md#phase-13-candidate) and [reproduction steps](testing.md#unpublished-candidate-checks). The short idle checks do not cover a workday. The near-limit archive test still used approximately 323 MiB.

## Gates before any release decision

1. Validate the reviewed commit on both standard hosted targets with the candidate option. Record the run, installer digest, size and startup time. Treat queue cancellations and skipped Accessibility checks separately from passes. Require both the ordinary debug installer round trip and optimized package checks.
2. Verify the optimized Windows payload and both notice files after NSIS extraction. On macOS verify the image, mount read-only, check the identifier, version, ARM64 executable and notices. Start each package in a clean disposable profile and verify database initialization. Exercise an actual optimized install, offline first launch, upgrade and uninstall manually in isolated accounts. The hosted probe does not certify installer UX or Gatekeeper.
3. Test physical M1 and Windows hardware. Check cold WebView start, high-DPI display changes, 500 distinct editor tiles, switcher tails, keyboard conflicts, screen readers, actual permission loss, locked sessions, wake through DST, login and explicit Quit. Exercise capture → edit → restore → undo using disposable documents. Confirm automation and recovery still require launch approvals.
4. Repeat near-limit imports under memory pressure. Exercise low space, unavailable destinations, interrupted writes, real reboot and long-running tray operation. Preserve the last good backup. Collect aggregate counters only. Confirm performance and data-loss risks are acceptable before approving a candidate.
5. Recheck maintained dependency versions, corresponding sources, third-party terms, installer and runtime redistribution rights. Resolve final version numbering and signing and notarization separately under explicit authorization.

## Upgrade rehearsal and fallback

Use a throwaway Phase 12 profile with synthetic workspaces, saved layouts, manual resources, restore points, shortcuts and disabled automation. Export and preview a full backup, quit from the tray and copy the entire closed application data directory to a separate private location. A portable export excludes local history and recovery state. Paths and URLs in either copy may be sensitive.

Install the candidate under the same user, launch offline and verify record counts, settings, history, import review, layout restoration and a second reopen. Stop if storage or integrity checks fail. Quit fully and preserve the failed directory separately. For a rehearsal rollback, return to the previously verified build in the disposable environment and restore the complete closed profile copy. Never mix a database with sidecars from another copy or downgrade the schema. Changes made after the copy require separate review.
