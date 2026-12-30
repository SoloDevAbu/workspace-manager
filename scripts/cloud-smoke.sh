#!/usr/bin/env bash
set -euo pipefail
cd /workspace/workspace-manager
source scripts/linux-env.sh
# WebKit loads its process helpers by absolute path. Mount the signed
# Debian packages over the system libraries only for this test.
sys=/usr/lib/x86_64-linux-gnu
export XDG_DATA_HOME=/workspace/.wm-smoke/data XDG_CACHE_HOME=/workspace/.wm-smoke/cache
mkdir -p "$XDG_DATA_HOME" "$XDG_CACHE_HOME"
probe=(scripts/smoke.py)
if [[ ${1:-} == --candidate ]]; then
  probe=(scripts/candidate.py --verify-linux)
fi
timeout 60 bwrap --ro-bind / / --dev /dev --proc /proc --tmpfs /tmp \
  --bind "$XDG_DATA_HOME" "$XDG_DATA_HOME" --bind "$XDG_CACHE_HOME" "$XDG_CACHE_HOME" \
  --overlay-src "$sys" --overlay-src "$lib" --ro-overlay "$sys" \
  xvfb-run -a dbus-run-session -- python3 "${probe[@]}"
