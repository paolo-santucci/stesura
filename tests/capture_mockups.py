#!/usr/bin/env python3
"""Capture driver of the mockup check (AGENTS.md section 1, spec 5.4).

Starts the real binary on a synthetic library under Xvfb, brings it into the
state of each mockup with real key and pointer events, and saves the screen as
NN.png at the mockup's window size. It judges nothing: a person or an agent
compares the captures with `design/mockups/`, and `mockup_capture.py` only
checks that each one exists at the right size.

    dbus-run-session -- python3 tests/capture_mockups.py OUTPUT-DIR [--only 01,09]

It needs Xvfb, dbus-run-session and xdotool, a plain build in target/debug
and one with the modules that some mockups show (see --modules-binary). Mockup 45
needs GTK for Python too.
X11 without a window manager: it says nothing about Wayland, real GNOME, window
shadows or focus handling by a shell.
"""
import argparse
import base64
import contextlib
import datetime
import http.server
import json
import os
from pathlib import Path
import struct
import subprocess
import sys
import tempfile
import threading
import time
import uuid
import zipfile
import zlib

sys.path.insert(0, str(Path(__file__).resolve().parent))
import keyboard_smoke  # noqa: E402
from keyboard_smoke import send_key, xdotool  # noqa: E402
import mockup_capture  # noqa: E402
import speech_service  # noqa: E402
import mockup_script  # noqa: E402

ROOT = Path(__file__).resolve().parents[1]
XWD_HEADER_WORDS = 25
XWD_COLOUR_BYTES = 12
# How long the app gets to settle: page transitions, popovers and toasts animate.
SETTLE = 1.0
# Longer than the 1.5 s typing run and the 0.4 s fade of the dimmed periphery.
DIM_KEYSTROKES = 30
DIM_KEY_DELAY_MS = 100

BOOK_TITLE = "The Lighthouse Keeper"
# The prose of mockup 01, with synthetic filler so that the other chapters count words.
FERRY = (
    "The ferry left at nine, though nobody on the quay believed it would. Elio stood under "
    "the harbour lamp with his collar up and counted the crates of paraffin a second time, "
    "because counting was easier than deciding whether he wanted to be on board.\n\n"
    "Behind him the office windows were already dark. Signora Ferri had locked the ledger in "
    "the drawer and taken the key, as she did every night, and the key was the only thing in "
    "Porto Alto that anyone had ever thought worth stealing.\n\n"
    "“You’ll miss it,” said Marta, coming down the steps with a lantern she did not need. She "
    "said it the way people talk about weather: a fact, faintly regretted, nobody’s fault.\n\n"
    "He did not answer. Out past the breakwater the light turned, once, twice, and laid a pale "
    "road across the water that led nowhere he could name.\n\n***\n\n"
    "By midnight the sea had flattened into something like glass. The engine thudded under his "
    "feet, patient as a heart, and the island fell away behind them until it was only a smudge "
    "and then only a rumour.\n"
)
FILLER = "The lamp turned over the water and the ledger stayed closed on the desk.\n\n"
CHAPTERS = (
    ("The Harbour Office", FILLER * 40),
    ("Salt and Paraffin", FILLER * 60),
    ("The Night Ferry", FERRY),
    ("A Letter from Genoa", ""),
    ("Fog Signals", FILLER * 50),
    ("What the Tide Kept", FILLER * 70),
    ("The Inspector", FILLER * 20),
)
# The Outline in the switch of mockups 15 and 16.
LIST_SWITCH = ("1298", "82")
# In the window of mockup 15 at 100 %: three sections of the third chapter and the
# first loose card.
SECTIONS = ((650, 580), (870, 580), (650, 740))
LOOSE_CARD = (1300, 150)
# The rectangle of mockup 40, from the empty board to the third section.
RECTANGLE = ((1060, 760), (800, 560))
# What the author copies for mockup 45, and the owner of the clipboard meanwhile.
PASTED = "The lamp goes out for one night.\n\tElio counts the ships.\n\tNobody writes it in the log.\nThe inspector arrives early.\n"
CLIPBOARD = """
import sys, gi
gi.require_version("Gtk", "4.0")
from gi.repository import Gdk, GLib, Gtk
Gtk.init()
Gdk.Display.get_default().get_clipboard().set(sys.argv[1])
GLib.MainLoop().run()
"""
# "Align All Prose", Left, in the Format menu of mockup 58, and Body Font in mockup 59.
ALIGN_ALL_LEFT = ("1170", "457")
BODY_FONT = ("908", "235")
# A font of the container that Stesura does not carry.
INSTALLED_FONT = "DejaVu Serif"
# The arrow of the split button under the chapters, of mockups 06 and 07.
OTHER_PAGES = ("247", "848")
# The mockups whose book has Parts, and the chapter each Part comes before.
PARTED = ("06", "07", "08", "52", "53", "54")
PARTS = {"The Harbour Office": "The Mainland", "Fog Signals": "The Island"}
# The chapter the mockups show, counted from 1.
CURRENT = 3
# The short notes under the chapter rows of mockup 14.
OUTLINE = {
    "The Harbour Office": "Elio is offered the lamp and does not refuse.",
    "The Night Ferry": "He leaves without deciding to.",
    "Fog Signals": "First night alone; the wrong light.",
}
# The sketches of the sections of mockups 01, 15 and 16, one for each section.
SKETCHES = {
    "The Harbour Office": (
        "Open on the sound of the harbour.", "She knows more than she says about the ferry.",
    ),
    "Salt and Paraffin": ("", "The debt is older than Elio."),
    "The Night Ferry": (
        "Marta with the lantern.", "Glass sea; the island becomes a rumour.",
        "Nicola and the broken gauge.", "A stop that should not be on the timetable.",
        "First sight of the mainland lights.",
    ),
}
# The loose cards of mockup 15: what the author noted and the words that wait with it.
LOOSE = (
    ("The keeper keeps a second logbook.", 0), ("The customs shed", 310),
    ("Marta writes back, but to the wrong island.", 0),
)
BREAK = "\n\n***\n\n"
NIGHT_FERRY_NOTES = (
    "Elio leaves without deciding to: the reader should feel the ferry decide for him.\n\n"
    "The light is seen three times. Only the third is his.\n\n"
    "Marta knows about the letter. She does not say it here.\n"
)
BOOK_NOTES = "Every chapter ends with somebody waiting.\n"
# (chapter it was cut from, day, text), oldest first (mockup 17).
DARLINGS = (
    ("Salt and Paraffin", "2026-12-09", "Nobody had ever drowned in Porto Alto on a weekday."),
    ("The Harbour Office", "2026-12-14",
     "Signora Ferri kept the ledger the way other women kept a garden: weeded, watered, and "
     "closed to visitors."),
    ("The Night Ferry", "2026-12-22", "The sea had the patience of a creditor."),
)
# The words the mark of mockup 11 follows, and its reminder.
MARKED_WORDS = "the steps with a lantern"
REMINDER = "Check the ferry timetable for 1958: did it still stop at Capraia?"


