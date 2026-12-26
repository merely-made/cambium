#!/usr/bin/env python3
"""The component catalog, operated through what its window answers to NSAccessibility.

    macos-catalog-receipt.py <catalog> [<folder for the results>]

The catalog does that itself (`--operate`), because another process needs a permission that only a
person can give. It is opened as an app, the way the Finder does it: nothing in it would have the
focus otherwise, because a program that is started from a shell doesn't get the keyboard. For some
seconds its window takes the keyboard from whatever has it."""

import json
import pathlib
import plistlib
import shutil
import subprocess
import sys
import tempfile

NAME = "cambium-catalog-receipt"


def bundle(catalog, folder):
    contents = pathlib.Path(folder, f"{NAME}.app", "Contents")
    programs = contents / "MacOS"
    programs.mkdir(parents=True)
    shutil.copy(catalog, programs / NAME)
    about = {"CFBundleExecutable": NAME, "CFBundleIdentifier": f"org.{NAME}", "CFBundlePackageType": "APPL"}
    contents.joinpath("Info.plist").write_bytes(plistlib.dumps(about))
    return contents.parent


def run(catalog, out):
    with tempfile.TemporaryDirectory(prefix=f"{NAME}-") as folder:
        app, log = bundle(catalog, folder), pathlib.Path(folder, "log")
        log.touch()
        opened = ["open", "-n", "-W", "--stdout", log, "--stderr", log, app, "--args", "--operate"]
        try:
            subprocess.run(opened, check=True, timeout=120)
        except subprocess.TimeoutExpired:
            subprocess.run(["pkill", "-f", str(app)], check=False)
            print("the catalog did not come to its end")
        said = log.read_text(encoding="utf-8", errors="replace").splitlines()
    results = [
        {"check": line[5:], "passed": line.startswith("ok ")} for line in said if line.startswith(("ok   ", "FAIL "))
    ]
    whole = any(line.endswith(" passed") for line in said)
    print("\n".join(said if not whole else [line for line in said if line.startswith(("ok   ", "FAIL "))]))
    passed = sum(result["passed"] for result in results)
    print(f"{passed} of {len(results)} passed")
    if out:
        pathlib.Path(out).mkdir(parents=True, exist_ok=True)
        pathlib.Path(out, "macos-catalog.json").write_text(json.dumps(results, indent=2), encoding="utf-8")
    return 0 if whole and passed == len(results) else 1


if __name__ == "__main__":
    sys.exit(run(sys.argv[1], sys.argv[2] if len(sys.argv) > 2 else None))
