#!/usr/bin/env python3
"""Keyboard smoke of the application shell (FR-24, FR-25, NFR-09, NFR-10).

Starts `stesura --keyboard-smoke <library> <report>`, sends real X11 key events
with xdotool and checks each effect in the report the app writes (spec 5.3).
Synthetic data only. X11 under Xvfb: it says nothing about Wayland or Orca.

    xvfb-run -a dbus-run-session -- python3 tests/keyboard_smoke.py [--features fixture]

The parsing, waiting and process tests of this file need no display:

    python3 -m unittest discover -s tests -p keyboard_smoke.py
"""
import argparse
import contextlib
import io
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time
import unittest

ROOT = Path(__file__).resolve().parents[1]
STEP_TIMEOUT = 5.0
STARTUP_TIMEOUT = 10.0
# NFR-09: the whole run, so that it stays cheap enough for every CI run.
BUDGET = 60.0
# How long a key that must do nothing is given to prove it (spec 7.3).
QUIET = 2.0
TAB_LIMIT = 15
# A single plain word: the chapter file that holds it is found byte for byte.
MARKER = "Quercus"
EXTERNAL = b"external\n"


class SmokeFailure(Exception):
    """An action of the shell did not have its effect; the message names it."""


def unmet(lines, expected, visible=True):
    """Returns the expected report lines that `lines` does not yet satisfy.

    Order is free: the app's signal handlers decide it, the spec does not.
    With `visible`, a `focus` line also needs a later `focus-visible true`.
    "focus *" stands for a focus change to any widget.
    """
    missing = []
    for wanted in expected:
        prefix = wanted[:-1] if wanted.endswith("*") else None
        found = [
            index
            for index, line in enumerate(lines)
            if line == wanted or (prefix is not None and line.startswith(prefix))
        ]
        if not found:
            missing.append(wanted)
        elif visible and wanted.startswith("focus "):
            states = [s for s in lines[found[-1]:] if s.startswith("focus-visible ")]
            if not states or states[0] != "focus-visible true":
                missing.append("focus-visible true")
    return missing


class Report:
    """Reads the report the app appends to, from offsets the caller marks."""

    def __init__(self, path, clock=time.monotonic, sleep=time.sleep):
        self.path = path
        self.clock = clock
        self.sleep = sleep

    def _complete(self):
        """The bytes up to the last newline: a half-written line stays unread."""
        try:
            data = self.path.read_bytes()
        except FileNotFoundError:
            return b""
        return data[: data.rfind(b"\n") + 1]

    def mark(self):
        return len(self._complete())

    def lines_since(self, mark):
        return self._complete()[mark:].decode("utf-8").splitlines()

    def wait(self, action, mark, expected, timeout=STEP_TIMEOUT, visible=True):
        """Waits until every expected line follows `mark`; returns those lines.

        # Raises
        SmokeFailure, naming the action and the missing lines, after `timeout`.
        """
        deadline = self.clock() + timeout
        while True:
            lines = self.lines_since(mark)
            missing = unmet(lines, expected, visible)
            if not missing:
                return lines
            if self.clock() >= deadline:
                names = ", ".join(repr(line) for line in missing)
                raise SmokeFailure(
                    f"{action}: no report line {names} within {timeout:g} s; got {lines}"
                )
            self.sleep(0.02)


@contextlib.contextmanager
def running_app(command, env=None):
    """Runs the app and ends its process however the block is left."""
    process = subprocess.Popen(command, env=env)
    try:
        yield process
    finally:
        process.terminate()
        try:
            process.wait(timeout=5)
        except subprocess.TimeoutExpired:
            process.kill()
            process.wait()


def xdotool(*arguments, timeout=STEP_TIMEOUT):
    try:
        return subprocess.check_output(
            ["xdotool", *arguments], text=True, timeout=timeout
        ).strip()
    except (OSError, subprocess.SubprocessError) as error:
        raise SmokeFailure(f"xdotool {' '.join(arguments)}: {error}") from error


class Keyboard:
    """Sends key events and checks what the app reported for each of them."""

    def __init__(self, report):
        self.report = report

    def press(self, action, key, *expected):
        mark = self.report.mark()
        xdotool("key", "--clearmodifiers", key)
        return self.report.wait(action, mark, expected)

    def type(self, action, text, *expected):
        mark = self.report.mark()
        xdotool("type", "--clearmodifiers", "--delay", "30", text)
        return self.report.wait(action, mark, expected)

    def tab_to(self, name):
        for _ in range(TAB_LIMIT):
            lines = self.press(f"Tab to {name}", "Tab", "focus *")
            focused = [line for line in lines if line.startswith("focus ")]
            if focused[-1] == f"focus {name}":
                return
        raise SmokeFailure(f"Tab to {name}: not reached in {TAB_LIMIT} presses")

    def activate(self, name, *expected):
        """Tabs to the named control and presses Enter on it."""
        self.tab_to(name)
        return self.press(f"Enter on {name}", "Return", *expected)


