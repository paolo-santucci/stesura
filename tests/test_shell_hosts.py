#!/usr/bin/env python3
"""Static contract tests for the Milestone 6A shell hosts (no display needed)."""

import pathlib
import re
import unittest

ROOT = pathlib.Path(__file__).resolve().parent.parent
PROJECT_WINDOW = ROOT / "src" / "ui" / "project_window.rs"
MAIN_MENU = ROOT / "src" / "ui" / "project_window" / "main_menu.rs"
CORNER = ROOT / "src" / "ui" / "project_window" / "corner.rs"
LAUNCH = ROOT / "src" / "ui" / "smoke" / "launch.rs"
WINDOW = ROOT / "src" / "ui" / "window.rs"
VIEW_HOST = ROOT / "src" / "ui" / "hosts" / "view_host.rs"
UI = ROOT / "src" / "ui"

PROJECT_PAGE_NEW_MAX_LINES = 60


def function_body_lines(source, signature):
    """The number of lines strictly between the braces of the function that
    starts at `signature` (brace-counted)."""
    start = source.index(signature)
    open_at = source.index("{", start)
    depth = 0
    for position in range(open_at, len(source)):
        if source[position] == "{":
            depth += 1
        elif source[position] == "}":
            depth -= 1
            if depth == 0:
                return source.count("\n", open_at, position) - 1
    raise ValueError("unbalanced braces after " + signature)


class ProjectWindowSplit(unittest.TestCase):
    def test_project_window_is_split(self):
        self.assertTrue(MAIN_MENU.is_file(), "project_window/main_menu.rs is missing")
        self.assertTrue(CORNER.is_file(), "project_window/corner.rs is missing")
        self.assertIn("struct MainMenu", MAIN_MENU.read_text(encoding="utf-8"))
        corner = CORNER.read_text(encoding="utf-8")
        self.assertIn("struct Corner", corner)
        self.assertIn("DESK_LABEL_MARGIN", corner)
        parent = PROJECT_WINDOW.read_text(encoding="utf-8")
        self.assertNotIn("struct Corner", parent)
        self.assertNotIn("const DESK_LABEL_MARGIN", parent)


class ProjectPageNew(unittest.TestCase):
    def test_project_page_new_size(self):
        source = PROJECT_WINDOW.read_text(encoding="utf-8")
        lines = function_body_lines(source, "fn new(")
        self.assertLessEqual(lines, PROJECT_PAGE_NEW_MAX_LINES)

    def test_the_size_counter_rejects_a_61_line_body(self):
        body = "\n".join(["    let x = 1;"] * PROJECT_PAGE_NEW_MAX_LINES)
        fits = "fn new(a: u8) {\n" + body + "\n}\n"
        too_long = "fn new(a: u8) {\n" + body + "\n    let y = 2;\n}\n"
        self.assertEqual(function_body_lines(fits, "fn new("), PROJECT_PAGE_NEW_MAX_LINES)
        self.assertGreater(
            function_body_lines(too_long, "fn new("), PROJECT_PAGE_NEW_MAX_LINES
        )

    def test_menu_sections_are_registered_not_built_in_the_page(self):
        source = PROJECT_WINDOW.read_text(encoding="utf-8")
        self.assertNotIn("fn format_section", source)
        self.assertNotIn("fn chapter_section", source)
        self.assertNotIn("format_section", MAIN_MENU.read_text(encoding="utf-8"))


class LaunchLookup(unittest.TestCase):
    def test_launch_lookup(self):
        launch = LAUNCH.read_text(encoding="utf-8")
        self.assertNotIn("find_stack", launch)
        self.assertIn("page-stack", launch)
        self.assertIn('set_widget_name("page-stack")', WINDOW.read_text(encoding="utf-8"))
        view_host = VIEW_HOST.read_text(encoding="utf-8")
        self.assertEqual(view_host.count('"view-host"'), 1)


class LabelSources(unittest.TestCase):
    def test_pane_toggle_tooltips_read_the_shortcut_table(self):
        source = PROJECT_WINDOW.read_text(encoding="utf-8")
        self.assertNotIn('gettext("Show or hide', source)
        self.assertIn('label_of("win.toggle-book-pane")', source)
        self.assertIn('label_of("win.toggle-margin-pane")', source)

    def test_the_pane_toggle_msgids_live_only_in_the_shortcut_table(self):
        found = {}
        for path in sorted(UI.rglob("*.rs")):
            for line in path.read_text(encoding="utf-8").splitlines():
                if re.search(r'gettext\("Show or hide', line):
                    found.setdefault(str(path.relative_to(ROOT)), []).append(line.strip())
        self.assertEqual(list(found), ["src/ui/accelerators.rs"], found)
        self.assertEqual(len(found["src/ui/accelerators.rs"]), 2)

    def test_the_book_pane_add_row_reads_the_shortcut_table(self):
        source = (UI / "book_pane.rs").read_text(encoding="utf-8")
        self.assertIn('label_of("win.new-chapter")', source)
        self.assertIn(".label(new_chapter_label)", source)
        self.assertNotIn('gettext("New chapter")', source)