# The end of the chapter of mockup 35, with the fourth and the fifth footnote of the book.
MORNING = (
    "By midnight the sea had flattened into something like glass. The engine thudded under his "
    "feet, patient as a heart, and the island fell away behind them until it was only a smudge "
    "and then only a rumour.\n\n"
    "Nicola had a gauge that never moved and a bottle that did.^[A grappa from Bassano. The "
    "label had been washed off by the sea air.] “It has said the same thing since the war,” he "
    "said, and tapped the glass. “I find it restful.”\n\n"
    "At four the engine changed its mind about something. Elio went up on deck and found Marta "
    "there, with the lantern she did not need, looking at a light that should not have been on "
    "any timetable.\n\n"
    "“Capraia,” she said. The ferry^[The port register calls it the *Capraia boat* until 1961.] "
    "had not called there for years. Nobody on board seemed to have been told.\n\n"
    "He thought of the ledger in its drawer, and of the key. He thought that a man could be "
    "carried a long way by not deciding, and that this was perhaps what the sea was for.\n\n"
    "Then the light went out, and it was morning.\n"
)
# The end of the chapter of mockups 36 and 37, with the box of the harbour clerk.
QUEST_BOX = (
    "ELIO MARINI                       Harbour clerk, level 3\n\n"
    "Counting       17     Nerve            4  (+1)\n"
    "Patience       12     Seamanship       1\n\n"
    "New quest: decide whether you are on board.\n"
)
QUEST = (
    FERRY.split(BREAK)[0]
    + f"\n\n``` litrpg\n{QUEST_BOX}\n```\n\n"
    + "He read it twice. The letters hung over the water, patient and a little green, and nobody "
    "else on the quay so much as turned a head.\n\n“You’ve gone quiet,” said Marta.\n\n"
    "“I have been given a quest,” he said, and picked up his bag before he could count anything "
    "else.\n"
)
WITH_BOX = tuple((title, QUEST if title == "The Night Ferry" else prose) for title, prose in CHAPTERS)
HARBOUR = "The harbour^[Rebuilt in 1931.] slept.^[Not for long.]\n\n"
# The notice on the door of mockup 57, between the paragraphs of the chapter.
NOTICE = (
    "[PORTO ALTO SHIPPING OFFICE]{.center}\n\n[No passengers after nine]{.center}\n\n“You’ll miss it"
)
WITH_NOTICE = tuple(
    (title, prose.split(BREAK)[0].replace("“You’ll miss it", NOTICE) + "\n" if title == "The Night Ferry" else prose)
    for title, prose in CHAPTERS
)
WITH_FOOTNOTES = (
    ("The Harbour Office", HARBOUR + FILLER * 12),
    ("Salt and Paraffin", "Salt^[Sea salt, then.] was cheap.\n\n" + FILLER * 60),
    ("The Night Ferry", MORNING),
    *CHAPTERS[3:],
)


def seed_library(library, parted=False, chapters=CHAPTERS):
    """Writes one book in format version 2 (docs/FILE-FORMAT.md) and returns its folder."""
    book_id = uuid.uuid5(uuid.NAMESPACE_URL, BOOK_TITLE)
    book = library / "books" / str(book_id)
    (book / "manuscript").mkdir(parents=True)
    lines = [
        "schema_version = 2", "", "[book]", f'id = "{book_id}"', f'title = "{BOOK_TITLE}"',
        'language = "en-US"', 'format = "novel"', "restart_numbering_by_part = false",
    ]
    pages = []
    for title, prose in chapters:
        if parted and title in PARTS:
            pages.append(("part", PARTS[title], ""))
        pages.append(("chapter", title, prose))
    for kind, title, prose in pages:
        chapter = uuid.uuid5(book_id, title)
        file = f"manuscript/{chapter}.md"
        lines += ["", "[[chapters]]", f'id = "{chapter}"', f'kind = "{kind}"',
                  f'title = "{title}"', f'file = "{file}"']
        if chapters is CHAPTERS:
            prose = divided(book_id, title, prose)
        (book / file).write_text(prose.rstrip("\n") + "\n" if prose else "", encoding="utf-8")
    seed_items(book, book_id, sketched=chapters is CHAPTERS)
    (book / "book.toml").write_text("\n".join(lines) + "\n", encoding="utf-8")
    return book


# The other books of mockups 18 and 19, with the shelf they stand on and their words.
SHELF = (
    ("Salt Roads", 0, 12904), ("The Glass Cartographer", 0, 2180),
    ("Short Stories 2025", 1, 31050), ("Notes on Tides", 1, 4210),
    ("Winter Orchard", 1, 71480), ("A Map of Small Hours", 1, 55902),
)
AUTHOR = "E. Marini"


# The shelf of mockups 69 to 72 and 82: the book that gets a cover stands first.
COVERED = "Low Water"
COVER_SHELF = ((COVERED, 0, 6480), *(book for book in SHELF if book[0] != "The Glass Cartographer"))
# The other pen name of mockups 64 and 65, with her books on a shelf of her own.
OTHER_NAME = "Livia Corsi"
HER_SHELF = (("The Second Winter", 2, 800), ("Letters to Nobody", 2, 640))
# The shelf of mockups 66 to 68, which is one book from 67 on.
COAST = (
    ("Salt Roads", 0, 12904), ("The Glass Cartographer", 0, 2180),
    ("Winter Orchard", 1, 71480), ("Notes on Tides", 1, 4210), ("A Map of Small Hours", 1, 55902),
)
COAST_PAGES = (("copyright", ""), ("epigraph", "The sea does not sleep.\n"), ("about-the-author", ""))


def shelf_uuid(name):
    return uuid.uuid5(uuid.NAMESPACE_URL, str(name))


def seed_shelves(library, first, books=SHELF, names=(None, "Finished and set aside"), script=None):
    """Adds `books` beside `first`, on the shelves with these names, after `script`."""
    shelves = [[script.name, first.name] if script else [first.name]] + [[] for _ in names[1:]]
    for title, shelf, words in books:
        book_id, chapter = (uuid.uuid5(uuid.NAMESPACE_URL, title + part) for part in ("", " 1"))
        book = library / "books" / str(book_id)
        (book / "manuscript").mkdir(parents=True)
        file = f"manuscript/{chapter}.md"
        (book / "book.toml").write_text(
            f'schema_version = 2\n\n[book]\nid = "{book_id}"\ntitle = "{title}"\n'
            f'author = "{AUTHOR if shelf < 2 else OTHER_NAME}"\nlanguage = "en-US"\nformat = "novel"\n'
            f'restart_numbering_by_part = false\n\n[[chapters]]\nid = "{chapter}"\n'
            f'kind = "chapter"\ntitle = "One"\nfile = "{file}"\n', encoding="utf-8")
        (book / file).write_text(("lamp " * words).strip() + "\n", encoding="utf-8")
        shelves[shelf].insert(0 if title == COVERED else len(shelves[shelf]), str(book_id))
    manifest = first / "book.toml"
    text = manifest.read_text(encoding="utf-8")
    manifest.write_text(
        text.replace("language =", f'author = "{AUTHOR}"\nlanguage =', 1), encoding="utf-8"
    )
    lines = ["schema_version = 1", f'author = "{AUTHOR}"']
    for name, books in zip(names, shelves):
        lines += ["", "[[shelves]]", f'id = "{shelf_uuid(name)}"']
        lines += [f'name = "{name}"'] if name else []
        lines += [f"books = {books}".replace("'", '"')]
    (library / "shelves.toml").write_text("\n".join(lines) + "\n", encoding="utf-8")


def seed_pen_names(library, first):
    """Two pen names: the second has a shelf of her own, with two books."""
    seed_shelves(library, first, SHELF + HER_SHELF, (None, "Finished and set aside", OTHER_NAME))
    owned = ((AUTHOR, (None, "Finished and set aside")), (OTHER_NAME, (OTHER_NAME,)))
    lines = ["schema_version = 1"]
    for name, shelves in owned:
        ids = ", ".join(f'"{shelf_uuid(shelf)}"' for shelf in shelves)
        lines += ["", "[[names]]", f'name = "{name}"', f"shelves = [{ids}]"]
    (library / "pen-names.toml").write_text("\n".join(lines) + "\n", encoding="utf-8")