def recovery_steps(keys):
    """Postpones the interrupted save of the seeded book, then recovers it."""
    keys.activate("recovery-row", "focus cancel-recovery")
    keys.press(
        "Alt+C postpone recovery", "alt+c",
        "status recovery-postponed", "focus title-entry",
    )
    keys.activate("recovery-row", "focus cancel-recovery")
    keys.press(
        "Alt+R recover", "alt+r", "status recovered", "focus title-entry", "books 2"
    )


def write_and_autosave(keys, text):
    """Types into the manuscript; autosave must not move the focus (EC-34)."""
    lines = keys.type("write and autosave", text, "status unsaved", "status saved")
    moved = [line for line in lines if line.startswith("focus ")]
    if moved:
        raise SmokeFailure(f"write and autosave: focus moved while typing: {moved}")


def create_and_open_steps(keys):
    """Creates a book by Enter and by Alt+N, leaves by both keys, opens one."""
    in_manuscript = ("page manuscript", "focus editor")
    in_library = ("page library", "focus title-entry")
    keys.type("type first title", "Keyboard one")
    keys.press("Enter creates a book", "Return", *in_manuscript)
    write_and_autosave(keys, "Elisa")
    keys.press("Alt+Left back", "alt+Left", *in_library, "books 3")
    keys.type("type second title", "Keyboard two")
    keys.press("Alt+N creates a book", "alt+n", *in_manuscript)
    keys.press("Alt+L back", "alt+l", *in_library, "books 4")
    keys.activate("book-row", *in_manuscript)
    keys.press("Alt+Left after opening", "alt+Left", *in_library)


def fixture_steps(keys, enabled):
    """Primary+Alt+1/2 act once each in the fixture build, and never otherwise."""
    report = keys.report
    start = report.mark()
    actions = (("ctrl+alt+1", "fixture-first"), ("ctrl+alt+2", "fixture-second"))
    for key, name in actions:
        keys.press(name, key, *([f"action {name}"] if enabled else []))
    report.sleep(0.5 if enabled else QUIET)
    seen = [s for s in report.lines_since(start) if s.startswith("action fixture")]
    wanted = [f"action {name}" for _, name in actions] if enabled else []
    if seen != wanted:
        raise SmokeFailure(f"fixture keys: expected {wanted}, got {seen}")


def chapter_holding(library, text):
    found = [
        path
        for path in library.glob("books/*/manuscript/*.md")
        if text.encode() in path.read_bytes()
    ]
    if len(found) != 1:
        raise SmokeFailure(f"autosave: {len(found)} chapter files hold {text!r}")
    return found[0]


def retry_steps(keys, library):
    """A save refused after an external change stays refused and keeps the bytes.

    Runs last: the app keeps the unsaved text and refuses to leave the book.
    """
    keys.type("type third title", "Keyboard three")
    keys.press("Enter creates a book", "Return", "page manuscript", "focus editor")
    write_and_autosave(keys, MARKER)
    chapter = chapter_holding(library, MARKER)
    chapter.write_bytes(EXTERNAL)
    keys.type("save after external change", "x", "status not-saved")
    keys.activate("retry", "status not-saved")
    if chapter.read_bytes() != EXTERNAL:
        raise SmokeFailure("Enter on retry: the external chapter was overwritten")


def focus_window():
    found = xdotool(
        "search", "--sync", "--onlyvisible", "--name", "^Stesura$",
        timeout=STARTUP_TIMEOUT,
    )
    xdotool("windowfocus", "--sync", found.splitlines()[-1])


def run_smoke(binary, library, report_path, fixture):
    """Drives every action of the shell by key events (spec 5.1.6)."""
    started = time.monotonic()
    # C.UTF-8 keeps the English msgids, on which the mnemonics depend.
    env = {
        **os.environ,
        "GDK_BACKEND": "x11",
        "GTK_IM_MODULE": "simple",
        "LC_ALL": "C.UTF-8",
    }
    command = [str(binary), "--keyboard-smoke", str(library), str(report_path)]
    report = Report(report_path)
    keys = Keyboard(report)
    with running_app(command, env):
        report.wait("start", 0, ["ready", "books 2"], STARTUP_TIMEOUT)
        focus_window()
        recovery_steps(keys)
        create_and_open_steps(keys)
        fixture_steps(keys, fixture)
        retry_steps(keys, library)
    elapsed = time.monotonic() - started
    if elapsed >= BUDGET:
        raise SmokeFailure(f"run took {elapsed:.1f} s, budget {BUDGET:g} s")
    print(f"Keyboard smoke: all shell actions respond ({elapsed:.1f} s)")


