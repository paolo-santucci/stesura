#!/usr/bin/env python3
"""Keyboard smoke of the application shell (FR-24, FR-25, NFR-09, NFR-10).

Starts `stesura --keyboard-smoke <library> <report>`, sends real X11 key events
with xdotool and checks each effect in the report the app writes (spec 5.3).
Synthetic data only. X11 under Xvfb: it says nothing about Wayland or Orca.

    xvfb-run -a dbus-run-session -- python3 tests/keyboard_smoke.py [--features fixture|alignment-fonts|cards|chapter-notes|covers|focus-mode|footnotes|goals|litrpg|more-exports|page-views|pen-names|poetry|read-aloud|screenplay|vim-keys|alignment-fonts,cards,chapter-notes,covers,focus-mode,footnotes,goals,litrpg,more-exports,page-views,pen-names,poetry,read-aloud,screenplay,vim-keys]

The run is divided into the parts of `PARTS`, one after another. Each starts the
application again on a new library, so no part waits for what another did, and
`--part NAME` runs one alone. New steps go in the part they belong to; a new subject,
such as an optional module, gets a part of its own.

The parsing, waiting and process tests of this file need no display:

    python3 -m unittest discover -s tests -p keyboard_smoke.py
"""
import argparse
import ast
import contextlib
import ctypes
import ctypes.util
import io
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import time
import tomllib
import unittest
import unittest.mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
import speech_service  # noqa: E402

ROOT = Path(__file__).resolve().parents[1]
STEP_TIMEOUT = 5.0
# Report lines a failed wait for a file shows.
REPORTS_SHOWN = 12
STARTUP_TIMEOUT = 10.0
# NFR-09: each part, so that it stays cheap enough for every CI run. A part that comes
# near it is divided; the limit is not raised.
BUDGET = 60.0
# How long a key that must do nothing is given to prove it (spec 7.3).
QUIET = 2.0
# A writer's look at the page between two Enter presses: longer than the second
# after which typing starts a new Undo group.
LOOK = 1.2
TAB_LIMIT = 15
# The last corner of the window of 1000 x 760, where no menu of the text opens. The
# pointer stays inside: without a window manager the keys can follow it out.
AWAY = ("990", "750")
# A single plain word: the chapter file that holds it is found byte for byte.
MARKER = "Quercus"
EXTERNAL = b"external\n"


# The actions of spec 5.1.11. The app reports `action <name>` after one ran, so
# a line proves the key took effect; a disabled action reports nothing.
ACTIONS = (
    "win.undo", "win.redo", "win.check-spelling",
    "win.bold", "win.italic", "win.underline",
    "win.strike", "win.flush", "win.body-paragraph",
    "win.rename-chapter", "win.page-kind", "win.number-by-part", "win.new-chapter",
    "win.move-chapter-up", "win.move-chapter-down",
    "win.split-chapter", "win.merge-previous", "win.delete-chapter",
    "win.toggle-book-pane", "win.toggle-margin-pane",
    "win.next-region", "win.previous-region",
    "win.previous-chapter", "win.next-chapter",
    "win.next-placeholder", "win.previous-placeholder",
    "win.placeholder", "win.move-to-darlings", "win.dismiss-sketch",
    "win.go-to",
    "win.find", "win.find-replace", "win.find-next", "win.find-previous",
    "win.zoom-in", "win.zoom-out", "win.zoom-reset",
    "win.show-shortcuts", "win.about", "win.fullscreen", "win.library",
    "win.take-snapshot", "win.snapshots", "win.preview", "win.export", "win.export-chapter",
    "win.email-draft",
    "win.preferences", "win.show-view",
    "win.replace-misspelling", "win.add-personal-word", "win.remove-personal-word",
)
# The choice of a page view: three entries of the main menu, one action.
PAGE_LAYOUT = "win.page-layout"
# The key of the Footnotes module, in the builds that have it.
FOOTNOTE = "win.footnote"
# In the shortcut table, but the window has them only while Focus Mode is on.
FOCUS_ACTIONS = ("win.focus-mode", "win.typewriter-scrolling")
# In the shortcut table, but the window has it only while Poetry is on.
POETRY = "win.poetry"
OTHER_FONT = "Liberation Serif"
POETRY_PARAGRAPH = "win.poetry-paragraph"
# Where the voice of the smoke listens, beside the library of the part.
SPEECH_SOCKET = "speech.sock"
# The popover of Goals and Sprints, only in a build with that module.
GOALS = "win.goals"
# Actions the keys drive that the shortcut table does not list. A name here
# needs a step that presses its key; the vocabulary test compares both lists.
EXTRA_ACTIONS = (
    "win.show-view",
    "win.replace-misspelling", "win.add-personal-word", "win.remove-personal-word",
)

# The F6 regions besides the page, in bible 6.1 order (the page is "editor").
# The app names their widgets so that a `focus` line can carry them.
REGION_FOCUS_NAMES = ("corner-status", "book-pane", "margin-pane", "header-bar")
# What the report names the focus on a MARGIN section row, one level inside
# the pane that F6 reaches (FR-10, spec 5.1.11: the pane root stays the target).
MARGIN_SECTION_FOCUS = "margin-section"
# F6 lands on the first button of the header, Back to Library (bible 6.1), which
# carries a name of its own.
HEADER_FIRST_FOCUS = "library-button"


class SmokeFailure(Exception):
    """An action of the shell did not have its effect; the message names it."""


def action_line(name):
    """The report line of an action that ran.

    # Raises
    SmokeFailure when `name` is not an action of spec 5.1.11.
    """
    if name not in (*ACTIONS, *FOCUS_ACTIONS, PAGE_LAYOUT, FOOTNOTE, GOALS, POETRY, POETRY_PARAGRAPH):
        raise SmokeFailure(f"{name}: not an action of the shortcut table")
    return f"action {name}"


def undriven_actions(driven, actions=ACTIONS):
    """The actions of the build that no step drove, sorted."""
    return sorted(name for name in actions if name not in driven)


def check_driven(driven, actions=ACTIONS):
    """Fails naming every action no step of the run drove (NFR-01).

    # Raises
    SmokeFailure listing the actions that have no key path in the run.
    """
    missing = undriven_actions(driven, actions)
    if missing:
        raise SmokeFailure(f"no step drove the action(s): {', '.join(missing)}")


def check_accessible_names(lines):
    """Fails naming the type of every control the app reported without a name.

    The app writes `unnamed <WidgetType>` for a control of the tree dump that
    has no accessible name (NFR-01).

    # Raises
    SmokeFailure listing each widget type once, in first-seen order.
    """
    types = []
    for line in lines:
        kind = line.removeprefix("unnamed ") if line.startswith("unnamed ") else None
        if kind is not None and kind not in types:
            types.append(kind)
    if types:
        raise SmokeFailure(f"controls without an accessible name: {', '.join(types)}")


def manifest_titles(library):
    """Every title a `book.toml` of the library holds, books and chapters."""
    titles = set()
    for manifest in library.glob("books/*/book.toml"):
        for line in manifest.read_text(encoding="utf-8").splitlines():
            match = re.fullmatch(r'\s*title = "(.*)"', line)
            if match:
                titles.add(match.group(1))
    return titles


def wait_for_titles(report, library, wanted, action, timeout=STEP_TIMEOUT):
    """Waits until the manifests hold exactly the titles `wanted`.

    # Raises
    SmokeFailure naming `action` and both title sets after `timeout`.
    """
    deadline = report.clock() + timeout
    while True:
        titles = manifest_titles(library)
        if titles == wanted:
            return
        if report.clock() >= deadline:
            raise SmokeFailure(
                f"{action}: book.toml titles {sorted(titles)}, wanted {sorted(wanted)}"
            )
        report.sleep(0.02)


def manifest_holds(library, title):
    """True when a `book.toml` of the library holds exactly this title."""
    return title in manifest_titles(library)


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
def running_app(command, env=None, cwd=None):
    """Runs the app and ends its process however the block is left."""
    process = subprocess.Popen(command, env=env, cwd=cwd)
    try:
        yield process
    finally:
        process.terminate()
        try:
            process.wait(timeout=5)
        except subprocess.TimeoutExpired:
            process.kill()
            process.wait()


MODIFIER_KEYSYMS = {"ctrl": "Control_L", "shift": "Shift_L", "alt": "Alt_L"}
FUNCTION_KEY = re.compile(r"(^|\+)F\d+$")


def chord_keysyms(key):
    """The keysyms of a chord such as "shift+F9", modifiers first.

    # Raises
    SmokeFailure for a modifier that is not ctrl, shift or alt.
    """
    *modifiers, last = key.split("+")
    unknown = [name for name in modifiers if name not in MODIFIER_KEYSYMS]
    if unknown:
        raise SmokeFailure(f"{key}: no keysym for modifier {unknown[0]!r}")
    return [MODIFIER_KEYSYMS[name] for name in modifiers] + [last]


def needs_xtest(key):
    """True for function keys: xdotool 3.2016 adds Alt to them under Xvfb, so
    F2 would reach the app as Alt+F2. XTest sends the keycode as it is."""
    return FUNCTION_KEY.search(key) is not None


def xtest_chord(key):
    """Presses the chord with the XTest extension and releases it, last first."""
    x11 = ctypes.CDLL(ctypes.util.find_library("X11") or "libX11.so.6")
    xtst = ctypes.CDLL(ctypes.util.find_library("Xtst") or "libXtst.so.6")
    x11.XOpenDisplay.restype = ctypes.c_void_p
    x11.XStringToKeysym.restype = ctypes.c_ulong
    x11.XKeysymToKeycode.restype = ctypes.c_ubyte
    x11.XKeysymToKeycode.argtypes = [ctypes.c_void_p, ctypes.c_ulong]
    display = x11.XOpenDisplay(None)
    if not display:
        raise SmokeFailure(f"{key}: cannot open the X display")
    try:
        codes = [
            x11.XKeysymToKeycode(display, x11.XStringToKeysym(name.encode()))
            for name in chord_keysyms(key)
        ]
        for code in codes:
            xtst.XTestFakeKeyEvent(ctypes.c_void_p(display), code, 1, 0)
        for code in reversed(codes):
            xtst.XTestFakeKeyEvent(ctypes.c_void_p(display), code, 0, 0)
        x11.XFlush(ctypes.c_void_p(display))
    finally:
        x11.XCloseDisplay(ctypes.c_void_p(display))


def send_key(key):
    if needs_xtest(key):
        xtest_chord(key)
    else:
        xdotool("key", "--clearmodifiers", key)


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
        # The actions a step drove, for the check that none was left out.
        self.driven = set()

    def press(self, action, key, *expected, visible=True):
        mark = self.report.mark()
        send_key(key)
        return self.report.wait(action, mark, expected, visible=visible)

    def act(self, name, key, *expected, visible=True):
        """Presses `key` and waits for the report of the action `name` (5.1.11)."""
        lines = self.press(
            f"{key} {name}", key, action_line(name), *expected, visible=visible
        )
        self.driven.add(name)
        return lines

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
    keys.activate("recovery-tile", "focus cancel-recovery")
    keys.press(
        "Alt+C postpone recovery", "alt+c",
        "status recovery-postponed", "focus recovery-tile",
    )
    keys.press("Enter on recovery-tile", "Return", "focus cancel-recovery")
    keys.press(
        "Alt+R recover", "alt+r", "status recovered", "focus book-tile", "books 2"
    )


