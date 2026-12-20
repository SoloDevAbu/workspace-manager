"""Run a debug binary with embedded assets, then sample its idle host process."""
from pathlib import Path
from subprocess import PIPE
from time import monotonic, sleep
import os
import sys
import psutil

binary = Path("src-tauri/target/debug/workspace-manager")
if sys.platform == "win32":
    binary = binary.with_suffix(".exe")

command = [str(binary)]
start = monotonic()
app = psutil.Popen([*command, "--smoke"], stdout=PIPE, text=True)
try:
    output, _ = app.communicate(timeout=30)
finally:
    if app.is_running():
        app.kill()
elapsed = monotonic() - start
print(f"Launch through navigation and exit: {elapsed:.3f}s")
if app.returncode != 0 or "WORKSPACE_SMOKE_OK" not in output:
    raise SystemExit(f"WebView smoke failed (exit {app.returncode}, output {output!r})")

print("WORKSPACE_SMOKE_OK")
app = psutil.Popen(command)
try:
    sleep(5)
    cpu = app.cpu_percent(interval=3)
    rss = app.memory_info().rss / 2**20
    print(f"Host RSS {rss:.1f} MiB, CPU {cpu:.1f}%")
    if os.environ.get("GITHUB_ACTIONS") == "true":
        print(f"::notice::Launch through exit {elapsed:.3f}s, host RSS {rss:.1f} MiB, CPU {cpu:.1f}%")
    if not app.is_running() or rss > 300 or cpu > 25 or elapsed > 20:
        raise SystemExit("Investigate native performance or early exit")
finally:
    if app.is_running():
        app.kill()
    app.wait(timeout=10)
