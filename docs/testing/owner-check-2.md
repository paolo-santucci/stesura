# Owner check 2 and acceptance of the first user-test candidate

The one list of what only the owner can check, on real GNOME on Wayland. It is owner check 2 of Milestone 10 (MC-03 and MC-04) and the manual acceptance checklist of Milestone 12 (MC-03). It also repeats what [owner-check-1.md](owner-check-1.md) asks, because the editor changed after the owner ran that list on 2026-12-24: there is no need to run or fill that one. What the candidate cannot do is in [known-limitations.md](known-limitations.md). Install the build and the synthetic long book first: [install-test-build.md](install-test-build.md). This build is development, not release.

**Status: not done.** Owner check 2 stays open after the build, and the candidate is not accepted until the owner signs below. The build, the automated smokes and the CI runs do not fill any field below, and no row in this document records an outcome until the owner writes one.

How to use it: do the rows in order, write what you observed in the empty result field of each row (pass, pass with notes, fail, and what you saw), and leave a field empty when you did not run the row. Use only the synthetic book and books you make for the test.

## Session record

### OC-00 Session record

- **Step:** Record GNOME Shell, the Wayland session, GTK, libadwaita, IBus and its engine, Orca, the Flatpak run URL and commit, and the hardware. Fill the version fields below before any other row.
- **Expected:** Every version field is filled before the other rows are run.
- **Result:**
- **GNOME:**
- **Wayland:**
- **IBus:**
- **IBus engine:**
- **Orca:**
- **GTK:**
- **libadwaita:**
- **Flatpak run URL:**
- **Commit SHA:**
- **Hardware:**

## Rows: page views, typing and assistive technologies

### OC-01 Turning the module on and off

- **Step:** Open the long book. In Preferences, page Features, turn on Page Views. In the main menu choose Single Page, then Facing Pages, then Continuous. Turn the module off while pages are on screen.
- **Expected:** The three layouts are in the main menu only while the module is on. The caret and the text stay the same at each change, and turning the module off brings the continuous page back.
- **Result:**

### OC-02 Writing on pages

- **Step:** Write for 20 minutes on single pages and 10 on facing pages, at the start, the middle and the end of the book. Fill a page until the text goes on to the next. Close the book and open it again. Then write a section from its sketch, dismiss the sketch, and correct a word with Check Spelling.
- **Expected:** The sketch and the red underlines are where they are in the continuous page. No lost word. The caret stays on screen and never jumps. The text is the same after reopening.
- **Result:**

### OC-03 Selection, clipboard and Undo

- **Step:** Select with the mouse and with Shift and the arrows across two pages, then across two chapters. Cut, paste, type over and delete, with Undo and Redo after each. Double-click a word, triple-click a paragraph.
- **Expected:** Only the selection changes. Titles and chapters stay. Undo restores the text, also when you change layout in between.
- **Result:**

### OC-04 Keyboard only

- **Step:** With no pointer: choose a layout with F10, move by character, word, line and page (arrows, Ctrl with arrows, Home, End, Page Up, Page Down), across the edge of a page and of a chapter. Open the context menu with Shift+F10.
- **Expected:** Every move goes where it goes in the continuous page. The caret is always visible.
- **Result:**

### OC-05 IME

- **Step:** With IBus, type a composed text (for example Japanese) in the middle of a line, at the end of a page and over a selection. Type dead keys on an Italian layout. Insert an emoji from the context menu.
- **Expected:** The composition is underlined in its place until you commit it, and the window of candidates is beside it. Each commit is one Undo step.
- **Result:**

### OC-06 Orca

- **Step:** With Orca running on single pages: read by character, word, line and paragraph; type; select; move by headings; go over a placeholder and over italic text. Repeat the reading on facing pages.
- **Expected:** Orca reads the text under the caret and what you select. Chapter titles are headings. The placeholder is announced with its reminder. Nothing is read twice.
- **Result:**

### OC-07 Scrolling and size

- **Step:** Scroll the whole book. Zoom from 50 % to 200 % in each layout. Make the window narrow, then wide, then full screen.
- **Expected:** Pages keep their shape and their line breaks at each zoom. The place you were reading stays. A narrow window makes the page smaller instead of cutting it.
- **Result:**

### OC-08 Display settings

- **Step:** Set 200 % display scale, then a fractional scale, then 200 % text size, then high contrast, then the dark style, then turn animations off.
- **Expected:** Text is sharp at each scale. The colours follow the page theme and are readable. The layout holds.
- **Result:**

### OC-09 Feel

- **Step:** Judge typing latency and scroll smoothness on single pages, on facing pages and in the continuous page, next to [m10-measurements.md](m10-measurements.md).
- **Expected:** Your judgement is recorded as feel, not as a measurement. No measurement on real GNOME hardware exists: the limit of 50 ms from key to screen was met only on a cloud machine without a graphics processor ([continuous-typing-measurements.md](continuous-typing-measurements.md)). Say how each layout feels on yours.
- **Result:**

