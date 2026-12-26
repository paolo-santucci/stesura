"""Documentation contracts for the test-build install steps and owner check 1 (FR-77, FR-81).

The checklist is an owner-run document: its result fields must stay empty in the
repository, and no sentence may claim an Orca, IME or Wayland outcome that was
not observed.
"""
import pathlib
import re
import sys
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[1]
README = ROOT / "README.md"
INSTALL = ROOT / "docs/testing/install-test-build.md"
CHECKLIST = ROOT / "docs/testing/owner-check-1.md"
CHECKLIST_2 = ROOT / "docs/testing/owner-check-2.md"

sys.path.insert(0, str(ROOT / "tests"))
import mockup_capture  # noqa: E402  (the capture-size contract lives next to the capture script)

DEVELOPMENT = ROOT / "DEVELOPMENT.md"
NOT_RELEASE = "development, not release"
ITEMS = [f"OC-{n:02d}" for n in range(12)]
VERSION_FIELDS = ["GNOME", "Wayland", "IBus", "Orca", "GTK", "libadwaita"]
SIGN_OFF_FIELDS = ["Owner", "Date", "Outcome", "Follow-up items"]
KNOWN_TOOLS = {"cd", "cp", "mkdir", "ls", "sha256sum", "flatpak", "gh", "cargo", "sh"}
REPO_DIRS = ("docs/", "data/", "crates/", "tests/", "flatpak/", "src/", "design/", "po/")
CLAIM = re.compile(
    r"\b(orca|ibus|ime|wayland|owner check [12])\b[^.\n]{0,60}"
    r"\b(works?|passe[sd]|passing|verified|accepted|confirmed|approved)\b"
    r"|\b(works?|passe[sd]|verified|accepted|confirmed|approved)\b[^.\n]{0,40}"
    r"\b(on|with|by|in)\s+(orca|ibus|wayland|gnome)\b",
    re.IGNORECASE,
)
NEGATION = re.compile(
    r"\b(not|no|never|nor|until|unless|without|cannot|neither|open|if|whether|whichever)\b",
    re.IGNORECASE,
)
FIELD = re.compile(r"^- \*\*(?P<name>[^*]+?):\*\*(?P<value>.*)$")


def code_blocks(text):
    """The bodies of the fenced code blocks of a Markdown text."""
    return re.findall(r"^```[a-z]*\n(.*?)^```", text, re.DOTALL | re.MULTILINE)


def command_violations(text, root=ROOT):
    """Commands in code blocks that are neither a known tool nor a repository file."""
    found = []
    for block in code_blocks(text):
        for line in block.splitlines():
            line = line.strip()
            if not line or line.startswith("#"):
                continue
            tokens = line.split()
            head = tokens[0]
            if head not in KNOWN_TOOLS and not (root / head).is_file():
                found.append(f"unknown command: {head}")
            for index, token in enumerate(tokens):
                if token.startswith(REPO_DIRS) and not (root / token).exists():
                    found.append(f"missing path: {token}")
                if token == "--example" and index + 1 < len(tokens):
                    example = root / f"crates/stesura-core/examples/{tokens[index + 1]}.rs"
                    if not example.is_file():
                        found.append(f"missing example: {tokens[index + 1]}")
    return found


def install_violations(text, root=ROOT):
    found = []
    if NOT_RELEASE not in text:
        found.append(f"text lacks '{NOT_RELEASE}'")
    found.extend(command_violations(text, root))
    return found


def claim_violations(text):
    """Sentences that claim an Orca, IME, Wayland or owner-check outcome."""
    found = []
    for sentence in re.split(r"(?<=[.!?])\s+|\n", text):
        if CLAIM.search(sentence) and not NEGATION.search(sentence):
            found.append(sentence.strip())
    return found


def sections(text):
    """Map from item id (OC-00...) to the section body below its heading."""
    parts = re.split(r"^### (OC-\d\d)\b.*$", text, flags=re.MULTILINE)
    return {parts[i]: parts[i + 1] for i in range(1, len(parts), 2)}


def fields(body):
    return {m["name"]: m["value"] for m in map(FIELD.match, body.splitlines()) if m}


def checklist_violations(text):
    found = []
    by_item = sections(text)
    for item in ITEMS:
        if item not in by_item:
            found.append(f"{item} section missing")
            continue
        values = fields(by_item[item])
        for name in ("Step", "Expected"):
            if not values.get(name, "").strip():
                found.append(f"{item} has no {name}")
        if "Result" not in values:
            found.append(f"{item} has no Result field")
        elif values["Result"].strip():
            found.append(f"{item} Result is not empty")
    session = fields(by_item.get("OC-00", ""))
    for name in VERSION_FIELDS:
        if name not in session:
            found.append(f"version field {name} missing")
        elif session[name].strip():
            found.append(f"version field {name} is not empty")
    sign_off = fields(text.split("## Sign-off")[-1]) if "## Sign-off" in text else {}
    for name in SIGN_OFF_FIELDS:
        if name not in sign_off:
            found.append(f"sign-off field {name} missing")
        elif sign_off[name].strip():
            found.append(f"sign-off field {name} is not empty")
    if "stays open" not in text:
        found.append("text does not say the owner check stays open after the build")
    found.extend(f"claim: {s}" for s in claim_violations(text))
    return found


