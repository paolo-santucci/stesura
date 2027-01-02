"""Check desktop integration identifiers and staged installation without GTK."""
import configparser
import hashlib
import os
import pathlib
import re
import shutil
import subprocess
import tempfile
import tomllib
import unittest
import xml.etree.ElementTree as ET

ROOT = pathlib.Path(__file__).resolve().parents[1]
APP_ID = "io.github.paolo_santucci.Stesura"
INSTALL = ROOT / "data/install.sh"
LICENCES = ROOT / "data/licenses"
FONTS = ROOT / "data/fonts"
LICENCE_TEXTS = ("README.md", "crates.txt", "musl.txt", "neo.txt", "typst-crates.txt", "typst-fonts.txt")
DICTIONARIES = ROOT / "crates/stesura-core/dictionaries"


def linguas():
    lines = (ROOT / "po/LINGUAS").read_text().splitlines()
    return [word for line in lines for word in line.split("#")[0].split()]


def files_under(root):
    return {str(p.relative_to(root)) for p in root.rglob("*") if p.is_file()}


RELEASE_PROFILE = {
    "opt-level": 3,
    "debug": False,
    "lto": "thin",
    "codegen-units": 1,
    "panic": "unwind",
}


def release_profile_violations(cargo_toml):
    """Breaches of the explicit workspace [profile.release] (M6D-23); empty when it holds."""
    profile = tomllib.loads(cargo_toml).get("profile", {}).get("release")
    if profile is None:
        return ["Cargo.toml has no [profile.release]"]
    return [
        f"profile.release {key} is {profile.get(key)!r}, expected {value!r}"
        for key, value in RELEASE_PROFILE.items()
        if profile.get(key) != value
    ]


class ReleaseProfileTests(unittest.TestCase):
    def setUp(self):
        self.cargo_toml = (ROOT / "Cargo.toml").read_text()

    def test_release_profile_is_explicit_and_pinned(self):
        self.assertEqual(release_profile_violations(self.cargo_toml), [])

    def test_missing_release_profile_is_rejected(self):
        without = self.cargo_toml.split("[profile.release]")[0]
        self.assertEqual(
            release_profile_violations(without), ["Cargo.toml has no [profile.release]"]
        )

    def test_release_profile_with_debug_is_rejected(self):
        found = release_profile_violations(
            self.cargo_toml.replace("debug = false", "debug = true")
        )
        self.assertIn("profile.release debug is True, expected False", found)

    def test_release_profile_with_other_lto_is_rejected(self):
        found = release_profile_violations(
            self.cargo_toml.replace('lto = "thin"', 'lto = "fat"')
        )
        self.assertIn("profile.release lto is 'fat', expected 'thin'", found)


class DictionaryTests(unittest.TestCase):
    """The spelling dictionaries are the audited ones, each with its licence (NFR-08)."""

    def test_dictionaries_are_the_recorded_bytes(self):
        lines = (DICTIONARIES / "SHA256SUMS").read_text().splitlines()
        recorded = {name: digest for digest, name in (line.split() for line in lines)}
        actual = {
            path.name: hashlib.sha256(path.read_bytes()).hexdigest()
            for path in DICTIONARIES.iterdir()
            if path.suffix in (".aff", ".dic")
        }
        self.assertEqual(actual, recorded)

    def test_every_dictionary_has_a_licence_text_and_a_row(self):
        readme = (DICTIONARIES / "README.md").read_text()
        for word_list in DICTIONARIES.glob("*.dic"):
            name = word_list.stem
            self.assertTrue((DICTIONARIES / "licenses" / f"README_{name}.txt").is_file(), name)
            self.assertIn(f"| `{name}` |", readme)


def font_files():
    """The font files of the repository, one folder below `data/fonts`."""
    return [path for path in FONTS.glob("*/*") if path.suffix in (".ttf", ".otf")]


