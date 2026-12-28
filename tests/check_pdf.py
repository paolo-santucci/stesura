"""Checks an exported book with independent tools (FR-29, MC-01 of Milestone 11).

    python3 tests/check_pdf.py EXPORT_BOOK

EXPORT_BOOK is the built example `export_book` of `stesura-core`. The script writes
a synthetic book in the documented file format, exports it in every page format, and
reads the PDFs with
poppler (`pdfinfo`, `pdffonts`, `pdftotext`, `pdftoppm`): page count and size,
embedded fonts, selectable text in order, bookmarks, and nothing the author keeps
to themselves. The drawn pages of the preview are compared with the pages poppler
draws from the PDF.
"""
import pathlib
import re
import struct
import subprocess
import sys
import tempfile
import uuid
import zlib

TITLE = 'Il "ponte" #1'
LONG = "Il ponte attraversava l'acqua nera della laguna, e nessuno parlava. " * 70
SECRET = "chi parla qui"
CHAPTERS = (
    ("La notte", f"{LONG}\n\nSeconda parte *corsiva*, **forte** e è già città.\n"),
    ("Il mattino \\$x\\$", "Prima.\n\n***\n\n| Un verso\n| e un altro\n\nDopo ~~tolto~~ [sotto]{.underline}"
     f"[{SECRET}]{{#p-{uuid.uuid4()} .placeholder}}.\n"),
    (None, "`#eval(1+1)` resta testo.\n"),
)
# Title page, two pages of long chapter at least, and one for each short chapter.
FEWEST_PAGES = 5
# The text of `page.toml`, if any, the page size it gives, and the fonts of the PDF:
# the body font and that of the initials (EDT-04).
FORMATS = (
    (None, "382.677 x 609.449 pts", ("Gelasio", "LibreBodoni")),
    ('schema_version = 1\nformat = "6x9in"\nbody_font = "quattro"\ndrop_cap = "fantasy"\n',
     "432 x 648 pts", ("StesuraQuattro", "TeXGyreChorus")),
    ('schema_version = 1\nbody_font = "source-serif"\ndrop_cap = "off"\n',
     "382.677 x 609.449 pts", ("SourceSerif4",)),
    # A font of the computer, which Stesura does not carry.
    ('schema_version = 1\nbody_font = "installed:Liberation Serif"\ndrop_cap = "off"\n',
     "382.677 x 609.449 pts", ("LiberationSerif",)),
)
PPI = 144
# A page is compared as a grid of cells this many pixels wide, by their mean grey.
CELL = 24
MOST_CELL_DIFFERENCE = 15
MOST_MEAN_DIFFERENCE = 2.0


def seed_library(library):
    """Writes the book in format version 2 (docs/FILE-FORMAT.md)."""
    book_id = uuid.uuid4()
    book = library / "books" / str(book_id)
    (book / "manuscript").mkdir(parents=True)
    lines = ["schema_version = 2", "", "[book]", f'id = "{book_id}"', f"title = '{TITLE}'",
             'language = "it-IT"', 'format = "novel"', "restart_numbering_by_part = false"]
    for title, source in CHAPTERS:
        chapter = uuid.uuid4()
        lines += ["", "[[chapters]]", f'id = "{chapter}"', 'kind = "chapter"',
                  f'file = "manuscript/{chapter}.md"']
        if title:
            lines.append(f"title = '{title}'")
        (book / "manuscript" / f"{chapter}.md").write_text(source, encoding="utf-8")
    (book / "book.toml").write_text("\n".join(lines) + "\n", encoding="utf-8")


def tool(*command):
    return subprocess.run(command, check=True, capture_output=True, text=True).stdout


def read_png(path):
    """Width, height and the grey values of an 8-bit RGB or RGBA PNG."""
    data = path.read_bytes()
    width, height, depth, colour = struct.unpack(">IIBB", data[16:26])
    assert depth == 8 and colour in (2, 6), (depth, colour)
    at, packed = 8, b""
    while at < len(data):
        length, kind = struct.unpack(">I4s", data[at:at + 8])
        if kind == b"IDAT":
            packed += data[at + 8:at + 8 + length]
        at += 12 + length
    raw, step = zlib.decompress(packed), 3 if colour == 2 else 4
    stride, previous, grey = width * step, bytearray(width * step), []
    for row in range(height):
        start = row * (stride + 1)
        kind, line = raw[start], bytearray(raw[start + 1:start + 1 + stride])
        if kind:
            for i in range(stride):
                left = line[i - step] if i >= step else 0
                up, corner = previous[i], previous[i - step] if i >= step else 0
                if kind == 1:
                    guess = left
                elif kind == 2:
                    guess = up
                elif kind == 3:
                    guess = (left + up) // 2
                else:
                    guess = min((left, up, corner), key=lambda c: abs(left + up - corner - c))
                line[i] = (line[i] + guess) & 255
        grey.append(line[1::step])
        previous = line
    return width, height, grey


