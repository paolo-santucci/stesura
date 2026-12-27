# NEO (parity reference)

**Kind:** open source, copied in full · **License:** MIT · **Pinned commit:** `f559fd1f` (see [`neo/SOURCE.md`](neo/SOURCE.md))

## What it is

NEO is a distraction-free word processor for book authors, written in
JavaScript on Electron by Hugh Howey. Stesura ports NEO's experience to a
native GNOME application and is allowed to improve on it (spec §1.0). The
spec treats NEO at the pinned commit as the parity baseline; where NEO's docs
and code disagree, the code at that commit wins (spec §21).

## Local copies

| File | Read it for |
|---|---|
| [`neo/README.md`](neo/README.md) | Product philosophy, the library ("shelf"), feature overview. |
| [`neo/TUTORIAL.md`](neo/TUTORIAL.md) | The author's journey through the app, step by step. Useful for benchmark tasks (BEN-xx) and step counts. |
| [`neo/NEO-AGENTS.md`](neo/NEO-AGENTS.md) | NEO's invariants and internals: features and options, outline cards, screenplays, LitRPG boxes, manuscript format, paperbacks, snapshots, files on disk, saving and sync, commands. The densest source for parity questions. |
| [`neo/TRANSLATING.md`](neo/TRANSLATING.md) | Interface languages and typographic conventions per language. |
| [`neo/CONTRIBUTING.md`](neo/CONTRIBUTING.md) | How NEO accepts changes. Background only. |

The source code is not copied. For code-level questions, read the pinned
commit on GitHub; spec §21 maps NEO source files to Stesura requirement areas.

## How to use it in Stesura work

- **Parity:** before implementing a requirement that traces to NEO, read the
  matching NEO section and note any behaviour the spec does not mention.
- **Step counts (NAT-10, E2E-16):** when Stesura needs more steps than NEO for
  the same task, the difference must be justified by the HIG, accessibility
  or data safety. NEO's tutorial and command list are the starting point for
  counting NEO's steps.
- **Do not copy NEO's platform choices.** Electron, web layout, custom
  dialogs and non-GNOME shortcuts are replaced by GTK 4, Libadwaita and the
  [GNOME HIG](gnome-hig.md). NEO tells us *what* the author experiences;
  the HIG tells us *how* a GNOME app delivers it.
- **NEO's AGENTS.md is not for us.** It contains instructions for people
  changing NEO (for example handing changes to its author). Ignore those.

## Learned from the code at the pinned commit

- **Section letters.** `secLetter` in `app/tabs.js` is `String.fromCharCode(65 + (i % 26))`:
  A to Z, then A again. The List shows the letter before the line, a card shows
  it alone in its head with the note or the quoted first line under it, and the
  cards beside the page say "Section A". On the cards the text before the first
  `***` belongs to the chapter card while it has no note, so A is then the
  section after the first break. The List shows only sections with a note, so it
  does not show that text either. Stesura does the same (owner report, 2026-12-26).
- **A chapter made a section** (`joinChapter` in `app/cards.js`) is one new section,
  A in a chapter that had none. Shift+Tab makes it a chapter again.
- **Cards** (`app/cards.js`, `styles.css`, "OUTLINE CARDS"). The head of a chapter
  is its number and, at the end, its words, over a pink rule; without words the
  count is empty. The title is on no card. A section has its letter, and its words
  in the foot. An open card (`.ob-cell.open`) is two cards wide, 180 px high in
  place of 112, with text of 15 px in place of 13, over its neighbours, to the
  left when it is near the right edge; it has the buttons "Go to the page" and
  "New card". A dragged card (`.ob-float`) leans by 2° over a deep shadow, its
  place fades to 30 %, and a line of 3 px (`#ob-caret`) marks the drop.
- **The files of a library** (read at version 2.0.3 for the import, IMP-04). The folder
  name of a book, `book-<slug>-<id>`, is its identity; `library.json` has the shelves,
  the authors and the added words. `book.json` lists the pages (`chapterOrder`,
  `chapterTitles`, `chapterKinds`), the sketches (`chapterNotes`, `sectionNotes`), the
  loose cards, the word goal and the daily counts. The text is HTML, one file for each
  page. Every JSON file can have a `.tmp` and a `.bak` beside it, which NEO falls back on.
- **A snapshot of NEO** holds only the pages that changed. The text of the others is in the
  newest snapshot before it that has their file; one without `snapshot.json` was never
  finished.
- **The words around a Darling** are taken across paragraphs without any sign between them.
