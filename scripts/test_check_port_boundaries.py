# Copyright 2026 Mark Alan Boykin
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
# SPDX-License-Identifier: MPL-2.0

"""Exercise the boundary with Cargo metadata, without a sibling checkout."""

import json
from pathlib import Path
import subprocess
import tempfile
import unittest

from check_port_boundaries import violations


GRAPH = "https://github.com/merely-made/graphshell"


class BoundaryTests(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.root = Path(directory.name).resolve()
        self.checkout = self.root / "renamed-checkout"
        self.checkout.mkdir()
        # A linked worktree has a .git file rather than a directory.
        (self.checkout / ".git").touch()
        for workspace in (self.checkout, self.checkout / "host"):
            workspace.mkdir(exist_ok=True)
            (workspace / "Cargo.toml").write_text(
                '[workspace]\nmembers = ["crates/*"]\n'
                f'[workspace.package]\nrepository = "{GRAPH}"\n',
                encoding="utf-8",
            )

    def test_aliased_path_without_package_repository(self):
        consumer = self.root / "consumer"
        consumer.mkdir()
        (consumer / "lib.rs").touch()
        deps = []
        for name, directory in (
            ("contract", self.checkout / "crates"),
            ("mod-targets", self.checkout / "host/crates"),
            ("unrelated", self.root / "other/host/crates"),
        ):
            package = directory / name
            package.mkdir(parents=True)
            (package / "lib.rs").touch()
            (package / "Cargo.toml").write_text(
                f'[package]\nname = "{name}"\nversion = "0.1.0"\n[lib]\npath = "lib.rs"\n',
                encoding="utf-8",
            )
            path = package.relative_to(self.root).as_posix()
            deps.append(f'alias-{name} = {{ package = "{name}", path = "../{path}" }}')
        (consumer / "Cargo.toml").write_text(
            '[workspace]\n[package]\nname = "consumer"\nversion = "0.1.0"\n'
            '[lib]\npath = "lib.rs"\n[dependencies]\n' + "\n".join(deps),
            encoding="utf-8",
        )
        result = subprocess.check_output(
            ["cargo", "metadata", "--offline", "--all-features", "--format-version", "1"],
            cwd=consumer,
        )
        metadata = json.loads(result)
        self.assertEqual(len(metadata["packages"]), 4)
        self.assertTrue(all(p["repository"] is None for p in metadata["packages"]))
        forbidden = self.checkout / "host/crates/mod-targets/Cargo.toml"
        self.assertEqual(
            list(violations(metadata)),
            [f"mod-targets is not a Graphshell contract: {forbidden}"],
        )

    def test_git_packages_are_relative_to_the_checkout_not_the_nearest_crates(self):
        packages = [
            dict(
                id=name,
                name=name,
                manifest_path=str(self.checkout / path / "Cargo.toml"),
                source=f"git+{GRAPH}.git?branch=main#abc",
            )
            for name, path in (("curation", "crates/curation"), ("incipit", "host/crates/incipit"))
        ]
        metadata = dict(workspace_root=str(self.root), workspace_members=[], packages=packages)
        errors = list(violations(metadata))
        self.assertEqual(len(errors), 1)
        self.assertIn("incipit is not a Graphshell contract", errors[0])


if __name__ == "__main__":
    unittest.main()
