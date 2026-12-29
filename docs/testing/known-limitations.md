# Known limitations of the test build

What the build with the whole of Milestone 13 does not do, or does with a limit. It is development, not release. The milestones are those of [the plan](../plans/lp-20261217-stesura-1-0-plan.md). What only the owner can check is in [owner-check-2.md](owner-check-2.md).

## Before you start

- **This build was not checked on real GNOME.** The owner ran owner check 1 on 2026-12-24 on the continuous editor of Milestone 6, Orca included, and reported no problem. Everything built since then (notes, Darlings, Structure, spelling, page views, preview, export, and all of Milestone 13) has no recorded check on real GNOME, with Orca, IBus, a touch screen, fractional scaling or the document portal. Owner check 2 is open.
- **ARM computers have no Preview and no PDF, and so no Paperback for KDP and no Email Draft to Myself.** The Typst program in the bundle is for x86_64 only. On aarch64 Preview is absent from the menu and PDF from the formats of Export…; the other formats are there. The Flatpak was built and run only on x86_64.
- **The data format is frozen** since Milestone 13: a later change converts the books after a backup. Use synthetic books until owner check 2 is done.
- **The optional modules Corkboard, Page Views, Focus Mode, Goals and Sprints, Footnotes, More Exports and Painted Covers are off** until you turn them on in Preferences, page Features. New keys: Shift+Ctrl+N adds a footnote and Shift+Ctrl+O opens the goals, with their modules on; New Chapter moved to Shift+Ctrl+T in every case.
- **Seven pieces of the next milestones are in this build** and are not in owner check 2: Focus Mode, Goals and Sprints, Footnotes, and the loose cards and pasted outlines of the Corkboard (M14), and Import From NEO… in the New menu of the library (M15), with the goals and the daily words, tried on invented libraries only; Import Manuscript… in the same menu; and More Exports, with Import Chapters… in the main menu of a book. No document saved by Word itself was tried. The import from NEO does not write in the NEO library. A book already imported is not changed by a second import.
- **The crash of the earlier builds is corrected.** They could crash while closing, after the books were written, because GTK was still drawing. If Stesura closes by itself all the same, note the time and what you were doing, and look at the last words of the chapter when you open the book again.

## Limits of what is there

