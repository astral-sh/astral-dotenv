#!/usr/bin/env -S uv run --locked --script
# /// script
# requires-python = ">=3.14"
# dependencies = ["tomlkit"]
#
# [tool.uv]
# require-build-hashes = true
# preview-features = ["build-dependency-hashes"]
# ///
"""Prepare or validate an astral-dotenv release."""

import argparse
import json
import subprocess
from pathlib import Path

import tomlkit

ROOT = Path(__file__).resolve().parent.parent


def prepare_release(version: str) -> None:
    manifest = ROOT / "Cargo.toml"
    original = manifest.read_text()
    contents = tomlkit.parse(original)
    if contents["package"]["version"] == version:
        raise SystemExit(f"Cargo.toml is already at version {version}")

    contents["package"]["version"] = version
    manifest.write_text(tomlkit.dumps(contents))
    try:
        subprocess.run(
            ["cargo", "update", "-p", "astral-dotenv", "--precise", version],
            cwd=ROOT,
            check=True,
        )
    except (OSError, subprocess.CalledProcessError) as error:
        manifest.write_text(original)
        raise SystemExit(error) from error


def validate_release(version: str) -> None:
    metadata = json.loads(
        subprocess.check_output(
            ["cargo", "metadata", "--locked", "--format-version", "1"], cwd=ROOT
        )
    )
    package = next(
        package
        for package in metadata["packages"]
        if package["id"] == metadata["resolve"]["root"]
    )
    if package["version"] != version:
        raise SystemExit(
            f"Requested version {version} does not match Cargo.toml ({package['version']})"
        )


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("version")
    parser.add_argument(
        "--validate",
        action="store_true",
        help="Check the version, lockfile, and tag without changing files",
    )
    args = parser.parse_args()
    if args.version != args.version.strip():
        parser.error("the version contains leading or trailing whitespace")

    tag = f"v{args.version}"
    if subprocess.check_output(["git", "tag", "--list", tag], cwd=ROOT):
        raise SystemExit(f"Tag {tag} already exists")

    if args.validate:
        validate_release(args.version)
    else:
        prepare_release(args.version)


if __name__ == "__main__":
    main()