class FontTests(unittest.TestCase):
    def test_fonts_are_the_recorded_bytes(self):
        lines = (FONTS / "SHA256SUMS").read_text().splitlines()
        recorded = {name: digest for digest, name in (line.split() for line in lines)}
        actual = {
            str(path.relative_to(FONTS)): hashlib.sha256(path.read_bytes()).hexdigest()
            for path in font_files()
        }
        self.assertEqual(actual, recorded)

    def test_every_font_has_a_licence_text_and_a_row(self):
        readme = (FONTS / "README.md").read_text()
        for folder in {path.parent for path in font_files()}:
            self.assertTrue((folder / "LICENSE.txt").is_file(), folder.name)
            self.assertIn(f"| `{folder.name}` |", readme)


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

    def test_metainfo_names_the_developer_and_the_controls(self):
        meta = ET.parse(ROOT / "data" / f"{APP_ID}.metainfo.xml").getroot()
        self.assertEqual(meta.find("developer").get("id"), APP_ID.rpartition(".")[0])
        self.assertEqual(meta.findtext("developer/name"), "Paolo Santucci")
        controls = [control.text for control in meta.findall("supports/control")]
        self.assertEqual(controls, ["keyboard", "pointing"])

    def test_the_id_is_that_of_the_repository(self):
        # Flathub reads the owner of the repository from the ID, "_" standing for "-".
        owner = APP_ID.split(".")[2].replace("_", "-")
        meta = ET.parse(ROOT / "data" / f"{APP_ID}.metainfo.xml").getroot()
        self.assertEqual(meta.findtext("url[@type='homepage']"), f"https://github.com/{owner}/stesura")

    def test_about_and_metainfo_name_the_same_page_for_donations(self):
        meta = ET.parse(ROOT / "data" / f"{APP_ID}.metainfo.xml").getroot()
        about = (ROOT / "src" / "ui" / "about_dialog.rs").read_text()
        address = "https://ko-fi.com/paolosantucci"
        self.assertEqual(meta.findtext("url[@type='donation']"), address)
        self.assertIn(f'const DONATIONS: &str = "{address}";', about)

    def test_doap_agrees_with_the_metainfo(self):
        doap = "{http://usefulinc.com/ns/doap#}"
        resource = "{http://www.w3.org/1999/02/22-rdf-syntax-ns#}resource"
        project = ET.parse(ROOT / "stesura.doap").getroot()
        meta = ET.parse(ROOT / "data" / f"{APP_ID}.metainfo.xml").getroot()
        self.assertEqual(project.findtext(f"{doap}name"), meta.findtext("name"))
        self.assertEqual(project.findtext(f"{doap}shortdesc"), meta.findtext("summary"))
        for tag, kind in (("homepage", "homepage"), ("bug-database", "bugtracker")):
            url = project.find(f"{doap}{tag}").get(resource)
            self.assertEqual(url, meta.findtext(f"url[@type='{kind}']"))
        platforms = [platform.text for platform in project.findall(f"{doap}platform")]
        self.assertEqual(platforms, ["GTK 4", "Libadwaita"])

    def test_readme_names_the_code_of_conduct(self):
        self.assertIn("https://conduct.gnome.org/", (ROOT / "README.md").read_text())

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
            licences = f"share/licenses/{APP_ID}/dictionaries"
            expected[f"{licences}/README.md"] = DICTIONARIES / "README.md"
            for text in (DICTIONARIES / "licenses").iterdir():
                expected[f"{licences}/{text.name}"] = text
            fonts = f"share/licenses/{APP_ID}/fonts"
            expected[f"{fonts}/README.md"] = FONTS / "README.md"
            for text in FONTS.glob("*/LICENSE.txt"):
                expected[f"{fonts}/{text.relative_to(FONTS)}"] = text
            for file in font_files():
                expected[f"share/stesura/fonts/{file.relative_to(FONTS)}"] = file
            # The project's own licence, and the inventory with the texts of the parts in the bundle.
            expected[f"share/licenses/{APP_ID}/LICENSE"] = ROOT / "LICENSE"
            for text in LICENCE_TEXTS:
                expected[f"share/licenses/{APP_ID}/{text}"] = LICENCES / text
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


class LicenceInventoryTests(unittest.TestCase):
    """The licence inventory of the bundle (NFR-08); CI rebuilds `crates.txt` and compares it."""

    def test_the_inventory_names_each_text(self):
        inventory = (LICENCES / "README.md").read_text()
        for name in LICENCE_TEXTS[1:]:
            self.assertIn(f"`{name}`", inventory)
        self.assertEqual(
            {path.name for path in LICENCES.iterdir()} - {"__pycache__"},
            {*LICENCE_TEXTS, "collect.py"},
        )

    def test_the_fonts_inside_typst_have_their_texts(self):
        texts = (LICENCES / "typst-fonts.txt").read_text()
        for part in (
            "The Libertinus Project Authors", "SIL OPEN FONT LICENSE Version 1.1",
            "GUST Font License", "Bitstream Vera Fonts Copyright",
        ):
            self.assertIn(part, texts)

    def test_the_typst_texts_are_of_the_bundled_version(self):
        manifest = (ROOT / f"flatpak/{APP_ID}.json").read_text()
        version = re.search(r"typst/releases/download/v([\d.]+)/", manifest).group(1)
        self.assertIn(f"typst-assets {version} |", (LICENCES / "typst-crates.txt").read_text())
        self.assertIn(f"Typst {version}", (LICENCES / "README.md").read_text())

    def test_the_crates_of_the_lock_file_are_listed(self):
        locked = {
            f"{package['name']} {package['version']}"
            for package in tomllib.loads((ROOT / "Cargo.lock").read_text())["package"]
        }
        listed = {
            line.split(" | ")[0]
            for line in (LICENCES / "crates.txt").read_text().splitlines()
            if line.count(" | ") == 2
        }
        self.assertGreater(len(listed), 50)
        self.assertEqual(listed - locked, set())


APT_PACKAGES = ("gettext", "xdotool", "locales")
REQUIRED_PATHS = (".github/already-tested.sh", "po/**", "deny.toml", "flatpak/**", "tests/**", "src/**", "crates/**")
FORBIDDEN_PATHS = ("docs/**", "**.md")
CORE_TEST_FLOOR = 873
AUDIT_COMMAND = "cargo deny --locked check advisories bans licenses sources"
# With no feature on, the two counted steps are the whole workspace: every
# feature is off by default, which tests/test_features.py enforces.
ALL_FEATURES_TESTS = "cargo test --locked --workspace --all-features"
REQUIRED_CHECK = "checks"


def path_filter(workflow, event):
    block = re.search(
        rf"(?m)^  {event}:\n(?:    .*\n)*?    paths:\n((?:      - .*\n)+)", workflow
    )
    return re.findall(r"- '([^']*)'", block[1]) if block else []


def pull_request_filter(workflow):
    """The pattern the `changes` job greps the pull request diff with, or None."""
    found = re.search(r"git diff --name-only [^\n]*\| grep -Eq '([^']*)'", workflow)
    return found[1] if found else None


