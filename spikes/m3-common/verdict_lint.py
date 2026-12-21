#!/usr/bin/env python3
"""Lint an M3 experiment VERDICT.md (spec 5.2.2 and 5.2.3).

Usage: verdict_lint.py <VERDICT.md> --experiment a|b|c [--final]
       verdict_lint.py --init a|b|c        print a fresh PENDING verdict for the experiment

Exit codes: 0 valid, 1 violations (one per line on stdout), 64 usage error.
Standard library only, so it runs under "python3 -I".
"""
import argparse
import re
import sys
from datetime import date
from pathlib import Path

# (criterion ID, FR, is Must). Order is the order of the template rows (spec 5.2.3).
CRITERIA = {
    "a": [
        ("A-BUILD", "FR-01", True), ("A-SCROLL", "FR-02", True), ("A-RESIZE", "FR-03", True),
        ("A-ZOOM", "FR-04", True), ("A-BOUNDARY", "FR-05", True),
        ("A-EMPTY-TRAILING", "FR-06", True), ("A-LARGE", "FR-07", True),
        ("A-LARGE-LATENCY", "FR-07", True), ("A-TITLES", "FR-08", True),
        ("A-IME-AUTO", "FR-09", True), ("A-IME-MANUAL", "FR-09", True),
        ("A-ORCA-ATSPI", "FR-10", True), ("A-ORCA-MANUAL", "FR-10", True),
        ("A-CANON", "FR-11", False),
    ],
    "b": [
        ("B-OFFLINE", "FR-14", True), ("B-EXPORT", "FR-14", True), ("B-FONTS", "FR-15", True),
        ("B-PINNED", "FR-16", True), ("B-FAILURE", "FR-17", False),
        ("B-SPELL-FLAG", "FR-18", True), ("B-SPELL-CORRECT", "FR-19", True),
        ("B-DICT-SOURCE", "FR-20", False), ("B-RECORD", "FR-21", True),
        ("B-PERMISSIONS", "FR-22", True),
    ],
    "c": [
        ("C-PREEDIT", "FR-23", True), ("C-SURROUNDING", "FR-24", True),
        ("C-ATEXT", "FR-25", True), ("C-MANUAL", "FR-26", True),
    ],
}
# Manual criteria that may stay "not tested" when Notes state the path and the reason.
MANUAL_ALLOWANCE = {"A-ORCA-MANUAL", "A-IME-MANUAL", "C-MANUAL"}
HEADER_FIELDS = [
    "Date", "Experiment", "Parent criteria", "Commit", "GTK / Libadwaita", "Other versions",
    "Backend and renderer", "Build profile", "Time box", "Stop rule", "Stop rule hit", "Outcome",
]
OUTCOMES = {"PENDING", "PASS", "FAIL", "ALTERNATIVE"}
KINDS = {"automated", "manual", "not tested"}
RESULTS = {"pass", "fail", "not tested"}
CRITERIA_COLUMNS = ["Criterion", "FR", "Kind", "Result", "Evidence", "Notes"]
HISTORY_DATE = "2026-12-07"
TEMPLATE_PATH = Path(__file__).with_name("VERDICT.template.md")


def split_row(line):
    """Cells of a Markdown table row, or None when the line is not a table row."""
    stripped = line.strip()
    if not (stripped.startswith("|") and stripped.endswith("|")):
        return None
    return [cell.strip() for cell in stripped.strip("|").split("|")]


def is_separator(cells):
    return all(re.fullmatch(r":?-{3,}:?", c) for c in cells)


def parse_tables(text):
    """Return (header dict, criteria rows) from the whole document.

    A row with two cells is a header field; a row with six cells is a criterion.
    Rows whose first cell is a column title or a separator are skipped.
    """
    header, rows = {}, []
    for line in text.splitlines():
        cells = split_row(line)
        if cells is None or is_separator(cells) or cells[0] in ("Field", "Criterion"):
            continue
        if len(cells) == 2:
            header[cells[0]] = cells[1]
        elif len(cells) == len(CRITERIA_COLUMNS):
            rows.append(dict(zip(CRITERIA_COLUMNS, cells)))
    return header, rows