def write_and_autosave(keys, text):
    """Types into the manuscript; autosave must not move the focus (EC-34)."""
    lines = keys.type("write and autosave", text, "status unsaved", "status saved")
    moved = [line for line in lines if line.startswith("focus ")]
    if moved:
        raise SmokeFailure(f"write and autosave: focus moved while typing: {moved}")


def create_and_open_steps(keys):
    """Creates a book by the button and by Ctrl+N, leaves both, opens one (LIB-01)."""
    in_manuscript = ("page manuscript", "focus editor")
    in_library = ("page library", "focus book-tile")
    keys.activate("new-book", *in_manuscript)
    write_and_autosave(keys, "Elisa")
    keys.press("Alt+Left back", "alt+Left", *in_library, "books 3")
    keys.press("Ctrl+N creates a book", "ctrl+n", *in_manuscript)
    # The back button has no mnemonic since M6 (icon only): Alt+Left is the key.
    keys.press("Alt+Left back again", "alt+Left", *in_library, "books 4")
    keys.press("Enter opens the book in focus", "Return", *in_manuscript)
    keys.press("Alt+Left after opening", "alt+Left", *in_library)
    for key in ("ctrl+plus", "ctrl+minus", "ctrl+0"):
        keys.press(f"{key} on the shelf", key)
    keys.press("Ctrl+F searches the library", "ctrl+f", "focus library-search")
    keys.type("search for a book", "key")
    # The writer looks at what it found.
    keys.report.sleep(LOOK)
    keys.press("Escape closes the search", "Escape", "focus book-tile", visible=False)


FIXTURE_KEYS = (("ctrl+alt+1", "fixture-first"), ("ctrl+alt+2", "fixture-second"))


def fixture_steps(keys, enabled):
    """Primary+Alt+1/2; what they did is for `check_fixture_actions`."""
    for key, name in FIXTURE_KEYS:
        keys.press(name, key, *([f"action {name}"] if enabled else []))


def check_fixture_actions(lines, enabled):
    """The keys of the fixture acted once each in its build, and never otherwise.

    `lines` are those of the whole run, so a late action is found without a wait.
    """
    seen = [line for line in lines if line.startswith("action fixture")]
    wanted = [f"action {name}" for _, name in FIXTURE_KEYS] if enabled else []
    if seen != wanted:
        raise SmokeFailure(f"fixture keys: expected {wanted}, got {seen}")


def must_stay_quiet(keys, action, *keys_pressed):
    """The keys do nothing: no `action` line follows them within QUIET (EC-04)."""
    report = keys.report
    start = report.mark()
    for key in keys_pressed:
        send_key(key)
    report.sleep(QUIET)
    seen = [line for line in report.lines_since(start) if line.startswith("action ")]
    if seen:
        raise SmokeFailure(f"{action}: the keys acted: {seen}")


def edit_steps(keys):
    """Undo, Redo and the marks of an open book (FR-02, FR-11, FR-42)."""
    must_stay_quiet(keys, "Ctrl+Z with nothing to undo", "ctrl+z")
    keys.type("type a word", "Alpha", "status unsaved", "status saved")
    keys.act("win.undo", "ctrl+z")
    keys.act("win.redo", "ctrl+shift+z")
    keys.press("select the line", "shift+Home")
    keys.act("win.bold", "ctrl+b")
    keys.act("win.italic", "ctrl+i")
    keys.act("win.underline", "ctrl+u")
    keys.press("collapse the selection", "End")


def chapter_steps(keys):
    """Rename, new chapter, chapter jumps and the key the page keeps (FR-29..FR-51)."""
    keys.act("win.rename-chapter", "F2")
    keys.press("Escape closes the rename popover", "Escape", "focus editor", visible=False)
    keys.act("win.new-chapter", "ctrl+shift+t")
    keys.type("type in the new chapter", "Beta", "status unsaved", "status saved")
    # On the page this key is GTK's paragraph selection, not a chapter move.
    must_stay_quiet(keys, "Shift+Ctrl+Up on the page", "ctrl+shift+Up", "Right")
    keys.act("win.previous-chapter", "ctrl+Prior")
    keys.act("win.next-chapter", "ctrl+Next")


def chapter_files(library):
    return set(library.glob("books/*/manuscript/*.md"))


def enter_gesture_steps(keys, library):
    """Enter three times makes a chapter, however long the writer looks (DOC-02).

    In a book of its own, so that the other steps keep the chapters they expect.
    """
    keys.press("Ctrl+N creates the Enter book", "ctrl+n", "page manuscript", "focus editor")
    write_and_autosave(keys, "Alpha")
    before = len(chapter_files(library))
    for _ in range(3):
        send_key("Return")
        keys.report.sleep(LOOK)
    made = len(chapter_files(library)) - before
    if made != 1:
        raise SmokeFailure(f"Enter three times: {made} new chapter files, wanted 1")
    # The caret is in the new chapter: the next words are its text.
    write_and_autosave(keys, "Gamma")
    if chapter_holding(library, "Gamma").read_text(encoding="utf-8").strip() != "Gamma":
        raise SmokeFailure("Enter three times: the text is not alone in the new chapter")
    keys.press("Alt+Left leaves the Enter book", "alt+Left", "page library", "focus book-tile")


def view_steps(keys):
    """Zoom, Go to, the shortcuts dialog and the panes (FR-27, FR-48, FR-54, FR-58)."""
    keys.act("win.zoom-in", "ctrl+plus")
    keys.act("win.zoom-in", "ctrl+equal")
    keys.act("win.zoom-out", "ctrl+minus")
    keys.act("win.zoom-reset", "ctrl+0")
    # A dialog takes the focus after the action ran; Escape before that is lost.
    keys.act("win.go-to", "ctrl+l", "focus go-to", visible=False)
    keys.press("Escape closes Go to", "Escape", "focus editor", visible=False)
    keys.act("win.show-shortcuts", "ctrl+question", "focus other", visible=False)
    keys.press("Escape closes the shortcuts", "Escape", "focus editor", visible=False)
    # There is no window manager here, so only that the key asks can be seen.
    for _ in range(2):
        keys.act("win.fullscreen", "F11")
    for _ in range(2):
        keys.act("win.toggle-book-pane", "F9")
    for _ in range(2):
        keys.act("win.toggle-margin-pane", "shift+F9")


# The menu-only actions, reached from the first item of the primary menu.
MENU_ONLY_ACTIONS = (
    "win.strike", "win.flush", "win.body-paragraph",
    "win.split-chapter", "win.merge-previous", "win.delete-chapter",
)
# The entries of the menu that open a dialog, which Escape closes.
MENU_DIALOGS = ("win.about", "win.preferences")


def last_menu_line(lines, key):
    """The last `menu` report line among `lines`, the menu `key` opened.

    # Raises
    SmokeFailure naming `key` when no menu was reported.
    """
    menus = [line for line in lines if line.startswith("menu ")]
    if not menus:
        raise SmokeFailure(f"{key}: no `menu` report line, so no menu opened")
    return menus[-1]


def menu_lists(line, action):
    """True when the `menu` report line lists `action`, enabled or not."""
    items = line.removeprefix("menu ").split(",")
    return action in items or f"{action}!" in items


def check_menu_lists(line, action, key):
    """Fails naming `action` and `key` when the menu `key` opened lacks it.

    # Raises
    SmokeFailure when `line` does not list `action`.
    """
    if not menu_lists(line, action):
        raise SmokeFailure(f"{key}: the menu does not list {action}; menu line {line!r}")


def menu_keys(line, action):
    """The keys from the first item of a menu to `action`.

    `line` is a report line `menu <action>[!],...` in display order, `!` marking
    an item that is disabled or hidden, which the arrow keys skip. `[` is an item
    that opens a submenu and the items up to `]` are in it; the submenu opens with
    the focus on its title, one Down before its first item.

    # Raises
    SmokeFailure naming `action` when the menu lacks it or lists it disabled.
    """
    items = line.removeprefix("menu ").split(",") if line != "menu " else []
    # One pass that keeps the keys to the item at hand, outside and inside a submenu.
    outer, inner = 0, None
    for item in items:
        if item == "[":
            inner = 1
        elif item == "]":
            outer, inner = outer + 1, None
        elif item == action:
            return ["Down"] * outer + (["Return"] + ["Down"] * inner if inner else [])
        elif item.endswith("!"):
            continue
        elif inner:
            inner += 1
        else:
            outer += 1
    state = "disabled" if action + "!" in items else "not in the menu"
    raise SmokeFailure(f"{action}: {state}; menu line {line!r}")


# What the fixture module adds to the menus, by action (spec FR-33).
FIXTURE_MAIN_ENTRY = "win.fixture-first"
FIXTURE_ROW_ENTRY = "win.fixture-second"


def menu_steps(keys, fixture):
    """The actions that live in the primary menu only, reached with F10.

    The keys come from the `menu` line the app reports as the menu opens,
    so a section added to the menu moves them without a literal changing.
    """
    for name in MENU_DIALOGS + MENU_ONLY_ACTIONS:
        lines = keys.press(
            f"F10 opens the menu for {name}", "F10",
            "focus header-bar", "menu *", visible=False,
        )
        line = last_menu_line(lines, "F10")
        if fixture:
            check_menu_lists(line, FIXTURE_MAIN_ENTRY, "F10")
        for key in menu_keys(line, name):
            send_key(key)
        if name in MENU_DIALOGS:
            keys.act(name, "Return", "focus other", visible=False)
            keys.press(f"Escape closes {name}", "Escape", "focus editor", visible=False)
            continue
        # The menu closes on its own, and the author is back in the text (NAT-04).
        keys.act(name, "Return", "focus editor", visible=False)
    keys.act("win.new-chapter", "ctrl+shift+t")


def row_menu_steps(keys):
    """Shift+F10 on the focused chapter row opens its menu, Escape closes it."""
    lines = keys.press("Shift+F10 opens the row menu", "shift+F10", "menu *", visible=False)
    last_menu_line(lines, "Shift+F10")
    keys.press("Escape closes the row menu", "Escape", visible=False)


def to_book_pane(keys):
    """From the page, F6 visits the corner status and then the BOOK pane."""
    keys.act("win.next-region", "F6", "focus corner-status")
    keys.act("win.next-region", "F6", "focus book-pane")


# Presses after the row menu opens that reach Rename: Down to it, then Return.
RENAME_PRESS_LIMIT = 2


def rename_steps(keys, library, fixture):
    """Rename from the row menu with keys alone (FR-29, FR-35, EC-23).

    Escape leaves the title as it was; Return commits the typed one, and the
    caret is back on the page in both cases.
    """
    for attempt, (title, leave) in enumerate((("Discarded", "Escape"), ("Renamed", "Return"))):
        if attempt:
            to_book_pane(keys)
        before = manifest_titles(library)
        lines = keys.press(
            "Shift+F10 opens the row menu", "shift+F10", "menu *", visible=False
        )
        line = last_menu_line(lines, "Shift+F10")
        if fixture:
            check_menu_lists(line, FIXTURE_ROW_ENTRY, "Shift+F10")
        downs = len(menu_keys(line, "win.rename-chapter"))
        if downs + 1 > RENAME_PRESS_LIMIT:
            raise SmokeFailure(f"Rename needs {downs + 1} presses after the menu opens")
        for _ in range(downs):
            send_key("Down")
        keys.act("win.rename-chapter", "Return", visible=False)
        keys.type(f"type {title}", title)
        keys.press(f"{leave} leaves the title", leave, "focus editor", visible=False)
        wanted = before | {title} if leave == "Return" else before
        wait_for_titles(keys.report, library, wanted, f"{leave} on Rename")


