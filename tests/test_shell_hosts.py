#!/usr/bin/env python3
"""Static contract tests for the Milestone 6A shell hosts (no display needed)."""

import pathlib
import unittest

ROOT = pathlib.Path(__file__).resolve().parent.parent
PROJECT_WINDOW = ROOT / "src" / "ui" / "project_window.rs"
MAIN_MENU = ROOT / "src" / "ui" / "project_window" / "main_menu.rs"
CORNER = ROOT / "src" / "ui" / "project_window" / "corner.rs"
LAUNCH = ROOT / "src" / "ui" / "smoke" / "launch.rs"
WINDOW = ROOT / "src" / "ui" / "window.rs"
VIEW_HOST = ROOT / "src" / "ui" / "hosts" / "view_host.rs"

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
        self.assertIn("const DESK_LABEL_MARGIN", corner)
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


if __name__ == "__main__":
    unittest.main()