MOCKUP_CHECKS = mockup_capture.CHECKS
CHECK_6A = "Milestone 6A mockup check"
MOCKUP_RESULTS = ("matches", "deviation fixed", "CANON GAP", "not delivered yet", "not made")
MOCKUP_ROW = re.compile(r"^\|\s*(?P<number>\d\d)\s*\|(?P<result>[^|]*)\|(?P<detail>[^|]*)\|\s*$")


def mockup_section(text, check):
    """The body of the checkpoint named `check`, or None when it is not written yet."""
    if f"## {check}" not in text:
        return None
    return re.split(r"^## ", text.split(f"## {check}", 1)[1], maxsplit=1, flags=re.MULTILINE)[0]


def mockup_check_violations(text, check=CHECK_6A):
    """Problems of the mockup-check checkpoint named `check`, each naming the mockup number.

    The table has one row per delivered-screen mockup, with exactly one result
    from MOCKUP_RESULTS and a detail cell: the means of capture for "matches" and
    "deviation fixed", the phase for "not delivered yet", the decision for
    "CANON GAP" and the reason for "not made".
    """
    numbers = MOCKUP_CHECKS[check]
    body = mockup_section(text, check)
    if body is None:
        return [f"heading missing: {check}"]
    found = []
    rows = {}
    for line in body.splitlines():
        match = MOCKUP_ROW.match(line)
        if match:
            rows.setdefault(match["number"], []).append(match)
    for number in numbers:
        entries = rows.get(number, [])
        if len(entries) != 1:
            found.append(f"mockup {number}: expected one row, found {len(entries)}")
            continue
        result = entries[0]["result"].strip()
        detail = entries[0]["detail"].strip()
        named = [name for name in MOCKUP_RESULTS if name in result]
        if len(named) != 1 or result != named[0]:
            found.append(f"mockup {number}: result must be exactly one of {MOCKUP_RESULTS}, got '{result}'")
        elif not detail:
            found.append(f"mockup {number}: '{result}' has no means, phase, decision or reason")
        elif result == "not delivered yet" and not re.search(r"\bM\d+\b", detail):
            found.append(f"mockup {number}: 'not delivered yet' names no phase")
    found.extend(f"mockup {n}: not in the list of {len(numbers)}" for n in rows if n not in numbers)
    if "**Means of capture.**" not in body:
        found.append("means of capture not stated")
    return found


class MockupCheckTests(unittest.TestCase):
    def table(self, **overrides):
        rows = {n: ("matches", "Xvfb capture") for n in MOCKUP_CHECKS[CHECK_6A]}
        rows.update(overrides)
        lines = [f"## {CHECK_6A}", "", "**Means of capture.** Xvfb.", "", "| Mockup | Result | Detail |", "|---|---|---|"]
        lines += [f"| {n} | {r} | {d} |" for n, (r, d) in rows.items() if r is not None]
        return "\n".join(lines) + "\n"

    def test_the_recorded_checkpoints_hold(self):
        for check in MOCKUP_CHECKS:
            with self.subTest(check=check):
                self.assertEqual(mockup_check_violations(DEVELOPMENT.read_text(), check), [])

    def test_a_complete_fixture_passes(self):
        self.assertEqual(mockup_check_violations(self.table()), [])

    def test_missing_heading_is_reported(self):
        self.assertEqual(mockup_check_violations("# nothing"), [f"heading missing: {CHECK_6A}"])

    def test_twelve_rows_are_rejected_naming_the_mockup(self):
        self.assertIn("mockup 28: expected one row, found 0", mockup_check_violations(self.table(**{"28": (None, "")})))

    def test_a_row_with_two_results_is_rejected(self):
        found = mockup_check_violations(self.table(**{"08": ("matches, not made", "x")}))
        self.assertTrue(any(v.startswith("mockup 08:") for v in found))

    def test_matches_without_means_is_rejected(self):
        found = mockup_check_violations(self.table(**{"03": ("matches", "")}))
        self.assertTrue(any(v.startswith("mockup 03:") for v in found))

    def test_not_delivered_without_phase_is_rejected(self):
        found = mockup_check_violations(self.table(**{"12": ("not delivered yet", "later")}))
        self.assertTrue(any(v.startswith("mockup 12:") for v in found))

    def test_canon_gap_without_decision_is_rejected(self):
        found = mockup_check_violations(self.table(**{"21": ("CANON GAP", "")}))
        self.assertTrue(any(v.startswith("mockup 21:") for v in found))

    def test_missing_means_of_capture_is_rejected(self):
        text = self.table().replace("**Means of capture.**", "Means")
        self.assertIn("means of capture not stated", mockup_check_violations(text))