| Area | Limit |
|---|---|
| Writing | Three Enters in the middle of a paragraph make empty paragraphs. Split Chapter is the command for that. |
| Writing | Dragging text inside the page drops the placeholders in it. Cut and paste keeps them, and Undo brings them back. |
| Writing | A line that mixes left-to-right and right-to-left text shows the selection as one block. |
| Page | No drop cap in the continuous page (the page views, the preview and the PDF have it), no hyphenation there, no setting for justified text. A page font other than the six is not offered. |
| Page | Each correction made while typing is an Undo step of its own, so the 50 steps of the history are used faster. A selection over the drop cap is painted on its first line only. |
| About | No link for donations: its address is not decided. |
| Page views | No drag and drop of text, no paste with the middle button, no selection handles for touch. Arrows, Home and End assume text from left to right. |
| Structure | A section has no title in the format: its card and its line show a letter, with its sketch or its first words. |
| Spelling | Italian and English only, one language for each book. Words with digits, notes and Darlings are not checked. The personal words have no list: a word is taken away from the context menu where it stands. |
| Footnotes | They are not in the word counts, and Find does not search them. In the page views they are listed at the end of the chapter; the preview and the PDF have them at the foot of the page. Text deleted together with a number takes the footnote along: Undo brings it back, not the Darlings. A placeholder or underlined text cannot stand directly after a footnote. |
| Preview | The pages are pictures: Orca hears the number of the page, not its text. |
| Preview and exported files | The words of a chapter heading ("Chapter One") follow the language of the interface, not that of the book. |
| Long books | On 200,000 words the first opening of Structure and each zoom step of the continuous page take longer than typing: see [m12-measurements.md](m12-measurements.md). |
| Snapshots | A snapshot holds the text, the titles and the order of the chapters, not the notes, the Darlings or the sketches. Snapshots are not in the backup. Restoring gives back a chapter or the book, not a single section. |
| Snapshots | The words marked as lost are compared one chapter at a time. In a chapter of more than about 2,000 changed words the marks are less exact: a word used elsewhere in the chapter may not be marked. |
| Backups | They are made while Stesura is open. There is no command to restore one: unpack the ZIP into an empty folder ([file format](../FILE-FORMAT.md)). |
| Reference tasks | BEN-09 stays within its three steps for the first two suggestions. The third takes four. |
| Find and Replace | Notes and Darlings are not searched. Text inside content this version does not edit is found but not replaced; the toast says how many. Below 600 sp the header has no search button, so without a keyboard the bar cannot be opened there. |
| Goals and Sprints | "Today" counts the words of the open book on every computer, not those of the other books. The chart and the goals are of the last 30 days and of one book. A sprint ends when its book closes, and no list of past sprints is kept. |
| Library | The trash of the system takes a deleted book only from `Stesura` in your documents. In a folder given through the file chooser the book stays on the shelf, and a message says why. |
| Painted Covers | Tried with a service that imitates OpenAI only: never with a real key, a real picture or a real bill. The models asked first are in `crates/stesura-core/src/cover_painting.rs`. A painted cover stays on the shelf: the EPUB and the paperback have your picture or the generated cover. A screenplay has its typed cover only, and a bound shelf the generated one. The Flatpak has the permission to use the network from now on, and uses it only after Paint is pressed. |
| Pen Names and Bound Shelves | A copy of a book has its text, notes, cards and Darlings, not its snapshots or the words of each day. A bound shelf cannot be exported while one of its books waits for recovery or is damaged: the message says which. The export of a volume reads the books from disk each time, so a long shelf takes a moment before the file starts. Export… from the shelf has the formats only: Manuscript Format and Paperback for KDP take their text from the open book, and are not offered for a bound shelf. |
| Slow disks | The start, the watch for changes from outside, the word counts, the backups and the saves do not hold the window. Opening a book, and the shelf after one of its commands, read on the main thread: a network disk that stops answering at that moment holds the window until it answers. |
| Page kinds | In the page views the Contents stop at the end of the page. The order of the pages is proposed, not enforced. |
| Export | The files were checked with EPUBCheck, Pandoc, LibreOffice and Chromium. Microsoft Word, Apple Books, Kindle and Thorium were not tried. |
| Screenplay | The type on the page has the true measures of the trade, ten characters and six lines to the inch, so it is smaller than in the mockups. No key changes the view: Ctrl+1 to Ctrl+7 choose the element, and the buttons at the top choose the view. |
| Screenplay | The title of the book and the title on the title page are two texts: changing one leaves the other. |
| Screenplay | Files of Final Draft were written and read back by Stesura only; Final Draft itself was not tried. Dual dialogue, revision marks, scene numbers and locked pages are not made by Stesura. |
| Screenplay | A screenplay of a NEO library is kept in the folder `imported` and does not become a book: export it from NEO as Fountain and import that file. |
| Paperback for KDP | The sizes and the margins are those that Amazon publishes, read in December 2026 through a web search and not on its pages. No file was uploaded to KDP and no book was printed. A book of fewer than 24 pages is refused, as KDP does. |
| Paperback and Manuscript Format | The words that Stesura adds, such as "by", END and the fiction notice, are in the language of the interface, not in that of the book. |
| Email Draft to Myself | The message was opened through a portal made for the test, not in a real mail application. Where the desktop cannot attach a file, the author saves the PDF and attaches it. The fingerprint shows that a text is the same; it is no legal proof of a date. |
| Interface | Its language is that of the system; the choice comes with M15. |
| Save | An external program that writes a file in the instant between the check and the replacement of the file is not seen. |

## Not built yet

Against the mockups, from the gap map of the plan:

| Mockup | Missing | Gap | Milestone |
|---|---|---|---|
| 21 | The other optional features | G-21 | M14 to M15 |

The keyboard shortcuts window exists and opens with Ctrl+?.

## Requirements

Built, with automated checks: FR-01 to FR-32 and FR-36 to FR-38, within the limits above. FR-28 is built but its result with Orca and a real input method is unknown. Not built, or in part: FR-33 to FR-35, which are Milestones 14 to 16 and stay binding.

## The project

- **Branch protection (R-18).** `main` requires the check `checks`, but the rule does not bind the administrators, and the Flatpak workflow is not required. A merge by the owner can pass both. To be settled before the release (M16).
- **Rare failures of the application smoke.** A stray line at the start of a text, seen in 2 of 45 runs on one machine and in none of 48 on another. The cause is not known. See Milestone 12 in [DEVELOPMENT.md](../../DEVELOPMENT.md).
- **Complexity.** No tool measures the cyclomatic complexity limit of `AGENTS.md`.
