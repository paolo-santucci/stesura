# The Stesura file format

A Stesura book is a folder of plain-text files. The prose is Markdown and the
information about it is TOML, so you can read, search, back up and convert a
book without Stesura.

> **Status: frozen at the end of Milestone 13 (2026-12-27).** This page describes
> format version 2, approved in ADR-15 and its first amendment
> ([`DEVELOPMENT.md`](../DEVELOPMENT.md)). A book written in it stays readable: every
> later change of the format converts the books by itself, after a backup (owner,
> 2026-12-26). The syntax of footnotes, alignment and LitRPG boxes is part of the frozen
> format, although the features come with Milestone 14. If this page and ADR-15
> disagree, ADR-15 decides.

## The library folder

```text
<library>/
  library.toml          the optional features, on or off
  shelves.toml          the shelves, their books in order, and the name on new books
  page.toml             the size and the look of the pages
  goals.toml            how many words you want to write on a day
  publishing.toml       your address on a manuscript, and the pages at the back of your books
  custom-words.toml     the words you added to the spell check, and its language
  pen-names.toml        which shelves belong to which pen name
  volumes.toml          the shelves bound into one book
  books/<book-uuid>/    one folder for each book
  volumes/<uuid>/       the pages a bound shelf has of its own
  imported/             what an import kept because Stesura has no place for it
```

You choose the folder at the first start; Stesura proposes `Stesura` in your
documents. Everything except `books/` is optional. `shelves.toml` has
`schema_version = 1`, an optional `author`, and one `[[shelves]]` entry for each shelf,
in order, with its `id`, its `name` (missing for the first shelf until you name it) and
`books`, the identifiers in order. A book that no shelf names is on the first shelf, so
a book folder that you copy in by hand appears by itself.

`library.toml` has `schema_version = 1` and a `[features]` table with `true` or `false` for
each optional feature you have switched. Poetry and Chapter Notes Pages were part of every
book before they had a switch: the first time a version with the switch opens a library, it
writes `true` for them if the library was in use before, and `false` if it is new. A feature
that is off changes nothing in the books: verse stays verse, and written notes stay. Vim
Keys is the one feature that is not here: it is a habit of the keyboard, so each computer
keeps it with its own settings.

`pen-names.toml` and `volumes.toml` come with the optional feature Pen Names and Bound
Shelves. They only add to the library: no book and no other file changes its format, and a
version that does not know them shows every shelf and every book.

`pen-names.toml` has `schema_version = 1` and one `[[names]]` entry for each pen name, with
its `name` (missing for a library that signs with no name) and `shelves`, the identifiers of
its shelves. The name in use is the `author` of `shelves.toml`. A shelf that no name owns
belongs to the first one. The signature of a book is the `author` in its own `book.toml`.

`volumes.toml` has `schema_version = 1` and one `[[volumes]]` entry for each shelf that was
ever bound: `id`, `shelf`, `bound` (`false` after Unbind, so that the pages wait), `parts`
(each book is a Part), `continuous` (the chapters are numbered through the whole volume)
and, only when you moved it, `books_before`: the page the books stand before, or `"last"`.
The folder `volumes/<id>/` has the format of a book, below, and holds the title and the
author of the volume and only its own pages, such as the copyright page. The chapters stay
in the books: nothing is copied. A screenplay on the shelf stays beside the volume and is not
part of it.

`goals.toml` has `schema_version = 1` and `words_a_day`. Without the file there is no
daily goal.

In `page.toml`, `underline_scene_headings = true` underlines the scene headings of every
screenplay, and `continued = false` leaves out the `(CONT'D)` after a name that speaks
again. Without the keys the headings are plain and the mark is there.

`publishing.toml` has `schema_version = 1` and what the export dialog remembers for every
book. Each key is optional: `[manuscript]` has `name`, `address`, `phone`, `email`, `font`
(`times-new-roman` or `courier`), `file` (`docx` or `pdf`) and `end`; `[authors."Name"]`
has `also_by` and `links` for the last page of a paperback by that author; `[email_draft]`
has `to`, your own address. Nothing of it leaves the library but in the files you export.

