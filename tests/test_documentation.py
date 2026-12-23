"""Documentation contracts for the test-build install steps and owner check 1 (FR-77, FR-81).

The checklist is an owner-run document: its result fields must stay empty in the
repository, and no sentence may claim an Orca, IME or Wayland outcome that was
not observed.
"""
import pathlib
import re
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[1]
README = ROOT / "README.md"
INSTALL = ROOT / "docs/testing/install-test-build.md"
CHECKLIST = ROOT / "docs/testing/owner-check-1.md"

NOT_RELEASE = "development, not release"
ITEMS = [f"OC-{n:02d}" for n in range(12)]
VERSION_FIELDS = ["GNOME", "Wayland", "IBus", "Orca", "GTK", "libadwaita"]
SIGN_OFF_FIELDS = ["Owner", "Date", "Outcome", "Follow-up items"]
KNOWN_TOOLS = {"cd", "cp", "mkdir", "ls", "sha256sum", "flatpak", "gh", "cargo", "sh"}
REPO_DIRS = ("docs/", "data/", "crates/", "tests/", "flatpak/", "src/", "design/", "po/")
CLAIM = re.compile(
    r"\b(orca|ibus|ime|wayland|owner check 1)\b[^.\n]{0,60}"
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
        found.append("text does not say owner check 1 stays open after the build")
    found.extend(f"claim: {s}" for s in claim_violations(text))
    return found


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
        self.assertIn(NOT_RELEASE, text)
        self.assertEqual(claim_violations(text), [])


class ChecklistTests(unittest.TestCase):
    def setUp(self):
        self.text = CHECKLIST.read_text()

    def test_checklist_holds(self):
        self.assertEqual(checklist_violations(self.text), [])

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
