"""Check desktop integration identifiers and staged installation without GTK."""
import configparser
import os
import pathlib
import re
import shutil
import subprocess
import tempfile
import unittest
import xml.etree.ElementTree as ET

ROOT = pathlib.Path(__file__).resolve().parents[1]
APP_ID = "io.github.paolo_santucci.Stesura"
INSTALL = ROOT / "data/install.sh"


def linguas():
    lines = (ROOT / "po/LINGUAS").read_text().splitlines()
    return [word for line in lines for word in line.split("#")[0].split()]


def files_under(root):
    return {str(p.relative_to(root)) for p in root.rglob("*") if p.is_file()}


class PackagingTests(unittest.TestCase):
    def test_identity(self):
        ui = (ROOT / "src/ui.rs").read_text()
        self.assertEqual(re.search(r'const APP_ID: &str = "([^"]+)"', ui)[1], APP_ID)
        desktop = configparser.ConfigParser(interpolation=None)
        desktop.optionxform = str
        desktop.read(ROOT / "data" / f"{APP_ID}.desktop")
        entry = desktop["Desktop Entry"]
        self.assertEqual(entry["Exec"], "stesura")
        self.assertEqual(entry["Icon"], APP_ID)
        self.assertEqual(entry["Type"], "Application")
        self.assertEqual(entry["Terminal"], "false")
        meta = ET.parse(ROOT / "data" / f"{APP_ID}.metainfo.xml").getroot()
        self.assertEqual(meta.findtext("id"), APP_ID)
        self.assertEqual(meta.findtext("launchable"), f"{APP_ID}.desktop")
        self.assertEqual(meta.findtext("project_license"), "GPL-3.0-only")

    def test_data_templates_are_english_only(self):
        desktop = (ROOT / "data" / f"{APP_ID}.desktop").read_text()
        self.assertNotRegex(desktop, r"(?m)^\w+\[")
        metainfo = (ROOT / "data" / f"{APP_ID}.metainfo.xml").read_text()
        self.assertNotIn("xml:lang", metainfo)

    def test_no_compiled_catalog_is_tracked(self):
        tracked = subprocess.run(
            ["git", "ls-files", "*.mo"], cwd=ROOT, check=True,
            capture_output=True, text=True,
        )
        self.assertEqual(tracked.stdout, "")

    def install_with_tools(self, root, msgfmt_stub=None):
        """Run install.sh with a PATH holding only its tools and an optional msgfmt."""
        tools = root / "tools"
        tools.mkdir()
        for name in ("sh", "dirname", "install", "mkdir", "mktemp", "mv", "rm", "sed"):
            (tools / name).symlink_to(shutil.which(name))
        if msgfmt_stub:
            (tools / "msgfmt").write_text(msgfmt_stub)
            (tools / "msgfmt").chmod(0o755)
        binary = root / "synthetic-binary"
        binary.write_bytes(b"synthetic executable")
        return subprocess.run(
            [str(tools / "sh"), str(INSTALL), str(binary), str(root / "app")],
            cwd=root, env={**os.environ, "PATH": str(tools)},
            capture_output=True, text=True,
        )

    def test_missing_msgfmt_is_named(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp)
            result = self.install_with_tools(root)
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("msgfmt", result.stdout + result.stderr)
            self.assertEqual(list(root.rglob("*.mo")), [])

    def test_failing_msgfmt_leaves_no_partial_catalog(self):
        # The stub writes a truncated output file and then fails.
        stub = (
            '#!/bin/sh\nwhile [ "$#" -gt 0 ]; do\n'
            '  [ "$1" = -o ] && echo partial > "$2"\n  shift\ndone\nexit 1\n'
        )
        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp)
            result = self.install_with_tools(root, stub)
            self.assertNotEqual(result.returncode, 0)
            self.assertEqual(list(root.rglob("*.mo")), [])
            self.assertFalse(any(p.name.startswith(".l10n") for p in root.rglob("*")))

    def test_staged_install(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp)
            binary = root / "synthetic-binary"
            binary.write_bytes(b"synthetic executable")
            prefix = root / "app"
            before = files_under(root)
            subprocess.run(
                ["sh", str(ROOT / "data/install.sh"), str(binary), str(prefix)],
                check=True, cwd=root,
            )
            outside = {f for f in files_under(root) if not f.startswith("app/")}
            self.assertEqual(outside, before)
            # Written by msgfmt, so their bytes are not a copy of any source file.
            merged = [
                f"share/applications/{APP_ID}.desktop",
                f"share/metainfo/{APP_ID}.metainfo.xml",
            ]
            catalogs = [f"share/locale/{lang}/LC_MESSAGES/stesura.mo" for lang in linguas()]
            self.assertIn("share/locale/it/LC_MESSAGES/stesura.mo", catalogs)
            self.assertIn("share/locale/en/LC_MESSAGES/stesura.mo", catalogs)
            expected = {
                "bin/stesura": binary,
                f"share/icons/hicolor/scalable/apps/{APP_ID}.svg": ROOT / "design/icons/stesura.svg",
                f"share/icons/hicolor/symbolic/apps/{APP_ID}-symbolic.svg": ROOT / "design/icons/stesura-symbolic.svg",
            }
            installed = files_under(prefix)
            generated = set(merged) | set(catalogs)
            self.assertEqual(generated - installed, set())
            actual = installed - generated
            self.assertEqual(actual, set(expected))
            for relative, source in expected.items():
                self.assertEqual((prefix / relative).read_bytes(), source.read_bytes())
            desktop = configparser.ConfigParser(interpolation=None)
            desktop.optionxform = str
            desktop.read(prefix / merged[0])
            self.assertEqual(desktop["Desktop Entry"]["Icon"], APP_ID)
            self.assertEqual(ET.parse(prefix / merged[1]).getroot().findtext("id"), APP_ID)
            for relative in catalogs:
                magic = (prefix / relative).read_bytes()[:4]
                self.assertIn(magic, (b"\xde\x12\x04\x95", b"\x95\x04\x12\xde"))
            installed_icon = prefix / f"share/icons/hicolor/scalable/apps/{APP_ID}.svg"
            self.assertEqual(ET.parse(installed_icon).getroot().tag, "{http://www.w3.org/2000/svg}svg")
            self.assertTrue((prefix / "bin/stesura").stat().st_mode & 0o111)