def path_filter_violations(workflow):
    found = []
    paths = path_filter(workflow, "push")
    found += [f"push paths lack {p}" for p in REQUIRED_PATHS if p not in paths]
    found += [f"push paths include {p}" for p in FORBIDDEN_PATHS if p in paths]
    # A required check must always report, so pull_request has no path filter:
    # the `changes` job skips the other jobs, and `checks` reports in any case.
    if path_filter(workflow, "pull_request"):
        found.append("pull_request has a path filter, a required check would never report")
    pattern = pull_request_filter(workflow)
    if pattern is None:
        return found + ["pull_request: the changes job does not filter the diff"]
    found += [
        f"pull_request filter lacks {p}"
        for p in REQUIRED_PATHS
        if p.removesuffix("**").replace(".", r"\.") not in pattern
    ]
    found += [f"pull_request filter includes {p}" for p in FORBIDDEN_PATHS if p in pattern]
    return found


def workflow_jobs(workflow):
    """Map each job name to its text."""
    parts = re.split(r"(?m)^  ([\w-]+):\n", workflow.split("\njobs:\n", 1)[1])
    return dict(zip(parts[1::2], parts[2::2]))


def job_graph_violations(workflow):
    """The required check runs always and fails unless every other job passed."""
    jobs = workflow_jobs(workflow)
    check = jobs.pop(REQUIRED_CHECK, "")
    needs = re.search(r"(?m)^    needs: \[(.*)\]$", check)
    needed = needs[1].split(", ") if needs else []
    found = [f"{REQUIRED_CHECK} does not wait for {name}" for name in jobs if name not in needed]
    # A skipped required check counts as passed.
    if not re.search(r"(?m)^    if: always\(\)$", check):
        found.append(f"{REQUIRED_CHECK} may be skipped")
    if "RESULTS: ${{ join(needs.*.result, ' ') }}\n" not in check:
        found.append(f"{REQUIRED_CHECK} does not read the job results")
    for application, others in (("true", "success"), ("false", "skipped")):
        results = " ".join(["success", *[others] * (len(needed) - 1)])
        if f'{application}) test "$RESULTS" = "{results}" ;;' not in check:
            found.append(f"{REQUIRED_CHECK} accepts other results when application is {application}")
    if "*) exit 1 ;;" not in check:
        found.append(f"{REQUIRED_CHECK} accepts an unknown application value")
    for name, job in jobs.items():
        if name != "changes" and (
            "    needs: changes\n    if: needs.changes.outputs.application == 'true'\n" not in job
        ):
            found.append(f"{name} does not depend on the changes job")
        if re.search(r"(?m)^    continue-on-error:", job):
            found.append(f"{name} may fail without failing the workflow")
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


def root_floor_violations(workflow):
    """The root crate has its own counted floor, so shell tests cannot silently vanish."""
    floor = re.search(r'(?m)^\s*test "\$root_passed" -ge (\d+)$', workflow)
    if not floor:
        return ["root crate tests have no counted floor"]
    if int(floor[1]) < ROOT_TEST_FLOOR:
        return [f"root test floor {floor[1]} is below {ROOT_TEST_FLOOR}"]
    return []


def repeated_run_violations(workflow):
    """Only a push may skip the jobs, when they passed and main holds their cache."""
    changes = workflow_jobs(workflow)["changes"]
    found = []
    if (
        "REPEATED: ${{ github.event_name == 'push' && steps.tested.outcome == 'success' "
        "&& steps.cache.outputs.cache-hit == 'true' }}\n"
    ) not in changes:
        found.append("changes: a run may be skipped without a passed run and a filled cache")
    if not steps_running(changes, "sh .github/already-tested.sh"):
        found.append("changes: nothing asks whether the pull request passed")
    if not re.search(r"(?m)^          lookup-only: true$", changes):
        found.append("changes: the cache is downloaded, not only looked up")
    # Otherwise the lookup asks for a cache that no job saves, or for an old one.
    keys = re.findall(r"(?m)^          key: (.*)$", workflow)
    if len(keys) != 3 or keys[0] != keys[1].replace("${{ github.job }}", "release"):
        found.append("changes: the cache looked up is not the one that release saves")
    return found


def workflow_steps(workflow):
    """The text of every step; the last step of a job ends where the next job starts."""
    steps = re.split(r"(?m)^      - ", workflow)[1:]
    return [re.split(r"\n {0,4}\S", step)[0] + "\n" for step in steps]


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
    return gate_violations(workflow, "workspace tests, all features", [ALL_FEATURES_TESTS])