def manifests_hold(library, line):
    """True when a book has `line` in its manifest."""
    manifests = library.glob("books/*/book.toml")
    return any(line in path.read_text(encoding="utf-8").splitlines() for path in manifests)


def row_action(keys, name, *expected):
    """From the page, runs `name` from the menu of the row of the caret's page."""
    to_book_pane(keys)
    lines = keys.press("Shift+F10 opens the row menu", "shift+F10", "menu *", visible=False)
    for key in menu_keys(last_menu_line(lines, "Shift+F10"), name):
        send_key(key)
    keys.act(name, "Return", *expected, visible=False)


def page_kind_steps(keys, library):
    """A page becomes a Part, the chapters count from 1 in it, and back (DOC-04, ROW-04)."""
    part, by_part = 'kind = "part"', "restart_numbering_by_part = true"
    # The access keys of the menu of the kinds: _Part and C_hapter.
    row_action(keys, "win.page-kind", "focus other")
    keys.press("P makes the page a Part", "p", "focus editor", visible=False)
    wait_for_book(keys, "P", lambda: manifests_hold(library, part))
    row_action(keys, "win.number-by-part")
    wait_for_book(keys, "Number by Part", lambda: manifests_hold(library, by_part))
    keys.press("Escape goes back to the page", "Escape", "focus editor", visible=False)
    row_action(keys, "win.number-by-part")
    wait_for_book(keys, "Number by Part, again", lambda: not manifests_hold(library, by_part))
    keys.press("Escape goes back to the page", "Escape", "focus editor", visible=False)
    row_action(keys, "win.page-kind", "focus other")
    keys.press("H makes the page a chapter", "h", "focus editor", visible=False)
    wait_for_book(keys, "H", lambda: not manifests_hold(library, part))


def region_steps(keys, library, fixture):
    """F6 visits the regions in bible 6.1 order; the BOOK pane moves chapters (FR-32, FR-49)."""
    keys.act("win.toggle-margin-pane", "shift+F9")
    for name in REGION_FOCUS_NAMES + ("editor",):
        landing = HEADER_FIRST_FOCUS if name == "header-bar" else name
        keys.act("win.next-region", "F6", f"focus {landing}")
        if name == "margin-pane":
            keys.press("Tab to the MARGIN section row", "Tab", f"focus {MARGIN_SECTION_FOCUS}")
    keys.act("win.previous-region", "shift+F6", f"focus {HEADER_FIRST_FOCUS}")
    keys.act("win.next-region", "F6", "focus editor")
    keys.act("win.next-region", "F6", "focus corner-status")
    keys.act("win.next-region", "F6", "focus book-pane")
    row_menu_steps(keys)
    rename_steps(keys, library, fixture)
    page_kind_steps(keys, library)
    to_book_pane(keys)
    keys.act("win.move-chapter-up", "ctrl+shift+Up")
    keys.act("win.move-chapter-down", "ctrl+shift+Down")


def preferences_steps(keys):
    """Ctrl+, opens Preferences and Escape closes it."""
    keys.act("win.preferences", "ctrl+comma", "focus other", visible=False)
    keys.press("Escape closes Preferences", "Escape", "focus editor", visible=False)


def output_steps(keys):
    """The preview, the choice of the format and the file chooser open by their keys and close with Escape."""
    keys.act("win.preview", "ctrl+shift+p", "focus preview-page", visible=False)
    keys.press("Escape closes the preview", "Escape", "focus editor", visible=False)
    keys.act("win.export", "ctrl+shift+e", "focus other", visible=False)
    keys.press("Escape closes the choice of the format", "Escape", "focus editor", visible=False)
    # Enter goes on with the format of the last time, to the file chooser.
    keys.act("win.export", "ctrl+shift+e", "focus other", visible=False)
    keys.press("Enter opens the file chooser", "Return")
    # In place of the desktop's, the file chooser of GTK.
    focus_window("^Export Book$")
    keys.press("Escape closes the file chooser", "Escape")
    focus_window()
    keys.act("win.email-draft", "ctrl+e", "focus other", visible=False)
    keys.press("Escape closes the email draft", "Escape", "focus editor", visible=False)
    row_action(keys, "win.export-chapter", "focus other")
    keys.press(
        "Escape closes the choice of the format of a chapter", "Escape",
        "focus book-pane", visible=False,
    )
    keys.press("Escape goes back to the page", "Escape", "focus editor", visible=False)


def choose_layout(keys, entry, focus):
    """Picks the entry `entry` of the page views, counted from 0, in the main menu."""
    lines = keys.press(
        "F10 opens the menu for a page view", "F10",
        "focus header-bar", "menu *", visible=False,
    )
    for key in menu_keys(last_menu_line(lines, "F10"), PAGE_LAYOUT) + ["Down"] * entry:
        send_key(key)
    keys.act(PAGE_LAYOUT, "Return", focus, visible=False)


def page_view_steps(keys, library):
    """Writes, corrects and selects on pages by keys alone (FR-27, FR-28, KEY-05).

    The accent comes from a dead key, which GTK's simple input method composes: the
    letter reaches the book only when the composition ends.
    """
    keys.act("win.new-chapter", "ctrl+shift+t")
    for entry in (1, 2):
        choose_layout(keys, entry, "focus pages")
        word = f"Pagina{entry}"
        keys.type("type on the page", f"{word} perch", "status saved")
        keys.press("a dead key", "dead_acute")
        keys.press("the letter it waits for", "e")
        keys.type("go on after the accent", " no")
        wait_for_text(keys.report, library, f"{word} perché no")
        keys.act("win.undo", "ctrl+z")
        keys.act("win.redo", "ctrl+shift+z")
        keys.press("select a word", "ctrl+shift+Left")
        keys.press("write over it", "Delete")
        wait_for_text(keys.report, library, f"{word} perché ")
        keys.press("select the line", "shift+Home")
        keys.act("win.bold", "ctrl+b")
        keys.press("to the end", "ctrl+End")
        keys.press("a new paragraph", "Return")
        # The commands of the page work here too, and give the focus back.
        keys.act("win.placeholder", "ctrl+shift+x", "focus note-popover", visible=False)
        keys.type("type the reminder", "Ask")
        keys.press("Escape keeps the reminder", "Escape", "focus pages", visible=False)
        keys.act("win.zoom-in", "ctrl+plus")
        keys.press("the menu of the text", "shift+F10", "focus text-menu", visible=False)
        keys.press("Escape closes it", "Escape", "focus pages", visible=False)
        keys.act("win.previous-chapter", "ctrl+Prior")
        keys.act("win.next-chapter", "ctrl+Next")
        keys.press("to the end", "ctrl+End")
    choose_layout(keys, 0, "focus editor")


def focus_steps(keys, library):
    """Writes with the page dimmed and the line held, then turns both off (EDT-08)."""
    for word in ("Attenta", None):
        keys.act("win.focus-mode", "ctrl+shift+f")
        lines = keys.press(
            "F10 opens the menu for typewriter scrolling", "F10",
            "focus header-bar", "menu *", visible=False,
        )
        for key in menu_keys(last_menu_line(lines, "F10"), "win.typewriter-scrolling"):
            send_key(key)
        keys.act("win.typewriter-scrolling", "Return", "focus editor", visible=False)
        if word:
            keys.type("type on the held line", f" {word}", "status saved")
            wait_for_text(keys.report, library, word)
            keys.act("win.undo", "ctrl+z")


def goals_steps(keys, library):
    """Starts a sprint of words and ends it by keys alone (GOA-02, KEY-05).

    Return starts nothing on the page of the goals: only a running sprint puts End Sprint
    under the focus, whose Return goes back to the text.
    """
    keys.act(GOALS, "ctrl+shift+o", "focus goals", visible=False)
    keys.press("Return opens the page of the sprint", "Return", visible=False)
    keys.type("the words of the sprint", "250")
    keys.press("Return starts it", "Return", "focus editor", visible=False)
    keys.type("write in the sprint", " vela")
    wait_for_text(keys.report, library, " vela")
    keys.act(GOALS, "ctrl+shift+o", "focus goals", visible=False)
    keys.press("Return ends the sprint", "Return", "focus editor", visible=False)
    keys.act(GOALS, "ctrl+shift+o", "focus goals", visible=False)
    keys.press("Escape goes back to the text", "Escape", "focus editor", visible=False)


def wait_for_text(report, library, text):
    """Waits until a chapter of any book holds `text`."""
    deadline = report.clock() + STEP_TIMEOUT
    while report.clock() < deadline:
        files = library.glob("books/*/manuscript/*.md")
        if any(text.encode() in path.read_bytes() for path in files):
            return
        report.sleep(0.05)
    raise SmokeFailure(f"no chapter holds {text!r}")


def view_keys(fixture):
    """The keys of Notes, Structure and Darlings: the fixture's view comes before them."""
    return ("ctrl+3", "ctrl+4", "ctrl+5") if fixture else ("ctrl+2", "ctrl+3", "ctrl+4")


def view_switch_steps(keys, fixture):
    """Ctrl and a digit go to each view and back to the page (FR-03, HD-13)."""
    if fixture:
        keys.act("win.show-view", "ctrl+2", "focus *", visible=False)
    for key, page in zip(view_keys(fixture), ("notes-page", "structure-page", "darlings-page")):
        keys.act("win.show-view", key, f"focus {page}", visible=False)
    keys.act("win.show-view", "ctrl+1", "focus editor", visible=False)


def wait_for_items(report, library, folder, text, action):
    """Waits until exactly one file of `folder` in any book holds `text`."""
    deadline = report.clock() + STEP_TIMEOUT
    while report.clock() < deadline:
        files = library.glob(f"books/*/{folder}/*.md")
        if sum(text.encode() in path.read_bytes() for path in files) == 1:
            return
        report.sleep(0.05)
    # What is there instead tells a lost key from a save that did not come.
    held = [path.read_text(encoding="utf-8") for path in sorted(library.glob(f"books/*/{folder}/*.md"))]
    raise SmokeFailure(
        f"{action}: not one file of {folder} holds {text!r}, but {held}; "
        f"last reports {report.lines_since(0)[-REPORTS_SHOWN:]}"
    )