def seed_volume(library, name):
    """Binds the shelf `name` into one book, with the pages of mockup 68."""
    volume = uuid.uuid5(uuid.NAMESPACE_URL, f"volume {name}")
    folder = library / "volumes" / str(volume)
    (folder / "manuscript").mkdir(parents=True)
    lines = ["schema_version = 2", "", "[book]", f'id = "{volume}"', f'title = "{name}"',
             f'author = "{AUTHOR}"', 'language = "en-US"', 'format = "novel"',
             "restart_numbering_by_part = false"]
    for kind, text in COAST_PAGES:
        page = uuid.uuid5(volume, kind)
        file = f"manuscript/{page}.md"
        lines += ["", "[[chapters]]", f'id = "{page}"', f'kind = "{kind}"',
                  f'file = "{file}"']
        (folder / file).write_text(text, encoding="utf-8")
    (folder / "book.toml").write_text("\n".join(lines) + "\n", encoding="utf-8")
    (library / "volumes.toml").write_text(
        f'schema_version = 1\n\n[[volumes]]\nid = "{volume}"\nshelf = "{shelf_uuid(name)}"\n'
        "bound = true\nparts = true\ncontinuous = false\n", encoding="utf-8")


def seed_publishing(library, book):
    """The author of the book, and what the export for agents and printers remembers."""
    manifest = book / "book.toml"
    text = manifest.read_text(encoding="utf-8")
    manifest.write_text(
        text.replace("language =", f'author = "{AUTHOR}"\nlanguage =', 1), encoding="utf-8"
    )
    (library / "publishing.toml").write_text(
        'schema_version = 1\n\n[manuscript]\nname = "Elena Marini"\n'
        'address = "Via del Porto 14, 57123 Livorno, Italy"\nemail = "elena@example.org"\n\n'
        f'[authors."{AUTHOR}"]\nalso_by = "Winter Orchard, A Map of Small Hours"\n'
        'links = "emarini.example.org"\n\n[email_draft]\nto = "elena@example.org"\n',
        encoding="utf-8")


def section_id(book_id, title, index):
    return uuid.uuid5(book_id, f"section {title} {index}")


def divided(book_id, title, prose):
    """The prose with a break and a marker for each sketch of the chapter."""
    count = len(SKETCHES.get(title, ()))
    if not count:
        return prose
    parts = prose.rstrip("\n").split(BREAK)
    if len(parts) == 1:
        paragraphs = parts[0].split("\n\n")
        size = -(-len(paragraphs) // count)
        parts = ["\n\n".join(paragraphs[at : at + size]) for at in range(0, len(paragraphs), size)]
    parts += [FILLER.rstrip("\n")] * (count - len(parts))
    return BREAK.join(
        f"[]{{#s-{section_id(book_id, title, index)}}}\n\n{part}" for index, part in enumerate(parts)
    )


def seed_items(book, book_id, sketched=True):
    """Writes the placeholder, the notes and the Darlings of the mockups."""
    def item(folder, name, header, body):
        (book / folder).mkdir(exist_ok=True)
        text = f"+++\nschema_version = 2\n{header}\n+++\n\n{body}"
        (book / folder / f"{uuid.uuid5(book_id, name)}.md").write_text(text, encoding="utf-8")

    def chapter(title):
        return uuid.uuid5(book_id, title)

    ferry = book / "manuscript" / f"{chapter('The Night Ferry')}.md"
    mark = f"{MARKED_WORDS} [{REMINDER}]{{#p-{uuid.uuid5(book_id, 'mark')} .placeholder}}"
    ferry.write_text(ferry.read_text(encoding="utf-8").replace(MARKED_WORDS, mark), encoding="utf-8")
    for order, (title, note) in enumerate(OUTLINE.items()):
        target = f'target = {{ kind = "chapter", id = "{chapter(title)}" }}'
        item("notes", f"outline {title}", f'order = {order}\nrole = "outline"\n{target}', note + "\n")
    target = f'target = {{ kind = "chapter", id = "{chapter("The Night Ferry")}" }}'
    item("notes", "page", f"order = 10\n{target}", NIGHT_FERRY_NOTES)
    item("notes", "book", 'order = 11\ntarget = { kind = "book" }', BOOK_NOTES)
    (book / "sections").mkdir()
    for title, sketches in SKETCHES.items() if sketched else ():
        for index, sketch in enumerate(sketches):
            path = book / "sections" / f"{section_id(book_id, title, index)}.md"
            if sketch:
                path.write_text(f"+++\nschema_version = 2\ndismissed = true\n+++\n\n{sketch}\n", encoding="utf-8")
    for order, (sketch, words) in enumerate(LOOSE):
        prose = ("lamp " * words).strip()
        item("loose", f"loose {order}", f'order = {order}\nkind = "section"', prose + "\n" if prose else "")
        item("sections", f"loose {order}", "dismissed = true", sketch + "\n")
    for order, (title, day, text) in enumerate(DARLINGS):
        origin = f'[origin]\nchapter = "{chapter(title)}"\ntitle = "{title}"'
        item("darlings", f"darling {order}", f"order = {order}\ncut = {day}\n\n{origin}", text + "\n")


def remember_library(config, library):
    """The settings of a computer whose author has been through the first start."""
    folder = config / "stesura-development"
    folder.mkdir(parents=True)
    (folder / "start.toml").write_text(
        f'schema_version = 1\nlibrary = "{library}"\nwelcomed = true\nfirst_view = "page"\n',
        encoding="utf-8",
    )
    # No mockup shows the notice about the new name.
    (folder / "rename-notice.toml").write_text("schema_version = 1\nread = true\n", encoding="utf-8")


def gtk_settings(config):
    """GNOME's window buttons: without a desktop, GTK adds minimise and maximise."""
    folder = config / "gtk-4.0"
    folder.mkdir(parents=True)
    (folder / "settings.ini").write_text(
        "[Settings]\ngtk-decoration-layout=appmenu:close\n", encoding="utf-8"
    )


def png(width, height, rows):
    """A PNG of 24-bit colours; each row of `rows` starts with its filter byte."""
    def chunk(kind, body):
        checksum = zlib.crc32(kind + body)
        return struct.pack(">I", len(body)) + kind + body + struct.pack(">I", checksum)

    return (
        mockup_capture.PNG_SIGNATURE
        + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0))
        + chunk(b"IDAT", zlib.compress(bytes(rows)))
        + chunk(b"IEND", b"")
    )


def png_from_xwd(data):
    """Converts an XWD dump of a 24-bit little-endian TrueColor screen to PNG bytes.

    # Raises
    ValueError for any other pixel layout: a wrong guess would swap colours.
    """
    header = struct.unpack(f">{XWD_HEADER_WORDS}I", data[: 4 * XWD_HEADER_WORDS])
    header_size, width, height = header[0], header[4], header[5]
    byte_order, bits, stride = header[7], header[11], header[12]
    masks, colours = header[14:17], header[19]
    if (byte_order, bits, masks) != (0, 32, (0xFF0000, 0xFF00, 0xFF)):
        raise ValueError(f"unsupported XWD layout: {byte_order}, {bits}, {masks}")
    start = header_size + XWD_COLOUR_BYTES * colours
    rows = bytearray()
    # One pass over the scan lines: BGRX becomes RGB behind the "no filter" byte.
    for y in range(height):
        line = data[start + y * stride : start + y * stride + 4 * width]
        rgb = bytearray(3 * width)
        rgb[0::3], rgb[1::3], rgb[2::3] = line[2::4], line[1::4], line[0::4]
        rows += b"\0" + rgb

    return png(width, height, rows)