CATALOG_COMMAND = "python3 tests/test_catalogs.py"
TEMPLATE_COMMAND = "sh po/update-pot.sh"
LOCALE_CHECK = "locale -a | grep -i '^it_IT' || { echo '::error::no Italian locale'; exit 1; }"
CATALOG_BUILD = 'msgfmt --check -o "target/share/locale/$lang/LC_MESSAGES/stesura.mo" "po/$lang.po"'
ITALIAN_SMOKE = (
    "LANGUAGE=it LANG=it_IT.UTF-8 xvfb-run -a dbus-run-session -- "
    "cargo run --locked -p stesura -- --smoke --expect-locale it"
)
KEYBOARD_SMOKE = "xvfb-run -a dbus-run-session -- python3 tests/keyboard_smoke.py"
ROOT_TEST_FLOOR = 307
CORE_TESTS = "cargo test --locked -p stesura-core --no-default-features 2>&1 | tee core-tests.log"
CORE_NO_IGNORED = 'test "$ignored" -eq 0'
# The optional modules of the bundle, as the Flatpak manifest names them.
SHIPPED_FEATURES = re.search(
    r"cargo build --frozen --release --features (\S+?)\"",
    (ROOT / f"flatpak/{APP_ID}.json").read_text(),
).group(1)
# What the smokes of a module need, built by tests/module_smoke.sh; tests/test_ci_scripts.py
# has the rules of the script.
SMOKE_BUILD = 'nice -n 19 sh tests/module_smoke.sh build "$RUNNER_TEMP/smoke" "$build" >&2'
SMOKE_RUNS = [
    "for build in ${{ matrix.builds }}; do",
    SMOKE_BUILD,
    """echo "sh tests/module_smoke.sh run '$RUNNER_TEMP/smoke' $build\"""",
    "done | sh tests/together.sh",
]
# The fixture build is for the tests only; "none" is the shell without any module.
SMOKE_BUILDS = sorted(["none", "fixture", *SHIPPED_FEATURES.split(",")])
MODULES_CLIPPY = re.compile(
    r"(?m)^ *sleep 5; for module in (.*); do echo \"\$module\"; cargo clippy --locked "
    r"-p stesura -p stesura-core --all-targets --features \"stesura/\$module\" "
    r"-- -D warnings \|\| exit 1; done$"
)
RELEASE_SMOKE = (
    "xvfb-run -a dbus-run-session -- cargo run --locked --release -p stesura "
    f"--features {SHIPPED_FEATURES} -- --smoke"
)
RELEASE_BUILD = f"cargo build --locked --release -p stesura --features {SHIPPED_FEATURES}"
RELEASE_KEYBOARD_SMOKE = (
    f"{KEYBOARD_SMOKE} --binary target/release/stesura --features {SHIPPED_FEATURES}"
)
LICENCE_INVENTORY = (
    "python3 data/licenses/collect.py --check --manifest Cargo.toml -p stesura "
    f"--features {SHIPPED_FEATURES} data/licenses/crates.txt"
)
REFERENCE_TASKS = (
    "xvfb-run -a dbus-run-session -- python3 tests/reference_tasks.py "
    "--binary target/release/stesura"
)
DOCUMENTATION_TESTS = "python3 tests/test_documentation.py"
LONG_BOOK = "cargo run --locked --release -p stesura-core --example long_book -- "
LONG_BOOK_FIRST = LONG_BOOK + '"$RUNNER_TEMP/long-book"'
LONG_BOOK_SECOND = LONG_BOOK + '"$RUNNER_TEMP/long-book-check"'
LONG_BOOK_SAME_CONTENT = (
    'test "$(content_hash "$RUNNER_TEMP/long-book")" = '
    '"$(content_hash "$RUNNER_TEMP/long-book-check")"'
)
FIXTURE_ARTIFACT = "stesura-long-book-fixture"
ROOT_TESTS = "cargo test --locked -p stesura 2>&1 | tee root-tests.log"
ROOT_NO_IGNORED = 'test "$root_ignored" -eq 0'
KEYBOARD_UNIT_TESTS = "python3 -m unittest discover -s tests -p keyboard_smoke.py"
SANDBOX_ITALIAN_SMOKE = (
    "xvfb-run -a dbus-run-session -- flatpak run --user --env=LANGUAGE=it "
    f"--env=LANG=it_IT.UTF-8 {APP_ID} --smoke --expect-locale it"
)


def shipped_binary_violations(workflow):
    """A job that drives the release binary first builds it with the shipped features."""
    found = []
    for name, job in workflow_jobs(workflow).items():
        steps = workflow_steps(job)
        uses = [i for i, step in enumerate(steps) if "--binary target/release/stesura" in step]
        builds = [i for i, step in enumerate(steps) if RELEASE_BUILD in step or RELEASE_SMOKE in step]
        if uses and (not builds or min(builds) >= min(uses)):
            found.append(f"{name}: drives target/release/stesura before it is built as shipped")
    return found


def gate_violations(workflow, name, commands):
    """One blocking, unconditional step runs every command, in the given order."""
    steps = steps_running(workflow, commands[-1])
    if not steps:
        return [f"{name}: no step runs {commands[-1]}"]
    step = steps[0]
    found = [f"{name}: lacks {c}" for c in commands if not steps_running(f"      - {step}", c)]
    if not found:
        positions = [step.index(c) for c in commands]
        if positions != sorted(positions):
            found.append(f"{name}: commands out of order")
    if re.search(r"(?m)^\s*(?:continue-on-error|if):", step):
        found.append(f"{name}: may be skipped or ignored")
    return found


def module_smoke_violations(workflow):
    """The shell with no module and with each one alone has both smokes, in one group of `smoke`."""
    groups = re.search(r"(?m)^        builds:\n((?:          - .*\n)+)", workflow)
    builds = " ".join(re.findall(r"- (.*)", groups[1])).split() if groups else []
    found = []
    if sorted(builds) != SMOKE_BUILDS:
        odd = sorted(set(builds) ^ set(SMOKE_BUILDS)) or "one of them twice"
        found.append(f"module smokes: the groups of the smoke job differ from the modules: {odd}")
    for name in SMOKE_BUILDS:
        golden = "smoke-en" if name == "none" else f"smoke-en-{name}"
        if not (ROOT / f"tests/golden/{golden}.txt").is_file():
            found.append(f"module smokes: tests/golden/{golden}.txt does not exist")
    job = workflow_jobs(workflow).get("smoke", "")
    found += gate_violations(job, "module smokes", SMOKE_RUNS)
    # It stops at the first failure, also of a build on the left of the bar.
    if not all("        shell: bash\n" in step for step in steps_running(job, SMOKE_RUNS[-1])):
        found.append("module smokes: a build may fail unseen")
    return found


def clippy_violations(workflow):
    """Clippy reads the code of each module, which a build without features leaves out."""
    modules = MODULES_CLIPPY.search(workflow)
    if not modules:
        return ["clippy: no step checks each module"]
    missing = set(SHIPPED_FEATURES.split(",")) - set(modules[1].split())
    return [f"clippy: {name} is not checked" for name in sorted(missing)]


