#!/usr/bin/env bash
set -euo pipefail
cd /workspace/workspace-manager
source scripts/linux-env.sh
export XDG_DATA_HOME=/workspace/.wm-smoke/data XDG_CACHE_HOME=/workspace/.wm-smoke/cache
# Debian WebKitGTK resolves its helpers from an absolute system path.
timeout 90 xvfb-run -a proot -b "$lib/webkit2gtk-4.1:/usr/lib/x86_64-linux-gnu/webkit2gtk-4.1" \
  src-tauri/target/debug/workspace-manager --smoke | grep -Fx WORKSPACE_SMOKE_OK