### OC-10 Look at the mockups

- **Step:** Put each delivered screen beside its mockup in [design/mockups](../../design/mockups/README.md): manuscript, main menu, Preferences, Notes, Structure, Darlings. The page views have no mockup: compare them with the continuous page and with a printed book.
- **Expected:** Regions, order, labels and states match the mockup, or the difference is one that `DEVELOPMENT.md` records.
- **Result:**

### OC-11 Data

- **Step:** While pages are on screen, make the library directory read-only, type, then restore it. Then change a chapter file with another program and type again.
- **Expected:** The banner appears and the text stays. The offered actions work. Nothing written is lost.
- **Result:**

## Rows: the rest of the candidate

### OC-12 Install and isolation

- **Step:** Install with [install-test-build.md](install-test-build.md). Note what is in `~/Documents` and in any other library before and after a session. Close Stesura, start it again, and restart the computer in the middle of a session.
- **Expected:** The new files are only below `~/.var/app/io.github.paolosantucci.Stesura/`. The book opens where the text was, with nothing lost.
- **Result:**

### OC-13 Writing across chapters

- **Step:** In the continuous page write for 30 minutes, at the start, the middle and the end of the long book; press Enter as in the reference (new paragraph, section, chapter); delete at the start of a chapter and at the end of the one before; press Shift+Ctrl+N and go on typing at once.
- **Expected:** No letter goes to the wrong chapter. A chapter boundary goes only with the deletion made for it, and Undo brings it back.
- **Result:**

### OC-14 Notes, placeholders and Darlings

- **Step:** Write chapter and book notes. Insert a placeholder, answer it, resolve one, undo. Move a passage to Darlings, restore it, then delete its chapter and restore it again.
- **Expected:** Everything comes back where it was. Undo works on each step. Esc always returns to the text.
- **Result:**

### OC-15 Structure and Corkboard (Milestone 8)

- **Step:** Turn on Corkboard in Preferences, page Features. With the keyboard, then with the pointer: rename, move, split, merge and delete chapters in BOOK, write titles and sketches, make a chapter into a section and back, move and drag cards, also between chapters. Use the sections in MARGIN and the sketch on the page. Repeat a drag on a touch screen if you have one.
- **Expected:** The text follows its card. Every drag has a way by keys. One Undo takes back one move.
- **Result:**

### OC-16 Orca on Structure, Notes and Darlings

- **Step:** With Orca: move by headings through the chapter heads, go through the BOOK pane and the corner status, then the list and the cards, the notes and the Darlings, the main menu and Preferences.
- **Expected:** Each card says its number, title and words. No control is without a name and nothing is read twice.
- **Result:**

### OC-17 Spelling (Milestone 9)

- **Step:** In an Italian book press F7, then Ctrl+;. Correct a word from the context menu by keys and by pointer. Add a word to the personal dictionary, then take it away from the context menu of that word. Repeat in an English book. Hear a misspelled word with Orca.
- **Expected:** Underlines only while the check is on and never under the word being typed. The menu opens on the first suggestion. Orca says that the word is misspelled.
- **Result:**

### OC-18 Preview, with Orca

- **Step:** Open Preview from the main menu, on a short book and on the long one. Turn the pages by keys, with Orca on. Close it with Esc.
- **Expected:** The pages look like the PDF of row OC-19. Orca says the number of the page; its text is a picture and is not read, a known limitation. The keyboard is back in the text. On an ARM computer Preview and Export are absent.
- **Result:**

### OC-19 Export through the portal

- **Step:** Press Export…, choose a folder in the dialog of the system, export. Export again on the same name, refuse, then accept. Cancel an export of the long book. Export to a folder you cannot write to.
- **Expected:** The dialog is the one of GNOME. Nothing is overwritten without a question. A cancelled or failed export leaves the old file as it was. The PDF opens in Papers with text that can be selected.
- **Result:**

### OC-20 Narrow window

- **Step:** Make the window as narrow as it goes. Open BOOK, MARGIN, Notes, Structure, Go to and the menus. Close each with Esc.
- **Expected:** Nothing is cut or out of reach, and Esc closes the pane that covers the page.
- **Result:**

### OC-21 Real input method and dead keys everywhere

- **Step:** With IBus, compose text in a note, a sketch, a card, a title, the rename popover, Go to and a placeholder.
- **Expected:** The composition ends where you began it. Enter and Esc go to the input method while it composes.
- **Result:**

### OC-22 Italian and English

- **Step:** Run the application in both languages.
- **Expected:** No English text in Italian. Menus and buttons are not cut.
- **Result:**

### OC-23 Verdict

- **Step:** List every defect that would stop a first test with other people.
- **Expected:** No known defect loses text. The rest is written under Follow-up items.
- **Result:**

## Sign-off

Left empty by the build. Only the owner fills it: it closes owner check 2 and accepts, or refuses, the candidate.

- **Owner:**
- **Date:**
- **Outcome:**
- **Follow-up items:**