A deleted book goes to the system trash as a whole folder. Restore it from there to have
it again. In the Flatpak the trash works for `Stesura` in your documents; in another
folder the book stays where it is and Stesura says so.

## A book folder

```text
books/<book-uuid>/
  book.toml                       title, chapter titles and chapter order
  manuscript/<chapter-uuid>.md    the prose, one file per chapter
  manuscript/<uuid>.fountain      the whole text of a screenplay, in place of the chapters
  script.toml                     the identifiers of the scenes of a screenplay
  sections/<section-uuid>.md      tags and card note of a section
  notes/<note-uuid>.md            a note
  darlings/<darling-uuid>.md      a passage you cut and kept
  loose/<uuid>.md                 a section or chapter parked outside the manuscript
  history/<time>-<code>/          a snapshot: the book as it was at that moment
  publishing.toml                 the choices for a manuscript and a paperback
  progress/goal.toml              how many words the book should have
  progress/<device>.toml          the words of each day, written on one computer
  assets/cover.toml               which cover the book shows
  assets/<uuid>.png               a picture that is one of its covers, or .jpg or .webp
  imported/                       originals that an import kept
```

- **All manuscript prose is in `manuscript/`.** The other folders hold what
  surrounds it. A folder or file that is not needed does not exist.
- **Files are named by identifier (a lowercase UUID), never by title.** Renaming
  or reordering chapters changes `book.toml`, not the file names.
- **One file per item** keeps conflicts small when a tool such as Syncthing
  copies the library between computers.
- **`loose/` holds what waits outside the manuscript**: sections and chapters taken
  out of it, and ideas without words yet. The Corkboard and the import from
  NEO write it.
- **`imported/` holds originals.** See "Imported from NEO" below.

You may also see `.deleted-<chapter-uuid>.toml` (the record of a deleted
chapter), `conflicts/` (versions kept after an interrupted save met an outside
change) and hidden working files such as `.pending-save.toml` and
`.write-lock`. Leave those to Stesura.

### The save record

Before a save that touches more than one file, Stesura writes
`.pending-save.toml`: the operation (`text`, `document`, `append`, `split`,
`merge`, `delete`, `restore`, `replace` or `metadata`) and an ordered list of whole-file
writes, each with the text the file must hold before and after. A file is named
by its kind (`manifest`, `chapter`, `deleted-chapter`, `section`, `note`,
`darling` or `loose`) and its identifier, and its place in the book folder follows from
those two alone; a record never carries a path. `book.toml` is written last.
Replaying the record any number of times leaves the same files. A record that
names another kind, an identifier that is not a lowercase UUID, a repeated file
or a field Stesura does not know is refused as corrupt and kept as it is, and
the book stays closed until it is dealt with. Read and edit the book only when
no `.pending-save.toml` is present.

### What recovery does with a divergence

Recovery compares each file the record names with the text it recorded. A file
that holds the old text is finished; one that already holds the new text is
left alone. Anything else counts as changed outside Stesura: other text, bytes
that are not UTF-8, a symlink (the file itself or the folder it sits in), a
folder, a named pipe or any other kind of file. Stesura never reads or writes
through such an entry.

When one file has changed, or changes while recovery is writing, recovery stops
writing. Every file stays exactly as it is on disk. The text Stesura meant to
write, from the first file that was not finished onward, goes to
`conflicts/<intent-uuid>/` under the same relative path, and
`conflicts/<intent-uuid>/record.toml` is written last; then the record is
cleared and the book opens with both versions available. A copy is never
replaced: identical bytes already there are reused, and Stesura never deletes
one.

One exception: when the change is to a file the record meant to remove, the file
stays and nothing is kept for that removal, because there are no new bytes to
keep. If `conflicts` is itself a symlink or an ordinary file, recovery
refuses, writes nothing and leaves `.pending-save.toml` in place, so the book
stays closed until `conflicts` is fixed. Leftover `.tmp*` files from an
interrupted write are ignored and never removed.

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
| Section marker | `[]{#s-<uuid>}` alone in its block, first in the chapter or directly after a `***` |
| Point a note refers to | `[]{#a-<uuid>}` |
| Placeholder | `[reminder]{#p-<uuid> .placeholder}` |
| Footnote | `^[text of the note]`, see below |