def author_steps(keys, library, features):
    """Placeholders, Darlings and notes with keys alone (NOT-01, NOT-02, NOT-04)."""
    notes, _, darlings = view_keys("fixture" in features)
    # In a chapter just made, still empty: its popover stays open for the words.
    keys.act("win.new-chapter", "ctrl+shift+t")
    keys.act("win.placeholder", "ctrl+shift+x", "focus note-popover", visible=False)
    keys.type("type a reminder in an empty chapter", "Later")
    keys.press("Escape keeps that reminder", "Escape", "focus editor", visible=False)
    # A placeholder is three steps: the key, the words, Escape (BEN-05).
    keys.act("win.placeholder", "ctrl+shift+x", "focus note-popover", visible=False)
    keys.type("type the reminder", "Ask")
    keys.press("Escape keeps the reminder", "Escape", "focus editor", visible=False)
    keys.act("win.next-placeholder", "ctrl+j")
    keys.act("win.previous-placeholder", "ctrl+shift+j")
    keys.act("win.placeholder", "ctrl+shift+x", "focus note-popover", visible=False)
    keys.press("Tab to Resolve", "Tab", "focus *", visible=False)
    keys.press("Return resolves", "Return", "focus editor", visible=False)

    # A selection goes to the Darlings in one step (BEN-07) and comes back.
    keys.type("type a passage", " Lantern")
    keys.press("select the passage", "ctrl+shift+Left")
    keys.act("win.move-to-darlings", "ctrl+shift+d")
    wait_for_items(keys.report, library, "darlings", "Lantern", "Shift+Ctrl+D")
    keys.act("win.show-view", darlings, "focus darlings-page", visible=False)
    keys.press("Tab to the first control", "Tab", "focus darlings-page")
    keys.press("Return restores", "Return", "focus editor", visible=False)

    # A note is written in its view, and Undo works there.
    keys.act("win.show-view", notes, "focus notes-page", visible=False)
    if "chapter-notes" in features:
        # From the sheet, over the button for the notes of the book, to the note.
        keys.press("Tab to the page button", "Tab", "focus notes-page")
    keys.press("Tab to the note", "Tab", "focus notes-page", visible=False)
    keys.type("write a note", "Tide")
    wait_for_items(keys.report, library, "notes", "Tide", "a note")
    keys.act("win.undo", "ctrl+z")
    keys.act("win.redo", "ctrl+shift+z")
    keys.act("win.show-view", "ctrl+1", "focus editor", visible=False)


def snapshot_steps(keys, library):
    """A snapshot is one key; the menu opens the list, and Return reads and restores (BEN-15)."""
    snapshots = lambda: len(list(library.glob("books/*/history/*/snapshot.toml")))
    keys.type("type before the snapshot", " Compass", "status saved")
    before = snapshots()
    keys.act("win.take-snapshot", "ctrl+s")
    wait_for_book(keys, "Ctrl+S", lambda: snapshots() > before)
    lines = keys.press(
        "F10 opens the menu for the snapshots", "F10",
        "focus header-bar", "menu *", visible=False,
    )
    for key in menu_keys(last_menu_line(lines, "F10"), "win.snapshots"):
        send_key(key)
    keys.act("win.snapshots", "Return", "focus margin-section", visible=False)
    keys.press("Return reads the snapshot", "Return", "focus snapshot-page", visible=False)
    keys.press("Escape goes back to the list", "Escape", "focus margin-section", visible=False)
    keys.act("win.show-view", "ctrl+1", "focus editor", visible=False)
    # Snapshots… opened the pane; the later steps start with it closed.
    keys.act("win.toggle-margin-pane", "shift+F9")


def sketch_holds(library, folder, text):
    return any(
        text.encode() in path.read_bytes() for path in library.glob(f"books/*/{folder}/*.md")
    )


def wait_for_book(keys, action, done):
    """Waits until the files of the book are as `done` wants them.

    # Raises
    SmokeFailure naming the action after STEP_TIMEOUT.
    """
    deadline = keys.report.clock() + STEP_TIMEOUT
    while not done():
        if keys.report.clock() > deadline:
            raise SmokeFailure(f"{action}: the book does not have it")
        keys.report.sleep(0.05)


def chapter_count(library):
    """The chapters of every book."""
    manifests = library.glob("books/*/book.toml")
    return sum(path.read_text(encoding="utf-8").count("[[chapters]]") for path in manifests)


def undo_to(keys, library, count, titles, words):
    """Undo gives back the chapters and titles there were, and no sketch with a word."""

    def sketched():
        return any(sketch_holds(library, folder, word) for folder in ("notes", "sections") for word in words)

    for _ in range(30):
        if (chapter_count(library), manifest_titles(library)) == (count, titles) and not sketched():
            keys.act("win.show-view", "ctrl+1", "focus editor", visible=False)
            return
        keys.act("win.undo", "ctrl+z")
        keys.report.sleep(0.2)
    raise SmokeFailure("Undo: the book is not as it was before the Structure view")


def structure_steps(keys, library, fixture):
    """The Outline with keys alone: write, new, tuck, move, promote (OUT-03, OUT-04, MC-02)."""
    _, structure, _ = view_keys(fixture)
    count, titles = chapter_count(library), manifest_titles(library)
    keys.act("win.show-view", structure, "focus structure-page", visible=False)
    keys.press("Return makes a chapter", "Return", "focus structure-page", visible=False)
    wait_for_book(keys, "Return", lambda: chapter_count(library) == count + 1)
    # The line asks what happens and nothing else; Rename gives the chapter its title.
    keys.type("type the sketch", "Ferry")
    wait_for_items(keys.report, library, "notes", "Ferry", "the sketch of a chapter")
    keys.act("win.rename-chapter", "F2", visible=False)
    keys.type("type its title", "Lamp")
    keys.press("Return gives the title", "Return", "focus editor", visible=False)
    wait_for_book(keys, "Return on Rename", lambda: manifest_holds(library, "Lamp"))
    keys.act("win.show-view", structure, "focus structure-page", visible=False)
    keys.press("Tab makes it a section", "Tab", "focus structure-page", visible=False)
    wait_for_book(keys, "Tab", lambda: chapter_count(library) == count and sketch_holds(library, "sections", "Ferry"))
    keys.press("Alt+Return makes a section", "alt+Return", "focus structure-page", visible=False)
    keys.type("type its sketch", "Dawn")
    wait_for_items(keys.report, library, "sections", "Dawn", "the sketch of a section")
    keys.press("Shift+Ctrl+Up moves it", "ctrl+shift+Up", "focus structure-page", visible=False)
    keys.press("Shift+Ctrl+Down moves it back", "ctrl+shift+Down", "focus structure-page", visible=False)
    # Its sketch stands on the page, in the empty section, until it is dismissed.
    keys.press("Ctrl+Return goes to the section", "ctrl+Return", "focus editor", visible=False)
    keys.act("win.dismiss-sketch", "ctrl+shift+k")
    wait_for_book(keys, "Ctrl+Shift+K", lambda: sketch_holds(library, "sections", "dismissed = true"))
    keys.act("win.undo", "ctrl+z")
    wait_for_book(keys, "Ctrl+Z", lambda: not sketch_holds(library, "sections", "dismissed = true"))
    keys.act("win.show-view", structure, "focus structure-page", visible=False)
    keys.press("Shift+Tab makes it a chapter", "shift+Tab", "focus structure-page", visible=False)
    wait_for_book(keys, "Shift+Tab", lambda: chapter_count(library) == count + 1 and sketch_holds(library, "notes", "Dawn"))
    keys.press("Ctrl+Return goes to the text", "ctrl+Return", "focus editor", visible=False)

    # The later steps start from the book as it was.
    undo_to(keys, library, count, titles, ("Ferry", "Dawn"))


def word_menu(keys, name):
    """Runs the first entry the context menu has for the word before the caret.

    A key opens the menu with the focus there (BEN-09). The pointer goes to a corner
    first: GTK gives the focus to an entry that appears under a resting pointer, at
    times just after the word's entry took it, and Return would run that one.
    """
    xdotool("mousemove", *AWAY)
    keys.press(f"Shift+F10 opens the menu for {name}", "shift+F10", "focus word-menu", visible=False)
    keys.act(name, "Return", "focus editor", visible=False)


def wait_for_words(keys, library, wanted):
    """Waits until the personal words of the library are `wanted`."""
    deadline = keys.report.clock() + STEP_TIMEOUT
    while keys.report.clock() < deadline:
        path = library / "custom-words.toml"
        found = tomllib.loads(path.read_text())["personal_words"] if path.exists() else []
        if found == wanted:
            return
        keys.report.sleep(0.05)
    raise SmokeFailure(f"personal words: {found}, not {wanted}")


def spelling_steps(keys, library):
    """Checks, corrects and teaches a word with keys alone (LNG-03, FR-26, FR-30)."""
    keys.act("win.check-spelling", "ctrl+semicolon")
    # Like no word of a dictionary, so it has no suggestion.
    keys.type("type an unknown name", " Xqzwk")
    word_menu(keys, "win.add-personal-word")
    wait_for_words(keys, library, ["Xqzwk"])
    word_menu(keys, "win.remove-personal-word")
    wait_for_words(keys, library, [])
    keys.type("type a misspelled word", " sbagliatta", "status saved")
    # The line can be that of the save of "Xqzwk", which nothing waited for.
    wait_for_text(keys.report, library, "sbagliatta")
    chapter_holding(library, "sbagliatta")
    word_menu(keys, "win.replace-misspelling")
    keys.act("win.undo", "ctrl+z")
    keys.act("win.check-spelling", "F7")


def find_steps(keys, library):
    """Finds, steps, goes back and replaces with keys alone (FIND-01, BEN-10)."""
    keys.type("type words to find", " Faro e Faro")
    keys.act("win.find", "ctrl+f", "focus find-field", visible=False)
    keys.type("type the words", "faro")
    keys.act("win.find-next", "ctrl+g")
    keys.act("win.find-previous", "ctrl+shift+g")
    keys.act("win.find-next", "Return")
    keys.act("win.find-previous", "shift+Return")
    keys.press("Escape goes back to the text", "Escape", "focus editor", visible=False)
    keys.type("write where the search began", " qui")
    keys.act("win.find-replace", "ctrl+h", "focus replace-field", visible=False)
    keys.type("type the other words", "Molo")
    # From the caret after both words, the search went around to the first. The text
    # on disk also tells where "qui" went.
    keys.press("Return replaces", "Return")
    wait_for_text(keys.report, library, "Molo e Faro qui")
    keys.press("Escape goes back to the text", "Escape", "focus editor", visible=False)
    keys.act("win.undo", "ctrl+z")
    wait_for_text(keys.report, library, "Faro e Faro qui")


def footnote_steps(keys, library):
    """A footnote with keys alone: write it, open it again, let it go (NOT-03, BEN-06)."""
    keys.act(FOOTNOTE, "ctrl+shift+n", "focus footnote-popover", visible=False)
    keys.type("type the footnote", "Pharos")
    keys.press("Escape keeps the footnote", "Escape", "focus editor", visible=False)
    wait_for_text(keys.report, library, "^[Pharos]")
    keys.act(FOOTNOTE, "ctrl+shift+n", "focus footnote-popover", visible=False)
    keys.press("Tab to Move to Darlings", "Tab", "focus *", visible=False)
    keys.press("Return moves it", "Return", "focus editor", visible=False)
    wait_for_items(keys.report, library, "darlings", "Pharos", "a footnote let go")


def poetry_steps(keys, library):
    """A paragraph made verse from the menu, and prose again (EDT-03)."""
    lines = keys.press(
        "F10 opens the menu for Poetry", "F10", "focus header-bar", "menu *", visible=False,
    )
    for key in menu_keys(last_menu_line(lines, "F10"), POETRY):
        send_key(key)
    keys.act(POETRY, "Return", "focus editor", visible=False)
    wait_for_text(keys.report, library, "| Beta")
    keys.act("win.undo", "ctrl+z")
    wait_for_text(keys.report, library, "Beta")
    keys.press("to the end of the paragraph", "End", visible=False)
    keys.act(POETRY_PARAGRAPH, "ctrl+shift+Return", visible=False)
    keys.type("write a verse", "Gamma", "status saved")
    wait_for_text(keys.report, library, "Beta\n\n| *Gamma*")


