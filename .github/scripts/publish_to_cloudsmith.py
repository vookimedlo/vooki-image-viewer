#!/usr/bin/env python3
"""Uploads Linux packages of a GitHub release to Cloudsmith.

The packages are taken from the release archives created by the Linux build, e.g.
debian_forky_gcc_vookiimageviewer_2025.11.30_amd64.deb.zip. Both toolchains create
packages with the same name, so only the gcc ones are published.

Packages already available on Cloudsmith are skipped, so the upload can be repeated.

Environment:
  RELEASE_TAG         release tag, e.g. v2025.11.30
  DRY_RUN             "true" only prints what would be uploaded
  GH_TOKEN            token for the GitHub CLI
  CLOUDSMITH_API_KEY  API key for the Cloudsmith CLI, not needed for the dry run
"""

import json
import os
import re
import subprocess
import sys
import tempfile
import urllib.request
import zipfile
from pathlib import Path

REPOSITORY = "michal-duda/vookiimageviewer"
API = f"https://api.cloudsmith.io/v1/packages/{REPOSITORY}/"
PAGE_SIZE = 100
TOOLCHAIN = "gcc"
ARCHITECTURES = {"deb": {"amd64", "arm64"}, "rpm": {"x86_64", "aarch64"}}
ARCHIVE = re.compile(
    rf"(?P<distribution>debian|ubuntu|fedora)_(?P<release>[a-z0-9]+)_{TOOLCHAIN}_"
    r"(?P<package>vookiimageviewer[-_].+[._](?P<architecture>amd64|arm64|x86_64|aarch64)\.(?P<format>deb|rpm))\.zip"
)


def release_archives(tag):
    command = ["gh", "release", "view", tag, "--json", "assets"]
    result = subprocess.run(command, check=True, stdout=subprocess.PIPE, text=True)
    matches = (ARCHIVE.fullmatch(asset["name"]) for asset in json.loads(result.stdout)["assets"])
    return sorted((match for match in matches if match), key=lambda match: match.string)


def check_archives(archives):
    """Every distribution has to have packages for all architectures."""
    found = {}
    for archive in archives:
        key = (archive["distribution"], archive["release"], archive["format"])
        found.setdefault(key, set()).add(archive["architecture"])
    errors = [
        f"{distribution} {release}: missing {', '.join(sorted(ARCHITECTURES[kind] - architectures))}"
        for (distribution, release, kind), architectures in sorted(found.items())
        if architectures != ARCHITECTURES[kind]
    ]
    return errors if found else ["the release does not contain any Linux packages"]


def published_packages():
    published = set()
    page = 1
    while True:
        with urllib.request.urlopen(f"{API}?page_size={PAGE_SIZE}&page={page}", timeout=60) as response:
            packages = json.load(response)
        for package in packages:
            if package["distro"] and package["distro_version"] and not package["is_sync_failed"]:
                published.add((package["distro"]["slug"], package["distro_version"]["slug"], package["filename"]))
        if len(packages) < PAGE_SIZE:
            return published
        page += 1


def upload(tag, archive):
    with tempfile.TemporaryDirectory() as directory:
        command = ["gh", "release", "download", tag, "--pattern", archive.string, "--dir", directory]
        subprocess.run(command, check=True)
        with zipfile.ZipFile(Path(directory) / archive.string) as content:
            package = content.extract(archive["package"], directory)
        target = f"{REPOSITORY}/{archive['distribution']}/{archive['release']}"
        subprocess.run(["cloudsmith", "push", archive["format"], target, package], check=True)


def main():
    tag = os.environ["RELEASE_TAG"]
    dry_run = os.environ.get("DRY_RUN") == "true"
    if not re.fullmatch(r"v\d{4}\.\d{2}\.\d{2}", tag):
        sys.exit(f"error: unexpected release tag '{tag}'")
    if not dry_run and not os.environ.get("CLOUDSMITH_API_KEY"):
        sys.exit("error: the CLOUDSMITH_API_KEY secret is not set")

    archives = release_archives(tag)
    errors = check_archives(archives)
    if errors:
        sys.exit("\n".join(f"error: {error}" for error in errors))

    published = published_packages()
    failed = 0
    for archive in archives:
        name = f"{archive['distribution']}/{archive['release']}: {archive['package']}"
        if (archive["distribution"], archive["release"], archive["package"]) in published:
            print(f"already published  {name}", flush=True)
        elif dry_run:
            print(f"would be uploaded  {name}", flush=True)
        else:
            print(f"uploading          {name}", flush=True)
            try:
                upload(tag, archive)
            except (subprocess.CalledProcessError, KeyError, zipfile.BadZipFile) as error:
                print(f"error: {name}: {error}", flush=True)
                failed += 1
    if failed:
        sys.exit(f"error: {failed} packages were not uploaded")


if __name__ == "__main__":
    main()
