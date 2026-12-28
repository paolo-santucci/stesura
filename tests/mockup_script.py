"""The synthetic screenplay of mockups 77 to 81: "The Night Ferry" by E. Marini.

Each scene has the length the mockups give it, in eighths of a page, so the third one
starts on page 4 of 8.
"""
import uuid

TITLE = "The Night Ferry"
# The name of the book in the library, without the article of the title page.
NAME = "Night Ferry"
AUTHOR = "E. Marini"
CONTACT = ("E. Marini", "Via del Porto 9", "57037 Portoferraio", "e.marini@example.org")
DRAFT = ("Second draft", "26 December 2026")
# Rows of an eighth of a page of 54 rows.
EIGHTH = 54 / 8
FILLER = "The lamp turns and nobody on the quay looks up."

DECK = """The harbour lights shrink. ELIO stands at the rail with his bag between his feet. MARTA comes up the stairs with a lantern she does not need.

MARTA
You missed it.

ELIO
(not turning)
I am on it.

MARTA
That is what I said.

She sets the lantern on a crate of paraffin. Behind them the light turns, once, twice."""
ENGINE = """A gauge that never moves. NICOLA taps the glass, satisfied.

NICOLA
It has said the same thing since the war. I find it restful.

The needle moves.

NICOLA
Ah."""


def speech(*names):
    return "\n\n".join(f"{name}\nNot tonight." for name in names)


# Heading, length in eighths, what is written of it, and the note on its card.
SCENES = (
    ("INT. HARBOUR OFFICE - NIGHT", 10, speech("ELIO", "SIGNORA FERRI"),
     "The ledger, the key, the last night of doing nothing."),
    ("EXT. QUAY - NIGHT", 14, speech("ELIO", "MARTA"), "He counts crates. She does not ask."),
    ("EXT. FERRY, DECK - NIGHT", 4, DECK, "“You missed it.” The lantern stays on the crate."),
    ("INT. ENGINE ROOM - NIGHT", 15, ENGINE + "\n\n" + speech("ELIO"),
     "The gauge. Something is wrong and nobody says so."),
    ("EXT. FERRY, DECK - DAWN", 13, speech("ELIO", "MARTA"), "Capraia, which should not be there."),
    ("EXT. LIGHTHOUSE - DAY", 7, speech("ELIO"), ""),
)


def fountain():
    """The text of the screenplay as a book keeps it."""
    def field(key, lines):
        return f"{key}:\n" + "\n".join(f"    {line}" for line in lines)

    title = "\n".join((
        field("Title", (f"_**{TITLE.upper()}**_",)), field("Credit", ("Written by",)),
        field("Author", (AUTHOR,)), field("Contact", CONTACT), field("Draft date", DRAFT),
    ))
    parts = [title]
    for heading, eighths, written, _ in SCENES:
        # A scene is a heading, what is written and lines of action, with a blank row
        # after each. A long line of the text takes more rows than one.
        rows = 2 + sum(-(-len(line) // 58) or 1 for line in written.split("\n")) + 1
        missing = 0 if written is DECK else round((eighths * EIGHTH - rows) / 2)
        parts += [heading, written, *[FILLER] * missing]
        if written is DECK:
            parts.append("CUT TO:")
        if heading == "EXT. QUAY - NIGHT":
            parts.append("===")
    return "\n\n".join(parts) + "\n"


def seed(library):
    """Writes the screenplay in `library` and returns its folder."""
    book_id = uuid.uuid5(uuid.NAMESPACE_URL, TITLE)
    script = uuid.uuid5(book_id, "script")
    book = library / "books" / str(book_id)
    (book / "manuscript").mkdir(parents=True)
    (book / "sections").mkdir()
    file = f"manuscript/{script}.fountain"
    (book / "book.toml").write_text(
        f'schema_version = 2\n\n[book]\nid = "{book_id}"\ntitle = "{NAME}"\n'
        f'author = "{AUTHOR}"\nlanguage = "en-US"\nformat = "screenplay"\n'
        f'restart_numbering_by_part = false\n\n[[chapters]]\nid = "{script}"\n'
        f'kind = "screenplay"\nfile = "{file}"\n', encoding="utf-8")
    (book / file).write_text(fountain(), encoding="utf-8")
    index = ["schema_version = 1"]
    for heading, _, _, note in SCENES:
        scene = uuid.uuid5(book_id, heading)
        index += ["", "[[scenes]]", f'id = "{scene}"', f'text = "{heading}"']
        if note:
            (book / "sections" / f"{scene}.md").write_text(
                f"+++\nschema_version = 2\ndismissed = true\n+++\n\n{note}\n", encoding="utf-8")
    (book / "script.toml").write_text("\n".join(index) + "\n", encoding="utf-8")
    return book