def parse_arguments(argv):
    parser = argparse.ArgumentParser(description="Keyboard smoke of Stesura")
    parser.add_argument("--binary", type=Path, default=ROOT / "target/debug/stesura")
    parser.add_argument(
        "--features", choices=["fixture"],
        help="the binary was built with this feature: its keys must act",
    )
    parser.add_argument("--library-dir", type=Path, help="must not exist yet")
    return parser.parse_args(argv)


def main(argv=None, run=run_smoke):
    arguments = parse_arguments(argv)
    with tempfile.TemporaryDirectory() as work:
        library = arguments.library_dir or Path(work) / "library"
        # Never run on a directory that could hold a real library (EC-33).
        if library.exists():
            print(f"{library} already exists; refusing to run", file=sys.stderr)
            return 1
        try:
            run(
                arguments.binary.resolve(), library, Path(work) / "report",
                arguments.features == "fixture",
            )
        except SmokeFailure as failure:
            print(f"Keyboard smoke failed: {failure}", file=sys.stderr)
            return 1
    return 0


class FakeClock:
    """Deterministic time: sleeping advances it, nothing really waits."""

    def __init__(self):
        self.now = 0.0

    def __call__(self):
        return self.now

    def sleep(self, seconds):
        self.now += seconds


class ReportTests(unittest.TestCase):
    def setUp(self):
        work = tempfile.TemporaryDirectory()
        self.addCleanup(work.cleanup)
        self.path = Path(work.name) / "report"
        self.clock = FakeClock()
        self.report = Report(self.path, self.clock, self.clock.sleep)

    def append(self, text):
        with self.path.open("a", encoding="utf-8") as stream:
            stream.write(text)

    def test_should_find_expected_line_after_repeated_focus_lines(self):
        self.append("focus title-entry\nfocus title-entry\npage library\nbooks 2\n")

        lines = self.report.wait("start", 0, ["books 2"])

        self.assertEqual(lines[-1], "books 2")

    def test_should_ignore_lines_written_before_the_mark(self):
        self.append("page library\n")
        mark = self.report.mark()

        with self.assertRaises(SmokeFailure):
            self.report.wait("back", mark, ["page library"])

    def test_should_not_match_a_line_until_its_second_chunk_arrives(self):
        self.append("pag")
        self.assertEqual(self.report.lines_since(0), [])

        self.append("e library\n")

        self.assertEqual(self.report.lines_since(0), ["page library"])

    def test_should_accept_expected_lines_in_any_order(self):
        self.append("focus editor\nfocus-visible true\npage manuscript\n")

        lines = self.report.wait("open", 0, ["page manuscript", "focus editor"])

        self.assertEqual(len(lines), 3)

    def test_should_fail_after_five_seconds_naming_action_and_line(self):
        with self.assertRaisesRegex(SmokeFailure, "Alt\\+Left back.*page library.*5 s"):
            self.report.wait("Alt+Left back", 0, ["page library"])

        self.assertGreaterEqual(self.clock.now, 5.0)

    def test_should_require_focus_visible_after_a_focus_change(self):
        self.append("focus-visible true\nfocus retry\nfocus-visible false\n")

        with self.assertRaisesRegex(SmokeFailure, "focus-visible"):
            self.report.wait("Tab", 0, ["focus retry"])

    def test_should_not_require_focus_visible_when_told_so(self):
        self.append("focus title-entry\n")

        lines = self.report.wait("start", 0, ["focus title-entry"], visible=False)

        self.assertEqual(lines, ["focus title-entry"])


class ProcessTests(unittest.TestCase):
    SLEEPER = [sys.executable, "-c", "import time; time.sleep(60)"]

    def test_should_terminate_the_app_when_a_wait_raises(self):
        with self.assertRaises(SmokeFailure):
            with running_app(self.SLEEPER) as process:
                raise SmokeFailure("Alt+Left back: no report line")

        self.assertIsNotNone(process.poll())

    def test_should_exit_nonzero_and_name_the_action_when_a_step_fails(self):
        def fail(_binary, _library, _report, _fixture):
            raise SmokeFailure("Alt+Left back: no report line")

        errors = io.StringIO()
        with contextlib.redirect_stderr(errors):
            code = main(["--binary", sys.executable], run=fail)

        self.assertEqual((code, "Alt+Left back" in errors.getvalue()), (1, True))

    def test_should_refuse_an_existing_library_directory_before_starting(self):
        started = []
        with tempfile.TemporaryDirectory() as existing:
            with contextlib.redirect_stderr(io.StringIO()):
                code = main(
                    ["--binary", sys.executable, "--library-dir", existing],
                    run=lambda *arguments: started.append(arguments),
                )

        self.assertEqual((code, started), (1, []))


if __name__ == "__main__":
    sys.exit(main())