def section(text, title):
    """Body of the "## <title>" section, up to the next "## " heading."""
    body, inside = [], False
    for line in text.splitlines():
        if line.startswith("## "):
            inside = line[3:].strip().lower().startswith(title.lower())
            continue
        if inside:
            body.append(line)
    return "\n".join(body).strip()


def lint_header(header, experiment):
    problems = []
    for field in HEADER_FIELDS:
        if not header.get(field):
            problems.append(f"header: missing or empty field '{field}'")
    if header.get("Date") and not re.fullmatch(r"\d{4}-\d{2}-\d{2}", header["Date"]):
        problems.append("header: Date must be YYYY-MM-DD")
    if header.get("Experiment") and header["Experiment"] != experiment:
        problems.append(f"header: Experiment '{header['Experiment']}' does not match --experiment {experiment}")
    hit = header.get("Stop rule hit", "")
    if hit and not (hit.lower() == "no" or re.fullmatch(r"(?i)yes:\s*\S.*", hit)):
        problems.append("header: Stop rule hit must be 'no' or 'yes: <reason>'")
    if header.get("Outcome") and header["Outcome"] not in OUTCOMES:
        problems.append(f"header: Outcome '{header['Outcome']}' not in {sorted(OUTCOMES)}")
    return problems


def lint_manual_evidence(cid, evidence):
    problems = []
    if not re.search(r"performer:\s*\S", evidence):
        problems.append(f"{cid}: manual evidence lacks 'performer: <name>'")
    if not re.search(r"date:\s*\d{4}-\d{2}-\d{2}", evidence):
        problems.append(f"{cid}: manual evidence lacks 'date: YYYY-MM-DD'")
    if not re.search(r"session:\s*\S", evidence):
        problems.append(f"{cid}: manual evidence lacks 'session: <GNOME, display server, IM engine, Orca>'")
    return problems


def lint_row(row):
    cid, kind, result, evidence = row["Criterion"], row["Kind"], row["Result"], row["Evidence"]
    problems = []
    if kind not in KINDS:
        problems.append(f"{cid}: Kind '{kind}' not in {sorted(KINDS)}")
    if result not in RESULTS:
        problems.append(f"{cid}: Result '{result}' not in {sorted(RESULTS)}")
    if (kind == "not tested") != (result == "not tested"):
        problems.append(f"{cid}: Kind 'not tested' and Result 'not tested' must go together")
    if HISTORY_DATE in evidence:
        problems.append(f"{cid}: Evidence cites {HISTORY_DATE}, which is history and not evidence")
    if kind in ("automated", "manual") and not evidence.strip("- "):
        problems.append(f"{cid}: Evidence is empty")
    if kind == "manual":
        problems += lint_manual_evidence(cid, evidence)
    return problems


def lint_criteria(rows, experiment):
    expected = [cid for cid, _, _ in CRITERIA[experiment]]
    seen, problems = {}, []
    for row in rows:
        cid = row["Criterion"]
        seen[cid] = seen.get(cid, 0) + 1
        if cid not in expected:
            problems.append(f"{cid}: not a criterion of experiment {experiment}")
        elif seen[cid] == 2:
            problems.append(f"{cid}: appears more than once")
        problems += lint_row(row)
    problems += [f"{cid}: criterion row missing" for cid in expected if cid not in seen]
    return problems


def allowed_not_tested(row):
    """A manual row may stay 'not tested' when Notes state the path and the reason."""
    notes = row["Notes"].lower()
    return row["Criterion"] in MANUAL_ALLOWANCE and "path" in notes and "reason" in notes


