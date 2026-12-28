#!/usr/bin/env python3
"""Collect the licence texts of the Rust crates inside a binary.

    collect.py --manifest Cargo.toml -p stesura --features cards,chapter-notes,covers,focus-mode,footnotes,goals,litrpg,more-exports,page-views,pen-names,poetry,screenplay,vim-keys OUTPUT
    collect.py --check ... OUTPUT      fail when OUTPUT is not what would be written

The crates are those `cargo tree` links on the two architectures of the Flatpak, so
build scripts and development tools stay out. Each distinct text is written once,
after the crates it comes from. The output depends only on the lock file.
"""
import argparse
import json
import pathlib
import subprocess
import sys

TARGETS = ("x86_64-unknown-linux-gnu", "aarch64-unknown-linux-gnu")
# File names, in capitals, that hold a licence, a copyright notice or a list of authors.
NAMES = ("LICENSE", "LICENCE", "COPYING", "COPYRIGHT", "NOTICE", "UNLICENSE", "AUTHORS")
RULE = "=" * 80


def cargo(manifest, *arguments):
    command = ["cargo", *arguments, "--locked", "--manifest-path", str(manifest)]
    return subprocess.run(command, check=True, capture_output=True, text=True).stdout


def linked_crates(manifest, package, features, targets):
    """The `(name, version)` pairs that end up in the binary."""
    options = ["-p", package, "-e", "normal", "--prefix", "none", "--format", "{p}"]
    if features:
        options += ["--features", features]
    found = set()
    for target in targets:
        for line in cargo(manifest, "tree", *options, "--target", target).splitlines():
            if line.strip():
                name, version = line.split()[:2]
                found.add((name, version.removeprefix("v")))
    return found


def licence_files(folder):
    """The licence files of a folder: directly in it, or in a folder named for them."""
    for path in sorted(folder.iterdir()):
        if not path.name.upper().startswith(NAMES):
            continue
        yield from (p for p in sorted(path.rglob("*")) if p.is_file()) if path.is_dir() else [path]


def collect(manifest, package, features, targets, bundled):
    wanted = linked_crates(manifest, package, features, targets)
    # Without its features, the metadata leaves out the optional dependencies.
    chosen = ["--all-features"] if features else []
    metadata = json.loads(cargo(manifest, "metadata", "--format-version", "1", *chosen))
    missing = wanted - {(p["name"], p["version"]) for p in metadata["packages"]}
    if missing:
        sys.exit(f"linked, but not in the metadata of cargo: {sorted(missing)}")
    crates, texts, silent = [], {}, []
    for entry in sorted(metadata["packages"], key=lambda p: (p["name"], p["version"])):
        # A package without a source is the project itself: its licence is LICENSE.
        linked = (entry["name"], entry["version"]) in wanted or entry["name"] in bundled
        if not linked or entry["source"] is None:
            continue
        label = f"{entry['name']} {entry['version']}"
        crates.append(f"{label} | {entry['license'] or 'see its text'} | {entry['repository'] or 'no address stated'}")
        found = False
        folder = pathlib.Path(entry["manifest_path"]).parent
        files = list(licence_files(folder))
        # The C library that such a crate builds is in a folder of its own.
        for inner in sorted(p for p in folder.iterdir() if p.is_dir() and entry["name"] in bundled):
            files += licence_files(inner)
        for path in files:
            text = path.read_bytes().decode("utf-8", "replace").replace("\r\n", "\n").strip()
            text = "\n".join(line.rstrip() for line in text.splitlines())
            if text:
                texts.setdefault(text, []).append(label)
                found = True
        if not found:
            silent.append(label)
    parts = [
        f"Rust crates inside {package}, with their licence and source address",
        "",
        *crates,
    ]
    if silent:
        parts += ["", "These crates ship no licence file; the licence they declare is above:", *silent]
    for text, owners in sorted(texts.items(), key=lambda item: (item[1][0], item[0])):
        parts += ["", RULE, *dict.fromkeys(owners), RULE, "", text]
    return "\n".join(parts) + "\n"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--manifest", type=pathlib.Path, required=True)
    parser.add_argument("-p", "--package", required=True)
    parser.add_argument("--features", default="")
    parser.add_argument("--target", action="append", help="in place of the two of the Flatpak")
    parser.add_argument("--bundled", action="append", default=[], metavar="CRATE",
                        help="a build crate that carries the source of a linked C library")
    parser.add_argument("--check", action="store_true")
    parser.add_argument("output", type=pathlib.Path)
    options = parser.parse_args()
    targets = options.target or TARGETS
    text = collect(options.manifest, options.package, options.features, targets, options.bundled)
    if not options.check:
        options.output.write_text(text)
    elif text != options.output.read_text():
        sys.exit(f"{options.output} is out of date: run data/licenses/collect.py again")


if __name__ == "__main__":
    main()
