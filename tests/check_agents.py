"""Checks what a book gives to agents and printers with independent tools (EXP-03, EXP-05, EXP-06).

    python3 tests/check_agents.py EXPORT_AGENTS [DIRECTORY]

EXPORT_AGENTS is the built example `export_agents` of `stesura-core`. The script writes a
synthetic book long enough for a paperback, exports it, and reads the files with poppler:
the exact size of the pages and of the cover, an even count, each chapter on a right-hand
page, blank pages with nothing on them, numbers at the outer corners, embedded fonts, and
the title page and the header of Manuscript Format. With DIRECTORY, which must be new, the
files stay there to be looked at. It does not say that Amazon would take them.
"""
import pathlib
import re
import subprocess
import sys
import tempfile
import uuid
import zipfile

TITLE = "The Lighthouse Keeper"
AUTHOR = "E. Marini"
CHAPTERS = 34
PARAGRAPH = "The ferry crossed the black water of the lagoon, and nobody on deck said a word to Tomaso. "
SECRET = "who is speaking here"
CREAM = 0.0025  # inches of spine for a page
WIDTH, HEIGHT = 5.5, 8.5
MARK = "CHAPTER "


def seed_library(library):
    """Writes the book in format version 2 (docs/FILE-FORMAT.md)."""
    book_id = uuid.uuid4()
    book = library / "books" / str(book_id)
    (book / "manuscript").mkdir(parents=True)
    lines = ["schema_version = 2", "", "[book]", f'id = "{book_id}"', f'title = "{TITLE}"', f'author = "{AUTHOR}"',
             'language = "en-US"', 'format = "novel"', "restart_numbering_by_part = false"]
    for number in range(1, CHAPTERS + 1):
        chapter = uuid.uuid4()
        lines += ["", "[[chapters]]", f'id = "{chapter}"', 'kind = "chapter"', f'file = "manuscript/{chapter}.md"']
        # Chapters of different lengths, so that some end on a right-hand page.
        paragraphs = [PARAGRAPH * 5 for _ in range(3 + number % 5)]
        source = "\n\n".join(paragraphs) + f"\n\n***\n\nLater *it* rained[{SECRET}]{{#p-{uuid.uuid4()} .placeholder}}.\n"
        (book / "manuscript" / f"{chapter}.md").write_text(source, encoding="utf-8")
    (book / "book.toml").write_text("\n".join(lines) + "\n", encoding="utf-8")


def tool(*command):
    return subprocess.run(command, check=True, capture_output=True, text=True).stdout


def info(pdf):
    """The number of pages of `pdf` and their size in points."""
    text = tool("pdfinfo", str(pdf))
    size = re.search(r"^Page size:\s+([\d.]+) x ([\d.]+) pts", text, re.M)
    return int(re.search(r"^Pages:\s+(\d+)", text, re.M)[1]), float(size[1]), float(size[2])


def sheets(pdf):
    """The text of each page."""
    return tool("pdftotext", "-layout", str(pdf), "-").split("\f")[:-1]


def assert_embedded(pdf, families):
    fonts = [line.split() for line in tool("pdffonts", str(pdf)).splitlines()[2:]]
    for font in fonts:
        assert font[-5] == "yes" and font[-3] == "yes", f"not embedded, or no text map: {font}"
    for family in families:
        assert any(family in font[0] for font in fonts), f"{family} is not in {pdf.name}: {fonts}"


def assert_size(found, inches):
    for points, inch in zip(found, inches):
        assert abs(points - inch * 72) < 0.01, f"{found} pts, not {inches} in"