The reminder of a placeholder is plain text on one line, with no bold, italic or other
markup, and it may be empty (`[]{#p-<uuid> .placeholder}`). Characters that Markdown
reads as markup are escaped with a backslash, as in the prose of the chapter. The
reminder is not part of the chapter text: the placeholder counts as one position. A
placeholder with an uppercase UUID, with another attribute, or whose reminder holds
markup or spans several lines is kept byte for byte as text Stesura does not
understand.

A stanza is a group of consecutive lines, each `| ` followed by text. Each line holds
the same marks as a paragraph, and the lines of a stanza are separated by one line
feed, which counts as one position of the chapter text. A stanza is read only when
every line has text that is not empty and does not start with a space or a tab. A
bare `|`, a `| ` with nothing after it, a line that starts with two spaces or a tab
after the bar, and a block that mixes a bar line with another line are kept byte for
byte as text Stesura does not understand (Pandoc reads a bare `|` as an empty line
of a line block; Stesura does not write one). In the editor, a line feed typed inside
a line splits it into two lines of the same stanza, and removing the line feed joins
them. An edit that would leave an empty line or a line that starts with a space or
a tab is refused.

Each element has exactly one spelling. For example, `_text_` is valid Markdown
for italic, but Stesura does not write it. `_text_` and `__text__` are read as
text Stesura does not understand and are kept byte for byte.

Bold and italic nest in either order, as Pandoc reads them: `**a *b***`,
`*a **b***`, `***a* b**` and `***a** b*`. `***text***` is one thing, bold around
italic. Four or more stars in a row, a star next to a space (`* a*`) and an
unclosed `**` are not marks, so they are kept as they are. An edit that would
put two bold runs, or two italic runs, side by side, or italic around nothing but
bold, is refused rather than rewritten.

### Footnotes, alignment and LitRPG boxes

These three have their final spelling. Stesura writes and lays out footnotes and boxes;
alignment comes with a later feature of Milestone 14.

| Element | Written as |
|---|---|
| Footnote | `^[text of the note]`, inside the sentence, where its number goes |
| Alignment of a paragraph | `[text]{.left}`, `{.center}`, `{.right}` or `{.justify}` around the whole paragraph |
| LitRPG box | A code block that opens with three backticks, a space and `litrpg`, and closes with three backticks |

- **Footnote.** The text is one paragraph with the marks of the prose; `[` and `]` in it
  are escaped. The number is never stored: it goes from 1 through the whole book, in the
  order of the marks. A footnote counts as one position of the chapter text, and may be
  empty (`^[]`). One whose text holds anything but prose with those marks, such as a link
  or another footnote, is kept byte for byte as text Stesura does not understand. Pandoc
  reads no footnote when `(`, `[` or `{` follows the closing bracket: Stesura escapes a
  `(` or `{` that is typed there, and refuses an edit that would put a placeholder or
  underlined text directly after it.
- **Alignment.** A paragraph has one of these or `.flush`, never two. The alignment of
  the whole book is `alignment` under `[book]` in `book.toml`, with one of the same four
  words; when it is missing the prose is justified.
- **LitRPG box.** The text between the backticks is literal: spaces, columns and blank
  lines stay, and nothing is escaped. If a line of the box starts with three or more
  backticks, the fence is one backtick longer than that line. Each line of the box is a
  line of the chapter text. A box spelled in another way, such as with tildes, more
  attributes or a longer fence than it needs, is kept as text Stesura does not
  understand.

Until its feature comes Stesura keeps the marks of an aligned paragraph byte for byte, and
its text can be edited. Every other fenced code block
(three or more backticks or tildes, closed by a line of at least as many), is one piece
that Stesura shows read-only: its blank lines do not divide it, and nothing in it is read
as prose, a break or a marker. A fence that is never closed is text, as in Pandoc. An edit
that would let a fence left open in one place be closed in another, such as joining two
chapters, is refused.

