"""Offline release-candidate checks. No signing, publishing or installer uploads."""
from contextlib import closing
import csv
from hashlib import file_digest, sha256
import json
import os
from pathlib import Path
import plistlib
import sqlite3
import subprocess
import sys
from tempfile import TemporaryDirectory
from time import monotonic, sleep
import tomllib

ROOT = Path(__file__).resolve().parents[1]
NATIVE = ROOT / "src-tauri"
BUILD = NATIVE / "target/release"
APP_ID = "com.solodevabu.workspacemanager"
NOTICES = {"../docs/native-notices.txt": "notices/native.txt",
           "../docs/frontend-notices.txt": "notices/frontend.txt"}


def require(condition, message):
    if not condition:
        raise ValueError(message)


def check():
    config = json.loads((NATIVE / "tauri.conf.json").read_text())
    package = json.loads((ROOT / "package.json").read_text())
    cargo = tomllib.loads((NATIVE / "Cargo.toml").read_text())
    lock = tomllib.loads((NATIVE / "Cargo.lock").read_text())["package"]
    app, = [p for p in lock if p["name"] == package["name"]]
    version = config["version"]
    require(version == package["version"] == cargo["package"]["version"] == app["version"],
            "Candidate versions disagree")
    require(package["private"] and cargo["package"]["publish"] is False, "Package publishing enabled")
    require(config["identifier"] == APP_ID, "Changed profile identifier")
    require(config["build"]["frontendDist"] == "../dist", "Expected embedded assets")
    security = config["app"]["security"]
    require(security["capabilities"] == [
        {"identifier": "main-local", "windows": ["main"], "permissions": []}
    ], "Review changed capabilities")
    require(not security.get("dangerousDisableAssetCspModification"), "CSP injection disabled")
    csp = {k: values for k, *values in map(str.split, security["csp"].split(";"))}
    require(csp == {"default-src": ["'self'"], "connect-src": ["'self'", "ipc:", "http://ipc.localhost"],
                    "style-src": ["'self'"], "img-src": ["'self'", "data:"],
                    **{k: ["'none'"] for k in ("frame-src", "form-action", "object-src",
                                               "base-uri", "worker-src", "media-src")}},
            "Review changed production CSP")
    bundle = config["bundle"]
    require(bundle["resources"] == NOTICES, "Missing notices")
    require(not bundle.get("createUpdaterArtifacts"), "Unexpected updater payload")
    require(bundle["windows"]["allowDowngrades"] is False, "Installer downgrade guard disabled")
    native = (ROOT / "docs/native-notices.txt").read_text(encoding="utf8")
    frontend = (ROOT / "docs/frontend-notices.txt").read_text(encoding="utf8")
    require(bundle["active"] and bundle["targets"] == ["nsis", "dmg"]
            and bundle["windows"]["nsis"]["installMode"] == "currentUser",
            "Review changed installer targets or scope")
    require(cargo["profile"]["release"]["overflow-checks"]
            and cargo["profile"]["release"]["strip"], "Unexpected release profile")
    # A newly reachable package might be missing from the inventory altogether.
    # Reconcile the two target graphs and attribution before updating these digests.
    for path, expected in [
        (ROOT / "pnpm-lock.yaml", "15e63f7eb8a38e6683616d81e4f20f904510de9911a1ac970c990370ba3442ec"),
        (NATIVE / "Cargo.lock", "1ef8323a64564f5bca618f4267c22a6989e048f53bf58b77728d9d4e7df723ca"),
    ]:
        require(sha256(path.read_text(encoding="utf8").encode()).hexdigest() == expected,
                f"Refresh dependency review for {path.name}")
    locked = {(row["name"], row["version"]) for row in lock}
    with (ROOT / "docs/dependency-inventory.tsv").open(encoding="utf8") as inventory:
        rows = list(csv.DictReader(inventory, delimiter="\t"))
    for row in rows:
        name, ver = row["Package"], row["Version"]
        if row["Source"] == "Cargo":
            require((name, ver) in locked and f"\n{name} {ver} | " in native,
                    f"Check locked native notice for {name}")
        elif name in package["dependencies"] or name == "scheduler":
            require(f"{name} {ver}\n" in frontend, f"Check frontend notice for {name}")
    print(f"Workspace Manager {version} RC1 configuration verified")
    return version


def verify_notices(base):
    for source, target in NOTICES.items():
        require((NATIVE / source).read_bytes() == (base / target).read_bytes(),
                "Bundled notices differ from reviewed texts")


