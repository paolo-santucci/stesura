#!/usr/bin/env python3
"""Evidence comparators for the publish-offline sandbox smoke (experiment (b)).

Two subcommands, both exit 0 on pass and 1 on any mismatch:

  flagged      compares the JSON lines printed by `stesura-publish-probe spell`
               with spell-expected.json (B-SPELL-FLAG, B-SPELL-CORRECT); a
               summary with words_checked == 0 is never a pass.
  permissions  compares the output of `flatpak info --show-permissions` with
               the production manifest's finish-args (B-PERMISSIONS, FR-22).

`--self-test` runs the built-in cases and exits 0 only if every comparator
rejects what it must reject.
"""
import argparse
import json
import pathlib
import sys
import tempfile

# [Context] keys of `flatpak info --show-permissions` and the finish-arg
# prefix each one stands for; a leading "!" in a value negates it.
CONTEXT_KEYS = {
    "shared": ("--share=", "--unshare="),
    "sockets": ("--socket=", "--nosocket="),
    "devices": ("--device=", "--nodevice="),
    "features": ("--allow=", "--disallow="),
    "filesystems": ("--filesystem=", "--nofilesystem="),
    "persistent": ("--persist=", None),
}
BUS_SECTIONS = {
    "Session Bus Policy": "--{}-name=",
    "System Bus Policy": "--system-{}-name=",
}


def read_records(path):
    """Return (flagged words, summary records) from probe stdout."""
    flagged, summaries = [], []
    for number, line in enumerate(pathlib.Path(path).read_text(encoding="utf-8").splitlines(), 1):
        if not line.strip():
            continue
        try:
            record = json.loads(line)
        except json.JSONDecodeError as error:
            raise ValueError(f"line {number} is not JSON: {error}") from error
        if record.get("criterion") == "B-SPELL":
            flagged.append(record["word"])
        elif record.get("criterion") == "B-SPELL-SUMMARY":
            summaries.append(record)
    return flagged, summaries


def check_flagged(evidence, expected_json=None, fixture=None, present=(), absent=()):
    """List every way the spell evidence breaks its contract."""
    try:
        flagged, summaries = read_records(evidence)
    except (OSError, ValueError) as error:
        return [str(error)]
    if len(summaries) != 1:
        return [f"expected exactly one B-SPELL-SUMMARY record, found {len(summaries)}"]
    summary = summaries[0]
    problems = []
    metrics = summary.get("metrics", {})
    words_checked = metrics.get("words_checked", 0)
    if summary.get("result") != "pass":
        problems.append("summary result is not pass")
    if not isinstance(words_checked, int) or words_checked <= 0:
        problems.append(f"words_checked is {words_checked!r}, must be > 0")
    if metrics.get("flagged") != len(flagged):
        problems.append("summary flagged count differs from the B-SPELL lines")
    if expected_json is not None:
        expected = json.loads(pathlib.Path(expected_json).read_text(encoding="utf-8"))[fixture]
        if sorted(flagged) != sorted(expected["flagged"]):
            problems.append(f"flagged {sorted(flagged)} != expected {sorted(expected['flagged'])}")
        if words_checked != expected["words_checked"]:
            problems.append(f"words_checked {words_checked} != expected {expected['words_checked']}")
    problems += [f"{word!r} should be flagged" for word in present if word not in flagged]
    problems += [f"{word!r} must not be flagged" for word in absent if word in flagged]
    return problems


def installed_to_finish_args(text):
    """Translate `flatpak info --show-permissions` output to finish-args.

    Anything not understood becomes an "unparsed:" entry so that an
    unexpected permission can never be mistaken for the production set.
    """
    section, args = None, set()
    for raw in text.splitlines():
        line = raw.strip()
        if not line:
            continue
        if line.startswith("[") and line.endswith("]"):
            section = line[1:-1]
            continue
        key, _, value = line.partition("=")
        values = [item for item in value.split(";") if item]
        if section == "Context" and key in CONTEXT_KEYS:
            allow, deny = CONTEXT_KEYS[key]
            for item in values:
                if item.startswith("!") and deny:
                    args.add(deny + item[1:])
                else:
                    args.add(allow + item)
        elif section in BUS_SECTIONS:
            args.add(BUS_SECTIONS[section].format(value) + key)
        elif section == "Environment":
            args.add(f"--env={key}={value}")
        else:
            args.add(f"unparsed:[{section}] {line}")
    # Observed on the GitHub runner: `flatpak info --show-permissions` reports
    # a manifest's --socket=fallback-x11 as "x11;fallback-x11". The plain x11
    # entry is therefore not a separate grant while fallback-x11 is present;
    # a real extra --socket=x11 is still caught by the finish-args comparison
    # of the probe manifest in check_permissions.
    if "--socket=fallback-x11" in args:
        args.discard("--socket=x11")
    return args