### Sections

A section is the text between two `***` breaks. Sections have no title. The
marker names the section that starts there, so the first section of a chapter has
a marker but no `***` before it. A chapter without breaks usually has no marker.

The marker is a block of its own, separated by blank lines like any other block. It
is read as a marker only in two places: as the first block of the chapter, or as
the block right after a `***`. A second marker in the same section, a marker between
two paragraphs, a marker with an uppercase or malformed UUID and the older
spelling `*** {#s-<uuid>}` are text Stesura does not understand and are kept byte
for byte. A marker takes no place in the text: only the `***` counts, as one
position.

A section may be empty. A chapter that is only a marker, a chapter that ends in a
`***` (with or without the marker after it) and two `***` in a row are all kept
exactly as written.

A plain `***` that you type in another editor is a normal break. Opening a chapter
never adds a marker to it. Stesura adds the missing markers the next time it edits
that chapter.

### Literal characters

A character that would be read as formatting is written with a backslash before
it: `\*`, `\_`, `\[`, `\]`, `\<`, `\\` and the backtick always. Others are
escaped only where Pandoc 3.15 would read them as markup:

- `~`, `^` and `$` when a character other than a space follows (subscript
  `~x~`, superscript `^x^`, inline note `^[x]`, math `$x$`), and `~` or `+` next
  to the same character;
- `(` and `{` directly after the `]` of a footnote;
- `@` before a letter, a digit, `_` or `{`, unless a letter or digit comes before
  it (a citation `@name`; `a@b.c` stays as it is);
- `&` before a letter or `#`;
- `#`, `>`, `-`, `+`, `=`, `|`, `:` and `%` as the first character of a paragraph (a
  heading, a quote, a list, a line block, a title block, a rule such as `---`,
  `___` or `***`, and the `+++` fence of an item file);
- the `.` or `)` that ends a list marker at the start of a paragraph (`1.`, `a)`,
  `(i)`, `(@)`), when a space or the end of the paragraph follows;
- a space at either end of a paragraph, written `&#32;`, and every tab, written `&#9;`.

Typographic characters (`«»`, `“”`, `’`, `—`) and the plain quote, apostrophe,
`--` and `...` are written as themselves: Pandoc's smart typography changes
their glyphs, not their meaning. The table is `RULES` in
`crates/stesura-core/src/markdown/escape.rs`; the oracle test holds one sample
for every character of every row.

### Anything else

Markdown that Stesura does not support, such as headings, lists, tables, links,
images, or a paragraph wrapped over several lines, is kept byte for byte and shown
read-only. It is never rewritten or removed. A span with attributes Stesura does
not know, `[text]{.something}`, keeps them byte for byte, and its text stays
editable; bold, italic, underline, strike-through, anchors and placeholders may
sit inside it.

The attributes of such a span are a list of at most 256 bytes. The tokens are
separated by one space. A token is `.class`, `#id` or `key=value`, where the value
is bare or in double quotes (no double quote, backslash, brace or line feed
inside). Anything else is kept as text Stesura does not understand: a list with
a token starting `#s-`, `#a-` or `#p-`, with `.placeholder`, or with `.underline`
or `.flush` next to other tokens, and a span inside another span, at any depth.
Pandoc reads these as spans, but Stesura does not edit them.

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
| `sections/` | Data about the section, such as tags | The sketch of the section (its card note), **not** its prose |
| `notes/` | What the note refers to (book, chapter, section or point) and its order | The note |
| `darlings/` | Where the passage came from: chapter, section and nearby words | The cut passage |
| `loose/` | `kind` (`"section"` or `"chapter"`), `order`, and the title and the page of a chapter | The parked prose, empty for an idea |

- The identifier links a section to its file: `#s-0b9f…` in the chapter is
  `sections/0b9f….md`. The file exists only if there is something to store.
- A loose card has the identifier that the section or the chapter had in the
  manuscript, so its sketch and its notes stay valid: the sketch of a section is the
  file of the same name in `sections/`, that of a chapter a note with
  `role = "outline"` and the chapter as its target. An identifier is in the
  manuscript or in `loose/`, never in both.