def boot(executable, profile, **overrides):
    # Only in a fresh profile. An optimized app must ignore debug options.
    db = profile / "local.sqlite"
    require(not db.exists(), "Refusing to use an existing desktop database")
    with TemporaryDirectory() as sandbox:
        started = monotonic()
        app = subprocess.Popen([str(executable), "--smoke"],
                               env={**os.environ, **overrides, "WM_SMOKE_DIR": sandbox},
                               stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        try:
            while app.poll() is None and monotonic() - started < 20:
                if db.is_file():
                    with closing(sqlite3.connect(db.as_uri() + "?mode=ro", uri=True, timeout=1)) as read:
                        if read.execute("PRAGMA user_version").fetchone() == (6,):
                            require(read.execute("PRAGMA quick_check").fetchone() == ("ok",),
                                    "Candidate database failed integrity check")
                            require(not read.execute("SELECT 1 FROM workspaces").fetchone(),
                                    "Unexpected workspace on first launch")
                            break
                sleep(0.1)
            else:
                raise RuntimeError("Candidate did not initialize in 20 seconds")
            elapsed = monotonic() - started
            sleep(1)
            require(app.poll() is None and not (Path(sandbox) / "smoke.sqlite").exists(),
                    "Unexpected exit or debug fixture activation")
            print(f"::notice::Optimized process to migrated database {elapsed:.3f}s")
        finally:
            if app.poll() is None:
                app.terminate()
                app.wait(timeout=10)


def verify_candidate(version):
    require(os.getenv("RUNNER_ENVIRONMENT") == "github-hosted" and os.getenv("CI") == "true",
            "Package launch requires a disposable GitHub-hosted runner")
    if sys.platform == "darwin":
        image, = (BUILD / "bundle/dmg").glob("*.dmg")
        subprocess.run(["hdiutil", "verify", image], check=True)
        with TemporaryDirectory() as mount:
            subprocess.run(["hdiutil", "attach", "-readonly", "-nobrowse", "-mountpoint", mount, image], check=True)
            try:
                bundle, = Path(mount).glob("*.app")
                contents = bundle / "Contents"
                info = plistlib.loads((contents / "Info.plist").read_bytes())
                require(info["CFBundleIdentifier"] == APP_ID and info["CFBundleShortVersionString"] == version,
                        "Unexpected app metadata")
                exe = contents / "MacOS/workspace-manager"
                subprocess.run(["lipo", exe, "-verify_arch", "arm64"], check=True)
                verify_notices(contents / "Resources")
                boot(exe, Path.home() / "Library/Application Support" / APP_ID)
            finally:
                subprocess.run(["hdiutil", "detach", mount], check=True)
    elif sys.platform == "win32":
        image, = (BUILD / "bundle/nsis").glob("*.exe")
        # Inspect without replacing the installed debug smoke fixture.
        with TemporaryDirectory() as temp:
            subprocess.run(["7z", "x", "-y", f"-o{temp}", image], check=True, timeout=90)
            exe, = Path(temp).rglob("workspace-manager.exe")
            verify_notices(exe.parent)
            original = (BUILD / exe.name).read_bytes()
            patched = original.replace(b"__TAURI_BUNDLE_TYPE_VAR_UNK", b"__TAURI_BUNDLE_TYPE_VAR_NSS", 1)
            require(patched != original and exe.read_bytes() == patched, "Candidate payload mismatch")
            boot(exe, Path(os.environ["LOCALAPPDATA"]) / APP_ID)
    else:
        raise RuntimeError("Unsupported packaging host")
    with image.open("rb") as f:
        print(f"::notice::RC1 {version} {image.stat().st_size} bytes SHA256 {file_digest(f,'sha256').hexdigest()}")


if __name__ == "__main__":
    try:
        version = check()
        if sys.argv[1:] == ["--verify-package"]:
            verify_candidate(version)
        elif sys.argv[1:] == ["--verify-linux"] and sys.platform == "linux":
            require(os.getenv("DBUS_SESSION_BUS_ADDRESS"), "Use cloud-smoke.sh --candidate")
            verify_notices(BUILD)
            with TemporaryDirectory() as home:
                data = str(Path(home) / "data")
                boot(BUILD / "workspace-manager", Path(data) / APP_ID, HOME=home,
                     XDG_DATA_HOME=data, XDG_CACHE_HOME=home + "/cache", XDG_CONFIG_HOME=home + "/config")
        elif sys.argv[1:]:
            raise SystemExit("Usage: candidate.py [--verify-package]")
    except Exception as error:
        reason = str(error) if isinstance(error, (ValueError, RuntimeError)) else type(error).__name__
        raise SystemExit(f"::error::Candidate verification failed: {reason}") from None
