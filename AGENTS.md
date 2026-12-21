# Engineering rules

- Read the roadmap and inspect existing code, tests and working tree before editing. Stay within the requested phase. Preserve user changes, prior functionality, tests, migrations and performance benchmarks.
- Use the existing cloud checkout. Each task is isolated. Do not create worktrees unless requested. Reuse caches, installed dependencies and current builds. Follow docs/development.md and run focused checks first. Avoid repeated installs, full builds and redundant CI jobs.
- Keep React presentation and state independent of OS APIs. Route typed, narrow IPC through src/native.ts. Use Rust for persistence, system access and domain invariants. Isolate target code behind small interfaces. Add modules as working features need them.
- Keep strict TypeScript, format and lint both stacks. Add meaningful success and failure tests with every change. Run relevant interaction, migration and native checks. Report failures, skips and unverified targets separately. Browser checks cannot certify desktop behavior.
- Remain offline-first. Grant minimal local capabilities, validate command arguments and callers, use parameterized queries and atomic migrations. Never log sensitive workspace data, expose general shell or filesystem access, embed credentials or add telemetry.
- Prefer mature, maintained, commercially compatible dependencies. Check licenses, security, binary cost and existing alternatives. Use pnpm and commit both lockfiles with dependency changes.
- Keep startup bounded and idle work event-driven. Avoid polling, unnecessary state updates and blocking UI threads. Measure resource-sensitive changes against docs/performance.md. Investigate regressions and document evidence before changing budgets.
- Reuse artifacts within CI, limit permissions and retention, and use standard target runners. Preserve default-branch coverage. Keep releases, signing and publishing out of development validation. No release without explicit authorization.