def blocking_must_rows(rows, experiment):
    """Must rows that are fail, or not tested without a valid allowance."""
    must = {cid for cid, _, is_must in CRITERIA[experiment] if is_must}
    blocking = []
    for row in rows:
        if row["Criterion"] not in must or row["Result"] == "pass":
            continue
        if row["Result"] == "not tested" and allowed_not_tested(row):
            continue
        blocking.append(row)
    return blocking


def adr_problems(consequences, verdict_dir):
    """Problems with the ADR linked from Consequences; empty when one is Approved."""
    links = re.findall(r"\]\(([^)#]+\.md)[^)]*\)", consequences)
    if not links:
        return ["ALTERNATIVE: Consequences links no ADR"]
    adr = verdict_dir / links[0]
    if not adr.is_file():
        return [f"ALTERNATIVE: linked ADR {links[0]} does not exist"]
    if not re.search(r"(?im)^\W*status\W*:?\s*approved", adr.read_text(encoding="utf-8")):
        return [f"ALTERNATIVE: ADR {links[0]} is not 'Status: Approved'"]
    return []


def lint_final(header, rows, experiment, text, verdict_dir):
    outcome = header.get("Outcome", "")
    blocking = blocking_must_rows(rows, experiment)
    if outcome == "PENDING":
        return ["final: Outcome PENDING is not allowed"]
    if outcome == "PASS":
        return [f"{r['Criterion']}: Outcome PASS but Must criterion is '{r['Result']}'"
                + ("" if r["Result"] == "fail" else " without path and reason in Notes")
                for r in blocking]
    if outcome == "FAIL" and not blocking:
        return ["final: Outcome FAIL but no Must criterion fails or is unexcused"]
    if outcome == "ALTERNATIVE" and experiment != "c":
        return ["final: Outcome ALTERNATIVE is only available to experiment c"]
    if outcome == "ALTERNATIVE":
        return adr_problems(section(text, "Consequences"), verdict_dir)
    return []


def lint(text, experiment, final, verdict_dir):
    header, rows = parse_tables(text)
    problems = lint_header(header, experiment) + lint_criteria(rows, experiment)
    for title in ("Decision", "Consequences"):
        if not section(text, title):
            problems.append(f"section '## {title}' missing or empty")
    if final and not problems:
        problems += lint_final(header, rows, experiment, text, verdict_dir)
    return problems


def instantiate_template(experiment):
    """Fill VERDICT.template.md for an experiment: every criterion 'not tested', outcome PENDING."""
    rows = "\n".join(f"| {cid} | {fr} | not tested | not tested | - | - |"
                     for cid, fr, _ in CRITERIA[experiment])
    text = TEMPLATE_PATH.read_text(encoding="utf-8")
    return (text.replace("{{EXPERIMENT}}", experiment)
                .replace("{{DATE}}", date.today().isoformat())
                .replace("{{CRITERIA_ROWS}}", rows))


def main(argv=None):
    parser = argparse.ArgumentParser(description="Lint an M3 VERDICT.md")
    parser.add_argument("verdict", nargs="?", type=Path)
    parser.add_argument("--experiment", choices=sorted(CRITERIA))
    parser.add_argument("--final", action="store_true")
    parser.add_argument("--init", choices=sorted(CRITERIA))
    try:
        args = parser.parse_args(argv)
    except SystemExit as exc:
        return 64 if exc.code else 0
    if args.init:
        print(instantiate_template(args.init))
        return 0
    if args.verdict is None or args.experiment is None:
        print("usage: verdict_lint.py <VERDICT.md> --experiment a|b|c [--final]", file=sys.stderr)
        return 64
    try:
        text = args.verdict.read_text(encoding="utf-8")
    except OSError as exc:
        print(f"cannot read {args.verdict}: {exc.strerror}", file=sys.stderr)
        return 64
    problems = lint(text, args.experiment, args.final, args.verdict.resolve().parent)
    for problem in problems:
        print(problem)
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
