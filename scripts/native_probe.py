"""Provide real, disposable windows only for the untimed native test launch."""
from time import sleep
from contextlib import contextmanager
from pathlib import Path
import os
import plistlib
import subprocess
import sys


def fixture(directory):
    sources = Path(__file__).parent / "fixtures"
    if sys.platform == "win32":
        compiler = Path(os.environ["WINDIR"]) / "Microsoft.NET/Framework64/v4.0.30319/csc.exe"
        binary = Path(directory).resolve() / "DetectionFixture.exe"
        subprocess.run([str(compiler), "/nologo", "/target:winexe", "/out:" + str(binary),
                        "/reference:System.Windows.Forms.dll", "/reference:System.Drawing.dll",
                        str(sources / "windows.cs")], check=True, timeout=60)
        return [str(binary)]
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
    command = fixture(directory)
    process = subprocess.Popen(command, stdout=subprocess.DEVNULL)
    try:
        for _ in range(200):
            if (Path(directory) / "ready").exists():
                break
            if process.poll() is not None:
                raise RuntimeError("Fixture exited early")
            sleep(0.1)
        else:
            raise RuntimeError("Test windows did not become ready")
        target = Path(command[0]).resolve()
        if sys.platform == "darwin":
            target = target.parents[2]
        yield {"WM_PROBE_PID": str(process.pid), "WM_RESTORE_FIXTURE": str(target)}
    finally:
        if process.poll() is None:
            (Path(directory) / "quit").touch()
        process.wait(timeout=10)
        (Path(directory) / "quit").unlink(missing_ok=True)
