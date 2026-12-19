"""Prepare the CLI build for a release without publishing workspace crates."""
import re
import subprocess
import sys
import tomllib
from pathlib import Path

VERSION = re.compile(r"v(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)")


def bump(kind, tags):
    parts = [
        tuple(map(int, match.groups()))
        for tag in tags
        if (match := VERSION.fullmatch(tag))
    ]
    major, minor, patch = max(parts, default=(0, 0, 0))
    return {
        "major": f"{major + 1}.0.0",
        "minor": f"{major}.{minor + 1}.0",
        "patch": f"{major}.{minor}.{patch + 1}",
    }[kind]


def stamp(root, version):
    if not VERSION.fullmatch("v" + version):
        raise ValueError("expected canonical release version")
    manifest = root / "Cargo.toml"
    source = manifest.read_text()
    workspace = tomllib.loads(source)["workspace"]
    original = workspace["package"]["version"]
    prefix = '[workspace.package]\nversion = "'
    old = prefix + original + '"'
    if source.count(old) != 1:
        raise ValueError("workspace version format changed")
    source = source.replace(old, prefix + version + '"', 1)
    for name, dep in workspace["dependencies"].items():
        if isinstance(dep, dict) and "path" in dep:
            line = f'{name} = {{ path = "{dep["path"]}", version = "={original}" }}'
            if source.count(line) != 1:
                raise ValueError(f"workspace dependency pin format changed: {name}")
            source = source.replace(line, line.replace(f'"={original}"', f'"={version}"'), 1)
    manifest.write_text(source)
    lock = root / "Cargo.lock"
    locktext = lock.read_text()
    for member in workspace["members"]:
        package = tomllib.loads((root / member / "Cargo.toml").read_text())["package"]
        if package["version"] != {"workspace": True}:
            raise ValueError(f"unexpected version for {member}")
        prefix = f'[[package]]\nname = "{package["name"]}"\nversion = "'
        old = prefix + original + '"'
        if locktext.count(old) != 1:
            raise ValueError(f"ambiguous lock version for {member}")
        locktext = locktext.replace(old, prefix + version + '"', 1)
    lock.write_text(locktext)


if __name__ == "__main__":
    if sys.argv[1] == "next":
        tags = subprocess.check_output(["git", "tag", "--merged", "HEAD"], text=True)
        print(bump(sys.argv[2], tags.splitlines()))
    elif sys.argv[1] == "stamp":
        stamp(Path.cwd(), sys.argv[2])
    else:
        raise SystemExit("expected next or stamp")
