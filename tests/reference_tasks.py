#!/usr/bin/env python3
"""The reference tasks of the specification, counted with keys alone (NAT-09).

Each task of the table BEN-01 to BEN-18 that the application delivers starts with
the caret in the text and ends when the author can write on. A chord is one step,
and so is a text typed at once, however long. The run fails when a task does not
have its effect or takes more steps than the specification allows.

Tasks of features that do not exist yet are in `NOT_DELIVERED`: a new feature
moves its tasks from there to a function here.

    xvfb-run -a dbus-run-session -- python3 tests/reference_tasks.py --binary target/debug/stesura

The binary must have the modules of the Flatpak bundle (`cards,chapter-notes,focus-mode,footnotes,goals,litrpg,page-views,poetry,vim-keys`).
"""
import argparse
import os
from pathlib import Path
import sys
import tempfile

import keyboard_smoke as smoke
from keyboard_smoke import SmokeFailure

# The most steps of each task (specification 1.0, "Compiti di riferimento").
LIMITS = {
    "BEN-01": 2, "BEN-02": 2, "BEN-03": 3, "BEN-04": 3, "BEN-05": 3, "BEN-06": 3,
    "BEN-07": 1,
    "BEN-08": 1, "BEN-09": 3, "BEN-10": 4, "BEN-11": 3, "BEN-12": 2, "BEN-13": 2, "BEN-14": 4,
    "BEN-16": 4, "BEN-17": 4, "BEN-18": 1,
}
NOT_DELIVERED = {
    "BEN-15": "snapshots",
}


class Task:
    """One task: sends its steps and counts them."""

    def __init__(self, keys, name):
        self.keys = keys
        self.name = name
        self.steps = 0

    def key(self, key, *expected):
        self.steps += 1
        return self.keys.press(f"{self.name}, {key}", key, *expected, visible=False)

    def text(self, text, *expected):
        self.steps += 1
        return self.keys.type(f"{self.name}, typing", text, *expected)


class Tasks:
    """Runs the tasks in one book and keeps the steps each one took."""

    def __init__(self, keys, library, home):
        self.keys = keys
        self.library = library
        self.home = home
        self.taken = {}
        self.failures = []

    def run(self, name, task):
        """Runs `task`, and records its steps against the limit of `name`."""
        counted = Task(self.keys, name)
        task(counted)
        # The author can write on: the next words reach the page.
        self.taken[name] = max(counted.steps, self.taken.get(name, 0))
        if counted.steps > LIMITS[name]:
            self.failures.append(f"{name}: {counted.steps} steps, limit {LIMITS[name]}")

    def writes_on(self, name, word):
        """Fails unless `word` typed now lands in a chapter of the book."""
        self.keys.type(f"{name}, writing on", word)
        smoke.wait_for_text(self.keys.report, self.library, word)

    def holds(self, name, text):
        """Fails unless a chapter holds exactly `text`, but for its last newline."""
        def found():
            files = self.library.glob("books/*/manuscript/*.md")
            return any(path.read_text(encoding="utf-8").strip() == text for path in files)
        smoke.wait_for_book(self.keys, f"{name}: {text!r}", found)


def writing_tasks(tasks):
    """The tasks that write: book, scene, chapter, title, placeholder, Darlings."""
    keys, library = tasks.keys, tasks.library

    def new_book(task):
        task.key("ctrl+n", "page manuscript", "focus editor")

    tasks.run("BEN-01", new_book)
    tasks.writes_on("BEN-01", "Alfa beta")

    def scene(task):
        task.key("Return")
        task.key("Return")

    tasks.run("BEN-02", scene)
    tasks.writes_on("BEN-02", "Gamma")
    text = smoke.chapter_holding(library, "Gamma").read_text(encoding="utf-8")
    if "Alfa beta" not in text or text.count("Gamma") != 1 or len(text.split("\n\n")) < 3:
        raise SmokeFailure(f"BEN-02: no scene break in {text!r}")

    chapters = smoke.chapter_count(library)

    def chapter(task):
        for _ in range(3):
            task.key("Return")

    tasks.run("BEN-03", chapter)
    tasks.writes_on("BEN-03", "Delta")
    tasks.holds("BEN-03", "Delta")
    if smoke.chapter_count(library) != chapters + 1:
        raise SmokeFailure("BEN-03: not one new chapter")

    def title(task):
        task.key("F2")
        task.text("Harbor")
        task.key("Return", "focus editor")

    tasks.run("BEN-04", title)
    tasks.writes_on("BEN-04", "epsilon")
    tasks.holds("BEN-04", "Deltaepsilon")
    smoke.wait_for_book(keys, "BEN-04", lambda: smoke.manifest_holds(library, "Harbor"))

    def placeholder(task):
        task.key("ctrl+shift+x", "focus note-popover")
        task.text("Who speaks?")
        task.key("Escape", "focus editor")

    tasks.run("BEN-05", placeholder)
    tasks.writes_on("BEN-05", "zeta")
    text = smoke.chapter_holding(library, "zeta").read_text(encoding="utf-8")
    if "Who speaks?" not in text or not text.strip().endswith("zeta"):
        raise SmokeFailure(f"BEN-05: {text!r}")

    def footnote(task):
        task.key("ctrl+shift+n", "focus footnote-popover")
        task.text("Rebuilt in 1931.")
        task.key("Escape", "focus editor")

    tasks.run("BEN-06", footnote)
    tasks.writes_on("BEN-06", "omega")
    text = smoke.chapter_holding(library, "omega").read_text(encoding="utf-8")
    if not text.strip().endswith("zeta^[Rebuilt in 1931.]omega"):
        raise SmokeFailure(f"BEN-06: {text!r}")

    keys.type("a word to cut", " Lantern")
    keys.press("select it", "ctrl+shift+Left")
    tasks.run("BEN-07", lambda task: task.key("ctrl+shift+d", "action win.move-to-darlings"))
    smoke.wait_for_items(keys.report, library, "darlings", "Lantern", "BEN-07")
    tasks.writes_on("BEN-07", "eta")


