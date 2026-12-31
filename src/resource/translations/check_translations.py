#!/usr/bin/env python3
"""Checks that all translations are complete and consistent.

Usage: check_translations.py [--lupdate]

With --lupdate, strings added to the source code but missing in the translation
files are reported as well. Unused strings are only warnings. The lupdate tool
has to be in PATH.
"""

import argparse
import re
import shutil
import subprocess
import sys
import tempfile
import xml.etree.ElementTree as ElementTree
from pathlib import Path

TRANSLATIONS = Path(__file__).resolve().parent
SOURCES = TRANSLATIONS.parent.parent
SOURCE_LANGUAGE = "en_US"
PREFIX = "VookiImageViewer_"


def load(path):
    messages = {}
    for context in ElementTree.parse(path).getroot().iter("context"):
        for message in context.iter("message"):
            translation = message.find("translation")
            kind = translation.get("type") if translation is not None else "unfinished"
            if kind in ("vanished", "obsolete"):
                continue
            text = "" if translation is None else "".join(translation.itertext())
            key = (context.findtext("name"), message.findtext("source"), message.findtext("comment") or "")
            messages[key] = (kind, text)
    return messages


def placeholders(text):
    return sorted(re.findall(r"%L?\d+", text))


def edge_spaces(text):
    return text[:1].isspace(), text[-1:].isspace()


def check_message(source, kind, text):
    if kind == "unfinished" or not text.strip():
        return "missing translation"
    if placeholders(source) != placeholders(text):
        return f"different placeholders in '{text}'"
    if source.count("&") != text.count("&"):
        return f"different keyboard mnemonics in '{text}'"
    if source.endswith("...") != text.endswith("..."):
        return f"different ellipsis in '{text}'"
    if edge_spaces(source) != edge_spaces(text):
        return f"different leading or trailing space in '{text}'"
    return None


def strings_from_sources():
    lupdate = shutil.which("lupdate")
    if lupdate is None:
        sys.exit("error: lupdate was not found in PATH")
    with tempfile.TemporaryDirectory() as directory:
        output = Path(directory) / "current.ts"
        subprocess.run([lupdate, "-silent", "-recursive", str(SOURCES), "-ts", str(output)], check=True)
        return set(load(output))


def main():
    parser = argparse.ArgumentParser(description="Checks the translations.")
    parser.add_argument("--lupdate", action="store_true", help="check the source code by lupdate from PATH")
    arguments = parser.parse_args()

    reference = set(load(TRANSLATIONS / f"{PREFIX}{SOURCE_LANGUAGE}.ts"))
    expected = set(reference)
    errors = []

    if arguments.lupdate:
        used = strings_from_sources()
        expected |= used
        for key in sorted(reference - used):
            print(f"warning: [{key[0]}] '{key[1]}': not found in the source code")

    files = sorted(TRANSLATIONS.glob(f"{PREFIX}*.ts"))
    for path in files:
        messages = load(path)
        errors += [f"{path.name}: [{key[0]}] '{key[1]}': missing in the file" for key in sorted(expected - set(messages))]
        errors += [f"{path.name}: [{key[0]}] '{key[1]}': missing in the {SOURCE_LANGUAGE} file" for key in sorted(set(messages) - expected)]
        if path.stem == PREFIX + SOURCE_LANGUAGE:
            continue
        for key, (kind, text) in messages.items():
            problem = check_message(key[1], kind, text)
            if problem:
                errors.append(f"{path.name}: [{key[0]}] '{key[1]}': {problem}")

    print("\n".join(errors))
    print(f"{len(files)} files, {len(expected)} strings, {len(errors)} errors")
    return 1 if errors or not files else 0


if __name__ == "__main__":
    sys.exit(main())
