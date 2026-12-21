"""Provide real, disposable windows only for the untimed native test launch."""
from concurrent.futures import ThreadPoolExecutor
from contextlib import contextmanager
from pathlib import Path
import plistlib
import subprocess
import sys


def fixture(directory):
    sources = Path(__file__).parent / "fixtures"
    if sys.platform == "win32":
        script = (sources / "windows.ps1").read_text()
        return ["powershell.exe", "-NoProfile", "-NonInteractive", "-STA", "-Command", script]
    contents = Path(directory) / "DetectionFixture.app" / "Contents"
    binary = contents / "MacOS" / "DetectionFixture"
    binary.parent.mkdir(parents=True)
    (contents / "Info.plist").write_bytes(plistlib.dumps({
        "CFBundleExecutable": binary.name,
        "CFBundleIdentifier": "org.example.detectionfixture",
        "CFBundleName": binary.name,
        "CFBundlePackageType": "APPL",
    }))
    subprocess.run(["swiftc", str(sources / "macos.swift"), "-o", str(binary)],
                   check=True, timeout=120)
    return [str(binary)]


@contextmanager
def controlled_windows(directory):
    if sys.platform not in ("darwin", "win32"):
        yield {}
        return
    with ThreadPoolExecutor(max_workers=1) as pool:
        process = subprocess.Popen(fixture(directory), stdout=subprocess.PIPE, text=True)
        try:
            if pool.submit(process.stdout.readline).result(timeout=20).strip() != "READY":
                raise RuntimeError("Test windows did not become ready")
            yield {"WM_PROBE_PID": str(process.pid)}
        finally:
            process.kill()
            process.wait(timeout=10)