- A loose chapter can have two more keys, `title` and `page`: the kind of page it was,
  one of the names listed under the manifest below, left out for a plain chapter. A
  loose section has neither. Loose cards are listed by `order`, and those with the
  same `order` by identifier. They do not count as words and are not exported.
- A Darling leaves no mark in the chapter it came from.
- A section file has `schema_version` and, when the author closed the sketch shown
  beside the text of the section, `dismissed = true`; its identifier is the file
  name and is never repeated inside (a header with an `id` key is damaged). Its
  body may be empty: the file then only says that a chapter without breaks and
  without words is a section the author added. The `tags` key above is an example of data a later feature may add.
- A note header has `order` (an integer) and `target`, an inline table:
  `{ kind = "book" }`, or `{ kind = "chapter" | "section" | "anchor", id = "<uuid>" }`.
  Notes are listed by `order`, and notes with the same `order` by identifier.
  A target that points at something that no longer exists is kept.
  The optional `role = "outline"` marks the sketch of a chapter, shown under it in
  the BOOK pane; without it the note belongs to the notes page of its target.
- A Darling header has `order` and, when known, an `[origin]` table with
  `chapter`, `section` and the words just `before` and `after` the passage. The
  optional `title` of the origin is the title the chapter had at the time.
  Two more keys are optional: `kind = "chapter"` when the text is that of a deleted
  chapter, and `cut`, the day of the cut as a TOML date (`cut = 2026-12-22`).
- Every identifier in a header is lowercase and hyphenated, like a file name.
  Keys that Stesura does not know are kept when it rewrites the file, and are
  counted in the load report (the count only, never the key).
- A file that cannot be read as an item (not a regular file, not UTF-8, no
  header, a header that is not valid or describes another kind of file, or a
  `schema_version` other than 2) is reported and left exactly as it is: Stesura
  never rewrites or deletes it, and the book still opens. Names that are not a
  lowercase `<uuid>.md` (an uppercase UUID, a title, `index.toml`, an editor's
  temporary file) are not items and are ignored.
- A folder that does not exist is the same as an empty one: nothing is deleted
  because it is missing. A folder that is a link or a file is reported, not read,
  and Stesura does not write into it.
- There is no index of notes, Darlings, loose cards or sections: each is one file, and nothing
  lists them. Stesura creates, rewrites and removes these files as steps of a
  saved change, the same way as chapters (a change that is interrupted is
  finished or kept apart the next time the book is opened). The first file written
  into a missing folder creates the folder. A change that would write to a file
  that cannot be read as an item, or into a folder that is a link or a file, is
  refused and nothing is written. A leftover `index.toml` is not read, rewritten
  or deleted.

## Screenplays