@contextlib.contextmanager
def screen(size):
    """An Xvfb of exactly `size`; yields (display, file of its framebuffer)."""
    with tempfile.TemporaryDirectory() as directory:
        read_end, write_end = os.pipe()
        command = ["Xvfb", "-displayfd", str(write_end), "-screen", "0",
                   f"{size[0]}x{size[1]}x24", "-fbdir", directory, "-nolisten", "tcp"]
        with subprocess.Popen(command, pass_fds=(write_end,)) as server:
            os.close(write_end)
            with os.fdopen(read_end) as reported:
                display = f":{reported.readline().strip()}"
            try:
                yield display, Path(directory) / "Xvfb_screen0"
            finally:
                server.terminate()


def press(*keys):
    for key in keys:
        send_key(key)
        time.sleep(SETTLE)


def open_book():
    """Opens the first book of the shelf, which has the focus."""
    press("Return")


def welcome(_book):
    """The third page of the first start: the window is small, on the screen of the mockup."""
    press("Return", "Return")


def shelf(_book):
    """The bookshelf with the words of its books counted."""
    time.sleep(SETTLE)


def to_current_chapter():
    press(*["ctrl+Next"] * (CURRENT - 1))


def panes(book, margin):
    """Opens or closes the panes; a wide window starts with BOOK open, MARGIN closed."""
    if not book:
        press("F9")
    if margin:
        press("shift+F9")


def manuscript(book, margin):
    open_book()
    to_current_chapter()
    panes(book, margin)


def focused(_book):
    manuscript(False, False)
    # From the chapter's first paragraph to the sentence that mockup 04 leaves in ink.
    press(*["Down"] * 5)


def dimmed(_book):
    manuscript(True, True)
    press("Down", "End")
    xdotool("type", "--delay", str(DIM_KEY_DELAY_MS), "x" * DIM_KEYSTROKES)
    time.sleep(SETTLE)


def row_menu(_book):
    manuscript(True, True)
    press("F6", "F6", "shift+F10")


def of_a_parted_book(state):
    """The state, which goes to a chapter by its number, one page later: a Part."""
    def reach(book):
        manuscript(True, True)
        press("ctrl+Next")
        state(book)
    return reach


def row_menu_on_page(_book):
    press("F6", "F6", "shift+F10")


def add_menu(_book):
    xdotool("mousemove", *OTHER_PAGES, "click", "1")
    time.sleep(SETTLE)


def dedication(_book):
    add_menu(_book)
    # Past Unnumbered Chapter, Part, Prologue, Epilogue and Copyright.
    press(*["Down"] * 5, "Return")
    xdotool("mousemove", "1439", "899")
    time.sleep(SETTLE)


def go_to(_book):
    manuscript(False, False)
    press("ctrl+l")
    xdotool("type", "--delay", "50", "ferr")
    time.sleep(SETTLE)


def find(_book):
    manuscript(False, False)
    press("ctrl+f")
    xdotool("type", "--delay", "50", "lantern")
    time.sleep(SETTLE)


def placeholder(_book):
    manuscript(False, True)
    # To the mark of the chapter, whose popover the shortcut then opens.
    press("ctrl+j", "ctrl+shift+x")


def notes(_book):
    manuscript(True, False)
    press("ctrl+2")


def outline(_book):
    manuscript(True, False)
    press("ctrl+3")


def corkboard(_book):
    manuscript(True, True)
    press("ctrl+3")


def hold_drag(start, end):
    """Drags with the pointer and leaves the button down, for a picture of the way."""
    keyboard_smoke.hold_drag(start, end)
    time.sleep(SETTLE)


def drawn_rectangle(book):
    corkboard(book)
    hold_drag(*RECTANGLE)


# In the window of mockups 60 to 63 and 84: words of the page, and a row of Preferences.
BREAKWATER = (780, 636)
FAULT = (570, 606)
NAME = (1001, 666)
INTERFACE_LANGUAGE = (900, 185)


def click(point, button):
    xdotool("mousemove", *map(str, point), "click", button)
    time.sleep(SETTLE)


def selected_cards(book):
    corkboard(book)
    for point in SECTIONS:
        xdotool("keydown", "ctrl")
        click(point, "1")
        xdotool("keyup", "ctrl")


def selection_menu(book):
    selected_cards(book)
    click(SECTIONS[0], "3")


def dragged_cards(book):
    selected_cards(book)
    hold_drag(SECTIONS[0], (1060, 370))


def cards_moved_out(book):
    selected_cards(book)
    press("ctrl+shift+l")


def loose_card_menu(book):
    corkboard(book)
    click(LOOSE_CARD, "3")


def pasted_list(book):
    corkboard(book)
    with subprocess.Popen([sys.executable, "-c", CLIPBOARD, PASTED]) as owner:
        time.sleep(SETTLE)
        # From the card of the caret to that of the chapter after it.
        press("ctrl+Down", "ctrl+v")
        owner.terminate()


def outline_list(_book):
    outline(_book)
    # The switch of the two ways to show the structure, at the end of the desk.
    xdotool("mousemove", *LIST_SWITCH, "click", "1")
    time.sleep(SETTLE)
    press("F6", "F6", "F6", "F6")


def darlings(_book):
    manuscript(False, False)
    press("ctrl+4")


def main_menu(_book):
    manuscript(False, False)
    press("F10")


def preferences_page(steps):
    """Opens Preferences on the page `steps` after General."""
    manuscript(False, False)
    press("ctrl+comma")
    # The dialog opens on General, with the focus on its button in the switcher.
    press(*["Right"] * steps, "space")


def about(_book):
    manuscript(False, False)
    press("F10", "Up", "Return")


def goals_popover(_book):
    """The goals, from the status in the corner."""
    manuscript(False, False)
    press("ctrl+shift+o")


def sprint_page(book):
    goals_popover(book)
    press("Return")


def sprint(book, words, written):
    """A sprint of `words`, of which `written` are there."""
    sprint_page(book)
    xdotool("type", str(words))
    press("Return", "End")
    xdotool("type", "--delay", "20", " lamp" * written)
    # The save, then the count that follows it.
    time.sleep(3 * SETTLE)


def running_sprint(book):
    sprint(book, 50, 31)
    press("ctrl+shift+o")


def finished_sprint(book):
    sprint(book, 12, 12)


def goals_dialog(book):
    goals_popover(book)
    press("Tab", "Return")


def full_screen(_book):
    manuscript(False, False)
    press("F11")


def shortcuts(_book):
    manuscript(False, False)
    press("ctrl+question")


def fail_save(book):
    """Makes the next save fail for real: the book folder becomes read-only."""
    for folder in (book, book / "manuscript"):
        folder.chmod(0o500)
    press("Down", "End")
    xdotool("type", "--delay", "50", " x")
    # The flush waits for a quiet period before it tries to write.
    time.sleep(3 * SETTLE)


def delete_toast(_book):
    row_menu(_book)
    # The last entry of the menu of a chapter is Move to Darlings: Up wraps to it.
    press("Up", "Return")


def save_error(book):
    manuscript(True, True)
    fail_save(book)


def irreversible(book):
    open_book()
    fail_save(book)
    press("alt+Left")
    # The window waits for a clean session before it asks.
    time.sleep(5 * SETTLE)


def narrow(_book):
    open_book()
    to_current_chapter()


def narrow_book_pane(_book):
    narrow(_book)
    press("F9")


def footnote(_book):
    """The fifth footnote open in its popover, from the keyboard."""
    manuscript(False, False)
    press(*["ctrl+Down"] * 2, *["ctrl+Right"] * 5, "ctrl+shift+n")


