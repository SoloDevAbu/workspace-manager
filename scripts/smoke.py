"""Run a debug binary with embedded assets, then sample its idle host process."""
from pathlib import Path
from subprocess import PIPE
from time import monotonic, sleep
import sys
import psutil

binary = Path("src-tauri/target/debug/workspace-manager")
if sys.platform == "win32":
    binary = binary.with_suffix(".exe")

command = [str(binary)]
cloud = sys.platform == "linux" and Path("/workspace/deps/root").is_dir()
if cloud:
    helpers = "/usr/lib/x86_64-linux-gnu/webkit2gtk-4.1"
    command = ["proot", "-b", f"/workspace/deps/root{helpers}:{helpers}", *command]

start = monotonic()
app = psutil.Popen([*command, "--smoke"], stdout=PIPE, text=True)
try:
    output, _ = app.communicate(timeout=90 if cloud else 30)
finally:
    if app.is_running():
        app.kill()
elapsed = monotonic() - start
print(f"Launch through navigation and exit: {elapsed:.3f}s")
if app.returncode != 0 or "WORKSPACE_SMOKE_OK" not in output:
    raise SystemExit(f"WebView smoke failed (exit {app.returncode}, output {output!r})")

app = psutil.Popen(command)
host = app
try:
    sleep(30 if cloud else 5)
    host = next(p for p in app.children() if p.name().startswith("workspace-manag")) if cloud else app
    cpu = host.cpu_percent(interval=3)
    rss = host.memory_info().rss / 2**20
    print(f"Host RSS {rss:.1f} MiB, CPU {cpu:.1f}%")
    if not app.is_running() or rss > 300 or cpu > 25 or elapsed > (75 if cloud else 20):
        raise SystemExit("Investigate native performance or early exit")
finally:
    if host.is_running():
        host.kill()
    app.wait(timeout=10)