def alignment_steps(keys, library):
    """A paragraph to the right with keys alone (EDT-04)."""
    lines = keys.press(
        "F10 opens the menu for the alignment", "F10", "focus header-bar", "menu *", visible=False,
    )
    for key in menu_keys(last_menu_line(lines, "F10"), "win.align-paragraph"):
        send_key(key)
    # GTK goes from the entry above to the icon below its middle, which is Right.
    send_key("space")
    wait_for_text(keys.report, library, "[Beta]{.right}")
    keys.press("Escape closes the menu", "Escape", visible=False)


def other_font_steps(keys, library):
    """A font of the computer for the book, chosen with keys alone (EDT-04)."""
    keys.act("win.preferences", "ctrl+comma", "focus other", visible=False)
    keys.press("Right to Page", "Right", visible=False)
    keys.press("Space shows Page", "space", visible=False)
    keys.press("Tab to Profile", "Tab", "focus *", visible=False)
    keys.press("Down to Body Font", "Down", "focus *", visible=False)
    keys.press("Space opens the fonts", "space", "focus *", visible=False)
    keys.press("End goes to Other Font", "End", visible=False)
    # The dialog opens with the focus on its search.
    keys.press("Return opens the fonts of the computer", "Return", visible=False)
    focus_window("^Body Font$")
    xdotool("type", "--clearmodifiers", "--delay", "30", OTHER_FONT)
    # The list follows the search after a moment and reports nothing.
    keys.report.sleep(1)
    for key in ("Tab", "Tab", "space", "Return"):
        send_key(key)
    settings = library / "page.toml"
    wait_for_book(
        keys, "the font chosen",
        lambda: settings.exists() and f"installed:{OTHER_FONT}" in settings.read_text("utf-8"),
    )
    focus_window()
    keys.press("Escape closes Preferences", "Escape", "focus editor", visible=False)


def read_aloud_steps(keys, said):
    """The book read from the caret, and stopped, with keys alone (LNG-07)."""
    keys.press("the menu of the text", "shift+F10", "focus text-menu", visible=False)
    # Read Aloud From Here is the last entry, one Up from the first.
    send_key("Up")
    send_key("Return")
    wait_until_said(keys, said, lambda: said[:1] == ["Beta"])
    keys.press("Escape stops the voice", "Escape", visible=False)
    wait_until_said(keys, said, lambda: said[-1] is None)


def wait_until_said(keys, said, is_done):
    """Waits until the voice was asked for what `is_done` looks for in `said`."""
    deadline = keys.report.clock() + STEP_TIMEOUT
    while keys.report.clock() < deadline:
        if is_done():
            return
        keys.report.sleep(0.05)
    raise SmokeFailure(f"the voice was asked for {said}")


def litrpg_steps(keys, library):
    """A paragraph made a box from the menu, and a box opened while writing (EDT-10)."""
    lines = keys.press(
        "F10 opens the menu for LitRPG Box", "F10", "focus header-bar", "menu *", visible=False,
    )
    for key in menu_keys(last_menu_line(lines, "F10"), "win.litrpg-box"):
        send_key(key)
    keys.press("Return makes a box", "Return", "focus editor", visible=False)
    wait_for_text(keys.report, library, "``` litrpg\nBeta\n```")
    keys.act("win.undo", "ctrl+z")
    keys.press("Return starts a paragraph", "Return", visible=False)
    keys.type("two brackets open a box", "[[HP 10")
    wait_for_text(keys.report, library, "``` litrpg\nHP 10\n```")


def screenplay_steps(keys, library):
    """A scene and a speech written with Enter and the element keys (SCR-02, SCR-04)."""
    keys.activate("new-screenplay", "page manuscript", "focus pages")
    keys.type("a scene heading by its first letters", "int. office - day")
    keys.press("Return starts the action", "Return", visible=False)
    keys.type("the action", "Elio waits.")
    keys.press("Return after the action", "Return", visible=False)
    keys.press("Ctrl+3 makes the line a character", "ctrl+3", visible=False)
    keys.type("the character", "elio")
    keys.press("Return starts the dialogue", "Return", visible=False)
    keys.type("the dialogue", "Not tonight.")
    scene = "INT. OFFICE - DAY\n\nElio waits.\n\nELIO\nNot tonight."
    wait_for_book(keys, "the scene", lambda: script_holds(library, scene))
    keys.press("Ctrl+2 makes the line action", "ctrl+2", visible=False)
    wait_for_book(keys, "Ctrl+2", lambda: script_holds(library, "Not tonight.")
                  and not script_holds(library, scene))
    keys.act("win.undo", "ctrl+z")
    wait_for_book(keys, "Undo of the element", lambda: script_holds(library, scene))


def script_holds(library, text):
    """Whether the text of a screenplay has `text`."""
    files = library.glob("books/*/manuscript/*.fountain")
    return any(text in path.read_text(encoding="utf-8") for path in files)


def vim_steps(keys, library, features):
    """Vim keys turned on for this computer, commands and writing, then off (EDT-09)."""
    switch_vim_keys(keys, library, features, True)
    keys.type("open a line and write in it", "oGamma", "status saved")
    wait_for_text(keys.report, library, "Gamma")
    keys.press("Escape goes back to Normal", "Escape", visible=False)
    keys.type("the start of the book, and a letter taken out", "ggx", "status saved")
    wait_for_book(keys, "ggx", lambda: not chapters_hold(library, "Alpha"))
    keys.type("Undo", "u", "status saved")
    wait_for_book(keys, "u", lambda: chapters_hold(library, "Alpha"))
    switch_vim_keys(keys, library, features, False)
    keys.type("the letters write again", "ggx", "status saved")
    wait_for_text(keys.report, library, "ggx")


def chapters_hold(library, text):
    """Whether a chapter of any book has `text`."""
    files = library.glob("books/*/manuscript/*.md")
    return any(text.encode() in path.read_bytes() for path in files)


def switch_vim_keys(keys, library, features, turned_on):
    """Space on the last switch of the Features page. The choice is one of the computer."""
    open_features_page(keys)
    # In a list of one row End takes the focus away from it.
    if len(features) > 1:
        keys.press("End goes to the last module", "End", visible=False)
    keys.press("Space switches the Vim keys", "space", visible=False)
    wanted = f"vim_keys = {str(turned_on).lower()}"
    settings = library.parent / "config"
    wait_for_book(
        keys, wanted,
        lambda: any(wanted in path.read_text(encoding="utf-8") for path in settings.rglob("page-look.toml")),
    )
    keys.press("Escape closes Preferences", "Escape", "focus editor", visible=False)


def chapter_notes_steps(keys, library, features):
    """The page of a chapter, then that of the book, and back (NOT-01)."""
    notes, *_ = view_keys("fixture" in features)
    keys.act("win.show-view", notes, "focus notes-page", visible=False)
    keys.press("Tab to the page button", "Tab", "focus notes-page")
    keys.press("Tab to the note", "Tab", "focus notes-page", visible=False)
    keys.type("write a note of the chapter", "Tide")
    wait_for_items(keys.report, library, "notes", "Tide", "a note of the chapter")
    keys.press("Shift+Tab to the page button", "shift+Tab", "focus notes-page", visible=False)
    keys.press("Return shows the notes of the book", "Return", visible=False)
    keys.press("Tab to the note of the book", "Tab", "focus notes-page", visible=False)
    keys.type("write a note of the book", "Lamp")
    wait_for_items(keys.report, library, "notes", "Lamp", "a note of the book")
    keys.act("win.show-view", "ctrl+1", "focus editor", visible=False)


def open_features_page(keys):
    """Preferences on Features, with the focus on the switch of the first module."""
    keys.act("win.preferences", "ctrl+comma", "focus other", visible=False)
    # The dialog opens on General, with the focus on its button in the switcher.
    keys.press("Right to Page", "Right", visible=False)
    keys.press("Right to Features", "Right", visible=False)
    keys.press("Space shows Features", "space", visible=False)
    keys.press("Tab to the switch", "Tab", "focus *", visible=False)


def turn_off_module(keys, library, name):
    """Space turns off the module of the first switch in the Features page of Preferences."""
    open_features_page(keys)
    keys.press(f"Space turns {name} off", "space", visible=False)
    settings = library / "library.toml"
    wait_for_book(
        keys, f"{name} turned off",
        lambda: f"{name} = false" in settings.read_text(encoding="utf-8"),
    )
    keys.press("Escape closes Preferences", "Escape", "focus editor", visible=False)


def hold_drag(start, end):
    """Takes what is at `start` to `end` with the pointer and keeps the button down.

    In steps, as a hand does: a jump starts no drag.
    """
    steps = 12
    points = [
        [str(round(a + (b - a) * step / steps)) for a, b in zip(start, end)]
        for step in range(steps + 1)
    ]
    xdotool("mousemove", *points[0], "mousedown", "1")
    for point in points[1:]:
        xdotool("mousemove", *point)
        time.sleep(0.03)
    # A hand rests before it lets go; without it the drop can come before the place.
    time.sleep(0.1)


def drag(start, end):
    """Drags with the pointer and lets go."""
    hold_drag(start, end)
    xdotool("mouseup", "1")


# Points of the first two chapters' cards at 100 %, from the corner of the window:
# the foot of the first and the middle of the second (bible 6.5).
FIRST_CARD, SECOND_CARD = (330, 250), (400, 368)
# The empty board at the start edge of the first card.
BESIDE_CARDS = (278, 200)


def side_steps(keys, library):
    """The cards of the MARGIN pane with keys alone: write a sketch, go to its text (OUT-08)."""
    keys.act("win.toggle-margin-pane", "shift+F9")
    keys.act("win.previous-region", "shift+F6", f"focus {HEADER_FIRST_FOCUS}")
    keys.act("win.previous-region", "shift+F6", "focus margin-pane")
    keys.press("Tab to the first card", "Tab", f"focus {MARGIN_SECTION_FOCUS}")
    keys.type("write on the card", "Quay")
    wait_for_items(keys.report, library, "notes", "Quay", "the sketch beside the page")
    keys.press("Ctrl+Return goes to its text", "ctrl+Return", "focus editor", visible=False)
    keys.act("win.toggle-margin-pane", "shift+F9")


def loose_steps(keys, library, count):
    """Two cards taken with a rectangle leave the manuscript, one is deleted by keys (OUT-06, OUT-07)."""
    # Both chapters of the book: a blank one takes their place.
    left = count - 1
    drag(BESIDE_CARDS, SECOND_CARD)
    keys.press("Shift+Ctrl+L moves the selected cards", "ctrl+shift+l", visible=False)
    wait_for_book(
        keys, "Shift+Ctrl+L on two selected cards",
        lambda: chapter_count(library) == left and len(list(library.rglob("loose/*.md"))) == 2,
    )
    keys.act("win.undo", "ctrl+z")
    wait_for_book(keys, "one Undo for both", lambda: chapter_count(library) == count)
    keys.press("Ctrl+Space selects the card", "ctrl+space", visible=False)
    keys.press("Delete takes it", "Delete", visible=False)
    wait_for_book(keys, "Delete", lambda: chapter_count(library) == count - 1)
    keys.act("win.undo", "ctrl+z")


