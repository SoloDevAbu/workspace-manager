"""Install the downloaded NSIS artifact and verify its application payload."""
from pathlib import Path
import os
import subprocess
from tempfile import TemporaryDirectory


def nsis_payload(binary):
    # tauri-bundler patches the first token for NSIS, then restores the
    # original build output. Require every other byte to remain identical.
    token = b"__TAURI_BUNDLE_TYPE_VAR_UNK"
    if token not in binary:
        raise ValueError("Missing Tauri bundle marker")
    return binary.replace(token, b"__TAURI_BUNDLE_TYPE_VAR_NSS", 1)


def verify():
    installer, = Path("downloaded").glob("*.exe")
    expected = nsis_payload(Path("src-tauri/target/debug/workspace-manager.exe").read_bytes())
    # Exercise normal per-user installation in the disposable CI account.
    dest = Path(os.environ["LOCALAPPDATA"]) / "Workspace Manager"
    if dest.exists():
        raise RuntimeError("Expected a clean runner without an existing install")
    result = subprocess.run([str(installer.resolve()), "/S"], timeout=120)
    files = list(dest.glob("*.exe"))
    names = [p.name for p in files]
    print(f"::notice::NSIS exit {result.returncode}, installed executables {names}")
    result.check_returncode()
    matches = [p for p in files if p.read_bytes() == expected]
    if len(matches) != 1:
        raise RuntimeError(f"No unique match for tested binary in {names}")
    with TemporaryDirectory() as temp:
        check = subprocess.run([str(matches[0]), "--smoke"], capture_output=True,
                           text=True, timeout=30, env={**os.environ, "WM_SMOKE_DIR": temp}, check=True)
    if "WORKSPACE_SMOKE_OK" not in check.stdout:
        raise RuntimeError("Installed WebView did not complete navigation")


if __name__ == "__main__":
    try:
        verify()
    except Exception as error:
        print(f"::error::Installer verification failed: {error}")
        raise