APT_PACKAGES = ("gettext", "xdotool")
REQUIRED_PATHS = ("po/**", "deny.toml", "flatpak/**", "tests/**")
FORBIDDEN_PATHS = ("docs/**", "**.md")
CORE_TEST_FLOOR = 402
AUDIT_COMMAND = "cargo deny --locked check advisories bans licenses sources"
WORKSPACE_TESTS = tuple(
    f"cargo test --locked --workspace {flag}"
    for flag in ("--no-default-features", "--all-features")
)


def path_filter(workflow, event):
    block = re.search(
        rf"(?m)^  {event}:\n(?:    .*\n)*?    paths:\n((?:      - .*\n)+)", workflow
    )
    return re.findall(r"- '([^']*)'", block[1]) if block else []


def path_filter_violations(workflow):
    found = []
    for event in ("push", "pull_request"):
        paths = path_filter(workflow, event)
        found += [f"{event} paths lack {p}" for p in REQUIRED_PATHS if p not in paths]
        found += [f"{event} paths include {p}" for p in FORBIDDEN_PATHS if p in paths]
    return found


def apt_violations(workflow):
    lines = re.findall(r"(?m)^\s*sudo apt-get install (.*)$", workflow)
    packages = " ".join(lines).split()
    return [f"apt install lacks {p}" for p in APT_PACKAGES if p not in packages]


def floor_violations(workflow):
    floor = re.search(r'(?m)^\s*test "\$passed" -ge (\d+)$', workflow)
    if not floor:
        return ["core tests have no counted floor"]
    if int(floor[1]) < CORE_TEST_FLOOR:
        return [f"core test floor {floor[1]} is below {CORE_TEST_FLOOR}"]
    return []


