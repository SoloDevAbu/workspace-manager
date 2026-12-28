"""Run a debug binary with embedded assets, then sample its idle host process."""
from pathlib import Path
from subprocess import PIPE, run, TimeoutExpired
from tempfile import TemporaryDirectory
import sqlite3
import json
from time import monotonic, sleep
import os
import sys
import psutil
from native_probe import controlled_windows
from resources import children_rss, restart, startup

binary = Path("src-tauri/target/debug/workspace-manager")
if sys.platform == "win32":
    binary = binary.with_suffix(".exe")

command = [str(binary)]
sandbox = TemporaryDirectory()
env = {**os.environ, "WM_SMOKE_DIR": sandbox.name}
start = monotonic()
app = psutil.Popen([*command, "--smoke"], stdout=PIPE, text=True, env=env)
try:
    output, _ = app.communicate(timeout=30)
finally:
    if app.is_running():
        app.kill()
elapsed = monotonic() - start
print(f"Launch through navigation and exit: {elapsed:.3f}s")
if app.returncode != 0 or "WORKSPACE_SMOKE_OK" not in output:
    raise SystemExit(f"WebView smoke failed (exit {app.returncode}, output {output!r})")

startup(output, "Fresh")

def stored_id():
    db = sqlite3.connect(Path(sandbox.name) / "smoke.sqlite")
    try:
        rows = db.execute("SELECT id, name, favorite FROM workspaces").fetchall()
        if len(rows) != 1 or rows[0][1:] != ("Reopened", 1):
            raise SystemExit("Smoke workspace missing")
        return rows[0][0]
    finally:
        db.close()


root = Path(sandbox.name)

def wait_marker(name):
    for _ in range(100):
        if (root / name).exists() and (root / name).stat().st_size:
            return (root / name).read_text()
        sleep(0.05)
    raise SystemExit("::error::Fixture marker missing " + name)


def restore_probe(fixture, launch, resources=False, edited=False):
    probe_env = {**env, "WM_RESTORE_FIXTURE": fixture["WM_RESTORE_FIXTURE"]}
    if not launch:
        probe_env["WM_SWITCH_TEST"] = "1"
        # Exercise a clean import, dirty restart and selective recovery on
        # the controlled scene. Later relaunch probes use the original DB.
        recovered = root / "recovered"
        if not (recovered / "smoke.sqlite").is_file():
            raise SystemExit("::error::Missing isolated recovery database")
        probe_env["WM_SMOKE_DIR"] = str(recovered)
    try:
        result = run([*command, "--smoke"], capture_output=True, text=True, env=probe_env, timeout=35)
    except TimeoutExpired as error:
        # Only fixed stages and numeric counts from the isolated fixture.
        stages = [line for line in (error.stdout or b"").decode(errors="ignore").splitlines()
                  if line.startswith("SWITCH_STAGE ")]
        if sys.platform == "darwin":
            stages.append("AppKit mini / unmini " + str([(root / name).exists() for name in ("mini", "unmini")]))
        print("::error::Fixture timeout", stages)
        raise SystemExit(1) from None
    samples = [line.split()[1:] for line in result.stdout.splitlines()
               if line.startswith("RESTORE_RESULT ")]
    if not launch:
        if "SWITCH_VERIFIED" not in result.stdout:
            raise SystemExit("::error::Controlled switch minimize and undo failed")
        if sys.platform == "darwin":
            wait_marker("mini")
            wait_marker("unmini")
        print("::notice::Recovered fixture movement, minimization and undo verified")
    expected = [["1", "1" if launch else "0", "0"], ["1", "0", "0"]]
    if resources:
        expected[0][1] = "1" if sys.platform == "win32" else "0"
    if ("WORKSPACE_SMOKE_OK" not in result.stdout or result.returncode
            or [row[:3] for row in samples[-2:]] != expected):
        print("::error::Restore verification failed, counters", samples)
        raise SystemExit(1)
    (root / "check").touch()
    stage = "edited layout" if edited else "resource" if resources else "relaunch" if launch else "move"
    geometry = wait_marker("verified")
    if geometry != "yes":
        raise SystemExit(f"::error::Independent {stage} geometry failed ({geometry})")
    if wait_marker("starts") != ("1111" if edited else "111" if resources else "11" if launch else "1"):
        raise SystemExit(f"::error::Unexpected instance count after {stage}")
    print(f"::notice::Geometry verified independently, stage={stage}, "
          f"placement {samples[-2][-2]} us, restore {samples[-2][-1]} ms, repeat {samples[-1][-1]} ms")