def read_pgm(path):
    data = path.read_bytes()
    head = re.match(rb"P5\s+(\d+)\s+(\d+)\s+255\s", data)
    width, height = int(head[1]), int(head[2])
    body = data[head.end():]
    return width, height, [body[row * width:(row + 1) * width] for row in range(height)]


def cells(image):
    """The mean grey of each cell of the page."""
    width, height, rows = image
    return [sum(sum(row[x:x + CELL]) for row in rows[y:y + CELL]) / CELL ** 2
            for y in range(0, height - CELL + 1, CELL) for x in range(0, width - CELL + 1, CELL)]


def difference(one, other):
    """The largest and the mean difference between the cells of two pages."""
    # A page of a broken number of pixels is rounded by Typst and up by poppler.
    assert all(abs(a - b) <= 1 for a, b in zip(one[:2], other[:2])), f"sizes differ: {one[:2]}, {other[:2]}"
    size = min(one[0], other[0]), min(one[1], other[1])
    gaps = [abs(a - b) for a, b in zip(cells((*size, one[2])), cells((*size, other[2])))]
    return max(gaps), sum(gaps) / len(gaps)


def check(work, program, settings, size, families):
    library, out = work / "library", work / "out"
    out.mkdir()
    seed_library(library)
    if settings:
        (library / "page.toml").write_text(settings, encoding="utf-8")
    print(tool(program, str(library), str(out)).strip())
    pdf = str(out / "book.pdf")

    info = tool("pdfinfo", pdf)
    pages = int(re.search(r"^Pages:\s+(\d+)", info, re.M)[1])
    assert pages >= FEWEST_PAGES, info
    assert size in info and TITLE in info, info

    fonts = [line.split() for line in tool("pdffonts", pdf).splitlines()[2:]]
    assert fonts
    for font in fonts:
        # ... emb sub uni object ID
        assert font[-5] == "yes" and font[-3] == "yes", f"not embedded, or no text map: {font}"
        assert any(family in font[0] for family in families), f"an unexpected font: {font}"
    for family in families:
        assert any(family in font[0] for font in fonts), f"{family} is not in the PDF: {fonts}"
    assert any("Bold" in font[0] for font in fonts) and any("It" in font[0] for font in fonts), fonts

    # Without spaces: an initial stands apart from the word it begins.
    text = "".join(tool("pdftotext", "-raw", pdf, "-").split())
    at = 0
    for words in (TITLE, "CHAPTER 1", "La notte", "Il ponte attraversava", "Seconda parte corsiva, forte e è già città.",
                  "CHAPTER 2", "Il mattino \\$x\\$", "Prima.", "* * *", "Un verso", "e un altro", "Dopo tolto sotto.",
                  "CHAPTER 3", "`#eval(1+1)` resta testo."):
        found = text.find("".join(words.split()), at)
        assert found >= 0, f"{words!r} is not in the text after position {at}: {text[at:at + 300]!r}"
        at = found
    assert SECRET.replace(" ", "") not in text and SECRET.encode() not in (out / "book.pdf").read_bytes()

    # One bookmark for each chapter, and none for the title page.
    outline = re.search(rb"/Type /Outlines[^>]*?/Count (\d+)", (out / "book.pdf").read_bytes(), re.S)
    assert outline and int(outline[1]) == len(CHAPTERS), outline

    tool("pdftoppm", "-r", str(PPI), "-gray", pdf, str(out / "poppler"))
    drawn = sorted(out.glob("poppler-*.pgm"))
    previews = [out / f"page-{number}.png" for number in range(1, pages + 1)]
    assert len(drawn) == pages and len(list(out.glob("page-*.png"))) == pages
    worst = [difference(read_png(a), read_pgm(b)) for a, b in zip(previews, drawn)]
    print("preview against PDF, largest and mean difference of a cell:",
          [(round(a, 1), round(b, 2)) for a, b in worst])
    for largest, mean in worst:
        assert largest <= MOST_CELL_DIFFERENCE and mean <= MOST_MEAN_DIFFERENCE
    # The comparison tells two pages apart, or it would prove nothing.
    largest, mean = difference(read_png(previews[1]), read_pgm(drawn[-1]))
    assert largest > MOST_CELL_DIFFERENCE and mean > MOST_MEAN_DIFFERENCE, (largest, mean)
    print(f"PDF: {pages} pages of {size}, fonts embedded, text in order, preview the same")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    for page_settings, page_size, page_fonts in FORMATS:
        with tempfile.TemporaryDirectory() as directory:
            check(pathlib.Path(directory), str(pathlib.Path(sys.argv[1]).resolve()), page_settings, page_size, page_fonts)
