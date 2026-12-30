"""Rebuild the conservative Windows + macOS notice set from fetched locked crates.

Use only during dependency review. gh reads fixed public upstream revisions for
packages missing license files. The app and normal builds use the checked-in text.
"""
from collections import defaultdict
from pathlib import Path
from base64 import b64decode
from functools import cache
import json
import re
import subprocess

ROOT = Path(__file__).resolve().parents[1]
TARGETS = ("aarch64-apple-darwin", "x86_64-pc-windows-msvc")
UPSTREAM = {"dropbox/rust-alloc-no-stdlib", "eiz/accessibility", "madsmtm/objc2",
            "tauri-apps/tauri", "wravery/webview2-rs"}


def notice(name):
    return name.lower().startswith(("licen", "unlicense", "copying", "notice", "copyright"))


def upstream_json(endpoint):
    return json.loads(subprocess.check_output(["gh", "api", "repos/" + endpoint]))


@cache
def upstream(repo, commit):
    if repo not in UPSTREAM or not re.fullmatch("[a-f0-9]{40}", commit):
        raise ValueError("Review missing license for " + repo)
    tree = upstream_json(f"{repo}/git/trees/{commit}")["tree"]
    return [b64decode(upstream_json(repo + "/git/blobs/" + row["sha"])["content"]).decode()
            for row in tree if row["type"] == "blob" and notice(row["path"])]


def render():
    packages = {}
    for target in TARGETS:
        raw = subprocess.check_output(["cargo", "metadata", "--locked", "--offline",
            "--format-version", "1", "--filter-platform", target], cwd=ROOT / "src-tauri")
        for package in json.loads(raw)["packages"]:
            if package["source"]:
                packages[package["name"], package["version"]] = package
    groups = defaultdict(list)
    header = ["Workspace Manager — native third-party notices",
              "Includes build and test dependencies for both targets. Identical texts appear once.",
              "Unmodified package sources are available at the version-specific URLs below.",""]
    for (name, version), row in sorted(packages.items()):
        folder = Path(row["manifest_path"]).parent
        label = name + " " + version
        header.append(f"{label} | {row['license']} | https://crates.io/api/v1/crates/{name}/{version}/download")
        texts = [f.read_text(encoding="utf-8") for f in sorted(folder.iterdir())
                 if f.is_file() and notice(f.name)]
        if not texts and name == "selectors" and row["license"] == "MPL-2.0":
            mpl, = [p for (n, _), p in packages.items() if n == "cssparser"]
            texts = [(Path(mpl["manifest_path"]).parent / "LICENSE").read_text()]
        if not texts:
            commit = json.loads((folder / ".cargo_vcs_info.json").read_text())["git"]["sha1"]
            repo = row["repository"].removeprefix("https://github.com/")
            texts = upstream(repo, commit)
            header.append(f"Upstream notices https://github.com/{repo}/tree/{commit}")
        if not texts:
            raise ValueError(label)
        for text in texts:
            normalized = "\n".join(line.rstrip() for line in text.strip().splitlines())
            if normalized:
                groups[normalized].append(label)
    sections = ["\n".join(header)]
    for text, names in groups.items():
        sections.append(", ".join(names) + "\n\n" + text)
    return "\n\n".join(sections) + "\n"


if __name__ == "__main__":
    output = render()
    (ROOT / "docs/native-notices.txt").write_text(output, encoding="utf-8")