def workflow_steps(workflow):
    return re.split(r"(?m)^      - ", workflow)[1:]


def steps_running(workflow, command):
    """Steps with a line that is exactly the command, so "|| true" does not count."""
    line = re.compile(rf"(?m)^\s*(?:run: )?{re.escape(command)}(?: &&)?$")
    return [step for step in workflow_steps(workflow) if line.search(step)]


def audit_violations(workflow):
    steps = steps_running(workflow, AUDIT_COMMAND)
    if not steps:
        return [f"no step runs {AUDIT_COMMAND}"]
    if any(re.search(r"(?m)^\s*continue-on-error:", step) for step in steps):
        return ["dependency audit has continue-on-error"]
    return []


def workspace_test_violations(workflow):
    runs = [steps_running(workflow, command) for command in WORKSPACE_TESTS]
    missing = [f"no step runs {c}" for c, steps in zip(WORKSPACE_TESTS, runs) if not steps]
    if missing:
        return missing
    if set(runs[0]) & set(runs[1]):
        return ["workspace test runs share one step"]
    return []


def workflow_violations(workflow):
    """Name every part of the application workflow contract that the text breaks."""
    return [
        *path_filter_violations(workflow),
        *apt_violations(workflow),
        *floor_violations(workflow),
        *audit_violations(workflow),
        *workspace_test_violations(workflow),
    ]


class ApplicationWorkflowTests(unittest.TestCase):
    """Contract of application.yml: what triggers it and which gates it cannot lose."""

    def setUp(self):
        self.workflow = (ROOT / ".github/workflows/application.yml").read_text()

    def violations_after(self, old, new, count=1):
        self.assertIn(old, self.workflow, "the mutation no longer applies")
        return "\n".join(workflow_violations(self.workflow.replace(old, new, count)))

    def test_committed_workflow_meets_the_contract(self):
        self.assertEqual(workflow_violations(self.workflow), [])

    def test_push_filter_without_po_is_rejected(self):
        found = self.violations_after("      - 'po/**'\n", "")
        self.assertIn("push paths lack po/**", found)

    def test_pull_request_filter_without_po_is_rejected(self):
        head, tail = self.workflow.split("  pull_request:\n")
        tail = tail.replace("      - 'po/**'\n", "")
        found = workflow_violations(f"{head}  pull_request:\n{tail}")
        self.assertEqual(found, ["pull_request paths lack po/**"])

    def test_docs_path_filter_is_rejected(self):
        found = self.violations_after(
            "      - 'po/**'\n", "      - 'po/**'\n      - 'docs/**'\n"
        )
        self.assertIn("push paths include docs/**", found)

    def test_apt_without_gettext_is_rejected(self):
        found = self.violations_after(" gettext xdotool", " xdotool")
        self.assertIn("apt install lacks gettext", found)

    def test_lowered_core_test_floor_is_rejected(self):
        floor = re.search(r'"\$passed" -ge \d+', self.workflow)[0]
        found = self.violations_after(floor, '"$passed" -ge 67')
        self.assertIn("core test floor 67 is below 402", found)

    def test_non_blocking_dependency_audit_is_rejected(self):
        name = "      - name: Dependency audit\n"
        found = self.violations_after(name, name + "        continue-on-error: true\n")
        self.assertIn("dependency audit has continue-on-error", found)

    def test_dependency_audit_with_a_dropped_check_is_rejected(self):
        found = self.violations_after(
            "cargo deny --locked check advisories bans licenses sources",
            "cargo deny --locked check advisories bans licenses",
        )
        self.assertIn("no step runs cargo deny --locked check", found)

    def test_merged_workspace_test_steps_are_rejected(self):
        found = self.violations_after(
            "--workspace --no-default-features\n"
            "      - name: Workspace tests, all features\n"
            "        run: cargo",
            "--workspace --no-default-features &&\n          cargo",
        )
        self.assertIn("workspace test runs share one step", found)


if __name__ == "__main__":
    unittest.main()