class SingleDefinitions(unittest.TestCase):
    def definitions(self, name):
        pattern = re.compile(r"\bconst " + name + r"\b")
        return [
            str(path.relative_to(ROOT))
            for path in sorted((ROOT / "src").rglob("*.rs"))
            if pattern.search(path.read_text(encoding="utf-8"))
        ]

    def test_compact_breakpoint_is_defined_once(self):
        self.assertEqual(len(self.definitions("COMPACT_BREAKPOINT_SP")), 1)

    def test_desk_label_margin_is_defined_once(self):
        self.assertEqual(len(self.definitions("DESK_LABEL_MARGIN")), 1)


def host_files():
    """The production sources of the hosts: `hosts.rs` and `hosts/*.rs`."""
    return [UI / "hosts.rs"] + sorted((UI / "hosts").glob("*.rs"))


def preference_files():
    """The sources of the Preferences module: `preferences*.rs` and `preferences/*`."""
    found = sorted(UI.glob("preferences*.rs"))
    for directory in sorted(UI.glob("preferences*")):
        if directory.is_dir():
            found += sorted(directory.glob("*.rs"))
    return found


def new_ui_files():
    """The files the 6A lanes add under `src/ui`, `style.rs` excluded by construction."""
    found = host_files() + preference_files()
    found += sorted((UI / "project_window").glob("*.rs"))
    found += [UI / "book_pane" / "row_menu.rs", UI / "feature_state.rs", UI / "feature_modules.rs"]
    return [path for path in found if path.is_file() and path.name != "style.rs"]


def production_part(source):
    """The source without its unit-test module: the rules below bind shipped code,
    and a test may use any owner id (a unit test names the owner "fixture" freely)."""
    marker = source.find("#[cfg(test)]")
    return source if marker < 0 else source[:marker]


def closed_host_violations(sources):
    """The names of the (name, text) sources that name the fixture module.

    A host knows no module: `"fixture"` and `cfg(feature = "fixture")` are both
    ways of naming one, so either fails the file."""
    pattern = re.compile(r'"fixture"')
    return [name for name, text in sources if pattern.search(production_part(text))]


TOKEN_PATTERNS = [
    re.compile(r"#[0-9a-fA-F]{3,8}\b"),
    re.compile(r"\brgba?\("),
    re.compile(r"\b\d+(\.\d+)?px\b"),
]


def token_violations(sources):
    """The names of the (name, text) sources that hold a colour or pixel literal.

    Colours and sizes belong to the tokens of `style.rs` (UI design bible), so a new
    file refers to a style class or a token and never repeats a literal."""
    return [
        name
        for name, text in sources
        if any(pattern.search(production_part(text)) for pattern in TOKEN_PATTERNS)
    ]


KEYSTROKE_HANDLERS = ("connect_changed", "connect_insert_text", "connect_delete_range")


def keystroke_violations(sources):
    """The names of the (name, text) sources that react to every keystroke.

    Hosts and Preferences act on registration and on a switch, never per edit
    (NFR: no per-keystroke work)."""
    return [
        name
        for name, text in sources
        if any(handler in production_part(text) for handler in KEYSTROKE_HANDLERS)
    ]


def read(paths):
    return [(str(path.relative_to(ROOT)), path.read_text(encoding="utf-8")) for path in paths]


class HostContract(unittest.TestCase):
    def test_host_files_exist(self):
        self.assertGreaterEqual(len(host_files()), 6)

    def test_hosts_are_closed_to_modules(self):
        self.assertEqual(closed_host_violations(read(host_files())), [])

    def test_hosts_never_name_the_fixture_feature_flag(self):
        for name, text in read(host_files()):
            self.assertNotIn('feature = "fixture"', text, name)

    def test_a_host_naming_the_fixture_module_is_rejected_by_name(self):
        bad = [("src/ui/hosts/bad.rs", 'let owner = Owner::Feature("fixture");')]
        self.assertEqual(closed_host_violations(bad), ["src/ui/hosts/bad.rs"])

    def test_a_unit_test_may_name_the_fixture_owner(self):
        tests_only = [("a.rs", 'fn host() {}\n#[cfg(test)]\nmod tests { const O: &str = "fixture"; }')]
        self.assertEqual(closed_host_violations(tests_only), [])

    def test_new_files_use_no_colour_or_pixel_literal(self):
        self.assertEqual(token_violations(read(new_ui_files())), [])

    def test_a_hex_colour_is_rejected_by_name(self):
        bad = [("src/ui/hosts/bad.rs", 'let c = "#fff";')]
        self.assertEqual(token_violations(bad), ["src/ui/hosts/bad.rs"])

    def test_rgb_functions_and_pixel_literals_are_rejected(self):
        for text in ('"rgb(1, 2, 3)"', '"rgba(1, 2, 3, 0.5)"', '"margin: 12px"'):
            self.assertEqual(token_violations([("a.rs", text)]), ["a.rs"], text)

    def test_no_per_keystroke_handler_in_hosts_or_preferences(self):
        sources = read(host_files() + preference_files())
        self.assertEqual(keystroke_violations(sources), [])

    def test_a_per_keystroke_handler_is_rejected_by_name(self):
        for handler in KEYSTROKE_HANDLERS:
            bad = [("src/ui/hosts/bad.rs", "entry." + handler + "(|_| {});")]
            self.assertEqual(keystroke_violations(bad), ["src/ui/hosts/bad.rs"], handler)


if __name__ == "__main__":
    unittest.main()
