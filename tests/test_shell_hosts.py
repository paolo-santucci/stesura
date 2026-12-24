#!/usr/bin/env python3
"""Static contract tests for the Milestone 6A shell hosts (no display needed)."""

import pathlib
import unittest

ROOT = pathlib.Path(__file__).resolve().parent.parent
PROJECT_WINDOW = ROOT / "src" / "ui" / "project_window.rs"
MAIN_MENU = ROOT / "src" / "ui" / "project_window" / "main_menu.rs"
CORNER = ROOT / "src" / "ui" / "project_window" / "corner.rs"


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


if __name__ == "__main__":
    unittest.main()