def smoke_violations(workflow):
    found = [
        *module_smoke_violations(workflow),
        *clippy_violations(workflow),
        *gate_violations(workflow, "catalogs", [CATALOG_COMMAND]),
        *gate_violations(workflow, "italian smoke", [LOCALE_CHECK, CATALOG_BUILD, ITALIAN_SMOKE]),
    ]
    # update-pot.sh rewrites the template, so a later gate would compare it with itself.
    order = [workflow.find(c) for c in (CATALOG_COMMAND, TEMPLATE_COMMAND)]
    if -1 not in order and order[0] > order[1]:
        found.append("catalogs: runs after the template is regenerated")
    return found


def fixture_artifact_violations(workflow):
    """The generator output is uploaded by a blocking step that runs after the generator."""
    steps = [s for s in workflow_steps(workflow) if f"name: {FIXTURE_ARTIFACT}\n" in s]
    if not steps:
        return [f"long book: no step uploads {FIXTURE_ARTIFACT}"]
    step = steps[0]
    found = [
        f"long book: {FIXTURE_ARTIFACT} is not uploaded with {want}"
        for want in ("uses: actions/upload-artifact@v4", "if-no-files-found: error")
        if want not in step
    ]
    if "path: ${{ runner.temp }}/long-book\n" not in step:
        found.append("long book: the upload does not take the generated library")
    if re.search(r"(?m)^\s*(?:continue-on-error|if):", step):
        found.append("long book: upload may be skipped or ignored")
    if workflow.find(LONG_BOOK_FIRST) > workflow.find(step):
        found.append("long book: uploaded before it is generated")
    return found


def long_book_violations(workflow):
    """The generator runs twice and the two libraries must have equal content hashes."""
    commands = [LONG_BOOK_FIRST, LONG_BOOK_SECOND, LONG_BOOK_SAME_CONTENT]
    return [
        *gate_violations(workflow, "long book", commands),
        *fixture_artifact_violations(workflow),
    ]


def root_and_script_violations(workflow):
    """The root crate tests and the display-free keyboard script tests are blocking steps."""
    return [
        *gate_violations(workflow, "core tests", [CORE_TESTS, CORE_NO_IGNORED]),
        *gate_violations(workflow, "licence inventory", [LICENCE_INVENTORY]),
        *gate_violations(workflow, "release smoke", [RELEASE_SMOKE]),
        *shipped_binary_violations(workflow),
        *gate_violations(workflow, "release keyboard smoke", [RELEASE_KEYBOARD_SMOKE]),
        *gate_violations(workflow, "reference tasks", [REFERENCE_TASKS]),
        *gate_violations(workflow, "documentation tests", [DOCUMENTATION_TESTS]),
        *long_book_violations(workflow),
        *gate_violations(workflow, "root crate tests", [ROOT_TESTS, ROOT_NO_IGNORED]),
        *root_floor_violations(workflow),
        *gate_violations(workflow, "keyboard script unit tests", [KEYBOARD_UNIT_TESTS]),
    ]


