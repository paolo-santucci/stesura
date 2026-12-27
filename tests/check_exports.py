"""Checks the exported EPUB, DOCX, Markdown, HTML and TXT with independent tools (EXP-01).

    python3 tests/check_exports.py EXPORT_BOOK [EPUBCHECK_JAR]

EXPORT_BOOK is the example `export_book` of `stesura-core`, built with the feature
`more-exports`. The script writes a synthetic book with one of everything, exports it,
and has Pandoc read every file: the words are there, in order, with their emphasis and
their footnotes, and nothing the author keeps to themselves is. The files inside the
EPUB and the DOCX are well-formed XML and their links lead somewhere. With
EPUBCHECK_JAR, the official checker of the format reads the EPUB too, and one warning
is a failure.
"""
import json
import pathlib
import posixpath
import subprocess
import sys
import tempfile
import uuid
import zipfile
from xml.etree import ElementTree

TITLE = 'Il "ponte" & <acqua>'
SECRET = "chi parla qui"
PLACEHOLDER = f"[{SECRET}]{{#p-{uuid.uuid4()} .placeholder}}"
ANCHOR = f"[]{{#a-{uuid.uuid4()}}}"
SECTION = f"[]{{#s-{uuid.uuid4()}}}"
PAGES = (
    ("dedication", None, "A *te*.\n"),
    ("contents", None, ""),
    ("part", "Il mare", ""),
    ("chapter", "La notte & l'acqua",
     f"{SECTION}\n\nEra notte, *corsiva **e forte***, **forte** e è già città.^[Una *nota* a piè di pagina.]\n\n"
     f"Prima{PLACEHOLDER} riga{ANCHOR}, ~~tolta~~ e [sotto]{{.underline}}.\n\n***\n\nDopo 1 < 2 & \\*fine\\*.\n"),
    ("chapter", None,
     "| Un verso\n| e un altro\n\n[Al centro.]{.center}\n\n``` litrpg\nForza   10\n\n<livello>\n```\n\n"
     "Ultima^[Seconda nota.] riga.\n"),
    ("epilogue", None, "Fine.\n"),
)
# In the order a reader meets them. Footnotes are apart: each format has its own place.
WORDS = ("A te.", "Il mare", "La notte & l'acqua", "Era notte, corsiva e forte, forte e è già città.", "Prima riga,",
         "Dopo 1 < 2 & *fine*.", "Un verso", "e un altro", "Al centro.", "Forza 10", "<livello>", "Ultima", "Fine.")
NOTES = ("Una nota a piè di pagina.", "Seconda nota.")
READERS = {"epub": "epub", "docx": "docx", "html": "html", "md": "markdown-smart"}
OPF = "{http://www.idpf.org/2007/opf}"
XHTML = "{http://www.w3.org/1999/xhtml}"
RELATIONSHIP = "{http://schemas.openxmlformats.org/package/2006/relationships}Relationship"


def seed_library(library):
    """Writes the book in format version 2 (docs/FILE-FORMAT.md)."""
    book_id = uuid.uuid4()
    book = library / "books" / str(book_id)
    (book / "manuscript").mkdir(parents=True)
    lines = ["schema_version = 2", "", "[book]", f'id = "{book_id}"', f"title = '{TITLE}'", 'author = "Anna Rossi"',
             'language = "it-IT"', 'format = "novel"', "restart_numbering_by_part = false"]
    for kind, title, source in PAGES:
        page = uuid.uuid4()
        lines += ["", "[[chapters]]", f'id = "{page}"', f'kind = "{kind}"', f'file = "manuscript/{page}.md"']
        if title:
            lines.append(f'title = "{title}"')
        (book / "manuscript" / f"{page}.md").write_text(source, encoding="utf-8")
    (book / "book.toml").write_text("\n".join(lines) + "\n", encoding="utf-8")


def inlines(node, found):
    """Collects the elements of a Pandoc document into `found`, by their type."""
    if isinstance(node, dict):
        if "t" in node:
            found.setdefault(node["t"], []).append(node.get("c"))
        for child in node.values():
            inlines(child, found)
    elif isinstance(node, list):
        for child in node:
            inlines(child, found)
    return found