identity = stored_id()
if sys.platform in ("win32", "darwin"):
    with TemporaryDirectory() as probe:
        # Clone only the synthetic record. No resource is ever approved.
        source = sqlite3.connect(root / "smoke.sqlite")
        db = sqlite3.connect(Path(probe) / "smoke.sqlite")
        try:
            source.backup(db)
            keys = {"switch": "Ctrl+Alt+Shift+9", identity: "Ctrl+Alt+Shift+8"}
            access = dict(config=dict(tray=True, keys=keys), recent=[])
            db.execute("INSERT INTO preferences(key,value) VALUES('activation',?)", [json.dumps(access)])
            entry = dict(kind="Website", target="https://example.invalid/", directory="", name="Fixture",
                         enabled=True, delay=0, skip=False, code=False, new_window=False)
            db.execute("INSERT INTO resource_lists(owner,body) VALUES(?,?)", (identity, json.dumps([entry])))
            spec = dict(trigger="Startup", enabled=True, automatic=True, catchup=False, time="09:00", date="", days=31)
            db.execute("INSERT INTO automation(id,owner,spec,since) VALUES(?,?,?,0)", (identity, identity, json.dumps(spec)))
            db.commit()
        finally:
            db.close()
            source.close()
        result = restart([*command, "--smoke"], {**env, "WM_ACCESS_PROBE": "1", "WM_SMOKE_DIR": probe,
                                                "WM_RESTORE_FIXTURE": "review-only"})
        if "AUTOMATION_LISTENER_OK" not in result.stdout:
            raise SystemExit("::error::Native automation listener lifecycle failed")
        if "AUTOMATION_SESSION_SKIPPED" in result.stdout:
            print("::notice::Automation review skipped on non-interactive session")
        elif "AUTOMATION_REVIEW_OK" not in result.stdout:
            raise SystemExit("::error::Scheduled fixture did not stop at consent")
        else:
            print("::notice::Automation listener and launch consent verified")
        if result.returncode or "ACCESS_OK" not in result.stdout or "ACCESS_REVIEW_OK" not in result.stdout:
            raise SystemExit("::error::Shortcut registration, tray, switcher, review or shutdown failed")

with controlled_windows(sandbox.name) as fixture:
    reopened = restart([*command, "--smoke"], {**env, **fixture})
    if fixture:
        markers = set(reopened.stdout.splitlines())
        if "PROBE_NATIVE_OK" not in markers:
            for code in ("PROBE_APP_MISSING", "PROBE_IDENTITY_FAILED",
                         "PROBE_GEOMETRY_FAILED", "PROBE_STATE_FAILED"):
                if code in markers:
                    print(f"::error::{code}")
            raise SystemExit("Controlled native enumeration failed")
        mode = "limited" if "PROBE_LIMITED" in markers else "standard or authorized"
        print(f"::notice::Native fixture verified two windows and displays ({mode})")
    reopened.check_returncode()
    if fixture and "RECOVERY_FIXTURE_OK" not in markers:
        raise SystemExit("::error::Isolated backup and recovery did not round-trip")
    if fixture:
        print("::notice::Controlled backup, clean import and recovery reopen verified")
    if fixture and mode != "limited":
        (root / "move").touch()
        wait_marker("moved")
        restore_probe(fixture, False)
if "WORKSPACE_SMOKE_OK" not in reopened.stdout or stored_id() != identity:
    raise SystemExit("Restart persistence failed")
if fixture:
    with sqlite3.connect(Path(sandbox.name) / "smoke.sqlite") as db:
        if db.execute("SELECT workspace,apps,windows FROM snapshots").fetchall() != [(identity, 1, 1)]:
            raise SystemExit("Selective capture failed")
    db.close()
    if mode == "limited":
        check = run([*command, "--smoke"], capture_output=True, text=True, env=env, timeout=30, check=True)
        if "WORKSPACE_SMOKE_OK" not in check.stdout:
            raise SystemExit("Layout reopening failed")
        print("::notice::Placement skipped without Accessibility")
    else:
        for marker in ("check", "verified", "moved"):
            (root / marker).unlink()
        try:
            restore_probe(fixture, True)
            # Wait for the independently verified fixture to exit, then exercise
            # resource consent, app launch and capture matching together.
            sleep(0.8)
            for marker in ("check", "verified", "moved"):
                (root / marker).unlink()
            resource = dict(kind="Application", target=fixture["WM_RESTORE_FIXTURE"],
                            directory="", name="Fixture", enabled=True, delay=0,
                            skip=False, code=False, new_window=False)
            with sqlite3.connect(root / "smoke.sqlite") as db:
                db.execute("INSERT INTO resource_lists(owner,body) VALUES(?,?)",
                           (identity, json.dumps([resource, resource])))
            db.close()
            restore_probe(fixture, True, resources=True)
            print("::notice::Resource consent, single launch and captured placement verified")
            # Only the next process may restore the edited target. The previous
            # fixture still checks the original geometry after the save.
            sleep(0.8)
            for marker in ("check", "verified", "moved"):
                (root / marker).unlink()
            (root / "edited").touch()
            restore_probe(fixture, True, resources=True, edited=True)
        finally:
            (root / "quit").touch()
            sleep(0.5)
    print("::notice::Controlled capture reopened successfully")
sandbox.cleanup()
print("WORKSPACE_SMOKE_OK")
app = psutil.Popen(command)
try:
    sleep(5)
    cpu = app.cpu_percent(interval=3)
    rss = app.memory_info().rss / 2**20
    print(f"::notice::Idle child RSS MiB {children_rss(app)}")
    print(f"Host RSS {rss:.1f} MiB, CPU {cpu:.1f}%")
    if os.environ.get("GITHUB_ACTIONS") == "true":
        print(f"::notice::Launch through exit {elapsed:.3f}s, host RSS {rss:.1f} MiB, CPU {cpu:.1f}%")
    if not app.is_running() or rss > 300 or cpu > 25 or elapsed > 20:
        raise SystemExit("Investigate native performance or early exit")
finally:
    if app.is_running():
        app.kill()
    app.wait(timeout=10)