def spelling_tasks(tasks):
    def check(task):
        task.key("F7", "action win.check-spelling")

    def correct(task):
        task.key("shift+F10", "focus word-menu")
        # The second suggestion: the first needs no key to reach it.
        task.key("Down")
        task.key("Return", "action win.replace-misspelling", "focus editor")

    tasks.run("BEN-08", check)
    tasks.keys.type("a wrong word", " speling", "status saved")
    tasks.run("BEN-09", correct)
    tasks.writes_on("BEN-09", " theta")
    if any(b"speling" in path.read_bytes() for path in tasks.library.glob("books/*/manuscript/*.md")):
        raise SmokeFailure("BEN-09: the wrong word is still there")
    tasks.run("BEN-08", check)


def moving_tasks(tasks):
    """The tasks that leave the page or move in the book."""
    keys, library = tasks.keys, tasks.library

    def go_to(task):
        task.key("ctrl+l", "focus go-to")
        task.text("Harbor")
        task.key("Return", "focus editor")

    keys.press("to the start of the book", "ctrl+Home")
    tasks.run("BEN-11", go_to)
    tasks.writes_on("BEN-11", "Iota")
    text = smoke.chapter_holding(library, "Iota").read_text(encoding="utf-8")
    if "epsilon" not in text:
        raise SmokeFailure(f"BEN-11: the caret is in {text!r}")

    def find(task):
        task.key("ctrl+f", "focus find-field")
        task.text("epsilon")
        task.key("Return", "action win.find-next")
        task.key("Escape", "focus editor")

    # From the start of the book to a word of another chapter, and back.
    keys.press("to the start of the book", "ctrl+Home")
    tasks.run("BEN-10", find)
    tasks.writes_on("BEN-10", "Rho")
    text = smoke.chapter_holding(library, "Rho").read_text(encoding="utf-8")
    if "RhoAlfa beta" not in text:
        raise SmokeFailure(f"BEN-10: not the starting point, in {text!r}")
    keys.press("to the word of the task before", "ctrl+l", "focus go-to", visible=False)
    keys.type("its chapter", "Harbor")
    keys.press("go there", "Return", "focus editor", visible=False)
    for _ in "Iota":
        keys.press("after the word", "Right")

    def structure(task):
        task.key("ctrl+3", "focus structure-page")
        task.key("ctrl+1", "focus editor")

    tasks.run("BEN-12", structure)
    tasks.writes_on("BEN-12", "kappa")
    smoke.chapter_holding(library, "Iotakappa")
    # Again from another chapter: the view remembers its last line, not the text.
    keys.press("to the start of the book", "ctrl+Home")
    keys.type("write there", "Sigma")
    tasks.run("BEN-12", structure)
    tasks.writes_on("BEN-12", "tau")
    smoke.chapter_holding(library, "Sigmatau")

    # A section with a sketch, to read and to move.
    def read_sketch(task):
        task.key("shift+F9", "action win.toggle-margin-pane")
        task.key("shift+F9", "action win.toggle-margin-pane")

    tasks.run("BEN-13", read_sketch)
    tasks.writes_on("BEN-13", "lambda")

    keys.press("to the end of the book", "ctrl+End")
    for word in ("Primo", "Secondo"):
        keys.press("a new scene", "Return")
        keys.press("a new scene", "Return")
        keys.type("its text", word, "status saved")

    def move(task):
        task.key("ctrl+3", "focus structure-page")
        task.key("ctrl+shift+Up")
        task.key("ctrl+1", "focus editor")

    tasks.run("BEN-14", move)
    tasks.writes_on("BEN-14", "mu")

    text = smoke.chapter_holding(library, "Primo").read_text(encoding="utf-8")
    if not -1 < text.find("Secondomu") < text.find("Primo"):
        raise SmokeFailure(f"BEN-14: {text!r}")