def cards_steps(keys, library):
    """The Corkboard with keys alone, then its switch in Preferences (OUT-03, FR-25, MC-02).

    One drag with the pointer comes first (ROW-05). The smoke opens with every compiled module on; the steps after these run with
    the module off, in the Outline.
    """
    structure = view_keys(False)[1]
    count, titles = chapter_count(library), manifest_titles(library)

    def on_cards(action, key):
        keys.press(action, key, "focus structure-page", visible=False)

    def write(action, folder, text):
        keys.type(action, text)
        wait_for_items(keys.report, library, folder, text, action)

    keys.act("win.show-view", structure, "focus structure-page", visible=False)
    drag(FIRST_CARD, SECOND_CARD)
    wait_for_book(keys, "a card dropped on another", lambda: chapter_count(library) == count - 1)
    keys.act("win.undo", "ctrl+z")
    loose_steps(keys, library, count)
    on_cards("Return makes a chapter", "Return")
    wait_for_book(keys, "Return", lambda: chapter_count(library) == count + 1)
    keys.type("type its title", "Lamp")
    on_cards("Down to the sketch", "Down")
    wait_for_book(keys, "the title, when it is left", lambda: manifest_holds(library, "Lamp"))
    write("the sketch of a chapter", "notes", "Ferry")
    on_cards("Alt+Return makes a section", "alt+Return")
    write("the sketch of a section", "sections", "Dawn")
    on_cards("Return opens the next section", "Return")
    write("the sketch of the next section", "sections", "Dusk")
    on_cards("Return opens a blank section", "Return")
    # A blank card ends the run: Return there makes nothing more to type in.
    keys.press("Return on a blank card", "Return", visible=False)
    write("the blank card is the same", "sections", "Night")
    on_cards("Shift+Tab goes to the card before", "shift+Tab")
    keys.type("type in the card before", "fall")
    wait_for_book(
        keys, "Shift+Tab",
        lambda: sketch_holds(library, "sections", "Duskfall")
        or sketch_holds(library, "sections", "fallDusk"),
    )
    on_cards("Shift+Ctrl+Up moves it", "ctrl+shift+Up")
    on_cards("Shift+Ctrl+Down moves it back", "ctrl+shift+Down")
    on_cards("Ctrl+[ makes it a chapter", "ctrl+bracketleft")
    wait_for_book(keys, "Ctrl+[", lambda: chapter_count(library) == count + 2)
    on_cards("Ctrl+] makes it a section", "ctrl+bracketright")
    wait_for_book(keys, "Ctrl+]", lambda: chapter_count(library) == count + 1)
    keys.press("Ctrl+Return goes to the text", "ctrl+Return", "focus editor", visible=False)
    side_steps(keys, library)
    undo_to(keys, library, count, titles, ("Ferry", "Dawn", "Dusk", "Night", "Quay"))
    turn_off_module(keys, library, "cards")


def library_part(keys, library, features):
    """Recovery, the shelf and the books made in it; ends with the banner of a refused save."""
    recovery_steps(keys)
    create_and_open_steps(keys)
    fixture_steps(keys, "fixture" in features)
    enter_gesture_steps(keys, library)
    retry_steps(keys, library)


def open_book(keys):
    keys.activate("book-tile", "page manuscript", "focus editor")


def open_two_chapters(keys):
    """Opens the seeded book and leaves the caret in a second chapter, after its text."""
    open_book(keys)
    keys.type("type a word", "Alpha", "status unsaved", "status saved")
    keys.act("win.new-chapter", "ctrl+shift+t")
    keys.type("type in the new chapter", "Beta", "status unsaved", "status saved")


def leave_book(keys):
    keys.act("win.library", "alt+Left", "page library", "focus book-tile")


def writing_part(keys, library, features):
    """The text and what stands beside it: marks, notes, snapshots, spelling, search."""
    fixture = "fixture" in features
    open_book(keys)
    edit_steps(keys)
    chapter_steps(keys)
    view_steps(keys)
    preferences_steps(keys)
    output_steps(keys)
    view_switch_steps(keys, fixture)
    author_steps(keys, library, features)
    snapshot_steps(keys, library)
    spelling_steps(keys, library)
    find_steps(keys, library)
    leave_book(keys)


def structure_part(keys, library, features):
    """The Structure view, as cards where the build has them and then as an outline."""
    open_two_chapters(keys)
    if "cards" in features:
        cards_steps(keys, library)
    structure_steps(keys, library, "fixture" in features)
    leave_book(keys)


def menus_part(keys, library, features):
    """The primary menu, the regions of the window and the menu of a row."""
    fixture = "fixture" in features
    open_two_chapters(keys)
    menu_steps(keys, fixture)
    region_steps(keys, library, fixture)
    leave_book(keys)


def goals_part(keys, library, _features):
    """A sprint, from the corner status and back to the text."""
    open_two_chapters(keys)
    goals_steps(keys, library)
    leave_book(keys)


def page_views_part(keys, library, _features):
    """Writing on single and facing pages."""
    open_two_chapters(keys)
    page_view_steps(keys, library)
    leave_book(keys)


def footnotes_part(keys, library, _features):
    """A footnote written, opened again and let go."""
    open_two_chapters(keys)
    footnote_steps(keys, library)
    leave_book(keys)


def poetry_part(keys, library, _features):
    """Verse, from the menu."""
    open_two_chapters(keys)
    poetry_steps(keys, library)
    leave_book(keys)


def alignment_part(keys, library, _features):
    """Alignment, from the menu."""
    open_two_chapters(keys)
    alignment_steps(keys, library)
    other_font_steps(keys, library)
    leave_book(keys)


def read_aloud_part(keys, library, _features):
    """The voice, from the menu of the text."""
    open_two_chapters(keys)
    with speech_service.speech_service(library.parent / SPEECH_SOCKET) as said:
        read_aloud_steps(keys, said)
    leave_book(keys)


def litrpg_part(keys, library, _features):
    """Boxes, from the menu and while writing."""
    open_two_chapters(keys)
    litrpg_steps(keys, library)
    leave_book(keys)


# A picture of the author, two pixels wide and three high, and its file name.
PICTURE = bytes.fromhex(
    "89504e470d0a1a0a0000000d4948445200000002000000030802000000368849d600000010494441"
    "54789c63300828002206140a0039a505a1f296e8170000000049454e44ae426082"
)
PICTURE_NAME = "0b9f3a4e-6c1d-4a52-9d7e-3f8a1c2b4d5e.png"


def cover_steps(keys, library, features):
    """The cover of a book, changed in the submenu of its menu and back (COV-02)."""
    for book in library.glob("books/*"):
        assets = book / "assets"
        assets.mkdir()
        (assets / PICTURE_NAME).write_bytes(PICTURE)
        (assets / "cover.toml").write_text(
            f'schema_version = 2\nshown = "picture"\npicture = "{PICTURE_NAME}"\n', encoding="utf-8")
    # The shelf reads the covers again.
    open_book(keys)
    leave_book(keys)

    def shown(name):
        files = library.glob("books/*/assets/cover.toml")
        return any(f'shown = "{name}"' in path.read_text(encoding="utf-8") for path in files)

    # After Open, Rename…, Details… and, with the pen names, Duplicate; in the submenu,
    # after the way back.
    to_covers = ["Down"] * (4 if "pen-names" in features else 3)
    for name, steps in (("generated", ["Down"]), ("picture", ["Down", "Down"])):
        keys.press("Shift+F10 opens the menu of the book", "shift+F10", visible=False)
        for key in (*to_covers, "Return", *steps, "Return"):
            keys.press(f"{key} towards the {name} cover", key, visible=False)
        both = lambda name=name: shown(name) and (name == "generated" or not shown("generated"))
        wait_for_book(keys, f"the {name} cover", both)


def covers_part(keys, library, features):
    """The cover of a book, from its menu on the shelf."""
    cover_steps(keys, library, features)

def screenplay_part(keys, library, _features):
    """A screenplay begun on the shelf and written with keys alone."""
    screenplay_steps(keys, library)
    leave_book(keys)


def vim_part(keys, library, features):
    """Commands with plain letters, on and off."""
    open_two_chapters(keys)
    vim_steps(keys, library, features)
    leave_book(keys)


def chapter_notes_part(keys, library, features):
    """Notes of a chapter and of the book."""
    open_two_chapters(keys)
    chapter_notes_steps(keys, library, features)
    leave_book(keys)


def focus_mode_part(keys, library, _features):
    """Writing with the page dimmed and the line held."""
    open_two_chapters(keys)
    focus_steps(keys, library)
    leave_book(keys)


def pen_names_part(keys, library, features):
    """A copy of a book, and its shelf bound into one book, with keys alone (LIB-04, BND-01)."""
    keys.press("Ctrl+N creates a book", "ctrl+n", "page manuscript", "focus editor")
    write_and_autosave(keys, "Alpha")
    leave_book(keys)

    def books():
        return len(list(library.glob("books/*/book.toml")))

    written = books()

    def bound():
        volumes = library / "volumes.toml"
        return volumes.is_file() and "bound = true" in volumes.read_text(encoding="utf-8")

    keys.press("Shift+F10 opens the menu of the book", "shift+F10", visible=False)
    for entry in ("Rename", "Details", "Duplicate"):
        keys.press(f"Down to {entry}", "Down", visible=False)
    keys.press("Return makes a copy", "Return", visible=False)
    wait_for_book(keys, "Duplicate", lambda: books() == written + 1)
    empty_covers = ("New Screenplay", "New Book") if "screenplay" in features else ("New Book",)
    for stop in ("the book", *empty_covers, "the heading of the shelf"):
        keys.press(f"Shift+Tab to {stop}", "shift+Tab", visible=False)
    keys.press("Space opens the menu of the shelf", "space", visible=False)
    keys.press("Down to Bind Into One Book", "Down", visible=False)
    keys.press("Return binds the shelf", "Return", "focus volume-tile", visible=False)
    wait_for_book(keys, "Bind Into One Book", bound)
    if books() != written + 1:
        raise SmokeFailure("binding changed the books of the shelf")
    # The new volume has the focus. Its first page goes past the first book.
    keys.press("Return opens the volume", "Return", "focus volume-dialog", visible=False)
    keys.tab_to("volume-pages")
    keys.press("Shift+Ctrl+Down moves the page", "shift+ctrl+Down", visible=False)
    volumes = library / "volumes.toml"
    wait_for_book(
        keys, "a page moved", lambda: "books_before" in volumes.read_text(encoding="utf-8")
    )


def wait_for_no_window(key, timeout=STEP_TIMEOUT):
    """Waits until the display has no window of the application.

    # Raises
    SmokeFailure naming `key` when one is still there after `timeout`.
    """
    deadline = time.monotonic() + timeout
    while True:
        # xdotool answers 1 and prints nothing when it finds none.
        search = subprocess.run(
            ["xdotool", "search", "--onlyvisible", "--name", "^Stesura$"],
            capture_output=True, text=True, timeout=STEP_TIMEOUT, check=False,
        )
        if not search.stdout.strip():
            return
        if time.monotonic() >= deadline:
            raise SmokeFailure(f"{key}: the window is still open")
        time.sleep(0.05)


