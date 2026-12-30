# Stesura mockups

The owner-approved visual reference for the interface, rendered on 2026-12-24 from the tokens of `docs/canon/ui-design-bible.md`. Every interface milestone is checked against these files; the rule is in `docs/specs/lp-20261217-stesura-1-0-spec.md` §5.4 and the schedule is the gap map in `docs/plans/lp-20261217-stesura-1-0-plan.md` §6.

## How to read them

- They are HTML renders, not GTK. They fix **composition**: which regions exist, their order, which controls and of which kind, labels and their capitalisation, menu items with their grouping and order, pane sections, and the states shown (selected, dimmed, empty, error, narrow).
- They do not fix pixels. Font rasterisation, shadows, exact sizes and the sample text are illustrative. Token values come from the design bible, and behaviour comes from `docs/SPECIFICATION.md`. Order of precedence: specification, then design bible, then mockups.
- A mockup may show elements that a later milestone delivers. Until then the element is absent from the build, never disabled or faked.
- The mockups change only with the owner's approval. A lasting difference between the build and a mockup is either fixed, or logged as a `CANON GAP` with a decision, or the mockup is replaced.
- All windows are 1440 × 900, except 27, 28 and 47, which are 400 × 860, and 29, which is a table of covers. 18, 19 and 29 were rendered on 2026-12-26 with abstract covers and approved by the owner that day. 36 to 39 and 46 to 84 were rendered on 2026-12-27 and approved by the owner on 2026-12-28.

## Index

"Built" means the screen exists on main at `0c66aed` and only needs the check; a milestone means the screen, or the named part of it, is delivered there.