def workflow_violations(workflow):
    """Name every part of the application workflow contract that the text breaks."""
    return [
        *path_filter_violations(workflow),
        *job_graph_violations(workflow),
        *repeated_run_violations(workflow),
        *apt_violations(workflow),
        *floor_violations(workflow),
        *root_and_script_violations(workflow),
        *audit_violations(workflow),
        *workspace_test_violations(workflow),
        *smoke_violations(workflow),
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

    def test_core_test_floor_covers_the_measured_count(self):
        """SCRATCH/core-count.txt holds the passed count of the last counted run."""
        scratch = os.environ.get("SCRATCH")
        recorded = pathlib.Path(scratch, "core-count.txt") if scratch else None
        if recorded is None or not recorded.is_file():
            self.skipTest("no measured core test count recorded in $SCRATCH/core-count.txt")
        floor = re.search(r'(?m)^\s*test "\$passed" -ge (\d+)$', self.workflow)
        self.assertIsNotNone(floor, "core tests have no counted floor")
        self.assertGreaterEqual(int(floor[1]), int(recorded.read_text().strip()))

    def test_push_filter_without_po_is_rejected(self):
        found = self.violations_after("      - 'po/**'\n", "")
        self.assertIn("push paths lack po/**", found)

    def test_pull_request_filter_without_po_is_rejected(self):
        found = self.violations_after("|po/|", "|")
        self.assertIn("pull_request filter lacks po/**", found)

    def test_pull_request_path_filter_is_rejected(self):
        found = self.violations_after(
            "  pull_request:\n", "  pull_request:\n    paths:\n      - 'src/**'\n"
        )
        self.assertIn("pull_request has a path filter, a required check would never report", found)

    def test_job_without_the_changes_gate_is_rejected(self):
        found = self.violations_after("    needs: changes\n", "")
        self.assertIn("lint does not depend on the changes job", found)

    def test_job_that_may_fail_is_rejected(self):
        found = self.violations_after("  lint:\n", "  lint:\n    continue-on-error: true\n")
        self.assertIn("lint may fail without failing the workflow", found)

    def test_required_check_that_ignores_a_job_is_rejected(self):
        found = self.violations_after("release, release-keys]", "release]")
        self.assertIn("checks does not wait for release-keys", found)

    def test_required_check_that_may_be_skipped_is_rejected(self):
        found = self.violations_after("    if: always()\n", "")
        self.assertIn("checks may be skipped", found)

    def test_required_check_that_accepts_a_skipped_job_is_rejected(self):
        found = self.violations_after(
            'true) test "$RESULTS" = "success success', 'true) test "$RESULTS" = "success skipped'
        )
        self.assertIn("checks accepts other results when application is true", found)
        found = self.violations_after("*) exit 1 ;;", "*) exit 0 ;;")
        self.assertIn("checks accepts an unknown application value", found)

    def test_skipping_without_a_filled_cache_is_rejected(self):
        found = self.violations_after(" && steps.cache.outputs.cache-hit == 'true'", "")
        self.assertIn("changes: a run may be skipped without a passed run and a filled cache", found)

    def test_skipping_a_run_started_by_hand_is_rejected(self):
        found = self.violations_after("REPEATED: ${{ github.event_name == 'push' && ", "REPEATED: ${{ ")
        self.assertIn("changes: a run may be skipped without a passed run and a filled cache", found)

    def test_skipping_without_asking_for_the_passed_run_is_rejected(self):
        found = self.violations_after("run: sh .github/already-tested.sh", "run: true")
        self.assertIn("changes: nothing asks whether the pull request passed", found)

    def test_lookup_of_another_cache_is_rejected(self):
        found = self.violations_after("key: cargo-2-release-", "key: cargo-1-release-")
        self.assertIn("changes: the cache looked up is not the one that release saves", found)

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
        self.assertIn(f"core test floor 67 is below {CORE_TEST_FLOOR}", found)

    def test_missing_root_crate_tests_are_rejected(self):
        found = self.violations_after(f"{ROOT_TESTS}\n", "true\n")
        self.assertIn(f"root crate tests: lacks {ROOT_TESTS}", found)

    def test_lowered_root_test_floor_is_rejected(self):
        floor = re.search(r'"\$root_passed" -ge \d+', self.workflow)[0]
        found = self.violations_after(floor, f'"$root_passed" -ge {ROOT_TEST_FLOOR - 1}')
        self.assertIn(f"root test floor {ROOT_TEST_FLOOR - 1} is below {ROOT_TEST_FLOOR}", found)

    def test_non_blocking_root_crate_tests_are_rejected(self):
        name = "      - name: Root crate tests (counted)\n"
        found = self.violations_after(name, name + "        continue-on-error: true\n")
        self.assertIn("root crate tests: may be skipped or ignored", found)

    def test_missing_keyboard_script_unit_tests_are_rejected(self):
        found = self.violations_after(KEYBOARD_UNIT_TESTS, "true")
        self.assertIn(f"keyboard script unit tests: no step runs {KEYBOARD_UNIT_TESTS}", found)

    def test_non_blocking_keyboard_script_unit_tests_are_rejected(self):
        name = "      - name: Keyboard script unit tests\n"
        found = self.violations_after(name, name + "        continue-on-error: true\n")
        self.assertIn("keyboard script unit tests: may be skipped or ignored", found)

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

    def test_missing_workspace_tests_with_all_features_are_rejected(self):
        found = self.violations_after(ALL_FEATURES_TESTS, "true")
        self.assertIn(f"workspace tests, all features: no step runs {ALL_FEATURES_TESTS}", found)

    def test_non_blocking_workspace_tests_are_rejected(self):
        name = "      - name: Workspace tests, all features\n"
        found = self.violations_after(name, name + "        continue-on-error: true\n")
        self.assertIn("workspace tests, all features: may be skipped or ignored", found)

    def test_missing_catalog_step_is_rejected(self):
        found = self.violations_after(CATALOG_COMMAND, "true")
        self.assertIn(f"catalogs: no step runs {CATALOG_COMMAND}", found)

    def test_catalogs_after_template_regeneration_is_rejected(self):
        moved = self.workflow.replace(CATALOG_COMMAND, "true") + (
            f"      - name: Catalogs\n        run: {CATALOG_COMMAND}\n"
        )
        self.assertIn(
            "catalogs: runs after the template is regenerated", workflow_violations(moved)
        )

    def test_missing_italian_smoke_is_rejected(self):
        found = self.violations_after("--smoke --expect-locale it", "--smoke")
        self.assertIn("italian smoke: no step runs", found)

    def test_italian_smoke_without_locale_check_is_rejected(self):
        found = self.violations_after(LOCALE_CHECK, "locale -a")
        self.assertIn("italian smoke: lacks locale -a", found)

    def test_italian_locale_check_that_skips_is_rejected(self):
        found = self.violations_after("exit 1; }", "exit 0; }")
        self.assertIn("italian smoke: lacks locale -a", found)

    def test_conditional_italian_smoke_is_rejected(self):
        name = "      - name: Italian smoke, and strict Clippy for each module\n"
        found = self.violations_after(name, name + "        if: false\n")
        self.assertIn("italian smoke: may be skipped or ignored", found)

    def test_module_without_its_smokes_is_rejected(self):
        for group, name in ((" chapter-notes\n", "chapter-notes"), ("- fixture ", "fixture"), ("- none ", "none")):
            with self.subTest(name):
                found = self.violations_after(group, "- " if group[0] == "-" else "\n")
                self.assertIn(f"differ from the modules: ['{name}']", found)

    def test_module_in_two_groups_is_rejected(self):
        found = self.violations_after("- goals litrpg", "- goals poetry litrpg")
        self.assertIn("differ from the modules: one of them twice", found)

    def test_module_smokes_that_are_not_made_are_rejected(self):
        found = self.violations_after(SMOKE_BUILD, "true")
        self.assertIn("module smokes: lacks nice", found)
        name = "      - name: Application and keyboard smokes\n"
        found = self.violations_after(name + "        shell: bash\n", name)
        self.assertIn("module smokes: a build may fail unseen", found)
        found = self.violations_after("done | sh tests/together.sh", "done")
        self.assertIn("module smokes: no step runs", found)
        found = self.violations_after("done | sh tests/together.sh", "done | sh tests/together.sh || true")
        self.assertIn("module smokes: no step runs", found)

    def test_non_blocking_module_smokes_are_rejected(self):
        name = "      - name: Application and keyboard smokes\n"
        found = self.violations_after(name, name + "        continue-on-error: true\n")
        self.assertIn("module smokes: may be skipped or ignored", found)

    def test_module_without_clippy_is_rejected(self):
        found = self.violations_after("goals litrpg more-exports page-views pen-names", "goals more-exports page-views pen-names")
        self.assertIn("clippy: litrpg is not checked", found)

    def test_missing_release_smoke_is_rejected(self):
        found = self.violations_after(RELEASE_SMOKE, "true")
        self.assertIn(f"release smoke: no step runs {RELEASE_SMOKE}", found)

    def test_release_keys_without_the_shipped_build_is_rejected(self):
        for replacement in ("true", RELEASE_BUILD.replace(" --features " + SHIPPED_FEATURES, "")):
            with self.subTest(replacement=replacement):
                found = self.violations_after(RELEASE_BUILD, replacement)
                self.assertIn(
                    "release-keys: drives target/release/stesura before it is built as shipped", found
                )

    def test_debug_profile_release_smoke_is_rejected(self):
        found = self.violations_after(RELEASE_SMOKE, RELEASE_SMOKE.replace(" --release", ""))
        self.assertIn(f"release smoke: no step runs {RELEASE_SMOKE}", found)

    def test_missing_checks_of_the_shipped_build_are_rejected(self):
        for name, command in (
            ("release keyboard smoke", RELEASE_KEYBOARD_SMOKE), ("reference tasks", REFERENCE_TASKS),
            ("licence inventory", LICENCE_INVENTORY),
        ):
            found = self.violations_after(command, "true")
            self.assertIn(f"{name}: no step runs {command}", found)

    def test_non_blocking_release_smoke_is_rejected(self):
        name = "      - name: Application smoke, release profile\n"
        found = self.violations_after(name, name + "        continue-on-error: true\n")
        self.assertIn("release smoke: may be skipped or ignored", found)

    def test_missing_documentation_tests_are_rejected(self):
        found = self.violations_after(DOCUMENTATION_TESTS, "true")
        self.assertIn(f"documentation tests: no step runs {DOCUMENTATION_TESTS}", found)

    def test_non_blocking_documentation_tests_are_rejected(self):
        name = "      - name: Documentation contract\n"
        found = self.violations_after(name, name + "        continue-on-error: true\n")
        self.assertIn("documentation tests: may be skipped or ignored", found)

    def test_ignored_core_tests_are_rejected(self):
        found = self.violations_after(f"{CORE_NO_IGNORED}\n", "true\n")
        self.assertIn(f"core tests: no step runs {CORE_NO_IGNORED}", found)

    def test_second_long_book_run_missing_is_rejected(self):
        found = self.violations_after(LONG_BOOK_SECOND, "true")
        self.assertIn(f"long book: lacks {LONG_BOOK_SECOND}", found)

    def test_missing_long_book_hash_comparison_is_rejected(self):
        found = self.violations_after(LONG_BOOK_SAME_CONTENT, "true")
        self.assertIn("long book: no step runs", found)

    def test_non_blocking_long_book_is_rejected(self):
        name = "      - name: Synthetic long book, deterministic\n"
        found = self.violations_after(name, name + "        continue-on-error: true\n")
        self.assertIn("long book: may be skipped or ignored", found)

    def test_missing_fixture_upload_is_rejected(self):
        found = self.violations_after(f"name: {FIXTURE_ARTIFACT}", "name: something-else")
        self.assertIn(f"long book: no step uploads {FIXTURE_ARTIFACT}", found)

    def test_fixture_upload_that_tolerates_no_files_is_rejected(self):
        found = self.violations_after(
            f"name: {FIXTURE_ARTIFACT}\n          path: ${{{{ runner.temp }}}}/long-book\n"
            "          if-no-files-found: error",
            f"name: {FIXTURE_ARTIFACT}\n          path: ${{{{ runner.temp }}}}/long-book\n"
            "          if-no-files-found: ignore",
        )
        self.assertIn("is not uploaded with if-no-files-found: error", found)

    def test_non_blocking_fixture_upload_is_rejected(self):
        old = f"        with:\n          name: {FIXTURE_ARTIFACT}\n"
        found = self.violations_after(old, "        continue-on-error: true\n" + old)
        self.assertIn("long book: upload may be skipped or ignored", found)

    def test_push_filter_without_src_or_crates_is_rejected(self):
        found = self.violations_after("      - 'src/**'\n", "")
        self.assertIn("push paths lack src/**", found)
        found = self.violations_after("      - 'crates/**'\n", "")
        self.assertIn("push paths lack crates/**", found)


def unrun_test_files(names, workflows):
    """The names of `names` that no uncommented line of `workflows` runs with python3."""
    lines = [
        line for text in workflows for line in text.splitlines()
        if not line.strip().startswith("#")
    ]
    return sorted(
        name for name in names
        if not any(re.search(rf"python3 tests/{re.escape(name)}(\s|$)", line) for line in lines)
    )


class TestFilesRunTests(unittest.TestCase):
    """A test file that no workflow runs can fail for weeks without anyone seeing it."""

    def test_should_run_every_test_file_in_a_workflow(self):
        names = [path.name for path in (ROOT / "tests").glob("test_*.py")]
        workflows = [path.read_text() for path in (ROOT / ".github/workflows").glob("*.yml")]

        self.assertTrue(names)
        self.assertEqual(unrun_test_files(names, workflows), [])

    def test_should_name_a_file_that_is_absent_or_only_in_a_comment(self):
        workflow = "run: python3 tests/test_a.py\n# run: python3 tests/test_b.py\n"

        self.assertEqual(
            unrun_test_files(["test_a.py", "test_b.py", "test_c.py"], [workflow]),
            ["test_b.py", "test_c.py"],
        )


class FlatpakWorkflowTests(unittest.TestCase):
    def setUp(self):
        self.workflow = (ROOT / ".github/workflows/flatpak.yml").read_text()

    def test_sandbox_runs_the_italian_smoke(self):
        self.assertEqual(
            gate_violations(self.workflow, "sandbox", [SANDBOX_ITALIAN_SMOKE]), []
        )

    def test_sandbox_without_expect_locale_is_rejected(self):
        mutated = self.workflow.replace(" --expect-locale it", "")
        self.assertNotEqual(
            gate_violations(mutated, "sandbox", [SANDBOX_ITALIAN_SMOKE]), []
        )


class PandocOracleWorkflowTests(unittest.TestCase):
    """The jobs with core tests install the pinned Pandoc the container pins and guards the oracle."""

    GUARD_PHRASE = "conformance check not performed"

    def setUp(self):
        self.workflow = (ROOT / ".github/workflows/application.yml").read_text()
        self.containerfile = (ROOT / "container/Containerfile").read_text()
        self.job = workflow_jobs(self.workflow)["tests"]
        self.steps = workflow_steps(self.job)

    def step_index(self, name):
        for index, step in enumerate(self.steps):
            if re.match(rf"(?:&\S+\n\s+)?name: {re.escape(name)}\n", step):
                return index
        self.fail(f"tests has no step named {name!r}")

    def containerfile_arg(self, name):
        found = re.search(rf"(?m)^ARG {name}=(\S+)$", self.containerfile)
        self.assertIsNotNone(found, f"Containerfile has no ARG {name}")
        return found.group(1)

    def test_install_step_uses_the_container_version_and_checksum(self):
        step = self.steps[self.step_index("Pandoc")]
        version = self.containerfile_arg("PANDOC_VERSION")
        self.assertEqual(version, "3.15")
        self.assertIn(f"PANDOC_VERSION: '{version}'", step)
        self.assertIn("pandoc-${PANDOC_VERSION}-linux-amd64.tar.gz", step)
        self.assertIn(self.containerfile_arg("PANDOC_SHA256"), step)
        self.assertIn("sha256sum -c", step)
        self.assertIn("pandoc --version", step)

    def test_install_step_precedes_the_counted_core_tests(self):
        self.assertLess(self.step_index("Pandoc"), self.step_index("Core tests (counted)"))

    def test_all_features_job_installs_pandoc_before_its_tests(self):
        """The core tests need Pandoc in CI, whatever the features."""
        steps = workflow_steps(workflow_jobs(self.workflow)["tests-all-features"])
        install = [i for i, step in enumerate(steps) if step.strip() == "*pandoc"]
        self.assertEqual(len(install), 1, "tests-all-features does not install Pandoc")
        run = [i for i, step in enumerate(steps) if ALL_FEATURES_TESTS in step]
        self.assertLess(install[0], run[0])

    def test_tests_job_never_sets_ci(self):
        self.assertIsNone(re.search(r"(?m)^\s*CI\s*:", self.job))
        self.assertNotIn("unset CI", self.job)

    def test_oracle_guard_runs_after_the_counted_core_tests(self):
        guard = self.step_index("Pandoc oracle ran")
        self.assertLess(self.step_index("Core tests (counted)"), guard)
        step = self.steps[guard]
        self.assertIn(
            "cargo test --locked -p stesura-core --no-default-features markdown::pandoc_oracle -- --nocapture",
            step,
        )
        self.assertIn(f"grep -q '{self.GUARD_PHRASE}'", step)
        self.assertIn("-ge 1", step)


class TypstWorkflowTests(unittest.TestCase):
    """Every job that exports a book has the Typst release that the container and the bundle pin."""

    JOBS = {
        "lint": "Italian smoke, and strict Clippy for each module",
        "tests": "Core tests (counted)",
        "tests-all-features": "Workspace tests, all features",
        "smoke": "Application and keyboard smokes",
        "release": "Application smoke, release profile",
        "release-keys": "Keyboard smoke and reference tasks, release profile",
    }

    def setUp(self):
        workflow = (ROOT / ".github/workflows/application.yml").read_text()
        self.jobs = {name: workflow_steps(workflow_jobs(workflow)[name]) for name in self.JOBS}

    def index(self, job, wanted):
        found = [i for i, step in enumerate(self.jobs[job]) if wanted(step)]
        self.assertTrue(found, f"{job} lacks a step")
        return found[0]

    def test_typst_is_pinned_and_checked(self):
        containerfile = (ROOT / "container/Containerfile").read_text()
        step = self.jobs["lint"][self.index("lint", lambda step: "name: Typst\n" in step)]
        for name in ("TYPST_VERSION", "TYPST_SHA256"):
            value = re.search(rf"(?m)^ARG {name}=(\S+)$", containerfile).group(1)
            self.assertIn(value, step)
        self.assertIn("sha256sum -c", step)

    def test_typst_is_there_before_a_book_is_exported(self):
        for job, first_use in self.JOBS.items():
            install = self.index(job, lambda step: "name: Typst\n" in step or step.split()[:1] == ["*typst"])
            use = self.index(job, lambda step: f"name: {first_use}\n" in step)
            self.assertLess(install, use, job)

    def test_the_pdf_is_read_by_other_tools(self):
        self.index("tests", lambda step: "python3 tests/check_pdf.py" in step)

    def test_the_other_formats_are_read_by_other_tools(self):
        step = self.jobs["tests-all-features"][
            self.index("tests-all-features", lambda step: "python3 tests/check_exports.py" in step)]
        self.assertIn("epubcheck.jar", step)
        self.assertIn("sha256sum -c", step)


if __name__ == "__main__":
    unittest.main()
