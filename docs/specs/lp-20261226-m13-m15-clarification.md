# Milestones 13 to 15: agreed scope

> **Status:** scope agreed with the owner on 2026-12-26 (answers in section 2; C-1, C-6 and C-8 in section 3). The other readings of section 3 were told to the owner the same day without an answer yet; the review of the pull request settles them. This is scope, not a design, and it does not authorise any implementation.
> **Parent:** `lp-20261217-stesura-1-0-spec.md` (FR-31 to FR-34) and the plan of the same date, where these milestones are outlines.
> **Basis:** specification v0.5, design bible, mockups, vision and NEO's documentation, read at `6900897`. The application was not run for this draft.
> **Missing input:** the findings of the first user test (Milestone 12 is not accepted yet). Plan criterion MC-01 of Milestone 13 needs them, so this document cannot close it.

## 1. How to read this

- Section 2 lists the decisions only the owner could take, each with the recommendation made then, and the answers. Where they differ, the answer wins.
- Section 3 lists places where the approved documents contradict each other, with the reading adopted.
- Sections 4 to 6 give the scope of each milestone, lane by lane, as the answers leave it.
- Section 7 lists technical points that need an experiment or an ADR, not an opinion.

## 2. Decisions for the owner

| ID | Question | Recommendation | Why |
|---|---|---|---|
| Q13-1 | From when may Stesura hold real books? | From the end of Milestone 13: the format is frozen, and every later change comes with an automatic migration and a backup. | Milestone 13 brings the visible folder, snapshots and backups, which are what a real book needs. Today `docs/FILE-FORMAT.md` says the format can change without migration until 1.0. |
| Q13-2 | What does a generated cover look like? | Typographic, as in mockup 18: title, rule and author on a coloured board, offline, in several palettes and type layouts. | COV-01 asks for abstract art in six styles and six type layouts, as NEO has. The approved mockup and bible 6.6 show type only. |
| Q13-3 | Which page profile does a new installation start with? | Paper, whatever the system style. Night and Light are explicit choices. | Bible 4.1 and the current build say Paper. Mockup 22 says "Follows the system style unless you choose one". |
| Q13-4 | Do elisions count as one word or two ("l'amico")? | One, as word processors usually do. | The build counts two (`manuscript/words.rs`). The choice moves every total and goal of an Italian book, so it must be settled before goals are stored. |
| Q13-5 | Which pages count towards the total? | Chapters, unnumbered chapters, prologue and epilogue. Not front and back pages, part titles, footnotes or notes. | Specification Q-01. |
| Q13-6 | Where do the daily backups go? | `backups/` in the library folder, with a choice of another folder in Preferences and a line there saying that a copy on the same disk does not protect from losing the disk. | Specification 14.1 and NEO put them in the library. Specification Q-05 is open. |
| Q13-7 | One window or more? | One window and one book at a time in 1.0. | As NEO, and as built (OQ-11). Specification Q-04 is open. |
| Q14-1 | Is Screenplay part of Milestone 14? | No: a milestone of its own (14S), after the narrative modules and before 1.0. | It has its own format, editor rules, page layout and exports. Together with twelve other modules it would hide the progress of both. |
| Q14-2 | Which narrative modules come first? | Goals, Focus Mode, the rest of the Corkboard and Footnotes; then the others. | They close the open mockup gaps G-24, G-25 and G-27, and the reference tasks BEN-06 and BEN-16. |
| Q14-3 | Are painted covers (OpenAI, the author's own key) in 1.0? | Decide after the other modules. If they stay, publish them so that the standard package has no network permission. | A Flatpak permission is granted at installation, not when the module is turned on, so every author would get an application with network access (P3, PKG-05). Leaving them out changes COV-03 and needs the owner. |
| Q14-4 | What ends a sprint: words or time? | Either: the author picks a word target or a duration. | GOA-02 speaks of a word target and records the duration; mockup 21 says "timed sprints". |
| Q14-5 | When does a writing day begin? | At 04:00 local time, for goals and for the daily snapshot. | An evening that ends at 00:30 stays one day. Specification Q-02 is open. |
| Q15-1 | Which interface languages does 1.0 ship? | All 17 of LNG-01. Italian and English are reviewed; the others may be machine-assisted, are listed as such, and their review does not block the release. | NEO ships most of its languages this way. ADR-11 asks for native review, for which there is no reviewer today. |
| Q15-2 | When does the NEO import arrive? | First lane of Milestone 15, as soon as Milestone 13 closes, before the modules. | It is what lets the owner move a real book from NEO (vision S2). |
| Q15-3 | Is there direct printing? | No: export to PDF and print from the viewer. | Specification Q-07. The preview and the PDF are already the same composition. |

### Answered by the owner

| ID | Date | Decision |
|---|---|---|
| Q13-1 | 2026-12-26 | From the end of Milestone 13. The format is frozen there; every later change converts the books by itself, after a backup. |
| Q14-1 | 2026-12-26 | Screenplay is a milestone of its own, after Milestone 14 and before 1.0. |
| Q15-1 | 2026-12-26 | All 17 languages, as NEO: Italian and English reviewed, the others machine-assisted, declared as such, without blocking the release. |
| Q15-2 | 2026-12-26 | The NEO import starts right after Milestone 13 (part of the answer to Q13-1). |
| Q13-2 | 2026-12-26 | Abstract covers as in NEO: six graphic styles and six type layouts (COV-01 stands). **Not the recommendation.** Mockups 18 and 19 and bible 6.6 must be redone and approved before lane 13-C builds its interface. |
| Q13-3 | 2026-12-26 | The page follows the system style until the author chooses a profile: Night with the dark style, Light with the light one. **Not the recommendation.** Bible 4.1, which names Paper as the default, changes; Paper stays as an explicit choice. |
| Q13-4 | 2026-12-26 | An elision is one word ("l'amico" is one). |
| Q13-5 | 2026-12-26 | Only the story counts: chapters, numbered or not, prologue and epilogue. |
| Q13-6 | 2026-12-26 | Backups go to the library folder; another folder can be chosen in Preferences. |
| Q13-7 | 2026-12-26 | One book at a time, in one window. |
| Q14-2 | 2026-12-26 | Goals, Focus Mode, the rest of the Corkboard and Footnotes come first. |
| Q14-3 | 2026-12-26 | Painted covers are in 1.0, in the standard package. **Not the recommendation.** The network permission enters the manifest with that module and not before. Acceptance: no network traffic unless the module is on and the author asks for a cover (PKG-05, SEC-01). |
| Q14-4 | 2026-12-26 | A sprint ends at a number of words or after a time, as the author chooses when it starts. |
| Q14-5 | 2026-12-26 | A writing day begins at 04:00 local time, for goals and for the daily snapshot. |
| Q15-3 | 2026-12-26 | No direct printing: the author exports the PDF and prints it from the viewer. |

## 3. Contradictions found

| ID | Sources | Reading adopted |
|---|---|---|
| C-1 | LIB-04 wants a deleted book to be recoverable; mockup 26 says "Delete Permanently? This can't be undone". | **Owner, 2026-12-26.** LIB-04 wins. The book leaves the shelf at once with an Undo toast (NAT-03) and its folder goes to the system trash when the toast ends. If the trash is not available, the book stays and a message says why (STO-12). Mockup 26 needs new text or another example. |
| C-2 | FR-31 puts all of LIB in the core; OPT-01 and NEO put pen names, Duplicate and Reshelve in the module Pen Names and Bound Shelves. | Shelves, search, details, rename and delete are core (M13). Several authors, Duplicate, Reshelve and binding are the module (M14). One author name is core. |
| C-3 | The gap map puts all covers in M14; only painted covers and imported art belong to the module of NEO. | Generated covers (COV-01) are core and come with the bookshelf in M13. Imported art (COV-02) and painted covers (COV-03, COV-04) are the module. |
| C-4 | Mockup 22 shows Typewriter Scrolling among the core preferences; the gap map puts it with focus in M14. | It belongs to Focus Mode. Its row appears in Preferences while the module is on. |
| C-5 | "More exports" is one of the 15 modules of M14; its contents (EXP-02 to EXP-04, IMP-02) are in M15. The same holds for the Fountain and FDX files of SCR-06. | The module is delivered in M15 and its row appears then. Fountain and FDX go with Screenplay. M14 closes with the modules it owns, and "all 15 exist" becomes a criterion of the last of the three. |
| C-6 | Verse and the chapter notes pages are built as core; OPT-01 makes them modules, off in a new library. | **Owner, 2026-12-26.** They become modules in M14. A library that already exists keeps them on. |
| C-7 | OPT-04 keeps visual choices on the device; the page size is stored in the library because the PDF uses it. | Page size stays in the library, as built. Profile, font size, zoom, panes and layout are per device. Body font and drop cap are per library, because the export uses them. |
| C-8 | Onboarding (mockup 20) offers Gelasio, Literata and Courier Prime; bible 4.3 lists Gelasio, TeX Gyre Pagella, Libre Baskerville, Source Serif, Jost and iA Writer Quattro. | **Owner, 2026-12-26.** The bible's list, in Preferences. Onboarding shows three of them. Any other installed font needs the module Alignment and Other Fonts. |
| C-9 | EXP-05 lists the trim 5.5 × 8; NEO's own list has 5.5 × 8.5. | 5.5 × 8.5, to be checked against KDP's pages when the lane starts. |
| C-10 | COV-03 and Look Up need the network; the standard package has no network permission. | Look Up opens the word in the author's browser through the portal, which needs no permission. Painted covers bring the permission with them (answer to Q14-3). |

## 4. Milestone 13: core completion

**Outcome.** An author installs Stesura, chooses a folder, and can keep a real book in it.

| Lane | In scope | Done when |
|---|---|---|
| 13-A Library folder | Folder chosen through the portal, `~/Documents/Stesura` proposed; reopening it at the next start; change of folder without moving data, with a clear message; revoked, missing or slow folder; outside changes seen while the book is open (STO-04, STO-11, LIB-06, PKG-04) | Atomic replace, locks, outside changes, revocation and trash are shown to work in the real Flatpak. This lane is first and can change the others. |
| 13-B Onboarding | At most four pages: author name (optional), how you start (page or outline), look of the page, folder. Every page can be skipped (LIB-01) | Keyboard only, from first start to the first typed word; nothing asked again for a new book (UX-11) |
| 13-C Bookshelf | Shelves, New Book, generated covers, search, details, rename, reorder and move by drag and by command, delete with Undo (LIB-02 to LIB-04, COV-01, with covers as answered in Q13-2) | A new book is writable in two steps (BEN-01). New Screenplay is absent until 14S. |
| 13-D Page kinds and Parts | The eleven kinds, the split button, the place chosen by the application, Page Kind…, numbering that skips unnumbered pages, optional restart in each Part; Contents is generated and never typed (DOC-04, DOC-05) | The kinds survive save, Undo, move, Structure, preview and PDF; no change of kind hides text |
| 13-E Find and Replace | The whole manuscript, titles included for finding only; Match Case and Whole Words; Replace, Replace All as one Undo; Ctrl+F, Ctrl+H, Ctrl+G and Shift+Ctrl+G. Notes stay with Go to (FIND-01) | BEN-10 in four steps; formatting around a replaced word is kept; matches may not cross a chapter |
| 13-F Page and Preferences | Paper, Night, Light; Brighter Interface; body font, drop cap and text size; Markdown emphasis; non-breaking marks; smart typography in the language of the book (EDT-02, EDT-04, EDT-06, UX-05, UX-06, OPT-02, OPT-04) | Page, preview and PDF show the same font and drop cap; fonts are bundled with audited licences |
| 13-G Snapshots and backups | Take Snapshot on Ctrl+S; one automatic snapshot before the first change of a day; list and read-only reading beside Darlings; restore of a chapter or of the book with a snapshot first and Undo; ZIP each day, 14 kept (STO-06 to STO-09, NOT-06) | BEN-15 in one step; a backup is restored by a test, not only written; pruning never breaks a later snapshot |
| 13-H Window | Full screen on F11, Keyboard Shortcuts and About in the main menu, release notes and donation link in About (UX-07, UX-10) | Mockup 12, less the entries of M14 |

**Order.** 13-A first. 13-D to 13-H run beside it. 13-B and 13-C wait for 13-A.

**Out of scope.** Everything of section 5, import of any kind, and exports other than PDF.

## 5. Milestone 14: feature modules

**Outcome.** A novelist finds every NEO tool for prose, each one off until wanted and each one removable from the build.

| Wave | Modules | Notes |
|---|---|---|
| 14-1 | Goals and Sprints; Focus Mode (with typewriter scrolling); Corkboard, the rest: loose cards, multiple selection, paste of an outline; Footnotes | Mockups 13, 04 and 15. Goals bring "today" to the corner status and the bar under a cover. A deleted footnote goes to Darlings. |
| 14-2 | Poetry; Chapter Notes Pages; Alignment and Other Fonts; LitRPG; Vim Keys; Read Aloud and Look Up | The first two exist and only gain a switch (C-6). The key order of MOD-07 is tested here. |
| 14-3 | Pen Names and Bound Shelves; Covers (imported art; painted covers, with the network permission) | Binding never copies or changes the books it holds (BND-01). |
| 14S | Screenplay, with its cards, page layout, title page, counters, Fountain, FDX and PDF (SCR-01 to SCR-07, GOA-04, ROW-06, MOD-08, IMP-03) | A milestone of its own (Q14-1). It starts with an experiment on the round trip of Fountain, including the convention for Shot. |

**Rules for every module.** Off in a new library; off or absent, it hides commands and never content (OPT-03, MOD-05); no dependency on another module (MOD-04); built alone in CI (MOD-03). Modules without a mockup (Footnotes, sprint in progress, loose cards of a chapter, Pen Names, Covers, Screenplay) need one, or the owner's word that the design bible is enough, before their interface starts.

## 6. Milestone 15: import, export, publication, languages

**Outcome.** A book comes in from NEO or a word processor and goes out to an agent, a reader or a printer.

| Lane | In scope | Done when |
|---|---|---|
| 15-A NEO library | Read-only import of a whole library with a report of what could not be carried over: books, titles, sketches, Darlings, placeholders, snapshots, covers, goals (IMP-04). Content whose module comes later is kept, not dropped | Counts of words, chapters, notes and Darlings match the source; the source is unchanged, byte for byte |
| 15-B Manuscripts | DOCX, TXT and Markdown as a new book or as chapters of an open one, with a preview of the chapters found (IMP-01, IMP-02) | Hostile files are refused safely (STO-12) |
| 15-C Books out | EPUB 3 and DOCX in the core beside PDF; Export Chapter… in the row menu; Markdown, HTML and TXT in the module More Exports (EXP-01, EXP-02, EXP-08, TIT-04) | Independent validators and real readers open the files; no note, placeholder or Darling leaks out |
| 15-D Agents and printers | Manuscript Format, in the module More Exports; Paperback for KDP with interior and cover; Email Draft to Myself (EXP-03 to EXP-07) | Exact page sizes; the message is always sent by the author, from their mail application |
| 15-E Languages | The 17 interface languages and the 18 dictionaries, Italian included (LNG-01, LNG-04 to LNG-06) | No missing string in Italian and English; each dictionary works offline; licences audited |

**Order.** 15-A may start when M13 closes, beside wave 14-1. 15-D waits for 15-C and for the front and back pages of 13-D. 15-E closes last, when the strings of M14 are final.

## 7. Technical points to settle by experiment or ADR

| ID | Point | When |
|---|---|---|
| T-1 | Whether the folder given by the document portal supports atomic replace, locks and change notices. If not, a narrow static permission for `Documents/Stesura` is the alternative; it widens the sandbox and needs the owner's approval. | 13-A, first |
| T-2 | Name of the device inside snapshots and backups, so that two computers on one synced folder do not write the same file; recognition of the conflict files of Syncthing (specification Q-05, Q-06). | 13-A, 13-G |
| T-3 | Drop cap in the continuous page: `GtkTextView` has no text that flows around an initial. If it cannot be done well, only page views, preview and PDF show it. | 13-F |
| T-4 | Undo of a deleted book when the application closes or crashes before the toast ends. | 13-C |
| T-5 | Paragraph alignment, LitRPG boxes, footnotes and page kinds need syntax in the frozen format (ADR-15 amendment). All of it is fixed before the freeze of Q13-1, even where the feature comes later. | 13-D, before M13 closes |
| T-6 | Speech and mail from inside the sandbox (SP-08). | Start of 14-2 and 15-D |

## 8. What follows

The plan, the 1.0 specification, `docs/SPECIFICATION.md` (v0.6), the design bible, the mockup index and `docs/FILE-FORMAT.md` hold these decisions since 2026-12-26. Next:

1. The owner's check of Milestone 12 on real GNOME, whose findings close MC-01 of Milestone 13.
2. New versions of mockups 18 and 19 with abstract covers, for approval.
3. A specification of its own for each lane, starting from 13-A, once the owner authorises the work.