def end_with(keys, library, key):
    """Ends the application by `key` while the last word waits for its save (FR-68)."""
    keys.press("Ctrl+N creates a book", "ctrl+n", "page manuscript", "focus editor")
    keys.type("a word not saved yet", MARKER, "status unsaved")
    send_key(key)
    wait_for_no_window(key)
    chapter_holding(library, MARKER)


def close_key_part(keys, library, _features):
    """Ctrl+W."""
    end_with(keys, library, "ctrl+w")


def quit_key_part(keys, library, _features):
    """Ctrl+Q."""
    end_with(keys, library, "ctrl+q")


# The parts of a run, in order: name, steps, and the feature without which it is left out.
PARTS = (
    ("library", library_part, None),
    ("writing", writing_part, None),
    ("structure", structure_part, None),
    ("menus", menus_part, None),
    ("close-key", close_key_part, None),
    ("quit-key", quit_key_part, None),
    ("footnotes", footnotes_part, "footnotes"),
    ("poetry", poetry_part, "poetry"),
    ("alignment-fonts", alignment_part, "alignment-fonts"),
    ("read-aloud", read_aloud_part, "read-aloud"),
    ("litrpg", litrpg_part, "litrpg"),
    ("covers", covers_part, "covers"),
    ("screenplay", screenplay_part, "screenplay"),
    ("vim-keys", vim_part, "vim-keys"),
    ("chapter-notes", chapter_notes_part, "chapter-notes"),
    ("goals", goals_part, "goals"),
    ("pen-names", pen_names_part, "pen-names"),
    ("page-views", page_views_part, "page-views"),
    ("focus-mode", focus_mode_part, "focus-mode"),
)


def parts_of(features, only=None):
    """The names and steps of the parts a build with `features` runs, or of `only` one.

    # Raises
    SmokeFailure when the build has no part called `only`.
    """
    parts = [
        (name, steps) for name, steps, feature in PARTS
        if (feature is None or feature in features) and only in (None, name)
    ]
    if not parts:
        raise SmokeFailure(f"this build has no part {only!r}")
    return parts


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
    """A save refused after an external change waits for the author's choice.

    The refused save leaves the external bytes alone and starts no retry of its own
    (FR-67). The author then chooses 'Keep My Text' by keyboard (FR-64). That choice
    never overwrites the file changed outside Stesura: the session text is kept in the
    conflicts area of the book and the book continues from the disk (OQ-M5-26).

    Runs last: the book stays open with its banner.
    """
    keys.press("Ctrl+N creates the last book", "ctrl+n", "page manuscript", "focus editor")
    write_and_autosave(keys, MARKER)
    chapter = chapter_holding(library, MARKER)
    # The other program writes while an edit waits for its save. Before the edit, the
    # look at the disk every ten seconds could take the new version in first, and the
    # save would have nothing to refuse.
    mark = keys.report.mark()
    keys.type("edit before external change", "x", "status unsaved")
    chapter.write_bytes(EXTERNAL)
    keys.report.wait("save after external change", mark, ("status not-saved",))
    if chapter.read_bytes() != EXTERNAL:
        raise SmokeFailure("the refused save changed the external chapter")
    keys.activate("banner-action", "status saved")
    if chapter.read_bytes() != EXTERNAL:
        raise SmokeFailure("Keep My Text overwrote the external chapter")
    kept = [
        path
        for path in library.glob("books/*/conflicts/**/*.md")
        if MARKER.encode() in path.read_bytes()
    ]
    if len(kept) != 1:
        raise SmokeFailure(f"Keep My Text: {len(kept)} retained copies hold {MARKER!r}")


def focus_window(name="^Stesura$"):
    """Gives the keyboard to the window called `name` and moves the pointer out of the way.

    Xvfb has no window manager to give a new window the focus, or give it back.

    A menu that opens under a pointer at rest takes the entry below it as the
    focused one, so Return would run that entry and not the one a key chose.

    The search asks every window of the display. It ends with an error (BadWindow) when
    one of them, such as a dialog that was just closed, goes away meanwhile, so it is
    made again until STARTUP_TIMEOUT.
    """
    xdotool("mousemove", "0", "0")
    deadline = time.monotonic() + STARTUP_TIMEOUT
    while True:
        try:
            found = xdotool(
                "search", "--sync", "--onlyvisible", "--name", name,
                timeout=STARTUP_TIMEOUT,
            )
            xdotool("windowfocus", "--sync", found.splitlines()[-1])
            return
        except SmokeFailure:
            if time.monotonic() >= deadline:
                raise
            time.sleep(0.1)


def run_part(name, steps, binary, library, report_path, features):
    """Starts the application on a new library, runs `steps` and returns what they drove.

    # Raises
    SmokeFailure for a step without its effect, a control without a name, a key of the
    fixture that acted when it should not, or a part over its budget.
    """
    started = time.monotonic()
    # C.UTF-8 keeps the English msgids, on which the mnemonics depend.
    env = {
        **os.environ,
        # The settings of a first start, not those of the person who runs it.
        "XDG_CONFIG_HOME": str(report_path.parent / "config"),
        "GDK_BACKEND": "x11",
        "GTK_IM_MODULE": "simple",
        "LC_ALL": "C.UTF-8",
        # The computer never speaks: only the part for the voice has a service there.
        "SPEECHD_ADDRESS": speech_service.address(library.parent / SPEECH_SOCKET),
    }
    command = [str(binary), "--keyboard-smoke", str(library), str(report_path)]
    report = Report(report_path)
    keys = Keyboard(report)
    with running_app(command, env):
        report.wait("start", 0, ["ready", "books 2"], STARTUP_TIMEOUT)
        focus_window()
        steps(keys, library, features)
        lines = report.lines_since(0)
        if name == "library":
            check_fixture_actions(lines, "fixture" in features)
        check_accessible_names(lines)
    elapsed = time.monotonic() - started
    if elapsed >= BUDGET:
        raise SmokeFailure(f"part {name} took {elapsed:.1f} s, budget {BUDGET:g} s")
    print(f"Keyboard smoke, {name}: {elapsed:.1f} s", flush=True)
    return keys.driven


def run_smoke(binary, library, features, only=None):
    """Drives every action of the shell by key events (spec 5.1.6).

    Each part has a folder of its own below `library`. A run of all the parts also
    checks that together they drove every action.
    """
    driven = set()
    for name, steps in parts_of(features, only):
        folder = library / name
        folder.mkdir(parents=True)
        try:
            driven |= run_part(
                name, steps, binary, folder / "library", folder / "report", features
            )
        except SmokeFailure as failure:
            raise SmokeFailure(f"{name}: {failure}") from failure
    if only is None:
        check_driven(driven)
        print("Keyboard smoke: all shell actions respond")


def parse_arguments(argv):
    parser = argparse.ArgumentParser(description="Keyboard smoke of Stesura")
    parser.add_argument("--binary", type=Path, default=ROOT / "target/debug/stesura")
    parser.add_argument(
        "--features", type=lambda names: names.split(","), default=[],
        help="the features the binary was built with, as cargo takes them: their keys must act",
    )
    parser.add_argument(
        "--library-dir", type=Path,
        help="where each part keeps its library; must not exist yet",
    )
    parser.add_argument("--part", choices=[name for name, _, _ in PARTS], help="one part alone")
    return parser.parse_args(argv)


def main(argv=None, run=run_smoke):
    arguments = parse_arguments(argv)
    with tempfile.TemporaryDirectory() as work:
        library = arguments.library_dir or Path(work) / "parts"
        # Never run on a directory that could hold a real library (EC-33).
        if library.exists():
            print(f"{library} already exists; refusing to run", file=sys.stderr)
            return 1
        try:
            run(arguments.binary.resolve(), library, arguments.features, arguments.part)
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

    def test_should_say_what_the_folder_holds_when_the_text_is_missing(self):
        book = self.path.parent / "library/books/one/darlings"
        book.mkdir(parents=True)
        (book / "cut.md").write_text("lantern", encoding="utf-8")
        self.append("action win.move-to-darlings\nstatus unsaved\n")

        with self.assertRaises(SmokeFailure) as failure:
            wait_for_items(self.report, self.path.parent / "library", "darlings", "Lantern", "cut")

        self.assertIn("['lantern']", str(failure.exception))
        self.assertIn("'status unsaved'", str(failure.exception))

    def test_should_find_expected_line_after_repeated_focus_lines(self):
        self.append("focus book-tile\nfocus book-tile\npage library\nbooks 2\n")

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
        self.append("focus-visible true\nfocus banner-action\nfocus-visible false\n")

        with self.assertRaisesRegex(SmokeFailure, "focus-visible"):
            self.report.wait("Tab", 0, ["focus banner-action"])

    def test_should_not_require_focus_visible_when_told_so(self):
        self.append("focus book-tile\n")

        lines = self.report.wait("start", 0, ["focus book-tile"], visible=False)

        self.assertEqual(lines, ["focus book-tile"])


class VocabularyTests(unittest.TestCase):
    """The names of the `action` report lines (spec 5.1.12, U-68); no display."""

    TABLE = ROOT / "src/ui/accelerators.rs"
    SOURCE = ROOT / "src/ui/smoke/keyboard.rs"

    def test_should_accept_every_action_of_the_shortcut_table(self):
        table = re.findall(r'action: "(win\.[a-z-]+)"', self.TABLE.read_text())

        lines = [action_line(name) for name in table]

        self.assertEqual(lines, [f"action {name}" for name in table])

    def test_should_list_exactly_the_actions_of_the_shortcut_table(self):
        table = re.findall(r'action: "(win\.[a-z-]+)"', self.TABLE.read_text())

        self.assertEqual(sorted([*ACTIONS, *FOCUS_ACTIONS, POETRY, POETRY_PARAGRAPH]), sorted([*table, *EXTRA_ACTIONS]))

    def test_should_reject_an_action_the_table_does_not_have(self):
        with self.assertRaisesRegex(SmokeFailure, "win.not-an-action"):
            action_line("win.not-an-action")

    def test_should_reject_an_action_without_the_window_prefix(self):
        with self.assertRaises(SmokeFailure):
            action_line("undo")

    def test_should_find_every_new_focus_name_in_the_app_report_vocabulary(self):
        block = re.search(
            r"const FOCUS_NAMES: &\[&str\] = &\[(.*?)\];", self.SOURCE.read_text(), re.S
        )
        names = set(re.findall(r'"([a-z-]+)"', block.group(1)))

        self.assertEqual(set(REGION_FOCUS_NAMES) - names, set())

    def test_should_find_the_margin_section_focus_name_in_the_app_report_source(self):
        constant = re.search(r'MARGIN_SECTION_FOCUS: &str = "([a-z-]+)"', self.SOURCE.read_text())

        self.assertEqual(constant.group(1), MARGIN_SECTION_FOCUS)

    def test_should_name_the_five_f6_regions_in_bible_order(self):
        self.assertEqual(
            REGION_FOCUS_NAMES,
            ("corner-status", "book-pane", "margin-pane", "header-bar"),
        )