def sprint_task(tasks):
    """A sprint with a goal; ending it by keys proves that it ran."""
    keys = tasks.keys

    def sprint(task):
        task.key("ctrl+shift+o", "action win.goals", "focus goals")
        task.key("Return")
        task.text("250")
        task.key("Return", "focus editor")

    tasks.run("BEN-16", sprint)
    tasks.writes_on("BEN-16", "xi")
    # Without a sprint the first button would open its page, and the focus would stay.
    keys.press("to the sprint", "ctrl+shift+o", "focus goals", visible=False)
    keys.press("end it", "Return", "focus editor", visible=False)
    tasks.writes_on("BEN-16, ended", "omicron")


def export_task(tasks):
    """The export, with the file chooser of GTK in place of the desktop's."""
    def focus(name):
        # Xvfb has no window manager to give a new window the focus, or give it back.
        found = smoke.xdotool("search", "--sync", "--onlyvisible", "--name", name)
        smoke.xdotool("windowfocus", "--sync", found.splitlines()[-1])

    def export(task):
        task.key("ctrl+shift+e", "action win.export")
        focus("^Export to PDF$")
        task.key("Return")

    tasks.run("BEN-17", export)
    focus("^Stesura$")
    deadline = tasks.keys.report.clock() + 20
    while not list(tasks.home.glob("*.pdf")):
        if tasks.keys.report.clock() > deadline:
            raise SmokeFailure("BEN-17: no PDF")
        tasks.keys.report.sleep(0.1)
    tasks.writes_on("BEN-17", "nu")


def return_tasks(tasks):
    """Escape goes back to the text from every pane, menu, popover and view."""
    keys = tasks.keys
    places = {
        "Go to": [("ctrl+l", "focus go-to")],
        "Find": [("ctrl+f", "focus find-field")],
        "Replace": [("ctrl+h", "focus *")],
        "the shortcuts": [("ctrl+question", "focus other")],
        "Preferences": [("ctrl+comma", "focus other")],
        "the preview": [("ctrl+shift+p", "focus preview-page")],
        "Rename": [("F2",)],
        "the main menu": [("F10", "menu *")],
        "the menu of the text": [("shift+F10", "focus text-menu")],
        "the corner status": [("F6", "focus corner-status")],
        "the BOOK pane": [("F6", "focus corner-status"), ("F6", "focus book-pane")],
        "the header": [("shift+F6", "focus library-button")],
        "the MARGIN pane": [("shift+F9",), ("shift+F6", "focus library-button"), ("shift+F6", "focus margin-pane")],
        "Notes": [("ctrl+2", "focus notes-page")],
        "Structure": [("ctrl+3", "focus structure-page")],
        "Darlings": [("ctrl+4", "focus darlings-page")],
    }
    for number, (place, way) in enumerate(places.items()):
        try:
            for key, *expected in way:
                keys.press(f"to {place}", key, *expected, visible=False)
            tasks.run("BEN-18", lambda task: task.key("Escape", "focus editor"))
            tasks.writes_on(f"BEN-18, {place}", f"q{number}q")
        except SmokeFailure as failure:
            tasks.failures.append(f"BEN-18, {place}: {str(failure)[:300]}")
            keys.press("back to the text", "ctrl+1", visible=False)
            keys.report.sleep(0.3)


def run(binary, root):
    """Runs every task on a new library in `root` and prints the steps taken."""
    library, home = root / "library", root / "home"
    home.mkdir()
    env = {
        **os.environ, "GDK_BACKEND": "x11", "GTK_IM_MODULE": "simple", "LC_ALL": "C.UTF-8",
        "HOME": str(home), "XDG_CONFIG_HOME": str(home / "config"),
    }
    report = smoke.Report(root / "report")
    keys = smoke.Keyboard(report)
    tasks = Tasks(keys, library, home)
    command = [str(binary), "--keyboard-smoke", str(library), str(report.path)]
    with smoke.running_app(command, env, cwd=home):
        report.wait("start", 0, ["ready", "books 2"], smoke.STARTUP_TIMEOUT)
        smoke.focus_window()
        for part in (writing_tasks, spelling_tasks, moving_tasks, sprint_task, export_task, return_tasks):
            part(tasks)
    for name in LIMITS:
        print(f"{name}: {tasks.taken.get(name, '-')} of {LIMITS[name]}")
    for name, feature in NOT_DELIVERED.items():
        print(f"{name}: not delivered ({feature})")
    if tasks.failures:
        raise SmokeFailure("\n".join(tasks.failures))


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--binary", type=Path, default=smoke.ROOT / "target/debug/stesura")
    arguments = parser.parse_args()
    with tempfile.TemporaryDirectory() as work:
        try:
            run(arguments.binary.resolve(), Path(work))
        except SmokeFailure as failure:
            print(f"Reference tasks failed: {failure}", file=sys.stderr)
            return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
