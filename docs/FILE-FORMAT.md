# The Stesura file format

A Stesura book is a folder of plain-text files. The prose is Markdown and the
information about it is TOML, so you can read, search, back up and convert a
book without Stesura.

> **Status: approved design, not yet implemented.** This page describes format
> version 2 as approved in ADR-15 ([`DEVELOPMENT.md`](../DEVELOPMENT.md)) on
> 2026-12-22. The current development code still writes an earlier draft of it.
> Until Stesura 1.0 the format can change without notice or migration: do not
> keep real manuscripts in it. If this page and ADR-15 disagree, ADR-15 decides.

## A book folder

```text
books/<book-uuid>/
  book.toml                       title, chapter titles and chapter order
  manuscript/<chapter-uuid>.md    the prose, one file per chapter
  sections/<section-uuid>.md      tags and card note of a section
  notes/<note-uuid>.md            a note
  darlings/<darling-uuid>.md      a passage you cut and kept
  loose/<uuid>.md                 a section or chapter parked outside the manuscript
```

- **All manuscript prose is in `manuscript/`.** The other folders hold what
  surrounds it. A folder or file that is not needed does not exist.
- **Files are named by identifier (a lowercase UUID), never by title.** Renaming
  or reordering chapters changes `book.toml`, not the file names.
- **One file per item** keeps conflicts small when a tool such as Syncthing
  copies the library between computers.

You may also see `.deleted-<chapter-uuid>.toml` (the record of a deleted
chapter), `conflicts/` (versions kept after an interrupted save met an outside
change) and hidden working files such as `.pending-save.toml` and
`.write-lock`. Leave those to Stesura.

## Chapters

A chapter file is Markdown and nothing else: it has no header, and its title is
in `book.toml`.

```markdown
[]{#s-0b9f3a4e-6c1d-4a52-9d7e-3f8a1c2b4d5e}

Elisa arrivò al ponte. **Nessuno** la *aspettava*, e il biglietto era [umido]{.underline}.

[Descrivere il ponte]{#p-1c8e4b5f-7d2e-4b63-8e8f-4a9b2d3c5e6f .placeholder}

«*Mai*», disse.

***

[]{#s-7d21c0aa-5b1e-4f0e-8a33-0c4d9e6f1b27}

| Il fiume non risponde,
| la notte nemmeno.

[Il capitano contò i passi.]{.flush}
```

The dialect is a small part of [Pandoc's Markdown](https://pandoc.org/MANUAL.html#pandocs-markdown),
as read by `pandoc -f markdown`. The reference version is 3.15, copied in
[`references/pandoc/`](references/pandoc/).

| Element | Written as |
|---|---|
| Paragraph | One line, with a blank line between paragraphs |
| Italic | `*text*` |
| Bold | `**text**` |
| Bold and italic | `***text***` |
| Underline | `[text]{.underline}` |
| Strikethrough | `~~text~~` |
| Paragraph without indent (flush) | `[text]{.flush}` around the whole paragraph |
| Verse | One stanza is a group of consecutive lines, each starting with `\| ` |
| Section break | `***` alone |
| Section marker | `[]{#s-<uuid>}` alone, at the start of a section |
| Point a note refers to | `[]{#a-<uuid>}` |
| Placeholder | `[reminder]{#p-<uuid> .placeholder}` |

Each element has exactly one spelling. For example, `_text_` is valid Markdown
for italic, but Stesura does not write it.

### Sections

A section is the text between two `***` breaks. Sections have no title. The
marker names the section that starts there, so the first section of a chapter has
a marker but no `***` before it. A chapter without breaks usually has no marker.

A plain `***` that you type in another editor is a normal break. Stesura adds the
missing marker the next time it edits that chapter.

### Literal characters

A character that would be read as formatting is written with a backslash before
it: `\*`, `\_`, `\[`, `\]`, `\<`, `\\` and the backtick always; others, such as
`#`, `>` or `1.`, only where they would start a Markdown block. Typographic
characters (`«»`, `“”`, `’`, `—`) are written as themselves.

### Anything else

Markdown that Stesura does not support, such as headings, lists, tables, links,
images, or a paragraph wrapped over several lines, is kept byte for byte and shown
read-only. It is never rewritten or removed. A span with attributes Stesura does
not know, `[text]{.something}`, keeps them, and its text stays editable.

## Items: sections, notes, Darlings, loose cards

These files start with a TOML header between two `+++` lines. The body after it
uses the same Markdown as a chapter.

The file of the first section above, `sections/0b9f3a4e-6c1d-4a52-9d7e-3f8a1c2b4d5e.md`:

```markdown
+++
schema_version = 2
tags = ["ponte", "indizio"]
+++

Elisa trova il biglietto e capisce di essere seguita.
```

| Folder | Header holds | Body holds |
|---|---|---|
| `sections/` | Data about the section, such as tags | The card note, **not** the section's prose |
| `notes/` | What the note refers to (book, chapter, section or point) and its order | The note |
| `darlings/` | Where the passage came from: chapter, section and nearby words | The cut passage |
| `loose/` | `kind` (`"section"` or `"chapter"`), order, and the title of a chapter | The parked prose |

- The identifier links a section to its file: `#s-0b9f…` in the chapter is
  `sections/0b9f….md`. The file exists only if there is something to store.
- A parked section keeps its identifier, so its file in `sections/` stays valid.
  Loose cards do not count as words and are not exported.
- A Darling leaves no mark in the chapter it came from.
- Apart from `schema_version` and `kind`, the exact header keys are settled when
  each feature is implemented. The `tags` key above is an example.

## `book.toml`

It holds the book's title and settings, then one `[[chapters]]` entry per chapter
**in reading order**, each with its identifier, kind, title and file. This is
the only place that records chapter titles and order.

Every TOML document in a book has `schema_version = 2`. Stesura refuses to write
to a document with another version. It keeps keys it does not know.

## Reading a book without Stesura

- **Any text editor** opens every file. Read the chapters in the order given by
  `book.toml`.
- **Pandoc** converts chapters, for example
  `pandoc -f markdown manuscript/<chapter-uuid>.md -o chapter.docx`. It prints the
  text of placeholders and an empty paragraph for each section marker. Stesura's own
  exports will remove both.
- **Other Markdown apps** show the prose, italic, bold and breaks. Codes in curly
  brackets, and the `+++` headers of item files, appear as text.

Prefer to edit books in Stesura. If you do edit a file elsewhere, close the book
first and leave the identifiers in curly brackets as they are.
