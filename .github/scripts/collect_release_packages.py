#!/usr/bin/env python3
"""Collects packages built by the release workflow into a single directory.

Usage: collect_release_packages.py ARTIFACTS OUTPUT

ARTIFACTS contains a directory for every artifact of the workflow run. Linux packages are
zipped, because both toolchains create packages with the same name. publish_to_cloudsmith.py
depends on names of these archives.

It fails if any package is missing, so an incomplete release is never created.

Environment:
  RELEASE_TAG  release tag, e.g. v2025.11.30. Versions of packages have to match it and the
               signed macOS packages are required. Leave it empty for a rehearsal.
"""

import os
import re
import shutil
import sys
import zipfile
from pathlib import Path

LINUX_ARTIFACT = re.compile(
    r"(?P<distribution>debian|ubuntu|fedora)_(?P<release>[a-z0-9]+)_(?P<toolchain>gcc|clang)_"
    r"(?P<package>vookiimageviewer[-_](?P<version>.+?)(?:-\d+\.fc\d+)?[._]"
    r"(?P<architecture>amd64|arm64|x86_64|aarch64)\.(?P<format>deb|rpm))"
)
LINUX_DISTRIBUTIONS = {"debian": "deb", "ubuntu": "deb", "fedora": "rpm"}
LINUX_ARCHITECTURES = {"deb": ("amd64", "arm64"), "rpm": ("x86_64", "aarch64")}
LINUX_TOOLCHAINS = ("gcc", "clang")

WINDOWS_ARTIFACT = re.compile(
    r"VookiImageViewer-(?P<version>.+)-win64-(?P<architecture>x64|arm64)\.(?P<format>zip|7z|msi)"
)
WINDOWS_ARCHITECTURES = ("x64", "arm64")
WINDOWS_FORMATS = ("zip", "7z", "msi")

MACOS_ARTIFACT = "macos-packages"
MACOS_PACKAGES = ("VookiImageViewer.dmg", "VookiImageViewer-brew-macos.zip")


def collect_linux(artifacts, output):
    """Returns versions of the packages and a list of errors."""
    versions, found = {}, {}
    for artifact in artifacts:
        match = LINUX_ARTIFACT.fullmatch(artifact.name)
        if not match:
            continue
        name = f"{artifact.name}.zip"
        with zipfile.ZipFile(output / name, "w", zipfile.ZIP_DEFLATED) as archive:
            archive.write(artifact / match["package"], match["package"])
        versions[name] = match["version"]
        key = (match["distribution"], match["release"])
        found.setdefault(key, set()).add((match["toolchain"], match["architecture"]))

    errors = [
        f"there are no {distribution} packages"
        for distribution in LINUX_DISTRIBUTIONS
        if distribution not in {key[0] for key in found}
    ]
    for (distribution, release), builds in sorted(found.items()):
        for architecture in LINUX_ARCHITECTURES[LINUX_DISTRIBUTIONS[distribution]]:
            for toolchain in LINUX_TOOLCHAINS:
                if (toolchain, architecture) not in builds:
                    errors.append(f"the {distribution} {release} {toolchain} {architecture} package is missing")
    return versions, errors


def collect_windows(artifacts, output):
    """Returns versions of the packages and a list of errors."""
    versions, found = {}, set()
    for artifact in artifacts:
        match = WINDOWS_ARTIFACT.fullmatch(artifact.name)
        if not match:
            continue
        shutil.copyfile(artifact / artifact.name, output / artifact.name)
        versions[artifact.name] = match["version"]
        found.add((match["architecture"], match["format"]))

    errors = [
        f"the Windows {architecture} {kind} package is missing"
        for architecture in WINDOWS_ARCHITECTURES
        for kind in WINDOWS_FORMATS
        if (architecture, kind) not in found
    ]
    return versions, errors


def collect_macos(artifacts, output, required):
    """Returns a list of errors, the version has been already checked before the signing."""
    artifact = next((artifact for artifact in artifacts if artifact.name == MACOS_ARTIFACT), None)
    if artifact is None:
        if required:
            return ["signed macOS packages are missing"]
        print("macOS packages have not been signed, they are left out")
        return []
    for package in MACOS_PACKAGES:
        shutil.copyfile(artifact / package, output / package)
    return []


def main():
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    tag = os.environ.get("RELEASE_TAG", "")
    if tag and not re.fullmatch(r"v\d{4}\.\d{2}\.\d{2}", tag):
        sys.exit(f"error: unexpected release tag '{tag}'")

    artifacts = sorted(path for path in Path(sys.argv[1]).iterdir() if path.is_dir())
    output = Path(sys.argv[2])
    output.mkdir()

    linux_versions, errors = collect_linux(artifacts, output)
    windows_versions, windows_errors = collect_windows(artifacts, output)
    errors += windows_errors
    errors += collect_macos(artifacts, output, required=bool(tag))
    if tag:
        errors += [
            f"the version of {name} does not match the tag {tag}"
            for name, version in {**linux_versions, **windows_versions}.items()
            if version != tag.removeprefix("v")
        ]

    for package in sorted(output.iterdir()):
        print(f"{package.stat().st_size:>12}  {package.name}")
    if errors:
        sys.exit("\n".join(f"error: {error}" for error in errors))


if __name__ == "__main__":
    main()