class CaptureDimensionTests(unittest.TestCase):
    def png(self, width, height):
        return b"\x89PNG\r\n\x1a\n" + (13).to_bytes(4, "big") + b"IHDR" + width.to_bytes(4, "big") + height.to_bytes(4, "big")

    def check(self, number, width, height):
        return mockup_capture.size_problem(number, self.png(width, height))

    def test_wide_mockups_are_1440_by_900(self):
        for number in ("01", "02", "03", "08", "09", "12", "21", "23", "24", "25", "26"):
            self.assertIsNone(self.check(number, 1440, 900), number)

    def test_narrow_mockups_are_400_by_860(self):
        for number in ("27", "28"):
            self.assertIsNone(self.check(number, 400, 860), number)

    def test_off_by_one_height_is_rejected(self):
        self.assertIsNotNone(self.check("01", 1440, 899))

    def test_the_wrong_pair_is_rejected_for_27(self):
        self.assertIsNotNone(self.check("27", 1440, 900))

    def test_not_a_png_is_rejected(self):
        self.assertIsNotNone(mockup_capture.size_problem("01", b"GIF89a"))

    def test_a_missing_file_is_not_made_never_a_pass(self):
        self.assertEqual(mockup_capture.capture_status("01", ROOT / "tests/no-such-capture.png"), "not made")

    def test_a_file_of_the_right_size_is_made(self):
        import tempfile

        with tempfile.TemporaryDirectory() as directory:
            path = pathlib.Path(directory) / "27.png"
            path.write_bytes(self.png(400, 860))
            self.assertEqual(mockup_capture.capture_status("27", path), "made")
            path.write_bytes(self.png(1440, 900))
            self.assertEqual(mockup_capture.capture_status("27", path), "wrong size")


class InstallStepsTests(unittest.TestCase):
    def setUp(self):
        self.text = INSTALL.read_text()

    def test_install_steps_hold(self):
        self.assertEqual(install_violations(self.text), [])

    def test_unknown_command_is_rejected(self):
        mutated = self.text + "\n```sh\nfrobnicate --now\n```\n"
        self.assertIn("unknown command: frobnicate", install_violations(mutated))

    def test_missing_repository_path_is_rejected(self):
        mutated = self.text + "\n```sh\nsh data/no-such-script.sh\n```\n"
        self.assertIn("missing path: data/no-such-script.sh", install_violations(mutated))

    def test_missing_wording_is_rejected(self):
        mutated = self.text.replace(NOT_RELEASE, "a test build")
        self.assertTrue(install_violations(mutated))

    def test_install_text_makes_no_acceptance_claim(self):
        self.assertEqual(claim_violations(self.text), [])


class ReadmeTests(unittest.TestCase):
    def test_readme_links_the_documents_and_says_not_release(self):
        text = README.read_text()
        self.assertIn("docs/testing/install-test-build.md", text)
        self.assertIn("docs/testing/owner-check-1.md", text)
        self.assertIn("docs/testing/owner-check-2.md", text)
        self.assertIn(NOT_RELEASE, text)
        self.assertEqual(claim_violations(text), [])


class ChecklistTests(unittest.TestCase):
    def setUp(self):
        self.text = CHECKLIST.read_text()

    def test_checklist_holds(self):
        self.assertEqual(checklist_violations(self.text), [])

    def test_second_checklist_holds_and_says_it_is_not_done(self):
        text = CHECKLIST_2.read_text()
        self.assertEqual(checklist_violations(text), [])
        self.assertIn("**Status: not done.**", text)

    def test_filled_result_field_is_rejected(self):
        mutated = self.text.replace("- **Result:**", "- **Result:** pass", 1)
        self.assertIn("OC-00 Result is not empty", checklist_violations(mutated))

    def test_orca_verified_claim_is_rejected(self):
        mutated = self.text + "\nOrca verified.\n"
        self.assertTrue(any("claim:" in v for v in checklist_violations(mutated)))

    def test_filled_version_field_is_rejected(self):
        mutated = self.text.replace("- **GNOME:**", "- **GNOME:** 50", 1)
        self.assertIn("version field GNOME is not empty", checklist_violations(mutated))

    def test_claim_patterns(self):
        for sentence in ("Orca works.", "IBus passes.", "Accepted on Wayland.", "Owner check 1 passed."):
            self.assertTrue(claim_violations(sentence), sentence)
        self.assertEqual(claim_violations("Orca is not verified by this build."), [])


if __name__ == "__main__":
    unittest.main()
