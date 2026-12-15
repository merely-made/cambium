#!/usr/bin/env python3

# Copyright 2026 Mark Alan Boykin
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
# SPDX-License-Identifier: MPL-2.0

"""Check toolkit, port and Graphshell dependencies in the resolved Cambium tree."""

from __future__ import annotations

import json
from collections.abc import Iterator
from functools import cache
from pathlib import Path
import subprocess
import sys
import tomllib
from urllib.parse import urlsplit


ROOT = Path(__file__).resolve().parents[1]
GRAPH = "github.com/merely-made/graphshell"
DOCUMENT_STACK_PACKAGES = {
    "inker", "document-canvas", "mere-lanes", "nematic", "fleece",
    "mere-pageload", "mere-fetch", "knot-editor-host",
}


def is_graphshell(url: str | None) -> bool:
    source = urlsplit((url or "").removeprefix("git+"))
    name = source.path.rstrip("/").removesuffix(".git")
    return f"{source.hostname}{name}".lower() == GRAPH


@cache
def workspace_is_graphshell(directory: Path) -> bool:
    manifest = directory / "Cargo.toml"
    if not manifest.is_file():
        return False
    with manifest.open("rb") as file:
        workspace = tomllib.load(file).get("workspace", {})
    return is_graphshell(workspace.get("package", {}).get("repository"))


def belongs_to_graphshell(package: dict, manifest: Path) -> bool:
    if package["source"]:
        return is_graphshell(package["source"])
    if is_graphshell(package.get("repository")):
        return True
    # Cargo reports neither source nor repository for a path dependency
    # whose package does not inherit workspace.package.repository. Check its
    # enclosing workspaces, stopping at the checkout even in a worktree.
    for directory in manifest.parents:
        if workspace_is_graphshell(directory):
            return True
        if (directory / ".git").exists():
            break
    return False


def violations(metadata: dict) -> Iterator[str]:
    root = Path(metadata["workspace_root"]).resolve()
    members = set(metadata["workspace_members"])
    for package in metadata["packages"]:
        name = package["name"]
        manifest = Path(package["manifest_path"]).resolve()
        if belongs_to_graphshell(package, manifest):
            # host/crates/ is not the contract workspace. Check the resolved
            # package path from the checkout root, not a substring or an alias.
            checkout = next((p for p in manifest.parents if (p / ".git").exists()), None)
            if not checkout or not manifest.is_relative_to(checkout / "crates"):
                yield f"{name} is not a Graphshell contract: {manifest}"
        if package["id"] not in members or not manifest.is_relative_to(root / "crates"):
            continue
        # Only the toolkit has the document-stack restriction. Uxtree and
        # the product ports have their own legitimate Inker dependencies.
        toolkit = manifest.is_relative_to(root / "crates/cambium")
        for dep in package["dependencies"]:
            if dep.get("path") and Path(dep["path"]).resolve().is_relative_to(root / "ports"):
                yield f"{name} depends on port {dep['name']}"
            if (
                toolkit
                and dep["kind"] is None
                and not dep["optional"]
                and dep["name"] in DOCUMENT_STACK_PACKAGES
            ):
                yield f"toolkit crate {name} links the document stack: {dep['name']}"


def main() -> int:
    result = subprocess.run(
        ["cargo", "metadata", "--format-version", "1", "--all-features"],
        cwd=ROOT, stdout=subprocess.PIPE, check=True,
    )
    metadata = json.loads(result.stdout)
    failures = list(violations(metadata))
    if failures:
        print("\n".join(failures), file=sys.stderr)
        return 1
    print(f"Cambium boundaries passed ({len(metadata['workspace_members'])} members)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
