"""Bounded, aggregate-only sampling for the isolated debug WebView."""
from concurrent.futures import ThreadPoolExecutor
from statistics import median
from subprocess import PIPE, CompletedProcess
from time import monotonic

import psutil


def startup(output, label):
    marks = {name: int(value) / 1000 for name, value in
             (line.split() for line in output.splitlines() if line.startswith("AUDIT_"))}
    values = [round(marks["AUDIT_" + key], 2)
              for key in ("WEBVIEW", "HEALTH", "SQL", "LOAD", "RENDER")]
    print(f"::notice::{label} ms [window ready, health entry, SQLite, records, React] {values}, "
          f"context and builder {marks['AUDIT_BUILDER']:.2f} ms")


def children_rss(process):
    try:
        children = process.children(recursive=True)
        if children:
            return round(sum(child.memory_info().rss for child in children) / 2**20, 2)
    except psutil.Error:
        pass
    return None


def sample(process):
    try:
        cpu = process.cpu_times()
        count = process.num_handles() if hasattr(process, "num_handles") else process.num_fds()
        return (monotonic(), cpu.user + cpu.system,
                round(process.memory_info().rss / 2**20, 2), count, children_rss(process))
    except psutil.Error:
        return None


def restart(command, env):
    checkpoints, lines, idle = [], [], []
    soak = min(3600, max(0, int(env.get("WM_TRAY_SOAK_SECONDS") or 0))) if "WM_ACCESS_PROBE" in env else 0

    def collect():
        for line in process.stdout:
            lines.append(line)
            if line.strip() == "ACCESS_IDLE":
                idle.append(sample(process))
            if "WM_ACCESS_PROBE" in env and line.strip() == "ACCESS_HIDDEN":
                # Only the singleton should retain the isolated tray and database.
                with psutil.Popen(command, stdout=PIPE, text=True, env=env) as second:
                    try:
                        output, _ = second.communicate(timeout=5)
                        if second.returncode or "AUDIT_SQL" in output:
                            raise SystemExit("::error::Unexpected second instance")
                    finally:
                        if second.is_running():
                            second.kill()
            if line.startswith(("RESTORE_RESULT ", "ACCESS_READY ")):
                checkpoints.append(sample(process))

    with ThreadPoolExecutor(max_workers=1) as pool:
        process = psutil.Popen(command, stdout=PIPE, text=True, env=env)
        try:
            reader = pool.submit(collect)
            process.wait(timeout=30 + soak)
            reader.result(timeout=3)
        finally:
            if process.is_running():
                process.kill()
                process.wait(timeout=5)
            process.stdout.close()
    text = "".join(lines)
    startup(text, "Reopen")
    if "WM_ACCESS_PROBE" in env:
        samples = [int(line.split()[-1]) / 1000 for line in lines if line.startswith("ACCESS_READY ")]
        if soak:
            if len(idle) != 2 or not all(idle):
                raise SystemExit("::error::Hidden tray samples missing")
            a, b = idle
            cpu = 100 * (b[1] - a[1]) / (b[0] - a[0])
            print(f"::notice::Hidden tray {soak}s host MiB, handles or FDs, children MiB "
                  f"{a[2:]} to {b[2:]}, host CPU {cpu:.2f}%")
            if cpu > 25 or b[2] > 300:
                raise SystemExit("::error::Hidden host exceeded idle thresholds")
        if len(samples) != 21:
            raise SystemExit(f"::error::Only {len(samples)} switcher opens completed")
        print(f"::notice::Shortcut dispatch to switcher frame ms cold {samples[0]}, "
              f"warm median {median(samples[1:]):.2f}, max {max(samples[1:])}")
        show = [int(line.split()[-1]) / 1000 for line in lines if line.startswith("ACCESS_SHOW ")]
        if len(show) == len(samples):
            slow = max(range(1, len(samples)), key=samples.__getitem__)
            print(f"::notice::Quick host open through focus ms warm median {median(show[1:]):.2f}, "
                  f"host portion of slowest warm sample {show[slow]:.2f}")
        valid = [row for row in checkpoints[1:] if row]
        if len(valid) > 1:
            print(f"::notice::Switcher host MiB, handles or FDs, children MiB {valid[0][2:]} to {valid[-1][2:]}")
    if "WM_PROBE_PID" in env and "PROBE_LIMITED" not in text.splitlines():
        samples = [[int(line.split()[-1]) for line in lines if line.startswith(key)]
                   for key in ("AUDIT_SCAN ", "AUDIT_SAVE ", "RESTORE_RESULT ")]
        if any(len(group) != 12 for group in samples):
            raise SystemExit("::error::Expected twelve controlled capture and restore cycles")
        for label, part in (("early", slice(0, 4)), ("late", slice(-4, None))):
            print(f"::notice::{label} median [scan us, save us, restore ms] "
                  f"{[median(group[part]) for group in samples]}")
        valid = [row for row in checkpoints if row]
        if len(valid) >= 2:
            a, b = valid[0], valid[-1]
            print(f"::notice::{len(valid)} samples [host MiB, handles or FDs, children MiB] "
                  f"{a[2:]} to {b[2:]}, active host CPU {100*(b[1]-a[1])/(b[0]-a[0]):.1f}%")
        else:
            print("::notice::Active resource counters unavailable")
    return CompletedProcess(command, process.returncode, text)