def assert_in_order(text, name):
    text, at = " ".join(text.split()), 0
    for words in WORDS:
        found = text.find(words, at)
        assert found >= 0, f"{name}: {words!r} is not in the text after position {at}: {text[at:at + 300]!r}"
        at = found + len(words)
    for words in NOTES:
        assert words in text, f"{name}: the footnote {words!r} is missing"


def pandoc(path, reader, writer):
    command = ["pandoc", "--from", reader, "--to", writer, "--wrap=none", str(path)]
    return subprocess.run(command, check=True, capture_output=True, text=True).stdout


def check_with_pandoc(path, reader):
    assert_in_order(pandoc(path, reader, "plain"), path.name)
    found = inlines(json.loads(pandoc(path, reader, "json")), {})
    for kind, count in (("Emph", 2), ("Strong", 2), ("Strikeout", 1), ("Underline", 1), ("Header", 4)):
        assert len(found.get(kind, [])) >= count, f"{path.name}: {kind} {len(found.get(kind, []))} times, not {count}"
    if reader in ("docx", "markdown-smart"):
        assert len(found.get("Note", [])) == len(NOTES), f"{path.name}: {found.get('Note')}"


def parts(path):
    """The files in the archive, and the XML ones parsed: a malformed one raises."""
    with zipfile.ZipFile(path) as archive:
        assert archive.testzip() is None
        files = {name: archive.read(name) for name in archive.namelist()}
    xml = {name: ElementTree.fromstring(data) for name, data in files.items()
           if name.endswith((".xml", ".rels", ".xhtml", ".opf"))}
    return files, xml


def check_epub(path):
    files, xml = parts(path)
    package = xml["EPUB/package.opf"]
    listed = {item.get("href") for item in package.iter(f"{OPF}item")}
    assert listed == {name.removeprefix("EPUB/") for name in files if name.startswith("EPUB/")} - {"package.opf"}
    targets = {name: {node.get("id") for node in tree.iter()} for name, tree in xml.items()}
    links = 0
    for name, tree in xml.items():
        for link in tree.iter(f"{XHTML}a"):
            file, _, anchor = link.get("href").partition("#")
            target = posixpath.join(posixpath.dirname(name), file) if file else name
            assert target in files and (not anchor or anchor in targets[target]), f"{name}: {link.get('href')}"
            links += 1
    assert links > len(PAGES), links


def check_docx(path):
    files, xml = parts(path)
    for name in (name for name in xml if name.endswith(".rels")):
        folder = posixpath.dirname(posixpath.dirname(name))
        for link in xml[name].iter(RELATIONSHIP):
            assert posixpath.normpath(posixpath.join(folder, link.get("Target"))) in files, link.attrib


def check(work, program, epubcheck):
    library, out = work / "library", work / "out"
    out.mkdir()
    seed_library(library)
    subprocess.run([program, str(library), str(out)], check=True)
    for extension, reader in READERS.items():
        check_with_pandoc(out / f"book.{extension}", reader)
    assert_in_order((out / "book.txt").read_text(encoding="utf-8"), "book.txt")
    check_epub(out / "book.epub")
    check_docx(out / "book.docx")
    for path in out.glob("book.*"):
        contents = parts(path)[0].values() if path.suffix in (".epub", ".docx") else [path.read_bytes()]
        for data in contents:
            for secret in (SECRET, "placeholder", "#a-", "#s-"):
                assert secret.encode() not in data, f"{path.name} holds {secret!r}"
    if epubcheck:
        subprocess.run(["java", "-jar", epubcheck, "--failonwarnings", str(out / "book.epub")], check=True)
    print("exports: words in order, footnotes, emphasis and links, "
          + ("EPUBCheck without a warning" if epubcheck else "EPUBCheck not run"))


if __name__ == "__main__":
    if len(sys.argv) not in (2, 3):
        sys.exit(__doc__)
    jar = str(pathlib.Path(sys.argv[2]).resolve()) if len(sys.argv) == 3 else None
    with tempfile.TemporaryDirectory() as directory:
        check(pathlib.Path(directory), str(pathlib.Path(sys.argv[1]).resolve()), jar)
