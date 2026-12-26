# Owner check 2: page views on real GNOME Wayland

Owner-run checklist for Milestone 10 (MC-03 and MC-04). Install the build and the synthetic long book first: [install-test-build.md](install-test-build.md). This build is development, not release.

**Status: not done.** Owner check 2 stays open after the build. The build, the automated smokes and the CI runs do not fill any field below, and no row in this document records an outcome until the owner writes one.

How to use it: do the rows in order, write what you observed in the empty result field of each row (pass, pass with notes, fail, and what you saw), and leave a field empty when you did not run the row. Use only the synthetic book.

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

## Rows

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

- **Step:** Set 200 % display scale, then a fractional scale, then 200 % text size, then high contrast, then the dark style.
- **Expected:** Text is sharp at each scale. The colours follow the page theme and are readable. The layout holds.
- **Result:**

### OC-09 Feel

- **Step:** Judge typing latency and scroll smoothness on single pages, on facing pages and in the continuous page, next to [m10-measurements.md](m10-measurements.md).
- **Expected:** Your judgement is recorded as feel, not as a measurement. The continuous page was slower than its limit on the machine of the measurements: say how it feels on yours.
- **Result:**

### OC-10 Look at the mockups

- **Step:** Put each delivered screen beside its mockup in [design/mockups](../../design/mockups/README.md): manuscript, main menu, Preferences, Notes, Structure, Darlings. The page views have no mockup: compare them with the continuous page and with a printed book.
- **Expected:** Regions, order, labels and states match the mockup, or the difference is one that `DEVELOPMENT.md` records.
- **Result:**

### OC-11 Data

- **Step:** While pages are on screen, make the library directory read-only, type, then restore it. Then change a chapter file with another program and type again.
- **Expected:** The banner appears and the text stays. The offered actions work. Nothing written is lost.
- **Result:**

## Sign-off

Left empty by the build. Only the owner fills it.

- **Owner:**
- **Date:**
- **Outcome:**
- **Follow-up items:**
