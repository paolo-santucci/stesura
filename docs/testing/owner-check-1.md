# Owner check 1: continuous editor on real GNOME Wayland

> Run by the owner on 2026-12-24, who reported every row run and Orca fine; the result fields below were not filled. Superseded on 2026-12-26 for the user-test candidate, which has new features: its rows are in the one list, [owner-check-2.md](owner-check-2.md).

Owner-run checklist for the release-profile test build (milestone 6, MC-03). Install the build and the synthetic long book first: [install-test-build.md](install-test-build.md). This build is development, not release.

Owner check 1 stays open after the build. The build, the automated smokes and the CI runs do not fill any field below, and no row in this document records an outcome until the owner writes one. Earlier spike notes on screen readers or input methods do not count for this editor. Xvfb runs and the Flatpak sandbox smoke prove structure and timing only.

How to use it: do the rows in order, write what you observed in the empty result field of each row (pass, pass with notes, fail, and what you saw), and leave a field empty when you did not run the row.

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

### OC-01 Writing

- **Step:** Write for 30 minutes across several chapters of the fixture, at the start, the middle and the end of the book.
- **Expected:** No lost word. No stutter you judge unacceptable. The caret never loses its place. The saved state follows the text.
- **Result:**

### OC-02 Cross-chapter selection

- **Step:** Select from chapter 1 to chapter 3 with the mouse and with the keyboard. Delete, cut, type over, paste, and drag and drop the selection. Undo and Redo after each.
- **Expected:** Only the selection changes. Titles and chapters stay. Undo restores the text.
- **Result:**

### OC-03 Chapter boundary

- **Step:** Press Backspace at the start of an untitled chapter and Delete at the end of the previous one. Repeat both at a titled chapter.
- **Expected:** The chapters merge as one Undo step, or a refusal message appears. Nothing is deleted silently.
- **Result:**

### OC-04 Scroll and resize

- **Step:** Scroll the whole book. Resize the window from narrow to wide. Zoom from 50 % to 200 %.
- **Expected:** Sheets stay aligned with the text, with no jump and no overlap. Empty chapters and the last chapter look right.
- **Result:**

### OC-05 IME

- **Step:** With IBus, type a composed text (for example Japanese) inside a chapter and over a cross-chapter selection. Type dead keys on an Italian layout.
- **Expected:** The composition stays in the preedit until commit. Each commit is one Undo step.
- **Result:**

### OC-06 Orca

- **Step:** With Orca running, move by headings through the chapter heads. Visit the BOOK pane and the corner status. Trigger the save-error banner. Type and listen to the caret reading.
- **Expected:** Chapter titles are read as headings. The banner is announced once. The dimmed chrome is not read as an error.
- **Result:**

### OC-07 Keyboard only

- **Step:** Run the whole structure workflow with no pointer: new chapter, rename, move, split, merge, delete, Go to, panes and the shortcuts window.
- **Expected:** Every action is reachable. The focus ring is visible. F6 follows the order the UI design bible states.
- **Result:**

### OC-08 Save failure

- **Step:** Make the library directory read-only, type, then restore it. Then change a chapter file with another program and type again.
- **Expected:** The banner appears with no focus change and the text stays. The offered actions work. There is no automatic retry after the external change.
- **Result:**

### OC-09 Display settings

- **Step:** Set 200 % text scale, then system high contrast, then the dark style, then turn animations off.
- **Expected:** The layout holds. The contrast variants apply. Dimming and reveals are instant when animations are off.
- **Result:**

### OC-10 Install and isolation

- **Step:** Follow the install steps on a clean user. Check that your real library and documents are untouched.
- **Expected:** The steps work as written. Only the development library changes.
- **Result:**

### OC-11 Feel

- **Step:** Judge typing latency and scroll smoothness on your hardware, next to the figures recorded for the build.
- **Expected:** Your judgement is recorded as feel, not as a measurement.
- **Result:**

## Sign-off

Left empty by the build. Only the owner fills it.

- **Owner:**
- **Date:**
- **Outcome:**
- **Follow-up items:**