A book with `format = "screenplay"` under `[book]` has one `[[chapters]]` entry, of kind
`screenplay`, whose file is [Fountain](https://fountain.io/syntax/): plain text that most
screenwriting applications open.

```text
Title: Night Ferry
Credit: Written by
Author: Elisa Marini

EXT. PORT - NIGHT

The last ferry leaves without its lights.

ELIO
(low)
Not tonight.

THE FERRY'S NAME, HALF PAINTED OVER [[element: shot]]
```

- **The shape of a line says what it is**, as Fountain has it: a scene heading, action, a
  character in capitals over the dialogue, a parenthetical, a transition. Where the shape
  would say something else, Stesura puts Fountain's own sign in front: `.` for a heading,
  `!` for action, `@` for a character, `>` for a transition. `>` and `<` around a line
  centre it, and `===` breaks the page.
- **What Fountain has no line for is a note at the end of the line**, which other
  applications hide: `[[element: shot]]`, `[[element: dialogue]]` for words without a name
  over them, and `[[element: parenthetical]]`.
- **A placeholder is a note too**: `[[the name of the ferry]]`.
- **The rest of Fountain stays as it is.** A synopsis, a section or a remark between `/*`
  and `*/` is kept byte for byte and shown read-only.
- `(CONT'D)` after a name that speaks again and the page numbers are never in the file:
  they follow from the text.

`script.toml` beside `book.toml` has `schema_version = 1` and one `[[scenes]]` or
`[[placeholders]]` entry for each identifier, with the `id` and the `text` of the heading
or of the reminder. The notes of a scene are found through it. The text file can be changed
by another application: each identifier then goes back to the scene with the same heading,
and a scene whose heading is new gets a new one. Without the file the text is whole, and
only the ties between scenes and their notes are lost.

In a snapshot the text file is `<uuid>.fountain`, and the identifiers are notes in it that
begin with a hash, such as `[[#b911a084-3d29-4a52-bb6d-05d977ce20c9]]`. A passage of a
screenplay among the Darlings, and a scene out of the manuscript, is a code block that
opens with three backticks, a space and `fountain`.

Books of prose are written as before. A version of Stesura without screenplays does not
know the format, says so and leaves such a book as it is.

## `book.toml`

It holds the book's title and settings, then one `[[chapters]]` entry per chapter
**in reading order**, each with its identifier, kind, file and, when it has one, title. This is
the only place that records chapter titles and order.

`kind` says what the page is (DOC-04) and is never left out.

| `kind` | Page |
|---|---|
| `chapter` | A numbered chapter |
| `unnumbered-chapter` | A chapter outside the numbering |
| `part` | The page that opens a Part; the chapters after it, up to the next Part, are in it |
| `prologue`, `epilogue` | Told like a chapter, not numbered |
| `copyright`, `dedication`, `epigraph`, `contents` | Front of the book |
| `acknowledgments`, `about-the-author` | Back of the book |
| `screenplay` | The whole text of a screenplay, which has no other page |

Every kind has its own Markdown file, and changing the kind never changes the text.
The file of the `contents` page is empty, because its list is made from the titles, and
a book has at most one. Numbers are never stored: they follow from the order and the
kinds. `restart_numbering_by_part = true` under `[book]` numbers the chapters from 1 in
each Part. A kind Stesura does not know is refused and the book is left as it is.

Every TOML document in a book has `schema_version = 2`. Stesura refuses to write
to a document with another version. It keeps keys it does not know.

Under `[book]`, `author` is the name on the cover, and `cover_seed` is the number the
generated cover is drawn from. Both may be missing: a book without an author is
anonymous, and one without a seed has the cover of its identifier.

## Snapshots

A snapshot is the manuscript as it was at a moment: `book.toml` and the text of
every chapter. Notes, Darlings and sketches are not part of it, and restoring one
does not touch them.

```text
books/<book-uuid>/history/20261226T180433Z-1b2c3d4e/
  book.toml            the title, the chapters and their order, as they were
  <chapter-uuid>.md    a chapter whose text no other snapshot has; .fountain in a screenplay
  snapshot.toml        when, why, and the hash of every chapter; written last
```

- **The folder name** is the time in UTC and a random code, so two computers that
  share the library never write the same folder.
- **A text is stored once.** `snapshot.toml` lists the SHA-256 of every chapter. A
  chapter that is not in the folder is in another snapshot with the same hash for
  that chapter. Before Stesura removes a snapshot, it copies the texts that only
  that one holds into one that needs them.
- **A folder without `snapshot.toml` is not a snapshot.** It is one that was
  interrupted, or that a sync tool has not finished copying.
- Stesura never changes the texts or the record of a snapshot. The ones you take
  stay until you delete them; the one of each day and the one before each restore
  stay for 30 days.

## Goals and words of the day

The feature Goals and Sprints keeps two kinds of file in `progress/`. The text of the
book does not need them: a book without the folder is whole.

- `goal.toml` has `schema_version = 2` and `words`, the goal of the book.
- `<device>.toml` has `schema_version = 2` and a table `[days]`, with a line such as
  `2026-12-26 = 742` for each day of writing. A day begins at 4 in the morning. A day
  on which more words were taken away than written has a negative number.

Each computer writes only its own file, named with eight characters that Stesura chose
for it. The words of a day are the sum of the files, so two computers that share the
library with a tool such as Syncthing never write the same one. A copy that such a tool
makes of a file in conflict has another name and is not counted.

The file `6e656f00.toml` belongs to no computer: it has the days that Import From NEO
brought. Two computers that import the same book into a shared library write the same
file, so no word is counted twice.

These files were added after the format was frozen. They change nothing in the other
files, and an earlier version of Stesura leaves them alone, so no book is converted.

## Covers

A book without `assets/` has the cover that Stesura draws from its title. Pictures of
the author and covers painted from the text are in `assets/`, as they came: Stesura
never changes them. `cover.toml` says which is shown:

```toml
schema_version = 2
shown = "painted"
picture = "0b9f3a4e-6c1d-4a52-9d7e-3f8a1c2b4d5e.jpg"
painted = "5a1c7e90-2f4b-4c3d-8e6a-9b0d1f2a3c4e.png"
```

- `shown` is `generated`, `picture` or `painted`. Without it, or when its picture is
  not named, the generated cover is shown.
- `picture` is the picture of the author and `painted` the painted cover. A key that is
  absent means that the book has none.
- A picture that `cover.toml` does not name can stay behind after an interruption. It
  does no harm and is not shown.

The key of the author for OpenAI is never in the library.

These files were added after the format was frozen. They change nothing in the other
files, and an earlier version of Stesura leaves them alone and shows the generated
cover, so no book is converted.
## What a book needs to be published

`publishing.toml` in the folder of a book is there once you change something in the pages
"Manuscript Format" or "Paperback for KDP" of the export. It has `schema_version = 2`;
each key is optional, and one that is missing means what Stesura proposes.

- `[manuscript]`: `author`, the name on the title page, and `header`, the name over the
  pages.
- `[paperback]`: `trim` (`5x8in`, `5.25x8in`, `5.5x8.5in` or `6x9in`), `paper` (`cream` or
  `white`), `isbn`, `ask_for_review` and `fiction_notice`.

The text of the book does not need it, and an earlier version of Stesura leaves it alone.

## Backups

Stesura makes one ZIP file a day of the whole library, in the folder `backups/`
next to `books/` or in a folder chosen in Preferences. It is named after the day and
the device: `stesura-backup-2026-12-26-1b2c3d4e.zip`. The last 14 of each device stay.
The archive holds the books and the settings of the library, without the snapshots.

To restore a backup, unpack it into an empty folder: the result is a library.

An archive whose name ends in `-incomplete` lacks the files that could not be read
that day. These are counted apart, so they never push out a complete one.

## Imported from NEO

Import From NEO copies a library of NEO and only reads it. A book gets the same
identifier every time, so a book that is already here is never imported twice.

What Stesura has no place for is kept as NEO wrote it and never changes:

```text
books/<book-uuid>/imported/neo/
  book.json             everything NEO knew of the book; its goal and days are in progress/ too
  chapters/<name>.html  a page that did not arrive whole, or that the book did not list
  snapshots/<name>/     the same for a page of a snapshot
  …                     cover pictures, and any list or notes page with something left over
<library>/imported/
  neo-<folder>/         a whole book that cannot be one here yet, such as a screenplay
  neo-library-<code>/   library.json: shelves, pen names and preferences
```

Backups hold these folders. You can delete them when you no longer need the originals:
Stesura does not read them.

## Reading a book without Stesura

- **Any text editor** opens every file. Read the chapters in the order given by
  `book.toml`.
- **Pandoc** converts chapters, for example
  `pandoc -f markdown manuscript/<chapter-uuid>.md -o chapter.docx`. It prints the
  text of placeholders and an empty paragraph for each section marker. Stesura's own
  exports will remove both.
- **A screenplay** opens in any application that reads Fountain.
- **Other Markdown apps** show the prose, italic, bold and breaks. Codes in curly
  brackets, and the `+++` headers of item files, appear as text.

Prefer to edit books in Stesura. If you do edit a file elsewhere, close the book
first and leave the identifiers in curly brackets as they are.