WORD_NAMESPACE = "http://schemas.openxmlformats.org/wordprocessingml/2006/main"
RELATIONS = "http://schemas.openxmlformats.org/officeDocument/2006/relationships"


def word_paragraph(text, style="", inside=""):
    """A paragraph of a Word document, with the marks of `inside` after its text."""
    look = f'<w:pPr><w:pStyle w:val="{style}"/></w:pPr>' if style else ""
    return f"<w:p>{look}<w:r><w:t>{text}</w:t></w:r>{inside}</w:p>"


def word_manuscript(path):
    """The document of mockup 49: 2 Parts, 6 chapters and something of each kind to look at."""
    cell = f"<w:tc>{word_paragraph('salt')}</w:tc>"
    table = f"<w:tbl><w:tr>{cell * 2}</w:tr></w:tbl>"
    item = '<w:p><w:pPr><w:numPr><w:ilvl w:val="0"/><w:numId w:val="1"/></w:numPr></w:pPr><w:r><w:t>a sack</w:t></w:r></w:p>'
    marks = (
        "".join(f'<w:ins w:id="{change}" w:author="M"><w:r><w:t> more</w:t></w:r></w:ins>'
                "<w:r><w:t> salt</w:t></w:r>" for change in range(14))
        + "<w:r><w:drawing/></w:r>" * 5 + '<w:r><w:commentReference w:id="1"/></w:r>' * 3
    )

    def chapter(title, words, sections=1, style="Heading2"):
        scene = word_paragraph(("salt " * (words // sections)).strip())
        return word_paragraph(title, style) + word_paragraph("***").join([scene] * sections)

    body = "".join((
        word_paragraph("Low Water", "Title"), word_paragraph("Low Water, a novel by E. Marini"),
        word_paragraph("Dedication", "Heading1"), word_paragraph("For those who stayed on the coast all winter"),
        chapter("Prologue", 1240, 2, "Heading1"),
        word_paragraph("Part One: The Coast", "Heading1"),
        chapter("Chapter 1: The Customs Shed", 3120, 3), chapter("Chapter 2: White Gold", 4480, 4),
        chapter("Chapter 3: The Weighing House", 2960),
        word_paragraph("Part Two: The Pass", "Heading1"),
        chapter("Chapter 4: Snow Line", 3300, 2), table, word_paragraph("The end.", inside=marks),
        chapter("Chapter 5: The Toll", 2875), table, chapter("Chapter 6: Low Water", 4100, 2), item,
    ))
    styles = "".join(
        f'<w:style w:type="paragraph" w:styleId="Heading{level}"><w:name w:val="heading {level}"/></w:style>'
        for level in (1, 2)
    ) + '<w:style w:type="paragraph" w:styleId="Title"><w:name w:val="Title"/></w:style>'
    level = '<w:lvl w:ilvl="0"><w:numFmt w:val="bullet"/><w:lvlText w:val="•"/></w:lvl>'
    core = "http://schemas.openxmlformats.org/package/2006/metadata/core-properties"
    parts = {
        "[Content_Types].xml": '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"/>',
        "_rels/.rels": '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">'
        f'<Relationship Id="r1" Type="{RELATIONS}/officeDocument" Target="word/document.xml"/></Relationships>',
        "word/_rels/document.xml.rels":
        '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">'
        f'<Relationship Id="r1" Type="{RELATIONS}/styles" Target="styles.xml"/>'
        f'<Relationship Id="r2" Type="{RELATIONS}/numbering" Target="numbering.xml"/></Relationships>',
        "word/numbering.xml": f'<w:numbering xmlns:w="{WORD_NAMESPACE}"><w:abstractNum w:abstractNumId="1">{level}'
        '</w:abstractNum><w:num w:numId="1"><w:abstractNumId w:val="1"/></w:num></w:numbering>',
        "word/styles.xml": f'<w:styles xmlns:w="{WORD_NAMESPACE}">{styles}</w:styles>',
        "word/document.xml": f'<w:document xmlns:w="{WORD_NAMESPACE}"><w:body>{body}</w:body></w:document>',
        "docProps/core.xml": f'<cp:coreProperties xmlns:cp="{core}" xmlns:dc="http://purl.org/dc/elements/1.1/">'
        f"<dc:creator>{AUTHOR}</dc:creator></cp:coreProperties>",
    }
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as archive:
        for name, text in parts.items():
            archive.writestr(name, text)


def text_manuscript(path):
    """The notes of mockup 50: eight sections, and nothing that looks like a chapter."""
    scene = "The snow came early that year, and with it, from the far side of the pass, the wolves. "
    path.write_text("\n\n***\n\n".join([scene + "snow " * 1562] * 8) + "\n", encoding="utf-8")


# Home in the side bar of the file chooser of GTK, and the first row of its list.
CHOOSER_HOME = (62, 61)
CHOOSER_FIRST_ROW = (250, 92)


def rest_pointer():
    """The pointer in the corner, where it covers and hovers nothing."""
    width, height = mockup_capture.WIDE
    xdotool("mousemove", str(width - 1), str(height - 1))
    time.sleep(SETTLE)


def new_menu(_book):
    """The New menu of the library."""
    click((24, 24), "1")
    rest_pointer()


# In the window of mockup 69: where the menu of the book opens, the entry Cover of that
# menu, and the entries under the pointer in mockups 69 and 82.
BOOK_MENU = (310, 250)
COVER_ENTRY = (450, 389)
PAINT_ENTRY = (440, 383)
GENERATED_ENTRY = (440, 306)
PICTURE_SIZE = (1024, 1536)


def painted_picture():
    """What the service of the captures paints: a sky, a band of light and the sea."""
    width, height = PICTURE_SIZE
    rows = bytearray()
    for y in range(height):
        light = max(0.0, 1 - abs(y - 0.52 * height) / (0.12 * height))
        sea = y > 0.72 * height
        base = (24, 66, 84) if sea else (40 + y // 40, 84 + y // 40, 104)
        glow = (232, 178, 108)
        colour = bytes(round(b + (g - b) * light * 0.8) for b, g in zip(base, glow))
        rows += b"\0" + colour * width
    return png(width, height, rows)


@contextlib.contextmanager
def painting_service(paints):
    """Stands in for OpenAI on this computer; yields its address. With `paints` false
    the picture is never ready, as in mockup 71."""
    ended = threading.Event()

    class Service(http.server.BaseHTTPRequestHandler):
        def do_POST(self):
            self.rfile.read(int(self.headers["Content-Length"]))
            if self.path.endswith("/responses"):
                text = {"type": "output_text", "text": "A quiet sea at dusk."}
                answer = {"output": [{"type": "message", "content": [text]}]}
            else:
                if not paints:
                    ended.wait()
                answer = {"data": [{"b64_json": base64.b64encode(painted_picture()).decode()}]}
            body = json.dumps(answer).encode()
            with contextlib.suppress(OSError):
                self.send_response(200)
                self.send_header("Content-Type", "application/json")
                self.send_header("Content-Length", str(len(body)))
                self.end_headers()
                self.wfile.write(body)

        def log_message(self, *_arguments):
            """The captures say what they did themselves."""

    with http.server.ThreadingHTTPServer(("127.0.0.1", 0), Service) as server:
        server.daemon_threads = True
        threading.Thread(target=server.serve_forever, daemon=True).start()
        try:
            yield f"http://127.0.0.1:{server.server_address[1]}/v1"
        finally:
            ended.set()
            server.shutdown()


def cover_menu(entry):
    """The submenu Cover of the first book, with the pointer on `entry`."""
    def open_menu(_book):
        time.sleep(SETTLE)
        click(BOOK_MENU, "3")
        click(COVER_ENTRY, "1")
        xdotool("mousemove", *map(str, entry))
        time.sleep(SETTLE)

    return open_menu


def paint_dialog(book):
    """The question before a cover is painted, with an invented key."""
    cover_menu(PAINT_ENTRY)(book)
    click(PAINT_ENTRY, "1")
    xdotool("type", "sk-synthetic-key-0000000")
    rest_pointer()


def paint(book):
    paint_dialog(book)
    press("Return")
    time.sleep(2 * SETTLE)


def seed_painted_cover(book):
    """The painted cover of mockup 82, as Stesura keeps it."""
    folder = book / "assets"
    folder.mkdir()
    name = f"{uuid.uuid5(uuid.NAMESPACE_URL, COVERED + ' cover')}.png"
    (folder / name).write_bytes(painted_picture())
    (folder / "cover.toml").write_text(
        f'schema_version = 2\nshown = "painted"\npainted = "{name}"\n', encoding="utf-8")


def choose_manuscript(book, name, write):
    """Writes the file `name` and chooses it in the file chooser of GTK, which is open."""
    # The first folder of the home folder by its name, with only this file in it.
    path = book.parents[3] / "Books" / name
    path.parent.mkdir()
    write(path)
    time.sleep(SETTLE)
    click(CHOOSER_HOME, "1")
    # The folder, and then the file in its place.
    for _ in range(2):
        xdotool("mousemove", *map(str, CHOOSER_FIRST_ROW), "click", "--repeat", "2", "1")
        time.sleep(2 * SETTLE)
    rest_pointer()


def import_of(name, write):
    """The answer to the file `name`, chosen from the New menu."""
    def reach(book):
        new_menu(book)
        press("Down", "Down", "Return")
        choose_manuscript(book, name, write)
    return reach


def more_chapters(path):
    """The document of mockup 53: three chapters under lines such as "Chapter 1", and a picture."""
    def chapter(title, words, sections=1):
        scene = ("lamp " * (words // sections)).strip()
        return f"{title}\n\n" + "\n\n***\n\n".join([scene] * sections)

    path.write_text("\n\n".join((
        chapter("Chapter 1: The Lamp Room", 3340, 2), chapter("Chapter 2: Stairs", 1905),
        "![](stairs.png)", chapter("Chapter 3: The Second Logbook", 4120, 3),
    )) + "\n", encoding="utf-8")


def import_chapters_menu(_book):
    manuscript(True, False)
    press("F10")


def import_chapters(book):
    import_chapters_menu(book)
    # From the end of the menu: About, Keyboard Shortcuts, Preferences, and the entry.
    press(*["Up"] * 4, "Return")
    choose_manuscript(book, "island-chapters.md", more_chapters)


def chapters_imported(book):
    import_chapters(book)
    press("Return")


def in_the_box(_book):
    """The caret on the empty last line of the box, from the keyboard."""
    manuscript(False, False)
    press(*["ctrl+Down"] * 4, *["Down"] * 6, "Home")


def format_menu(book):
    """The Format menu with the focus on LitRPG Box."""
    in_the_box(book)
    press("F10", *["Down"] * 6, "Return", *["Down"] * 7)


def in_format_menu(book):
    """The Format menu with the caret in the centered paragraph of mockup 57."""
    manuscript(False, False)
    press(*["ctrl+Down"] * 3, "End")
    press("F10", *["Down"] * 6, "Return")
    rest_pointer()


def all_prose_left(_book):
    """All prose aligned left from the menu, as the toast says."""
    manuscript(False, False)
    press("F10", *["Down"] * 6, "Return")
    click(ALIGN_ALL_LEFT, "1")
    rest_pointer()


def body_fonts(_book):
    """The list of Body Font, with a font of the computer in use."""
    preferences_page(1)
    click(BODY_FONT, "1")


def word_menu(_book):
    """The context menu of a selected word."""
    manuscript(False, False)
    xdotool("mousemove", *map(str, BREAKWATER), "click", "--repeat", "2", "--delay", "80", "1")
    time.sleep(SETTLE)
    click(BREAKWATER, "3")
    press("Up", "Up")


def read_aloud_from(point):
    """Read Aloud From Here, on the word at `point`."""
    manuscript(False, False)
    click(point, "1")
    # The menu opens on its first entry, and this one is the last.
    press("shift+F10", "Up", "Return")
    rest_pointer()


def interface_languages(_book):
    """The list of the languages of the interface."""
    preferences_page(0)
    click(INTERFACE_LANGUAGE, "1")


def write(text):
    """Types `text` at the caret."""
    xdotool("type", "--clearmodifiers", "--delay", "30", text)
    time.sleep(SETTLE)


def on_a_word(_book):
    """Normal mode, on the first letter of a word of the fourth paragraph."""
    manuscript(False, False)
    write("}}}24w")


def whole_line(_book):
    """The third paragraph selected as a line, with the caret on its last letter."""
    manuscript(False, False)
    write("}}$V")


def vim_shortcuts(book):
    on_a_word(book)
    press("ctrl+question")
    write("vim")


def narrow_vim(book):
    """The last word of the fourth paragraph in a window of a phone."""
    narrow(book)
    write("}}}$b")


def export_book(_book):
    manuscript(False, False)
    press("ctrl+shift+e")


def export_chapter(book):
    manuscript(True, False)
    row_menu_on_page(book)
    # Export Chapter… comes before Move to Darlings, the last entry, which Up wraps to.
    press("Up", "Up", "Return")


# The row of the third scene in the BOOK pane while the caret is on the title page, where
# a screenplay opens.
THIRD_SCENE = (100, 233)


def next_speaker(_book):
    """The empty line after the last action of the third scene, with ELIO in grey."""
    open_book()
    click(THIRD_SCENE, "1")
    # Past the nine paragraphs of the scene, to the end of the last one.
    press(*["ctrl+Down"] * 10, "Return", "Return")
    rest_pointer()


def elements_menu(book):
    next_speaker(book)
    click((130, 104), "1")


def scene_cards(book):
    next_speaker(book)
    click((775, 23), "1")
    rest_pointer()


def title_page(_book):
    open_book()
    # From the title to the end of the author.
    press("Tab", "Tab", "End")
    rest_pointer()


def export_script(book):
    next_speaker(book)
    press("ctrl+shift+e")


def bound_book_end(book):
    """The last rows of the dialog of the volume, with Unbind."""
    bound_book(book)
    xdotool("mousemove", "720", "600", "click", "--repeat", "15", "5")
    time.sleep(SETTLE)
    rest_pointer()


def pen_names(_book):
    """The menu of the names, with the pointer on its first command as in the mockup."""
    click((720, 28), "1")


def book_menu(_book):
    """The menu of Salt Roads."""
    time.sleep(SETTLE)
    click((470, 250), "3")


def shelf_menu(_book):
    """The menu of the second shelf."""
    time.sleep(SETTLE)
    click((100, 457), "1")


def bound_book(_book):
    """The dialog of the volume."""
    time.sleep(SETTLE)
    click((118, 600), "1")
    rest_pointer()


def export_page(title):
    """The page of the export dialog whose row stands at `title`."""
    def run(book):
        export_book(book)
        click(title, "1")
        # Off the row it opened, which would stay lit.
        xdotool("mousemove", "5", "895")
        time.sleep(SETTLE)
    return run


def email_draft(_book):
    manuscript(False, False)
    press("ctrl+e")


STATES = {
    "01": lambda _book: manuscript(True, True),
    "02": dimmed,
    "03": lambda _book: manuscript(False, False),
    "04": focused,
    "05": lambda _book: manuscript(True, True),
    "06": of_a_parted_book(add_menu),
    "07": of_a_parted_book(dedication),
    "08": of_a_parted_book(row_menu_on_page),
    "09": go_to,
    "10": find,
    "11": placeholder,
    "12": main_menu,
    "13": goals_popover,
    "14": notes,
    "15": corkboard,
    "16": outline_list,
    "17": darlings,
    "18": shelf,
    "19": shelf,
    "20": welcome,
    "21": lambda _book: preferences_page(2),
    "22": lambda _book: preferences_page(1),
    "23": shortcuts,
    "24": delete_toast,
    "25": save_error,
    "26": irreversible,
    "27": narrow,
    "28": narrow_book_pane,
    "30": goals_popover,
    "31": sprint_page,
    "32": running_sprint,
    "33": goals_dialog,
    "34": finished_sprint,
    "35": footnote,
    "36": in_the_box,
    "37": format_menu,
    "38": on_a_word,
    "39": whole_line,
    "40": drawn_rectangle,
    "41": selection_menu,
    "42": dragged_cards,
    "43": cards_moved_out,
    "44": loose_card_menu,
    "45": pasted_list,
    "46": vim_shortcuts,
    "47": narrow_vim,
    "48": new_menu,
    "49": import_of("low-water-final.docx", word_manuscript),
    "50": import_of("winter-notebook.txt", text_manuscript),
    "51": import_of("Old Draft.doc", lambda path: path.write_bytes(b"old")),
    "52": import_chapters_menu,
    "53": import_chapters,
    "54": chapters_imported,
    "55": export_book,
    "56": export_chapter,
    "57": in_format_menu,
    "58": all_prose_left,
    "59": body_fonts,
    "60": word_menu,
    "61": lambda _book: read_aloud_from(FAULT),
    "62": lambda _book: preferences_page(0),
    "63": interface_languages,
    "69": cover_menu(PAINT_ENTRY),
    "70": paint_dialog,
    "71": paint,
    "72": paint,
    "82": cover_menu(GENERATED_ENTRY),
    "84": lambda _book: read_aloud_from(NAME),
    "64": pen_names,
    "65": book_menu,
    "66": shelf_menu,
    "67": shelf,
    "68": bound_book,
    "73": export_book,
    "74": export_page((720, 622)),
    "75": export_page((720, 674)),
    "76": email_draft,
    "77": next_speaker,
    "78": elements_menu,
    "79": scene_cards,
    "80": title_page,
    "81": export_script,
    "83": shelf,
}


def single_pages(_book):
    manuscript(False, False)
    # After the four profiles of the page and Continuous.
    press("F10", *["Down"] * 5, "Return", "ctrl+Prior", "ctrl+Next")


# Screens without a mockup, captured only when `--only` names them.
EXTRA = {
    "bound-book-end": bound_book_end,
    "about": about,
    "focus-paragraph": focused,
    "fullscreen": full_screen,
    "pages": single_pages,
    "footnotes-pages": single_pages,
    "footnotes-pages-first": lambda book: (single_pages(book), press("ctrl+Prior", "ctrl+Prior")),
    "footnotes-off": lambda _book: manuscript(False, False),
    "preferences-general": lambda _book: preferences_page(0),
    "preferences-covers": lambda book: (paint(book), press("ctrl+comma")),
    "cover-too-short": cover_menu(GENERATED_ENTRY),
    "cover-awaited": lambda book: (paint(book), cover_menu(GENERATED_ENTRY)(book)),
    "preferences-shortcuts": lambda _book: preferences_page(3),
}
# The mockups with a light window; every other one of the check is dark.
COVERS = ("69", "70", "71", "72", "82", "preferences-covers", "cover-too-short", "cover-awaited")
LIGHT = ("05", "18", "20", "26", "48", "49", "50", "51", "64", "65", "66", "67", "68", "83", "bound-book-end", *COVERS)
# The mockups of the bookshelf, which holds more than one book.
SHELVES = ("18", "19", "48", "49", "50", "51", "83", *COVERS)
# The mockup of the first start, and where its window is on the screen.
FIRST_START = "20"
FIRST_START_PLACE = ("390", "130")
# The mockups with another page than Paper.
PROFILES = {"04": "night", "05": "light"}
# The modules each screen is drawn with; they need a build that has them.
CARDS = ("15", "16", "40", "41", "42", "43", "44", "45")
FOCUS = ("04", "12", "21", "22", "focus-paragraph")
GOALS = ("01", "13", "18", "19", "27", "30", "31", "32", "33", "34", *COVERS)
# What the author chose of Focus Mode.
FOCUS_LOOK = {
    "04": 'focus_mode = true\nfocus_unit = "sentence"\ntypewriter_scrolling = true\n',
    "12": "typewriter_scrolling = true\n",
    "22": "typewriter_scrolling = true\n",
    "focus-paragraph": "focus_mode = true\n",
}
# The mockup of the footnotes.
FOOTNOTES = "35"
# The mockups of LitRPG boxes and of the Vim keys.
LITRPG = ("36", "37")
VIM = ("38", "39", "46", "47")
# The mockups of the alignment and of the other fonts.
ALIGNMENT = ("57", "58", "59")
# The mockups of Look Up, reading aloud and the General page; those with a voice.
READ_ALOUD = ("60", "61", "62", "63", "84")
VOICES = ("61", "62", "63")
# The voice of mockup 62.
CHOSEN_VOICE = """schema_version = 1

[voice]
module = "check"
name = "Giulia"
language = "it"
"""
# The mockup of the format of the last export, and those of the export for agents and
# printers, all with More Exports.
MORE_EXPORTS = "56"
PUBLISHING = ("73", "74", "75", "76")
# The mockups of Import Chapters….
IMPORT_CHAPTERS = ("52", "53", "54")
LAST_EXPORT = "docx"
# The mockups of the screenplay.
SCREENPLAY = ("77", "78", "79", "80", "81")
# The mockup of the library with a screenplay in it.
SCRIPT_ON_SHELF = "83"
# The mockups of pen names, and of a shelf that is or becomes one book.
PEN_NAMES = ("64", "65")
COAST_SHELF = {"66": "The Coast", "67": "The Coast Trilogy", "68": "The Coast Trilogy",
               "bound-book-end": "The Coast Trilogy"}
MODULES = {
    **dict.fromkeys((*PEN_NAMES, *COAST_SHELF), ("covers", "goals", "pen-names")),
    **dict.fromkeys(FOCUS, ("focus-mode",)),
    **dict.fromkeys(GOALS, ("goals",)), **dict.fromkeys(CARDS, ("cards",)),
    "01": ("cards", "goals"), "pages": ("page-views",),
    **dict.fromkeys(IMPORT_CHAPTERS + (MORE_EXPORTS,) + PUBLISHING, ("more-exports",)),
    "14": ("chapter-notes",),
    **dict.fromkeys(COVERS, ("covers", "goals")),
    **dict.fromkeys(SCREENPLAY, ("cards", "screenplay")),
    SCRIPT_ON_SHELF: ("goals", "screenplay"),
    **dict.fromkeys(LITRPG, ("goals", "litrpg", "poetry")),
    # The Vim keys are switched on for the computer, in the file of the look.
    **dict.fromkeys(VIM, ("goals",)),
    **dict.fromkeys(ALIGNMENT, ("goals", "poetry", "alignment-fonts")),
    **dict.fromkeys(READ_ALOUD, ("goals", "read-aloud")),
    FOOTNOTES: ("footnotes",), "footnotes-pages": ("footnotes", "page-views"),
    "footnotes-pages-first": ("footnotes", "page-views"),
}


def seed_goals(library, books):
    """The goals of the mockups, and the last thirty days of the first book."""
    (library / "goals.toml").write_text("schema_version = 1\nwords_a_day = 2000\n", encoding="utf-8")
    # A writing day begins at four in the morning.
    today = (datetime.datetime.now() - datetime.timedelta(hours=4)).date()
    days = {today - datetime.timedelta(days=ago): (ago * 733) % 2600 for ago in range(1, 30) if ago % 5}
    days[today] = 1240
    for book, goal in books.items():
        (book / "progress").mkdir()
        (book / "progress" / "goal.toml").write_text(
            f"schema_version = 2\nwords = {goal}\n", encoding="utf-8")
    lines = [f"{day} = {words}" for day, words in sorted(days.items())]
    # The file of another computer of the author.
    (next(iter(books)) / "progress" / "0000000a.toml").write_text(
        "\n".join(["schema_version = 2", "", "[days]", *lines]) + "\n", encoding="utf-8")


def capture(number, binary, output, display, framebuffer):
    """Runs the app once, brings it into the state of `number` and saves the screen."""
    with tempfile.TemporaryDirectory() as home:
        # The library is in the documents of the author, as after the first start.
        documents = Path(home) / "Documents"
        footnotes = number == FOOTNOTES or number.startswith("footnotes")
        chapters = WITH_FOOTNOTES if footnotes else WITH_BOX if number in LITRPG else CHAPTERS
        chapters = WITH_NOTICE if number == "57" else chapters
        if number in SCREENPLAY:
            book = mockup_script.seed(documents / "Stesura")
        else:
            book = seed_library(documents / "Stesura", parted=number in PARTED, chapters=chapters)
        if number == SCRIPT_ON_SHELF:
            on_shelf = [own for own in SHELF if own[0] != "The Glass Cartographer"]
            script = mockup_script.seed(documents / "Stesura")
            seed_shelves(book.parent.parent, book, on_shelf, script=script)
        elif number in SHELVES:
            shelf = COVER_SHELF if number in COVERS else SHELF
            if number == "cover-too-short":
                shelf = ((COVERED, 0, 41), *COVER_SHELF[1:])
            seed_shelves(book.parent.parent, book, shelf)
        if number in PEN_NAMES:
            seed_pen_names(book.parent.parent, book)
        if number in COAST_SHELF:
            seed_shelves(book.parent.parent, book, COAST, (None, COAST_SHELF[number]))
        if COAST_SHELF.get(number) == "The Coast Trilogy":
            seed_volume(book.parent.parent, COAST_SHELF[number])
        library = book.parent.parent
        if number in PUBLISHING:
            seed_publishing(library, book)
        modules = MODULES.get(number, ())
        if modules:
            enabled = "".join(f"{name} = true\n" for name in modules)
            (library / "library.toml").write_text(
                f"schema_version = 1\n\n[features]\n{enabled}", encoding="utf-8"
            )
        if "goals" in modules:
            goals = {book: 6000}
            # Salt Roads.
            for title, _, words in SHELF[:1] if number in SHELVES or "pen-names" in modules else ():
                goals[book.parent / str(uuid.uuid5(uuid.NAMESPACE_URL, title))] = words * 3
            seed_goals(library, goals)
        if number == "59":
            (library / "page.toml").write_text(
                f'schema_version = 1\nbody_font = "installed:{INSTALLED_FONT}"\n', encoding="utf-8"
            )
        if number == "82":
            seed_painted_cover(book.parent / str(uuid.uuid5(uuid.NAMESPACE_URL, COVERED)))
        config = Path(home) / "config"
        gtk_settings(config)
        if number != FIRST_START:
            remember_library(config, documents / "Stesura")
        profile = PROFILES.get(number, "paper")
        (config / "stesura-development").mkdir(exist_ok=True)
        (config / "stesura-development" / "page-look.toml").write_text(
            f'schema_version = 1\nprofile = "{profile}"\n' + FOCUS_LOOK.get(number, "vim_keys = true\n" if number in VIM else ""),
            encoding="utf-8",
        )
        if number == MORE_EXPORTS:
            (config / "stesura-development" / "export.toml").write_text(
                f'schema_version = 1\nformat = "{LAST_EXPORT}"\n', encoding="utf-8"
            )
        if number in ("62", "63"):
            (config / "stesura-development" / "speech.toml").write_text(CHOSEN_VOICE, encoding="utf-8")
        socket = Path(home) / "speech.sock"
        voice = contextlib.nullcontext()
        if number in VOICES:
            voice = speech_service.speech_service(socket)
        env = {
            **os.environ, "HOME": home, "SPEECHD_ADDRESS": speech_service.address(socket),
            "XDG_CONFIG_HOME": str(config),
            "DISPLAY": display, "GDK_BACKEND": "x11", "GTK_IM_MODULE": "simple",
            "GSK_RENDERER": "cairo", "LC_ALL": "C.UTF-8", "XDG_DATA_HOME": home,
            "ADW_DEBUG_COLOR_SCHEME": "prefer-light" if number in LIGHT else "prefer-dark",
        }
        env.pop("WAYLAND_DISPLAY", None)
        os.environ["DISPLAY"] = display
        with contextlib.ExitStack() as service:
            if "covers" in modules:
                # Never the real service, nor the keyring of who takes the captures.
                env["STESURA_COVERS_AT"] = service.enter_context(painting_service(number not in ("71", "cover-awaited")))
            service.enter_context(voice)
            service.enter_context(keyboard_smoke.running_app([str(binary)], env))
            width, height = mockup_capture.expected_size(number)
            title = "^Welcome to Stesura$" if number == FIRST_START else "^Stesura$"
            window = xdotool("search", "--sync", "--onlyvisible", "--name", title,
                             timeout=keyboard_smoke.STARTUP_TIMEOUT).splitlines()[-1]
            if number == FIRST_START:
                xdotool("windowmove", window, *FIRST_START_PLACE)
            else:
                xdotool("windowsize", window, str(width), str(height))
                xdotool("windowmove", window, "0", "0")
            xdotool("windowfocus", "--sync", window)
            # Out of the page: a pointer at rest in the corner covers and hovers nothing.
            xdotool("mousemove", str(width - 1), str(height - 1))
            time.sleep(SETTLE)
            (STATES | EXTRA)[number](book)
            (output / f"{number}.png").write_bytes(png_from_xwd(framebuffer.read_bytes()))
        for folder in (book, book / "manuscript"):
            folder.chmod(0o700)


def main(argv=None):
    parser = argparse.ArgumentParser(description="Captures the screens of the mockup check")
    parser.add_argument("output", type=Path)
    parser.add_argument("--only", default=",".join(STATES), help="mockup numbers, comma separated")
    parser.add_argument("--binary", type=Path, default=ROOT / "target/debug/stesura")
    parser.add_argument(
        "--modules-binary", type=Path, default=ROOT / "target/modules/debug/stesura",
        help="a build with --features alignment-fonts,cards,chapter-notes,covers,focus-mode,footnotes,goals,litrpg,more-exports,page-views,pen-names,poetry,read-aloud,screenplay,vim-keys, for the screens of a module",
    )
    arguments = parser.parse_args(argv)
    arguments.output.mkdir(parents=True, exist_ok=True)
    for number in arguments.only.split(","):
        builds = dict.fromkeys(MODULES, arguments.modules_binary)
        binary = builds.get(number, arguments.binary)
        with screen(mockup_capture.expected_size(number)) as (display, framebuffer):
            capture(number, binary.resolve(), arguments.output, display, framebuffer)
        print(f"{number}: {mockup_capture.capture_status(number, arguments.output / f'{number}.png')}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
