#!/usr/bin/env bash
set -euo pipefail
cd /workspace/workspace-manager
source scripts/linux-env.sh
if ! command -v cargo >/dev/null; then
  curl -fsSL https://sh.rustup.rs -o /workspace/install-rustup.sh
  CARGO_HOME="$HOME/.cargo" sh /workspace/install-rustup.sh -y --profile minimal --component clippy,rustfmt
fi
if ! pkg-config --exists webkit2gtk-4.1 || ! command -v bwrap >/dev/null; then
  bash scripts/debian-deps.sh
fi
pnpm install --store-dir /workspace/.pnpm-store --frozen-lockfile
cargo fetch --locked --manifest-path src-tauri/Cargo.toml --target x86_64-unknown-linux-gnu
