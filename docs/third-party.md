# Third-party review through Phase 13

The [dependency inventory](dependency-inventory.tsv) records exact versions, declared license expressions and graph membership. Cargo metadata filtered for x86_64-pc-windows-msvc and aarch64-apple-darwin yielded 275 distinct external crate versions across both targets, including build and test dependencies. The Linux pnpm installation reported 270 distinct package versions. These graph counts exceed the code shipped to users. Optional packages for other build hosts can differ. Retain the lockfiles and regenerate the inventory and notices before shipping.

## Advisories and upkeep

- RustSec database revision 9cf119a, 1,695 advisories, cargo-audit 0.23.0 on Cargo.lock. The first pass flagged RUSTSEC-2026-0459 (bundled SQLite, mismatched local database and WAL files) and RUSTSEC-2026-0724 (D-Bus denial of service, Linux development dependency). Backup import parses JSON and never opens a user-supplied SQLite database. The private database still warranted the patched engine.
- rusqlite 0.41.1 is on the first compatible line with the fixed library. libsqlite3-sys 0.39.1 bundles SQLite 3.54.1. The fallible_uint feature retains checked conversion of existing counts. zbus and zbus_macros use 5.19.1. The yanked Linux GTK dependency field-offset moved to 0.3.8. Recheck found zero vulnerability advisories and no yanked packages in the locked graph.
- Five informational warnings remain. chrono 0.4.46 drives local-time scheduling and chrono-tz 0.10.4 supplies deterministic test zones (RUSTSEC-2026-0543, 0555). The D-Bus stack uses zbus_names, zvariant and zvariant_derive (0371, 0370, 0372). Track their upstream replacements. A clock-library change requires DST, fold/gap, offline and permission regressions on both OSes. ESLint 9 is outside support. Plan its replacement with compatible TypeScript and hooks plugins.
- pnpm audit reported zero known vulnerabilities across 331 dependency records. The result includes development tooling. The Lucide data package replaces its React wrapper at the same version. No additional runtime library. Scanners cannot certify absence of vulnerabilities or cover the OS WebView, NSIS, signing tools and all embedded native code.

## Commercial distribution checklist

No declaration in the reviewed graphs explicitly prohibits commercial use. License declarations alone do not establish release clearance.

- [Frontend notices](frontend-notices.txt) reproduce the installed React, React DOM, scheduler, Tauri API (MIT option) and Lucide ISC/Feather MIT texts. The candidate packages them under notices/frontend.txt. Keep original author credits and disclaimers. Lucide static SVG data remains licensed artwork.
- For native and tool dependencies preserve required copyright notices and licenses. Where dual MIT/Apache is offered choose and record one option. Retain both for dpi (Apache-2.0 AND MIT) and brotli (BSD-3-Clause AND MIT). Include Apache 2.0 and applicable NOTICE files, mark changes, observe patent and trademark terms. Retain BSD attribution and non-endorsement clauses, ISC, Unicode 3.0 and applicable Zlib notices. SQLite core is public domain. Wrapper licenses remain separate.
- Check the final release graph for MPL 2.0 components cssparser, cssparser-macros, dtoa-short, option-ext and selectors. Provide recipients of distributed covered code the license and a durable way to obtain corresponding covered source including modifications. Determine which components run only during compilation. Preserve build-tool notices if redistributing tools or datasets, including caniuse-lite under CC BY 4.0, argparse under Python-2.0 and Blue Oak dependencies.
- Before release reconcile exact distributed binaries, generated assets, installers, runtime redistributables and their notices with the inventory. Confirm source availability, OS-specific redistribution terms, trademarks, project ownership and commercial clearance. The candidate notice set remains subject to this review.

## Repeat

Run `pnpm audit --json` and `pnpm licenses list --json` against the installed frozen graph. In the cloud use `pnpm --config.store-dir=/workspace/.pnpm-store licenses list --json`. From src-tauri run `cargo audit` with a current RustSec database and `cargo metadata --locked --format-version 1 --filter-platform TARGET` for both targets. Compare unique name/version/license triples and target membership. Use `cargo tree --locked --target TARGET -e normal` to distinguish runtime dependencies. Keep raw metadata containing absolute paths out of version control. No install-time or startup network checks were added.

## Candidate review

The locked graphs are unchanged. RustSec revision 68db7fd covered 1,709 advisories and 450 locked dependency records. No vulnerability matches were reported. The same five maintenance advisories remain. The pnpm audit covered 331 records with zero reported vulnerabilities.

[Native notices](native-notices.txt) include 275 crate versions, including build and test dependencies. Identical texts appear once with a package index. The candidate includes this file under notices/native.txt. Each package has a versioned crate download link. Check the availability of covered source and provide a durable copy where required. Check Apple SDK-derived bindings and Microsoft's WebView2 runtime and loader terms separately.

After a dependency change, fetch both locked graphs. Run `python3 scripts/native-notices.py` with Cargo and GitHub CLI available. This reads installed crate texts and consults a fixed list of public repositories at packaged Git revisions for missing files. Selectors uses the MPL 2.0 text included with cssparser. Review the diff, frontend notices, inventory and advisory results before updating the two normalized lockfile hashes in `scripts/candidate.py`. Normal builds consume committed files offline.