def check_permissions(production_manifest, probe_manifest, installed_text):
    production = set(json.loads(pathlib.Path(production_manifest).read_text(encoding="utf-8"))["finish-args"])
    # The network came with the painted covers; the probe proves publishing without it.
    production.discard("--share=network")
    probe = set(json.loads(pathlib.Path(probe_manifest).read_text(encoding="utf-8"))["finish-args"])
    installed = installed_to_finish_args(installed_text)
    problems = []
    for label, found in (("probe manifest", probe), ("installed probe", installed)):
        for extra in sorted(found - production):
            problems.append(f"{label} has {extra}, production does not")
        for missing in sorted(production - found):
            problems.append(f"{label} lacks {missing}, production has it")
    return problems


def report(problems, label):
    for problem in problems:
        print(f"expected_spell: {label}: {problem}", file=sys.stderr)
    return 1 if problems else 0


def self_test():
    summary = (
        '{"criterion":"B-SPELL-SUMMARY","result":"pass","metrics":{"flagged":%d,"words_checked":%d}}'
    )
    cases = {}
    with tempfile.TemporaryDirectory() as directory:
        base = pathlib.Path(directory)
        expected = base / "expected.json"
        expected.write_text(json.dumps({"mixed": {"flagged": ["cancelo"], "words_checked": 15}}))

        def evidence(name, lines):
            path = base / name
            path.write_text("\n".join(lines) + "\n", encoding="utf-8")
            return path

        word = '{"criterion":"B-SPELL","word":"cancelo","start":1,"end":8}'
        good = evidence("good", [word, summary % (1, 15)])
        cases["good evidence passes"] = not check_flagged(good, expected, "mixed")
        wrong = evidence("wrong", ['{"criterion":"B-SPELL","word":"altro","start":1,"end":6}', summary % (1, 15)])
        cases["flagged list differs fails"] = bool(check_flagged(wrong, expected, "mixed"))
        zero = evidence("zero", [summary % (0, 0)])
        cases["words_checked 0 fails"] = bool(check_flagged(zero))
        none = evidence("none", [word])
        cases["missing summary fails"] = bool(check_flagged(none))
        cases["absent word flagged fails"] = bool(check_flagged(good, absent=["cancelo"]))
        cases["missing expected flag fails"] = bool(check_flagged(good, present=["Zefirolda"]))
        cases["unreadable evidence fails"] = bool(check_flagged(base / "nope"))

        production = base / "production.json"
        production.write_text(json.dumps({"finish-args": ["--socket=wayland", "--share=ipc"]}))
        probe = base / "probe.json"
        probe.write_text(json.dumps({"finish-args": ["--socket=wayland", "--share=ipc"]}))
        installed = "[Context]\nshared=ipc;\nsockets=wayland;\n"
        cases["equal permissions pass"] = not check_permissions(production, probe, installed)
        added = installed + "filesystems=home;\n"
        cases["added finish-arg fails"] = bool(check_permissions(production, probe, added))
        fallback = base / "production-fallback.json"
        fallback.write_text(json.dumps({"finish-args": ["--socket=wayland", "--socket=fallback-x11", "--share=ipc"]}))
        cases["fallback-x11 reported as x11;fallback-x11 passes"] = not check_permissions(
            fallback, fallback, "[Context]\nshared=ipc;\nsockets=x11;wayland;fallback-x11;\n"
        )
        cases["x11 without fallback-x11 fails"] = bool(
            check_permissions(fallback, fallback, "[Context]\nshared=ipc;\nsockets=x11;wayland;\n")
        )
        cases["network share fails"] = bool(
            check_permissions(production, probe, "[Context]\nshared=ipc;network;\nsockets=wayland;\n")
        )
        probe.write_text(json.dumps({"finish-args": ["--socket=wayland", "--share=ipc", "--share=network"]}))
        cases["added manifest finish-arg fails"] = bool(check_permissions(production, probe, installed))
        cases["unknown section fails"] = bool(
            check_permissions(production, production, installed + "[Weird]\nx=y\n")
        )
    failed = [name for name, ok in cases.items() if not ok]
    for name, ok in cases.items():
        print(("ok   " if ok else "FAIL ") + name)
    return 1 if failed else 0


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    parser.add_argument("--self-test", action="store_true")
    sub = parser.add_subparsers(dest="command")
    flagged = sub.add_parser("flagged")
    flagged.add_argument("--evidence", required=True)
    flagged.add_argument("--expected-json")
    flagged.add_argument("--fixture")
    flagged.add_argument("--present", action="append", default=[])
    flagged.add_argument("--absent", action="append", default=[])
    permissions = sub.add_parser("permissions")
    permissions.add_argument("--production", required=True)
    permissions.add_argument("--probe-manifest", required=True)
    permissions.add_argument("--installed", required=True, help="file with flatpak info --show-permissions output")
    args = parser.parse_args(argv)
    if args.self_test:
        return self_test()
    if args.command == "flagged":
        if bool(args.expected_json) != bool(args.fixture):
            parser.error("--expected-json and --fixture go together")
        return report(
            check_flagged(args.evidence, args.expected_json, args.fixture, args.present, args.absent),
            "flagged",
        )
    if args.command == "permissions":
        text = pathlib.Path(args.installed).read_text(encoding="utf-8")
        return report(check_permissions(args.production, args.probe_manifest, text), "permissions")
    parser.error("a subcommand or --self-test is required")
    return 64


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
