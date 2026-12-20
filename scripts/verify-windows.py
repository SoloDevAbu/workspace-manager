"""Install the downloaded NSIS artifact and verify its application payload."""
from hashlib import file_digest
from pathlib import Path
import os
import subprocess


def digest(path):
    with path.open("rb") as binary:
        return file_digest(binary, "sha256").hexdigest()


def verify():
    installer, = Path("downloaded").glob("*.exe")
    expected = digest(Path("src-tauri/target/debug/workspace-manager.exe"))
    # Exercise normal per-user installation in the disposable CI account.
    dest = Path(os.environ["LOCALAPPDATA"]) / "Workspace Manager"
    if dest.exists():
        raise RuntimeError("Expected a clean runner without an existing install")
    result = subprocess.run([str(installer.resolve()), "/S"], timeout=120)
    files = list(dest.glob("*.exe"))
    names = [p.name for p in files]
    print(f"::notice::NSIS exit {result.returncode}, installed executables {names}")
    result.check_returncode()
    matches = [p for p in files if digest(p) == expected]
    if len(matches) != 1:
        raise RuntimeError(f"No unique match for tested binary in {names}")
    check = subprocess.run([str(matches[0]), "--smoke"], capture_output=True,
                           text=True, timeout=30, check=True)
    if "WORKSPACE_SMOKE_OK" not in check.stdout:
        raise RuntimeError("Installed WebView did not complete navigation")


if __name__ == "__main__":
    try:
        verify()
    except Exception as error:
        print(f"::error::Installer verification failed: {error}")
        raise