| File | Shows | Requirements | Milestone |
|------|-------|--------------|-----------|
| `01-manuscript-panes-open.png` | Project window with BOOK and MARGIN open | UX-14, UX-16, UX-17 | Built; view switcher 6A (visible from 7); BOOK chapter notes, MARGIN placeholders and Darlings 7; MARGIN cards 8; the "Chapter 3 notes page" link and the "New Placeholder" row are superseded and not built, and the heading "Cards" becomes "Sections" (owner decisions, 2026-12-26); "today" count 14; drop cap 13 |
| `02-manuscript-dimmed-while-typing.png` | Periphery dimmed while typing | UX-15 | Built; check in 6A |
| `03-manuscript-panes-closed.png` | Both panes closed, status on the desk | UX-16 | Built; check in 6A |
| `04-manuscript-night-sentence-focus.png` | Night page profile with sentence focus | UX-05, EDT-08 | Night profile 13; sentence focus 14 |
| `05-manuscript-light.png` | Light page profile. The sheet now also has a soft shadow (owner, 2026-12-30); the picture has only the line | UX-05 | 13 |
| `06-book-pane-add-menu.png` | Split button "New Chapter" with the menu of the other page kinds | DOC-04, UX-14 | 13 |
| `07-page-added-with-undo.png` | A page placed by the app, with the Undo toast | DOC-04, UX-08 | 13 |
| `08-book-pane-row-menu.png` | Chapter row menu | DOC-05, DOC-04, NOT-04, EXP-02 | Rename, Move Up, Move Down 6A; Move to Darlings 7; Page Kind… 13; Export Chapter… 15 |
| `09-go-to.png` | Go to popover | UX-17 | Built; check in 6A |
| `10-find-and-replace.png` | Find and Replace bar | FIND-01 | 13 |
| `11-placeholder-popover.png` | Placeholder note on the page | NOT-02 | 7 |
| `12-primary-menu.png` | Main menu | UX-14, KEY-06 | Sections 6A; each entry with its feature |
| `13-goals-popover.png` | Goals and sprint popover | GOA-01, GOA-02 | 14; superseded by 30, which has one button more (owner decision, 2026-12-27) |
| `14-notes.png` | Notes view | NOT-01 | 7 |
| `15-outline-cards.png` | Outline as cards, with loose cards | OUT-01, OUT-02, OUT-05, ROW-01 to ROW-05, OUT-07 | 8; loose cards 14-1 (delivered); the heads are those of NEO: a letter for a section, number and words for a chapter with the title under them (owner decisions, 2026-12-26) |
| `16-outline-list.png` | Outline as a list | OUT-01, OUT-03, OUT-04 | 8; a section has a letter in place of the bullet and title (owner decision, 2026-12-26); the title of a chapter is shown and not written here, and a chapter without one has its sketch alone (owner decision, 2026-12-30) |
| `17-darlings.png` | Darlings view | NOT-04, NOT-05 | 7 |
| `18-library.png` | Bookshelf | LIB-02, LIB-03, COV-01 | 13, with generated covers; imported and painted covers 14, New screenplay 14S |
| `19-library-dark.png` | Bookshelf, dark style | LIB-02, UX-05 | 13; covers as 18 |
| `20-onboarding-page-style.png` | Onboarding, page style step | LIB-01, EDT-04 | 13; the fonts shown are superseded: three of the six in bible 4.3 (owner decision, 2026-12-26) |
| `21-preferences-features.png` | Preferences, Features page | OPT-01, OPT-03 | Window and Features page 6A; full list 14, 14S and 15; a sprint ends by words or by time, not only by time (owner decision, 2026-12-26) |
| `22-preferences-page.png` | Preferences, Page | OPT-04, EDT-06, UX-05 | 13; Typewriter Scrolling comes with Focus Mode, 14 |
| `23-keyboard-shortcuts.png` | Keyboard shortcuts. New Chapter is now Shift+Ctrl+T (owner, 2026-12-27); the picture still has Shift+Ctrl+N | KEY-06, OPT-05 | Built; check in 6A |
| `24-toast-undo.png` | Toast with Undo | UX-08 | Built; check in 6A |
| `25-banner-save-error.png` | Save error banner | UX-08 | Built; check in 6A |
| `26-alert-irreversible.png` | Confirmation of an irreversible action | UX-08 | Built; check in 6A. The example is superseded: deleting a book has Undo and then the system trash, with no alert (owner decision, 2026-12-26) |
| `27-narrow.png` | Narrow window | UX-14 | Built; check in 6A |
| `28-narrow-book-pane.png` | Narrow window with BOOK as an overlay | UX-14 | Built; check in 6A |
| `29-generated-covers.png` | The styles and type layouts of the generated covers; not a screen | COV-01 | 13 |
| `30-goals-progress-button.png` | Goals popover, with the button "Goals and Progress" | GOA-01, GOA-02 | 14 |
| `31-sprint-start.png` | Goals popover, page that starts a sprint | GOA-02, BEN-16 | 14 |
| `32-sprint-running.png` | Goals popover and corner status in a sprint | GOA-02 | 14 |
| `33-goals-and-progress.png` | Dialog with the goals and the last 30 days | GOA-01 | 14 |
| `34-sprint-finished.png` | Toast at the end of a sprint | GOA-02, UX-08 | 14 |
| `35-footnotes.png` | A footnote in its popover and the footnotes under the last line of the chapter | NOT-03 | 14 |
| `40-corkboard-selection.png` | Corkboard, the rectangle that selects cards | OUT-06 | 14 |
| `41-corkboard-selection-menu.png` | Corkboard, menu of the selected cards | OUT-06, OUT-07, OUT-09 | 14 |
| `42-corkboard-drag-several.png` | Corkboard, three cards dragged together, with their number | OUT-06, ROW-05 | 14 |
| `43-corkboard-moved-to-loose.png` | Loose Cards after three sections were moved there, with the Undo toast | OUT-07, UX-08 | 14 |
| `44-loose-card-menu.png` | Menu of a loose card | OUT-07, OUT-09 | 14 |
| `45-corkboard-pasted-list.png` | Corkboard after a list was pasted, with an empty Loose Cards pane | OUT-09, UX-08 | 14 |
| `36-litrpg-box.png` | A LitRPG box between two paragraphs | EDT-10 | 14-2 |
| `37-litrpg-format-menu.png` | Format menu with "LitRPG Box" after Poetry, checked | EDT-10 | 14-2 |
| `38-vim-normal.png` | Vim keys, Normal: block caret and the mode before the chapter in the corner | EDT-09, NAT-02 | 14-2 |
| `39-vim-visual-lines.png` | Vim keys, Visual with whole lines | EDT-09, NAT-02 | 14-2 |
| `46-vim-shortcuts.png` | Vim keys in the shortcuts window. Only the groups Modes and Moving are drawn; the other keys of EDT-09 go in further groups of the same form | EDT-09, KEY-06 | 14-2 |
| `47-vim-narrow.png` | Vim keys in a narrow window: the mode leads the subtitle of the header | EDT-09 | 14-2 |
| `48-import-menu.png` | New menu of the library with "Import Manuscript…" | IMP-01 | 15-B |
| `49-import-manuscript.png` | Preview before an import: title, author, what needs a look, pages found | IMP-01 | 15-B |
| `50-import-no-chapters.png` | The same preview for a file with no chapters to recognise | IMP-01 | 15-B |
| `51-import-refused.png` | Alert for a file that cannot be read | IMP-01 | 15-B |
| `52-import-chapters-menu.png` | Main menu with "Import Chapters…" after "Export…" (More Exports on) | IMP-02 | 15-B |
| `53-import-chapters.png` | Preview for an open book, with the place of the new chapters | IMP-02 | 15-B |
| `54-chapters-imported.png` | The chapters in their place, with the Undo toast | IMP-02, UX-08 | 15-B |
| `55-export-book.png` | Export dialog: PDF, EPUB, Word Document. The PDF row is absent where Typst is missing | EXP-01 | 15-C |
| `56-export-chapter.png` | Export of one chapter, with the group More Formats of the module More Exports. "Export Chapter…" itself is in the core | EXP-01, EXP-02 | 15-C |
| `57-align-menu.png` | Format menu with the alignment of the paragraph and of all prose | EDT-05 | 14-2 |
| `58-prose-aligned.png` | All prose aligned left, with the Undo toast | EDT-05, UX-08 | 14-2 |
| `59-other-font.png` | Body Font with "Other Font…" and a font of this computer | EDT-04 | 14-2 |
| `60-look-up-menu.png` | Context menu of a word with Look Up and "Read Aloud From Here" | LNG-07 | 14-2 |
| `61-read-aloud.png` | Reading aloud: the sentence of now, and Stop | LNG-07 | 14-2 |
| `62-preferences-general.png` | Preferences, General, with Reading Aloud, Look Up and the OpenAI key. It leaves out the groups Books and Backups, which stay | LNG-01, LNG-07, COV-04 | 14-2 and 14-3; Language 15-E |
| `63-preferences-language.png` | The choice of the language of the interface | LNG-01, OPT-02 | 15-E |
| `64-pen-names.png` | Pen names from the title of the library | LIB-05 | 14-3 |
| `65-book-menu.png` | Menu of a book with Duplicate, Cover, "Move to Pen Name" and Export… | LIB-04, LIB-05 | 14-3; Export… 15-C |
| `66-bind-shelf.png` | Menu of a shelf with "Bind Into One Book" | BND-01 | 14-3 |
| `67-bound-shelf.png` | A bound shelf: the volume before its books | BND-01 | 14-3 |
| `68-bound-book.png` | The pages and the chapters of the volume, and Unbind | BND-01 to BND-04 | 14-3 |
| `69-cover-menu.png` | Cover menu of a book: new, picture, painting | COV-02, COV-03 | 14-3 |
| `70-paint-cover.png` | The key and the consent before the first painted cover | COV-03, COV-04, PKG-05 | 14-3 |
| `71-painting.png` | A cover being painted while the library stays usable | COV-03 | 14-3 |
| `72-cover-painted.png` | The painted cover, with the Undo toast | COV-03 | 14-3 |
| `73-export-more.png` | Export dialog with the group "Agents and Printers" | EXP-03, EXP-05 | 15-D |
| `74-manuscript-format.png` | Manuscript Format | EXP-03, EXP-04 | 15-D |
| `75-paperback.png` | Paperback for KDP. It promises no acceptance by Amazon | EXP-05, EXP-06 | 15-D |
| `76-email-draft.png` | Email Draft to Myself | EXP-07 | 15-D |
| `77-screenplay.png` | Screenplay page, with a suggested name in grey and an automatic (CONT'D) | SCR-01 to SCR-03, GOA-04 | 14S |
| `78-screenplay-elements.png` | The seven elements with their keys | SCR-02 | 14S |
| `79-screenplay-cards.png` | Structure of a screenplay: one card for each scene | SCR-05, ROW-06 | 14S |
| `80-screenplay-title-page.png` | Title page of a screenplay | SCR-01 | 14S |
| `81-export-screenplay.png` | Export of a screenplay: PDF, Fountain, Final Draft | SCR-06 | 14S |
| `82-cover-switch.png` | Cover menu when a book has a painted cover too | COV-03 | 14-3 |
| `83-library-screenplay.png` | New Screenplay in the library, and a typed cover | SCR-01 | 14S |
| `84-read-aloud-no-voice.png` | Toast when no voice speaks the language of the book | LNG-07 | 14-2 |

## Not drawn yet

Three things have no picture; their place is assumed (2026-12-28) and can change: "Email Draft to Myself" sits in the main menu after "Export…", the import of Fountain and Final Draft files uses "Import Manuscript…" (48), and the text of an error uses the alert of 51.

No mockup exists for spelling suggestions (milestone 9, built without one), the single and facing page views (milestone 10), or the PDF preview and export (milestone 11). Those milestones follow the design bible alone unless the owner approves a mockup first; their check records "no mockup".
