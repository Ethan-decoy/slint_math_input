#!/usr/bin/env python3
"""Run portable contributor checks from the checkout that owns this script."""
import argparse
from datetime import date
import os
from pathlib import Path
import re
import subprocess
import sys
import tomllib

ROOT = Path(__file__).resolve().parents[1]


def check_metadata(root: Path) -> dict:
    """Match the manifest, lockfile, bilingual status and most recent changelog entry."""
    package = tomllib.loads((root / "Cargo.toml").read_text("utf-8"))["package"]
    version = package["version"]
    locked = tomllib.loads((root / "Cargo.lock").read_text("utf-8"))["package"]
    if [p["version"] for p in locked if p["name"] == package["name"] and "source" not in p] != [version]:
        raise ValueError(f"Cargo.lock must include {package['name']} {version}")
    for name in ("README.md", "readme_zh.md"):
        text = (root / name).read_text("utf-8")
        status = text.split("\n## ", 2)[1] if "\n## " in text else ""
        if f"`{version}`" not in status:
            raise ValueError(f"Update {name} status for {version}")

    changelog = (root / "CHANGELOG.md").read_text("utf-8")
    entries = re.findall(r"^## \[([^]]+)\](.*)$", changelog, re.MULTILINE)
    if len(entries) < 2 or entries[0] != ("Unreleased", "") or entries[1][0] != version:
        raise ValueError(f"Expected Unreleased followed by {version} in CHANGELOG.md")
    if len(entries) != len({name for name, _ in entries}):
        raise ValueError("Duplicate version heading in CHANGELOG.md")
    released = date.fromisoformat(entries[1][1].removeprefix(" - "))
    if entries[1][1] != f" - {released.isoformat()}":
        raise ValueError("Date the current changelog entry with YYYY-MM-DD")
    repo = package["repository"]
    if f"[Unreleased]: {repo}/compare/v{version}...HEAD" not in changelog.splitlines():
        raise ValueError("Update the Unreleased comparison link")
    if len(entries) > 2:
        previous = entries[2][0]
        if f"[{version}]: {repo}/compare/v{previous}...v{version}" not in changelog.splitlines():
            raise ValueError(f"Update the {version} comparison link")
    return package


def run_checks(profile, offline):
    package = check_metadata(ROOT)
    print(f"Checking {package['name']} {package['version']} ({profile})", flush=True)
    if profile == "metadata":
        return
    env = os.environ.copy()
    env["SLINT_FONT_PATH"] = str(ROOT / "tests/fixtures/noto_sans_cjk_test.otf")
    env["RUSTDOCFLAGS"] = (env.get("RUSTDOCFLAGS", "") + " -D warnings").strip()
    if offline:
        env["CARGO_NET_OFFLINE"] = "true"

    def run(*args):
        print("+", *args, flush=True)
        subprocess.run(args, cwd=ROOT, env=env, check=True)

    run(sys.executable, "tools/generate_catalog.py", "--check")
    run("cargo", "fmt", "--all", "--", "--check")
    if profile == "all":
        run(sys.executable, "-m", "unittest", "discover", "-s", "tools")
        if (ROOT / ".git").exists():
            run(sys.executable, "tools/check_commits.py", "--all")
    if profile != "quick":
        run("cargo", "clippy", "--locked", "--all-targets", "--all-features", "--", "-D", "warnings")
    run("cargo", "test", "--locked", "--no-default-features")
    if profile == "quick":
        return
    run("cargo", "test", "--locked", "--no-default-features", "--features", "slint-ui")
    if profile == "all":
        run("cargo", "test", "--locked", "--all-features")
    run("cargo", "doc", "--locked", "--no-deps")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("profile", choices=("quick", "quality", "all", "metadata"), default="all", nargs="?")
    parser.add_argument("--offline", action="store_true")
    args = parser.parse_args()
    try:
        run_checks(args.profile, args.offline)
    except (KeyError, ValueError, OSError, subprocess.CalledProcessError) as exc:
        sys.exit(f"Check failed: {exc}")