class MenuLinesTests(unittest.TestCase):
    """A module's entry is found in the `menu` line without any literal count."""

    def test_should_find_an_enabled_entry(self):
        self.assertTrue(menu_lists("menu win.bold,win.fixture-first", "win.fixture-first"))

    def test_should_find_a_disabled_entry_too(self):
        self.assertTrue(menu_lists("menu win.bold,win.fixture-first!", "win.fixture-first"))

    def test_should_not_find_an_entry_the_menu_lacks(self):
        self.assertFalse(menu_lists("menu win.bold", "win.fixture-first"))

    def test_should_not_match_a_longer_action_name(self):
        self.assertFalse(menu_lists("menu win.fixture-first-more", "win.fixture-first"))


class MenuDownCountTests(unittest.TestCase):
    """The Down presses to a menu item are read from the `menu` line (no display)."""

    # The main menu today: Format (7), Rename, New Chapter, Move Up, Move Down,
    # Split Chapter, Merge With Previous Chapter, Delete Chapter; the caret is in
    # the last chapter, so Move Down is disabled.
    TODAY = "menu " + ",".join([
        "win.fullscreen",
        "[", "win.bold", "win.italic", "win.underline", "win.strike", "win.flush",
        "win.poetry", "win.body-paragraph", "]",
        "[", "win.rename-chapter", "win.new-chapter", "win.move-chapter-up",
        "win.move-chapter-down!",
        "win.split-chapter", "win.merge-previous", "win.delete-chapter", "]",
    ])

    def test_should_count_the_enabled_items_before_the_action(self):
        line = "menu win.bold,win.italic,win.strike!,win.flush"

        self.assertEqual(menu_keys(line, "win.flush"), ["Down"] * 2)

    def test_should_count_zero_for_the_first_item(self):
        line = "menu win.bold,win.italic,win.strike!,win.flush"

        self.assertEqual(menu_keys(line, "win.bold"), [])

    def test_should_fail_naming_an_action_the_menu_does_not_list(self):
        with self.assertRaisesRegex(SmokeFailure, "win.poetry"):
            menu_keys("menu win.bold,win.italic", "win.poetry")

    def test_should_fail_naming_an_action_that_is_disabled(self):
        with self.assertRaisesRegex(SmokeFailure, "win.strike"):
            menu_keys("menu win.bold,win.strike!", "win.strike")

    def test_should_raise_the_count_by_the_enabled_items_of_an_inserted_section(self):
        before = "menu win.bold,win.flush"
        after = "menu win.new-a,win.new-b,win.off!,win.bold,win.flush"

        self.assertEqual(
            menu_keys(after, "win.flush"), menu_keys(before, "win.flush") + ["Down"] * 2
        )

    def test_should_not_keep_the_hardcoded_down_counts(self):
        self.assertFalse(hasattr(sys.modules[__name__], "MENU_DOWNS"))

    def test_should_open_the_submenu_of_the_action_and_pass_its_title(self):
        for name, outer, inner in (("win.strike", 1, 4), ("win.split-chapter", 2, 4)):
            keys = ["Down"] * outer + ["Return"] + ["Down"] * inner
            self.assertEqual(menu_keys(self.TODAY, name), keys)

    def test_should_take_the_last_menu_line_of_the_lines_a_key_produced(self):
        lines = ["menu win.old", "focus header-bar", "menu win.a,win.b"]

        self.assertEqual(last_menu_line(lines, "F10"), "menu win.a,win.b")

    def test_should_fail_naming_the_key_when_no_menu_line_was_reported(self):
        with self.assertRaisesRegex(SmokeFailure, "Shift\\+F10"):
            last_menu_line(["focus book-pane"], "Shift+F10")


class StepCoverageTests(unittest.TestCase):
    """Every action of the shell has a key path, and the run proves it (NFR-01)."""

    def steps_literals(self):
        tree = ast.parse(Path(__file__).read_text())
        found = set()
        for node in ast.walk(tree):
            if isinstance(node, ast.FunctionDef) and node.name.endswith("_steps"):
                found |= {
                    part.value
                    for part in ast.walk(node)
                    if isinstance(part, ast.Constant) and isinstance(part.value, str)
                }
        return found

    def test_should_name_the_actions_of_milestone_6a_in_a_steps_function(self):
        new = {"win.preferences", "win.show-view", "win.rename-chapter"}

        self.assertEqual(new - self.steps_literals(), set())

    def test_should_list_the_view_action_among_the_extra_actions(self):
        self.assertIn("win.show-view", EXTRA_ACTIONS)

    def test_should_pass_when_every_required_action_was_driven(self):
        self.assertEqual(undriven_actions(set(ACTIONS)), [])

    def test_should_fail_naming_an_action_no_step_drove(self):
        fake = (*ACTIONS, "win.fake-action")

        with self.assertRaisesRegex(SmokeFailure, "win.fake-action"):
            check_driven(set(ACTIONS), actions=fake)

    def test_should_record_the_action_a_key_drove(self):
        report = Report(Path("unused"))
        keys = Keyboard(report)
        report.wait = lambda *arguments, **keywords: []

        with unittest.mock.patch(f"{__name__}.send_key"):
            keys.act("win.undo", "ctrl+z")

        self.assertEqual(keys.driven, {"win.undo"})


class PartTests(unittest.TestCase):
    """What a run is divided into, and what it still proves as a whole."""

    def run_parts(self, driven, features=(), only=None):
        ran = []

        def part(name, *_arguments):
            ran.append(name)
            return driven.get(name, set())

        with tempfile.TemporaryDirectory() as work:
            with unittest.mock.patch(f"{__name__}.run_part", part):
                with contextlib.redirect_stdout(io.StringIO()):
                    run_smoke(Path("unused"), Path(work) / "parts", features, only)
        return ran

    def test_should_accept_actions_that_different_parts_drove(self):
        driven = {"writing": set(ACTIONS[:5]), "menus": set(ACTIONS[5:])}

        self.assertEqual(
            self.run_parts(driven), ["library", "writing", "structure", "menus", "close-key", "quit-key"]
        )

    def test_should_fail_naming_an_action_that_no_part_drove(self):
        with self.assertRaisesRegex(SmokeFailure, ACTIONS[0]):
            self.run_parts({"writing": set(ACTIONS[1:])})

    def test_should_run_one_part_without_asking_it_for_every_action(self):
        self.assertEqual(self.run_parts({}, only="menus"), ["menus"])

    def test_should_run_the_part_of_a_module_only_in_its_build(self):
        names = [name for name, _ in parts_of(["cards", "page-views"])]

        self.assertEqual(names[-1], "page-views")
        with self.assertRaisesRegex(SmokeFailure, "page-views"):
            parts_of(["cards"], "page-views")


class FixtureActionTests(unittest.TestCase):
    BOTH = ["action fixture-first", "ready", "action fixture-second"]

    def test_should_accept_one_action_for_each_key_in_the_fixture_build(self):
        check_fixture_actions(self.BOTH, True)

    def test_should_fail_when_an_action_ran_twice_or_not_at_all(self):
        for lines in (self.BOTH + self.BOTH[:1], self.BOTH[:1]):
            with self.assertRaises(SmokeFailure):
                check_fixture_actions(lines, True)

    def test_should_fail_when_a_key_acts_in_a_build_without_the_fixture(self):
        check_fixture_actions(["ready", "action win.find"], False)
        with self.assertRaises(SmokeFailure):
            check_fixture_actions(self.BOTH, False)


class AccessibleNameTests(unittest.TestCase):
    """The app reports a control without an accessible name; the run fails on it."""

    def test_should_accept_a_report_without_unnamed_lines(self):
        check_accessible_names(["focus editor", "page manuscript"])

    def test_should_fail_naming_the_widget_type_of_an_unnamed_control(self):
        with self.assertRaisesRegex(SmokeFailure, "AdwSwitchRow"):
            check_accessible_names(["focus editor", "unnamed AdwSwitchRow"])

    def test_should_name_every_distinct_type_once(self):
        lines = ["unnamed GtkButton", "unnamed GtkButton", "unnamed GtkModelButton"]

        with self.assertRaisesRegex(SmokeFailure, "GtkButton, GtkModelButton"):
            check_accessible_names(lines)


class WaitForTitlesTests(unittest.TestCase):
    """The titles a rename leaves in `book.toml` are awaited, not slept for."""

    def setUp(self):
        work = tempfile.TemporaryDirectory()
        self.addCleanup(work.cleanup)
        self.library = Path(work.name)
        self.manifest = self.library / "books" / "b1" / "book.toml"
        self.manifest.parent.mkdir(parents=True)
        self.manifest.write_text('title = "Old"\n', encoding="utf-8")
        self.clock = FakeClock()
        self.report = Report(self.library / "report", self.clock, self.clock.sleep)

    def test_should_return_when_the_titles_already_match(self):
        wait_for_titles(self.report, self.library, {"Old"}, "Return on Rename")

    def test_should_fail_naming_the_action_and_both_title_sets(self):
        with self.assertRaisesRegex(SmokeFailure, "Return on Rename.*Old.*New"):
            wait_for_titles(self.report, self.library, {"New"}, "Return on Rename")

    def test_should_pick_up_a_title_written_while_waiting(self):
        def write_later(seconds):
            self.clock.now += seconds
            self.manifest.write_text('title = "New"\n', encoding="utf-8")

        self.report.sleep = write_later

        wait_for_titles(self.report, self.library, {"New"}, "Return on Rename")


class RenameTitleTests(unittest.TestCase):
    """Reading a chapter title back from `book.toml` (no display)."""

    def setUp(self):
        work = tempfile.TemporaryDirectory()
        self.addCleanup(work.cleanup)
        self.library = Path(work.name)
        manifest = self.library / "books" / "b1" / "book.toml"
        manifest.parent.mkdir(parents=True)
        manifest.write_text('[[chapters]]\ntitle = "Old"\n', encoding="utf-8")

    def test_should_find_a_title_a_manifest_holds(self):
        self.assertTrue(manifest_holds(self.library, "Old"))

    def test_should_not_find_a_title_no_manifest_holds(self):
        self.assertFalse(manifest_holds(self.library, "New"))

    def test_should_not_match_a_title_that_is_only_part_of_another(self):
        self.assertFalse(manifest_holds(self.library, "Ol"))


class ChordTests(unittest.TestCase):
    """How a key such as `shift+F9` is sent (no display needed)."""

    def test_should_split_a_chord_into_modifier_and_key_keysyms(self):
        self.assertEqual(chord_keysyms("shift+F9"), ["Shift_L", "F9"])

    def test_should_keep_a_single_key_as_it_is(self):
        self.assertEqual(chord_keysyms("F6"), ["F6"])

    def test_should_send_function_keys_through_xtest_and_others_through_xdotool(self):
        self.assertEqual(
            [needs_xtest(key) for key in ("F2", "shift+F6", "ctrl+z", "Escape", "ctrl+Next")],
            [True, True, False, False, False],
        )

    def test_should_reject_a_modifier_it_cannot_name(self):
        with self.assertRaises(SmokeFailure):
            chord_keysyms("hyper+F2")


class ProcessTests(unittest.TestCase):
    SLEEPER = [sys.executable, "-c", "import time; time.sleep(60)"]

    def test_should_terminate_the_app_when_a_wait_raises(self):
        with self.assertRaises(SmokeFailure):
            with running_app(self.SLEEPER) as process:
                raise SmokeFailure("Alt+Left back: no report line")

        self.assertIsNotNone(process.poll())

    def test_should_exit_nonzero_and_name_the_action_when_a_step_fails(self):
        def fail(_binary, _library, _features, _part):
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