def check_paperback(out):
    inside, cover = out / "inside.pdf", out / "cover.pdf"
    pages, *size = info(inside)
    assert pages % 2 == 0 and pages >= 24, pages
    assert_size(size, (WIDTH, HEIGHT))
    assert_embedded(inside, ["Gelasio"])

    texts = sheets(inside)
    assert len(texts) == pages
    assert TITLE in texts[0] and AUTHOR in texts[0]
    assert "ISBN 978-0-306-40615-7" in texts[1]
    # Sheet 3 is the first page of the story.
    story = 3
    openings, blanks = [], []
    for sheet, text in enumerate(texts, 1):
        if not text.strip():
            blanks.append(sheet)
            continue
        if sheet < story:
            continue
        number = str(sheet - story + 1)
        last = text.rstrip().splitlines()[-1]
        assert last.strip() == number, f"sheet {sheet} ends in {last!r}, not {number}"
        # The number is at the left of a left-hand page and at the right of the other.
        assert (last.startswith(number) or last.index(number) < 5) == (sheet % 2 == 0), (sheet, last)
        head = text.strip().splitlines()[0].strip()
        if head.startswith(MARK):
            openings.append(sheet)
        elif head in (TITLE, AUTHOR):
            assert head == (AUTHOR if sheet % 2 == 0 else TITLE), (sheet, head)
    assert len(openings) == CHAPTERS and all(sheet % 2 for sheet in openings), openings
    assert blanks and all(sheet % 2 == 0 for sheet in blanks), blanks
    everything = "".join(texts)
    assert everything.index("Thank You") < everything.index("Also by the Author"), "the pages at the back"
    assert SECRET not in everything
    # A name is never divided.
    assert "Tomaso" in everything and not re.search(r"\bTo(?:ma)?[-‐]\n", everything)

    count, *size = info(cover)
    assert count == 1
    assert_size(size, (2 * WIDTH + pages * CREAM + 0.25, HEIGHT + 0.25))
    spine = sheets(cover)[0]
    assert (TITLE in " ".join(spine.split())) == (pages >= 80), spine
    if pages >= 80:
        assert_embedded(cover, ["Gelasio"])
    print(f"paperback: {pages} pages, {len(blanks)} blank, cover {size[0]:.2f} x {size[1]:.2f} pts")


def check_manuscript(out):
    pdf = out / "manuscript.pdf"
    _, *size = info(pdf)
    assert_size(size, (8.5, 11))
    assert_embedded(pdf, ["CourierPrime"])
    title, *story = sheets(pdf)
    for words in ("Anna Rossi", "about 48,000 words", TITLE, "by A. Rossi"):
        assert words in title, title
    assert "Rossi / " not in title
    openings = 0
    for number, text in enumerate(story, 1):
        head = text.strip().splitlines()[0].strip()
        assert head == f"Rossi / {TITLE.upper()} / {number}", head
        openings += len(re.findall(r"^\s+Chapter \d+$", text, re.M))
    everything = "".join(story)
    assert openings == CHAPTERS, openings
    assert len(re.findall(r"^\s+#$", everything, re.M)) == CHAPTERS
    assert everything.split()[-1] == "END" and SECRET not in everything

    with zipfile.ZipFile(out / "manuscript.docx") as word:
        parts = {name: word.read(name).decode() for name in word.namelist()}
    assert "Courier New" in parts["word/styles.xml"] and SECRET not in "".join(parts.values())
    assert parts["word/document.xml"].count("<w:sectPr>") == 2
    print(f"manuscript: {len(story)} pages after the title page, header and layout right")


def check(work, program):
    library = work / "library"
    out = work / "out"
    out.mkdir(parents=True)
    seed_library(library)
    print(tool(program, str(library), str(out)).strip())
    check_paperback(out)
    check_manuscript(out)


if __name__ == "__main__":
    if len(sys.argv) not in (2, 3):
        sys.exit(__doc__)
    example = str(pathlib.Path(sys.argv[1]).resolve())
    if len(sys.argv) == 3:
        check(pathlib.Path(sys.argv[2]), example)
    else:
        with tempfile.TemporaryDirectory() as directory:
            check(pathlib.Path(directory), example)
